//! The record of one turn's priority points and the answers between them, and the search for a cycle in it.

use std::collections::BTreeMap;
use std::sync::Arc;

use mtg_cards::value::CounterKind;
use mtg_core::ids::{ObjectId, PlayerId};
use serde_json::Value;

use super::shape::{self, Counts, Measure, Wear, Worn};
use crate::decision::{Answer, Decision, DecisionKind, PriorityAction};
use crate::engine::Log;
use crate::events::Event;
use crate::state::GameState;
use crate::turn::Step;

/// Identical cycles in a row that make a loop.
pub(crate) const CYCLES: usize = 3;
/// The longest cycle looked for, in priority points: a combat phase and what triggers in it at a table of six.
const MAX_PERIOD: usize = 96;
/// Priority points kept: enough for the longest cycle.
const KEPT: usize = CYCLES * MAX_PERIOD + 1;

/// How an answer was given.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum How {
    /// The only answer the question allows.
    Forced,
    /// A pass of priority; `could_act` when the player had something else to do.
    Passed {
        /// The holder could have acted instead.
        could_act: bool,
    },
    /// A choice among several.
    Chose,
}

impl How {
    /// How `answer` answers `decision` in `state`.
    pub(crate) fn of(state: &GameState, decision: &Decision, answer: &Answer) -> How {
        match (&decision.kind, answer) {
            (DecisionKind::Priority(options), Answer::Priority(PriorityAction::Pass)) => {
                How::Passed {
                    could_act: options.can_act,
                }
            }
            (DecisionKind::Priority(_), _) | (_, Answer::Back(_)) => How::Chose,
            _ if crate::choose::sole_answer(state, decision).is_some() => How::Forced,
            _ => How::Chose,
        }
    }
}

/// One answer given in the turn.
#[derive(Debug, Clone)]
pub(crate) struct Taken {
    /// Who answered.
    pub player: PlayerId,
    /// The kind of question.
    pub kind: &'static str,
    /// The answer.
    pub answer: Answer,
    /// How it was given.
    pub how: How,
    /// The attack it declares as a rule for the creatures of each name (`attack.rs`).
    pub every: Option<Value>,
    /// It chose between equals (`equal.rs`), so another answer in its place is the same round of a loop.
    pub equal: bool,
}

#[derive(Debug, Clone)]
struct Mark {
    shape: u64,
    board: Arc<Board>,
    /// Answers taken before this point, counted from the start of the turn.
    taken: usize,
    next_object: u64,
    log: usize,
    rng: u64,
}

/// What a priority point holds of the state, shared by the points with nothing but passes between them.
#[derive(Debug, PartialEq)]
struct Board {
    counts: Counts,
    worn: Vec<Worn>,
    lives: Vec<(PlayerId, i64)>,
    poison: Vec<i64>,
    /// How many spells and abilities are on the stack, and their names (`shape::stack_names`).
    height: usize,
    stack: Vec<(String, usize)>,
}

impl Board {
    fn of(state: &GameState) -> Board {
        Board {
            counts: shape::counts(state),
            worn: shape::worn(state),
            lives: state
                .players()
                .iter()
                .map(|player| (player.id, i64::from(player.life)))
                .collect(),
            poison: state
                .players()
                .iter()
                .map(|player| i64::from(player.counters_of(&CounterKind::Poison)))
                .collect(),
            height: state.stack().len(),
            stack: shape::stack_names(state),
        }
    }
}

/// A loop found: one cycle's answers, ready to be repeated.
#[derive(Debug, Clone)]
pub(crate) struct Found {
    /// The answers of one cycle, ids made relative (`relative`).
    pub answers: Vec<(Taken, Value)>,
    /// The shape of the point the cycle starts and ends at.
    pub start: u64,
    /// The count changes of one cycle.
    pub delta: Counts,
    /// What the cycle did to the permanents that stayed through it.
    pub wear: Wear,
    /// The shape of each priority point of the cycle, by the answer given at it.
    pub points: BTreeMap<usize, u64>,
    /// The players who chose something in the cycle, in the order they did.
    pub drivers: Vec<PlayerId>,
    /// The players who passed priority while they could have acted.
    pub responders: Vec<PlayerId>,
    /// The names of the objects on the stack in the cycle, in the order they first appear.
    pub cards: Vec<String>,
    /// The key the loop is known by in this turn.
    pub key: u64,
    /// The life changes of one cycle.
    pub life: Vec<super::LoopLife>,
    /// The cycles until the loss of life or the poison of each player has done all it can; none where it ends nothing,
    /// for a player who stays in the game without life or with the poison that loses it.
    pub ends_in: Option<u32>,
    /// Every choice of the cycle names targets or orders triggers, so nobody can refuse the next one.
    pub unrefused: bool,
    /// The log positions the last cycle spans.
    pub log: (usize, usize),
}

impl Found {
    /// Something runs out or fills up each cycle, so the loop ends by itself: life or poison, or what it spends.
    pub(crate) fn bounded(&self) -> bool {
        self.spends() || self.ends_in.is_some()
    }

    /// The loop spends something other than life: mana, cards, permanents or the counters of a permanent that stays.
    pub(crate) fn spends(&self) -> bool {
        self.wear.down
            || (self.draws() && !self.mills())
            || self.delta.iter().any(|((measure, _), change)| {
                *change < 0
                    && !matches!(
                        measure,
                        Measure::Life | Measure::Poison | Measure::Library | Measure::Counters
                    )
            })
    }

    /// Cards leave a library each cycle: what they are is not known beforehand (CR 732.2a).
    pub(crate) fn draws(&self) -> bool {
        self.sum(Measure::Library) < 0
    }

    /// Every card that leaves a library in the cycle goes to a graveyard or to exile.
    pub(crate) fn mills(&self) -> bool {
        self.draws() && self.sum(Measure::Library) + self.sum(Measure::Pile) >= 0
    }

    fn sum(&self, of: Measure) -> i64 {
        let of = self.delta.iter().filter(|((measure, _), _)| *measure == of);
        of.map(|(_, change)| change).sum()
    }

    /// Every choice in the cycle was forced and no one passed while they could act.
    pub(crate) fn mandatory(&self) -> bool {
        self.drivers.is_empty() && self.responders.is_empty()
    }
}

/// The priority points of the turn being played.
#[derive(Debug, Clone, Default)]
pub(crate) struct Watch {
    scope: Option<(u32, Step)>,
    /// The points of the step the turn is in, among `marks`.
    in_step: usize,
    marks: Vec<Arc<Mark>>,
    taken: Vec<Arc<Taken>>,
    /// Answers dropped from the front of `taken`.
    dropped: usize,
    /// The loops offered this turn, by key, with how often.
    offered: BTreeMap<u64, u32>,
    turn: u32,
    /// Iterations run by shortcuts this turn.
    pub run: u32,
    /// This is a copy of the game that walks a loop to see whether it comes back (`engine/equal_run.rs`).
    pub proving: bool,
    /// Triggers that bring each other back without a priority point between them.
    pub(super) circle: super::circle::Circle,
    /// The run of answers nobody could refuse, whose rounds may differ.
    pub(crate) maze: super::maze::Maze,
}

impl Watch {
    /// Whether the points of the step could hold a cycle of passes alone by now, whose answers must say if they were
    /// forced: every one of `seats` players passes in such a cycle, and its last repeat follows two others.
    pub(crate) fn may_repeat(&self, seats: usize) -> bool {
        self.in_step >= (CYCLES - 1) * seats
    }

    /// Forgets the points: a loop must repeat its cycles again before it is found.
    pub(crate) fn clear(&mut self) {
        self.marks.clear();
        self.in_step = 0;
        self.taken.clear();
        self.dropped = 0;
        self.circle = super::circle::Circle::default();
        self.maze = super::maze::Maze::default();
    }

    /// The cards of triggers that bring each other back without end, once an answer given `how` brought `events` and no
    /// player got priority (`circle.rs`).
    pub(crate) fn circles(
        &mut self,
        state: &GameState,
        how: How,
        events: &[Event],
    ) -> Option<Vec<String>> {
        self.circle.note(state, how, events)
    }

    /// Whether losses of the game replaced one after the other, this one among them, go on without end.
    pub(crate) fn clteam_spared(&mut self) -> bool {
        self.circle.spared()
    }

    /// Forgets the triggers put on the stack: a player has priority.
    pub(crate) fn uncircled(&mut self) {
        self.circle = super::circle::Circle::default();
    }

    /// Notes an answer given.
    pub(crate) fn take(&mut self, taken: Taken) {
        if self.scope.is_some() {
            self.maze.take(taken.how, taken.kind);
            self.taken.push(Arc::new(taken));
        }
    }

    /// How often the loop `key` was offered this turn, counting this time.
    pub(crate) fn offered(&mut self, key: u64) -> u32 {
        let count = self.offered.entry(key).or_insert(0);
        *count += 1;
        *count - 1
    }

    /// Notes the priority point `state` stands at, `holder` holding priority, after the events `log`, and returns the loop
    /// it closes, if any.
    pub(crate) fn mark(&mut self, state: &GameState, holder: PlayerId, log: &Log) -> Option<Found> {
        let turn = state.turn();
        let scope = (turn.number(), turn.step());
        if self.turn != scope.0 {
            self.turn = scope.0;
            self.offered.clear();
            self.run = 0;
        }
        if self.scope != Some(scope) {
            // A loop of combats goes through the steps of one turn again; one of turns shows its player a new card in
            // each, so it is none.
            if self.scope.is_none_or(|(number, _)| number != scope.0) {
                self.clear();
            }
            self.in_step = 0;
            self.scope = Some(scope);
        }
        self.in_step += 1;
        // A pass of priority changes nothing a point holds, so the points of one round share it.
        let same =
            (self.marks.last()).filter(|mark| log.since_all(mark.log, crate::checked::keeps));
        let board = same.map_or_else(
            || Arc::new(Board::of(state)),
            |mark| Arc::clone(&mark.board),
        );
        debug_assert!(*board == Board::of(state), "a pass changed the board");
        self.marks.push(Arc::new(Mark {
            shape: shape::shape(state, holder),
            board,
            taken: self.dropped + self.taken.len(),
            next_object: state.next_object,
            log: log.len(),
            rng: state.rng_index(),
        }));
        if self.marks.len() > KEPT {
            self.marks.remove(0);
            let first = self.marks.first().map_or(self.dropped, |mark| mark.taken);
            let drop = first.saturating_sub(self.dropped).min(self.taken.len());
            self.taken.drain(..drop);
            self.dropped += drop;
        }
        (1..=MAX_PERIOD).find_map(|period| self.cycle(state, period))
    }

    /// The loop of `period` points that the last points close, if they repeat `CYCLES` times.
    fn cycle(&self, state: &GameState, period: usize) -> Option<Found> {
        let span = CYCLES * period;
        let last = self.marks.len().checked_sub(1)?;
        let first = last.checked_sub(span)?;
        let marks = &self.marks;
        if !(first..=last - period).all(|i| marks[i].shape == marks[i + period].shape) {
            return None;
        }
        // A loop logs something each cycle and goes through the stack or changes a count: a cast begun and backed out of
        // again and again is no loop. Nor is a cycle that draws a random number: its results are not predictable
        // (CR 732.2a).
        if marks[last].log == marks[last - period].log || marks[last].rng != marks[first].rng {
            return None;
        }
        // Each cycle makes as many objects as the one before.
        let ids = marks[last].next_object - marks[last - period].next_object;
        let made = |k: usize| {
            let (from, to) = (&marks[last - (k + 1) * period], &marks[last - k * period]);
            to.next_object - from.next_object
        };
        if (0..CYCLES).any(|k| made(k) != ids) {
            return None;
        }
        // Triggers that resolve one after another repeat nothing: the stack only empties. Most points of a turn that share
        // a shape are of this kind, and a shorter stack tells them without a count.
        if marks[last].board.height < marks[last - period].board.height {
            return None;
        }
        let [oldest, older, delta] = [0, 1, 2].map(|k| {
            let from = first + k * period;
            shape::delta(
                &marks[from].board.counts,
                &marks[from + period].board.counts,
            )
        });
        let cycle = &marks[last - period + 1..=last];
        // Fewer of one name while the stack stays as high empties it too.
        let empties = |((measure, _), change): &((Measure, u64), i64)| {
            *measure == Measure::Stack && *change < 0
        };
        if !shape::alike(&oldest, &older, &delta)
            || delta.iter().any(empties)
            || (delta.is_empty() && cycle.iter().all(|mark| mark.board.stack.is_empty()))
        {
            return None;
        }
        let relative = self.same_answers(&marks[first..=last], period)?;
        let from = &marks[last - period];
        let to = &marks[last];
        let worn = [0, 1, 2, 3].map(|k| marks[first + k * period].board.worn.as_slice());
        let taken = self.answers(from, to)?;
        let (drivers, responders) = free_players(taken);
        let cards = cards_of(state, &marks[last - period + 1..=last], taken);
        let mut shapes: Vec<u64> = marks[last - period + 1..=last]
            .iter()
            .map(|mark| mark.shape)
            .collect();
        shapes.sort_unstable();
        let key = shape::loop_key(&shapes);
        Some(Found {
            answers: taken
                .iter()
                .map(|taken| Taken::clone(taken))
                .zip(relative)
                .collect(),
            start: to.shape,
            delta,
            wear: shape::wear(state, &worn),
            points: marks[last - period..last]
                .iter()
                .map(|mark| (mark.taken - from.taken, mark.shape))
                .collect(),
            drivers,
            responders,
            cards,
            key,
            life: life_changes(from, to),
            ends_in: ends_in(state, from, to),
            unrefused: taken.iter().all(|answer| {
                answer.how != How::Chose
                    || matches!(answer.kind, "choose-targets" | "order-triggers")
            }),
            log: (from.log, to.log),
        })
    }

    /// The answers of the last cycle, each by what it names, when the cycles between `marks` were given the same ones; a
    /// choice between equals is the same whatever it named.
    fn same_answers(&self, marks: &[Arc<Mark>], period: usize) -> Option<Vec<Value>> {
        let last = marks.len().checked_sub(1)?;
        let window = marks[0].next_object;
        let mut answers: Option<Vec<Value>> = None;
        let mut seen: Option<Vec<Value>> = None;
        let mut rules: Option<Vec<Option<&Value>>> = None;
        for k in 0..CYCLES {
            let (from, to) = (&marks[last - (k + 1) * period], &marks[last - k * period]);
            let taken = self.answers(from, to)?;
            let cycle: Vec<Value> = taken
                .iter()
                .map(|taken| relative(&taken.answer, window, from.next_object))
                .collect::<Option<_>>()?;
            let told: Vec<Value> = (taken.iter().zip(&cycle))
                .map(|(taken, value)| {
                    if taken.equal {
                        Value::from(taken.kind)
                    } else {
                        value.clone()
                    }
                })
                .collect();
            let (Some(seen), Some(rules), Some(answers)) = (&seen, &rules, &mut answers) else {
                rules = Some(taken.iter().map(|taken| taken.every.as_ref()).collect());
                (seen, answers) = (Some(told), Some(cycle));
                continue;
            };
            if seen.len() != told.len() {
                return None;
            }
            for (at, now) in told.iter().enumerate() {
                if seen[at] != *now {
                    // An attack with one creature more is the same where it is one with every creature of its name.
                    let rule = rules[at].filter(|rule| taken[at].every.as_ref() == Some(*rule))?;
                    answers[at] = rule.clone();
                }
            }
        }
        answers
    }

    fn answers(&self, from: &Mark, to: &Mark) -> Option<&[Arc<Taken>]> {
        let start = from.taken.checked_sub(self.dropped)?;
        let end = to.taken.checked_sub(self.dropped)?;
        self.taken.get(start..end)
    }
}

/// How the life of each player changed between two points.
fn life_changes(from: &Mark, to: &Mark) -> Vec<super::LoopLife> {
    let lives = from.board.lives.iter().zip(&to.board.lives);
    lives
        .filter(|(before, after)| before.1 != after.1)
        .map(|(before, after)| super::LoopLife {
            player: before.0,
            change: after.1 - before.1,
        })
        .collect()
}

/// Who chose something in `taken`, and who passed while they could have acted, each in the order they did.
fn free_players(taken: &[Arc<Taken>]) -> (Vec<PlayerId>, Vec<PlayerId>) {
    let mut drivers = Vec::new();
    let mut responders = Vec::new();
    for answer in taken {
        match answer.how {
            How::Chose if !drivers.contains(&answer.player) => drivers.push(answer.player),
            How::Passed { could_act: true } if !responders.contains(&answer.player) => {
                responders.push(answer.player);
            }
            _ => {}
        }
    }
    (drivers, responders)
}

/// The cycles until every player who loses life or gets poison between the two points is out of what keeps them in the
/// game. One who is out of it and still there stays whatever is taken more (CR 104.3, 704.5a).
fn ends_in(state: &GameState, from: &Mark, to: &Mark) -> Option<u32> {
    let limit = i64::from(state.ruleset().poison_threshold());
    let lives = from.board.lives.iter().zip(&to.board.lives);
    let life = lives.filter_map(|(before, after)| cycles_to(after.1, before.1 - after.1));
    let poison = from.board.poison.iter().zip(&to.board.poison);
    let poison = poison.filter_map(|(before, after)| cycles_to(limit - after, after - before));
    let most = life.chain(poison).max()?;
    Some(u32::try_from(most).unwrap_or(u32::MAX))
}

/// How often `each` is taken from `left` before nothing is left; none where nothing is taken or nothing is left.
fn cycles_to(left: i64, each: i64) -> Option<i64> {
    (left > 0 && each > 0).then(|| (left + each - 1) / each)
}

/// The names of the objects on the stack at the cycle's points and of the sources of the abilities activated in it.
fn cards_of(state: &GameState, marks: &[Arc<Mark>], taken: &[Arc<Taken>]) -> Vec<String> {
    let mut names: Vec<String> = marks
        .iter()
        .flat_map(|mark| mark.board.stack.iter().map(|(name, _)| name.clone()))
        .collect();
    for answer in taken {
        if let Answer::Priority(PriorityAction::Activate(ability)) = &answer.answer
            && let Some(object) = state.object(ability.object)
        {
            names.push(object.card().name.clone());
        }
    }
    let mut seen = Vec::new();
    for name in names {
        if !seen.contains(&name) {
            seen.push(name);
        }
    }
    seen
}

/// `answer` as JSON with each object id made at or after `window` written relative to `base`, the first id of its
/// cycle, and the zone-change counter of an object as the one it has when the answer is given, so the answers of two
/// cycles compare equal; `None` when it cannot be written.
pub(crate) fn relative(answer: &Answer, window: u64, base: u64) -> Option<Value> {
    let mut value = serde_json::to_value(answer).ok()?;
    shift(&mut value, &|id| {
        (id >= window).then(|| Value::String(format!("@{}", i128::from(id) - i128::from(base))))
    });
    Some(value)
}

/// The answer `relative` wrote, with its relative ids made absolute against `base` and the counters of `state`.
pub(crate) fn absolute(state: &GameState, value: &Value, base: u64) -> Option<Answer> {
    let mut value = value.clone();
    restore(state, &mut value, base);
    serde_json::from_value(value).ok()
}

fn shift(value: &mut Value, map: &dyn Fn(u64) -> Option<Value>) {
    match value {
        Value::Number(number) => {
            if let Some(mapped) = number.as_u64().and_then(map) {
                *value = mapped;
            }
        }
        Value::Array(items) => items.iter_mut().for_each(|item| shift(item, map)),
        Value::Object(fields) => {
            if is_reference(fields) {
                fields.insert(COUNTER.to_owned(), Value::String(NOW.to_owned()));
            }
            // The position of an ability is no id, however high it is (that of a mana ability starts at 128).
            let ids = fields.iter_mut().filter(|(name, _)| *name != "ability");
            ids.for_each(|(_, item)| shift(item, map));
        }
        _ => {}
    }
}

/// The field of an `ObjectRef` that holds the zone-change counter.
const COUNTER: &str = "counter";

/// Stands for the zone-change counter an object has when an answer that refers to it is given: an answer names objects
/// as they are, and a loop may make a new object of a card each cycle (CR 400.7).
const NOW: &str = "@now";

/// Whether `fields` are those of an `ObjectRef`.
fn is_reference(fields: &serde_json::Map<String, Value>) -> bool {
    fields.len() == 2 && fields.contains_key("id") && fields.contains_key(COUNTER)
}

fn restore(state: &GameState, value: &mut Value, base: u64) {
    match value {
        Value::String(text) => {
            if let Some(offset) = text.strip_prefix('@').and_then(|n| n.parse::<i128>().ok())
                && let Ok(id) = u64::try_from(i128::from(base) + offset)
            {
                *value = Value::from(id);
            }
        }
        Value::Array(items) => {
            let items = items.iter_mut();
            items.for_each(|item| restore(state, item, base));
        }
        Value::Object(fields) => {
            let fields_of = fields.values_mut();
            fields_of.for_each(|item| restore(state, item, base));
            if is_reference(fields) && fields[COUNTER] == NOW {
                let id = fields["id"].as_u64().map(ObjectId);
                let now = id.and_then(|id| state.object(id));
                // An object that is gone leaves the word, which no answer is read from.
                if let Some(object) = now {
                    fields.insert(COUNTER.to_owned(), Value::from(object.counter()));
                }
            }
        }
        _ => {}
    }
}
