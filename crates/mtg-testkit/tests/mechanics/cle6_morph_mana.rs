//! Goal: mana for a face-down creature spell, a manifested creature's mana cost or a morph cost (Qarsi Deceiver) pays
//! those alone: at tables of two and three seats a morph is turned up with it, a manifested creature too, a cloaked one
//! and a disguised one are not, and a spell cast face up is not.
#![allow(clippy::unwrap_used)]

use std::sync::Arc;

use mtg_cards::CardDefinition;
use mtg_cards::ability::Ability;
use mtg_core::color::Color;
use mtg_engine::decision::{Answer, DecisionKind, PriorityAction};
use mtg_engine::zones::Zone;
use mtg_testkit::cards::{creature, instant, island};
use mtg_testkit::{Driver, Scenario, ScriptError, ready};
use rstest::rstest;

use crate::common::casting::choose_way;
use crate::common::cle_cards::{cle_answer, cle_card, cle_settle};

fn with(card: Arc<CardDefinition>, rules: &str) -> Arc<CardDefinition> {
    let rules: Ability = serde_json::from_str(rules).unwrap();
    Arc::new(Arc::unwrap_or_clone(card).with_rules(rules))
}

/// A creature for {2} beside Qarsi Deceiver and four Islands, three of which are spent to have it face down: the last
/// Island and the Deceiver's mana are what may turn it up for {2}.
#[rstest]
#[case::morph(Some(r#"{"Keyword":{"Morph":"{2}"}}"#), None, true)]
#[case::disguise(Some(r#"{"Keyword":{"Disguise":"{2}"}}"#), None, false)]
#[case::manifested(None, Some("Manifest"), true)]
#[case::cloaked(None, Some("Cloak"), false)]
fn cle6_turns_up_what_it_may(
    #[case] keyword: Option<&str>,
    #[case] made: Option<&str>,
    #[case] turned: bool,
    #[values(2, 3)] seats: usize,
) -> Result<(), ScriptError> {
    let plain = || creature("Sleeper", 2, &[], 2, 2);
    let mut scenario = Scenario::new(seats)
        .battlefield(0, (0..4).map(|_| ready(island())))
        .battlefield(0, [ready(cle_card("qarsi_deceiver"))])
        .library(1, [island()]);
    scenario = match (keyword, made) {
        (Some(keyword), _) => scenario.hand(0, [with(plain(), keyword)]),
        (_, made) => {
            let effect = format!(
                r#"{{"Spell":{{"effects":[{{"{}":{{}}}}]}}}}"#,
                made.unwrap()
            );
            scenario
                .hand(0, [with(instant("Hide", 3, &[]), &effect)])
                .library(0, [plain(), island()])
        }
    };
    let mut driver = Driver::from_scenario(scenario)?;
    if keyword.is_some() {
        driver.begin_cast("Sleeper")?;
        if matches!(driver.decision()?.kind, DecisionKind::ChooseOption(_)) {
            choose_way(&mut driver, "Cast face down")?;
        }
    } else {
        driver.begin_cast("Hide")?;
    }
    driver.pay_tapping(&["Island", "Island", "Island"], 0)?;
    cle_settle(&mut driver)?;
    let hidden = |driver: &Driver| {
        let state = driver.state();
        let field = state.zone(Zone::Battlefield).iter().copied();
        field
            .filter(|id| state.object(*id).unwrap().face_down().is_some())
            .collect::<Vec<_>>()
    };
    let id = hidden(&driver)[0];
    let up = Answer::Priority(PriorityAction::TurnFaceUp(id));
    assert_eq!(driver.answer(up).is_ok(), turned);
    if turned {
        while !hidden(&driver).is_empty() {
            cle_answer(&mut driver)?;
        }
    }
    Ok(())
}

/// The Deceiver and two Islands cast a morph creature face down and nothing for three mana face up.
#[rstest]
fn cle6_pays_a_face_down_creature_spell_only(
    #[values(2, 3)] seats: usize,
) -> Result<(), ScriptError> {
    let sleeper = with(
        creature("Sleeper", 3, &[], 2, 2),
        r#"{"Keyword":{"Morph":"{2}"}}"#,
    );
    let ogre = creature("Ogre", 3, &[], 2, 2);
    let blue = creature("Drake", 2, &[Color::Blue], 2, 2);
    let scenario = Scenario::new(seats)
        .battlefield(0, (0..2).map(|_| ready(island())))
        .battlefield(0, [ready(cle_card("qarsi_deceiver"))])
        .hand(0, [sleeper, ogre, blue]);
    let driver = Driver::from_scenario(scenario)?;
    let DecisionKind::Priority(options) = &driver.decision()?.kind else {
        panic!("no priority");
    };
    let names: Vec<&str> = options
        .castable
        .iter()
        .map(|id| driver.state().object(*id).unwrap().card().name.as_str())
        .collect();
    assert_eq!(names, ["Sleeper"]);
    Ok(())
}
