//! A spell that costs less once one of its optional costs is paid ("This spell costs {2} less to cast if it's
//! bargained", CR 601.2b, 601.2f): the cheaper total is one the player can cast it for.

use mtg_core::ids::{ObjectId, PlayerId};
use mtg_core::mana::ManaCost;

use super::modifiers::modified;
use super::optional::{Optional, optional_costs_of};
use super::{Ctx, total};
use crate::choose::Choices;
use crate::keywords::OptionalKind;
use crate::price::Price;
use crate::state::GameState;
use mtg_cards::refs::TargetSpec;

/// The least total of `spell` with one of its optional costs paid when that is less than `base`, the total without them:
/// only a cost paid once whose parts `player` can give now counts.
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
    let payable = |cost: &Optional| {
        cost.offerable
            && !cost.repeatable
            && cost.x == 0
            && cost.kind != OptionalKind::Gift
            && (cost.parts.is_empty()
                || Price::casting(cost.parts.clone())
                    .claimed(state, player, spell)
                    .is_some())
    };
    optional_costs_of(state, spell)
        .iter()
        .enumerate()
        .filter_map(|(index, cost)| {
            let paid = Choices {
                optional_costs: vec![index],
                ..choices.clone()
            };
            let symbols = printed.symbols().iter().chain(cost.mana.symbols()).copied();
            let mana = ManaCost::from_symbols(symbols);
            let total = modified(state, player, spell, &[], &paid, Some(mana), Some(judging))?;
            (total.mana_value() < base.mana_value() && payable(cost)).then_some(total)
        })
        .min_by_key(ManaCost::mana_value)
        .unwrap_or(base)
}

/// Whether the total cost can be paid as `choices` stand, or with one of the optional costs still to be asked paid too.
pub(super) fn mp6_affordable(ctx: &Ctx<'_>, choices: &Choices) -> bool {
    let affords = |choices: &Choices| {
        total::of(ctx, choices).is_some_and(|total| total::affordable(ctx, &total))
    };
    if affords(choices) {
        return true;
    }
    ctx.state.possible.costs
        && choices.optional_costs.is_empty()
        && ctx.needs.optional.iter().enumerate().any(|(index, cost)| {
            cost.offerable
                && !cost.repeatable
                && affords(&Choices {
                    optional_costs: vec![index],
                    ..choices.clone()
                })
        })
}
