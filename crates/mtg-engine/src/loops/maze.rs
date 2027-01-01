//! Mandatory loops whose rounds differ: rings of permanents that exile each other ask for a target each round, and
//! every target leads on, so no cycle need repeat ([`super::Watch`]). Once a position comes back after a long run of
//! answers nobody could refuse, the engine walks every way on from it (`engine/maze_run.rs`); when all of them lead
//! back to positions already met, the loop never ends (CR 104.4b).

use std::collections::BTreeSet;
use std::hash::Hash;

use mtg_core::ids::{ObjectId, PlayerId};

use super::How;
use super::shape;
use crate::object::ObjectRef;
use crate::state::GameState;
use crate::zones::Zone;

/// Compelled answers in a row before positions are kept: far more than a turn's triggers usually ask for.
const PATIENCE: u32 = 120;

/// The run of compelled answers of a turn and the positions it met.
#[derive(Debug, Clone, Default)]
pub(crate) struct Maze {
    run: u32,
    /// The length of run from which positions are kept; it doubles with each walk that finds a way out.
    from: u32,
    met: BTreeSet<u64>,
    /// What the points passed look like at a glance.
    glimpsed: BTreeSet<u64>,
}

impl Maze {
    /// Notes an answer given `how` to a question of `kind`: a choice of targets keeps the run, for the walk tries every
    /// target; anything else a player was free to do ends it.
    pub(crate) fn take(&mut self, how: How, kind: &str) {
        let compelled = match how {
            How::Forced | How::Passed { could_act: false } => true,
            How::Passed { could_act: true } => false,
            How::Chose => kind == "choose-targets",
        };
        if compelled {
            self.run = self.run.saturating_add(1);
        } else {
            *self = Maze::default();
        }
    }

    /// Whether the run is long enough to look at positions.
    pub(crate) fn runs(&self) -> bool {
        self.run >= self.from.max(PATIENCE)
    }

    /// Notes what a point looks like at a glance; whether one of the run looked so before.
    pub(crate) fn glimpse(&mut self, key: u64) -> bool {
        !self.glimpsed.insert(key)
    }

    /// Notes the position `key`; whether the run met it before.
    pub(crate) fn meet(&mut self, key: u64) -> bool {
        !self.met.insert(key)
    }

    /// A walk found a way out: the next one waits for a run twice as long.
    pub(crate) fn open(&mut self) {
        self.from = self.run.saturating_mul(2);
        self.met.clear();
        self.glimpsed.clear();
    }
}

/// A key of the position where `holder` has priority that reads no object: equal positions share it. A position that comes
/// back is known by it the second time it is met, and by [`position`] the third.
pub(crate) fn glance(state: &GameState, holder: PlayerId) -> u64 {
    let players: Vec<_> = state
        .players()
        .iter()
        .map(|player| {
            let sizes = [
                Zone::Hand(player.id),
                Zone::Library(player.id),
                Zone::Graveyard(player.id),
            ];
            (player.life, sizes.map(|zone| state.zone(zone).len()))
        })
        .collect();
    crate::hash::stable_hash(&(
        shape::shape(state, holder),
        state.rng_index(),
        players,
        [Zone::Stack, Zone::Battlefield, Zone::Exile].map(|zone| state.zone(zone).len()),
        state.effects().len(),
    ))
}

/// The key of the position where `holder` has priority. Unlike the shape of a point it tells objects apart and says
/// which cards wait for which permanent; what only ever grows (life lost, counters, effects made) keeps two positions
/// apart. Timestamps and what happened earlier in the turn are left out, as in the counts of a loop.
pub(crate) fn position(state: &GameState, holder: PlayerId) -> u64 {
    let counts = shape::delta(&Vec::new(), &shape::counts(state));
    let table = (
        shape::shape(state, holder),
        state.rng_index(),
        counts,
        &state.monarch,
        &state.day_night,
    );
    let piles: Vec<&[ObjectId]> = state
        .players()
        .iter()
        .flat_map(|player| {
            [
                Zone::Hand(player.id),
                Zone::Library(player.id),
                Zone::Graveyard(player.id),
                Zone::Command(player.id),
            ]
        })
        .map(|zone| state.zone(zone))
        .collect();
    let forces = (
        &state.combat,
        &state.effects,
        &state.rule_effects,
        &state.delayed,
    );
    let live = |object: ObjectRef| (object.id, crate::exile_return::holds(state, object));
    let spent: BTreeSet<_> = state
        .limits_spent
        .iter()
        .filter(|(object, ..)| live(*object).1)
        .map(|(object, origin, index)| (object.id, hash_of(origin), *index))
        .collect();
    crate::hash::stable_hash(&(
        table,
        piles,
        hash_of(forces),
        spent,
        permanents(state, &live),
        waiting(state, &live),
        stack(state, &live),
    ))
}

fn hash_of(value: impl Hash) -> u64 {
    crate::hash::stable_hash(&value)
}

/// The hash of each permanent, sorted: the order they entered in does not tell positions apart.
fn permanents(state: &GameState, live: &impl Fn(ObjectRef) -> (ObjectId, bool)) -> Vec<u64> {
    let objects = state.zone(Zone::Battlefield).iter();
    let mut hashes: Vec<u64> = objects
        .filter_map(|id| state.object(*id))
        .map(|object| {
            let permanent = object.permanent().map(|p| {
                (
                    (p.tapped, p.damage, p.summoning_sick, &p.counters),
                    (p.attached_to.map(live), p.attached_player, p.face, p.x),
                    (&p.designations, &p.chosen, &p.copy),
                )
            });
            hash_of((
                object.id,
                object.controller(),
                object.face_down.is_some(),
                &object.card().name,
                permanent,
            ))
        })
        .collect();
    hashes.sort_unstable();
    hashes
}

/// The hash of each card in exile with the permanent it waits for, sorted.
fn waiting(state: &GameState, live: &impl Fn(ObjectRef) -> (ObjectId, bool)) -> Vec<u64> {
    let objects = state.zone(Zone::Exile).iter();
    let mut hashes: Vec<u64> = objects
        .filter_map(|id| state.object(*id))
        .map(|object| {
            hash_of((
                object.id,
                object.face_down.is_some(),
                &object.card_counters,
                object.exiled_until.map(live),
            ))
        })
        .collect();
    hashes.sort_unstable();
    hashes
}

/// The hash of each spell and ability on the stack, bottom first: an ability is known by its source, as it is a new
/// object each round.
fn stack(state: &GameState, live: &impl Fn(ObjectRef) -> (ObjectId, bool)) -> Vec<u64> {
    let objects = state.stack().iter().filter_map(|id| state.object(*id));
    objects
        .map(|object| {
            let targets: Vec<_> = object
                .choices
                .targets
                .iter()
                .map(|targets| {
                    let each = targets.iter().map(|target| {
                        let there = crate::resolve::still_there(state, *target);
                        (
                            target.player(),
                            target.object().map(|object| object.id),
                            there,
                        )
                    });
                    each.collect::<Vec<_>>()
                })
                .collect();
            let source = object.ability.as_ref().map(|ability| {
                (
                    live(ability.source()),
                    ability.index(),
                    hash_of(ability.origin()),
                )
            });
            hash_of((
                object.ability.is_none().then_some(object.id),
                object.controller(),
                (&object.choices.modes, object.choices.x),
                targets,
                source,
            ))
        })
        .collect()
}

#[cfg(test)]
mod tests {
    //! Goal: only a long run of answers nobody could refuse, targets among them, is looked at; any free choice ends the
    //! run, a position counts once it comes back, and a walk that found a way out waits twice as long for the next.
    use rstest::rstest;

    use super::{How, Maze, PATIENCE};

    const TARGET: (How, &str) = (How::Chose, "choose-targets");

    fn after(times: u32, (how, kind): (How, &str)) -> Maze {
        let mut maze = Maze::default();
        (0..times).for_each(|_| maze.take(how, kind));
        maze
    }

    #[rstest]
    #[case::forced((How::Forced, "yes-no"), true)]
    #[case::nothing_but_a_pass((How::Passed { could_act: false }, "priority"), true)]
    #[case::a_target(TARGET, true)]
    #[case::a_pass_of_one_who_could_act((How::Passed { could_act: true }, "priority"), false)]
    #[case::an_action((How::Chose, "priority"), false)]
    #[case::a_may((How::Chose, "yes-no"), false)]
    fn a_free_answer_ends_the_run(#[case] answer: (How, &str), #[case] keeps: bool) {
        assert_eq!(after(PATIENCE, answer).runs(), keeps);
        assert!(!after(PATIENCE - 1, answer).runs());
        let mut maze = after(PATIENCE, TARGET);
        maze.take(answer.0, answer.1);
        assert_eq!(maze.runs(), keeps);
    }

    #[test]
    fn a_position_counts_when_it_comes_back() {
        let mut maze = after(PATIENCE, TARGET);
        assert_eq!(
            [1, 2, 3, 2, 1].map(|key| maze.meet(key)),
            [false, false, false, true, true]
        );
    }

    #[test]
    fn a_way_out_makes_the_next_walk_wait() {
        let mut maze = after(PATIENCE, TARGET);
        assert!(!maze.meet(1));
        maze.open();
        assert!(!maze.runs());
        (0..PATIENCE).for_each(|_| maze.take(TARGET.0, TARGET.1));
        assert!(maze.runs() && !maze.meet(1));
    }
}
