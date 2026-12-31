//! The counters each part of a cost that removes some from among several permanents takes ("Remove three counters from
//! among creatures you control", CR 601.2b).
//!
//! Once every pick of the cost is made, each such part whose counters can go in more than one way asks `RemoveCounters`
//! for them; the others take what there is. The counters are kept in `Choices.cost_taken.counters` and paid with the
//! other parts (`cast.rs`).

use super::{Ctx, Next, Work};
use crate::choose::CountersOptions;
use crate::decision::DecisionKind;
use crate::parts::Payer;
use crate::price::Price;

/// Settles the counters still missing, or asks for those of the next part; `None` once every part has its counters.
pub(super) fn run(ctx: &Ctx<'_>, work: &mut Work<'_>, price: &Price) -> Option<Next> {
    let mut settled = 0;
    for part in &price.parts {
        if !part.is_among() {
            continue;
        }
        // An X the text counts from the targets comes with them (CR 601.2c), and the counters after it.
        if part.is_counted() && work.choices.x.is_none() {
            return None;
        }
        settled += 1;
        if settled <= work.choices.cost_counters().len() {
            continue;
        }
        let barred = ctx.barred(price.barred(part, ctx.source, work.choices.cost_picks()));
        let payer = Payer {
            state: ctx.state,
            player: ctx.player,
            source: ctx.source,
            barred: &barred,
            granter: price.granter,
            pays: crate::r4707_pay_costs::PaysFor::Cost,
        };
        let (total, from, text) = part.at(work.choices.x.unwrap_or(0)).among(&payer)?;
        let options = CountersOptions {
            source: ctx.source,
            total,
            from,
            text,
            can_cancel: ctx.can_cancel(),
        };
        match options.only() {
            Some(taken) => work.choices.counters_for_cost(taken),
            None => return Some(ctx.ask(DecisionKind::RemoveCounters(options))),
        }
    }
    None
}
