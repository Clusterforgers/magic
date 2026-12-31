//! What a seat does about combos at priority: it plays its own once the cards in its hand win from here, keeps the cards
//! that have to be cast last, and holds an instant for the moment an opponent's combo would be whole.

use std::collections::VecDeque;

use mtg_core::ids::{ObjectId, PlayerId};
use mtg_engine::Engine;
use mtg_engine::decision::{Answer, DecisionKind, PriorityAction, PriorityOptions};
use mtg_engine::turn::Step;

use super::super::knobs::{Rule, follows};
use super::super::priority::Window;
use super::super::seen::{Body, Seen};
use super::super::sim::{Horizon, Search};
use super::super::threat::{open_mana, traits};
use super::table::{BATTLEFIELD, HAND, Table};
use super::{WORTH, near, piece, piece_worth, seeks, tutor_worth};

/// The combos of its own a seat tries to win with, and the redealt worlds each has to win in.
const TRIED: usize = 3;
const WORLDS: u64 = 2;

/// What a seat had as it looked for a way through its combo: the turn, its open mana, the cards in hand and permanents.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Means {
    turn: u32,
    mana: u32,
    hand: usize,
    table: usize,
}

/// The seat's combos that are whole, cards in its hand included.
#[derive(Debug, Clone)]
pub struct Ways {
    /// The cards each takes from the hand.
    casts: Vec<Vec<ObjectId>>,
    /// The cards of them all, by their place in the table.
    pieces: Vec<u16>,
    /// What the seat has for them.
    pub means: Means,
}

/// The ways to win with what the seat holds, in its own main phase on an empty stack; none when it holds no combo whole
/// or lacks the mana.
pub fn ways(seen: &Seen<'_>, options: &PriorityOptions) -> Option<Ways> {
    let turn = seen.turn();
    let own_main = seen.is_active(seen.seat()) && matches!(turn.step(), Step::Main1 | Step::Main2);
    if !own_main || !seen.stack().is_empty() || !follows(Rule::Assemble) {
        return None;
    }
    let hand = seen.own_hand();
    let held: Vec<(u16, ObjectId)> = options
        .castable
        .iter()
        .filter(|id| hand.contains(id))
        .filter_map(|id| Some((seen.card(*id).and_then(piece)?, *id)))
        .collect();
    let bodies = seen.bodies();
    let own = |body: &&Body| body.controller == seen.seat();
    let laid = |body: &Body| seen.card(body.id).and_then(piece).is_some();
    if held.is_empty() && !bodies.iter().filter(own).any(laid) {
        return None;
    }
    let mana = open_mana(seen, &bodies);
    let nearest = near(seen, seen.seat(), &bodies);
    let mut casts: Vec<Vec<ObjectId>> = Vec::new();
    let mut pieces: Vec<u16> = Vec::new();
    for line in nearest.lines.iter().filter(|line| line.missing.is_none()) {
        let Some(combo) = Table::known().combo(line.combo) else {
            continue;
        };
        let from_hand = held.iter().filter(|(card, _)| combo.takes(*card));
        let from_hand: Vec<ObjectId> = from_hand.map(|(_, id)| *id).collect();
        // Once it lies on the table its first round may be paid for: the simulation tells.
        let paid = line.laid || line.mana <= mana;
        if paid && casts.len() < TRIED && !casts.contains(&from_hand) {
            casts.push(from_hand);
            pieces.extend(combo.parts.iter().map(|part| part.card));
        }
    }
    casts.retain(|cards| !cards.is_empty());
    (!pieces.is_empty()).then(|| Ways {
        casts,
        pieces,
        means: Means {
            turn: turn.number(),
            mana,
            hand: hand.len(),
            table: bodies.len(),
        },
    })
}

/// The plays that win the game for the seat, one after the other, in each of [`WORLDS`] redealt worlds: the cards in its
/// hand cast in some order, or a few casts and abilities of the pieces done over and over.
pub fn finish(
    search: &mut Search,
    engine: &Engine,
    ways: &Ways,
    key: u64,
) -> Option<Vec<PriorityAction>> {
    for casts in &ways.casts {
        for order in orders(casts) {
            let order: Vec<_> = order.into_iter().map(PriorityAction::CastSpell).collect();
            if (0..WORLDS).all(|world| wins(search, engine, &order, key ^ (world + 1))) {
                return Some(order);
            }
        }
    }
    let round = rounds(search, engine, &ways.pieces, key ^ 1)?;
    (1..WORLDS)
        .all(|world| wins(search, engine, &round, key ^ (world + 1)))
        .then_some(round)
}

/// The most plays of the pieces that are followed for a round that repeats, how many are looked at in all, and the most
/// plays a win may take.
const DEPTH: usize = 4;
const LOOKED: usize = 48;
const PLAYS: usize = 240;

/// A few plays of the cards `pieces` and as many rounds of the last of them as win in the world redealt with `key`.
fn rounds(
    search: &mut Search,
    engine: &Engine,
    pieces: &[u16],
    key: u64,
) -> Option<Vec<PriorityAction>> {
    let mut world = engine.clone();
    world.redeal(search.seat(), key);
    let left = foes_left(&world, search.seat());
    // Each table reached, with the plays that led to it and what the opponents had left after each.
    let mut tables: VecDeque<(Engine, Vec<PriorityAction>, Vec<i64>)> = VecDeque::new();
    tables.push_back((world, Vec::new(), vec![left]));
    let mut looked = 0;
    while let Some((world, path, lefts)) = tables.pop_front() {
        for play in plays_of(&world, search.seat(), pieces) {
            looked += 1;
            if looked > LOOKED {
                return None;
            }
            let Some(after) = step(search, &world, &play) else {
                continue;
            };
            let mut path = path.clone();
            path.push(play);
            let after = match after {
                Stepped::Over(true) => return Some(path),
                Stepped::Over(false) => continue,
                Stepped::On(after) => after,
            };
            let left = foes_left(&after, search.seat());
            // The shortest round that took something from the opponents is done again until it wins or stalls.
            let round = (0..path.len()).rev().find(|at| lefts[*at] > left);
            if let Some(start) = round
                && let Some(won) = repeat(search, &after, &path, start)
            {
                return Some(won);
            }
            if path.len() < DEPTH {
                let mut lefts = lefts.clone();
                lefts.push(left);
                tables.push_back((*after, path, lefts));
            }
        }
    }
    None
}

/// `path` and then its plays from `start` on, over and over, when that wins from `world`.
fn repeat(
    search: &mut Search,
    world: &Engine,
    path: &[PriorityAction],
    start: usize,
) -> Option<Vec<PriorityAction>> {
    let mut all = path.to_vec();
    let mut world = Box::new(world.clone());
    for play in path[start..].iter().cycle() {
        if all.len() >= PLAYS || !plays_now(&world, search.seat(), play) {
            return None;
        }
        all.push(play.clone());
        match step(search, &world, play)? {
            Stepped::Over(won) => return won.then_some(all),
            Stepped::On(after) => world = after,
        }
    }
    None
}

/// The life and libraries the opponents of `seat` have left.
fn foes_left(engine: &Engine, seat: PlayerId) -> i64 {
    let seen = Seen::new(engine.state(), seat);
    let left = |player: PlayerId| {
        i64::from(seen.life(player).max(0))
            + i64::try_from(seen.library_size(player)).unwrap_or(i64::MAX)
    };
    seen.opponents().into_iter().map(left).sum()
}

/// What `seat` may do now with the cards `pieces`: cast them from its hand or use their abilities.
fn plays_of(engine: &Engine, seat: PlayerId, pieces: &[u16]) -> Vec<PriorityAction> {
    let Some(options) = offered(engine, seat) else {
        return Vec::new();
    };
    let seen = Seen::new(engine.state(), seat);
    let is_piece = |id: ObjectId| {
        let card = seen.card(id).and_then(piece);
        card.is_some_and(|card| pieces.contains(&card))
    };
    let abilities = options.abilities.iter().filter(|a| is_piece(a.object));
    let spells = options.castable.iter().filter(|id| is_piece(**id));
    abilities
        .map(|ability| PriorityAction::Activate(*ability))
        .chain(spells.map(|id| PriorityAction::CastSpell(*id)))
        .collect()
}

/// The options of `seat` at priority with nothing on the stack.
fn offered(engine: &Engine, seat: PlayerId) -> Option<&PriorityOptions> {
    let asked = engine.decision().filter(|asked| asked.player == seat)?;
    match &asked.kind {
        DecisionKind::Priority(options) if engine.state().stack().is_empty() => Some(options),
        _ => None,
    }
}

/// Whether `seat` can do `play` now with nothing on the stack.
pub fn plays_now(engine: &Engine, seat: PlayerId, play: &PriorityAction) -> bool {
    offered(engine, seat).is_some_and(|options| match play {
        PriorityAction::CastSpell(id) => options.castable.contains(id),
        PriorityAction::Activate(ability) => options.abilities.contains(ability),
        _ => false,
    })
}

/// A game after a play: over, won or not, or going on.
enum Stepped {
    Over(bool),
    On(Box<Engine>),
}

/// `world` once `play` and all it brings has resolved.
fn step(search: &mut Search, world: &Engine, play: &PriorityAction) -> Option<Stepped> {
    let (_, mut after) = search.played(world, Answer::Priority(play.clone()), Horizon::Settle)?;
    if let Some(won) = Seen::new(after.state(), search.seat()).over() {
        return Some(Stepped::Over(won));
    }
    after.read_all();
    Some(Stepped::On(Box::new(after)))
}

/// Every order of up to three cards.
fn orders(cards: &[ObjectId]) -> Vec<Vec<ObjectId>> {
    if cards.len() <= 1 {
        return vec![cards.to_vec()];
    }
    let mut all = Vec::new();
    for (at, first) in cards.iter().enumerate() {
        let mut rest = cards.to_vec();
        rest.remove(at);
        for mut order in orders(&rest) {
            order.insert(0, *first);
            all.push(order);
        }
    }
    all
}

/// Whether `plays` one after the other win the game for the seat in the world redealt with `key`.
fn wins(search: &mut Search, engine: &Engine, plays: &[PriorityAction], key: u64) -> bool {
    let mut world = Box::new(engine.clone());
    world.redeal(search.seat(), key);
    for play in plays {
        if !plays_now(&world, search.seat(), play) {
            return false;
        }
        match step(search, &world, play) {
            Some(Stepped::Over(won)) => return won,
            Some(Stepped::On(after)) => world = after,
            None => return false,
        }
    }
    false
}

/// Whether the card `id` in the seat's hand does its part of a combo only as it is cast, and the rest is not there yet or
/// the mana for both is not: cast alone it would be spent.
pub fn cast_last(seen: &Seen<'_>, id: ObjectId) -> bool {
    let Some(card) = seen.card(id).and_then(piece) else {
        return false;
    };
    if !follows(Rule::Assemble) {
        return false;
    }
    let table = Table::known();
    let lines = near(seen, seen.seat(), &seen.bodies()).lines;
    lines
        .iter()
        .filter(|line| line.chance >= WAITS)
        .any(|line| {
            table.combo(line.combo).is_some_and(|combo| {
                let mut parts = combo.parts.iter();
                parts.any(|part| part.card == card && part.zones & (HAND | BATTLEFIELD) == HAND)
            })
        })
}

/// The chance of a combo from which a card waits for it.
const WAITS: f64 = 0.15;

/// What `play` gives up when it spends an instant answer on an empty stack while an opponent's combo lacks a card: the
/// card has to be cast, and the answer meets the pieces then as well as now.
pub fn early(seen: &Seen<'_>, window: Window, play: &PriorityAction) -> f64 {
    let PriorityAction::CastSpell(id) = play else {
        return 0.0;
    };
    if !matches!(window, Window::Main | Window::EndStep) || !follows(Rule::Timely) {
        return 0.0;
    }
    let answers = seen.card(*id).is_some_and(|card| {
        let read = traits(card);
        read.fast && read.removal && !read.permanent
    });
    if !answers {
        return 0.0;
    }
    let bodies = seen.bodies();
    let mut most: f64 = 0.0;
    for player in seen.opponents() {
        let nearest = near(seen, player, &bodies);
        // One that is whole is met now.
        if nearest.lines.iter().any(|line| line.missing.is_none()) {
            return 0.0;
        }
        let own = bodies.iter().filter(|body| body.controller == player);
        for card in own.filter_map(|body| seen.card(body.id).and_then(piece)) {
            most = most.max(nearest.hangs_on(card));
        }
    }
    WORTH * most
}

/// What `play` stops beyond what the table shows when it counters the spell on top of the stack: the card of a combo an
/// opponent's tutor would find, or the part of one that a spell does as it resolves ([`Rule::Stops`]).
pub fn denies(seen: &Seen<'_>, play: &PriorityAction) -> f64 {
    let (PriorityAction::CastSpell(id), Some(top)) = (play, seen.stack().last()) else {
        return 0.0;
    };
    let counters = seen.card(*id).is_some_and(|card| traits(card).counter);
    let caster = seen.controller(*top).filter(|by| !seen.is_teammate(*by));
    let (true, Some(caster), Some(card)) = (counters, caster, seen.card(*top)) else {
        return 0.0;
    };
    if !follows(Rule::Stops) {
        return 0.0;
    }
    let bodies = seen.bodies();
    let mut stopped = 0.0;
    if seeks(card) {
        stopped += tutor_worth(seen, caster, &bodies);
    }
    if !traits(card).permanent {
        stopped += piece_worth(seen, card, caster, &bodies);
    }
    stopped
}
