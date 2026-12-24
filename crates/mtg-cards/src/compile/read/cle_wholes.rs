//! Engine pack abilities whose wordings no other reader or writer joins: each entry of `cle_wholes.json` is an ability
//! with the words the card prints for it (the card's name as `~`), read when a clause says exactly those words and
//! written back from the ability, so another count, step or event in the same ability never reads back.

use std::sync::LazyLock;

use super::tokens::same_text;
use crate::ability::Ability;

/// The entries, as JSON: a list of `[ability, wording]` pairs.
const CLE_WHOLES: &str = include_str!("cle_wholes.json");

/// The entries parsed once.
static CLE_SHAPES: LazyLock<Vec<(Ability, String)>> = LazyLock::new(|| {
    serde_json::from_str::<Vec<(serde_json::Value, String)>>(CLE_WHOLES)
        .unwrap_or_default()
        .into_iter()
        .filter_map(|(shape, text)| Some((serde_json::from_value(shape).ok()?, text)))
        .collect()
});

/// The ability of the entry whose wording is the clause.
pub(super) fn cle_whole_read(text: &str) -> Option<Ability> {
    CLE_SHAPES
        .iter()
        .find(|(_, wording)| same_text(wording, text))
        .map(|(ability, _)| ability.clone())
}

/// Adds the wording of an ability that one of the entries matches whole.
pub(super) fn cle_add_wholes(ability: &Ability, texts: &mut Vec<String>) {
    for (shape, text) in CLE_SHAPES.iter() {
        if shape == ability && !texts.contains(text) {
            texts.push(text.clone());
        }
    }
}

#[cfg(test)]
mod tests {
    //! Goal: every entry of the table parses, reads back from its own words and writes them back, and a near miss of its
    //! words (a player, a kind, a number or the way it left changed) reads as nothing.
    use super::{CLE_SHAPES, CLE_WHOLES, cle_add_wholes, cle_whole_read};

    #[test]
    fn cle_every_whole_parses_and_reads_back() {
        let entries: Vec<serde_json::Value> = serde_json::from_str(CLE_WHOLES).unwrap();
        assert_eq!(CLE_SHAPES.len(), entries.len());
        for (ability, text) in CLE_SHAPES.iter() {
            assert_eq!(cle_whole_read(text).as_ref(), Some(ability), "{text}");
            let mut texts = Vec::new();
            cle_add_wholes(ability, &mut texts);
            assert!(texts.contains(text), "{text}");
        }
    }

    #[test]
    fn cle_a_near_miss_reads_as_nothing() {
        let swaps = [
            ("dies this way", "is destroyed this way"),
            ("a white creature", "a black creature"),
            ("controller", "owner"),
            ("power", "toughness"),
        ];
        let mut tried = 0;
        for (_, text) in CLE_SHAPES.iter() {
            for (from, to) in swaps {
                if text.contains(from) {
                    tried += 1;
                    let near = text.replacen(from, to, 1);
                    assert!(cle_whole_read(&near).is_none(), "{near}");
                }
            }
        }
        assert!(tried >= swaps.len());
    }
}
