//! "Your team" is you and your teammates (`Ref::YourTeam`); "you" is `Ref::You`. The sentences are otherwise the same, so both
//! go through the readers and writers of yours.

use crate::ability::Ability;
use crate::compile::read::ability_json::text_of;

/// The words of what is yours and those of what is your team's.
const WORDS: [(&str, &str); 2] = [
    ("you control", "your team controls"),
    ("if you gained", "if your team gained"),
];

/// What is yours and what is your team's in the data: the controller of an object and the player of a tally.
const NAMES: [(&str, &str); 2] = [
    (
        "{\"ControlledBy\":\"You\"}",
        "{\"ControlledBy\":\"YourTeam\"}",
    ),
    (
        "{\"Tallied\":{\"who\":\"You\",",
        "{\"Tallied\":{\"who\":\"YourTeam\",",
    ),
];

/// The reading of a text about your team: that of the same text about you, for the whole team. `None` for a text that does
/// not speak of your team or also says the same of you.
pub(super) fn read(text: &str, read: impl Fn(&str) -> Option<Ability>) -> Option<Ability> {
    if !WORDS.iter().any(|(_, team)| text.contains(team))
        || WORDS.iter().any(|(yours, _)| text.contains(yours))
    {
        return None;
    }
    let twin = WORDS.iter().fold(text.to_owned(), |text, (yours, team)| {
        text.replace(team, yours)
    });
    renamed(&read(&twin)?, |(yours, team)| (yours, team))
}

/// The wordings of an ability about your team, those of the same ability about you; `None` for any other ability, and none
/// for one that also names what is yours.
pub(super) fn texts(
    ability: &Ability,
    written: impl Fn(&Ability) -> Vec<String>,
) -> Option<Vec<String>> {
    let twin = renamed(ability, |(yours, team)| (team, yours))?;
    let json = text_of(ability)?;
    if NAMES.iter().any(|(yours, _)| json.contains(yours)) {
        return Some(Vec::new());
    }
    Some(
        written(&twin)
            .into_iter()
            .filter_map(|text| {
                let team = WORDS.iter().fold(text.clone(), |text, (yours, team)| {
                    text.replace(yours, team)
                });
                (team != text).then_some(team)
            })
            .collect(),
    )
}

/// The ability with each name in the place of its twin, in the direction `way` gives; `None` when it has none of them.
fn renamed(
    ability: &Ability,
    way: impl Fn((&'static str, &'static str)) -> (&'static str, &'static str),
) -> Option<Ability> {
    let json = text_of(ability)?;
    let changed = NAMES.iter().fold(json.to_string(), |json, &names| {
        let (from, to) = way(names);
        json.replace(from, to)
    });
    (changed != *json).then(|| serde_json::from_str(&changed).ok())?
}

#[cfg(test)]
mod tests {
    //! Goal: "your team controls" and "your team gained life" read as you and your teammates, each is written back with its
    //! own words only, and never as what you alone control.
    use rstest::rstest;

    use crate::ability::Ability;
    use crate::compile::classify::ClauseKind;
    use crate::compile::read::{clause, same_written_text, written_variants};

    fn read(text: &str) -> Ability {
        let kind = if text.starts_with("At the") || text.starts_with("When") {
            ClauseKind::Triggered
        } else {
            ClauseKind::Static
        };
        clause(text, kind, false).expect("reads")
    }

    fn says(ability: &Ability, text: &str) -> bool {
        written_variants(ability)
            .iter()
            .any(|written| same_written_text(written, text))
    }

    #[rstest]
    #[case::group(
        "Warriors your team controls have haste.",
        "your team controls",
        "you control"
    )]
    #[case::entering(
        "Whenever another Warrior your team controls enters, put a +1/+1 counter on ~.",
        "your team controls",
        "you control"
    )]
    #[case::condition(
        "At the beginning of each end step, if your team gained life this turn, draw a card.",
        "your team gained",
        "you gained"
    )]
    fn a_teams_things_are_not_yours_alone(
        #[case] text: &str,
        #[case] team: &str,
        #[case] yours: &str,
    ) {
        let twin = text.replace(team, yours);
        let (of_team, of_you) = (read(text), read(&twin));
        assert!(
            serde_json::to_string(&of_team)
                .unwrap()
                .contains("YourTeam")
        );
        assert!(!serde_json::to_string(&of_you).unwrap().contains("YourTeam"));
        assert!(says(&of_team, text) && !says(&of_team, &twin));
        assert!(says(&of_you, &twin) && !says(&of_you, text));
    }
}
