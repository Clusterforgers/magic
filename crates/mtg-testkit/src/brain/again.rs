//! What the cards a player may still use from the graveyard are worth ([`Rule::Graves`](super::knobs::Rule::Graves)).

use mtg_cards::ability::Ability;
use mtg_cards::keyword::Keyword;
use mtg_core::ids::PlayerId;
use mtg_engine::object::GameObject;
use mtg_engine::zones::Zone;

use super::eval::CARD;
use super::seen::Seen;

/// A card its owner may still use from the graveyard, up to [`MOST`].
const AGAIN: f64 = 0.35 * CARD;
/// The cards of a graveyard that get used before the game ends.
const MOST: usize = 4;

/// Whether `keyword` lets its card be used from the graveyard.
fn works_from_the_grave(keyword: &Keyword) -> bool {
    matches!(
        keyword,
        Keyword::Flashback(_)
            | Keyword::Escape(_)
            | Keyword::Unearth(_)
            | Keyword::Disturb(_)
            | Keyword::JumpStart
            | Keyword::Retrace
            | Keyword::Embalm(_)
            | Keyword::Eternalize(_)
            | Keyword::Encore(_)
            | Keyword::Scavenge(_)
    )
}

/// What the cards `player` may still use from the graveyard are worth.
pub fn worth(seen: &Seen<'_>, player: PlayerId) -> f64 {
    let state = seen.state();
    let again = state.zone(Zone::Graveyard(player)).iter().filter(|id| {
        let card = state.object(**id).map(GameObject::card);
        card.is_some_and(|card| {
            card.rules.iter().any(|rule| {
                matches!(rule.as_ref(), Ability::Keyword(keyword) if works_from_the_grave(keyword))
            })
        })
    });
    AGAIN * f64::from(u32::try_from(again.take(MOST).count()).unwrap_or(0))
}
