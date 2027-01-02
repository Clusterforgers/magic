//! Readings two wordings tell apart, which the readers and writers make as one: here the words and the tag go together.
//!
//! What follows a prevention (CR 615.12): "prevent that damage and put that many counters on it" happens for damage that
//! can't be prevented too (`ReplaceBy::PreventAnd`), "for each 1 damage prevented this way" does not
//! (`ReplaceBy::PreventedAnd`). And who did it (CR 608.2h): "that player" of "a source an opponent controls" is who
//! controlled it then (`Ref::DealerPlayer`), "that source's controller" is who does as the ability resolves. And who attacks
//! together (CR 805.10a): "creatures attack" is one event of a team (`as_one`), "a player attacks" one of each player.

use crate::ability::Ability;

/// Two readings of one shape: the plain tag the readers and writers use, the tag for the words, and the words.
struct Twin {
    plain: &'static str,
    said: &'static str,
    words: fn(&str) -> bool,
}

const TWINS: [Twin; 4] = [
    Twin {
        plain: "\"GroupAttacks\":{\"what\"",
        said: "\"GroupAttacks\":{\"as_one\":true,\"what\"",
        words: creatures_attack,
    },
    Twin {
        plain: "\"GroupAttacksAt\":{\"what\"",
        said: "\"GroupAttacksAt\":{\"as_one\":true,\"what\"",
        words: creatures_attack,
    },
    Twin {
        plain: "\"PreventAnd\"",
        said: "\"PreventedAnd\"",
        words: |text| text.contains("prevented this way"),
    },
    Twin {
        plain: "{\"ControllerOf\":\"Dealer\"}",
        said: "\"DealerPlayer\"",
        words: of_an_opponent,
    },
];

/// Whether the event is creatures of whichever players that attack, or players who are attacked, and no player who attacks
/// (CR 508.3d): the attackers of a team are one group.
fn creatures_attack(text: &str) -> bool {
    text.split("henever ").skip(1).any(|ability| {
        let event = ability.split(',').next().unwrap_or_default();
        [
            "creatures attack",
            "opponents control attack",
            "opponents are attacked",
        ]
        .iter()
        .any(|words| event.contains(words))
    })
}

/// Whether the text calls who controls the doer "that player" or "that opponent".
fn of_an_opponent(text: &str) -> bool {
    let named = ["an opponent controls", "an opponent control "];
    let Some((_, after)) = named.iter().find_map(|head| text.split_once(head)) else {
        return false;
    };
    ["that player", "that opponent"]
        .iter()
        .any(|player| after.contains(player))
        && !after.contains("controller")
        && !after.contains("that player controls")
}

/// The ability with every tag `from` written as `to`; `None` when it has none.
fn retagged(ability: &Ability, from: &str, to: &str) -> Option<Ability> {
    let json = serde_json::to_string(ability).ok()?;
    if !json.contains(from) {
        return None;
    }
    serde_json::from_str(&json.replace(from, to)).ok()
}

/// What `text` was read as, with the tags its words ask for.
pub(super) fn marked(text: &str, mut found: Ability) -> Ability {
    for twin in TWINS.iter().filter(|twin| (twin.words)(text)) {
        found = retagged(&found, twin.plain, twin.said).unwrap_or(found);
    }
    found
}

/// The wordings of an ability with a tag of its own words: those of `written` for the plain one that say so; `None` for any
/// other ability.
pub(super) fn texts(
    ability: &Ability,
    written: impl Fn(&Ability) -> Vec<String>,
) -> Option<Vec<String>> {
    TWINS.iter().find_map(|twin| {
        let mut texts = written(&retagged(ability, twin.said, twin.plain)?);
        texts.retain(|text| (twin.words)(text));
        Some(texts)
    })
}

/// Leaves out the wordings that ask for a tag of their own when the ability has the plain one; an attack by creatures is
/// said as one by a player.
pub(super) fn keep(ability: &Ability, texts: &mut Vec<String>) {
    for twin in &TWINS {
        if texts.iter().any(|text| (twin.words)(text))
            && serde_json::to_string(ability).is_ok_and(|json| json.contains(twin.plain))
        {
            let by_players =
                (texts.iter()).filter_map(|text| super::e16c_attacks::by_a_player(text));
            let by_players: Vec<String> = by_players.collect();
            texts.retain(|text| !(twin.words)(text));
            texts.extend(by_players);
        }
    }
}

#[cfg(test)]
mod tests {
    //! Goal: two readings of one shape are told apart by the words: a text gives the plain reading its own tag exactly when
    //! it says so, is a wording of that reading, and is none of the other one.
    use rstest::rstest;

    use super::{TWINS, marked, retagged};
    use crate::ability::Ability;
    use crate::compile::read::render::written_variants;

    const MANY: &str = r#"{"Replacement":{"when":{"Damage":{"to":"This"}},"by":{"PreventAnd":[{"RemoveCounters":{"from":"This","counter":"+1/+1","count":"Triggering"}}]}}}"#;
    const GAIN: &str = r#"{"Spell":{"effects":[{"Shield":{"by":{"PreventAnd":[{"GainLife":{"amount":"Triggering"}}]},"duration":"UntilEndOfTurn","when":{"Damage":{"source":[{"Type":"Creature"},{"In":"Battlefield"}]}}}}]}}"#;
    const DRAGON: &str = r#"{"Triggered":{"when":{"BecomesTarget":{"what":[{"Subtype":"Dragon"},{"ControlledBy":"You"}],"by":[{"ControlledBy":"Opponents"}]}},"effects":[{"DealDamage":{"source":"This","to":{"ControllerOf":"Dealer"},"amount":3}}]}}"#;
    const LEYLINE: &str = r#"{"Triggered":{"when":{"Batch":{"AnyOf":[{"PlayerBecomesTarget":{"who":"You","by":[{"ControlledBy":"Opponents"}]}},{"BecomesTarget":{"what":[{"ControlledBy":"You"}],"by":[{"ControlledBy":"Opponents"}]}}]}},"effects":[{"DealDamage":{"to":{"ControllerOf":"Dealer"},"amount":2}}]}}"#;

    /// Whether the text is a wording of the ability.
    fn says(ability: &Ability, text: &str) -> bool {
        let plain = |text: &str| {
            text.trim_end_matches('.')
                .to_ascii_lowercase()
                .replace("this creature", "~")
        };
        written_variants(ability)
            .iter()
            .any(|written| plain(written) == plain(text))
    }

    #[rstest]
    #[case::that_many(
        2,
        false,
        MANY,
        "If damage would be dealt to this creature, prevent that damage and remove that many +1/+1 counters from it."
    )]
    #[case::prevented_this_way(
        2,
        true,
        GAIN,
        "Prevent all damage that would be dealt by creatures this turn. You gain life equal to the damage prevented this way."
    )]
    #[case::to_that_player(
        3,
        true,
        DRAGON,
        "Whenever a Dragon you control becomes the target of a spell or ability an opponent controls, this creature deals 3 damage to that player."
    )]
    #[case::its_controller(
        3,
        false,
        LEYLINE,
        "Whenever you and/or at least one permanent you control becomes the target of a spell or ability an opponent controls, ~ deals 2 damage to that spell or ability's controller."
    )]
    fn the_words_tell_the_readings_apart(
        #[case] twin: usize,
        #[case] said: bool,
        #[case] json: &str,
        #[case] text: &str,
    ) {
        let twin = &TWINS[twin];
        let plain: Ability = serde_json::from_str(json).expect("an ability");
        let own = retagged(&plain, twin.plain, twin.said).expect("the reading with its own tag");
        let read = marked(text, plain.clone());
        assert_eq!(read == own, said);
        assert_eq!(read == plain, !said);
        let other = if said { &plain } else { &own };
        assert!(says(&read, text), "{:?}", written_variants(&read));
        assert!(!says(other, text));
    }
}
