//! Goal: a payment a resolving ability asks that picks permanents beside its mana ("you may pay {2} and sacrifice a
//! token", Killer Service) is asked exactly when some pick and payment pay it all (CR 118.3), takes the mana first
//! from the sources the picks would leave (CR 601.2h) and then offers the tokens still there: a Treasure the mana needs
//! is spent for it, one it does not need is offered beside the Food, a payment that can be made is always offered, and
//! every answer a bot gives is taken; for one token or two, at two and four seats, and each game replays to its live
//! state.
#![allow(clippy::unwrap_used, clippy::expect_used)]

use std::sync::Arc;

use mtg_cards::CardDefinition;
use mtg_cards::ability::Ability;
use mtg_core::card::CardType;
use mtg_core::ids::ObjectId;
use mtg_core::mana::ManaCost;
use mtg_engine::choose::{CardsChoice, YesNoChoice};
use mtg_engine::decision::{Answer, Decision, DecisionKind, PayChoice};
use mtg_engine::replay;
use mtg_engine::turn::Step;
use mtg_engine::zones::Zone;
use mtg_engine::{Engine, GameState};
use mtg_testkit::bot::{RandomBot, apply_answer};
use mtg_testkit::cards::forest;
use mtg_testkit::corpus::card;
use mtg_testkit::{Driver, Scenario, ready};
use rstest::rstest;

/// A free sorcery that makes `treasures` Treasures and `foods` Foods.
fn stock_up(treasures: u32, foods: u32) -> Arc<CardDefinition> {
    let spell: Ability = serde_json::from_str(&format!(
        r#"{{"Spell":{{"effects":[{{"CreateToken":{{"token":{{"Named":"treasure"}},"count":{treasures}}}}},{{"CreateToken":{{"token":{{"Named":"food"}},"count":{foods}}}}}]}}}}"#
    ))
    .unwrap();
    Arc::new(
        CardDefinition::new("Stock Up")
            .with_type(CardType::Sorcery)
            .with_mana_cost(ManaCost::parse("{0}").unwrap())
            .with_rules(spell),
    )
}

/// A free enchantment: "At the beginning of your end step, you may pay {2} and sacrifice `count` tokens. If you do,
/// create a 4/4 Rhino Warrior", Killer Service's trigger with a count.
fn service(count: u32) -> Arc<CardDefinition> {
    if count == 1 {
        return card("Killer Service").unwrap();
    }
    let killer = card("Killer Service").unwrap();
    let text = serde_json::to_string(&killer.rules)
        .unwrap()
        .replace(r#"["Token"]}"#, &format!(r#"["Token"],"count":{count}}}"#));
    let mut twice = (*killer).clone();
    twice.rules = serde_json::from_str(&text).unwrap();
    "Twice Service".clone_into(&mut twice.name);
    Arc::new(twice)
}

fn names(state: &GameState, ids: &[ObjectId]) -> Vec<String> {
    let mut named: Vec<String> = ids
        .iter()
        .map(|id| state.object(*id).unwrap().card().name.clone())
        .collect();
    named.sort();
    named
}

fn rhinos(state: &GameState) -> usize {
    state
        .zone(Zone::Battlefield)
        .iter()
        .filter(|id| state.object(**id).unwrap().card().name.contains("Rhino"))
        .count()
}

/// Every answer a bot gives to `decision` is taken, and a pick it makes leads to a payment that can be made.
fn bots_are_taken(engine: &Engine, decision: &Decision) {
    for seed in 0..24 {
        let mut bot = RandomBot::new(seed, 0);
        let answer = bot.choose_in(decision, engine.state());
        let mut played = engine.clone();
        let result = apply_answer(&mut played, decision, answer.clone());
        assert!(result.is_ok(), "seed {seed}: {answer:?}: {result:?}");
        if let Some(DecisionKind::PayMana(options)) = played.decision().map(|d| &d.kind) {
            assert!(
                options.auto_available,
                "seed {seed}: {answer:?} leaves a payment that can't be made"
            );
        }
    }
}

/// What the end step asked: whether the payment could be made, and the tokens the sacrifice offered when it asked.
#[derive(Debug, Default)]
struct Asked {
    payable: bool,
    offered: Option<Vec<String>>,
}

fn end_step(
    seats: usize,
    count: u32,
    forests: usize,
    treasures: u32,
    foods: u32,
) -> (Driver, Asked) {
    let mut battlefield = vec![ready(service(count))];
    battlefield.extend((0..forests).map(|_| ready(forest())));
    let scenario = (0..seats).fold(
        Scenario::new(seats)
            .battlefield(0, battlefield)
            .hand(0, [stock_up(treasures, foods)])
            .at(1, 0, Step::Main1),
        |scenario, seat| scenario.library(seat, vec![forest(); 4]),
    );
    let mut driver = Driver::from_scenario(scenario).unwrap();
    driver.cast("Stock Up").unwrap();
    while !driver.state().stack().is_empty() {
        driver.pass().unwrap();
    }
    driver.idle_until(1, Step::End).unwrap();
    let mut asked = Asked::default();
    let mut paid = false;
    for _ in 0..40 {
        let decision = driver.decision().unwrap().clone();
        match &decision.kind {
            DecisionKind::YesNo(options) => {
                asked.payable = !options.only_no;
                driver
                    .answer(Answer::YesNo(YesNoChoice(asked.payable)))
                    .unwrap();
            }
            DecisionKind::ChooseCards(options) => {
                asked.offered = Some(names(driver.state(), &options.from));
                bots_are_taken(driver.engine(), &decision);
                for candidate in &options.from {
                    let mut picked = vec![*candidate];
                    picked.extend(
                        options
                            .from
                            .iter()
                            .filter(|id| *id != candidate)
                            .take(options.min as usize - 1),
                    );
                    let mut engine = driver.engine().clone();
                    engine
                        .apply(Answer::ChooseCards(CardsChoice(picked.clone())))
                        .unwrap();
                    if let Some(DecisionKind::PayMana(pay)) = engine.decision().map(|d| &d.kind) {
                        assert!(
                            pay.auto_available,
                            "{picked:?} leaves a payment that can't be made"
                        );
                    }
                }
                let first = options.from[..options.min as usize].to_vec();
                driver
                    .answer(Answer::ChooseCards(CardsChoice(first)))
                    .unwrap();
            }
            DecisionKind::PayMana(options) if !paid => {
                paid = true;
                assert!(options.auto_available, "the payment can be made");
                bots_are_taken(driver.engine(), &decision);
                driver.answer(Answer::PayMana(PayChoice::Auto)).unwrap();
            }
            DecisionKind::Priority(_)
                if driver.state().stack().is_empty()
                    && driver.state().turn().step() == Step::End =>
            {
                break;
            }
            _ => {
                driver.answer_passively().unwrap();
            }
        }
    }
    (driver, asked)
}

#[rstest]
#[case::food_beside_a_needed_treasure(1, 1, 1, true, None)]
#[case::food_alone_with_treasures_for_mana(0, 2, 1, true, None)]
#[case::a_treasure_to_spare(1, 2, 0, true, None)]
#[case::every_token_with_forests_enough(2, 1, 1, true, Some(&["Food", "Treasure"][..]))]
#[case::a_treasure_both_mana_and_sacrifice(1, 1, 0, false, None)]
#[case::the_mana_short_without_a_treasure(1, 0, 1, false, None)]
#[case::three_treasures_alone(0, 3, 0, true, None)]
#[case::foods_and_a_treasure_to_spare(2, 1, 2, true, Some(&["Food", "Treasure"][..]))]
fn killer_service_offers_the_tokens_that_leave_the_mana(
    #[values(2, 4)] seats: usize,
    #[case] forests: usize,
    #[case] treasures: u32,
    #[case] foods: u32,
    #[case] payable: bool,
    #[case] offered: Option<&[&str]>,
) {
    let (driver, asked) = end_step(seats, 1, forests, treasures, foods);
    assert_eq!(asked.payable, payable);
    let offered = offered.map(|names| {
        names
            .iter()
            .map(|name| (*name).to_owned())
            .collect::<Vec<_>>()
    });
    let deduped = asked.offered.map(|mut names| {
        names.dedup();
        names
    });
    assert_eq!(deduped, offered, "the tokens the sacrifice offers");
    assert_eq!(rhinos(driver.state()), usize::from(payable));
    let state = replay(driver.engine().setup(), driver.engine().events()).unwrap();
    assert_eq!(state.state_hash(), driver.state().state_hash());
}

#[rstest]
#[case::two_foods_beside_needed_treasures(1, 1, 2, true)]
#[case::a_treasure_and_a_food(2, 2, 1, true)]
#[case::treasures_only(0, 4, 0, true)]
#[case::too_few_without_the_treasures(0, 3, 0, false)]
#[case::foods_and_one_treasure_short(0, 1, 3, false)]
fn a_sacrifice_of_two_tokens_offers_picks_that_all_leave_the_mana(
    #[values(2, 4)] seats: usize,
    #[case] forests: usize,
    #[case] treasures: u32,
    #[case] foods: u32,
    #[case] payable: bool,
) {
    let (driver, asked) = end_step(seats, 2, forests, treasures, foods);
    assert_eq!(asked.payable, payable);
    assert_eq!(rhinos(driver.state()), usize::from(payable));
    let state = replay(driver.engine().setup(), driver.engine().events()).unwrap();
    assert_eq!(state.state_hash(), driver.state().state_hash());
}
