//! Whether two moments of a game have the same table, whatever numbers its tokens carry.

use std::collections::BTreeSet;

use mtg_cards::keyword::Keyword;
use mtg_core::ids::{ObjectId, PlayerId};
use mtg_engine::keywords::keywords_of;
use mtg_engine::object::PermanentState;
use mtg_engine::turn::Step;
use mtg_engine::zones::Zone;
use mtg_engine::{Engine, GameState};

use super::knobs::{Rule, follows};
use super::later;
use super::seen::Seen;

/// Whether what outlasts the turn is alike in `before` and `after` for `seat`: life, counters, the count of every zone
/// (its own hand and graveyard together), the turns on top that wait and every permanent by name. A token that took another number is the same.
pub fn alike(before: &Engine, after: &Engine, seat: PlayerId) -> bool {
    players(before, seat) == players(after, seat)
        && permanents(before, seat) == permanents(after, seat)
}

/// Whether nothing a player would see differs between `idle` and `done` but the seat's own mana, taps and spent card.
pub fn same_table(idle: &Engine, done: &Engine, seat: PlayerId) -> bool {
    if !alike(idle, done, seat) {
        return false;
    }
    let (a, b) = (idle.state(), done.state());
    if a.effects().len() != b.effects().len()
        || a.rule_effects().len() != b.rule_effects().len()
        || a.delayed().len() != b.delayed().len()
        || a.extra_turns().len() != b.extra_turns().len()
        || a.combat() != b.combat()
        || a.rng_index() != b.rng_index()
    {
        return false;
    }
    for player in a.players() {
        let id = player.id();
        if a.zone(Zone::Library(id)) != b.zone(Zone::Library(id))
            || b.player(id).is_none_or(|now| now.mana() != player.mana())
        {
            return false;
        }
    }
    // Damage before blocks or the combat damage adds to it.
    let fighting = matches!(
        b.turn().step(),
        Step::DeclareAttackers | Step::DeclareBlockers | Step::CombatDamage
    );
    let hurt = |state: &GameState, id: ObjectId| {
        state
            .object(id)
            .and_then(|found| found.permanent().map(PermanentState::damage))
    };
    if fighting
        && a.zone(Zone::Battlefield)
            .iter()
            .any(|id| hurt(a, *id) != hurt(b, *id))
    {
        return false;
    }
    let (old, new) = (Seen::new(a, seat), Seen::new(b, seat));
    let kept: BTreeSet<ObjectId> = new.own_hand().iter().copied().collect();
    let more = follows(Rule::Recalls) && new.own_hand().len() > old.own_hand().len();
    if more
        || new.own_hand().len() == old.own_hand().len()
            && !old.own_hand().iter().all(|id| kept.contains(id))
    {
        return false;
    }
    old.battlefield().iter().all(|id| {
        let (Some(was), Some(is)) = (old.body(*id), new.body(*id)) else {
            return false;
        };
        let tapped = if was.controller == seat {
            // The seat's own taps pay for the play; only an untap is something gained.
            was.tapped && !is.tapped
        } else {
            was.tapped != is.tapped
        };
        !tapped
            && was.chars == is.chars
            && was.cant_attack == is.cant_attack
            && was.cant_block == is.cant_block
    })
}

/// Whether the Vehicle `object` was a creature in `before` already and nothing but that differs in `after`.
pub fn crewed_again(before: &Engine, after: &Engine, seat: PlayerId, object: ObjectId) -> bool {
    let crews = |word: &&Keyword| matches!(word, Keyword::Crew(_) | Keyword::CrewOnce(_));
    let (old, new) = (
        Seen::new(before.state(), seat),
        Seen::new(after.state(), seat),
    );
    let same = |id: &ObjectId| {
        old.body(*id).map(|body| body.chars) == new.body(*id).map(|body| body.chars)
    };
    keywords_of(before.state(), object).iter().any(crews)
        && old.body(object).is_some_and(|body| body.is_creature())
        && alike(before, after, seat)
        && old.battlefield().iter().all(same)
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
            format!("{counters:?} {}", later::set_up(state, id)),
        )
    };
    state.players().iter().map(of).collect()
}

/// Every permanent by its name, controller, counters, what it is attached to and what it has become.
fn permanents(engine: &Engine, seat: PlayerId) -> Vec<String> {
    let state = engine.state();
    let name = |id: ObjectId| state.object(id).map(|object| object.card().name.as_str());
    let of = |id: &ObjectId| {
        let object = state.object(*id)?;
        let on = object.permanent()?;
        let counters: Vec<_> = on.counters().collect();
        let host = on.attached_to().and_then(|host| name(host.id));
        Some(format!(
            "{} {:?} {counters:?} {host:?} {:?}",
            object.card().name,
            object.controller(),
            later::became(state, *id, seat)
        ))
    };
    state
        .zone(Zone::Battlefield)
        .iter()
        .filter_map(of)
        .collect()
}
