//! czd: a copy that keeps the name of its card ("except its name is ~"). The clause shows the card's name as `~`, the data
//! spells it out: what is written toward the clause names the card as the clause does.

use serde_json::Value;

use crate::ability::Ability;

/// The ability with the card's whole name shown as `~` where a change of name or a test for a name gives it; `None` when
/// none does.
pub(super) fn as_itself(ability: &Ability, name: &str) -> Option<Ability> {
    let mut value = serde_json::to_value(ability).ok()?;
    shown(&mut value, name).then(|| serde_json::from_value(value).ok())?
}

/// Shows the name as `~` anywhere in the value; whether it stood there.
fn shown(value: &mut Value, name: &str) -> bool {
    match value {
        Value::Object(map) => map.iter_mut().fold(false, |found, (key, inner)| {
            let names = matches!(key.as_str(), "SetName" | "Named") && inner.as_str() == Some(name);
            if names {
                *inner = Value::from("~");
            }
            names | shown(inner, name) | found
        }),
        Value::Array(items) => items
            .iter_mut()
            .fold(false, |found, item| shown(item, name) | found),
        _ => false,
    }
}

#[cfg(test)]
mod tests {
    //! Goal: only the card's whole name, given as a name, is shown as the clause shows it.

    use rstest::rstest;
    use serde_json::json;

    use super::*;

    #[rstest]
    #[case::the_card("Lazav, Dimir Mastermind", true)]
    #[case::a_part_of_its_name("Lazav", false)]
    #[case::another_card("Lazav, the Multifarious", false)]
    fn a_name_is_the_cards_own_or_stays(#[case] given: &str, #[case] own: bool) {
        let ability: Ability = serde_json::from_value(json!({ "Spell": { "effects": [
            { "BecomeCopy": { "what": "This", "of": "Attached", "duration": "Forever",
                "except": [{ "SetName": given }] } }
        ] } }))
        .unwrap();
        let found = as_itself(&ability, "Lazav, Dimir Mastermind")
            .map(|ability| serde_json::to_string(&ability).unwrap());
        assert_eq!(found.is_some(), own);
        assert!(found.is_none_or(|text| text.contains(r#""SetName":"~""#)));
    }
}
