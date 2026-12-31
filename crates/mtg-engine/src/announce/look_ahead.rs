//! Whether the targets after one can still be chosen (CR 601.2c): the look ahead that bars a target which would end the
//! announcement (`choose/in_turn.rs` searches).

use mtg_cards::refs::Targetable;

use super::targets::{Asked, hangs_on_every_target, offered};
use super::{Ctx, Done, r5509_flagbearer};
use crate::choose::in_turn::{Chain, List, Read, Search, apart_from, reads_of};
use crate::choose::{Choices, Target, without_apart};

/// The most lists of targets worked out for one question while each hangs on what its specification reads alone.
const LISTS: usize = 1 << 13;
/// The most when the price of the spell or a rule of the table reads every target, so that each list is of its own.
const WHOLE_LISTS: usize = 1 << 10;
/// The most targets tried for one question.
const TRIES: usize = 1 << 22;

/// The specifications of an announcement, those before the question chosen in `choices`.
pub(super) struct Announced<'a> {
    ctx: &'a Ctx<'a>,
    choices: &'a Choices,
    done: &'a Done,
    asked: &'a Asked,
    /// The specifications without what makes a target "another" one, which is taken off their lists.
    apart: Asked,
    /// Each list is of its own ([`hangs_on_every_target`]).
    whole: bool,
}

/// The look ahead over the specifications `asked` up to `last`.
pub(super) fn look_ahead<'a>(
    ctx: &'a Ctx<'a>,
    choices: &'a Choices,
    done: &'a Done,
    asked: &'a Asked,
    last: usize,
) -> Search<Announced<'a>> {
    let whole = hangs_on_every_target(ctx, choices, asked);
    let chain = Announced {
        ctx,
        choices,
        done,
        asked,
        apart: asked.with_specs(asked.specs.iter().map(without_apart).collect()),
        whole,
    };
    Search::new(chain, last, if whole { WHOLE_LISTS } else { LISTS }, TRIES)
}

impl Chain for Announced<'_> {
    fn list(&self, earlier: &[Vec<Target>], index: usize) -> Option<List> {
        let choices = Choices {
            targets: earlier.to_vec(),
            ..self.choices.clone()
        };
        let mut done = self.done.clone();
        let asked = if self.whole { self.asked } else { &self.apart };
        let options = offered(self.ctx, &choices, &mut done, asked, index)?;
        let split = done.r5509_split != r5509_flagbearer::R5509Split::None;
        Some(List::of(options, split))
    }

    fn reads(&self, earlier: &[Vec<Target>], index: usize) -> Vec<Read> {
        if self.whole {
            return earlier.iter().cloned().map(Read::These).collect();
        }
        let spec = &self.asked.specs[index];
        reads_of(self.ctx.state, spec, self.asked.base(index), earlier)
    }

    fn taken(&self, earlier: &[Vec<Target>], index: usize) -> Vec<Target> {
        let spec = &self.asked.specs[index];
        apart_from(spec, self.asked.base(index), earlier)
    }

    fn is_read(&self, index: usize) -> bool {
        self.asked.is_read(self.ctx, index)
    }

    fn is_open(&self, index: usize) -> bool {
        matches!(
            self.asked.specs[index].what,
            Targetable::AtRandom(_)
                | Targetable::R112OpponentChooses(_)
                | Targetable::ChosenBy { .. }
        )
    }
}
