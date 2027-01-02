//! The value of X (CR 601.2b, 107.3).
//!
//! A cost with `{X}` asks `ChooseNumber` for X, from 0 to the most the player can pay for with the rest of the total
//! cost; X is kept in `Choices.x`, adds that much generic mana for each `{X}` to the total cost and outlives the
//! announcement: the object on the stack reads it as `Amount::X` while it resolves. The `-X` of a loyalty ability asks
//! the same question, from 0 to the loyalty counters of the planeswalker, and removes that many.

use mtg_cards::ability::{Ability, LoyaltyCost};
use mtg_cards::cost::CostItem;
use mtg_cards::value::{Amount, CastWay, CounterKind};
use mtg_core::ids::{ObjectId, PlayerId};
use mtg_core::mana::ManaCost;

use super::{Ctx, Next, What, Work, cheapest, parts, required, targets, total};
use crate::choose::{Choices, NumberOptions, any_reads_x, enough_modes, modal_of, targets_met};
use crate::decision::{DecisionKind, Unplayable};
use crate::price::Price;
use crate::resolve::spell_ability;
use crate::state::GameState;
use crate::triggers::{PendingTrigger, x_read};
use crate::ways;

/// The most the search for the largest X goes on: a payment this large is more mana than any game has.
const MOST_X: u32 = 1_000;

/// What the question for an X says that no mana is left for.
const HELD_AT_ZERO: &str = "X is 0: no mana is left for it.";

/// The X a spell or ability asks for.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum XCost {
    /// An `{X}` in a mana cost; each costs X generic mana.
    Mana {
        /// How many `{X}` the cost holds.
        symbols: u32,
    },
    /// The `-X` of a loyalty ability: X loyalty counters are removed.
    Loyalty,
    /// The amount of a part of an ability's cost (life, counters, energy, objects picked): X of them are paid.
    Parts,
    /// A number the caster chooses as an additional cost, from `least` to `most` (`CostItem::R110ChooseNumber`); it pays
    /// nothing.
    R110Chosen {
        /// The least number.
        least: u32,
        /// The greatest number.
        most: u32,
    },
}

impl XCost {
    /// The X that `what` asks for, read from the cost printed on the card or in its rules: `rules` are the rules of
    /// the ability being announced.
    pub(crate) fn of(
        state: &GameState,
        player: PlayerId,
        what: &What,
        rules: Option<&Ability>,
    ) -> Option<XCost> {
        let symbols = match what {
            What::Spell(spell) => {
                let card = state.object(*spell)?.card();
                // "As an additional cost to cast this spell, choose a number between 0 and 5.": the number is the X.
                if card.x_in_cost == 0
                    && let Some((least, most)) = super::r110_chosen_number::r110_range(card)
                {
                    return Some(XCost::R110Chosen { least, most });
                }
                // "As an additional cost to cast this spell, pay X life.": the cost counts the X it asks for.
                if card.x_in_cost == 0
                    && (required::counts_x(card) || super::optional::r116_picks_by_x(card))
                {
                    return Some(XCost::Parts);
                }
                // A cleave, madness, foretell or freerunning cost may hold an `{X}` the mana cost lacks.
                let symbols =
                    u32::from(card.x_in_cost).max(ways::r283_keyword_x(state, player, *spell));
                // "As an additional cost to cast this spell, waterbend {X}": each such part is an `{X}` of the spell.
                let symbols = symbols.saturating_add(required::r109_waterbend_x(card));
                // A kicker with `{X}` ("Kicker {X}") asks X once the spell is kicked; its X counts no other symbol.
                if symbols == 0 && super::optional::kicker_x(card) > 0 {
                    return Some(XCost::Mana { symbols: 0 });
                }
                symbols
            }
            What::Ability(ability) => match rules? {
                activated @ Ability::Activated { cost, .. } => {
                    let cost =
                        crate::free_activation::cost(state, player, (*ability, activated), cost);
                    let price = Price::announced_in(
                        &cost,
                        state,
                        player,
                        ability.object,
                        ability.source.granter(),
                    )
                    .ok()?;
                    if price.x == 0 && price.counted() {
                        return Some(XCost::Parts);
                    }
                    price.x
                }
                Ability::Loyalty {
                    cost: LoyaltyCost::MinusX,
                    ..
                } => return Some(XCost::Loyalty),
                _ => 0,
            },
            What::Trigger(_) | What::Attack(..) | What::Block(_) => 0,
        };
        (symbols > 0).then_some(XCost::Mana { symbols })
    }
}

pub(super) fn run(ctx: &Ctx<'_>, work: &mut Work<'_>) -> Option<Next> {
    if work.done.x {
        return None;
    }
    if ctx.needs.x.is_none() {
        // A trigger that reads the X of the spell or ability it came from remembers it as it goes on the stack.
        work.choices.x = ctx.triggered.and_then(remembered);
        work.done.x = true;
        return None;
    }
    if is_nothing(ctx, work.choices) {
        work.choices.x = Some(0);
        work.done.x = true;
        return None;
    }
    // An X the text defines from the targets is worked out with the total cost (`r5523_x_cap::r116_x_of_targets`).
    if super::r5523_x_cap::r116_x_of_targets(ctx).is_some() {
        work.done.x = true;
        return None;
    }
    // Without a value of X that can be paid for there is nothing to announce.
    let Some(max) = largest(ctx, work.choices) else {
        return Some(Next::Drop);
    };
    // A value of X that leaves a target specification without a target cannot be announced (CR 601.2b, 601.2c).
    let Some(offer) = Offer::whole(ctx, work.choices, max) else {
        return Some(no_target(ctx, work, max));
    };
    // Nothing to choose between: X is the one value left. An X of mana held at 0 is shown while the cast can be taken back.
    if offer.min == offer.max && !shown_at_zero(ctx, work.choices) {
        work.choices.x = Some(offer.min);
        work.done.x = true;
        return None;
    }
    Some(ctx.ask(DecisionKind::ChooseNumber(NumberOptions {
        source: ctx.source,
        min: offer.min,
        max: Some(offer.max),
        except: offer.except,
        text: if offer.min == offer.max {
            HELD_AT_ZERO.to_owned()
        } else {
            ce8_asked(ctx, work.choices)
        },
        can_cancel: ctx.can_cancel(),
        cost: at_zero(ctx, work.choices),
        per_x: per_x(ctx, work.choices),
        x_left: Box::default(),
        secret: false,
    })))
}

/// Whether the cost paid holds no X, or none that is chosen: the X the text reads is 0 then (CR 107.3).
fn is_nothing(ctx: &Ctx<'_>, choices: &Choices) -> bool {
    // An X only an optional cost picks by is 0 when that cost is not chosen (casualty X).
    if ctx.needs.x == Some(XCost::Parts)
        && let What::Spell(spell) = ctx.what
        && ctx.state.object(*spell).is_some_and(|card| {
            card.card().x_in_cost == 0
                && !required::counts_x(card.card())
                && super::optional::r116_picks_by_x(card.card())
        })
        && !super::optional::r116_chosen_picks_by_x(ctx, choices)
    {
        return true;
    }
    if super::r5523_x_cap::r116_x_of_targets(ctx).is_some() {
        return false;
    }
    // An alternative cost has no `{X}` unless it names one (a miracle cost): the one of the mana cost is 0 (CR 107.3b). The
    // X of a cost that counts it is still announced, a part of the alternative cost itself among them ("Flashback—{R}{R},
    // Discard X cards.").
    if choices.way.is_some_and(CastWay::replaces_cost)
        && ctx.needs.x != Some(XCost::Parts)
        && !matches!(ctx.needs.x, Some(XCost::R110Chosen { .. }))
        && alternative_symbols(ctx, choices) == Some(0)
        && (super::optional::chosen_x(ctx, choices) == 0 || cle_has_own_x(ctx))
        && parts::most(ctx, choices).is_none()
    {
        return true;
    }
    // The mana cost of a spell whose X only a keyword cost holds has none (CR 107.3b).
    if !choices.way.is_some_and(CastWay::replaces_cost)
        && let What::Spell(spell) = ctx.what
        && ctx
            .state
            .object(*spell)
            .is_some_and(|card| card.card().x_in_cost == 0)
        && ways::r283_keyword_x(ctx.state, ctx.player, *spell) > 0
        && ctx.needs.x != Some(XCost::Parts)
    {
        return true;
    }
    // A spell whose only `{X}` is in a kicker it was not kicked for has X = 0 (CR 107.3).
    ctx.needs.x == Some(XCost::Mana { symbols: 0 }) && per_x(ctx, choices) == 0
}

/// Whether some X the player can pay for, or the one X there is, leaves each target of `choices` a legal choice.
pub(super) fn leaves_targets(ctx: &Ctx<'_>, choices: &Choices) -> bool {
    if ctx.needs.x.is_none() || super::r5523_x_cap::r116_x_of_targets(ctx).is_some() {
        return targets::met(ctx, choices, choices.x);
    }
    if is_nothing(ctx, choices) {
        return targets::met(ctx, choices, Some(0));
    }
    largest(ctx, choices).is_some_and(|max| Offer::whole(ctx, choices, max).is_some())
        && (any_reads_x(ctx.state, ctx.source, &targets::specs(ctx, choices))
            || targets::met(ctx, choices, None))
}

/// Whether the player has mana for no X above 0 (what the choices before it took is gone), in a cast that can still be
/// taken back.
fn shown_at_zero(ctx: &Ctx<'_>, choices: &Choices) -> bool {
    ctx.can_cancel() && follows(ctx, choices) && largest_payable(ctx, choices) == Some(0)
}

/// Whether the player chooses an X of the mana cost as announced so far.
fn follows(ctx: &Ctx<'_>, choices: &Choices) -> bool {
    per_x(ctx, choices) > 0
        && super::r5523_x_cap::r6503_fixed_x(ctx).is_none()
        && super::r5523_x_cap::r116_x_of_targets(ctx).is_none()
}

/// The most X can be once `choices` are made, while an X of the mana cost is still to come; `None` when none is.
pub(super) fn left_after(ctx: &Ctx<'_>, choices: &Choices) -> Option<u32> {
    if choices.x.is_some() || !follows(ctx, choices) {
        return None;
    }
    // The X of the mana cost of a spell only a keyword cost holds one for is not asked (`run`).
    if !choices.way.is_some_and(CastWay::replaces_cost)
        && let What::Spell(spell) = ctx.what
        && ctx.state.object(*spell)?.card().x_in_cost == 0
        && ways::r283_keyword_x(ctx.state, ctx.player, *spell) > 0
    {
        return None;
    }
    largest(ctx, choices)
}

/// What the question for X asks.
fn ce8_asked(ctx: &Ctx<'_>, choices: &Choices) -> String {
    match ctx.needs.x {
        Some(XCost::R110Chosen { least, most }) => {
            format!("Choose a number between {least} and {most}.")
        }
        _ => {
            parts::ce8_materials(ctx, choices).unwrap_or_else(|| "Choose a value for X.".to_owned())
        }
    }
}

/// Whether the mana cost of the spell holds an `{X}`: cast for neither it nor an alternative cost with one, its X is 0
/// whatever its additional costs hold (CR 107.3b).
fn cle_has_own_x(ctx: &Ctx<'_>) -> bool {
    let What::Spell(spell) = ctx.what else {
        return false;
    };
    ctx.state
        .object(*spell)
        .is_some_and(|spell| spell.card().x_in_cost > 0)
}

/// Takes the announcement back when no X up to `max` leaves a target, naming the target that reads X when there is one.
fn no_target(ctx: &Ctx<'_>, work: &mut Work<'_>, max: u32) -> Next {
    let least = least_x(ctx, work.choices);
    if let Some(why) = ctx
        .ability
        .filter(|_| least <= max)
        .and_then(|rules| crate::why::x_target(rules, least, max))
    {
        work.done.rewound = Some(Unplayable::Targets);
        work.done.rewound_why = Some(why);
    }
    Next::Drop
}

/// The total mana cost with X at 0, which the prompt adds X to; `None` for an X that is not in a mana cost.
fn at_zero(ctx: &Ctx<'_>, choices: &Choices) -> Option<ManaCost> {
    if !matches!(ctx.needs.x, Some(XCost::Mana { .. })) {
        return None;
    }
    let mut trial = choices.clone();
    trial.x = Some(0);
    total::of(ctx, &trial).and_then(|total| total.mana)
}

/// The generic mana each 1 of X adds to the total cost: the `{X}` of the cost paid, 0 for an X that is not mana.
fn per_x(ctx: &Ctx<'_>, choices: &Choices) -> u32 {
    match &ctx.needs.x {
        Some(XCost::Mana { symbols }) => {
            alternative_symbols(ctx, choices).unwrap_or(*symbols)
                + super::optional::chosen_x(ctx, choices)
        }
        _ => 0,
    }
}

/// Whether `pays` accepts the total cost of casting the spell `id` for `cost` (the cost modifiers applied), choosing
/// the least X that leaves each target specification with a legal target (CR 601.2b, 601.2c): more X only costs more.
/// `fixed` is a cast that pays an alternative cost, whose own `{X}` alone is chosen. A spell whose targets do not read X is paid for as it
/// is; for a modal one the X must leave enough modes with their targets (CR 700.2a).
pub(crate) fn payable(
    state: &GameState,
    player: PlayerId,
    id: ObjectId,
    (fixed, way): (bool, Option<CastWay>),
    cost: &ManaCost,
    pays: impl Fn(&ManaCost, &[u32]) -> bool,
) -> bool {
    paid_for_x(
        state,
        player,
        id,
        (fixed, way),
        cost,
        0,
        |total, _, more| pays(total, more),
    ) == XPaid::Paid
}

/// How a spell's total cost meets its targets that read X ([`paid_for_x`]).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum XPaid {
    /// Some X is paid for and leaves every target a legal choice.
    Paid,
    /// Not even the least X is paid for.
    Short,
    /// Every X that is paid for and leaves the targets a legal choice is one a rule in force forbids (CR 601.3a).
    Forbidden,
    /// X from 0 to `most` is paid for, and none of them leaves a target that reads X a legal choice.
    NoTarget {
        /// The most X paid for.
        most: u32,
    },
}

/// The offered values of X a rule in force forbids the spell to be cast with, or that no permission to cast it from
/// where it is covers ("cast a permanent spell with mana value 2 or less from your graveyard", CR 202.3e, 601.3e).
fn all_barred(ctx: &Ctx<'_>, choices: &Choices, offer: &Offer) -> Vec<u32> {
    let What::Spell(spell) = ctx.what else {
        return Vec::new();
    };
    let limited = crate::prohibit::limits_casts(ctx.state);
    let permitted = choices
        .way
        .is_none()
        .then(|| crate::rules::limited_permissions(ctx.state, ctx.player, *spell))
        .flatten();
    if !limited && permitted.is_none() {
        return Vec::new();
    }
    (offer.min..=offer.max)
        .filter(|x| {
            limited && x_barred(ctx.state, ctx.player, *spell, *x)
                || permitted.as_ref().is_some_and(|open| {
                    !open
                        .iter()
                        .any(|cast| cast.picks_with_x(ctx.state, ctx.player, *spell, *x))
                })
        })
        .collect()
}

/// The offered values of X the spell cannot be cast with now: the least ones of a cost that more X makes cheaper ("remove
/// any number of counters. This spell costs {2} less for each", CR 601.2f), and those its own permission to cast it at
/// this time leaves out ("as though it had flash if X is 3 or less", CR 601.3e).
fn unpaid_or_untimely(ctx: &Ctx<'_>, choices: &Choices, offer: &Offer) -> Vec<u32> {
    if !matches!(ctx.what, What::Spell(_)) {
        return Vec::new();
    }
    let with = |x: u32| Choices {
        x: Some(x),
        ..choices.clone()
    };
    let paid =
        |x: u32| total::of(ctx, &with(x)).is_some_and(|total| total::affordable(ctx, &total));
    let all = offer.min..=offer.max;
    let mut out = Vec::new();
    if matches!(ctx.needs.x, Some(XCost::Mana { .. })) && !values_open(ctx, choices).is_empty() {
        out.extend(all.clone().filter(|x| !paid(*x)));
    }
    if matches!(ctx.needs.x, Some(XCost::Parts)) && !paid(offer.min) && paid(offer.max) {
        out.extend(all.clone().take_while(|x| !paid(*x)));
    }
    if super::r401_flash::reads_x(ctx) {
        out.extend(all.filter(|x| !super::r401_flash::holds_with(ctx, &with(*x))));
    }
    out
}

/// Whether a rule in force forbids `player` to cast the card `id` with `x`.
fn x_barred(state: &GameState, player: PlayerId, id: ObjectId, x: u32) -> bool {
    crate::prohibit::forbidden(
        state,
        crate::prohibit::Doing::Cast {
            player,
            card: id,
            x: Some(x),
        },
    )
}

/// [`payable`], telling a total that is short apart from one whose every payable X leaves no target. `pays` is asked with the
/// X of the total and the mana it takes more for symbols paid with life (`clphyr_life`); `from_value` is the mana value up to which more X may open mana that a smaller X may not spend
/// (`spend::value_thresholds`), 0 without such mana.
pub(crate) fn paid_for_x(
    state: &GameState,
    player: PlayerId,
    id: ObjectId,
    (fixed, way): (bool, Option<CastWay>),
    cost: &ManaCost,
    from_value: u32,
    pays: impl Fn(&ManaCost, u32, &[u32]) -> bool,
) -> XPaid {
    let mut said = XPaid::Short;
    for total in super::price::floors(state, player, id, cost) {
        match paid_in_full(state, player, id, (fixed, way), &total, from_value, &pays) {
            XPaid::Paid => return XPaid::Paid,
            XPaid::Short => {}
            other => said = other,
        }
    }
    said
}

/// [`paid_for_x`] with the modes the spell must choose in `cost`.
fn paid_in_full(
    state: &GameState,
    player: PlayerId,
    id: ObjectId,
    (fixed, way): (bool, Option<CastWay>),
    cost: &ManaCost,
    from_value: u32,
    alone: impl Fn(&ManaCost, u32, &[u32]) -> bool,
) -> XPaid {
    // A spell with assist may be paid for with the help of another player (CR 702.132a).
    let pays = |cost: &ManaCost, x: u32| {
        let total = cheapest(state, player, id, way, cost);
        let more = if state.possible.costs {
            let own = crate::clphyr_life::own(state, player, id, cost);
            crate::clphyr_life::more(cost, own, |cost| {
                cheapest(state, player, id, way, &cost).into_owned()
            })
        } else {
            Vec::new()
        };
        alone(&total, x, &more)
            || super::assist::helped(state, player, id, &total)
                .is_some_and(|less| alone(&less, x, &more))
    };
    let rules = spell_ability(state, id)
        .map(|(_, rules)| rules)
        .filter(|rules| targets_read_x(state, id, rules));
    // An alternative cost has the `{X}` of its own and none of the mana cost (CR 107.3b).
    let own = way.filter(|_| fixed);
    let symbols = state.object(id).map_or(0, |card| {
        own.map_or(u32::from(card.card().x_in_cost), |way| {
            ways::alternative_x(state, player, id, way, 0)
        }) + required::r109_waterbend_x(card.card())
    });
    // A rule may forbid the spell with some X and not with another ("spells with even mana values").
    let limited = crate::prohibit::limits_casts(state)
        && state
            .object(id)
            .is_some_and(|card| card.card().x_in_cost > 0)
        && symbols > 0;
    // So may the permission to cast it from where it is ("spells with mana value 4 or greater").
    let permitted = (!fixed && symbols > 0)
        .then(|| crate::rules::limited_permissions(state, player, id))
        .flatten()
        .filter(|open| {
            !open
                .iter()
                .any(|cast| cast.picks_with_x(state, player, id, 0))
        });
    let barred_at = |x: u32| {
        limited && x_barred(state, player, id, x)
            || (permitted.as_ref()).is_some_and(|open| {
                !open
                    .iter()
                    .any(|cast| cast.picks_with_x(state, player, id, x))
            })
    };
    let least = if symbols == 0 {
        0
    } else {
        spell_floor(state, player, id)
    };
    let color = state
        .object(id)
        .and_then(|card| crate::price::spell_x_color(card.card()));
    if rules.is_none() && !limited && permitted.is_none() {
        let total = crate::price::with_x(cost.clone(), least.saturating_mul(symbols), color);
        if pays(&total, least) {
            return XPaid::Paid;
        }
        if symbols == 0 || from_value == 0 {
            return XPaid::Short;
        }
    }
    let value = |x: u32| {
        state.object(id).map_or(0, |card| {
            (card.mana_value()).saturating_add(u32::from(card.card().x_in_cost).saturating_mul(x))
        })
    };
    let most = if symbols == 0 { 0 } else { MOST_X.max(least) };
    let (mut barred, mut paid) = (false, None);
    for x in least..=most {
        let total = crate::price::with_x(cost.clone(), x.saturating_mul(symbols), color);
        if !pays(&total, x) {
            if value(x) < from_value {
                continue;
            }
            break;
        }
        paid = Some(x);
        if rules
            .as_ref()
            .is_none_or(|rules| targets_met_at(state, id, player, rules, x))
        {
            if !barred_at(x) {
                return XPaid::Paid;
            }
            barred = true;
        }
    }
    match paid {
        None => XPaid::Short,
        Some(_) if barred => XPaid::Forbidden,
        Some(most) => XPaid::NoTarget { most },
    }
}

/// Whether the ability `rules` of `source` can be announced with some X that `affords`: when what it may target reads X
/// (CR 601.2c), that X must leave every target specification a legal target, and a modal ability enough modes with
/// theirs. Abilities whose targets do not read X pass without asking `affords`.
pub(crate) fn some_x_has_targets(
    state: &GameState,
    player: PlayerId,
    source: ObjectId,
    rules: &Ability,
    affords: impl Fn(u32) -> bool,
) -> bool {
    if !targets_read_x(state, source, rules) {
        return true;
    }
    (0..=MOST_X)
        .take_while(|x| affords(*x))
        .any(|x| targets_met_at(state, source, player, rules, x))
}

/// Whether the ability `rules` of `source` can be announced with some X that `affords`, for a cost that takes objects by
/// X ("Sacrifice a creature with mana value X"): the values it can take need not follow each other (CR 601.2b, 602.2b).
pub(crate) fn cle_some_picked_x(
    state: &GameState,
    player: PlayerId,
    source: ObjectId,
    rules: &Ability,
    affords: impl Fn(u32) -> bool,
) -> bool {
    (0..=crate::parts::R301_MOST_X)
        .filter(|x| affords(*x))
        .any(|x| {
            !targets_read_x(state, source, rules) || targets_met_at(state, source, player, rules, x)
        })
}

/// The most X that `affords` accepts counting up from 0, the run [`some_x_has_targets`] tries.
pub(crate) fn most_afforded(affords: impl Fn(u32) -> bool) -> u32 {
    (0..=MOST_X).take_while(|x| affords(*x)).last().unwrap_or(0)
}
/// Whether what `rules` may target reads X, in its own specifications or in those of any of its modes.
fn targets_read_x(state: &GameState, source: ObjectId, rules: &Ability) -> bool {
    match modal_of(rules) {
        Some(modal) => modal
            .modes
            .iter()
            .any(|mode| any_reads_x(state, source, &mode.targets)),
        None => any_reads_x(state, source, rules.targets()),
    }
}

/// Whether `rules` has the targets it needs when X is `x`: every specification a legal target, and for a modal ability
/// enough modes for which that holds.
fn targets_met_at(
    state: &GameState,
    source: ObjectId,
    player: PlayerId,
    rules: &Ability,
    x: u32,
) -> bool {
    let Some(modal) = modal_of(rules) else {
        return targets_met(
            state,
            source,
            player,
            rules.targets(),
            None,
            Some(x),
            crate::choose::r118_kind_of(Some(rules)),
        );
    };
    let available = modal
        .modes
        .iter()
        .filter(|mode| {
            targets_met(
                state,
                source,
                player,
                &mode.targets,
                None,
                Some(x),
                crate::choose::r118_kind_of(Some(rules)),
            )
        })
        .count();
    enough_modes(&modal, u32::try_from(available).unwrap_or(u32::MAX))
}

/// The values of X a player may announce: from `min` to `max`, less the `except` between them.
struct Offer {
    min: u32,
    max: u32,
    except: Vec<u32>,
}

/// The least X the cost allows: craft takes at least as many materials as it names (CR 702.167a), and a cost may say
/// "X can't be 0", and so may a kicker with `{X}` the spell is kicked for.
pub(super) fn least_x(ctx: &Ctx<'_>, choices: &Choices) -> u32 {
    // An X the text defines is its own floor and cap (`largest`): no player chooses it (CR 107.3c).
    if let Some(XCost::R110Chosen { least, .. }) = ctx.needs.x {
        return least;
    }
    let fixed = super::r5523_x_cap::r6503_fixed_x(ctx).unwrap_or(0);
    fixed.max(least_x_chosen(ctx, choices))
}

/// The least X the cost lets the player choose.
fn least_x_chosen(ctx: &Ctx<'_>, choices: &Choices) -> u32 {
    let Some(Ability::Activated { cost, .. }) = ctx.ability else {
        // "If you cast this spell this way, X can't be 0." sets the least X of a way (`ways::r115_way_least_x`).
        let way = ways::r115_way_least_x(
            ctx.state,
            ctx.player,
            ctx.source,
            choices.way,
            choices.cost_variant(),
        );
        return super::optional::chosen_least_x(ctx, choices)
            .max(way)
            .max(r107_spell_least_x(ctx.state, ctx.source));
    };
    least_of(cost)
}

/// The least X a spell's required additional cost sets ("X can't be 0.", Ertai's Meddling): it holds for every way the
/// spell is cast, so a cast without paying its mana cost, which sets X to 0, is not offered (CR 107.3).
fn r107_spell_least_x(state: &GameState, spell: ObjectId) -> u32 {
    let Some(card) = state.object(spell) else {
        return 0;
    };
    crate::ability_reader::printed_rules(card.card())
        .filter_map(|rule| match &**rule {
            Ability::AdditionalCost {
                cost,
                required: true,
                ..
            } => Some(least_of(cost)),
            _ => None,
        })
        .max()
        .unwrap_or(0)
}

/// The least X the spell `id` can be cast with whatever way pays for it: the one its required costs set, the one its
/// text defines, or the smallest count of an opponent.
fn spell_floor(state: &GameState, player: PlayerId, id: ObjectId) -> u32 {
    let Some(card) = state.object(id) else {
        return 0;
    };
    let defined = crate::ability_reader::printed_rules(card.card())
        .filter_map(|rule| match &**rule {
            Ability::AdditionalCost {
                cost,
                required: true,
                ..
            } => super::fixed_of(state, player, card, cost),
            _ => None,
        })
        .max()
        .unwrap_or(0);
    let counted = super::r121_02_x_per_opponent::r121_x_per_opponent(state, player, id)
        .and_then(|counts| counts.first().copied())
        .unwrap_or(0);
    r107_spell_least_x(state, id).max(defined).max(counted)
}

/// The least X the activated ability's `cost` allows (`least_x`).
pub(crate) fn least_of(cost: &mtg_cards::cost::Cost) -> u32 {
    cost.0
        .iter()
        .filter_map(|item| match item {
            CostItem::Craft {
                count: Amount::X,
                least,
                ..
            } => Some(least.unwrap_or(1)),
            CostItem::XAtLeast(least) => Some(*least),
            _ => None,
        })
        .max()
        .unwrap_or(0)
}

impl Offer {
    /// [`Offer::of`] without the values that leave a pick nothing to take or that a rule forbids, `None` when none is left.
    fn whole(ctx: &Ctx<'_>, choices: &Choices, most: u32) -> Option<Offer> {
        let mut offer = Offer::of(ctx, choices, most)?;
        offer.except.extend(parts::r301_x_without_picks(
            ctx, choices, offer.min, offer.max,
        ));
        offer.except.extend(all_barred(ctx, choices, &offer));
        offer
            .except
            .extend(unpaid_or_untimely(ctx, choices, &offer));
        offer.except.sort_unstable();
        offer.except.dedup();
        // A value at either end that leaves a pick nothing to take is no end.
        while offer.min < offer.max && offer.except.contains(&offer.min) {
            offer.min += 1;
        }
        while offer.max > offer.min && offer.except.contains(&offer.max) {
            offer.max -= 1;
        }
        if offer.min == offer.max && offer.except.contains(&offer.min) {
            return None;
        }
        offer.except.retain(|x| *x > offer.min && *x < offer.max);
        Some(offer)
    }

    /// The values of X from 0 to `most` for which every target specification can be met, or `None` when there are
    /// none, and only an opponent's count where X is counted per opponent. A target specification that does not read X
    /// is the same for every value.
    fn of(ctx: &Ctx<'_>, choices: &Choices, most: u32) -> Option<Offer> {
        let mut offer = Offer::of_targets(ctx, choices, most)?;
        let range = (offer.min, offer.max);
        super::r121_02_x_per_opponent::r121_except_others(ctx, range, &mut offer.except)
            .then_some(offer)
    }

    /// The values of X the targets allow, before an X counted per opponent narrows them.
    fn of_targets(ctx: &Ctx<'_>, choices: &Choices, most: u32) -> Option<Offer> {
        let least = least_x(ctx, choices);
        if least > most {
            return None;
        }
        if !any_reads_x(ctx.state, ctx.source, &targets::specs(ctx, choices)) {
            return Some(Offer {
                min: least,
                max: most,
                except: Vec::new(),
            });
        }
        let met: Vec<u32> = (least..=most)
            .filter(|x| targets::met(ctx, choices, Some(*x)))
            .collect();
        let (min, max) = (*met.first()?, *met.last()?);
        let except = (min..=max)
            .filter(|x| met.binary_search(x).is_err())
            .collect();
        Some(Offer { min, max, except })
    }
}

/// The X a waiting trigger reads (`triggers::x_read`): that of the spell or ability that set it up, of the spell its
/// permanent came from or of the spell cast; 0 for any other trigger.
pub(super) fn remembered(waiting: &PendingTrigger) -> Option<u32> {
    let trigger = waiting.trigger();
    let Ability::Triggered { when, .. } = waiting.rules() else {
        return trigger.delayed.and(trigger.snapshot.x);
    };
    x_read(
        when,
        trigger.delayed.is_some(),
        &trigger.snapshot,
        &trigger.cause,
    )
}

/// How many `{X}` the alternative cost of the spell holds when it is cast that way: `None` for the printed cost, which
/// has the `{X}` of the card.
fn alternative_symbols(ctx: &Ctx<'_>, choices: &Choices) -> Option<u32> {
    let (What::Spell(spell), Some(way)) = (ctx.what, choices.way) else {
        return None;
    };
    way.replaces_cost()
        .then(|| ways::alternative_x(ctx.state, ctx.player, *spell, way, choices.cost_variant()))
}

/// The color "Spend only black mana on X" asks of the mana paid for X, if any: a part of the cost of an activated
/// ability, or of the required additional costs of a spell.
fn x_color(ctx: &Ctx<'_>) -> Option<mtg_core::mana::ManaSymbol> {
    match (ctx.what, ctx.ability) {
        (What::Spell(spell), _) => crate::price::spell_x_color(ctx.state.object(*spell)?.card()),
        (What::Ability(_), Some(Ability::Activated { cost, .. })) => crate::price::x_color_of(cost),
        _ => None,
    }
}

/// `mana` with X paid: X generic mana for each `{X}` of the cost, or X mana of the color the cost asks.
pub(super) fn add(ctx: &Ctx<'_>, choices: &Choices, mana: Option<ManaCost>) -> Option<ManaCost> {
    if !matches!(ctx.needs.x, Some(XCost::Mana { .. })) {
        return mana;
    }
    let symbols = per_x(ctx, choices);
    let amount = choices.x.unwrap_or(0).saturating_mul(symbols);
    Some(crate::price::with_x(
        mana.unwrap_or(ManaCost::ZERO),
        amount,
        x_color(ctx),
    ))
}

/// The largest X the player can announce, or `None` when not even X = 0 can be paid.
pub(super) fn largest(ctx: &Ctx<'_>, choices: &Choices) -> Option<u32> {
    match ctx.needs.x.as_ref()? {
        // An additional `[+N]` (Carth the Lion) leaves N more counters to remove.
        XCost::Loyalty => Some(
            ctx.state
                .object(ctx.source)?
                .permanent()?
                .counters_of(&CounterKind::Loyalty)
                .saturating_add(crate::rules::loyalty_costs_more(ctx.state, ctx.player)),
        ),
        XCost::Mana { .. } => {
            let payable = largest_payable(ctx, choices)?;
            let payable =
                super::r5523_x_cap::r5523_spell_cap(ctx).map_or(payable, |cap| cap.min(payable));
            let payable =
                super::r5523_x_cap::r6503_fixed_x(ctx).map_or(payable, |fixed| fixed.min(payable));
            Some(parts::most(ctx, choices).map_or(payable, |most| most.min(payable)))
        }
        XCost::R110Chosen { most, .. } => Some(*most),
        // "Blight X. X can't be greater than ...": the cap holds for an X that only parts of the cost count.
        XCost::Parts => {
            let most = parts::most(ctx, choices)?;
            Some(super::r5523_x_cap::r5523_spell_cap(ctx).map_or(most, |cap| cap.min(most)))
        }
    }
}

/// The largest X whose total cost the player can pay.
fn largest_payable(ctx: &Ctx<'_>, choices: &Choices) -> Option<u32> {
    let mut trial = choices.clone();
    let mut payable = |x| {
        trial.x = Some(x);
        total::of(ctx, &trial).is_some_and(|total| total::affordable(ctx, &total))
    };
    let run = largest_run(&mut payable);
    // Mana for spells of a mana value opens with the X that reaches it: a run of its own begins there.
    let opened = values_open(ctx, choices).into_iter().filter_map(|from| {
        let further = Some(from).filter(|from| run.is_none_or(|most| *from > most))?;
        largest_run(|more| payable(further.saturating_add(more))).map(|more| further + more)
    });
    opened.max().max(run)
}

/// The values of X with which the spell reaches a mana value that opens more mana to it ("only to cast a spell with mana
/// value 4 or greater", CR 202.3e), the least first; none for anything but a spell with {X} in its mana cost.
fn values_open(ctx: &Ctx<'_>, choices: &Choices) -> Vec<u32> {
    let (What::Spell(spell), Some(seat)) = (ctx.what, ctx.state.player(ctx.player)) else {
        return Vec::new();
    };
    let Some(card) = (ctx.state.object(*spell)).filter(|card| card.card().x_in_cost > 0) else {
        return Vec::new();
    };
    let trial = Choices {
        x: Some(0),
        ..choices.clone()
    };
    let Some(total) = total::of(ctx, &trial) else {
        return Vec::new();
    };
    let symbols = u32::from(card.card().x_in_cost);
    crate::spend::value_thresholds(seat.mana(), &total.sources)
        .into_iter()
        .filter_map(|value| value.checked_sub(card.mana_value()))
        .filter(|short| *short > 0)
        .map(|short| short.div_ceil(symbols))
        .collect()
}

/// The largest X that is `payable`. More X is more generic mana, so what can be paid for is a run of values from 0:
/// doubling finds an X too large and a bisection where the run ends, so no cost far beyond what the player has is ever
/// priced.
pub(super) fn largest_run(mut payable: impl FnMut(u32) -> bool) -> Option<u32> {
    if !payable(0) {
        return None;
    }
    let (mut low, mut high) = (0, 1);
    while high < MOST_X && payable(high) {
        low = high;
        high = high.saturating_mul(2).min(MOST_X);
    }
    while low < high {
        let middle = low + (high - low).div_ceil(2);
        if payable(middle) {
            low = middle;
        } else {
            high = middle - 1;
        }
    }
    Some(low)
}

#[cfg(test)]
mod tests {
    //! Goal: X is read from the card as the announcement begins (the `{X}` symbols of a spell, of the mana of an activated ability and the `-X` of a loyalty ability, nothing from a cost without one), and the most X offered is the most the total cost allows, for every number of `{X}`, of lands and of other symbols, and nothing is announced when not even X = 0 can be paid.
    use std::sync::Arc;

    use mtg_cards::CardDefinition;
    use mtg_core::card::CardType;
    use mtg_core::color::Color;
    use mtg_core::ids::PlayerId;
    use rstest::rstest;

    use super::*;
    use crate::abilities::{AbilityRef, AbilitySource};
    use crate::announce::{Needs, Pending, announce};
    use crate::decision::Decision;
    use crate::fixtures::state;
    use crate::zones::Zone;

    const SEAT: PlayerId = PlayerId(0);

    fn forest() -> Arc<CardDefinition> {
        Arc::new(CardDefinition::basic_land(Some(Color::Green)))
    }

    fn spell(cost: &str, x: u8) -> Arc<CardDefinition> {
        Arc::new(
            CardDefinition::new("Spell")
                .with_type(CardType::Instant)
                .with_mana_cost(ManaCost::parse(cost).unwrap())
                .with_x_in_cost(x),
        )
    }

    fn rules(json: &str) -> Ability {
        serde_json::from_str(json).unwrap()
    }

    #[rstest]
    #[case::no_x(0, None)]
    #[case::one(1, Some(XCost::Mana { symbols: 1 }))]
    #[case::two(2, Some(XCost::Mana { symbols: 2 }))]
    fn a_spell_asks_for_the_x_symbols_of_its_cost(#[case] x: u8, #[case] expected: Option<XCost>) {
        let game = state(vec![vec![spell("{G}", x)], vec![]], vec![vec![], vec![]]);
        let card = game.zone(Zone::Hand(SEAT))[0];
        assert_eq!(
            XCost::of(&game, PlayerId(0), &What::Spell(card), None),
            expected
        );
    }

    #[rstest]
    #[case::life(r#"[{"PayLife":"X"}]"#, 0, Some(XCost::Parts))]
    #[case::sacrifice(
        r#"[{"Sacrifice":{"filter":[{"Type":"Creature"}],"count":"X"}}]"#,
        0,
        Some(XCost::Parts)
    )]
    #[case::discard(r#"[{"Discard":{"count":"X"}}]"#, 0, Some(XCost::Parts))]
    #[case::exile(
        r#"[{"ExileFromGraveyard":{"filter":[],"count":"X"}}]"#,
        0,
        Some(XCost::Parts)
    )]
    #[case::with_x_mana_it_is_the_mana_that_asks(
        r#"[{"ExileFromGraveyard":{"filter":[],"count":"X"}}]"#,
        1,
        Some(XCost::Mana { symbols: 1 })
    )]
    #[case::a_fixed_part(r#"[{"PayLife":3}]"#, 0, None)]
    fn a_spell_asks_for_the_x_of_a_required_additional_cost(
        #[case] cost: &str,
        #[case] symbols: u8,
        #[case] expected: Option<XCost>,
    ) {
        let rule = rules(&format!(
            r#"{{"AdditionalCost":{{"cost":{cost},"required":true}}}}"#
        ));
        let card = Arc::new(
            CardDefinition::new("Spell")
                .with_type(CardType::Instant)
                .with_mana_cost(ManaCost::parse("{G}").unwrap())
                .with_x_in_cost(symbols)
                .with_rules(rule),
        );
        let game = state(vec![vec![card], vec![]], vec![vec![], vec![]]);
        let spell = game.zone(Zone::Hand(SEAT))[0];
        assert_eq!(
            XCost::of(&game, PlayerId(0), &What::Spell(spell), None),
            expected
        );
    }

    #[test]
    fn an_optional_additional_cost_that_counts_x_asks_nothing() {
        let rule = rules(r#"{"AdditionalCost":{"cost":[{"PayLife":"X"}],"required":false}}"#);
        let card = Arc::new(
            CardDefinition::new("Spell")
                .with_type(CardType::Instant)
                .with_mana_cost(ManaCost::parse("{G}").unwrap())
                .with_rules(rule),
        );
        let game = state(vec![vec![card], vec![]], vec![vec![], vec![]]);
        let spell = game.zone(Zone::Hand(SEAT))[0];
        assert_eq!(
            XCost::of(&game, PlayerId(0), &What::Spell(spell), None),
            None
        );
    }

    #[rstest]
    #[case::mana_without_x(r#"{"Activated":{"cost":"{1}{G}","effects":[{"Draw":{}}]}}"#, None)]
    #[case::a_tap(r#"{"Activated":{"cost":["Tap"],"effects":[{"Draw":{}}]}}"#, None)]
    #[case::x(
        r#"{"Activated":{"cost":"{X}","effects":[{"Draw":{}}]}}"#,
        Some(XCost::Mana { symbols: 1 })
    )]
    #[case::x_and_a_tap(
        r#"{"Activated":{"cost":[{"Mana":"{X}{G}"},"Tap"],"effects":[{"Draw":{}}]}}"#,
        Some(XCost::Mana { symbols: 1 })
    )]
    #[case::two_x(
        r#"{"Activated":{"cost":"{X}{X}","effects":[{"Draw":{}}]}}"#,
        Some(XCost::Mana { symbols: 2 })
    )]
    #[case::x_in_two_mana_parts(
        r#"{"Activated":{"cost":[{"Mana":"{X}"},{"Mana":"{X}{1}"}],"effects":[{"Draw":{}}]}}"#,
        Some(XCost::Mana { symbols: 2 })
    )]
    #[case::x_and_a_counted_part(
        r#"{"Activated":{"cost":[{"Mana":"{X}"},{"PayLife":{"Counters":{"on":"This","counter":"charge"}}}],"effects":[{"Draw":{}}]}}"#,
        Some(XCost::Mana { symbols: 1 })
    )]
    #[case::x_life_and_a_counted_part(
        r#"{"Activated":{"cost":[{"PayLife":"X"},{"PayEnergy":{"Counters":{"on":"This","counter":"charge"}}}],"effects":[{"Draw":{}}]}}"#,
        Some(XCost::Parts)
    )]
    #[case::minus_x(
        r#"{"Loyalty":{"cost":"MinusX","effects":[{"Draw":{}}]}}"#,
        Some(XCost::Loyalty)
    )]
    #[case::minus_three(r#"{"Loyalty":{"cost":{"Minus":3},"effects":[{"Draw":{}}]}}"#, None)]
    #[case::a_spell_ability(r#"{"Spell":{"effects":[{"Draw":{}}]}}"#, None)]
    fn an_ability_asks_for_the_x_of_its_cost(#[case] json: &str, #[case] expected: Option<XCost>) {
        let game = state(vec![vec![], vec![]], vec![vec![forest()], vec![]]);
        let object = game.zone(Zone::Battlefield)[0];
        let what = What::Ability(AbilityRef {
            object,
            ability: 0,
            source: AbilitySource::Printed,
        });
        assert_eq!(
            XCost::of(&game, PlayerId(0), &what, Some(&rules(json))),
            expected
        );
    }

    /// What the cast of `cost` with `x` symbols of `{X}` and `lands` Forests asks first: the most X offered, or `None`
    /// when no number is asked or the cast is rewound.
    fn most(cost: &str, x: u8, lands: usize) -> Option<u32> {
        x_asked(cost, x, lands).and_then(|options| options.max)
    }

    /// The number decision the cast of `cost` with `x` symbols of `{X}` and `lands` Forests asks first, if any.
    fn x_asked(cost: &str, x: u8, lands: usize) -> Option<NumberOptions> {
        let game = state(
            vec![vec![spell(cost, x)], vec![]],
            vec![vec![forest(); lands], vec![]],
        );
        let card = game.zone(Zone::Hand(SEAT))[0];
        let needs = Needs {
            ways: Vec::new(),
            optional: Vec::new(),
            x: XCost::of(&game, PlayerId(0), &What::Spell(card), None),
            price: None,
            modes: None,
            splice: Vec::new(),
            r110_sacrifices: Vec::new(),
        };
        let mut pending = Pending::needing(SEAT, What::Spell(card), needs);
        match announce(&game, &mut pending) {
            Next::Ask(Decision {
                kind: DecisionKind::ChooseNumber(options),
                ..
            }) => Some(options),
            _ => None,
        }
    }

    #[rstest]
    #[case::one_x_and_a_colour("{G}", 1, 5, "{G}", 1)]
    #[case::one_x_alone("", 1, 3, "", 1)]
    #[case::two_x_and_generic("{2}{G}", 2, 7, "{2}{G}", 2)]
    #[case::three_x("", 3, 8, "", 3)]
    fn the_number_for_x_carries_the_cost_at_zero_and_the_mana_per_x(
        #[case] cost: &str,
        #[case] x: u8,
        #[case] lands: usize,
        #[case] at_zero: &str,
        #[case] per_x: u32,
    ) {
        let options = x_asked(cost, x, lands).expect("X is asked");
        let expected = ManaCost::parse(at_zero).expect("a cost");
        assert_eq!(
            options.cost.map(|c| c.mana_value()),
            Some(expected.mana_value())
        );
        assert_eq!(options.per_x, per_x);
    }

    #[rstest]
    #[case::one_x_and_a_colour("{G}", 1, 5, Some(4))]
    #[case::one_x_alone("", 1, 3, Some(3))]
    #[case::a_hybrid_beside_x("{G/W}", 1, 4, Some(3))]
    #[case::two_x_and_a_colour("{G}", 2, 5, Some(2))]
    #[case::two_x_and_generic("{2}{G}", 2, 7, Some(2))]
    #[case::three_x("", 3, 8, Some(2))]
    #[case::only_the_rest_can_be_paid("{G}", 1, 1, Some(0))]
    #[case::two_x_and_only_the_rest("{G}", 2, 2, Some(0))]
    #[case::too_little_for_the_rest("{2}{G}", 1, 2, None)]
    fn the_most_x_is_what_is_left_after_the_rest_of_the_cost(
        #[case] cost: &str,
        #[case] x: u8,
        #[case] lands: usize,
        #[case] expected: Option<u32>,
    ) {
        assert_eq!(most(cost, x, lands), expected);
    }

    #[test]
    fn a_cast_whose_rest_cannot_be_paid_is_rewound() {
        // {X}{2}{G} with two Forests: not even X = 0 is payable, so there is nothing to announce.
        let game = state(
            vec![vec![spell("{2}{G}", 1)], vec![]],
            vec![vec![forest(); 2], vec![]],
        );
        let card = game.zone(Zone::Hand(SEAT))[0];
        let needs = Needs {
            ways: Vec::new(),
            optional: Vec::new(),
            x: Some(XCost::Mana { symbols: 1 }),
            price: None,
            modes: None,
            splice: Vec::new(),
            r110_sacrifices: Vec::new(),
        };
        let mut pending = Pending::needing(SEAT, What::Spell(card), needs);
        assert!(matches!(announce(&game, &mut pending), Next::Drop));
    }

    /// What the announcement does with X for a spell whose target is a creature with a mana value compared to X.
    #[derive(Debug, PartialEq, Eq)]
    enum Asked {
        /// A number between the bounds, less the numbers excepted.
        Number(u32, u32, Vec<u32>),
        /// X is the one value left and the targets are asked.
        Settled(u32),
        /// No value of X leaves a target: the cast is rewound.
        Rewound,
    }

    fn creature_costing(cost: &str) -> Arc<CardDefinition> {
        let card = CardDefinition::new(format!("Creature {cost}"))
            .with_type(CardType::Creature)
            .with_power_toughness(1, 1);
        Arc::new(if cost.is_empty() {
            card
        } else {
            card.with_mana_cost(ManaCost::parse(cost).unwrap())
        })
    }

    /// The announcement of `{X}` for "destroy target creature with mana value `op` X" against creatures costing
    /// `costs` (an empty cost has mana value 0) when the player has `lands` Forests.
    fn asked(op: &str, costs: &[&str], lands: usize) -> Asked {
        let json = r#"{"Spell":{"targets":[{"what":{"Object":[{"Type":"Creature"},{"Compare":{"stat":"ManaValue","op":"OP","to":"X"}}]}}],"effects":[{"Destroy":{"what":{"Target":0},"regenerate":false}}]}}"#
            .replace("OP", op);
        let destroyer = Arc::new(
            CardDefinition::new("Destroyer")
                .with_type(CardType::Instant)
                .with_x_in_cost(1)
                .with_rules(rules(&json)),
        );
        let game = state(
            vec![vec![destroyer], vec![]],
            vec![
                vec![forest(); lands],
                costs.iter().map(|cost| creature_costing(cost)).collect(),
            ],
        );
        let card = game.zone(Zone::Hand(SEAT))[0];
        let needs = Needs {
            ways: Vec::new(),
            optional: Vec::new(),
            x: XCost::of(&game, PlayerId(0), &What::Spell(card), None),
            price: None,
            modes: None,
            splice: Vec::new(),
            r110_sacrifices: Vec::new(),
        };
        let mut pending = Pending::needing(SEAT, What::Spell(card), needs);
        match announce(&game, &mut pending) {
            Next::Ask(Decision {
                kind: DecisionKind::ChooseNumber(options),
                ..
            }) => Asked::Number(options.min, options.max.unwrap(), options.except),
            Next::Ask(Decision {
                kind: DecisionKind::ChooseTargets(_),
                ..
            }) => Asked::Settled(pending.choices.x.unwrap()),
            Next::Drop => Asked::Rewound,
            _ => panic!("the announcement asked something else"),
        }
    }

    #[rstest]
    #[case::the_values_that_have_a_target("Eq", &["{1}", "{2}", "{4}"], 5, Asked::Number(1, 4, vec![3]))]
    #[case::far_apart("Eq", &["{1}", "{1}", "{6}"], 7, Asked::Number(1, 6, vec![2, 3, 4, 5]))]
    #[case::nothing_among_them("Eq", &["", "{2}"], 3, Asked::Number(0, 2, vec![1]))]
    #[case::one_value_is_no_question("Eq", &["{2}", "{2}"], 4, Asked::Settled(2))]
    #[case::the_most_that_can_be_paid("Eq", &["{5}"], 5, Asked::Settled(5))]
    #[case::a_value_that_cannot_be_paid_is_not_offered("Eq", &["{1}", "{6}"], 4, Asked::Settled(1))]
    #[case::only_nothing("Eq", &[""], 3, Asked::Settled(0))]
    #[case::no_value_has_a_target("Eq", &["{5}"], 4, Asked::Rewound)]
    #[case::no_creature_at_all("Eq", &[], 3, Asked::Rewound)]
    #[case::x_or_less_from_the_least("Le", &["{3}", "{4}"], 5, Asked::Number(3, 5, vec![]))]
    #[case::x_or_less_that_cannot_be_paid("Le", &["{4}"], 3, Asked::Rewound)]
    #[case::x_or_less_with_a_free_creature("Le", &["", "{4}"], 3, Asked::Number(0, 3, vec![]))]
    fn only_the_values_of_x_with_a_legal_target_are_offered(
        #[case] op: &str,
        #[case] creatures: &[&str],
        #[case] lands: usize,
        #[case] expected: Asked,
    ) {
        assert_eq!(asked(op, creatures, lands), expected);
    }
}
