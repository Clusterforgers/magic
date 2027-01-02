//! Goal: no "you may" of any proven card or draft asks a player without words, also one in an ability the card gives away (a static ability, a token, an effect that lasts), and a seat at a table reads what the ability given to its creature offers.
#![allow(clippy::unwrap_used, clippy::expect_used)]

use std::collections::BTreeSet;
use std::sync::Arc;

use mtg_cards::CardDefinition;
use mtg_cards::ability::Ability;
use mtg_cards::card::Card;
use mtg_cards::cores::par_map;
use mtg_cards::effect::{Effect, branches};
use mtg_cards::printed_lines::{PrintedLines, printed_lines};
use mtg_engine::DecisionKind;
use mtg_engine::resolve::may_words;
use mtg_import::scryfall::cards;
use mtg_protocol::AskingView;
use mtg_protocol::asking::may_question;
use mtg_testkit::cards::{bear, island};
use mtg_testkit::{Driver, Scenario, corpus, ready};
use rstest::rstest;
use serde_json::Value;

/// Every ability written anywhere in `value`: the card's own and those it gives away.
fn abilities(value: &Value, found: &mut Vec<Ability>) {
    match value {
        Value::Object(fields) => {
            let named = ["Triggered", "Activated", "Spell", "Loyalty"];
            if fields.len() == 1
                && fields.keys().all(|key| named.contains(&key.as_str()))
                && let Ok(ability) = serde_json::from_value(value.clone())
            {
                found.push(ability);
            }
            fields.values().for_each(|inner| abilities(inner, found));
        }
        Value::Array(items) => items.iter().for_each(|inner| abilities(inner, found)),
        _ => {}
    }
}

/// The places of the questions whether to do something, at any depth.
fn offers(effects: &[Effect], holder: &[usize], found: &mut Vec<(Vec<usize>, Vec<Effect>)>) {
    for (at, effect) in effects.iter().enumerate() {
        let mut path = holder.to_vec();
        path.push(at);
        if let Effect::May { effects, .. } = effect {
            found.push((path.clone(), effects.clone()));
        }
        for (branch, inner) in branches(effect).into_iter().enumerate() {
            path.push(branch);
            offers(inner, &path, found);
            path.pop();
        }
    }
}

/// The record of a draft, whose text the questions are worded from, as a card with its printed lines.
fn draft(rules: &Value, record: &str) -> CardDefinition {
    let card: Card = serde_json::from_value(rules.clone()).unwrap();
    let list = if record.trim_start().starts_with('[') {
        record.to_owned()
    } else {
        format!("[{record}]")
    };
    let printed = corpus::printed_card(&cards(list.as_bytes()).next().unwrap().unwrap());
    let mut side = CardDefinition::new(card.name.clone());
    let lines = card
        .faces
        .iter()
        .zip(&printed.faces)
        .flat_map(|(face, print)| {
            let spell = print.type_line.contains("Instant") || print.type_line.contains("Sorcery");
            let lines = printed_lines(&print.oracle_text, spell, &face.abilities);
            (face.abilities.iter().zip(lines))
                .filter_map(|(ability, line)| Some((Arc::new(ability.clone()), line?)))
                .collect::<Vec<_>>()
        });
    side.printed = PrintedLines::new(lines.collect());
    side
}

/// Every proven card and draft with a "you may": its name, its card with the printed lines, and its rules.
fn rules() -> Vec<(String, Arc<CardDefinition>, Value)> {
    let folder = |path: &str| concat!(env!("CARGO_MANIFEST_DIR"), "/..").to_owned() + path;
    let mut found = Vec::new();
    for (place, drafts) in [
        (folder("/mtg-cards/cards"), false),
        (folder("/mtg-cli/drafts"), true),
    ] {
        for entry in std::fs::read_dir(&place).unwrap() {
            let path = entry.unwrap().path();
            if path.extension().is_none_or(|kind| kind != "json") {
                continue;
            }
            let text = std::fs::read_to_string(&path).unwrap();
            if !text.contains("\"May\"") {
                continue;
            }
            let value: Value = serde_json::from_str(&text).unwrap();
            let name = value["name"].as_str().unwrap().to_owned();
            let card = if drafts {
                let record = path
                    .parent()
                    .unwrap()
                    .join("fixtures")
                    .join(path.file_name().unwrap());
                Arc::new(draft(&value, &std::fs::read_to_string(record).unwrap()))
            } else {
                corpus::card(&name).unwrap()
            };
            found.push((name, card, value));
        }
    }
    assert!(found.len() > 500, "the rules files are read");
    found
}

/// The offers of a card that ask in no words: those of its own abilities with its text at hand, and those of the abilities
/// it gives away in the words of the rules alone, for whatever has them prints none of it.
fn silent(name: &str, card: &CardDefinition, rules: &Value) -> Vec<String> {
    let mut own = Vec::new();
    let mut given = Vec::new();
    for ability in rules["faces"]
        .as_array()
        .unwrap()
        .iter()
        .flat_map(|face| face["abilities"].as_array().cloned().unwrap_or_default())
    {
        if let Ok(ability) = serde_json::from_value::<Ability>(ability.clone()) {
            own.push(ability);
        }
        for inner in ability
            .as_object()
            .into_iter()
            .flat_map(|fields| fields.values())
        {
            abilities(inner, &mut given);
        }
    }
    let bearer = bear();
    let asked = (own.iter().map(|ability| (card, ability)))
        .chain(given.iter().map(|ability| (&*bearer, ability)));
    let mut silent = Vec::new();
    for (holder, ability) in asked {
        let mut asked = Vec::new();
        offers(ability.effects(), &[], &mut asked);
        for (path, effects) in asked {
            if may_words(&effects).is_empty() && may_question(holder, ability, &path).is_none() {
                silent.push(format!("{name} at {path:?}: {effects:?}"));
            }
        }
    }
    silent
}

#[test]
fn every_offer_has_words() {
    let found: BTreeSet<String> =
        par_map(&rules(), |(name, card, rules)| silent(name, card, rules))
            .into_iter()
            .flatten()
            .collect();
    assert!(
        found.is_empty(),
        "{} questions without words:\n{}",
        found.len(),
        found.into_iter().collect::<Vec<_>>().join("\n")
    );
}

#[rstest]
fn a_given_ability_says_what_it_offers(#[values(2, 4)] seats: usize) {
    let land = |name: &str| ready(corpus::card(name).unwrap());
    let mut driver = Driver::from_scenario(
        Scenario::new(seats)
            .format(std::sync::Arc::new(mtg_engine::format::Commander))
            .commanders(0, [corpus::card("Tobias, Doomed Conqueror").unwrap()])
            .library(0, vec![island(); 8])
            .battlefield(
                0,
                std::iter::once(ready(corpus::card("Noble Heritage").unwrap()))
                    .chain(["Plains", "Plains", "Plains", "Island", "Island"].map(land)),
            ),
    )
    .unwrap();
    driver.cast("Tobias, Doomed Conqueror").unwrap();
    for _ in 0..4 * seats {
        if matches!(driver.decision().unwrap().kind, DecisionKind::YesNo(_)) {
            break;
        }
        driver.pass().unwrap();
    }
    let decision = driver.decision().unwrap();
    let own = match &decision.kind {
        DecisionKind::YesNo(options) => options.text.clone(),
        other => panic!("no yes or no is asked: {other:?}"),
    };
    // A question without words of its own on the wire shows those of the decision.
    let asked = AskingView::in_game(driver.engine(), decision.player, decision)
        .and_then(|asked| asked.question)
        .unwrap_or(own);
    assert_eq!(asked, "Put 2 +1/+1 counters on a creature you control?");
}
