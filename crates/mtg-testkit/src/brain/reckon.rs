//! Blocks chosen by arithmetic: what dies in each fight by power and toughness, and what the damage that gets through
//! does to the life it meets. A wide combat is weighed whole for less than one forecast of the engine, which knows the
//! triggers and the prevention this leaves out and has the last word ([`super::fights`]).

use std::collections::{BTreeMap, BTreeSet};

use mtg_core::ids::{ObjectId, PlayerId};
use mtg_engine::combat::AttackTarget;
use mtg_engine::decision::BlockOptions;
use mtg_engine::forecast::CombatForecast;

use super::clash::{Fight, Fighter, HUGE, fight};
use super::combat::Blocks;
use super::eval::{life_value, own_life, rival_share};
use super::seen::{Body, Seen};
use super::walkers::{damage_gain, stake};

/// What a block must gain to be made.
const GAIN: f64 = 0.01;
/// Blocks weighed for one declaration at most.
const LOOKS: usize = 3000;
/// Moves of one creature past which not every two are tried together.
const WIDE: usize = 60;
/// Poison counters that lose the game.
const POISON: i32 = 10;

/// An attacker of the pending declaration.
struct Sent {
    fighter: Fighter,
    /// The player of the seat's side it attacks.
    aims: Option<PlayerId>,
    /// The planeswalker or battle it attacks: its place in [`Reckoning::prizes`].
    prize: Option<usize>,
    /// What its commander has dealt that player.
    dealt: Option<i32>,
    /// The damage it deals when nothing blocks it.
    alone: i32,
}

/// A creature that may block.
struct Wall {
    fighter: Fighter,
    /// How many attackers it may block.
    most: usize,
    /// The attackers it may block, as in [`Reckoning::sent`].
    can: Vec<usize>,
    /// Creatures of one kind are alike.
    kind: usize,
}

/// What comes of one attacker.
#[derive(Clone, Copy, Default)]
struct Outcome {
    /// The worth of what dies, the attacker less its blockers.
    traded: f64,
    /// The damage to the player it attacks.
    past: i32,
    /// Life its controller gains.
    drained: i32,
    /// Life the seat gains.
    healed: i32,
}

/// What changes at once: attackers, by place, each with the blockers it then has.
type Step = Vec<(usize, Vec<usize>)>;

/// One creature that goes from an attacker, or from none, to another or to none.
#[derive(Clone, Copy)]
struct Move {
    wall: usize,
    from: Option<usize>,
    to: Option<usize>,
}

/// `moves` made at once from `on`.
fn step(on: &[Vec<usize>], moves: &[&Move]) -> Step {
    let mut step: Step = Vec::with_capacity(2 * moves.len());
    let mut change = |at: usize, wall: usize, comes: bool| {
        let place = step.iter().position(|(held, _)| *held == at);
        let place = place.unwrap_or_else(|| {
            step.push((at, on[at].clone()));
            step.len() - 1
        });
        let walls = &mut step[place].1;
        if comes {
            walls.push(wall);
        } else {
            walls.retain(|held| *held != wall);
        }
    };
    for one in moves {
        if let Some(from) = one.from {
            change(from, one.wall, false);
        }
        if let Some(to) = one.to {
            change(to, one.wall, true);
        }
    }
    step
}

/// The fights of one declaration of blockers, by arithmetic.
pub struct Reckoning<'a> {
    seen: Seen<'a>,
    options: &'a BlockOptions,
    sent: Vec<Sent>,
    walls: Vec<Wall>,
    /// What each planeswalker and battle under attack is worth to the seat, below 0 for one it wants gone, and the damage
    /// that is the end of it.
    prizes: Vec<(ObjectId, f64, i32)>,
    /// The combat damage of one commander that loses the game.
    general: Option<i32>,
    /// Kinds of blockers no damage of an attacker, by place, reaches.
    untouched: BTreeSet<(usize, usize)>,
}

impl<'a> Reckoning<'a> {
    /// The fights `options` offers, each creature worth what `worth` says and of the kind `kind` says.
    pub fn of(
        seen: Seen<'a>,
        options: &'a BlockOptions,
        field: &[Body],
        worth: impl Fn(ObjectId) -> f64,
        kind: impl Fn(ObjectId) -> usize,
    ) -> Self {
        let fighter = |id: ObjectId| {
            let body = field.iter().find(|body| body.id == id)?;
            Some(Fighter::of(&seen, body, worth(id)))
        };
        let whole = |count: u32| i32::try_from(count).unwrap_or(i32::MAX / 4);
        let attackers = seen.state().combat().attackers().iter();
        let mut prizes: Vec<(ObjectId, f64, i32)> = Vec::new();
        let sent: Vec<Sent> = attackers
            .filter_map(|attacker| {
                let prize = match attacker.target() {
                    AttackTarget::Planeswalker(id) => {
                        let known = prizes.iter().position(|(held, ..)| *held == id);
                        Some(known.unwrap_or_else(|| {
                            let left = field.iter().find(|body| body.id == id);
                            let left = left.map_or(1, |body| stake(&seen, body).1);
                            prizes.push((id, -damage_gain(&seen, field, id, 0, true), left.max(1)));
                            prizes.len() - 1
                        }))
                    }
                    AttackTarget::Player(_) => None,
                };
                let aims = match attacker.target() {
                    AttackTarget::Player(player) if seen.is_teammate(player) => Some(player),
                    _ => None,
                };
                let general = aims.filter(|_| seen.is_commander(attacker.object()));
                let fighter = fighter(attacker.object())?;
                Some(Sent {
                    alone: fighter.hits(),
                    fighter,
                    aims,
                    prize,
                    dealt: general
                        .map(|player| whole(seen.commander_damage(attacker.object(), player))),
                })
            })
            .collect();
        let at = |id: &ObjectId| sent.iter().position(|sent| sent.fighter.id == *id);
        let walls = options
            .blockers
            .iter()
            .filter_map(|option| {
                Some(Wall {
                    fighter: fighter(option.object)?,
                    most: 1 + option.extra,
                    can: option.can_block.iter().filter_map(at).collect(),
                    kind: kind(option.object),
                })
            })
            .collect();
        let general = seen.state().ruleset().commander_damage().map(whole);
        Reckoning {
            seen,
            options,
            sent,
            walls,
            prizes,
            general,
            untouched: BTreeSet::new(),
        }
    }

    /// The best blocks found ([`Reckoning::climbed`]), from what the rules ask for and from every creature in front of
    /// the most damage it can stop.
    pub fn blocks(&self) -> Blocks {
        let asked = self.on(&self.options.legal_blocks());
        let mut looks = LOOKS;
        let (mut most, mut best) = self.climbed(asked.clone(), &mut looks);
        if let Some(wall_up) = self.wall_up(asked) {
            let (worth, on) = self.climbed(wall_up, &mut looks);
            if worth > most + GAIN {
                (most, best) = (worth, on);
            }
        }
        debug_assert!(most.is_finite());
        self.declared(&best)
    }

    /// `on` made better one step at a time, the best of one creature that blocks, moves or is taken back, and once none
    /// gains of two at once, for as long as there are `looks`; with what it comes to.
    fn climbed(&self, mut on: Vec<Vec<usize>>, looks: &mut usize) -> (f64, Vec<Vec<usize>>) {
        let mut ends: Vec<Outcome> = (0..on.len()).map(|at| self.outcome(at, &on[at])).collect();
        let mut held = self.worth(&ends);
        while !super::clock::stopped() {
            let better = self
                .improved(self.steps(&on), &on, &mut ends, held, looks)
                .or_else(|| self.improved(self.double_steps(&on), &on, &mut ends, held, looks));
            let Some((worth, step)) = better else {
                break;
            };
            for (at, walls) in step {
                ends[at] = self.outcome(at, &walls);
                on[at] = walls;
            }
            held = worth;
        }
        (held, on)
    }

    /// The step of `steps` that gains most over `held`, what the blocks `on` with their `ends` are worth.
    fn improved(
        &self,
        steps: Vec<Step>,
        on: &[Vec<usize>],
        ends: &mut [Outcome],
        held: f64,
        looks: &mut usize,
    ) -> Option<(f64, Step)> {
        let mut best: Option<(f64, Step)> = None;
        for step in steps {
            let few = |(at, walls): &(usize, Vec<usize>)| {
                !walls.is_empty() && walls.len() < self.sent[*at].fighter.needs
            };
            if step.iter().any(few) {
                continue;
            }
            *looks = looks.checked_sub(1)?;
            let mut before = Vec::with_capacity(step.len());
            for (at, walls) in &step {
                before.push(std::mem::replace(&mut ends[*at], self.outcome(*at, walls)));
            }
            let worth = self.worth(ends);
            for ((at, _), end) in step.iter().zip(before) {
                ends[*at] = end;
            }
            if worth <= held + GAIN || best.as_ref().is_some_and(|(most, _)| worth <= *most) {
                continue;
            }
            let mut then = on.to_vec();
            for (at, walls) in &step {
                then[*at].clone_from(walls);
            }
            if self.options.accepts(&self.declared(&then)) {
                best = Some((worth, step));
            }
        }
        best
    }

    /// Each free creature in front of the attacker whose damage it stops most of; `None` when the rules refuse it.
    fn wall_up(&self, mut on: Vec<Vec<usize>>) -> Option<Vec<Vec<usize>>> {
        let mut open: Vec<usize> = (0..self.sent.len())
            .filter(|at| on[*at].is_empty())
            .collect();
        open.sort_by_key(|at| std::cmp::Reverse(self.sent[*at].alone));
        for at in open {
            let free = self.free(&on).into_iter();
            let mut able: Vec<usize> = free.filter(|w| self.walls[*w].can.contains(&at)).collect();
            // The one that is worth least stands in the way of what it cannot stop anyway.
            able.sort_by(|a, b| {
                let worth = |wall: &usize| self.walls[*wall].fighter.worth;
                worth(a).total_cmp(&worth(b))
            });
            let needs = self.sent[at].fighter.needs.max(1);
            if able.len() >= needs {
                able.truncate(needs);
                on[at] = able;
            }
        }
        self.options.accepts(&self.declared(&on)).then_some(on)
    }

    /// The blocks `on` each attacker as a declaration.
    fn declared(&self, on: &[Vec<usize>]) -> Blocks {
        let fights = self.sent.iter().zip(on);
        let blocks = fights.flat_map(|(sent, walls)| {
            let walls = walls.iter().map(|wall| self.walls[*wall].fighter.id);
            walls.map(|wall| (wall, sent.fighter.id))
        });
        blocks.collect()
    }

    /// The blockers that may still block, by place.
    fn free(&self, on: &[Vec<usize>]) -> Vec<usize> {
        let busy = |wall: usize| on.iter().filter(|walls| walls.contains(&wall)).count();
        (0..self.walls.len())
            .filter(|wall| busy(*wall) < self.walls[*wall].most)
            .collect()
    }

    /// Where each creature may go from `on`: from an attacker it blocks, or from none, to one it does not block or to
    /// none; creatures alike once.
    fn moves(&self, on: &[Vec<usize>]) -> Vec<Move> {
        let mut moves: Vec<Move> = Vec::new();
        let mut tried: BTreeSet<(Option<usize>, Option<usize>, usize)> = BTreeSet::new();
        for (from, wall) in self.places(on) {
            let open = self.walls[wall]
                .can
                .iter()
                .filter(|at| !on[**at].contains(&wall));
            let to = open.map(|at| Some(*at)).chain([None]);
            for to in to.filter(|to| *to != from) {
                if tried.insert((from, to, self.walls[wall].kind)) {
                    moves.push(Move { wall, from, to });
                }
            }
        }
        moves
    }

    /// Every step of one creature.
    fn steps(&self, on: &[Vec<usize>]) -> Vec<Step> {
        self.moves(on).iter().map(|one| step(on, &[one])).collect()
    }

    /// Every step of two creatures at once that meet: at an attacker one of them leaves or both go to. In a wide combat
    /// only those that go to one attacker, and one of them from nowhere unless it takes two to block.
    fn double_steps(&self, on: &[Vec<usize>]) -> Vec<Step> {
        // Of creatures alike two may go together, so each counts for itself here.
        let mut moves: Vec<Move> = Vec::new();
        let mut held: BTreeMap<(Option<usize>, Option<usize>, usize), usize> = BTreeMap::new();
        for (from, wall) in self.places(on) {
            let kind = self.walls[wall].kind;
            let open = self.walls[wall]
                .can
                .iter()
                .filter(|at| !on[**at].contains(&wall));
            let to = open.map(|at| Some(*at)).chain([None]);
            for to in to.filter(|to| *to != from) {
                let alike = held.entry((from, to, kind)).or_default();
                *alike += 1;
                if *alike <= 2 {
                    moves.push(Move { wall, from, to });
                }
            }
        }
        let wide = moves.len() > WIDE;
        let mut steps: Vec<Step> = Vec::new();
        let mut tried = BTreeSet::new();
        for (nth, one) in moves.iter().enumerate() {
            for other in &moves[nth + 1..] {
                let together = one.to.is_some() && one.to == other.to;
                let meet = together
                    || (one.from.is_some() && one.from == other.to)
                    || (other.from.is_some() && other.from == one.to);
                let two = one.to.is_some_and(|at| self.sent[at].fighter.needs > 1);
                let near =
                    !wide || (together && (two || one.from.is_none() || other.from.is_none()));
                let kinds = (self.walls[one.wall].kind, self.walls[other.wall].kind);
                if one.wall != other.wall
                    && meet
                    && near
                    && tried.insert((one.from, one.to, kinds.0, other.from, other.to, kinds.1))
                {
                    steps.push(step(on, &[one, other]));
                }
            }
        }
        steps
    }

    /// Where every creature stands: at each attacker it blocks, and nowhere when it may block one more.
    fn places(&self, on: &[Vec<usize>]) -> Vec<(Option<usize>, usize)> {
        let free = self.free(on).into_iter().map(|wall| (None, wall));
        let busy = on.iter().enumerate().flat_map(|(from, walls)| {
            let stands = move |wall: &usize| (Some(from), *wall);
            walls.iter().map(stands)
        });
        free.chain(busy).collect()
    }

    /// Takes from `forecast`, the engine's of some blocks, what no arithmetic can tell: the damage each attacker nothing
    /// blocks deals, doubled or prevented, and which attacker's damage does not reach the first creature in its way.
    pub fn learn(&mut self, forecast: &CombatForecast) {
        for sent in &mut self.sent {
            let told = forecast
                .attackers
                .iter()
                .find(|told| told.attacker == sent.fighter.id);
            let dealt = told.map(|told| {
                let deals = told.deals.iter().map(|dealt| dealt.amount);
                deals.fold(0, u32::saturating_add)
            });
            // A death to the first strikes ends the forecast before the others have dealt theirs.
            if let Some(dealt) = dealt.filter(|dealt| *dealt > 0) {
                sent.alone = i32::try_from(dealt).unwrap_or(HUGE).min(HUGE);
            }
        }
    }

    /// Takes from `forecast`, the engine's of blocks in which `wall` is the first in the way of `attacker`, whether its
    /// damage reaches `wall` at all.
    pub fn learn_shield(&mut self, forecast: &CombatForecast, wall: ObjectId, attacker: ObjectId) {
        let at = self
            .sent
            .iter()
            .position(|sent| sent.fighter.id == attacker);
        let stands = self.walls.iter().find(|held| held.fighter.id == wall);
        let (Some(at), Some(stands)) = (at, stands) else {
            return;
        };
        // One that falls to a first strike has dealt nothing whatever protects the blocker.
        let deals = fight(&self.sent[at].fighter, &[&stands.fighter]).power > 0;
        let told = forecast.creatures.iter().find(|told| told.object == wall);
        if deals && told.is_some_and(|told| told.damage == 0) {
            self.untouched.insert((stands.kind, at));
        }
    }

    /// What comes of the attacker `at` with `walls` in front of it.
    fn outcome(&self, at: usize, walls: &[usize]) -> Outcome {
        let sent = &self.sent[at].fighter;
        if walls.is_empty() {
            return Outcome {
                past: self.sent[at].alone,
                drained: if sent.lifelink {
                    self.sent[at].alone
                } else {
                    0
                },
                ..Outcome::default()
            };
        }
        let end = self.met(at, walls);
        Outcome {
            traded: if end.lost {
                rival_share() * sent.worth
            } else {
                0.0
            } - end.killed,
            past: end.past,
            drained: end.drained,
            healed: end.healed,
        }
    }

    /// The fight of the attacker `at` with `walls`, those its damage does not reach unhurt.
    fn met(&self, at: usize, walls: &[usize]) -> Fight {
        let unhurt = |wall: &usize| {
            let mut wall = self.walls[*wall].fighter.clone();
            wall.safe = true;
            wall
        };
        let safe = |wall: &usize| self.untouched.contains(&(self.walls[*wall].kind, at));
        let copies: Vec<Option<Fighter>> = if self.untouched.is_empty() {
            vec![None; walls.len()]
        } else {
            walls
                .iter()
                .map(|wall| safe(wall).then(|| unhurt(wall)))
                .collect()
        };
        let there: Vec<&Fighter> = walls
            .iter()
            .zip(&copies)
            .map(|(wall, copy)| copy.as_ref().unwrap_or(&self.walls[*wall].fighter))
            .collect();
        fight(&self.sent[at].fighter, &there)
    }

    /// What `blocks` are worth to the seat by arithmetic.
    pub fn told(&self, blocks: &Blocks) -> f64 {
        let on = self.on(blocks);
        let ends: Vec<Outcome> = (0..on.len()).map(|at| self.outcome(at, &on[at])).collect();
        self.worth(&ends)
    }

    /// The blockers `blocks` put in front of each attacker, by place.
    fn on(&self, blocks: &Blocks) -> Vec<Vec<usize>> {
        let place = |id: ObjectId| self.walls.iter().position(|wall| wall.fighter.id == id);
        let blockers = self.sent.iter().map(|sent| {
            let held = blocks.iter().filter(|(_, at)| *at == sent.fighter.id);
            held.filter_map(|(wall, _)| place(*wall)).collect()
        });
        blockers.collect()
    }

    /// `blocks` in the order in which the attacker's player deals the damage ([`fight`]), which the engine's forecast
    /// takes from the declaration.
    pub fn in_order(&self, blocks: &Blocks) -> Blocks {
        let on = self.on(blocks).into_iter().enumerate();
        let ordered = on.map(|(at, walls)| {
            let order = self.met(at, &walls).order;
            order.into_iter().map(|nth| walls[nth]).collect()
        });
        self.declared(&ordered.collect::<Vec<_>>())
    }

    /// What the fights `ends` are worth to the seat.
    fn worth(&self, ends: &[Outcome]) -> f64 {
        let mut worth: f64 = ends.iter().map(|end| end.traded).sum();
        let healed: i32 = ends.iter().map(|end| end.healed).sum();
        let drained: i32 = ends.iter().map(|end| end.drained).sum();
        if let Some(first) = self.sent.first()
            && let Some(foe) = self.seen.controller(first.fighter.id)
        {
            let life = self.seen.life(foe);
            worth -= 0.5 * rival_share() * (life_value(life + drained) - life_value(life));
        }
        for (at, (_, prize, left)) in self.prizes.iter().enumerate() {
            let hits = self
                .sent
                .iter()
                .zip(ends)
                .filter(|(sent, _)| sent.prize == Some(at));
            let damage: i32 = hits.map(|(_, end)| end.past).sum();
            worth -= if damage >= *left {
                *prize
            } else {
                0.5 * prize * f64::from(damage) / f64::from(*left)
            };
        }
        let mut hurt: Vec<PlayerId> = self.sent.iter().filter_map(|sent| sent.aims).collect();
        hurt.push(self.seen.seat());
        hurt.sort_unstable();
        hurt.dedup();
        for player in hurt {
            let (mut damage, mut poison, mut beheaded) = (0, self.poison(player), false);
            for (sent, end) in self.sent.iter().zip(ends) {
                if sent.aims != Some(player) || end.past <= 0 {
                    continue;
                }
                if sent.fighter.infect {
                    poison += end.past;
                } else {
                    damage += end.past;
                }
                poison += sent.fighter.toxic;
                let general = sent.dealt.zip(self.general);
                beheaded |= general.is_some_and(|(dealt, lethal)| dealt + end.past >= lethal);
            }
            let life = self.seen.life(player);
            let gained = if player == self.seen.seat() {
                healed
            } else {
                0
            };
            let after = life - damage + gained;
            if after <= 0 || poison >= POISON || beheaded {
                worth -= super::knobs::knobs().lethal_hit;
                worth -= 5.0 * f64::from(after.clamp(-60, 0).abs());
            } else {
                worth += own_life(after) - own_life(life);
            }
        }
        worth
    }

    fn poison(&self, player: PlayerId) -> i32 {
        i32::try_from(self.seen.poison(player)).unwrap_or(0)
    }
}
