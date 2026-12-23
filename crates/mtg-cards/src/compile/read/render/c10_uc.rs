//! Taps that hold permanents down, as one pair of sentences that no joint splits: while you control the source, and a
//! target player's creatures through that player's next untap step.

use super::Writer;
use crate::compile::read::c10_uc::{C10_UC_CONTROL_TAILS, C10_UC_SLEEP, c10_uc_sleep_steps};
use crate::effect::Effect;
use crate::modify::{Duration, Modification};
use crate::refs::Ref;

impl Writer<'_> {
    /// The tap and the rule that holds the same permanents down, and the number of effects it covers.
    pub(super) fn c10_uc_held(&mut self, effects: &[Effect]) -> Option<(String, usize)> {
        let sleep = c10_uc_sleep_steps();
        if effects.starts_with(&sleep) {
            // The group names the target player.
            self.named = true;
            return Some((C10_UC_SLEEP.to_owned(), sleep.len()));
        }
        let [
            tap @ Effect::Tap { what, bind: None },
            Effect::Continuous {
                affected,
                mods,
                duration,
            },
            ..,
        ] = effects
        else {
            return None;
        };
        if affected != what || mods.as_slice() != [Modification::DoesntUntap] {
            return None;
        }
        match duration {
            Duration::WhileYouControlSource if *what == Ref::Target(0) => {
                let tail = C10_UC_CONTROL_TAILS[usize::from(!self.at_most_one(what))];
                let tapped = self.effect(tap)?;
                Some((format!("{tapped}. {tail}"), 2))
            }
            _ => None,
        }
    }
}
