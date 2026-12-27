//! The words of an option that begins with a choice of its own ("an opponent gains 1 life", "put a +1/+1 counter on a
//! creature an opponent controls"): what is chosen is said where the later effects name it.

use mtg_cards::ability::Ability;
use mtg_cards::compile::table_words;
use mtg_cards::effect::{Destination, Effect};
use mtg_cards::refs::{Ref, TargetSpec};
use serde_json::{Value, json};

/// The words of the effects when the first chooses one thing and the others act on it. The choice is written as a
/// target, whose words the writer has, and "target" is then taken back.
pub(super) fn label(effects: &[Effect]) -> Option<String> {
    let [
        Effect::Choose {
            who: Ref::You,
            from,
            count,
            bind,
            rest_as: None,
            differ: None,
        },
        acts @ ..,
    ] = effects
    else {
        return None;
    };
    if acts.is_empty() || !count.is_one() {
        return None;
    }
    let what = match from {
        Ref::Opponents => json!("Opponent"),
        Ref::EachPlayer => json!("Player"),
        Ref::Each(filter) => json!({ "Object": filter }),
        _ => return None,
    };
    let targets: Vec<TargetSpec> = serde_json::from_value(json!([{ "what": what }])).ok()?;
    let mut acts = serde_json::to_value(acts).ok()?;
    aim(&mut acts, bind);
    let text = table_words(&Ability::Spell {
        targets,
        effects: serde_json::from_value(acts).ok()?,
    })?;
    let said = untargeted(text.trim_end_matches('.'))?;
    let mut chars = said.chars();
    let first = chars.next()?.to_uppercase();
    Some(first.chain(chars).collect())
}

/// The words of a card of the player's own chosen in exile and put into the hand ("put an artifact card you own from
/// exile into your hand"), written as one returned from the graveyard.
pub(super) fn from_exile(effects: &[Effect]) -> Option<String> {
    let mut value = serde_json::to_value(effects).ok()?;
    let from = value.pointer_mut("/0/Choose/from/Each")?.as_array_mut()?;
    let exile = json!({ "In": "Exile" });
    from.iter().find(|part| **part == exile)?;
    from.retain(|part| *part != json!({ "Not": "FaceDown" }));
    for part in from {
        if *part == exile {
            *part = json!({ "In": "Graveyard" });
        }
    }
    let said = label(&serde_json::from_value::<Vec<Effect>>(value).ok()?)?;
    let what = said
        .strip_prefix("Return ")?
        .strip_suffix(" from your graveyard to your hand")?;
    Some(format!("Put {what} you own from exile into your hand"))
}

/// The words of a card named before that moves: "put it onto the battlefield tapped".
pub(super) fn put(effects: &[Effect]) -> Option<String> {
    let [
        Effect::Move {
            what: Ref::Bound(_) | Ref::Triggering,
            to,
            ..
        },
    ] = effects
    else {
        return None;
    };
    let place = match to {
        Destination::Hand => "into its owner's hand",
        Destination::Graveyard => "into its owner's graveyard",
        Destination::Battlefield { tapped: true, .. } => "onto the battlefield tapped",
        Destination::Battlefield { .. } => "onto the battlefield",
        _ => return None,
    };
    Some(format!("Put it {place}"))
}

/// The words of effects that name one thing chosen before ("put it on top of its owner's library", "that player discards
/// a card"), of a payment asked for ("sacrifice a nonland permanent") and of an option in which nothing happens. The
/// thing named is written as a target, whose words the writer has, and a pronoun then stands for it.
pub(super) fn plain(effects: &[Effect]) -> Option<String> {
    if effects.is_empty() {
        return Some("Do nothing".to_owned());
    }
    if let [Effect::Pay { cost, .. }] = effects {
        let asked = json!({ "Activated": { "cost": cost, "effects": [{ "Draw": {} }] } });
        let text = table_words(&serde_json::from_value(asked).ok()?)?;
        return capital(text.split_once(':')?.0);
    }
    let mut value = serde_json::to_value(effects).ok()?;
    sized(&mut value);
    let mut named = Vec::new();
    names(&value, &mut named);
    let one = match named.as_slice() {
        [] => {
            let text = table_words(&Ability::Spell {
                targets: Vec::new(),
                effects: serde_json::from_value(value).ok()?,
            })?;
            return capital(text.trim_end_matches('.'));
        }
        [one] => one,
        _ => return None,
    };
    replace(&mut value, one);
    // A target may be a player as well: the word fits both.
    let (it, its) = if one.get("Target").is_some() {
        ("the target", "the target's")
    } else {
        ("it", "its")
    };
    let kinds = [
        (
            json!({ "Object": [{ "Type": "Creature" }] }),
            "creature",
            it,
            its,
        ),
        (json!({ "Object": [{ "Type": "Land" }] }), "land", it, its),
        (
            json!({ "Object": [{ "In": "Graveyard" }] }),
            "card from a graveyard",
            it,
            its,
        ),
        (json!("Player"), "player", "that player", "that player's"),
    ];
    let effects: Vec<Effect> = serde_json::from_value(value).ok()?;
    kinds.into_iter().find_map(|(what, noun, it, its)| {
        let targets: Vec<TargetSpec> = serde_json::from_value(json!([{ "what": what }])).ok()?;
        let text = table_words(&Ability::Spell {
            targets,
            effects: effects.clone(),
        })?;
        let mut said = text.trim_end_matches('.').to_owned();
        for (thing, word) in [
            (format!("arget {noun}'s"), "\u{1}"),
            (format!("arget {noun}"), "\u{2}"),
            (format!("hat {noun}'s"), "\u{1}"),
            (format!("hat {noun}"), "\u{2}"),
        ] {
            for first in ["t", "T"] {
                said = said.replace(&format!("{first}{thing}"), word);
            }
        }
        // Another target left in the words is not the thing chosen before.
        if said.contains("arget") {
            return None;
        }
        capital(&said.replace('\u{1}', its).replace('\u{2}', it))
    })
}

/// The text with a capital first letter.
fn capital(text: &str) -> Option<String> {
    let mut chars = text.chars();
    let first = chars.next()?.to_uppercase();
    Some(first.chain(chars).collect())
}

/// Writes a token with a size of its own as a plain token when the size is a number.
fn sized(value: &mut Value) {
    if let Some(token) = value.pointer("/Sized")
        && let (Some(size), Some(Value::Object(plain))) = (
            token.get("size").and_then(Value::as_i64),
            token.get("token"),
        )
    {
        let mut plain = plain.clone();
        plain.insert("power".to_owned(), json!(size));
        plain.insert("toughness".to_owned(), json!(size));
        *value = json!({ "Custom": plain });
        return;
    }
    match value {
        Value::Object(map) => map.values_mut().for_each(sized),
        Value::Array(items) => items.iter_mut().for_each(sized),
        _ => {}
    }
}

/// Whether the value names one thing chosen before: a target or what a name is bound to.
fn is_name(value: &Value) -> bool {
    value.as_object().is_some_and(|map| {
        map.len() == 1 && (map.contains_key("Target") || map.contains_key("Bound"))
    })
}

/// The things chosen before that the value names, each once.
fn names(value: &Value, found: &mut Vec<Value>) {
    if is_name(value) {
        if !found.contains(value) {
            found.push(value.clone());
        }
        return;
    }
    match value {
        Value::Object(map) => map.values().for_each(|inner| names(inner, found)),
        Value::Array(items) => items.iter().for_each(|inner| names(inner, found)),
        _ => {}
    }
}

/// Writes the first target for `one` and leaves out the names effects bind.
fn replace(value: &mut Value, one: &Value) {
    if value == one {
        *value = json!({ "Target": 0 });
        return;
    }
    match value {
        Value::Object(map) => map.values_mut().for_each(|inner| replace(inner, one)),
        Value::Array(items) => items.iter_mut().for_each(|inner| replace(inner, one)),
        _ => {}
    }
}

/// Writes the first target for the name the choice bound.
fn aim(value: &mut Value, bind: &str) {
    if *value == json!({ "Bound": bind }) {
        *value = json!({ "Target": 0 });
        return;
    }
    match value {
        Value::Object(map) => map.values_mut().for_each(|inner| aim(inner, bind)),
        Value::Array(items) => items.iter_mut().for_each(|inner| aim(inner, bind)),
        _ => {}
    }
}

/// The sentence with "a" for its one "target"; none when it has no target or several.
fn untargeted(text: &str) -> Option<String> {
    let lower = text.to_ascii_lowercase();
    let at = lower.find("target ")?;
    let rest = text.get(at + "target ".len()..)?;
    if rest.to_ascii_lowercase().contains("target") {
        return None;
    }
    let article = if rest.starts_with(['a', 'e', 'i', 'o', 'u', 'A', 'E', 'I', 'O', 'U']) {
        "an"
    } else {
        "a"
    };
    Some(format!("{}{article} {rest}", text.get(..at)?))
}

#[cfg(test)]
mod tests {
    //! Goal: an option that chooses first is offered in words that say what is chosen, one that acts on something chosen before says it by a pronoun, and one without a choice, with a choice of another player or with nothing done to it has no words here.
    use rstest::rstest;

    use super::*;

    #[rstest]
    #[case::an_opponent(
        r#"[{"Choose":{"from":"Opponents","as":"o"}},{"GainLife":{"who":{"Bound":"o"},"amount":1}}]"#,
        Some("An opponent gains 1 life")
    )]
    #[case::a_creature(
        r#"[{"Choose":{"from":{"Each":[{"Type":"Creature"},{"ControlledBy":"Opponents"}]},"as":"c"}},{"PutCounters":{"on":{"Bound":"c"},"counter":"+1/+1"}}]"#,
        Some("Put a +1/+1 counter on a creature an opponent controls")
    )]
    #[case::a_land(
        r#"[{"Choose":{"from":{"Each":[{"Type":"Land"},{"Not":{"ControlledBy":"You"}}]},"as":"l"}},{"Continuous":{"affected":{"Bound":"l"},"mods":[{"SetController":"You"}],"duration":"Forever"}}]"#,
        Some("Gain control of a land you don't control")
    )]
    #[case::nothing_done(r#"[{"Choose":{"from":"Opponents","as":"o"}}]"#, None)]
    #[case::no_choice(r#"[{"Draw":{}}]"#, None)]
    #[case::another_chooser(
        r#"[{"Choose":{"who":"Opponents","from":"Opponents","as":"o"}},{"Draw":{"who":{"Bound":"o"}}}]"#,
        None
    )]
    fn a_choice_is_said_where_it_is_named(#[case] effects: &str, #[case] said: Option<&str>) {
        let effects: Vec<Effect> = serde_json::from_str(effects).unwrap();
        assert_eq!(label(&effects).as_deref(), said);
    }

    #[rstest]
    #[case::a_place_in_a_library(
        r#"[{"Move":{"what":{"Target":0},"to":{"Library":{"place":"Top"}}}}]"#,
        Some("Put the target on top of its owner's library")
    )]
    #[case::a_counter(
        r#"[{"PutCounters":{"on":{"Bound":"token"},"counter":"+1/+1"}}]"#,
        Some("Put a +1/+1 counter on it")
    )]
    #[case::a_player(
        r#"[{"Discard":{"who":{"Target":0},"count":3}}]"#,
        Some("That player discards three cards")
    )]
    #[case::a_payment(
        r#"[{"Pay":{"who":{"Target":0},"cost":[{"Discard":{}}],"unpaid":[{"LoseLife":{"who":{"Target":0},"amount":3}}]}}]"#,
        Some("Discard a card")
    )]
    #[case::a_sized_token(
        r#"[{"CreateToken":{"token":{"Sized":{"size":2,"token":{"name":"Spirit","colors":["White"],"types":["Creature"],"subtypes":["Spirit"]}}}}}]"#,
        Some("Create a 2/2 white Spirit creature token")
    )]
    #[case::nothing(r"[]", Some("Do nothing"))]
    #[case::two_things(r#"[{"Attach":{"what":{"Bound":"a"},"to":{"Bound":"b"}}}]"#, None)]
    fn what_was_chosen_before_is_said_by_a_pronoun(
        #[case] effects: &str,
        #[case] said: Option<&str>,
    ) {
        let effects: Vec<Effect> = serde_json::from_str(effects).unwrap();
        assert_eq!(plain(&effects).as_deref(), said);
    }

    #[rstest]
    #[case::a_card_in_exile(
        r#"[{"Choose":{"from":{"Each":[{"Type":"Artifact"},{"OwnedBy":"You"},{"In":"Exile"},{"Not":"FaceDown"}]},"as":"c"}},{"Move":{"what":{"Bound":"c"},"to":"Hand"}}]"#,
        Some("Put an artifact card you own from exile into your hand"),
        None
    )]
    #[case::onto_the_battlefield(
        r#"[{"Move":{"what":{"Bound":"c"},"to":{"Battlefield":{"tapped":true}}}}]"#,
        None,
        Some("Put it onto the battlefield tapped")
    )]
    fn a_card_that_moves_is_said_with_its_place(
        #[case] effects: &str,
        #[case] exiled: Option<&str>,
        #[case] moved: Option<&str>,
    ) {
        let effects: Vec<Effect> = serde_json::from_str(effects).unwrap();
        assert_eq!(from_exile(&effects).as_deref(), exiled);
        assert_eq!(put(&effects).as_deref(), moved);
    }
}
