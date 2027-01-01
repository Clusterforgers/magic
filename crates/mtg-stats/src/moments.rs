//! The moments of a game: the stretches of its replay worth seeing again, found in the notes of the one fold that also
//! counts the facts (`docs/replays.md`, Moments).
//!
//! Candidates of every kind are gathered step by step, weighed, and then picked one after another: each further one of
//! a kind, and one close to another, counts for less, so a game keeps the best of each sort over its whole length.

use std::collections::{BTreeMap, BTreeSet, HashSet};

use mtg_core::ids::{ObjectId, PlayerId};
use mtg_core::teams::TeamMode;
use mtg_engine::{Event, GameResult};
use mtg_protocol::chat::ChatWho;
use mtg_protocol::rest::{MomentKind, ReplayMoment, ReplayReaction};

use crate::facts::GameFacts;
use crate::fold::Fold;
use crate::notes::{Note, Noted, Notes};
use crate::table::Table;

/// The most moments a game keeps.
pub const MOST_MOMENTS: usize = 8;

/// The most of one kind; a player going out always counts.
const MOST_OF_A_KIND: usize = 2;
/// What a candidate must still weigh when it is picked.
const LEAST_WEIGHT: u32 = 30;
/// A game tells at least this many where it has them, whatever they weigh.
const FEW_MOMENTS: usize = 3;
/// A stretch begins at most this many steps before it ends.
const LONGEST: u32 = 12;
/// Permanents other than lands that leave at once, and their share of all on the table, that make a board wipe.
const WIPE_LEAST: usize = 3;
/// Creatures that enter at once.
const SWARM_LEAST: usize = 3;
/// Cards one seat draws at once.
const DRAW_LEAST: u32 = 3;
/// Spells one seat casts in one turn.
const STORM_LEAST: u32 = 4;
/// The mana value from which a countered or taken card matters.
const WORTH_LEAST: u32 = 3;
/// The share of a player's starting life, in percent, that a hit takes at least.
const HIT_LEAST: u32 = 20;

/// What each further person who reacted to a moment adds to its weight, and the most they add together.
const REACTION_WORTH: u32 = 12;
const REACTIONS_WORTH: u32 = 36;
/// People react a little after it happened: so many steps later still count.
const REACTS_LATE: u32 = 2;

/// The moments of the game at `table` whose whole log is `events`, in the order of its replay's steps
/// ([`crate::cut`]).
pub fn moments<'e>(
    table: &Table,
    events: impl IntoIterator<Item = &'e Event>,
) -> Vec<ReplayMoment> {
    facts_and_moments(table, events).1
}

/// [`moments`] of a game whose people showed the table `reactions`. A moment others reacted to weighs more, by the people
/// and not by the presses; whose moment it is cannot raise it.
pub fn moments_reacted<'e>(
    table: &Table,
    events: impl IntoIterator<Item = &'e Event>,
    reactions: &[ReplayReaction],
) -> Vec<ReplayMoment> {
    let mut state = Fold::with_notes(table);
    for event in events {
        state.event(event);
    }
    let (_, notes) = state.finish_with_notes();
    let mut found = Finder::new(table).find(&notes);
    for one in &mut found {
        let near = one.from..=one.to.saturating_add(REACTS_LATE);
        let people: HashSet<ChatWho> = reactions
            .iter()
            .filter(|reaction| near.contains(&reaction.step))
            .map(|reaction| reaction.by.who)
            .filter(|who| *who != ChatWho::Seat(one.seat))
            .collect();
        let people = u32::try_from(people.len()).unwrap_or(u32::MAX);
        let more = people.saturating_mul(REACTION_WORTH).min(REACTIONS_WORTH);
        one.weight = one.weight.saturating_add(more).min(100);
    }
    pick(found, notes.step())
}

/// The facts and the moments of a game from one fold.
pub fn facts_and_moments<'e>(
    table: &Table,
    events: impl IntoIterator<Item = &'e Event>,
) -> (GameFacts, Vec<ReplayMoment>) {
    let mut state = Fold::with_notes(table);
    for event in events {
        state.event(event);
    }
    let (facts, notes) = state.finish_with_notes();
    let found = pick(Finder::new(table).find(&notes), notes.step());
    (facts, found)
}

/// Picks the moments to keep out of `found`, in the order of the replay; `last` is the replay's last step.
fn pick(mut found: Vec<ReplayMoment>, last: u32) -> Vec<ReplayMoment> {
    let near = (last / 25).max(2);
    let mut kept: Vec<ReplayMoment> = Vec::new();
    while kept.len() < MOST_MOMENTS {
        let worth = |one: &ReplayMoment| {
            if one.kind == MomentKind::End {
                return 100;
            }
            let same = kept.iter().filter(|other| other.kind == one.kind).count();
            if one.kind == MomentKind::Knockout {
                return one.weight;
            }
            if same >= MOST_OF_A_KIND || (one.kind == MomentKind::Commander && same > 0) {
                return 0;
            }
            // The same player's hits of one combat are one moment.
            let told = kept.iter().any(|other| {
                (other.kind, other.seat) == (one.kind, one.seat)
                    && other.from <= one.to
                    && one.from <= other.to
            });
            if told {
                return 0;
            }
            // A mark beside a stronger one tells little more.
            let close = kept.iter().any(|other| other.to.abs_diff(one.to) <= near);
            one.weight * if same == 0 { 10 } else { 7 } * if close { 6 } else { 10 } / 100
        };
        let best = found
            .iter()
            .enumerate()
            .map(|(at, one)| (worth(one), std::cmp::Reverse(at)))
            .max();
        let floor = if kept.len() < FEW_MOMENTS {
            1
        } else {
            LEAST_WEIGHT
        };
        let Some((weight, std::cmp::Reverse(at))) = best.filter(|best| best.0 >= floor) else {
            break;
        };
        let mut one = found.remove(at);
        one.weight = weight.min(100);
        kept.push(one);
    }
    kept.sort_by_key(|one| (one.to, one.kind == MomentKind::End, one.from));
    kept
}

/// Damage one seat dealt to players in one step.
#[derive(Default)]
struct Blow {
    since: Option<u32>,
    /// What each player took.
    taken: BTreeMap<usize, u32>,
    /// What each card did.
    cards: BTreeMap<String, u32>,
    total: u32,
}

impl Blow {
    fn add(&mut self, since: u32, seat: usize, amount: u32, card: Option<&String>) {
        self.since = Some(self.since.map_or(since, |before| before.min(since)));
        *self.taken.entry(seat).or_default() += amount;
        self.total = self.total.saturating_add(amount);
        if let Some(card) = card {
            *self.cards.entry(card.clone()).or_default() += amount;
        }
    }

    /// The card that did it: one that dealt at least half.
    fn card(&self) -> Option<String> {
        let best = self.cards.iter().max_by_key(|(_, amount)| **amount)?;
        (best.1.saturating_mul(2) >= self.total).then(|| best.0.clone())
    }

    /// Names in `one` the card that did it, and whether others helped.
    fn credit(&self, one: &mut ReplayMoment) {
        one.card = self.card();
        one.others = one
            .card
            .as_ref()
            .is_some_and(|card| self.cards.get(card).is_some_and(|did| *did < self.total));
    }
}

/// What happened in one step.
#[derive(Default)]
struct StepNotes {
    step: u32,
    blows: BTreeMap<usize, Blow>,
    entered: BTreeMap<ObjectId, (usize, Option<String>)>,
    /// Who held each permanent that left, and whether a rule took it.
    left: BTreeMap<ObjectId, (usize, bool)>,
    drew: BTreeMap<usize, (u32, Option<String>)>,
    outs: Vec<(usize, Option<usize>, bool)>,
    /// Whose spell or ability resolved last, with the step it began.
    cause: Option<(u32, usize, Option<String>)>,
    ended: Option<GameResult>,
}

/// A stretch in which a side is near its end.
#[derive(Clone, Copy)]
struct Dip {
    from: u32,
    step: u32,
    life: i32,
    seat: usize,
    /// Turns begun since.
    turns: u32,
}

struct Finder<'a> {
    table: &'a Table,
    found: Vec<ReplayMoment>,
    /// The permanents other than lands on the battlefield.
    board: BTreeSet<ObjectId>,
    commanders: BTreeSet<ObjectId>,
    /// The step before: the rules look at what it did, who has lost and what died, as the next one begins.
    before: StepNotes,
    dips: BTreeMap<u32, Dip>,
    out: BTreeSet<usize>,
    active: usize,
    /// The side that won.
    winner: Option<u32>,
    /// The spells each seat cast this turn: first step, last step, how many.
    casts: BTreeMap<usize, (u32, u32, u32)>,
}

impl<'a> Finder<'a> {
    fn new(table: &'a Table) -> Finder<'a> {
        Finder {
            table,
            found: Vec::new(),
            board: BTreeSet::new(),
            commanders: BTreeSet::new(),
            before: StepNotes::default(),
            dips: BTreeMap::new(),
            out: BTreeSet::new(),
            active: 0,
            winner: None,
            casts: BTreeMap::new(),
        }
    }

    fn find(mut self, notes: &Notes) -> Vec<ReplayMoment> {
        for step in notes.list.chunk_by(|one, next| one.step == next.step) {
            if let Some(first) = step.first() {
                self.step(first.step, step);
            }
        }
        self.storms();
        // Who still stands in a dip at the end lived through it as well.
        let last = notes.step();
        for dip in std::mem::take(&mut self.dips).into_values() {
            if dip.step < last {
                self.lived(dip, self.winner == Some(self.table.team_of(dip.seat)));
            }
        }
        self.found
    }

    /// The life `seat` started with.
    fn start(&self, seat: usize) -> u32 {
        let life = self.table.lives.get(seat).copied().unwrap_or(20);
        u32::try_from(life).unwrap_or(0).max(1)
    }

    /// The side whose life `seat` shares: its team at a table of one total, else itself.
    fn side(&self, seat: usize) -> u32 {
        let shared = self
            .table
            .teams
            .as_ref()
            .is_some_and(|teams| teams.mode == TeamMode::TwoHeadedGiant);
        if shared {
            self.table.team_of(seat)
        } else {
            u32::try_from(seat).unwrap_or(u32::MAX)
        }
    }

    fn step(&mut self, at: u32, notes: &[Noted]) {
        let mut now = StepNotes {
            step: at,
            ..StepNotes::default()
        };
        for noted in notes {
            self.take(at, noted, &mut now);
        }
        self.wipe(at, &now);
        self.swarm(at, &now);
        self.draws(at, &now);
        self.losses(at, &now);
        self.board.retain(|object| !now.left.contains_key(object));
        self.before = now;
    }

    fn take(&mut self, at: u32, noted: &Noted, now: &mut StepNotes) {
        let since = noted.since;
        match &noted.note {
            Note::Turn { seat } => {
                self.storms();
                self.active = *seat;
                for dip in self.dips.values_mut() {
                    dip.turns += 1;
                }
            }
            Note::Resolves { seat, card } => now.cause = Some((since, *seat, card.clone())),
            Note::Cast { seat } => {
                let run = self.casts.entry(*seat).or_insert((at, at, 0));
                run.1 = at;
                run.2 += 1;
            }
            Note::Hit {
                by,
                seat,
                amount,
                card,
                ..
            } => {
                let blow = now.blows.entry(*by).or_default();
                blow.add(since, *seat, *amount, card.as_ref());
            }
            Note::Life { seat, life } => self.life(at, since, *seat, *life),
            Note::Entered {
                object,
                seat,
                creature,
                land,
                commander,
                card,
                by,
            } => {
                now.left.remove(object);
                if *creature {
                    now.entered.insert(*object, (*seat, by.clone()));
                }
                if !land {
                    self.board.insert(*object);
                }
                if *commander && self.commanders.insert(*object) {
                    let mut one = moment(MomentKind::Commander, since, at, *seat, 34);
                    one.card.clone_from(card);
                    self.found.push(one);
                }
            }
            Note::Left {
                object,
                holder,
                land,
                by_rule,
            } => {
                now.entered.remove(object);
                if !land {
                    now.left.insert(*object, (*holder, *by_rule));
                }
            }
            Note::Drew { seat, card } => {
                let drew = now.drew.entry(*seat).or_insert((0, card.clone()));
                drew.0 += 1;
            }
            Note::Countered { .. } | Note::Taken { .. } => self.denies(at, noted),
            Note::Out { seat, by, conceded } => {
                self.out.insert(*seat);
                if let Some(dip) = self.dips.remove(&self.side(*seat)) {
                    self.lived(dip, false);
                }
                now.outs.push((*seat, *by, *conceded));
            }
            Note::Ended { result } => now.ended = Some(*result),
        }
    }

    /// Finds a countered spell and a card taken from its player that were worth something.
    fn denies(&mut self, at: u32, noted: &Noted) {
        let (kind, by, against, worth, base, card, on) = match &noted.note {
            Note::Countered {
                by,
                caster,
                card,
                spell,
                worth,
            } => (MomentKind::Denied, *by, *caster, *worth, 36, card, spell),
            Note::Taken {
                by,
                from,
                card,
                taken,
                worth,
            } => (MomentKind::Theft, *by, *from, *worth, 40, card, taken),
            _ => return,
        };
        if worth < WORTH_LEAST {
            return;
        }
        let weight = base + 4 * (worth - WORTH_LEAST).min(6);
        let mut one = moment(kind, noted.since, at, by, weight);
        one.against = Some(player(against));
        one.card.clone_from(card);
        one.on.clone_from(on);
        self.found.push(one);
    }

    /// Follows a life total into a dip and out of it.
    fn life(&mut self, at: u32, since: u32, seat: usize, life: i32) {
        if self.out.contains(&seat) {
            return;
        }
        let (side, start) = (self.side(seat), signed(self.start(seat)));
        if life <= start / 4 {
            let fresh = Dip {
                from: since,
                step: at,
                life,
                seat,
                turns: 0,
            };
            // The lowest point is the moment, but an earlier one that was lived through stays one.
            match self.dips.get(&side).copied() {
                Some(dip) if life > dip.life => {}
                dip => {
                    if let Some(dip) = dip {
                        self.lived(dip, false);
                    }
                    self.dips.insert(side, fresh);
                }
            }
        } else if life >= start / 2
            && let Some(dip) = self.dips.remove(&side)
        {
            let mut one = moment(MomentKind::Comeback, since, at, seat, 62);
            one.amount = u32::try_from(dip.life).ok();
            if dip.life >= 0 {
                self.found.push(one);
            }
        }
    }

    /// Tells of a dip its side lived through: next to nothing left, and at least a round of the table later still in
    /// or the game won.
    fn lived(&mut self, dip: Dip, won: bool) {
        let start = signed(self.start(dip.seat));
        let seats = count(self.table.seats().saturating_sub(self.out.len())).max(2);
        if (dip.turns < seats && !won) || dip.life > (start / 8).max(1) || dip.life < 1 {
            return;
        }
        let life = dip.life.unsigned_abs();
        let near = if life == 1 {
            78
        } else {
            66 - (life * 3).min(16)
        };
        let weight = near + if won { 10 } else { 0 };
        let mut one = moment(MomentKind::CloseCall, dip.from, dip.step, dip.seat, weight);
        one.amount = Some(life);
        self.found.push(one);
    }

    fn storms(&mut self) {
        for (seat, (first, last, spells)) in std::mem::take(&mut self.casts) {
            if spells >= STORM_LEAST {
                let weight = 34 + 6 * (spells - STORM_LEAST).min(9);
                let mut one = moment(MomentKind::SpellStorm, first, last, seat, weight);
                one.amount = Some(spells);
                self.found.push(one);
            }
        }
    }

    fn wipe(&mut self, at: u32, now: &StepNotes) {
        // What died of its damage goes by what resolved in the step before; creatures that trade in a fight have no
        // such cause and are no wipe, nor is what goes with a player.
        let ruled = now.left.values().filter(|left| left.1).count() * 2 > now.left.len();
        let cause = if ruled {
            self.just_before(at)
                .and_then(|before| before.cause.as_ref())
        } else {
            now.cause.as_ref()
        };
        let Some((since, seat, card)) = cause.filter(|_| now.outs.is_empty()) else {
            return;
        };
        let gone = now.left.len();
        if gone < WIPE_LEAST || gone * 3 < self.board.len() {
            return;
        }
        let holders: BTreeSet<usize> = now.left.values().map(|left| left.0).collect();
        // Who gives up only what is theirs pays for something else.
        if holders
            .iter()
            .all(|holder| !self.table.opposed(*seat, *holder))
        {
            return;
        }
        let share = count(gone * 20 / self.board.len().max(1));
        let weight = 40 + share.min(20) + 3 * (count(gone) - 3).min(10);
        let mut one = moment(MomentKind::BoardWipe, *since, at, *seat, weight);
        one.amount = Some(count(gone));
        one.card.clone_from(card);
        one.against = match holders.iter().collect::<Vec<_>>()[..] {
            [only] => Some(player(*only)),
            _ => None,
        };
        self.found.push(one);
    }

    fn swarm(&mut self, at: u32, now: &StepNotes) {
        let mut by_seat: BTreeMap<usize, (usize, Option<String>)> = BTreeMap::new();
        for (seat, by) in now.entered.values() {
            let entry = by_seat.entry(*seat).or_default();
            entry.0 += 1;
            if entry.1.is_none() {
                entry.1.clone_from(by);
            }
        }
        for (seat, (creatures, card)) in by_seat {
            if creatures >= SWARM_LEAST {
                let since = now.cause.as_ref().map_or(at, |cause| cause.0);
                let weight = 32 + 5 * count(creatures - SWARM_LEAST).min(9);
                let mut one = moment(MomentKind::Swarm, since, at, seat, weight);
                one.amount = Some(count(creatures));
                one.card = card;
                self.found.push(one);
            }
        }
    }

    fn draws(&mut self, at: u32, now: &StepNotes) {
        // A wheel is the moment of who turned it, else of who drew the most.
        let doer = now.cause.as_ref().map(|cause| cause.1);
        let best = now
            .drew
            .iter()
            .max_by_key(|(seat, (cards, _))| (*cards, Some(**seat) == doer));
        if let Some((seat, (cards, card))) = best
            && *cards >= DRAW_LEAST
        {
            let since = now.cause.as_ref().map_or(at, |cause| cause.0);
            // Three cards are a cantrip more than a feast: they fill a quiet game only.
            let weight = if *cards == DRAW_LEAST {
                20
            } else {
                34 + 5 * (cards - DRAW_LEAST - 1).min(9)
            };
            let mut one = moment(MomentKind::BigDraw, since, at, *seat, weight);
            one.amount = Some(*cards);
            one.card.clone_from(card);
            self.found.push(one);
        }
    }

    /// The step right before `at`.
    fn just_before(&self, at: u32) -> Option<&StepNotes> {
        (self.before.step + 1 == at).then_some(&self.before)
    }

    /// What `by` dealt `seat` (anybody without one) in this step or the one before it.
    fn blow_on<'b>(
        &'b self,
        now: &'b StepNotes,
        by: usize,
        seat: Option<usize>,
    ) -> Option<&'b Blow> {
        let hit = |step: &'b StepNotes| {
            step.blows
                .get(&by)
                .filter(|blow| seat.is_none_or(|seat| blow.taken.contains_key(&seat)))
        };
        hit(now).or_else(|| self.just_before(now.step).and_then(hit))
    }

    /// Drops the hits that put somebody out: the loss tells of them.
    fn told_as_loss(&mut self, at: u32, now: &StepNotes) {
        let out: Vec<PlayerId> = now.outs.iter().map(|out| player(out.0)).collect();
        self.found.retain(|one| {
            let hit = one.kind == MomentKind::BigHit && one.to + 1 >= at;
            let told = one.against.is_none_or(|against| out.contains(&against));
            out.is_empty() || !(hit && told)
        });
    }

    /// The hits of a step, who went out by them and the end: one stretch is told once, by the largest of these.
    fn losses(&mut self, at: u32, now: &StepNotes) {
        if let Some(result) = &now.ended {
            self.end(at, now, *result);
            return;
        }
        self.told_as_loss(at, now);
        for (seat, by, conceded) in &now.outs {
            let blow = by.and_then(|by| self.blow_on(now, by, Some(*seat)));
            let since = blow.and_then(|blow| blow.since).unwrap_or(at);
            let weight = match (by, conceded) {
                (Some(_), _) => 85,
                (None, false) => 70,
                (None, true) => 45,
            };
            let mut one = moment(MomentKind::Knockout, since, at, by.unwrap_or(*seat), weight);
            one.against = by.map(|_| player(*seat));
            one.amount = blow.and_then(|blow| blow.taken.get(seat).copied());
            if let Some(blow) = blow {
                blow.credit(&mut one);
            }
            self.found.push(one);
        }
        for (by, blow) in &now.blows {
            if now
                .outs
                .iter()
                .any(|(seat, ..)| blow.taken.contains_key(seat))
            {
                continue;
            }
            // The share of the life a player started with says how big a hit is at every table.
            let share = |seat: usize, amount: u32| amount.saturating_mul(100) / self.start(seat);
            let worst = blow
                .taken
                .iter()
                .map(|(seat, amount)| share(*seat, *amount))
                .max()
                .unwrap_or(0);
            if worst < HIT_LEAST {
                continue;
            }
            let weight = 32 + (worst - HIT_LEAST).min(80) * 6 / 10;
            let mut one = moment(
                MomentKind::BigHit,
                blow.since.unwrap_or(at),
                at,
                *by,
                weight,
            );
            one.amount = Some(blow.total);
            blow.credit(&mut one);
            one.against = match blow.taken.keys().collect::<Vec<_>>()[..] {
                [only] => Some(player(*only)),
                _ => None,
            };
            self.found.push(one);
        }
    }

    fn end(&mut self, at: u32, now: &StepNotes, result: GameResult) {
        let winner = match result {
            GameResult::Winner(winner) => winner.index(),
            GameResult::Team(team) => {
                let on_team = |seat: &usize| self.table.team_of(*seat) == team;
                // A team falls with the one of it that was hit.
                let by = now.outs.iter().rev().filter_map(|out| out.1).find(on_team);
                by.or_else(|| (0..self.table.seats()).find(on_team))
                    .unwrap_or(0)
            }
            GameResult::Draw => self.active,
        };
        if result != GameResult::Draw {
            self.winner = Some(self.table.team_of(winner));
        }
        self.told_as_loss(at, now);
        let fallen = now.outs.iter().rev().find(|out| out.1 == Some(winner));
        let blow = fallen.and_then(|out| self.blow_on(now, winner, Some(out.0)));
        let since = blow.and_then(|blow| blow.since).unwrap_or(at);
        let mut one = moment(MomentKind::End, since, at, winner, 100);
        if result != GameResult::Draw {
            one.against = match &now.outs[..] {
                [(only, ..)] => Some(player(*only)),
                _ => None,
            };
            one.amount = blow.map(|blow| blow.total);
            if let Some(blow) = blow {
                blow.credit(&mut one);
            }
        }
        self.found.push(one);
    }
}

fn moment(kind: MomentKind, since: u32, at: u32, seat: usize, weight: u32) -> ReplayMoment {
    ReplayMoment {
        kind,
        from: since.max(at.saturating_sub(LONGEST)),
        to: at,
        seat: player(seat),
        against: None,
        amount: None,
        card: None,
        others: false,
        on: None,
        weight,
    }
}

fn player(seat: usize) -> PlayerId {
    PlayerId::from_index(seat)
}

fn count(length: usize) -> u32 {
    u32::try_from(length).unwrap_or(u32::MAX)
}

fn signed(amount: u32) -> i32 {
    i32::try_from(amount).unwrap_or(i32::MAX)
}
