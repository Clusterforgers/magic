//! The queue of triggered abilities waiting for the stack, and the sweep that puts them there in APNAP order.
//!
//! The queue is state: `AbilityTriggered` joins it and `AbilityPutOnStack` or `TriggerRemoved` leaves it, so a log
//! folds to the same queue and an engine rebuilt from it carries on where it was.

use std::hash::{Hash, Hasher};
use std::sync::Arc;

use mtg_cards::CardDefinition;
use mtg_cards::ability::{Ability, Limit};
use mtg_cards::effect::Effect;
use mtg_cards::modify::Duration;
use mtg_cards::named::named;
use mtg_cards::refs::{Ref, Selector, ZoneKind};
use mtg_cards::trigger::TriggerPattern;
use mtg_core::ids::{ObjectId, PlayerId};

use super::{DelayedId, Triggered};
use crate::abilities::{AbilityRef, AbilitySource, Cause, Grant, PutOnStack};
use crate::ability_reader;
use crate::announce::Pending;
use crate::choose::{TriggerEntry, TriggersOptions};
use crate::decision::{Decision, DecisionKind};
use crate::effects::Modification;
use crate::error::EngineError;
use crate::events::Event;
use crate::flow::Progress;
use crate::fold::invalid;
use crate::object::{ObjectKind, ObjectRef};
use crate::resolve::Bindings;
use crate::snapshot::Snapshot;
use crate::stack::apnap_order;
use crate::state::GameState;
use crate::turn::Step;
use crate::wording;

/// A triggered ability that has triggered and waits to be put on the stack.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PendingTrigger {
    pub(crate) trigger: Triggered,
    pub(crate) rules: Arc<Ability>,
    pub(crate) bindings: Bindings,
    /// What the names of a delayed trigger stood for as it left the battlefield (`last_seen`).
    pub(crate) left: Vec<Snapshot>,
    pub(crate) ordered: bool,
    pub(crate) round: u32,
    /// Whether the miracle card it is of has been revealed (`mp5_miracle_reveal`).
    pub(crate) mp5_revealed: bool,
}

// What left the battlefield follows from the log, so it is no part of the fingerprint.
impl Hash for PendingTrigger {
    fn hash<H: Hasher>(&self, state: &mut H) {
        self.trigger.hash(state);
        self.rules.hash(state);
        self.bindings.hash(state);
        self.ordered.hash(state);
        self.round.hash(state);
        self.mp5_revealed.hash(state);
    }
}

impl PendingTrigger {
    /// What triggered, and on what.
    pub const fn trigger(&self) -> &Triggered {
        &self.trigger
    }

    /// The rules it runs once it is on the stack.
    pub fn rules(&self) -> &Ability {
        &self.rules
    }

    /// Whether its controller has put it in order with the others they put on the stack together.
    pub const fn ordered(&self) -> bool {
        self.ordered
    }

    /// Whether this is the trigger named by these fields.
    fn is(
        &self,
        source: ObjectRef,
        origin: AbilitySource,
        ability: usize,
        delayed: Option<DelayedId>,
        cause: &Cause,
    ) -> bool {
        let t = &self.trigger;
        t.source == source
            && t.origin == origin
            && t.ability == ability
            && t.delayed == delayed
            && t.cause == *cause
    }

    /// The words of the event it waits for, such as "When it enters the battlefield"; a keyword's trigger is
    /// introduced by the keyword ("Battle cry: whenever it attacks"), so it is told from the others of its source.
    fn words(&self, state: &GameState) -> String {
        let Ability::Triggered { when, .. } = &*self.rules else {
            return String::new();
        };
        let said = wording::pattern(when);
        let address = AbilityRef {
            object: self.trigger.source.id,
            ability: self.trigger.ability,
            source: self.trigger.origin,
        };
        match ability_reader::keyword_adding_as_it_was(state, address, self.trigger.as_it_was()) {
            Some(keyword) => wording::keyword_trigger(&keyword.shown_name(), &said),
            None => said,
        }
    }

    /// What it does in the words of its card, the source by its name.
    fn effect(&self, state: &GameState) -> String {
        let card = state
            .source_object(self.trigger.source.id)
            .filter(|object| object.face_down().is_none())
            .map(crate::object::GameObject::card);
        let name = card.map_or("this permanent", |card| card.name.as_str());
        given_words(state, self.trigger.origin, &self.rules, name)
            .unwrap_or_else(|| effect_words(&self.rules, name, card))
    }

    /// The object whose event triggered it, while it lies where every player sees it.
    fn cause(&self, state: &GameState) -> Option<ObjectId> {
        public_cause(state, &self.trigger.cause)
    }

    /// The one player its event was about.
    fn player(&self) -> Option<PlayerId> {
        let mut players = players_of(&self.trigger.cause);
        players.next().filter(|_| players.next().is_none())
    }
}

/// The first object `cause` is about that lies face up on the battlefield or on the stack, where every player sees it.
pub fn public_cause(state: &GameState, cause: &Cause) -> Option<ObjectId> {
    cause
        .subjects
        .iter()
        .filter_map(|subject| subject.object())
        .chain(cause.source)
        .find_map(|subject| {
            let object = state.object(subject.id)?;
            let open = matches!(
                object.zone(),
                crate::zones::Zone::Battlefield | crate::zones::Zone::Stack
            ) && object.face_down().is_none()
                && object.counter() == subject.counter;
            open.then_some(subject.id)
        })
}

/// The triggered abilities one player put on the stack together, in the order put: the last one resolves first.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct TriggerRun {
    pub(crate) round: u32,
    pub(crate) controller: PlayerId,
    pub(crate) members: Vec<RunMember>,
}

/// One triggered ability of a [`TriggerRun`].
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct RunMember {
    /// The ability's object on the stack; it is gone once the ability has resolved or left the stack.
    pub object: ObjectId,
    /// The object the ability came from, as it was.
    pub source: ObjectRef,
}

impl TriggerRun {
    /// A number that tells this run from every other run on the stack.
    pub const fn id(&self) -> u32 {
        self.round
    }

    /// Who controls its abilities.
    pub const fn controller(&self) -> PlayerId {
        self.controller
    }

    /// Its abilities in the order they resolve: the one put on the stack last comes first.
    pub fn resolving_order(&self) -> impl DoubleEndedIterator<Item = RunMember> + '_ {
        self.members.iter().rev().copied()
    }
}

/// Adds `member` to the run of `round` and `controller`, and forgets the runs that have left the stack.
fn join_run(state: &mut GameState, round: u32, controller: PlayerId, member: RunMember) {
    let stack = state.zones.get(crate::zones::Zone::Stack);
    state
        .trigger_runs
        .retain(|run| run.members.iter().any(|m| stack.contains(&m.object)));
    match state
        .trigger_runs
        .iter_mut()
        .find(|run| run.round == round && run.controller == controller)
    {
        Some(run) => run.members.push(member),
        None => state.trigger_runs.push(TriggerRun {
            round,
            controller,
            members: vec![member],
        }),
    }
}

/// What the triggered ability `rules` that another object gave to one named `name` does, as the card that gives it prints
/// it, without the event it waits for: "You may have it fight Grothama, All-Devouring." None where the ability is of the
/// object itself, and where no quote of the giving card is known to be this ability.
pub fn given_words(
    state: &GameState,
    origin: AbilitySource,
    rules: &Ability,
    name: &str,
) -> Option<String> {
    let AbilitySource::Granted(grant) = origin else {
        return None;
    };
    let giver = match grant {
        Grant::Static { source, .. } => source,
        Grant::Effect(effect) => {
            let mut effects = state.effects().iter();
            effects.find(|held| held.id == effect)?.source?.id
        }
        _ => return None,
    };
    let giver = state
        .source_object(giver)
        .filter(|giver| giver.face_down().is_none())?;
    let mut words = giver.card().printed_granted(rules)?.to_owned();
    for own in [
        "creature",
        "permanent",
        "land",
        "artifact",
        "enchantment",
        "token",
    ] {
        words = words.replace(&format!("this {own}"), "~");
    }
    // The name comes last: one with a comma would end the event early.
    Some(named(&without_event(&words), name))
}

/// What a triggered ability does in the words of its card, without the event it waits for: "You may pay {1}. If you
/// do, draw a card." The whole text for any other ability. An ability the card writer cannot word while a
/// game waits reads as `card` prints it; empty when neither has words.
pub fn effect_words(rules: &Ability, name: &str, card: Option<&CardDefinition>) -> String {
    if let Some(given) = mtg_cards::frame_words::frame_words(rules) {
        return named(&given, name);
    }
    // The name comes last: one with a comma ("Squee, Dubious Monarch") would end the event early.
    let printed = || Some(card?.printed_line(rules)?.text.replace(name, "~"));
    let written = mtg_cards::compile::table_words(rules);
    let Some(text) = written.or_else(printed).or_else(|| said_plainly(rules)) else {
        let effects = mtg_cards::keyword_words::without_logs(rules.effects());
        return mtg_cards::read::plain_words(rules, &effects, &Ref::You, name)
            .map_or_default(|does| format!("{does}."));
    };
    if matches!(rules, Ability::Triggered { .. }) {
        named(&without_event(&text), name)
    } else {
        named(&text, name)
    }
}

/// The words of a triggered ability whose event or condition no card spells out (a keyword's: "sacrificed when it
/// enters if its evoke cost was paid"): those of the same effects under a plain event, which is cut off again.
fn said_plainly(rules: &Ability) -> Option<String> {
    let Ability::Triggered {
        from,
        targets,
        effects,
        ..
    } = rules
    else {
        return None;
    };
    // Whoever controls the source sacrifices it: plain words name no one ("Sacrifice Solitude.").
    let mut effects = mtg_cards::keyword_words::without_logs(effects);
    for effect in &mut effects {
        if let Effect::Sacrifice { who, .. } = effect
            && *who == Ref::ControllerOf(Box::new(Ref::This))
        {
            *who = Ref::You;
        }
    }
    let plain = Ability::Triggered {
        when: TriggerPattern::ZoneChange {
            what: Selector::this(),
            from: None,
            to: Some(ZoneKind::Battlefield),
        },
        intervening_if: None,
        limit: None,
        from: *from,
        targets: targets.clone(),
        effects,
    };
    mtg_cards::compile::table_words(&plain)
}

/// The text of a triggered ability without the event it waits for, its first letter a capital; the whole text when no
/// event can be told from the effect.
fn without_event(text: &str) -> String {
    let Some(at) = mtg_cards::printed_lines::effect_start(text) else {
        return text.to_owned();
    };
    let mut effect = text[at..].to_owned();
    if let Some(first) = effect.get_mut(..1) {
        first.make_ascii_uppercase();
    }
    effect
}

/// Queues a trigger that triggered, and uses up what limits it.
pub(crate) fn fold_triggered(state: &mut GameState, t: &Triggered) -> Result<(), EngineError> {
    let (rules, bindings, left) = match t.delayed {
        None => {
            if state.source_object(t.source.id).is_none() {
                return Err(invalid(format!("{:?} triggered and is gone", t.source)));
            }
            let address = AbilityRef {
                object: t.source.id,
                ability: t.ability,
                source: t.origin,
            };
            let rules = crate::text_change::clj4b_as_changed(state, address, t.as_it_was())
                .ok_or_else(|| invalid(format!("{:?} has no ability {}", t.source, t.ability)))?;
            (rules, Bindings::new(), Vec::new())
        }
        Some(id) => {
            let delayed = state
                .delayed
                .iter()
                .find(|d| d.id == id)
                .ok_or_else(|| invalid(format!("{id:?} is not waiting")))?;
            (
                Arc::clone(&delayed.rules),
                delayed.bindings.clone(),
                delayed.left.to_vec(),
            )
        }
    };
    let Ability::Triggered { limit, .. } = &*rules else {
        return Err(invalid(format!(
            "ability {} of {:?} is not a triggered ability",
            t.ability, t.source
        )));
    };
    // "Do this only once each turn" is spent as its choice is done (`fold::resolution`), not as it triggers.
    if let Some(limit) = limit.filter(|limit| *limit != Limit::OncePerTurnDone)
        && !state.spend_limit(limit, t.source, t.origin, t.ability)
    {
        return Err(invalid(format!(
            "ability {} of {:?} already triggered this turn",
            t.ability, t.source
        )));
    }
    if let Some(id) = t.delayed {
        // A delayed trigger that triggers once is gone the moment it has.
        state.delayed.retain(|d| d.id != id || !d.once);
    }
    state.pending_triggers.push(Arc::new(PendingTrigger {
        trigger: t.clone(),
        rules,
        bindings,
        left,
        ordered: false,
        round: state.trigger_round,
        mp5_revealed: false,
    }));
    Ok(())
}

/// The queue positions of the triggers put on the stack next that `player` orders, in queue order: their own, and those of
/// their team where teams share their turns (CR 805.7).
///
/// Triggers that triggered while others were being put on the stack wait for the next round (CR 603.3b).
pub(crate) fn group(state: &GameState, player: PlayerId) -> Vec<usize> {
    let together = state.shares_turns();
    waiting_of(state, |controller| {
        controller == player || (together && state.are_teammates(controller, player))
    })
}

/// The queue positions of the triggers of the next round whose controller is one of `theirs`.
fn waiting_of(state: &GameState, theirs: impl Fn(PlayerId) -> bool) -> Vec<usize> {
    // Rounds only grow, so the next one stands at the front.
    debug_assert!(state.pending_triggers.is_sorted_by_key(|e| e.round));
    let Some(round) = state.pending_triggers.first().map(|e| e.round) else {
        return Vec::new();
    };
    state
        .pending_triggers
        .iter()
        .enumerate()
        .take_while(|(_, e)| e.round == round)
        .filter(|(_, e)| theirs(e.trigger.controller))
        .map(|(at, _)| at)
        .collect()
}

/// Puts the next group of `player` in the order they chose: `order[k]` is the position, within the group, of the
/// trigger that goes on the stack k-th. An order of a team as long as the player's own triggers is one of an older log.
pub(crate) fn fold_ordered(
    state: &mut GameState,
    player: PlayerId,
    order: &[usize],
) -> Result<(), EngineError> {
    let mut slots = group(state, player);
    if order.len() != slots.len() {
        slots = waiting_of(state, |controller| controller == player);
    }
    let mut seen = vec![false; slots.len()];
    let permutation = order.len() == slots.len()
        && order.iter().all(|at| {
            seen.get_mut(*at)
                .is_some_and(|s| !std::mem::replace(s, true))
        });
    if !permutation {
        return Err(invalid(format!(
            "{order:?} does not put the {} triggers of {player:?} in order",
            slots.len()
        )));
    }
    let waiting: Vec<Arc<PendingTrigger>> = slots
        .iter()
        .map(|at| Arc::clone(&state.pending_triggers[*at]))
        .collect();
    for (slot, from) in slots.into_iter().zip(order) {
        let mut entry = Arc::clone(&waiting[*from]);
        Arc::make_mut(&mut entry).ordered = true;
        state.pending_triggers[slot] = entry;
    }
    Ok(())
}

/// Takes the trigger a `PutOnStack` names out of the queue.
pub(crate) fn take(
    state: &mut GameState,
    put: &PutOnStack,
) -> Result<Arc<PendingTrigger>, EngineError> {
    let cause = put
        .cause
        .as_ref()
        .ok_or_else(|| invalid("a trigger is put on the stack with the event that caused it"))?;
    let at = state
        .pending_triggers
        .iter()
        .position(|e| e.is(put.source, put.origin, put.ability, put.delayed, cause))
        .ok_or_else(|| invalid(format!("no trigger of {:?} is waiting", put.source)))?;
    // Whatever triggers from here on waits for the next round.
    state.trigger_round += 1;
    let taken = state.pending_triggers.remove(at);
    let member = RunMember {
        object: put.object,
        source: put.source,
    };
    join_run(state, taken.round, put.controller, member);
    Ok(taken)
}

/// Takes a trigger out of the queue without putting it on the stack (CR 603.3d).
pub(crate) fn fold_removed(
    state: &mut GameState,
    source: ObjectRef,
    origin: AbilitySource,
    ability: usize,
    delayed: Option<DelayedId>,
    cause: &Cause,
) -> Result<(), EngineError> {
    let at = state
        .pending_triggers
        .iter()
        .position(|e| e.is(source, origin, ability, delayed, cause))
        .ok_or_else(|| invalid(format!("no trigger of {source:?} is waiting")))?;
    state.pending_triggers.remove(at);
    Ok(())
}

/// The event that takes `entry` out of the queue without putting it on the stack.
pub(crate) fn removing(entry: &PendingTrigger) -> Event {
    let t = &entry.trigger;
    Event::TriggerRemoved {
        source: t.source,
        ability: t.ability,
        origin: t.origin,
        delayed: t.delayed,
        cause: Box::new(t.cause.clone()),
    }
}

/// Whether the order the controller puts `group` on the stack in can matter.
///
/// Triggers of one source that run the same rules do the same whichever goes first: those of one ability, and the
/// instances of a keyword (two ward, two prowess), unless each does its work to another player or in another amount
/// ("deals 1 damage to that player", "where X is the amount of damage"; `of_one_kind`). So do the triggers of equal cards
/// that read neither their source nor each other's cause (`alike`). Every other group is the controller's to order, once.
fn order_matters(state: &GameState, group: &[usize]) -> bool {
    let entries = || group.iter().map(|at| &state.pending_triggers[*at]);
    let Some(first) = entries().next() else {
        return false;
    };
    group.len() >= 2
        && entries().any(|e| !e.ordered)
        && !(entries().all(|e| {
            of_one_source(first, e)
                && taker(state, first) == taker(state, e)
                && of_one_kind(first, e)
        }) || super::alike::all_alike(state, first, entries().map(|e| &**e)))
}

/// Whom a waiting ability of the monarch or the initiative gives the title to (CR 725.2, 726.2): the controller of what
/// dealt the damage, and whether they hold it only while another player is the monarch. Creatures of two teammates that
/// hit together give it to either, and the last ability on the stack to resolve decides; so does it where one of two
/// creatures goes back to the monarch as the title leaves them (Garland, Royal Kidnapper).
fn taker(state: &GameState, waiting: &PendingTrigger) -> Option<(PlayerId, bool)> {
    let title = state.object(waiting.trigger.source.id)?.kind();
    if !matches!(title, ObjectKind::Monarch | ObjectKind::Initiative) {
        return None;
    }
    let cause = &waiting.trigger.cause;
    let dealer = cause.source.or_else(|| cause.dealers.first().copied())?;
    let player = crate::characteristics::controller_of(state, dealer.id)?;
    let lent = title == ObjectKind::Monarch
        && state.effects().iter().any(|effect| {
            matches!(effect.duration, Duration::WhileMonarch(_))
                && matches!(effect.modification, Modification::SetController(_))
                && matches!(&effect.selector, crate::effects::Selector::Objects(held) if held.contains(&dealer))
        });
    Some((player, lent))
}

/// The players an event was about.
fn players_of(cause: &Cause) -> impl Iterator<Item = PlayerId> + '_ {
    cause.subjects.iter().filter_map(|subject| subject.player())
}

/// Whether two triggers of one source with the same rules do the same: their events were about the same players and as
/// much, or the rules read neither.
fn of_one_kind(one: &PendingTrigger, other: &PendingTrigger) -> bool {
    let (a, b) = (&one.trigger.cause, &other.trigger.cause);
    if a.amount == b.amount && players_of(a).eq(players_of(b)) {
        return true;
    }
    let Ability::Triggered {
        targets, effects, ..
    } = one.rules()
    else {
        return true;
    };
    // `Ref::Triggering`, `Ref::TriggeringPlayer` and `Amount::Triggering`, wherever the rules name them.
    !format!("{targets:?}{effects:?}").contains("Triggering")
}

impl PendingTrigger {
    /// Whether the trigger runs the same rules on the same things as `waiting`.
    fn runs_like(&self, waiting: &PendingTrigger) -> bool {
        self.rules == waiting.rules && self.bindings == waiting.bindings
    }
}

/// Whether the triggers `entries` offers `player` to order are all theirs and run the same rules of cards of one name.
pub(crate) fn same_rules(
    state: &GameState,
    player: PlayerId,
    entries: &[crate::choose::TriggerEntry],
) -> bool {
    let waiting = |entry: &crate::choose::TriggerEntry| {
        state.pending_triggers.iter().find(|pending| {
            let t = &pending.trigger;
            t.controller == player
                && (t.source, t.ability, t.origin) == (entry.source, entry.ability, entry.origin)
        })
    };
    let name = |pending: &PendingTrigger| {
        let source = state.source_object(pending.trigger.source.id)?;
        source
            .face_down()
            .is_none()
            .then(|| source.card().name.clone())
    };
    let Some((first, rest)) = entries.split_first() else {
        return false;
    };
    let Some(first) = waiting(first) else {
        return false;
    };
    let called = name(first);
    called.is_some()
        && rest.iter().all(|entry| {
            waiting(entry).is_some_and(|other| other.runs_like(first) && name(other) == called)
        })
}

/// Whether two triggers come from one source and run the same rules.
fn of_one_source(one: &PendingTrigger, other: &PendingTrigger) -> bool {
    let same_ability =
        (one.trigger.origin, one.trigger.ability) == (other.trigger.origin, other.trigger.ability);
    one.trigger.source.id == other.trigger.source.id
        && one.trigger.delayed == other.trigger.delayed
        && (same_ability || one.rules() == other.rules())
}

/// The removal of each waiting trigger of a player who left the game, or of an object that left with them (CR 800.4a).
pub(crate) fn gone(state: &GameState) -> Vec<Event> {
    let left = |waiting: &&Arc<PendingTrigger>| {
        let trigger = &waiting.trigger;
        !state.is_alive(trigger.controller) || state.source_object(trigger.source.id).is_none()
    };
    state
        .pending_triggers
        .iter()
        .filter(left)
        .map(|waiting| removing(waiting))
        .collect()
}

/// The removal of every waiting trigger: what triggered before a turn or a phase is ended and is not on the stack yet
/// ceases to exist (CR 724.1a, 724.2a).
pub(crate) fn rul6_ended(state: &GameState) -> impl Iterator<Item = Event> + '_ {
    state
        .pending_triggers
        .iter()
        .map(|waiting| removing(waiting))
}

/// What the engine does next about the triggers waiting for the stack, if any are.
///
/// Called where a player would receive priority, after state-based actions (CR 117.5, 603.3): the active player's
/// triggers go on the stack, then each other player's in turn order (CR 101.4), those of a team that shares its turns
/// together (CR 805.7), one at a time with its targets
/// chosen as it goes on (CR 603.3d), until none waits.
pub(crate) fn next(state: &GameState) -> Option<Progress> {
    if state.pending_triggers.is_empty() {
        return None;
    }
    // Nobody receives priority in the untap step, so what triggers there waits for the upkeep (CR 502.4).
    if state.turn().step() == Step::Untap {
        return None;
    }
    // A miracle card is revealed as it is drawn, before anything is put on the stack.
    if let Some(decision) = super::mp5_miracle_reveal::decision(state) {
        return Some(Progress::Decide(decision));
    }
    let turns = apnap_order(state);
    for seat in &turns {
        let group = group(state, *seat);
        let Some(first) = group.first() else {
            continue;
        };
        // Of a team, the first member with one of the triggers says the order of them all.
        let has_one = |player: &PlayerId| {
            let mut theirs = group.iter().map(|at| &state.pending_triggers[*at].trigger);
            theirs.any(|trigger| trigger.controller == *player)
        };
        let player = turns.iter().copied().find(has_one).unwrap_or(*seat);
        if order_matters(state, &group) {
            let triggers = group
                .iter()
                .map(|at| {
                    let e = &state.pending_triggers[*at];
                    let controller = e.trigger.controller;
                    TriggerEntry {
                        controller: Some(controller).filter(|theirs| *theirs != player),
                        source: e.trigger.source,
                        ability: e.trigger.ability,
                        when: e.words(state),
                        origin: e.trigger.origin,
                        text: e.effect(state),
                        cause: e.cause(state),
                        player: e.player(),
                        amount: Some(e.trigger.cause.amount).filter(|much| *much > 0),
                    }
                })
                .collect();
            return Some(Progress::Decide(Decision {
                player,
                kind: DecisionKind::OrderTriggers(TriggersOptions { triggers }),
            }));
        }
        return Some(Progress::Put(Box::new(Pending::trigger(
            state.pending_triggers[*first].trigger.controller,
            state.pending_triggers[*first].clone(),
        ))));
    }
    None
}

#[cfg(test)]
mod tests {
    //! Goal: the queue puts a player's triggers in the order they chose and marks them ordered, takes one out as it goes on the stack or is removed, groups them by round so what triggers during a sweep waits for the next, asks for an order only for two or more triggers of different sources or abilities, asks one member of a team that shares its turns about the triggers of all its members, the active team first, and refuses what is not a permutation.
    use std::sync::Arc;

    use mtg_cards::CardDefinition;
    use mtg_cards::cost::Cost;
    use mtg_cards::effect::Effect;
    use mtg_cards::keyword::Keyword;
    use mtg_cards::refs::{Ref, Selector, ZoneKind};
    use mtg_cards::trigger::TriggerPattern;
    use mtg_cards::value::Amount;
    use mtg_core::card::CardType;
    use mtg_core::ids::ObjectId;
    use mtg_core::teams::{TeamMode, Teams};
    use rstest::rstest;

    use super::*;
    use crate::fixtures::state;
    use crate::fold::apply_event;
    use crate::snapshot::snapshot;

    const ME: PlayerId = PlayerId(0);
    const FOE: PlayerId = PlayerId(1);

    /// "Whenever this attacks, you gain `life` life."
    fn watching(life: i32) -> Ability {
        Ability::Triggered {
            when: TriggerPattern::Attacks {
                what: Selector::this(),
            },
            intervening_if: None,
            limit: None,
            from: ZoneKind::Battlefield,
            targets: Vec::new(),
            effects: vec![Effect::GainLife {
                who: Ref::You,
                amount: Amount::Fixed(life),
            }],
        }
    }

    /// Seat 0 controls Alpha (two triggered abilities), Beta (one); seat 1 controls Gamma (one).
    fn table() -> GameState {
        let card = |name: &str, abilities: usize| {
            let mut card = CardDefinition::new(name)
                .with_type(CardType::Creature)
                .with_power_toughness(1, 1);
            // The abilities of one card differ, as those of two sources do not need to.
            for life in 1..=abilities {
                card = card.with_rules(watching(i32::try_from(life).unwrap()));
            }
            Arc::new(card)
        };
        state(
            vec![vec![], vec![]],
            vec![
                vec![card("Alpha", 2), card("Beta", 1), same_twice("Delta")],
                vec![card("Gamma", 1)],
            ],
        )
    }

    /// A card with the very same ability printed twice: two instances of one keyword.
    fn same_twice(name: &str) -> Arc<CardDefinition> {
        Arc::new(
            CardDefinition::new(name)
                .with_type(CardType::Creature)
                .with_power_toughness(1, 1)
                .with_rules(watching(1))
                .with_rules(watching(1)),
        )
    }

    fn id(state: &GameState, name: &str) -> ObjectId {
        state
            .objects()
            .find(|o| o.card().name == name)
            .map(crate::object::GameObject::id)
            .unwrap()
    }

    fn trigger_of(state: &GameState, name: &str, ability: usize, subject: PlayerId) -> Triggered {
        let object = state.object(id(state, name)).unwrap();
        Triggered {
            origin: crate::abilities::AbilitySource::default(),
            source: object.reference(),
            ability,
            controller: object.controller(),
            cause: Cause {
                r115_causer: None,
                r121_made: Vec::new(),
                dealers: Vec::new(),
                subjects: vec![crate::choose::Target::Player(subject)],
                snapshots: Vec::new(),
                amount: 0,
                source: None,
                against: None,
                counters: Vec::new(),
                r111_paid: Vec::new(),
                bound: Vec::new(),
                r113_spent_from: Vec::new(),
                event: None,
                ability: None,
            },
            snapshot: snapshot(state, object.id()).unwrap(),
            delayed: None,
        }
    }

    fn queue(state: &mut GameState, triggers: &[(&str, usize)]) {
        for (name, ability) in triggers {
            let t = trigger_of(state, name, *ability, ME);
            fold_triggered(state, &t).unwrap();
        }
    }

    fn waiting(state: &GameState) -> Vec<(String, usize)> {
        state
            .pending_triggers()
            .iter()
            .map(|w| {
                let name = state
                    .object(w.trigger().source.id)
                    .unwrap()
                    .card()
                    .name
                    .clone();
                (name, w.trigger().ability)
            })
            .collect()
    }

    #[test]
    fn a_trigger_joins_the_queue_in_the_order_it_triggered() {
        let mut state = table();
        queue(&mut state, &[("Beta", 0), ("Gamma", 0), ("Alpha", 1)]);
        assert_eq!(
            waiting(&state),
            [
                ("Beta".to_owned(), 0),
                ("Gamma".to_owned(), 0),
                ("Alpha".to_owned(), 1)
            ]
        );
        assert!(state.pending_triggers().iter().all(|w| !w.ordered()));
    }

    #[test]
    fn ordering_puts_only_that_players_triggers_in_the_chosen_order_and_marks_them() {
        let mut state = table();
        queue(
            &mut state,
            &[("Alpha", 0), ("Gamma", 0), ("Beta", 0), ("Alpha", 1)],
        );
        assert_eq!(group(&state, ME), [0, 2, 3]);
        fold_ordered(&mut state, ME, &[2, 0, 1]).unwrap();
        assert_eq!(
            waiting(&state),
            [
                ("Alpha".to_owned(), 1),
                ("Gamma".to_owned(), 0),
                ("Alpha".to_owned(), 0),
                ("Beta".to_owned(), 0)
            ],
            "seat 1's trigger stays where it was; the others fill the places seat 0's held"
        );
        let ordered: Vec<bool> = state
            .pending_triggers()
            .iter()
            .map(|waiting| waiting.ordered())
            .collect();
        assert_eq!(ordered, [true, false, true, true]);
    }

    #[rstest]
    #[case::too_few(&[0, 1])]
    #[case::too_many(&[0, 1, 2, 0])]
    #[case::a_repeat(&[0, 0, 1])]
    #[case::one_that_is_not_there(&[0, 1, 3])]
    fn an_order_that_is_not_a_permutation_does_not_fold(#[case] order: &[usize]) {
        let mut state = table();
        queue(&mut state, &[("Alpha", 0), ("Alpha", 1), ("Beta", 0)]);
        let before = waiting(&state);
        assert!(fold_ordered(&mut state, ME, order).is_err());
        assert_eq!(waiting(&state), before, "a refused order changes nothing");
        assert!(state.pending_triggers().iter().all(|w| !w.ordered()));
    }

    #[test]
    fn a_trigger_leaves_the_queue_as_it_goes_on_the_stack_and_what_triggers_later_waits_for_the_next_round()
     {
        let mut state = table();
        queue(&mut state, &[("Alpha", 0), ("Beta", 0)]);
        let first = state.pending_triggers()[0].trigger().clone();
        let put = crate::abilities::PutOnStack {
            origin: crate::abilities::AbilitySource::default(),
            object: state.next_object(),
            source: first.source,
            snapshot: first.snapshot.clone(),
            ability: first.ability,
            controller: ME,
            choices: crate::choose::Choices::default(),
            cause: Some(first.cause.clone()),
            delayed: None,
        };
        apply_event(&mut state, &Event::AbilityPutOnStack(Box::new(put))).unwrap();
        assert_eq!(waiting(&state), [("Beta".to_owned(), 0)]);
        // A trigger that arrives now is of the next round: it is not in the group of the first.
        let late = trigger_of(&state, "Gamma", 0, ME);
        fold_triggered(&mut state, &late).unwrap();
        assert_eq!(group(&state, ME), [0], "Beta alone");
        assert_eq!(
            group(&state, FOE),
            Vec::<usize>::new(),
            "Gamma waits for its round"
        );
        let beta = state.pending_triggers()[0].trigger().clone();
        fold_removed(
            &mut state,
            beta.source,
            beta.origin,
            beta.ability,
            None,
            &beta.cause,
        )
        .unwrap();
        assert_eq!(group(&state, FOE), [0], "now it is Gamma's round");
        assert!(
            fold_removed(
                &mut state,
                beta.source,
                beta.origin,
                beta.ability,
                None,
                &beta.cause
            )
            .is_err(),
            "it is gone"
        );
    }

    #[rstest]
    #[case::one_trigger(&[("Alpha", 0)], false)]
    #[case::one_source_and_ability_twice(&[("Beta", 0), ("Beta", 0)], false)]
    #[case::two_abilities_of_a_source(&[("Alpha", 0), ("Alpha", 1)], true)]
    #[case::two_instances_of_one_ability_under_two_names(&[("Delta", 0), ("Delta", 1)], false)]
    #[case::two_sources(&[("Alpha", 0), ("Beta", 0)], true)]
    #[case::three_of_which_two_are_alike(&[("Beta", 0), ("Beta", 0), ("Alpha", 0)], true)]
    fn the_order_is_asked_for_only_when_it_can_matter(
        #[case] triggers: &[(&str, usize)],
        #[case] asked: bool,
    ) {
        let mut state = table();
        queue(&mut state, triggers);
        match next(&state) {
            Some(Progress::Decide(decision)) => {
                assert!(asked);
                assert_eq!(decision.player, ME);
                assert!(matches!(decision.kind, DecisionKind::OrderTriggers(_)));
            }
            Some(Progress::Put(_)) => assert!(!asked),
            _ => panic!("the sweep has something to do"),
        }
    }

    /// Four creatures, one under each seat, two teams (seats 0 and 1, seats 2 and 3), and the triggers of `seats` waiting.
    fn teams(mode: TeamMode, seats: &[usize]) -> GameState {
        let names = ["Alpha", "Beta", "Gamma", "Delta"];
        let own = |at: usize| {
            let card = CardDefinition::new(names[at])
                .with_type(CardType::Creature)
                .with_power_toughness(1, 1)
                .with_rules(watching(i32::try_from(at).unwrap() + 1));
            vec![Arc::new(card)]
        };
        let mut state = state(vec![vec![]; 4], (0..4).map(own).collect());
        state.house_rules.teams = Some(Teams::even(mode, 2, 2));
        for seat in seats {
            queue(&mut state, &[(names[*seat], 0)]);
        }
        state
    }

    #[rstest]
    #[case::two_of_a_team(TeamMode::TwoHeadedGiant, &[1, 0], Some((0, vec![Some(1), None])))]
    #[case::only_the_partner_has_some(TeamMode::TwoHeadedGiant, &[1, 1, 2], None)]
    #[case::the_active_team_first(TeamMode::TwoHeadedGiant, &[3, 2, 1, 0], Some((0, vec![Some(1), None])))]
    #[case::the_other_team(TeamMode::TwoHeadedGiant, &[3, 2], Some((2, vec![Some(3), None])))]
    #[case::each_turn_alone(TeamMode::Teams, &[1, 0], None)]
    fn a_team_that_shares_its_turns_orders_its_triggers_together(
        #[case] mode: TeamMode,
        #[case] seats: &[usize],
        #[case] asked: Option<(u64, Vec<Option<u64>>)>,
    ) {
        let state = teams(mode, seats);
        let found = match next(&state).unwrap() {
            Progress::Decide(decision) => {
                let DecisionKind::OrderTriggers(options) = decision.kind else {
                    panic!("an order was expected");
                };
                let whose = options.triggers.iter().map(|entry| entry.controller);
                Some((
                    decision.player.0,
                    whose.map(|seat| seat.map(|seat| seat.0)).collect(),
                ))
            }
            _ => None,
        };
        assert_eq!(found, asked);
    }

    #[rstest]
    #[case::the_whole_team(&[1, 0, 2], [Some(1), Some(0), Some(2)])]
    #[case::as_an_older_log_says_it(&[1, 0], [Some(2), None, Some(0)])]
    fn an_order_of_a_team_may_mix_its_members(
        #[case] order: &[usize],
        #[case] expected: [Option<usize>; 3],
    ) {
        // Waiting: a trigger of seat 0, one of seat 1, another of seat 0.
        let mut state = teams(TeamMode::TwoHeadedGiant, &[0, 1]);
        let later = trigger_of(&state, "Alpha", 0, FOE);
        fold_triggered(&mut state, &later).unwrap();
        let before = state.pending_triggers.clone();
        fold_ordered(&mut state, ME, order).unwrap();
        for (now, from) in state.pending_triggers.iter().zip(expected) {
            assert_eq!(now.ordered, from.is_some());
            assert!(from.is_none_or(|from| now.trigger == before[from].trigger));
        }
    }

    #[test]
    fn once_ordered_a_group_is_not_asked_again_and_goes_on_the_stack_one_by_one() {
        let mut state = table();
        queue(&mut state, &[("Alpha", 0), ("Beta", 0)]);
        fold_ordered(&mut state, ME, &[1, 0]).unwrap();
        let Some(Progress::Put(pending)) = next(&state) else {
            panic!("the first of the group goes on the stack");
        };
        let crate::announce::What::Trigger(first) = pending.what else {
            panic!("a trigger");
        };
        assert_eq!(first.trigger().source.id, id(&state, "Beta"));
    }

    #[test]
    fn triggers_of_the_active_player_come_before_the_others_whatever_the_queue_order() {
        let mut state = table();
        let late = trigger_of(&state, "Alpha", 0, ME);
        let early = trigger_of(&state, "Gamma", 0, ME);
        fold_triggered(&mut state, &early).unwrap();
        fold_triggered(&mut state, &late).unwrap();
        let Some(Progress::Put(pending)) = next(&state) else {
            panic!("a trigger goes on the stack");
        };
        assert_eq!(pending.player, ME, "seat 0 is the active player");
    }

    #[test]
    fn nothing_is_put_on_the_stack_in_the_untap_step_and_a_dead_controllers_trigger_is_dropped() {
        let mut state = table();
        queue(&mut state, &[("Beta", 0)]);
        apply_event(
            &mut state,
            &Event::StepBegan {
                step: crate::turn::Step::Untap,
            },
        )
        .unwrap();
        assert!(
            next(&state).is_none(),
            "nobody has priority in the untap step"
        );
        apply_event(
            &mut state,
            &Event::StepBegan {
                step: crate::turn::Step::Upkeep,
            },
        )
        .unwrap();
        assert!(matches!(next(&state), Some(Progress::Put(_))));
        assert_eq!(gone(&state), []);
        apply_event(
            &mut state,
            &Event::PlayerLost {
                player: ME,
                reason: crate::player::LossReason::Conceded,
            },
        )
        .unwrap();
        assert!(matches!(gone(&state)[..], [Event::TriggerRemoved { .. }]));
    }

    #[rstest]
    #[case::an_entering(
        "Whenever another creature enters, you may gain 1 life.",
        "You may gain 1 life."
    )]
    #[case::a_payment(
        "Whenever another creature you control with power 2 or less enters, you may pay {1}. If you do, draw a card.",
        "You may pay {1}. If you do, draw a card."
    )]
    #[case::a_list_in_the_event(
        "Whenever one or more creatures, planeswalkers, or battles you control are dealt damage, draw a card.",
        "Draw a card."
    )]
    #[case::a_condition_after_the_event(
        "At the beginning of your upkeep, if you control an artifact, scry 1.",
        "If you control an artifact, scry 1."
    )]
    #[case::an_effect_of_two_parts(
        "When Alpha enters, draw a card, and you gain 1 life.",
        "Draw a card, and you gain 1 life."
    )]
    #[case::no_event_to_tell("Draw a card.", "Draw a card.")]
    #[case::nothing_after_the_comma("When Alpha dies, ", "When Alpha dies, ")]
    fn the_effect_of_a_trigger_is_its_text_after_the_event(
        #[case] text: &str,
        #[case] effect: &str,
    ) {
        assert_eq!(without_event(text), effect);
    }

    #[test]
    fn a_name_with_a_comma_does_not_end_the_event() {
        let whole = effect_words(&watching(2), "Alpha", None);
        for name in ["Alpha, the First", "Alpha, Beta, and Gamma"] {
            let words = effect_words(&watching(2), name, None);
            assert_eq!(words, whole.replace("Alpha", name));
        }
    }

    #[test]
    fn the_words_of_a_trigger_name_its_source_and_leave_out_the_event() {
        let words = effect_words(&watching(2), "Alpha", None);
        let whole = mtg_cards::compile::render_ability(&watching(2)).unwrap();
        assert!(!words.is_empty() && !words.starts_with("When"), "{words}");
        assert!(
            words.chars().next().is_some_and(char::is_uppercase),
            "{words}"
        );
        assert!(
            whole.to_lowercase().ends_with(&words.to_lowercase()),
            "{words:?} ends {whole:?}"
        );
        assert!(words.len() < whole.len());
    }

    /// Puts the trigger that waits first for `player` on the stack, and gives its object.
    fn put_next(state: &mut GameState, player: PlayerId) -> ObjectId {
        let at = *group(state, player).first().unwrap();
        let waiting = state.pending_triggers()[at].trigger().clone();
        let object = state.next_object();
        let put = crate::abilities::PutOnStack {
            origin: waiting.origin,
            object,
            source: waiting.source,
            snapshot: waiting.snapshot.clone(),
            ability: waiting.ability,
            controller: player,
            choices: crate::choose::Choices::default(),
            cause: Some(waiting.cause.clone()),
            delayed: None,
        };
        apply_event(state, &Event::AbilityPutOnStack(Box::new(put))).unwrap();
        object
    }

    #[rstest]
    #[case::two(&[("Alpha", 0), ("Beta", 0)])]
    #[case::three(&[("Alpha", 0), ("Alpha", 1), ("Beta", 0)])]
    fn triggers_a_player_puts_on_the_stack_together_are_one_run_that_resolves_last_first(
        #[case] mine: &[(&str, usize)],
    ) {
        let mut state = table();
        queue(&mut state, mine);
        queue(&mut state, &[("Gamma", 0)]);
        let put: Vec<ObjectId> = mine.iter().map(|_| put_next(&mut state, ME)).collect();
        let theirs = put_next(&mut state, FOE);
        let run = state.trigger_run_of(put[0]).unwrap().clone();
        assert_eq!(run.controller(), ME);
        for object in &put {
            assert_eq!(state.trigger_run_of(*object).unwrap().id(), run.id());
        }
        let resolving: Vec<ObjectId> = run.resolving_order().map(|member| member.object).collect();
        let last_first: Vec<ObjectId> = put.iter().rev().copied().collect();
        assert_eq!(resolving, last_first);
        // Another player's triggers are a run of their own.
        let other = state.trigger_run_of(theirs).unwrap();
        assert_eq!(other.controller(), FOE);
        assert_eq!(other.resolving_order().count(), 1);
        // What triggers after a run began is no part of it.
        queue(&mut state, &[("Beta", 0)]);
        let late = put_next(&mut state, ME);
        assert_ne!(state.trigger_run_of(late).unwrap().id(), run.id());
        assert_eq!(
            state
                .trigger_run_of(put[0])
                .unwrap()
                .resolving_order()
                .count(),
            mine.len()
        );
        assert!(state.trigger_run_of(ObjectId(9_999_999)).is_none());
    }

    #[test]
    fn a_cause_is_public_only_while_its_object_lies_face_up_on_the_battlefield_or_the_stack() {
        let state = table();
        let alpha = state.object(id(&state, "Alpha")).unwrap().reference();
        let about = |subjects: Vec<crate::choose::Target>| Cause {
            subjects,
            ..Cause::default()
        };
        assert_eq!(
            public_cause(&state, &about(vec![crate::choose::Target::Object(alpha)])),
            Some(alpha.id)
        );
        // A player is no object, an object that is gone is none, and an older self of the object is not the object.
        assert_eq!(
            public_cause(&state, &about(vec![crate::choose::Target::Player(ME)])),
            None
        );
        let gone = ObjectRef {
            id: ObjectId(9_999_999),
            counter: 0,
        };
        assert_eq!(
            public_cause(&state, &about(vec![crate::choose::Target::Object(gone)])),
            None
        );
        let older = ObjectRef {
            id: alpha.id,
            counter: alpha.counter + 1,
        };
        assert_eq!(
            public_cause(&state, &about(vec![crate::choose::Target::Object(older)])),
            None
        );
        assert_eq!(public_cause(&state, &Cause::default()), None);
    }

    /// A keyword's trigger, whose event or condition no card spells out, still says what it does.
    #[rstest]
    #[case::evoke(Keyword::Evoke(Cost::default()), "Sacrifice Solitude.")]
    fn a_trigger_with_an_unspoken_condition_says_its_effect(
        #[case] keyword: Keyword,
        #[case] expected: &str,
    ) {
        let added = crate::keywords::rules(&keyword).adds_abilities(&keyword);
        let [rules] = added.as_slice() else {
            panic!("one trigger: {added:?}");
        };
        assert_eq!(effect_words(rules, "Solitude", None), expected);
    }

    /// Where no card is known to print it, an ability another permanent gave still says what it does.
    #[test]
    fn a_granted_trigger_says_what_it_does() {
        let rules: Ability = serde_json::from_str(
            r#"{"Triggered":{"when":{"Attacks":{"what":["This"]}},"effects":[{"May":{"effects":[{"Fight":{"what":"This","with":"Granter"}}]}}]}}"#,
        )
        .unwrap();
        assert_eq!(
            effect_words(&rules, "Bear", None),
            "You may: Bear fights the permanent that gave it this ability."
        );
    }

    /// The triggers a keyword adds say what its reminder text says, in the order the keyword adds them.
    #[rstest]
    #[case::cascade(r#""Cascade""#, &["Exile cards from the top of your library until you exile a nonland card with lesser mana value than Bear. You may cast it without paying its mana cost. Put the exiled cards on the bottom of your library in a random order."])]
    #[case::casualty(r#"{"Casualty":3}"#, &["Copy Bear. You may choose new targets for the copy."])]
    #[case::replicate(r#"{"Replicate":"{1}"}"#, &["Copy Bear for each time you paid its replicate cost. You may choose new targets for the copies."])]
    #[case::storm(r#""Storm""#, &["Copy Bear for each spell cast before it this turn. You may choose new targets for the copies."])]
    #[case::demonstrate(r#""Demonstrate""#, &["You may copy Bear. If you do, choose an opponent to also copy it. Players may choose new targets for their copies."])]
    #[case::cipher(r#""Cipher""#, &["Copy the encoded card. You may cast the copy without paying its mana cost."])]
    #[case::cumulative_upkeep(r#"{"CumulativeUpkeep":"{U}"}"#, &["Put an age counter on Bear, then sacrifice it unless you pay its upkeep cost for each age counter on it."])]
    #[case::echo(r#"{"Echo":"{2}{G}"}"#, &["Sacrifice Bear unless you pay {2}{G}."])]
    #[case::recover(r#"{"Recover":"{1}{B}"}"#, &["You may pay {1}{B}. If you do, return Bear from your graveyard to your hand. Otherwise, exile Bear."])]
    #[case::decayed(r#""Decayed""#, &["Sacrifice Bear at end of combat."])]
    #[case::exploit(r#""Exploit""#, &["You may sacrifice a creature."])]
    #[case::fabricate_one(r#"{"Fabricate":1}"#, &["Put a +1/+1 counter on Bear or create a 1/1 colorless Servo artifact creature token."])]
    #[case::fabricate_two(r#"{"Fabricate":2}"#, &["Put two +1/+1 counters on Bear or create two 1/1 colorless Servo artifact creature tokens."])]
    #[case::firebending(r#"{"Macro":{"name":"firebending","amount":3}}"#, &["Add {R}{R}{R}. This mana lasts until end of combat."])]
    #[case::fading(r#"{"Fading":2}"#, &["Remove a fade counter from Bear. If you can't, sacrifice it."])]
    #[case::melee(r#""Melee""#, &["Bear gets +1/+1 until end of turn for each opponent you attacked this combat."])]
    #[case::modular(r#"{"Macro":{"name":"modular","amount":2}}"#, &["You may put a +1/+1 counter on target artifact creature for each +1/+1 counter that was on Bear."])]
    #[case::flanking(r#"{"Macro":{"name":"flanking","amount":0}}"#, &["The blocking creature gets -1/-1 until end of turn."])]
    #[case::rampage(r#"{"Macro":{"name":"rampage","amount":2}}"#, &["Bear gets +2/+2 until end of turn for each creature blocking it beyond the first."])]
    #[case::provoke(r#"{"Macro":{"name":"provoke","amount":0}}"#, &["You may untap target creature defending player controls. If you do, it blocks Bear this combat if able."])]
    #[case::enlist(r#"{"Macro":{"name":"enlist","amount":0}}"#, &["Bear gets +X/+0 until end of turn, where X is the power of the creature you tapped to enlist."])]
    #[case::haunt(r#""Haunt""#, &["Exile Bear haunting target creature."; 2])]
    #[case::hideaway(r#"{"Hideaway":4}"#, &["Look at the top four cards of your library, exile one face down, then put the rest on the bottom in a random order."])]
    #[case::living_weapon(r#""LivingWeapon""#, &["Create a 0/0 black Phyrexian Germ creature token, then attach Bear to it."])]
    #[case::madness(r#"{"Madness":"{U}"}"#, &["You may cast Bear for its madness cost. If you don't, put it into your graveyard."])]
    #[case::miracle(r#"{"Miracle":"{U}"}"#, &["You may cast Bear for its miracle cost."])]
    #[case::mentor(r#""Mentor""#, &["Put a +1/+1 counter on target attacking creature with power less than Bear's power."])]
    #[case::myriad(r#""Myriad""#, &["For each opponent other than defending player, you may create a token that's a copy of Bear that's tapped and attacking that player or a planeswalker they control. Exile the tokens at end of combat."])]
    #[case::offspring(r#"{"Offspring":"{2}"}"#, &["Create a token that's a copy of Bear, except it's 1/1."])]
    #[case::squad(r#"{"Squad":"{2}"}"#, &["Create a token that's a copy of Bear for each time you paid its squad cost."])]
    #[case::persist(r#""Persist""#, &["Return Bear to the battlefield under its owner's control with a -1/-1 counter on it."])]
    #[case::undying(r#""Undying""#, &["Return Bear to the battlefield under its owner's control with a +1/+1 counter on it."])]
    #[case::soulbond(r#""Soulbond""#, &["You may pair Bear with another unpaired creature you control.", "You may pair that creature with Bear."])]
    #[case::suspend(r#"{"Suspend":{"time":5,"cost":"{G}"}}"#, &["Remove a time counter from Bear.", "You may play Bear without paying its mana cost. If you don't, it remains exiled."])]
    fn a_trigger_of_a_keyword_says_its_reminder(#[case] keyword: &str, #[case] expected: &[&str]) {
        let keyword: Keyword = serde_json::from_str(keyword).unwrap();
        let said: Vec<String> = crate::keywords::rules(&keyword)
            .adds_abilities(&keyword)
            .iter()
            .filter(|rules| matches!(rules, Ability::Triggered { .. }))
            .map(|rules| effect_words(rules, "Bear", None))
            .collect();
        assert_eq!(said, expected);
    }
}
