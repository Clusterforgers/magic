//! Consulting on a teammate's opening hand (CR 805.3a): under shared team turns a player may advise a teammate to keep
//! or take a mulligan, and on the cards to put on the bottom of their library. Advice is never an answer: the teammate
//! still decides, and may take a mulligan after advice to keep.

use mtg_core::ids::{ObjectId, PlayerId};
use serde::{Deserialize, Serialize};

use crate::decision::DecisionKind;
use crate::error::IllegalAnswer;
use crate::mulligan::{check_card_choice, seat_decision};
use crate::state::{GameState, Stage};

/// A teammate's advice on an opening decision.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
pub enum OpeningAdvice {
    /// Keep the hand.
    Keep,
    /// Take a mulligan.
    Mulligan,
    /// Put these cards on the bottom of the library.
    Bottom(Vec<ObjectId>),
}

impl GameState {
    /// The teammates whose opening decision `from` may consult on now: under shared team turns, during the
    /// opening, each other living teammate asked to keep or mulligan, or to choose the cards to bottom.
    pub fn tm1d_consulted(&self, from: PlayerId) -> Vec<PlayerId> {
        if self.stage() != Stage::Mulligan || !self.shares_turns() || !self.is_alive(from) {
            return Vec::new();
        }
        self.alive_players()
            .filter(|other| *other != from && self.are_teammates(from, *other))
            .filter(|other| {
                seat_decision(self, *other).is_some_and(|decision| {
                    matches!(
                        decision.kind,
                        DecisionKind::Mulligan(_) | DecisionKind::BottomCards(_)
                    )
                })
            })
            .collect()
    }

    /// Checks `advice` from `from` on the decision `to` faces: a teammate it may consult on, advice of the
    /// kind of that decision, a mulligan only where one may be taken and exactly the cards to bottom from their hand.
    pub fn tm1d_check_advice(
        &self,
        from: PlayerId,
        to: PlayerId,
        advice: &OpeningAdvice,
    ) -> Result<(), IllegalAnswer> {
        if !self.tm1d_consulted(from).contains(&to) {
            return Err(IllegalAnswer::NotOffered("advice to this player"));
        }
        let kind = seat_decision(self, to).map(|decision| decision.kind);
        match (advice, kind) {
            (OpeningAdvice::Keep, Some(DecisionKind::Mulligan(_))) => Ok(()),
            (OpeningAdvice::Mulligan, Some(DecisionKind::Mulligan(options))) => {
                if options.can_mulligan {
                    Ok(())
                } else {
                    Err(IllegalAnswer::NotOffered("mulligan"))
                }
            }
            (OpeningAdvice::Bottom(cards), Some(DecisionKind::BottomCards(options))) => {
                check_card_choice(&options.hand, options.count, cards)
            }
            _ => Err(IllegalAnswer::NotOffered("advice of this kind")),
        }
    }
}
