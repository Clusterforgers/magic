//! Steps of a turn a team shares (CR 805.4): "at the beginning of each opponent's upkeep" and "of each player's upkeep"
//! trigger once for each player of the team, "of each upkeep" once.
//!
//! The rules file writes the last two alike (`whose` left out); only an ability that names the player whose step it is
//! ("that player") tells one of them from another, so the ability that does not name them triggers once.

use mtg_cards::ability::Ability;
use mtg_cards::refs::Ref;
use mtg_cards::trigger::TriggerPattern;

use super::Cause;
use crate::choose::Target;
use crate::resolve::Scope;

/// `causes` of the step that began, with one more for each other player of the active team whose step it also is.
pub(super) fn for_each_player(
    causes: Vec<Cause>,
    (when, rules): (&TriggerPattern, &Ability),
    scope: &Scope<'_>,
) -> Vec<Cause> {
    let TriggerPattern::StepBegins { whose, .. } = when else {
        return causes;
    };
    let ([only], true) = (&causes[..], scope.state.shares_turns()) else {
        return causes;
    };
    let several =
        matches!(whose, Ref::Opponents) || (whose.is_each_player() && names_player(rules));
    let ([Target::Player(first)], true, Ok(theirs)) =
        (&only.subjects[..], several, scope.players(whose))
    else {
        return causes;
    };
    let others = scope
        .state
        .active_players()
        .into_iter()
        .filter(|player| player != first && theirs.contains(player))
        .map(|player| Cause {
            subjects: vec![Target::Player(player)],
            ..only.clone()
        });
    std::iter::once(only.clone()).chain(others).collect()
}

/// Whether the ability names the player of its event.
fn names_player(rules: &Ability) -> bool {
    fn named(value: &serde_json::Value) -> bool {
        match value {
            serde_json::Value::String(word) => word.starts_with("Triggering"),
            serde_json::Value::Array(items) => items.iter().any(named),
            serde_json::Value::Object(map) => {
                map.keys().any(|key| key.starts_with("Triggering")) || map.values().any(named)
            }
            _ => false,
        }
    }
    serde_json::to_value(rules).is_ok_and(|value| named(&value))
}

#[cfg(test)]
mod tests {
    //! Goal: on the turn of a team, a trigger of each opponent's step and one of each player's step that names the player
    //! go on the stack once for each player of the team, one of each step and one of its controller's step once, and on
    //! the turn of a single player every one of them once.
    use std::sync::Arc;

    use mtg_cards::CardDefinition;
    use mtg_core::teams::{TeamMode, Teams};
    use rstest::rstest;

    use crate::events::Event;
    use crate::fixtures::state;
    use crate::fold::apply_event;
    use crate::triggers::detect;
    use crate::turn::Step;

    const THEIRS: &str = r#"{"StepBegins":{"step":"Upkeep","whose":"Opponents"}}"#;
    const ANY: &str = r#"{"StepBegins":{"step":"Upkeep"}}"#;
    const MINE: &str = r#"{"StepBegins":{"step":"Upkeep","whose":"You"}}"#;
    const THAT_PLAYER: &str = r#"{"Draw":{"who":"Triggering"}}"#;
    const YOU: &str = r#"{"Draw":{}}"#;

    #[rstest]
    #[case::each_opponents(TeamMode::TwoHeadedGiant, 2, THEIRS, YOU, 2)]
    #[case::each_players_who_draws(TeamMode::TwoHeadedGiant, 2, ANY, THAT_PLAYER, 2)]
    #[case::each_one(TeamMode::TwoHeadedGiant, 2, ANY, YOU, 1)]
    #[case::its_own(TeamMode::TwoHeadedGiant, 1, MINE, YOU, 1)]
    #[case::the_active_players_own(TeamMode::TwoHeadedGiant, 0, MINE, YOU, 1)]
    #[case::each_opponents_of_a_single_turn(TeamMode::Teams, 2, THEIRS, YOU, 1)]
    #[case::each_players_of_a_single_turn(TeamMode::Teams, 2, ANY, THAT_PLAYER, 1)]
    fn a_step_of_a_team_is_one_of_each_of_its_players(
        #[case] mode: TeamMode,
        #[case] seat: usize,
        #[case] when: &str,
        #[case] effect: &str,
        #[case] expected: usize,
    ) {
        let rules = format!(r#"{{"Triggered":{{"when":{when},"effects":[{effect}]}}}}"#);
        let clock = CardDefinition::new("Clock").with_rules(serde_json::from_str(&rules).unwrap());
        let mut boards = vec![vec![]; 4];
        boards[seat] = vec![Arc::new(clock)];
        let mut pre = state(vec![vec![]; 4], boards);
        pre.house_rules.teams = Some(Teams {
            mode,
            seats: vec![0, 0, 1, 1],
        });
        let events = [Event::StepBegan { step: Step::Upkeep }];
        let mut post = pre.clone();
        apply_event(&mut post, &events[0]).unwrap();
        assert_eq!(detect(&pre, &events, &post).len(), expected);
    }
}
