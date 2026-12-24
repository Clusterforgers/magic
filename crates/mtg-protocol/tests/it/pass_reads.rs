//! Goal: a pass reads the key of the ability on top of the stack and the name of an object as the whole view shows them, without building one: in seeded four-seat bot games of Commander decks, triggered abilities and face-down creatures every key equals the one read off a spectator's whole view and every name the one each seat's and a spectator's whole view shows, and reading them builds no object view and works out no stack forecast.
#![allow(clippy::unwrap_used, clippy::expect_used)]

use std::collections::HashMap;

use mtg_core::ids::{ObjectId, PlayerId};
use mtg_engine::object::{GameObject, ObjectKind};
use mtg_engine::setup::GameSetup;
use mtg_engine::zones::Zone;
use mtg_engine::{Engine, GameState};
use mtg_protocol::{
    AutoYield, ObjectView, StateView, forecasts_worked_out, object_views_built, spectator_viewer,
};
use mtg_testkit::RandomBot;
use mtg_testkit::bot::apply_answer;
use rstest::rstest;

use crate::common;

/// Seats at the table.
const SEATS: usize = 4;

/// The most answers a Commander game is played for: its decks would take thousands to finish.
const COMMANDER_ANSWERS: usize = 1_500;

/// The states a Commander game checks at least, playing on until an ability with a key has been on the stack.
const COMMANDER_STATES: usize = 150;

/// How often a state has its names read, which builds each viewer's whole view to compare: every this many states.
const NAMES_EVERY: usize = 10;

/// The key as it was read before: the name and words of a spectator's whole view of an ability on the stack.
fn key_of_the_whole_view(state: &GameState, id: ObjectId) -> Option<AutoYield> {
    let object = state.object(id)?;
    if object.kind() != ObjectKind::Ability || object.zone() != Zone::Stack {
        return None;
    }
    let view = ObjectView::of(state, spectator_viewer(state), id)?;
    (!view.name.is_empty()).then(|| AutoYield {
        name: view.name,
        text: view.rules_text.unwrap_or_default(),
    })
}

/// Every seat, then a spectator.
fn viewers(state: &GameState) -> Vec<PlayerId> {
    let mut all: Vec<PlayerId> = (0..SEATS).map(PlayerId::from_index).collect();
    all.push(spectator_viewer(state));
    all
}

/// What the states of one game showed.
#[derive(Debug, Default)]
struct Tally {
    /// States checked.
    states: usize,
    /// Keys read off abilities on the stack.
    keys: usize,
    /// Names read on face-down objects by a viewer who may not look at them.
    hidden: usize,
}

/// Reads the keys of the stack of `state` and, every [`NAMES_EVERY`] states, the names of its objects for every viewer,
/// and checks them against the whole views.
fn check(state: &GameState, tally: &mut Tally) {
    tally.states += 1;
    let at = tally.states;
    let ids: Vec<ObjectId> = if at.is_multiple_of(NAMES_EVERY) {
        state.objects().map(GameObject::id).collect()
    } else {
        Vec::new()
    };
    let (views, forecasts) = (object_views_built(), forecasts_worked_out());
    let keys: Vec<Option<AutoYield>> = state
        .stack()
        .iter()
        .map(|id| AutoYield::of(state, *id))
        .collect();
    let names: Vec<Vec<Option<String>>> = viewers(state)
        .into_iter()
        .map(|viewer| {
            ids.iter()
                .map(|id| ObjectView::name_of(state, viewer, *id))
                .collect()
        })
        .collect();
    assert_eq!(
        object_views_built(),
        views,
        "state {at}: a key or a name built a view"
    );
    assert_eq!(
        forecasts_worked_out(),
        forecasts,
        "state {at}: a forecast was worked out"
    );
    for (id, key) in state.stack().iter().zip(&keys) {
        assert_eq!(
            *key,
            key_of_the_whole_view(state, *id),
            "state {at}: the key of {id:?}"
        );
        tally.keys += usize::from(key.is_some());
    }
    for (viewer, names) in viewers(state)
        .into_iter()
        .zip(names)
        .filter(|_| !ids.is_empty())
    {
        let shown: HashMap<ObjectId, String> = StateView::for_player(state, viewer)
            .objects
            .into_iter()
            .map(|view| (view.id, view.name))
            .collect();
        for (id, name) in ids.iter().zip(names) {
            assert_eq!(
                name.as_ref(),
                shown.get(id),
                "state {at}, viewer {viewer:?}: the name of {id:?}"
            );
            tally.hidden += usize::from(name.as_deref() == Some(""));
        }
    }
}

/// Plays the seeded Commander game of `seed` with random bots, checking every state, until it has checked
/// [`COMMANDER_STATES`] states and an ability with a key, or for [`COMMANDER_ANSWERS`] answers.
fn commander(seed: u64) -> Tally {
    let setup =
        mtg_testkit::commander_fuzz_setup(SEATS, seed).expect("the corpus builds the decks");
    let mut bots: Vec<RandomBot> = (0u64..)
        .take(SEATS)
        .map(|seat| RandomBot::new(seed, seat))
        .collect();
    let mut engine = Engine::new(setup).expect("engine starts");
    let mut tally = Tally::default();
    check(engine.state(), &mut tally);
    for _ in 0..COMMANDER_ANSWERS {
        if tally.states >= COMMANDER_STATES && tally.keys > 0 {
            break;
        }
        let Some(decision) = engine.decision().cloned() else {
            break;
        };
        let answer = bots[decision.player.index()].choose(&decision);
        apply_answer(&mut engine, &decision, answer).expect("bot answers are legal");
        check(engine.state(), &mut tally);
    }
    tally
}

/// Plays the seeded game of `setup` to its end with random bots, checking every state.
fn whole(setup: GameSetup, seed: u64) -> Tally {
    let mut tally = Tally::default();
    common::run_game(setup, seed, |step| check(step.after, &mut tally));
    tally
}

#[rstest]
fn keys_and_names_of_commander_games_are_those_of_the_whole_views(#[values(0, 1)] seed: u64) {
    let tally = commander(seed);
    assert!(
        tally.states > 100 && tally.keys > 0,
        "seed {seed}: {tally:?}"
    );
}

#[rstest]
fn keys_of_triggered_abilities_are_those_of_the_whole_views(#[values(0, 1)] seed: u64) {
    let setup =
        mtg_testkit::triggered_fuzz_setup(SEATS, seed).expect("the corpus builds the decks");
    let tally = whole(setup, seed);
    assert!(tally.keys > 0, "seed {seed}: {tally:?}");
}

#[rstest]
fn names_of_face_down_creatures_are_those_of_the_whole_views(#[values(0, 1)] seed: u64) {
    let tally = whole(mtg_testkit::morph_fuzz_setup(SEATS, seed), seed);
    assert!(tally.hidden > 0, "seed {seed}: {tally:?}");
}
