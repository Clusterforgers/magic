//! Goal: a token that enters as a copy of a creature whose own replacement changes how it enters gets what that
//! replacement gives as the token itself, the permanent it becomes (CR 111.1, 400.7, 614.1c, 614.12): Cackling
//! Counterpart's copy of Skullmulcher devours none to three creatures and enters with that many +1/+1 counters and draws
//! as many cards, a copy of Clamor Shaman enters with the +1/+1 counter or the haste its riot chooses, a copy of Boot
//! Nipper with the counter chosen and one of Grimdancer with the two counters chosen; Progenitor Mimic entering as a
//! copy of Skullmulcher makes a token copy at its controller's upkeep that devours as it enters; at two to four seats,
//! and each game replays to its state.
#![allow(clippy::unwrap_used, clippy::expect_used)]

use mtg_cards::value::CounterKind;
use mtg_core::ids::ObjectId;
use mtg_engine::choose::{CardsChoice, ChoiceOption, OptionChoice};
use mtg_engine::decision::{Answer, Decision, DecisionKind};
use mtg_engine::keywords::keywords_of;
use mtg_engine::object::ObjectKind;
use mtg_engine::turn::Step;
use mtg_engine::zones::Zone;
use mtg_testkit::cards::{forest, free_creature, island};
use mtg_testkit::corpus::card;
use mtg_testkit::{Driver, Scenario, ready};
use rstest::rstest;

use crate::common::copying::{hand, replays};
use crate::common::pid;

/// The one token on the battlefield named `name`.
fn token_named(driver: &Driver, name: &str) -> ObjectId {
    let state = driver.state();
    let tokens: Vec<ObjectId> = state
        .zone(Zone::Battlefield)
        .iter()
        .copied()
        .filter(|id| {
            let object = state.object(*id).unwrap();
            object.card().name == name && object.kind() == ObjectKind::Token
        })
        .collect();
    assert_eq!(tokens.len(), 1, "one token named {name}");
    tokens[0]
}

/// The answer to a question the entering asks: the first `fodder` creatures named "Fodder" to sacrifice for devour,
/// else the option whose words hold `pick`; `None` leaves the question to the passive answer.
fn entering_answer(
    decision: &Decision,
    driver: &Driver,
    fodder: usize,
    pick: &str,
) -> Option<Answer> {
    match &decision.kind {
        DecisionKind::ChooseCards(options) if options.text.contains("sacrifice") => {
            let devoured: Vec<ObjectId> = options
                .from
                .iter()
                .copied()
                .filter(|id| {
                    driver
                        .state()
                        .object(*id)
                        .is_some_and(|object| object.card().name.starts_with("Fodder"))
                })
                .take(fodder)
                .collect();
            Some(Answer::ChooseCards(CardsChoice(devoured)))
        }
        DecisionKind::ChooseCards(options) if options.text.contains("copy") => {
            let copied = options.from.iter().copied().find(|id| {
                driver
                    .state()
                    .object(*id)
                    .is_some_and(|object| object.card().name == pick)
            });
            Some(Answer::ChooseCards(CardsChoice(
                copied.into_iter().collect(),
            )))
        }
        DecisionKind::ChooseOption(options) => options
            .options
            .iter()
            .position(|option| matches!(option, ChoiceOption::Label(words) if words.contains(pick)))
            .map(|at| Answer::ChooseOption(OptionChoice(at))),
        _ => None,
    }
}

/// Answers the questions of the entering as [`entering_answer`] does and everything else passively until the stack is
/// empty.
fn settle_entering(driver: &mut Driver, fodder: usize, pick: &str) {
    for _ in 0..200 {
        if driver.state().stack().is_empty() && driver.state().resolving().is_none() {
            return;
        }
        let decision = driver.decision().unwrap().clone();
        let answer = entering_answer(&decision, driver, fodder, pick)
            .unwrap_or_else(|| Driver::passive_answer(&decision));
        driver.answer(answer).unwrap();
    }
    panic!("the stack does not settle");
}

/// Seat 0 controls `copied`, three 1/1 Fodder creatures and three Islands, and casts Cackling Counterpart at `copied`;
/// every seat has a library to draw from.
fn counterpart(seats: usize, copied: &str, fodder: usize, pick: &str) -> Driver {
    let mut battlefield = vec![ready(card(copied).unwrap())];
    battlefield.extend((0..3).map(|at| ready(free_creature(&format!("Fodder {at}"), 1, 1))));
    battlefield.extend((0..3).map(|_| ready(island())));
    let scenario = (0..seats).fold(
        Scenario::new(seats)
            .at(1, 0, Step::Main1)
            .battlefield(0, battlefield)
            .hand(0, [card("Cackling Counterpart").unwrap()]),
        |scenario, seat| scenario.library(seat, vec![forest(); 10]),
    );
    let mut driver = Driver::from_scenario(scenario).unwrap();
    let target = driver.target_named(copied).unwrap();
    driver.cast_at("Cackling Counterpart", &[target]).unwrap();
    settle_entering(&mut driver, fodder, pick);
    driver
}

#[rstest]
#[case::devours_none(0)]
#[case::devours_one(1)]
#[case::devours_three(3)]
fn a_token_copy_of_skullmulcher_devours_as_it_enters(
    #[values(2, 3, 4)] seats: usize,
    #[case] fodder: usize,
) {
    let before = 1;
    let driver = counterpart(seats, "Skullmulcher", fodder, "");
    let token = token_named(&driver, "Skullmulcher");
    let object = driver.state().object(token).unwrap();
    assert_eq!(
        object
            .permanent()
            .unwrap()
            .counters_of(&CounterKind::PlusOnePlusOne),
        u32::try_from(fodder).unwrap()
    );
    let graveyard = driver.state().zone(Zone::Graveyard(pid(0))).len();
    assert_eq!(
        graveyard,
        fodder + 1,
        "the creatures devoured and the instant"
    );
    assert_eq!(
        hand(&driver, 0),
        before - 1 + fodder,
        "a card for each creature devoured"
    );
    replays(&driver, driver.engine().setup());
}

#[rstest]
#[case::riot_counter("Clamor Shaman", "+1/+1 counter", &[("+1/+1", 1)], false)]
#[case::riot_haste("Clamor Shaman", "Haste", &[], true)]
#[case::counter_of_a_kind("Boot Nipper", "lifelink", &[("lifelink", 1)], false)]
#[case::two_kinds("Grimdancer", "menace and lifelink", &[("menace", 1), ("lifelink", 1)], false)]
fn a_token_copy_gets_what_its_entering_chooses(
    #[values(2, 4)] seats: usize,
    #[case] copied: &str,
    #[case] pick: &str,
    #[case] counters: &[(&str, u32)],
    #[case] haste: bool,
) {
    let driver = counterpart(seats, copied, 0, pick);
    let token = token_named(&driver, copied);
    let object = driver.state().object(token).unwrap();
    let mut held: Vec<(String, u32)> = object
        .permanent()
        .unwrap()
        .counters()
        .map(|(kind, count)| (kind.name().to_owned(), count))
        .collect();
    held.sort();
    let mut wanted: Vec<(String, u32)> = counters
        .iter()
        .map(|(kind, count)| ((*kind).to_owned(), *count))
        .collect();
    wanted.sort();
    assert_eq!(held, wanted);
    let hasty = keywords_of(driver.state(), token)
        .iter()
        .any(|keyword| matches!(keyword, mtg_cards::keyword::Keyword::Haste));
    assert_eq!(hasty, haste);
    replays(&driver, driver.engine().setup());
}

#[rstest]
fn progenitor_mimic_as_skullmulcher_makes_a_token_that_devours(
    #[values(2, 3, 4)] seats: usize,
    #[values(0, 2)] fodder: usize,
) {
    let mut battlefield = vec![ready(card("Skullmulcher").unwrap())];
    battlefield.extend((0..3).map(|at| ready(free_creature(&format!("Fodder {at}"), 1, 1))));
    battlefield.extend((0..3).map(|_| ready(island())));
    battlefield.extend((0..3).map(|_| ready(forest())));
    let scenario = (0..seats).fold(
        Scenario::new(seats)
            .at(1, 0, Step::Main1)
            .battlefield(0, battlefield)
            .hand(0, [card("Progenitor Mimic").unwrap()]),
        |scenario, seat| scenario.library(seat, vec![forest(); 10]),
    );
    let mut driver = Driver::from_scenario(scenario).unwrap();
    driver.begin_cast("Progenitor Mimic").unwrap();
    driver
        .answer(Answer::PayMana(mtg_engine::decision::PayChoice::Auto))
        .unwrap();
    // The Mimic enters as a copy of Skullmulcher and devours nothing itself.
    settle_entering(&mut driver, 0, "Skullmulcher");
    // Seat 0's next turn: its upkeep makes the token, which devours as it enters.
    let next = u32::try_from(seats).unwrap() + 1;
    for _ in 0..400 {
        let turn = driver.state().turn();
        if turn.number() == next && turn.step() == Step::Draw {
            break;
        }
        let decision = driver.decision().unwrap().clone();
        let answer = entering_answer(&decision, &driver, fodder, "Skullmulcher")
            .unwrap_or_else(|| Driver::passive_answer(&decision));
        driver.answer(answer).unwrap();
    }
    let token = token_named(&driver, "Skullmulcher");
    assert_eq!(
        driver
            .state()
            .object(token)
            .unwrap()
            .permanent()
            .unwrap()
            .counters_of(&CounterKind::PlusOnePlusOne),
        u32::try_from(fodder).unwrap()
    );
    replays(&driver, driver.engine().setup());
}
