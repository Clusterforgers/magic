//! The permission a land is played through when several that are used up cover it: its player says which one they use, as
//! the caster of a spell does (`clw_through`). One whose uses are not counted is taken unasked, as is the only one, and
//! permissions called the same are used up one after the other. The choice is kept in `Event::LandPlayed`.

use mtg_core::ids::{ObjectId, PlayerId};

use super::{Done, Next, Phase};
use crate::choose::{ChoiceOption, OptionOptions};
use crate::decision::{Decision, DecisionKind};
use crate::rules::PlayedAs;
use crate::state::GameState;

/// The permissions of different names the play of `land` as this face may use up, each with its number.
fn permissions(
    state: &GameState,
    player: PlayerId,
    land: ObjectId,
    face: Option<u8>,
) -> Vec<(usize, String)> {
    let Some(card) = state.object(land) else {
        return Vec::new();
    };
    let kind = PlayedAs::Land(face);
    let found = crate::rules::clw_permissions(state, player, land, card.zone(), kind);
    let mut names: Vec<(usize, String)> = Vec::new();
    for (at, name) in found.into_iter().enumerate() {
        if names.iter().all(|(_, other)| *other != name) {
            names.push((at, name));
        }
    }
    names
}

/// Whether the player of the land has to say which permission they use.
pub(crate) fn asks(state: &GameState, player: PlayerId, land: ObjectId, face: Option<u8>) -> bool {
    permissions(state, player, land, face).len() > 1
}

/// Asks for the permission with `ChooseOption`; the land is played once it is known.
pub(super) fn next(
    state: &GameState,
    player: PlayerId,
    land: ObjectId,
    face: Option<u8>,
    done: &mut Done,
) -> Next {
    let names = permissions(state, player, land, face);
    if let Some(picked) = done.r110_picked {
        let through = names.get(picked).and_then(|(at, _)| u8::try_from(*at).ok());
        return Next::Commit(crate::stack::land_played(
            state,
            player,
            land,
            (face, through),
        ));
    }
    if names.len() < 2 {
        return Next::Drop;
    }
    done.asked = Some(Phase::Parts);
    Next::Ask(Decision {
        player,
        kind: DecisionKind::ChooseOption(OptionOptions {
            barred: Vec::new(),
            source: land,
            options: (names.into_iter())
                .map(|(_, name)| ChoiceOption::Label(name))
                .collect(),
            text: "Choose which permission to play it with.".to_owned(),
            can_cancel: true,
        }),
    })
}
