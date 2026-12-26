//! clread10: cards exiled from the top of a library until one is found, which may then be cast (checker only): "Exile
//! cards from the top of your library until you exile a nonland card. You may cast that card without paying its mana cost
//! if the spell's mana value is less than or equal to the amount of life you gained this turn. Otherwise, put it into
//! your hand.", and "Put the exiled cards not cast this way on the bottom of your library in a random order." The head
//! and the end of the ability and the number compared are said by the writers that know them.

use crate::seek::Seek as _;
use serde_json::{Value, json};

use super::twin_json::inner_mut;
use super::w4d_parts::{joined, wordings};
use crate::ability::Ability;
use crate::compile::read::library::filter_text;
use crate::compile::read::triggers::article;
use crate::refs::Selector;

/// Adds the wordings of an ability in one of the shapes.
pub(in crate::compile::read) fn add(ability: &Ability, texts: &mut Vec<String>) {
    let effects = ability.effects();
    if !matches!(
        effects.first(),
        Some(crate::effect::Effect::ExileUntil { .. })
    ) {
        return;
    }
    let Ok(value) = serde_json::to_value(ability) else {
        return;
    };
    let Ok(Value::Array(steps)) = serde_json::to_value(effects) else {
        return;
    };
    let Some(said) = sentences(&value, &steps) else {
        return;
    };
    for text in with_steps(&value, &json!({"Draw": {}})) {
        for (words, end) in ["Draw a card.", "draw a card."]
            .iter()
            .filter_map(|draw| text.split_once(draw))
        {
            if end.contains(" card") {
                continue;
            }
            for sentence in &said {
                let whole = format!("{}{end}", joined(words, sentence));
                if !texts.contains(&whole) {
                    texts.push(whole);
                }
            }
        }
    }
}

/// The wordings of the ability with this one step in place of its own.
fn with_steps(value: &Value, step: &Value) -> Vec<String> {
    let mut value = value.clone();
    let Some(inner) = inner_mut(&mut value).and_then(Value::as_object_mut) else {
        return Vec::new();
    };
    inner.remove("targets");
    inner.insert("effects".to_owned(), json!([step]));
    wordings(&value)
}

/// Whose library it is, as the sentences say it.
#[derive(Clone, Copy)]
struct Whose {
    opening: &'static str,
    their: &'static str,
    mover: &'static str,
}

/// The sentences of the steps, each wording.
fn sentences(value: &Value, steps: &[Value]) -> Option<Vec<String>> {
    let [until, cast, rest @ ..] = steps else {
        return None;
    };
    let until = until.get("ExileUntil")?;
    let whose = match until.get("who") {
        None => Whose {
            opening: "exile cards from the top of your library until you exile",
            their: "your",
            mover: "put",
        },
        Some(who) if *who == json!("Triggering") => Whose {
            opening: "that player exiles cards from the top of their library until they exile",
            their: "their",
            mover: "that player puts",
        },
        Some(_) => return None,
    };
    let keys = ["who", "filter", "as", "exiled_as"];
    if (until.as_object()?.keys()).any(|key| !keys.contains(&key.as_str())) {
        return None;
    }
    let found = json!({"Bound": until.get("as")?});
    let filter: Selector = serde_json::from_value(until.get("filter")?.clone()).ok()?;
    let kind = filter_text(&filter, false)?;
    let opening = format!("{} {} {kind}", whose.opening, article(&kind));
    let cast = cast.get("CastFromZone")?;
    let keys = ["what", "free", "spell", "otherwise"];
    if (cast.as_object()?.keys()).any(|key| !keys.contains(&key.as_str()))
        || cast.get("what") != Some(&found)
        || cast.get("free") != Some(&json!(true))
    {
        return None;
    }
    let conditions = match cast.get("spell") {
        None => vec![String::new()],
        Some(spell) => small_enough(value, spell)?,
    };
    let ends: Vec<String> = match (cast.get("otherwise"), rest) {
        (None, []) => vec![String::new()],
        (Some(otherwise), []) if *otherwise == json!([{"Move": {"what": found, "to": "Hand"}}]) => {
            [
                "Otherwise, put it into your hand",
                "If you don't cast that card this way, put it into your hand",
                "If you don't, put that card into your hand",
            ]
            .iter()
            .filter(|_| until.get("who").is_none())
            .map(|end| format!(". {end}"))
            .collect()
        }
        (None, [moved]) => {
            let exiled = json!({"Bound": until.get("exiled_as")?});
            let still = json!({"Each": [{"Is": exiled}, {"In": "Exile"}]});
            let bottom = json!({"Library": {"place": "Bottom", "order": "Random"}});
            [&exiled, &still]
                .iter()
                .any(|what| *moved == json!({"Move": {"what": what, "to": bottom}}))
                .then_some(())?;
            let Whose { their, mover, .. } = whose;
            let place = format!("on the bottom of {their} library in a random order");
            ["not cast this way", "that weren't cast this way"]
                .iter()
                .flat_map(|left| {
                    let bottomed = format!("{mover} the exiled cards {left} {place}");
                    [
                        format!(". Then {bottomed}"),
                        format!(". {}", super::w4d_parts::capitalized(&bottomed)),
                    ]
                })
                .collect()
        }
        _ => return None,
    };
    let mut said = Vec::new();
    for card in ["that card", "the exiled card", "it"] {
        for condition in &conditions {
            for end in &ends {
                said.push(format!(
                    "{opening}. You may cast {card} without paying its mana cost{condition}{end}."
                ));
            }
        }
    }
    Some(said)
}

/// The words for a spell whose mana value is no more than a number, or less than it: " if the spell's mana value is 8 or
/// less".
fn small_enough(value: &Value, spell: &Value) -> Option<Vec<String>> {
    let [only] = spell.as_array()?.as_slice() else {
        return None;
    };
    let test = only.get("Compare")?;
    if test.get("stat") != Some(&json!("ManaValue")) {
        return None;
    }
    let below = match test.get("op")?.as_str()? {
        "Le" => "less than or equal to",
        "Lt" => "less than",
        _ => return None,
    };
    let most = test.get("to")?;
    let limits: Vec<String> = if let Some(number) = most.as_u64() {
        if below == "less than" {
            vec![format!("less than {number}")]
        } else {
            vec![format!("{number} or less")]
        }
    } else {
        with_steps(value, &json!({"GainLife": {"amount": most}}))
            .iter()
            .filter_map(|text| {
                text.cut_once("ou gain life equal to ")
                    .and_then(|(_, amount)| amount.split_once('.'))
                    .map(|(amount, _)| format!("{below} {amount}"))
            })
            .collect()
    };
    let said: Vec<String> = limits
        .iter()
        .flat_map(|limit| {
            [
                format!(" if the spell's mana value is {limit}"),
                format!(" if that spell's mana value is {limit}"),
                format!(" if it's a spell with mana value {limit}"),
            ]
        })
        .collect();
    (!said.is_empty()).then_some(said)
}
