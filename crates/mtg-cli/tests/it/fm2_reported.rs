//! Goal: a number chosen for a draw ("may draw up to two cards") words the trigger that holds it on the stack and asks the player who draws how many cards to draw, with the range, at two and four seats: Arcane Denial's second delayed trigger asks the countered spell's controller, Indentured Djinn each opponent, and Diminishing Returns, Truce and Temporary Truce each player; each draws the number chosen.
#![allow(clippy::unwrap_used, clippy::expect_used)]

use std::sync::Arc;

use mtg_cards::CardDefinition;
use mtg_cards::compile::rules_words;
use mtg_core::ids::PlayerId;
use mtg_engine::choose::{NumberChoice, Target};
use mtg_engine::decision::{Answer, DecisionKind};
use mtg_engine::turn::Step;
use mtg_engine::zones::Zone;
use mtg_testkit::cards::{bear, forest, island, plains};
use mtg_testkit::corpus::card;
use mtg_testkit::{Driver, Scenario, ScriptError, ready};
use rstest::rstest;

use crate::fb27_reported::draft;

/// The definition of the draft `slug` with no fallback to the table: a resolution that fails fails the test.
fn strict(slug: &str) -> Arc<CardDefinition> {
    let mut definition = (*draft(slug)).clone();
    definition.read = false;
    Arc::new(definition)
}

/// A number question: who was asked, its words and its range.
type Asked = (PlayerId, String, u32, Option<u32>);

fn hand(driver: &Driver, seat: usize) -> usize {
    driver
        .state()
        .zone(Zone::Hand(PlayerId::from_index(seat)))
        .len()
}

/// Plays on, answering every number question with `drawn` and the rest passively, until `done` holds with an empty
/// stack. Returns the questions and the words of the triggered abilities that stood on the stack.
fn play_on(
    driver: &mut Driver,
    drawn: u32,
    done: impl Fn(&Driver, &[Asked]) -> bool,
) -> Result<(Vec<Asked>, Vec<String>), ScriptError> {
    let (mut asked, mut words) = (Vec::new(), Vec::new());
    for _ in 0..600 {
        let state = driver.state();
        for id in state.stack() {
            if let Some(ability) = state.object(*id).and_then(|object| object.ability()) {
                let text = rules_words(ability.rules()).unwrap_or_default();
                if !words.contains(&text) {
                    words.push(text);
                }
            }
        }
        if state.stack().is_empty() && done(driver, &asked) {
            return Ok((asked, words));
        }
        let decision = driver.decision()?.clone();
        match &decision.kind {
            DecisionKind::ChooseNumber(options) => {
                asked.push((
                    decision.player,
                    options.text.clone(),
                    options.min,
                    options.max,
                ));
                driver.answer(Answer::ChooseNumber(NumberChoice::Number(drawn)))?;
            }
            DecisionKind::Priority(_) => {
                driver.pass()?;
            }
            _ => {
                driver.answer_passively()?;
            }
        }
    }
    Err(ScriptError::Stuck("the draws".into()))
}

#[rstest]
fn arcane_denial_asks_the_countered_spell_s_controller_how_many_cards_to_draw(
    #[values(2, 4)] seats: usize,
    #[values(0, 2)] drawn: u32,
) -> Result<(), ScriptError> {
    let mut scenario = Scenario::new(seats)
        .at(1, 0, Step::Main1)
        .hand(0, [bear()])
        .battlefield(0, (0..2).map(|_| ready(forest())))
        .hand(1, [strict("arcane_denial")])
        .battlefield(1, (0..2).map(|_| ready(island())));
    for seat in 0..seats {
        scenario = scenario.library(seat, (0..5).map(|_| island()).collect::<Vec<_>>());
    }
    let mut driver = Driver::from_scenario(scenario)?;
    driver.cast("Grizzly Bears")?;
    driver.pass()?;
    let spell = driver.state().stack()[0];
    let target = Target::Object(driver.state().object(spell).unwrap().reference());
    driver.cast_at("Arcane Denial", &[target])?;
    let (asked, words) = play_on(&mut driver, drawn, |driver, asked| {
        !asked.is_empty() && driver.state().turn().number() == 2
    })?;
    assert_eq!(
        asked,
        [(
            PlayerId::from_index(0),
            "Choose how many cards to draw, from 0 to 2.".to_owned(),
            0,
            Some(2)
        )]
    );
    assert!(words.iter().all(|text| !text.is_empty()), "{words:?}");
    assert!(
        (words.iter()).any(|text| text.ends_with(", that player may draw up to two cards.")),
        "{words:?}"
    );
    assert_eq!(hand(&driver, 0), usize::try_from(drawn).unwrap());
    Ok(())
}

/// The spell or creature card, the mana to cast it, and the most cards a player may draw.
fn draw_up_to(name: &str) -> (Arc<CardDefinition>, Vec<Arc<CardDefinition>>, u32) {
    let blue = || (0..4).map(|_| island()).collect::<Vec<_>>();
    let white = || (0..3).map(|_| plains()).collect::<Vec<_>>();
    match name {
        "Diminishing Returns" => (strict("diminishing_returns"), blue(), 7),
        "Indentured Djinn" => (card("Indentured Djinn").unwrap(), blue(), 3),
        "Truce" => (strict("truce"), white(), 2),
        "Temporary Truce" => (strict("temporary_truce"), white(), 2),
        other => panic!("no table for {other}"),
    }
}

#[rstest]
#[case::diminishing_returns("Diminishing Returns", true)]
#[case::indentured_djinn("Indentured Djinn", false)]
#[case::truce("Truce", true)]
#[case::temporary_truce("Temporary Truce", true)]
fn each_player_who_may_draw_up_to_a_number_is_asked_how_many(
    #[values(2, 4)] seats: usize,
    #[case] name: &str,
    #[case] caster_draws: bool,
) -> Result<(), ScriptError> {
    let (spell, lands, most) = draw_up_to(name);
    let mut scenario = Scenario::new(seats)
        .at(1, 0, Step::Main1)
        .hand(0, [spell])
        .battlefield(0, lands.into_iter().map(ready));
    for seat in 0..seats {
        scenario = scenario.library(seat, (0..20).map(|_| island()).collect::<Vec<_>>());
    }
    let mut driver = Driver::from_scenario(scenario)?;
    driver.cast(name)?;
    let (asked, words) = play_on(&mut driver, 1, |_, asked| !asked.is_empty())?;
    let question = format!("Choose how many cards to draw, from 0 to {most}.");
    let first = usize::from(!caster_draws);
    let expected: Vec<Asked> = (first..seats)
        .map(|seat| (PlayerId::from_index(seat), question.clone(), 0, Some(most)))
        .collect();
    assert_eq!(asked, expected);
    if name == "Indentured Djinn" {
        assert_eq!(
            words,
            ["When ~ enters, each other player may draw up to three cards."]
        );
    }
    for seat in first..seats {
        assert_eq!(
            hand(&driver, seat),
            1,
            "seat {seat} draws the one card it chose"
        );
    }
    Ok(())
}
