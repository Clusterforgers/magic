//! Battles (CR 310): the defense a battle enters with, the player who protects it, who may attack it and the
//! state-based actions that put a battle with no defense into its owner's graveyard and give a battle another protector.
//!
//! Defense is the defense counters of a permanent. A Siege asks its controller for an opponent as it enters
//! (`EntersChoice::Opponent`), who protects it; the creatures that attack it are blocked by that player and only
//! players the protector is an opponent of attack it (`combat::defenders_for`). Damage dealt to a battle takes that
//! many defense counters off it (the fold of `DamageDealt`). The Siege's own rules (the choice and the cast of the
//! card transformed once it is defeated) are the abilities of its card.

use std::sync::LazyLock;

use mtg_cards::value::CounterKind;
use mtg_core::card::{CardType, Subtype};
use mtg_core::ids::{ObjectId, PlayerId};

use crate::characteristics::seen_as;
use crate::choose::{ChoiceOption, OptionChoice, OptionOptions, Target};
use crate::combat::AttackTarget;
use crate::counters::CountersChanged;
use crate::decision::{Decision, DecisionKind};
use crate::error::{EngineError, IllegalAnswer};
use crate::events::{Event, StateRule, ZoneCause};
use crate::flow::Progress;
use crate::object::{Chosen, GameObject, ObjectRef};
use crate::state::GameState;
use crate::zones::Zone;

/// Whether the object `id` is a battle on the battlefield, by the card type it prints.
pub(crate) fn is_battle(state: &GameState, id: ObjectId) -> bool {
    state.object(id).is_some_and(|object| {
        object.zone() == Zone::Battlefield && object.base_types().contains(CardType::Battle)
    })
}

/// The change of counters that gives the battle card `id` its printed defense as it enters the battlefield (CR 310.4b),
/// named for the new object the card becomes (CR 400.7).
///
/// It is proposed with the events that move the card, like any other change of counters, so a rule that changes what
/// enters with counters can reach it. `None` for a card that is not a battle, one that is on the battlefield already
/// and one with no printed defense.
pub(crate) fn entering(state: &GameState, id: ObjectId) -> Option<Event> {
    let object = state.object(id)?;
    if object.zone() == Zone::Battlefield || !object.base_types().contains(CardType::Battle) {
        return None;
    }
    let defense = object.card().defense.filter(|defense| *defense > 0)?;
    Some(Event::CountersChanged(CountersChanged {
        on: Target::Object(ObjectRef {
            id,
            counter: object.counter() + 1,
        }),
        counter: CounterKind::defense(),
        delta: i32::try_from(defense).ok()?,
    }))
}

/// The player who protects the battle `id`: the player its controller chose as it entered (CR 310.8), if any.
pub fn protector(state: &GameState, id: ObjectId) -> Option<PlayerId> {
    match state.object(id)?.permanent()?.chosen()? {
        Chosen::Player(player) => Some(*player),
        _ => None,
    }
}

/// The first battle, by its controller in turn order, that needs another protector, with the players who can be it: its
/// protector left the game and nothing attacks it (CR 704.5w), or controls it now while it is a Siege (CR 704.5x). An
/// opponent of its controller protects a Siege (CR 310.11), its controller a battle of no type (CR 310.8a).
fn unprotected(state: &GameState) -> Option<(PlayerId, ObjectId, Vec<PlayerId>)> {
    let order = state.turn_order_from(state.turn().active());
    state
        .zone(Zone::Battlefield)
        .iter()
        .filter_map(|id| {
            let object = state.object(*id)?;
            if !object.base_types().contains(CardType::Battle) {
                return None;
            }
            let controller = crate::characteristics::controller_of_object(state, object);
            let seat = order.iter().position(|player| *player == controller)?;
            let siege = is_siege(state, object);
            let due = match protector(state, *id) {
                Some(player) if player == controller => siege,
                Some(player) if state.is_alive(player) => false,
                _ => !state
                    .combat()
                    .attackers()
                    .iter()
                    .any(|attacker| attacker.target() == AttackTarget::Planeswalker(*id)),
            };
            due.then_some((seat, *id, controller, siege))
        })
        .min()
        .and_then(|(_, id, controller, siege)| {
            let able: Vec<PlayerId> = order
                .iter()
                .copied()
                .filter(|player| {
                    if siege {
                        state.is_opponent(controller, *player)
                    } else {
                        *player == controller
                    }
                })
                .collect();
            (!able.is_empty()).then_some((controller, id, able))
        })
}

/// Whether the battle `object` is a Siege now.
fn is_siege(state: &GameState, object: &GameObject) -> bool {
    seen_as(state, object.id()).is_some_and(|(chars, _)| {
        chars.has_subtype(&object.card().subtypes, &Subtype("Siege".to_owned()))
    })
}

/// The new protector of a battle that needs one: designated at once when only one player can be it, else asked of its
/// controller.
pub(crate) fn reprotect(state: &GameState) -> Option<Progress> {
    let (controller, id, opponents) = unprotected(state)?;
    if let [only] = opponents[..] {
        return Some(Progress::Events(vec![protects(id, only)]));
    }
    Some(Progress::Decide(Decision {
        player: controller,
        kind: DecisionKind::ChooseOption(asked(state, id, &opponents)),
    }))
}

/// The designation of `player` as the protector of the battle `id`.
fn protects(id: ObjectId, player: PlayerId) -> Event {
    Event::R111ChoiceKept {
        object: id,
        chosen: Chosen::Player(player),
    }
}

/// The question who of `opponents` protects the battle `id`.
fn asked(state: &GameState, id: ObjectId, opponents: &[PlayerId]) -> OptionOptions {
    OptionOptions {
        source: id,
        options: opponents
            .iter()
            .copied()
            .map(ChoiceOption::Player)
            .collect(),
        barred: Vec::new(),
        text: format!(
            "Choose an opponent to protect {}.",
            state.name_of(id).unwrap_or_default()
        ),
        can_cancel: false,
    }
}

/// Whether `options` is the question of [`reprotect`].
pub(crate) fn asks(state: &GameState, options: &OptionOptions) -> bool {
    unprotected(state).is_some_and(|(_, id, opponents)| asked(state, id, &opponents) == *options)
}

/// The answer to that question.
pub(crate) fn answer(state: &GameState, choice: OptionChoice) -> Result<Vec<Event>, EngineError> {
    unprotected(state)
        .and_then(|(_, id, opponents)| opponents.get(choice.0).map(|player| protects(id, *player)))
        .map(|event| vec![event])
        .ok_or_else(|| IllegalAnswer::NotOffered("protector").into())
}

/// Whether an ability of `source` is on its way to the stack or on it.
fn has_ability_waiting(state: &GameState, source: ObjectRef) -> bool {
    state
        .pending_triggers()
        .iter()
        .any(|pending| pending.trigger().source == source)
        || state.stack().iter().any(|id| {
            state
                .object(*id)
                .and_then(GameObject::ability)
                .is_some_and(|put| put.source() == source)
        })
}

/// The defense counter kind, made once: every pass of the state-based actions asks for it.
static DEFENSE: LazyLock<CounterKind> = LazyLock::new(CounterKind::defense);

/// The battles put into their owners' graveyards now (CR 704.5v): those with no defense that are not the source of an
/// ability that has triggered and not yet left the stack. A battle in `gone` leaves in this pass already.
pub(crate) fn state_based(state: &GameState, gone: &[ObjectId]) -> Vec<Event> {
    state
        .zone(Zone::Battlefield)
        .iter()
        .filter_map(|id| state.object(*id))
        .filter(|object| {
            object.base_types().contains(CardType::Battle)
                && !gone.contains(&object.id())
                && crate::characteristics::held_by_the_living(state, object)
                && object
                    .permanent()
                    .is_some_and(|permanent| permanent.counters_of(&DEFENSE) == 0)
                && !has_ability_waiting(state, object.reference())
        })
        .map(|object| Event::ZoneChanged {
            object: object.id(),
            from: Zone::Battlefield,
            to: Zone::Graveyard(object.owner()),
            cause: ZoneCause::StateBased(StateRule::ZeroDefense),
        })
        .collect()
}
