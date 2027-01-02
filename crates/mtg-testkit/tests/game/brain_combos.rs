//! Goal: the bots see a known combo come from what a seat may know alone: a player is nearer to one with each card, each
//! mana source, each card drawn and each tutor played, a card another replaces is worth less, what the deck cannot hold
//! counts for nothing. Tables with the same deck lists give the same nearness and the same answers whichever cards lie in
//! hand; Hard and Very Hard know the lists, Normal and Easy those the table shows. A seat wins with its own combo, a pilot
//! digs for one, and the decks the bots are measured on hold combos or hold none.
#![allow(clippy::unwrap_used, clippy::expect_used)]

use std::sync::Arc;

use mtg_cards::CardDefinition;
use mtg_cards::value::CounterKind;
use mtg_core::house::HouseRules;
use mtg_engine::choose::{Target, TargetChoice};
use mtg_engine::decision::{Answer, DecisionKind, PayChoice, PriorityAction};
use mtg_engine::format::Commander;
use mtg_engine::rng::GameRng;
use mtg_engine::turn::Step;
use mtg_engine::zones::Zone;
use mtg_engine::{Engine, GameResult, PresetPermanent};
use mtg_testkit::Scenario;
use mtg_testkit::bot::apply_answer;
use mtg_testkit::brain::combo::pilot::Pilot;
use mtg_testkit::brain::combo::{
    Near, decks, near, piece, piece_worth, seeks, stops, tutor_worth, worst,
};
use mtg_testkit::brain::knobs::{Knobs, Rule, follows, on_trial, with_knobs};
use mtg_testkit::brain::priority::{Window, hold_cost};
use mtg_testkit::brain::suite::{Theme, cases, run};
use mtg_testkit::brain::windows::{Seated, Windows};
use mtg_testkit::brain::{HeuristicBot, Level, SeatBrain, Seen, Settings, brain, given_up};
use mtg_testkit::cards::{forest, island, mountain, plains, swamp};
use mtg_testkit::commander_cards::{combo_deck, combo_setup, combos_among};
use mtg_testkit::corpus::card;
use mtg_testkit::pilot_decks::{pilot_deck, pilot_setup};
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

/// Seat 0's main phase with answers in hand against a player one card short of a win. The two opponents have the deck
/// `list` filled up with lands, 34 cards of which four lie in hand: other ones for each `dealt`, the lists staying the same.
/// `open` shows them.
fn veiled(list: &[&str], dealt: u64, open: bool) -> Engine {
    let mut own: Vec<_> = (0..3).map(|_| ready(swamp())).collect();
    own.extend([ready(island()), ready(island()), ready(plains())]);
    own.push(ready(card("Serra Angel").unwrap()));
    let mut theirs: Vec<_> = (0..5).map(|_| tapped(swamp())).collect();
    theirs.extend(cards(&[BLOOD, "Grizzly Bears"]).into_iter().map(ready));
    let deck: Vec<&str> = list
        .iter()
        .copied()
        .chain(["Forest"; 34])
        .take(34)
        .collect();
    let mut engine = Scenario::new(3)
        .house_rules(HouseRules {
            open_decks: Some(open),
            ..HouseRules::default()
        })
        .at(8, 0, Step::Main1)
        .hand(
            0,
            cards(&["Murder", "Counterspell", "Sign in Blood", "Utter End"]),
        )
        .battlefield(0, own)
        .battlefield(1, theirs)
        .graveyard(1, cards(&["Mastermind's Acquisition"]))
        .hand(1, cards(&deck[..4]))
        .library(1, cards(&deck[4..]))
        .battlefield(2, (0..4).map(|_| ready(mountain())))
        .hand(2, cards(&deck[..4]))
        .library(2, cards(&deck[4..]))
        .build()
        .unwrap();
    if dealt > 0 {
        engine.redeal(pid(0), dealt);
    }
    engine
}

/// Decks by what they hold that matters: the missing piece itself, other wins, tutors, nothing.
const LISTS: [&[&str]; 5] = [
    &["Forest"],
    &[CLERIC, "Sanguine Bond", CLERIC],
    &[ORACLE, CONSULTATION],
    &["Gamble", "Worldly Tutor", CLERIC],
    &[HELM, GODO, "Grizzly Bears"],
];

/// How near seat 0 finds both opponents at `engine`, `known` being whether it knows their lists.
fn told(engine: &Engine, known: bool) -> ([Near; 2], f64, f64) {
    let seen = Seen::new(engine.state(), pid(0));
    let bodies = seen.bodies();
    decks::knowing(
        &seen,
        |_| known,
        || {
            let each = [1, 2].map(|player| near(&seen, pid(player), &bodies));
            let blood = piece_worth(&seen, &card(BLOOD).unwrap(), pid(1), &bodies);
            (each, blood, worst(&seen, &bodies))
        },
    )
}

/// Which cards of a list lie in hand changes nothing, whether the list is known or not; a list that is not known changes
/// nothing at all.
#[test]
fn nearness_reads_the_list_and_never_the_hand() {
    for known in [true, false] {
        for list in LISTS {
            let of = |dealt| told(&veiled(list, dealt, true), known);
            let held = of(0);
            assert!((1..6).all(|dealt| of(dealt) == held), "{list:?}");
        }
    }
    let hidden: Vec<_> = LISTS
        .iter()
        .map(|list| told(&veiled(list, 0, true), false))
        .collect();
    assert!(hidden[0].1 > 0.0, "nothing hangs on the piece in play");
    assert!(hidden.windows(2).all(|two| two[0] == two[1]), "{hidden:?}");
}

/// A known list tells how many copies of the missing card and how many tutors are left: more of either is nearer, and
/// without any the combo is no danger.
#[test]
fn a_known_list_counts_its_copies_and_tutors() {
    let peril = |list: &[&str]| told(&veiled(list, 0, true), true).0[0].peril();
    let one = peril(&[CLERIC]);
    assert!(peril(&["Forest"]).abs() < f64::EPSILON);
    assert!(one > 0.0);
    assert!(peril(&[CLERIC, CLERIC]) > one);
    assert!(peril(&[CLERIC, "Mastermind's Acquisition"]) > one);
    // A tutor alone finds nothing.
    assert!(peril(&["Mastermind's Acquisition"]).abs() < f64::EPSILON);
}

/// What seat 0 answers through its turn at `engine`, the others passing.
fn said(mut engine: Engine, level: Level) -> Vec<String> {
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
    assert!(!said.is_empty(), "the seat was asked nothing");
    said
}

/// Two hands of one list are answered alike at every level, whether the table shows the list or not.
#[rstest]
fn no_answer_hangs_on_which_cards_are_in_hand(
    #[values(Level::Easy, Level::Normal, Level::Hard, Level::VeryHard)] level: Level,
    #[values(true, false)] open: bool,
) {
    for list in LISTS {
        let [first, other] = [1, 2].map(|dealt| said(veiled(list, dealt, open), level));
        assert_eq!(first, other, "{list:?}");
    }
}

/// Whether the seat reads a list, by its level and whether the table shows it: seen in what the rules know as it answers.
#[rstest]
#[case::normal_open(Level::Normal, true, true)]
#[case::normal_hidden(Level::Normal, false, false)]
#[case::hard_open(Level::Hard, true, true)]
#[case::hard_hidden(Level::Hard, false, true)]
#[case::very_hard_hidden(Level::VeryHard, false, true)]
fn a_level_knows_the_lists_it_may(#[case] level: Level, #[case] open: bool, #[case] knows: bool) {
    let engine = veiled(LISTS[1], 0, open);
    let bot = brain_of(level);
    assert_eq!(bot.knows_list(&engine, pid(1)), knows);
    // An unchanged precon is shown whatever the house rule says.
    let mut told = brain_of(level);
    told.set_lists(&[pid(1)]);
    assert!(told.knows_list(&engine, pid(1)));
    assert_eq!(told.knows_list(&engine, pid(2)), knows);
}

/// The bot of `level` at seat 0, not behind the trait.
fn brain_of(level: Level) -> HeuristicBot {
    let settings = match level {
        Level::Easy | Level::Normal => Settings::NORMAL,
        Level::Hard => Settings::HARD,
        Level::VeryHard => Settings::VERY_HARD,
    };
    HeuristicBot::new(5, pid(0), settings.untimed())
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
    let passes = |without: f64, winner_aim: f64| {
        let knobs = Knobs {
            without,
            combos: 1.0,
            winner_aim,
            ..Knobs::TUNED
        };
        let mut bot = brain(Level::Normal, 7, pid(0), false);
        with_knobs(knobs, || run(case, bot.as_mut()))
            .unwrap()
            .passed
    };
    for winner_aim in [0.0, Knobs::TUNED.winner_aim] {
        let holds = passes(0.0, winner_aim);
        assert!(holds, "{name} falls with every rule in play");
    }
    // The model of who wins sees a combo coming without the rule.
    assert!(
        !passes(f64::from(rule as u32), 0.0),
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
        // The rules answer for themselves, without the model beside them.
        winner_aim: 0.0,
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

/// Seat 0 with the cards `hand` to cast and `lands` of each colour, against a player at `life` with lands alone.
fn held_table(hand: &[&str], lands: usize, life: i32) -> Engine {
    let basics = [plains, island, swamp, mountain];
    let mine = (0..lands).flat_map(|_| basics).map(|land| ready(land()));
    let mut scenario = Scenario::new(2)
        .at(8, 0, Step::Main1)
        .battlefield(0, mine)
        .hand(0, cards(hand))
        .life(1, life);
    for seat in 0..2 {
        scenario = scenario.library(seat, (0..40).map(|_| swamp()));
    }
    scenario.build().unwrap()
}

/// Combos of every sort in hand with the mana for them: an effect aimed at the own piece, an emptied library,
/// combats without end, and life gained that the opponent loses.
#[rstest]
#[case::empties_its_library(&[ORACLE, CONSULTATION], 2, 40)]
#[case::copies_a_creature_over_and_over(&["Kiki-Jiki, Mirror Breaker", "Zealous Conscripts"], 4, 40)]
#[case::combats_without_end(&[GODO, HELM], 4, 40)]
#[case::a_life_for_a_life(&["Beacon of Immortality", "Enduring Tenacity"], 4, 20)]
fn the_seat_wins_from_its_hand(#[case] hand: &[&str], #[case] lands: usize, #[case] life: i32) {
    let (won, asked) = turn_of(held_table(hand, lands, life), Level::Normal);
    assert!(won, "{hand:?}, {asked} answers");
}

/// Seat 0 with `table` ready beside eight lands of two colours and `hand`, against a player at 40 life.
fn laid_table(table: &[&str], hand: &[&str]) -> Engine {
    let mut board: Vec<_> = (0..4)
        .flat_map(|_| [ready(mountain()), ready(island())])
        .collect();
    board.extend(cards(table).into_iter().map(ready));
    let mut scenario = Scenario::new(2)
        .at(8, 0, Step::Main1)
        .battlefield(0, board)
        .hand(0, cards(hand))
        .life(1, 40);
    for seat in 0..2 {
        scenario = scenario.library(seat, (0..40).map(|_| swamp()));
    }
    scenario.build().unwrap()
}

/// Mana without end is spent on what wins with it, a permanent or a spell.
#[rstest]
fn endless_mana_finds_its_outlet(
    #[values("Forsaken Monument", "Forensic Gadgeteer", "Nyxbloom Ancient")] partner: &str,
    #[values("Walking Ballista", "Fireball")] outlet: &str,
) {
    let engine = laid_table(&["Basalt Monolith", partner], &[outlet]);
    let (won, asked) = turn_of(engine, Level::Normal);
    assert!(won, "{partner} with {outlet}: {asked} answers");
}

/// Whether Normal, asked as at a live table, wins this turn from `engine` with its own combos in play but for the rule
/// numbered `without`; the other seat does what the rules require.
fn wins_live(engine: Engine, without: f64) -> bool {
    wins_by(8, engine, without)
}

/// The same with all its turns up to the turn `last`.
fn wins_by(last: u32, mut engine: Engine, without: f64) -> bool {
    let knobs = Knobs {
        combos: 3.0,
        without,
        ..Knobs::TUNED
    };
    let mut bot = Seated {
        inner: brain(Level::Normal, 5, pid(0), false),
        windows: Windows::Live,
    };
    with_knobs(knobs, || {
        while let Some(decision) = engine.decision().cloned() {
            if engine.state().turn().number() > last {
                break;
            }
            let answer = if decision.player == pid(0) {
                bot.choose(&decision, Some(&engine))
            } else {
                given_up(&decision)
            };
            apply_answer(&mut engine, &decision, answer).unwrap();
        }
    });
    matches!(engine.result(), Some(GameResult::Winner(seat)) if seat == pid(0))
}

/// Seat 0 in its main phase with `has` and `has.lands` lands of each colour, an outlet for mana or cards in its hand or
/// library, against a player at 40 life.
fn circle_table(has: &Has) -> Engine {
    let basics = [plains, island, swamp, mountain, forest];
    let mut board: Vec<_> = (0..has.lands)
        .flat_map(|_| basics)
        .map(|land| ready(land()))
        .collect();
    board.extend(cards(&has.table).into_iter().map(ready));
    let mut hand = cards(&has.hand);
    hand.push(card("Walking Ballista").unwrap());
    let mut library: Vec<_> = (0..60).map(|_| swamp()).collect();
    for name in &has.library {
        library.insert(25, card(name).unwrap());
    }
    Scenario::new(2)
        .format(Arc::new(Commander))
        .at(8, 0, Step::Main1)
        .battlefield(0, board)
        .hand(0, hand)
        .graveyard(0, cards(&has.grave))
        .library(0, library)
        .library(1, (0..40).map(|_| swamp()))
        .life(1, 40)
        .build()
        .unwrap()
}

/// Combos whose pieces leave and come back, pay for each other or are copies go round until they win, and do not
/// without the rule for them: a creature exiled for mana and cast again, a spell copied by what it returns, a ritual copied
/// by a spell bought back, lands untapped for a spell that comes back, a card drawn for each cast from the library.
#[rstest]
#[case::exiled_for_mana(Has { table: vec!["Food Chain", "Squee, the Immortal"], lands: 2, ..Has::default() })]
#[case::copied_by_what_it_returns(Has { hand: vec!["Dualcaster Mage", "Ghostly Flicker"], lands: 2, ..Has::default() })]
#[case::a_ritual_bought_back(Has { table: vec!["Storm-Kiln Artist"], hand: vec!["Reiterate", "Seething Song"], lands: 3, ..Has::default() })]
#[case::lands_untapped(Has { table: vec!["Peregrine Drake"], hand: vec!["Eternal Witness", "Ghostly Flicker"], lands: 2, ..Has::default() })]
#[case::drawn_and_cast_again(Has { table: vec!["Mystic Forge", "Sensei's Divining Top"], hand: vec!["Cloud Key"], library: vec![ORACLE], lands: 4, ..Has::default() })]
fn a_combo_whose_pieces_come_back_goes_round(#[case] has: Has) {
    assert!(wins_by(11, circle_table(&has), 0.0), "with the rule");
    let without = f64::from(Rule::Circles as u8);
    assert!(!wins_by(11, circle_table(&has), without), "without it");
}

/// An effect that untaps lands untaps the seat's own, those that are tapped, as many as it may.
#[rstest]
#[case::five("Peregrine Drake", 5)]
#[case::seven("Palinchron", 7)]
#[case::two("Cloud of Faeries", 2)]
fn lands_are_untapped_as_far_as_they_go(#[case] name: &'static str, #[case] most: usize) {
    let flyer = card(name).unwrap();
    let cost = usize::try_from(flyer.mana_value()).unwrap();
    let mut engine = Scenario::new(2)
        .at(8, 0, Step::Main1)
        .battlefield(0, (0..10).map(|_| ready(island())))
        .hand(0, [flyer])
        .build()
        .unwrap();
    let spell = engine.state().zone(Zone::Hand(pid(0)))[0];
    playing(|| {
        let mut bot = brain(Level::Normal, 5, pid(0), false);
        let mut cast = false;
        while let Some(decision) = engine.decision().cloned() {
            let empty = engine.state().stack().is_empty();
            if cast && empty && decision.kind.name() == "priority" {
                break;
            }
            let answer = if !cast {
                cast = true;
                Answer::Priority(PriorityAction::CastSpell(spell))
            } else if decision.player == pid(0) && decision.kind.name() != "priority" {
                bot.choose(&decision, Some(&engine))
            } else {
                given_up(&decision)
            };
            apply_answer(&mut engine, &decision, answer).unwrap();
        }
    });
    let seen = Seen::new(engine.state(), pid(0));
    let bodies = seen.bodies();
    let tapped = bodies.iter().filter(|body| body.is_land() && body.tapped);
    assert_eq!(tapped.count(), cost.saturating_sub(most), "{name}");
}

/// Seat 0 with `answer` and eight lands of two colours against a player at 40 life who has Exquisite Blood and Starscape
/// Cleric out, drains it with each trigger and casts a spell that starts the loop; the life left of the seat's 20 once the
/// stack is empty or the seat has died.
fn drained(answer: &str, pieces: &[&str], rule: bool) -> i32 {
    let mut mine: Vec<_> = (0..4)
        .flat_map(|_| [ready(plains()), ready(swamp())])
        .collect();
    mine.extend((0..4).map(|_| ready(mountain())));
    let mut theirs: Vec<_> = (0..4).map(|_| ready(swamp())).collect();
    theirs.extend(cards(pieces).into_iter().map(ready));
    let mut engine = Scenario::new(2)
        .at(8, 1, Step::Main1)
        .battlefield(0, mine)
        .battlefield(1, theirs)
        .hand(0, cards(&[answer]))
        .hand(1, cards(&["Sign in Blood"]))
        .battlefield(0, [ready(card("Grizzly Bears").unwrap())])
        .library(0, (0..20).map(|_| swamp()))
        .library(1, (0..20).map(|_| swamp()))
        .life(0, 20)
        .life(1, 40)
        .build()
        .unwrap();
    let trial = if rule {
        on_trial(Rule::LastChance as u32)
    } else {
        0
    };
    let knobs = Knobs {
        trial,
        ..Knobs::TUNED
    };
    let spell = engine.state().zone(Zone::Hand(pid(1)))[0];
    let bear = engine
        .state()
        .zone(Zone::Battlefield)
        .iter()
        .copied()
        .find(|id| engine.state().object(*id).unwrap().card().name == "Grizzly Bears")
        .unwrap();
    with_knobs(knobs, || {
        let mut bot = brain(Level::Normal, 5, pid(0), false);
        let mut cast = false;
        while let Some(decision) = engine.decision().cloned() {
            let empty = engine.state().stack().is_empty();
            if cast && empty && decision.kind.name() == "priority" {
                break;
            }
            let answer = if decision.player == pid(0) {
                bot.choose(&decision, Some(&engine))
            } else if !cast && decision.kind.name() == "priority" {
                cast = true;
                Answer::Priority(PriorityAction::CastSpell(spell))
            } else if let DecisionKind::ChooseTargets(options) = &decision.kind {
                let aimed = options.c10_dice_choosable().iter().copied();
                let bear = |target: &Target| target.object().is_some_and(|at| at.id == bear);
                let player = |target: &Target| *target == Target::Player(pid(0));
                let target = aimed.into_iter().find(|t| bear(t) || player(t)).unwrap();
                Answer::ChooseTargets(TargetChoice::Targets(vec![target]))
            } else if matches!(decision.kind, DecisionKind::PayMana(_)) {
                Answer::PayMana(PayChoice::Auto)
            } else {
                given_up(&decision)
            };
            apply_answer(&mut engine, &decision, answer).unwrap();
        }
    });
    engine.state().player(pid(0)).unwrap().life()
}

/// A loop that drains a life a round is broken in reply to its trigger, by what takes a piece away or holds it off for a
/// while, and the
/// seat lives; an answer that reaches no piece stays in hand.
#[rstest]
#[case::exiled("Swords to Plowshares", true)]
#[case::destroyed("Murder", true)]
#[case::burnt("Lightning Bolt", true)]
#[case::back_at_the_end_of_the_turn("Long Road Home", true)]
#[case::no_piece_in_reach("Smash to Smithereens", false)]
fn a_combo_that_runs_is_broken(#[case] answer: &str, #[case] broken: bool) {
    let pieces = [BLOOD, CLERIC];
    let left = drained(answer, &pieces, true);
    assert_eq!(left > 0, broken, "{answer} leaves {left} life");
}

/// What an answer in hand meets of a combo that lacks one card: a counterspell the card still to come, removal the piece
/// on the table it may be aimed at and takes away, and a spell that reaches neither nothing.
#[rstest]
#[case::a_counterspell("Counterspell", true)]
#[case::removal_of_enchantments("Force of Vigor", true)]
#[case::removal_of_creatures("Murder", false)]
#[case::damage("Lightning Bolt", false)]
#[case::no_answer("Harmonize", false)]
fn an_answer_meets_what_it_can_stop(#[case] answer: &'static str, #[case] meets: bool) {
    // Two enchantments make the combo: one lies on the table.
    let engine = held_against(&[BLOOD], answer, 8);
    let seen = Seen::new(engine.state(), pid(0));
    let met = playing(|| stops::meets(&seen, seen.own_hand()[0], &seen.bodies()));
    assert_eq!(met > 0.0, meets, "{answer}: {met}");
}

/// Damage takes a creature away when it reaches its toughness.
#[rstest]
#[case::reaches("Lightning Bolt", "Starscape Cleric", true)]
#[case::falls_short("Lightning Bolt", "Niv-Mizzet, Parun", false)]
fn damage_meets_what_it_kills(
    #[case] answer: &'static str,
    #[case] piece: &'static str,
    #[case] meets: bool,
) {
    let engine = held_against(&[piece], answer, 8);
    let seen = Seen::new(engine.state(), pid(0));
    let met = playing(|| stops::meets(&seen, seen.own_hand()[0], &seen.bodies()));
    assert_eq!(met > 0.0, meets, "{answer}: {met}");
}

/// Seat 0 with `answer` in hand against seat 1, who has laid `pieces` and has `lands`.
fn held_against(pieces: &[&str], answer: &str, lands: usize) -> Engine {
    let theirs = cards(pieces).into_iter().map(ready);
    let theirs = theirs.chain((0..lands).map(|_| ready(swamp())));
    let mut scenario = Scenario::new(2)
        .at(8, 0, Step::Main1)
        .battlefield(0, [island(), island(), plains(), swamp()].map(ready))
        .hand(0, cards(&[answer]))
        .battlefield(1, theirs);
    for seat in 0..2 {
        scenario = scenario.library(seat, (0..40).map(|_| swamp()));
    }
    scenario.build().unwrap()
}

/// A spell that taps the seat out costs more while the answer in hand meets a combo an opponent is near, and costs the
/// same where nothing of one lies there or the rule is off.
#[rstest]
#[case::near_a_combo(&[BLOOD], 2.0, true)]
#[case::no_combo(&["Grizzly Bears"], 2.0, false)]
#[case::the_rule_is_off(&[BLOOD], 0.0, false)]
fn the_mana_of_an_answer_is_kept_near_a_combo(
    #[case] theirs: &[&str],
    #[case] answers: f64,
    #[case] dearer: bool,
) {
    let cost = |answers: f64| {
        let knobs = Knobs {
            combos: 1.0,
            answers,
            ..Knobs::TUNED
        };
        let theirs = cards(theirs).into_iter().map(ready);
        let engine = Scenario::new(2)
            .at(8, 0, Step::Main1)
            .battlefield(0, [island(), island(), forest()].map(ready))
            .hand(0, cards(&["Grizzly Bears", "Counterspell"]))
            .library(1, (0..40).map(|_| swamp()))
            .battlefield(1, theirs.chain((0..8).map(|_| ready(swamp()))))
            .build()
            .unwrap();
        let seen = Seen::new(engine.state(), pid(0));
        let is = |id: &&mtg_core::ids::ObjectId| seen.card(**id).unwrap().name == "Grizzly Bears";
        let spell = *seen.own_hand().iter().find(is).unwrap();
        with_knobs(knobs, || {
            hold_cost(
                &Settings::NORMAL,
                &seen,
                Window::Main,
                &PriorityAction::CastSpell(spell),
            )
        })
    };
    assert_eq!(cost(answers) > cost(0.0), dearer);
}

/// The seat answers its own spell or ability where its combo needs it: a flash creature that copies the spell below it, an
/// artifact tapped again before the ability that untaps it resolves. A live table asks it there because it holds
/// priority, and without the rule the cards stay two cards.
#[rstest]
#[case::copies_a_spell(&["Grizzly Bears"], &["Dualcaster Mage", "Twinflame"])]
#[case::copies_another(&["Grizzly Bears"], &["Dualcaster Mage", "Heat Shimmer"])]
#[case::taps_in_reply(&["Basalt Monolith", "Rings of Brighthearth"], &["Walking Ballista"])]
fn the_seat_answers_itself(#[case] table: &[&str], #[case] hand: &[&str]) {
    assert!(wins_live(laid_table(table, hand), 0.0), "{hand:?}");
    let old = wins_live(laid_table(table, hand), f64::from(Rule::Echo as u8));
    assert!(!old, "the rule does nothing here");
}

/// Another combat after every one wins this turn: creatures that are exerted and copied, mana that the damage brings.
#[rstest]
#[case::exerted_copies(&["Combat Celebrant", "Kiki-Jiki, Mirror Breaker"])]
#[case::more_copies(&["Combat Celebrant", "Rionya, Fire Dancer"])]
#[case::treasures_pay(&["Aggravated Assault", "Ancient Copper Dragon"])]
fn the_seat_wins_by_combats_without_end(#[case] table: &[&str]) {
    assert!(wins_live(laid_table(table, &[]), 0.0), "{table:?}");
    let old = wins_live(laid_table(table, &[]), f64::from(Rule::Assault as u8));
    assert!(!old, "the rule does nothing here");
}

/// A storm whose every round takes longer than the one before ends after a few of them: the turn is over in good time.
#[test]
fn a_storm_that_grows_ends() {
    let engine = laid_table(&["Storm-Kiln Artist", "Grizzly Bears"], &["Haze of Rage"]);
    let (_, asked) = turn_of(engine, Level::Normal);
    assert!((20..600).contains(&asked), "{asked} answers");
}

/// The other half of the knob alone leaves the cards where they are: the seat does not know what it holds.
#[rstest]
#[case::others(2.0, false)]
#[case::own(3.0, true)]
fn a_half_is_in_play_alone(#[case] combos: f64, #[case] own: bool) {
    let knobs = Knobs {
        combos,
        ..Knobs::TUNED
    };
    let followed = |rule| with_knobs(knobs, || follows(rule));
    for rule in [
        Rule::Nearing,
        Rule::Pieces,
        Rule::Stops,
        Rule::Kept,
        Rule::Timely,
    ] {
        assert_eq!(followed(rule), !own, "{rule:?}");
    }
    for rule in [Rule::Assemble, Rule::Shield] {
        assert_eq!(followed(rule), own, "{rule:?}");
    }
}

/// A pilot's deck holds at least four combos and tutors for them;
/// a table with one is legal, and a seed gives the same deck.
#[rstest]
fn a_pilot_has_a_deck_of_combos(#[values(1, 2, 3, 4)] seed: u64) {
    let deal = || pilot_deck(&mut GameRng::substream(seed, 1)).unwrap();
    let (deck, leader) = deal();
    assert_eq!(deck.len(), 99);
    assert!(combos_among(&deck).len() >= 4);
    assert!(deck.iter().filter(|card| seeks(card)).count() >= 4);
    let names = |deck: &[Arc<CardDefinition>]| -> Vec<String> {
        deck.iter().map(|card| card.name.clone()).collect()
    };
    assert_eq!(names(&deck), names(&deal().0));
    for at in 0..3 {
        let setup = pilot_setup(3, seed, at).unwrap();
        setup.validate().unwrap();
        assert!(Engine::new(setup).is_ok());
    }
    assert!(deck.iter().all(|card| card.name != leader.name));
}

/// The pilot takes the card it lacks from its library, then wins with it.
#[test]
fn a_pilot_digs_for_the_missing_card_and_wins() {
    let mut library = vec!["Forest"; 30];
    library.extend([CONSULTATION, "Grizzly Bears", "Serra Angel"]);
    let has = Has {
        hand: vec![ORACLE, "Mastermind's Acquisition"],
        library,
        ..Has::default()
    };
    let lands = (0..8).flat_map(|_| [ready(island()), ready(swamp())]);
    let mut engine = Scenario::new(2)
        .at(8, 0, Step::Main1)
        .battlefield(0, lands)
        .hand(0, cards(&has.hand))
        .library(0, cards(&has.library))
        .library(1, (0..40).map(|_| swamp()))
        .build()
        .unwrap();
    let knobs = Knobs {
        combos: 3.0,
        ..Knobs::TUNED
    };
    let mut pilot = Pilot::new(3, pid(0), Settings::NORMAL.untimed(), knobs);
    let mut other = brain(Level::Normal, 3, pid(1), false);
    for _ in 0..200 {
        let Some(decision) = engine.decision().cloned() else {
            break;
        };
        let answer = if decision.player == pid(0) {
            pilot.choose(&decision, Some(&engine))
        } else {
            other.choose(&decision, Some(&engine))
        };
        apply_answer(&mut engine, &decision, answer).unwrap();
    }
    assert!(matches!(engine.result(), Some(GameResult::Winner(seat)) if seat == pid(0)));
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
