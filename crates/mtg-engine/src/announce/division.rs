//! How an amount is divided among the targets (CR 601.2d): "3 damage divided as you choose among up to three targets".
//!
//! A specification with a `divide` amount asks for the shares with its targets (`TargetOptions::divide`): an answer that
//! holds both settles the division, and one that names the targets alone has the shares asked once they are chosen. One target gets the whole amount without a
//! question, unless less than all of it may be given (`Amount::DividedUpTo`), none gets nothing, and an amount smaller than the number of targets (each needs at least one) rewinds.

use mtg_cards::effect::Effect;
use mtg_cards::keyword::Keyword;
use mtg_cards::refs::TargetSpec;
use mtg_cards::value::Amount;

use super::{Ctx, Next, Work, targets};
use crate::characteristics::characteristics;
use crate::choose::{Choices, DivideOptions, SharedAmount, Target, TargetOptions};
use crate::damage::lethal_for_excess;
use crate::decision::DecisionKind;
use crate::keywords::has_keyword;
use crate::resolve::Scope;

pub(super) fn run(ctx: &Ctx<'_>, work: &mut Work<'_>) -> Option<Next> {
    let specs = targets::specs(ctx, work.choices);
    while work.done.divided < specs.len() {
        let at = work.done.divided;
        let Some(divide) = &specs[at].divide else {
            work.done.divided += 1;
            continue;
        };
        let Some(total) = total_of(ctx, work.choices, divide) else {
            return Some(Next::Drop);
        };
        let among = work.choices.targets.get(at).cloned().unwrap_or_default();
        match among.as_slice() {
            [] => {}
            [only] if !up_to(&specs[at]) || total < 2 => {
                work.choices.division.push((*only, total));
            }
            many => {
                if let Some(shares) = chosen_with(work.done, at, many, (total, up_to(&specs[at]))) {
                    work.choices.division.extend(shares);
                    work.done.divided += 1;
                    continue;
                }
                if usize::try_from(total).map_or(true, |total| total < many.len()) {
                    return Some(Next::Drop);
                }
                return Some(ctx.ask(DecisionKind::DivideAmount(DivideOptions {
                    source: ctx.source,
                    total,
                    among: among.clone(),
                    text: wording(ctx, total, up_to(&specs[at])),
                    up_to: up_to(&specs[at]),
                    can_cancel: ctx.can_cancel(),
                    aimed: None,
                })));
            }
        }
        work.done.divided += 1;
    }
    None
}

/// Whether the targets of `spec` may share less than the whole amount: "distribute up to that many counters".
fn up_to(spec: &TargetSpec) -> bool {
    matches!(spec.divide, Some(Amount::DividedUpTo(_)))
}

/// The targets of `shares`, in their order.
pub(super) fn shared(shares: &[(Target, u32)]) -> Vec<Target> {
    shares.iter().map(|(target, _)| *target).collect()
}

/// The shares chosen with the targets of the specification `at`, while they still divide the whole `total` among them:
/// an amount that a later choice changed is asked for anew.
fn chosen_with(
    done: &super::Done,
    at: usize,
    among: &[Target],
    (total, up_to): (u32, bool),
) -> Option<Vec<(Target, u32)>> {
    let (_, shares) = done.shares.iter().find(|(of, _)| *of == at)?;
    let sum = shares
        .iter()
        .fold(0u32, |sum, (_, share)| sum.saturating_add(*share));
    (shared(shares) == among && (sum == total || (up_to && sum < total))).then(|| shares.clone())
}

/// What the targets of `spec` share, for the question that asks for them; `None` for a specification that divides
/// nothing or an amount too small for the fewest targets.
pub(super) fn offered(
    ctx: &Ctx<'_>,
    choices: &Choices,
    spec: &TargetSpec,
    options: &TargetOptions,
) -> Option<Box<SharedAmount>> {
    let total = amount(ctx, choices, spec)?;
    if total == 0 || total < options.min {
        return None;
    }
    let lethal = if damages(ctx, |effect| matches!(effect, Effect::DealDamage { .. })) {
        let deathtouch = has_keyword(ctx.state, ctx.source, &Keyword::Deathtouch);
        let least = |target: &Target| least_lethal(ctx, target, deathtouch, total);
        options.legal.iter().map(least).collect()
    } else {
        Vec::new()
    };
    Some(Box::new(SharedAmount {
        total,
        text: wording(ctx, total, up_to(spec)),
        up_to: up_to(spec),
        lethal,
    }))
}

/// The least damage of `total` that destroys `target`.
fn least_lethal(ctx: &Ctx<'_>, target: &Target, deathtouch: bool, total: u32) -> Option<u32> {
    let id = target.object()?.id;
    let creature = characteristics(ctx.state, id)?.is_creature();
    if creature && has_keyword(ctx.state, id, &Keyword::Indestructible) {
        return None;
    }
    let least = lethal_for_excess(ctx.state, id, deathtouch)?.max(1);
    (least <= total).then_some(least)
}

/// Whether some effect of the ability being announced is one that `counts` as damage.
fn damages(ctx: &Ctx<'_>, counts: impl Fn(&Effect) -> bool) -> bool {
    ctx.ability
        .is_some_and(|ability| ability.effects().iter().any(counts))
}

/// The amount the targets of `spec` divide, worked out as `total_of` does; `None` when it divides nothing.
pub(super) fn amount(ctx: &Ctx<'_>, choices: &Choices, spec: &TargetSpec) -> Option<u32> {
    total_of(ctx, choices, spec.divide.as_ref()?)
}

/// The amount to divide, worked out with what has been announced so far (X may be part of it).
fn total_of(ctx: &Ctx<'_>, choices: &Choices, divide: &Amount) -> Option<u32> {
    let mut scope = Scope::of_source(ctx.state, ctx.player, ctx.source, ctx.cause());
    scope.choices = choices;
    u32::try_from(scope.amount(divide).ok()?).ok()
}

/// What is divided, in the words of a card.
fn wording(ctx: &Ctx<'_>, total: u32, up_to: bool) -> String {
    let some = if up_to { "up to " } else { "" };
    let damage = damages(ctx, |effect| {
        matches!(effect, Effect::DealDamage { .. } | Effect::Shield { .. })
    });
    if damage {
        return format!("Divide {some}{total} damage among the targets.");
    }
    let kind = ctx.ability.and_then(|ability| {
        ability.effects().iter().find_map(|effect| match effect {
            Effect::PutCounters { counter, .. } => Some(counter),
            _ => None,
        })
    });
    let counters = kind.map_or_else(
        || format!("{total} counters"),
        |kind| {
            let count = i32::try_from(total).unwrap_or(i32::MAX);
            crate::wording::some_counters(kind, count)
        },
    );
    format!("Divide {some}{counters} among the targets.")
}
