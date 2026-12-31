//! "X is the number of artifact and/or creature cards in an opponent's graveyard as you cast this spell" and "{X}, {T}: ...
//! X is the number of cards in an opponent's hand" (`CostItem::R121XIsPerOpponent`, CR 107.3c, 601.2b, 602.2b): the
//! player picks the opponent as X is fixed, so the X offered is one of the counts of the opponents, and no other value.

use mtg_cards::ability::Ability;
use mtg_cards::cost::{Cost, CostItem};
use mtg_cards::refs::{Pred, Selector, ZoneKind};
use mtg_core::ids::{ObjectId, PlayerId};

use super::{Ctx, What};
use crate::object::GameObject;
use crate::resolve::Scope;
use crate::state::GameState;
use crate::zones::Zone;

/// The values X may take for the spell `spell`: one for each opponent of the caster ([`counts_of`]); `None` for a spell
/// without such a cost.
pub(super) fn r121_x_per_opponent(
    state: &GameState,
    caster: PlayerId,
    spell: ObjectId,
) -> Option<Vec<u32>> {
    let object = state.object(spell)?;
    crate::ability_reader::printed_rules(object.card()).find_map(|rule| match &**rule {
        Ability::AdditionalCost {
            cost,
            required: true,
            ..
        } => counts_of(state, caster, object, cost),
        _ => None,
    })
}

/// The values the X of `cost` may take: for each opponent of the player still in the game, the number of cards its
/// selector names in the hand of that opponent when it names the hand, else in their graveyard, sorted and each once;
/// `None` for a cost that counts no opponent.
pub(crate) fn counts_of(
    state: &GameState,
    player: PlayerId,
    source: &GameObject,
    cost: &Cost,
) -> Option<Vec<u32>> {
    let mut selector = cost.0.iter().find_map(|item| match item {
        CostItem::R121XIsPerOpponent(filter) => Some(filter.0.clone()),
        _ => None,
    })?;
    let hand = selector.contains(&Pred::In(ZoneKind::Hand));
    if !hand {
        selector.push(Pred::In(ZoneKind::Graveyard));
    }
    let scope = Scope::announcing(state, player, source.reference());
    let found = scope.matching(&Selector(selector)).ok()?;
    let mut counts: Vec<u32> = state
        .turn_order_from(player)
        .into_iter()
        .filter(|other| state.is_alive(*other) && state.is_opponent(player, *other))
        .map(|other| {
            let zone = if hand {
                Zone::Hand(other)
            } else {
                Zone::Graveyard(other)
            };
            let held = found
                .iter()
                .filter(|named| {
                    state
                        .object(named.id)
                        .is_some_and(|card| card.zone() == zone)
                })
                .count();
            u32::try_from(held).unwrap_or(u32::MAX)
        })
        .collect();
    counts.sort_unstable();
    counts.dedup();
    Some(counts)
}

/// The least X of [`counts_of`], 0 for a cost that counts no opponent.
pub(crate) fn least_count(
    state: &GameState,
    player: PlayerId,
    source: &GameObject,
    cost: &Cost,
) -> u32 {
    counts_of(state, player, source, cost)
        .and_then(|counts| counts.first().copied())
        .unwrap_or(0)
}

/// Excepts from the values `min..=max` offered for X every value that is no opponent's count; false when none of them
/// is one, so the spell cannot be cast nor the ability activated. Any X is kept without such a cost.
pub(super) fn r121_except_others(
    ctx: &Ctx<'_>,
    (min, max): (u32, u32),
    except: &mut Vec<u32>,
) -> bool {
    let allowed = match (ctx.what, ctx.ability) {
        (What::Spell(spell), _) => r121_x_per_opponent(ctx.state, ctx.player, *spell),
        (What::Ability(_), Some(Ability::Activated { cost, .. })) => ctx
            .state
            .object(ctx.source)
            .and_then(|source| counts_of(ctx.state, ctx.player, source, cost)),
        _ => None,
    };
    let Some(allowed) = allowed else {
        return true;
    };
    if !(min..=max).any(|x| allowed.contains(&x)) {
        return false;
    }
    except.extend((min..=max).filter(|x| !allowed.contains(x)));
    true
}
