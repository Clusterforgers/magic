//! Which events the layers of a state cannot read. A pass over the layers reads whatever its effects name, so an event
//! drops its result when an effect of the state reads something the event writes: whose turn and which step it is, what
//! is tapped, the combat, the cards outside the battlefield, what happened before. An effect that applies without a
//! condition to permanents picked by what they are reads none of these; a step that begins, a permanent that taps, an
//! attack or a card drawn changes nothing of the permanents themselves.
//!
//! An event that changes some permanents alone (one dies, arrives, takes a counter or an effect) leaves what the layers make
//! of all others while no effect reads one permanent for another ([`Reads::BOARD`]) and none of those changed has a static
//! ability that applies to others. The next reading then works out the changed ones by themselves ([`patched`]): the pass
//! runs over them and the permanents whose static abilities reach others.
//!
//! A permanent whose static abilities change it alone and read no other permanent (a Lhurgoyf) is a reader of its own
//! ([`Standing::own`]): an event that writes what it reads changes it too, and the others stand.
//!
//! A card in another zone that an effect changes is held with the size its own characteristic-defining ability gives it, so
//! what that counts is read too ([`shown_elsewhere`]).
//!
//! What is not listed here reads everything: a new kind of effect, amount or selector works the layers out anew until
//! its reads are named. A debug build works every kept result out again and compares.

use std::collections::BTreeSet;
use std::sync::Arc;

use mtg_cards::ability::Ability;
use mtg_cards::keyword::Keyword;
use mtg_cards::modify::Modification as Mod;
use mtg_cards::refs::{Pred, Ref, Selector as Wanted, ZoneKind};
use mtg_cards::value::{Amount, Condition, CounterKind};
use mtg_core::card::CardType;
use mtg_core::ids::ObjectId;

use super::{Applied, Held, Ids, Layers};
use crate::abilities::Grant;
use crate::ability_reader::{added_by, printed, rules_of_every_face};
use crate::by_id::ById;
use crate::card_facts::{beyond_the_battlefield, may_apply_elsewhere, may_define};
use crate::choose::Target;
use crate::combat::DamageTarget;
use crate::counters::CountersChanged;
use crate::effects::{ContinuousEffect, Duration, Modification, Selector};
use crate::events::Event;
use crate::object::{GameObject, ObjectKind};
use crate::state::GameState;
use crate::zones::Zone;

/// What the static abilities of the permanents of a state read besides the permanents they change.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct Standing {
    /// What those read that change more than their source or read other permanents.
    shared: Reads,
    /// Each other permanent that reads something, with what it reads, in id order.
    own: Vec<(ObjectId, Reads)>,
    /// The permanents whose static abilities change cards outside the battlefield, in id order.
    beyond: Vec<ObjectId>,
}

impl Standing {
    /// What `state` reads now that `changed` have changed, or come or gone, since this was so.
    pub(super) fn after(&self, state: &GameState, changed: &[ObjectId]) -> Standing {
        let mut now = of_these(state, changed);
        now.shared = now.shared.or(self.shared);
        let changed = Ids::of(changed);
        let others = self.own.iter().filter(|(id, _)| !changed.has(*id));
        now.own.extend(others.copied());
        now.own.sort_unstable_by_key(|(id, _)| *id);
        let others = self.beyond.iter().filter(|id| !changed.has(**id));
        now.beyond.extend(others);
        now.beyond.sort_unstable();
        now
    }
}

/// What an event leaves of what is kept with the layers.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum Left {
    /// Nothing: some effect may read what the event changes.
    Nothing,
    /// What the layers make of every permanent but those changed.
    Except {
        /// The objects the event changes.
        changed: Vec<ObjectId>,
        /// Whether an ability of one of them read something for others ([`Standing::shared`]), so what the rest read is not
        /// known.
        read: bool,
        /// Whether the lists of objects hold for all others.
        lists: bool,
    },
    /// What the layers make of the permanents, while an object changed zones or came to be.
    Layers,
    /// That and the lists of objects made from it.
    LayersAndLists,
}

/// What the effects of a state read besides the permanents themselves, or an event writes of it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) struct Reads(u16);

impl Reads {
    const NONE: Reads = Reads(0);
    /// Whose turn it is and its step.
    const TURN: Reads = Reads(1);
    /// Which permanents are tapped.
    const TAPPED: Reads = Reads(1 << 1);
    /// What attacks and blocks what.
    const COMBAT: Reads = Reads(1 << 2);
    /// The cards outside the battlefield but those on the stack and in graveyards.
    const CARDS: Reads = Reads(1 << 3);
    /// What happened before.
    const PAST: Reads = Reads(1 << 4);
    /// The life of a player.
    const LIFE: Reads = Reads(1 << 5);
    /// The objects on the stack.
    const STACK: Reads = Reads(1 << 6);
    /// The cards in graveyards.
    const GRAVES: Reads = Reads(1 << 7);
    /// Other permanents than the one it changes and the source: how many there are, what one of them is.
    const BOARD: Reads = Reads(1 << 8);
    /// How many artifacts there are, where a size counts them by their type and controller alone ([`of_size`]).
    const ARTIFACTS: Reads = Reads(1 << 9);
    /// How many creatures, in the same way.
    const CREATURES: Reads = Reads(1 << 10);
    /// How many enchantments, in the same way.
    const ENCHANTMENTS: Reads = Reads(1 << 11);
    /// How many lands, in the same way.
    const LANDS: Reads = Reads(1 << 12);
    /// How many permanents of any of these types.
    const KINDS: Reads = Reads::ARTIFACTS
        .or(Reads::CREATURES)
        .or(Reads::ENCHANTMENTS)
        .or(Reads::LANDS);
    /// Every object outside the battlefield.
    const ELSEWHERE: Reads = Reads::CARDS.or(Reads::STACK).or(Reads::GRAVES);
    /// Anything: what is not named here.
    const ALL: Reads = Reads(u16::MAX);

    pub(super) const fn or(self, other: Reads) -> Reads {
        Reads(self.0 | other.0)
    }

    const fn meets(self, other: Reads) -> bool {
        self.0 & other.0 != 0
    }

    /// The same where nothing tells which permanents it is read for: who counts some may read any.
    const fn any_kind(self) -> Reads {
        if self.meets(Reads::KINDS) {
            self.or(Reads::BOARD)
        } else {
            self
        }
    }

    /// What a reader of this reads when the cards outside the battlefield show what `shown` tells ([`shown_elsewhere`]).
    const fn through(self, shown: Reads) -> Reads {
        if self.meets(Reads::ELSEWHERE) {
            self.or(shown)
        } else {
            self
        }
    }
}

/// What all of `parts` read together.
fn all(parts: impl IntoIterator<Item = Reads>) -> Reads {
    parts.into_iter().fold(Reads::NONE, Reads::or)
}

/// What `event`, about to happen in `state`, leaves of what its layers hold.
pub(crate) fn left_by(state: &GameState, event: &Event) -> Left {
    if !state.keeps_layers() {
        return Left::Nothing;
    }
    let (left, writes) = match event {
        Event::StepBegan { .. } | Event::TurnBegan { .. } => (
            Left::LayersAndLists,
            Reads::TURN.or(Reads::COMBAT).or(Reads::PAST),
        ),
        Event::PermanentTapped { .. } | Event::PermanentUntapped { .. } => {
            (Left::LayersAndLists, Reads::TAPPED.or(Reads::PAST))
        }
        Event::AttackersDeclared { .. }
        | Event::BlockersDeclared { .. }
        | Event::CombatEnded
        | Event::NothingToDo { .. } => (
            Left::LayersAndLists,
            Reads::COMBAT.or(Reads::TAPPED).or(Reads::PAST),
        ),
        // A card that changes others from the zone it comes to or leaves changes what the permanents are as it moves.
        Event::CardDrawn { object, .. }
        | Event::SpellCast { object, .. }
        | Event::ResolutionEnded { object, .. }
            if moves_a_reach(state, *object) =>
        {
            return Left::Nothing;
        }
        // No list holds an ability on the stack: it is no card and has no abilities.
        Event::AbilityActivated { .. } | Event::AbilityPutOnStack(_) => {
            (Left::LayersAndLists, Reads::STACK.or(Reads::PAST))
        }
        Event::ResolutionEnded { object, .. } if is_ability(state, *object) => {
            (Left::LayersAndLists, Reads::STACK.or(Reads::PAST))
        }
        Event::CardDrawn { .. } => (Left::Layers, Reads::CARDS.or(Reads::PAST)),
        Event::SpellCast { .. } | Event::ResolutionEnded { .. } => {
            (Left::Layers, Reads::ELSEWHERE.or(Reads::PAST))
        }
        Event::LifeLost { .. } | Event::LifeGained { .. } | Event::LifePaid { .. } => {
            (Left::LayersAndLists, Reads::LIFE.or(Reads::PAST))
        }
        // Damage marked on a creature and life lost to it; a result in counters is what the layers read.
        Event::DamageDealt {
            target,
            form,
            toxic: 0,
            ..
        } if !form.makes_counters() && !holds_its_defense(state, *target) => {
            (Left::LayersAndLists, Reads::LIFE.or(Reads::PAST))
        }
        _ => match changed_by(state, event) {
            Some((changed, writes)) => {
                let read = of_these(state, &changed).shared != Reads::NONE;
                let left = Left::Except {
                    changed,
                    read,
                    lists: true,
                };
                (left, writes)
            }
            None => return Left::Nothing,
        },
    };
    let read = state.layers_read();
    if read.all.meets(writes) {
        return Left::Nothing;
    }
    let own = read.permanents.own.iter();
    let readers: Vec<ObjectId> = own
        .filter(|(_, own)| own.through(read.shown).meets(writes))
        .map(|(id, _)| *id)
        .collect();
    if readers.is_empty() {
        return left;
    }
    // A card drawn, cast or done resolving changes its own place in the lists, and it is not among the readers.
    let (mut changed, read, lists) = match left {
        Left::Except {
            changed,
            read,
            lists,
        } => (changed, read, lists),
        other => (Vec::new(), false, other == Left::LayersAndLists),
    };
    changed.extend(readers);
    Left::Except {
        changed,
        read,
        lists,
    }
}

fn is_ability(state: &GameState, id: ObjectId) -> bool {
    state
        .object(id)
        .is_some_and(|object| object.kind() == ObjectKind::Ability)
}

/// The permanents `event` changes, brings or takes away with what it writes besides; `None` when it may change others.
fn changed_by(state: &GameState, event: &Event) -> Option<(Vec<ObjectId>, Reads)> {
    let moved = Reads::BOARD
        .or(Reads::ELSEWHERE)
        .or(Reads::PAST)
        .or(Reads::COMBAT);
    let (changed, writes) = match event {
        Event::CreatureDied { object, .. }
        | Event::ZoneChanged { object, .. }
        | Event::ObjectLeftGame { object }
        | Event::SpellResolved { object }
        | Event::LandPlayed { object, .. }
        | Event::Entered { object, .. } => (vec![*object], moved),
        Event::TokenCreated(token) => (vec![token.object], moved),
        Event::CountersChanged(CountersChanged {
            on: Target::Object(object),
            counter,
            ..
        }) if !super::is_hone(counter) => (vec![object.id], Reads::BOARD.or(Reads::PAST)),
        Event::EffectCreated { effect } => (names_alone(effect)?, Reads::BOARD.or(Reads::PAST)),
        Event::EffectExpired { id } => {
            let effect = state.effects.iter().find(|effect| effect.id == *id)?;
            (names_alone(effect)?, Reads::BOARD.or(Reads::PAST))
        }
        _ => return None,
    };
    let alone = |id: &ObjectId| {
        if moves_a_reach(state, *id) {
            return false;
        }
        // The cards of a merged permanent part as it leaves, each an object of its own.
        if state
            .object(*id)
            .is_some_and(|object| object.merged().is_some())
        {
            return false;
        }
        // An effect may end with its source, and an Equipment's hone counters are its host's.
        !state.effects.iter().any(|effect| {
            effect.source.is_some_and(|source| source.id == *id)
                && !matches!(
                    effect.duration,
                    Duration::UntilEndOfTurn | Duration::Forever
                )
        }) && state
            .object(*id)
            .and_then(GameObject::permanent)
            .is_none_or(|permanent| super::hone_counters(permanent) == 0)
    };
    changed.iter().all(alone).then_some((changed, writes))
}

/// Whether the permanent `id` has hone counters, which on an Equipment change its host.
fn hones(state: &GameState, id: ObjectId) -> bool {
    state.possible.counters
        && state
            .object(id)
            .and_then(GameObject::permanent)
            .is_some_and(|permanent| super::hone_counters(permanent) > 0)
}

/// The objects an effect names, when it changes those alone.
fn names_alone(effect: &ContinuousEffect) -> Option<Vec<ObjectId>> {
    match &effect.selector {
        Selector::Objects(named) if !effect.entering => {
            Some(named.iter().map(|named| named.id).collect())
        }
        _ => None,
    }
}

/// The layers of `state` from those `before` some events that changed the permanents `changed` alone: the pass over those
/// and the permanents whose static abilities reach others. `None` when one of those changed reaches others itself, an
/// effect that came since reads one permanent for another or the order of two effects may hang on a permanent left out.
pub(super) fn patched(state: &GameState, before: Layers, changed: &[ObjectId]) -> Option<Layers> {
    let reached = |held: Option<&Held>| held.is_some_and(Held::reaches_others);
    let read = state.layers_read().all;
    if before.held.is_empty()
        || before.contested
        || changed.iter().any(|id| reached(before.get(*id)))
        || read.meets(Reads::BOARD)
    {
        return None;
    }
    // By the list of the zone, as a whole pass reads it: an object half-way through a move may say otherwise.
    let here = there(state, changed.len());
    let known = Ids::of(changed);
    let present = |id: ObjectId| {
        state
            .object(id)
            .filter(|object| here(id) && object.kind() != ObjectKind::Ability)
    };
    // A card elsewhere that an effect may reach is held by a whole pass alone.
    if read.meets(Reads::ELSEWHERE) && changed.iter().any(|id| present(*id).is_none()) {
        return None;
    }
    let registered: Vec<&ContinuousEffect> = state
        .effects
        .iter()
        .filter(|effect| effect.is_active_before_control(state))
        .collect();
    // What a card elsewhere applies to itself is not in the pass; one that applies to more reads everything.
    if super::nothing_applies(state, &registered, &[]) {
        return Some(Layers::bare());
    }
    let honing = state.possible.counters.then(|| before.held.ids().iter());
    let honing = honing.into_iter().flatten().filter(|id| hones(state, **id));
    let sources = (before.reaching().iter().chain(honing)).filter(|id| !known.has(**id));
    let mut held = ById::new();
    for object in sources.chain(changed).copied().filter_map(present) {
        held.insert(object.id(), Arc::new(Held::new(object)));
    }
    let made = super::run_layers(state, held, &registered, &[]);
    if made.contested || changed.iter().any(|id| reached(made.get(*id))) {
        return None;
    }
    if read.meets(Reads::KINDS) && !counts_stand(state, &before, &made, &known, read) {
        return None;
    }
    before.reaching();
    let mut held = before.held;
    for id in changed {
        match made.held.get(*id) {
            Some(now) => held.insert(*id, Arc::clone(now)),
            None => held.remove(*id),
        };
    }
    Some(Layers {
        held: held.settled(),
        players: before.players,
        contested: false,
        picks: super::picked::Picks::new(),
        reaching: before.reaching,
    })
}

/// Whether `made`, a pass over the permanents `changed` and those that reach others, is right where a size counts the
/// permanents of a type (`read`), which that pass does not see: no permanent came to be one of them or stopped being one,
/// no changed permanent has such a size or counts for itself, and the rest of the pass is as it was.
fn counts_stand(
    state: &GameState,
    before: &Layers,
    made: &Layers,
    changed: &Ids<'_>,
    read: Reads,
) -> bool {
    let kind = |held: Option<&Held>| held.map(|held| (held.chars.types, held.controller));
    let counted = |held: Option<&Held>| held.is_some_and(|held| read.meets(of_kind(held)));
    let counting = |id: ObjectId| {
        let object = state.object(id);
        object.is_none_or(|object| of_permanent(object).0.meets(Reads::KINDS))
    };
    let counts = |applied: &Applied| match applied.origin {
        Grant::Static { source, .. } => counting(source),
        _ => false,
    };
    let left = before.held.ids().iter();
    let gone = left.filter(|id| changed.has(**id) && made.get(**id).is_none());
    gone.chain(made.held.ids()).all(|id| {
        let (was, is) = (before.get(*id), made.get(*id));
        if !changed.has(*id) {
            return was == is;
        }
        (kind(was) == kind(is) || !counted(was) && !counted(is))
            && !is.is_some_and(|held| counting(*id) || held.applied.iter().any(counts))
    })
}

/// The counts a permanent is in by its types.
fn of_kind(held: &Held) -> Reads {
    let kinds = [
        (CardType::Artifact, Reads::ARTIFACTS),
        (CardType::Creature, Reads::CREATURES),
        (CardType::Enchantment, Reads::ENCHANTMENTS),
        (CardType::Land, Reads::LANDS),
    ];
    let held = |(kind, _): &(CardType, Reads)| held.chars.types.contains(*kind);
    all(kinds.into_iter().filter(held).map(|(_, count)| count))
}

/// Whether damage to `target` takes counters off it: loyalty or defense (CR 120.3c, 120.3h).
fn holds_its_defense(state: &GameState, target: DamageTarget) -> bool {
    let DamageTarget::Object(id) = target else {
        return false;
    };
    state
        .object(id)
        .and_then(|object| object.permanent())
        .is_some_and(|permanent| {
            [CounterKind::Loyalty, CounterKind::defense()]
                .iter()
                .any(|kind| permanent.counters_of(kind) > 0)
        })
}

/// What the static abilities of `object` read besides it, and whether that is for itself alone.
fn of_permanent(object: &GameObject) -> (Reads, bool) {
    let riders = crate::r111_way_riders::r111_riders(object);
    let read = printed(object)
        .map(|(_, rules)| rules)
        .chain(riders.iter().map(|(_, rules)| rules))
        .fold((Reads::NONE, true), |(read, own), rules| {
            (read.or(of_rules(rules)), own && for_itself(rules))
        });
    (
        read.0,
        read.1 && !read.0.meets(Reads::BOARD.or(Reads::KINDS)),
    )
}

/// Whether what an ability reads tells of its source alone.
fn for_itself(rules: &Ability) -> bool {
    match rules {
        Ability::Static { affected, .. } => *affected == Ref::This,
        Ability::Keyword(keyword) => added_by(keyword).iter().all(|added| for_itself(added)),
        _ => true,
    }
}

/// What the static abilities of these permanents read.
fn standing<'a>(permanents: impl Iterator<Item = &'a GameObject>) -> Standing {
    let mut found = Standing {
        shared: Reads::NONE,
        own: Vec::new(),
        beyond: Vec::new(),
    };
    for object in permanents {
        if !super::zones_it_reaches(object).is_empty() {
            found.beyond.push(object.id());
        }
        match of_permanent(object) {
            (Reads::NONE, _) => {}
            (read, true) => found.own.push((object.id(), read)),
            (read, false) => found.shared = found.shared.or(read),
        }
    }
    found.own.sort_unstable_by_key(|(id, _)| *id);
    found.beyond.sort_unstable();
    found
}

/// Whether the list of the battlefield names an object, to be asked `times` times: a few look it through, many have it
/// sorted first.
fn there(state: &GameState, times: usize) -> impl Fn(ObjectId) -> bool {
    let zone = state.zone(Zone::Battlefield);
    let sorted = (times > super::SHORT).then(|| Ids::of(zone));
    move |id| match &sorted {
        Some(sorted) => sorted.has(id),
        None => zone.contains(&id),
    }
}

/// What the static abilities of the permanents among `ids` read.
fn of_these(state: &GameState, ids: &[ObjectId]) -> Standing {
    let here = there(state, ids.len());
    let mut seen: BTreeSet<ObjectId> = BTreeSet::new();
    let once = ids.iter().filter(|id| here(**id) && seen.insert(**id));
    standing(once.filter_map(|id| state.object(*id)))
}

/// What the static abilities of every permanent read.
pub(super) fn of_permanents(state: &GameState) -> Standing {
    let here = state.zone(Zone::Battlefield).iter();
    standing(here.filter_map(|id| state.object(*id)))
}

/// What the effects that change what the permanents of `state` are read besides those permanents, whose static abilities
/// read `permanents` ([`of_permanents`]), what one reads for itself left out, and what the cards those look at outside the
/// battlefield measure ([`shown_elsewhere`]).
pub(super) fn reads_of(state: &GameState, permanents: &Standing) -> (Reads, Reads) {
    let read = read_by_all(state, permanents);
    let beyond = |read: &Reads| read.meets(Reads::ELSEWHERE);
    let looked_at = permanents.own.iter().any(|(_, own)| beyond(own));
    if read == Reads::ALL {
        return (read, Reads::NONE);
    }
    // The pass measures the cards elsewhere it holds, whatever reaches them there.
    let held = !permanents.beyond.is_empty() || super::names_elsewhere(state);
    if !(beyond(&read) || looked_at || held) {
        return (read, Reads::NONE);
    }
    let shown = shown_elsewhere(state).any_kind();
    // A permanent that reads another through a card elsewhere reads the board, which no pass over a few permanents can.
    let read = if held || shown.meets(Reads::BOARD) && looked_at {
        read.or(shown)
    } else {
        read.through(shown)
    };
    (read, shown)
}

/// What the characteristic-defining abilities of the cards outside the battlefield measure: they work there (CR 604.3), so
/// who looks at the power of such a card reads that with it.
fn shown_elsewhere(state: &GameState) -> Reads {
    let cards = state.objects().filter(|object| {
        object.zone() != Zone::Battlefield
            && object.kind() != ObjectKind::Ability
            && may_define(object)
    });
    all(cards
        .flat_map(|object| rules_of_every_face(object.whole_card()))
        .map(|rules| of_defining(rules)))
}

/// What a characteristic-defining ability reads, or one a keyword adds.
fn of_defining(rules: &Ability) -> Reads {
    match rules {
        Ability::Static { defining: true, .. } => of_rules(rules),
        Ability::Keyword(keyword) => all(added_by(keyword).iter().map(|rules| of_defining(rules))),
        _ => Reads::NONE,
    }
}

/// What the effects of `state` and the static abilities that change more than their source read.
fn read_by_all(state: &GameState, permanents: &Standing) -> Reads {
    if !state.ring.is_empty() || !state.un34.on.is_empty() {
        return Reads::ALL;
    }
    let effects = state.effects.iter().map(|effect| of_effect(state, effect));
    let read = all(effects).or(permanents.shared);
    let elsewhere = state.possible.elsewhere
        && state.objects().any(|object| {
            object.zone() != Zone::Battlefield
                && object.kind() != ObjectKind::Ability
                && may_apply_elsewhere(object)
                && reaches_from(object, Some(super::zone_kind(object.zone())))
        });
    if elsewhere { Reads::ALL } else { read }
}

/// Whether a card has a static ability that changes others from outside the battlefield (Wonder): from `zone`, or from any.
/// A library full of cards reads nothing of the game as long as none of them lies where its ability works.
fn reaches_from(object: &GameObject, zone: Option<ZoneKind>) -> bool {
    rules_of_every_face(object.whole_card()).any(|rules| {
        let there = match &**rules {
            Ability::Static { from, .. } => zone.is_none_or(|zone| *from == zone),
            _ => false,
        };
        there && !to_itself(rules)
    })
}

/// Whether the object an event moves changes others from a zone it may come to or leave ([`reaches_from`]).
fn moves_a_reach(state: &GameState, id: ObjectId) -> bool {
    state.possible.elsewhere
        && state.object(id).is_some_and(|object| {
            object.kind() != ObjectKind::Ability && reaches_from(object, None)
        })
}

/// Whether a static ability of a card outside the battlefield changes that card alone, which the pass does not hold.
fn to_itself(rules: &Ability) -> bool {
    match rules {
        Ability::Static { affected, .. } => {
            *affected == Ref::This || !beyond_the_battlefield(rules)
        }
        _ => true,
    }
}

/// What an ability an effect gives reads: a static one that applies to others makes a permanent change more than itself.
fn of_given(rules: &Ability) -> Reads {
    match rules {
        Ability::Static { affected, .. } if *affected != Ref::This => {
            of_rules(rules).or(Reads::BOARD)
        }
        Ability::Keyword(keyword) => of_given_keyword(keyword),
        _ => of_rules(rules).any_kind(),
    }
}

/// What a keyword an effect gives reads, by the abilities it adds.
fn of_given_keyword(keyword: &Keyword) -> Reads {
    all(added_by(keyword).iter().map(|rules| of_given(rules)))
}

/// What an ability reads where it changes what permanents are.
fn of_rules(rules: &Ability) -> Reads {
    match rules {
        Ability::Static {
            affected,
            mods,
            condition,
            ..
        } => condition
            .as_ref()
            .map_or(Reads::NONE, |held| of_condition_for(affected, held))
            .or(of_ref(affected))
            .or(all(mods.iter().map(of_mod))),
        Ability::Keyword(keyword) => of_keyword(keyword),
        _ => Reads::NONE,
    }
}

fn of_keyword(keyword: &Keyword) -> Reads {
    all(added_by(keyword)
        .iter()
        .filter(|rules| matches!(***rules, Ability::Static { .. }))
        .map(|rules| of_rules(rules)))
}

/// What the condition of a static ability reads that changes `affected`: one about the permanent it is attached to reads
/// that one alone where it changes no other, and a number of permanents its source holds to for itself is a size
/// ([`of_size`]).
fn of_condition_for(affected: &Ref, condition: &Condition) -> Reads {
    match (affected, condition) {
        (
            Ref::Attached,
            Condition::Matches {
                subject: Ref::Attached,
                selector,
            },
        ) => of_selector(selector),
        (Ref::This, Condition::Compare { left, right, .. }) => of_size(left).or(of_size(right)),
        _ => of_condition(condition),
    }
}

fn of_condition(condition: &Condition) -> Reads {
    match condition {
        Condition::Not(inner) => of_condition(inner),
        Condition::All(inner) | Condition::Any(inner) => all(inner.iter().map(of_condition)),
        Condition::Compare { left, right, .. } => of_amount(left).or(of_amount(right)),
        Condition::Matches { subject, selector } => of_subject(subject).or(of_selector(selector)),
        // A designation of a player or a level of the source comes by an event of its own, which drops everything.
        Condition::CitysBlessing(who)
        | Condition::EnduringStory(who)
        | Condition::Monarch(who)
        | Condition::MaxSpeed(who) => of_ref(who),
        Condition::Level { of, .. } => of_subject(of),
        Condition::YourTurn | Condition::Step(_) | Condition::ExtraTurn => Reads::TURN,
        Condition::R115MostCommonColor(counted) => of_counted(counted),
        // How the source was cast and what was chosen as it entered is known before it arrives and stays.
        Condition::IsDay
        | Condition::IsNight
        | Condition::CastWith(_)
        | Condition::Kicked
        | Condition::EnteredAs(_) => Reads::NONE,
        _ => Reads::ALL,
    }
}

fn of_amount(amount: &Amount) -> Reads {
    match amount {
        Amount::Devotion(_) => Reads::BOARD,
        Amount::Count(counted)
        | Amount::CardTypes(counted)
        | Amount::Doors(counted)
        | Amount::Distinct { of: counted, .. }
        | Amount::Greatest { of: counted, .. }
        | Amount::Total { of: counted, .. }
        | Amount::MostCommon { of: counted, .. } => of_counted(counted),
        Amount::Largest { who, of } => of_ref(who).or(of_counted(of)),
        // Who is in the game, a speed and the counters of a player change by an event that drops everything.
        Amount::Fixed(_) | Amount::PlayersLost => Reads::NONE,
        Amount::Players(who)
        | Amount::StartingLife(who)
        | Amount::Speed(who)
        | Amount::HighestCounters { who, .. } => of_ref(who),
        Amount::Stat { of, .. } | Amount::ManaSymbols { of, .. } => of_subject(of),
        Amount::Life(who) | Amount::HighestLife(who) | Amount::LowestLife(who) => {
            Reads::LIFE.or(of_ref(who))
        }
        Amount::LowestHand(who) => Reads::CARDS.or(of_ref(who)),
        Amount::Counters { on, .. } | Amount::AnyCounters(on) => of_subject(on),
        Amount::Sum(parts) => all(parts.iter().map(of_amount)),
        Amount::Times { of, .. } | Amount::Half { of, .. } | Amount::R374AtMost(of, _) | Amount::DividedUpTo(of) => {
            of_amount(of)
        }
        Amount::Quotient { of, by, .. } => of_amount(of).or(of_amount(by)),
        Amount::When {
            condition,
            then,
            otherwise,
        } => of_condition(condition)
            .or(of_amount(then))
            .or(of_amount(otherwise)),
        // The logs of the turn: what is in them is judged as it was then.
        Amount::Tally { who, filter, .. }
        | Amount::TallyLastTurn { who, filter, .. }
        | Amount::TallyTotal { who, filter, .. }
        | Amount::TallyTypes { who, filter, .. } => {
            Reads::PAST.or(of_ref(who)).or(of_selector(filter))
        }
        Amount::TallyTo { to, filter, .. } => {
            Reads::PAST.or(of_subject(to)).or(of_selector(filter))
        }
        Amount::Tallied { who, .. }
        | Amount::TalliedLastTurn { who, .. }
        | Amount::CommanderCasts(who)
        // Any event may write the mana of a player.
        | Amount::ManaInPool(who)
        | Amount::ManaInPoolOf { who, .. } => Reads::PAST.or(of_ref(who)),
        // What the source keeps: any event may write it, and none of another permanent.
        Amount::Devoured => Reads::PAST,
        Amount::R113Stored { on, .. } | Amount::R112MostAlike { on, .. } => {
            Reads::PAST.or(of_subject(on))
        }
        _ => Reads::ALL,
    }
}

/// What an amount reads that is the size of a creature, or part of it. One that counts the permanents of a type, whoever
/// controls them or you do, reads no more than who of that type is there: no counter and no size changes it.
fn of_size(amount: &Amount) -> Reads {
    match amount {
        Amount::Count(counted) => of_type(counted).unwrap_or_else(|| of_amount(amount)),
        Amount::Sum(parts) => all(parts.iter().map(of_size)),
        Amount::Times { of, .. } | Amount::Half { of, .. } => of_size(of),
        _ => of_amount(amount),
    }
}

/// The count a selector names that picks permanents by one type and their controller alone.
fn of_type(counted: &Wanted) -> Option<Reads> {
    let mut found = None;
    for pred in &counted.0 {
        match pred {
            Pred::Type(CardType::Artifact) => found = Some(Reads::ARTIFACTS),
            Pred::Type(CardType::Creature) => found = Some(Reads::CREATURES),
            Pred::Type(CardType::Enchantment) => found = Some(Reads::ENCHANTMENTS),
            Pred::Type(CardType::Land) => found = Some(Reads::LANDS),
            Pred::ControlledBy(Ref::You) | Pred::Other | Pred::In(ZoneKind::Battlefield) => {}
            _ => return None,
        }
    }
    found
}

/// What an amount reads that looks at every object `counted` names.
fn of_counted(counted: &Wanted) -> Reads {
    let here = super::ep22_zones_named(counted).contains(&ZoneKind::Battlefield);
    of_selector(counted).or(if here { Reads::BOARD } else { Reads::NONE })
}

/// What an amount or a condition about `subject` reads.
fn of_subject(subject: &Ref) -> Reads {
    match subject {
        // The object the change is worked out for or a test judges is read beside it.
        Ref::This | Ref::Affected | Ref::Candidate => Reads::NONE,
        other => of_ref(other).or(Reads::BOARD),
    }
}

fn of_ref(named: &Ref) -> Reads {
    match named {
        Ref::This
        | Ref::Affected
        | Ref::Candidate
        | Ref::Attached
        | Ref::AttachedPlayer
        | Ref::You
        | Ref::Opponents
        | Ref::YourTeam
        | Ref::EachPlayer
        // Who that is changes by an event that drops everything.
        | Ref::Chosen
        | Ref::Monarch => Reads::NONE,
        Ref::ActivePlayer => Reads::TURN,
        Ref::Each(named) => of_selector(named),
        Ref::Union(parts) => all(parts.iter().map(of_ref)),
        Ref::ControllerOf(of) => of_subject(of),
        Ref::PlayersWhere { who, test } => of_ref(who).or(of_condition(test)),
        // It may attack a permanent of the player.
        Ref::Defending => Reads::COMBAT.or(Reads::BOARD),
        Ref::Remembered { on, .. } => Reads::ELSEWHERE.or(Reads::BOARD).or(of_ref(on)),
        Ref::LastExiledWith { on, filter } => Reads::ELSEWHERE
            .or(of_subject(on))
            .or(of_selector(filter)),
        Ref::R6702CraftedWith => Reads::ELSEWHERE,
        _ => Reads::ALL,
    }
}

fn of_selector(named: &Wanted) -> Reads {
    all(named.0.iter().map(of_pred))
}

fn of_pred(pred: &Pred) -> Reads {
    match pred {
        Pred::This
        | Pred::Other
        | Pred::Type(_)
        | Pred::Supertype(_)
        | Pred::Subtype(_)
        | Pred::ChosenSubtype
        | Pred::ChosenColor
        | Pred::HasKeywordNamed(_)
        | Pred::Monstrous
        | Pred::Renowned
        | Pred::Color(_)
        | Pred::Colorless
        | Pred::Token
        | Pred::Commander
        | Pred::HasKeyword(_)
        | Pred::HasCounter(_)
        | Pred::HasAnyCounter
        | Pred::CounterCount { .. }
        | Pred::Named(_)
        | Pred::ChosenName
        | Pred::HasName
        | Pred::HasAbility(_)
        | Pred::HasAdventure
        | Pred::FaceDown
        | Pred::Transformed
        | Pred::Solved
        | Pred::Stickered
        | Pred::WithSticker(_)
        | Pred::Drafted(_)
        | Pred::In(ZoneKind::Battlefield) => Reads::NONE,
        Pred::ControlledBy(who) | Pred::OwnedBy(who) | Pred::Is(who) => of_ref(who),
        Pred::SharesSubtype(with)
        | Pred::SharesLandType(with)
        | Pred::SharesName(with)
        | Pred::SharesColor(with) => of_subject(with),
        Pred::ExiledWith(with) => Reads::ELSEWHERE.or(of_subject(with)),
        Pred::Foretold => Reads::ELSEWHERE,
        // Its partner may leave, and so may an Aura or an Equipment on it.
        Pred::PairedWith(with) => of_ref(with).or(Reads::BOARD),
        Pred::Paired | Pred::Modified => Reads::BOARD,
        Pred::EnteredThisTurn => Reads::TURN,
        Pred::AttackedThisTurn
        | Pred::AttackedLastTurn
        | Pred::DealtDamageYet
        | Pred::DealtCombatDamageYet
        | Pred::DamagedThisWay => Reads::PAST,
        Pred::DidThisTurn { by, to, .. } => {
            Reads::PAST.or(all(by.iter().map(of_ref)).or(all(to.iter().map(of_subject))))
        }
        Pred::GreatestAmong { group, .. } => of_counted(group),
        Pred::Test { left, right, .. } => of_amount(left).or(of_amount(right)),
        Pred::R117AllOf(every) => all(every.iter().map(of_pred)),
        Pred::AttachedTo(host) => of_ref(host).or(Reads::BOARD),
        Pred::WasCast { by, .. } => by.as_ref().map_or(Reads::NONE, of_ref).or(Reads::ELSEWHERE),
        Pred::HasAttached(attached) => of_selector(attached).or(Reads::BOARD),
        Pred::AnyOf(any) => all(any.iter().map(of_pred)),
        Pred::Tapped | Pred::Untapped => Reads::TAPPED,
        Pred::Attacking | Pred::AttackingAlone | Pred::Blocking | Pred::Unblocked => Reads::COMBAT,
        Pred::AttackingPlayer(who) => Reads::COMBAT.or(of_ref(who)),
        Pred::Blocks(other) | Pred::BlockedBy(other) => Reads::COMBAT.or(of_subject(other)),
        Pred::In(ZoneKind::Graveyard) => Reads::GRAVES,
        Pred::In(ZoneKind::Stack) | Pred::Spell => Reads::STACK,
        Pred::In(_) | Pred::TopOfLibrary => Reads::CARDS,
        Pred::Compare { to, .. } => of_amount(to),
        // What is not on the battlefield is a card elsewhere.
        Pred::Not(pred) if names_a_zone(pred) => Reads::ELSEWHERE.or(of_pred(pred)),
        Pred::Not(pred) => of_pred(pred),
        _ => Reads::ALL,
    }
}

fn names_a_zone(pred: &Pred) -> bool {
    match pred {
        Pred::In(_) => true,
        Pred::AnyOf(any) => any.iter().any(names_a_zone),
        Pred::Not(pred) => names_a_zone(pred),
        _ => false,
    }
}

fn of_mod(change: &Mod) -> Reads {
    match change {
        Mod::ModifyPT { power, toughness } | Mod::SetPT { power, toughness } => {
            of_size(power).or(of_size(toughness))
        }
        Mod::SetPower(amount) | Mod::SetToughness(amount) => of_size(amount),
        Mod::BlocksAdditionalPer(amount) => of_amount(amount),
        Mod::AddType(_)
        | Mod::RemoveType(_)
        | Mod::SetTypes(_)
        | Mod::AddSupertype(_)
        | Mod::RemoveSupertype(_)
        | Mod::AddSubtype(_)
        | Mod::SetCreatureTypes(_)
        | Mod::SetLandTypes(_)
        | Mod::AddAllCreatureTypes
        | Mod::SetColors(_)
        | Mod::AddColors(_)
        | Mod::RemoveKeyword(_)
        | Mod::LoseAbilities
        | Mod::CantAttack
        | Mod::CantBlock
        | Mod::CantBeBlocked
        | Mod::DoesntUntap
        | Mod::MinBlockers(_)
        | Mod::MaxBlockers(_)
        | Mod::BlocksAdditional(_)
        | Mod::CantAttackYou(_)
        | Mod::Goaded
        | Mod::LockKeyword(_)
        | Mod::AddChosenSubtype
        | Mod::AddChosenColor
        | Mod::SetChosenColor
        | Mod::SetName(_)
        | Mod::R121SetChosenName
        | Mod::SetCommanderColor
        | Mod::Cle2SetArtifactTypes(_)
        | Mod::LoseAbilitiesExceptMana
        | Mod::CantAttackOwner(_)
        | Mod::CantBeBlockedUnlessAttackingOwner
        | Mod::BlockedByAll
        | Mod::CantBeTurnedFaceUp
        | Mod::R3034CantBeEnchanted
        | Mod::R6700KeepsLastLoyalty
        | Mod::R119CantBeBeamedUp => Reads::NONE,
        // What is taken from another object is read off it; none of it is a static ability.
        Mod::GainAbilitiesOf(from)
        | Mod::GainAbilitiesOfOnceEachTurn(from)
        | Mod::R6702GainActivatedAndTriggeredOf(from)
        | Mod::SetCreatureTypesOf(from) => of_subject(from),
        Mod::KeywordsOf { from, keywords } => {
            of_subject(from).or(all(keywords.iter().map(of_given_keyword)))
        }
        Mod::R6601KeywordX { keyword, count } => of_given_keyword(keyword).or(of_amount(count)),
        Mod::CantBeBlockedBy(named) | Mod::CanBlockOnly(named) => of_selector(named),
        Mod::SetController(who) => of_ref(who),
        Mod::AddKeyword(keyword) => of_given_keyword(keyword),
        Mod::GrantAbility(rules) => of_given(rules),
        _ => Reads::ALL,
    }
}

fn of_effect(state: &GameState, effect: &ContinuousEffect) -> Reads {
    let lasts = match &effect.duration {
        Duration::UntilEndOfTurn
        | Duration::Forever
        | Duration::WhileSourceOnBattlefield
        | Duration::Ce7UntilSourceLeaves => true,
        // The counter lies on the one permanent the effect changes.
        Duration::WhileHasCounter(_) => {
            matches!(&effect.selector, Selector::Objects(named) if named.len() == 1)
        }
        _ => false,
    };
    let picks_permanents = match &effect.selector {
        // A card elsewhere the pass holds is read there.
        Selector::Objects(named) => named.iter().all(|named| {
            state.object(named.id).is_none_or(|object| {
                object.zone() == Zone::Battlefield || object.counter() != named.counter
            })
        }),
        Selector::AllCreatures | Selector::CreaturesControlledBy(_) => true,
        Selector::Arriving(_) => false,
    };
    if lasts && picks_permanents {
        of_change(&effect.modification)
    } else {
        Reads::ALL
    }
}

fn of_change(change: &Modification) -> Reads {
    match change {
        Modification::AddType(_)
        | Modification::RemoveType(_)
        | Modification::SetTypes(_)
        | Modification::AddSubtype(_)
        | Modification::SetCreatureTypes(_)
        | Modification::SetLandTypes(_)
        | Modification::SetColors(_)
        | Modification::AddColors(_)
        | Modification::RemoveKeyword(_)
        | Modification::LoseAbilities
        | Modification::SetController(_)
        | Modification::SetPowerToughness { .. }
        | Modification::SetPower(_)
        | Modification::SetToughness(_)
        | Modification::ModifyPowerToughness { .. }
        | Modification::CantAttack
        | Modification::CantBlock
        | Modification::CantBeBlocked
        | Modification::CantAttackYou { .. }
        | Modification::DoesntUntap
        | Modification::AddSupertype(_)
        | Modification::RemoveSupertype(_)
        | Modification::AddAllCreatureTypes
        | Modification::SwitchPowerToughness
        | Modification::MinBlockers(_)
        | Modification::MaxBlockers(_)
        | Modification::BlocksAdditional(_)
        | Modification::Goaded { .. } => Reads::NONE,
        Modification::AddKeyword(keyword) => of_given_keyword(keyword),
        Modification::AddKeywords(keywords) => all(keywords.iter().map(of_given_keyword)),
        Modification::GrantAbility(rules) => of_given(rules),
        _ => Reads::ALL,
    }
}

#[cfg(test)]
mod walk;

#[cfg(test)]
mod tests {
    //! Goal: a step, a tap, an attack and a card drawn work the layers out again only where an effect of the state reads what they write (the turn, the tapped, the combat, a hand), in its condition, its amounts, its selector or an ability it gives, and after each of them for an effect whose reads are not named or whose duration follows the turn; either way they are what a new pass makes.
    use std::sync::Arc;

    use mtg_cards::CardDefinition;
    use mtg_cards::value::CastWay;
    use mtg_core::card::CardType;
    use mtg_core::ids::{ObjectId, PlayerId};
    use rstest::rstest;

    use super::super::COMPUTED;
    use super::super::tests::rules;
    use super::*;
    use crate::characteristics::characteristics;
    use crate::choose::Choices;
    use crate::combat::AttackTarget;
    use crate::events::ResolutionOutcome;
    use crate::events::ZoneCause;
    use crate::fixtures::{creature, state};
    use crate::fold::apply_event;
    use crate::turn::Step;

    const ME: PlayerId = PlayerId(0);

    fn source(ability: &str) -> Arc<CardDefinition> {
        Arc::new(
            CardDefinition::new("Source")
                .with_type(CardType::Enchantment)
                .with_rules(rules(ability)),
        )
    }

    /// Seat 0 with a permanent that has `ability` and two creatures, a card on its library.
    fn table(ability: &str) -> GameState {
        let mut setup = crate::fixtures::setup(
            vec![vec![], vec![]],
            vec![
                vec![
                    source(ability),
                    creature("Bear", 2, 2),
                    creature("Ox", 1, 3),
                ],
                vec![],
            ],
        );
        setup.players[0].library = vec![creature("Drawn", 1, 1)];
        GameState::from_setup(&setup).unwrap()
    }

    fn named(game: &GameState, name: &str) -> ObjectId {
        game.objects()
            .find(|object| object.card().name == name)
            .unwrap()
            .id()
    }

    fn events(game: &GameState) -> Vec<Event> {
        let (bear, ox) = (named(game, "Bear"), named(game, "Ox"));
        vec![
            Event::StepBegan { step: Step::Upkeep },
            Event::PermanentTapped { object: ox },
            Event::PermanentUntapped { object: ox },
            Event::StepBegan { step: Step::Draw },
            Event::CardDrawn {
                player: ME,
                object: named(game, "Drawn"),
            },
            Event::StepBegan {
                step: Step::BeginCombat,
            },
            Event::StepBegan {
                step: Step::DeclareAttackers,
            },
            Event::AttackersDeclared {
                player: ME,
                attackers: vec![(bear, AttackTarget::Player(PlayerId(1)))],
            },
            Event::PermanentTapped { object: bear },
            Event::CombatEnded,
        ]
    }

    /// How often the events work the layers out, each state after them read once; every reading equals a fresh one.
    fn passes(mut game: GameState) -> u64 {
        let everything = |game: &GameState| -> Vec<_> {
            game.objects()
                .map(|object| characteristics(game, object.id()))
                .collect()
        };
        everything(&game);
        let mut made = 0;
        for event in events(&game) {
            apply_event(&mut game, &event).unwrap();
            COMPUTED.with(|count| count.set(0));
            let read = everything(&game);
            made += COMPUTED.with(std::cell::Cell::get);
            // A plain clone works out its own.
            assert_eq!(read, everything(&game.clone()), "{event:?}");
        }
        made
    }

    #[rstest]
    #[case::anthem(r#"{"Static":{"affected":{"Each":[{"Type":"Creature"},{"ControlledBy":"You"}]},"mods":[{"ModifyPT":{"power":1,"toughness":1}}]}}"#)]
    #[case::keyword(r#"{"Static":{"affected":{"Each":["Other",{"Type":"Creature"}]},"mods":[{"AddKeyword":"Flying"}]}}"#)]
    #[case::type_of_itself(r#"{"Static":{"affected":"This","mods":[{"AddType":"Artifact"}]}}"#)]
    #[case::all_but_a_type(
        r#"{"Static":{"affected":{"Each":[{"Not":{"Type":"Land"}}]},"mods":["LoseAbilities"]}}"#
    )]
    #[case::an_ability_that_is_still(r#"{"Static":{"affected":{"Each":[{"Type":"Creature"}]},"mods":[{"GrantAbility":{"Static":{"affected":"This","mods":[{"ModifyPT":{"power":0,"toughness":2}}]}}}]}}"#)]
    #[case::a_count_of_permanents(r#"{"Static":{"affected":{"Each":[{"Type":"Creature"}]},"mods":[{"ModifyPT":{"power":{"Count":[{"Type":"Creature"},{"ControlledBy":"You"}]},"toughness":0}}]}}"#)]
    #[case::a_condition_of_permanents(r#"{"Static":{"affected":{"Each":[{"Type":"Creature"}]},"mods":[{"AddKeyword":"Haste"}],"condition":{"Compare":{"left":{"Count":[{"Type":"Creature"}]},"op":"Ge","right":2}}}}"#)]
    #[case::blocks_only_some(r#"{"Static":{"affected":{"Each":[{"Type":"Creature"}]},"mods":[{"CanBlockOnly":[{"HasKeywordNamed":"Flying"}]}]}}"#)]
    #[case::blocks_one_more_and_is_goaded(r#"{"Static":{"affected":{"Each":[{"Type":"Creature"}]},"mods":[{"BlocksAdditional":1},"Goaded"]}}"#)]
    #[case::a_designation_of_a_player(r#"{"Static":{"affected":{"Each":[{"Type":"Creature"}]},"mods":[{"AddKeyword":"Haste"}],"condition":{"CitysBlessing":"You"}}}"#)]
    #[case::a_number_of_players(r#"{"Static":{"affected":{"Each":[{"Type":"Creature"}]},"mods":[{"ModifyPT":{"power":{"Players":"Opponents"},"toughness":0}}]}}"#)]
    #[case::the_most_of_a_player(r#"{"Static":{"affected":{"Each":[{"Type":"Creature"}]},"mods":[{"AddKeyword":"Haste"}],"condition":{"Compare":{"left":{"Largest":{"who":"Opponents","of":[{"Type":"Creature"}]}},"op":"Ge","right":1}}}}"#)]
    #[case::the_greatest_power(r#"{"Static":{"affected":{"Each":[{"Type":"Creature"}]},"mods":[{"AddKeyword":"Haste"}],"condition":{"Compare":{"left":{"Greatest":{"of":[{"Type":"Creature"},"Token"],"stat":"Power"}},"op":"Ge","right":4}}}}"#)]
    #[case::the_monarch(r#"{"Static":{"affected":{"Each":[{"Type":"Creature"}]},"mods":[{"AddKeyword":"Haste"}],"condition":{"Monarch":"You"}}}"#)]
    #[case::the_day(r#"{"Static":{"affected":{"Each":[{"Type":"Creature"}]},"mods":[{"AddKeyword":"Haste"}],"condition":"IsDay"}}"#)]
    #[case::how_it_was_cast(r#"{"Static":{"affected":{"Each":[{"Type":"Creature"}]},"mods":[{"AddKeyword":"Haste"}],"condition":"Kicked"}}"#)]
    #[case::a_speed(r#"{"Static":{"affected":{"Each":[{"Type":"Creature"}]},"mods":[{"AddKeyword":"Haste"}],"condition":{"MaxSpeed":"You"}}}"#)]
    #[case::a_power_of_itself(r#"{"Static":{"affected":{"Each":[{"Type":"Creature"}]},"mods":[{"AddKeyword":"Haste"}],"condition":{"Compare":{"left":{"Stat":{"of":"This","stat":"Power"}},"op":"Ge","right":2}}}}"#)]
    #[case::no_static(r#"{"Keyword":"Vigilance"}"#)]
    fn effects_that_read_the_permanents_alone_are_worked_out_once(#[case] ability: &str) {
        assert_eq!(passes(table(ability)), 0);
    }

    #[rstest]
    #[case::the_turn(r#"{"Static":{"affected":{"Each":[{"Type":"Creature"}]},"mods":[{"ModifyPT":{"power":1,"toughness":1}}],"condition":"YourTurn"}}"#, 4)]
    #[case::tapped(r#"{"Static":{"affected":{"Each":["Tapped",{"Type":"Creature"}]},"mods":[{"ModifyPT":{"power":2,"toughness":0}}]}}"#, 5)]
    #[case::attacking(
        r#"{"Static":{"affected":{"Each":["Attacking"]},"mods":[{"AddKeyword":"Trample"}]}}"#,
        6
    )]
    #[case::a_hand(r#"{"Static":{"affected":{"Each":[{"Type":"Creature"}]},"mods":[{"ModifyPT":{"power":{"Count":[{"In":"Hand"},{"OwnedBy":"You"}]},"toughness":0}}]}}"#, 1)]
    #[case::cards_not_on_the_battlefield(r#"{"Static":{"affected":{"Each":[{"Type":"Creature"},{"OwnedBy":"You"},{"Not":{"In":"Battlefield"}}]},"mods":[{"AddKeyword":"Flash"}]}}"#, 1)]
    #[case::a_count_of_cards_not_on_the_battlefield(r#"{"Static":{"affected":{"Each":[{"Type":"Creature"}]},"mods":[{"ModifyPT":{"power":{"Count":[{"Not":{"In":"Battlefield"}},{"OwnedBy":"You"}]},"toughness":0}}]}}"#, 1)]
    #[case::within_a_granted_ability(r#"{"Static":{"affected":{"Each":[{"Type":"Creature"}]},"mods":[{"GrantAbility":{"Static":{"affected":"This","mods":[{"ModifyPT":{"power":1,"toughness":0}}],"condition":"YourTurn"}}}]}}"#, 4)]
    #[case::a_condition_not_named(r#"{"Static":{"affected":{"Each":[{"Type":"Creature"}]},"mods":[{"AddKeyword":"Haste"}],"condition":{"Initiative":"You"}}}"#, 10)]
    fn an_effect_is_worked_out_after_the_events_that_write_what_it_reads(
        #[case] ability: &str,
        #[case] times: u64,
    ) {
        assert_eq!(passes(table(ability)), times);
    }

    /// A card the pass holds in another zone defines its own size there: what that counts is read by the pass.
    #[rstest]
    fn a_card_held_in_another_zone_keeps_the_size_it_defines_up_to_date(
        #[values(
            r#"{"Count":[{"In":"Hand"},{"OwnedBy":"You"}]}"#,
            r#"{"Count":[{"In":"Graveyard"}]}"#,
            r#"{"Count":[{"Type":"Creature"},{"ControlledBy":"You"}]}"#,
            r#"{"Count":["Tapped"]}"#,
            r#"{"Life":"You"}"#
        )]
        size: &str,
        #[values(r#""LoseAbilities""#, r#"{"AddKeyword":"Flying"}"#)] change: &str,
        #[values(true, false)] held: bool,
    ) {
        let zone = if held { "Graveyard" } else { "Exile" };
        let source = source(&format!(
            r#"{{"Static":{{"affected":{{"Each":[{{"In":"{zone}"}}]}},"mods":[{change}]}}}}"#
        ));
        let counts = CardDefinition::new("Counts")
            .with_type(CardType::Creature)
            .with_rules(rules(&format!(
                r#"{{"Static":{{"affected":"This","defining":true,"mods":[{{"SetPT":{{"power":{size},"toughness":{size}}}}}]}}}}"#
            )));
        let mut setup = crate::fixtures::setup(
            vec![vec![], vec![]],
            vec![vec![source, creature("Ox", 1, 3)], vec![]],
        );
        setup.players[0].library = vec![creature("Drawn", 1, 1)];
        setup.players[0].graveyard = vec![Arc::new(counts)];
        let mut game = GameState::from_setup(&setup).unwrap();
        let (ox, drawn) = (named(&game, "Ox"), named(&game, "Drawn"));
        let moved = |object, from, to| Event::ZoneChanged {
            object,
            from,
            to,
            cause: ZoneCause::Moved,
        };
        for event in [
            Event::CardDrawn {
                player: ME,
                object: drawn,
            },
            Event::PermanentTapped { object: ox },
            Event::LifeLost {
                player: ME,
                amount: 3,
            },
            moved(drawn, Zone::Hand(ME), Zone::Graveyard(ME)),
            moved(ox, Zone::Battlefield, Zone::Exile),
        ] {
            game.layers();
            apply_event(&mut game, &event).unwrap();
            assert_eq!(game.layers_differ(), None, "{event:?}");
        }
    }

    /// A card cast another way may work while it is a spell and works no more once it left the stack.
    #[rstest]
    fn the_lists_follow_a_spell_beside_a_permanent_that_reads_its_zones(
        #[values("Graveyard", "Hand", "Stack", "Battlefield")] zone: &str,
        #[values(None, Some(CastWay::Free), Some(CastWay::Flashback))] way: Option<CastWay>,
    ) {
        let power = format!(r#"{{"Count":[{{"In":"{zone}"}}]}}"#);
        let reads = format!(
            r#"{{"Static":{{"affected":"This","mods":[{{"ModifyPT":{{"power":{power},"toughness":0}}}}]}}}}"#
        );
        let mut game = table(&reads);
        let object = named(&game, "Drawn");
        let choices = Choices {
            way,
            ..Choices::default()
        };
        let events = [
            Event::CardDrawn { player: ME, object },
            Event::SpellCast {
                player: ME,
                object,
                choices,
            },
            Event::ResolutionEnded {
                object,
                outcome: ResolutionOutcome::Countered,
            },
        ];
        for event in events {
            game.layers();
            game.working_objects();
            apply_event(&mut game, &event).unwrap();
            assert_eq!(
                *game.working_objects(),
                *crate::card_facts::working(&game),
                "{event:?}"
            );
        }
    }

    #[test]
    fn a_card_elsewhere_stays_as_it_is_made_after_a_change_to_it_alone() {
        let flash = r#"{"Static":{"affected":{"Each":[{"Type":"Creature"},{"OwnedBy":"You"},{"Not":{"In":"Battlefield"}}]},"mods":[{"AddKeyword":"Flash"}]}}"#;
        let mut game = state(
            vec![vec![creature("Held", 1, 1)], vec![]],
            vec![vec![source(flash)], vec![]],
        );
        let exiled = Event::ZoneChanged {
            object: named(&game, "Held"),
            from: Zone::Hand(ME),
            to: Zone::Exile,
            cause: ZoneCause::Moved,
        };
        apply_event(&mut game, &exiled).unwrap();
        let held = game.object(named(&game, "Held")).unwrap().reference();
        let before = game.layers().get(held.id).cloned();
        assert!(before.is_some());
        let marked = Event::CountersChanged(CountersChanged {
            on: Target::Object(held),
            counter: CounterKind::Other("time".to_owned()),
            delta: 1,
        });
        apply_event(&mut game, &marked).unwrap();
        assert_eq!(game.layers().get(held.id), before.as_ref());
        assert_eq!(game.clone().layers().get(held.id), before.as_ref());
    }

    #[rstest]
    #[case::until_end_of_turn(Duration::UntilEndOfTurn, true)]
    #[case::forever(Duration::Forever, true)]
    #[case::with_a_counter(Duration::WhileHasCounter(Box::new(CounterKind::Loyalty)), true)]
    #[case::until_end_of_combat(Duration::UntilEndOfCombat, false)]
    #[case::until_your_next_turn(Duration::UntilYourNextTurn, false)]
    fn a_resolved_effect_reads_the_permanents_alone_while_its_duration_does(
        #[case] duration: Duration,
        #[case] still: bool,
    ) {
        let mut game = state(
            vec![vec![], vec![]],
            vec![vec![creature("Bear", 2, 2)], vec![]],
        );
        let bear = game.object(named(&game, "Bear")).unwrap().reference();
        let effect: ContinuousEffect = serde_json::from_value(serde_json::json!({
            "id": 1,
            "layer": Modification::ModifyPowerToughness { power: 3, toughness: 3 }.layer(),
            "selector": Selector::Objects(vec![bear]),
            "modification": Modification::ModifyPowerToughness { power: 3, toughness: 3 },
            "duration": duration,
            "timestamp": 1,
            "source": null,
            "controller": 0,
            "turn": 1,
        }))
        .unwrap();
        assert_eq!(game.layers_read().all, Reads::NONE);
        apply_event(
            &mut game,
            &Event::EffectCreated {
                effect: Box::new(effect),
            },
        )
        .unwrap();
        assert_eq!(game.layers_read().all == Reads::NONE, still);
    }
}
