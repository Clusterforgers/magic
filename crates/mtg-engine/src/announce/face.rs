//! The face a spell is cast as (CR 601.2a): the half of a split card, the Adventure or the back face of a modal
//! double-faced card. The rules move the card to the stack before anything else is announced, so this comes first;
//! every later step reads the card as that face (`GameState::with_face`).
//!
//! The faces that can be cast now are tried one at a time (`faces`); the player picks with `ChooseOption` over their
//! names and costs, the faces that cannot be cast now beside them, barred. With one face to cast there is nothing to ask. The face is kept in `Choices.face`.

use mtg_core::ids::{ObjectId, PlayerId};

use super::{Done, Granted, Next};
use crate::choose::{Choices, OptionOptions};
use crate::decision::{Decision, DecisionKind};
use crate::faces;
use crate::mana::ManaPool;
use crate::priority::{abilities_now, mana_options};
use crate::r281_mana_at_priority::r281_cast_mana;
use crate::state::GameState;

/// Settles the face of the spell `card`, or returns the question that does or the end of the cast.
pub(super) fn run(
    state: &GameState,
    player: PlayerId,
    card: ObjectId,
    granted: Option<Granted>,
    choices: &mut Choices,
    done: &mut Done,
) -> Option<Next> {
    if done.face {
        return None;
    }
    let can_cancel = granted.is_none();
    let (usable, barred) = if let Some(granted) = granted {
        // An effect that casts the card says which face: no other is an option of it.
        (
            faces::grantable_faces(state, player, card, &granted),
            Vec::new(),
        )
    } else {
        let seat = state.player(player)?;
        let pool: ManaPool = seat.mana().clone();
        // Judged with the mana the offer was judged with, that of the abilities a payment has announced included.
        let abilities = abilities_now(state, player).0;
        let taps = mana_options(state, player);
        let sources = r281_cast_mana(state, player, &abilities, &taps);
        let usable = faces::castable_faces(state, player, card, &pool, &sources, seat.life());
        let barred = if usable.is_empty() || done.face_picked.is_some() {
            Vec::new()
        } else {
            let at_hand = (&pool, &*sources, seat.life());
            super::barred::faces_barred(state, player, card, &usable, at_hand)
        };
        (usable, barred)
    };
    let picked = match (usable.as_slice(), done.face_picked) {
        ([], _) => return Some(Next::Drop),
        (_, Some(pick)) if pick < usable.len() => usable[pick],
        ([only], _) if barred.is_empty() => *only,
        (_, _) => {
            let options = usable
                .iter()
                .map(|face| super::barred::face_label(state, card, *face))
                .collect();
            done.asked = Some(super::Phase::Face);
            return Some(Next::Ask(Decision {
                player,
                kind: DecisionKind::ChooseOption(OptionOptions {
                    barred,
                    source: card,
                    options,
                    text: "Choose which face to cast.".to_owned(),
                    can_cancel,
                }),
            }));
        }
    };
    choices.face = picked;
    done.face = true;
    None
}
