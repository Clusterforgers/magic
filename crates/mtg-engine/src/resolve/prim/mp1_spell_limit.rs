//! What a spell cast during a resolution may be (CR 608.2g): "a spell with mana value 2 or less" is a limit on the spell
//! and not on the card, so it is judged for each face the card may be cast as (CR 709.3a, 712.8a, 715.3b): Tibalt is not
//! cast through Valki, and the Adventure of a creature card is an instant or sorcery spell.

use mtg_cards::refs::Selector;
use mtg_cards::value::Amount;
use mtg_core::ids::ObjectId;

use crate::faces;
use crate::object::GameObject;
use crate::resolve::{Cx, ResolveError};

/// What the spell may be.
#[derive(Debug, Clone, Copy)]
pub(super) struct Limit<'a> {
    /// What it is.
    pub(super) spell: Option<&'a Selector>,
    /// The most mana value it has, as the effect counts it.
    pub(super) at_most: Option<&'a Amount>,
    /// The card is cast transformed: only its back face is asked about.
    pub(super) transformed: bool,
}

/// The faces of `card` that are a spell within the limit; `None` when nothing limits it.
pub(super) fn faces_within(
    cx: &Cx<'_>,
    card: &GameObject,
    limit: Limit<'_>,
) -> Result<Option<Vec<Option<u8>>>, ResolveError> {
    if limit.spell.is_none() && limit.at_most.is_none() {
        return Ok(None);
    }
    let most = limit
        .at_most
        .map(|amount| cx.scope.amount(amount))
        .transpose()?;
    let tried = if limit.transformed {
        vec![Some(1)]
    } else {
        faces::candidates(cx.state(), card.id())
    };
    let mut within = Vec::new();
    for face in tried {
        let fits = most.is_none_or(|most| value_as(cx, card.id(), face) <= most);
        if fits && is_a(cx, card, face, limit.spell)? {
            within.push(face);
        }
    }
    Ok(Some(within))
}

/// The mana value of the spell `card` is when cast as `face`.
pub(super) fn value_as(cx: &Cx<'_>, card: ObjectId, face: Option<u8>) -> i64 {
    cx.state()
        .with_face(card, face)
        .object(card)
        .map_or(0, |spell| i64::from(spell.mana_value()))
}

/// Whether the card cast as `face` is a spell the selector describes.
fn is_a(
    cx: &Cx<'_>,
    card: &GameObject,
    face: Option<u8>,
    spell: Option<&Selector>,
) -> Result<bool, ResolveError> {
    let Some(spell) = spell else {
        return Ok(true);
    };
    let view = cx.state().with_face(card.id(), face);
    let mut scope = cx.scope.clone();
    scope.state = &view;
    scope.selects(spell, card.reference())
}
