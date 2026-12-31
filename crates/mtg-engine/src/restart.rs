//! Restarting the game (CR 727, Karn Liberated): `GameRestarted` puts every card back in its owner's library, starts the
//! players over and opens the game again with the restarting player first; the cards kept in exile enter the
//! battlefield under that player's control once the opening is over.

use std::collections::BTreeMap;
use std::sync::Arc;

use mtg_core::ids::{ObjectId, PlayerId};

use crate::combat::CombatState;
use crate::events::{Event, ZoneCause};
use crate::object::{FaceDown, GameObject, ObjectKind};
use crate::player::MulliganStatus;
use crate::shared_objects::Shared;
use crate::state::{GameState, Stage};
use crate::turn::TurnState;
use crate::zones::{Placement, Zone, Zones};

/// A restart under way: who restarted the game and the cards that enter the battlefield after the opening.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub(crate) struct Restart {
    /// The player whose effect restarted the game: the starting player of the new game and the controller of `kept`.
    pub(crate) by: PlayerId,
    /// The cards left in exile.
    pub(crate) kept: Vec<ObjectId>,
}

/// Folds `GameRestarted`. The spell or ability that restarted the game stays on the stack until its resolution ends;
/// every other object that is no card ceases to exist (CR 727.2).
#[allow(clippy::too_many_lines)]
pub(crate) fn fold(state: &mut GameState, by: PlayerId, kept: &[ObjectId]) {
    let resolving = state.resolving.as_ref().map(|resolving| resolving.object);
    let mut zones = Zones::new(state.players.len());
    let mut objects = BTreeMap::new();
    let mut merged = Vec::new();
    // The Attraction and Contraption decks are filled again from the cards there are.
    state.un33.decks.clear();
    state.p170b.decks.clear();
    for (id, mut object) in std::mem::take(&mut state.objects) {
        if Some(id) == resolving && object.zone == Zone::Stack {
            zones.insert(Zone::Stack, id, Placement::Top);
            objects.insert(id, object);
            continue;
        }
        // The cards of a merged permanent become objects of their own again (CR 729.3), its tokens cease to exist.
        merged.push((crate::merged::taken(&mut object.permanent), object.owner));
        if object.kind() != ObjectKind::Card {
            continue;
        }
        if kept.contains(&id) && object.zone == Zone::Exile {
            zones.insert(Zone::Exile, id, Placement::Top);
            objects.insert(id, object);
            continue;
        }
        let owner = object.owner;
        let pile = supplementary_pile(state, owner, id);
        let zone = if pile.is_some() || state.commanders.contains(id) || state.satchels.contains(id)
        {
            Zone::Command(owner)
        } else {
            Zone::Library(owner)
        };
        let mut card = GameObject::new(id, owner, Arc::clone(&object.def), zone);
        // A new object (CR 400.7): no reference taken in the old game names it.
        card.counter = object.counter + 1;
        card.face_down = pile;
        zones.insert(zone, id, Placement::Top);
        objects.insert(id, card);
    }
    state.objects = objects.into();
    state.zones = zones;
    for (cards, owner) in merged {
        let cards = cards.into_iter().map(|(card, _)| (card, None)).collect();
        crate::merged::scatter(state, cards, owner, Zone::Library(owner), Placement::Top);
    }
    state.ceased.clear();
    let starting: Vec<i32> = state
        .players
        .iter()
        .map(|player| state.ruleset().starting_life(player.id))
        .collect();
    for (player, life) in state.players.iter_mut().zip(starting) {
        player.life = life;
        player.mana = crate::mana::ManaPool::default();
        player.failed_draws = 0;
        player.scheme = None;
        player.mulligans = 0;
        player.mulligan = MulliganStatus::NeedsHand;
        player.counters.clear();
    }
    forget_the_old_game(state);
    state.stage = Stage::PreGame;
    state.turn = TurnState::pregame(by);
    state.restart = Some(Restart {
        by,
        kept: kept.to_vec(),
    });
}

/// How the card `id` lies in the supplementary deck of `owner` it goes back to (CR 727.1, 717.2), put on top there: face
/// down in the command zone; `None` for a card of any other deck. The opening shuffles those decks again.
fn supplementary_pile(state: &mut GameState, owner: PlayerId, id: ObjectId) -> Option<FaceDown> {
    let (deck, lies) = if state.un33.lights.contains_key(&id) {
        (
            state.un33.decks.entry(owner).or_default(),
            FaceDown::Attraction,
        )
    } else if state.p170b.cards.contains(&id) {
        (
            state.p170b.decks.entry(owner).or_default(),
            FaceDown::Contraption,
        )
    } else {
        return None;
    };
    deck.push(id);
    Some(lies)
}

/// Empties everything the state keeps beside its players, objects and zones: nothing of a game reaches the one that
/// follows it (CR 727.1). Every field is named, so a new one is judged here too.
#[allow(clippy::too_many_lines)]
fn forget_the_old_game(state: &mut GameState) {
    let GameState {
        // The table, the seats and the cards, which `fold` puts back itself.
        format: _,
        house_rules: _,
        conjurable: _,
        players: _,
        objects: _,
        zones: _,
        ceased: _,
        stage: _,
        turn: _,
        first_player: _,
        satchels: _,
        opening_rules: _,
        companions: _,
        // The resolution that restarts the game, and the numbers no id or draw may take twice.
        resolving: _,
        restart: _,
        seed: _,
        rng_index: _,
        next_effect: _,
        next_timestamp: _,
        next_object: _,
        next_delayed: _,
        trigger_round: _,
        // What the cards of the game can do, and what is worked out from the rest.
        triggers_possible: _,
        statics_possible: _,
        rules_possible: _,
        possible: _,
        layers: _,
        rules_cache: _,
        checked: _,
        offered: _,
        mp6_judged: _,
        leaving: _,
        // The end of a game, which one that restarts has not come to.
        result: _,
        loop_draw: _,
        hurts: _,
        falls: _,
        // Stickers stay with their cards, and the decks above were filled again.
        un34: _,
        un33,
        p170b,
        extra_turns,
        player_controls,
        priority,
        combat,
        effects,
        rule_effects,
        r288_resolved_chapter,
        pending_triggers,
        trigger_runs,
        delayed,
        r6703_ignored,
        r112_untap_types,
        r6703_countered_in,
        limits_spent,
        game_limits_spent,
        r5515_power_ups,
        cls3_text_boxes,
        loyalty_used,
        modes_ever,
        tallies,
        r379_votes,
        r379_cast_game,
        r5512_creature_cast_at,
        r6401_rolled_at,
        r6700_flip_sets,
        r379_since,
        loop_offer,
        day_night,
        seat_turns,
        last_turn_of,
        cast_names,
        p158_limit_uses,
        r5522,
        r111,
        rmt8_turns,
        rmt8_lives,
        rmt8_upkeeps,
        monarch,
        ce7_monarch_object,
        citys_blessing,
        ce8_worlds,
        ce8_graves,
        enduring_story,
        speeds,
        ring,
        w11d,
        w15a_initiative,
        commanders,
        looked_by_hand,
        r5504_looked,
        looked_face_down,
        commander_colors,
        circled,
        r6051_emblems,
        revealed_by_hand,
        notes,
        memory,
        spotlight,
        rivalry,
    } = state;
    un33.r706_visit = None;
    un33.rolled = None;
    p170b.markers.clear();
    p170b.cranking = None;
    p170b.moved = None;
    p170b.reassembled = None;
    extra_turns.clear();
    player_controls.clear();
    *priority = None;
    *combat = CombatState::default();
    effects.clear();
    rule_effects.clear();
    *r288_resolved_chapter = None;
    pending_triggers.clear();
    trigger_runs.clear();
    delayed.clear();
    r6703_ignored.clear();
    r112_untap_types.clear();
    *r6703_countered_in = None;
    limits_spent.clear();
    game_limits_spent.clear();
    r5515_power_ups.clear();
    cls3_text_boxes.clear();
    loyalty_used.clear();
    modes_ever.clear();
    *tallies = Shared::default();
    r379_votes.clear();
    r379_cast_game.clear();
    *r5512_creature_cast_at = None;
    r6401_rolled_at.clear();
    r6700_flip_sets.clear();
    *r379_since = crate::r379_since::Since::default();
    *loop_offer = None;
    *day_night = None;
    seat_turns.clear();
    *last_turn_of = None;
    cast_names.clear();
    p158_limit_uses.clear();
    let r119_deck_sizes = std::mem::take(&mut r5522.r119_deck_sizes);
    *r5522 = Shared::new(crate::r5522_history::R5522Game {
        r119_deck_sizes,
        ..Default::default()
    });
    *r111 = Shared::default();
    rmt8_turns.clear();
    rmt8_lives.clear();
    rmt8_upkeeps.clear();
    *monarch = None;
    *ce7_monarch_object = None;
    citys_blessing.clear();
    ce8_worlds.clear();
    ce8_graves.clear();
    enduring_story.clear();
    *speeds = crate::speed::Speeds::default();
    ring.clear();
    *w11d = crate::w11d_dungeon::W11dDungeons::default();
    *w15a_initiative = None;
    *commanders = commanders.restarted();
    looked_by_hand.clear();
    r5504_looked.clear();
    looked_face_down.clear();
    commander_colors.clear();
    circled.clear();
    r6051_emblems.clear();
    revealed_by_hand.clear();
    notes.clear();
    memory.clear();
    *spotlight = crate::spotlight::Spotlight::default();
    *rivalry = crate::rivalry::Rivalry::default();
}

/// Folds `MulliganPhaseEnded`: the turns begin and a restart under way is over.
pub(crate) fn opening_ended(state: &mut GameState) {
    state.stage = Stage::Turns;
    state.restart = None;
}

/// The starting player of a restarted game: the player who restarted it (CR 727.3); `None` for a game that was not.
pub(crate) fn starting_player(state: &GameState) -> Option<PlayerId> {
    state.restart.as_ref().map(|restart| restart.by)
}

/// The events that put the kept cards still in exile onto the battlefield under the restarting player's control, as the
/// opening of a restarted game ends.
pub(crate) fn kept_enter(state: &GameState) -> Vec<Event> {
    let Some(restart) = &state.restart else {
        return Vec::new();
    };
    let mut events = Vec::new();
    for &object in &restart.kept {
        let Some(card) = state
            .object(object)
            .filter(|card| card.zone() == Zone::Exile)
        else {
            continue;
        };
        events.push(Event::ZoneChanged {
            object,
            from: Zone::Exile,
            to: Zone::Battlefield,
            cause: ZoneCause::Moved,
        });
        if card.owner() != restart.by {
            events.push(Event::Entered {
                object,
                tapped: false,
                controller: restart.by,
                chosen: None,
            });
        }
    }
    events
}
