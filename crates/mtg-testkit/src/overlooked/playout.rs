//! A game played on from an answer to its end, with the bots' policy at every seat, and who came out of it.

use mtg_cards::value::CounterKind;
use mtg_core::ids::PlayerId;
use mtg_engine::characteristics::characteristics;
use mtg_engine::decision::{Answer, DecisionKind, PriorityAction};
use mtg_engine::zones::Zone;
use mtg_engine::{Engine, GameResult, GameState, Reading};

use crate::bot::apply_answer;
use crate::brain::deep::rollout_settings;
use crate::brain::eval::Weights;
use crate::brain::sim::minimal;
use crate::brain::{HeuristicBot, Search, SeatBrain, Settings};
use crate::loop_answer::{Offers, SIMULATED_OFFERS};
use crate::windows::{asks, is_default};

/// Who plays the seats of a game played on.
#[allow(clippy::large_enum_variant)] // Copied once a comparison, never kept in numbers.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Policy {
    /// The quick answers of the bots' own rollouts, each cast judged by trying it: cheap, and blind to most abilities.
    Quick,
    /// The same with each spell cast as soon as it can be: the cheapest.
    Plain,
    /// Normal, with the settings given; asked at the windows of a live table.
    Bots(Settings),
}

/// The answers after which a game played on is left undecided, and the turns.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Bounds {
    /// Answers.
    pub answers: usize,
    /// Turns past the one it starts in.
    pub turns: u32,
    /// Permanents on the table: a table past them costs more than it tells.
    pub permanents: usize,
}

/// How a game played on came out for the seat it is played for.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Ended {
    /// The share of the opponents its team outlasted: 1 for a won game; an undecided game counts half of those still
    /// in it with the seat.
    pub share: f64,
    /// The share, with a game still open counted by who stands better: what each living side has in life, power,
    /// loyalty, permanents and cards in hand. Rough, and used to narrow a field alone.
    pub standing: f64,
    /// Whether its team won.
    pub won: bool,
    /// Whether the game ended, or the seat's part in it.
    pub decided: bool,
    /// The answers it took.
    pub answers: usize,
}

/// The share of `seat`'s opponents that are out of the game, and how many there are.
fn outlasted(state: &GameState, seat: PlayerId) -> (f64, f64) {
    let (mut out, mut all) = (0.0, 0.0);
    for player in state.players() {
        if player.id() != seat && !state.are_teammates(player.id(), seat) {
            all += 1.0;
            out += f64::from(u8::from(!state.is_alive(player.id())));
        }
    }
    (out, all)
}

/// The windows of a live table: at any other priority the seat passes whatever it could do.
fn live(state: &GameState, _seat: PlayerId, asked: PlayerId) -> bool {
    is_default(state, asked)
}

/// Gives `answer` to the decision pending in `world` and plays on to the end of the game or of `seat`'s part in it;
/// `key` seeds the brains. `None` when the engine refuses the answer or one after it.
pub fn play_on(
    world: Engine,
    answer: Answer,
    seat: PlayerId,
    policy: Policy,
    key: u64,
    bounds: Bounds,
) -> Option<Ended> {
    let (world, answers) = played_to(world, answer, seat, policy, key, bounds)?;
    Some(ended(&world, seat, answers))
}

/// The table [`play_on`] judges, where the game or `bounds` end it, and the answers it took.
pub fn played_to(
    mut world: Engine,
    answer: Answer,
    seat: PlayerId,
    policy: Policy,
    key: u64,
    bounds: Bounds,
) -> Option<(Engine, usize)> {
    let first = world.state().turn().number();
    let mut rollout =
        Search::new(seat, rollout_settings(Weights::NORMAL), key).judged(policy == Policy::Quick);
    let mut brains: Vec<HeuristicBot> = match policy {
        Policy::Quick | Policy::Plain => Vec::new(),
        Policy::Bots(settings) => (0..world.state().players().len())
            .map(|at| HeuristicBot::new(key, PlayerId::from_index(at), settings))
            .collect(),
    };
    world.set_reading(Some(match policy {
        Policy::Quick | Policy::Plain => crate::brain::reading::rollout(seat),
        Policy::Bots(_) => Reading { seat, reads: live },
    }));
    // The answer judged is given as it is: one the engine would have changed first is not the one asked about.
    world.apply(answer).ok()?;
    rollout.prime(&world);
    let mut offers = Offers::default();
    let mut answers = 1;
    while let Some(decision) = world.decision().cloned() {
        let state = world.state();
        if !state.is_alive(seat)
            || answers >= bounds.answers
            || state.turn().number() > first + bounds.turns
            || state.zone(Zone::Battlefield).len() > bounds.permanents
        {
            break;
        }
        let priority = matches!(decision.kind, DecisionKind::Priority(_));
        let answer = match policy {
            Policy::Quick | Policy::Plain => offers
                .refused(&world, &decision, SIMULATED_OFFERS)
                .unwrap_or_else(|| rollout.quick(&world, &decision)),
            Policy::Bots(_) if priority && !asks(state, &decision) => {
                Answer::Priority(PriorityAction::Pass)
            }
            Policy::Bots(_) => brains
                .get_mut(decision.player.index())?
                .choose(&decision, Some(&world)),
        };
        if apply_answer(&mut world, &decision, answer).is_err() {
            apply_answer(&mut world, &decision, minimal(&decision)?).ok()?;
        }
        answers += 1;
    }
    Some((world, answers))
}

/// What the team of `seat` has, by the head, and what the opponents still in the game have together.
fn strengths(state: &GameState, seat: PlayerId) -> (f64, f64) {
    let (mut own, mut mates, mut others) = (0.0, 0.0, 0.0);
    for player in state.players() {
        let id = player.id();
        if !state.is_alive(id) {
            continue;
        }
        let life = f64::from(player.life().max(0)) * 20.0
            / f64::from(state.ruleset().starting_life(id).max(1));
        let mut has = life / 2.0 + 1.5 * super::judge::count(state.zone(Zone::Hand(id)).len());
        for permanent in state.zone(Zone::Battlefield) {
            let Some(object) = state.object(*permanent) else {
                continue;
            };
            if Option::<PlayerId>::from(object.controller()) != Some(id) {
                continue;
            }
            let loyalty = object
                .permanent()
                .map_or(0, |held| held.counters_of(&CounterKind::Loyalty));
            let power = characteristics(state, *permanent).and_then(|chars| chars.power);
            has += 1.0 + f64::from(power.unwrap_or(0).max(0)) + f64::from(loyalty);
        }
        if id == seat || state.are_teammates(id, seat) {
            own += has;
            mates += 1.0;
        } else {
            others += has;
        }
    }
    (own / f64::max(mates, 1.0), others)
}

/// How `world` stands for `seat` after `answers`.
fn ended(world: &Engine, seat: PlayerId, answers: usize) -> Ended {
    let state = world.state();
    let (out, all) = outlasted(state, seat);
    let won = match world.result() {
        Some(GameResult::Winner(player)) => player == seat || state.are_teammates(player, seat),
        Some(GameResult::Team(team)) => state.team_of(seat) == team,
        _ => false,
    };
    let decided = world.result().is_some() || !state.is_alive(seat);
    let left = (all - out).max(0.0);
    let share = if won {
        1.0
    } else if decided && !matches!(world.result(), Some(GameResult::Draw)) {
        out / all.max(1.0)
    } else {
        (out + left / 2.0) / all.max(1.0)
    };
    let standing = if decided {
        share
    } else {
        let (own, others) = strengths(state, seat);
        (out + left * own / (own + others / left.max(1.0)).max(1.0)) / all.max(1.0)
    };
    Ended {
        share,
        standing,
        won,
        decided,
        answers,
    }
}
