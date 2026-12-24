//! "Discarded this way": the cards a step discarded are counted wherever the discard put them (CR 701.9, CR 614.6: a card
//! exiled instead is still discarded). An amount that looks for them only in graveyards is another count, so it keeps
//! only the wordings that say "graveyard".

use crate::compile::read::ability_json::value_of;
use serde_json::Value;

use crate::ability::Ability;

/// The amounts that look objects up by a selector.
const COUNTS: [&str; 5] = ["Count", "CardTypes", "Largest", "Greatest", "Total"];

/// Takes the wordings that never say "graveyard" from an ability that counts discarded cards in graveyards alone.
pub(super) fn fm4_say_graveyard(ability: &Ability, texts: &mut Vec<String>) {
    if texts.iter().all(|text| text.contains("graveyard")) {
        return;
    }
    let Some(value) = value_of(ability) else {
        return;
    };
    let mut names = Vec::new();
    discards(&value, &mut names);
    if !names.is_empty() && counts_graveyards(&value, &names, false) {
        texts.retain(|text| text.contains("graveyard"));
    }
}

/// The names the discards in the value bind their cards to.
fn discards<'a>(value: &'a Value, names: &mut Vec<&'a str>) {
    match value {
        Value::Object(map) => {
            if let Some(name) = map
                .get("Discard")
                .and_then(|discard| discard.get("as"))
                .and_then(Value::as_str)
            {
                names.push(name);
            }
            map.values().for_each(|part| discards(part, names));
        }
        Value::Array(parts) => parts.iter().for_each(|part| discards(part, names)),
        _ => {}
    }
}

/// Whether an amount in the value selects cards of one of the names in graveyards alone.
fn counts_graveyards(value: &Value, names: &[&str], amount: bool) -> bool {
    match value {
        Value::Object(map) => map.iter().any(|(key, part)| {
            // The selector of a reference inside names objects again; an amount inside one counts for itself.
            let amount = COUNTS.contains(&key.as_str()) || (amount && key != "Each");
            counts_graveyards(part, names, amount)
        }),
        Value::Array(parts) => {
            let bound = parts.iter().any(|pred| {
                pred.pointer("/Is/Bound")
                    .and_then(Value::as_str)
                    .is_some_and(|name| names.contains(&name))
            });
            let graveyard = parts
                .iter()
                .any(|pred| pred.get("In").and_then(Value::as_str) == Some("Graveyard"));
            (amount && bound && graveyard)
                || parts
                    .iter()
                    .any(|part| counts_graveyards(part, names, amount))
        }
        _ => false,
    }
}

#[cfg(test)]
mod tests {
    //! Goal: a count of discarded cards that looks only in graveyards never reads back as "that many" or "discarded this way", for each amount and through nested steps, while a count of them in any zone, a count of other cards in graveyards and a card returned from a graveyard keep their wordings.
    use rstest::rstest;

    use super::*;

    const ANYWHERE: &str = r#"{"AnyOf":[{"In":"Battlefield"},{"In":"Hand"},{"In":"Library"},{"In":"Graveyard"},{"In":"Exile"},{"In":"Stack"}]}"#;

    fn kept(discard: &str, then: &str, text: &str) -> bool {
        let json = format!(r#"{{"Spell":{{"effects":[{discard},{then}]}}}}"#);
        let ability: Ability = serde_json::from_str(&json).unwrap();
        let mut texts = vec![text.to_owned()];
        fm4_say_graveyard(&ability, &mut texts);
        !texts.is_empty()
    }

    #[rstest]
    #[case::in_graveyards(r#"{"In":"Graveyard"}"#, "Draw that many cards.", false)]
    #[case::in_graveyards_and_said_so(
        r#"{"In":"Graveyard"}"#,
        "Draw a card for each of them in a graveyard.",
        true
    )]
    #[case::anywhere(ANYWHERE, "Draw that many cards.", true)]
    fn a_count_in_graveyards_alone_is_said(
        #[case] zone: &str,
        #[case] text: &str,
        #[case] stays: bool,
        #[values("Count", "CardTypes")] amount: &str,
        #[values(false, true)] nested: bool,
    ) {
        let draw =
            format!(r#"{{"Draw":{{"count":{{"{amount}":[{{"Is":{{"Bound":"d"}}}},{zone}]}}}}}}"#);
        let then = if nested {
            format!(r#"{{"May":{{"effects":[{draw}]}}}}"#)
        } else {
            draw
        };
        assert_eq!(kept(r#"{"Discard":{"as":"d"}}"#, &then, text), stays);
    }

    #[rstest]
    #[case::other_cards(r#"{"Draw":{"count":{"Count":[{"Type":"Land"},{"In":"Graveyard"}]}}}"#)]
    #[case::a_card_returned(
        r#"{"Move":{"what":{"Each":[{"Is":{"Bound":"d"}},{"In":"Graveyard"}]},"to":"Hand"}}"#
    )]
    fn other_uses_of_a_graveyard_keep_their_words(#[case] then: &str) {
        assert!(kept(r#"{"Discard":{"as":"d"}}"#, then, "Words."));
    }

    #[test]
    fn a_name_no_discard_bound_is_no_discard() {
        let draw = r#"{"Draw":{"count":{"Count":[{"Is":{"Bound":"d"}},{"In":"Graveyard"}]}}}"#;
        assert!(kept(r#"{"Mill":{"as":"d"}}"#, draw, "Words."));
    }
}
