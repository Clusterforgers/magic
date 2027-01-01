//! Goal: a triggered ability a card gives to objects is found with its own quote on the card, over the whole corpus: where the writers word the ability as well, the quote opens with the same event.
#![allow(clippy::unwrap_used)]

use mtg_cards::ability::Ability;
use mtg_cards::compile::written_variants;
use mtg_cards::support::Caps;
use serde_json::Value;

use crate::common::{checks::Corpus, printed};

/// The triggered abilities `value` gives to objects, at any depth.
fn given(value: &Value, found: &mut Vec<Ability>) {
    match value {
        Value::Object(fields) => {
            for (name, inner) in fields {
                if name == "GrantAbility"
                    && let Ok(ability) = serde_json::from_value::<Ability>(inner.clone())
                    && matches!(ability, Ability::Triggered { .. })
                {
                    found.push(ability);
                }
                given(inner, found);
            }
        }
        Value::Array(list) => list.iter().for_each(|inner| given(inner, found)),
        _ => {}
    }
}

/// The event a wording opens with, without what cards and writers say apart: the own name in full or short, and case.
fn event(text: &str, name: &str) -> String {
    let short = name.split([',', ' ']).next().unwrap_or(name);
    let mut text = text.replace(name, "~").replace(short, "~");
    for own in [
        "creature",
        "permanent",
        "land",
        "artifact",
        "enchantment",
        "token",
    ] {
        text = text.replace(&format!("this {own}"), "~");
    }
    let text = text
        .to_lowercase()
        .replace("is put into a graveyard from the battlefield", "dies")
        .replace(" and whenever ", " or ");
    text.split_once(", ")
        .map_or(text.clone(), |(event, _)| event.to_owned())
}

#[test]
fn the_quote_kept_for_a_given_ability_opens_with_the_event_the_writers_say() {
    let library = Corpus::repo_library();
    let (mut kept, mut without, mut wrong) = (0, 0, Vec::new());
    for card in printed() {
        if !card.faces.iter().any(|face| face.oracle_text.contains('"')) {
            continue;
        }
        let definition = library.assemble(&card, &Caps::everything()).definition;
        let sides = std::iter::once(&definition).chain(&definition.faces);
        for rules in sides.flat_map(|side| &side.rules) {
            let mut abilities = Vec::new();
            given(&serde_json::to_value(&**rules).unwrap(), &mut abilities);
            for ability in abilities {
                let Some(quote) = definition.printed_granted(&ability) else {
                    without += 1;
                    continue;
                };
                kept += 1;
                let quote = event(quote, &definition.name);
                let ways = written_variants(&ability);
                let says = |way: &String| event(way, &definition.name) == quote;
                if !ways.is_empty() && !ways.iter().any(says) {
                    wrong.push(format!(
                        "{}: {quote:?} is not {:?}",
                        card.name,
                        ways.first()
                    ));
                }
            }
        }
    }
    println!("{kept} given abilities with their quote, {without} without");
    assert!(kept > 5 * without, "{kept} with a quote, {without} without");
    assert!(wrong.is_empty(), "{wrong:#?}");
}
