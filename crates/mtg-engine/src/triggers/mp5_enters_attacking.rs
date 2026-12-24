//! "When this creature enters, if it's attacking" of a creature put onto the battlefield by ninjutsu: it enters attacking
//! (CR 702.49c), though the ability has it join the attack in the step after the move.

use std::borrow::Cow;

use mtg_cards::refs::{Pred, Ref};
use mtg_cards::value::Condition;

use super::detect::Happened;
use crate::choose::Target;
use crate::object::ObjectRef;
use crate::state::GameState;
use crate::zones::Zone;

/// The state the "if" of a trigger of `source` is judged in: with the creature in the attack when a resolving ninjutsu has
/// just put it onto the battlefield and the "if" asks whether it attacks; else `state` itself.
pub(super) fn judged<'s>(
    state: &'s GameState,
    happened: &Happened,
    source: ObjectRef,
    condition: &Condition,
) -> Cow<'s, GameState> {
    let arrives = matches!(happened, Happened::Moved { object, to: Zone::Battlefield, .. } if *object == source.id);
    if !arrives || !asks_whether_it_attacks(condition) || !put_in_by_ninjutsu(state, source) {
        return Cow::Borrowed(state);
    }
    let combat = state.combat();
    let Some(target) = combat
        .attackers()
        .first()
        .map(crate::combat::Attacker::target)
        .or_else(|| {
            crate::combat::defenders_for(state, state.active_player()?)
                .first()
                .copied()
        })
    else {
        return Cow::Borrowed(state);
    };
    let mut joined = state.clone();
    match crate::fold::combat::join_attack(&mut joined, source.id, target) {
        Ok(()) => Cow::Owned(joined),
        Err(_) => Cow::Borrowed(state),
    }
}

/// Whether the ability resolving now is a ninjutsu that puts in this creature.
fn put_in_by_ninjutsu(state: &GameState, source: ObjectRef) -> bool {
    state
        .resolving()
        .and_then(|resolving| resolving.bindings.get(crate::keywords::ninjutsu::NINJA))
        .is_some_and(|named| {
            named
                .iter()
                .any(|named| matches!(named, Target::Object(object) if object.id == source.id))
        })
}

/// Whether the condition asks for the source itself to be attacking.
fn asks_whether_it_attacks(condition: &Condition) -> bool {
    match condition {
        Condition::All(all) => all.iter().any(asks_whether_it_attacks),
        Condition::Matches {
            subject: Ref::This,
            selector,
        } => selector.0.contains(&Pred::Attacking),
        _ => false,
    }
}

#[cfg(test)]
mod tests {
    //! Goal: only an "if" about the source's own attack is judged with the creature in the attack.
    use rstest::rstest;

    use super::*;

    #[rstest]
    #[case::it_attacks(r#"{"Matches":{"subject":"This","selector":["Attacking"]}}"#, true)]
    #[case::and_more(
        r#"{"All":["YourTurn",{"Matches":{"subject":"This","selector":["Attacking"]}}]}"#,
        true
    )]
    #[case::it_is_tapped(r#"{"Matches":{"subject":"This","selector":["Tapped"]}}"#, false)]
    #[case::your_turn(r#""YourTurn""#, false)]
    fn the_condition_asks_for_the_attack(#[case] condition: &str, #[case] asks: bool) {
        let condition: Condition = serde_json::from_str(condition).unwrap();
        assert_eq!(asks_whether_it_attacks(&condition), asks);
    }
}
