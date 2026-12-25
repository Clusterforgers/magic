//! Information-set Monte Carlo tree search (single observer) over the seat's own decisions: the root answers race in
//! the same redealt worlds ([`Engine::redeal`]: the hidden cards drawn from what the seat knows, never from what they
//! are) and drop out once they are clearly behind ([`super::race`]). Each iteration plays one root answer in one world,
//! walks the tree of the seat's later casts, attacks, blocks and targets there by UCB1 over the answers available, adds
//! one node, plays on to the horizon with every seat answering by the quick heuristics Normal is built from, and scores
//! where it stops. The race's leader replaces the first candidate (the heuristic answer) only by a margin beyond the
//! noise. The search is anytime under a per-decision [`Budget`] (soft and hard limits), merges root answers that do the
//! same thing (transpositions) and starts them in the order earlier searches this game taught ([`History`]).

use std::time::Duration;

use mtg_core::halt::{self, Halt};
use mtg_core::ids::PlayerId;
use mtg_engine::decision::{Answer, DecisionKind, PriorityAction};
use mtg_engine::{Decision, Engine};

use super::clock::Budget;
use super::eval::{DECIDED, Weights, evaluate_with};
use super::race::Race;
use super::seen::Seen;
use super::sim::{Horizon, SIM_STEPS, Search, Settings, Start, minimal, reached};
use super::{combat, priority, reading, targets};
use crate::bot::apply_answer;

/// How a deep search spends its budget on one decision.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Deep {
    /// Iterations (one root answer in one world, one walk of the tree, one rollout) per decision, at most.
    pub iterations: u32,
    /// Turns each rollout plays past the current one, through that turn's combat.
    pub turns: u32,
    /// The evaluation gain that counts as most of a won game: rewards are a logistic of the gain over this.
    pub scale: f64,
    /// The UCB1 exploration constant below the root, on rewards between 0 and 1.
    pub explore: f64,
    /// Combat forecasts for building block candidates inside the tree.
    pub forecasts: u32,
    /// Targets tried for one target question inside the tree.
    pub targets: usize,
    /// The soft time limit of a decision of ordinary importance ([`super::clock::Budget`]); `None` searches by count
    /// alone, so the answers replay with the seed.
    pub time: Option<Duration>,
    /// The mean reward by which the tree's favourite must beat the heuristic answer (the first root answer) to replace
    /// it: rollouts are noisy, and the heuristic answer carries the policy's knowledge the rollouts lack.
    pub trust: f64,
    /// The standard errors of the difference the favourite must also clear to replace the heuristic answer.
    pub doubt: f64,
    /// The mean reward added to `trust` where rollouts see least: spending interaction the heuristics keep, and attacks
    /// at a table of more than two.
    pub guard: f64,
    /// Whether rollouts judge each seat's main-phase casts by trying them ([`Search::judged`]) rather than casting the
    /// costliest.
    pub judged: bool,
    /// The answers an untimed search's simulations may apply for a decision of ordinary importance, the work its clock
    /// buys at a live table, shared on a crowded board as the clock is (a paced search, [`super::Settings::paced`]);
    /// `None` counts iterations alone.
    pub work: Option<u32>,
    /// How the end of a rollout is judged: 0 the evaluation, 1 the outlook's gain, 2 the outlook's chance to win.
    pub leaf: u8,
}

impl Deep {
    /// A full budget: up to 600 iterations through the combat of the turn after next, about 2.5 s for a decision of
    /// ordinary importance; the search replaces the heuristic answer once its favourite is a standard error ahead.
    pub const FULL: Deep = Deep {
        iterations: 600,
        turns: 2,
        scale: 25.0,
        explore: 0.4,
        forecasts: 40,
        targets: 4,
        time: Some(Duration::from_millis(2500)),
        trust: 0.0,
        doubt: 1.0,
        guard: 0.05,
        judged: true,
        work: None,
        leaf: 0,
    };

    /// A light budget for Hard: up to 150 iterations, about 0.6 s for a decision of ordinary importance.
    pub const LIGHT: Deep = Deep {
        iterations: 150,
        time: Some(Duration::from_millis(600)),
        ..Deep::FULL
    };

    /// This budget without a clock: the answers depend on the seed alone.
    #[must_use]
    pub const fn untimed(mut self) -> Deep {
        self.time = None;
        self
    }
}

thread_local! {
    /// Tree searches run on this thread and how many of them replaced the heuristic answer ([`tally`]).
    static TALLY: std::cell::Cell<(u64, u64)> = const { std::cell::Cell::new((0, 0)) };
    /// Rollouts the tree searches on this thread played to the end ([`iterations`]).
    static ITERATIONS: std::cell::Cell<u64> = const { std::cell::Cell::new(0) };
    /// The last tree search's [`Report`].
    static REPORT: std::cell::Cell<Option<Report>> = const { std::cell::Cell::new(None) };
}

/// What one tree search did, for measuring what its budget buys ([`last_report`]).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Report {
    /// The answers it chose among.
    pub answers: usize,
    /// The rollouts it scored.
    pub iterations: u32,
    /// The answers its simulations applied ([`crate::bot::applied`]).
    pub work: u64,
    /// The seat's and opponents' choices the longest walk of the tree went through before its rollout.
    pub depth: usize,
    /// The root answer it would have played after a quarter of its budget, after half of it, and the one it played (0
    /// is the heuristic answer).
    pub picks: [usize; 3],
    /// The evaluation of the position it started from.
    pub base: f64,
    /// The mean reward of the answer played, and the heuristic answer's.
    pub means: [f64; 2],
}

/// The report of the last tree search on this thread since the last call.
pub fn last_report() -> Option<Report> {
    REPORT.with(std::cell::Cell::take)
}

/// The tree searches run on this thread since the last [`reset_tally`] and how many replaced the heuristic answer.
pub fn tally() -> (u64, u64) {
    TALLY.with(std::cell::Cell::get)
}

/// Clears this thread's [`tally`].
pub fn reset_tally() {
    TALLY.with(|cell| cell.set((0, 0)));
    ITERATIONS.with(|cell| cell.set(0));
}

/// The rollouts the tree searches on this thread played to the end since the last [`reset_tally`].
pub fn iterations() -> u64 {
    ITERATIONS.with(std::cell::Cell::get)
}

/// Counts one tree search on this thread, `overrode` when it replaced the heuristic answer.
pub(crate) fn count_search(overrode: bool) {
    TALLY.with(|cell| {
        let (searches, overrides) = cell.get();
        cell.set((searches + 1, overrides + u64::from(overrode)));
    });
}

/// The answers worth searching for `decision`, the seat's, pending in `engine`, the likeliest first; none when the
/// decision is not one that matters (a priority window where acting does not pay, a main phase with a land to play,
/// a question of another kind) or has a single answer. `held` lists plays the seat will not repeat this turn.
pub fn candidates(
    engine: &Engine,
    seat: PlayerId,
    decision: &Decision,
    held: &[PriorityAction],
    forecasts: u32,
    most_targets: usize,
) -> Vec<Answer> {
    let seen = Seen::new(engine.state(), seat);
    let answers: Vec<Answer> = match &decision.kind {
        DecisionKind::Priority(options) => {
            let window = priority::window(&seen);
            if window == priority::Window::Idle
                || (window == priority::Window::Main && !options.playable_lands.is_empty())
            {
                return Vec::new();
            }
            let mut plays: Vec<PriorityAction> = priority::plays(&seen, options)
                .into_iter()
                .filter(|play| !held.contains(play))
                .collect();
            if plays.is_empty() {
                return Vec::new();
            }
            // Developing comes first in the main phase, keeping the card otherwise.
            if window == priority::Window::Main {
                plays.push(PriorityAction::Pass);
            } else {
                plays.insert(0, PriorityAction::Pass);
            }
            plays.into_iter().map(Answer::Priority).collect()
        }
        DecisionKind::DeclareAttackers(options) if !options.attackers.is_empty() => {
            combat::payable_kill(engine, &seen, options)
                .map_or_else(
                    || combat::attack_candidates(&seen, options),
                    |kill| vec![kill],
                )
                .into_iter()
                .map(Answer::DeclareAttackers)
                .collect()
        }
        DecisionKind::DeclareBlockers(options) if !options.blockers.is_empty() => {
            combat::block_candidates(engine, seat, options, forecasts)
                .into_iter()
                .map(Answer::DeclareBlockers)
                .collect()
        }
        DecisionKind::ChooseTargets(options) if options.min.max(1) == 1 => {
            targets::rank_targets(&seen, options)
                .into_iter()
                .take(most_targets.max(2))
                .map(|target| targets::target_answer(options, vec![target]))
                .collect()
        }
        _ => Vec::new(),
    };
    if answers.len() < 2 {
        return Vec::new();
    }
    answers
}

/// The counterspells (one per name) an opponent of `seat` may cast at the priority `options` offer in `engine` while a
/// spell of `seat`'s team is on top of the stack: the replies an opponent's node of the tree chooses between, against
/// the seat.
fn counter_replies(
    engine: &Engine,
    seat: PlayerId,
    options: &mtg_engine::decision::PriorityOptions,
) -> Vec<mtg_core::ids::ObjectId> {
    let state = engine.state();
    let Some(top) = state.stack().last() else {
        return Vec::new();
    };
    let Some(player) = engine.decision().map(|d| d.player) else {
        return Vec::new();
    };
    let seen = Seen::new(state, player);
    if engine.announcing()
        || seen
            .controller(*top)
            .is_none_or(|owner| !Seen::new(state, seat).is_teammate(owner))
    {
        return Vec::new();
    }
    let mut names: Vec<String> = Vec::new();
    options
        .castable
        .iter()
        .copied()
        .filter(|id| {
            seen.card(*id).is_some_and(|card| {
                let fresh = !names.contains(&card.name);
                if fresh && super::threat::traits(card).counter {
                    names.push(card.name.clone());
                    true
                } else {
                    false
                }
            })
        })
        .collect()
}

/// The cost (of `costs`, by root answer) of the root answer `path` starts with.
fn root_cost(path: &[(usize, usize)], costs: &[f64]) -> f64 {
    path.first()
        .filter(|(at, _)| *at == 0)
        .and_then(|(_, pick)| costs.get(*pick))
        .copied()
        .unwrap_or(0.0)
}

/// The reward of a rollout that scored `score` from a position scored `base`: 1 for a won game, 0 for a lost one, else
/// a logistic of the gain over `scale`.
pub fn reward(score: f64, base: f64, scale: f64) -> f64 {
    if score >= DECIDED {
        return 1.0;
    }
    if score <= -DECIDED {
        return 0.0;
    }
    1.0 / (1.0 + (-(score - base) / scale).exp())
}

/// The reward of a rollout that ends as `seen` reads it by the outlook ([`super::outlook::odds`]): the chance to win, or
/// with `base`, the log odds where it started, the gain over them; `cost` in points of `scale` is taken off the odds.
fn outlook_reward(seen: &Seen<'_>, base: f64, cost: f64, scale: f64) -> Option<f64> {
    if seen.over().is_some() || !seen.is_alive(seen.seat()) {
        return None;
    }
    let odds = super::outlook::odds(seen)?;
    Some(1.0 / (1.0 + (base - odds + cost / scale).exp()))
}

/// The settings of one rollout: no searching inside it, every seat playing its lands and spells.
pub fn rollout_settings(weights: Weights) -> Settings {
    Settings {
        sims: 1,
        forecasts: 0,
        targets: 1,
        depth: 0,
        combat_search: false,
        lookahead: true,
        careful: true,
        sequences: false,
        fair: true,
        weights,
        deep: None,
        votes: 1,
        time: None,
        endgame: false,
    }
}

/// One answer at a node of the tree and its tally.
#[derive(Debug, Clone)]
struct Child {
    answer: Answer,
    visits: u32,
    reward: f64,
    /// The iterations in which it was available.
    available: u32,
    /// The node of the seat's next decision after it, once expanded.
    next: Option<usize>,
}

impl Child {
    fn new(answer: Answer) -> Child {
        Child {
            answer,
            visits: 0,
            reward: 0.0,
            available: 0,
            next: None,
        }
    }

    fn mean(&self) -> f64 {
        if self.visits == 0 {
            0.0
        } else {
            self.reward / f64::from(self.visits)
        }
    }
}

/// What the seat learnt about its answers in earlier searches this game, by what they do ([`answer_key`]): the mean
/// reward each beat its siblings by. Untried answers are tried in its order, the history heuristic of chess engines.
#[derive(Debug, Clone, Default)]
pub struct History {
    table: std::collections::BTreeMap<String, (f64, u32)>,
}

impl History {
    /// The mean advantage of answers like `key`, 0 when unknown.
    fn score(&self, key: &str) -> f64 {
        self.table
            .get(key)
            .map_or(0.0, |(sum, n)| sum / f64::from((*n).max(1)))
    }

    /// Records that an answer like `key` beat its siblings by `advantage`.
    fn record(&mut self, key: String, advantage: f64) {
        let entry = self.table.entry(key).or_insert((0.0, 0));
        entry.0 += advantage;
        entry.1 += 1;
    }
}

/// What `answer` does in `engine`, the same for answers that do the same thing (two copies of one card cast, say):
/// the key of the history table and of the transpositions merged at the root.
pub fn answer_key(engine: &Engine, answer: &Answer) -> String {
    let state = engine.state();
    let name = |id: mtg_core::ids::ObjectId| {
        state
            .object(id)
            .map_or_else(|| format!("{id:?}"), |object| object.card().name.clone())
    };
    match answer {
        Answer::Priority(PriorityAction::CastSpell(id)) => format!("cast {}", name(*id)),
        Answer::Priority(PriorityAction::PlayLand(id)) => format!("land {}", name(*id)),
        Answer::Priority(PriorityAction::Pass) => "pass".to_owned(),
        Answer::DeclareAttackers(attack) => format!("attack {}", attack.len()),
        Answer::DeclareBlockers(blocks) => format!("block {}", blocks.len()),
        other => format!("{other:?}"),
    }
}

/// The root answers of `root` without transpositions: an answer that does what an earlier one does (a second copy of
/// the same card) is dropped; casts and land plays are compared by card, the rest exactly.
pub fn distinct(engine: &Engine, root: Vec<Answer>) -> Vec<Answer> {
    let mut keys: Vec<String> = Vec::new();
    let mut kept = Vec::new();
    for answer in root {
        let key = match &answer {
            Answer::Priority(PriorityAction::CastSpell(_) | PriorityAction::PlayLand(_)) => {
                answer_key(engine, &answer)
            }
            other => format!("{other:?}"),
        };
        if !keys.contains(&key) {
            keys.push(key);
            kept.push(answer);
        }
    }
    kept
}

/// The child of `children` to walk among `open` (indices of the available ones): the first
/// untried one, else the best UCB1 bound over its availability, for the seat or, at an opponent's node (`minimize`),
/// against it; the earlier on a tie.
fn select(children: &[Child], open: &[usize], explore: f64, minimize: bool) -> Option<usize> {
    if let Some(untried) = open.iter().copied().find(|at| children[*at].visits == 0) {
        return Some(untried);
    }
    let bound = |at: usize| {
        let child = &children[at];
        let log = f64::from(child.available.max(1)).ln();
        let mean = if minimize {
            1.0 - child.mean()
        } else {
            child.mean()
        };
        mean + explore * (log / f64::from(child.visits)).sqrt()
    };
    open.iter()
        .copied()
        .reduce(|best, at| if bound(at) > bound(best) { at } else { best })
}

/// The answer to the decision `seat` faces in `engine` among `root` (the heuristic answer first) that wins the race of
/// the rollouts through each ([`Race`]); `costs` (by root answer) are taken off the scores of those rollouts, for what
/// the evaluation does not see (mana kept for held interaction); `budget` bounds the iterations and the clock
/// ([`Budget`]): past the soft limit the search stops once two rounds in a row name the same answer, at the hard limit
/// whatever its state, a rollout cut short then left unscored. The first round goes in `history`'s order, and what the
/// search learnt goes back into it. `None` when no iteration ran.
// One search's inputs.
#[allow(clippy::too_many_arguments, clippy::too_many_lines)]
pub fn ismcts(
    engine: &Engine,
    seat: PlayerId,
    root: &[Answer],
    costs: &[f64],
    deep: Deep,
    weights: Weights,
    seed: u64,
    budget: Budget,
    history: &mut History,
) -> Option<Answer> {
    if root.len() < 2 {
        return root.first().cloned();
    }
    let base = evaluate_with(&Seen::new(engine.state(), seat), weights);
    let odds = if deep.leaf == 1 {
        super::outlook::odds(&Seen::new(engine.state(), seat)).unwrap_or(0.0)
    } else {
        0.0
    };
    let settings = rollout_settings(weights);
    let root_keys: Vec<String> = root.iter().map(|a| answer_key(engine, a)).collect();
    // The heuristic answer first, then the others in the history's order.
    let mut order: Vec<usize> = (1..root.len()).collect();
    order.sort_by(|a, b| {
        history
            .score(&root_keys[*b])
            .total_cmp(&history.score(&root_keys[*a]))
    });
    order.insert(0, 0);
    // At a table of more than two, a rollout plays at least once round the table, so every opponent's next attack (the
    // crack back) is seen.
    let seats = u32::try_from(Seen::new(engine.state(), seat).alive().len()).unwrap_or(2);
    let turns = deep.turns.max(seats);
    let mut tree: Vec<Vec<Child>> = vec![root.iter().cloned().map(Child::new).collect()];
    // Whose decision each node is: the seat's, or an opponent's blocks (a minimizing node).
    let mut owners: Vec<Option<PlayerId>> = vec![Some(seat)];
    let applied = crate::bot::applied();
    let mut marks: [Option<usize>; 2] = [None; 2];
    let (mut scored, mut depth) = (0, 0);
    let mut race = Race::new(&order);
    let mut last_pick = None;
    for iteration in 0..budget.iterations {
        if budget.out() {
            break;
        }
        for (mark, share) in marks.iter_mut().zip([0.25, 0.5]) {
            if mark.is_none() && budget.spent(iteration) >= share {
                *mark = race.pick(deep.trust, deep.doubt);
            }
        }
        let Some((racer, round)) = race.next() else {
            break;
        };
        // Common random numbers: the answers of a round are compared in the same deal and the same quick answers of the
        // other seats.
        let key = seed ^ u64::from(round + 1).wrapping_mul(0x9E37_79B9_7F4A_7C15);
        let mut world = engine.clone();
        world.redeal(seat, key);
        world.set_reading(Some(reading::tree(seat)));
        let mut rollout = Search::new(seat, settings, key).judged(deep.judged);
        rollout.prime(&world);
        let start = Start {
            turn: world.state().turn().number(),
        };
        let mut path: Vec<(usize, usize)> = Vec::new();
        let mut node = Some(0);
        let mut cut = false;
        // The hard stop ends a step under way too: on a crowded board one takes longer than the clock has left.
        let played = halt::caught(|| {
            halt::until(budget.hard.map_or_default(Halt::at), || {
                for step in 0..SIM_STEPS {
                    let Some(decision) = world.decision().cloned() else {
                        break;
                    };
                    if world.result().is_some()
                        || reached(&world, &decision, start, Horizon::Turns(turns), step)
                    {
                        break;
                    }
                    if step > 0 && budget.out() {
                        cut = true;
                        break;
                    }
                    let mut answer = None;
                    let own = decision.player == seat;
                    let opposing_reply = !own
                        && node.is_some()
                        && !Seen::new(world.state(), seat).is_teammate(decision.player)
                        && match &decision.kind {
                            DecisionKind::DeclareBlockers(_) => true,
                            DecisionKind::Priority(options) => {
                                !counter_replies(&world, seat, options).is_empty()
                            }
                            _ => false,
                        };
                    if let Some(at) = node
                        && (own || opposing_reply)
                    {
                        let offered = if step == 0 {
                            Vec::new()
                        } else if own {
                            let mut offered = candidates(
                                &world,
                                seat,
                                &decision,
                                &[],
                                deep.forecasts,
                                deep.targets,
                            );
                            let view = Seen::new(world.state(), seat);
                            offered.retain(|answer| {
                        !matches!(answer, Answer::Priority(play) if super::aim::misaimed(&view, play))
                    });
                            offered
                        } else {
                            match &decision.kind {
                                DecisionKind::DeclareBlockers(options) => combat::block_candidates(
                                    &world,
                                    decision.player,
                                    options,
                                    deep.forecasts,
                                )
                                .into_iter()
                                .map(Answer::DeclareBlockers)
                                .collect(),
                                DecisionKind::Priority(options) => {
                                    let mut replies = vec![Answer::Priority(PriorityAction::Pass)];
                                    replies.extend(
                                        counter_replies(&world, seat, options).into_iter().map(
                                            |id| Answer::Priority(PriorityAction::CastSpell(id)),
                                        ),
                                    );
                                    replies
                                }
                                _ => Vec::new(),
                            }
                        };
                        // A node belongs to whoever first chose there; a choice of another seat passes it by (the rollout
                        // answers it) and the walk goes on at the owner's next choice.
                        let owner = owners.get(at).copied().flatten();
                        let mine = step == 0
                            || (!offered.is_empty() && owner.is_none_or(|o| o == decision.player));
                        if mine
                            && owner.is_none()
                            && let Some(slot) = owners.get_mut(at)
                        {
                            *slot = Some(decision.player);
                        }
                        let available: Vec<usize> = if !mine {
                            Vec::new()
                        } else if step == 0 {
                            vec![racer]
                        } else {
                            offered
                                .into_iter()
                                .map(|offered| {
                                    if let Some(index) =
                                        tree[at].iter().position(|c| c.answer == offered)
                                    {
                                        index
                                    } else {
                                        tree[at].push(Child::new(offered));
                                        tree[at].len() - 1
                                    }
                                })
                                .collect()
                        };
                        if !available.is_empty() {
                            for index in &available {
                                tree[at][*index].available += 1;
                            }
                            let pick = if step == 0 {
                                Some(racer)
                            } else {
                                select(&tree[at], &available, deep.explore, !own)
                            };
                            if let Some(pick) = pick {
                                path.push((at, pick));
                                let child = &tree[at][pick];
                                answer = Some(child.answer.clone());
                                node = if child.visits == 0 {
                                    // Expanded: the rest of this iteration is a rollout.
                                    None
                                } else if let Some(next) = child.next {
                                    Some(next)
                                } else {
                                    tree.push(Vec::new());
                                    owners.push(None);
                                    let next = tree.len() - 1;
                                    tree[at][pick].next = Some(next);
                                    Some(next)
                                };
                            }
                        }
                    }
                    let answer = answer.unwrap_or_else(|| rollout.quick(&world, &decision));
                    if node.is_none() {
                        world.set_reading(Some(reading::rollout(seat)));
                    }
                    if apply_answer(&mut world, &decision, answer).is_err() {
                        let Some(fallback) = minimal(&decision) else {
                            break;
                        };
                        if apply_answer(&mut world, &decision, fallback).is_err() {
                            break;
                        }
                    }
                }
            });
        });
        cut |= played.is_none();
        if cut {
            break;
        }
        let after = Seen::new(world.state(), seat);
        let cost = root_cost(&path, costs);
        let gained = if deep.leaf > 0 {
            outlook_reward(&after, odds, cost, deep.scale)
        } else {
            None
        }
        .unwrap_or_else(|| reward(evaluate_with(&after, weights) - cost, base, deep.scale));
        scored += 1;
        depth = depth.max(path.len());
        for (at, pick) in path {
            let child = &mut tree[at][pick];
            child.visits += 1;
            child.reward += gained;
        }
        ITERATIONS.with(|cell| cell.set(cell.get() + 1));
        if race.score(gained, budget.spent(iteration + 1)) {
            let pick = race.pick(deep.trust, deep.doubt);
            if budget.past_soft() && pick == last_pick {
                break;
            }
            last_pick = pick;
        }
    }
    let tried: Vec<&Child> = tree[0].iter().filter(|child| child.visits > 0).collect();
    if !tried.is_empty() {
        let mean = tried.iter().map(|child| child.mean()).sum::<f64>()
            / f64::from(u32::try_from(tried.len()).unwrap_or(1));
        for (at, child) in tree[0].iter().enumerate() {
            if child.visits > 0 {
                history.record(root_keys[at].clone(), child.mean() - mean);
            }
        }
    }
    let pick = race.pick(deep.trust, deep.doubt);
    REPORT.with(|cell| {
        cell.set(pick.map(|pick| Report {
            answers: root.len(),
            iterations: scored,
            work: crate::bot::applied() - applied,
            depth,
            picks: [marks[0].unwrap_or(pick), marks[1].unwrap_or(pick), pick],
            base,
            means: [tree[0][pick].mean(), tree[0][0].mean()],
        }));
    });
    pick.map(|pick| tree[0][pick].answer.clone())
}

#[cfg(test)]
mod tests {
    //! Goal: rewards order gains and decided games, and UCB1 over the available answers tries each before it favours the
    //! best.
    use rstest::rstest;

    use super::*;

    #[rstest]
    #[case(0.0, 10.0)]
    #[case(-30.0, -5.0)]
    #[case(40.0, 41.0)]
    fn a_bigger_gain_is_a_bigger_reward(#[case] worse: f64, #[case] better: f64) {
        assert!(reward(better, 0.0, 25.0) > reward(worse, 0.0, 25.0));
        assert!(reward(DECIDED, 0.0, 25.0) > reward(better, 0.0, 25.0));
        assert!(reward(-DECIDED, 0.0, 25.0) < reward(worse, 0.0, 25.0));
    }

    fn child(visits: u32, reward: f64, available: u32) -> Child {
        Child {
            visits,
            reward,
            available,
            ..Child::new(Answer::Priority(PriorityAction::Pass))
        }
    }

    #[test]
    fn the_tally_counts_searches_and_overrides_per_thread() {
        reset_tally();
        count_search(false);
        count_search(true);
        count_search(true);
        assert_eq!(tally(), (3, 2));
        reset_tally();
        assert_eq!(tally(), (0, 0));
    }

    #[test]
    fn the_history_orders_by_mean_advantage() {
        let mut history = History::default();
        history.record("cast Bolt".into(), 0.2);
        history.record("cast Bolt".into(), 0.0);
        history.record("pass".into(), -0.1);
        assert!((history.score("cast Bolt") - 0.1).abs() < 1e-9);
        assert!(history.score("pass") < history.score("unknown"));
    }

    #[test]
    fn untried_answers_come_first_then_the_best_bound() {
        let children = vec![child(3, 2.0, 6), child(0, 0.0, 6), child(3, 2.0, 6)];
        assert_eq!(select(&children, &[0, 1, 2], 0.4, false), Some(1));
        let poor = child(10, 1.0, 20);
        let good = child(10, 9.0, 20);
        assert_eq!(
            select(&[poor.clone(), good.clone()], &[0, 1], 0.4, false),
            Some(1)
        );
        assert_eq!(
            select(&[poor.clone(), good.clone()], &[0], 0.4, false),
            Some(0)
        );
        assert_eq!(select(&[], &[], 0.4, false), None);
        assert_eq!(
            select(&[poor, good], &[0, 1], 0.4, true),
            Some(0),
            "an opponent picks the seat's worst"
        );
    }
}
