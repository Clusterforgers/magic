//! How much of what a loop makes a seat can use: enough to win its next attack, else a few, at no more than half of its
//! own life or library.

use mtg_core::ids::PlayerId;
use mtg_engine::loops::LoopOptions;
use mtg_engine::{Event, GameState};

use super::seen::Seen;

/// Permanents of one name a seat wants, and rounds it goes of a loop that makes none, where neither wins the game.
pub const FEW: usize = 6;

/// Rounds a bot runs of a loop that wins with what it makes or adds nothing to the table.
pub const MOST: usize = 100;

/// How many more permanents called `name` the seat wants, at most `most` a turn: enough creatures to kill every opponent
/// in its next attack with each of their creatures blocking one, else enough for a [`FEW`] of them in all.
pub fn wanted(seen: &Seen<'_>, name: &str, most: usize) -> usize {
    let (seat, foes) = (seen.seat(), seen.opponents());
    let bodies = seen.bodies();
    let mine = || bodies.iter().filter(|body| body.controller == seat);
    let called = |id| seen.card(id).is_some_and(|card| card.name == name);
    let have = mine().filter(|body| called(body.id)).count();
    let few = FEW.saturating_sub(have);
    let one = mine()
        .filter(|body| body.is_creature() && called(body.id))
        .map(super::seen::Body::power)
        .min();
    let Some(one) = one.filter(|power| *power > 0) else {
        return few;
    };
    let life: i32 = foes.iter().map(|foe| seen.life(*foe).max(0)).sum();
    let blockers = bodies
        .iter()
        .filter(|body| body.is_creature() && foes.contains(&body.controller))
        .count();
    let powers: Vec<i32> = mine()
        .filter(|body| body.is_creature() && !body.cant_attack)
        .map(super::seen::Body::power)
        .collect();
    let kills = |more: usize| {
        let mut attack = powers.clone();
        attack.extend(std::iter::repeat_n(one, more));
        attack.sort_unstable_by(|a, b| b.cmp(a));
        attack.iter().skip(blockers).sum::<i32>() >= life
    };
    (0..=most).find(|more| kills(*more)).unwrap_or(0).max(few)
}

/// How often a loop the engine offers is worth running: until it has killed the opponents it hurts, or made what the seat wants of
/// its tokens ([`wanted`]), or [`MOST`] times when it makes none; a round that costs the seat life is paid for with half
/// of it, or with all but one where that wins the game.
pub fn rounds(state: &GameState, seat: PlayerId, options: &LoopOptions) -> u32 {
    let seen = Seen::new(state, seat);
    let step = &options.per_iteration;
    let lost = |player: PlayerId| lost(options, player);
    let foes = seen.opponents();
    let whole = |count: usize| i64::try_from(count).unwrap_or(i64::MAX);
    let made = |name: &str| -> i64 {
        let own = step.tokens.iter().filter(|made| made.controller == seat);
        own.filter(|made| made.name == name)
            .map(|made| i64::from(made.count))
            .sum()
    };
    let tokens = step.tokens.iter().filter(|made| made.controller == seat);
    let needed = tokens
        .map(|token| {
            let each = made(&token.name).max(1);
            (whole(wanted(&seen, &token.name, MOST)) + each - 1) / each
        })
        .max();
    // An opponent who is still there without life cannot lose it: hurting them more is worth nothing.
    let deaths = foes.iter().filter_map(|foe| {
        let (life, each) = (i64::from(seen.life(*foe)), lost(*foe));
        (each > 0 && life > 0).then(|| (life + each - 1) / each)
    });
    let use_of = match deaths.max() {
        // What they gain in between is made up for.
        Some(rounds) => 2 * rounds + whole(FEW),
        None => needed.unwrap_or(whole(MOST)),
    };
    let (life, own) = (i64::from(seen.life(seat)), lost(seat));
    let paid = if own <= 0 {
        i64::MAX
    } else if wins_first(state, seat, options) {
        (life - 1) / own
    } else {
        life / 2 / own
    };
    let times = use_of.min(paid).clamp(0, i64::from(options.max));
    u32::try_from(times).unwrap_or(options.max)
}

/// How much life a round costs `player`.
fn lost(options: &LoopOptions, player: PlayerId) -> i64 {
    let changes = options.per_iteration.life.iter();
    let own = changes.filter(|life| life.player == player);
    -own.map(|life| life.change).sum::<i64>()
}

/// Whether every round of the loop costs each opponent of `seat` life and the last of them dies before the seat does; one
/// who is still there without life does not die of it.
pub fn wins_first(state: &GameState, seat: PlayerId, options: &LoopOptions) -> bool {
    let seen = Seen::new(state, seat);
    let (life, own) = (i64::from(seen.life(seat)), lost(options, seat));
    let foes = seen.opponents();
    !foes.is_empty()
        && foes.iter().all(|foe| {
            let (left, each) = (i64::from(seen.life(*foe)), lost(options, *foe));
            each > 0 && left > 0 && {
                let rounds = (left + each - 1) / each;
                own <= 0 || rounds <= (life - 1) / own
            }
        })
}

/// What a seat and its opponents had left when it took an offer.
#[derive(Debug, Clone, Copy)]
pub struct Stand {
    /// The seat's life and library.
    own: (i64, i64),
    /// The life of its opponents.
    foes: i64,
    /// How many events the game has logged.
    pub logged: usize,
}

impl Stand {
    /// How `player` stands in `state` after `events`.
    pub fn of(state: &GameState, player: PlayerId, events: &[Event]) -> Stand {
        let seen = Seen::new(state, player);
        let foes = seen.opponents();
        Stand {
            own: (
                i64::from(seen.life(player)),
                i64::try_from(seen.library_size(player)).unwrap_or(i64::MAX),
            ),
            foes: foes.iter().map(|foe| i64::from(seen.life(*foe))).sum(),
            logged: events.len(),
        }
    }

    /// Whether the round since `before` took cards from the seat's library: each brings something new.
    pub fn turned_cards(&self, before: &Stand) -> bool {
        self.own.1 < before.own.1
    }

    /// Whether more rounds like the one since `before` cost more than half of the life or the library the seat had at
    /// `first`, unless as many as it can pay for win the game.
    pub fn worn(&self, before: &Stand, first: &Stand) -> bool {
        let dear = |now: i64, then: i64, start: i64| {
            let each = then - now;
            let taken = before.foes - self.foes;
            let wins = taken > 0 && self.foes / taken < now / each.max(1);
            each > 0 && (now - each) * 2 < start && !wins
        };
        dear(self.own.0, before.own.0, first.own.0) || dear(self.own.1, before.own.1, first.own.1)
    }
}
