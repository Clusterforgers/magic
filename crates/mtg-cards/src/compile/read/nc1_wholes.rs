//! Abilities of the Dune cards, Motivated Pony and Quicksilver Fountain whose wordings no other reader or writer
//! joins: each entry of `nc1_wholes.json` is an ability with the words the card prints for it, read when a clause says
//! exactly those words and written back from the ability.

use std::sync::LazyLock;

use super::tokens::same_text;
use crate::ability::Ability;

/// The entries, as JSON: a list of `[ability, wording]` pairs.
const NC1_WHOLES: &str = include_str!("nc1_wholes.json");

/// The entries parsed once; one that does not parse is dropped (a test holds that none is).
static NC1_SHAPES: LazyLock<Vec<(Ability, String)>> = LazyLock::new(|| {
    serde_json::from_str::<Vec<(serde_json::Value, String)>>(NC1_WHOLES)
        .unwrap_or_default()
        .into_iter()
        .filter_map(|(shape, text)| Some((serde_json::from_value(shape).ok()?, text)))
        .collect()
});

/// Reads a clause that is the wording of one ability of the table.
pub(super) fn nc1_whole_read(text: &str) -> Option<Ability> {
    NC1_SHAPES
        .iter()
        .find(|(_, wording)| same_text(wording, text))
        .map(|(shape, _)| shape.clone())
}

/// Adds the wording of an ability that one of the entries matches whole.
pub(super) fn nc1_add_wholes(ability: &Ability, texts: &mut Vec<String>) {
    for (shape, text) in NC1_SHAPES.iter() {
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

    #[test]
    fn nc1_every_whole_parses_and_reads_back() {
        let entries: Vec<serde_json::Value> = serde_json::from_str(NC1_WHOLES).unwrap();
        assert_eq!(NC1_SHAPES.len(), entries.len());
        for (shape, text) in NC1_SHAPES.iter() {
            assert_eq!(nc1_whole_read(text).as_ref(), Some(shape), "{text}");
            assert!(
                written_variants(shape)
                    .iter()
                    .any(|written| super::super::tokens::same_written_text(written, text)),
                "{text} {:?}",
                written_variants(shape)
            );
        }
    }

    #[rstest::rstest]
    #[case::any_player_counted("\"op\":\"Ge\",\"right\":1", "\"op\":\"Ge\",\"right\":2")]
    #[case::greater_power("\"op\":\"Lt\"", "\"op\":\"Gt\"")]
    #[case::each_opponent_twice("\"max\":1", "\"max\":2")]
    #[case::least_power("\"GreatestAmong\"", "\"LeastAmong\"")]
    #[case::your_creatures_too(
        "{\"ControlledBy\":\"Opponents\"}]}}",
        "{\"ControlledBy\":\"EachPlayer\"}]}}"
    )]
    #[case::into_hand("\"to\":\"Graveyard\"", "\"to\":\"Hand\"")]
    #[case::three_players("\"min\":2,\"max\":2", "\"min\":3,\"max\":3")]
    #[case::lands_plotted("{\"Not\":{\"Type\":\"Land\"}}]", "{\"Type\":\"Land\"}]")]
    #[case::no_food("{\"Subtype\":\"Food\"}", "{\"Subtype\":\"Clue\"}")]
    #[case::smaller_bonus("\"power\":2,\"toughness\":2", "\"power\":1,\"toughness\":1")]
    #[case::forever_island("{\"WhileHasCounter\":{\"Other\":\"flood\"}}", "\"Forever\"")]
    #[case::controller_chooses(
        "{\"ChosenBy\":{\"who\":\"Triggering\"",
        "{\"ChosenBy\":{\"who\":\"You\""
    )]
    #[case::any_end_step_count("\"op\":\"Eq\",\"right\":0", "\"op\":\"Eq\",\"right\":1")]
    fn nc1_a_changed_part_is_not_written_whole(#[case] from: &str, #[case] to: &str) {
        let mut hit = false;
        for (shape, text) in NC1_SHAPES.iter() {
            let json = serde_json::to_string(shape).unwrap();
            if !json.contains(from) {
                continue;
            }
            hit = true;
            let changed = json.replacen(from, to, 1);
            if let Ok(near) = serde_json::from_str::<Ability>(&changed) {
                assert!(
                    !written_variants(&near)
                        .iter()
                        .any(|written| super::super::tokens::same_written_text(written, text)),
                    "{changed}"
                );
            }
        }
        assert!(hit, "no entry has {from}");
    }

    #[rstest::rstest]
    #[case("For each player who controlled", "For each opponent who controlled")]
    #[case("with lesser power", "with greater power")]
    #[case("with the greatest power", "with the least power")]
    #[case("put it into their graveyard", "put it into their hand")]
    #[case("two target players' libraries", "target player's library")]
    #[case("an additional +2/+2", "an additional +1/+1")]
    #[case("non-Island land", "non-Swamp land")]
    #[case("are Islands, remove", "are Swamps, remove")]
    fn nc1_a_near_miss_reads_as_nothing(#[case] from: &str, #[case] to: &str) {
        assert!(NC1_SHAPES.iter().any(|(_, text)| text.contains(from)));
        for (_, text) in NC1_SHAPES.iter() {
            if text.contains(from) {
                let near = text.replacen(from, to, 1);
                assert_eq!(nc1_whole_read(&near), None, "{near}");
            }
        }
    }
}
