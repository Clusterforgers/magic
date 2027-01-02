//! Answers that would make a cast unpayable or unlawful are left out as they are asked, and the question says why (CR 601.2b,
//! 601.2c, 601.2e): more targets than the mana at hand pays for (Fireball, strive), a target that does not give the spell
//! the flash it needs (Timely Ward), a target taxed beyond the mana or life at hand (Icefall Regent, Terror of the Peaks), an object whose sacrifice takes too little off the cost (emerge, offering), a source of the mana the rest of the cost needs.

use mtg_cards::ability::Ability;
use mtg_cards::value::{Amount, CastWay, Condition};
use mtg_core::ids::ObjectId;
use mtg_core::mana::{ManaCost, ManaSymbol};

use super::{Ctx, What, r401_flash, total};
use crate::choose::{Ce7Fewer, Ce8Tax, Choices, Target, TargetOptions};
use crate::rules::cast_permissions;

/// Why a question about objects for the cost leaves some out.
const TOO_LITTLE: &str = "The others take too little off the cost for the mana you have.";

/// The same, when the mana comes from what is left out.
const NEEDED: &str = "The others make the mana this costs.";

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

/// Whether another permanent makes the spell cost more for each of its targets ("cost {1} more for each target").
fn taxed_for_each(ctx: &Ctx<'_>) -> bool {
    matches!(ctx.what, What::Spell(spell) if super::modifiers::ce8_taxes_each(ctx, *spell))
}

/// Whether the player can pay for the spell with `choices`.
fn payable(ctx: &Ctx<'_>, choices: &Choices) -> bool {
    total::of(ctx, choices).is_some_and(|total| total::affordable(ctx, &total))
}

/// Lowers the most targets of `options` to what the player can pay for, and says so.
pub(super) fn cap_targets(ctx: &Ctx<'_>, choices: &Choices, options: &mut TargetOptions) {
    if options.max <= options.min.max(1)
        || !(pays_for_each(ctx, options.spec) || taxed_for_each(ctx))
    {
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
    options.ce7_why = u8::try_from(least)
        .ok()
        .map(|most| Box::new(Ce7Fewer::PaidFor(most)));
}

/// Whether the targets change what the spell or ability costs beyond a reduction, or when it may be cast.
pub(super) fn reads_targets(ctx: &Ctx<'_>) -> bool {
    needs_a_target_for_flash(ctx)
        || taxed_for_each(ctx)
        || match ctx.what {
            What::Spell(spell) => super::modifiers::ce8_taxes_targets(ctx, *spell),
            What::Ability(_) => crate::activation_kind::ce8_taxes_targets(ctx.state),
            _ => false,
        }
}

/// Leaves out the targets with which the spell could not be cast at this time (CR 601.2e), and says so.
pub(super) fn flash_targets(ctx: &Ctx<'_>, choices: &Choices, options: &mut TargetOptions) {
    if options.max != 1 || !needs_a_target_for_flash(ctx) {
        return;
    }
    let holds = |target: &Target| {
        let mut trial = choices.clone();
        trial.targets.push(vec![*target]);
        r401_flash::holds_with(ctx, &trial)
    };
    let before = options.legal.len();
    options.retain(holds);
    if options.legal.len() < before {
        options.ce7_why = Some(Box::new(Ce7Fewer::OnlyNow));
    }
}

/// Leaves out the targets that make the spell or ability cost more than the player can pay ("spells that target this cost
/// {2} more", CR 601.2f, 602.2b), and says so; several that can be paid for alone and not together are capped by their
/// sum. With too few left the announcement ends at the payment, which names the total.
pub(super) fn ce8_taxed_targets(ctx: &Ctx<'_>, choices: &Choices, options: &mut TargetOptions) {
    let is_taxed = match ctx.what {
        What::Spell(spell) => super::modifiers::ce8_taxes_targets(ctx, *spell),
        What::Ability(_) => crate::activation_kind::ce8_taxes_targets(ctx.state),
        _ => false,
    };
    if options.legal.len() < 2 || !is_taxed {
        return;
    }
    let life = ctx
        .state
        .player(ctx.player)
        .map_or(0, crate::player::Player::life)
        .max(0);
    let total_with = |targets: Vec<Target>| {
        let mut trial = choices.clone();
        trial.targets.push(targets);
        let mut total = total::of(ctx, &trial)?;
        total.life = (total.life).saturating_add(super::modifiers::life(ctx, &trial));
        Some(total)
    };
    let pays = |total: &total::Total| {
        i64::from(total.life) <= i64::from(life) && total::affordable(ctx, total)
    };
    let left: Vec<Target> = (options.legal.iter().copied())
        .filter(|target| total_with(vec![*target]).is_some_and(|total| pays(&total)))
        .collect();
    let fewest = usize::try_from(options.min.max(1)).unwrap_or(usize::MAX);
    if left.len() < fewest {
        return;
    }
    if left.len() < options.legal.len() {
        options.retain(|target| left.contains(target));
        options.ce7_why = Some(Box::new(Ce7Fewer::Ce8Taxed));
    }
    if options.max < 2 || options.legal.len() <= fewest {
        return;
    }
    let taxes = taxes_of(ctx, choices, &options.legal);
    let Some(free) = total_with(Vec::new()) else {
        return;
    };
    let sum = |of: fn(&Ce8Tax) -> u32| taxes.iter().map(of).fold(0u32, u32::saturating_add);
    let (all_mana, all_life) = (sum(|tax| tax.mana), sum(|tax| tax.life));
    let spare = u32::try_from(life)
        .unwrap_or(0)
        .saturating_sub(free.life)
        .min(all_life);
    let with_more = |more: u32| {
        let mut total = free.clone();
        total.mana = Some(
            total
                .mana
                .unwrap_or(ManaCost::ZERO)
                .with(ManaSymbol::Generic(more)),
        );
        more == 0 || total::affordable(ctx, &total)
    };
    // What can be paid is every sum up to a number.
    let (mut mana, mut over) = (0, all_mana.saturating_add(1));
    while over - mana > 1 {
        let middle = mana + (over - mana) / 2;
        if with_more(middle) {
            mana = middle;
        } else {
            over = middle;
        }
    }
    if mana == all_mana && spare == all_life {
        return;
    }
    options.ce7_why = Some(Box::new(Ce7Fewer::Ce8Capped {
        mana,
        life: spare,
        taxes,
    }));
    // Taxes that share no target are taken cheapest first by the largest choice.
    let mut reached: Vec<Target> = Vec::new();
    let mut by_tax = options.legal.clone();
    by_tax.sort_by_key(|target| ce8_added(options, target));
    for target in by_tax {
        reached.push(target);
        if !options.ce8_pays_for(&reached) {
            reached.pop();
        }
    }
    let shared = |target: &Target| match options.ce7_why.as_deref() {
        Some(Ce7Fewer::Ce8Capped { taxes, .. }) => taxes
            .iter()
            .any(|tax| tax.on.len() > 1 && tax.on.contains(target)),
        _ => false,
    };
    if !options.legal.iter().any(shared) {
        let most = u32::try_from(reached.len()).unwrap_or(u32::MAX);
        options.max = options.max.min(most).max(options.min);
    }
}

/// What each target of `legal` would add to the cost of what is announced.
fn taxes_of(ctx: &Ctx<'_>, choices: &Choices, legal: &[Target]) -> Vec<Ce8Tax> {
    match ctx.what {
        What::Spell(spell) => super::modifiers::ce8_taxes(ctx, *spell, choices, legal),
        What::Ability(address) => {
            crate::activation_kind::ce8_taxes(ctx.state, (ctx.player, *address), ctx.ability, legal)
        }
        _ => Vec::new(),
    }
}

/// What the taxes of the options add for `target` alone.
fn ce8_added(options: &TargetOptions, target: &Target) -> u32 {
    match options.ce7_why.as_deref() {
        Some(Ce7Fewer::Ce8Capped { taxes, .. }) => (taxes.iter())
            .filter(|tax| tax.on.contains(target))
            .fold(0, |sum, tax| {
                sum.saturating_add(tax.mana).saturating_add(tax.life)
            }),
        _ => 0,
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

/// Leaves out of `candidates`, one of which a part of the cost takes, the sources of the mana without which the rest cannot
/// be paid (Tavern Scoundrel's {1} from the Treasure it would sacrifice, CR 118.3); what to add to the question, if any
/// went.
pub(super) fn needed_picks(
    ctx: &Ctx<'_>,
    choices: &Choices,
    candidates: &mut Vec<ObjectId>,
) -> Option<&'static str> {
    if candidates.len() < 2 || total::of(ctx, choices)?.mana?.symbols().is_empty() {
        return None;
    }
    let sources = crate::priority::mana_options(ctx.state, ctx.player);
    let left: Vec<ObjectId> = (candidates.iter().copied())
        .filter(|object| {
            !sources.iter().any(|option| option.source.object == *object) || {
                let mut trial = choices.clone();
                trial.pick_for_cost(vec![*object]);
                payable(ctx, &trial)
            }
        })
        .collect();
    // With none left the announcement ends at the payment, which says what is missing.
    if left.is_empty() || left.len() == candidates.len() {
        return None;
    }
    *candidates = left;
    Some(NEEDED)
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
