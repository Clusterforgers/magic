//! Whether the proposed spell or ability can be put on the stack (CR 601.2e).
//!
//! Everything announced so far is checked as a whole: each specification has its targets and each of them is still
//! legal for it, and every amount to divide is shared out. What fails rewinds the announcement.

use super::{Ctx, Next, Work, targets};
use crate::choose::{legal_for, without_earlier};

pub(super) fn run(ctx: &Ctx<'_>, work: &mut Work<'_>) -> Option<Next> {
    let specs = targets::specs(ctx, work.choices);
    let chosen = &work.choices.targets;
    let bases = targets::bases(ctx, work.choices, specs.len());
    let legal = chosen.len() == specs.len()
        && specs
            .iter()
            .zip(chosen)
            .enumerate()
            .all(|(at, (spec, picked))| {
                let earlier = &chosen[bases.get(at).copied().unwrap_or(0).min(at)..at];
                let mut legal = legal_for(
                    ctx.state,
                    spec,
                    ctx.source,
                    ctx.player,
                    ctx.cause(),
                    work.choices.x,
                    work.choices.modes_chooser(),
                    earlier,
                    ctx.r118_by(),
                );
                without_earlier(spec, earlier, &mut legal);
                picked.iter().all(|target| legal.contains(target))
            });
    let shared = specs
        .iter()
        .zip(chosen)
        .filter(|(spec, _)| spec.divide.is_some())
        .all(|(_, picked)| {
            picked.iter().all(|target| {
                work.choices
                    .division
                    .iter()
                    .any(|(named, _)| named == target)
            })
        });
    (!(legal && shared && super::r401_flash::r401_flash_holds(ctx, work))).then_some(Next::Drop)
}
