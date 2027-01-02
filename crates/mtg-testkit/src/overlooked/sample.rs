//! Which decisions of a game are looked at: a few of each sort, every one of a sort as likely as another, each counting
//! for all it stands for, so that what is found adds up to what a game holds.

use mtg_core::ids::PlayerId;
use mtg_engine::combat::AttackTarget;
use mtg_engine::decision::{Answer, DecisionKind, PriorityOptions};
use mtg_engine::rng::GameRng;
use mtg_engine::turn::Step;
use mtg_engine::zones::Zone;
use mtg_engine::{Decision, Engine, GameResult, GameSetup};

use crate::bot::apply_answer;
use crate::brain::tried::watched;
use crate::brain::windows::{Windows, asked};
use crate::brain::{SeatBrain, Seen};

/// A sort of decision.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Sort {
    /// Attackers.
    Attack,
    /// Attackers where a planeswalker or battle may be attacked.
    Siege,
    /// Blockers.
    Block,
    /// Priority in the seat's own main phase on an empty stack.
    Main,
    /// Priority with a play no list of a bot holds: foretelling, plotting, suspending, a prepared spell, paying to end
    /// an effect.
    Unlisted,
    /// Priority with something on the stack.
    Reply,
    /// Priority anywhere else: in combat, at an end step.
    Other,
    /// Targets.
    Target,
    /// Modes, numbers, options, costs, cards, a yes.
    Choice,
    /// Payments, orders, scry, damage, discards.
    Small,
    /// The opening hand.
    Opening,
}

impl Sort {
    /// Every sort.
    pub const ALL: [Sort; 11] = [
        Sort::Attack,
        Sort::Siege,
        Sort::Block,
        Sort::Main,
        Sort::Unlisted,
        Sort::Reply,
        Sort::Other,
        Sort::Target,
        Sort::Choice,
        Sort::Small,
        Sort::Opening,
    ];

    /// The sort called `name`, as a program takes it.
    pub fn named(name: &str) -> Option<Sort> {
        let lower = |sort: &Sort| format!("{sort:?}").to_lowercase() == name;
        Sort::ALL.into_iter().find(lower)
    }

    /// The sort of `decision`, pending in `engine`; none for a question with nothing to choose.
    pub fn of(engine: &Engine, decision: &Decision) -> Option<Sort> {
        let seen = Seen::new(engine.state(), decision.player);
        let several = |found: usize| found > 1;
        let (sort, open) = match &decision.kind {
            DecisionKind::Priority(options) => {
                let main = matches!(seen.turn().step(), Step::Main1 | Step::Main2)
                    && seen.is_active(decision.player);
                let sort = if unlisted(options) {
                    Sort::Unlisted
                } else if !seen.stack().is_empty() {
                    Sort::Reply
                } else if main {
                    Sort::Main
                } else {
                    Sort::Other
                };
                (sort, options.can_act)
            }
            DecisionKind::DeclareAttackers(options) => {
                let siege = options
                    .attackers
                    .iter()
                    .flat_map(|option| &option.defenders)
                    .any(|defender| matches!(defender, AttackTarget::Planeswalker(_)));
                let sort = if siege { Sort::Siege } else { Sort::Attack };
                (sort, !options.attackers.is_empty())
            }
            DecisionKind::DeclareBlockers(options) => (Sort::Block, !options.blockers.is_empty()),
            DecisionKind::ChooseTargets(options) => (
                Sort::Target,
                several(options.legal.len()) || options.min == 0,
            ),
            DecisionKind::ChooseMode(options) => (Sort::Choice, several(options.modes.len())),
            DecisionKind::ChooseNumber(options) => (Sort::Choice, options.max != Some(options.min)),
            DecisionKind::ChooseOption(options) => (Sort::Choice, several(options.options.len())),
            DecisionKind::ChooseCards(options) => (
                Sort::Choice,
                several(options.from.len()) || options.min == 0,
            ),
            DecisionKind::ChooseCosts(_) | DecisionKind::YesNo(_) => (Sort::Choice, true),
            DecisionKind::Loop(_) | DecisionKind::ChooseName(_) => return None,
            DecisionKind::Mulligan(options) => (Sort::Opening, options.can_mulligan),
            DecisionKind::Discard(options) => (Sort::Small, options.hand.len() > options.count),
            DecisionKind::PayMana(options) => (Sort::Small, several(options.sources.len())),
            _ => (Sort::Small, true),
        };
        open.then_some(sort)
    }
}

/// Whether `options` hold a play no list of a bot does.
fn unlisted(options: &PriorityOptions) -> bool {
    !(options.suspendable.is_empty()
        && options.foretellable.is_empty()
        && options.plottable.is_empty()
        && options.r120_discardable.is_empty()
        && options.endable.is_empty()
        && options.ignorable.is_empty()
        && options.r114_payable.is_empty())
        || options.faces.iter().any(|face| face.prepared)
}

/// How many decisions of each sort are looked at in a game; a share is the chance of one.
pub type Quota = Vec<(Sort, f64)>;

/// One decision as it stood, with the answer the bot gave.
#[derive(Debug, Clone)]
pub struct Spot {
    /// The game before the answer.
    pub engine: Engine,
    /// The answer the bot gave.
    pub chosen: Answer,
    /// The answers it simulated.
    pub tried: Vec<Answer>,
    /// The answer's number in the game, counted from 0: with the seed it finds the decision again.
    pub nth: usize,
    /// The sort of decision.
    pub sort: Sort,
    /// The decisions of the game it stands for.
    pub weight: f64,
}

/// The decisions of one sort met so far, a few of them kept.
struct Pool {
    sort: Sort,
    size: usize,
    /// The share of games in which this sort is looked at.
    share: f64,
    met: usize,
    kept: Vec<Spot>,
}

/// How a sampled game went.
#[derive(Debug)]
pub struct Sampled {
    /// The decisions kept.
    pub spots: Vec<Spot>,
    /// The decisions of each sort the game held.
    pub met: Vec<(Sort, usize)>,
    /// The result, none for a game stopped at `most` answers.
    pub result: Option<GameResult>,
    /// Its turns.
    pub turns: u32,
}

/// Permanents on a table past which no decision is kept: one game played on would take a minute.
const CROWDED: usize = 90;

/// What the sampling of a game may take.
#[derive(Debug, Clone, Copy)]
pub struct Limits {
    /// The most answers the game takes.
    pub answers: usize,
    /// Where the table asks its seats.
    pub windows: Windows,
    /// The first turn a decision is kept from: the first turns play themselves.
    pub from_turn: u32,
}

/// Plays `setup` with `brains` at the priorities of `limits` and keeps decisions by `quota`, drawn from `seed`.
/// `None` when the game cannot start or an answer is refused.
pub fn sample(
    setup: GameSetup,
    brains: &mut [Box<dyn SeatBrain>],
    quota: &Quota,
    limits: Limits,
    seed: u64,
) -> Option<Sampled> {
    let mut rng = GameRng::substream(seed, 0x5A3B);
    let mut pools: Vec<Pool> = quota
        .iter()
        .filter(|(_, wanted)| *wanted > 0.0)
        .filter_map(|(sort, wanted)| {
            // In range: a handful.
            #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
            let size = wanted.ceil() as usize;
            let share = wanted / super::judge::count(size);
            let drawn = super::judge::count(rng.index(1000)) / 1000.0;
            (drawn < share).then_some(Pool {
                sort: *sort,
                size,
                share,
                met: 0,
                kept: Vec::new(),
            })
        })
        .collect();
    let mut met: Vec<(Sort, usize)> = Vec::new();
    let mut nth = 0;
    let end = play(setup, brains, limits, |engine, decision, chosen, tried| {
        let turn = engine.state().turn().number();
        let early = turn < limits.from_turn && !matches!(decision.kind, DecisionKind::Mulligan(_));
        let at = nth;
        nth += 1;
        if early || engine.state().zone(Zone::Battlefield).len() > CROWDED {
            return true;
        }
        let Some(sort) = Sort::of(engine, decision) else {
            return true;
        };
        match met.iter_mut().find(|(known, _)| *known == sort) {
            Some((_, times)) => *times += 1,
            None => met.push((sort, 1)),
        }
        let Some(pool) = pools.iter_mut().find(|pool| pool.sort == sort) else {
            return true;
        };
        // Reservoir sampling: after n decisions each is kept with the chance size / n.
        pool.met += 1;
        let place = if pool.kept.len() < pool.size {
            pool.kept.len()
        } else {
            rng.index(pool.met)
        };
        if place < pool.size {
            pool.kept.truncate(pool.size);
            let spot = Spot {
                engine: engine.clone(),
                chosen: chosen.clone(),
                tried: tried.to_vec(),
                nth: at,
                sort,
                weight: 1.0,
            };
            match pool.kept.get_mut(place) {
                Some(held) => *held = spot,
                None => pool.kept.push(spot),
            }
        }
        true
    })?;
    let mut spots = Vec::new();
    for pool in pools {
        let stands_for =
            super::judge::count(pool.met) / super::judge::count(pool.kept.len().max(1));
        for spot in pool.kept {
            spots.push(Spot {
                weight: stands_for / pool.share,
                ..spot
            });
        }
    }
    Some(Sampled {
        spots,
        met,
        result: end.result(),
        turns: end.state().turn().number(),
    })
}

/// Up to `most` decisions of the game [`sample`] plays that `wanted` takes, drawn from `seed`; it is asked at each
/// with the answer the bot gave.
pub fn picked(
    setup: GameSetup,
    brains: &mut [Box<dyn SeatBrain>],
    limits: Limits,
    most: usize,
    seed: u64,
    mut wanted: impl FnMut(&Engine, &Decision, &Answer) -> bool,
) -> Option<Vec<Spot>> {
    let mut rng = GameRng::substream(seed, 0x91C4);
    let (mut spots, mut met, mut nth) = (Vec::new(), 0, 0);
    play(setup, brains, limits, |engine, decision, chosen, tried| {
        let at = nth;
        nth += 1;
        let Some(sort) = Sort::of(engine, decision) else {
            return true;
        };
        if engine.state().zone(Zone::Battlefield).len() > CROWDED
            || !wanted(engine, decision, chosen)
        {
            return true;
        }
        met += 1;
        let place = if spots.len() < most {
            spots.len()
        } else {
            rng.index(met)
        };
        if place < most {
            spots.truncate(most);
            let spot = Spot {
                engine: engine.clone(),
                chosen: chosen.clone(),
                tried: tried.to_vec(),
                nth: at,
                sort,
                weight: 1.0,
            };
            match spots.get_mut(place) {
                Some(held) => *held = spot,
                None => spots.push(spot),
            }
        }
        true
    })?;
    let stands_for = super::judge::count(met) / super::judge::count(spots.len().max(1));
    for spot in &mut spots {
        spot.weight = stands_for;
    }
    Some(spots)
}

/// The decision number `nth` of the game [`sample`] plays with the same brains and limits.
pub fn find(
    setup: GameSetup,
    brains: &mut [Box<dyn SeatBrain>],
    limits: Limits,
    wanted: usize,
) -> Option<Spot> {
    let mut found = None;
    let mut nth = 0;
    play(setup, brains, limits, |engine, decision, chosen, tried| {
        if nth == wanted {
            found = Some(Spot {
                engine: engine.clone(),
                chosen: chosen.clone(),
                tried: tried.to_vec(),
                nth,
                sort: Sort::of(engine, decision).unwrap_or(Sort::Small),
                weight: 1.0,
            });
        }
        nth += 1;
        found.is_none()
    })?;
    found
}

/// Plays `setup` with `brains`, handing `look` each decision a seat was asked with its answer and the answers it
/// simulated, until the game or `look` ends it.
fn play(
    setup: GameSetup,
    brains: &mut [Box<dyn SeatBrain>],
    limits: Limits,
    mut look: impl FnMut(&Engine, &Decision, &Answer, &[Answer]) -> bool,
) -> Option<Engine> {
    let mut engine = Engine::new(setup).ok()?;
    let mut answers = 0;
    while let Some(decision) = engine.decision().cloned() {
        if answers >= limits.answers {
            break;
        }
        let state = engine.state();
        let crowded = state.zone(Zone::Battlefield).len() > crate::harness::CROWDED_TABLE;
        let priority = matches!(decision.kind, DecisionKind::Priority(_));
        let answer = if (priority && crowded) || !asked(state, &decision, limits.windows) {
            minimal_pass()
        } else {
            let brain = brains.get_mut(decision.player.index())?;
            let (answer, tried) = watched(&decision, || brain.choose(&decision, Some(&engine)));
            if !look(&engine, &decision, &answer, &tried) {
                break;
            }
            answer
        };
        apply_answer(&mut engine, &decision, answer).ok()?;
        answers += 1;
    }
    Some(engine)
}

/// A pass.
const fn minimal_pass() -> Answer {
    Answer::Priority(mtg_engine::decision::PriorityAction::Pass)
}

/// The seat asked in `spot`.
pub fn seat_of(spot: &Spot) -> Option<PlayerId> {
    spot.engine.decision().map(|decision| decision.player)
}
