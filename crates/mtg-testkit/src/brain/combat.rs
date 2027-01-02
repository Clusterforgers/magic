//! Attacks and blocks: blocks chosen greedily by the engine's combat forecast, quick attacks by what the battlefield
//! shows, and planned attacks by simulating each candidate through the defenders' likely blocks.

use std::cell::{OnceCell, RefCell};
use std::collections::{BTreeMap, HashMap, HashSet};

use mtg_core::halt;
use mtg_core::ids::{ObjectId, PlayerId};
use mtg_engine::Engine;
use mtg_engine::combat::{AttackTarget, blockers_needed, defending_player, pair_may_block};
use mtg_engine::decision::{Answer, AttackOptions, BlockOptions, DamageOptions};
use mtg_engine::forecast::CombatForecast;

use super::eval::{creature_value, life_value, own_life, pressure};
use super::fights::Fights;
use super::knobs::{Rule, follows};
use super::seen::{Body, Seen};
use super::sim::{Horizon, Search};
use super::threat;
use super::walkers::{self, Prize};
use crate::bot::{affordable_attack, apply_answer};

/// A declaration of attackers.
pub type Attack = Vec<(ObjectId, AttackTarget)>;
/// A declaration of blockers.
pub type Blocks = Vec<(ObjectId, ObjectId)>;

/// Combat damage divided as the rules ask for least: each blocker in order gets lethal damage while the power lasts;
/// what is left goes past them with trample, else to the first blocker.
pub fn assign_lethal(options: &DamageOptions) -> Vec<(ObjectId, u32)> {
    let mut left = options.power;
    let mut shares: Vec<(ObjectId, u32)> = Vec::new();
    for (blocker, lethal) in options.blockers.iter().zip(&options.lethal) {
        let share = left.min(*lethal);
        left -= share;
        shares.push((*blocker, share));
    }
    if left > 0
        && options.excess.is_none()
        && let Some(first) = shares.first_mut()
    {
        first.1 += left;
    }
    shares
}

/// The most damage [`assign_damage`] weighs: every amount up to it is looked at.
const WEIGHED_DAMAGE: u32 = 1_000;

/// The damage of an attacker blocked by a creature with banding (CR 702.22j), divided by the blockers' controller: all of
/// it on the one that lives through it, else on the one worth least.
fn ce8_soak(seen: &Seen<'_>, options: &DamageOptions) -> Vec<(ObjectId, u32)> {
    let cost = |at: usize, id: ObjectId| {
        let lives = options
            .lethal
            .get(at)
            .is_some_and(|lethal| *lethal > options.power);
        let body = seen.body(id).filter(|body| !body.keys.indestructible);
        body.filter(|_| !lives)
            .map_or(0.0, |body| creature_value(&body))
    };
    let costs: Vec<f64> = (options.blockers.iter().enumerate())
        .map(|(at, id)| cost(at, *id))
        .collect();
    let least = (0..costs.len()).min_by(|a, b| costs[*a].total_cmp(&costs[*b]));
    (options.blockers.iter().enumerate())
        .map(|(at, id)| (*id, if Some(at) == least { options.power } else { 0 }))
        .collect()
}

/// Combat damage divided to kill what is worth most: without the power for every blocker, the set of them it can kill
/// that is worth most to their side, what is left on one it cannot kill. An attacker that may deal its damage as
/// though it were not blocked does so when that kills the player or is worth more than the blockers. Every blocker
/// gets lethal damage when the power lasts, as [`assign_lethal`] divides it.
/// The controller of a banding blocker, who divides the damage dealt to their creatures, gives it all to one of them.
pub fn assign_damage(seen: &Seen<'_>, options: &DamageOptions) -> Vec<(ObjectId, u32)> {
    let mine = |id: ObjectId| seen.controller(id) == Some(seen.seat());
    if !mine(options.attacker) && options.blockers.iter().any(|id| mine(*id)) {
        return ce8_soak(seen, options);
    }
    let plain = assign_lethal(options);
    let needed = options
        .lethal
        .iter()
        .fold(0, |sum: u32, lethal| sum.saturating_add(*lethal));
    let whole = !options.whole.is_empty() || options.lethal.len() != options.blockers.len();
    let power = options.power.min(needed);
    if whole || (needed <= options.power && !options.unblocked) || power > WEIGHED_DAMAGE {
        return plain;
    }
    let values: Vec<f64> = options
        .blockers
        .iter()
        .map(|id| {
            seen.body(*id).map_or(0.0, |body| {
                if body.keys.indestructible {
                    0.0
                } else {
                    creature_value(&body)
                }
            })
        })
        .collect();
    // The best worth and set of kills for each amount of damage, one blocker after another.
    let power = power as usize;
    let mut best: Vec<(f64, Vec<usize>)> = vec![(0.0, Vec::new()); power + 1];
    for (at, lethal) in options.lethal.iter().enumerate() {
        for spent in (*lethal as usize..=power).rev() {
            let (worth, killed) = &best[spent - *lethal as usize];
            if worth + values[at] > best[spent].0 {
                let mut killed = killed.clone();
                killed.push(at);
                best[spent] = (worth + values[at], killed);
            }
        }
    }
    let Some((worth, killed)) = best.pop() else {
        return plain;
    };
    if options.unblocked {
        let past = seen
            .opponents()
            .into_iter()
            .filter(|player| seen.is_alive(*player))
            .map(|player| {
                let life = seen.life(player);
                let damage = i32::try_from(options.power).unwrap_or(i32::MAX);
                if damage >= life {
                    f64::INFINITY
                } else {
                    life_value(life) - life_value(life - damage)
                }
            })
            .fold(f64::INFINITY, f64::min);
        if past > worth {
            return options.blockers.iter().map(|id| (*id, 0)).collect();
        }
        if needed <= options.power {
            return plain;
        }
    }
    let mut left = options.power;
    let mut shares: Vec<(ObjectId, u32)> = options.blockers.iter().map(|id| (*id, 0)).collect();
    for at in &killed {
        shares[*at].1 = options.lethal[*at];
        left -= options.lethal[*at];
    }
    let spare = (0..shares.len()).find(|at| !killed.contains(at));
    if let Some(share) = spare.and_then(|at| shares.get_mut(at)) {
        share.1 += left;
    }
    shares
}

/// Whether `attacker` kills `blocker` in a fight between the two.
fn kills(attacker: &Body, blocker: &Body) -> bool {
    !blocker.keys.indestructible
        && attacker.strength() > 0
        && (attacker.keys.deathtouch || attacker.strength() >= blocker.toughness())
}

/// The least share of its worth a creature that dies takes with it, whatever it leaves.
const LOST_ANYWAY: f64 = 0.2;

/// [`worth_in_fight`] for whoever asks it of every pair of creatures: worked out once for each.
fn worths_in_fight(seen: &Seen<'_>, bodies: &[Body]) -> impl Fn(&Body) -> f64 {
    let known: RefCell<HashMap<ObjectId, f64>> = RefCell::default();
    move |body| {
        let held = known.borrow().get(&body.id).copied();
        held.unwrap_or_else(|| {
            let worth = worth_in_fight(seen, body, bodies);
            known.borrow_mut().insert(body.id, worth);
            worth
        })
    }
}

/// What the creature `body` is worth when it may die in a fight: its body, and what it does beyond it.
pub(super) fn worth_in_fight(seen: &Seen<'_>, body: &Body, bodies: &[Body]) -> f64 {
    let beyond = if follows(Rule::Keepers) {
        threat::engine_value(seen, body, bodies)
    } else {
        0.0
    };
    fought(seen, body, creature_value(body) + beyond)
}

/// `worth`, that of `body`, less what the creature leaves when it dies; some of it is lost in any case.
pub(super) fn fought(seen: &Seen<'_>, body: &Body, worth: f64) -> f64 {
    if follows(Rule::Passing)
        && let Some(kept) = super::leavings::passing(seen, body)
    {
        return worth.min(kept.max(LOST_ANYWAY * worth));
    }
    if !follows(Rule::Leavings) {
        return worth;
    }
    (worth - super::leavings::leavings(seen, body)).max(LOST_ANYWAY * worth)
}

/// Whether `blocker` can block `attacker`, kill it and live, or be worth far less by `worth`: the block that makes an
/// attack a loss.
fn punishes(blocker: &Body, attacker: &Body, worth: impl Fn(&Body) -> f64) -> bool {
    if !attacker.blockable_by(blocker) || !kills(blocker, attacker) {
        return false;
    }
    let blocker_first = (blocker.keys.first_strike || blocker.keys.double_strike)
        && !(attacker.keys.first_strike || attacker.keys.double_strike);
    // A blocker that strikes first kills the attacker before it deals its damage; a cheap one (a deathtouch chump)
    // trades far up.
    blocker_first
        || !kills(attacker, blocker)
        || worth(blocker) < super::knobs::knobs().trade_up * worth(attacker)
}

/// Whether `blocker` can block `attacker`, dies with it and is worth less by `worth`: an open player is a better target.
fn trades_up(blocker: &Body, attacker: &Body, worth: impl Fn(&Body) -> f64) -> bool {
    follows(Rule::OpenPlayer)
        && attacker.blockable_by(blocker)
        && kills(blocker, attacker)
        && worth(blocker) < worth(attacker)
}

/// The attack of a seat that had no time to weigh one: everything it has at an opponent who dies of it although each of
/// their team's untapped creatures stops the attacker that hits hardest; none when nobody does.
pub fn swarm(seen: &Seen<'_>, options: &AttackOptions) -> Option<Attack> {
    let sent: HashSet<ObjectId> = options
        .attackers
        .iter()
        .map(|option| option.object)
        .collect();
    let bodies = seen.bodies();
    let mut hits: Vec<i32> = bodies
        .iter()
        .filter(|body| sent.contains(&body.id))
        .map(|body| body.strength().max(0))
        .collect();
    hits.sort_unstable_by_key(|hit| std::cmp::Reverse(*hit));
    let dies = |player: PlayerId| {
        let walls = bodies.iter().filter(|body| {
            body.is_creature() && !body.tapped && seen.same_team(body.controller, player)
        });
        let past = hits.iter().skip(walls.count());
        past.fold(0i32, |sum, hit| sum.saturating_add(*hit)) >= seen.life(player)
    };
    let player = offered_players(options)
        .into_iter()
        .find(|player| !seen.same_team(*player, seen.seat()) && dies(*player))?;
    let target = AttackTarget::Player(player);
    let attack: Attack = options
        .attackers
        .iter()
        .filter(|option| option.defenders.contains(&target))
        .map(|option| (option.object, target))
        .collect();
    (options.cost_of(&attack).symbols().is_empty() && options.accepts(&attack)).then_some(attack)
}

/// Every permanent `seen` reads, by id.
pub fn bodies_by_id(seen: &Seen<'_>) -> BTreeMap<ObjectId, Body> {
    seen.bodies()
        .into_iter()
        .map(|body| (body.id, body))
        .collect()
}

/// The most pairs of an attacker and a blocker that are compared one by one.
const PAIRS: usize = 250_000;

/// The damage `attackers` deal the team of `player` whatever its untapped creatures block: each blocks one attacker it
/// can, so that the most power is stopped. A menace attacker counts as stopped by one blocker and trample as nothing,
/// so the damage is a floor.
pub fn sure_damage(
    seen: &Seen<'_>,
    bodies: &[Body],
    attackers: &[ObjectId],
    player: PlayerId,
) -> i32 {
    let hits = |body: &Body| body.strength().max(0) * if body.keys.double_strike { 2 } else { 1 };
    let mut attacking: Vec<&Body> = bodies
        .iter()
        .filter(|body| body.is_creature() && !body.cant_attack && attackers.contains(&body.id))
        .collect();
    attacking.sort_by_key(|body| (std::cmp::Reverse(hits(body)), body.id));
    halt::spend_on(bodies.len() / 8 * attackers.len() / 8);
    let blockers: Vec<&Body> = bodies
        .iter()
        .filter(|body| {
            body.is_creature()
                && !body.tapped
                && !body.cant_block
                && seen.same_team(body.controller, player)
        })
        .collect();
    if attacking.len() * blockers.len() > PAIRS {
        // Each blocker stops the one that hits hardest, whether it could or not.
        let past = attacking.iter().skip(blockers.len());
        return past.fold(0, |sum, body| sum.saturating_add(hits(body)));
    }
    // By attacker the blockers able to stop it; by blocker the attacker it stops. Taken by falling damage, an attacker
    // that finds a blocker, others moved over for it, keeps one: the most damage is stopped.
    let able: Vec<Vec<usize>> = attacking
        .iter()
        .map(|attacker| {
            (0..blockers.len())
                .filter(|at| {
                    let wall = blockers[*at];
                    attacker.blockable_by(wall)
                        && (!follows(Rule::Evasion)
                            || pair_may_block(seen.state(), attacker.id, wall.id))
                })
                .collect()
        })
        .collect();
    let mut stops: Vec<Option<usize>> = vec![None; blockers.len()];
    let mut through = 0;
    for (at, attacker) in attacking.iter().enumerate() {
        if !assign(at, &able, &mut stops, &mut vec![false; blockers.len()]) {
            through += hits(attacker);
        }
    }
    through
}

/// Finds attacker `at` a blocker among `able`, moving blockers in `stops` to other attackers when it must.
fn assign(
    at: usize,
    able: &[Vec<usize>],
    stops: &mut Vec<Option<usize>>,
    asked: &mut Vec<bool>,
) -> bool {
    for &blocker in &able[at] {
        if std::mem::replace(&mut asked[blocker], true) {
            continue;
        }
        let free = match stops[blocker] {
            None => true,
            Some(other) => assign(other, able, stops, asked),
        };
        if free {
            stops[blocker] = Some(at);
            return true;
        }
    }
    false
}

/// The score of an opponent the seat surely kills this turn is above this, that of any other below.
const KILLS: f64 = 1_000_000.0;

/// One opponent as the seat's attacks weigh them.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Aimed {
    /// The opponent.
    pub player: PlayerId,
    /// How much they threaten the seat's team ([`threat::player_threat`]).
    pub threat: f64,
    /// What recent damage adds ([`threat::rivalry_lean`]).
    pub lean: f64,
    /// Their untapped creatures that punish an attacker of the seat.
    pub walls: usize,
    /// What they are worth as the target of the attack.
    pub score: f64,
}

/// The opponent the seat's attacks go at among `offered`: the one of [`aims`] worth most, the first of equals.
pub fn focus(
    seen: &Seen<'_>,
    bodies: &BTreeMap<ObjectId, Body>,
    offered: &[PlayerId],
) -> Option<PlayerId> {
    let mut best: Option<Aimed> = None;
    for aim in aims(seen, bodies, offered) {
        if best.is_none_or(|held| aim.score > held.score) {
            best = Some(aim);
        }
    }
    best.map(|aim| aim.player)
}

/// The opponents among `offered` as targets of the seat's attacks: one its creatures can kill this turn comes first, else
/// the one who threatens its team most ([`threat::player_threat`], the archenemy), less for each untapped creature of
/// theirs that punishes the seat's attackers. With several opponents the kill must get past every blocker, and the others
/// count by their chance to win times the damage that gets at them ([`by_reach`]); recent damage leans the choice
/// ([`threat::rivalry_lean`]: retaliation, spread) and low life alone adds nothing. Teammates never.
pub fn aims(
    seen: &Seen<'_>,
    bodies: &BTreeMap<ObjectId, Body>,
    offered: &[PlayerId],
) -> Vec<Aimed> {
    let power: i32 = bodies
        .values()
        .filter(|body| body.is_creature() && body.controller == seen.seat() && !body.tapped)
        .map(Body::power)
        .sum();
    let all: Vec<Body> = bodies.values().cloned().collect();
    let worth = &worths_in_fight(seen, &all);
    let mut found: Vec<Aimed> = Vec::new();
    let mut worths: Vec<f64> = Vec::new();
    let boss = super::spotlight::boss_seat(seen);
    // A boss's side aims at the heroes the spotlight allows, at any of them when it allows none.
    let fair: Vec<PlayerId> = offered
        .iter()
        .copied()
        .filter(|p| !seen.is_teammate(*p) && super::spotlight::may_aim(seen, *p))
        .collect();
    let pool: Vec<PlayerId> = if fair.is_empty() {
        offered
            .iter()
            .copied()
            .filter(|p| !seen.is_teammate(*p))
            .collect()
    } else {
        fair
    };
    let archenemy = super::knobs::knobs().archenemy > 0.0 && threat::many_opponents(seen);
    // What the seat's untapped creatures surely deal a player this turn, every blocker of theirs blocking.
    let strikers: Vec<Body> = all
        .iter()
        .filter(|body| {
            !body.is_creature()
                || (body.controller == seen.seat() && !body.tapped)
                || !seen.is_teammate(body.controller)
        })
        .cloned()
        .collect();
    let own_team = seen.team_of(seen.seat());
    let ready: Vec<ObjectId> = strikers
        .iter()
        .filter(|body| {
            body.controller == seen.seat()
                && !mtg_engine::keywords::summoning_sick(seen.state(), body.id)
        })
        .map(|body| body.id)
        .collect();
    let reach = |player: PlayerId| {
        if follows(Rule::SureKill) {
            sure_damage(seen, &strikers, &ready, player)
        } else {
            pressure(seen, &strikers, own_team, seen.team_of(player))
        }
    };
    let aiming = threat::aim_worths(seen, &pool, &all);
    for (player, worth_aiming) in pool.into_iter().zip(aiming) {
        let life = seen.life(player);
        let board = threat::player_threat(seen, player, &all);
        // Untapped creatures that punish the seat's attackers make a player a worse target.
        let walls = bodies
            .values()
            .filter(|blocker| {
                blocker.controller == player && blocker.is_creature() && !blocker.tapped
            })
            .filter(|blocker| {
                halt::spend_on(bodies.len() / 8);
                bodies.values().any(|attacker| {
                    attacker.controller == seen.seat()
                        && attacker.is_creature()
                        && (punishes(blocker, attacker, worth)
                            || trades_up(blocker, attacker, worth))
                })
            })
            .count();
        let wall = super::knobs::knobs().wall * f64::from(u32::try_from(walls).unwrap_or(u32::MAX));
        let score = if boss {
            // A boss's side weighs threat against the attention a hero already got, never weakness alone.
            board + super::spotlight::lean(seen, player)
                - super::knobs::knobs().wall * f64::from(u32::try_from(walls).unwrap_or(u32::MAX))
                + if life <= power { 10.0 } else { 0.0 }
        } else if archenemy {
            // Several opponents: the one the seat surely kills now, else by threat, never low life alone.
            if life <= reach(player) {
                2.0 * KILLS - f64::from(life)
            } else {
                worth_aiming - wall
            }
        } else if life <= power {
            1_000.0 - f64::from(life)
        } else {
            board + 0.5 * f64::from(40 - life.min(40)) - wall
        };
        found.push(Aimed {
            player,
            threat: board,
            lean: threat::rivalry_lean(seen, player),
            walls,
            score,
        });
        worths.push(worth_aiming);
    }
    if archenemy && !boss && follows(Rule::Through) {
        by_reach(seen, &all, &ready, &worths, &mut found);
    }
    found
}

/// The least that a point of an opponent's worth counts while none of the seat's creatures gets at them: it only orders
/// those nobody can attack.
const OUT_OF_REACH: f64 = 0.001;

/// Scores each of `found` the seat does not surely kill, worth `worths` as a target, by the damage the creatures `ready`
/// deal them that no blocker makes a loss, times their chance to win: what the attack takes from the chance that somebody
/// else wins.
fn by_reach(
    seen: &Seen<'_>,
    field: &[Body],
    ready: &[ObjectId],
    worths: &[f64],
    found: &mut [Aimed],
) {
    let sent: Vec<&Body> = field
        .iter()
        .filter(|b| ready.contains(&b.id) && b.is_creature())
        .collect();
    for ((aim, chance), worth) in found.iter_mut().zip(threat::chances(worths)).zip(worths) {
        if aim.score >= KILLS {
            continue;
        }
        let through: i32 = sent
            .iter()
            .filter(|body| unpunished(seen, field, body, Some(aim.player)))
            .map(|body| body.strength() * if body.keys.double_strike { 2 } else { 1 })
            .sum();
        aim.score = chance * f64::from(through) + OUT_OF_REACH * worth;
    }
}

/// Each attacker the seat may declare with the defender it attacks: `at` when offered, else an opposing player, else
/// an opposing planeswalker; a creature with only teammates to attack is left out unless it must attack.
fn aimed(seen: &Seen<'_>, options: &AttackOptions, at: Option<PlayerId>) -> Attack {
    let opposing = |target: &AttackTarget| match target {
        AttackTarget::Player(player) => !seen.is_teammate(*player),
        AttackTarget::Planeswalker(object) if follows(Rule::Walkers) => {
            walkers::prize(seen, &seen.bodies(), *object).is_some()
        }
        AttackTarget::Planeswalker(object) => seen
            .controller(*object)
            .is_some_and(|p| !seen.is_teammate(p)),
    };
    let mut attack = Vec::new();
    for option in &options.attackers {
        let target = at
            .map(AttackTarget::Player)
            .filter(|target| option.defenders.contains(target))
            .or_else(|| {
                option
                    .defenders
                    .iter()
                    .copied()
                    .find(|t| {
                        matches!(t, AttackTarget::Player(p) if super::spotlight::may_aim(seen, *p))
                            && opposing(t)
                    })
                    .or_else(|| {
                        option
                            .defenders
                            .iter()
                            .copied()
                            .find(|t| matches!(t, AttackTarget::Player(_)) && opposing(t))
                    })
            })
            .or_else(|| option.defenders.iter().copied().find(opposing))
            .or_else(|| {
                options
                    .required
                    .contains(&option.object)
                    .then(|| option.defenders.first().copied())
                    .flatten()
            });
        if let Some(target) = target {
            attack.push((option.object, target));
        }
    }
    attack
}

/// `attacks` without those at a hero the spotlight spares ([`super::spotlight::fair_attack`]), unless none is left.
fn keep_fair(seen: &Seen<'_>, attacks: &mut Vec<Attack>) {
    if attacks
        .iter()
        .any(|attack| super::spotlight::fair_attack(seen, attack))
    {
        attacks.retain(|attack| super::spotlight::fair_attack(seen, attack));
    }
}

/// The opponent the seat's attacks go at: a boss's side aims at the hero it eyes unless the engine finds a reason not to
/// ([`super::spotlight::attack_aim`]); any other seat, and a boss's side with no hero to attack, by [`focus`].
fn aim_of(
    seen: &Seen<'_>,
    bodies: &BTreeMap<ObjectId, Body>,
    options: &AttackOptions,
) -> Option<PlayerId> {
    super::spotlight::attack_aim(seen, options)
        .map(|aim| aim.hero)
        .or_else(|| focus(seen, bodies, &offered_players(options)))
}

/// `attacks` without those that go at another hero than the one a boss's side's attacks are bound to
/// ([`super::spotlight::bound_attack`]), unless none is left.
fn keep_bound(seen: &Seen<'_>, options: &AttackOptions, attacks: &mut Vec<Attack>) {
    let Some(aim) = super::spotlight::attack_aim(seen, options) else {
        return;
    };
    if attacks
        .iter()
        .any(|attack| super::spotlight::bound_attack(seen, options, &aim, attack))
    {
        attacks.retain(|attack| super::spotlight::bound_attack(seen, options, &aim, attack));
    }
}

/// The players `options` lets the seat attack.
fn offered_players(options: &AttackOptions) -> Vec<PlayerId> {
    let mut players: Vec<PlayerId> = Vec::new();
    for option in &options.attackers {
        for target in &option.defenders {
            if let AttackTarget::Player(player) = target
                && !players.contains(player)
            {
                players.push(*player);
            }
        }
    }
    players
}

/// Whether the untapped creature `body` of an opponent blocks for `target`: only the creatures of the attacked player's
/// team do, and of the heroes only the one a boss aims at; any may while nobody is named.
fn blocks_for(seen: &Seen<'_>, target: Option<PlayerId>, body: &Body) -> bool {
    body.is_creature()
        && !body.tapped
        && !seen.is_teammate(body.controller)
        && target.is_none_or(|target| {
            if super::spotlight::boss_seat(seen) {
                body.controller == target
            } else {
                !follows(Rule::OwnBlockers) || seen.same_team(body.controller, target)
            }
        })
}

/// Whether `attacker` deals damage and no creature that blocks for `target` makes its attack a loss.
fn unpunished(seen: &Seen<'_>, field: &[Body], attacker: &Body, target: Option<PlayerId>) -> bool {
    let worth = |body: &Body| worth_in_fight(seen, body, field);
    let mut walls = field.iter().filter(|b| blocks_for(seen, target, b));
    if attacker.strength() < 1 {
        return false;
    }
    if !follows(Rule::Evasion) {
        return !walls.any(|b| punishes(b, attacker, worth));
    }
    let may = |b: &Body| pair_may_block(seen.state(), attacker.id, b.id);
    // Striking first, it kills a small blocker before that deals damage.
    let first = |b: &Body| {
        attacker.keys.first_strike
            && !b.keys.first_strike
            && !b.keys.double_strike
            && kills(attacker, b)
    };
    let mut punished = field
        .iter()
        .filter(|b| blocks_for(seen, target, b))
        .filter(|b| punishes(b, attacker, worth) && !first(b) && may(b));
    if punished.next().is_none() {
        return true;
    }
    let needs = blockers_needed(seen.state(), attacker.id);
    needs > 1 && walls.filter(|b| may(b)).count() < needs
}

/// The attack read off the battlefield alone ([`open_attack`]), the fewest creatures that take out an opposing
/// planeswalker worth more than their damage turned at it ([`walkers::turned`]) unless it kills a player.
pub fn quick_attack(seen: &Seen<'_>, options: &AttackOptions) -> Attack {
    let attack = open_attack(seen, options);
    at_prizes(seen, options, attack)
}

/// The planeswalkers and battles worth attacking and every permanent, when there are such.
fn prizes(seen: &Seen<'_>, options: &AttackOptions) -> Option<(Vec<Body>, Vec<Prize>)> {
    let offered = options.attackers.iter().any(|option| {
        let mut targets = option.defenders.iter();
        targets.any(|target| matches!(target, AttackTarget::Planeswalker(_)))
    });
    if !offered || !follows(Rule::Walkers) {
        return None;
    }
    let field = seen.bodies();
    let at = aim_of(seen, &bodies_by_id(seen), options);
    let found = walkers::prizes(seen, options, &field, at);
    (!found.is_empty()).then_some((field, found))
}

/// `attack` with creatures turned at the planeswalkers worth it, unless it kills a player.
fn at_prizes(seen: &Seen<'_>, options: &AttackOptions, attack: Attack) -> Attack {
    let Some((field, found)) = prizes(seen, options) else {
        return attack;
    };
    if lethal(seen, &attack) {
        return attack;
    }
    let may = |body: &Body, holder| unpunished(seen, &field, body, Some(holder));
    walkers::turned(seen, options, &field, &found, attack, may)
}

/// The attack at players read off the battlefield alone: every creature that no untapped defender can block, kill and
/// survive, and every creature when together they deal lethal damage past the defenders' blockers.
fn open_attack(seen: &Seen<'_>, options: &AttackOptions) -> Attack {
    let bodies = bodies_by_id(seen);
    let at = aim_of(seen, &bodies, options);
    let all = aimed(seen, options, at);
    let attacking: Vec<&Body> = all.iter().filter_map(|(id, _)| bodies.get(id)).collect();
    if let Some(target) = at {
        let mut powers: Vec<i32> = attacking
            .iter()
            .map(|body| body.strength() * if body.keys.double_strike { 2 } else { 1 })
            .collect();
        powers.sort_unstable_by(|a, b| b.cmp(a));
        let walls = bodies.values().filter(|b| blocks_for(seen, at, b)).count();
        let through: i32 = powers.iter().skip(walls).sum();
        let life = seen.life(target);
        let sure = || {
            let field: Vec<Body> = bodies.values().cloned().collect();
            let sent: Vec<ObjectId> = all
                .iter()
                .filter(|(_, aim)| *aim == AttackTarget::Player(target))
                .map(|(id, _)| *id)
                .collect();
            sure_damage(seen, &field, &sent, target) >= life
        };
        if (through >= life || (follows(Rule::SureKill) && sure())) && options.accepts(&all) {
            return all;
        }
    }
    let field: Vec<Body> = bodies.values().cloned().collect();
    let free_at = |id: &ObjectId, target: &AttackTarget| {
        let defending = defending_player(seen.state(), *target);
        bodies
            .get(id)
            .is_some_and(|attacker| unpunished(seen, &field, attacker, defending))
    };
    let attack: Attack = all
        .iter()
        .copied()
        .filter(|(id, target)| options.required.contains(id) || free_at(id, target))
        .collect();
    if options.accepts(&attack) {
        attack
    } else {
        options.legal_attack()
    }
}

/// The damage the opposing teams could deal the seat's team on their next attacks if `attack` is declared: its
/// attackers without vigilance stay tapped through those turns and cannot block.
pub fn crack_back(seen: &Seen<'_>, attack: &Attack) -> i32 {
    let mut bodies = seen.bodies();
    for body in &mut bodies {
        if attack.iter().any(|(id, _)| *id == body.id) && !body.keys.vigilance {
            body.tapped = true;
        }
    }
    let own = seen.team_of(seen.seat());
    let mut teams: Vec<u32> = Vec::new();
    for player in seen.alive() {
        let team = seen.team_of(player);
        if team != own && !teams.contains(&team) {
            teams.push(team);
        }
    }
    teams
        .into_iter()
        .map(|team| pressure(seen, &bodies, team, own))
        .sum()
}

/// `attack` with the creatures it leaves home sent at other opponents none of whose untapped creatures punishes them,
/// each as long as the opposing teams' next attacks take less than half the seat's life, or no more than without it.
fn at_the_open(seen: &Seen<'_>, options: &AttackOptions, mut attack: Attack) -> Attack {
    if !follows(Rule::OpenPlayer) || super::spotlight::boss_seat(seen) {
        return attack;
    }
    let field = seen.bodies();
    let worth = |body: &Body| worth_in_fight(seen, body, &field);
    let open = |sent: &Body, player: PlayerId| {
        !field.iter().any(|wall| {
            wall.is_creature()
                && !wall.tapped
                && seen.same_team(wall.controller, player)
                && punishes(wall, sent, worth)
        })
    };
    // Read once, and only when a creature may go.
    let (players, aims) = (seen.alive(), OnceCell::new());
    for option in &options.attackers {
        let Some(sent) = field.iter().find(|body| body.id == option.object) else {
            continue;
        };
        if sent.strength() < 1 || attack.iter().any(|(id, _)| *id == option.object) {
            continue;
        }
        let target = option
            .defenders
            .iter()
            .filter_map(|target| match target {
                AttackTarget::Player(player) => Some(*player),
                AttackTarget::Planeswalker(_) => None,
            })
            .filter(|player| !seen.is_teammate(*player) && open(sent, *player))
            .map(|player| {
                let aims = aims.get_or_init(|| threat::aim_worths(seen, &players, &field));
                let at = players.iter().position(|p| *p == player);
                (at.and_then(|at| aims.get(at)).map_or(0.0, |a| *a), player)
            })
            .max_by(|a, b| a.0.total_cmp(&b.0));
        let Some((_, player)) = target else { continue };
        let before = follows(Rule::VainGuard).then(|| crack_back(seen, &attack));
        attack.push((option.object, AttackTarget::Player(player)));
        let now = crack_back(seen, &attack);
        let kept = 2 * now < seen.life(seen.seat()) || before.is_some_and(|before| now <= before);
        if !kept || !options.accepts(&attack) {
            attack.pop();
        }
    }
    attack
}

/// The attack at players that keeps enough creatures home ([`guarded_attack`]), with creatures turned at the
/// planeswalkers worth it as in [`quick_attack`].
pub fn safe_attack(seen: &Seen<'_>, options: &AttackOptions) -> Attack {
    let attack = guarded_attack(seen, options);
    at_prizes(seen, options, attack)
}

/// [`open_attack`] that keeps enough creatures home to survive the opposing teams' next attacks
/// ([`crack_back`]), its best blockers first, unless the attack is lethal itself.
fn guarded_attack(seen: &Seen<'_>, options: &AttackOptions) -> Attack {
    let mut attack = open_attack(seen, options);
    let life = seen.life(seen.seat());
    if lethal(seen, &attack) {
        return attack;
    }
    if crack_back(seen, &attack) < life {
        return at_the_open(seen, options, attack);
    }
    let open = attack.clone();
    let bodies = bodies_by_id(seen);
    let mut keep: Vec<(i32, ObjectId)> = attack
        .iter()
        .filter(|(id, _)| !options.required.contains(id))
        .filter_map(|(id, _)| {
            bodies
                .get(id)
                .map(|body| (body.toughness() + body.strength(), *id))
        })
        .collect();
    keep.sort_by_key(|(worth, id)| (std::cmp::Reverse(*worth), *id));
    for (_, id) in &keep {
        attack.retain(|(attacker, _)| attacker != id);
        if crack_back(seen, &attack) < life {
            break;
        }
    }
    if follows(Rule::VainGuard) {
        let least_first = keep.iter().rev();
        let held = least_first.filter_map(|(_, id)| open.iter().find(|(sent, _)| sent == id));
        attack = without_vain_guards(seen, attack, held, life);
    }
    if options.accepts(&attack) {
        attack
    } else {
        options.legal_attack()
    }
}

/// `attack` with those of the `held` sent as well whose staying home saves nothing: the attacks to come stay below
/// `life`, or no larger than they are without them.
fn without_vain_guards<'a>(
    seen: &Seen<'_>,
    mut attack: Attack,
    held: impl Iterator<Item = &'a (ObjectId, AttackTarget)>,
    life: i32,
) -> Attack {
    let mut back = crack_back(seen, &attack);
    for pick in held {
        if attack.contains(pick) {
            continue;
        }
        attack.push(*pick);
        let now = crack_back(seen, &attack);
        if now < life || now <= back {
            back = now;
        } else {
            attack.pop();
        }
    }
    attack
}

/// Whether `attack` kills a defending player outright if each of that player's team's untapped creatures blocks one of
/// its biggest attackers.
pub fn lethal(seen: &Seen<'_>, attack: &Attack) -> bool {
    let bodies = bodies_by_id(seen);
    let mut players: Vec<PlayerId> = Vec::new();
    for (_, target) in attack {
        if let AttackTarget::Player(player) = target
            && !players.contains(player)
        {
            players.push(*player);
        }
    }
    let field: Vec<Body> = bodies.values().cloned().collect();
    players.into_iter().any(|player| {
        if follows(Rule::SureKill) {
            let sent: Vec<ObjectId> = attack
                .iter()
                .filter(|(_, target)| *target == AttackTarget::Player(player))
                .map(|(id, _)| *id)
                .collect();
            if sure_damage(seen, &field, &sent, player) >= seen.life(player) {
                return true;
            }
        }
        let blockers = bodies
            .values()
            .filter(|body| {
                body.is_creature() && !body.tapped && seen.same_team(body.controller, player)
            })
            .count();
        let mut powers: Vec<i32> = attack
            .iter()
            .filter(|(_, target)| *target == AttackTarget::Player(player))
            .filter_map(|(id, _)| bodies.get(id))
            .map(|body| body.strength() * if body.keys.double_strike { 2 } else { 1 })
            .collect();
        powers.sort_unstable_by(|a, b| b.cmp(a));
        powers.iter().skip(blockers).sum::<i32>() >= seen.life(player)
    })
}

/// The attack that kills a player whatever they block, when there is one and the other opponents cannot kill the seat
/// for it: the quick attack, at a table of several opponents without the creatures that the kill does not need and a
/// blocker would eat. A boss's side has none, since the spotlight chooses its attacks.
pub fn sure_kill(seen: &Seen<'_>, options: &AttackOptions) -> Option<Attack> {
    if !follows(Rule::SureKill) || super::spotlight::boss_seat(seen) {
        return None;
    }
    let mut attack = quick_attack(seen, options);
    let field = seen.bodies();
    let Some((_, AttackTarget::Player(player))) = attack.first().copied() else {
        return None;
    };
    let kills = |attack: &Attack| {
        let sent: Vec<ObjectId> = attack
            .iter()
            .filter(|(_, target)| *target == AttackTarget::Player(player))
            .map(|(id, _)| *id)
            .collect();
        sure_damage(seen, &field, &sent, player) >= seen.life(player)
    };
    if !kills(&attack) || !options.accepts(&attack) {
        return None;
    }
    let last = seen
        .opponents()
        .into_iter()
        .all(|other| seen.same_team(other, player));
    if last {
        return Some(attack);
    }
    let eaten = |id: ObjectId| {
        field.iter().find(|body| body.id == id).is_some_and(|body| {
            field.iter().any(|blocker| {
                blocker.is_creature()
                    && !blocker.tapped
                    && seen.same_team(blocker.controller, player)
                    && punishes(blocker, body, |body| worth_in_fight(seen, body, &field))
            })
        })
    };
    for (id, _) in attack.clone() {
        if options.required.contains(&id) || !eaten(id) {
            continue;
        }
        let without: Attack = attack.iter().copied().filter(|(a, _)| *a != id).collect();
        if kills(&without) && options.accepts(&without) {
            attack = without;
        }
    }
    let attack = surplus(seen, options, &field, attack, player);
    let attack = super::clash::another_kill(seen, options, attack);
    (crack_back(seen, &attack) < seen.life(seen.seat())).then_some(attack)
}

/// How far past the life of its player an attack goes that spares nobody for another: a trick may stop some of it.
const TO_SPARE: i32 = 4;

/// `attack`, which kills `player`, with the creatures it can spare sent at the other opponent they harm most: one they
/// kill as well, or one with nothing that punishes them.
fn surplus(
    seen: &Seen<'_>,
    options: &AttackOptions,
    field: &[Body],
    attack: Attack,
    player: PlayerId,
) -> Attack {
    if !follows(Rule::Surplus) {
        return attack;
    }
    let worth = |body: &Body| worth_in_fight(seen, body, field);
    let dealt = |attack: &Attack, player: PlayerId| {
        let sent: Vec<ObjectId> = attack
            .iter()
            .filter(|(_, target)| *target == AttackTarget::Player(player))
            .map(|(id, _)| *id)
            .collect();
        sure_damage(seen, field, &sent, player)
    };
    let mut order: Vec<&Body> = field
        .iter()
        .filter(|body| attack.iter().any(|(id, _)| *id == body.id))
        .collect();
    order.sort_by_key(|body| (body.strength(), body.id));
    let sent_at = |other: PlayerId, all: bool| -> Attack {
        let mut split = attack.clone();
        for body in &order {
            let may = options.attackers.iter().any(|option| {
                option.object == body.id && option.defenders.contains(&AttackTarget::Player(other))
            });
            let safe = !field.iter().any(|wall| {
                wall.is_creature()
                    && !wall.tapped
                    && seen.same_team(wall.controller, other)
                    && punishes(wall, body, worth)
            });
            if !may || !(all || safe) {
                continue;
            }
            let mut moved = split.clone();
            for (id, target) in &mut moved {
                if *id == body.id {
                    *target = AttackTarget::Player(other);
                }
            }
            if dealt(&moved, player) >= seen.life(player) + TO_SPARE {
                split = moved;
            }
        }
        split
    };
    let mut best = (0, attack.clone());
    for other in seen.opponents() {
        if seen.same_team(other, player) {
            continue;
        }
        for all in [true, false] {
            let split = sent_at(other, all);
            let harm = dealt(&split, other);
            let kills = harm >= seen.life(other);
            // Past a kill nothing counts but the kill; creatures a blocker eats go along for one alone.
            let worth = if kills { 1000 - seen.life(other) } else { harm };
            if (kills || !all) && worth > best.0 && options.accepts(&split) {
                best = (worth, split);
            }
        }
    }
    best.1
}

/// [`sure_kill`] when `engine` takes it as declared: an attack may cost mana, life or permanents the seat has not.
pub fn payable_kill(engine: &Engine, seen: &Seen<'_>, options: &AttackOptions) -> Option<Attack> {
    let kill = sure_kill(seen, options)?;
    let decision = engine.decision()?.clone();
    let answer = Answer::DeclareAttackers(kill.clone());
    (affordable_attack(options, &kill) == kill
        && apply_answer(&mut engine.clone(), &decision, answer).is_ok())
    .then_some(kill)
}

/// What a combat forecast is worth to `seen`'s team: the values of opposing creatures that die less its own, the life
/// its players lose (a lethal hit weighing like a lost game) and half of what its opponents lose.
pub(super) fn forecast_score(
    seen: &Seen<'_>,
    values: &BTreeMap<ObjectId, f64>,
    forecast: &CombatForecast,
) -> f64 {
    let mut score = 0.0;
    for creature in forecast.creatures.iter().filter(|c| c.dies) {
        let value = values.get(&creature.object).copied().unwrap_or(2.0);
        let ours = seen
            .controller(creature.object)
            .is_some_and(|p| seen.is_teammate(p));
        score += if ours { -value } else { value };
    }
    if follows(Rule::Guards) && !forecast.attacked.is_empty() {
        let field = seen.bodies();
        for hit in forecast.attacked.iter().filter(|hit| hit.damage > 0) {
            score += walkers::damage_gain(seen, &field, hit.object, hit.damage, hit.dies);
        }
    }
    for player in &forecast.players {
        let ours = seen.is_teammate(player.player);
        let value = if ours { own_life } else { life_value };
        let change = value(player.life_after) - value(player.life);
        if ours {
            if player.lethal
                || player.life_after <= 0
                || (follows(Rule::OtherDeaths)
                    && super::clash::other_death(seen, forecast, player.player))
            {
                score -= super::knobs::knobs().lethal_hit;
                // The less past lethal the better: one more block may be enough.
                if follows(Rule::Survive) {
                    score -= 5.0 * f64::from(player.life_after.clamp(-60, 0).abs());
                }
            } else {
                score += change;
            }
        } else {
            score -= 0.5 * change;
        }
    }
    score
}

/// Blocks for `player`, built greedily on the engine's forecast of the pending declaration: start from what the rules
/// require and add the block that improves the forecast most until none does or `budget` forecasts are spent. With
/// `gangs`, two creatures may block one attacker together; a menace attacker always needs two.
pub fn greedy_blocks(
    engine: &Engine,
    player: PlayerId,
    options: &BlockOptions,
    budget: &mut u32,
    gangs: bool,
) -> Blocks {
    scored_blocks(&mut Fights::of(engine, player, options), budget, gangs).1
}

/// Forecasts that tell which damage does not reach a creature with a shield.
const SHIELDS: u32 = 6;

/// The blocks to better: those the rules ask for or, when the forecast likes them more, those of arithmetic.
fn first_blocks(fights: &mut Fights<'_>, budget: &mut u32) -> (f64, Blocks) {
    let plain = fights.options().legal_blocks();
    let held = fights.score(&plain, budget).unwrap_or(f64::MIN);
    if follows(Rule::Reckoned) {
        let few = SHIELDS.min(*budget / 2);
        *budget -= few - fights.ask_shields(few);
        let reckoned = fights.reckoned();
        if let Some(worth) = fights.score(&reckoned, budget)
            && worth > held
        {
            return (worth, reckoned);
        }
    }
    (held, plain)
}

/// [`greedy_blocks`] among `fights`, with what their forecast is worth.
fn scored_blocks(fights: &mut Fights<'_>, budget: &mut u32, gangs: bool) -> (f64, Blocks) {
    let options = fights.options();
    let (mut best, mut blocks) = first_blocks(fights, budget);
    loop {
        let mut improved: Option<(f64, Blocks)> = None;
        for option in &options.blockers {
            let used = blocks.iter().filter(|(b, _)| *b == option.object).count();
            if used > option.extra {
                continue;
            }
            for attacker in &option.can_block {
                if blocks.contains(&(option.object, *attacker)) {
                    continue;
                }
                let mut single = blocks.clone();
                single.push((option.object, *attacker));
                let needs_two = options
                    .min_blockers
                    .iter()
                    .any(|(a, n)| a == attacker && *n >= 2);
                let mut tries = vec![single.clone()];
                if needs_two || gangs {
                    for other in options
                        .blockers
                        .iter()
                        .filter(|o| o.object > option.object && o.can_block.contains(attacker))
                        .filter(|o| !blocks.iter().any(|(b, _)| *b == o.object))
                    {
                        let mut pair = single.clone();
                        pair.push((other.object, *attacker));
                        tries.push(pair);
                    }
                }
                for candidate in tries {
                    if let Some(value) = fights.score(&candidate, budget)
                        && value > best + 0.01
                        && improved.as_ref().is_none_or(|(held, _)| value > *held)
                    {
                        improved = Some((value, candidate));
                    }
                }
            }
        }
        if improved.is_none() && gangs && follows(Rule::Triples) {
            for candidate in super::clash::threes(fights.seen(), options, &blocks) {
                if let Some(value) = fights.score(&candidate, budget)
                    && value > best + 0.01
                    && improved.as_ref().is_none_or(|(held, _)| value > *held)
                {
                    improved = Some((value, candidate));
                }
            }
        }
        match improved {
            Some((value, better)) => {
                best = value;
                blocks = better;
            }
            None => break,
        }
    }
    (best, blocks)
}

/// [`greedy_blocks`] without gangs, within `budget` forecasts: the blocks every seat makes in a simulation.
pub fn quick_blocks(
    engine: &Engine,
    player: PlayerId,
    options: &BlockOptions,
    budget: u32,
) -> Blocks {
    let mut budget = budget.max(4);
    // Arithmetic has looked at the whole combat; the forecast only says whether to block so at all.
    if follows(Rule::Reckoned) {
        return first_blocks(&mut Fights::of(engine, player, options), &mut budget).1;
    }
    greedy_blocks(engine, player, options, &mut budget, false)
}

/// Block sets worth comparing for `seat`, the greedy blocks with gangs first: those, the greedy blocks without gangs,
/// no blocks, and the greedy blocks less each one; `budget` forecasts are shared by the two greedy builds.
pub fn block_candidates(
    engine: &Engine,
    seat: PlayerId,
    options: &BlockOptions,
    budget: u32,
) -> Vec<Blocks> {
    let half = budget / 2;
    let mut first = half;
    let mut fights = Fights::of(engine, seat, options);
    let greedy = scored_blocks(&mut fights, &mut first, true).1;
    let mut second = budget - half;
    let plain = scored_blocks(&mut fights, &mut second, false).1;
    let plain = last_stand(engine, seat, options, plain);
    let mut candidates: Vec<Blocks> = vec![greedy.clone(), plain, options.legal_blocks()];
    for at in 0..greedy.len() {
        let mut fewer = greedy.clone();
        fewer.remove(at);
        candidates.push(fewer);
    }
    let mut unique: Vec<Blocks> = Vec::new();
    for blocks in candidates {
        if !unique.contains(&blocks) && options.accepts(&blocks) {
            unique.push(blocks);
        }
    }
    if unique.is_empty() {
        unique.push(greedy);
    }
    unique
}

/// The forecasts a seat about to die looks at besides its budget.
const LAST_STAND: u32 = 400;

/// Whether `blocks` leave `seat` dead by the forecast.
fn dies(engine: &Engine, seat: PlayerId, blocks: &Blocks) -> bool {
    let seen = Seen::new(engine.state(), seat);
    let answer = Answer::DeclareBlockers(blocks.clone());
    engine
        .preview_forecast(seat, &answer)
        .is_ok_and(|forecast| {
            let mut own = forecast.players.iter().filter(|p| p.player == seat);
            own.any(|p| p.lethal || p.life_after <= 0)
                || super::clash::other_death(&seen, &forecast, seat)
        })
}

/// `blocks`, or when they leave `seat` dead blocks that do not, found with more forecasts: a wide combat uses up the
/// budget before every attacker is met.
fn last_stand(engine: &Engine, seat: PlayerId, options: &BlockOptions, blocks: Blocks) -> Blocks {
    if !follows(Rule::LastStand) || !dies(engine, seat, &blocks) {
        return blocks;
    }
    let mut left = LAST_STAND;
    let mut fights = Fights::of(engine, seat, options);
    for gangs in [false, true] {
        let more = scored_blocks(&mut fights, &mut left, gangs).1;
        if options.accepts(&more) && !dies(engine, seat, &more) {
            return more;
        }
    }
    blocks
}

/// The seat's blocks: [`greedy_blocks`] within the search's forecast budget. A search that looks ahead also blocks with
/// two creatures together and then simulates each of [`block_candidates`] through the next turn's combat, so what
/// survives to attack or block next turn counts too.
pub fn plan_blocks(search: &mut Search, engine: &Engine, options: &BlockOptions) -> Blocks {
    let mut budget = 0;
    while search.take_forecast() {
        budget += 1;
    }
    let seat = search.seat();
    if !search.compares_fights() {
        if !follows(Rule::Gangs) {
            return greedy_blocks(engine, seat, options, &mut budget, false);
        }
        // Two on the best attacker may leave the others none: both ways are built and the better one stands.
        let mut fights = Fights::of(engine, seat, options);
        let mut half = budget.div_ceil(2);
        let (alone, single) = scored_blocks(&mut fights, &mut half, false);
        let mut rest = budget / 2 + half;
        let (together, pairs) = scored_blocks(&mut fights, &mut rest, true);
        let blocks = if together > alone { pairs } else { single };
        return last_stand(engine, seat, options, blocks);
    }
    let candidates = block_candidates(engine, seat, options, budget);
    let fallback = candidates[0].clone();
    // Nothing to compare: playing the only blocks on would tell nothing.
    if candidates.len() == 1 {
        return fallback;
    }
    let answers = candidates
        .into_iter()
        .map(Answer::DeclareBlockers)
        .collect();
    match search.best(engine, answers, Horizon::NextTurn) {
        Some((Answer::DeclareBlockers(blocks), _)) => blocks,
        _ => fallback,
    }
}

/// The attacks at the planeswalkers and battles worth it ([`walkers::candidates`]) and the attack at players alone; none
/// while nothing of the kind is offered.
fn prize_candidates(seen: &Seen<'_>, options: &AttackOptions, all: &Attack) -> Vec<Attack> {
    let Some((field, found)) = prizes(seen, options) else {
        return Vec::new();
    };
    let open = open_attack(seen, options);
    let may = |body: &Body, holder| unpunished(seen, &field, body, Some(holder));
    let mut attacks = walkers::candidates(seen, options, &field, &found, (&open, all), may);
    attacks.push(open);
    attacks
}

/// Attacks worth comparing for the seat, each accepted and different, the likeliest first: the safe attack
/// ([`safe_attack`]), the quick attack, every creature at the focused opponent, no attack, every creature at each
/// other opponent, those at a planeswalker or battle, and the quick attack with one creature more or less.
pub fn attack_candidates(seen: &Seen<'_>, options: &AttackOptions) -> Vec<Attack> {
    let bodies = bodies_by_id(seen);
    let offered = offered_players(options);
    let at = aim_of(seen, &bodies, options);
    let all = aimed(seen, options, at);
    let quick = quick_attack(seen, options);
    let mut candidates: Vec<Attack> = vec![
        safe_attack(seen, options),
        quick.clone(),
        all.clone(),
        options.legal_attack(),
    ];
    let held = candidates[0].clone();
    candidates.insert(1, super::clash::better_attack(seen, options, held, &[]));
    for other in offered
        .iter()
        .copied()
        .filter(|p| Some(*p) != at && !seen.is_teammate(*p))
    {
        candidates.push(aimed(seen, options, Some(other)));
    }
    candidates.extend(prize_candidates(seen, options, &all));
    for pick in &all {
        let toggled: Attack = if quick.iter().any(|(id, _)| *id == pick.0) {
            quick
                .iter()
                .copied()
                .filter(|(id, _)| *id != pick.0)
                .collect()
        } else {
            quick
                .iter()
                .copied()
                .chain(std::iter::once(*pick))
                .collect()
        };
        candidates.push(toggled);
    }
    let mut keys: Vec<Attack> = Vec::new();
    let mut unique: Vec<Attack> = Vec::new();
    for attack in candidates {
        let attack = affordable_attack(options, &attack);
        let mut key = attack.clone();
        key.sort_unstable_by_key(|(id, _)| *id);
        if !keys.contains(&key) && options.accepts(&attack) {
            keys.push(key);
            unique.push(attack);
        }
    }
    keep_fair(seen, &mut unique);
    keep_bound(seen, options, &mut unique);
    if unique.is_empty() {
        unique.push(options.legal_attack());
    }
    unique
}

/// What an engine must be worth beyond the creature that would trade with it to stay at home.
const DEARER: f64 = 5.0;

/// Whether `blocker` can block `attacker`, kill it and live.
pub fn eats(blocker: &Body, attacker: &Body) -> bool {
    let first = |body: &Body| body.keys.first_strike || body.keys.double_strike;
    attacker.blockable_by(blocker)
        && !attacker.keys.menace
        && !blocker.cant_block
        && kills(blocker, attacker)
        && (!kills(attacker, blocker) || (first(blocker) && !first(attacker)))
}

/// The untapped creature of `player`'s team that can eat the engine or commander `sent`, or trade with it at far less
/// worth; none for a creature that only fights.
pub fn risked<'b>(
    seen: &Seen<'_>,
    field: &'b [Body],
    sent: &Body,
    player: PlayerId,
) -> Option<&'b Body> {
    if threat::engine_value(seen, sent, field) < 4.0 || sent.keys.indestructible {
        return None;
    }
    let worth = threat::object_threat(seen, sent, field);
    field.iter().find(|wall| {
        let trades = kills(wall, sent) && !sent.keys.first_strike;
        seen.same_team(wall.controller, player)
            && wall.is_creature()
            && !wall.tapped
            && !wall.cant_block
            && sent.blockable_by(wall)
            && !sent.keys.menace
            && (eats(wall, sent) || trades)
            && threat::object_threat(seen, wall, field) + DEARER < worth
    })
}

/// `attack` without the engines and commanders a far lesser creature stops ([`risked`]), unless it kills.
fn engines_home(seen: &Seen<'_>, options: &AttackOptions, attack: Attack) -> Attack {
    if !follows(Rule::Engines) || lethal(seen, &attack) {
        return attack;
    }
    let field = seen.bodies();
    let mut safe = attack.clone();
    safe.retain(|(id, target)| {
        let player = match target {
            AttackTarget::Player(player) => Some(*player),
            target if follows(Rule::Walkers) => defending_player(seen.state(), *target),
            AttackTarget::Planeswalker(_) => None,
        };
        let sent = field.iter().find(|body| body.id == *id);
        options.required.contains(id)
            || player.is_none_or(|player| {
                sent.is_none_or(|sent| risked(seen, &field, sent, player).is_none())
            })
    });
    if options.accepts(&safe) { safe } else { attack }
}

/// The seat's attack: the one it finds ([`best_attack`]) without the engines it would lose for little.
pub fn plan_attack(search: &mut Search, engine: &Engine, options: &AttackOptions) -> Attack {
    let attack = best_attack(search, engine, options);
    let seen = Seen::new(engine.state(), search.seat());
    sentries_home(&seen, options, engines_home(&seen, options, attack))
}

/// `attack` without the creatures that hold back at least the damage they would deal, in a duel and unless it kills: each
/// creature of the opponent that one of them blocks, and kills or outlives, is held once, those that stay home first.
pub fn sentries_home(seen: &Seen<'_>, options: &AttackOptions, attack: Attack) -> Attack {
    let duel = matches!(seen.opponents()[..], [_]);
    if !follows(Rule::Sentries) || !duel || attack.is_empty() || lethal(seen, &attack) {
        return attack;
    }
    let field = seen.bodies();
    let strikes = |body: &Body| body.strength() * if body.keys.double_strike { 2 } else { 1 };
    let mut foes: Vec<&Body> = field
        .iter()
        .filter(|body| body.is_creature() && !seen.same_team(body.controller, seen.seat()))
        .filter(|body| !body.cant_attack && body.strength() > 0)
        .collect();
    foes.sort_by_key(|body| (std::cmp::Reverse(strikes(body)), body.id));
    // The strongest of the foes still free that `guard` holds back.
    let held = |foes: &[&Body], guard: &Body| {
        foes.iter().position(|foe| {
            !guard.cant_block
                && foe.blockable_by(guard)
                && !foe.keys.menace
                && (kills(guard, foe) || !kills(foe, guard))
        })
    };
    let sent = |id: ObjectId| attack.iter().any(|(sent, _)| *sent == id);
    let own = |body: &&Body| body.controller == seen.seat() && body.is_creature();
    for guard in field.iter().filter(own) {
        if !sent(guard.id)
            && !guard.tapped
            && let Some(at) = held(&foes, guard)
        {
            foes.remove(at);
        }
    }
    let mut going: Vec<&Body> = field
        .iter()
        .filter(own)
        .filter(|b| sent(b.id) && !b.keys.vigilance)
        .collect();
    going.sort_by_key(|body| (strikes(body), body.id));
    let mut safe = attack.clone();
    for body in going {
        if let Some(at) = held(&foes, body)
            && strikes(foes[at]) >= strikes(body)
            && !options.required.contains(&body.id)
        {
            foes.remove(at);
            safe.retain(|(id, _)| *id != body.id);
        }
    }
    if options.accepts(&safe) { safe } else { attack }
}

/// The opponents among `offered` other than the aim `at` that a simulation also tries the attack at. One simulation sees
/// who is finished off by the next turn, not who wins: whom to attack is the aim's to say, unless another is worth
/// nearly as much ([`NEAR`]) or none of `candidates` gets at the first.
fn others_worth_trying(
    seen: &Seen<'_>,
    bodies: &BTreeMap<ObjectId, Body>,
    offered: &[PlayerId],
    at: Option<PlayerId>,
    candidates: &[Attack],
) -> Vec<PlayerId> {
    let reached = (candidates.iter().flatten())
        .any(|(_, target)| at.map(AttackTarget::Player) == Some(*target));
    let steady = reached && follows(Rule::Steady) && threat::many_opponents(seen);
    let scores = aims(seen, bodies, offered);
    let score = |player: Option<PlayerId>| {
        (scores.iter().find(|aim| Some(aim.player) == player)).map_or(0.0, |aim| aim.score)
    };
    (offered.iter().copied())
        .filter(|p| Some(*p) != at && !seen.is_teammate(*p))
        .filter(|p| !steady || score(Some(*p)) >= NEAR * score(at))
        .collect()
}

/// The share of the first opponent's worth as a target from which a simulation also tries the attack at another.
const NEAR: f64 = 0.75;

/// The seat's attack: candidates (no attack, every creature, the quick attack, and one creature more or less than the
/// best so far) simulated through the defenders' likely blocks to the end of combat, or through the next turn's combat
/// when the search looks ahead, the best kept. When it looks ahead at a table of several opponents it also tries
/// attacking each of them.
fn best_attack(search: &mut Search, engine: &Engine, options: &AttackOptions) -> Attack {
    let seat = search.seat();
    let seen = Seen::new(engine.state(), seat);
    if let Some(kill) = payable_kill(engine, &seen, options) {
        return kill;
    }
    if let Some(kill) = super::charge::kills_at_once(search, engine, &seen, options) {
        return kill;
    }
    if !search.compares_fights() {
        let attack = if search.settings().careful {
            let onsets = super::charge::onsets(search, engine, &seen, options);
            super::clash::better_attack(&seen, options, safe_attack(&seen, options), &onsets)
        } else {
            quick_attack(&seen, options)
        };
        return affordable_attack(options, &attack);
    }
    let bodies = bodies_by_id(&seen);
    let offered = offered_players(options);
    let at = aim_of(&seen, &bodies, options);
    let all = aimed(&seen, options, at);
    let horizon = if search.settings().lookahead {
        Horizon::NextTurn
    } else {
        Horizon::EndOfCombat
    };
    let mut candidates: Vec<Attack> = vec![
        options.legal_attack(),
        all.clone(),
        quick_attack(&seen, options),
    ];
    if search.settings().careful {
        let safe = safe_attack(&seen, options);
        candidates.insert(0, safe.clone());
        let onsets = super::charge::onsets(search, engine, &seen, options);
        candidates.insert(
            0,
            super::clash::better_attack(&seen, options, safe, &onsets),
        );
    }
    if search.settings().lookahead {
        let others = others_worth_trying(&seen, &bodies, &offered, at, &candidates);
        candidates.extend((others.into_iter()).map(|other| aimed(&seen, options, Some(other))));
    }
    candidates.extend(prize_candidates(&seen, options, &all));
    keep_fair(&seen, &mut candidates);
    keep_bound(&seen, options, &mut candidates);
    let dead = match candidates.first() {
        Some(chosen) if !super::eval::looks_ahead() && follows(Rule::Finish) => {
            super::clash::killed(&seen, chosen)
        }
        _ => Vec::new(),
    };
    let finishes = |attack: &Attack| {
        dead.is_empty() || {
            let killed = super::clash::killed(&seen, attack);
            dead.iter().all(|player| killed.contains(player))
        }
    };
    let mut compared = Compared::new(&seen, engine, options, horizon);
    for attack in candidates {
        if finishes(&attack) {
            compared.consider(search, attack);
        }
    }
    // One creature more or less than the best so far, the least valuable first.
    let mut order: Vec<(f64, (ObjectId, AttackTarget))> = all
        .iter()
        .map(|pick| (bodies.get(&pick.0).map_or(0.0, creature_value), *pick))
        .collect();
    order.sort_by(|a, b| a.0.total_cmp(&b.0));
    for (_, pick) in order {
        if !search.can_simulate() {
            break;
        }
        let Some(current) = compared.best().cloned() else {
            break;
        };
        let toggled: Attack = if current.iter().any(|(id, _)| *id == pick.0) {
            current
                .iter()
                .copied()
                .filter(|(id, _)| *id != pick.0)
                .collect()
        } else {
            current
                .iter()
                .copied()
                .chain(std::iter::once(pick))
                .collect()
        };
        if finishes(&toggled) {
            compared.consider(search, toggled);
        }
    }
    (compared.best().cloned())
        .unwrap_or_else(|| affordable_attack(options, &safe_attack(&seen, options)))
}

/// How many creatures of each kind go at whom: attacks of one shape come to the same.
type AttackShape = Vec<(usize, AttackTarget)>;

/// The attacks a seat has played on so far and the best of them. The first waits until there is a second to compare it
/// with, and of attacks that send alike creatures at the same players one is played on.
struct Compared<'a> {
    engine: &'a Engine,
    options: &'a AttackOptions,
    horizon: Horizon,
    kinds: BTreeMap<ObjectId, usize>,
    tried: Vec<Attack>,
    /// What each shape played on took of the budget.
    shapes: BTreeMap<AttackShape, u32>,
    waiting: Option<Attack>,
    best: Option<(f64, Attack)>,
}

impl<'a> Compared<'a> {
    fn new(
        seen: &Seen<'_>,
        engine: &'a Engine,
        options: &'a AttackOptions,
        horizon: Horizon,
    ) -> Self {
        Compared {
            engine,
            options,
            horizon,
            kinds: super::fights::attacker_kinds(seen, options),
            tried: Vec::new(),
            shapes: BTreeMap::new(),
            waiting: None,
            best: None,
        }
    }

    /// The best attack so far, the first one while nothing was compared with it.
    fn best(&self) -> Option<&Attack> {
        let best = self.best.as_ref().map(|(_, attack)| attack);
        self.waiting.as_ref().or(best)
    }

    /// Plays `attack` on, as far as the seat can pay for it and the rules accept it, unless one like it was.
    fn consider(&mut self, search: &mut Search, attack: Attack) {
        let attack = affordable_attack(self.options, &attack);
        let mut key = attack.clone();
        key.sort_unstable_by_key(|(id, _)| *id);
        if self.tried.contains(&key) || !self.options.accepts(&attack) {
            return;
        }
        self.tried.push(key);
        if self.tried.len() == 1 {
            self.waiting = Some(attack);
            return;
        }
        if let Some(first) = self.waiting.take() {
            self.play(search, first);
        }
        self.play(search, attack);
    }

    fn play(&mut self, search: &mut Search, attack: Attack) {
        let kind = |id: &ObjectId| self.kinds.get(id).copied().unwrap_or(usize::MAX);
        let mut shape: AttackShape = attack.iter().map(|(id, at)| (kind(id), *at)).collect();
        shape.sort_unstable();
        // The budget is charged as if it were played on, so that no other attack is tried for it.
        if let Some(took) = self.shapes.get(&shape) {
            search.charge(*took);
            return;
        }
        let left = search.left();
        let answer = Answer::DeclareAttackers(attack.clone());
        if let Some(outcome) = search.outcome(self.engine, answer, self.horizon) {
            self.shapes.insert(shape, left - search.left());
            if (self.best.as_ref()).is_none_or(|(held, _)| outcome.score > *held) {
                self.best = Some((outcome.score, attack));
            }
        }
    }
}

#[cfg(test)]
mod tests {
    //! Goal: combat damage is assigned lethal first, trample past the blockers and the rest to the first blocker, and
    //! damage too small for every blocker kills the ones worth most.
    use rstest::rstest;

    use super::*;

    #[rstest]
    #[case::exact(4, vec![2, 2], false, vec![2, 2])]
    #[case::short(3, vec![2, 2], false, vec![2, 1])]
    #[case::spare_without_trample(6, vec![2, 2], false, vec![4, 2])]
    #[case::spare_with_trample(6, vec![2, 2], true, vec![2, 2])]
    fn damage_goes_lethal_first(
        #[case] power: u32,
        #[case] lethal: Vec<u32>,
        #[case] trample: bool,
        #[case] expected: Vec<u32>,
    ) {
        let blockers: Vec<ObjectId> = (0..lethal.len() as u64).map(|i| ObjectId(10 + i)).collect();
        let options = DamageOptions {
            attacker: ObjectId(1),
            power,
            blockers: blockers.clone(),
            excess: trample.then_some(mtg_engine::combat::DamageTarget::Player(PlayerId(1))),
            lethal,
            unblocked: false,
            whole: Vec::new(),
        };
        let shares: Vec<u32> = assign_lethal(&options)
            .into_iter()
            .map(|(_, s)| s)
            .collect();
        assert_eq!(shares, expected);
    }

    #[rstest]
    #[case::the_one_that_lives(3, &[(5, 4), (1, 1)], &[3, 0])]
    #[case::the_least_of_those_that_die(5, &[(5, 4), (1, 1), (3, 3)], &[0, 5, 0])]
    #[case::one_alone(5, &[(1, 1)], &[5])]
    fn a_banding_side_gives_one_creature_the_damage(
        #[case] power: u32,
        #[case] mine: &[(i32, i32)],
        #[case] expected: &[u32],
    ) {
        use crate::scenario::{Scenario, ready};
        let creature = |name: &str, power, toughness| {
            let green = mtg_core::color::Color::Green;
            ready(crate::cards::keyworded_creature(
                name,
                2,
                &[green],
                power,
                toughness,
                &[],
            ))
        };
        let board = (mine.iter().enumerate())
            .map(|(at, (power, toughness))| creature(&format!("Blocker {at}"), *power, *toughness));
        let scenario = Scenario::new(2)
            .battlefield(1, board.collect::<Vec<_>>())
            .battlefield(0, [creature("Attacker", 5, 5)]);
        let driver = crate::driver::Driver::from_scenario(scenario).unwrap();
        let id = |name: &str| super::super::suite::named(driver.engine(), name).unwrap();
        let options = DamageOptions {
            attacker: id("Attacker"),
            power,
            blockers: (0..mine.len())
                .map(|at| id(&format!("Blocker {at}")))
                .collect(),
            excess: None,
            lethal: mine
                .iter()
                .map(|(_, t)| u32::try_from(*t).unwrap())
                .collect(),
            unblocked: true,
            whole: Vec::new(),
        };
        let seen = Seen::new(driver.engine().state(), PlayerId(1));
        let shares: Vec<u32> = (assign_damage(&seen, &options).into_iter())
            .map(|(_, share)| share)
            .collect();
        assert_eq!(shares, expected);
    }

    #[rstest]
    #[case::the_one_it_can_kill(4, &[(1, 5), (4, 4)], false, &[0, 4])]
    #[case::the_better_of_two(3, &[(1, 1), (5, 3)], false, &[0, 3])]
    #[case::two_for_one(4, &[(2, 4), (4, 2), (4, 2)], false, &[0, 2, 2])]
    #[case::none_to_kill(2, &[(1, 5), (1, 4)], false, &[2, 0])]
    #[case::what_is_left_goes_on_one_that_lives(5, &[(1, 4), (6, 4)], false, &[1, 4])]
    #[case::all_of_them(6, &[(2, 2), (3, 3)], false, &[3, 3])]
    #[case::past_them_for_the_win(20, &[(5, 5)], true, &[0])]
    #[case::the_bomb_before_a_little_life(5, &[(7, 5)], true, &[5])]
    #[case::giants_in_order(2_000_000_000, &[(1, 2_100_000_000), (1, 2_100_000_000)], false, &[2_000_000_000, 0])]
    fn damage_kills_what_is_worth_most(
        #[case] power: u32,
        #[case] theirs: &[(i32, i32)],
        #[case] unblocked: bool,
        #[case] expected: &[u32],
    ) {
        use crate::scenario::{Scenario, ready};
        let blockers = theirs.iter().enumerate().map(|(at, (power, toughness))| {
            let name = format!("Blocker {at}");
            let green = mtg_core::color::Color::Green;
            ready(crate::cards::keyworded_creature(
                &name,
                2,
                &[green],
                *power,
                *toughness,
                &[],
            ))
        });
        let scenario = Scenario::new(2).battlefield(1, blockers.collect::<Vec<_>>());
        let driver = crate::driver::Driver::from_scenario(scenario).unwrap();
        let state = driver.engine().state();
        let blockers: Vec<ObjectId> = (0..theirs.len())
            .map(|at| {
                super::super::suite::named(driver.engine(), &format!("Blocker {at}")).unwrap()
            })
            .collect();
        let options = DamageOptions {
            attacker: ObjectId(1),
            power,
            blockers: blockers.clone(),
            excess: None,
            lethal: theirs
                .iter()
                .map(|(_, t)| u32::try_from(*t).unwrap())
                .collect(),
            unblocked,
            whole: Vec::new(),
        };
        let shares = assign_damage(&Seen::new(state, PlayerId::from_index(0)), &options);
        assert_eq!(
            shares.iter().map(|(id, _)| *id).collect::<Vec<_>>(),
            blockers
        );
        assert_eq!(shares.iter().map(|(_, s)| *s).collect::<Vec<_>>(), expected);
    }

    /// An engine sent at a planeswalker behind a small creature that trades with it.
    #[rstest]
    fn an_engine_stays_home_from_a_guarded_planeswalker_too(
        #[values(true, false)] guarded: bool,
        #[values(true, false)] rule: bool,
    ) {
        use crate::cards::creature;
        use crate::corpus::card;
        let ready = crate::ready;
        let mut theirs = vec![ready(card("Jace Beleren").unwrap())];
        if guarded {
            theirs.push(ready(creature("Bear", 2, &[], 2, 2)));
        }
        let engine = crate::Scenario::new(2)
            .at(7, 0, mtg_engine::turn::Step::DeclareAttackers)
            .battlefield(0, [ready(card("Archmage Emeritus").unwrap())])
            .battlefield(1, theirs)
            .build()
            .unwrap();
        let decision = engine.decision().unwrap();
        let mtg_engine::decision::DecisionKind::DeclareAttackers(options) = &decision.kind else {
            panic!("no attack");
        };
        let sent = &options.attackers[0];
        let at = |target: &&AttackTarget| matches!(target, AttackTarget::Planeswalker(_));
        let walker = *sent.defenders.iter().find(at).unwrap();
        let mut knobs = super::super::knobs::Knobs::TUNED;
        if !rule {
            knobs.without = 70.0;
        }
        let seen = Seen::new(engine.state(), decision.player);
        let kept = super::super::knobs::with_knobs(knobs, || {
            engines_home(&seen, options, vec![(sent.object, walker)])
        });
        assert_eq!(kept.is_empty(), guarded && rule);
    }
}
