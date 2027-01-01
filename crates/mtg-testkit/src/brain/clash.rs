//! The attack as a whole: which creatures go at which opponent, weighed together and without a simulation. Every pair of
//! an attacker and a blocker is read by the engine's own rules (evasion, protection, menace), the defenders block for
//! the most they can get, two or three on one attacker where that kills, and an attack is worth what dies, what gets
//! through, whom it kills (by life, the damage of one commander or poison) and what the seat then faces at home.

use mtg_cards::ability::Ability;
use mtg_cards::effect::Effect;
use mtg_cards::keyword::Keyword;
use mtg_cards::modify::Modification;
use mtg_cards::refs::Ref;
use mtg_cards::trigger::TriggerPattern;
use mtg_cards::value::Amount;
use mtg_core::ids::{ObjectId, PlayerId};
use mtg_engine::combat::{AttackTarget, blockers_needed, pair_may_block};
use mtg_engine::decision::{AttackOptions, BlockOptions};
use mtg_engine::keywords::keywords_of;

use super::combat::{Attack, Blocks, focus, sure_damage};
use super::eval::{creature_value, flat_life_value, life_loss, pressure};
use super::knobs::{Rule, follows};
use super::rules;
use super::seen::{Body, Seen};
use super::threat;

/// Attackers and blockers of one player the model reads: past them the least powerful are left out.
const READ: usize = 14;
/// Attacks weighed for one declaration at most.
const WEIGHED: usize = 600;
/// What killing one opponent of several is worth.
const KILL: f64 = 60.0;
/// What winning the game is worth.
const WIN: f64 = 100_000.0;
/// What dying to the next attack costs in a duel, and among several opponents, who do not all come at once.
const DEATH: [f64; 2] = [400.0, 60.0];
/// The share of what a trigger of attacking is worth beside a card.
const TRIGGER: f64 = 1.5;
/// How much more damage to the opponent the seat's attacks go at counts.
const FOCUS: f64 = 1.5;
/// What an attack must be worth more than another to replace it.
const BETTER: f64 = 0.5;
/// The most blockers put on one attacker together.
const GANG: usize = 3;
/// Power and toughness past which more changes nothing, small enough to add up.
pub(super) const HUGE: i32 = 1_000_000;
/// What each poison counter is worth, as the evaluation counts it.
const POISON: f64 = 4.0;

/// What the card and the mana of a trick are worth kept for another fight.
const TRICK_CARD: f64 = 4.0;
/// The tricks one attack is weighed with.
const TRICKS: usize = 2;

/// The pump spells for one creature in the seat's hand that it can cast in combat with its open mana, the biggest first.
fn tricks(seen: &Seen<'_>) -> Vec<Trick> {
    if !follows(Rule::Tricks) {
        return Vec::new();
    }
    let open = threat::open_mana(seen, &seen.bodies());
    let mut found: Vec<Trick> = seen
        .own_hand()
        .iter()
        .filter(|id| seen.mana_value(**id) <= open)
        .filter_map(|id| {
            let card = seen.card(*id)?;
            if !threat::traits(card).fast {
                return None;
            }
            card.rules.iter().find_map(|rule| pump(rule))
        })
        .collect();
    found.sort_by_key(|trick| std::cmp::Reverse(trick.power + trick.toughness));
    found.truncate(TRICKS);
    found
}

/// What the spell `rule` adds to the one creature it targets.
fn pump(rule: &Ability) -> Option<Trick> {
    let Ability::Spell {
        targets, effects, ..
    } = rule
    else {
        return None;
    };
    if targets.len() != 1 {
        return None;
    }
    effects.iter().find_map(|effect| {
        let Effect::Continuous {
            affected: Ref::Target(0),
            mods,
            ..
        } = effect
        else {
            return None;
        };
        mods.iter().find_map(|change| match change {
            Modification::ModifyPT {
                power: Amount::Fixed(power),
                toughness: Amount::Fixed(toughness),
            } if *power >= 0 && *toughness >= 0 => Some(Trick {
                power: *power,
                toughness: *toughness,
            }),
            _ => None,
        })
    })
}

/// A creature in a fight.
// Independent facts about one creature.
#[allow(clippy::struct_excessive_bools)]
#[derive(Debug, Clone)]
pub(super) struct Fighter {
    pub(super) id: ObjectId,
    power: i32,
    toughness: i32,
    pub(super) worth: f64,
    first: bool,
    double: bool,
    deathtouch: bool,
    trample: bool,
    pub(super) lifelink: bool,
    lasting: bool,
    /// Whether damage does not reach it.
    pub(super) safe: bool,
    pub(super) infect: bool,
    pub(super) toxic: i32,
    /// How many must block it together.
    pub(super) needs: usize,
    /// What it brings by attacking, whatever becomes of it.
    trigger: f64,
}

impl Fighter {
    /// `body`, worth `worth`, as it fights.
    pub(super) fn of(seen: &Seen<'_>, body: &Body, worth: f64) -> Fighter {
        let (mut infect, mut toxic) = (false, 0);
        for keyword in keywords_of(seen.state(), body.id) {
            match keyword {
                Keyword::Infect => infect = true,
                Keyword::Toxic(n) => toxic += i32::try_from(*n).unwrap_or(0),
                _ => {}
            }
        }
        let trigger = seen.card(body.id).map_or(0.0, |card| {
            let rules = card.rules.iter();
            let attacking = rules.filter(|rule| of_attacking(rule)).count();
            TRIGGER * f64::from(u32::try_from(attacking).unwrap_or(0))
        });
        let marked = seen
            .state()
            .object(body.id)
            .and_then(|object| object.permanent());
        let marked = marked.filter(|_| follows(Rule::Reckoned));
        let damage = marked.map_or(0, |marked| i32::try_from(marked.damage()).unwrap_or(HUGE));
        Fighter {
            id: body.id,
            power: body.strength().min(HUGE),
            toughness: (body.toughness() - damage).min(HUGE),
            worth,
            first: body.keys.first_strike || body.keys.double_strike,
            double: body.keys.double_strike,
            deathtouch: body.keys.deathtouch,
            trample: body.keys.trample,
            lifelink: body.keys.lifelink,
            lasting: body.keys.indestructible,
            safe: false,
            infect,
            toxic,
            needs: blockers_needed(seen.state(), body.id),
            trigger,
        }
    }

    /// The damage it deals a player who does not block it.
    pub(super) fn hits(&self) -> i32 {
        self.power * if self.double { 2 } else { 1 }
    }

    /// The damage that kills `other`.
    fn needed(&self, other: &Fighter) -> i32 {
        if self.deathtouch {
            1
        } else {
            other.toughness.max(1)
        }
    }
}

/// What `body` is worth beside the others of `field`: its size, its keywords and what it does turn after turn.
fn fighting_worth(seen: &Seen<'_>, body: &Body, field: &[Body]) -> f64 {
    let worth = creature_value(body) + threat::engine_value(seen, body, field);
    super::combat::fought(seen, body, worth)
}

/// Whether `rule` triggers as its creature attacks.
pub(super) fn of_attacking(rule: &Ability) -> bool {
    matches!(rule, Ability::Triggered { when, .. } if matches!(when,
        TriggerPattern::Attacks { .. }
            | TriggerPattern::AttacksAlone { .. }
            | TriggerPattern::AttacksPlayer { .. }
            | TriggerPattern::AttacksPlayerOrPlaneswalker { .. }
            | TriggerPattern::GroupAttacks { .. }
            | TriggerPattern::GroupAttacksAt { .. }))
}

/// What becomes of one attacker and those that block it.
#[derive(Debug, Clone, Default)]
pub(super) struct Fight {
    /// Whether the attacker dies.
    pub(super) lost: bool,
    /// The worth of the blockers that die.
    pub(super) killed: f64,
    /// The damage that tramples past the blockers.
    pub(super) past: i32,
    /// The damage the attacker deals, past its blockers or not.
    pub(super) power: i32,
    /// Life the attacker's player gains by it, and the blockers' player.
    pub(super) drained: i32,
    pub(super) healed: i32,
    /// The blockers, by place, in the order in which the attacker's player deals the damage.
    pub(super) order: Vec<usize>,
}

/// The order in which the player of `sent` deals `power` damage to `walls`, by place, and who falls to it: what is worth
/// most for the damage it takes, as long as that kills, then the others, last those it does not reach.
fn divided(sent: &Fighter, walls: &[&Fighter], mut power: i32) -> Vec<(usize, bool)> {
    let price = |at: usize| walls[at].worth / f64::from(sent.needed(walls[at]));
    let mut order: Vec<usize> = (0..walls.len()).collect();
    order.sort_by(|a, b| price(*b).total_cmp(&price(*a)));
    let mut order: Vec<(usize, bool)> = order
        .into_iter()
        .map(|at| {
            let needed = sent.needed(walls[at]);
            let falls = needed <= power && !walls[at].lasting && !walls[at].safe;
            power -= if falls { needed } else { 0 };
            (at, falls)
        })
        .collect();
    order.sort_by_key(|(at, falls)| (!falls, walls[*at].safe));
    order
}

/// What of `power` damage `sent` tramples past `walls`. Lethal damage has to be dealt to all of them; to one it does not
/// reach with each of two strikes.
fn past(sent: &Fighter, walls: &[&Fighter], power: i32) -> i32 {
    let needed = |safe: bool| -> i32 {
        let these = walls.iter().filter(|wall| wall.safe == safe);
        these.map(|wall| sent.needed(wall)).sum()
    };
    let (hurt, safe) = (needed(false), needed(true));
    if safe == 0 || power <= sent.power {
        return (power - hurt - safe).max(0);
    }
    let first = (sent.power - hurt - safe).max(0);
    let second = power - sent.power - (hurt - sent.power).max(0) - safe;
    first + second.max(0)
}

/// The fight of `sent` with the blockers `walls`: who strikes first strikes, and the attacker kills what is worth most
/// for its damage.
pub(super) fn fight(sent: &Fighter, walls: &[&Fighter]) -> Fight {
    if !follows(Rule::Reckoned) {
        return fight_before(sent, walls);
    }
    let deadly = |dealt: &[i32]| {
        let touched = walls
            .iter()
            .zip(dealt)
            .any(|(wall, dealt)| wall.deathtouch && *dealt > 0);
        !sent.lasting && (dealt.iter().sum::<i32>() >= sent.toughness || touched)
    };
    // What each wall deals: with the first strikes at first, and in all once it is known who falls to those.
    let strikes = |wall: &&Fighter| if wall.first { wall.power.max(0) } else { 0 };
    let mut dealt: Vec<i32> = walls.iter().map(strikes).collect();
    let early = deadly(&dealt);
    let mut first = if sent.first { sent.power } else { 0 };
    let power = if early { first } else { sent.hits() }.max(0);
    let mut after = Vec::new();
    let mut fight = Fight {
        power,
        ..Fight::default()
    };
    for (at, falls) in divided(sent, walls, power) {
        let needed = sent.needed(walls[at]);
        fight.killed += if falls { walls[at].worth } else { 0.0 };
        let gone = falls && needed <= first;
        if gone {
            first -= needed;
            fight.order.push(at);
            continue;
        }
        after.push(at);
        if !early {
            dealt[at] = walls[at].hits().max(0);
        }
    }
    // Who falls to the first strikes takes them first.
    fight.order.append(&mut after);
    fight.lost = early || deadly(&dealt);
    fight.past = if sent.trample {
        past(sent, walls, power)
    } else {
        0
    };
    // What is left for a creature damage does not reach is dealt to nobody.
    let missed = if walls.iter().any(|wall| wall.safe) {
        let hurt = walls.iter().filter(|wall| !wall.safe);
        let hurt: i32 = hurt.map(|wall| sent.needed(wall)).sum();
        (power - fight.past - hurt).max(0)
    } else {
        0
    };
    fight.drained = if sent.lifelink { power - missed } else { 0 };
    let healing = walls.iter().zip(&dealt).filter(|(wall, _)| wall.lifelink);
    fight.healed = healing.map(|(_, dealt)| *dealt).sum();
    fight
}

/// [`fight`] as it was, for measuring.
fn fight_before(sent: &Fighter, walls: &[&Fighter]) -> Fight {
    let mut fight = Fight::default();
    let deadly = |walls: &mut dyn Iterator<Item = &&Fighter>| {
        let mut dealt = 0;
        let mut touched = false;
        for wall in walls {
            dealt += wall.power;
            touched |= wall.deathtouch && wall.power > 0;
        }
        !sent.lasting && (dealt >= sent.toughness || touched)
    };
    if !sent.first && deadly(&mut walls.iter().filter(|wall| wall.first)) {
        fight.lost = true;
        return fight;
    }
    let mut order: Vec<&&Fighter> = walls.iter().collect();
    order.sort_by(|a, b| {
        let price = |wall: &Fighter| wall.worth / f64::from(sent.needed(wall));
        price(b).total_cmp(&price(a))
    });
    let mut power = sent.hits();
    let mut fallen: Vec<ObjectId> = Vec::new();
    for wall in &order {
        let needed = sent.needed(wall);
        if needed <= power && !wall.lasting {
            power -= needed;
            fight.killed += wall.worth;
            fallen.push(wall.id);
        }
    }
    if sent.trample {
        let all: i32 = walls.iter().map(|wall| sent.needed(wall)).sum();
        fight.past = (sent.hits() - all).max(0);
    }
    fight.lost = deadly(
        &mut walls
            .iter()
            .filter(|wall| wall.first || !(sent.first && fallen.contains(&wall.id))),
    );
    fight
}

/// One opponent under attack.
#[derive(Debug)]
struct Front {
    player: PlayerId,
    life: i32,
    poison: i32,
    /// How much a point of damage to them counts beside another opponent's.
    weight: f64,
    /// Untapped creatures of their team that may block.
    walls: Vec<Fighter>,
    /// By attacker (as in [`Clash::sent`]) the walls able to block it.
    able: Vec<Vec<usize>>,
    /// The damage each attacker's commander has dealt them, by attacker; none for a creature that is no commander.
    general: Vec<Option<i32>>,
}

impl Front {
    /// `player` as the attackers `sent` find them, damage to them counted `weight` times.
    fn of(
        seen: &Seen<'_>,
        field: &[Body],
        sent: &[Fighter],
        player: PlayerId,
        weight: f64,
    ) -> Front {
        let mut blocking: Vec<&Body> = field
            .iter()
            .filter(|body| {
                body.is_creature()
                    && !body.tapped
                    && !body.cant_block
                    && seen.same_team(body.controller, player)
            })
            .collect();
        blocking.sort_by_key(|body| (std::cmp::Reverse(body.strength()), body.id));
        blocking.truncate(READ);
        let walls: Vec<Fighter> = blocking
            .iter()
            .map(|body| Fighter::of(seen, body, fighting_worth(seen, body, field)))
            .collect();
        let able = sent
            .iter()
            .map(|sent| {
                let may: Vec<usize> = (0..walls.len())
                    .filter(|at| pair_may_block(seen.state(), sent.id, walls[*at].id))
                    .collect();
                if may.len() < sent.needs {
                    Vec::new()
                } else {
                    may
                }
            })
            .collect();
        let general = sent
            .iter()
            .map(|sent| {
                seen.is_commander(sent.id).then(|| {
                    i32::try_from(seen.commander_damage(sent.id, player)).unwrap_or(i32::MAX / 4)
                })
            })
            .collect();
        Front {
            player,
            life: seen.life(player),
            poison: i32::try_from(seen.poison(player)).unwrap_or(0),
            weight,
            walls,
            able,
            general,
        }
    }
}

/// A creature of an opposing team that may attack the seat on its next turn.
#[derive(Debug)]
struct Foe {
    /// Its team, as in [`Clash::teams`].
    team: usize,
    hits: i32,
}

/// A creature of the seat's team that may block then.
#[derive(Debug)]
struct Guard {
    /// The attacker it is, as in [`Clash::sent`], when attacking taps it.
    sent: Option<usize>,
    /// The foes that lose by attacking into it.
    holds: Vec<usize>,
}

/// What an attack at one opponent comes to.
#[derive(Debug, Clone, Copy, Default)]
struct Toll {
    /// Its worth to the attacker.
    worth: f64,
    /// Whether it kills.
    kills: bool,
}

/// A declaration of attackers to be weighed: what each creature may attack and what waits there.
#[derive(Debug)]
struct Clash<'a> {
    seen: &'a Seen<'a>,
    options: &'a AttackOptions,
    field: Vec<Body>,
    sent: Vec<Fighter>,
    fronts: Vec<Front>,
    several: bool,
    /// The combat damage of one commander that kills, if the game has the rule.
    general: Option<i32>,
    /// The teams opposing the seat.
    teams: Vec<u32>,
    foes: Vec<Foe>,
    guards: Vec<Guard>,
    /// The pump spells in hand that the open mana pays for, the best first.
    tricks: Vec<Trick>,
}

/// A spell that makes a creature bigger for the turn.
#[derive(Debug, Clone, Copy)]
struct Trick {
    power: i32,
    toughness: i32,
}

/// Where each attacker goes: a front, or home.
type Plan = Vec<Option<usize>>;

impl<'a> Clash<'a> {
    /// The declaration `options` offers as `seen` reads it.
    fn new(seen: &'a Seen<'a>, options: &'a AttackOptions) -> Clash<'a> {
        let field = seen.bodies();
        let by_id = field.iter().map(|body| (body.id, body.clone())).collect();
        let mut players: Vec<PlayerId> = Vec::new();
        for option in &options.attackers {
            for target in &option.defenders {
                if let AttackTarget::Player(player) = target
                    && !players.contains(player)
                    && !seen.is_teammate(*player)
                {
                    players.push(*player);
                }
            }
        }
        let at = focus(seen, &by_id, &players);
        let mut offered: Vec<&Body> = field
            .iter()
            .filter(|body| options.attackers.iter().any(|o| o.object == body.id))
            .collect();
        offered.sort_by_key(|body| (std::cmp::Reverse(body.strength()), body.id));
        offered.truncate(READ);
        let sent: Vec<Fighter> = offered
            .iter()
            .map(|body| Fighter::of(seen, body, fighting_worth(seen, body, &field)))
            .collect();
        let several = threat::many_opponents(seen);
        let shares = if several && follows(Rule::Through) {
            threat::chances(&threat::aim_worths(seen, &players, &field))
        } else {
            Vec::new()
        };
        let most = shares.iter().copied().fold(0.0, f64::max);
        let fronts = players
            .into_iter()
            .enumerate()
            .map(|(nth, player)| {
                let weight = if let Some(share) = shares.get(nth) {
                    (FOCUS * share / most).max(1.0 / FOCUS)
                } else if several && at == Some(player) {
                    FOCUS
                } else {
                    1.0
                };
                Front::of(seen, &field, &sent, player, weight)
            })
            .collect();
        let mut teams: Vec<u32> = Vec::new();
        for player in seen.opponents() {
            let team = seen.team_of(player);
            if !teams.contains(&team) {
                teams.push(team);
            }
        }
        let (foes, guards) = at_home(seen, &field, &sent, &teams);
        Clash {
            seen,
            options,
            field,
            sent,
            fronts,
            several,
            general: seen
                .state()
                .ruleset()
                .commander_damage()
                .and_then(|lethal| i32::try_from(lethal).ok()),
            teams,
            foes,
            guards,
            tricks: tricks(seen),
        }
    }

    /// [`Clash::met`], with the trick in hand on the attacker it does most for, for the card it costs.
    fn toll(&self, front: &Front, who: &[usize], blocks: &[Vec<usize>]) -> Toll {
        let mut best = self.met(front, who, blocks, None);
        for trick in &self.tricks {
            for at in who {
                let mut toll = self.met(front, who, blocks, Some((*at, *trick)));
                toll.worth -= TRICK_CARD;
                if toll.worth > best.worth {
                    best = toll;
                }
            }
        }
        best
    }

    /// What `blocks` (by attacker, the walls on it) come to at `front` for the attackers in `who`, one of them under a
    /// `trick`.
    fn met(
        &self,
        front: &Front,
        who: &[usize],
        blocks: &[Vec<usize>],
        trick: Option<(usize, Trick)>,
    ) -> Toll {
        let (mut damage, mut poison, mut gained, mut worth) = (0, front.poison, 0, 0.0);
        let mut beheaded = false;
        for (at, walls) in who.iter().zip(blocks) {
            let bigger = trick.filter(|(on, _)| on == at).map(|(_, trick)| {
                let mut sent = self.sent[*at].clone();
                sent.power = (sent.power + trick.power).max(0);
                sent.toughness += trick.toughness;
                sent
            });
            let sent = bigger.as_ref().unwrap_or(&self.sent[*at]);
            let through = if walls.is_empty() {
                sent.hits()
            } else {
                let walls: Vec<&Fighter> = walls.iter().map(|wall| &front.walls[*wall]).collect();
                let end = fight(sent, &walls);
                worth += end.killed - if end.lost { sent.worth } else { 0.0 };
                end.past
            };
            if sent.lifelink {
                gained += if walls.is_empty() {
                    through
                } else {
                    sent.hits()
                };
            }
            if through <= 0 {
                continue;
            }
            if sent.infect {
                poison += through;
            } else {
                damage += through;
            }
            poison += sent.toxic;
            beheaded |= front.general[*at]
                .zip(self.general)
                .is_some_and(|(dealt, lethal)| dealt + through >= lethal);
        }
        let kills = damage >= front.life || poison >= 10 || beheaded;
        let hurt = if self.several {
            flat_life_value(front.life) - flat_life_value(front.life - damage.min(front.life - 1))
        } else {
            life_loss(front.life, damage.min(front.life - 1))
        };
        worth += front.weight * (hurt + POISON * f64::from(poison.min(9) - front.poison.min(9)));
        worth += 0.5 * f64::from(gained);
        if kills {
            worth += if self.several { KILL } else { WIN };
        }
        Toll { worth, kills }
    }

    /// What sending `who` at `front` comes to when its defenders block for the least, one on each attacker or several.
    fn defended(&self, front: &Front, who: &[usize]) -> Toll {
        let (alone, together) = (self.held_by(front, who, 1), self.held_by(front, who, GANG));
        if alone.worth <= together.worth {
            alone
        } else {
            together
        }
    }

    /// The defence built from no block: the one that costs the attacker most is added until none does, up to `gang`
    /// blockers on one attacker (as many as it takes where one alone may not block).
    fn held_by(&self, front: &Front, who: &[usize], gang: usize) -> Toll {
        let mut blocks: Vec<Vec<usize>> = vec![Vec::new(); who.len()];
        let mut free: Vec<bool> = vec![true; front.walls.len()];
        let mut held = self.toll(front, who, &blocks);
        loop {
            let mut best: Option<(f64, usize, Vec<usize>)> = None;
            for (place, at) in who.iter().enumerate() {
                let needs = self.sent[*at].needs.max(1);
                let able: Vec<usize> = front.able[*at]
                    .iter()
                    .copied()
                    .filter(|wall| free[*wall])
                    .collect();
                for group in groups(&able, &blocks[place], needs, gang) {
                    let before = std::mem::replace(&mut blocks[place], group.clone());
                    let toll = self.toll(front, who, &blocks);
                    blocks[place] = before;
                    // More on one attacker must cost it more: a wall busy here stops nobody else.
                    let extra = group.len() - blocks[place].len();
                    let price = 0.3 * f64::from(u32::try_from(extra).unwrap_or(1));
                    let gain = held.worth - toll.worth - price;
                    if gain > 0.0 && best.as_ref().is_none_or(|(most, _, _)| gain > *most) {
                        best = Some((gain, place, group));
                    }
                }
            }
            let Some((_, place, group)) = best else {
                return held;
            };
            for wall in &group {
                free[*wall] = false;
            }
            blocks[place] = group;
            held = self.toll(front, who, &blocks);
        }
    }

    /// The attackers of `plan` at front `front`.
    fn at(plan: &Plan, front: usize) -> Vec<usize> {
        (0..plan.len())
            .filter(|at| plan[*at] == Some(front))
            .collect()
    }

    /// What the seat faces at home once the attackers of `plan` lie tapped and the players in `dead` are out: the
    /// hardest of the opposing teams' next attacks and half of the others'.
    fn faced(&self, field: &mut [Body], plan: &Plan, dead: &[PlayerId]) -> f64 {
        for body in field.iter_mut() {
            if let Some(at) = self.sent.iter().position(|sent| sent.id == body.id) {
                body.tapped = plan[at].is_some() && !body.keys.vigilance;
            }
        }
        let own = self.seen.team_of(self.seen.seat());
        let out = |team: u32| dead.iter().any(|player| self.seen.team_of(*player) == team);
        let teams = || {
            self.teams
                .iter()
                .enumerate()
                .filter(|(_, team)| !out(**team))
        };
        let worst = teams().map(|(_, team)| pressure(self.seen, field, *team, own));
        let life = self.seen.life(self.seen.seat());
        if together(worst.collect()) >= life {
            return DEATH[usize::from(self.several)];
        }
        let likely = teams().map(|(at, _)| self.unheld(at, plan)).collect();
        0.5 * life_loss(life, together(likely).min(life - 1))
    }

    /// The damage of the creatures of `team` that nothing `plan` leaves at home holds back.
    fn unheld(&self, team: usize, plan: &Plan) -> i32 {
        let mut free: Vec<&Guard> = self
            .guards
            .iter()
            .filter(|guard| guard.sent.is_none_or(|at| plan[at].is_none()))
            .collect();
        let mut through = 0;
        for (at, foe) in self.foes.iter().enumerate() {
            if foe.team != team {
                continue;
            }
            let guard = (0..free.len())
                .filter(|guard| free[*guard].holds.contains(&at))
                .min_by_key(|guard| free[*guard].holds.len());
            match guard {
                Some(guard) => {
                    free.swap_remove(guard);
                }
                None => through += foe.hits,
            }
        }
        through
    }

    /// The best attack found: from nobody (but those that must) and from everybody at each opponent, the one creature
    /// sent, kept or aimed elsewhere that gains most is changed until none gains.
    fn best(&self) -> Option<(f64, Attack)> {
        let mut field = self.field.clone();
        let mut tolls: std::collections::BTreeMap<(usize, Vec<usize>), Toll> =
            std::collections::BTreeMap::new();
        let mut left = WEIGHED;
        let mut weigh = |plan: &Plan, left: &mut usize| -> Option<f64> {
            if *left == 0 || super::clock::stopped() {
                return None;
            }
            *left -= 1;
            let (mut worth, mut dead) = (0.0, Vec::new());
            for (nth, front) in self.fronts.iter().enumerate() {
                let who = Clash::at(plan, nth);
                if who.is_empty() {
                    continue;
                }
                worth += who.iter().map(|at| self.sent[*at].trigger).sum::<f64>();
                let toll = *tolls
                    .entry((nth, who.clone()))
                    .or_insert_with(|| self.defended(front, &who));
                worth += toll.worth;
                if toll.kills {
                    dead.push(front.player);
                }
            }
            Some(worth - self.faced(&mut field, plan, &dead))
        };
        let required = |at: usize| self.options.required.contains(&self.sent[at].id);
        let goes: Vec<Vec<usize>> = self.sent.iter().map(|sent| self.choices(sent.id)).collect();
        let mut starts: Vec<Plan> = Vec::new();
        for front in 0..self.fronts.len() {
            let everyone = goes.iter().map(|to| to.contains(&front).then_some(front));
            starts.push(everyone.collect());
        }
        starts.insert(
            0,
            (0..self.sent.len())
                .map(|at| required(at).then(|| goes[at].first().copied()).flatten())
                .collect(),
        );
        let mut best: Option<(f64, Plan)> = None;
        for start in starts {
            let mut plan = start;
            let Some(mut held) = weigh(&plan, &mut left) else {
                break;
            };
            loop {
                let mut better: Option<(f64, usize, Option<usize>)> = None;
                for at in 0..plan.len() {
                    let was = plan[at];
                    let home = (!required(at)).then_some(None);
                    for to in goes[at].iter().copied().map(Some).chain(home) {
                        if to == was {
                            continue;
                        }
                        plan[at] = to;
                        if let Some(worth) = weigh(&plan, &mut left)
                            && worth > held + 0.05
                            && better.is_none_or(|(most, _, _)| worth > most)
                        {
                            better = Some((worth, at, to));
                        }
                    }
                    plan[at] = was;
                }
                let Some((worth, at, to)) = better else {
                    break;
                };
                plan[at] = to;
                held = worth;
            }
            if best.as_ref().is_none_or(|(most, _)| held > *most) {
                best = Some((held, plan));
            }
        }
        best.map(|(worth, plan)| (worth, self.attack(&plan)))
    }

    /// The fronts the creature `id` may attack at no cost beyond what the seat can pay.
    fn choices(&self, id: ObjectId) -> Vec<usize> {
        let Some(option) = self.options.attackers.iter().find(|o| o.object == id) else {
            return Vec::new();
        };
        (0..self.fronts.len())
            .filter(|front| {
                option
                    .defenders
                    .contains(&AttackTarget::Player(self.fronts[*front].player))
            })
            .collect()
    }

    /// `plan` as a declaration.
    fn attack(&self, plan: &Plan) -> Attack {
        self.sent
            .iter()
            .zip(plan)
            .filter_map(|(sent, to)| {
                to.map(|front| (sent.id, AttackTarget::Player(self.fronts[front].player)))
            })
            .collect()
    }

    /// The plan `attack` is, when it goes at players alone.
    fn plan(&self, attack: &Attack) -> Option<Plan> {
        let mut plan: Plan = vec![None; self.sent.len()];
        for (id, target) in attack {
            let at = self.sent.iter().position(|sent| sent.id == *id)?;
            let front = self
                .fronts
                .iter()
                .position(|front| *target == AttackTarget::Player(front.player))?;
            plan[at] = Some(front);
        }
        Some(plan)
    }

    /// What `plan` is worth.
    fn worth(&self, plan: &Plan) -> f64 {
        let (mut worth, mut dead) = (0.0, Vec::new());
        for (nth, front) in self.fronts.iter().enumerate() {
            let who = Clash::at(plan, nth);
            if who.is_empty() {
                continue;
            }
            let toll = self.defended(front, &who);
            worth += toll.worth + who.iter().map(|at| self.sent[*at].trigger).sum::<f64>();
            if toll.kills {
                dead.push(front.player);
            }
        }
        worth - self.faced(&mut self.field.clone(), plan, &dead)
    }
}

/// The hardest of several teams' attacks and half of the others': they rarely all come at one seat.
fn together(mut hits: Vec<i32>) -> i32 {
    hits.sort_unstable_by_key(|hit| std::cmp::Reverse(*hit));
    hits.split_first()
        .map_or(0, |(first, rest)| first + rest.iter().sum::<i32>() / 2)
}

/// The creatures of `teams` that may attack the seat next, the hardest hitting first, and those of its own team that
/// may block them: a foe is held back by one that kills it for no more than it is worth, or that it hits for nothing.
fn at_home(
    seen: &Seen<'_>,
    field: &[Body],
    sent: &[Fighter],
    teams: &[u32],
) -> (Vec<Foe>, Vec<Guard>) {
    let mut coming: Vec<(usize, Fighter)> = field
        .iter()
        .filter(|body| {
            body.is_creature() && body.strength() > 0 && !body.keys.defender && !body.cant_attack
        })
        .filter_map(|body| {
            let team = seen.team_of(body.controller);
            let at = teams.iter().position(|other| *other == team)?;
            Some((
                at,
                Fighter::of(seen, body, fighting_worth(seen, body, field)),
            ))
        })
        .collect();
    coming.sort_by_key(|(_, foe)| (std::cmp::Reverse(foe.hits()), foe.id));
    let own = seen.team_of(seen.seat());
    let guards = field
        .iter()
        .filter(|body| {
            body.is_creature()
                && !body.tapped
                && !body.cant_block
                && seen.team_of(body.controller) == own
        })
        .map(|body| {
            let guard = Fighter::of(seen, body, fighting_worth(seen, body, field));
            let holds = (0..coming.len()).filter(|at| {
                let foe = &coming[*at].1;
                let end = fight(foe, &[&guard]);
                let stops = if end.lost {
                    end.killed <= foe.worth
                } else {
                    end.killed <= 0.0 && end.past == 0
                };
                foe.needs < 2 && stops && pair_may_block(seen.state(), foe.id, guard.id)
            });
            Guard {
                sent: sent
                    .iter()
                    .position(|sent| sent.id == body.id && !body.keys.vigilance),
                holds: holds.collect(),
            }
        })
        .collect();
    let foes = coming
        .into_iter()
        .map(|(team, foe)| Foe {
            team,
            hits: foe.hits(),
        })
        .collect();
    (foes, guards)
}

/// The blocks to try on an attacker that `held` block already: one more wall of `able` where enough are there, else as
/// many as it `needs`, and up to `gang` at once.
fn groups(able: &[usize], held: &[usize], needs: usize, gang: usize) -> Vec<Vec<usize>> {
    let mut found: Vec<Vec<usize>> = Vec::new();
    let mut last: Vec<Vec<usize>> = vec![held.to_vec()];
    while last
        .first()
        .is_some_and(|group| group.len() < gang.max(needs))
    {
        let mut next: Vec<Vec<usize>> = Vec::new();
        for group in &last {
            let from = group.last().filter(|_| group.len() > held.len());
            for wall in able
                .iter()
                .filter(|wall| from.is_none_or(|from| *wall > from))
            {
                let mut bigger = group.clone();
                bigger.push(*wall);
                next.push(bigger);
            }
        }
        if next.is_empty() || next.len() > WEIGHED {
            break;
        }
        if next[0].len() >= needs {
            found.extend(next.iter().cloned());
        }
        last = next;
    }
    found
}

/// The attack on players worth most by the model, when it is worth clearly more than `held` (an attack another reading
/// found); `held` otherwise, and whenever the model does not read the declaration: a boss's side, attacks on
/// permanents.
/// What the triggers of attacking bring is read from `onsets`, by attacker, where it was played out.
pub fn better_attack(
    seen: &Seen<'_>,
    options: &AttackOptions,
    held: Attack,
    onsets: &[(ObjectId, f64)],
) -> Attack {
    if !follows(Rule::Clash) || super::spotlight::boss_seat(seen) {
        return held;
    }
    let mut clash = Clash::new(seen, options);
    for sent in &mut clash.sent {
        let onset = onsets.iter().find(|(id, _)| *id == sent.id);
        sent.trigger = onset.map_or(sent.trigger, |(_, brought)| *brought);
    }
    let clash = clash;
    let Some(plan) = clash.plan(&held) else {
        return held;
    };
    let Some((worth, attack)) = clash.best() else {
        return held;
    };
    let better = worth > clash.worth(&plan) + BETTER && options.accepts(&attack);
    // Dead is dead: what the model expects of the blocks gives up no kill that they cannot stop.
    let spared = || {
        let dead = killed(seen, &attack);
        killed(seen, &held)
            .iter()
            .any(|player| !dead.contains(player))
    };
    if better && !spared() { attack } else { held }
}

/// The opponents `attack` kills whatever anybody blocks.
fn killed(seen: &Seen<'_>, attack: &Attack) -> Vec<PlayerId> {
    let field = seen.bodies();
    let dies = |player: &PlayerId| {
        let sent: Vec<ObjectId> = attack
            .iter()
            .filter(|(_, target)| *target == AttackTarget::Player(*player))
            .map(|(id, _)| *id)
            .collect();
        !sent.is_empty() && sure_damage(seen, &field, &sent, *player) >= seen.life(*player)
    };
    seen.opponents().into_iter().filter(dies).collect()
}

/// The attack that kills one opponent more than `kill`, whatever anybody blocks, when the model finds one.
pub fn another_kill(seen: &Seen<'_>, options: &AttackOptions, kill: Attack) -> Attack {
    if !follows(Rule::Clash) {
        return kill;
    }
    let Some((_, attack)) = Clash::new(seen, options).best() else {
        return kill;
    };
    let (dead, before) = (killed(seen, &attack), killed(seen, &kill));
    if dead.len() > before.len()
        && before.iter().all(|player| dead.contains(player))
        && options.accepts(&attack)
    {
        attack
    } else {
        kill
    }
}

/// The poison counters that lose the game.
const LETHAL_POISON: u32 = 10;

/// Whether combat damage kills `player` by something other than life in `forecast`: the damage of one commander or
/// poison counters.
pub fn other_death(
    seen: &Seen<'_>,
    forecast: &mtg_engine::forecast::CombatForecast,
    player: PlayerId,
) -> bool {
    let lethal = seen.state().ruleset().commander_damage();
    let mut poison = seen.poison(player);
    for attacker in &forecast.attackers {
        let dealt: u32 = attacker
            .deals
            .iter()
            .filter(|hit| hit.target == mtg_engine::combat::DamageTarget::Player(player))
            .map(|hit| hit.amount)
            .sum();
        if dealt == 0 {
            continue;
        }
        if seen.is_commander(attacker.attacker)
            && lethal.is_some_and(|lethal| {
                seen.commander_damage(attacker.attacker, player) + dealt >= lethal
            })
        {
            return true;
        }
        for keyword in keywords_of(seen.state(), attacker.attacker) {
            match keyword {
                Keyword::Infect => poison += dealt,
                Keyword::Toxic(n) => poison += n,
                _ => {}
            }
        }
    }
    poison >= LETHAL_POISON && poison > seen.poison(player)
}

/// The creatures of the seat that it regenerates for the mana it has open, the best first while the mana lasts.
pub fn regrown(seen: &Seen<'_>, field: &[Body]) -> Vec<ObjectId> {
    if !follows(Rule::Regrowth) {
        return Vec::new();
    }
    let mut able: Vec<(f64, u32, ObjectId)> = field
        .iter()
        .filter(|body| body.controller == seen.seat() && body.is_creature() && !body.tapped)
        .filter_map(|body| {
            let own = seen.card(body.id)?.rules.iter().filter(|rule| {
                let this = |effect: &Effect| matches!(effect, Effect::Regenerate { what, .. } if *what == Ref::This);
                let mana_alone = rules::costs_mana(rule) && rules::costs(rule).len() == 1;
                matches!(rule.as_ref(), Ability::Activated { .. })
                    && mana_alone
                    && rules::any(rule.effects(), &this)
            });
            let price = own.map(|rule| rules::mana(rule)).min()?;
            Some((creature_value(body), price, body.id))
        })
        .collect();
    if able.is_empty() {
        return Vec::new();
    }
    able.sort_by(|a, b| b.0.total_cmp(&a.0));
    let mut open = threat::open_mana(seen, field);
    able.retain(|(_, price, _)| {
        let paid = *price <= open;
        if paid {
            open -= price;
        }
        paid
    });
    able.into_iter().map(|(_, _, id)| id).collect()
}

/// The strongest creatures looked at for blocks by three.
const STRONGEST: usize = 5;

/// `blocks` with three free creatures of the strongest on an attacker nobody blocks yet, for each attacker.
pub fn threes(seen: &Seen<'_>, options: &BlockOptions, blocks: &Blocks) -> Vec<Blocks> {
    let mut attackers: Vec<ObjectId> = Vec::new();
    for option in &options.blockers {
        for attacker in &option.can_block {
            if !attackers.contains(attacker) && !blocks.iter().any(|(_, held)| held == attacker) {
                attackers.push(*attacker);
            }
        }
    }
    let mut found = Vec::new();
    for attacker in attackers {
        let mut free: Vec<(i32, ObjectId)> = options
            .blockers
            .iter()
            .filter(|option| {
                option.can_block.contains(&attacker)
                    && !blocks.iter().any(|(held, _)| *held == option.object)
            })
            .map(|option| {
                let power = seen.body(option.object).map_or(0, |body| body.strength());
                (power, option.object)
            })
            .collect();
        free.sort_by_key(|(power, id)| (std::cmp::Reverse(*power), *id));
        free.truncate(STRONGEST);
        for a in 0..free.len() {
            for b in a + 1..free.len() {
                for c in b + 1..free.len() {
                    let mut more = blocks.clone();
                    more.extend([a, b, c].map(|at| (free[at].1, attacker)));
                    found.push(more);
                }
            }
        }
    }
    found
}
