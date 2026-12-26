//! Blocks chosen by arithmetic: what dies in each fight by power and toughness, and what the damage that gets through
//! does to the life it meets. A wide combat is weighed whole for less than one forecast of the engine, which knows the
//! triggers and the prevention this leaves out and has the last word ([`super::fights`]).

use std::collections::BTreeSet;

use mtg_core::ids::{ObjectId, PlayerId};
use mtg_engine::combat::AttackTarget;
use mtg_engine::decision::BlockOptions;

use super::clash::{Fighter, fight};
use super::combat::Blocks;
use super::eval::life_value;
use super::seen::{Body, Seen};
use super::walkers::{damage_gain, stake};

/// What a block must gain to be made.
const GAIN: f64 = 0.01;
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
                Some(Sent {
                    fighter: fighter(attacker.object())?,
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
        }
    }

    /// The best blocks found: from what the rules ask for, one creature more, moved or taken back at a time, and then two
    /// together, as long as that gains.
    pub fn blocks(&self) -> Blocks {
        let mut on = self.on(&self.options.legal_blocks());
        let mut ends: Vec<Outcome> = (0..on.len()).map(|at| self.outcome(at, &on[at])).collect();
        let mut held = self.worth(&ends);
        while !super::clock::stopped() {
            // Two on the best attacker may leave the others none, so one alone goes first.
            let better = self
                .improved(self.steps(&on), &on, &mut ends, held)
                .or_else(|| self.improved(self.pairs(&on), &on, &mut ends, held));
            let Some((worth, step)) = better else {
                break;
            };
            for (at, walls) in step {
                ends[at] = self.outcome(at, &walls);
                on[at] = walls;
            }
            held = worth;
        }
        self.declared(&on)
    }

    /// The step of `steps` that gains most over `held`, what the blocks `on` with their `ends` are worth.
    fn improved(
        &self,
        steps: Vec<Step>,
        on: &[Vec<usize>],
        ends: &mut [Outcome],
        held: f64,
    ) -> Option<(f64, Step)> {
        let mut best: Option<(f64, Step)> = None;
        for step in steps {
            let few = |(at, walls): &(usize, Vec<usize>)| {
                !walls.is_empty() && walls.len() < self.sent[*at].fighter.needs
            };
            if step.iter().any(few) {
                continue;
            }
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

    /// Every step of one creature: a free one that blocks, one that blocks another attacker instead and one taken back;
    /// creatures alike once.
    fn steps(&self, on: &[Vec<usize>]) -> Vec<Step> {
        let mut steps: Vec<Step> = Vec::new();
        let mut tried: BTreeSet<(Option<usize>, usize, usize)> = BTreeSet::new();
        let mut offer = |from: Option<usize>, wall: usize, steps: &mut Vec<Step>| {
            let less = from.map(|from| {
                let mut walls = on[from].clone();
                walls.retain(|held| *held != wall);
                (from, walls)
            });
            for at in &self.walls[wall].can {
                if !on[*at].contains(&wall) && tried.insert((from, *at, self.walls[wall].kind)) {
                    let mut more = on[*at].clone();
                    more.push(wall);
                    steps.push(less.clone().into_iter().chain([(*at, more)]).collect());
                }
            }
            steps.extend(less.map(|less| vec![less]));
        };
        for wall in self.free(on) {
            offer(None, wall, &mut steps);
        }
        for (from, walls) in on.iter().enumerate() {
            for wall in walls {
                offer(Some(from), *wall, &mut steps);
            }
        }
        steps
    }

    /// Two free creatures in front of one attacker together, those alike once.
    fn pairs(&self, on: &[Vec<usize>]) -> Vec<Step> {
        let free = self.free(on);
        let mut steps: Vec<Step> = Vec::new();
        let mut tried: BTreeSet<(usize, usize, usize)> = BTreeSet::new();
        for (nth, wall) in free.iter().enumerate() {
            let first = &self.walls[*wall];
            for at in first.can.iter().filter(|at| !on[**at].contains(wall)) {
                for other in &free[nth + 1..] {
                    let second = &self.walls[*other];
                    if second.can.contains(at)
                        && !on[*at].contains(other)
                        && tried.insert((*at, first.kind, second.kind))
                    {
                        let mut more = on[*at].clone();
                        more.extend([*wall, *other]);
                        steps.push(vec![(*at, more)]);
                    }
                }
            }
        }
        steps
    }

    /// What comes of the attacker `at` with `walls` in front of it.
    fn outcome(&self, at: usize, walls: &[usize]) -> Outcome {
        let sent = &self.sent[at].fighter;
        if walls.is_empty() {
            return Outcome {
                past: sent.hits(),
                drained: if sent.lifelink { sent.hits() } else { 0 },
                ..Outcome::default()
            };
        }
        let walls: Vec<&Fighter> = walls
            .iter()
            .map(|wall| &self.walls[*wall].fighter)
            .collect();
        let end = fight(sent, &walls);
        Outcome {
            traded: if end.lost { sent.worth } else { 0.0 } - end.killed,
            past: end.past,
            drained: end.drained,
            healed: end.healed,
        }
    }

    /// What `blocks` are worth to the seat by arithmetic.
    #[cfg(test)]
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
            let there: Vec<&Fighter> = walls
                .iter()
                .map(|wall| &self.walls[*wall].fighter)
                .collect();
            let order = fight(&self.sent[at].fighter, &there).order;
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
            worth -= 0.5 * (life_value(life + drained) - life_value(life));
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
                worth += life_value(after) - life_value(life);
            }
        }
        worth
    }

    fn poison(&self, player: PlayerId) -> i32 {
        i32::try_from(self.seen.poison(player)).unwrap_or(0)
    }
}
