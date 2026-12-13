//! Goal: a question a rule of the game asks marks nothing in its card's words while the spell's own "may" marks its
//! clause: Path to Exile or Brackish Blunder on its caster's commander (Isperia, whose one "you may draw a card" must stay
//! unmarked) asks the commander's return as `foreign`, Path's search marks "Its controller may search …", at two and
//! four seats.
#![allow(clippy::unwrap_used, clippy::expect_used)]

use std::sync::Arc;

use mtg_engine::DecisionKind;
use mtg_engine::choose::YesNoChoice;
use mtg_engine::decision::Answer;
use mtg_engine::format::Commander;
use mtg_engine::manual::{ManualAction, ManualZone};
use mtg_protocol::AskingView;
use mtg_testkit::cards::{island, plains};
use mtg_testkit::corpus::card;
use mtg_testkit::{Driver, Scenario, ready};
use rstest::rstest;

const ISPERIA: &str = "Isperia, Supreme Judge";

/// Seat 0's commander Isperia on the battlefield and `spell` in hand, at `seats` seats.
fn table(spell: &str, seats: usize) -> Driver {
    let scenario = Scenario::new(seats)
        .format(Arc::new(Commander))
        .commanders(0, [card(ISPERIA).unwrap()])
        .hand(0, [card(spell).unwrap()])
        .battlefield(0, [ready(plains()), ready(island()), ready(island())])
        .library(0, [plains(), plains()]);
    let mut driver = Driver::from_scenario(scenario).unwrap();
    let object = driver.state().commanders().next().unwrap();
    driver
        .manual(ManualAction::Move {
            object,
            to: ManualZone::Battlefield,
        })
        .unwrap();
    driver
}

/// The words `view.clause` marks.
fn marked(view: &AskingView) -> Option<String> {
    let (start, end) = view.clause?;
    let units: Vec<u16> = view.text.as_deref()?.encode_utf16().collect();
    String::from_utf16(&units[start as usize..end as usize]).ok()
}

/// Casts `spell` on Isperia and answers yes to every question, returning each yes-or-no question's words with what
/// asks it.
fn questions(spell: &str, seats: usize) -> Vec<(String, AskingView)> {
    let mut driver = table(spell, seats);
    let target = driver.target_named(ISPERIA).unwrap();
    driver.cast_at(spell, &[target]).unwrap();
    let mut asked = Vec::new();
    for _ in 0..40 {
        let Ok(decision) = driver.decision() else {
            break;
        };
        let decision = decision.clone();
        if let DecisionKind::YesNo(options) = &decision.kind {
            let view = AskingView::of(driver.state(), decision.player, &decision).unwrap();
            asked.push((options.text.clone(), view));
            driver.answer(Answer::YesNo(YesNoChoice(true))).unwrap();
        } else {
            driver.answer_passively().unwrap();
        }
    }
    asked
}

#[rstest]
fn the_commander_question_marks_nothing_and_paths_search_marks_its_clause(
    #[values("Path to Exile", "Brackish Blunder")] spell: &str,
    #[values(2, 4)] seats: usize,
) {
    let asked = questions(spell, seats);
    let commander: Vec<_> = asked
        .iter()
        .filter(|(text, _)| text.contains("command zone"))
        .collect();
    assert_eq!(commander.len(), 1, "{asked:?}");
    let (_, view) = commander[0];
    assert!(view.foreign && view.clause.is_none(), "{view:?}");
    assert_eq!(view.name, ISPERIA);
    if spell == "Path to Exile" {
        let search = asked
            .iter()
            .find(|(_, view)| view.name == spell)
            .map(|(_, view)| marked(view));
        assert_eq!(
            search,
            Some(Some(
                "Its controller may search their library for a basic land card, put it onto the battlefield \
                 tapped, then shuffle."
                    .to_owned()
            )),
            "{asked:?}"
        );
    }
}
