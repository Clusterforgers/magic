//! Whole abilities of the fm4 card pack that no other writer words: each is matched whole as data and worded as the
//! card prints it.

use std::sync::LazyLock;

use crate::ability::Ability;

/// The abilities, as JSON, each with its wording (`fm4_wholes.json`: a list of `[ability, wording]` pairs, the card's
/// name as `~`).
const FM4_WHOLES: &str = include_str!("fm4_wholes.json");

/// The entries parsed once.
static FM4_SHAPES: LazyLock<Vec<(Ability, String)>> = LazyLock::new(|| {
    serde_json::from_str::<Vec<(serde_json::Value, String)>>(FM4_WHOLES)
        .unwrap_or_default()
        .into_iter()
        .filter_map(|(shape, text)| Some((serde_json::from_value(shape).ok()?, text)))
        .collect()
});

/// Adds the wording of an ability that one of the entries matches whole.
pub(in crate::compile::read) fn fm4_add(ability: &Ability, texts: &mut Vec<String>) {
    for (shape, text) in FM4_SHAPES.iter() {
        if shape == ability {
            texts.push(text.clone());
        }
    }
}

#[cfg(test)]
mod tests {
    //! Goal: every entry of the fm4 table parses and is worded as its card prints it, and the same ability in another number, pile or chooser is not.
    use super::{FM4_SHAPES, FM4_WHOLES, fm4_add};
    use crate::ability::Ability;

    #[test]
    fn fm4_every_whole_parses() {
        let entries: Vec<serde_json::Value> = serde_json::from_str(FM4_WHOLES).unwrap();
        assert_eq!(FM4_SHAPES.len(), entries.len());
    }

    #[test]
    fn fm4_only_the_exact_ability_is_worded() {
        for (shape, text) in FM4_SHAPES.iter() {
            let mut texts = Vec::new();
            fm4_add(shape, &mut texts);
            assert_eq!(texts, std::slice::from_ref(text));
            let json = serde_json::to_string(shape).unwrap();
            for (from, to) in [
                (r#""face_down":"One""#, r#""face_down":"Both""#),
                (r#""face_down":"Both","#, ""),
                (
                    r#""PlayerLooksAtTop":{"who""#,
                    r#""PlayerLooksAtTop":{"of""#,
                ),
                (r#""as":"proliferated""#, r#""as":"other""#),
                (r#"{"Color":"Black"}"#, r#"{"Color":"Red"}"#),
                (r#""Scry":{"count":2}"#, r#""Scry":{"count":3}"#),
            ] {
                if let Ok(near) = serde_json::from_str::<Ability>(&json.replacen(from, to, 1))
                    && near != *shape
                {
                    let mut texts = Vec::new();
                    fm4_add(&near, &mut texts);
                    assert!(texts.is_empty(), "{texts:?}");
                }
            }
        }
    }
}
