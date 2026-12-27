//! A spell whose targets have a legal choice only once an optional cost is paid ("Destroy target creature. If this spell
//! was kicked, destroy target permanent instead"): it is cast with that cost paid, and not without (CR 601.2b, 601.2c).

use mtg_core::ids::{ObjectId, PlayerId};
use mtg_core::mana::ManaCost;

use super::optional::{Optional, optional_costs_of};
use crate::choose::options_for;
use crate::keywords::{OptionalKind, gift};
use crate::price::Price;
use crate::resolve::spell_ability;
use crate::state::GameState;
use mtg_cards::value::CastWay;

/// Whether every target of the card `id`, whose text is not modal, has a legal choice with the optional costs `paid`.
fn met(
    state: &GameState,
    player: PlayerId,
    id: ObjectId,
    way: Option<CastWay>,
    paid: &[usize],
) -> bool {
    let Some((_, rules)) = spell_ability(state, id) else {
        return false;
    };
    let by = crate::choose::r118_kind_of(Some(&rules));
    crate::choose::modal_of(&rules).is_none()
        && rules.targets().iter().enumerate().all(|(index, spec)| {
            options_for(
                state, id, player, index, spec, false, None, None, None, paid, way, None, by,
            )
            .is_some()
        })
}

/// Whether paying one optional cost of the card `id` gives its targets a legal choice, `pays` telling whether the mana
/// the cost adds can be paid with the rest.
pub(crate) fn met_once_paid(
    state: &GameState,
    player: PlayerId,
    id: ObjectId,
    way: Option<CastWay>,
    pays: impl Fn(&ManaCost) -> bool,
) -> bool {
    let gives = |cost: &Optional| {
        cost.parts.is_empty()
            || Price::casting(cost.parts.clone())
                .claimed(state, player, id)
                .is_some()
    };
    let costs = optional_costs_of(state, id);
    costs
        .iter()
        .enumerate()
        .filter(|(_, cost)| cost.offerable && !cost.repeatable && cost.x == 0)
        .any(|(index, cost)| {
            let open = if cost.kind == OptionalKind::Gift {
                state
                    .turn_order_from(player)
                    .into_iter()
                    .filter(|other| state.is_opponent(player, *other))
                    .any(|other| met(state, player, id, way, &[gift::promise(other)]))
            } else {
                met(state, player, id, way, &[index])
            };
            open && gives(cost) && pays(&cost.mana)
        })
}
