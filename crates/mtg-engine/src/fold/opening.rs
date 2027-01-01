//! Folding the opening procedure: first player, shuffles and mulligans.

use mtg_core::ids::{ObjectId, PlayerId};

use super::{invalid, player_mut};
use crate::error::EngineError;
use crate::events::Event;
use crate::player::MulliganStatus;
use crate::state::{GameState, Stage};
use crate::zones::{Placement, Zone};

pub(super) fn same_cards(a: &[ObjectId], b: &[ObjectId]) -> bool {
    let (mut a, mut b) = (a.to_vec(), b.to_vec());
    a.sort_unstable();
    b.sort_unstable();
    a == b
}

fn expect_status(
    state: &GameState,
    player: PlayerId,
    wanted: MulliganStatus,
) -> Result<(), EngineError> {
    match state.player(player).map(|p| p.mulligan) {
        Some(s) if s == wanted => Ok(()),
        other => Err(invalid(format!(
            "{player:?} is {other:?}, expected {wanted:?}"
        ))),
    }
}

/// A shuffled library is known to nobody: the cards looked at by hand are not told apart any more.
fn clw_forgotten(state: &mut GameState, player: PlayerId, order: &[ObjectId]) {
    state.looked_by_hand.retain(|(seat, _)| *seat != player);
    crate::sight::forget_revealed(state, player);
    state
        .r5504_looked
        .retain(|shown| !order.contains(&shown.card.id));
}

pub(super) fn apply(state: &mut GameState, event: &Event) -> Result<(), EngineError> {
    match event {
        Event::FirstPlayerChosen { player } => {
            player_mut(state, *player)?;
            state.first_player = *player;
            state.turn.active = *player;
            state.rng_index += 1;
        }
        Event::LibraryShuffled { player, order } => {
            let zone = Zone::Library(*player);
            if !same_cards(state.zones.get(zone), order) {
                return Err(invalid("shuffle changed the cards in the library"));
            }
            state.zones.set(zone, order.clone());
            state.rng_index += 1;
            clw_forgotten(state, *player, order);
            // Shuffled in with the others, what a search found is a card of the library again.
            if let Some(resolving) = state.resolving.as_mut() {
                resolving.found.retain(|card| !order.contains(&card.id));
            }
        }
        Event::FailedDrawsChecked { player } => player_mut(state, *player)?.failed_draws = 0,
        Event::LibraryRefilled { player, order } => {
            let graveyard = state.zones.get(Zone::Graveyard(*player)).to_vec();
            let mut all = state.zones.get(Zone::Library(*player)).to_vec();
            all.extend_from_slice(&graveyard);
            if !same_cards(&all, order) {
                return Err(invalid(
                    "refilled library does not match library plus graveyard",
                ));
            }
            for card in graveyard {
                super::zones::move_object(state, card, Zone::Library(*player), Placement::Top)?;
            }
            state.zones.set(Zone::Library(*player), order.clone());
            player_mut(state, *player)?.failed_draws = 0;
            state.rng_index += 1;
        }
        Event::MulliganPhaseBegan => {
            state.stage = Stage::Mulligan;
            for player in &mut state.players {
                player.mulligan = MulliganStatus::NeedsHand;
            }
        }
        Event::HandDealt { player, cards } => {
            expect_status(state, *player, MulliganStatus::NeedsHand)?;
            for card in cards {
                if state.zones.get(Zone::Library(*player)).last() != Some(card) {
                    return Err(invalid("dealt card is not on top of the library"));
                }
                super::zones::move_object(state, *card, Zone::Hand(*player), Placement::Top)?;
            }
            player_mut(state, *player)?.mulligan = MulliganStatus::Deciding;
        }
        Event::R115HandExiled {
            player,
            exiled,
            drawn,
        } => r115_hand_exiled(state, *player, exiled, drawn)?,
        Event::MulliganDeclared { player } => {
            expect_status(state, *player, MulliganStatus::Deciding)?;
            player_mut(state, *player)?.mulligan = MulliganStatus::Mulliganing;
        }
        Event::MulliganTaken {
            player,
            library_order,
        } => take_mulligan(state, *player, library_order)?,
        Event::MulliganKept { player } => {
            expect_status(state, *player, MulliganStatus::Deciding)?;
            let rules = state.ruleset();
            let taken = state.player(*player).map_or(0, |p| p.mulligans);
            let bottom = rules.bottom_count(*player, taken);
            // A library with no card has none to scry.
            let scry = rules
                .scry_after_keep(taken)
                .min(state.zones.get(Zone::Library(*player)).len());
            let settled = settled(state, *player);
            player_mut(state, *player)?.mulligan = match (bottom, scry) {
                (0, 0) => settled,
                (0, _) => MulliganStatus::Scrying,
                (n, _) => MulliganStatus::Bottoming(n),
            };
        }
        Event::CardsBottomed { player, cards } => {
            match state.player(*player).map(|p| p.mulligan) {
                Some(MulliganStatus::Bottoming(n)) if n == cards.len() => {}
                other => return Err(invalid(format!("cannot bottom now: {other:?}"))),
            }
            for card in cards {
                if !state.zones.get(Zone::Hand(*player)).contains(card) {
                    return Err(invalid("bottomed card is not in hand"));
                }
                super::zones::move_object(state, *card, Zone::Library(*player), Placement::Bottom)?;
            }
            let settled = settled(state, *player);
            player_mut(state, *player)?.mulligan = settled;
        }
        Event::OpeningCardsPlayed { player, cards } => opening_played(state, *player, cards)?,
        Event::MulliganPhaseEnded => crate::restart::opening_ended(state),
        other => return Err(invalid(format!("not an opening event: {other:?}"))),
    }
    Ok(())
}

/// The cards chosen in the opening go onto the battlefield; a seat whose cards make it exile from its hand ("If you do,
/// exile a card from your hand") is asked that before it is done, while its hand holds a card.
fn opening_played(
    state: &mut GameState,
    player: PlayerId,
    cards: &[ObjectId],
) -> Result<(), EngineError> {
    expect_status(state, player, MulliganStatus::Opening)?;
    let mut exile = 0u32;
    for card in cards {
        if !state.zones.get(Zone::Hand(player)).contains(card) {
            return Err(invalid("opening card is not in hand"));
        }
        let (_, owed) = crate::mulligan::dk26_opening_riders(state, *card);
        super::zones::move_object(state, *card, Zone::Battlefield, Placement::Top)?;
        exile = exile.saturating_add(owed);
    }
    let hand = state.zones.get(Zone::Hand(player)).len();
    let seat = player_mut(state, player)?;
    if exile > 0 && hand > 0 {
        seat.opening_exile = exile;
    } else {
        seat.mulligan = MulliganStatus::Kept;
    }
    Ok(())
}

/// A card exiled from the hand of a seat that owes exiles in the opening (Gemstone Caverns): one fewer is owed, and the
/// seat is done once none is, or once its hand is empty.
pub(super) fn dk26_exiled(state: &mut GameState, event: &Event) -> Result<(), EngineError> {
    let Event::ZoneChanged {
        from: Zone::Hand(player),
        to: Zone::Exile,
        ..
    } = event
    else {
        return Ok(());
    };
    if state.stage != Stage::Mulligan {
        return Ok(());
    }
    let empty = state.zones.get(Zone::Hand(*player)).is_empty();
    let seat = player_mut(state, *player)?;
    if seat.opening_exile == 0 {
        return Ok(());
    }
    seat.opening_exile -= 1;
    if seat.opening_exile == 0 || empty {
        seat.opening_exile = 0;
        seat.mulligan = MulliganStatus::Kept;
    }
    Ok(())
}

/// Where a seat stands once its hand is final: asked about the cards that may begin on the battlefield, or done.
fn settled(state: &GameState, player: PlayerId) -> MulliganStatus {
    if crate::mulligan::opening_cards(state, player).is_empty() {
        MulliganStatus::Kept
    } else {
        MulliganStatus::Opening
    }
}

/// A scry in the opening ends the one a seat owed after keeping its hand; a scry of a resolution owes nothing.
pub(super) fn scried(state: &mut GameState, player: PlayerId) -> Result<(), EngineError> {
    if state.stage == Stage::Mulligan {
        expect_status(state, player, MulliganStatus::Scrying)?;
        let settled = settled(state, player);
        player_mut(state, player)?.mulligan = settled;
    }
    Ok(())
}

/// Folds `R115HandExiled`: the hand of a deciding `player` goes to exile and `drawn` comes off the top of their library
/// into the hand (Serum Powder, CR 103.5).
fn r115_hand_exiled(
    state: &mut GameState,
    player: PlayerId,
    exiled: &[ObjectId],
    drawn: &[ObjectId],
) -> Result<(), EngineError> {
    expect_status(state, player, MulliganStatus::Deciding)?;
    for card in exiled {
        if !state.zones.get(Zone::Hand(player)).contains(card) {
            return Err(invalid("an exiled card is not in the hand"));
        }
        super::zones::move_object(state, *card, Zone::Exile, Placement::Top)?;
    }
    for card in drawn {
        if state.zones.get(Zone::Library(player)).last() != Some(card) {
            return Err(invalid("a drawn card is not on top of the library"));
        }
        super::zones::move_object(state, *card, Zone::Hand(player), Placement::Top)?;
    }
    Ok(())
}

fn take_mulligan(
    state: &mut GameState,
    player: PlayerId,
    library_order: &[ObjectId],
) -> Result<(), EngineError> {
    expect_status(state, player, MulliganStatus::Mulliganing)?;
    let hand = state.zones.get(Zone::Hand(player)).to_vec();
    let mut all = state.zones.get(Zone::Library(player)).to_vec();
    all.extend_from_slice(&hand);
    if !same_cards(&all, library_order) {
        return Err(invalid("mulligan shuffle does not match library plus hand"));
    }
    for card in &hand {
        if let Some(object) = state.objects.get_mut(card) {
            object.zone = Zone::Library(player);
            object.counter += 1;
        }
    }
    state.zones.set(Zone::Hand(player), Vec::new());
    state
        .zones
        .set(Zone::Library(player), library_order.to_vec());
    let seat = player_mut(state, player)?;
    seat.mulligans += 1;
    seat.mulligan = MulliganStatus::NeedsHand;
    state.rng_index += 1;
    Ok(())
}
