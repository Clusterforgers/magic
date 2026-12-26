//! Attacks at permanents: which opposing planeswalkers, and which battles of the seat's own side, are worth creatures
//! that would else hit a player, and the fewest creatures that take one out.

use std::sync::Arc;

use mtg_cards::CardDefinition;
use mtg_cards::ability::Ability;
use mtg_cards::value::CounterKind;
use mtg_core::card::CardType;
use mtg_core::ids::{ObjectId, PlayerId};
use mtg_engine::combat::{AttackTarget, defending_player};
use mtg_engine::decision::AttackOptions;

use super::combat::{Attack, sure_damage};
use super::eval::{flat_life_value, life_loss};
use super::knobs::{Rule, aims_at_walkers, follows};
use super::seen::{Body, Seen};
use super::threat;

/// What a point of life an opponent keeps counts against taking out a permanent, as in a combat forecast.
const LIFE_SHARE: f64 = 0.5;
/// What defeating a battle is worth beside its mana value: its other face is cast for nothing.
const DEFEATED: f64 = 3.0;
/// The uses of a planeswalker's ability that count, a turn each.
const USES: f64 = 3.0;
/// The least a use of an ability counts for: one that reads as nothing still does something.
const LEAST_USE: f64 = 1.0;
/// The most a planeswalker counts for: no reading of a card is sure enough for more.
const MOST: f64 = 20.0;
/// The permanents an attack is planned at, the most valuable first.
const PRIZES: usize = 2;

/// A permanent worth attacking.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Prize {
    /// The planeswalker or battle.
    pub id: ObjectId,
    /// Whose creatures block for it: a planeswalker's controller, a battle's protector.
    pub holder: PlayerId,
    /// The damage that takes it out.
    pub left: i32,
    /// What taking it out is worth to the seat.
    pub worth: f64,
}

impl Prize {
    /// It as the target of an attack.
    pub fn target(&self) -> AttackTarget {
        AttackTarget::Planeswalker(self.id)
    }
}

/// The damage a creature deals when nothing blocks it.
fn hits(body: &Body) -> i32 {
    body.power().max(0) * if body.keys.double_strike { 2 } else { 1 }
}

/// What the planeswalker `card` with `left` loyalty still does for its controller: the best of its abilities over the
/// next [`USES`] turns, one that takes loyalty as often as that lasts.
pub fn uses_worth(card: &CardDefinition, left: i32) -> f64 {
    let worth = |rule: &Arc<Ability>| {
        let Ability::Loyalty { cost, .. } = rule.as_ref() else {
            return 0.0;
        };
        let change = cost.change().unwrap_or(-1);
        let times = if change < 0 {
            f64::from(left / -change).min(USES)
        } else {
            USES
        };
        times * super::aim::use_worth(rule).max(LEAST_USE)
    };
    let best = card.rules.iter().map(worth).fold(0.0, f64::max);
    best.min(MOST)
}

/// How many sides oppose the seat. With several, each of them gains as much as the seat when one loses a planeswalker,
/// and the seat's creatures alone pay for it.
fn opposing_sides(seen: &Seen<'_>) -> f64 {
    let opponents = seen.opponents().into_iter();
    let mut teams: Vec<u32> = opponents.map(|player| seen.team_of(player)).collect();
    teams.sort_unstable();
    teams.dedup();
    f64::from(u32::try_from(teams.len()).unwrap_or(u32::MAX)).max(1.0)
}

/// What the attacked permanent `body` is worth to the side that wants it gone, with the damage that takes it out.
fn stake(seen: &Seen<'_>, body: &Body) -> (f64, i32) {
    let counters = |kind: &CounterKind| {
        seen.state()
            .object(body.id)
            .and_then(|object| object.permanent())
            .map_or(0, |permanent| permanent.counters_of(kind))
    };
    if body.chars.types.contains(CardType::Battle) {
        let left = i32::try_from(counters(&CounterKind::defense())).unwrap_or(i32::MAX);
        return (DEFEATED + 0.6 * f64::from(body.mana_value), left);
    }
    let left = i32::try_from(body.loyalty).unwrap_or(i32::MAX);
    let worth = seen
        .card(body.id)
        .map_or(0.0, |card| uses_worth(card, left));
    (worth, left)
}

/// What it brings the seat that an attacked permanent takes `damage`, below 0 when its own side holds it: all it is
/// worth once it is gone, else a part for each point.
pub fn damage_gain(seen: &Seen<'_>, field: &[Body], id: ObjectId, damage: u32, gone: bool) -> f64 {
    let Some(body) = field.iter().find(|body| body.id == id) else {
        return 0.0;
    };
    let (worth, left) = stake(seen, body);
    let holder = defending_player(seen.state(), AttackTarget::Planeswalker(id));
    let worth = if holder.is_some_and(|holder| seen.is_teammate(holder)) {
        -worth
    } else {
        worth
    };
    if gone {
        worth
    } else {
        // Each point is a part of what it does, never as much as losing it.
        0.5 * worth * f64::from(damage) / f64::from(left.max(1))
    }
}

/// `id` as something worth attacking: a planeswalker of an opponent, or a battle of the seat's side an opponent
/// protects. An opponent's battle is theirs to defeat, and a teammate's planeswalker is no target.
pub fn prize(seen: &Seen<'_>, field: &[Body], id: ObjectId) -> Option<Prize> {
    let body = field.iter().find(|body| body.id == id)?;
    let holder = defending_player(seen.state(), AttackTarget::Planeswalker(id))?;
    let battle = body.chars.types.contains(CardType::Battle);
    if seen.is_teammate(holder) || (battle && !seen.is_teammate(body.controller)) {
        return None;
    }
    let (worth, left) = stake(seen, body);
    (left > 0).then_some(Prize {
        id,
        holder,
        left,
        worth,
    })
}

/// The permanents `options` lets the seat attack that are worth it, the most valuable first: battles, and planeswalkers;
/// with several opponents, and for a boss's side, only those of `at`, the player its attacks go at, with several
/// opponents at a share of their worth ([`opposing_sides`]).
pub fn prizes(
    seen: &Seen<'_>,
    options: &AttackOptions,
    field: &[Body],
    at: Option<PlayerId>,
) -> Vec<Prize> {
    if !follows(Rule::Walkers) {
        return Vec::new();
    }
    let mut ids: Vec<ObjectId> = Vec::new();
    for target in options.attackers.iter().flat_map(|o| &o.defenders) {
        if let AttackTarget::Planeswalker(id) = target
            && !ids.contains(id)
        {
            ids.push(*id);
        }
    }
    let boss = !ids.is_empty() && super::spotlight::boss_seat(seen);
    let sides = opposing_sides(seen);
    let battle = |id: ObjectId| {
        let mut bodies = field.iter();
        bodies.any(|body| body.id == id && body.chars.types.contains(CardType::Battle))
    };
    let mut found: Vec<Prize> = ids
        .into_iter()
        .filter_map(|id| prize(seen, field, id))
        .filter(|prize| !boss || Some(prize.holder) == at)
        .filter_map(|mut prize| {
            if sides > 1.0 && !battle(prize.id) {
                if !aims_at_walkers() || Some(prize.holder) != at {
                    return None;
                }
                prize.worth /= sides;
            }
            Some(prize)
        })
        .collect();
    found.sort_by(|a, b| b.worth.total_cmp(&a.worth).then(a.id.cmp(&b.id)));
    found.truncate(PRIZES);
    found
}

/// The fewest of `pool` that are `enough`, with the least power to spare: the smallest creature that completes the
/// group, or else the biggest and on.
fn fewest(mut pool: Vec<&Body>, enough: impl Fn(&[ObjectId]) -> bool) -> Option<Vec<ObjectId>> {
    pool.sort_by_key(|body| (hits(body), body.id));
    let mut group: Vec<ObjectId> = Vec::new();
    loop {
        for body in &pool {
            group.push(body.id);
            if enough(&group) {
                return Some(group);
            }
            group.pop();
        }
        group.push(pool.pop()?.id);
    }
}

/// The fewest of the creatures `may` allows that take `prize` out: with `sure` whatever its holder blocks, else when
/// nothing is blocked.
pub fn group(
    seen: &Seen<'_>,
    options: &AttackOptions,
    field: &[Body],
    prize: &Prize,
    sure: bool,
    may: impl Fn(&Body) -> bool,
) -> Option<Vec<ObjectId>> {
    let pool: Vec<&Body> = options
        .attackers
        .iter()
        .filter(|option| option.defenders.contains(&prize.target()))
        .filter_map(|option| field.iter().find(|body| body.id == option.object))
        .filter(|body| hits(body) > 0 && may(body))
        .collect();
    fewest(pool, |sent| {
        if sure {
            sure_damage(seen, field, sent, prize.holder) >= prize.left
        } else {
            let all = field.iter().filter(|body| sent.contains(&body.id));
            all.map(hits).fold(0, i32::saturating_add) >= prize.left
        }
    })
}

/// `attack` with `group` at `prize` instead, named first so that what an attack costs is paid for it first.
pub fn sent_at(attack: &Attack, group: &[ObjectId], prize: &Prize) -> Attack {
    let rest = attack.iter().filter(|(id, _)| !group.contains(id));
    let sent = group.iter().map(|id| (*id, prize.target()));
    sent.chain(rest.copied()).collect()
}

/// What the life is worth that the players keep when `group` leaves `attack`.
fn spared(seen: &Seen<'_>, field: &[Body], attack: &Attack, group: &[ObjectId]) -> f64 {
    let mut kept: Vec<(PlayerId, i32)> = Vec::new();
    for (id, target) in attack {
        let (true, AttackTarget::Player(player)) = (group.contains(id), target) else {
            continue;
        };
        let power = field.iter().find(|body| body.id == *id).map_or(0, hits);
        match kept.iter_mut().find(|(held, _)| held == player) {
            Some((_, sum)) => *sum += power,
            None => kept.push((*player, power)),
        }
    }
    let many = threat::many_opponents(seen);
    kept.into_iter()
        .map(|(player, damage)| {
            let life = seen.life(player);
            LIFE_SHARE
                * if many {
                    flat_life_value(life) - flat_life_value(life - damage)
                } else {
                    life_loss(life, damage)
                }
        })
        .sum()
}

/// `attack` with the fewest creatures turned at each of `found` that take it out and are worth less at the players,
/// surely when they can and else unless they are blocked. `may` says which creature may attack into whose blockers;
/// those `attack` leaves at home stay there.
pub fn turned(
    seen: &Seen<'_>,
    options: &AttackOptions,
    field: &[Body],
    found: &[Prize],
    mut attack: Attack,
    may: impl Fn(&Body, PlayerId) -> bool,
) -> Attack {
    for prize in found {
        let busy = |id: ObjectId| {
            attack
                .iter()
                .any(|(sent, at)| *sent == id && matches!(at, AttackTarget::Planeswalker(_)))
        };
        let free = |body: &Body| !busy(body.id) && may(body, prize.holder);
        let better = [true, false].into_iter().find_map(|sure| {
            let group = group(seen, options, field, prize, sure, free)?;
            let next = sent_at(&attack, &group, prize);
            (prize.worth > spared(seen, field, &attack, &group)
                && next.len() == attack.len()
                && options.accepts(&next))
            .then_some(next)
        });
        if let Some(next) = better {
            attack = next;
        }
    }
    attack
}

/// Attacks worth comparing at `found`, a few: the fewest creatures `may` allows that take one out beside the `open`
/// attack, the most valuable one's surely with every other creature of `all` at the players, and with too little power to
/// take that one out every creature at it.
pub fn candidates(
    seen: &Seen<'_>,
    options: &AttackOptions,
    field: &[Body],
    found: &[Prize],
    (open, all): (&Attack, &Attack),
    may: impl Fn(&Body, PlayerId) -> bool,
) -> Vec<Attack> {
    let mut attacks = Vec::new();
    for prize in found {
        let free = |body: &Body| may(body, prize.holder);
        if let Some(group) = group(seen, options, field, prize, false, free) {
            attacks.push(sent_at(open, &group, prize));
        }
    }
    if let Some(prize) = found.first() {
        let any = |_: &Body| true;
        let split = group(seen, options, field, prize, true, any)
            .or_else(|| group(seen, options, field, prize, false, any));
        attacks.push(split.map_or_else(
            || {
                let able = |id: ObjectId| {
                    let mut options = options.attackers.iter();
                    options.any(|o| o.object == id && o.defenders.contains(&prize.target()))
                };
                let every: Vec<ObjectId> = field
                    .iter()
                    .filter(|body| hits(body) > 0 && able(body.id))
                    .map(|body| body.id)
                    .collect();
                sent_at(all, &every, prize)
            },
            |group| sent_at(all, &group, prize),
        ));
    }
    attacks
}
