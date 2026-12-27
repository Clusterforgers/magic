//! Goal: a bot uses the kinds of card and ability that `examples/unplayed.rs` found it never used, where a player would.
#![allow(clippy::unwrap_used, clippy::expect_used)]

use mtg_engine::combat::AttackTarget;
use mtg_engine::decision::{Answer, DecisionKind, PriorityAction};
use mtg_engine::turn::Step;
use mtg_testkit::brain::knobs::{Knobs, with_knobs};
use mtg_testkit::brain::{Level, brain};
use mtg_testkit::cards::free_creature;
use mtg_testkit::corpus::card;
use mtg_testkit::driver::Driver;
use mtg_testkit::{Scenario, ready};
use rstest::rstest;

use crate::common::pid;

/// Ten lands, two of each colour.
fn lands() -> Vec<mtg_engine::PresetPermanent> {
    let names = ["Plains", "Island", "Swamp", "Mountain", "Forest"];
    let both = names.iter().chain(&names);
    both.map(|land| ready(card(land).unwrap())).collect()
}

/// Plays `table` to the end of `turn` and returns the names of the cards seat 0 cast or used, Normal with the rule
/// `without` left out; the other seats attack with everything and do nothing else.
fn used(table: Scenario, turn: u32, without: f64) -> Vec<String> {
    let mut knobs = Knobs::TUNED;
    knobs.without = without;
    let mut driver = Driver::from_scenario(table).unwrap();
    let mut bot = brain(Level::Normal, 1, pid(0), false);
    let mut used = Vec::new();
    while driver.state().turn().number() <= turn && driver.engine().result().is_none() {
        let decision = driver.decision().unwrap().clone();
        let answer = match &decision.kind {
            _ if decision.player == pid(0) => {
                with_knobs(knobs, || bot.choose(&decision, Some(driver.engine())))
            }
            DecisionKind::DeclareAttackers(options) => {
                let at = AttackTarget::Player(pid(0));
                let all = options.attackers.iter().map(|option| (option.object, at));
                Answer::DeclareAttackers(all.collect())
            }
            _ => Driver::passive_answer(&decision),
        };
        let name = |id| driver.state().object(id).unwrap().card().name.clone();
        match &answer {
            Answer::Priority(PriorityAction::CastSpell(id)) => used.push(name(*id)),
            Answer::Priority(PriorityAction::Activate(ability)) => used.push(name(ability.object)),
            _ => {}
        }
        driver.answer(answer).unwrap();
    }
    used
}

/// Seat 0 at eight life is attacked by a 6/6 and a 3/3: what stops the first one is worth casting though three damage
/// still leave it at five.
#[rstest]
#[case::it_is_killed("Murder")]
#[case::it_is_exiled("Swords to Plowshares")]
#[case::it_goes_under_the_library("Condemn")]
fn an_answer_is_cast_in_a_fight_that_costs_life_anyway(#[case] name: &str) {
    let table = || {
        let army = [free_creature("Giant", 6, 6), free_creature("Ogre", 3, 3)];
        Scenario::new(2)
            .at(6, 1, Step::Main1)
            .life(0, 8)
            .hand(0, [card(name).unwrap()])
            .battlefield(0, lands())
            .battlefield(1, army.map(ready))
            .library(0, (0..9).map(|_| free_creature("Card", 1, 1)))
            .library(1, (0..9).map(|_| free_creature("Card", 1, 1)))
    };
    assert_eq!(used(table(), 6, 100.0), Vec::<String>::new());
    assert_eq!(used(table(), 6, 0.0), [name]);
}

/// Where seat 0 has the card it may use.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Place {
    Hand,
    Field,
}

/// A table of `seats` in seat 0's main phase of turn 5 with the card called `name` in its `place`: ten lands, a
/// graveyard and a library with an artifact and creatures.
fn table(name: &str, place: Place, seats: usize) -> Scenario {
    let the = card(name).unwrap();
    let mut table = Scenario::new(seats).at(5, 0, Step::Main1);
    for seat in 0..seats {
        let army = (seat == 0).then(|| [2, 2].map(|size| free_creature("Soldier", size, size)));
        let army = army.into_iter().flatten().map(ready);
        let library = ["Mind Stone", "Serra Angel", "Forest"].iter().cycle();
        let library = library.take(18).map(|name| card(name).unwrap());
        table = table
            .battlefield(seat, lands().into_iter().chain(army))
            .graveyard(
                seat,
                ["Mind Stone", "Serra Angel", "Elvish Visionary"].map(|name| card(name).unwrap()),
            )
            .library(seat, library.collect::<Vec<_>>());
    }
    match place {
        Place::Hand => table.hand(0, [the, card("Forest").unwrap()]),
        Place::Field => table
            .hand(0, ["Forest", "Forest"].map(|name| card(name).unwrap()))
            .battlefield(0, [ready(the)]),
    }
}

/// How often seat 0 uses the card called `name` up to the end of `turn`, with the rule and without it.
fn uses(name: &str, table: impl Fn() -> Scenario, turn: u32, rule: f64) -> (usize, usize) {
    let count = |without: f64| {
        let used = used(table(), turn, without);
        used.iter().filter(|used| *used == name).count()
    };
    (count(0.0), count(rule))
}

#[rstest]
#[case::two_levels("Innkeeper's Talent")]
#[case::a_level_that_draws("Caretaker's Talent")]
#[case::a_level_of_life("Cleric Class")]
#[case::a_level_of_lands("Druid Class")]
#[case::a_stone_is_harnessed("The Soul Stone")]
fn what_a_permanent_becomes_for_good_is_worth_its_mana(#[case] name: &str) {
    let (with, without) = uses(name, || table(name, Place::Field, 2), 5, 101.0);
    assert!(with > without, "{with} and {without}");
}

#[rstest]
#[case::from_the_graveyard("Emry, Lurker of the Loch", Place::Field)]
#[case::for_a_discard("Chainer, Nightmare Adept", Place::Field)]
#[case::from_a_library("Praetor's Grasp", Place::Hand)]
#[case::from_the_top_with_mana("Jeska's Will", Place::Hand)]
fn a_play_that_lets_a_card_be_cast_is_made_with_it(#[case] name: &str, #[case] place: Place) {
    let held = || {
        let cards = (0..5).map(|_| free_creature("Card", 1, 1));
        table(name, place, 2).hand(1, cards)
    };
    let mut cast = used(held(), 5, 0.0);
    cast.retain(|used| used != "Forest");
    assert_eq!(cast[0], name);
    assert!(cast.len() > 1, "the card it opened is cast: {cast:?}");
    assert!(!used(held(), 5, 102.0).contains(&name.to_owned()));
}

#[rstest]
#[case::for_a_creature("Worldly Tutor", Place::Hand, 7)]
#[case::for_three_creatures("Congregation at Dawn", Place::Hand, 7)]
#[case::the_third_from_the_top("Long-Term Plans", Place::Hand, 7)]
#[case::after_an_attack("Varragoth, Bloodsky Sire", Place::Field, 5)]
fn a_card_is_searched_onto_the_library(
    #[case] name: &str,
    #[case] place: Place,
    #[case] turn: u32,
) {
    let open = || {
        let army = (0..3).map(|_| ready(free_creature("Giant", 5, 5)));
        let table = table(name, place, 2).battlefield(0, army);
        table.life(1, 60)
    };
    assert_eq!(uses(name, open, turn, 103.0), (1, 0));
}

#[rstest]
#[case::three_cards("Sensei's Divining Top")]
#[case::as_many_as_the_mana("Soothsaying")]
fn the_next_draws_are_looked_at_once_a_turn(#[case] name: &str) {
    assert_eq!(
        uses(name, || table(name, Place::Field, 2), 5, 104.0),
        (1, 0)
    );
}

#[rstest]
fn a_second_combat_is_paid_for_when_it_deals_damage(#[values(true, false)] open: bool) {
    let name = "Aggravated Assault";
    let table = || {
        let giants = (0..3).map(|_| ready(free_creature("Giant", 5, 5)));
        let table = table(name, Place::Field, 2).life(1, 60);
        // Seven walls stop the first attack and every other.
        let walls = (0..if open { 0 } else { 7 }).map(|_| ready(free_creature("Wall", 0, 9)));
        table.battlefield(0, giants).battlefield(1, walls)
    };
    let expected = if open { (1, 0) } else { (0, 0) };
    assert_eq!(uses(name, table, 5, 105.0), expected);
}

#[rstest]
#[case::for_a_mana("Thousand-Year Elixir")]
#[case::for_two_more("High Alert")]
fn an_attacker_is_untapped_to_block(#[case] name: &str) {
    let race = || {
        let giant = || ready(free_creature("Giant", 6, 6));
        let table = table(name, Place::Field, 2).life(0, 14).life(1, 14);
        table.battlefield(0, [giant()]).battlefield(1, [giant()])
    };
    let (with, without) = uses(name, race, 5, 106.0);
    assert!(with > without, "{with} and {without}");
}

/// Goaded creatures attack someone else while there is someone else.
#[rstest]
#[case::a_pod(4, 1)]
#[case::a_duel(2, 0)]
fn creatures_are_goaded_when_there_is_another_to_attack(
    #[case] seats: usize,
    #[case] times: usize,
) {
    let name = "Disrupt Decorum";
    let table = || {
        let table = table(name, Place::Hand, seats).life(0, 12);
        (1..seats).fold(table, |table, seat| {
            let giants = (0..3).map(|_| ready(free_creature("Giant", 5, 5)));
            table.battlefield(seat, giants)
        })
    };
    assert_eq!(uses(name, table, 5, 107.0), (times, 0));
}

/// A creature card back from the graveyard, or a card drawn, for one spent is worth the mana nothing else uses.
#[rstest]
#[case::a_card_back("Echoing Return")]
#[case::two_back_and_one_away("Macabre Waltz")]
#[case::after_a_mill("Grapple with the Past")]
#[case::a_trick_that_draws("Expedite")]
#[case::another("Crimson Wisps")]
fn a_card_for_a_card_uses_the_mana_left_over(#[case] name: &str) {
    assert_eq!(uses(name, || table(name, Place::Hand, 2), 7, 108.0), (1, 0));
}

/// The opponent destroys the seat's largest creature: it is away while that happens and back at the end of the turn.
#[rstest]
#[case::one_of_it("Teferi's Time Twist")]
#[case::any_number("Eerie Interlude")]
#[case::all_of_them("Ghostway")]
fn a_creature_leaves_for_a_while_rather_than_die(#[case] name: &str) {
    let blinked = |without: f64| {
        let mut knobs = Knobs::TUNED;
        knobs.without = without;
        let table = Scenario::new(2)
            .at(6, 1, Step::Main1)
            .hand(0, [card(name).unwrap()])
            .hand(1, [card("Murder").unwrap()])
            .battlefield(
                0,
                lands()
                    .into_iter()
                    .chain([ready(card("Serra Angel").unwrap())]),
            )
            .battlefield(1, lands())
            .library(0, (0..9).map(|_| free_creature("Card", 1, 1)))
            .library(1, (0..9).map(|_| free_creature("Card", 1, 1)));
        let mut driver = Driver::from_scenario(table).unwrap();
        let angel = driver.target_named("Serra Angel").unwrap();
        driver.cast_at("Murder", &[angel]).unwrap();
        let mut bot = brain(Level::Normal, 1, pid(0), false);
        while driver.state().turn().number() == 6 {
            let decision = driver.decision().unwrap().clone();
            let answer = if decision.player == pid(0) {
                with_knobs(knobs, || bot.choose(&decision, Some(driver.engine())))
            } else {
                Driver::passive_answer(&decision)
            };
            driver.answer(answer).unwrap();
        }
        driver.id_of("Serra Angel").is_ok()
    };
    assert_eq!((blinked(0.0), blinked(109.0)), (true, false));
}
