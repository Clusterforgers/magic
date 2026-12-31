//! Goal: the bots see a known combo come from what a seat may know alone: a player is nearer to one with each card, each
//! mana source, each card drawn and each tutor played, a card another replaces is worth less, what the deck cannot hold
//! counts for nothing, tables that differ only in hidden cards give the same nearness and the same answers, and the decks
//! the bots are measured on hold combos or hold none.
#![allow(clippy::unwrap_used, clippy::expect_used)]

use std::sync::Arc;

use mtg_cards::CardDefinition;
use mtg_cards::value::CounterKind;
use mtg_engine::format::Commander;
use mtg_engine::rng::GameRng;
use mtg_engine::turn::Step;
use mtg_engine::{Engine, GameResult, PresetPermanent};
use mtg_testkit::Scenario;
use mtg_testkit::bot::apply_answer;
use mtg_testkit::brain::combo::{Near, near, piece, piece_worth, tutor_worth, worst};
use mtg_testkit::brain::knobs::{Knobs, Rule, follows, with_knobs};
use mtg_testkit::brain::suite::{Theme, cases, run};
use mtg_testkit::brain::{Level, Seen, brain};
use mtg_testkit::cards::{island, mountain, plains, swamp};
use mtg_testkit::commander_cards::{combo_deck, combo_setup, combos_among};
use mtg_testkit::corpus::card;
use mtg_testkit::scenario::{ready, sick, tapped, with_counters};
use rstest::rstest;

use crate::common::pid;

const BLOOD: &str = "Exquisite Blood";
const CLERIC: &str = "Starscape Cleric";
const HELM: &str = "Helm of the Host";
const GODO: &str = "Godo, Bandit Warlord";
const ORACLE: &str = "Thassa's Oracle";
const CONSULTATION: &str = "Demonic Consultation";

/// `work` with the rules on combos in play.
fn playing<T>(work: impl FnOnce() -> T) -> T {
    let knobs = Knobs {
        combos: 1.0,
        ..Knobs::TUNED
    };
    with_knobs(knobs, work)
}

/// What a player has: permanents, hand, graveyard, library and commander by name, and untapped lands.
#[derive(Default, Clone)]
struct Has {
    table: Vec<&'static str>,
    hand: Vec<&'static str>,
    grave: Vec<&'static str>,
    library: Vec<&'static str>,
    leader: Option<&'static str>,
    lands: usize,
}

fn cards(names: &[&str]) -> Vec<Arc<CardDefinition>> {
    names.iter().map(|name| card(name).unwrap()).collect()
}

/// A table of two where `player` has `has`, in the main phase of the other one.
fn table(player: usize, has: &Has) -> Engine {
    let mut board: Vec<_> = (0..has.lands).map(|_| ready(swamp())).collect();
    board.extend(cards(&has.table).into_iter().map(ready));
    let library = cards(&has.library).into_iter();
    let mut scenario = Scenario::new(2)
        .format(Arc::new(Commander))
        .at(8, 1 - player, Step::Main1)
        .battlefield(player, board)
        .hand(player, cards(&has.hand))
        .graveyard(player, cards(&has.grave))
        .library(player, library.chain((0..40).map(|_| swamp())));
    if let Some(leader) = has.leader {
        scenario = scenario.commanders(player, cards(&[leader]));
    }
    scenario.build().unwrap()
}

/// How near `player` is, seen by seat 0.
fn nearness(engine: &Engine, player: usize) -> Near {
    let seen = Seen::new(engine.state(), pid(0));
    near(&seen, pid(player), &seen.bodies())
}

/// The first of each pair is further from its win than the second.
#[rstest]
#[case::nothing_then_one_card(Has::default(), Has { table: vec![BLOOD], ..Has::default() })]
#[case::one_card_then_both(
    Has { table: vec![BLOOD], ..Has::default() },
    Has { table: vec![BLOOD, CLERIC], ..Has::default() }
)]
#[case::the_mana(
    Has { table: vec![HELM], leader: Some(GODO), lands: 3, ..Has::default() },
    Has { table: vec![HELM], leader: Some(GODO), lands: 9, ..Has::default() }
)]
#[case::the_cards_drawn(
    Has { table: vec![BLOOD], hand: vec!["Forest"], lands: 6, ..Has::default() },
    Has { table: vec![BLOOD], hand: vec!["Forest"; 6], lands: 6, ..Has::default() }
)]
#[case::the_tutors_played(
    Has { table: vec![BLOOD], hand: vec!["Forest"; 2], lands: 6, ..Has::default() },
    Has { table: vec![BLOOD], hand: vec!["Forest"; 2], grave: vec!["Mastermind's Acquisition"], lands: 6, ..Has::default() }
)]
#[case::a_leader_in_the_command_zone(
    Has { table: vec![HELM], lands: 9, ..Has::default() },
    Has { table: vec![HELM], leader: Some(GODO), lands: 9, ..Has::default() }
)]
fn each_step_brings_an_opponent_nearer(#[case] far: Has, #[case] close: Has) {
    let [far, close] = [far, close].map(|has| nearness(&table(1, &has), 1).peril());
    assert!(far < close, "{far} is not below {close}");
}

/// The seat knows its own hand and which cards its deck still holds.
#[rstest]
#[case::the_other_card_drawn(
    Has { table: vec![BLOOD], library: vec![CLERIC], lands: 5, ..Has::default() },
    Has { table: vec![BLOOD], hand: vec![CLERIC], lands: 5, ..Has::default() }
)]
#[case::the_other_card_in_the_deck(
    Has { table: vec![BLOOD], lands: 5, ..Has::default() },
    Has { table: vec![BLOOD], library: vec![CLERIC], lands: 5, ..Has::default() }
)]
#[case::a_tutor_in_hand(
    Has { table: vec![BLOOD], library: vec![CLERIC], lands: 5, ..Has::default() },
    Has { table: vec![BLOOD], library: vec![CLERIC], hand: vec!["Mastermind's Acquisition"], lands: 5, ..Has::default() }
)]
fn each_step_brings_the_seat_nearer(#[case] far: Has, #[case] close: Has) {
    let [far, close] = [far, close].map(|has| nearness(&table(0, &has), 0).peril());
    assert!(far < close, "{far} is not below {close}");
}

/// A card that is part of no combo here frightens nobody: alone, with the wrong partner, or under a commander of colours
/// that shut the partner out.
#[rstest]
#[case::no_piece(Has { table: vec!["Grizzly Bears"], lands: 8, ..Has::default() })]
#[case::colours_shut_it_out(Has { table: vec![HELM], leader: Some("Omnath, Locus of Mana"), lands: 2, ..Has::default() })]
#[case::its_partner_is_gone(Has { table: vec![CONSULTATION], ..Has::default() })]
fn a_decoy_is_no_way_to_a_combo(#[case] has: Has) {
    let engine = table(1, &has);
    let combos = nearness(&engine, 1);
    let godo = piece(&card(GODO).unwrap());
    assert!(combos.lines.iter().all(|line| line.missing != godo));
    let real = Has {
        table: vec![BLOOD, CLERIC],
        lands: 8,
        ..Has::default()
    };
    assert!(combos.peril() < 0.25 * nearness(&table(1, &real), 1).peril());
}

/// What hangs on a card is less once a second one does the same, and the card both need is worth the most.
#[test]
fn the_piece_that_cannot_be_replaced_is_worth_the_most() {
    let worth = |on_table: &[&str], name: &str| {
        let board = cards(on_table).into_iter().map(sick);
        let scenario = Scenario::new(2).at(8, 0, Step::Main1);
        let engine = scenario.battlefield(1, board).build().unwrap();
        let seen = Seen::new(engine.state(), pid(0));
        piece_worth(&seen, &card(name).unwrap(), pid(1), &seen.bodies())
    };
    let (one, two) = ([BLOOD, CLERIC], [BLOOD, CLERIC, "Sanguine Bond"]);
    assert!(worth(&two, CLERIC) < 0.8 * worth(&one, CLERIC));
    assert!(worth(&two, BLOOD) > 1.5 * worth(&two, CLERIC));
    assert!(worth(&two, "Swamp").abs() < f64::EPSILON);
}

/// A tutor is worth something to a seat one card short, and nothing where there is no combo to find.
#[rstest]
#[case::one_short(vec![CLERIC], true)]
#[case::the_deck_holds_it_not(vec!["Grizzly Bears"], false)]
fn a_tutor_is_worth_what_it_finds(#[case] library: Vec<&'static str>, #[case] pays: bool) {
    let engine = table(
        0,
        &Has {
            table: vec![BLOOD],
            library,
            lands: 5,
            ..Has::default()
        },
    );
    let seen = Seen::new(engine.state(), pid(0));
    assert_eq!(tutor_worth(&seen, pid(0), &seen.bodies()) > 1.0, pays);
}

/// Seat 0's main phase with answers in hand against a player one card short of a win whose hand and library hold `hidden`:
/// the public counts are the same whatever they are.
fn veiled(hidden: &[&str]) -> Engine {
    let mut own: Vec<_> = (0..3).map(|_| ready(swamp())).collect();
    own.extend([ready(island()), ready(island()), ready(plains())]);
    own.push(ready(card("Serra Angel").unwrap()));
    let mut theirs: Vec<_> = (0..5).map(|_| tapped(swamp())).collect();
    theirs.extend(cards(&[BLOOD, "Grizzly Bears"]).into_iter().map(ready));
    let dealt = |n: usize| -> Vec<_> { hidden.iter().cycle().take(n).copied().collect() };
    Scenario::new(3)
        .at(8, 0, Step::Main1)
        .hand(
            0,
            cards(&["Murder", "Counterspell", "Sign in Blood", "Utter End"]),
        )
        .battlefield(0, own)
        .battlefield(1, theirs)
        .graveyard(1, cards(&["Mastermind's Acquisition"]))
        .hand(1, cards(&dealt(4)))
        .library(1, cards(&dealt(30)))
        .battlefield(2, (0..4).map(|_| ready(mountain())))
        .hand(2, cards(&dealt(5)))
        .library(2, cards(&dealt(30)))
        .build()
        .unwrap()
}

/// Hidden cards of every sort: the missing piece itself, other wins, tutors, lands.
const HIDDEN: [&[&str]; 5] = [
    &["Forest"],
    &[CLERIC, "Sanguine Bond"],
    &[ORACLE, CONSULTATION],
    &["Gamble", "Worldly Tutor"],
    &[HELM, GODO, "Grizzly Bears"],
];

/// Tables that differ in every hidden card of the other seats, their deck lists with them.
#[test]
fn nearness_reads_no_hidden_card() {
    let told: Vec<_> = HIDDEN
        .iter()
        .map(|hidden| {
            let engine = veiled(hidden);
            let seen = Seen::new(engine.state(), pid(0));
            let bodies = seen.bodies();
            let each = [1, 2].map(|player| near(&seen, pid(player), &bodies));
            let blood = piece_worth(&seen, &card(BLOOD).unwrap(), pid(1), &bodies);
            assert!(blood > 0.0, "nothing hangs on the piece in play");
            (each, blood, worst(&seen, &bodies))
        })
        .collect();
    assert!(told.windows(2).all(|two| two[0] == two[1]), "{told:?}");
}

/// The answers of a seat through its turn at those tables, the others passing.
#[rstest]
fn no_answer_hangs_on_a_hidden_card(#[values(Level::Easy, Level::Normal)] level: Level) {
    let answers: Vec<Vec<_>> = HIDDEN
        .iter()
        .map(|hidden| {
            let mut engine = veiled(hidden);
            let mut bot = brain(level, 5, pid(0), false);
            let mut said = Vec::new();
            for _ in 0..12 {
                let decision = engine.decision().cloned().unwrap();
                if decision.player != pid(0) {
                    break;
                }
                let answer = playing(|| bot.choose(&decision, Some(&engine)));
                said.push(format!("{answer:?}"));
                apply_answer(&mut engine, &decision, answer).unwrap();
            }
            said
        })
        .collect();
    assert_ne!(
        answers[0],
        Vec::<String>::new(),
        "the seat was asked nothing"
    );
    assert!(
        answers.windows(2).all(|two| two[0] == two[1]),
        "{answers:#?}"
    );
}

/// Whole games of decks with combos, asked again at tables where the hidden cards lie elsewhere.
#[rstest]
fn an_answer_in_a_game_of_combos_depends_on_nothing_hidden(#[values(1, 2, 3)] seed: u64) {
    let mut table = Engine::new(combo_setup(4, seed, true).unwrap()).unwrap();
    for asked in 0..300u64 {
        let Some(decision) = table.decision().cloned() else {
            break;
        };
        let says = |engine: &Engine| {
            let mut bot = brain(Level::Normal, 3, decision.player, false);
            playing(|| bot.choose(&decision, Some(engine)))
        };
        let answer = says(&table);
        let mut other = table.clone();
        other.redeal(decision.player, asked);
        assert_eq!(answer, says(&other), "at answer {asked} to {decision:?}");
        apply_answer(&mut table, &decision, answer).unwrap();
    }
}

/// The decks of the measured games: some combos whole and tutors for them, or none whole.
#[rstest]
fn the_decks_hold_combos_or_none(#[values(1, 2, 3, 4, 5, 6)] seed: u64) {
    for whole in [true, false] {
        let mut rng = GameRng::substream(seed, 1);
        let (mut deck, commander) = combo_deck(&mut rng, whole).unwrap();
        assert_eq!(deck.len(), 99);
        deck.push(commander);
        let found = combos_among(&deck).len();
        assert_eq!(found >= 3, whole, "{found} combos");
        assert_eq!(found == 0, !whole, "{found} combos");
    }
}

/// Each rule on combos decides a case of the suite alone: it holds with all of them and falls with that one left out.
#[rstest]
#[case::whom_to_attack(Rule::Nearing, "attack_the_quiet_one_who_wins_next_turn")]
#[case::what_to_remove(Rule::Pieces, "exile_the_piece_that_wins_next_turn")]
#[case::what_to_counter(Rule::Stops, "counter_the_tutor_for_the_last_card")]
#[case::what_to_keep(Rule::Kept, "hold_the_counter_for_the_last_card")]
#[case::when_to_answer(Rule::Timely, "keep_the_exile_until_the_partner_comes")]
#[case::the_seats_own_way(Rule::Assemble, "win_with_the_two_cards_in_hand")]
#[case::its_own_pieces(Rule::Shield, "give_up_the_bigger_creature_not_the_piece")]
fn each_rule_can_be_left_out_alone(#[case] rule: Rule, #[case] name: &str) {
    let all = cases();
    let case = all.iter().find(|case| case.name == name).unwrap();
    let passes = |without: f64| {
        let knobs = Knobs {
            without,
            combos: 1.0,
            ..Knobs::TUNED
        };
        let mut bot = brain(Level::Normal, 7, pid(0), false);
        with_knobs(knobs, || run(case, bot.as_mut()))
            .unwrap()
            .passed
    };
    assert!(passes(0.0), "{name} falls with every rule in play");
    assert!(
        !passes(f64::from(rule as u32)),
        "{name} holds without {rule:?}"
    );
}

/// The cases of combos hold where the rules on whom to attack are in play for every level and where they are not.
#[rstest]
fn the_cases_hold_with_and_without_aim(
    #[values(Level::Normal, Level::Hard)] level: Level,
    #[values(0.0, 1.0)] aim: f64,
) {
    let knobs = Knobs {
        aim,
        combos: 1.0,
        ..Knobs::TUNED
    };
    let of_combos = cases()
        .into_iter()
        .filter(|case| case.theme == Theme::Combo);
    let failed: Vec<_> = of_combos
        .filter(|case| {
            let mut bot = brain(level, 7, pid(0), false);
            !with_knobs(knobs, || run(case, bot.as_mut()))
                .unwrap()
                .passed
        })
        .map(|case| case.name)
        .collect();
    assert!(failed.is_empty(), "{failed:?}");
}

/// A combo that lay whole before its player for a turn, with the mana it takes, and was left alone frightens less than
/// one whose last card has just come.
#[rstest]
#[case::a_drain(BLOOD, CLERIC, 0)]
#[case::a_combat_after_every_combat("Combat Celebrant", HELM, 6)]
fn a_combo_left_alone_frightens_less(#[case] old: &str, #[case] new: &str, #[case] mana: usize) {
    let made = |last: fn(Arc<CardDefinition>) -> PresetPermanent| {
        let mut board: Vec<_> = (0..mana).map(|_| ready(mountain())).collect();
        board.extend([ready(card(old).unwrap()), last(card(new).unwrap())]);
        let scenario = Scenario::new(2).at(8, 0, Step::Main1);
        let engine = scenario.battlefield(1, board).build().unwrap();
        nearness(&engine, 1).peril()
    };
    let (left_alone, feared) = (made(ready), made(sick));
    assert!(left_alone < feared, "{left_alone} is not below {feared}");
}

/// The answers of seat 0 in its turn at `engine` until the game or the turn ends; whether it won, and how many.
fn turn_of(mut engine: Engine, level: Level) -> (bool, usize) {
    let seats = engine.state().players().len();
    let mut bots: Vec<_> = (0..seats)
        .map(|seat| brain(level, 11, pid(seat), false))
        .collect();
    let turn = engine.state().turn().number();
    let mut asked = 0;
    while let Some(decision) = engine.decision().cloned() {
        if engine.state().turn().number() != turn {
            break;
        }
        let bot = &mut bots[decision.player.index()];
        let answer = playing(|| bot.choose(&decision, Some(&engine)));
        apply_answer(&mut engine, &decision, answer).unwrap();
        asked += usize::from(decision.player == pid(0));
        assert!(asked < 2_000, "the turn does not end");
    }
    let won = matches!(engine.result(), Some(GameResult::Winner(seat)) if seat == pid(0));
    (won, asked)
}

/// Seat 0 with a combo of an ability that hurts and gives back, a round of which takes one life; `counters` on it.
fn drain_table(seats: usize, life: i32, counters: u32, mana: usize) -> Engine {
    let mut board: Vec<_> = (0..mana).map(|_| ready(plains())).collect();
    board.push(ready(card("Heliod, Sun-Crowned").unwrap()));
    let ballista = ready(card("Walking Ballista").unwrap());
    board.push(with_counters(ballista, CounterKind::plus_one(), counters));
    let mut scenario = Scenario::new(seats)
        .at(8, 0, Step::Main1)
        .battlefield(0, board);
    for seat in 1..seats {
        scenario = scenario.life(seat, life);
    }
    for seat in 0..seats {
        scenario = scenario.library(seat, (0..20).map(|_| swamp()));
    }
    scenario.build().unwrap()
}

/// The ability is used until every opponent is dead, whatever they have left.
#[rstest]
fn the_seat_repeats_its_combo_until_it_wins(
    #[values(Level::Normal, Level::Hard)] level: Level,
    #[values((2, 7), (2, 40), (3, 20), (4, 40))] table: (usize, i32),
) {
    let (seats, life) = table;
    let (won, asked) = turn_of(drain_table(seats, life, 2, 2), level);
    assert!(won, "{seats} seats at {life} life, {asked} answers");
}

/// Without the mana that starts it nothing goes round, and the turn ends.
#[rstest]
#[case::one_counter(1, 0)]
#[case::some(3, 0)]
#[case::one_mana(2, 1)]
fn a_combo_that_does_not_start_ends_the_turn(#[case] counters: u32, #[case] mana: usize) {
    let (won, asked) = turn_of(drain_table(2, 40, counters, mana), Level::Normal);
    assert!(!won);
    assert!(asked < 60, "{asked} answers");
}

/// Without the knob none of the rules is followed, whatever else is asked for.
#[rstest]
fn the_rules_on_combos_wait_for_their_knob(#[values(0.0, 1.0)] aim: f64) {
    let all = [
        Rule::Nearing,
        Rule::Pieces,
        Rule::Stops,
        Rule::Kept,
        Rule::Timely,
        Rule::Assemble,
        Rule::Shield,
    ];
    for (combos, followed) in [(0.0, 0), (1.0, all.len())] {
        let knobs = Knobs {
            aim,
            combos,
            ..Knobs::TUNED
        };
        let count = || all.iter().filter(|rule| follows(**rule)).count();
        assert_eq!(with_knobs(knobs, count), followed);
    }
}
