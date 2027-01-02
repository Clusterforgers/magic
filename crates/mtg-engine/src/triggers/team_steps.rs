//! Steps of a turn a team shares (CR 805.4): "at the beginning of each opponent's upkeep" and "of each player's upkeep"
//! trigger once for each player of the team, "of each upkeep" once. "Whenever a player attacks" triggers once for each player
//! of the attacking team who attacked.
//!
//! The rules file writes the last two alike (`whose` left out); only an ability that names the player whose step it is
//! ("that player") tells one of them from another, so the ability that does not name them triggers once.

use mtg_cards::ability::Ability;
use mtg_cards::refs::{Pred, Ref, Selector};
use mtg_cards::trigger::TriggerPattern;
use mtg_core::card::CardType;
use mtg_core::ids::PlayerId;

use super::Cause;
use crate::characteristics::controller_of;
use crate::choose::Target;
use crate::resolve::Scope;

/// `causes` of the step that began, with one more for each other player of the active team whose step it also is.
pub(super) fn for_each_player(
    causes: Vec<Cause>,
    (when, rules): (&TriggerPattern, &Ability),
    scope: &Scope<'_>,
) -> Vec<Cause> {
    let whose = match when {
        TriggerPattern::StepBegins { whose, .. } => whose,
        TriggerPattern::GroupAttacks {
            what,
            at_least,
            as_one: false,
        }
        | TriggerPattern::GroupAttacksAt {
            what,
            at_least,
            as_one: false,
            ..
        } if scope.state.shares_turns() && of_a_player(what) => {
            return for_each_attacker(causes, *at_least, scope);
        }
        TriggerPattern::Clread17GroupAttacksWalker { .. } if scope.state.shares_turns() => {
            return for_each_attacker(causes, 1, scope);
        }
        _ => return causes,
    };
    let ([only], true) = (&causes[..], scope.state.shares_turns()) else {
        return causes;
    };
    let several = matches!(whose, Ref::Opponents | Ref::OtherPlayers)
        || (whose.is_each_player() && names_player(rules));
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

/// Whether the attackers of the pattern are the creatures of whoever attacks ("whenever a player attacks", "whenever an
/// opponent attacks you"), and no creature or player the ability names.
fn of_a_player(what: &Selector) -> bool {
    what.0.iter().all(|pred| match pred {
        Pred::Type(CardType::Creature)
        | Pred::AttackingPlayer(_)
        | Pred::AttackingPlayerOrPlaneswalker(_) => true,
        Pred::ControlledBy(by) => matches!(by, Ref::Opponents | Ref::OtherPlayers),
        _ => false,
    })
}

/// The causes of one attack of a team, each split into those of the players whose creatures attacked, of whom each needs
/// `at_least` of them (CR 508.3d, 805.10a).
fn for_each_attacker(causes: Vec<Cause>, at_least: u32, scope: &Scope<'_>) -> Vec<Cause> {
    let attacks = |attacker: &Target, player: PlayerId| {
        attacker
            .object()
            .and_then(|object| controller_of(scope.state, object.id))
            == Some(player)
    };
    let mut found = Vec::new();
    for cause in causes {
        for player in scope.state.active_players() {
            let subjects: Vec<Target> = (cause.subjects.iter().copied())
                .filter(|attacker| attacks(attacker, player))
                .collect();
            let amount = u32::try_from(subjects.len()).unwrap_or(u32::MAX);
            if amount == 0 || amount < at_least {
                continue;
            }
            let theirs = |shot: &crate::snapshot::Snapshot| {
                (subjects.iter().filter_map(|attacker| attacker.object()))
                    .any(|attacker| attacker.id == shot.id)
            };
            let snapshots = cause.snapshots.iter().filter(|shot| theirs(shot)).cloned();
            found.push(Cause {
                snapshots: snapshots.collect(),
                subjects,
                amount,
                ..cause.clone()
            });
        }
    }
    found
}

/// Whether the ability names the player of its event. "The active player" (Belbe, Corrupted Observer) names no one of a team.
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
    //! the turn of a single player every one of them once; "whenever a player attacks" triggers once for each player of the
    //! team who attacked with enough creatures, an attack of creatures the ability names otherwise once.
    use std::sync::Arc;

    use mtg_cards::CardDefinition;
    use mtg_core::ids::PlayerId;
    use mtg_core::teams::{TeamMode, Teams};
    use rstest::rstest;

    use crate::combat::AttackTarget;
    use crate::events::Event;
    use crate::fixtures::{creature, state};
    use crate::fold::apply_event;
    use crate::triggers::detect;
    use crate::turn::Step;

    const THEIRS: &str = r#"{"StepBegins":{"step":"Upkeep","whose":"Opponents"}}"#;
    const ANY: &str = r#"{"StepBegins":{"step":"Upkeep"}}"#;
    const MINE: &str = r#"{"StepBegins":{"step":"Upkeep","whose":"You"}}"#;
    const THAT_PLAYER: &str = r#"{"Draw":{"who":"Triggering"}}"#;
    const OTHERS: &str = r#"{"StepBegins":{"step":"Upkeep","whose":"OtherPlayers"}}"#;
    const WHOSE_TURN: &str = r#"{"Draw":{"who":"ActivePlayer"}}"#;
    const YOU: &str = r#"{"Draw":{}}"#;

    #[rstest]
    #[case::each_opponents(TeamMode::TwoHeadedGiant, 2, THEIRS, YOU, 2)]
    #[case::each_players_who_draws(TeamMode::TwoHeadedGiant, 2, ANY, THAT_PLAYER, 2)]
    #[case::each_step_of_the_active_player(TeamMode::TwoHeadedGiant, 2, ANY, WHOSE_TURN, 1)]
    #[case::each_other_players(TeamMode::TwoHeadedGiant, 2, OTHERS, YOU, 2)]
    #[case::the_teammates(TeamMode::TwoHeadedGiant, 1, OTHERS, YOU, 1)]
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

    const A_PLAYER: &str = r#"[{"Type":"Creature"}]"#;
    const CREATURES: &str = r#"[{"Type":"Creature"},"Attacking"]"#;
    const OPPONENT: &str = r#"[{"Type":"Creature"},{"ControlledBy":"Opponents"},{"AttackingPlayerOrPlaneswalker":"You"}]"#;
    const AS_ONE: &str = r#"[{"Type":"Creature"}],"as_one":true"#;

    #[rstest]
    #[case::each_head(TeamMode::TwoHeadedGiant, A_PLAYER, 1, [2, 1], &[2, 1])]
    #[case::one_head(TeamMode::TwoHeadedGiant, A_PLAYER, 1, [0, 3], &[3])]
    #[case::enough_of_one_head(TeamMode::TwoHeadedGiant, A_PLAYER, 3, [3, 1], &[3])]
    #[case::enough_of_both_together(TeamMode::TwoHeadedGiant, A_PLAYER, 3, [2, 1], &[])]
    #[case::creatures_of_anyone(TeamMode::TwoHeadedGiant, CREATURES, 3, [2, 1], &[3])]
    #[case::each_opponent(TeamMode::TwoHeadedGiant, OPPONENT, 1, [2, 1], &[2, 1])]
    #[case::two_of_one_opponent(TeamMode::TwoHeadedGiant, OPPONENT, 2, [2, 1], &[2])]
    #[case::creatures_of_the_team_together(TeamMode::TwoHeadedGiant, AS_ONE, 3, [2, 1], &[3])]
    #[case::a_player_alone(TeamMode::Teams, A_PLAYER, 1, [2, 0], &[2])]
    fn an_attack_of_a_team_is_one_of_each_of_its_players(
        #[case] mode: TeamMode,
        #[case] what: &str,
        #[case] at_least: u32,
        #[case] attackers: [usize; 2],
        #[case] expected: &[u32],
    ) {
        let rules = format!(
            r#"{{"Triggered":{{"when":{{"GroupAttacks":{{"what":{what},"at_least":{at_least}}}}},"effects":[{YOU}]}}}}"#
        );
        let clock = CardDefinition::new("Clock").with_rules(serde_json::from_str(&rules).unwrap());
        let mut boards = attackers
            .map(|count| vec![creature("Bear", 2, 2); count])
            .to_vec();
        boards.extend([vec![Arc::new(clock)], vec![]]);
        let mut pre = state(vec![vec![]; 4], boards);
        pre.house_rules.teams = Some(Teams {
            mode,
            seats: vec![0, 0, 1, 1],
        });
        let bears: Vec<_> = (pre.objects())
            .filter(|object| object.card().name == "Bear")
            .map(|object| (object.id(), AttackTarget::Player(PlayerId(2))))
            .collect();
        let events = [Event::AttackersDeclared {
            player: PlayerId(0),
            attackers: bears,
        }];
        let mut post = pre.clone();
        apply_event(&mut post, &events[0]).unwrap();
        let amounts: Vec<u32> = detect(&pre, &events, &post)
            .iter()
            .map(|found| found.cause.amount)
            .collect();
        assert_eq!(amounts, expected);
    }
}
