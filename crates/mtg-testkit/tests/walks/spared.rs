//! Goal: nobody is asked for a permanent an effect or a cost can't sacrifice: on a board where both players control a permanent of each type that can't be sacrificed, no question whose answer is sacrificed offers one of them beside others (CR 101.2, 608.2d, 701.21a), whatever words or steps lead to the sacrifice.

use std::sync::Arc;

use mtg_cards::CardDefinition;
use mtg_cards::ability::Ability;
use mtg_core::ids::ObjectId;
use mtg_engine::choose::CardsChoice;
use mtg_engine::decision::{Answer, DecisionKind};
use mtg_engine::events::ZoneCause;
use mtg_engine::{Engine, Event};
use mtg_testkit::RandomBot;
use mtg_testkit::bot::apply_answer;
use rstest::rstest;

use crate::boards::plain;
use crate::pool::{PARTS, part, report};
use crate::walk::{answer, asked_of_bound};

/// Answers a resolution may take after the question.
const ANSWERS: usize = 30;

/// Cards that have a player choose first and sacrifice what was chosen in a step of its own, with its rule.
const ACCEPTED: &[(&str, &str)] = &[(
    "Make an Example",
    "the creatures are separated into piles: one that can't be sacrificed belongs to a pile too",
)];

/// Whether the permanent is one of those of the board that can't be sacrificed.
fn bound(engine: &Engine, id: ObjectId) -> bool {
    (engine.state().object(id)).is_some_and(|object| object.card().name.starts_with("Plain Bound"))
}

/// Whether `picked` is sacrificed by what was under way when it was the answer.
fn sacrificed(engine: &Engine, all: Vec<ObjectId>, picked: ObjectId) -> bool {
    let mut copy = engine.clone();
    let Some(decision) = copy.decision().cloned() else {
        return false;
    };
    let waits = copy.state().stack().len();
    let before = copy.events().len();
    if apply_answer(&mut copy, &decision, Answer::ChooseCards(CardsChoice(all))).is_err() {
        return false;
    }
    let mut bot = RandomBot::new(1, 0);
    for _ in 0..ANSWERS {
        let under_way = copy.state().resolving().is_some()
            || !matches!(
                copy.decision().map(|asked| &asked.kind),
                Some(DecisionKind::Priority(_))
            );
        if !under_way || copy.state().stack().len() < waits || answer(&mut copy, &mut bot).is_none()
        {
            break;
        }
    }
    copy.events()[before..].iter().any(|event| {
        matches!(event, Event::ZoneChanged { object, cause: ZoneCause::Sacrificed, .. } if *object == picked)
    })
}

/// What is wrong with the question open now: it offers what can't be sacrificed where another answer is sacrificed.
fn offers_the_impossible(engine: &Engine) -> Option<String> {
    let DecisionKind::ChooseCards(options) = &engine.decision()?.kind else {
        return None;
    };
    let barred = *options.from.iter().find(|id| bound(engine, **id))?;
    let free: Vec<ObjectId> = (options.from.iter().copied())
        .filter(|id| !bound(engine, *id))
        .collect();
    let count = usize::try_from(options.min.max(1)).ok()?;
    let picks = free.get(..count)?.to_vec();
    let first = picks[0];
    let mut with = picks.clone();
    with[0] = barred;
    let decision = engine.decision()?.clone();
    let taken = apply_answer(
        &mut engine.clone(),
        &decision,
        Answer::ChooseCards(CardsChoice(with)),
    );
    (sacrificed(engine, picks, first) && taken.is_ok()).then(|| {
        let name = |id: ObjectId| {
            let object = engine.state().object(id);
            object.map_or_default(|object| object.card().name.clone())
        };
        format!(
            "{:?} offers {} beside {}",
            options.text,
            name(barred),
            name(first)
        )
    })
}

fn walked(card: &Arc<CardDefinition>) -> Vec<String> {
    let found = asked_of_bound(card, offers_the_impossible);
    found
        .into_iter()
        .map(|one| format!("{}: {one}", card.name))
        .collect()
}

/// Whether anything in the rules of the card sacrifices.
fn sacrifices(card: &CardDefinition) -> bool {
    format!("{card:?}").contains("Sacrifice")
}

#[rstest]
fn nothing_that_cannot_be_sacrificed_is_offered(
    #[values(0, 1, 2, 3, 4, 5, 6, 7)] tens: usize,
    #[values(0, 1, 2, 3, 4, 5)] ones: usize,
) {
    let at = tens * 6 + ones;
    assert!(at < PARTS);
    let cards: Vec<_> = part(at)
        .into_iter()
        .filter(|card| sacrifices(card))
        .collect();
    let found: Vec<String> = cards
        .iter()
        .filter(|card| !ACCEPTED.iter().any(|(name, _)| *name == card.name))
        .flat_map(walked)
        .collect();
    report("spared", at, cards.len(), &found);
}

/// The walk sees a choice that offers what can't be sacrificed, and none in the same with the right filter.
#[rstest]
#[case::offered("", true)]
#[case::left_out(r#","CanBeSacrificed""#, false)]
fn a_choice_that_offers_it_is_seen(#[case] filter: &str, #[case] seen: bool) {
    let rules = format!(
        r#"{{"Spell":{{"effects":[{{"Choose":{{"from":{{"Each":[{{"Type":"Creature"}},{{"ControlledBy":"You"}}{filter}]}},"as":"s"}}}},{{"GainLife":{{"amount":1}}}},{{"Sacrifice":{{"filter":[{{"Is":{{"Bound":"s"}}}}]}}}}]}}}}"#
    );
    let card = plain(
        "Plain Price",
        "{B}",
        &[mtg_core::card::CardType::Sorcery],
        &[],
    );
    let card = Arc::new(card.with_rules(serde_json::from_str::<Ability>(&rules).unwrap()));
    assert_eq!(!walked(&card).is_empty(), seen, "{:?}", walked(&card));
}
