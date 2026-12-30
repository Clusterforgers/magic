//! Which activated abilities move cards to or from a library: they are no mana abilities whatever mana they add
//! (CR 605.1a).

use crate::cost::{Cost, CostItem};
use crate::effect::{Destination, Effect};
use crate::refs::ZoneKind;

/// Whether paying `cost` or following `effects` moves cards to or from a library; what a delayed or reflexive trigger does
/// is that trigger's own.
pub(crate) fn moves_library_cards(cost: &Cost, effects: &[Effect]) -> bool {
    cost.0.iter().any(cost_moves) || effects.iter().any(effect_moves)
}

/// Whether paying the item takes a card from a library or puts one there.
const fn cost_moves(item: &CostItem) -> bool {
    matches!(
        item,
        CostItem::Mill(_)
            | CostItem::Draw(_)
            | CostItem::ExileTop(_)
            | CostItem::R110ControllerDraws(_)
            | CostItem::ToLibrary { .. }
            | CostItem::R113BottomFromOneGraveyard { .. }
    )
}

/// Whether the effect, or one inside it, takes a card from a library or puts one there.
fn effect_moves(effect: &Effect) -> bool {
    match effect {
        Effect::Draw { .. }
        | Effect::Mill { .. }
        | Effect::ExileTop { .. }
        | Effect::ExileUntil { .. }
        | Effect::PutBeneathTop { .. }
        | Effect::Move {
            to: Destination::Library { .. },
            ..
        }
        | Effect::Search {
            zone: ZoneKind::Library,
            ..
        }
        | Effect::Seek { .. }
        | Effect::Explore { .. }
        | Effect::Connive { .. } => true,
        Effect::Manifest { cards, .. } => cards.is_none(),
        Effect::May { effects, .. } | Effect::Together { effects } => {
            effects.iter().any(effect_moves)
        }
        Effect::If {
            then, otherwise, ..
        } => then.iter().chain(otherwise).any(effect_moves),
        _ => false,
    }
}
