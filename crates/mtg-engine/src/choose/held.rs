//! `RemoveCounters`: which counters go when a cost removes several from among the permanents its payer controls
//! ("Remove three counters from among creatures you control", CR 601.2b, 118.3).
//!
//! One question lists every kind of counter on every permanent the cost may take from, each with how many are there, and
//! the answer gives one number for each line. A line is a permanent and a kind, so one permanent with two kinds and ten
//! permanents with one are asked alike. A payment with no other way to be made is not asked ([`CountersOptions::only`]).

use mtg_cards::value::CounterKind;
use mtg_core::ids::{ObjectId, PlayerId};
use serde::{Deserialize, Serialize};

use super::Choice;
use crate::answers::Outcome;
use crate::error::{EngineError, IllegalAnswer};
use crate::events::Event;

/// Counters of one kind on one permanent.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
pub struct CountersOn {
    /// The permanent.
    pub on: ObjectId,
    /// The kind of counter.
    pub counter: CounterKind,
    /// How many.
    pub count: u32,
}

/// The counters a cost may remove and how many of them go.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
pub struct CountersOptions {
    /// The spell or ability whose cost asks.
    pub source: ObjectId,
    /// How many counters go in all.
    pub total: u32,
    /// The counters there are, one line for each kind on each permanent.
    pub from: Vec<CountersOn>,
    /// What the cost asks in the words of a card ("Remove 3 counters from among creatures you control.").
    pub text: String,
    /// Whether the cast or activation may still be backed out of: nothing is logged until it is paid for.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    #[cfg_attr(feature = "ts", ts(as = "Option<bool>", optional))]
    pub can_cancel: bool,
}

/// The answer to a decision over which counters go.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
pub enum CountersChoice {
    /// How many counters go from each line of `from`, in its order: none to all of them, `total` in sum.
    Removed(Vec<u32>),
    /// Back out of the cast or activation (when `can_cancel`).
    Cancel,
}

/// How many of each of the counters `from` go when they are taken in order until `total` are gone.
pub(crate) fn in_order(from: &[CountersOn], total: u32) -> Vec<u32> {
    let mut left = total;
    from.iter()
        .map(|line| {
            let taken = line.count.min(left);
            left -= taken;
            taken
        })
        .collect()
}

/// The lines of `from` with the numbers of `removed`, those of none left out.
pub(crate) fn taken(from: &[CountersOn], removed: &[u32]) -> Vec<CountersOn> {
    from.iter()
        .zip(removed)
        .filter(|(_, count)| **count > 0)
        .map(|(line, count)| CountersOn {
            count: *count,
            ..line.clone()
        })
        .collect()
}

impl CountersOptions {
    /// A legal answer that needs no thought: the counters taken in the order of the lines.
    pub fn in_order(&self) -> CountersChoice {
        CountersChoice::Removed(in_order(&self.from, self.total))
    }

    /// The counters that go when the player has no choice: none, those of a lone line, or all there are.
    pub(crate) fn only(&self) -> Option<Vec<CountersOn>> {
        let held = self
            .from
            .iter()
            .fold(0u32, |sum, line| sum.saturating_add(line.count));
        (self.total == 0 || self.from.len() == 1 || held == self.total)
            .then(|| taken(&self.from, &in_order(&self.from, self.total)))
    }
}

/// Checks the answer against the options it answers. One given while a spell or ability is announced is kept in its
/// choices; one asked by an effect is logged for the step that asked.
pub(crate) fn answer(
    player: PlayerId,
    options: &CountersOptions,
    choice: CountersChoice,
    announcing: bool,
) -> Result<Outcome, EngineError> {
    let removed = match choice {
        CountersChoice::Cancel if options.can_cancel => return Ok(Outcome::CancelCast),
        CountersChoice::Cancel => return Err(IllegalAnswer::NotOffered("cancel").into()),
        CountersChoice::Removed(removed) => removed,
    };
    if removed.len() != options.from.len() {
        return Err(IllegalAnswer::WrongCount {
            expected: options.from.len(),
            got: removed.len(),
        }
        .into());
    }
    if (removed.iter().zip(&options.from)).any(|(count, line)| *count > line.count) {
        return Err(IllegalAnswer::NotOffered("more counters than there are").into());
    }
    let got = removed
        .iter()
        .fold(0u32, |sum, count| sum.saturating_add(*count));
    if got != options.total {
        return Err(IllegalAnswer::WrongTotal {
            expected: options.total,
            got,
        }
        .into());
    }
    let taken = taken(&options.from, &removed);
    Ok(if announcing {
        Outcome::Counters(taken)
    } else {
        Outcome::Events(vec![Event::ChoiceMade {
            player,
            choice: Choice::Counters(taken),
        }])
    })
}

#[cfg(test)]
mod tests {
    //! Goal: an answer to a removal of counters is accepted exactly when it gives every line a number it can bear and the numbers add up to what goes, or backs out of what can be backed out of; what an effect asks is logged for it; a payment that can be made in one way alone is known without a question, any other is not, and the counters taken in order are a legal answer.
    use rstest::rstest;

    use super::*;

    const ME: PlayerId = PlayerId(0);

    fn options(held: &[u32], total: u32, can_cancel: bool) -> CountersOptions {
        CountersOptions {
            source: ObjectId(5),
            total,
            from: held
                .iter()
                .zip(10..)
                .map(|(count, id)| CountersOn {
                    on: ObjectId(id),
                    counter: CounterKind::Charge,
                    count: *count,
                })
                .collect(),
            text: String::new(),
            can_cancel,
        }
    }

    #[rstest]
    #[case::from_one_of_two(&[2, 2], 2, &[2, 0], None)]
    #[case::from_both(&[2, 2], 2, &[1, 1], None)]
    #[case::too_few(&[2, 2], 2, &[1, 0], Some(IllegalAnswer::WrongTotal { expected: 2, got: 1 }))]
    #[case::too_many(&[2, 2], 2, &[2, 1], Some(IllegalAnswer::WrongTotal { expected: 2, got: 3 }))]
    #[case::more_than_a_line_holds(&[1, 2], 2, &[2, 0], Some(IllegalAnswer::NotOffered("more counters than there are")))]
    #[case::a_line_left_out(&[2, 2], 2, &[2], Some(IllegalAnswer::WrongCount { expected: 2, got: 1 }))]
    #[case::a_line_too_many(&[2, 2], 2, &[2, 0, 0], Some(IllegalAnswer::WrongCount { expected: 2, got: 3 }))]
    #[case::numbers_past_all_bounds(&[u32::MAX, u32::MAX], 2, &[u32::MAX, u32::MAX], Some(IllegalAnswer::WrongTotal { expected: 2, got: u32::MAX }))]
    fn the_numbers_must_fit_the_lines_and_the_total(
        #[case] held: &[u32],
        #[case] total: u32,
        #[case] removed: &[u32],
        #[case] refusal: Option<IllegalAnswer>,
    ) {
        let options = options(held, total, true);
        for announcing in [true, false] {
            let result = answer(
                ME,
                &options,
                CountersChoice::Removed(removed.to_vec()),
                announcing,
            );
            match (&refusal, result) {
                (Some(refusal), Err(EngineError::Illegal(got))) => assert_eq!(&got, refusal),
                (None, Ok(Outcome::Counters(taken))) if announcing => {
                    assert_eq!(taken, super::taken(&options.from, removed));
                }
                (None, Ok(Outcome::Events(events))) if !announcing => assert_eq!(
                    events,
                    [Event::ChoiceMade {
                        player: ME,
                        choice: Choice::Counters(taken(&options.from, removed)),
                    }]
                ),
                (_, other) => panic!("{removed:?}: {other:?}"),
            }
        }
    }

    #[rstest]
    #[case(true)]
    #[case(false)]
    fn only_what_can_be_backed_out_of_is(#[case] can_cancel: bool) {
        let result = answer(
            ME,
            &options(&[1, 1], 1, can_cancel),
            CountersChoice::Cancel,
            true,
        );
        assert_eq!(matches!(result, Ok(Outcome::CancelCast)), can_cancel);
        assert_eq!(result.is_err(), !can_cancel);
    }

    #[rstest]
    #[case::nothing_goes(&[3, 3], 0, true)]
    #[case::a_lone_line(&[3], 2, true)]
    #[case::all_there_are(&[1, 2], 3, true)]
    #[case::one_of_two(&[1, 1], 1, false)]
    #[case::one_spare(&[2, 2], 3, false)]
    fn a_payment_with_one_way_is_known(
        #[case] held: &[u32],
        #[case] total: u32,
        #[case] known: bool,
    ) {
        let options = options(held, total, false);
        assert_eq!(options.only().is_some(), known);
        assert!(answer(ME, &options, options.in_order(), true).is_ok());
    }
}
