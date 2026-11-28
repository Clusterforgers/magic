//! Sticker lines (CR 123) whose wordings no other reader joins: each entry of `un34s_wholes.json` is an ability with the
//! words a sheet prints for it, read when a clause says exactly those words and written back from the ability.

use std::sync::LazyLock;

use super::tokens::same_text;
use crate::ability::Ability;

/// The entries, as JSON: a list of `[ability, wording]` pairs.
const UN34S_WHOLES: &str = include_str!("un34s_wholes.json");

/// The entries parsed once; one that does not parse is dropped (a test holds that none is).
static UN34S_SHAPES: LazyLock<Vec<(Ability, String)>> = LazyLock::new(|| {
    serde_json::from_str::<Vec<(serde_json::Value, String)>>(UN34S_WHOLES)
        .unwrap_or_default()
        .into_iter()
        .filter_map(|(shape, text)| Some((serde_json::from_value(shape).ok()?, text)))
        .collect()
});

/// Reads a clause that is the wording of one ability of the table.
pub(super) fn un34s_whole_read(text: &str) -> Option<Ability> {
    UN34S_SHAPES
        .iter()
        .find(|(_, wording)| same_text(wording, text))
        .map(|(shape, _)| shape.clone())
}

/// Adds the wording of an ability that one of the entries matches whole.
pub(super) fn un34s_add_wholes(ability: &Ability, texts: &mut Vec<String>) {
    for (shape, text) in UN34S_SHAPES.iter() {
        if shape == ability && !texts.contains(text) {
            texts.push(text.clone());
        }
    }
}

#[cfg(test)]
mod tests {
    //! Goal: every entry of the table parses, reads back from its own words and writes them back, the same ability with
    //! one part changed is not written as that wording, and a near miss of the words reads as nothing.
    #![allow(clippy::unwrap_used)]
    use super::*;
    use crate::compile::read::render::written_variants;
    use crate::compile::read::tokens::same_written_text;

    #[test]
    fn un34s_every_whole_parses_and_reads_back() {
        let entries: Vec<serde_json::Value> = serde_json::from_str(UN34S_WHOLES).unwrap();
        assert_eq!(UN34S_SHAPES.len(), entries.len());
        for (shape, text) in UN34S_SHAPES.iter() {
            assert_eq!(un34s_whole_read(text).as_ref(), Some(shape), "{text}");
            assert!(
                written_variants(shape)
                    .iter()
                    .any(|written| same_written_text(written, text)),
                "{text} {:?}",
                written_variants(shape)
            );
        }
    }

    #[rstest::rstest]
    #[case("\"count\":2", "\"count\":3")]
    #[case("\"R107GenericMana\"", "\"ManaValue\"")]
    #[case("\"by\":2", "\"by\":3")]
    #[case("\"R374Types\"", "\"R374CreatureTypes\"")]
    #[case("\"power\":-4", "\"power\":-3")]
    #[case("\"AtLeastOne\"", "\"Every\"")]
    #[case("\"Opponents\"", "\"You\"")]
    #[case("\"Brushwagg\"", "\"Squirrel\"")]
    #[case("\"Land\"", "\"Creature\"")]
    fn un34s_a_changed_part_is_not_written_whole(#[case] from: &str, #[case] to: &str) {
        let mut changed_any = false;
        for (shape, text) in UN34S_SHAPES.iter() {
            let json = serde_json::to_string(shape).unwrap();
            if !json.contains(from) {
                continue;
            }
            let changed = json.replacen(from, to, 1);
            let near: Ability = serde_json::from_str(&changed).unwrap();
            changed_any = true;
            assert!(
                !written_variants(&near)
                    .iter()
                    .any(|written| same_written_text(written, text)),
                "{changed}"
            );
        }
        assert!(changed_any, "{from}");
    }

    #[rstest::rstest]
    #[case("two +1/+1 counters", "three +1/+1 counters")]
    #[case("nonland card", "nonland permanent card")]
    #[case("plus one", "plus two")]
    #[case("its owner's control", "your control")]
    #[case("generic mana", "colored mana")]
    #[case("twice that many", "thrice that many")]
    #[case("a Brushwagg", "a Squirrel")]
    #[case("-4/-4", "-4/-3")]
    #[case("any number of target creatures", "one or two target creatures")]
    #[case("for each creature blocking it", "for each creature you control")]
    #[case("same power and/or", "same power and")]
    #[case("can't block this creature", "can't block")]
    #[case("and this permanent is a creature", "and you control a creature")]
    fn un34s_a_near_miss_reads_as_nothing(#[case] from: &str, #[case] to: &str) {
        let mut missed_any = false;
        for (_, text) in UN34S_SHAPES.iter() {
            if text.contains(from) {
                let near = text.replacen(from, to, 1);
                missed_any = true;
                assert_eq!(un34s_whole_read(&near), None, "{near}");
            }
        }
        assert!(missed_any, "{from}");
    }
}
