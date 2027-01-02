//! An exile whose card comes back at a later step: "Exile another target creature. Return that card to the battlefield
//! under its owner's control at the beginning of the next end step."

use super::{Destination, Effect, Ref, Writer};
use crate::compile::read::effects::{LATER, dead_card, other_dead_card};
use crate::refs::Bounds;
use crate::seek::Seek as _;
use crate::trigger::{Step, TriggerPattern};

impl Writer<'_> {
    /// The exile of a target, bound as `exiled`, and the delayed trigger that returns it at the next end step, as two
    /// sentences, and the number of effects they cover.
    pub(super) fn exile_and_return_later(
        &mut self,
        effects: &[Effect],
    ) -> Option<(Vec<String>, usize)> {
        let [
            Effect::Exile {
                what: what @ Ref::Target(_),
                bind: Some(exiled),
                duration: None,
            },
            Effect::DelayedTrigger {
                intervening_if: None,
                until: None,
                when:
                    TriggerPattern::StepBegins {
                        step: Step::End,
                        whose,
                    },
                once: true,
                this_turn: false,
                later_turn: false,
                targets: delayed_targets,
                effects: later,
                unless_paid: None,
            },
            ..,
        ] = effects
        else {
            return None;
        };
        if !delayed_targets.is_empty() {
            return None;
        }
        let step = super::super::w14a_wanderer::w14a_end_step(whose, exiled)?;
        let [
            Effect::Move {
                what: Ref::Bound(moved),
                to:
                    Destination::Battlefield {
                        tapped,
                        under,
                        transformed: false,
                        counters,
                    },
                ..
            },
        ] = later.as_slice()
        else {
            return None;
        };
        if moved != exiled || !counters.is_empty() {
            return None;
        }
        let control = match under {
            None => "its owner's",
            Some(Ref::You) => "your",
            Some(_) => return None,
        };
        let tapped = if *tapped { " tapped" } else { "" };
        // Any number of targets come back as "those cards" under "their owner's" control.
        let (cards, control) = if self.single(what) || self.at_most_one(what) {
            ("that card", control.to_owned())
        } else {
            ("those cards", control.swap_all("its", "their"))
        };
        Some((
            vec![
                format!("exile {}", self.object(what)?),
                format!(
                    "return {cards} to the battlefield{tapped} under {control} control at the beginning of {step}"
                ),
            ],
            2,
        ))
    }

    /// The card of the ability chosen and the delayed trigger that returns it to its owner's hand, as one sentence, and
    /// the number of effects it covers: "return ~ to its owner's hand at the beginning of the next end step".
    pub(super) fn return_itself_later(effects: &[Effect]) -> Option<(Vec<String>, usize)> {
        let [
            Effect::Choose {
                who: Ref::You,
                from,
                count,
                bind,
                rest_as: None,
                differ: None,
            },
            Effect::DelayedTrigger {
                intervening_if: None,
                until: None,
                when:
                    TriggerPattern::StepBegins {
                        step: Step::End,
                        whose: Ref::EachPlayer,
                    },
                once: true,
                this_turn: false,
                later_turn: false,
                targets: delayed_targets,
                effects: later,
                unless_paid: None,
            },
            ..,
        ] = effects
        else {
            return None;
        };
        if !delayed_targets.is_empty() {
            return None;
        }
        let [
            Effect::Move {
                what: Ref::Bound(moved),
                to: Destination::Hand,
                ..
            },
        ] = later.as_slice()
        else {
            return None;
        };
        let itself = *from == Ref::This || *from == dead_card();
        let other = *from == other_dead_card();
        ((itself || other) && bind == LATER && moved == bind && *count == Bounds::default())
            .then_some(())?;
        let card = if other { "it" } else { "~" };
        Some((
            vec![format!(
                "return {card} to its owner's hand at the beginning of the next end step"
            )],
            2,
        ))
    }
}
