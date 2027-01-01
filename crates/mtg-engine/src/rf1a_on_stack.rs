//! The spell being cast, as it is on the stack: its card is there before its cost is worked out (CR 601.2a, 601.2f), so what
//! static abilities make of spells and what the permission it is cast through says of it count ("permanent spells you
//! control are enchantments in addition to their other types" with "Enchantment spells you cast cost {1} less").

use mtg_cards::modify::CastRider;
use mtg_core::ids::{ObjectId, PlayerId};

use crate::characteristics::{Characteristics, characteristics};
use crate::state::GameState;
use crate::zones::{Placement, Zone};

/// The subtypes the permission `player` casts `spell` through gives the spell ("it's a Vampire in addition to its other
/// types").
fn ridden(state: &GameState, player: PlayerId, spell: ObjectId, from: Zone) -> Vec<CastRider> {
    let also = |rider: &CastRider| matches!(rider, CastRider::AlsoSubtype(_));
    if !crate::rules::cast_permissions(state)
        .iter()
        .any(|cast| cast.riders.iter().any(also))
    {
        return Vec::new();
    }
    let kind = (crate::rules::PlayedAs::Spell(None), None);
    let mut riders = crate::rules::r401_cast_riders(state, player, spell, from, kind);
    riders.retain(also);
    riders
}

/// The characteristics of the card `spell` as the spell `player` casts; `None` when they are those of the card where it
/// is. The game is copied only while something in play changes spells on the stack.
pub(crate) fn as_spell(
    state: &GameState,
    player: PlayerId,
    spell: ObjectId,
) -> Option<Characteristics> {
    let from = state.object(spell)?.zone();
    if from == Zone::Stack {
        return None;
    }
    let riders = ridden(state, player, spell, from);
    let changed = state.possible.mp6_changes && crate::layers::changes_spells(state);
    if !changed && riders.is_empty() {
        return None;
    }
    let mut view = state.clone();
    view.zones.remove(from, spell);
    view.zones.insert(Zone::Stack, spell, Placement::Top);
    let object = view.objects.get_mut(&spell)?;
    object.zone = Zone::Stack;
    object.controller = player;
    view.layers.reset();
    let mut chars = characteristics(&view, spell)?;
    for rider in riders {
        if let CastRider::AlsoSubtype(subtype) = rider
            && !chars.subtypes.contains(&subtype)
        {
            chars.subtypes.push(subtype);
        }
    }
    Some(chars)
}
