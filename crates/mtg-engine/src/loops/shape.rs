//! The fingerprint of a priority point: its shape (turn, step, holder, the top of the stack by name) must repeat exactly,
//! and its counts (life, zone sizes, permanents by what they are, the stack) may grow by the same amount each cycle. Object ids are left
//! out, so a token made new each cycle counts as one more of its kind.

use std::collections::hash_map::DefaultHasher;
use std::hash::{Hash, Hasher};

use std::collections::BTreeMap;

use mtg_cards::CardDefinition;
use mtg_cards::keyword::Keyword;
use mtg_cards::value::CounterKind;
use mtg_core::ids::PlayerId;

use crate::object::ObjectRef;
use crate::state::GameState;
use crate::zones::Zone;

/// What a count measures; life totals are told apart, as a loop that only lowers life ends with the game.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub(crate) enum Measure {
    /// A player's life total.
    Life,
    /// The counters of one kind on the permanents of one name and controller.
    Counters,
    /// A player's poison counters, which end the game as they rise.
    Poison,
    /// The cards of a library.
    Library,
    /// The cards of a graveyard, or of exile.
    Pile,
    /// The spells and abilities of one name on the stack, which triggers left to resolve make grow.
    Stack,
    /// Anything else.
    Other,
}

/// The counts of a priority point, whose key may stand more than once, each with a part of the count ([`delta`] adds them
/// up); or a change of them, each key once and sorted.
pub(crate) type Counts = Vec<((Measure, u64), i64)>;

fn hash_of(value: impl Hash) -> u64 {
    let mut hasher = DefaultHasher::new();
    value.hash(&mut hasher);
    hasher.finish()
}

/// The key of a count. Counts are compared only within the watch and never logged, unlike a shape (`LoopCycle::start`),
/// so the fast hash of the state fingerprints serves.
fn key_of(value: impl Hash) -> u64 {
    crate::hash::stable_hash(&value)
}

/// The shape of the point where `holder` has priority: what must be the same each cycle.
pub(crate) fn shape(state: &GameState, holder: PlayerId) -> u64 {
    let mut hasher = DefaultHasher::new();
    let turn = state.turn();
    (turn.number(), turn.step(), state.active_player(), holder).hash(&mut hasher);
    if let Some(object) = state.stack().last().and_then(|id| state.object(*id)) {
        (object.kind(), &object.card().name, object.controller()).hash(&mut hasher);
    }
    hasher.finish()
}

/// The names of the objects on the stack, bottom first, objects of one name side by side as one with how many they are.
pub(crate) fn stack_names(state: &GameState) -> Vec<(String, usize)> {
    let mut names: Vec<(String, usize)> = Vec::new();
    let mut last: Option<&CardDefinition> = None;
    for object in state.stack().iter().filter_map(|id| state.object(*id)) {
        let card = object.card();
        match names.last_mut() {
            Some((name, many))
                if last.is_some_and(|last| std::ptr::eq(last, card)) || *name == card.name =>
            {
                *many += 1;
            }
            _ => names.push((card.name.clone(), 1)),
        }
        last = Some(card);
    }
    names
}

/// The key of the object before, for the next one that differs in nothing the key says: a crowd of equal tokens is
/// hashed once.
struct Run<'a, T> {
    last: Option<(&'a CardDefinition, T, u64)>,
}

impl<'a, T: Copy + PartialEq + Hash> Run<'a, T> {
    /// The key of an object of `card` that is `what` beside its name, under `tag`.
    fn key(&mut self, tag: &str, card: &'a CardDefinition, what: T) -> u64 {
        match &self.last {
            Some((last, was, key)) if std::ptr::eq(*last, card) && *was == what => *key,
            _ => {
                let key = key_of((tag, &card.name, what));
                self.last = Some((card, what, key));
                key
            }
        }
    }
}

/// The counts of the point: per player life, poison and other counters, zone sizes and floating mana; per kind of
/// permanent (name, controller, owner, token, tapped, damaged, face down, attached) how many there are and the counters
/// on them; the exile, the delayed triggers and the effects in force.
pub(crate) fn counts(state: &GameState) -> Counts {
    let mut counts: Counts =
        Vec::with_capacity(8 * state.players().len() + state.zone(Zone::Battlefield).len() + 8);
    // Equal tokens stand side by side, so most of what repeats is one entry.
    let mut add = |measure: Measure, key: u64, value: i64| match counts.last_mut() {
        Some((last, sum)) if *last == (measure, key) => *sum += value,
        _ => counts.push(((measure, key), value)),
    };
    for player in state.players() {
        let id = player.id;
        add(Measure::Life, key_of(("life", id)), i64::from(player.life));
        add(
            Measure::Other,
            key_of(("mana", id)),
            i64::from(player.mana.total()),
        );
        for (kind, count) in &player.counters {
            let measure = match kind {
                CounterKind::Poison => Measure::Poison,
                _ => Measure::Other,
            };
            add(measure, key_of(("counter", id, kind)), i64::from(*count));
        }
        for (name, zone, measure) in [
            ("hand", Zone::Hand(id), Measure::Other),
            ("library", Zone::Library(id), Measure::Library),
            ("graveyard", Zone::Graveyard(id), Measure::Pile),
            ("command", Zone::Command(id), Measure::Other),
        ] {
            let size = i64::try_from(state.zone(zone).len()).unwrap_or(i64::MAX);
            add(measure, key_of((name, id)), size);
        }
    }
    let mut run = Run { last: None };
    for id in state.zone(Zone::Battlefield) {
        let Some(object) = state.object(*id) else {
            continue;
        };
        let permanent = object.permanent();
        let name = &object.card().name;
        for (kind, count) in permanent.iter().flat_map(|p| &p.counters) {
            let key = key_of(("on", name, object.controller(), kind));
            add(Measure::Counters, key, i64::from(*count));
        }
        let what = (
            object.controller(),
            object.owner(),
            object.kind(),
            object.face_down.is_some(),
            permanent.map(|p| (p.tapped, p.damage > 0, p.attached_to.is_some())),
        );
        let key = run.key("permanent", object.card(), what);
        add(Measure::Other, key, 1);
    }
    let mut run = Run { last: None };
    for object in state.stack().iter().filter_map(|id| state.object(*id)) {
        let key = run.key("stack", object.card(), (object.kind(), object.controller()));
        add(Measure::Stack, key, 1);
    }
    let sizes = [
        ("exile", Measure::Pile, state.zone(Zone::Exile).len()),
        ("delayed", Measure::Other, state.delayed().len()),
        ("effects", Measure::Other, state.effects().len()),
        ("rules", Measure::Other, state.rule_effects().len()),
    ];
    for (name, measure, size) in sizes {
        add(
            measure,
            key_of(name),
            i64::try_from(size).unwrap_or(i64::MAX),
        );
    }
    counts
}

/// The change from `before` to `after`, the keys whose value moved, sorted.
pub(crate) fn delta(before: &Counts, after: &Counts) -> Counts {
    let mut change: BTreeMap<(Measure, u64), i64> = BTreeMap::new();
    for (key, value) in before {
        *change.entry(*key).or_default() -= value;
    }
    for (key, value) in after {
        *change.entry(*key).or_default() += value;
    }
    change
        .into_iter()
        .filter(|(_, value)| *value != 0)
        .collect()
}

/// Whether three cycles in a row, the oldest first, change the counts alike: equally, or by an amount that grows evenly
/// for life and counters (a loop that puts a counter on each of a growing number of creatures).
pub(crate) fn alike(first: &Counts, second: &Counts, third: &Counts) -> bool {
    if first == second && second == third {
        return true;
    }
    let mut changes: BTreeMap<(Measure, u64), [i64; 3]> = BTreeMap::new();
    for (at, cycle) in [first, second, third].into_iter().enumerate() {
        for (key, change) in cycle {
            changes.entry(*key).or_default()[at] = *change;
        }
    }
    changes.iter().all(|((measure, _), [a, b, c])| {
        let step = c - b;
        step == b - a
            && (step == 0
                || matches!(measure, Measure::Life | Measure::Counters)
                    && a.signum() == step.signum())
    })
}

/// What a permanent holds that a loop may wear down: its zone-change counter, the damage marked on it and its counters.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct Worn {
    object: ObjectRef,
    damage: i64,
    counters: Vec<(CounterKind, i64)>,
}

impl Worn {
    /// How many counters of `kind` it had.
    fn of(&self, kind: &CounterKind) -> i64 {
        let held = self.counters.iter().find(|(other, _)| other == kind);
        held.map_or(0, |(_, count)| *count)
    }
}

/// The permanents with counters or damage on them, by id.
pub(crate) fn worn(state: &GameState) -> Vec<Worn> {
    let mut worn: Vec<Worn> = state
        .zone(Zone::Battlefield)
        .iter()
        .filter_map(|id| state.object(*id))
        .filter_map(|object| Some((object, object.permanent()?)))
        .filter(|(_, permanent)| permanent.damage > 0 || !permanent.counters.is_empty())
        .map(|(object, permanent)| Worn {
            object: object.reference(),
            damage: i64::from(permanent.damage),
            counters: permanent
                .counters
                .iter()
                .map(|(kind, count)| (kind.clone(), i64::from(*count)))
                .collect(),
        })
        .collect();
    worn.sort_unstable_by_key(|worn| worn.object);
    worn
}

/// What a cycle did to the permanents that stayed through it.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub(crate) struct Wear {
    /// Some permanent lost counters, or came closer to dying of damage or -1/-1 counters: the cycle can be paid only so
    /// often.
    pub down: bool,
    /// Some permanent has more counters or damage than before, which an ability may wait for.
    pub up: bool,
}

/// What the cycles between the points `worn`, the last of which `state` stands at, each did to the permanents that stayed
/// through them all: a permanent worn in one cycle and left alone in the next is none.
pub(crate) fn wear(state: &GameState, worn: &[&[Worn]]) -> Wear {
    let mut seen: Vec<ObjectRef> = worn.iter().copied().flatten().map(|w| w.object).collect();
    seen.sort_unstable();
    seen.dedup();
    seen.retain(|object| {
        state
            .object(object.id)
            .is_some_and(|now| now.reference() == *object && now.zone() == Zone::Battlefield)
    });
    let mut wear = Wear::default();
    for object in seen {
        let cycles = worn.windows(2).map(|pair| wear_of(state, object, pair));
        let each = cycles.reduce(|one, other| Wear {
            down: one.down && other.down,
            up: one.up && other.up,
        });
        let each = each.unwrap_or_default();
        wear.down |= each.down;
        wear.up |= each.up;
    }
    wear
}

/// What one cycle, from the first point of `pair` to the second, did to `object`.
fn wear_of(state: &GameState, object: ObjectRef, pair: &[&[Worn]]) -> Wear {
    let found = |side: Option<&&[Worn]>| {
        let found = side.and_then(|side| side.iter().find(|worn| worn.object == object));
        found.cloned().unwrap_or(Worn {
            object,
            damage: 0,
            counters: Vec::new(),
        })
    };
    let (old, new) = (found(pair.first()), found(pair.get(1)));
    let mut wear = Wear::default();
    for (kind, _) in old.counters.iter().chain(&new.counters) {
        let change = new.of(kind) - old.of(kind);
        // A -1/-1 counter less is no cost.
        wear.down |= change < 0 && *kind != CounterKind::MinusOneMinusOne;
        wear.up |= change > 0;
    }
    let gained = |kind: CounterKind| new.of(&kind) - old.of(&kind);
    let size = gained(CounterKind::PlusOnePlusOne) - gained(CounterKind::MinusOneMinusOne);
    let damage = new.damage - old.damage;
    wear.up |= damage > 0;
    let spared = || crate::keywords::has_keyword(state, object.id, &Keyword::Indestructible);
    wear.down |= size < 0 || (damage > 0 && size < damage && !spared());
    wear
}

/// The key a loop is known by in its turn: the shapes of its points, sorted, so it is the same wherever it is found.
pub(crate) fn loop_key(shapes: &[u64]) -> u64 {
    hash_of(shapes)
}

#[cfg(test)]
mod tests {
    //! Goal: a permanent is worn down only by what every cycle does to it (a counter it loses, damage no counter makes up for, damage to an indestructible one never), one worn once and left alone is not, a card that left is none, and three cycles change alike when each count moves equally or, for life and counters alone, by an amount that grows evenly.
    #![allow(clippy::unwrap_used)]
    use mtg_cards::CardDefinition;
    use rstest::rstest;

    use super::*;
    use crate::fixtures::{creature, setup};
    use crate::fold::apply_event;
    use crate::zones::Zone;
    use CounterKind::{MinusOneMinusOne, PlusOnePlusOne};

    fn table(indestructible: bool) -> (GameState, ObjectRef) {
        let mut bear: CardDefinition = (*creature("Bear", 9, 9)).clone();
        if indestructible {
            bear = bear.with_rules(mtg_cards::ability::Ability::Keyword(
                Keyword::Indestructible,
            ));
        }
        let game = setup(vec![vec![], vec![]], vec![vec![bear.into()], vec![]]);
        let state = GameState::from_setup(&game).unwrap();
        let bear = state.zone(Zone::Battlefield)[0];
        let named = state.object(bear).unwrap().reference();
        (state, named)
    }

    #[rstest]
    #[case::a_counter_lost_each_cycle(PlusOnePlusOne, [4, 3, 2, 1], [0; 4], (true, false))]
    #[case::a_counter_lost_once(PlusOnePlusOne, [4, 3, 3, 3], [0; 4], (false, false))]
    #[case::a_counter_gained_each_cycle(PlusOnePlusOne, [0, 1, 2, 3], [0; 4], (false, true))]
    #[case::shrinking(MinusOneMinusOne, [0, 1, 2, 3], [0; 4], (true, true))]
    #[case::minus_counters_taken_off(MinusOneMinusOne, [4, 3, 2, 1], [0; 4], (false, false))]
    #[case::damage_each_cycle(PlusOnePlusOne, [0; 4], [0, 1, 2, 3], (true, true))]
    #[case::damage_once(PlusOnePlusOne, [0; 4], [0, 2, 2, 2], (false, false))]
    #[case::damage_made_up_for(PlusOnePlusOne, [0, 1, 2, 3], [0, 1, 2, 3], (false, true))]
    fn a_permanent_wears_by_what_every_cycle_does_to_it(
        #[case] kind: CounterKind,
        #[case] counters: [i64; 4],
        #[case] damage: [i64; 4],
        #[case] (down, up): (bool, bool),
        #[values(false, true)] indestructible: bool,
    ) {
        let (state, bear) = table(indestructible);
        let points: Vec<Vec<Worn>> = (0..4)
            .map(|at| {
                vec![Worn {
                    object: bear,
                    damage: damage[at],
                    counters: vec![(kind.clone(), counters[at])],
                }]
            })
            .collect();
        let points: Vec<&[Worn]> = points.iter().map(Vec::as_slice).collect();
        let only_damage = counters == [0; 4];
        let down = down && !(indestructible && only_damage);
        assert_eq!(wear(&state, &points), Wear { down, up });
        // The same card as a new object is another permanent.
        let mut gone = state.clone();
        for to in [Zone::Exile, Zone::Battlefield] {
            let from = gone.object(bear.id).unwrap().zone();
            let event = crate::events::Event::ZoneChanged {
                object: bear.id,
                from,
                to,
                cause: crate::events::ZoneCause::Moved,
            };
            apply_event(&mut gone, &event).unwrap();
        }
        assert_eq!(wear(&gone, &points), Wear::default());
    }

    #[rstest]
    #[case::equal(Measure::Other, [2, 2, 2], true)]
    #[case::growing_life(Measure::Life, [-1, -2, -3], true)]
    #[case::growing_counters(Measure::Counters, [1, 2, 3], true)]
    #[case::growing_tokens(Measure::Other, [1, 2, 3], false)]
    #[case::shrinking_life(Measure::Life, [3, 2, 1], false)]
    #[case::uneven(Measure::Counters, [1, 2, 4], false)]
    fn cycles_change_alike(#[case] measure: Measure, #[case] by: [i64; 3], #[case] alike_: bool) {
        let [a, b, c] = by.map(|change| vec![((measure, 1), change)]);
        assert_eq!(alike(&a, &b, &c), alike_);
    }
}
