//! The caster chooses which monocolored hybrid symbols are paid with the generic half a cost reduction comes off (CR
//! 601.2b, 601.2f): Reaper King with a Medallion costs one mana of four colors and one generic mana, whichever color its
//! caster leaves out. The question comes once the total is known, only while more than one of the costs can be paid and
//! mana is left over to pay them differently; the costs that can't be paid stand beside the others with the reason.
//! `ce8_scarce_half` puts the colors in order until then.

use mtg_core::color::Color;
use mtg_core::mana::{ManaCost, ManaSymbol};

use super::total::{self, Total};
use super::{Ctx, Next, What, Work, barred};
use crate::choose::{BarredOption, ChoiceOption, Choices, OptionOptions};
use crate::decision::{DecisionKind, Why};

/// The colors of the monocolored hybrid symbols of the printed cost of the spell being cast.
fn colors(ctx: &Ctx<'_>) -> Vec<Color> {
    let mut colors: Vec<Color> = Vec::new();
    let What::Spell(spell) = ctx.what else {
        return colors;
    };
    let cost = (ctx.state.object(*spell)).and_then(|card| card.mana_cost());
    for symbol in cost.into_iter().flat_map(ManaCost::symbols) {
        if let ManaSymbol::MonoHybrid(color) = symbol
            && !colors.contains(color)
        {
            colors.push(*color);
        }
    }
    colors
}

/// Every order of `colors`.
fn orders(colors: &[Color]) -> Vec<Vec<Color>> {
    if colors.is_empty() {
        return vec![Vec::new()];
    }
    (0..colors.len())
        .flat_map(|at| {
            let mut rest = colors.to_vec();
            let first = rest.remove(at);
            orders(&rest).into_iter().map(move |mut order| {
                order.insert(0, first);
                order
            })
        })
        .collect()
}

/// The least mana that pays `cost`: a hybrid symbol is paid with one.
fn least(cost: &ManaCost) -> u32 {
    (cost.symbols().iter()).fold(0_u32, |sum, symbol| {
        sum.saturating_add(match symbol {
            ManaSymbol::Generic(count) => *count,
            _ => 1,
        })
    })
}

/// Whether the player has more mana at hand than `total` takes, so that what stays differs with the cost chosen.
fn spare(ctx: &Ctx<'_>, total: &Total) -> bool {
    let Some(cost) = &total.mana else {
        return false;
    };
    !total.help.is_empty()
        || matches!(barred::why_mana(ctx, total), Some(Why::Mana { at_hand, .. }) if at_hand > least(cost))
}

/// Settles which symbols the reduction comes off, or asks the caster.
pub(super) fn run(ctx: &Ctx<'_>, work: &mut Work<'_>) -> Option<Next> {
    if work.done.ce9_halves || !ctx.state.possible.costs {
        return None;
    }
    let colors = colors(ctx);
    if colors.len() < 2 {
        work.done.ce9_halves = true;
        return None;
    }
    // The costs the orders come to, each once.
    let mut costs: Vec<(Choices, Total)> = Vec::new();
    for order in orders(&colors) {
        let mut choices = work.choices.clone();
        choices.halve(order);
        let Some(total) = total::of(ctx, &choices) else {
            continue;
        };
        if costs.iter().all(|(_, known)| known.mana != total.mana) {
            costs.push((choices, total));
        }
    }
    let (open, barred): (Vec<_>, Vec<_>) =
        (costs.iter().enumerate()).partition(|(_, (_, total))| total::affordable(ctx, total));
    let [(_, (first, total)), _, ..] = open.as_slice() else {
        // One cost at most: nothing to choose, and the one that can be paid is taken.
        if let ([(_, (only, _))], true) = (open.as_slice(), costs.len() > 1) {
            *work.choices = only.clone();
        }
        work.done.ce9_halves = true;
        return None;
    };
    let picked = match work.done.ce9_half_picked.take() {
        Some(pick) => open.get(pick).map(|(_, (choices, _))| choices),
        None if spare(ctx, total) => None,
        None => Some(first),
    };
    if let Some(picked) = picked {
        *work.choices = picked.clone();
        work.done.ce9_halves = true;
        return None;
    }
    let words = |total: &Total| {
        ChoiceOption::Label(total.mana.as_ref().map_or_default(ToString::to_string))
    };
    let options = open.iter().map(|(_, (_, total))| words(total)).collect();
    let barred = (barred.iter())
        .map(|(at, (choices, total))| {
            let bar = barred::unpaid(ctx, choices);
            BarredOption {
                at: *at,
                option: words(total),
                why: bar.why,
                short: bar.short,
            }
        })
        .collect();
    Some(ctx.ask(DecisionKind::ChooseOption(OptionOptions {
        source: ctx.source,
        options,
        barred,
        text: "Choose which cost to pay.".to_owned(),
        can_cancel: ctx.can_cancel(),
    })))
}

#[cfg(test)]
mod tests {
    //! Goal: every order of the colors is tried once, and the least mana of a cost counts a hybrid symbol as one.
    use rstest::rstest;

    use super::*;

    #[rstest]
    #[case(0, 1)]
    #[case(1, 1)]
    #[case(3, 6)]
    #[case(5, 120)]
    fn every_order_once(#[case] colors: usize, #[case] count: usize) {
        let all = [
            Color::White,
            Color::Blue,
            Color::Black,
            Color::Red,
            Color::Green,
        ];
        let mut found = orders(&all[..colors]);
        assert_eq!(found.len(), count);
        found.dedup();
        assert_eq!(found.len(), count);
    }

    #[rstest]
    #[case("{2/W}{2/U}{2/B}{2/R}{1}", 5)]
    #[case("{2/U}", 1)]
    #[case("{3}{R}", 4)]
    fn the_least_mana(#[case] cost: &str, #[case] mana: u32) {
        assert_eq!(least(&ManaCost::parse(cost).unwrap()), mana);
    }
}
