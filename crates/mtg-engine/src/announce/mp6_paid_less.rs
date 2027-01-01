//! A spell that costs less once one of its optional costs is paid ("This spell costs {2} less to cast if it's
//! bargained", CR 601.2b, 601.2f): the cheaper total is one the player can cast it for. A cost that may be paid any
//! number of times ("exile any number of white cards from your hand. This spell costs {2} less to cast for each card
//! exiled this way.") counts as often as the player can pay it.

use mtg_core::ids::{ObjectId, PlayerId};
use mtg_core::mana::ManaCost;

use super::modifiers::modified;
use super::optional::{Optional, optional_costs_of};
use super::{Ctx, What, total};
use crate::choose::Choices;
use crate::keywords::OptionalKind;
use crate::price::Price;
use crate::state::GameState;
use crate::zones::Zone;
use mtg_cards::refs::TargetSpec;

/// How often each way to pay one optional cost pays it, the cost paid once first: a repeatable one up to once for each
/// card and permanent `player` has, as nothing else bounds what it takes.
fn times(state: &GameState, player: PlayerId, cost: &Optional) -> std::ops::RangeInclusive<usize> {
    let most = if cost.repeatable && !cost.parts.is_empty() {
        state.zone(Zone::Hand(player)).len() + state.zone(Zone::Battlefield).len()
    } else {
        usize::from(!cost.repeatable)
    };
    1..=most
}

/// How often, from twice on, the player can give the parts of the repeatable cost `index` of the spell `ctx` announces.
pub(super) fn times_claimed<'a>(
    ctx: &'a Ctx<'_>,
    index: usize,
) -> impl Iterator<Item = usize> + 'a {
    let cost = ctx.needs.optional.get(index).filter(|cost| cost.repeatable);
    let spell = match ctx.what {
        What::Spell(spell) if ctx.state.possible.costs => Some(*spell),
        _ => None,
    };
    cost.zip(spell).into_iter().flat_map(move |(cost, spell)| {
        times(ctx.state, ctx.player, cost)
            .skip(1)
            .take_while(move |times| {
                Price::casting(vec![cost.parts.clone(); *times].concat())
                    .claimed(ctx.state, ctx.player, spell)
                    .is_some()
            })
    })
}

/// The least total of `spell` with one of its optional costs paid when that is less than `base`, the total without them:
/// only a cost whose parts `player` can give now counts, as often as they can.
pub(super) fn mp6_paid_less(
    state: &GameState,
    player: PlayerId,
    spell: ObjectId,
    choices: &Choices,
    printed: &ManaCost,
    judging: &[TargetSpec],
    base: ManaCost,
) -> ManaCost {
    if base.mana_value() == 0 {
        return base;
    }
    let payable = |cost: &Optional, times: usize| {
        cost.offerable
            && cost.x == 0
            && cost.kind != OptionalKind::Gift
            && (cost.parts.is_empty()
                || Price::casting(vec![cost.parts.clone(); times].concat())
                    .claimed(state, player, spell)
                    .is_some())
    };
    let mut least = base;
    for (index, cost) in optional_costs_of(state, spell).iter().enumerate() {
        for times in times(state, player, cost) {
            let paid = Choices {
                optional_costs: vec![index; times],
                ..choices.clone()
            };
            let more = std::iter::repeat_n(cost.mana.symbols(), times).flatten();
            let mana = ManaCost::from_symbols(printed.symbols().iter().chain(more).copied());
            let Some(total) = modified(state, player, spell, &[], &paid, Some(mana), Some(judging))
            else {
                break;
            };
            // One payment more that saves nothing more ends the search.
            if total.mana_value() >= least.mana_value() || !payable(cost, times) {
                break;
            }
            least = total;
        }
    }
    least
}

/// Whether the total cost can be paid as `choices` stand, or with one of the optional costs still to be asked paid too.
pub(super) fn mp6_affordable(ctx: &Ctx<'_>, choices: &Choices) -> bool {
    let total = |choices: &Choices| total::of(ctx, choices);
    let whole = total(choices);
    if (whole.as_ref()).is_some_and(|total| total::affordable(ctx, total)) {
        return true;
    }
    if !ctx.state.possible.costs || !choices.optional_costs.is_empty() {
        return false;
    }
    let What::Spell(spell) = ctx.what else {
        return false;
    };
    ctx.needs.optional.iter().enumerate().any(|(index, cost)| {
        cost.offerable
            && times(ctx.state, ctx.player, cost)
                .take_while(|times| {
                    *times == 1
                        || Price::casting(vec![cost.parts.clone(); *times].concat())
                            .claimed(ctx.state, ctx.player, *spell)
                            .is_some()
                })
                .any(|times| {
                    total(&Choices {
                        optional_costs: vec![index; times],
                        ..choices.clone()
                    })
                    .is_some_and(|total| total::affordable(ctx, &total))
                })
    })
}
