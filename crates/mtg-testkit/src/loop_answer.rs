//! How a bot answers a loop offer: a loop that never ends by itself is a draw, one that helps the seat runs a sensible
//! number of times (to its end when it ends by itself), and one that does not help is stopped. A loop that grows
//! without end runs once a turn: offered again it is stopped, and the choice that drives it is declined
//! ([`declined`]), as is any offer taken often enough in one turn ([`Again`]).

use std::hash::{Hash, Hasher};

use mtg_core::ids::{ObjectId, PlayerId};
use mtg_engine::choose::{CardsChoice, TargetChoice, YesNoChoice};
use mtg_engine::decision::{Answer, Decision, DecisionKind};
use mtg_engine::hash::StableHasher;
use mtg_engine::loops::{LoopAnswer, LoopOptions, LoopStep};
use mtg_engine::zones::Zone;
use mtg_engine::{Engine, Event, GameState};

use crate::brain::sim::durable;

/// Iterations a bot runs of a loop that grows without end, once a turn.
pub const GROWING: u32 = 100;

/// Times a turn a bot takes the same offer in the same position.
pub const AGAIN: usize = 3;

/// Offers of one source, by its name, a bot takes in a turn, not counting those that hurt its opponents.
pub const OFFERS: usize = 30;

/// Iterations of such a loop in a game a bot plays out in its head: enough to show what it is worth.
pub const SIMULATED: u32 = 20;

/// Offers of one source a seat takes in one such game.
pub const SIMULATED_OFFERS: usize = 10;

/// What one iteration is worth to `seat`: its tokens and life up, the opponents' down.
pub fn loop_worth(seat: PlayerId, step: &LoopStep) -> i64 {
    let tokens: i64 = step
        .tokens
        .iter()
        .map(|tokens| {
            let count = i64::from(tokens.count);
            if tokens.controller == seat {
                count
            } else {
                -count
            }
        })
        .sum();
    let life: i64 = step
        .life
        .iter()
        .map(|life| {
            if life.player == seat {
                life.change
            } else {
                -life.change
            }
        })
        .sum();
    tokens + life
}

/// The bot's answer to the loop offer `options` asked of `seat`.
pub fn loop_answer(seat: PlayerId, options: &LoopOptions) -> Answer {
    if options.can_draw {
        return Answer::Loop(LoopAnswer::Draw);
    }
    let grown = options.asked > 0 && !options.bounded;
    if options.max == 0 || grown || loop_worth(seat, &options.per_iteration) <= 0 {
        return Answer::Loop(LoopAnswer::Stop);
    }
    let times = if options.bounded {
        options.max
    } else {
        GROWING.min(options.max)
    };
    Answer::Loop(LoopAnswer::Repeat(times))
}

/// Iterations the boss's side of a Delves fight runs of any loop at most.
pub const BOSS_LOOP_CAP: u32 = 5;

/// [`loop_answer`] for a seat of the game `state`: a seat on a boss's side (`spotlight::is_boss_side`) never draws the
/// game and runs a loop at most [`BOSS_LOOP_CAP`] times, so a boss never wins or stalls a fight by a loop.
pub fn loop_answer_in(state: &GameState, seat: PlayerId, options: &LoopOptions) -> Answer {
    if !mtg_engine::spotlight::is_boss_side(state, seat) {
        return loop_answer(seat, options);
    }
    if options.max == 0 || loop_worth(seat, &options.per_iteration) <= 0 {
        return Answer::Loop(LoopAnswer::Stop);
    }
    Answer::Loop(LoopAnswer::Repeat(BOSS_LOOP_CAP.min(options.max)))
}

/// [`loop_answer_in`] in a game played out in a bot's head: a loop that grows without end runs [`SIMULATED`] times.
pub fn simulated(state: &GameState, seat: PlayerId, options: &LoopOptions) -> Answer {
    match loop_answer_in(state, seat, options) {
        Answer::Loop(LoopAnswer::Repeat(times)) if !options.bounded => {
            Answer::Loop(LoopAnswer::Repeat(times.min(SIMULATED)))
        }
        answer => answer,
    }
}

/// The answer that ends a loop: no to a "you may" and no target for an "up to" that `decision` asks for one of the
/// objects of a loop its player stopped this turn. `None` for any other question.
pub fn declined(engine: &Engine, decision: &Decision) -> Option<Answer> {
    let (source, no) = refusal(decision)?;
    stopped(engine, decision.player, source).then_some(no)
}

/// The object that asks a question its player may turn down, and the answer that does.
fn refusal(decision: &Decision) -> Option<(ObjectId, Answer)> {
    match &decision.kind {
        DecisionKind::YesNo(options) => Some((options.source, Answer::YesNo(YesNoChoice(false)))),
        DecisionKind::ChooseTargets(options) if options.min == 0 => Some((
            options.source,
            Answer::ChooseTargets(TargetChoice::Targets(Vec::new())),
        )),
        DecisionKind::ChooseCards(options) if options.min == 0 && !options.can_cancel => {
            Some((options.source, Answer::ChooseCards(CardsChoice(Vec::new()))))
        }
        _ => None,
    }
}

/// The offers a seat took this turn, so that no loop goes on for ever, whatever drives it and whether or not the engine
/// sees it: two Felidar Guardians that blink each other, two Enduring Scalelords that grow on each other.
#[derive(Debug, Clone, Default)]
pub struct Again {
    turn: u32,
    taken: Vec<u64>,
    offers: Offers,
}

impl Again {
    /// The refusal of the offer `decision` makes once the seat has taken it [`AGAIN`] times in this position or
    /// [`OFFERS`] times from sources of its name this turn; until then the offer is noted as taken.
    pub fn declined(&mut self, engine: &Engine, decision: &Decision) -> Option<Answer> {
        let (source, no) = refusal(decision)?;
        let turn = engine.state().turn().number();
        if self.turn != turn {
            *self = Again {
                turn,
                ..Again::default()
            };
        }
        let here = position(engine, decision.player, source);
        if self.taken.iter().filter(|taken| **taken == here).count() >= AGAIN {
            return Some(no);
        }
        self.taken.push(here);
        self.offers.refused(engine, decision, OFFERS)
    }
}

/// How often each player took an offer of each source by name, but for those that bring an opponent closer to losing.
#[derive(Debug, Clone, Default)]
pub struct Offers(Vec<Taken>);

#[derive(Debug, Clone)]
struct Taken {
    player: PlayerId,
    source: String,
    times: usize,
    /// The least the player's opponents had left to lose when asked.
    least: usize,
}

impl Offers {
    /// The refusal of the offer `decision` makes once its player has taken `most` of that source; until then it is
    /// counted, unless the opponents have less left to lose than ever before: a loop that kills runs to its end.
    pub fn refused(&mut self, engine: &Engine, decision: &Decision, most: usize) -> Option<Answer> {
        let (source, no) = refusal(decision)?;
        let (player, source) = (decision.player, &engine.state().object(source)?.card().name);
        let left = left_to_lose(engine, player);
        let known = |taken: &&mut Taken| taken.player == player && taken.source == *source;
        let Some(taken) = self.0.iter_mut().find(known) else {
            self.0.push(Taken {
                player,
                source: source.clone(),
                times: 1,
                least: left,
            });
            return None;
        };
        if left < taken.least {
            taken.least = left;
            return None;
        }
        taken.times += 1;
        (taken.times > most).then_some(no)
    }
}

/// The life and the libraries of `player`'s opponents.
fn left_to_lose(engine: &Engine, player: PlayerId) -> usize {
    let state = engine.state();
    state
        .players()
        .iter()
        .filter(|other| state.is_alive(other.id()) && !state.are_teammates(player, other.id()))
        .map(|other| {
            usize::try_from(other.life()).unwrap_or(0) + state.zone(Zone::Library(other.id())).len()
        })
        .sum()
}

/// A fingerprint of the position an object of `source`'s name asks `player` in: what outlasts the turn, the stack,
/// what is tapped or damaged, the mana and the effects in force.
fn position(engine: &Engine, player: PlayerId, source: ObjectId) -> u64 {
    let state = engine.state();
    let mut hasher = StableHasher::default();
    durable(engine, player).hash(&mut hasher);
    if let Some(object) = state.object(source) {
        object.card().name.hash(&mut hasher);
    }
    (state.stack().len(), state.effects().len()).hash(&mut hasher);
    for player in state.players() {
        player.mana().total().hash(&mut hasher);
    }
    for id in state.zone(Zone::Battlefield) {
        if let Some(permanent) = state.object(*id).and_then(|object| object.permanent()) {
            (permanent.tapped(), permanent.damage()).hash(&mut hasher);
        }
    }
    hasher.finish()
}

/// Whether `player` stopped a loop this turn that an object of `source`'s name takes part in.
fn stopped(engine: &Engine, player: PlayerId, source: ObjectId) -> bool {
    let mut stop = false;
    for event in engine.events().iter().rev() {
        match event {
            Event::TurnBegan { .. } => return false,
            Event::LoopStopped { player: by } => stop = *by == player,
            // The offer a stop answers is the last before it.
            Event::LoopOffered(offer) if std::mem::take(&mut stop) => {
                let name = engine
                    .state()
                    .object(source)
                    .map(|object| &object.card().name);
                if name.is_some_and(|name| offer.options.cards.contains(name)) {
                    return true;
                }
            }
            _ => {}
        }
    }
    false
}
