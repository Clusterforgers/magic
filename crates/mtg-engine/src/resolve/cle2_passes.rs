//! "Each player ..." as one action (CR 101.4): the players of a repeat choose in the order it names them, then all of
//! them act at the same time. A pass that comes to a step that acts waits there with its answers; once every pass waits or
//! is done, the waiting steps happen as one event, each judged by the state before them, and the passes go on from there
//! to their next action, which they do together again. Actions that take the same card of a library follow each other.
//! Mana is paid as each player chooses to. A villainous choice is made and done by one player before the next faces it
//! (CR 701.55c), and so is a copy of a spell put on the stack. A body that casts spells, flips coins or rolls dice stays one player after
//! another, and so does a repeat inside a process done until something holds; in one done a number of times each time is a
//! repeat of its own. What is attached or moved for each of several permanents is chosen for all of them first as well.

use std::cell::RefCell;

use mtg_cards::ability::Ability;
use mtg_cards::cost::CostItem;
use mtg_cards::effect::{Effect, branches};
use mtg_cards::refs::{Pred, Ref};
use mtg_core::ids::{ObjectId, PlayerId};

use super::prim::left_name;
use super::{Bindings, CLEAR, Cx, Progress, ResolveError, Resolving, Run, counted, scope_of, tree};
use crate::choose::{Choice, Target};
use crate::events::Event;
use crate::object::{Chosen, GameObject};
use crate::state::GameState;
use crate::zones::Zone;

/// The bound name of the step that leaves a pass waiting at its action.
const PARK: &str = "~pass:park";
/// The prefix of the bound name, before the amount, that keeps with a waiting pass the player who pays life by its action.
const LIFE: &str = "~pass:life:";
/// The prefix of the bound name, before the place of the pass, of the step a pass did together with the others.
const ACTED: &str = "~pass:acted:";
/// The prefix of the bound name, before the place of the pass, of the step that goes on with a pass.
const RESUME: &str = "~pass:resume:";
/// The bound name of the step that ends the repeat.
const END: &str = "~pass:end";

/// One pass of a repeat over players: where it stands, what it bound and the answers its action waits with.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
struct Pass {
    position: Vec<usize>,
    bindings: Bindings,
    lets: Vec<(String, i64)>,
    chosen: std::collections::BTreeMap<String, Chosen>,
    journal: Vec<(PlayerId, Choice)>,
    /// Its action is chosen and waits for the other players.
    ready: bool,
}

/// The passes of the repeat under way that have come to an action.
#[derive(Debug, Clone, Default, PartialEq, Eq, Hash)]
pub(crate) struct Passes {
    all: Vec<Pass>,
    /// The pass that runs, once it goes on after an action.
    running: Option<usize>,
}

/// The repeat over players who act at the same time whose body holds `position`, with its own position; the start of a
/// next pass belongs to it as well.
fn repeat_of<'a>(
    effects: &'a [Effect],
    chosen: &[usize],
    position: &[usize],
) -> Option<(Vec<usize>, &'a Effect)> {
    for end in (1..position.len()).step_by(2) {
        let at = position.get(..end)?;
        let effect = tree::effect_at(effects, chosen, at)?;
        match effect {
            // A process done a number of times starts its repeat anew each time; one done until something holds does not.
            Effect::RepeatWhile { times: None, .. } => return None,
            Effect::RepeatEach { .. } => {
                return acts_together(effect).then(|| (at.to_vec(), effect));
            }
            _ => {}
        }
    }
    None
}

/// Whether the players of the repeat act at the same time: a repeat over a group of players whose body only does things
/// players can do at once.
pub(crate) fn acts_together(effect: &Effect) -> bool {
    let Effect::RepeatEach {
        over,
        bind,
        effects,
    } = effect
    else {
        return false;
    };
    let each_player = players(over)
        && effects
            .iter()
            .all(|step| at_once(step) && !one_player_again(step, bind));
    each_player || ce8_each_thing(effect) || pays_for_each(effect)
}

/// Whether the repeat has the controller or owner of each of several permanents pay life for it or have something done
/// ("for each creature, its controller sacrifices it unless they pay X life"): every player chooses for all of theirs in
/// turn order, then all of it happens at once (CR 101.4).
fn pays_for_each(effect: &Effect) -> bool {
    let Effect::RepeatEach {
        over,
        bind,
        effects,
    } = effect
    else {
        return false;
    };
    let its_player = |who: &Ref| {
        matches!(who, Ref::ControllerOf(of) | Ref::OwnerOf(of)
            if matches!(&**of, Ref::Bound(name) if name == bind))
    };
    matches!(over, Ref::Each(_) | Ref::Bound(_))
        && !effects.is_empty()
        && effects.iter().all(|step| {
            matches!(step, Effect::Pay { who, cost, .. }
                if its_player(who)
                    && !cost.0.is_empty()
                    && cost.0.iter().all(|item| matches!(item, CostItem::PayLife(_))))
                && branches(step).into_iter().flatten().all(acts)
        })
}

/// Whether the repeat attaches or moves counters for each of several permanents, which all happen at once after every
/// choice is made ("for each of those tokens, you may attach an Equipment you control to it").
fn ce8_each_thing(effect: &Effect) -> bool {
    fn moves(step: &Effect) -> bool {
        matches!(step, Effect::Attach { .. } | Effect::MoveCounters { .. })
            || matches!(step, Effect::May { .. }) && branches(step).into_iter().flatten().any(moves)
    }
    fn chooses_or_moves(step: &Effect) -> bool {
        match step {
            Effect::May { .. } => branches(step).into_iter().flatten().all(chooses_or_moves),
            Effect::Choose { .. } | Effect::ChooseValue { .. } => true,
            _ => moves(step),
        }
    }
    let Effect::RepeatEach { over, effects, .. } = effect else {
        return false;
    };
    matches!(over, Ref::Each(_) | Ref::Bound(_))
        && effects.iter().all(chooses_or_moves)
        && effects.iter().any(moves)
}

/// Whether the step has one player search or choose from cards of their own again and again, once for each player of the
/// repeat ("for each opponent who does, return a creature card from your graveyard"): each pass sees what the one before
/// it took.
fn one_player_again(step: &Effect, each: &str) -> bool {
    match step {
        Effect::Search { who, .. } => !matches!(who, Ref::Bound(name) if name == each),
        Effect::Choose {
            who: Ref::You,
            from: Ref::Each(pool),
            ..
        } => pool.0.iter().any(|filter| {
            matches!(
                filter,
                Pred::OwnedBy(Ref::You) | Pred::ControlledBy(Ref::You)
            )
        }),
        _ => branches(step)
            .into_iter()
            .flatten()
            .any(|inner| one_player_again(inner, each)),
    }
}

/// Whether the reference can be a group of players; a name is one when it holds players (`names_player`).
fn players(over: &Ref) -> bool {
    matches!(
        over,
        Ref::EachPlayer
            | Ref::Opponents
            | Ref::OtherPlayers
            | Ref::OpponentsOf(_)
            | Ref::PlayersWhere { .. }
            | Ref::Bound(_)
    )
}

/// Whether the step is one that players can do at once with the others.
fn at_once(step: &Effect) -> bool {
    if acts(step) || chooses(step) {
        return true;
    }
    matches!(
        step,
        Effect::If { .. } | Effect::May { .. } | Effect::OneOf { .. } | Effect::Pay { .. }
    ) && branches(step).into_iter().flatten().all(at_once)
}

/// Whether the step is a choice or a look, which each player makes in their turn, before anyone acts.
const fn chooses(step: &Effect) -> bool {
    matches!(
        step,
        Effect::Choose { .. }
            | Effect::ChooseValue { .. }
            | Effect::ChooseAtRandom { .. }
            | Effect::Bind { .. }
            | Effect::Let { .. }
            | Effect::Reveal { .. }
            | Effect::LookAtTop { .. }
            | Effect::Search { .. }
            | Effect::Remember { .. }
            | Effect::RememberValue { .. }
    )
}

/// Whether the step does something to the game that all the players do at the same time.
fn acts(step: &Effect) -> bool {
    match step {
        Effect::Sacrifice { .. }
        | Effect::SacrificeUpTo { .. }
        | Effect::Destroy { .. }
        | Effect::Exile { .. }
        | Effect::Move { .. }
        | Effect::Discard { .. }
        | Effect::Draw { .. }
        | Effect::Mill { .. }
        | Effect::Scry { .. }
        | Effect::Shuffle { .. }
        | Effect::LoseLife { .. }
        | Effect::GainLife { .. }
        | Effect::DealDamage { .. }
        | Effect::CreateToken { .. }
        | Effect::PutCounters { .. }
        | Effect::RemoveCounters { .. }
        | Effect::MoveCounters { .. }
        | Effect::Attach { .. }
        | Effect::Tap { .. }
        | Effect::Untap { .. }
        | Effect::Goad { .. }
        | Effect::EndGoad { .. }
        | Effect::Continuous { .. }
        | Effect::ExileTop { .. }
        | Effect::ExileUntil { .. }
        | Effect::RevealUntil { .. }
        | Effect::SetLife { .. }
        | Effect::Rule { .. }
        | Effect::DelayedTrigger { .. }
        | Effect::Reflexive { .. }
        | Effect::Performed { .. } => true,
        // A payment in mana is made as it is announced (CR 601.2g), so the players pay it one after another.
        Effect::Pay { cost, .. } => !cost.0.is_empty() && cost.0.iter().all(paid_without_mana),
        _ => false,
    }
}

/// Whether the part of a cost is paid with cards, permanents or life.
fn paid_without_mana(item: &CostItem) -> bool {
    match item {
        CostItem::Discard { .. } | CostItem::Sacrifice { .. } | CostItem::PayLife(_) => true,
        CostItem::OneOf(ways) => ways.iter().all(|way| way.0.iter().all(paid_without_mana)),
        _ => false,
    }
}

/// Whether the name of the pass under way holds a player.
fn names_player(bindings: &Bindings, repeat: &Effect) -> bool {
    let Effect::RepeatEach { bind, .. } = repeat else {
        return false;
    };
    matches!(
        bindings.get(bind).map(Vec::as_slice),
        Some([Target::Player(_)])
    )
}

/// The passes still to begin.
fn left<'a>(bindings: &'a Bindings, repeat: &Effect) -> &'a [Target] {
    let Effect::RepeatEach { bind, .. } = repeat else {
        return &[];
    };
    bindings.get(&left_name(bind)).map_or(&[], Vec::as_slice)
}

/// A finished step at `position` with the names it bound.
fn step_done(position: Vec<usize>, bound: Vec<(String, Vec<Target>)>) -> Event {
    Event::StepDone {
        position,
        bound,
        snapshots: Vec::new(),
        amounts: Vec::new(),
        branch: None,
    }
}

/// The step a pass waits with, for the effect that ran at the position of `cx` and came to `ran`: its answers stay with
/// the pass and the next pass begins. `None` for a step that goes on: one outside such a repeat, one that asks or chooses,
/// a payment that is not made, and every step of a repeat with one player.
pub(super) fn park(
    cx: &Cx<'_>,
    effects: &[Effect],
    chosen: &[usize],
    effect: &Effect,
    ran: &Run,
) -> Option<Progress> {
    let resolving = cx.resolving;
    let Run::Done { events, .. } = ran else {
        return None;
    };
    if !acts(effect) || matches!(effect, Effect::Pay { .. }) && events.is_empty() {
        return None;
    }
    let (at, repeat) = repeat_of(effects, chosen, &resolving.position)?;
    let alone =
        resolving.cle2_passes.all.is_empty() && left(&resolving.bindings, repeat).is_empty();
    let of_things = ce8_each_thing(repeat) || pays_for_each(repeat);
    if alone || !names_player(&resolving.bindings, repeat) && !of_things {
        return None;
    }
    let mut bound = vec![(PARK.to_owned(), Vec::new())];
    if pays_for_each(repeat) {
        bound.extend(events.iter().filter_map(|event| match event {
            Event::LifePaid { player, amount, .. } => {
                Some((format!("{LIFE}{amount}"), vec![Target::Player(*player)]))
            }
            _ => None,
        }));
    }
    Some(Progress::Done(vec![step_done(
        [at.as_slice(), &[tree::NEXT_PASS]].concat(),
        bound,
    )]))
}

/// What happens at the start of a next pass once no player is left to choose: the pass that goes on after its last
/// action, else the waiting actions of all the passes as one event, else the end of the repeat. `None` while passes are
/// still to begin, and where no pass waits.
pub(super) fn step(
    state: &GameState,
    object: &GameObject,
    rules: &Ability,
    run: &impl Fn(&Cx<'_>, &Effect) -> Result<Run, ResolveError>,
) -> Result<Option<Progress>, ResolveError> {
    let Some(resolving) = state.resolving() else {
        return Ok(None);
    };
    let passes = &resolving.cle2_passes;
    let position = &resolving.position;
    if passes.all.is_empty() || !tree::is_next_pass(position) {
        return Ok(None);
    }
    let effects = rules.effects();
    let chosen = &object.choices().modes;
    let Some((at, repeat)) = repeat_of(effects, chosen, position) else {
        return Ok(None);
    };
    if !left(&resolving.bindings, repeat).is_empty() {
        return Ok(None);
    }
    let cleared = cleared(resolving, &at, repeat);
    let going = passes
        .all
        .iter()
        .position(|pass| !pass.ready && !tree::is_next_pass(&pass.position));
    if let Some(place) = going {
        return Ok(Some(resume(resolving, place, cleared)));
    }
    if passes.all.iter().any(|pass| pass.ready) {
        return act(state, object, rules, (&cleared, position), run).map(Some);
    }
    Ok(Some(Progress::Done(vec![step_done(
        position.clone(),
        vec![(END.to_owned(), Vec::new())],
    )])))
}

impl Passes {
    /// What the passes that wait for their action chose under `name`.
    pub(crate) fn ce8_chosen(&self, name: &str) -> Vec<Target> {
        self.all
            .iter()
            .filter(|pass| pass.ready)
            .filter_map(|pass| pass.bindings.get(name))
            .flatten()
            .copied()
            .collect()
    }

    /// The life `player` chose to pay by the actions that wait: a player cannot pay more life than they have (CR 119.4).
    pub(crate) fn life_promised(&self, player: PlayerId) -> u32 {
        let waiting = self.all.iter().filter(|pass| pass.ready);
        waiting
            .flat_map(|pass| &pass.bindings)
            .filter(|(_, who)| who.contains(&Target::Player(player)))
            .filter_map(|(name, _)| name.strip_prefix(LIFE)?.parse::<u32>().ok())
            .fold(0, u32::saturating_add)
    }

    /// Forgets the life the waiting actions pay, for the moment they happen: each was held against the others when it was
    /// chosen.
    fn forget_promises(&mut self) {
        for pass in &mut self.all {
            pass.bindings.retain(|name, _| !name.starts_with(LIFE));
        }
    }
}

/// The names that free what the last pass bound, before another goes on.
fn cleared(resolving: &Resolving, at: &[usize], repeat: &Effect) -> Vec<(String, Vec<Target>)> {
    let Effect::RepeatEach { bind, effects, .. } = repeat else {
        return Vec::new();
    };
    super::prim::pass_names(&resolving.bindings, at, effects, std::slice::from_ref(bind))
}

/// The step that goes on with the pass at `place`.
fn resume(resolving: &Resolving, place: usize, mut bound: Vec<(String, Vec<Target>)>) -> Progress {
    let position = resolving
        .cle2_passes
        .all
        .get(place)
        .map_or_else(Vec::new, |pass| pass.position.clone());
    bound.push((format!("{RESUME}{place}"), Vec::new()));
    Progress::Done(vec![step_done(position, bound)])
}

/// The waiting actions as one event: each runs in the state before any of them, with the names and answers of its pass.
/// A pass whose action asks again (a player changed the game by hand meanwhile) is gone on with instead.
fn act(
    state: &GameState,
    object: &GameObject,
    rules: &Ability,
    (cleared, next_pass): (&[(String, Vec<Target>)], &[usize]),
    run: &impl Fn(&Cx<'_>, &Effect) -> Result<Run, ResolveError>,
) -> Result<Progress, ResolveError> {
    let Some(resolving) = state.resolving() else {
        return Err(ResolveError::Invalid("nothing is resolving".into()));
    };
    let effects = rules.effects();
    let chosen = &object.choices().modes;
    let mut happened: Vec<Event> = Vec::new();
    let mut steps = Vec::new();
    let mut tokens = 0;
    let mut taken: Vec<ObjectId> = Vec::new();
    for (place, pass) in resolving.cle2_passes.all.iter().enumerate() {
        if !pass.ready {
            continue;
        }
        let mut at = resolving.clone();
        for (name, _) in cleared {
            if let Some(name) = name.strip_prefix(CLEAR) {
                at.bindings.remove(name);
            }
        }
        pass.take_up(&mut at);
        at.journal.clone_from(&pass.journal);
        at.cle2_passes.forget_promises();
        let effect = tree::effect_at(effects, chosen, &at.position)
            .ok_or_else(|| ResolveError::Invalid("a pass waits at no step".into()))?;
        let noted = RefCell::new(Vec::new());
        let mut scope = scope_of(state, object, &at, rules).noting(&noted);
        // The numbers and values of the pass, not those of the resolution the last pass left.
        scope.inline = Some(&at);
        let cx = Cx {
            scope,
            resolving: &at,
        };
        let Run::Done {
            mut events,
            mut bound,
            snapshots,
            next,
        } = run(&cx, effect)?
        else {
            return Ok(resume(resolving, place, cleared.to_vec()));
        };
        // "You draw a card" for two of the players is two cards (CR 121.2): the second pass waits for the library the
        // first one leaves.
        if events
            .iter()
            .filter_map(from_library)
            .any(|card| taken.contains(&card))
        {
            continue;
        }
        taken.extend(events.iter().filter_map(from_library));
        tokens = own_tokens(state, &mut events, &mut bound, tokens);
        if let Some(remembered) = crate::memory::exiled_by(cx.scope.source, &events, state) {
            let origin = crate::ce6_linked::of_stack(state, cx.resolving.object);
            events.extend(crate::ce6_linked::apart(origin, &remembered));
            events.push(remembered);
        }
        bound.push((format!("{ACTED}{place}"), Vec::new()));
        steps.push(Event::StepDone {
            position: tree::after(effects, chosen, &at.position, next),
            bound,
            snapshots,
            amounts: counted::named(state, cx.scope.source, noted.take()),
            branch: counted::branch(&cx, effect),
        });
        // Two players may have chosen the same object, which moves, taps or untaps once.
        events.retain(|event| !(once(event) && happened.iter().any(|done| same(done, event))));
        happened.extend(events);
    }
    happened.extend(steps);
    happened.push(step_done(next_pass.to_vec(), Vec::new()));
    Ok(Progress::Done(happened))
}

/// The card the event takes out of a library.
const fn from_library(event: &Event) -> Option<ObjectId> {
    match event {
        Event::CardDrawn { object, .. }
        | Event::ZoneChanged {
            object,
            from: Zone::Library(_),
            ..
        } => Some(*object),
        _ => None,
    }
}

/// Whether the event happens to its object once, however many players chose it.
const fn once(event: &Event) -> bool {
    matches!(
        event,
        Event::ZoneChanged { .. } | Event::PermanentTapped { .. } | Event::PermanentUntapped { .. }
    )
}

/// Whether both events do the same to one object.
fn same(done: &Event, event: &Event) -> bool {
    match (done, event) {
        (Event::ZoneChanged { object: a, .. }, Event::ZoneChanged { object: b, .. }) => a == b,
        _ => done == event,
    }
}

/// Gives the tokens a pass makes ids after the `before` tokens the passes before it make, in its events and its names;
/// how many the passes make so far.
fn own_tokens(
    state: &GameState,
    events: &mut [Event],
    bound: &mut [(String, Vec<Target>)],
    before: u64,
) -> u64 {
    let first = state.next_object().get();
    let moved = |id: ObjectId| {
        if id.get() >= first {
            ObjectId(id.get() + before)
        } else {
            id
        }
    };
    let mut made = 0;
    for event in events.iter_mut() {
        if let Event::TokenCreated(token) = event {
            token.object = moved(token.object);
            made += 1;
        }
    }
    if made > 0 && before > 0 {
        for target in bound.iter_mut().flat_map(|(_, named)| named) {
            if let Target::Object(object) = target {
                object.id = moved(object.id);
            }
        }
    }
    before + made
}

impl Pass {
    /// Puts the names, numbers, values and place of the pass over those of the resolution, freed of the last pass's.
    fn take_up(&self, resolving: &mut Resolving) {
        for (name, targets) in &self.bindings {
            resolving
                .bindings
                .entry(name.clone())
                .or_insert_with(|| targets.clone());
        }
        for (name, value) in &self.lets {
            resolving.lets.retain(|(old, _)| old != name);
            resolving.lets.push((name.clone(), *value));
        }
        resolving.chosen.extend(
            self.chosen
                .iter()
                .map(|(name, value)| (name.clone(), value.clone())),
        );
        resolving.position.clone_from(&self.position);
    }
}

/// Folds a finished step of a pass that waits, acted or goes on; whether it was one. Every other step is folded as usual
/// (`ran`), and one that brings the pass under way to its end leaves it done.
pub(crate) fn fold_step(
    resolving: &mut Resolving,
    position: &[usize],
    bound: &[(String, Vec<Target>)],
    snapshots: &[crate::snapshot::Snapshot],
) -> Result<bool, String> {
    let names = |mark: &str| bound.iter().find_map(|(name, _)| name.strip_prefix(mark));
    let place = |text: &str| {
        text.parse::<usize>()
            .map_err(|_| format!("`{text}` is no place of a pass"))
    };
    if names(PARK).is_some() {
        let mut pass = Pass {
            position: std::mem::replace(&mut resolving.position, position.to_vec()),
            bindings: resolving.bindings.clone(),
            lets: resolving.lets.clone(),
            chosen: resolving.chosen.clone(),
            journal: std::mem::take(&mut resolving.journal),
            ready: true,
        };
        let promised = bound.iter().filter(|(name, _)| name.starts_with(LIFE));
        pass.bindings.extend(promised.cloned());
        let passes = &mut resolving.cle2_passes;
        match passes.running.take().and_then(|at| passes.all.get_mut(at)) {
            Some(running) => *running = pass,
            None => passes.all.push(pass),
        }
        return Ok(true);
    }
    if names(END).is_some() {
        resolving.cle2_passes = Passes::default();
        return Ok(true);
    }
    if let Some(at) = names(ACTED) {
        let at = place(at)?;
        let pass = resolving
            .cle2_passes
            .all
            .get(at)
            .cloned()
            .ok_or_else(|| format!("no pass {at} acts"))?;
        // The names of the step are folded over those of the pass alone.
        let mut own = Resolving::begin(resolving.object);
        own.bindings = pass.bindings;
        own.bindings.retain(|name, _| !name.starts_with(LIFE));
        own.lets = pass.lets;
        own.chosen = pass.chosen;
        let bound: Vec<_> = bound
            .iter()
            .filter(|(name, _)| !name.starts_with(ACTED))
            .cloned()
            .collect();
        crate::fold::step_done(&mut own, position, &bound, snapshots)?;
        resolving.snapshots.append(&mut own.snapshots);
        if let Some(pass) = resolving.cle2_passes.all.get_mut(at) {
            *pass = Pass {
                position: own.position,
                bindings: own.bindings,
                lets: own.lets,
                chosen: own.chosen,
                journal: Vec::new(),
                ready: false,
            };
        }
        return Ok(true);
    }
    if let Some(at) = names(RESUME) {
        let at = place(at)?;
        for (name, _) in bound {
            if let Some(name) = name.strip_prefix(CLEAR) {
                resolving.bindings.remove(name);
            }
        }
        let Some(pass) = resolving.cle2_passes.all.get(at).cloned() else {
            return Err(format!("no pass {at} goes on"));
        };
        pass.take_up(resolving);
        resolving.journal.clear();
        resolving.cle2_passes.running = Some(at);
        if let Some(pass) = resolving.cle2_passes.all.get_mut(at) {
            pass.ready = false;
        }
        return Ok(true);
    }
    let passes = &mut resolving.cle2_passes;
    if tree::is_next_pass(position)
        && let Some(at) = passes.running.take()
        && let Some(pass) = passes.all.get_mut(at)
    {
        pass.position = position.to_vec();
    }
    Ok(false)
}

#[cfg(test)]
mod tests {
    //! Goal: the passes of a repeat are one batch when it runs over a group of players and its body does what players can do at once, however many steps it has; a repeat over objects or one player, a body that rolls dice and a search the controller makes for each player stay in sequence.
    use rstest::rstest;

    use super::*;

    #[rstest]
    #[case::all_creatures(
        "\"EachPlayer\"",
        r#"{"Sacrifice":{"who":{"Bound":"p"},"filter":[]}}"#,
        true
    )]
    #[case::opponents(
        "\"Opponents\"",
        r#"{"LoseLife":{"who":{"Bound":"p"},"amount":1}}"#,
        true
    )]
    #[case::a_choice_and_a_move(
        "\"EachPlayer\"",
        r#"{"Choose":{"who":{"Bound":"p"},"from":{"Each":[]},"as":"c"}},{"Move":{"what":{"Bound":"c"},"to":"Hand"}}"#,
        true
    )]
    #[case::either_of_two(
        "\"EachPlayer\"",
        r#"{"If":{"condition":"Performed","then":[{"Sacrifice":{"filter":[]}}],"otherwise":[{"Sacrifice":{"filter":[]}}]}}"#,
        true
    )]
    #[case::two_sacrifices(
        "\"EachPlayer\"",
        r#"{"Sacrifice":{"filter":[]}},{"Sacrifice":{"filter":[]}}"#,
        true
    )]
    #[case::one_player("\"You\"", r#"{"Sacrifice":{"filter":[]}}"#, false)]
    #[case::objects("{\"Each\":[]}", r#"{"Destroy":{"what":{"Bound":"p"}}}"#, false)]
    #[case::a_payment(
        "\"EachPlayer\"",
        r#"{"Pay":{"who":{"Bound":"p"},"cost":[{"PayLife":1}],"unpaid":[{"Sacrifice":{"filter":[]}}]}}"#,
        true
    )]
    #[case::each_searches_their_own(
        "\"EachPlayer\"",
        r#"{"Search":{"who":{"Bound":"p"},"filter":[],"count":{"min":0,"max":1},"as":"c"}}"#,
        true
    )]
    #[case::one_searches_for_each(
        "\"Opponents\"",
        r#"{"Search":{"filter":[],"count":{"min":0,"max":1},"as":"c"}}"#,
        false
    )]
    #[case::a_top_card(
        "\"EachPlayer\"",
        r#"{"ExileTop":{"who":{"Bound":"p"},"as":"c"}},{"SetLife":{"who":{"Bound":"p"},"amount":1}}"#,
        true
    )]
    #[case::an_equipment_for_each_token(
        "{\"Bound\":\"tokens\"}",
        r#"{"May":{"effects":[{"Choose":{"from":{"Each":[]},"as":"c"}},{"Attach":{"what":{"Bound":"c"},"to":{"Bound":"p"}}}]}}"#,
        true
    )]
    #[case::counters_of_each(
        "{\"Each\":[]}",
        r#"{"MoveCounters":{"from":{"Bound":"p"},"to":"This"}}"#,
        true
    )]
    #[case::a_choice_that_moves_nothing(
        "{\"Each\":[]}",
        r#"{"Choose":{"from":{"Each":[]},"as":"c"}}"#,
        false
    )]
    #[case::attached_and_destroyed(
        "{\"Each\":[]}",
        r#"{"Attach":{"what":{"Bound":"p"},"to":"This"}},{"Destroy":{"what":{"Bound":"p"}}}"#,
        false
    )]
    #[case::mana(
        "\"EachPlayer\"",
        r#"{"Pay":{"who":{"Bound":"p"},"cost":[{"Mana":"{2}"}]}}"#,
        true
    )]
    #[case::a_card_at_random_of_each(
        "\"Opponents\"",
        r#"{"ChooseAtRandom":{"from":{"Each":[{"In":"Graveyard"},{"OwnedBy":{"Bound":"p"}}]},"as":"c"}},{"Exile":{"what":{"Bound":"c"}}}"#,
        true
    )]
    #[case::exiled_until_one_is_found(
        "\"Opponents\"",
        r#"{"ExileUntil":{"who":{"Bound":"p"},"filter":[{"Type":"Instant"}],"as":"c","exiled_as":"e"}}"#,
        true
    )]
    // A villainous choice is made and done by one player before the next faces it (CR 701.55c).
    #[case::a_villainous_choice(
        "\"Opponents\"",
        r#"{"VillainousChoice":{"who":{"Bound":"p"},"first":[{"Draw":{}}],"second":[{"Discard":{"who":{"Bound":"p"}}}]}}"#,
        false
    )]
    // Each player puts their copy on the stack before the next decides (ruling of Tempt with Mayhem).
    #[case::a_copy_of_a_spell(
        "\"Opponents\"",
        r#"{"CopySpell":{"what":"Triggering","who":{"Bound":"p"}}}"#,
        false
    )]
    #[case::a_roll("\"EachPlayer\"", r#"{"RollDice":{"sides":6,"results":[]}}"#, false)]
    fn a_repeat_over_players_that_act_at_once_is_a_batch(
        #[case] over: &str,
        #[case] body: &str,
        #[case] together: bool,
    ) {
        let effect: Effect = serde_json::from_str(&format!(
            r#"{{"RepeatEach":{{"over":{over},"as":"p","effects":[{body}]}}}}"#
        ))
        .unwrap();
        assert_eq!(acts_together(&effect), together);
    }
}
