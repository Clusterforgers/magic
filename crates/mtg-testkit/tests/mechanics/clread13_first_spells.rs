//! Goal: a card revealed from the opening hand whose trigger has a condition of its own waits on after it triggered (Chancellor of the Annex): the first spell of the game of each opponent is countered, at tables of two to four seats, and none of their later spells and none of its owner's.
#![allow(clippy::unwrap_used, clippy::expect_used)]

use std::sync::Arc;

use mtg_cards::CardDefinition;
use mtg_cards::ability::Ability;
use mtg_core::card::CardType;
use mtg_core::ids::ObjectId;
use mtg_engine::Engine;
use mtg_engine::choose::CardsChoice;
use mtg_engine::decision::{Answer, DecisionKind, MulliganChoice, PayChoice, PriorityAction};
use mtg_engine::format::Normal;
use mtg_engine::setup::GameSetup;
use mtg_engine::turn::Step;
use mtg_engine::zones::Zone;
use mtg_testkit::cards::free_creature;
use mtg_testkit::{Driver, ScriptError};
use rstest::rstest;

const CHANCELLOR: &str = r#"{"OpeningReveal":{"when":{"SpellCast":{"by":"Opponents"}},
    "effects":[{"Pay":{"who":"TriggeringPlayer","cost":"{1}","unpaid":[{"Counter":{"what":"Triggering"}}]}}],
    "only_if":{"AtTrigger":{"Compare":{"left":{"Tallied":{"who":"TriggeringPlayer","what":"SpellsCastThisGame"}},
    "op":"Eq","right":1}}}}}"#;

fn chancellor() -> Arc<CardDefinition> {
    let mut def = CardDefinition::new("Annex")
        .with_type(CardType::Creature)
        .with_power_toughness(5, 6);
    def.mana_cost = Some(mtg_core::mana::ManaCost::parse("{0}").unwrap());
    def.rules = vec![Arc::new(
        serde_json::from_str::<Ability>(CHANCELLOR).unwrap(),
    )];
    Arc::new(def)
}

/// Casts the first spell the seat with priority can cast and lets the stack empty; where the card is then.
fn cast_one(driver: &mut Driver) -> Result<Zone, ScriptError> {
    let card: ObjectId = match &driver.decision()?.kind {
        DecisionKind::Priority(options) => options.castable[0],
        other => panic!("a main phase: {other:?}"),
    };
    driver.answer(Answer::Priority(PriorityAction::CastSpell(card)))?;
    for _ in 0..100 {
        if driver.state().zone(Zone::Stack).is_empty()
            && matches!(driver.decision()?.kind, DecisionKind::Priority(_))
        {
            return Ok(driver.state().object(card).unwrap().zone());
        }
        if matches!(driver.decision()?.kind, DecisionKind::PayMana(_)) {
            driver.answer(Answer::PayMana(PayChoice::Auto))?;
        } else {
            driver.answer_passively()?;
        }
    }
    panic!("the stack never empties")
}

#[rstest]
fn the_first_spell_of_each_opponent_is_countered_and_no_later_one(
    #[values(2, 3, 4)] seats: usize,
) -> Result<(), ScriptError> {
    let decks = (0..seats)
        .map(|seat| {
            (0..40)
                .map(|_| match seat {
                    0 => chancellor(),
                    _ => free_creature("Bear", 2, 2),
                })
                .collect()
        })
        .collect();
    let mut setup = GameSetup::new(Arc::new(Normal), 7, decks);
    setup.validate_decks = false;
    let mut driver = Driver::new(Engine::new(setup)?)?;
    while matches!(driver.decision()?.kind, DecisionKind::Mulligan(_)) {
        driver.answer(Answer::Mulligan(MulliganChoice::Keep))?;
    }
    let shown = match &driver.decision()?.kind {
        DecisionKind::ChooseCards(options) => options.from[0],
        other => panic!("the reveal is asked: {other:?}"),
    };
    driver.answer(Answer::ChooseCards(CardsChoice(vec![shown])))?;
    for turn in 1..=u32::try_from(seats).unwrap() {
        driver.idle_until(turn, Step::Main1)?;
        let active = driver.state().active_player().unwrap();
        for nth in 0..3 {
            let countered = nth == 0 && active.index() != 0;
            let wanted = if countered {
                Zone::Graveyard(active)
            } else {
                Zone::Battlefield
            };
            assert_eq!(cast_one(&mut driver)?, wanted, "{active:?}, spell {nth}");
        }
    }
    Ok(())
}
