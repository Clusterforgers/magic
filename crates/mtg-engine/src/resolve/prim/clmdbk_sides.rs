//! The sides an effect that lets a player play a card as it resolves lets them choose between: the spells a modal
//! double-faced card can be cast as and the lands on it (CR 712.12: "play" opens every side the effect allows, "cast" no
//! land). A card with one side open is asked about by the name of that side.

use mtg_cards::effect::Effect;
use mtg_core::ids::{ObjectId, PlayerId};

use super::cast_from_zone::{granted, performed};
use crate::choose::{Choice, OptionOptions};
use crate::decision::{Decision, DecisionKind};
use crate::object::{GameObject, ObjectKind};
use crate::priority::may_play_land_while_resolving;
use crate::resolve::{Cast, Cx, Next, ResolveError, Run};
use crate::state::GameState;
use crate::{faces, prohibit};

/// One side of a card that can be played now (`None` is the front).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Side {
    /// Cast as the spell of this face.
    Spell(Option<u8>),
    /// Played as the land of this face.
    Land(Option<u8>),
}

impl Side {
    const fn face(self) -> Option<u8> {
        match self {
            Side::Spell(face) | Side::Land(face) => face,
        }
    }
}

/// Whether `effect` plays the card and the card has a land among several faces, so that its sides are judged apart.
pub(super) fn has_land_side(state: &GameState, effect: &Effect, card: &GameObject) -> bool {
    matches!(effect, Effect::CastFromZone { play: true, .. })
        && card.kind() == ObjectKind::Card
        && !faces::land_faces(state, card.id()).is_empty()
}

/// The sides of `card` that `player` can play now by `effect`: the spells it grants, and the lands while a land play is
/// open to them (CR 305.3).
fn sides(
    cx: &Cx<'_>,
    effect: &Effect,
    player: PlayerId,
    card: &GameObject,
) -> Result<Vec<Side>, ResolveError> {
    let state = cx.state();
    let id = card.id();
    let lands = faces::land_faces(state, id);
    let mut open = Vec::new();
    if let Some(granted) = granted(cx, effect, card)? {
        open.extend(
            faces::grantable_faces(state, player, id, &granted)
                .into_iter()
                .filter(|face| !lands.contains(face))
                .map(Side::Spell),
        );
    }
    if card.zone() != crate::zones::Zone::Battlefield
        && may_play_land_while_resolving(state, player)
    {
        open.extend(
            lands
                .into_iter()
                .filter(|face| {
                    let view = state.with_face(id, *face);
                    !prohibit::forbidden(&view, prohibit::Doing::PlayLandCard { player, card: id })
                })
                .map(Side::Land),
        );
    }
    Ok(open)
}

/// Whether any side of `card` can be played now.
pub(super) fn any_open(cx: &Cx<'_>, effect: &Effect, player: PlayerId, card: &GameObject) -> bool {
    sides(cx, effect, player, card).is_ok_and(|open| !open.is_empty())
}

/// The name the question gives `card`: that of its one open side, else both of them.
pub(super) fn name(
    cx: &Cx<'_>,
    effect: &Effect,
    player: PlayerId,
    card: &GameObject,
) -> Result<String, ResolveError> {
    let names: Vec<String> = sides(cx, effect, player, card)?
        .into_iter()
        .map(|side| faces::describe(cx.state(), card.id(), side.face()).0)
        .collect();
    Ok(names.join(" or "))
}

/// The play of `card`, which the player said yes to or picked, as the one side open or the one `answered` names; the
/// question which side where several are.
pub(super) fn play(
    cx: &Cx<'_>,
    effect: &Effect,
    player: PlayerId,
    card: ObjectId,
    answered: Option<&Choice>,
) -> Result<Run, ResolveError> {
    let state = cx.state();
    let gone = || ResolveError::Invalid("a side of a card that is gone was played".to_owned());
    let card = state.object(card).ok_or_else(gone)?;
    let open = sides(cx, effect, player, card)?;
    let side = match (open.as_slice(), answered) {
        ([only], None) => *only,
        (several, Some(Choice::Option(at))) => *several.get(*at).ok_or_else(gone)?,
        ([], _) | (_, Some(_)) => return Err(gone()),
        (several, None) => {
            return Ok(Run::Ask(Decision {
                player,
                kind: DecisionKind::ChooseOption(OptionOptions {
                    source: card.id(),
                    options: several
                        .iter()
                        .map(|side| {
                            crate::announce::barred::face_label(state, card.id(), side.face())
                        })
                        .collect(),
                    barred: Vec::new(),
                    text: "Choose which side to play.".to_owned(),
                    can_cancel: false,
                }),
            }));
        }
    };
    match side {
        Side::Land(face) => Ok(Run::Done {
            events: crate::stack::land_played(state, player, card.id(), (face, None)),
            bound: vec![performed(cx, true)],
            snapshots: Vec::new(),
            next: Next::Sibling,
        }),
        Side::Spell(face) => {
            let granted = granted(cx, effect, card)?.ok_or_else(gone)?;
            Ok(Run::Cast(Cast {
                player,
                card: card.id(),
                free: granted.free,
                way: granted.way,
                transformed: granted.transformed,
                rather: granted.rather,
                additional: granted.additional,
                spend_as: granted.spend_as,
                faces: Some(vec![face]),
            }))
        }
    }
}
