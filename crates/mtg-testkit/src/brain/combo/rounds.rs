//! How the seat goes round its own combo: it looks for a few plays of the pieces, mana abilities among them, after which
//! it has more of something and may do the same again ([`rounds`]), and with the mana that brings it looks for the play
//! that wins, or finds what wins ([`spend`]).

use std::collections::{HashMap, HashSet, VecDeque};

use mtg_cards::ability::Ability;
use mtg_cards::effect::Effect;
use mtg_core::card::CardType;
use mtg_core::ids::{ObjectId, PlayerId};
use mtg_engine::Engine;
use mtg_engine::abilities::AbilityRef;
use mtg_engine::decision::{Answer, DecisionKind, PriorityAction, PriorityOptions};
use mtg_engine::zones::Zone;

use super::super::knobs::{Rule, follows};
use super::super::priority;
use super::super::rules;
use super::super::seen::Seen;
use super::super::sim::{Horizon, Search};
use super::super::threat::traits;
use super::piece;
use super::table::Table;

/// The most turns of the pieces that are followed for a round that repeats, and how many are looked at in all.
const DEPTH: usize = 4;
const LOOKED: usize = 100;
/// The most plays a win may take in the simulation that shows it.
const PLAYS: usize = 240;
/// The simulations spent on the look for a round; the rest shows that it wins.
const EXPLORED: u32 = 120;
/// How many times as much is spent on a round that answers its own spells where the pieces may leave and come back.
const WIDER: u32 = 2;
/// The rounds a seat goes of a combo that does not kill by itself.
const MOST: i64 = 100;
/// The cards a seat leaves in its library when it goes round a combo that draws it.
const LAST_CARDS: i64 = 2;
/// The creatures of one turn of the pieces that tell triggers which bring each other.
const CROWD: i64 = 12;
/// The mana that floats beyond what any one card costs: it is there to be spent on a win.
pub const FLOATS: u32 = 12;

/// One play of a combo.
#[derive(Debug, Clone, PartialEq)]
pub struct Move {
    /// The play.
    pub play: PriorityAction,
    /// None on an empty stack; else it is made while the seat's own spell or ability before it still waits there, once so
    /// many objects above that one have resolved.
    pub reply: Option<u8>,
    /// The piece that makes it, by its place in the table: a copy of it or a new one plays the same where the first is gone.
    pub by: Option<u16>,
}

impl From<PriorityAction> for Move {
    fn from(play: PriorityAction) -> Move {
        Move {
            play,
            reply: None,
            by: None,
        }
    }
}

impl Move {
    /// `play` with the piece that makes it, as the seat of `seen` sees it.
    fn of(play: PriorityAction, seen: &Seen<'_>) -> Move {
        let object = match &play {
            PriorityAction::CastSpell(id) => Some(*id),
            PriorityAction::Activate(ability) => Some(ability.object),
            PriorityAction::ActivateMana(source) => Some(source.object),
            _ => None,
        };
        let by = object.and_then(|id| seen.card(id).and_then(piece));
        Move {
            by,
            ..Move::from(play)
        }
    }
}

/// The plays of a combo: some to begin with, then a round done over and over.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Script {
    lead: VecDeque<Move>,
    round: Vec<Move>,
    times: u32,
    /// Whether its rounds win: a loop they run into goes on until the opponents are dead.
    wins: bool,
    /// Whether its rounds bring cards: among them may be what wins.
    pub draws: bool,
    /// The pieces its effects are aimed at ([`super::going`]).
    pub pieces: Vec<u16>,
}

impl Script {
    /// The script of `plays` done once.
    pub fn once(plays: impl IntoIterator<Item = impl Into<Move>>) -> Script {
        Script {
            lead: plays.into_iter().map(Into::into).collect(),
            ..Script::default()
        }
    }

    /// Whether its next play answers the seat's own spell or ability.
    pub fn replies(&self) -> bool {
        let next = self.lead.front().or_else(|| {
            let again = self.times > 0;
            self.round.first().filter(|_| again)
        });
        next.is_some_and(|next| next.reply.is_some())
    }

    /// Lets one object of the stack resolve before the reply that comes next; whether the reply waits for that.
    pub fn lets_one_go(&mut self) -> bool {
        if self.lead.is_empty() {
            self.refill();
        }
        match self.lead.front_mut() {
            Some(Move {
                reply: Some(waits), ..
            }) if *waits > 0 => {
                *waits -= 1;
                true
            }
            _ => false,
        }
    }

    /// Begins the next round where the plays before it are done.
    fn refill(&mut self) {
        if self.lead.is_empty() && self.times > 0 {
            self.times -= 1;
            self.lead.extend(self.round.iter().cloned());
        }
    }

    /// The next play; none once it is over.
    pub fn pull(&mut self) -> Option<Move> {
        self.refill();
        self.lead.pop_front()
    }

    /// Whether nothing is left of it.
    pub fn is_over(&self) -> bool {
        self.lead.is_empty() && (self.times == 0 || self.round.is_empty())
    }

    /// The rounds the engine's shortcut runs at once: those still to go, none of which is given again, or `needed` where
    /// the rounds win, which leaves the script as it is.
    pub fn told(&mut self, needed: u32) -> u32 {
        if self.wins {
            return needed;
        }
        std::mem::take(&mut self.times)
    }

    /// Whether it wins, as far as the seat sees: it does so in its plays or by its rounds.
    pub fn may_win(&self) -> bool {
        self.wins || self.round.is_empty()
    }
}

/// What a seat has that a combo may bring without end.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
struct Stock {
    /// The life and libraries the opponents have lost, counted down.
    foes: i64,
    /// The mana in the pool and the untapped permanents that make some, which pay for a round as well.
    mana: i64,
    /// The power of its creatures.
    army: i64,
    /// Its creatures.
    crowd: i64,
    /// The cards in its hand.
    cards: i64,
    /// Its life.
    life: i64,
}

impl Stock {
    fn of(engine: &Engine, seat: PlayerId) -> Stock {
        let seen = Seen::new(engine.state(), seat);
        let whole = |n: usize| i64::try_from(n).unwrap_or(i64::MAX);
        let left = |player: PlayerId| {
            i64::from(seen.life(player).max(0)) + whole(seen.library_size(player))
        };
        let (mut army, mut crowd, mut untapped) = (0, 0, 0);
        for body in seen.bodies() {
            // A Treasure and a rock pay for a round as a land does.
            let source = body.is_land() || body.makes_mana && follows(Rule::Circles);
            if body.controller == seat && source && !body.tapped {
                untapped += 1;
            }
            if body.controller == seat && body.is_creature() {
                army += i64::from(body.power());
                crowd += 1;
            }
        }
        let pool = engine.state().player(seat).map_or(0, |p| p.mana().total());
        Stock {
            foes: -seen.opponents().into_iter().map(left).sum::<i64>(),
            mana: i64::from(pool) + untapped,
            army,
            crowd,
            cards: whole(seen.hand_size(seat)),
            life: i64::from(seen.life(seat)),
        }
    }

    /// What a round brought since `before`, the best of it first: how much, and how many rounds of it are worth going to
    /// the seat of `engine`; none when it brought nothing.
    fn gain(&self, before: &Stock, engine: &Engine, seat: PlayerId) -> Option<Gain> {
        let seen = Seen::new(engine.state(), seat);
        let need: i64 = seen
            .opponents()
            .iter()
            .map(|foe| i64::from(seen.life(*foe).max(0)))
            .sum();
        let foes = seen.opponents();
        let blockers = seen
            .bodies()
            .iter()
            .filter(|body| body.is_creature() && foes.contains(&body.controller))
            .count();
        let blockers = i64::try_from(blockers).unwrap_or(i64::MAX);
        let library = i64::try_from(seen.library_size(seat)).unwrap_or(i64::MAX);
        if self.cards > before.cards && library < LAST_CARDS && follows(Rule::Circles) {
            return None;
        }
        let ways = [
            (Good::Foes, self.foes - before.foes, i64::MAX),
            (Good::Mana, self.mana - before.mana, 2 * need + 20),
            (Good::Army, self.army - before.army, need),
            (Good::Cards, self.cards - before.cards, library / 3),
            (Good::Crowd, self.crowd - before.crowd, 20),
            (Good::Life, self.life - before.life, 200),
        ];
        // A round is paid for with life alone, and never with all of it.
        if self.mana < before.mana || self.life < before.life && self.life < 5 {
            return None;
        }
        let (good, each, wanted) = ways.into_iter().find(|(_, each, _)| *each > 0)?;
        let more = if good == Good::Army { blockers } else { 0 };
        let rounds = (wanted / each).saturating_add(1 + more).clamp(1, MOST);
        Some(Gain {
            good,
            rounds: u32::try_from(rounds).unwrap_or(1),
            each,
            wanted,
        })
    }
}

/// The kinds of things a combo brings.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Good {
    Foes,
    Mana,
    Army,
    Cards,
    Crowd,
    Life,
}

/// What a round brings, and how many of it a seat wants.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Gain {
    good: Good,
    rounds: u32,
    /// How much of it one round brought, and how much of it is enough.
    each: i64,
    wanted: i64,
}

/// The rounds until there is twice as much as `wanted`, where three rounds in a row brought `brought`: a crowd that doubles
/// is enough long before one that grows by the same.
fn until_enough(brought: [i64; 3], wanted: i64) -> u32 {
    let [first, before, each] = brought;
    if each <= before || before <= 0 {
        return u32::MAX;
    }
    let doubles = each - before > before - first;
    let (mut sum, mut last, mut rounds) = (0_i64, each, 1);
    while sum < wanted.saturating_mul(2) && rounds < 100 {
        // Each round brings more than the last, by the same factor or by as much.
        last = if doubles {
            (last.saturating_mul(each) / before).max(last + 1)
        } else {
            last + each - before
        };
        sum = sum.saturating_add(last);
        rounds += 1;
    }
    rounds
}

/// A table reached on the way to a round: the turns of the pieces that led to it, and what the seat had after each.
struct Reached {
    world: Engine,
    turns: Vec<Vec<Move>>,
    stocks: Vec<Stock>,
}

impl Reached {
    /// Whether the seat's own spell or ability still waits on the stack.
    fn held(&self) -> bool {
        !self.world.state().stack().is_empty()
    }
}

/// A few turns of the cards `pieces` and a round of the last of them that wins in the world redealt with `key`, or brings
/// more of something each time.
pub fn rounds(search: &mut Search, engine: &Engine, pieces: &[u16], key: u64) -> Option<Script> {
    looked_for(search, engine, pieces, key, false).or_else(|| {
        // Only then one that answers its own spells and abilities.
        let replies = follows(Rule::Echo) && search.can_simulate();
        replies.then(|| looked_for(search, engine, pieces, key, true))?
    })
}

/// [`rounds`], with `replies` those that answer the seat's own spells and abilities too.
fn looked_for(
    search: &mut Search,
    engine: &Engine,
    pieces: &[u16],
    key: u64,
    replies: bool,
) -> Option<Script> {
    let seat = search.seat();
    let mut world = engine.clone();
    world.redeal(seat, key);
    let stock = Stock::of(&world, seat);
    let first = standing(&world, stock);
    let mut tables: VecDeque<Reached> = VecDeque::new();
    tables.push_back(Reached {
        world,
        turns: Vec::new(),
        stocks: vec![stock],
    });
    let mut met = HashSet::from([first]);
    let wider = if replies && follows(Rule::Circles) {
        WIDER
    } else {
        1
    };
    let floor = search.left().saturating_sub(EXPLORED * wider);
    let mut looked = 0;
    let mut kept: Option<(Good, Script)> = None;
    while let Some(table) = tables.pop_front() {
        for (turn, waits) in next_turns(search, &table, pieces, replies) {
            looked += 1;
            if looked > LOOKED * wider as usize || search.left() <= floor {
                return kept.map(|(_, script)| script);
            }
            let mut turns = table.turns.clone();
            turns.push(turn.clone());
            let after = match all(search, &table.world, &turn, waits) {
                None | Some(Stepped::Over(false)) => continue,
                Some(Stepped::Over(true)) => return Some(Script::once(turns.concat())),
                Some(Stepped::On(after)) => after,
            };
            let stock = Stock::of(&after, seat);
            // Triggers that bring each other fill the table in one turn: there is no round to go.
            if !waits && heap(&table.stocks[0], &stock, &after, seat, replies) {
                return Some(Script::once(turns.concat()));
            }
            for start in (0..turns.len()).rev() {
                // A round ends as it began: with the stack empty, or with something of the seat's to answer.
                let answers = turns[start]
                    .first()
                    .is_some_and(|next| next.reply.is_some());
                if answers == after.state().stack().is_empty() {
                    continue;
                }
                let Some(gain) = stock.gain(&table.stocks[start], &after, seat) else {
                    continue;
                };
                let round = turns[start..].concat();
                let lead = turns[..start].concat();
                match repeated(search, &after, &round, &stock, gain) {
                    None => {}
                    Some(Went::Won(times)) => {
                        return Some(Script {
                            lead: lead.into(),
                            round,
                            times: times + 1,
                            wins: true,
                            ..Script::default()
                        });
                    }
                    Some(Went::On(times)) => {
                        let better = kept
                            .as_ref()
                            .is_none_or(|(good, _)| (gain.good as u8) < (*good as u8));
                        if better {
                            let script = Script {
                                lead: lead.into(),
                                round,
                                times: times + 1,
                                draws: gain.good == Good::Cards,
                                ..Script::default()
                            };
                            kept = Some((gain.good, script));
                        }
                        break;
                    }
                }
            }
            // Mana without end is as good as it gets short of a win.
            if kept.as_ref().is_some_and(|(good, _)| *good == Good::Mana) {
                return kept.map(|(_, script)| script);
            }
            // A table met before, an equipment carried back and forth, leads nowhere new.
            if turns.len() < DEPTH && met.insert(standing(&after, stock)) {
                let mut stocks = table.stocks.clone();
                stocks.push(stock);
                tables.push_back(Reached {
                    world: *after,
                    turns,
                    stocks,
                });
            }
        }
    }
    kept.map(|(_, script)| script)
}

/// Whether the seat has come by enough creatures since `before` to take the healthiest opponent out with them, by a play
/// that answers its own where it `replies`, or by so many that they bring each other.
fn heap(before: &Stock, now: &Stock, engine: &Engine, seat: PlayerId, replies: bool) -> bool {
    if follows(Rule::Circles) && now.crowd - before.crowd >= CROWD {
        return true;
    }
    if !replies {
        return false;
    }
    let seen = Seen::new(engine.state(), seat);
    let lives = seen.opponents().into_iter().map(|foe| seen.life(foe));
    let most = i64::from(lives.max().unwrap_or(i32::MAX));
    now.army - before.army >= most && now.crowd > before.crowd + 1
}

/// The next turns of the pieces from `table`, each with whether the seat then waits to answer it, which it does with
/// `replies` alone.
fn next_turns(
    search: &mut Search,
    table: &Reached,
    pieces: &[u16],
    replies: bool,
) -> Vec<(Vec<Move>, bool)> {
    let turns = if table.held() {
        replies_of(search, &table.world, pieces)
    } else {
        // A reply taps the lands itself, and without an untap to come there is no need to do so before.
        let lands = !follows(Rule::Circles) || !replies && untaps(&table.world, pieces);
        turns_of(&table.world, search.seat(), pieces, lands)
    };
    let mut ways = Vec::new();
    for turn in turns {
        // Mana abilities use no stack.
        let mana = matches!(
            turn.last(),
            Some(Move {
                play: PriorityAction::ActivateMana(_),
                reply: None,
                ..
            })
        );
        // Lands tapped in reply are for the rounds to come, while the spell still waits.
        let taps = |next: &Move| matches!(next.play, PriorityAction::ActivateMana(_));
        let lands = turn.len() > 1 && turn.iter().all(taps) && turn[0].reply.is_some();
        if !lands {
            ways.push((turn.clone(), false));
        }
        if replies && !mana {
            ways.push((turn, true));
        }
    }
    ways
}

/// Whether an effect of the cards `pieces` untaps something, or one of them is a land that may come and go.
fn untaps(engine: &Engine, pieces: &[u16]) -> bool {
    let state = engine.state();
    let known = Table::known();
    pieces.iter().any(|at| {
        let name = known.card(*at).map(|card| card.name);
        let mut objects = state.objects();
        let object = objects.find(|object| Some(object.card().name.as_str()) == name);
        object.is_some_and(|object| {
            let mut rules = object.card().rules.iter();
            let untap = |rule: &std::sync::Arc<Ability>| {
                let effects = rules::each(rule.effects());
                effects
                    .iter()
                    .any(|effect| matches!(effect, Effect::Untap { .. }))
            };
            object.card().types.contains(&CardType::Land) || rules.any(untap)
        })
    })
}

/// The events a play may bring for the price of one simulation; a play that brings more counts as several.
const A_SIMULATION: usize = 40;

/// The events of one round from which a combo that does not kill is too slow to go on with.
const ROUND_EVENTS: usize = 2_000;

/// The events by which the last round of a combo may be longer than its first, all rounds between them added.
const GROWTH: usize = 1_000;
/// [`GROWTH`] of rounds that grow by a few events only.
const SLOW_GROWTH: usize = 20_000;

/// The most rounds worth going when each brings `longer` more events than the one before: a storm of copies takes ever
/// longer to resolve. One event more is no growth: the mana that piles up brings it.
fn bearable(longer: usize) -> u32 {
    if longer <= 1 {
        return u32::MAX;
    }
    let growth = if longer <= 8 && follows(Rule::Circles) {
        SLOW_GROWTH
    } else {
        GROWTH
    };
    let rounds = growth.checked_div(longer).map_or(usize::MAX, usize::isqrt);
    u32::try_from(rounds.max(2)).unwrap_or(u32::MAX)
}

/// What tells one table on the way to a round from another: what the seat has, the permanents with their marks, and what
/// waits on the stack.
type Standing = (Stock, Vec<(ObjectId, bool, u32)>, Vec<ObjectId>);

/// What tells `engine`, where the seat has `stock`, from another table.
fn standing(engine: &Engine, stock: Stock) -> Standing {
    let state = engine.state();
    let field = state.zone(Zone::Battlefield).iter();
    let marks = field.filter_map(|id| {
        let status = state.object(*id)?.permanent()?;
        let counters = status.counters().map(|(_, count)| count).sum();
        Some((*id, status.tapped(), counters))
    });
    (stock, marks.collect(), state.stack().to_vec())
}

/// Where going round again led: to a win after so many rounds, or to that many rounds worth going.
enum Went {
    Won(u32),
    On(u32),
}

/// `round` done again from `world`, where the seat has `stock`: until it wins where it takes something from the opponents,
/// else twice more to see that it goes on.
fn repeated(
    search: &mut Search,
    world: &Engine,
    round: &[Move],
    stock: &Stock,
    gain: Gain,
) -> Option<Went> {
    let seat = search.seat();
    let kills = gain.good == Good::Foes;
    let most = if kills { PLAYS / round.len().max(1) } else { 2 };
    let mut world = Box::new(world.clone());
    let mut before = *stock;
    search.run_loops(if kills { u32::MAX } else { 0 });
    let mut went = None;
    let (mut last, mut each) = (usize::MAX, gain.each);
    for nth in 1..=most {
        if !search.can_simulate() {
            break;
        }
        let waits = round.first().is_some_and(|next| next.reply.is_some());
        match all(search, &world, round, waits) {
            Some(Stepped::Over(true)) => {
                went = Some(Went::Won(u32::try_from(nth).unwrap_or(u32::MAX)));
                break;
            }
            Some(Stepped::On(after)) => {
                let now = Stock::of(&after, seat);
                let more = now.gain(&before, &after, seat);
                let took = after.logged().saturating_sub(world.logged());
                let slow = !kills && took > ROUND_EVENTS;
                if more.is_none_or(|more| more.good != gain.good) || slow {
                    break;
                }
                before = now;
                world = after;
                if !kills && nth == most {
                    let enough = more
                        .filter(|_| follows(Rule::Circles))
                        .map_or(u32::MAX, |more| {
                            until_enough([gain.each, each, more.each], more.wanted)
                        });
                    let longer = bearable(took.saturating_sub(last));
                    went = Some(Went::On(gain.rounds.min(longer).min(enough)));
                }
                last = took;
                each = more.map_or(each, |more| more.each);
            }
            _ => break,
        }
    }
    search.run_loops(0);
    went
}

/// What `seat` may do now with the cards `pieces`: cast them from its hand, use their abilities, or tap what makes mana,
/// all but its lands and, with `lands`, all of it.
fn turns_of(engine: &Engine, seat: PlayerId, pieces: &[u16], lands: bool) -> Vec<Vec<Move>> {
    let Some(options) = offered(engine, seat, false) else {
        return Vec::new();
    };
    let seen = Seen::new(engine.state(), seat);
    let is_piece = |id: ObjectId| {
        let card = seen.card(id).and_then(piece);
        card.is_some_and(|card| pieces.contains(&card))
    };
    let mut turns: Vec<Vec<PriorityAction>> = Vec::new();
    for with_lands in [false, true] {
        if with_lands && !lands {
            continue;
        }
        let tapped = taps(&seen, options, with_lands);
        if !tapped.is_empty() && !turns.contains(&tapped) {
            turns.push(tapped);
        }
    }
    turns.extend(eats(options, is_piece).map(|play| vec![play]));
    let abilities = options.abilities.iter().filter(|a| is_piece(a.object));
    turns.extend(abilities.map(|ability| vec![PriorityAction::Activate(*ability)]));
    let spells = options.castable.iter().filter(|id| is_piece(**id));
    turns.extend(spells.map(|id| vec![PriorityAction::CastSpell(*id)]));
    let moves = |turn: Vec<PriorityAction>| {
        let moves = turn.into_iter().map(|play| Move::of(play, &seen));
        moves.collect()
    };
    turns.into_iter().map(moves).collect()
}

/// The mana abilities of the pieces that take more than a tap: one that exiles or sacrifices a creature (Food Chain).
fn eats(
    options: &PriorityOptions,
    is_piece: impl Fn(ObjectId) -> bool,
) -> impl Iterator<Item = PriorityAction> {
    let more = options.mana_abilities.iter().filter(move |option| {
        let takes = option.sacrifice || option.exile || option.tapless;
        takes && follows(Rule::Circles) && is_piece(option.source.object)
    });
    let mut met: Vec<ObjectId> = Vec::new();
    let first = more.filter(move |option| {
        let new = !met.contains(&option.source.object);
        met.push(option.source.object);
        new
    });
    first.map(|option| PriorityAction::ActivateMana(option.source))
}

/// The most objects that resolve above the seat's own spell or ability before it is answered.
const LET_GO: u8 = 2;
/// The same where each of them brings something (the copies of a ritual, a Treasure for each).
const LET_GO_ON: u8 = 6;

/// What the seat may do with the cards `pieces` while its own spell or ability waits on the stack of `engine`: cast one,
/// use an ability, or tap one for mana, now or once an object or two above it have resolved.
fn replies_of(search: &mut Search, engine: &Engine, pieces: &[u16]) -> Vec<Vec<Move>> {
    let seat = search.seat();
    let mut found = Vec::new();
    let mut world = Box::new(engine.clone());
    let most = if follows(Rule::Circles) {
        LET_GO_ON
    } else {
        LET_GO
    };
    let mut stock = Stock::of(engine, seat);
    for waits in 0..=most {
        if waits > 0 {
            match step(search, &world, &PriorityAction::Pass, true) {
                Some(Stepped::On(after)) => world = after,
                _ => break,
            }
            let now = Stock::of(&world, seat);
            if std::mem::replace(&mut stock, now) == now && waits > LET_GO {
                continue;
            }
        }
        let Some(options) = offered(&world, seat, true) else {
            break;
        };
        let seen = Seen::new(world.state(), seat);
        let is_piece = |id: ObjectId| {
            let card = seen.card(id).and_then(piece);
            card.is_some_and(|card| pieces.contains(&card))
        };
        let spells = options.castable.iter().filter(|id| is_piece(**id));
        let abilities = options.abilities.iter().filter(|a| is_piece(a.object));
        let plays = spells
            .map(|id| PriorityAction::CastSpell(*id))
            .chain(abilities.map(|ability| PriorityAction::Activate(*ability)))
            .chain(taps(&seen, options, false))
            .chain(eats(options, is_piece));
        found.extend(plays.map(|play| {
            vec![Move {
                reply: Some(waits),
                ..Move::of(play, &seen)
            }]
        }));
        // All the lands at once: one that leaves and comes back is tapped in every round.
        let lands = taps(&seen, options, true);
        if follows(Rule::Circles) && !lands.is_empty() && waits <= LET_GO {
            let tapped = lands.into_iter().enumerate().map(|(nth, play)| Move {
                reply: Some(if nth == 0 { waits } else { 0 }),
                ..Move::of(play, &seen)
            });
            found.push(tapped.collect());
        }
    }
    found
}

/// The mana abilities that tap what makes mana for nothing but the tap, the best of each permanent; with `lands` those of
/// lands too.
fn taps(seen: &Seen<'_>, options: &PriorityOptions, lands: bool) -> Vec<PriorityAction> {
    let mut best: HashMap<ObjectId, (usize, usize)> = HashMap::new();
    for (at, option) in options.mana_abilities.iter().enumerate() {
        let land = seen
            .body(option.source.object)
            .is_none_or(|body| body.is_land());
        if option.sacrifice || option.exile || option.tapless || land && !lands {
            continue;
        }
        let made = usize::try_from(option.count).unwrap_or(0) + option.also.len();
        let entry = best.entry(option.source.object).or_insert((made, at));
        if made > entry.0 {
            *entry = (made, at);
        }
    }
    let mut chosen: Vec<usize> = best.into_values().map(|(_, at)| at).collect();
    chosen.sort_unstable();
    let source = |at: usize| options.mana_abilities.get(at).map(|option| option.source);
    chosen
        .into_iter()
        .filter_map(source)
        .map(PriorityAction::ActivateMana)
        .collect()
}

/// The options of `seat` at priority with nothing on the stack, or, where its own object is `held`, with that on top.
fn offered(engine: &Engine, seat: PlayerId, held: bool) -> Option<&PriorityOptions> {
    let asked = engine.decision().filter(|asked| asked.player == seat)?;
    let state = engine.state();
    let top = state.stack().last().and_then(|id| state.object(*id));
    let stands = top.map(mtg_engine::object::GameObject::controller) == held.then_some(seat);
    match &asked.kind {
        DecisionKind::Priority(options) if stands => Some(options),
        _ => None,
    }
}

/// The play `seat` makes now for `next`, with nothing on the stack or as a reply with its own object on top: that play, or
/// the same one of another object of the same piece (a copy, a card that came back as a new one); none when it can do
/// neither.
pub fn plays_now(engine: &Engine, seat: PlayerId, next: &Move) -> Option<PriorityAction> {
    let options = offered(engine, seat, next.reply.is_some())?;
    let stands = match &next.play {
        PriorityAction::CastSpell(id) => options.castable.contains(id),
        PriorityAction::Activate(ability) => options.abilities.contains(ability),
        PriorityAction::ActivateMana(source) => options
            .mana_abilities
            .iter()
            .any(|option| option.source == *source),
        _ => false,
    };
    if stands {
        return Some(next.play.clone());
    }
    let by = next.by.filter(|_| follows(Rule::Circles))?;
    let seen = Seen::new(engine.state(), seat);
    let same = |id: ObjectId| seen.card(id).and_then(piece) == Some(by);
    match &next.play {
        PriorityAction::CastSpell(_) => {
            let other = options.castable.iter().find(|id| same(**id));
            other.map(|id| PriorityAction::CastSpell(*id))
        }
        PriorityAction::Activate(ability) => {
            let does = |other: &&AbilityRef| other.ability == ability.ability && same(other.object);
            let other = options.abilities.iter().find(does);
            other.map(|other| PriorityAction::Activate(*other))
        }
        PriorityAction::ActivateMana(source) => {
            let makes = options.mana_abilities.iter().map(|option| option.source);
            let other = makes
                .filter(|other| other.ability == source.ability)
                .find(|other| same(other.object));
            other.map(PriorityAction::ActivateMana)
        }
        _ => None,
    }
}

/// A game after a play: over, won or not, or going on.
pub enum Stepped {
    /// Over, and whether the seat won.
    Over(bool),
    /// Going on.
    On(Box<Engine>),
}

/// `world` once `play` and all it brings has resolved, or, where the seat `waits` to answer its own spell or ability, once
/// it has priority again.
pub fn step(
    search: &mut Search,
    world: &Engine,
    play: &PriorityAction,
    waits: bool,
) -> Option<Stepped> {
    let horizon = if waits {
        Horizon::Reply
    } else {
        Horizon::Settle
    };
    let (_, mut after) = search.played(world, Answer::Priority(play.clone()), horizon)?;
    let took = after.logged().saturating_sub(world.logged());
    search.charge(u32::try_from(took / A_SIMULATION).unwrap_or(u32::MAX));
    if let Some(won) = Seen::new(after.state(), search.seat()).over() {
        return Some(Stepped::Over(won));
    }
    after.read_all();
    Some(Stepped::On(Box::new(after)))
}

/// `world` once each of `plays` has resolved, the last one only up to the seat's next chance to answer it where the seat
/// then `waits`; none when one of them cannot be done.
fn all(search: &mut Search, world: &Engine, plays: &[Move], waits: bool) -> Option<Stepped> {
    let mut world = Box::new(world.clone());
    for (at, next) in plays.iter().enumerate() {
        for _ in 0..next.reply.unwrap_or(0) {
            match step(search, &world, &PriorityAction::Pass, true)? {
                Stepped::On(after) => world = after,
                over @ Stepped::Over(_) => return Some(over),
            }
        }
        let play = plays_now(&world, search.seat(), next)?;
        let answered = plays
            .get(at + 1)
            .map_or(waits, |after| after.reply.is_some());
        match step(search, &world, &play, answered)? {
            Stepped::On(after) => world = after,
            over @ Stepped::Over(_) => return Some(over),
        }
    }
    // One that was to be answered and is gone already is another play.
    (waits != world.state().stack().is_empty()).then_some(Stepped::On(world))
}

/// The play that wins the game for the seat at once, in the world redealt with `key`.
pub fn wins_at_once(search: &mut Search, engine: &Engine, key: u64) -> Option<Script> {
    let options = offered(engine, search.seat(), false)?;
    let mut world = engine.clone();
    world.redeal(search.seat(), key);
    let seen = Seen::new(engine.state(), search.seat());
    let mut plays = priority::plays(&seen, options).into_iter();
    plays.find_map(|play| {
        let won = matches!(
            step(search, &world, &play, false),
            Some(Stepped::Over(true))
        );
        won.then(|| Script::once([play]))
    })
}

/// What the seat does with the mana that floats: the play that wins, else the one that hurts its opponents most, makes the
/// most creatures or finds the most cards; none when nothing does any of these.
pub fn spend(search: &mut Search, engine: &Engine, key: u64) -> Option<Script> {
    let seat = search.seat();
    let options = offered(engine, seat, false)?;
    let mut world = engine.clone();
    world.redeal(seat, key);
    let before = Stock::of(&world, seat);
    let seen = Seen::new(engine.state(), seat);
    let mut best: Option<(i64, Script)> = None;
    for play in priority::plays(&seen, options) {
        let after = match step(search, &world, &play, false) {
            None | Some(Stepped::Over(false)) => continue,
            Some(Stepped::Over(true)) => return Some(Script::once([play])),
            Some(Stepped::On(after)) => after,
        };
        let now = Stock::of(&after, seat);
        let finds = matches!(&play, PriorityAction::CastSpell(id)
            if seen.card(*id).is_some_and(|card| traits(card).tutor));
        let worth = 4 * (now.foes - before.foes)
            + 3 * (now.army - before.army)
            + 5 * (now.cards - before.cards)
            + i64::from(finds) * 6
            + (now.life - before.life).min(0) * 2;
        if worth <= 0 || best.as_ref().is_some_and(|(held, _)| worth <= *held) {
            continue;
        }
        // An ability that hurts is used until it kills.
        let round = vec![Move::from(play)];
        let again = now.gain(&before, &after, seat).filter(|gain| {
            gain.good == Good::Foes && matches!(round[0].play, PriorityAction::Activate(_))
        });
        if let Some(gain) = again
            && let Some(Went::Won(times)) = repeated(search, &after, &round, &now, gain)
        {
            return Some(Script {
                round,
                times: times + 1,
                wins: true,
                ..Script::default()
            });
        }
        if let Some(script) = matches!(round[0].play, PriorityAction::CastSpell(_))
            .then(|| then_kills(search, &after, &now, &round))
            .flatten()
        {
            return Some(script);
        }
        best = Some((worth, Script::once(round)));
    }
    best.map(|(_, script)| script)
}

/// The script of `lead`, which led to `world`, and an ability of the permanent it cast that kills when used over and over
/// (the counters of Walking Ballista).
fn then_kills(search: &mut Search, world: &Engine, stock: &Stock, lead: &[Move]) -> Option<Script> {
    let seat = search.seat();
    let cast = |id: ObjectId| {
        let mut plays = lead.iter().map(|next| &next.play);
        plays.any(|play| *play == PriorityAction::CastSpell(id))
    };
    let options = offered(world, seat, false)?;
    let abilities = options.abilities.iter().filter(|a| cast(a.object));
    abilities
        .copied()
        .collect::<Vec<_>>()
        .into_iter()
        .find_map(|ability| {
            let round = vec![Move::from(PriorityAction::Activate(ability))];
            let times = match step(search, world, &round[0].play, false)? {
                Stepped::Over(true) => Some(1),
                Stepped::Over(false) => None,
                Stepped::On(after) => {
                    let now = Stock::of(&after, seat);
                    let gain = now.gain(stock, &after, seat);
                    let gain = gain.filter(|gain| gain.good == Good::Foes)?;
                    match repeated(search, &after, &round, &now, gain)? {
                        Went::Won(times) => Some(times + 1),
                        Went::On(_) => None,
                    }
                }
            };
            times.map(|times| Script {
                lead: lead.to_vec().into(),
                round,
                times,
                wins: true,
                ..Script::default()
            })
        })
}

#[cfg(test)]
mod tests {
    //! Goal: a script gives its lead once and then its round as often as told, whatever their lengths, and the rounds the
    //! engine's shortcut runs at once are not given again.
    use rstest::rstest;

    use super::*;

    /// A play that tells which one it is.
    fn play(at: u32) -> Move {
        PriorityAction::CastSpell(ObjectId(u64::from(at))).into()
    }

    fn script(lead: u32, round: u32, times: u32) -> Script {
        Script {
            lead: (0..lead).map(play).collect(),
            round: (100..100 + round).map(play).collect(),
            times,
            ..Script::default()
        }
    }

    #[rstest]
    fn the_lead_comes_once_and_the_round_as_often_as_told(
        #[values(0, 1, 3)] lead: u32,
        #[values(0, 1, 2)] round: u32,
        #[values(0, 1, 5)] times: u32,
    ) {
        let mut going = script(lead, round, times);
        let mut given = Vec::new();
        while let Some(next) = going.pull() {
            given.push(next);
            assert!(given.len() < 100, "it never ends");
        }
        let rounds = (0..times).flat_map(|_| (100..100 + round).map(play));
        let wanted: Vec<_> = (0..lead).map(play).chain(rounds).collect();
        assert_eq!(given, wanted);
        assert!(going.is_over());
    }

    #[rstest]
    fn rounds_told_at_once_are_not_given_again(#[values(1, 2, 7)] times: u32) {
        let mut going = script(0, 2, times);
        going.pull();
        assert_eq!(going.told(50), times - 1);
        // The round that was begun is still finished.
        assert_eq!(going.pull(), Some(play(101)));
        assert_eq!(going.pull(), None);
    }

    /// A reply lets the objects above resolve first, one at each priority, in every round anew.
    #[rstest]
    fn a_reply_waits_its_turn_in_every_round(
        #[values(0, 1, 2)] waits: u8,
        #[values(1, 3)] times: u32,
    ) {
        let mut going = script(1, 0, times);
        going.round = vec![Move {
            reply: Some(waits),
            ..play(100)
        }];
        assert!(!going.replies());
        assert_eq!(going.pull(), Some(play(0)));
        for _ in 0..times {
            assert!(going.replies());
            for _ in 0..waits {
                assert!(going.lets_one_go());
            }
            assert!(!going.lets_one_go());
            assert_eq!(going.pull().map(|next| next.play), Some(play(100).play));
        }
        assert!(going.is_over() && !going.replies());
    }

    /// Rounds that stay the same are not cut short, and the longer each is than the last the fewer there are.
    #[rstest]
    #[case::the_same(0, u32::MAX)]
    #[case::a_little(1, u32::MAX)]
    #[case::a_little_more(2, 22)]
    #[case::a_copy_more(6, 12)]
    #[case::far_more(5_000, 2)]
    fn rounds_that_grow_are_few(#[case] longer: usize, #[case] rounds: u32) {
        assert_eq!(bearable(longer), rounds);
    }

    /// Rounds that bring the same each time are not cut short; those that bring ever more end once there is enough.
    #[rstest]
    #[case::the_same([5, 5, 5], u32::MAX)]
    #[case::fewer([5, 5, 3], u32::MAX)]
    #[case::nothing_before([0, 0, 3], u32::MAX)]
    #[case::twice_as_many([2, 4, 8], 4)]
    #[case::one_more([3, 4, 5], 10)]
    fn a_crowd_that_multiplies_is_soon_enough(#[case] brought: [i64; 3], #[case] rounds: u32) {
        assert_eq!(until_enough(brought, 40), rounds);
    }

    /// A loop on the way to a win runs as often as the table needs and takes no round of the script.
    #[rstest]
    fn a_winning_script_goes_on_after_a_loop(#[values(1, 2, 7)] times: u32) {
        let mut going = Script {
            wins: true,
            ..script(0, 1, times)
        };
        assert_eq!(going.told(50), 50);
        assert_eq!(std::iter::from_fn(|| going.pull()).count(), times as usize);
    }
}
