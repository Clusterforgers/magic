//! Resolving a spell or ability: the effect list runs as a journal of steps, each a pure function of state.
//!
//! [`step`] reads the state and the journal and never changes either. It returns the events of one effect
//! (ending with `StepDone`, which moves the position on and clears the journal) or the decision the effect
//! needs; the answer is logged as `ChoiceMade`, joins the journal and the same step runs again to use it, so a
//! step with k decisions runs k + 1 times. State stays the fold of the log, and an engine rebuilt from the log
//! stands at the same step (`docs/cards-dsl.md`, Execution).

mod as_one;
pub mod asked;
pub(crate) mod cle2_passes;
mod clread12_eminence;
mod clread27_still;
pub(crate) mod cls2_new_object;
mod counted;
#[cfg(test)]
mod counted_tests;
mod inline;
mod left;
mod meant;
mod mp5_same_object;
pub(crate) mod prim;
pub(crate) mod r115_continued;
mod r119_01_facts;
mod r285_attacked;
mod r300b_value;
#[cfg(test)]
mod r376_seats_tests;
#[cfg(test)]
mod r376_shares_tests;
mod r7018_would_destroy;
mod share;
mod tree;
mod value;
#[cfg(test)]
mod value_count_tests;
mod value_fill;
#[cfg(test)]
mod value_fill_tests;
#[cfg(test)]
mod value_general;
#[cfg(test)]
mod value_players_where_tests;
#[cfg(test)]
mod value_test_tests;

use std::sync::Arc;

use mtg_cards::ability::Ability;
use mtg_cards::effect::{Destination, Effect};
use mtg_core::ids::{ObjectId, PlayerId};

pub use as_one::{AsOne, Then, as_one};
pub use asked::{
    AskedAt, AskedPart, asked_at, effect_on_card, effects_from, modes_asked, stack_rules,
    step_on_card,
};
pub use counted::amounts_ahead;
pub(crate) use inline::{
    Inline, R114Replaced, mp3_run_triggered, r114_run_bound, r304_run_then_count, run_inline,
    w5d_run_instead,
};
pub use left::LeftToTable;
pub(crate) use left::{given_up, spell_given_up, trigger_given_up};
pub use meant::{Meant, meant, meant_ahead};
pub(crate) use prim::{first_step_done, lower, piles_made};
pub use prim::{may_words, option_words};
pub(crate) use tree::effect_at;
pub use value::{Bindings, ResolveError, Scope};
pub(crate) use value::{CastTargets, Judging, R5520_PAID, zone_kind};

use crate::abilities::{AbilityObject, AbilityRef, effect_controller};
use crate::ability_reader::abilities_of;
use crate::announce::{Granted, Pending};
use crate::choose::{Choice, Target, announced_specs, spec_bases, targets_before};
use crate::decision::Decision;
use crate::error::EngineError;
use crate::events::{Event, ResolutionOutcome};
use crate::flow;
use crate::keywords::{awaken, cipher, epic, gift};
use crate::object::{GameObject, ObjectKind, ObjectRef};
use crate::snapshot::Snapshot;
use crate::state::GameState;
use crate::zones::Zone;

/// The prefix of a bound name in a finished step that removes the name instead: the way a repeat frees what its body bound.
pub(crate) const CLEAR: &str = "~clear:";

/// The prefix of a bound name in a finished step that records the X its payment announced (`~x:3`) instead.
pub(crate) const W6C_PAID_X: &str = "~x:";

/// The prefix of a bound name in a finished step that keeps a number (`~let:<number>:<name>`) for `Amount::Bound` instead.
pub(crate) const LET: &str = "~let:";
/// The prefix of a bound name in a finished step whose kept number becomes the excess damage the step dealt, once the damage
/// is dealt (`~excess:<entries before the step>:<objects, by commas>:<name>`).
pub(crate) const EXCESS: &str = "~excess:";
/// What follows a bound name in the kept number of how many objects the step that bound it moved.
pub(crate) const MOVED: &str = "~moved";

/// The name what a resolution sets up keeps the objects and players under that it dealt damage to (`Pred::DamagedThisWay`).
pub(crate) const DAMAGED_THIS_WAY: &str = "damaged~this way";

/// The bound names that keep the excess damage a step deals to `to` under `name`: `foreseen` where the step runs inside
/// another event, and what is dealt after every replacement and prevention once a resolution folds it (CR 120.10).
pub(crate) fn excess_names(
    resolving: &Resolving,
    to: &[ObjectId],
    foreseen: u32,
    name: &str,
) -> Vec<(String, Vec<Target>)> {
    let to: Vec<String> = to.iter().map(|id| id.0.to_string()).collect();
    let before = resolving.clexc_excess.len();
    vec![
        (format!("{LET}{foreseen}:{name}"), Vec::new()),
        (
            format!("{EXCESS}{before}:{}:{name}", to.join(",")),
            Vec::new(),
        ),
    ]
}

/// The name of the kept number of how many objects the step that bound `name` moved.
pub(crate) fn moved_count(name: &str, moved: usize) -> String {
    format!("{LET}{moved}:{name}{MOVED}")
}

/// The bound name a delayed trigger keeps the objects its creating ability called `Triggering` under (CR 603.7c).
pub(crate) const CARRIED_TRIGGERING: &str = "?triggering";

/// The binding of the players `Ref::TriggeringPlayer` named in the ability that set up this delayed or reflexive one.
pub(crate) const CARRIED_PLAYER: &str = "?triggering_player";
/// The bound name a move onto the battlefield keeps the permanents it put there under, once a name that named their
/// cards follows them: `Ref::Arrived` of that name then still finds them (CR 400.7).
pub(crate) const R4007_ARRIVED: &str = "?arrived";

/// The name that records that `name` named cards before a move onto the battlefield made it follow them: "that card's mana
/// value" is the card's own, "that permanent's" (the name the move itself gave) is the permanent's.
pub(crate) fn named_card(name: &str) -> String {
    format!("?card {name}")
}

/// The bound name a move onto the battlefield keeps the ability's own card under, as the permanent it became: `Ref::This`
/// of the later steps finds it ("return this card to the battlefield, then attach it", CR 400.7j).
pub(crate) const RK2_ITSELF: &str = "?itself";
/// The prefix of a bound name in a finished step that records a chosen value (`~value:<as>` and the value as JSON after
/// a tab) instead: what `Effect::ChooseValue` remembers for the rest of the resolution.
pub(crate) const CHOSEN_VALUE: &str = "~value:";

/// The name a value one of several choosers chose is remembered under: the value of `name` for `player`.
pub(crate) fn r6600_player_value(name: &str, player: PlayerId) -> String {
    format!("{name}@{}", player.0)
}

/// The prefix of the bound name (`~legal:<index>`) under which the first step records the targets of a specification
/// that are legal as the resolution begins: the later steps act on them even after an earlier step made them illegal
/// (CR 608.2b).
pub(crate) const W7D_LEGAL: &str = "~legal:";

/// The position of the first effect: a path of indices into the effect tree.
const START: [usize; 1] = [0];

/// A card a resolution showed to one seat, or to every seat, for as long as the resolution lasts.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Shown {
    /// The seat that may identify the card; every seat when `None`.
    pub to: Option<PlayerId>,
    /// The card as it was when it was shown: a new zone makes it another object (CR 400.7).
    pub card: ObjectRef,
}

/// A spell or ability that is resolving: how far it is, what it bound and the answers waiting to be used.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct Resolving {
    pub(crate) object: ObjectId,
    /// Who controlled the spell as it began to resolve, who still controls its effects once it has moved itself to a
    /// zone where it is its owner's card.
    pub(crate) clw_controller: Option<PlayerId>,
    pub(crate) position: Vec<usize>,
    pub(crate) bindings: Bindings,
    pub(crate) snapshots: Vec<Snapshot>,
    pub(crate) journal: Vec<(PlayerId, Choice)>,
    pub(crate) shown: Vec<Shown>,
    /// The life the resolution has made players lose so far, which "the life lost this way" reads.
    pub(crate) lost: u32,
    /// The coins the resolution has flipped so far, which "double the life stakes with each flip" reads.
    pub(crate) r6702_flips: u32,
    /// The damage the resolution has dealt so far, after prevention, which "the damage dealt this way" reads.
    pub(crate) g10c_dealt: u32,
    /// The same damage by what it was dealt to, which "each player dealt damage this way" reads.
    pub(crate) ce6_dealt: Vec<(Target, u32)>,
    /// The part of that damage beyond lethal by the permanent it was dealt to (CR 120.10), in the order dealt.
    pub(crate) clexc_excess: Vec<(ObjectId, u32)>,
    /// The dice rolled so far in the resolution, in the order logged, which "the result" reads.
    pub(crate) rolled: Vec<u32>,
    /// Who rolled each die of `rolled`, with its result, which "the highest result" among players reads.
    pub(crate) r6601_rollers: Vec<(PlayerId, u32)>,
    /// The permanents the resolution has destroyed so far, as the objects they were, which "destroyed this way" reads.
    pub(crate) destroyed: Vec<ObjectRef>,
    /// The permanents the resolution has exiled so far, as the objects they were, which "exiled this way" reads.
    pub(crate) w14b_exiled: Vec<ObjectRef>,
    /// The permanents the resolution has phased out so far, which "phased out this way" reads.
    pub(crate) w11b_phased: Vec<ObjectRef>,
    /// The X announced as a payment in the resolution was made ("you may pay {X}{R}. If you do"), which the effects after it read.
    pub(crate) w6c_paid_x: Option<u32>,
    /// The numbers `Let` steps fixed, by name, which `Amount::Bound` reads.
    pub(crate) lets: Vec<(String, i64)>,
    /// The zones the resolution has searched so far, by the player who searched, which "if you search your library this way" reads.
    pub(crate) searched: Vec<(PlayerId, Zone)>,
    /// The cards the resolution has found so far, as the objects they were: they are set aside, so a later search of
    /// the same resolution does not find them again while they lie where they were (CR 701.23a).
    pub(crate) found: Vec<ObjectRef>,
    /// The values the resolution has chosen so far, by name, which `ChosenAs` reads.
    pub(crate) chosen: std::collections::BTreeMap<String, crate::object::Chosen>,
    /// The counters the resolution has put so far, by object and kind, which "each counter put this way" reads.
    pub(crate) r110_put: prim::r110_remove_put::R110Counted,
    /// The counters the resolution has removed so far, by object and kind, which "the counters removed this way" reads.
    pub(crate) r110_removed: prim::r110_remove_put::R110Counted,
    /// The steps of replacement effects that reached a spell cast in the middle of the resolution, which run before its
    /// next effect (CR 608.2g).
    pub(crate) r115_continued: Vec<r115_continued::R115Continuation>,
    /// The mana the resolution has spent so far, in the order spent, which "each {B} or {R} spent this way" of a
    /// cumulative upkeep payment reads (CR 702.24a).
    pub(crate) r119_spent: Vec<mtg_core::mana::ManaType>,
    /// Whether the resolution has added mana: only the first mana of a mana ability tells that its source was tapped for it.
    pub(crate) mana_made: bool,
    /// The passes of the repeat under way whose players act at the same time (CR 101.4).
    pub(crate) cle2_passes: cle2_passes::Passes,
}

impl Resolving {
    pub(crate) fn begin(object: ObjectId) -> Self {
        Resolving {
            object,
            clw_controller: None,
            position: START.to_vec(),
            bindings: Bindings::new(),
            snapshots: Vec::new(),
            journal: Vec::new(),
            shown: Vec::new(),
            lost: 0,
            r6702_flips: 0,
            g10c_dealt: 0,
            ce6_dealt: Vec::new(),
            clexc_excess: Vec::new(),
            rolled: Vec::new(),
            r6601_rollers: Vec::new(),
            destroyed: Vec::new(),
            w14b_exiled: Vec::new(),
            w11b_phased: Vec::new(),
            w6c_paid_x: None,
            lets: Vec::new(),
            searched: Vec::new(),
            found: Vec::new(),
            chosen: std::collections::BTreeMap::new(),
            r110_put: Vec::new(),
            r110_removed: Vec::new(),
            r115_continued: Vec::new(),
            r119_spent: Vec::new(),
            mana_made: false,
            cle2_passes: cle2_passes::Passes::default(),
        }
    }

    /// The cards looked at, found or revealed so far in this resolution, and to whom.
    pub fn shown(&self) -> &[Shown] {
        &self.shown
    }

    /// The spell or ability.
    pub const fn object(&self) -> ObjectId {
        self.object
    }

    /// The player who controls what `object`, the spell or ability, does.
    pub(crate) fn controlled_by(&self, object: &GameObject) -> PlayerId {
        self.clw_controller
            .filter(|_| object.zone() != Zone::Stack)
            .unwrap_or_else(|| object.controller())
    }

    /// The path of the effect that runs next: indices into the effect tree.
    pub fn position(&self) -> &[usize] {
        &self.position
    }

    /// What the finished steps bound to names.
    pub const fn bindings(&self) -> &Bindings {
        &self.bindings
    }

    /// Objects the finished steps moved away, as they were.
    pub fn snapshots(&self) -> &[Snapshot] {
        &self.snapshots
    }

    /// The answers given to the step that is running and not yet used by it.
    pub fn journal(&self) -> &[(PlayerId, Choice)] {
        &self.journal
    }
}

/// What one step of a resolution came to.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Progress {
    /// The events of the step, ending with `StepDone`, or the end of the resolution.
    Done(Vec<Event>),
    /// The step needs an answer first.
    Ask(Decision),
    /// The step has a spell cast: its announcement is decided, with no event logged, and the step runs again once the
    /// spell is on the stack or cannot be (CR 608.2g).
    Cast(Cast),
}

/// A cast a resolution has a player make.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Cast {
    /// Who casts it.
    pub player: PlayerId,
    /// The card.
    pub card: ObjectId,
    /// The mana cost is not paid.
    pub free: bool,
    /// The alternative cost it is cast for.
    pub way: Option<mtg_cards::value::CastWay>,
    /// The card is cast transformed.
    pub transformed: bool,
    /// What it is cast for rather than its mana cost.
    pub rather: Option<mtg_cards::cost::Cost>,
    /// What its caster pays in addition to its other costs.
    pub additional: Option<mtg_cards::cost::Cost>,
    /// Which mana may pay for it.
    pub spend_as: mtg_cards::modify::SpendAs,
    /// The faces the spell may be, where the effect limits what it is; any face when absent.
    pub faces: Option<Vec<Option<u8>>>,
}

/// Where a step goes after its effect.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Next {
    /// On to the next effect.
    Sibling,
    /// Into the effects of this branch of the effect (`then`, `paid`, a mode), or past it when it is empty.
    Enter(usize),
    /// The same effect again once the events are folded, for an effect that needs the objects it creates.
    Again,
}

/// What running one effect came to.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Run {
    /// The effect is done: these events are proposed, these names are bound and these objects were moved away.
    Done {
        /// The events the effect proposes; the replacement step sees them before the fold does.
        events: Vec<Event>,
        /// Names the effect binds.
        bound: Vec<(String, Vec<Target>)>,
        /// Objects the effect moved away, as they were.
        snapshots: Vec<Snapshot>,
        /// Where the resolution goes next.
        next: Next,
    },
    /// The effect needs an answer first.
    Ask(Decision),
    /// The effect has a spell cast; the step runs again once it is on the stack (`Progress::Cast`).
    Cast(Cast),
}

impl Run {
    /// An effect that is done and binds nothing.
    pub const fn events(events: Vec<Event>) -> Run {
        Run::Done {
            events,
            bound: Vec::new(),
            snapshots: Vec::new(),
            next: Next::Sibling,
        }
    }
}

/// What an effect may read while it runs.
#[derive(Debug, Clone)]
pub struct Cx<'a> {
    pub(crate) scope: Scope<'a>,
    pub(crate) resolving: &'a Resolving,
}

impl Cx<'_> {
    /// The game.
    pub fn state(&self) -> &GameState {
        self.scope.state
    }

    /// The player who controls the spell or ability.
    pub const fn controller(&self) -> PlayerId {
        self.scope.controller
    }

    /// How many times `amount` tells an effect to do its thing, none when it is negative; refused when a game has no room
    /// for as many (`bound`).
    pub(crate) fn times(&self, amount: &mtg_cards::value::Amount) -> Result<usize, ResolveError> {
        let times = usize::try_from(self.scope.amount(amount)?.max(0)).unwrap_or(usize::MAX);
        Ok(crate::bound::at_once(times)?)
    }

    /// The answers given to this step so far.
    pub fn journal(&self) -> &[(PlayerId, Choice)] {
        &self.resolving.journal
    }
}

/// The `Spell` ability of `id` with its address: what the card does as an instant or sorcery.
pub(crate) fn spell_ability(state: &GameState, id: ObjectId) -> Option<(AbilityRef, Arc<Ability>)> {
    let (address, rules) = abilities_of(state, id)
        .into_iter()
        .find(|(_, rules)| matches!(**rules, Ability::Spell { .. }))?;
    // A spell cast for its cleave cost reads without the bracketed words (CR 702.148).
    let rules = state
        .object(id)
        .and_then(|object| crate::keywords::cleave::cleaved(state, id, object.choices().way))
        .unwrap_or(rules);
    // Awaken adds a target and effects to the spell ability of its card, and so do the cards spliced onto the spell.
    let rules = match state.object(id) {
        Some(card) => crate::keywords::splice::with_spliced(
            state,
            awaken::awakened(card, rules),
            card.choices().spliced(),
        ),
        None => rules,
    };
    let rules = crate::text_change::cls2_of_spell(state, id, rules);
    Some((address, rules))
}

/// What says the targets of the spell `id` are: its `Spell` ability, or for a permanent spell that targets (an Aura,
/// a bestowed or a mutating creature spell) rules with that one target and no effects (CR 303.4a, 702.103b, 702.140a).
pub(crate) fn spell_target_rules(state: &GameState, id: ObjectId) -> Option<Arc<Ability>> {
    let object = state.object(id)?;
    // In the order the targets were announced: a mutating spell, an Aura spell, then the text of the spell.
    let spec = if object.choices().way == Some(mtg_cards::value::CastWay::Mutate) {
        Some(crate::merged::target_spec())
    } else {
        crate::attach::spell_target(state, id)
    };
    match spec {
        Some(spec) => Some(Arc::new(Ability::Spell {
            targets: vec![spec],
            effects: Vec::new(),
        })),
        None => spell_ability(state, id).map(|(_, rules)| rules),
    }
}

/// The rules a stack object runs: those of the ability it is, or the `Spell` ability of its card.
pub(crate) fn rules_of(state: &GameState, object: &GameObject) -> Option<Arc<Ability>> {
    match object.ability() {
        Some(ability) => Some(ability.shared_rules()),
        None => spell_ability(state, object.id()).map(|(_, rules)| {
            epic::with_epic(object, cipher::encoded(object, gift::before(object, rules)))
        }),
    }
}

/// The steps right after the one under way in its own list that happen together with it; `None` when it happens together
/// with one before it already.
pub(crate) fn ce8_joined(
    state: &GameState,
    resolving: &Resolving,
    step: &Effect,
    joins: fn(&Effect, &Effect) -> bool,
) -> Option<Vec<Effect>> {
    let alone = Some(Vec::new());
    if resolving.r115_continuing() {
        return alone;
    }
    let Some(object) = state.object(resolving.object) else {
        return alone;
    };
    let Some(rules) = rules_of(state, object) else {
        return alone;
    };
    let chosen = &object.choices().modes;
    let Some((before, later)) = tree::ce8_beside(rules.effects(), chosen, &resolving.position)
    else {
        return alone;
    };
    tree::ce8_group(before, step, later, joins)
}

/// Whether `position` of the resolution under way is inside a `Together` batch, whose events are detected as one after
/// the last (CR 603.2c).
pub(crate) fn together_at(state: &GameState, position: &[usize]) -> bool {
    let Some(object) = state
        .resolving()
        .filter(|resolving| !resolving.r115_continuing())
        .and_then(|resolving| state.object(resolving.object))
    else {
        return false;
    };
    rules_of(state, object).is_some_and(|rules| {
        tree::inside_together(rules.effects(), &object.choices().modes, position)
    })
}

/// The batches the events of the step under way are: cards exiled "until" one matches leave the library one at a time
/// (CR 701.57a, 702.85a), so what triggers on one or more cards being exiled triggers for each, and creatures that connive
/// or explore together do it one at a time, each with its own cards (CR 701.44d, the Change of Plans ruling); any other
/// step is one.
pub(crate) fn rul5_one_by_one(state: &GameState, events: Vec<Event>) -> Vec<Vec<Event>> {
    let exiled = |event: &Event| {
        matches!(
            event,
            Event::ZoneChanged {
                from: Zone::Library(_),
                to: Zone::Exile,
                ..
            }
        )
    };
    let connives = |event: &Event| matches!(event, Event::Connived { .. } | Event::Explored { .. });
    let several = |one: &dyn Fn(&Event) -> bool| events.iter().filter(|event| one(event)).nth(1);
    if !state.watches() {
        return vec![events];
    }
    if several(&connives).is_some() && !together_open(state) {
        return batches_from(events, connives);
    }
    if several(&exiled).is_none() {
        return vec![events];
    }
    let until = state.resolving().is_some_and(|resolving| {
        let position = resolving.position();
        state.object(resolving.object).is_some_and(|object| {
            rules_of(state, object).is_some_and(|rules| {
                let chosen = &object.choices().modes;
                matches!(
                    tree::effect_at(rules.effects(), chosen, position),
                    Some(Effect::ExileUntil { .. })
                ) && !tree::inside_together(rules.effects(), chosen, position)
            })
        })
    });
    if !until {
        return vec![events];
    }
    batches_from(events, exiled)
}

/// The events cut before each one that `starts` a batch, but the first.
fn batches_from(events: Vec<Event>, starts: impl Fn(&Event) -> bool) -> Vec<Vec<Event>> {
    let mut batches: Vec<Vec<Event>> = vec![Vec::new()];
    let mut begun = false;
    for event in events {
        if starts(&event) && std::mem::replace(&mut begun, true) {
            batches.push(Vec::new());
        }
        if let Some(batch) = batches.last_mut() {
            batch.push(event);
        }
    }
    batches
}

/// Whether the resolution stands inside a `Together` batch.
pub(crate) fn together_open(state: &GameState) -> bool {
    state
        .resolving()
        .is_some_and(|resolving| together_at(state, resolving.position()))
}

/// Whether resolving the object runs effects; a permanent spell, or a card whose text is left to the table, does not.
pub(crate) fn runs_effects(state: &GameState, object: &GameObject) -> bool {
    rules_of(state, object).is_some()
}

fn scope_of<'a>(
    state: &'a GameState,
    object: &'a GameObject,
    resolving: &'a Resolving,
    rules: &'a Ability,
) -> Scope<'a> {
    let ability = object.ability();
    let mut snapshots: Vec<&Snapshot> = resolving.snapshots.iter().collect();
    snapshots.extend(object.choices().cost_shots());
    snapshots.extend(object.choices().convokers_left());
    if let Some(ability) = ability {
        snapshots.push(ability.snapshot());
        snapshots.extend(ability.cause().iter().flat_map(|c| c.snapshots.iter()));
        snapshots.extend(&ability.attached);
        snapshots.extend(ability.host_then.as_deref());
    }
    // A modal ability announced the targets of the modes it chose, one mode after the other; inside a mode
    // `Target(0)` is that mode's first.
    let chosen = &object.choices().modes;
    let target_base = tree::mode_at(rules.effects(), chosen, &resolving.position)
        .map_or(0, |ordinal| targets_before(rules, chosen, ordinal));
    Scope {
        state,
        controller: resolving.controlled_by(object),
        source: ability.map_or_else(|| object.reference(), AbilityObject::source),
        choices: object.choices(),
        specs: announced_specs(rules, chosen),
        spec_bases: spec_bases(rules, chosen),
        target_base,
        bindings: &resolving.bindings,
        snapshots,
        departed: &resolving.snapshots,
        host_then: ability.and_then(|a| Some(a.host_then.as_ref()?.reference())),
        cause: ability.and_then(|a| a.cause()),
        layered: None,
        casting: None,
        cast_x: None,
        cast_targets: None,
        as_spell: None,
        affected: None,
        candidate: std::cell::Cell::new(None),
        chooser: std::cell::Cell::new(None),
        asker: None,
        r114_permitted: None,
        caused: None,
        ce6_land_played: None,
        granter: ability.and_then(|a| a.origin().granter()),
        granter_player: ability.and_then(|a| effect_controller(state, a.origin())),
        r6097_colorless: None,
        as_was: false,
        inline: None,
        entering: None,
        r614_enters: None,
        r118_by: crate::choose::r118_kind_of(Some(rules)),
        noted: None,
        cle3_mana: None,
    }
}

/// The counters the move under way gives a card that enters as a permanent of some kind (`r122_typed_counters`), each with
/// whether `arrived` is one in `after`, the game with it on the battlefield. None outside such a move.
pub(crate) fn clp_typed_counters(
    state: &GameState,
    after: &GameState,
    arrived: ObjectRef,
) -> Vec<(mtg_cards::value::CounterKind, i32, bool)> {
    let found = || {
        let resolving = state.resolving()?;
        let object = state.object(resolving.object)?;
        let rules = rules_of(state, object)?;
        let Effect::Move {
            to:
                Destination::R6502BattlefieldAs {
                    r122_typed_counters: typed,
                    ..
                },
            ..
        } = tree::effect_at(
            rules.effects(),
            &object.choices().modes,
            resolving.position(),
        )?
        else {
            return None;
        };
        let scope = scope_of(state, object, resolving, &rules);
        let judged = Scope {
            state: after,
            ..scope.clone()
        };
        let each = typed.iter().filter_map(|(filter, kind, count)| {
            let count = i32::try_from(scope.amount(count).ok()?).ok()?;
            let matches = judged.selects(filter, arrived).ok()?;
            (count > 0).then(|| (kind.clone(), count, matches))
        });
        Some(each.collect())
    };
    found().unwrap_or_default()
}

/// The objects `named` stands for in the resolution under way, which a payment asked for by it speaks of ("you may exile
/// it"): what caused the trigger, what an earlier step named, the card its source became. `None` outside a resolution.
pub(crate) fn clread16_named_now(
    state: &GameState,
    named: &mtg_cards::refs::Ref,
) -> Option<Vec<ObjectRef>> {
    let resolving = state.resolving()?;
    let object = state.object(resolving.object)?;
    let rules = rules_of(state, object)?;
    scope_of(state, object, resolving, &rules)
        .objects(named)
        .ok()
}

/// Whether each target the spell or ability `id` chose is legal now, one list for each target specification in the
/// order of its chosen targets: the check it makes as it resolves (CR 608.2b). Empty while it chose none.
pub fn targets_legal(state: &GameState, id: ObjectId) -> Vec<Vec<bool>> {
    let Some(object) = state.object(id) else {
        return Vec::new();
    };
    let targets = &object.choices().targets;
    if targets.is_empty() {
        return Vec::new();
    }
    // An Aura spell targets the object or player it will enchant (CR 303.4a), which `spell_host` checks.
    if crate::attach::is_aura_spell(state, id) && !object.bestowed() {
        let legal = crate::attach::spell_host(state, id).is_some();
        return targets.iter().map(|set| vec![legal; set.len()]).collect();
    }
    let Some(rules) = rules_of(state, object) else {
        return targets
            .iter()
            .map(|set| set.iter().map(|t| still_there(state, *t)).collect())
            .collect();
    };
    let resolving = Resolving::begin(id);
    scope_of(state, object, &resolving, &rules).targets_legal()
}

/// Whether a target is still the object it was when chosen (CR 400.7), or a player still in the game.
pub(crate) fn still_there(state: &GameState, target: Target) -> bool {
    match target {
        Target::Player(player) => state.is_alive(player),
        Target::Object(object) => state
            .object(object.id)
            .is_some_and(|now| now.reference() == object),
    }
}

/// The words of the conditions of `effects` when every effect is an `If` with nothing otherwise and each condition is
/// false in the scope: nothing changes between them, so the ability does nothing. `None` when any effect does more or
/// any condition holds or cannot be read here ("if you do" reads an earlier effect).
fn all_failed(scope: &Scope<'_>, effects: &[Effect]) -> Option<Vec<String>> {
    if effects.is_empty() {
        return None;
    }
    let mut words = Vec::new();
    for effect in effects {
        let Effect::If {
            condition,
            otherwise,
            ..
        } = effect
        else {
            return None;
        };
        if !otherwise.is_empty()
            || reads_performed(condition)
            || scope.holds(condition).unwrap_or(true)
        {
            return None;
        }
        words.extend(mtg_cards::compile::condition_text(condition));
    }
    Some(words)
}

/// Whether the condition reads "if you do", which only the resolution in progress can answer.
fn reads_performed(condition: &mtg_cards::value::Condition) -> bool {
    use mtg_cards::value::Condition;
    match condition {
        Condition::Performed => true,
        Condition::Not(inner) => reads_performed(inner),
        Condition::All(items) | Condition::Any(items) => items.iter().any(reads_performed),
        _ => false,
    }
}

/// The events that end a resolution that did what it says.
fn finish(state: &GameState, object: &GameObject) -> Vec<Event> {
    let mut events = vec![Event::ResolutionEnded {
        object: object.id(),
        outcome: ResolutionOutcome::Resolved,
    }];
    if object.kind() == ObjectKind::Ability {
        return events;
    }
    if object.zone() == Zone::Stack {
        events.extend(crate::stack::resolved(state, object.id()));
    } else {
        // A spell that left the stack by its own effect (cipher exiles it encoded) is not moved again; the active player
        // gets priority as after any resolution.
        events.extend(rul6_priority_after(state));
    }
    events
}

/// The active player gets priority after a resolution, but not when it ended the turn: nobody does in the cleanup step
/// that follows unless something triggers (CR 514.3, 724.1d).
fn rul6_priority_after(state: &GameState) -> Option<Event> {
    if state.turn().ending {
        return None;
    }
    state
        .turn_order_from(state.turn().active())
        .first()
        .map(|player| Event::PriorityGranted { player: *player })
}

/// Runs the next step of the resolution in progress.
pub fn step(state: &GameState) -> Result<Progress, EngineError> {
    step_with(state, prim::run)
}

/// [`step`] with the interpreter's primitives replaced by `run`, so the journal can be tried on effects that ask.
fn step_with(
    state: &GameState,
    run: impl Fn(&Cx<'_>, &Effect) -> Result<Run, ResolveError>,
) -> Result<Progress, EngineError> {
    let resolving = state
        .resolving()
        .ok_or_else(|| EngineError::Resolution("nothing is resolving".into()))?;
    let Some(object) = state.object(resolving.object) else {
        // A copy of a spell that its own effect moved ("Exile Teferi's Protection") ceased to exist with that move
        // (CR 111.7, 707.10a): its resolution is over, and the active player gets priority as after any resolution.
        return if state.has_ceased(resolving.object) {
            let mut events = vec![Event::ResolutionEnded {
                object: resolving.object,
                outcome: ResolutionOutcome::Resolved,
            }];
            events.extend(rul6_priority_after(state));
            Ok(Progress::Done(events))
        } else {
            Err(EngineError::Resolution(format!(
                "{:?} is not in the game",
                resolving.object
            )))
        };
    };
    if !state.is_alive(object.controller()) {
        return Ok(Progress::Done(vec![Event::ResolutionEnded {
            object: object.id(),
            outcome: ResolutionOutcome::Countered,
        }]));
    }
    // The steps of a replacement that reached a cast in the middle of the resolution run before its next effect.
    if let Some(progress) = r115_continued::r115_step(state, resolving, &run) {
        return progress.map_err(Into::into);
    }
    let Some(rules) = rules_of(state, object) else {
        return Ok(Progress::Done(finish(state, object)));
    };
    // A rules error of a card on a player's read leaves the ability to the table; any other card's stops the game.
    run_step(state, resolving, object, &rules, run).or_else(|error| {
        left::left_to_table(state, object, &rules, &error)
            .map(Progress::Done)
            .ok_or_else(|| error.into())
    })
}

/// Whether no step of the resolution has bound a name yet: the names a delayed ability starts with are its setup's.
fn unbound(resolving: &Resolving, object: &GameObject) -> bool {
    let carried = object
        .ability()
        .map(crate::abilities::AbilityObject::bindings);
    resolving
        .bindings
        .iter()
        .all(|(name, bound)| carried.and_then(|names| names.get(name)) == Some(bound))
}

/// The step of `rules`, the rules of `object`, at which `resolving` stands.
#[allow(clippy::too_many_lines)]
fn run_step(
    state: &GameState,
    resolving: &Resolving,
    object: &GameObject,
    rules: &Ability,
    run: impl Fn(&Cx<'_>, &Effect) -> Result<Run, ResolveError>,
) -> Result<Progress, ResolveError> {
    let scope = scope_of(state, object, resolving, rules);
    // CR 603.4: a triggered ability whose "if" is no longer true as it resolves does nothing. It is checked as the
    // resolution begins: a first step that runs again once its events are folded (`Next::Again`) has bound its names
    // and is not checked again.
    if resolving.position == START
        && unbound(resolving, object)
        && let Ability::Triggered {
            intervening_if: Some(condition),
            ..
        } = rules
        && !clread27_still::holds(&scope, condition)?
    {
        return Ok(Progress::Done(vec![Event::ResolutionEnded {
            object: object.id(),
            outcome: ResolutionOutcome::Lapsed,
        }]));
    }
    if resolving.position == START
        && unbound(resolving, object)
        && clread12_eminence::lapsed(state, object, rules)
    {
        return Ok(Progress::Done(vec![Event::ResolutionEnded {
            object: object.id(),
            outcome: ResolutionOutcome::Lapsed,
        }]));
    }
    // "Do this only once each turn": once it was done this turn, the ability does nothing.
    if resolving.position == START
        && let Ability::Triggered {
            limit: Some(limit @ mtg_cards::ability::Limit::OncePerTurnDone),
            ..
        } = rules
        && let Some(ability) = object.ability()
        && state.limit_spent(*limit, ability.source(), ability.origin(), ability.index())
    {
        return Ok(Progress::Done(finish(state, object)));
    }
    // A triggered ability that is nothing but conditions, each false as it begins, does nothing, and the log says why.
    if resolving.position == START
        && unbound(resolving, object)
        && let Ability::Triggered { effects, .. } = rules
        && let Some(conditions) = all_failed(&scope, effects)
    {
        let mut events = vec![Event::ConditionsFailed {
            object: object.id(),
            conditions,
        }];
        events.extend(finish(state, object));
        return Ok(Progress::Done(events));
    }
    // CR 702.131a: an instant or sorcery spell with ascend gives the blessing before any of its effects.
    if resolving.position == START
        && let Some(blessing) = crate::citys_blessing::on_resolving(state, object)
    {
        return Ok(Progress::Done(vec![blessing]));
    }
    // CR 608.2b: a spell or ability whose targets have all become illegal does nothing at all.
    // A first step that was answered already began the resolution: a card it cast left its zone, and the spell or ability
    // goes on (CR 608.2g).
    // A first step that runs again (`Next::Again`) has bound its names: it began the resolution, and the rerun goes on
    // even though the target it moved is a new object now (CR 400.7).
    // "This ability still resolves if its target becomes illegal": the steps run and find the target gone.
    let still = rules
        .effects()
        .iter()
        .any(|effect| matches!(effect, Effect::StillResolves));
    if resolving.position == START
        && resolving.journal.is_empty()
        && unbound(resolving, object)
        && !still
        && scope.all_targets_illegal()
    {
        return Ok(Progress::Done(vec![Event::ResolutionEnded {
            object: object.id(),
            outcome: ResolutionOutcome::Fizzled,
        }]));
    }
    if let Some(progress) = cle2_passes::step(state, object, rules, &run)? {
        return Ok(progress);
    }
    let effects = rules.effects();
    let chosen = &object.choices().modes;
    let Some(effect) = tree::effect_at(effects, chosen, &resolving.position) else {
        return Ok(Progress::Done(finish(state, object)));
    };
    let legal = scope.w7d_legal_at_start(resolving.position == START);
    let noted = std::cell::RefCell::new(Vec::new());
    let cx = Cx {
        scope: scope.noting(&noted),
        resolving,
    };
    let ran = run(&cx, effect)?;
    if let Some(waits) = cle2_passes::park(&cx, effects, chosen, effect, &ran) {
        return Ok(waits);
    }
    match ran {
        Run::Ask(decision) => Ok(Progress::Ask(decision)),
        Run::Cast(cast) => Ok(Progress::Cast(cast)),
        Run::Done {
            events,
            bound,
            snapshots,
            next,
        } => {
            let mut events = events;
            // A step that moved its targets onto the battlefield binds them again as the permanents that arrived.
            let legal: Vec<_> = legal
                .into_iter()
                .filter(|(name, _)| bound.iter().all(|(bound_name, _)| bound_name != name))
                .collect();
            let mut bound = [bound, legal].concat();
            let position = tree::after(effects, chosen, &resolving.position, next);
            // CR 700.2d: a mode chosen again runs again; the names it binds are cleared for the new run.
            if let Some(mode) = tree::later_mode_begun(effects, chosen, &position) {
                bound.extend(
                    mtg_cards::effect::bound_names(mode)
                        .into_iter()
                        .map(|name| (format!("{CLEAR}{name}"), Vec::new())),
                );
            }
            // What a permanent exiles it remembers as exiled with it (CR 607.2a), whichever effect exiled it.
            if let Some(remembered) = crate::memory::exiled_by(cx.scope.source, &events, state) {
                // An ability it has from elsewhere is linked to its own pair alone (CR 607.5).
                let origin = crate::ce6_linked::of_stack(state, cx.resolving.object);
                events.extend(crate::ce6_linked::apart(origin, &remembered));
                events.push(remembered);
            }
            events.push(Event::StepDone {
                position,
                bound,
                snapshots,
                amounts: counted::named(state, cx.scope.source, noted.take()),
                branch: counted::branch(&cx, effect),
            });
            Ok(Progress::Done(events))
        }
    }
}

/// The next move of the engine while something resolves.
pub(crate) fn next(state: &GameState) -> flow::Progress {
    match step(state) {
        Ok(Progress::Done(events)) => flow::Progress::Events(events),
        Ok(Progress::Ask(decision)) => flow::Progress::Decide(decision),
        Ok(Progress::Cast(Cast {
            player,
            card,
            free,
            way,
            transformed,
            rather,
            additional,
            spend_as,
            faces,
        })) => flow::Progress::Put(Box::new(Pending::during_resolution(
            player,
            card,
            Granted {
                free,
                way,
                transformed,
                rather,
                additional,
                spend_as,
                faces,
            },
        ))),
        Err(error) => flow::Progress::Fail(error),
    }
}

#[cfg(test)]
mod tests {
    //! Goal: a step with k questions runs k + 1 times, each answer is logged and joins the journal until the step is done, and the log of the whole resolution replays to the state it was played to, mid-resolution included.
    use std::cell::Cell;
    use std::sync::Arc;

    use mtg_cards::CardDefinition;
    use mtg_cards::ability::Timing;
    use mtg_cards::cost::Cost;
    use mtg_cards::refs::{Ref, ZoneKind};
    use mtg_cards::value::Amount;
    use mtg_core::card::CardType;
    use rstest::rstest;

    use super::*;
    use crate::abilities::PutOnStack;
    use crate::choose::{Choices, YesNoOptions};
    use crate::decision::DecisionKind;
    use crate::engine::replay;
    use crate::fixtures::{setup, state};
    use crate::fold::apply_event;
    use crate::snapshot::snapshot;
    use crate::zones::Zone;

    fn gain(amount: i32) -> Effect {
        Effect::GainLife {
            who: Ref::You,
            amount: Amount::Fixed(amount),
        }
    }

    /// An artifact with a free ability of three steps: gain 1 life, gain 2 life, gain 4 life.
    fn totem() -> Arc<CardDefinition> {
        Arc::new(
            CardDefinition::new("Totem")
                .with_type(CardType::Artifact)
                .with_rules(Ability::Activated {
                    cost: Cost(Vec::new()),
                    timing: Timing::Instant,
                    condition: None,
                    limit: None,
                    by: mtg_cards::ability::Activators::Controller,
                    from: ZoneKind::Battlefield,
                    uncopiable: false,
                    targets: Vec::new(),
                    effects: vec![gain(1), gain(2), gain(4)],
                }),
        )
    }

    fn start() -> GameState {
        state(vec![vec![], vec![]], vec![vec![totem()], vec![]])
    }

    /// The events that put the totem's ability on the stack and begin resolving it.
    fn begin(state: &GameState) -> Vec<Event> {
        let source = state.zone(Zone::Battlefield)[0];
        let object = state.object(source).unwrap();
        let ability = state.next_object();
        vec![
            Event::AbilityPutOnStack(Box::new(PutOnStack {
                origin: crate::abilities::AbilitySource::default(),
                object: ability,
                source: object.reference(),
                snapshot: snapshot(state, source).unwrap(),
                ability: 0,
                controller: PlayerId(0),
                choices: Choices::default(),
                cause: None,
                delayed: None,
            })),
            Event::ResolutionBegan { object: ability },
        ]
    }

    /// Plays the resolution to its end, answering `answer` when the second step asks, and returns the log, the
    /// state, how many questions were asked and how many times the second step ran.
    fn play(answer: bool) -> (Vec<Event>, GameState, u32, u32) {
        let mut game = start();
        let mut log = begin(&game);
        for event in &log {
            apply_event(&mut game, event).unwrap();
        }
        let (asked, ran) = (Cell::new(0), Cell::new(0));
        let runner = |cx: &Cx<'_>, effect: &Effect| {
            if cx.resolving.position() != [1] {
                return prim::run(cx, effect);
            }
            ran.set(ran.get() + 1);
            match cx.journal() {
                [] => Ok(Run::Ask(Decision {
                    player: cx.controller(),
                    kind: DecisionKind::YesNo(YesNoOptions::new(cx.scope.source.id, "")),
                })),
                [(_, Choice::YesNo(yes))] => Ok(Run::events(if *yes {
                    vec![Event::LifeGained {
                        player: cx.controller(),
                        amount: 2,
                    }]
                } else {
                    Vec::new()
                })),
                other => Err(ResolveError::Invalid(format!(
                    "unexpected journal {other:?}"
                ))),
            }
        };
        loop {
            let events = match step_with(&game, runner).unwrap() {
                Progress::Done(events) => events,
                Progress::Ask(decision) => {
                    asked.set(asked.get() + 1);
                    assert_eq!(game.resolving().unwrap().journal(), []);
                    vec![Event::ChoiceMade {
                        player: decision.player,
                        choice: Choice::YesNo(answer),
                    }]
                }
                Progress::Cast(cast) => panic!("nothing was to be cast: {cast:?}"),
            };
            for event in &events {
                apply_event(&mut game, event).unwrap();
            }
            log.extend(events);
            if game.resolving().is_none() {
                break;
            }
        }
        (log, game, asked.get(), ran.get())
    }

    #[rstest]
    #[case::yes(true, 27)]
    #[case::no(false, 25)]
    fn a_question_runs_its_step_twice_and_the_answer_is_used_once(
        #[case] answer: bool,
        #[case] life: i32,
    ) {
        let (log, game, asked, ran) = play(answer);
        assert_eq!((asked, ran), (1, 2), "one question, so the step runs twice");
        assert_eq!(game.player(PlayerId(0)).unwrap().life(), life);
        let answers = log
            .iter()
            .filter(|e| matches!(e, Event::ChoiceMade { .. }))
            .count();
        assert_eq!(answers, 1, "the answer is logged");
        let ability = ObjectId(game.next_object().get() - 1);
        assert!(
            game.object(ability).is_none(),
            "the ability has ceased to exist"
        );
        assert_eq!(game.stack(), []);
    }

    #[test]
    fn the_journal_holds_the_answer_until_the_step_is_done() {
        let (log, ..) = play(true);
        let mut game = start();
        let mut at_answer = None;
        let mut steps = 0;
        for event in &log {
            apply_event(&mut game, event).unwrap();
            match event {
                Event::ChoiceMade { .. } => {
                    at_answer = Some(game.resolving().unwrap().journal().len());
                }
                Event::StepDone { position, .. } if position == &[2] => {
                    let resolving = game.resolving().unwrap();
                    assert_eq!(resolving.journal(), []);
                    assert_eq!(resolving.position(), [2]);
                    steps += 1;
                }
                _ => {}
            }
        }
        assert_eq!((at_answer, steps), (Some(1), 1));
    }

    #[rstest]
    #[case::before_the_ability_is_put_on_the_stack(0)]
    #[case::when_it_begins_to_resolve(2)]
    #[case::after_the_first_step(4)]
    #[case::at_the_question_answered(5)]
    #[case::after_the_second_step(7)]
    #[case::at_the_end(100)]
    fn the_log_replays_to_the_state_it_was_played_to_at_every_point(#[case] cut: usize) {
        let (log, ..) = play(true);
        let cut = cut.min(log.len());
        let replayed = replay(
            &setup(vec![vec![], vec![]], vec![vec![totem()], vec![]]),
            &log[..cut],
        )
        .unwrap();
        let mut played = start();
        for event in &log[..cut] {
            apply_event(&mut played, event).unwrap();
        }
        assert_eq!(replayed.state_hash(), played.state_hash());
        assert_eq!(replayed.resolving(), played.resolving());
    }
}
