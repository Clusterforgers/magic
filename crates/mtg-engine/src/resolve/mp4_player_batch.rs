//! "Each player sacrifices all creatures they control": what the players of a repeat do, they do at the same time
//! (CR 101.4, 608.2), so the passes of a `RepeatEach` over players are one batch for the abilities that trigger on them,
//! as the steps of an `Effect::Together` are. A body that casts spells, pays costs, flips coins or rolls dice stays one
//! player after another, and so does one that moves cards by two steps of a kind ("then sacrifices a third of the lands").

use mtg_cards::effect::{Effect, branches};
use mtg_cards::refs::Ref;

/// Whether the passes of the effect are one batch: a repeat over a group of players whose body only does things players
/// can do at once.
pub(crate) fn passes_together(effect: &Effect) -> bool {
    let Effect::RepeatEach { over, effects, .. } = effect else {
        return false;
    };
    let mut moved = Vec::new();
    players(over) && effects.iter().all(|step| at_once(step, &mut moved))
}

/// Whether the reference is a group of players.
fn players(over: &Ref) -> bool {
    matches!(
        over,
        Ref::EachPlayer
            | Ref::Opponents
            | Ref::OtherPlayers
            | Ref::OpponentsOf(_)
            | Ref::PlayersWhere { .. }
    )
}

/// Whether the players can do the step at once; `moved` holds the kinds of the steps before it that move cards, each of
/// which stands once in a body.
fn at_once(step: &Effect, moved: &mut Vec<std::mem::Discriminant<Effect>>) -> bool {
    match step {
        Effect::Sacrifice { .. }
        | Effect::Destroy { .. }
        | Effect::Exile { .. }
        | Effect::Move { .. }
        | Effect::Discard { .. }
        | Effect::Draw { .. }
        | Effect::Mill { .. }
        | Effect::LoseLife { .. }
        | Effect::GainLife { .. }
        | Effect::DealDamage { .. }
        | Effect::CreateToken { .. } => {
            let kind = std::mem::discriminant(step);
            let once = !moved.contains(&kind);
            moved.push(kind);
            once
        }
        Effect::Choose { .. }
        | Effect::ChooseValue { .. }
        | Effect::Bind { .. }
        | Effect::Let { .. }
        | Effect::Reveal { .. }
        | Effect::LookAtTop { .. }
        | Effect::Search { .. }
        | Effect::Shuffle { .. }
        | Effect::Remember { .. }
        | Effect::PutCounters { .. }
        | Effect::Tap { .. }
        | Effect::Untap { .. } => true,
        Effect::If { .. } | Effect::May { .. } | Effect::OneOf { .. } => {
            branches(step).into_iter().all(|list| {
                let mut inner = moved.clone();
                list.iter().all(|step| at_once(step, &mut inner))
            })
        }
        _ => false,
    }
}

#[cfg(test)]
mod tests {
    //! Goal: the passes of a repeat are one batch when it runs over a group of players and its body moves cards by one step of each kind; a repeat over objects or one player, a body that casts, pays, flips or rolls and a second step of a kind stay in sequence.
    use rstest::rstest;

    use super::*;

    #[rstest]
    #[case::all_creatures(
        "\"EachPlayer\"",
        r#"{"Sacrifice":{"who":{"Bound":"p"},"filter":[]}}"#,
        true
    )]
    #[case::opponents(
        "\"Opponents\"",
        r#"{"LoseLife":{"who":{"Bound":"p"},"amount":1}}"#,
        true
    )]
    #[case::a_choice_and_a_move(
        "\"EachPlayer\"",
        r#"{"Choose":{"who":{"Bound":"p"},"from":{"Each":[]},"as":"c"}},{"Move":{"what":{"Bound":"c"},"to":"Hand"}}"#,
        true
    )]
    #[case::either_of_two(
        "\"EachPlayer\"",
        r#"{"If":{"condition":"Performed","then":[{"Sacrifice":{"filter":[]}}],"otherwise":[{"Sacrifice":{"filter":[]}}]}}"#,
        true
    )]
    #[case::two_sacrifices(
        "\"EachPlayer\"",
        r#"{"Sacrifice":{"filter":[]}},{"Sacrifice":{"filter":[]}}"#,
        false
    )]
    #[case::one_player("\"You\"", r#"{"Sacrifice":{"filter":[]}}"#, false)]
    #[case::objects("{\"Each\":[]}", r#"{"Destroy":{"what":{"Bound":"p"}}}"#, false)]
    #[case::a_payment(
        "\"EachPlayer\"",
        r#"{"Pay":{"who":{"Bound":"p"},"cost":[{"PayLife":1}],"unpaid":[{"Sacrifice":{"filter":[]}}]}}"#,
        false
    )]
    #[case::a_roll("\"EachPlayer\"", r#"{"RollDice":{"sides":6,"results":[]}}"#, false)]
    fn a_repeat_over_players_that_act_at_once_is_a_batch(
        #[case] over: &str,
        #[case] body: &str,
        #[case] together: bool,
    ) {
        let effect: Effect = serde_json::from_str(&format!(
            r#"{{"RepeatEach":{{"over":{over},"as":"p","effects":[{body}]}}}}"#
        ))
        .unwrap();
        assert_eq!(passes_together(&effect), together);
    }
}
