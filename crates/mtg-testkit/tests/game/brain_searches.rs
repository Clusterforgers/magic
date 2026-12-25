//! Goal: at a table that asks at the windows of a live game, every level of bot does in its own turn what it would
//! otherwise keep for an opponent's end step it is never asked at: it uses a permanent that finds a land, whatever the
//! land, the colours it lacks and the cards beside it, and spends mana that is left over unless an answer waits for it.
#![allow(clippy::unwrap_used, clippy::expect_used)]

use std::sync::Arc;

use mtg_cards::CardDefinition;
use mtg_core::card::CardType;
use mtg_core::color::Color;
use mtg_engine::decision::{Answer, PriorityAction};
use mtg_engine::turn::Step;
use mtg_engine::{Decision, Engine};
use mtg_testkit::bot::apply_answer;
use mtg_testkit::brain::knobs::{Knobs, with_knobs};
use mtg_testkit::brain::windows::{Seated, Windows, asked};
use mtg_testkit::brain::{HeuristicBot, Level, SeatBrain, Seen, Settings, brain};
use mtg_testkit::cards::{cost as mana, creature, forest, island, mountain, swamp};
use mtg_testkit::corpus::card;
use mtg_testkit::driver::Driver;
use mtg_testkit::scenario::{attached_to, ready};
use mtg_testkit::{Scenario, commander_fuzz_setup};
use rstest::rstest;

use crate::common::pid;

/// The rules of common sense before a search for a land had one of its own.
const BEFORE: f64 = 47.0;

/// The permanents of the corpus that are given up for a land, by what the search costs: nothing the turn needs, or mana.
const FREE: [&str; 4] = [
    "Evolving Wilds",
    "Terramorphic Expanse",
    "Fabled Passage",
    "Flooded Strand",
];
const PAID: [&str; 4] = [
    "Krosan Verge",
    "Myriad Landscape",
    "Blighted Woodland",
    "Wayfarer's Bauble",
];

/// The brain of `level` with the rules up to `sense` at the windows of a live table; the searching levels think a
/// small share of what they do in a game.
fn seated(level: Level, sense: f64) -> impl FnMut(&Decision, &Engine) -> Answer {
    let searching = |settings: Settings| {
        let mut settings = settings.paced();
        if let Some(deep) = &mut settings.deep {
            deep.work = deep.work.map(|work| work / 20);
            deep.iterations /= 20;
        }
        Box::new(HeuristicBot::new(7, pid(0), settings)) as Box<dyn SeatBrain>
    };
    let inner = match level {
        Level::Hard => searching(Settings::HARD),
        Level::VeryHard => searching(Settings::VERY_HARD),
        level => brain(level, 7, pid(0), false),
    };
    let mut seat = Seated {
        inner,
        windows: Windows::Live,
    };
    let mut knobs = Knobs::TUNED;
    knobs.sense = sense;
    move |decision, table| with_knobs(knobs, || seat.choose(decision, Some(table)))
}

/// Seat 0's turn 9 in its first main phase: four Forests and `finder` in play, `hand` in hand, basic lands to find.
fn table(finder: &str, hand: Vec<Arc<CardDefinition>>) -> Engine {
    let mut out = vec![ready(forest()); 4];
    out.push(ready(card(finder).unwrap()));
    let library = [forest(), island(), mountain(), swamp()];
    Scenario::new(4)
        .at(9, 0, Step::Main1)
        .hand(0, hand)
        .library(0, library.into_iter().cycle().take(40))
        .battlefield(0, out)
        .build()
        .unwrap()
}

/// Plays `engine` with `bot` on seat 0 up to turn `last`, the others idle, and names what it cast and used, in order.
fn plays(
    engine: Engine,
    last: u32,
    mut bot: impl FnMut(&Decision, &Engine) -> Answer,
) -> Vec<String> {
    let mut driver = Driver::new(engine).unwrap();
    let mut played = Vec::new();
    for _ in 0..600 {
        let decision = driver.decision().unwrap().clone();
        let state = driver.engine().state();
        if state.turn().number() > last {
            break;
        }
        let answer = if decision.player == pid(0) {
            bot(&decision, driver.engine())
        } else {
            Driver::passive_answer(&decision)
        };
        if decision.player == pid(0)
            && let Answer::Priority(
                PriorityAction::CastSpell(object)
                | PriorityAction::Activate(mtg_engine::abilities::AbilityRef { object, .. }),
            ) = &answer
        {
            played.push(state.object(*object).unwrap().card().name.clone());
        }
        driver.answer(answer).unwrap();
    }
    played
}

/// A hand with nothing to cast this turn, of a colour the Forests make or of one they do not.
fn hand(lacking: bool) -> Vec<Arc<CardDefinition>> {
    let color = if lacking { Color::Blue } else { Color::Green };
    vec![creature("Leviathan", 7, &[color], 8, 8)]
}

#[rstest]
fn a_land_is_searched_for_in_the_own_turn(
    #[values(Level::Normal, Level::Hard, Level::VeryHard)] level: Level,
    #[values(false, true)] lacking: bool,
) {
    for finder in FREE.into_iter().chain(PAID) {
        let used = plays(table(finder, hand(lacking)), 9, seated(level, 99.0));
        assert_eq!(used, [finder], "{level:?}, a colour lacking: {lacking}");
        // Without the rule a search that costs nothing waits for an end step the table never asks at.
        if FREE.contains(&finder) && level != Level::VeryHard {
            let used = plays(table(finder, hand(lacking)), 9, seated(level, BEFORE));
            assert!(used.is_empty(), "{finder} at {level:?}: {used:?}");
        }
    }
}

#[test]
fn the_random_level_uses_what_finds_a_land_too() {
    for finder in FREE.into_iter().chain(PAID) {
        let used = plays(table(finder, hand(true)), 21, seated(Level::Easy, 99.0));
        assert!(used.contains(&finder.to_owned()), "{finder}: {used:?}");
    }
}

/// A creature for two mana that grows whenever a land enters.
fn landfall() -> Arc<CardDefinition> {
    let grows = r#"{"Triggered":{"when":{"ZoneChange":{"what":[{"Type":"Land"},{"ControlledBy":"You"}],
        "to":"Battlefield"}},"effects":[{"PutCounters":{"on":"This","counter":"+1/+1"}}]}}"#;
    let printed = Arc::unwrap_or_clone(creature("Grazer", 1, &[Color::Green], 2, 2));
    Arc::new(printed.with_rules(serde_json::from_str(grows).unwrap()))
}

#[rstest]
fn a_creature_that_grows_with_lands_is_cast_before_the_search(
    #[values(Level::Normal, Level::Hard, Level::VeryHard)] level: Level,
) {
    for finder in FREE {
        let used = plays(table(finder, vec![landfall()]), 9, seated(level, 99.0));
        assert_eq!(used, ["Grazer", finder], "{level:?}");
    }
}

#[test]
fn a_search_that_costs_mana_waits_for_the_spells_of_the_turn() {
    for finder in PAID {
        let bear = creature("Bear", 1, &[Color::Green], 4, 4);
        let used = plays(table(finder, vec![bear]), 9, seated(Level::Normal, 99.0));
        assert_eq!(used[0], "Bear", "{finder}: {used:?}");
    }
}

/// An artifact with one activated ability, written as JSON.
fn device(name: &str, cost: &str, effect: &str) -> Arc<CardDefinition> {
    let rules = format!(r#"{{"Activated":{{"cost":{cost},"effects":[{effect}]}}}}"#);
    let device = CardDefinition::new(name)
        .with_type(CardType::Artifact)
        .with_mana_cost(mana(1, &[]));
    Arc::new(device.with_rules(serde_json::from_str(&rules).unwrap()))
}

/// What mana that is left over can go to: on the table, or in the hand.
fn outlets() -> Vec<(Arc<CardDefinition>, bool)> {
    let draw = r#"{"Draw":{}}"#;
    let store = r#"{"PutCounters":{"on":"This","counter":"charge"}}"#;
    vec![
        (
            device("Clue", r#"[{"Mana":"{2}"},"SacrificeSelf"]"#, draw),
            true,
        ),
        (device("Tome", r#"[{"Mana":"{2}"},"Tap"]"#, draw), true),
        (device("Vault", r#"[{"Mana":"{1}"},"Tap"]"#, store), true),
        (card("Consider").unwrap(), false),
        (card("Opt").unwrap(), false),
        (card("Brainstorm").unwrap(), false),
    ]
}

/// Seat 0's turn 9 in its second main phase with `lands` Islands, `outlet` in play or in hand and `hand`.
fn end_of_turn(
    (outlet, out): (Arc<CardDefinition>, bool),
    lands: usize,
    mut hand: Vec<Arc<CardDefinition>>,
) -> Engine {
    let mut board = vec![ready(island()); lands];
    if out {
        board.push(ready(outlet));
    } else {
        hand.push(outlet);
    }
    Scenario::new(4)
        .at(9, 0, Step::Main2)
        .hand(0, hand)
        .library(0, vec![island(); 40])
        .battlefield(0, board)
        .build()
        .unwrap()
}

#[rstest]
fn mana_left_over_is_spent_in_the_own_turn(
    #[values(Level::Normal, Level::Hard, Level::VeryHard)] level: Level,
) {
    for outlet in outlets() {
        let name = outlet.0.name.clone();
        let used = plays(end_of_turn(outlet, 6, Vec::new()), 9, seated(level, 99.0));
        assert_eq!(used, [name], "{level:?}");
    }
}

#[rstest]
#[case::too_few(2, false)]
#[case::enough_for_both(3, true)]
fn mana_an_answer_waits_for_is_not_left_over(#[case] lands: usize, #[case] spent: bool) {
    let answer = vec![card("Counterspell").unwrap()];
    let table = end_of_turn(outlets().swap_remove(2), lands, answer);
    let used = plays(table, 9, seated(Level::Normal, 99.0));
    assert_eq!(!used.is_empty(), spent, "{used:?}");
}

#[test]
fn an_equipment_that_costs_nothing_to_move_stays_where_it_is() {
    let bear = |name: &str| creature(name, 1, &[Color::Green], 2, 2);
    let creatures = [ready(bear("Bear")), ready(bear("Bear"))];
    let greaves = attached_to(ready(card("Lightning Greaves").unwrap()), 0, 0);
    let table = Scenario::new(4)
        .at(9, 0, Step::Main2)
        .library(0, vec![island(); 40])
        .battlefield(0, creatures.into_iter().chain([greaves]))
        .build()
        .unwrap();
    let used = plays(table, 9, seated(Level::Normal, 99.0));
    assert!(used.is_empty(), "{used:?}");
}

#[test]
fn only_a_land_that_makes_mana_is_a_source() {
    let lands = [
        ("Evolving Wilds", false),
        ("Flooded Strand", false),
        ("Fabled Passage", false),
        ("Krosan Verge", true),
        ("Command Tower", true),
        ("Ash Barrens", true),
    ];
    for (name, makes) in lands {
        let engine = table(name, Vec::new());
        let seen = Seen::new(engine.state(), pid(0));
        for body in seen.bodies().iter().filter(|b| b.controller == pid(0)) {
            let own = &engine.state().object(body.id).unwrap().card().name;
            assert_eq!(body.source, own != name || makes, "{own} beside {name}");
        }
    }
}

#[test]
fn a_live_table_asks_no_seat_outside_its_windows() {
    // Every priority of random games: an own main phase, combat as it is declared, or another seat's object to answer.
    let (mut live, mut passed) = (0, 0);
    for seed in 0..4 {
        let mut engine = Engine::new(commander_fuzz_setup(4, seed).unwrap()).unwrap();
        let mut bots: Vec<_> = (0..4)
            .map(|seat| brain(Level::Easy, seed, pid(seat), false))
            .collect();
        for _ in 0..1_500 {
            let Some(decision) = engine.decision().cloned() else {
                break;
            };
            let state = engine.state();
            if matches!(decision.kind, mtg_engine::DecisionKind::Priority(_)) {
                let foreign = state
                    .stack()
                    .iter()
                    .any(|id| state.object(*id).unwrap().controller() != decision.player);
                let ask = asked(state, &decision, Windows::Live);
                let step = state.turn().step();
                assert!(!ask || foreign || step != Step::End && step != Step::Upkeep);
                assert!(asked(state, &decision, Windows::All));
                (live, passed) = (live + i32::from(ask), passed + i32::from(!ask));
            } else {
                assert!(asked(state, &decision, Windows::Live));
            }
            let answer = bots[decision.player.index()].choose(&decision, Some(&engine));
            apply_answer(&mut engine, &decision, answer).unwrap();
        }
    }
    assert!(live > 20 && passed > live, "{live} asked, {passed} passed");
}
