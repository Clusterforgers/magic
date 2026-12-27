//! Answers that would make a cast unpayable or unlawful are left out as they are asked, and the question says why (CR 601.2b,
//! 601.2c, 601.2e): more targets than the mana at hand pays for (Fireball, strive), a target that does not give the spell
//! the flash it needs (Timely Ward), an object whose sacrifice takes too little off the cost (emerge, offering).

use mtg_cards::ability::Ability;
use mtg_cards::value::{Amount, CastWay, Condition};
use mtg_core::ids::ObjectId;

use super::{Ctx, What, Work, r401_flash, total};
use crate::choose::{Ce7Fewer, Choices, Target, TargetOptions};
use crate::rules::cast_permissions;

/// Why a question about objects for the cost leaves some out.
const TOO_LITTLE: &str = "The others take too little off the cost for the mana you have.";

/// Whether the amount grows with the number of targets of the specification `spec`.
fn counts_targets(amount: &Amount, spec: usize) -> bool {
    match amount {
        Amount::TargetCount(index) => usize::from(*index) == spec,
        Amount::Sum(parts) => parts.iter().any(|part| counts_targets(part, spec)),
        _ => false,
    }
}

/// Whether the spell's own cost grows with the targets of its specification `spec` (CR 601.2f; strive, CR 207.2c).
fn pays_for_each(ctx: &Ctx<'_>, spec: usize) -> bool {
    matches!(ctx.what, What::Spell(_))
        && ctx.state.possible.costs
        && ctx.state.object(ctx.source).is_some_and(|spell| {
            crate::ability_reader::printed_rules(spell.card()).any(|rule| {
                matches!(&**rule, Ability::CostModifier { per, .. } if counts_targets(per, spec))
            })
        })
}

/// Whether the player can pay for the spell with `choices`.
fn payable(ctx: &Ctx<'_>, choices: &Choices) -> bool {
    total::of(ctx, choices).is_some_and(|total| total::affordable(ctx, &total))
}

/// Lowers the most targets of `options` to what the player can pay for, and says so.
pub(super) fn cap_targets(ctx: &Ctx<'_>, choices: &Choices, options: &mut TargetOptions) {
    if options.max <= options.min.max(1) || !pays_for_each(ctx, options.spec) {
        return;
    }
    let pays = |count: u32| {
        let mut trial = choices.clone();
        let count = usize::try_from(count).unwrap_or(usize::MAX);
        trial
            .targets
            .push(options.legal.iter().take(count).copied().collect());
        payable(ctx, &trial)
    };
    if pays(options.max) {
        return;
    }
    // Each target costs the same more, so the counts that can be paid for are the ones up to a number.
    let (mut least, mut most) = (options.min.max(1), options.max);
    while most - least > 1 {
        let middle = least + (most - least) / 2;
        if pays(middle) {
            least = middle;
        } else {
            most = middle;
        }
    }
    options.max = least;
    options.ce7_why = u8::try_from(least).ok().map(Ce7Fewer::PaidFor);
}

/// Leaves out the targets with which the spell could not be cast at this time (CR 601.2e), and says so.
pub(super) fn flash_targets(ctx: &Ctx<'_>, work: &Work<'_>, options: &mut TargetOptions) {
    if options.max != 1 || !needs_a_target_for_flash(ctx) {
        return;
    }
    let holds = |target: &Target| {
        let mut trial = work.choices.clone();
        trial.targets.push(vec![*target]);
        r401_flash::holds_with(ctx, &trial)
    };
    let before = options.legal.len();
    options.legal.retain(holds);
    if options.legal.len() < before {
        options.ce7_why = Some(Ce7Fewer::OnlyNow);
    }
}

/// Whether a permission to cast the spell now reads its targets.
fn needs_a_target_for_flash(ctx: &Ctx<'_>) -> bool {
    let What::Spell(id) = ctx.what else {
        return false;
    };
    !crate::priority::sorcery_timing(ctx.state, ctx.player)
        && ctx.state.object(*id).is_some_and(|card| {
            cast_permissions(ctx.state).iter().any(|cast| {
                cast.flash
                    && matches!(&cast.when, Some(Condition::R401OnCast(inner))
                        if matches!(**inner, Condition::R401Targets(_)))
                    && cast.covers(ctx.state, ctx.player, card)
            })
        })
}

/// Leaves out of `candidates`, offered for the first part of a cost that the object taken reduces (emerge, offering,
/// harmonize), the ones that leave more to pay than the player has; what to add to the question, if any went.
pub(super) fn reducing_picks(
    ctx: &Ctx<'_>,
    choices: &Choices,
    candidates: &mut Vec<ObjectId>,
) -> Option<&'static str> {
    let reduces = matches!(
        choices.way,
        Some(CastWay::Emerge | CastWay::Offering | CastWay::Harmonize)
    );
    if !reduces || !choices.cost_picks().is_empty() {
        return None;
    }
    let enough: Vec<ObjectId> = candidates
        .iter()
        .copied()
        .filter(|object| {
            let mut trial = choices.clone();
            trial.pick_for_cost(vec![*object]);
            payable(ctx, &trial)
        })
        .collect();
    // With none left the cast ends as it would have: at the payment, which says what is missing.
    if enough.is_empty() || enough.len() == candidates.len() {
        return None;
    }
    *candidates = enough;
    Some(TOO_LITTLE)
}
