//! Goal: a finished game counts as playable on exactly as far as today's code shows each viewer what its film shows: the
//! film of the very code agrees to the end, at any size of page; a value that changed, a field that is gone, a field the
//! film leaves out here but knows elsewhere, a batch, a page or an event that is missing ends it at that step, whoever
//! saw it; a field the film never tells is no difference, nor is the wording of a
//! card on either side; the seats that are out are known by the step.

use mtg_core::house::HouseRules;
use mtg_core::ids::PlayerId;
use mtg_engine::{Engine, Event, GameSetup, replay};
use mtg_protocol::StepProjector;
use mtg_stats::{Agreement, Filmed, agree, cut};
use mtg_testkit::brain::Level;
use rstest::rstest;
use serde_json::{Value, json};

use crate::common::{bots, duels};

const PAGE: usize = 7;

/// Every viewer's steps, in one piece.
#[derive(Clone)]
struct Film(Vec<Vec<Value>>, usize);

impl Filmed for Film {
    fn page(&mut self, viewer: usize, page: usize) -> Option<Vec<Value>> {
        self.0[viewer]
            .chunks(self.1)
            .nth(page)
            .map(<[Value]>::to_vec)
    }
}

fn game() -> (GameSetup, Vec<Event>, Film) {
    let game = bots(Level::Normal, duels(2, 11, HouseRules::default()), 11);
    let start = replay(&game.setup, &[]).unwrap();
    let viewers: Vec<_> = (0..3).map(PlayerId::from_index).collect();
    let mut projector = StepProjector::new(start, viewers, 0);
    let mut film = vec![Vec::new(); 3];
    for step in cut(&game.events) {
        for (viewer, batch) in projector.step(step).unwrap().iter().enumerate() {
            film[viewer].push(serde_json::to_value(batch).unwrap());
        }
    }
    (game.setup, game.events, Film(film, PAGE))
}

fn check(setup: &GameSetup, events: &[Event], film: &mut Film) -> Agreement {
    let page = film.1;
    agree(setup, events, film, page, &|| {})
}

#[test]
fn the_film_of_the_same_code_agrees_whole() {
    let (setup, events, film) = game();
    let steps = film.0[0].len();
    for size in [1, PAGE, 50, steps + 1] {
        let told = check(&setup, &events, &mut Film(film.0.clone(), size));
        assert_eq!(told.detail, None);
        assert_eq!((told.ends.len(), told.turns.len()), (steps, steps));
        assert_eq!((told.steps, told.ends.last()), (steps, Some(&events.len())));
        assert!(told.turns.is_sorted() && told.ends.is_sorted());
        // The game ends in its last step, for the winner too, or was lost with the step before it.
        let over = told.out[0].unwrap();
        assert_eq!(told.out[1], Some(over));
        let goes_on = |step: usize| {
            let log = events[..told.ends[step]].to_vec();
            Engine::resume(setup.clone(), log)
                .unwrap()
                .decision()
                .is_some()
        };
        assert!(over + 2 >= steps && goes_on(over - 1) && !goes_on(over));
    }
}

#[rstest]
#[case::a_changed_value(|step: &mut Value| step["from_seq"] = json!("other"))]
#[case::a_field_that_is_gone_today(|step: &mut Value| step["events"] = json!([{ "Gone": 1 }]))]
#[case::a_field_of_before(|step: &mut Value| step["table"]["was"] = json!(1))]
#[case::a_field_known_elsewhere(|step: &mut Value| { step.as_object_mut().unwrap().remove("from_seq"); })]
#[case::tokens_of_something_else(|step: &mut Value| step["tokens"] = json!([1]))]
#[case::another_length(|step: &mut Value| step["events"].as_array_mut().unwrap().push(json!(1)))]
fn it_agrees_up_to_the_step_that_differs(#[case] spoil: fn(&mut Value)) {
    let (setup, events, film) = game();
    for (viewer, at) in [(0, 0), (1, 9), (2, PAGE * 2), (0, film.0[0].len() - 1)] {
        let mut film = film.clone();
        spoil(&mut film.0[viewer][at]);
        let told = check(&setup, &events, &mut film);
        assert_eq!(told.ends.len(), at, "{:?}", told.detail);
        let detail = told.detail.unwrap();
        assert!(
            detail.starts_with(&format!("step {at}, viewer {viewer}: ")),
            "{detail}"
        );
    }
}

#[test]
fn a_field_the_film_never_tells_is_an_addition() {
    let (setup, events, mut film) = game();
    let steps = film.0[0].len();
    for step in film.0.iter_mut().flatten() {
        step.as_object_mut().unwrap().remove("table");
    }
    let told = check(&setup, &events, &mut film);
    assert_eq!((told.ends.len(), told.detail), (steps, None));
}

#[rstest]
#[case::clauses_once_left_to_the_table("manual", json!([{ "text": "Draw a card." }]))]
#[case::the_mark_of_such_a_card("partial", json!(true))]
#[case::owed_as_it_resolves("manual_owed", json!(true))]
#[case::other_abilities("activated", json!([1, 2, 3]))]
#[case::other_tokens_to_make("tokens", json!([1]))]
fn a_card_that_is_worded_otherwise_is_no_difference(#[case] key: &str, #[case] was: Value) {
    let (setup, events, film) = game();
    // At every step, so that the key is known, and at one alone.
    for only in [None, Some(9)] {
        let mut film = film.clone();
        for steps in &mut film.0 {
            for (at, step) in steps.iter_mut().enumerate() {
                if only.is_none_or(|only| only == at) {
                    step["table"][key] = was.clone();
                }
            }
        }
        let told = check(&setup, &events, &mut film);
        assert_eq!((told.ends.len(), told.detail), (film.0[0].len(), None));
    }
}

#[test]
fn a_film_or_a_log_that_stops_ends_it() {
    let (setup, events, film) = game();
    let mut short = film.clone();
    short.0[1].truncate(PAGE + 2);
    assert_eq!(check(&setup, &events, &mut short).ends.len(), PAGE + 2);
    let mut short = film.clone();
    short.0[2].truncate(PAGE);
    assert_eq!(check(&setup, &events, &mut short).ends.len(), PAGE);

    // An event of the third step is lost: that step shows something else or does not fold.
    let ends = check(&setup, &events, &mut film.clone()).ends;
    let mut events = events;
    events.drain(ends[1]..ends[2] - 1);
    let told = check(&setup, &events, &mut film.clone());
    assert!(told.ends.len() <= 2, "{told:?}");
    assert!(told.detail.is_some());
}
