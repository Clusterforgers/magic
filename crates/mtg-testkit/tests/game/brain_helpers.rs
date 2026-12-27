//! Goal: of the creatures and artifacts that may help pay for a spell, the one the spell sacrifices is tapped first
//! (CR 601.2h: costs are paid in any order), by a bot and by the automatic payment, wherever it stands among them.
#![allow(clippy::unwrap_used, clippy::expect_used)]

use std::sync::Arc;

use mtg_cards::CardDefinition;
use mtg_cards::ability::Ability;
use mtg_cards::keyword::Keyword;
use mtg_core::card::CardType;
use mtg_core::ids::ObjectId;
use mtg_core::mana::ManaCost;
use mtg_engine::choose::CardsChoice;
use mtg_engine::decision::{Answer, DecisionKind, PayChoice};
use mtg_engine::object::PermanentState;
use mtg_engine::zones::Zone;
use mtg_testkit::brain::{Level, brain};
use mtg_testkit::cards::free_creature;
use mtg_testkit::{Driver, Scenario, improvise_card, ready};
use rstest::rstest;

use crate::common::pid;

/// A sorcery for `mana` with `keyword` that sacrifices a `kind` as it is cast.
fn spell(keyword: Keyword, kind: &str, mana: &str) -> Arc<CardDefinition> {
    let cost = format!(
        r#"{{"AdditionalCost":{{"cost":[{{"Sacrifice":{{"filter":[{{"Type":"{kind}"}}]}}}}],"required":true}}}}"#
    );
    let effect = r#"{"Spell":{"effects":[{"Draw":{}}]}}"#;
    Arc::new(
        CardDefinition::new("Helped Spell")
            .with_type(CardType::Sorcery)
            .with_mana_cost(ManaCost::parse(mana).unwrap())
            .with_rules(Ability::Keyword(keyword))
            .with_rules(serde_json::from_str::<Ability>(&cost).unwrap())
            .with_rules(serde_json::from_str::<Ability>(effect).unwrap()),
    )
}

/// The helpers of a keyword, three of them.
fn helpers(keyword: &Keyword) -> Vec<Arc<CardDefinition>> {
    let names = ["Trinket", "Gadget", "Pricey Relic"];
    match keyword {
        Keyword::Convoke => names.map(|name| free_creature(name, 2, 2)).to_vec(),
        _ => names.map(|name| improvise_card(name).unwrap()).to_vec(),
    }
}

/// Who pays.
#[derive(Debug, Clone, Copy)]
enum Payer {
    Auto,
    Bot(Level),
}

#[rstest]
fn what_is_sacrificed_is_tapped_first(
    #[values((Keyword::Improvise, "Artifact"), (Keyword::Convoke, "Creature"))] helped: (
        Keyword,
        &str,
    ),
    #[values(0, 1, 2)] at: usize,
    #[values(1, 2)] mana: usize,
    #[values(Payer::Auto, Payer::Bot(Level::Normal), Payer::Bot(Level::Hard))] payer: Payer,
) {
    let (keyword, kind) = helped;
    let own = helpers(&keyword);
    let library = (0..5).map(|_| free_creature("Card", 1, 1));
    let scenario = Scenario::new(2)
        .hand(0, [spell(keyword, kind, &format!("{{{mana}}}"))])
        .battlefield(0, own.iter().cloned().map(ready).collect::<Vec<_>>())
        .library(0, library.collect::<Vec<_>>());
    let mut driver = Driver::from_scenario(scenario).unwrap();
    let field: Vec<ObjectId> = driver.state().zone(Zone::Battlefield).to_vec();
    driver.begin_cast("Helped Spell").unwrap();
    let picked = CardsChoice(vec![field[at]]);
    driver.answer(Answer::ChooseCards(picked)).unwrap();
    let decision = driver.decision().unwrap().clone();
    assert!(matches!(decision.kind, DecisionKind::PayMana(_)));
    let answer = match payer {
        Payer::Auto => Answer::PayMana(PayChoice::Auto),
        Payer::Bot(level) => {
            brain(level, 1, pid(0), false).choose(&decision, Some(driver.engine()))
        }
    };
    driver.answer(answer).unwrap();
    let tapped = |id: &&ObjectId| {
        let object = driver.state().object(**id);
        object
            .and_then(|object| object.permanent())
            .is_some_and(PermanentState::tapped)
    };
    let left = field.iter().filter(tapped).count();
    assert_eq!(
        left,
        mana - 1,
        "others were tapped where the sacrificed one could be"
    );
}
