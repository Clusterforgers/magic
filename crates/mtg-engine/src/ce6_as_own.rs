//! "You may play lands and cast spells from other players' graveyards as though those cards were in your graveyard"
//! (`Rule::Ce6OthersGraveyardsAsOwn`, CR 609.4a): the rule lets nothing be cast by itself. What lets a player cast a card
//! from their own graveyard, its flashback or a permission about their graveyard, is asked about the game in which the
//! card lies there.

use mtg_core::ids::{ObjectId, PlayerId};

use crate::state::GameState;
use crate::zones::{Placement, Zone};

/// The game with the card `id` of another player's graveyard in the graveyard of `player`, whom a rule lets treat it so.
pub(crate) fn view(state: &GameState, player: PlayerId, id: ObjectId) -> Option<GameState> {
    if !state.rules().ce6_graveyards_as_own.contains(&player) {
        return None;
    }
    let from = state.object(id)?.zone();
    let own = Zone::Graveyard(player);
    if from == own || !matches!(from, Zone::Graveyard(_)) {
        return None;
    }
    let mut view = state.clone();
    let card = view.objects.get_mut(&id)?;
    card.owner = player;
    card.zone = own;
    view.zones.remove(from, id);
    view.zones.insert(own, id, Placement::Top);
    view.layers.reset();
    Some(view)
}
