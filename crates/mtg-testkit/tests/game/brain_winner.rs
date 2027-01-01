//! Goal: the model of who wins reads what its seat may know alone: at tables that differ only in which unseen cards lie in
//! a hand, how a library is ordered or which card lies face down, all it reads is the same, through whole games and with
//! the lists known or not; bots that judge by it answer the same there too. The chances are shares of one, whoever sits
//! where, and more of what wins games brings a higher one.
#![allow(clippy::unwrap_used)]

use mtg_core::color::Color;
use mtg_core::house::HouseRules;
use mtg_engine::Engine;
use mtg_engine::decision::{Answer, DecisionKind, PayChoice, PriorityAction};
use mtg_engine::turn::Step;
use mtg_testkit::Scenario;
use mtg_testkit::bot::{RandomBot, apply_answer};
use mtg_testkit::brain::combo::decks::{Shelves, Unseen, knowing, knowing_from, unseen};
use mtg_testkit::brain::eval::facing;
use mtg_testkit::brain::knobs::{Knobs, with_knobs};
use mtg_testkit::brain::threat::aim_worths;
use mtg_testkit::brain::winner::{Table, chance, dangers, model, read};
use mtg_testkit::brain::{Level, Seen, brain};
use mtg_testkit::brain_decks::{Duel, duel_setup};
use mtg_testkit::cards::{island, land, plains, swamp};
use mtg_testkit::commander_cards::combo_setup;
use mtg_testkit::corpus::card;
use mtg_testkit::pilot_decks::pilot_setup;
use mtg_testkit::scenario::ready;
use rstest::rstest;

use crate::common::pid;

/// What the model reads for `seat` at `engine`, the lists of the others `known` or not.
fn told(engine: &Engine, seat: usize, known: bool) -> Table {
    let seen = Seen::new(engine.state(), pid(seat));
    knowing(&seen, |_| known, || read(&seen, &seen.bodies()))
}

/// What `seen`'s seat knows to be unseen of each deck.
fn lists(seen: &Seen<'_>) -> Vec<Option<Unseen>> {
    let players = seen.state().players().iter();
    players.map(|p| unseen(seen, p.id())).collect()
}

/// The game of a kind of table.
fn game(kind: &str, seed: u64) -> Engine {
    let setup = match kind {
        "duel" => {
            let decks = [Duel::Dimir, Duel::ALL[usize::try_from(seed).unwrap() % 5]];
            duel_setup(&decks, seed, HouseRules::default()).unwrap()
        }
        "combos" => combo_setup(4, seed, true).unwrap(),
        _ => pilot_setup(3, seed, 1).unwrap(),
    };
    Engine::new(setup).unwrap()
}

#[rstest]
fn nothing_read_hangs_on_unseen_cards(
    #[values("duel", "combos", "pilot")] kind: &str,
    #[values(1, 2, 3)] seed: u64,
) {
    let mut table = game(kind, seed);
    let seats = table.state().players().len();
    let mut bots: Vec<_> = (0..seats)
        .map(|seat| brain(Level::Easy, seed, pid(seat), false))
        .collect();
    let mut read = 0;
    let mut shelves: Vec<Shelves> = vec![Shelves::default(); seats];
    for asked in 0..1_500_u64 {
        let Some(decision) = table.decision().cloned() else {
            break;
        };
        if asked % 25 == 0 {
            let seat = decision.player;
            let mut other = table.clone();
            other.redeal(seat, asked);
            for known in [true, false] {
                let here = told(&table, seat.index(), known);
                assert_eq!(here, told(&other, seat.index(), known), "answer {asked}");
                read += 1;
            }
        }
        // The lists a seat keeps from answer to answer are those it would read afresh.
        let seat = decision.player.index();
        let seen = Seen::new(table.state(), pid(seat));
        let kept = knowing_from(&mut shelves[seat], &seen, |_| true, || lists(&seen));
        assert_eq!(kept, knowing(&seen, |_| true, || lists(&seen)));
        let answer = bots[seat].choose(&decision, Some(&table));
        apply_answer(&mut table, &decision, answer).unwrap();
    }
    assert!(read > 20, "the game was too short to tell");
}

/// Seat 1 plays Lightform, which puts the top card of its library onto the battlefield face down, from a library with
/// `top` above and `below` under it.
fn manifested(top: &str, below: &str) -> Engine {
    let mut library = vec![card(top).unwrap(), card(below).unwrap()];
    library.extend((0..10).map(|_| plains()));
    let mut lands: Vec<_> = (0..3).map(|_| ready(plains())).collect();
    lands.push(ready(card("Exquisite Blood").unwrap()));
    let mut engine = Scenario::new(2)
        .at(7, 1, Step::Main1)
        .battlefield(1, lands)
        .hand(1, [card("Lightform").unwrap()])
        .library(1, library)
        .battlefield(0, (0..4).map(|_| ready(swamp())))
        .library(0, (0..10).map(|_| island()))
        .build()
        .unwrap();
    let face_down = |engine: &Engine| {
        let field = engine.state().zone(mtg_engine::zones::Zone::Battlefield);
        let object = |id| engine.state().object(id).unwrap();
        field.iter().any(|id| object(*id).face_down().is_some())
    };
    for _ in 0..30 {
        if face_down(&engine) {
            return engine;
        }
        let decision = engine.decision().cloned().unwrap();
        let answer = match &decision.kind {
            DecisionKind::Priority(options) => Answer::Priority(
                options
                    .castable
                    .first()
                    .map_or(PriorityAction::Pass, |id| PriorityAction::CastSpell(*id)),
            ),
            DecisionKind::PayMana(_) => Answer::PayMana(PayChoice::Auto),
            _ => RandomBot::new(1, 1).choose(&decision),
        };
        apply_answer(&mut engine, &decision, answer).unwrap();
    }
    panic!("nothing lies face down");
}

#[rstest]
#[case::a_combo("Starscape Cleric", "Grizzly Bears")]
#[case::a_tutor("Demonic Tutor", "Forest")]
#[case::an_answer("Counterspell", "Serra Angel")]
fn a_face_down_card_is_not_told(
    #[case] one: &str,
    #[case] other: &str,
    #[values(true, false)] known: bool,
) {
    let here = told(&manifested(one, other), 0, known);
    let there = told(&manifested(other, one), 0, known);
    assert_eq!(here, there);
}

/// What a bot that judges by the model says as `game` of `kind` goes on, at every seat's questions, beside what it says
/// with the unseen cards dealt anew.
#[rstest]
fn a_bot_that_judges_by_the_model_goes_by_nothing_hidden(
    #[values("duel", "combos")] kind: &str,
    #[values(1, 2)] seed: u64,
) {
    let knobs = Knobs {
        winner: 2.0,
        winner_aim: 1.0,
        ..Knobs::TUNED
    };
    let mut table = game(kind, seed);
    for asked in 0..250_u64 {
        let Some(decision) = table.decision().cloned() else {
            break;
        };
        let says = |table: &Engine| {
            let mut bot = brain(Level::Normal, 3, decision.player, false);
            with_knobs(knobs, || bot.choose(&decision, Some(table)))
        };
        let answer = says(&table);
        if asked % 3 == 0 {
            let mut other = table.clone();
            other.redeal(decision.player, asked);
            assert_eq!(answer, says(&other), "answer {asked} to {decision:?}");
        }
        apply_answer(&mut table, &decision, answer).unwrap();
    }
}

/// A side of a made table: life, lands, creatures and cards in hand.
type Has = (i32, usize, usize, usize);

fn made(sides: &[Has]) -> Engine {
    let mut scenario = Scenario::new(sides.len()).at(12, 0, Step::Main1);
    for (seat, (life, lands, creatures, hand)) in sides.iter().enumerate() {
        let mut board: Vec<_> = (0..*lands).map(|_| ready(swamp())).collect();
        board.extend((0..*creatures).map(|_| ready(card("Serra Angel").unwrap())));
        scenario = scenario
            .life(seat, *life)
            .battlefield(seat, board)
            .hand(seat, (0..*hand).map(|_| island()))
            .library(seat, (0..30).map(|_| island()));
    }
    scenario.build().unwrap()
}

/// The chance the model gives seat 1, as seat 0 reads the table.
fn chance_of_the_next(sides: &[Has]) -> f64 {
    let engine = made(sides);
    let table = told(&engine, 0, false);
    let chances = model().chances(&table);
    assert!((chances.iter().sum::<f64>() - 1.0).abs() < 1e-9);
    chances[1]
}

#[rstest]
#[case::life((8, 5, 1, 3), (30, 5, 1, 3))]
#[case::creatures((20, 5, 0, 3), (20, 5, 3, 3))]
#[case::cards((20, 5, 1, 0), (20, 5, 1, 6))]
#[case::lands((20, 2, 1, 3), (20, 7, 1, 3))]
fn more_of_what_wins_is_a_better_chance(
    #[case] less: Has,
    #[case] more: Has,
    #[values(2, 3, 4)] seats: usize,
) {
    let table = |own: Has| {
        let mut sides = vec![(20, 5, 1, 3); seats];
        sides[1] = own;
        sides
    };
    assert!(chance_of_the_next(&table(more)) > chance_of_the_next(&table(less)));
}

#[rstest]
fn the_dangers_part_as_the_chances_do(#[values(2, 3, 4)] seats: usize) {
    let sides: Vec<Has> =
        [(20, 5, 1, 3), (9, 4, 0, 1), (30, 7, 3, 4), (20, 3, 2, 2)][..seats].into();
    let engine = made(&sides);
    let seen = Seen::new(engine.state(), pid(0));
    let dangers: Vec<f64> = dangers(&seen, &seen.bodies())
        .into_iter()
        .map(|(_, danger)| danger)
        .collect();
    let shares = mtg_testkit::brain::threat::chances(&dangers);
    assert!((shares[0] - chance(&seen)).abs() < 1e-4);
}

/// Where the model counts at every table, the knob tells who aims by its chances among several opponents: no one at 0, a
/// brain that does not search ahead at 1, every brain at 2.
#[rstest]
fn the_knob_tells_who_aims_by_the_model(
    #[values(3, 4)] seats: usize,
    #[values(false, true)] ahead: bool,
    #[values(0.0, 1.0, 2.0)] knob: f64,
) {
    let sides: [Has; 4] = [(20, 5, 1, 3), (20, 5, 4, 3), (20, 5, 1, 6), (9, 4, 0, 1)];
    let engine = made(&sides[..seats]);
    let seen = Seen::new(engine.state(), pid(0));
    let (players, bodies) = (seen.alive(), seen.bodies());
    let worths = |winner_aim: f64| {
        let knobs = Knobs {
            winner_aim,
            winner_from: 0.0,
            ..Knobs::TUNED
        };
        let read = || aim_worths(&seen, &players, &bodies);
        with_knobs(knobs, || facing(&seen, ahead, read))
    };
    let asks = knob > if ahead { 1.5 } else { 0.5 };
    assert_eq!(worths(knob) != worths(0.0), asks);
    if asks {
        // Every player's lean by the rivalry is the same at an even start.
        let by_model: Vec<f64> = dangers(&seen, &bodies).iter().map(|d| d.1).collect();
        for (worth, danger) in worths(knob).iter().zip(&by_model) {
            assert!((worth - danger).abs() < 1.0, "{worth} for {danger}");
        }
    }
}

/// As tuned, every brain aims by the model once an opponent is near a known combo, and by the danger at any other table.
#[rstest]
#[case::two_pieces(&["Exquisite Blood", "Sanguine Bond"], true)]
#[case::no_piece(&["Glorious Anthem", "Phyrexian Arena"], false)]
fn the_model_aims_only_where_an_opponent_is_near_a_combo(
    #[case] theirs: &[&str],
    #[case] near: bool,
    #[values(false, true)] ahead: bool,
) {
    let lands = |color| (0..6).map(move |_| ready(land(color)));
    let pieces = theirs.iter().map(|name| ready(card(name).unwrap()));
    let engine = Scenario::new(3)
        .at(8, 0, Step::Main1)
        .battlefield(0, lands(Color::Green).collect::<Vec<_>>())
        .battlefield(1, lands(Color::Black).chain(pieces).collect::<Vec<_>>())
        .battlefield(2, lands(Color::Green).collect::<Vec<_>>())
        .build()
        .unwrap();
    let seen = Seen::new(engine.state(), pid(0));
    let (players, bodies) = (seen.alive(), seen.bodies());
    let worths = |winner_aim: f64| {
        let knobs = Knobs {
            winner_aim,
            ..Knobs::TUNED
        };
        let read = || aim_worths(&seen, &players, &bodies);
        with_knobs(knobs, || facing(&seen, ahead, read))
    };
    assert_eq!(worths(Knobs::TUNED.winner_aim) != worths(0.0), near);
}
