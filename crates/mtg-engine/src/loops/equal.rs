//! Choices of a loop that pick between equals: the order of triggers that run the same rules, and which of several
//! permanents of one name the legend rule leaves. A loop with no other choice is offered to nobody once every way of
//! making them brings it back (`engine/equal_run.rs`, CR 104.4b).

use crate::choose::{CardsChoice, TriggersChoice};
use crate::decision::{Answer, Decision, DecisionKind};
use crate::state::GameState;

/// How a choice between equals is made each time it comes up, in one walk of the loop.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Policy {
    /// The permanent the legend rule leaves, by its place among those offered.
    pub(crate) keep: Keep,
    /// The triggers go on the stack in the order opposite to the one they are offered in.
    pub(crate) reversed: bool,
}

/// Which of the permanents offered the legend rule leaves.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Keep {
    /// The one that has been there longest.
    First,
    /// The one after it.
    Second,
    /// The newest.
    Last,
    /// The oldest and the newest by turns.
    ByTurns,
}

/// Every way of choosing a loop is walked with.
pub(crate) const POLICIES: [Policy; 8] = {
    const fn with(keep: Keep, reversed: bool) -> Policy {
        Policy { keep, reversed }
    }
    [
        with(Keep::First, false),
        with(Keep::First, true),
        with(Keep::Second, false),
        with(Keep::Second, true),
        with(Keep::Last, false),
        with(Keep::Last, true),
        with(Keep::ByTurns, false),
        with(Keep::ByTurns, true),
    ]
};

/// Whether `decision` asks its player to pick between equals.
pub(crate) fn between_equals(state: &GameState, decision: &Decision) -> bool {
    match &decision.kind {
        DecisionKind::OrderTriggers(options) => {
            crate::triggers::same_rules(state, decision.player, &options.triggers)
        }
        DecisionKind::ChooseCards(options) if options.min == 1 && options.max == 1 => {
            crate::legend::decision(state).is_some_and(|legend| legend == *decision)
        }
        _ => false,
    }
}

/// The answer `policy` gives to `decision`, a choice between equals, the `nth` of its walk.
pub(crate) fn answer(decision: &Decision, policy: Policy, nth: usize) -> Option<Answer> {
    match &decision.kind {
        DecisionKind::OrderTriggers(options) => {
            let places = 0..options.triggers.len();
            let order = if policy.reversed {
                places.rev().collect()
            } else {
                places.collect()
            };
            Some(Answer::OrderTriggers(TriggersChoice(order)))
        }
        DecisionKind::ChooseCards(options) => {
            let newest = options.from.len().checked_sub(1)?;
            let at = match policy.keep {
                Keep::First => 0,
                Keep::Second => newest.min(1),
                Keep::Last => newest,
                Keep::ByTurns => newest * (nth % 2),
            };
            Some(Answer::ChooseCards(CardsChoice(vec![
                *options.from.get(at)?,
            ])))
        }
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    //! Goal: every policy answers a choice between equals with a legal answer (one of the permanents offered, an order of all the triggers), the ways to keep a permanent reach the first, the second and the last of them, and any other question gets no answer.
    use mtg_core::ids::ObjectId;
    use rstest::rstest;
    use serde_json::json;

    use super::*;

    fn asked(kind: serde_json::Value) -> Decision {
        let kind = serde_json::from_value(kind).unwrap();
        let player = mtg_core::ids::PlayerId(0);
        Decision { player, kind }
    }

    #[rstest]
    #[case::the_oldest(Keep::First, 3, [0, 0, 0])]
    #[case::the_second(Keep::Second, 3, [1, 1, 1])]
    #[case::the_newest(Keep::Last, 3, [2, 2, 2])]
    #[case::by_turns(Keep::ByTurns, 3, [0, 2, 0])]
    #[case::second_of_two(Keep::Second, 2, [1, 1, 1])]
    #[case::second_of_one(Keep::Second, 1, [0, 0, 0])]
    fn a_way_to_keep_names_a_permanent_offered(
        #[case] keep: Keep,
        #[case] offered: u64,
        #[case] places: [u64; 3],
    ) {
        let from: Vec<u64> = (10..10 + offered).collect();
        let decision =
            asked(json!({"ChooseCards": {"source": 1, "from": from, "min": 1, "max": 1}}));
        for reversed in [false, true] {
            for (nth, place) in places.into_iter().enumerate() {
                let kept = answer(&decision, Policy { keep, reversed }, nth);
                let expected = Answer::ChooseCards(CardsChoice(vec![ObjectId(10 + place)]));
                assert_eq!(kept, Some(expected), "{keep:?} {nth}");
            }
        }
    }

    #[rstest]
    #[case(2)]
    #[case(3)]
    #[case(5)]
    fn the_triggers_are_put_in_both_orders(#[case] many: usize) {
        let entry = json!({"source": {"id": 1, "counter": 0}, "ability": 0});
        let decision = asked(json!({"OrderTriggers": {"triggers": vec![entry; many]}}));
        let mut orders: Vec<Vec<usize>> = POLICIES
            .iter()
            .filter_map(|policy| match answer(&decision, *policy, 0) {
                Some(Answer::OrderTriggers(TriggersChoice(order))) => Some(order),
                _ => None,
            })
            .collect();
        assert_eq!(orders.len(), POLICIES.len());
        orders.sort();
        orders.dedup();
        let up: Vec<usize> = (0..many).collect();
        let down: Vec<usize> = (0..many).rev().collect();
        assert_eq!(orders, [up, down]);
    }
}
