//! `ChooseCosts`: which optional costs to pay as a spell is announced (kicker, buyback, "you may pay"; CR 601.2b).
//!
//! The costs chosen are kept in `Choices.optional_costs` and added to the total cost (CR 601.2f). Alternative costs
//! are not chosen here: each is a way of casting the spell of its own.

use mtg_core::ids::{ObjectId, PlayerId};
use mtg_core::mana::ManaCost;
use serde::{Deserialize, Serialize};

use crate::answers::Outcome;
use crate::decision::Why;
use crate::error::{EngineError, IllegalAnswer};
use crate::keywords::gift;

/// One optional cost.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
pub struct OptionalCost {
    /// Its index among the ability's optional costs.
    pub index: usize,
    /// The cost as the card prints it.
    pub label: String,
}

/// An optional cost the spell has that cannot be paid now, shown to the player with why.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
pub struct BarredCost {
    /// Its index among the ability's optional costs.
    pub index: usize,
    /// The cost as the card prints it.
    pub label: String,
    /// Why it cannot be paid.
    pub why: Why,
    /// The least mana that would pay for it on top of what the player has, when mana is what it lacks.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub short: Option<ManaCost>,
}

/// The optional costs a player may add.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
pub struct CostsOptions {
    /// The spell or ability being announced.
    pub source: ObjectId,
    /// The costs that may be paid.
    pub optional: Vec<OptionalCost>,
    /// The costs the spell has that cannot be paid now: an answer never names one.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    #[cfg_attr(feature = "ts", ts(as = "Option<Vec<BarredCost>>", optional))]
    pub barred: Vec<BarredCost>,
    /// Why the spell cannot be cast without one of these costs, when it cannot ("This spell costs {2} less if it's
    /// bargained"): the answer then names at least one.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub without: Option<Why>,
    /// Whether the cast or activation may still be backed out of: nothing is logged until it is paid for.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    #[cfg_attr(feature = "ts", ts(as = "Option<bool>", optional))]
    pub can_cancel: bool,
    /// The whole mana cost of the spell with each set of these costs, none first; the sets of one and of two alone when
    /// there are more than [`CostsOptions::SETS`] costs, then with each barred cost alone. While an X is open only the
    /// sets that cannot be paid with an X of 0, with the mana that takes.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    #[cfg_attr(feature = "ts", ts(as = "Option<Vec<CostsTotal>>", optional))]
    pub totals: Vec<CostsTotal>,
    /// The most X can still be with each set of these costs that can be paid, while an X of the mana cost follows.
    #[serde(default, skip_serializing_if = "<[CostsX]>::is_empty")]
    #[cfg_attr(feature = "ts", ts(as = "Option<Vec<CostsX>>", optional))]
    pub x_left: Box<[CostsX]>,
}

impl CostsOptions {
    /// The most costs of which every set has its total.
    pub const SETS: usize = 4;

    /// Among more costs than that, the most of which every two have their total.
    pub const PAIRED: usize = 10;

    /// The answer that pays the least: no cost, or the first alone when the spell cannot be cast without one.
    pub fn least(&self) -> CostsChoice {
        let first = self.optional.first().filter(|_| self.without.is_some());
        CostsChoice::Costs(first.map(|cost| cost.index).into_iter().collect())
    }
}

/// The whole mana cost of a spell with a set of its optional costs.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
pub struct CostsTotal {
    /// The costs of the set, by index, in ascending order.
    pub costs: Vec<usize>,
    /// The mana to pay with them.
    pub mana: ManaCost,
    /// Whether the costs of the set cannot all be paid now, though each alone can.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    #[cfg_attr(feature = "ts", ts(as = "Option<bool>", optional))]
    pub unpaid: bool,
}

/// The X a set of optional costs leaves mana for.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
pub struct CostsX {
    /// The costs of the set, by index, in ascending order.
    pub costs: Vec<usize>,
    /// The most X can be with them.
    pub x: u32,
}

/// The answer to a costs decision.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
pub enum CostsChoice {
    /// These optional costs, by index, each once; none pays no optional cost.
    Costs(Vec<usize>),
    /// Back out of the cast or activation (when `can_cancel`).
    Cancel,
}

/// Checks the answer against the options it answers; the costs it names come back in ascending order.
pub(crate) fn answer(
    _player: PlayerId,
    options: &CostsOptions,
    choice: CostsChoice,
) -> Result<Outcome, EngineError> {
    let mut costs = match choice {
        CostsChoice::Cancel if options.can_cancel => return Ok(Outcome::CancelCast),
        CostsChoice::Cancel => return Err(IllegalAnswer::NotOffered("cancel").into()),
        CostsChoice::Costs(costs) => costs,
    };
    if costs.is_empty() && options.without.is_some() {
        return Err(IllegalAnswer::NotOffered("no cost").into());
    }
    for (at, cost) in costs.iter().enumerate() {
        if costs[..at].contains(cost) {
            return Err(IllegalAnswer::Duplicate("cost").into());
        }
        if !options
            .optional
            .iter()
            .any(|offered| offered.index == *cost)
        {
            return Err(IllegalAnswer::NotOffered("cost").into());
        }
    }
    // A gift is promised to one opponent at most.
    if costs
        .iter()
        .filter(|cost| **cost >= gift::SEAT_BASE)
        .count()
        > 1
    {
        return Err(IllegalAnswer::Duplicate("gift").into());
    }
    costs.sort_unstable();
    Ok(Outcome::Costs(costs))
}

#[cfg(test)]
mod tests {
    //! Goal: an answer to a costs decision is accepted exactly when it names offered costs, each once (none is allowed), or backs out of a cast that can be backed out of, and the costs come back in ascending order.
    use rstest::rstest;

    use super::*;

    fn options(indices: &[usize], can_cancel: bool) -> CostsOptions {
        CostsOptions {
            source: ObjectId(5),
            optional: indices
                .iter()
                .map(|index| OptionalCost {
                    index: *index,
                    label: format!("Kicker {index}"),
                })
                .collect(),
            barred: Vec::new(),
            without: None,
            can_cancel,
            totals: Vec::new(),
            x_left: Box::default(),
        }
    }

    #[rstest]
    #[case::none(&[], Some(vec![]))]
    #[case::one(&[1], Some(vec![1]))]
    #[case::both_in_any_order(&[2, 0], Some(vec![0, 2]))]
    #[case::one_not_offered(&[1, 5], None)]
    #[case::one_twice(&[0, 0], None)]
    fn costs_are_accepted_when_offered_and_not_repeated(
        #[case] picked: &[usize],
        #[case] expected: Option<Vec<usize>>,
    ) {
        let result = answer(
            PlayerId(0),
            &options(&[0, 1, 2], true),
            CostsChoice::Costs(picked.to_vec()),
        );
        match (expected, result) {
            (Some(costs), Ok(Outcome::Costs(taken))) => assert_eq!(taken, costs),
            (None, Err(EngineError::Illegal(_))) => {}
            (expected, other) => panic!("{picked:?}: expected {expected:?}, got {other:?}"),
        }
    }

    #[rstest]
    #[case::before_the_payment(true)]
    #[case::for_a_trigger(false)]
    fn backing_out_follows_the_flag(#[case] can_cancel: bool) {
        let result = answer(PlayerId(0), &options(&[0], can_cancel), CostsChoice::Cancel);
        assert_eq!(can_cancel, matches!(result, Ok(Outcome::CancelCast)));
    }
}
