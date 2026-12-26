//! The combat forecast: what combat damage would do if it were dealt right now.
//!
//! The forecast is derived data, recomputed from the state whenever it is asked for and never stored. It
//! plays the damage steps still ahead on a copy of the state with the engine's own code: `damage_events`
//! deals a step, the replacement step (`replace_dry`) changes what would happen, the events fold, and
//! state-based actions settle before the next step, so keywords (first strike, deathtouch, trample, lifelink,
//! indestructible) and the effects that double, prevent or replace are in the forecast because they are in
//! the real step. An attacker whose controller has not divided its damage yet deals the default division, and
//! a question the replacement step would ask a player is answered with its first option.

use std::collections::{BTreeMap, BTreeSet};

use mtg_core::ids::{ObjectId, PlayerId};
use serde::{Deserialize, Serialize};

use crate::characteristics::{Characteristics, characteristics};
use crate::combat::{AttackTarget, Attacker, DamageTarget};
use crate::damage::{DamagePass, damage_events, passes_ahead};
use crate::events::Event;
use crate::fold::apply_event;
use crate::keywords;
use crate::replace_dry::{Picks, settle};
use crate::sba;
use crate::state::{GameState, Stage};
use crate::turn::Step;
use crate::zones::Zone;

/// The most other answers to the questions of the replacement step that the forecast plays to see whether they change
/// the numbers; past it the forecast says they may.
const MAX_ALTERNATIVES: usize = 12;

/// One expected packet of combat damage.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
pub struct ForecastDamage {
    /// The creature that deals it.
    pub source: ObjectId,
    /// Who or what receives it.
    pub target: DamageTarget,
    /// How much in all the damage steps ahead (may be 0 for a creature with no power or a blocker left without a share).
    pub amount: u32,
}

/// One attacking creature, its blockers and the damage it deals and takes.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
pub struct AttackerForecast {
    /// The attacking creature.
    pub attacker: ObjectId,
    /// What it attacks.
    pub target: AttackTarget,
    /// Whether it was blocked (it stays blocked even if every blocker leaves).
    pub blocked: bool,
    /// Creatures blocking it, in declared order.
    pub blockers: Vec<ObjectId>,
    /// Damage it assigns: one packet per blocker in declared order, or one to the defender when unblocked, and
    /// with trample one to the defender after the blockers. A creature that strikes twice has both in one packet.
    pub deals: Vec<ForecastDamage>,
    /// Damage its blockers deal to it, one packet per blocker.
    pub receives: Vec<ForecastDamage>,
}

/// What combat damage does to one creature.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
pub struct CreatureForecast {
    /// The creature (an attacker, a blocker or an attacked creature).
    pub object: ObjectId,
    /// Combat damage it is expected to receive, from all sources together.
    pub damage: u32,
    /// Whether state-based actions take it off the battlefield once the damage is dealt: lethal damage or deathtouch,
    /// unless it is indestructible or a shield regenerates it (an effect may send it to exile instead of the graveyard).
    pub dies: bool,
    /// Combat damage it is expected to deal, to every recipient together.
    #[serde(default, skip_serializing_if = "is_zero")]
    #[cfg_attr(feature = "ts", ts(as = "Option<u32>", optional))]
    pub dealt: u32,
}

/// True for 0, so a creature that deals nothing leaves `dealt` out.
#[allow(clippy::trivially_copy_pass_by_ref)]
fn is_zero(amount: &u32) -> bool {
    *amount == 0
}

/// What combat damage does to one player.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
pub struct PlayerForecast {
    /// The player under attack, or one who gains life from the damage (lifelink).
    pub player: PlayerId,
    /// Combat damage they are expected to take (0 when every attacker aimed at them is blocked).
    pub damage: u32,
    /// Their life total now.
    pub life: i32,
    /// Their life total after the damage and the life it gains (lifelink).
    pub life_after: i32,
    /// Whether the damage takes them to 0 life or less.
    pub lethal: bool,
}

/// The expected result of combat damage for the combat in progress.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
pub struct CombatForecast {
    /// Every attacker in declared order.
    pub attackers: Vec<AttackerForecast>,
    /// Every creature in combat, by id, with its expected damage and fate.
    pub creatures: Vec<CreatureForecast>,
    /// Every player an attacker is aimed at and every player who gains life from the damage, by seat.
    pub players: Vec<PlayerForecast>,
    /// Every planeswalker an attacker is aimed at that is no creature, with the damage it takes and whether it leaves
    /// the battlefield (`dealt` is 0).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    #[cfg_attr(feature = "ts", ts(as = "Option<Vec<CreatureForecast>>", optional))]
    pub attacked: Vec<CreatureForecast>,
    /// The numbers take the first option of each question the replacement effects would ask a player (the order they
    /// apply in, the damage a shield stops first), and another answer would change them.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    #[cfg_attr(feature = "ts", ts(as = "Option<bool>", optional))]
    pub depends_on_choice: bool,
}

impl CombatForecast {
    /// The creatures expected to die.
    pub fn dying(&self) -> impl Iterator<Item = ObjectId> + '_ {
        self.creatures.iter().filter(|c| c.dies).map(|c| c.object)
    }
}

/// The forecast while combat damage is still to come, or `None` before attackers are declared, once no
/// attacker is left and after the last damage has been dealt.
///
/// After the damage step has dealt its damage the combat state still exists until the end of combat,
/// so this is the function a view uses; [`combat_forecast`] alone would count the damage twice. While
/// the first-strike step holds priority its damage is done and the regular step is still ahead.
pub fn pending_combat_forecast(state: &GameState) -> Option<CombatForecast> {
    let combat = state.combat();
    if state.stage() != Stage::Turns
        || !combat.attackers_declared()
        || combat.attackers().is_empty()
    {
        return None;
    }
    let pending = match state.turn().step() {
        Step::DeclareAttackers | Step::DeclareBlockers | Step::FirstStrikeDamage => true,
        // A damage step that has not granted priority yet is waiting on a damage assignment.
        Step::CombatDamage => state.priority().is_none(),
        _ => false,
    };
    pending.then(|| combat_forecast(state))
}

/// The state once the combat damage still ahead has been dealt and no one has done anything about it; `None` outside the
/// steps where attackers and blockers are declared, with something on the stack, and when a question of the damage would
/// decide it.
pub(crate) fn after_combat(state: &GameState) -> Option<GameState> {
    let ahead = matches!(
        state.turn().step(),
        Step::DeclareAttackers | Step::DeclareBlockers
    );
    if state.stage() != Stage::Turns
        || !ahead
        || !state.stack().is_empty()
        || state.combat().attackers().is_empty()
    {
        return None;
    }
    let run = Run::of(state, Vec::new());
    let open = run.picks.asked().iter().any(|&options| options > 1);
    (!open).then_some(run.after)
}

/// What combat damage would do if dealt now, from the declared attackers and blockers.
///
/// Meaningful while an attack is declared and damage has not been dealt; see
/// [`pending_combat_forecast`] for the guarded version.
pub fn combat_forecast(state: &GameState) -> CombatForecast {
    let run = Run::of(state, Vec::new());
    let mut forecast = forecast_of(state, &run);
    forecast.depends_on_choice = depends_on_choice(state, &run, &forecast);
    forecast
}

/// Whether another answer to a question of the replacement step changes the numbers: each other option of each
/// question is played alone, and past a few the answer is yes without playing them.
fn depends_on_choice(state: &GameState, run: &Run, forecast: &CombatForecast) -> bool {
    let asked = run.picks.asked();
    let alternatives: usize = asked.iter().map(|options| options.saturating_sub(1)).sum();
    if alternatives > MAX_ALTERNATIVES {
        return true;
    }
    asked.iter().enumerate().any(|(at, &options)| {
        (1..options).any(|option| {
            let mut script = vec![0; at];
            script.push(option);
            forecast_of(state, &Run::of(state, script)) != *forecast
        })
    })
}

/// The numbers of one run of the damage steps.
fn forecast_of(state: &GameState, run: &Run) -> CombatForecast {
    let attackers: Vec<AttackerForecast> = state
        .combat()
        .attackers()
        .iter()
        .map(|attacker| attacker_forecast(state, attacker, run))
        .collect();

    let mut involved: BTreeSet<ObjectId> = BTreeSet::new();
    let mut attacked: BTreeSet<PlayerId> = BTreeSet::new();
    let mut walkers: BTreeSet<ObjectId> = BTreeSet::new();
    for attacker in state.combat().attackers() {
        involved.insert(attacker.object());
        involved.extend(attacker.blockers());
        match attacker.target() {
            AttackTarget::Player(player) => {
                attacked.insert(player);
            }
            AttackTarget::Planeswalker(object) => {
                walkers.insert(object);
            }
        }
    }
    for (_, target) in run.dealt.keys() {
        match *target {
            DamageTarget::Object(object) => {
                involved.insert(object);
            }
            DamageTarget::Player(player) => {
                attacked.insert(player);
            }
        }
    }

    // The controller of a lifelinking attacker is not attacked but gains life; its seat shows the gain too.
    for player in run.after.players() {
        let id = player.id();
        if state
            .player(id)
            .is_some_and(|now| player.life() > now.life())
        {
            attacked.insert(id);
        }
    }

    CombatForecast {
        attackers,
        creatures: involved
            .into_iter()
            .filter_map(|id| creature_forecast(state, id, run))
            .collect(),
        players: attacked
            .into_iter()
            .filter_map(|id| player_forecast(state, id, run))
            .collect(),
        attacked: walkers
            .into_iter()
            .filter_map(|id| walker_forecast(state, id, run))
            .collect(),
        depends_on_choice: false,
    }
}

/// The damage steps still ahead played out on a copy of the state.
struct Run {
    /// The copy after the last step and the state-based actions that follow it.
    after: GameState,
    /// Damage dealt over all the steps, as the replacement effects left it, by source and recipient.
    dealt: BTreeMap<(ObjectId, DamageTarget), u32>,
    /// Permanents that state-based actions took off the battlefield, as the replacement effects left the events.
    left: BTreeSet<ObjectId>,
    /// The answers given to the questions the replacement step asked along the way.
    picks: Picks,
}

/// State-based actions that follow a step repeat until none is left; this bounds a bug, not a game.
const MAX_SETTLE_ROUNDS: usize = 64;

impl Run {
    /// Plays the steps; `script` answers the questions of the replacement step (see [`Picks`]).
    fn of(state: &GameState, script: Vec<usize>) -> Run {
        // Combat damage is dealt with nothing resolving; a spell that waits for an answer is not part of the step.
        let after = if state.resolving.is_none() {
            state.twin()
        } else {
            let mut after = state.clone();
            after.resolving = None;
            after
        };
        let mut run = Run {
            after,
            dealt: BTreeMap::new(),
            left: BTreeSet::new(),
            picks: Picks::new(script),
        };
        for &pass in passes_ahead(state) {
            let step = match pass {
                DamagePass::FirstStrike => Step::FirstStrikeDamage,
                DamagePass::Regular => Step::CombatDamage,
            };
            // Entering a step is what forgets the last step's divisions of damage; a step under way keeps its own.
            let entered =
                run.after.turn().step() == step || run.commit(&[Event::StepBegan { step }], false);
            let events = damage_events(&run.after, pass);
            if !entered || !run.commit(&events, false) || !run.settle() {
                break;
            }
        }
        run
    }

    /// Sends `events` through the replacement step and folds what comes out; `false` if that fails. The creatures that
    /// `state_based` actions take off the battlefield are noted, by whatever event the replacement effects left.
    fn commit(&mut self, events: &[Event], state_based: bool) -> bool {
        let Ok(events) = settle(&mut self.after, events, &mut self.picks) else {
            return false;
        };
        if state_based {
            self.left.extend(events.iter().filter_map(leaves));
        }
        self.fold(&events)
    }

    /// Folds `events` onto the copy and notes the damage among them; `false` if one cannot be folded.
    fn fold(&mut self, events: &[Event]) -> bool {
        let mut fresh = crate::batch_ids::FreshIds::default();
        for event in events {
            let renamed = fresh.renamed(&self.after, event);
            if apply_event(&mut self.after, renamed.as_ref().unwrap_or(event)).is_err() {
                return false;
            }
            if let Event::DamageDealt {
                source,
                target,
                amount,
                ..
            } = event
            {
                let total = self.dealt.entry((*source, *target)).or_default();
                *total = total.saturating_add(*amount);
            }
        }
        true
    }

    /// Plays the state-based actions the real game runs between steps; `false` once the game is over.
    fn settle(&mut self) -> bool {
        for _ in 0..MAX_SETTLE_ROUNDS {
            let mut events = sba::departures_first(&self.after);
            let mut state_based = false;
            if events.is_empty() {
                events = sba::game_over(&self.after).into_iter().collect();
            }
            if events.is_empty() {
                events = sba::check(&self.after);
                state_based = !events.is_empty();
            }
            if events.is_empty() {
                if let Some(result) = self.after.ruleset().game_result(&self.after) {
                    events = vec![Event::GameEnded { result }];
                } else {
                    events = sba::housekeeping(&self.after);
                }
            }
            if events.is_empty() {
                return true;
            }
            if !self.commit(&events, state_based) || self.after.stage() == Stage::Finished {
                return false;
            }
        }
        false
    }

    fn dealt_to(&self, source: ObjectId, target: DamageTarget) -> u32 {
        self.dealt.get(&(source, target)).copied().unwrap_or(0)
    }

    fn total_from(&self, source: ObjectId) -> u32 {
        self.dealt
            .iter()
            .filter(|((from, _), _)| *from == source)
            .fold(0u32, |sum, (_, amount)| sum.saturating_add(*amount))
    }

    fn total_to(&self, target: DamageTarget) -> u32 {
        self.dealt
            .iter()
            .filter(|((_, to), _)| *to == target)
            .fold(0u32, |sum, (_, amount)| sum.saturating_add(*amount))
    }
}

/// The permanent an event takes off the battlefield: a death, or the move that an effect made of it.
fn leaves(event: &Event) -> Option<ObjectId> {
    match event {
        Event::CreatureDied { object, .. }
        | Event::ZoneChanged {
            object,
            from: Zone::Battlefield,
            ..
        } => Some(*object),
        _ => None,
    }
}

fn attacker_forecast(state: &GameState, attacker: &Attacker, run: &Run) -> AttackerForecast {
    let source = attacker.object();
    let hit = |source, target| ForecastDamage {
        source,
        target,
        amount: run.dealt_to(source, target),
    };
    let defender = match attacker.target() {
        AttackTarget::Player(p) => DamageTarget::Player(p),
        AttackTarget::Planeswalker(o) => DamageTarget::Object(o),
    };
    let mut deals: Vec<ForecastDamage> = if attacker.blocked() {
        attacker
            .blockers()
            .iter()
            .map(|blocker| hit(source, DamageTarget::Object(*blocker)))
            .collect()
    } else {
        vec![hit(source, defender)]
    };
    // A blocked trampler may also assign to what it attacks, even when no blocker is left.
    if attacker.blocked() && keywords::damage_rules(state, source).trample {
        deals.push(hit(source, defender));
    }
    let receives = attacker
        .blockers()
        .iter()
        .map(|&blocker| hit(blocker, DamageTarget::Object(source)))
        .collect();
    AttackerForecast {
        attacker: source,
        target: attacker.target(),
        blocked: attacker.blocked(),
        blockers: attacker.blockers().to_vec(),
        deals,
        receives,
    }
}

fn creature_forecast(state: &GameState, id: ObjectId, run: &Run) -> Option<CreatureForecast> {
    characteristics(state, id).filter(Characteristics::is_creature)?;
    Some(CreatureForecast {
        object: id,
        damage: run.total_to(DamageTarget::Object(id)),
        dies: run.left.contains(&id),
        dealt: run.total_from(id),
    })
}

/// An attacked planeswalker's damage and fate; `None` for one that is also a creature (it is among the creatures) and
/// for one that is gone.
fn walker_forecast(state: &GameState, id: ObjectId, run: &Run) -> Option<CreatureForecast> {
    if characteristics(state, id)?.is_creature() {
        return None;
    }
    Some(CreatureForecast {
        object: id,
        damage: run.total_to(DamageTarget::Object(id)),
        dies: run.left.contains(&id),
        dealt: 0,
    })
}

fn player_forecast(state: &GameState, id: PlayerId, run: &Run) -> Option<PlayerForecast> {
    let life = state.player(id)?.life();
    let life_after = run.after.player(id)?.life();
    let damage = run.total_to(DamageTarget::Player(id));
    Some(PlayerForecast {
        player: id,
        damage,
        life,
        life_after,
        lethal: damage > 0 && life_after <= 0,
    })
}
