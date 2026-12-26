//! "Each other player" is every player but you (`Ref::OtherPlayers`), a teammate too; "each opponent" is
//! `Ref::Opponents`. The sentences are otherwise the same, so both ways go through the readers and writers of the opponents.

use crate::ability::Ability;
use crate::compile::read::ability_json::text_of;
use crate::seek::Seek as _;

/// The words of the opponents and those of every other player.
const WORDS: [(&str, &str); 4] = [
    ("each opponent", "each other player"),
    ("Each opponent", "Each other player"),
    ("an opponent", "another player"),
    ("An opponent", "Another player"),
];

/// The names of the two references in the data.
const OPPONENTS: &str = "\"Opponents\"";
const OTHERS: &str = "\"OtherPlayers\"";

/// Whether the text speaks of each other player.
fn says(text: &str) -> bool {
    text.contains("ach other player")
}

/// Whether the text speaks of each other player and of no opponent.
fn of_others_alone(text: &str) -> bool {
    says(text) && !text.contains("pponent")
}

/// Whether "each other player" is every player but you: no player is named before it whom it could leave out instead
/// ("Whenever a player casts a spell, each other player ..."); a comparison ("more cards than each other player") leaves out
/// the player compared.
fn apart_from_you(text: &str) -> bool {
    text.match_indices("ach other player").all(|(at, _)| {
        let before = &text[..at];
        before.ends_with("than e") || !before.contains(" player") && !before.starts_with("Player")
    })
}

/// The reading of a text about each other player: that of the same text about each opponent, for every player but you.
/// `None` for a text that does not speak of them or also names an opponent.
pub(super) fn read(text: &str, read: impl Fn(&str) -> Option<Ability>) -> Option<Ability> {
    if !of_others_alone(text) {
        return None;
    }
    let twin = text
        .swap_all("each other player", "each opponent")
        .swap_all("Each other player", "Each opponent");
    let found = read(text).or_else(|| read(&twin).filter(|_| apart_from_you(text)))?;
    renamed(&found, OPPONENTS, OTHERS).or(Some(found))
}

/// The wordings of an ability about every other player, those of the same ability about the opponents; `None` for any other
/// ability.
pub(super) fn texts(
    ability: &Ability,
    written: impl Fn(&Ability) -> Vec<String>,
) -> Option<Vec<String>> {
    let twin = renamed(ability, OTHERS, OPPONENTS)?;
    Some(
        written(&twin)
            .into_iter()
            .map(|text| {
                WORDS
                    .iter()
                    .fold(text, |text, (theirs, others)| text.replace(theirs, others))
            })
            .filter(|text| says(text) && apart_from_you(text) || text.contains("nother player"))
            .collect(),
    )
}

/// Leaves out the wordings that say "each other player", and name no opponent, of an ability about the opponents.
pub(super) fn keep_opponents(ability: &Ability, texts: &mut Vec<String>) {
    if texts.iter().any(|text| of_others_alone(text)) && names(ability, OPPONENTS) {
        texts.retain(|text| !of_others_alone(text));
    }
}

fn names(ability: &Ability, reference: &str) -> bool {
    text_of(ability).is_some_and(|json| json.contains(reference))
}

/// The ability with one reference in the place of the other; `None` when it does not name it.
fn renamed(ability: &Ability, from: &str, to: &str) -> Option<Ability> {
    let json = text_of(ability)?;
    if !json.contains(from) {
        return None;
    }
    serde_json::from_str(&json.replace(from, to)).ok()
}

#[cfg(test)]
mod tests {
    //! Goal: "each other player" reads as every player but you and "each opponent" as the opponents, each is written back
    //! with its own words only, and a text that leaves out another player than you is not read this way.
    use rstest::rstest;

    use crate::ability::Ability;
    use crate::compile::classify::ClauseKind;
    use crate::compile::read::{clause, same_written_text, written_variants};

    fn read(text: &str) -> Option<String> {
        let kind = if text.starts_with("At the") || text.starts_with("When") {
            ClauseKind::Triggered
        } else {
            ClauseKind::Spell
        };
        clause(text, kind, false).map(|found| serde_json::to_string(&found).unwrap())
    }

    #[rstest]
    #[case::discards("Each other player discards a card.")]
    #[case::is_dealt_damage("~ deals 2 damage to each other player.")]
    #[case::as_a_trigger("When ~ enters, each other player discards a card.")]
    #[case::their_step(
        "At the beginning of each other player's draw step, that player draws an additional card."
    )]
    fn each_other_player_is_every_player_but_you(#[case] text: &str) {
        let twin = text
            .replace("each other player", "each opponent")
            .replace("Each other player", "Each opponent");
        let others = read(text).expect("reads");
        assert!(
            others.contains("\"OtherPlayers\"") && !others.contains("\"Opponents\""),
            "{others}"
        );
        let others: Ability = serde_json::from_str(&others).unwrap();
        let written = written_variants(&others);
        assert!(
            written.iter().any(|w| same_written_text(w, text)),
            "{written:?}"
        );
        assert!(
            !written.iter().any(|w| same_written_text(w, &twin)),
            "{written:?}"
        );
        let opponents = serde_json::to_string(&others)
            .unwrap()
            .replace("OtherPlayers", "Opponents");
        let opponents: Ability = serde_json::from_str(&opponents).unwrap();
        let written = written_variants(&opponents);
        assert!(
            !written.iter().any(|w| same_written_text(w, text)),
            "{written:?}"
        );
    }

    #[rstest]
    #[case::the_caster("Whenever a player casts a spell, each other player draws a card.")]
    #[case::a_target("Target player draws a card. Each other player loses 1 life.")]
    fn a_text_that_leaves_out_another_player_is_not_read_as_you(#[case] text: &str) {
        assert!(read(text).is_none_or(|found| !found.contains("OtherPlayers")));
    }
}
