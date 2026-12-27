//! A merged permanent with a token on top whose cards an effect sends elsewhere as it dies (CR 731.3e: Leyline of the Void):
//! the token is put into the graveyard, so the creature died, though the object the permanent was is one of the cards.

use super::Happened;
use crate::events::Event;
use crate::state::GameState;
use crate::zones::Zone;

/// The move of a merged token as the one of its token: to the graveyard its token parts go to in this batch when the
/// permanent itself moves on as one of its cards. Any other move is what it was.
pub(super) fn as_the_token(pre: &GameState, events: &[Event], moved: Happened) -> Happened {
    let Happened::Moved {
        object,
        from: Zone::Battlefield,
        to,
        cause,
    } = moved
    else {
        return moved;
    };
    let Some(before) = pre
        .object(object)
        .filter(|before| before.is_token() && before.merged().is_some())
    else {
        return moved;
    };
    let cards = crate::merged::ce6_cards_in(before);
    let went = events.iter().find_map(|event| match event {
        Event::CardParted {
            permanent,
            card,
            to: Zone::Graveyard(owner),
        } if *permanent == object && !cards.contains(card) => Some(Zone::Graveyard(*owner)),
        _ => None,
    });
    Happened::Moved {
        object,
        from: Zone::Battlefield,
        to: went.unwrap_or(to),
        cause,
    }
}
