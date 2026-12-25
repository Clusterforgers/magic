//! Whether two moments of a game have the same table, whatever numbers its tokens carry.

use mtg_core::ids::{ObjectId, PlayerId};
use mtg_engine::Engine;
use mtg_engine::zones::Zone;

/// Whether what outlasts the turn is alike in `before` and `after` for `seat`: life, counters, the count of every zone
/// (its own hand and graveyard together) and every permanent by name. A token that took another number is the same.
pub fn alike(before: &Engine, after: &Engine, seat: PlayerId) -> bool {
    players(before, seat) == players(after, seat) && permanents(before) == permanents(after)
}

/// What each player has, as `seat` counts it.
fn players(engine: &Engine, seat: PlayerId) -> Vec<(i32, bool, [usize; 4], String)> {
    let state = engine.state();
    let exile = state.zone(Zone::Exile).len();
    let of = |player: &mtg_engine::player::Player| {
        let id = player.id();
        let hand = state.zone(Zone::Hand(id)).len();
        let grave = state.zone(Zone::Graveyard(id)).len();
        let (held, lost) = if id == seat {
            (hand + grave, exile)
        } else {
            (hand, grave)
        };
        let library = state.zone(Zone::Library(id)).len();
        let command = state.zone(Zone::Command(id)).len();
        let counters: Vec<_> = player.counters().collect();
        let counts = [held, lost, library, command];
        (
            player.life(),
            player.is_in_game(),
            counts,
            format!("{counters:?}"),
        )
    };
    state.players().iter().map(of).collect()
}

/// Every permanent by its name, controller, counters and what it is attached to.
fn permanents(engine: &Engine) -> Vec<String> {
    let state = engine.state();
    let name = |id: ObjectId| state.object(id).map(|object| object.card().name.as_str());
    let of = |id: &ObjectId| {
        let object = state.object(*id)?;
        let on = object.permanent()?;
        let counters: Vec<_> = on.counters().collect();
        let host = on.attached_to().and_then(|host| name(host.id));
        Some(format!(
            "{} {:?} {counters:?} {host:?}",
            object.card().name,
            object.controller()
        ))
    };
    state
        .zone(Zone::Battlefield)
        .iter()
        .filter_map(of)
        .collect()
}
