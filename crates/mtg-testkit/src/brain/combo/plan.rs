//! What a seat does about combos at priority: it plays its own once the cards in its hand win from here, keeps the cards
//! that have to be cast last, and holds an instant for the moment an opponent's combo would be whole.

use mtg_core::ids::{ObjectId, PlayerId};
use mtg_engine::Engine;
use mtg_engine::decision::{Answer, PriorityAction, PriorityOptions};
use mtg_engine::turn::Step;

use super::super::knobs::{Rule, follows};
use super::super::priority::Window;
use super::super::seen::{Body, Seen};
use super::super::sim::{Horizon, Search};
use super::super::threat::{open_mana, traits};
use super::going;
use super::rounds::{Script, Stepped, plays_now, rounds, step};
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
    pub pieces: Vec<u16>,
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

/// The plays that win the game for the seat in each of [`WORLDS`] redealt worlds, or bring it more of something each time:
/// the cards in its hand cast in some order, or a few casts and abilities of the pieces done over and over.
pub fn finish(search: &mut Search, engine: &Engine, ways: &Ways, key: u64) -> Option<Script> {
    // First as at any other time, then with every effect aimed at the pieces.
    [&[][..], &ways.pieces[..]].into_iter().find_map(|aimed| {
        going::with(aimed, || {
            let mut script = found(search, engine, ways, key)?;
            script.pieces = aimed.to_vec();
            Some(script)
        })
    })
}

/// [`finish`] as the seat aims now.
fn found(search: &mut Search, engine: &Engine, ways: &Ways, key: u64) -> Option<Script> {
    for casts in &ways.casts {
        for order in orders(casts) {
            let order: Vec<_> = order.into_iter().map(PriorityAction::CastSpell).collect();
            if (0..WORLDS).all(|world| wins(search, engine, &order, key ^ (world + 1))) {
                return Some(Script::once(order));
            }
        }
    }
    rounds(search, engine, &ways.pieces, key ^ 1)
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
        if plays_now(&world, search.seat(), &play.clone().into()).is_none() {
            return false;
        }
        match step(search, &world, play, false) {
            Some(Stepped::Over(won)) => return won,
            Some(Stepped::On(after)) => world = after,
            None => return false,
        }
    }
    if doomed(&world, search.seat()) {
        return true;
    }
    // What mills at the end of the turn (Fraying Sanity) is seen there.
    let shelves = |engine: &Engine| {
        let seen = Seen::new(engine.state(), search.seat());
        let foes = seen.opponents().into_iter();
        foes.map(|foe| seen.library_size(foe)).sum::<usize>()
    };
    if !follows(Rule::Circles) || 2 * shelves(&world) > shelves(engine) {
        return false;
    }
    let pass = Answer::Priority(PriorityAction::Pass);
    let ended = search.played(&world, pass, Horizon::EndOfTurn);
    ended.is_some_and(|(_, after)| {
        let over = Seen::new(after.state(), search.seat()).over();
        over.unwrap_or_else(|| doomed(&after, search.seat()))
    })
}

/// Whether every opponent of `seat` loses with the next card they draw: their libraries are empty.
fn doomed(engine: &Engine, seat: PlayerId) -> bool {
    let seen = Seen::new(engine.state(), seat);
    let foes = seen.opponents();
    foes.iter().all(|foe| seen.library_size(*foe) == 0)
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
