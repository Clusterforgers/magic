//! What a spell cast during a resolution may be (CR 608.2g): "a spell with mana value 2 or less" is a limit on the spell
//! and not on the card, so it is judged for each face the card may be cast as (CR 709.3a, 712.8a, 715.3b): Tibalt is not
//! cast through Valki, the Adventure of a creature card is an instant or sorcery spell, and a prototyped spell has the mana
//! value and color of its prototype (CR 718.3b).

use mtg_cards::refs::Selector;
use mtg_cards::value::{Amount, CastWay};
use mtg_core::ids::ObjectId;

use crate::announce::Granted;
use crate::faces;
use crate::object::{GameObject, prototype_form};
use crate::resolve::{Cx, ResolveError};
use crate::state::GameState;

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

/// The faces of `card` that are a spell within the limit, its prototyped spell among them; `None` when nothing limits it.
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
        forms(cx.state(), card)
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

/// The spells `card` may be cast as: its faces, and the prototyped spell of a card with prototype.
pub(super) fn forms(state: &GameState, card: &GameObject) -> Vec<Option<u8>> {
    let mut forms = faces::candidates(state, card.id());
    if prototype_form(card.card()).is_some() {
        forms.push(Granted::PROTOTYPE);
    }
    forms
}

/// `judge` of the state with `card` as the spell it is when cast as `form`.
fn seen_as<T>(
    state: &GameState,
    card: ObjectId,
    form: Option<u8>,
    judge: impl FnOnce(&GameState) -> T,
) -> T {
    if form == Granted::PROTOTYPE
        && let Some(view) = crate::ways::as_cast(state, card, Some(CastWay::Prototype))
    {
        judge(&view)
    } else {
        judge(&state.with_face(card, form))
    }
}

/// The mana value of the spell `card` is when cast as `form`.
pub(super) fn value_as(cx: &Cx<'_>, card: ObjectId, form: Option<u8>) -> i64 {
    seen_as(cx.state(), card, form, |view| {
        view.object(card)
            .map_or(0, |spell| i64::from(spell.mana_value()))
    })
}

/// Whether the card cast as `form` is a spell the selector describes.
fn is_a(
    cx: &Cx<'_>,
    card: &GameObject,
    form: Option<u8>,
    spell: Option<&Selector>,
) -> Result<bool, ResolveError> {
    let Some(spell) = spell else {
        return Ok(true);
    };
    seen_as(cx.state(), card.id(), form, |view| {
        let mut scope = cx.scope.clone();
        scope.state = view;
        scope.selects(spell, card.reference())
    })
}
