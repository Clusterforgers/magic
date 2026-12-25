//! How a bot answers a loop offer: a loop that never ends by itself is a draw, one that helps the seat runs a sensible
//! number of times (to its end when it ends by itself), and one that does not help is stopped. A loop that grows
//! without end runs once a turn: offered again it is stopped, and the choice that drives it is declined
//! ([`declined`]), as is any offer taken often enough in one turn ([`Again`]); a source that must be given a target or
//! an object is given another one instead.

use std::hash::{Hash, Hasher};

use mtg_core::card::Supertype;
use mtg_core::ids::{ObjectId, PlayerId};
use mtg_engine::choose::{CardsChoice, Target, TargetChoice, YesNoChoice};
use mtg_engine::decision::{Answer, Decision, DecisionKind};
use mtg_engine::hash::StableHasher;
use mtg_engine::loops::{LoopAnswer, LoopOptions, LoopStep};
use mtg_engine::zones::Zone;
use mtg_engine::{Engine, Event, GameState};

use crate::brain::choices::pick_cards;
use crate::brain::seen::Seen;
use crate::brain::sim::durable;
use crate::brain::targets::{rank_targets, target_answer};

/// Iterations a bot runs of a loop that grows without end, once a turn.
pub const GROWING: u32 = 100;

/// Times a turn a bot takes the same offer in the same position.
pub const AGAIN: usize = 3;

/// Offers of one source, by its name, a bot takes in a turn, not counting those that hurt its opponents.
pub const OFFERS: usize = 30;

/// Rounds a turn a seat aims triggers of one name at permanents of one name, when each comes from a new object and what
/// the one before was aimed at is still in play.
pub const AIMS: usize = 5;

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
    let mut options = options.clone();
    options
        .per_iteration
        .tokens
        .retain(|tokens| !legendary(state, &tokens.name));
    let options = &options;
    if !mtg_engine::spotlight::is_boss_side(state, seat) {
        return loop_answer(seat, options);
    }
    if options.max == 0 || loop_worth(seat, &options.per_iteration) <= 0 {
        return Answer::Loop(LoopAnswer::Stop);
    }
    Answer::Loop(LoopAnswer::Repeat(BOSS_LOOP_CAP.min(options.max)))
}

/// Whether a permanent called `name` is legendary: one more of it does not stay beside it.
fn legendary(state: &GameState, name: &str) -> bool {
    let objects = state.zone(Zone::Battlefield).iter();
    objects.filter_map(|id| state.object(*id)).any(|object| {
        let card = object.card();
        card.name == name && card.supertypes.contains(&Supertype::Legendary)
    })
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
    aimed: Vec<Aimed>,
}

/// How often sources of one name took objects of one name, where their player had to give them one.
#[derive(Debug, Clone)]
struct Aimed {
    source: String,
    target: String,
    /// The source that asked last.
    from: ObjectId,
    /// What it took.
    took: ObjectId,
    rounds: usize,
    /// The rounds that found the object of the round before still in play.
    stood: usize,
    /// Triggers of the name are aimed elsewhere for the rest of the turn.
    worn: bool,
    /// What had resolved this turn the last time: triggers that go on the stack together are one round.
    resolved: usize,
    /// The least the seat's opponents had left to lose: a round that takes more is not counted.
    least: usize,
}

impl Again {
    /// The refusal of the offer `decision` makes once the seat has taken it [`AGAIN`] times in this position or
    /// [`OFFERS`] times from sources of its name this turn; until then the offer is noted as taken.
    pub fn declined(&mut self, engine: &Engine, decision: &Decision) -> Option<Answer> {
        let (source, no) = refusal(decision)?;
        self.begin(engine);
        let here = position(engine, decision.player, source);
        if self.taken.iter().filter(|taken| **taken == here).count() >= AGAIN {
            return Some(no);
        }
        self.taken.push(here);
        self.offers.refused(engine, decision, OFFERS)
    }

    /// Forgets the turn before.
    fn begin(&mut self, engine: &Engine) {
        let turn = engine.state().turn().number();
        if self.turn != turn {
            *self = Again {
                turn,
                ..Again::default()
            };
        }
    }

    /// The answer to `decision` when it makes its player take an object ([`forced`]) and may so bring itself back for
    /// ever, as sources of its name took objects of one name too often this turn: the best of the others on that side.
    /// Without another it goes on: a rule the player cannot turn down leaves no other answer.
    pub fn elsewhere(&mut self, engine: &Engine, decision: &Decision) -> Option<Answer> {
        let (id, open) = forced(decision)?;
        self.begin(engine);
        let (source, held) = (name(engine, id)?, &self.aimed);
        let aimed = |object: ObjectId| {
            let target = name(engine, object)?;
            let known = |aimed: &&Aimed| aimed.target == target && aimed.source == source;
            held.iter().find(known)
        };
        let spent = |object: ObjectId| {
            aimed(object).is_some_and(|aimed| aimed.worn || aimed.rounds >= OFFERS)
        };
        let worn = open.iter().copied().find(|object| spent(*object))?;
        let seen = Seen::new(engine.state(), decision.player);
        let side = |object: ObjectId| {
            engine
                .state()
                .object(object)
                .map(|object| seen.is_teammate(object.controller()))
        };
        let left = |object: ObjectId| !spent(object) && side(object) == side(worn);
        match &decision.kind {
            DecisionKind::ChooseTargets(options) => {
                let mut options = options.clone();
                options
                    .legal
                    .retain(|target| matches!(target, Target::Object(object) if left(object.id)));
                let best = rank_targets(&seen, &options).first().copied()?;
                Some(target_answer(&options, vec![best]))
            }
            DecisionKind::ChooseCards(options) => {
                let mut options = options.clone();
                options.from.retain(|card| left(*card));
                let any = !options.from.is_empty();
                any.then(|| Answer::ChooseCards(CardsChoice(pick_cards(&seen, &options))))
            }
            _ => None,
        }
    }

    /// Notes the object `answer` takes for a question that asks for one ([`forced`]).
    pub fn note(&mut self, engine: &Engine, decision: &Decision, answer: &Answer) {
        let Some((from, _)) = forced(decision) else {
            return;
        };
        let taken = match answer {
            Answer::ChooseTargets(TargetChoice::Targets(targets)) => match targets.first() {
                Some(Target::Object(object)) => Some(object.id),
                _ => None,
            },
            Answer::ChooseCards(CardsChoice(cards)) => cards.first().copied(),
            _ => None,
        };
        let taken = taken.and_then(|object| Some((object, name(engine, object)?)));
        let (Some(source), Some((took, target))) = (name(engine, from), taken) else {
            return;
        };
        self.begin(engine);
        let (resolved, left) = (resolved(engine), left_to_lose(engine, decision.player));
        let targets = matches!(decision.kind, DecisionKind::ChooseTargets(_));
        // One name at a time: what was worn out first is what brought the triggers, and the others use them up.
        let first = targets
            && !self
                .aimed
                .iter()
                .any(|aimed| aimed.worn && aimed.source == source);
        let known = |aimed: &&mut Aimed| aimed.target == target && aimed.source == source;
        match self.aimed.iter_mut().find(known) {
            Some(aimed) => {
                if aimed.resolved != resolved && left >= aimed.least {
                    aimed.rounds += 1;
                    aimed.stood += usize::from(stands(engine, aimed.took));
                }
                // A new source of the name each round, and what the last one took still there, is how a trigger brings
                // itself back; removal that clears a table of tokens leaves none of them.
                aimed.worn |= first && aimed.from != from && aimed.stood >= AIMS;
                aimed.took = took;
                aimed.resolved = resolved;
                aimed.from = from;
                aimed.least = aimed.least.min(left);
            }
            None => self.aimed.push(Aimed {
                source: source.to_owned(),
                target: target.to_owned(),
                from,
                took,
                rounds: 1,
                stood: 0,
                worn: false,
                resolved,
                least: left,
            }),
        }
    }
}

/// Whether `object` is in play.
fn stands(engine: &Engine, object: ObjectId) -> bool {
    let object = engine.state().object(object);
    object.is_some_and(|object| object.zone() == Zone::Battlefield)
}

/// The object that asks and the objects it may take, when `decision` makes its player take one: the one target of a
/// trigger or the one object of a choice.
fn forced(decision: &Decision) -> Option<(ObjectId, Vec<ObjectId>)> {
    match &decision.kind {
        DecisionKind::ChooseTargets(options) => {
            let single = options.min == 1 && options.max == 1 && options.apart.is_empty();
            let plain = options.together.is_none() && options.total.is_none();
            let objects = options.legal.iter().filter_map(|target| match target {
                Target::Object(object) => Some(object.id),
                Target::Player(_) => None,
            });
            (options.triggered && single && plain).then(|| (options.source, objects.collect()))
        }
        DecisionKind::ChooseCards(options) => {
            let single = options.min == 1 && options.max == 1 && !options.can_cancel;
            let plain = options.total.is_none() && options.groups.is_empty();
            (single && plain).then(|| (options.source, options.from.clone()))
        }
        _ => None,
    }
}

/// The name of the object `id`, which a token keeps once it has ceased to exist: its trigger still asks.
fn name(engine: &Engine, id: ObjectId) -> Option<&str> {
    let here = engine.state().object(id);
    here.map(|object| object.card().name.as_str()).or_else(|| {
        engine.events().iter().rev().find_map(|event| match event {
            Event::TokenCreated(token) if token.object == id => Some(token.name.as_str()),
            _ => None,
        })
    })
}

/// How many spells and abilities have resolved this turn.
fn resolved(engine: &Engine) -> usize {
    let turn = engine.events().iter().rev();
    turn.take_while(|event| !matches!(event, Event::TurnBegan { .. }))
        .filter(|event| matches!(event, Event::ResolutionEnded { .. }))
        .count()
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
        let (player, source) = (decision.player, name(engine, source)?);
        let left = left_to_lose(engine, player);
        let known = |taken: &&mut Taken| taken.player == player && taken.source == source;
        let Some(taken) = self.0.iter_mut().find(known) else {
            self.0.push(Taken {
                player,
                source: source.to_owned(),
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
    name(engine, source).hash(&mut hasher);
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
                let cards = &offer.options.cards;
                if name(engine, source).is_some_and(|name| cards.iter().any(|card| card == name)) {
                    return true;
                }
            }
            _ => {}
        }
    }
    false
}
