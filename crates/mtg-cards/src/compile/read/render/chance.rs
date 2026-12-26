//! The sentences of a coin flip with its branches and of a die roll (the rows of its table are lines of their own).

use super::super::ce6_being_attacked::ce6_being_attacked;
use super::super::repeat::bound_name;
use super::super::vote::{VOTER, more_votes};
use super::{Effect, Writer};
use crate::effect::{DieRow, VoteFor};
use crate::refs::Ref;
use crate::value::{Amount, Condition, DieResult};

/// The sentences of the whole texts (secret numbers, bids and the texts of card pack r37-6) at the head of `effects`,
/// and how many effects they cover.
fn r376_whole_text(effects: &[Effect]) -> Option<(Vec<String>, usize)> {
    super::super::dk27_numbers::dk27_numbers_text(effects)
        .or_else(|| super::super::r376_secret::r376_secret_text(effects))
        .or_else(|| super::super::r376_seats::r376_roll_treasures_text(effects))
        .or_else(|| super::super::dk27_bid::dk27_bid_text(effects))
}

impl Writer<'_> {
    /// "roll three six-sided dice" and, after it, "for each different result, S" when the next step counts the different
    /// results; the sentences and the number of effects they take.
    fn r4703_several_dice(
        &mut self,
        sides: u32,
        dice: u32,
        after: &[Effect],
    ) -> Option<(Vec<String>, usize)> {
        let (words, _) = super::super::chance::R4703_SIDES
            .iter()
            .find(|(_, faces)| *faces == sides)?;
        let head = format!(
            "roll {} {words} dice",
            super::super::amounts::count_word(dice)?
        );
        let Some(
            next @ Effect::CreateToken {
                count: Amount::DieResult(DieResult::Distinct),
                ..
            },
        ) = after.first()
        else {
            return Some((vec![head], 1));
        };
        let mut once = next.clone();
        if let Effect::CreateToken { count, .. } = &mut once {
            *count = Amount::one();
        }
        let steps = self.effect(&once)?;
        Some((vec![head, format!("for each different result, {steps}")], 2))
    }

    /// "flip five coins. Take an extra turn after this one for each coin that comes up heads": two or more flips of yours
    /// in a row, each with the same `win` list and nothing on a loss, and the number of effects they cover.
    fn ep22_flips(&mut self, effects: &[Effect]) -> Option<(Vec<String>, usize)> {
        let first @ Effect::FlipCoin {
            who: Ref::You,
            win,
            lose,
            until: false,
            count: None,
            ..
        } = effects.first()?
        else {
            return None;
        };
        if win.is_empty() || !lose.is_empty() {
            return None;
        }
        let times = effects.iter().take_while(|effect| *effect == first).count();
        if times < 2 {
            return None;
        }
        let count = super::super::amounts::count_word(u32::try_from(times).ok()?)?;
        let steps = self.consequence(&Condition::All(Vec::new()), win)?;
        Some((
            vec![
                format!("flip {count} coins"),
                format!("{steps} for each coin that comes up heads"),
            ],
            times,
        ))
    }

    /// "flip a coin", "if you win the flip, S" and "if you lose the flip, S" as sentences, or "roll a d20", and the number
    /// of effects they cover.
    #[allow(clippy::too_many_lines)]
    pub(super) fn chance(&mut self, effects: &[Effect]) -> Option<(Vec<String>, usize)> {
        let whole = (self.ep22_flips(effects)).or_else(|| r376_whole_text(effects));
        if whole.is_some() {
            return whole;
        }
        match effects.first()? {
            Effect::FlipCoin {
                who,
                win,
                lose,
                lose_first,
                until,
                count: None,
                ..
            } => {
                let (opening, subject) = match (who, until) {
                    (Ref::You, false) => ("flip a coin", "you"),
                    (Ref::You, true) => ("flip a coin until you lose a flip", "you"),
                    (Ref::Triggering, false) => ("that player flips a coin", "they"),
                    _ => return None,
                };
                // A flip until a loss is read with no branch.
                if *until && !(win.is_empty() && lose.is_empty()) {
                    return None;
                }
                let mut sentences = vec![opening.to_owned()];
                let mut branches = [(win, "win"), (lose, "lose")];
                if *lose_first {
                    branches.reverse();
                }
                for (branch, result) in branches {
                    if !branch.is_empty() {
                        let steps = self.consequence(&Condition::All(Vec::new()), branch)?;
                        sentences.push(format!("if {subject} {result} the flip, {steps}"));
                    }
                }
                Some((sentences, 1))
            }
            // One row of the lowest results, printed inline after the roll.
            Effect::RollDice {
                who: Ref::You,
                sides,
                dice: 1,
                choose: false,
                plus,
                highest: None,
                results,
                count: None,
            } if plus.is_zero()
                && matches!(results.as_slice(), [DieRow { from: 1, to: Some(highest), .. }] if highest < sides) =>
            {
                let [row] = results.as_slice() else {
                    return None;
                };
                let steps = self.consequence(&Condition::All(Vec::new()), &row.effects)?;
                let highest = row.to?;
                Some((
                    vec![
                        format!("roll a d{sides}"),
                        super::super::fix23_dice::fix23_low_row(highest, &steps),
                    ],
                    1,
                ))
            }
            Effect::RollDice {
                who: Ref::You,
                sides,
                dice: 1,
                choose: false,
                plus,
                highest: Some(highest),
                count: None,
                ..
            } if plus.is_zero() && **highest == Amount::Fixed(2) => Some((
                vec![format!("roll two d{sides} and ignore the lower roll")],
                1,
            )),
            Effect::RollDice {
                who: Ref::You,
                sides,
                dice: 1,
                choose: false,
                plus,
                highest: Some(highest),
                count: None,
                ..
            } if plus.is_zero() && **highest == ce6_being_attacked(Ref::EachPlayer) => Some((
                vec![format!(
                    "roll a d{sides} for each player being attacked and ignore all but the highest roll"
                )],
                1,
            )),
            Effect::RollDice {
                who: Ref::You,
                sides,
                dice: 1,
                choose: false,
                plus,
                highest: None,
                count: None,
                ..
            } if plus.is_zero() => Some((vec![format!("roll a d{sides}")], 1)),
            Effect::RollDice {
                who: Ref::You,
                sides,
                dice: 2,
                choose: true,
                count: None,
                ..
            } => Some((vec![format!("roll two d{sides} and choose one result")], 1)),
            Effect::RollDice {
                who: Ref::You,
                sides,
                dice,
                choose: false,
                plus,
                highest: None,
                results,
                count: None,
            } if *dice > 1 && plus.is_zero() && results.is_empty() => {
                self.r4703_several_dice(*sides, *dice, &effects[1..])
            }
            Effect::Vote {
                options: VoteFor::Named(names),
                secret,
                bind: None,
                tally: None,
                up_to: false,
            } => self.vote(names, *secret, &effects[1..]),
            Effect::RepeatEach {
                over,
                bind,
                effects: steps,
            } if bound_name(over) == Some(bind.as_str()) => {
                let each = if *over == Ref::Opponents {
                    "opponent"
                } else {
                    "player"
                };
                let steps = self.consequence(&Condition::All(Vec::new()), steps)?;
                // The subject is said where a bare verb would not say whose tokens they are.
                let you = if steps.starts_with("create ") {
                    "you "
                } else {
                    ""
                };
                Some((vec![format!("for each {each}, {you}{steps}")], 1))
            }
            _ => None,
        }
    }

    /// "starting with you, each player votes for A or B" and what the effects after it do with the votes: "if A gets more
    /// votes, S" and "if B gets more votes or the vote is tied, S", or "for each A vote, S" and "for each B vote, S".
    fn vote(
        &mut self,
        names: &[String],
        secret: bool,
        after: &[Effect],
    ) -> Option<(Vec<String>, usize)> {
        let [first, second] = names else {
            return None;
        };
        let mut sentences = vec![if secret {
            format!(
                "each player secretly votes for {first} or {second}, then those votes are revealed"
            )
        } else {
            format!("starting with you, each player votes for {first} or {second}")
        }];
        let neutral = Condition::All(Vec::new());
        match after {
            [
                Effect::If {
                    condition,
                    then,
                    otherwise,
                },
                ..,
            ] if *condition == more_votes(first, second) => {
                sentences.push(format!(
                    "if {first} gets more votes, {}",
                    self.consequence(&neutral, then)?
                ));
                sentences.push(format!(
                    "if {second} gets more votes or the vote is tied, {}",
                    self.consequence(&neutral, otherwise)?
                ));
                Some((sentences, 2))
            }
            [
                Effect::RepeatEach {
                    over: Ref::Bound(one),
                    bind: voter,
                    effects: of_one,
                },
                Effect::RepeatEach {
                    over: Ref::Bound(other),
                    bind: voter_too,
                    effects: of_other,
                },
                ..,
            ] if one == first && other == second && voter == VOTER && voter_too == VOTER => {
                for (name, steps) in [(first, of_one), (second, of_other)] {
                    sentences.push(format!(
                        "for each {name} vote, {}",
                        self.consequence(&neutral, steps)?
                    ));
                }
                Some((sentences, 3))
            }
            _ => Some((sentences, 1)),
        }
    }
}
