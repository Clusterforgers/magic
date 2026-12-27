//! By whom and by what a player fell: what hurt each player since the last priority, and what of it a loss is told with
//! ([`Fall`], `docs/engine.md`, Losing). It changes nothing in the game: it is there for the words of the table.

use mtg_cards::value::CounterKind;
use mtg_core::ids::{ObjectId, PlayerId};
use serde::{Deserialize, Serialize};

use crate::choose::Target;
use crate::combat::{DamageForm, DamageTarget};
use crate::counters::CountersChanged;
use crate::events::Event;
use crate::object::GameObject;
use crate::player::LossReason;
use crate::replace::in_combat_damage;
use crate::state::GameState;

/// The kind of thing that brought a player down.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
pub enum FallBy {
    /// Combat damage.
    Attack,
    /// A spell or an ability: its damage, the life it took or what it says.
    Effect,
    /// Life the player paid.
    Payment,
    /// The combat damage of one commander over the game (CR 903.10a).
    Commander,
    /// Poison counters, the last of them from this source.
    Poison,
}

/// What brought a player down, as the table saw it.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
pub struct Fall {
    /// What kind of thing it was.
    pub how: FallBy,
    /// Whose it was.
    pub by: PlayerId,
    /// The one card it came from; none for several cards or one that lies face down.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub card: Option<String>,
    /// The damage dealt, the life lost or paid, or the poison counters the player had; 0 when nothing was counted.
    pub amount: u32,
}

/// One thing that hurt a player since the last priority.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Hurt {
    player: PlayerId,
    /// The object it came from; its card only names it.
    source: ObjectId,
    fall: Fall,
}

/// What hurt the players since the last priority. The log grants priority before it tells the state-based actions, so a
/// grant only marks the notes as settled and the next one begins anew.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub(crate) struct Hurts {
    settled: bool,
    all: Vec<Hurt>,
}

impl Hurts {
    fn push(&mut self, hurt: Hurt) {
        if std::mem::take(&mut self.settled) {
            self.all.clear();
        }
        self.all.push(hurt);
    }
}

/// The loss of one player: when it was and what it was to.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Loss {
    player: PlayerId,
    turn: u32,
    /// The object the fall names, which may have gone where not every seat sees it.
    source: Option<ObjectId>,
    fall: Option<Fall>,
}

/// Notes what `event` does to a player's life or poison, before it is folded; a loss reads it.
pub(crate) fn note(state: &mut GameState, event: &Event) {
    match event {
        Event::PriorityGranted { .. } => state.hurts.settled = true,
        Event::DamageDealt {
            source,
            target: DamageTarget::Player(player),
            amount,
            form,
            toxic,
            ..
        } => {
            let how = if in_combat_damage(state) {
                FallBy::Attack
            } else {
                FallBy::Effect
            };
            hurt(state, *player, *source, how, form.life_lost(*amount));
            let infected = if matches!(form, DamageForm::Infect | DamageForm::CountersApart) {
                *amount
            } else {
                0
            };
            let poison = infected.saturating_add(*toxic);
            hurt(state, *player, *source, FallBy::Poison, poison);
        }
        Event::LifeLost { player, amount } => {
            if let Some(source) = resolving_source(state) {
                hurt(state, *player, source, FallBy::Effect, *amount);
            }
        }
        Event::LifePaid {
            player,
            amount,
            beyond,
        } => state.hurts.push(Hurt {
            player: *player,
            source: ObjectId(0),
            fall: Fall {
                how: FallBy::Payment,
                by: *player,
                card: None,
                amount: amount.saturating_add(*beyond),
            },
        }),
        Event::CountersChanged(CountersChanged {
            on: Target::Player(player),
            counter: CounterKind::Poison,
            delta,
        }) if *delta > 0 => {
            if let Some(source) = resolving_source(state) {
                hurt(state, *player, source, FallBy::Poison, delta.unsigned_abs());
            }
        }
        Event::PlayerLost { player, reason } => {
            let (source, fall) = fall_of(state, *player, reason).unzip();
            let turn = state.turn().number();
            state.falls.retain(|loss| loss.player != *player);
            state.falls.push(Loss {
                player: *player,
                turn,
                source: source.flatten(),
                fall,
            });
        }
        _ => {}
    }
}

/// The source of the spell or ability that resolves.
fn resolving_source(state: &GameState) -> Option<ObjectId> {
    let object = state.object(state.resolving()?.object())?;
    Some(
        object
            .ability()
            .map_or_else(
                || object.reference(),
                crate::abilities::AbilityObject::source,
            )
            .id,
    )
}

/// Who controls what came from `source`: the spell or ability that resolves, else the permanent.
fn whose(state: &GameState, source: ObjectId) -> Option<PlayerId> {
    state
        .resolving()
        .and_then(|resolving| state.object(resolving.object()))
        .map(GameObject::controller)
        .or_else(|| crate::characteristics::controller_of(state, source))
}

/// The name everybody reads on `source`; none while it lies face down.
fn name(state: &GameState, source: ObjectId) -> Option<String> {
    let object = state.source_object(source)?;
    object
        .face_down()
        .is_none()
        .then(|| object.card().name.clone())
}

fn hurt(state: &mut GameState, player: PlayerId, source: ObjectId, how: FallBy, amount: u32) {
    if amount == 0 {
        return;
    }
    let Some(by) = whose(state, source) else {
        return;
    };
    let card = name(state, source);
    state.hurts.push(Hurt {
        player,
        source,
        fall: Fall {
            how,
            by,
            card,
            amount,
        },
    });
}

/// What `player` lost to for `reason` with the one object it came from, or none where the reason says it all.
fn fall_of(
    state: &GameState,
    player: PlayerId,
    reason: &LossReason,
) -> Option<(Option<ObjectId>, Fall)> {
    match reason {
        LossReason::ZeroLife => {
            let own = heaviest(state, |seat| seat == player, false);
            // A team with one life total falls to what hurt any of its players.
            own.or_else(|| {
                let sharers = state.life_sharers(player);
                heaviest(state, |seat| sharers.contains(&seat), false)
            })
        }
        LossReason::Poison => {
            let (source, last) = heaviest(state, |seat| seat == player, true)?;
            let had = state
                .players
                .get(player.index())
                .and_then(|p| p.counters.get(&CounterKind::Poison))
                .copied()
                .unwrap_or(last.amount);
            let fall = Fall {
                amount: had,
                ..last
            };
            Some((source, fall))
        }
        LossReason::CommanderDamage => {
            let (commander, amount) = crate::commanders::deadliest(state, player)?;
            let fall = Fall {
                how: FallBy::Commander,
                by: state.source_object(commander)?.owner(),
                card: name(state, commander),
                amount,
            };
            Some((Some(commander), fall))
        }
        LossReason::Format(_) => {
            let source = resolving_source(state)?;
            let fall = Fall {
                how: FallBy::Effect,
                by: whose(state, source)?,
                card: name(state, source),
                amount: 0,
            };
            Some((Some(source), fall))
        }
        LossReason::EmptyLibrary
        | LossReason::Conceded
        | LossReason::OpponentReachedLife
        | LossReason::LeaderFell => None,
    }
}

/// The heaviest of what hurt a player that `of` takes, the blows of one kind by one player as one.
fn heaviest(
    state: &GameState,
    of: impl Fn(PlayerId) -> bool,
    poison: bool,
) -> Option<(Option<ObjectId>, Fall)> {
    let mut sums: Vec<(Option<ObjectId>, Fall)> = Vec::new();
    for hurt in &state.hurts.all {
        if !of(hurt.player) || (hurt.fall.how == FallBy::Poison) != poison {
            continue;
        }
        let held = sums
            .iter_mut()
            .find(|(_, sum)| (sum.how, sum.by) == (hurt.fall.how, hurt.fall.by));
        let Some((source, sum)) = held else {
            sums.push((Some(hurt.source), hurt.fall.clone()));
            continue;
        };
        sum.amount = sum.amount.saturating_add(hurt.fall.amount);
        if *source != Some(hurt.source) {
            *source = None;
            sum.card = None;
        }
    }
    // The first of equal ones: what came first.
    sums.into_iter().reduce(|most, next| {
        if next.1.amount > most.1.amount {
            next
        } else {
            most
        }
    })
}

impl GameState {
    /// By whom and by what `player` fell, once they lost, where more is known than the reason of the loss.
    pub fn fall(&self, player: PlayerId) -> Option<&Fall> {
        self.loss(player)?.fall.as_ref()
    }

    /// The one object [`GameState::fall`] names, whose name a seat that cannot see it now does not read.
    pub fn fall_source(&self, player: PlayerId) -> Option<ObjectId> {
        self.loss(player)?.source
    }

    /// The number of the turn in which `player` lost, once they did.
    pub fn lost_turn(&self, player: PlayerId) -> Option<u32> {
        Some(self.loss(player)?.turn)
    }

    fn loss(&self, player: PlayerId) -> Option<&Loss> {
        let playing = self.players.get(player.index())?.is_in_game();
        self.falls
            .iter()
            .find(|loss| !playing && loss.player == player)
    }
}
