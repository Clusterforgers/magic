//! The initiative (CR 726): the designation, the object in its holder's command zone that carries its triggered abilities
//! and who takes it when its holder leaves the game.
//!
//! At most one player has the initiative. `Effect::TakeInitiative` logs `InitiativeTaken`, also for a
//! player who already has it (CR 726.2: they venture again). The holder's command zone holds an object of
//! `ObjectKind::Initiative` whose triggered abilities are the inherent ones of CR 726.2: "whenever you take the
//! initiative" and "at the beginning of your upkeep", each "venture into Undercity", and "whenever one or more creatures
//! a player controls deal combat damage to you, that player takes the initiative", so all use the stack (`ce7_titles`). The
//! object moves with the designation: a new holder gets a new one and the old one leaves the game.

use std::sync::{Arc, OnceLock};

use mtg_cards::CardDefinition;
use mtg_cards::effect::Effect;
use mtg_cards::refs::{Pred, Ref, Selector};
use mtg_cards::trigger::{Step, TriggerPattern};
use mtg_core::card::CardType;
use mtg_core::ids::{ObjectId, PlayerId};

use crate::ce7_titles::{drop_from, put, take_id, trigger, worded};
use crate::error::EngineError;
use crate::events::Event;
use crate::fold::reset_passes;
use crate::object::ObjectKind;
use crate::state::GameState;

/// The name of the object that stands for the initiative in its holder's command zone.
pub const W15A_INITIATIVE_NAME: &str = "The Initiative";

/// Who has the initiative and the object in their command zone that stands for it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub(crate) struct W15aHeld {
    pub(crate) player: PlayerId,
    pub(crate) object: ObjectId,
}

impl GameState {
    /// The player who has the initiative, or nobody before a card has given it.
    pub fn w15a_initiative(&self) -> Option<PlayerId> {
        self.w15a_initiative.map(|held| held.player)
    }
}

// The words of the abilities, as the rules give them.
const TAKEN: &str = "Whenever a player takes the initiative, that player ventures into Undercity.";
const UPKEEP: &str = "At the beginning of the upkeep of the player who has the initiative, that player ventures into \
    Undercity.";
const IS_HIT: &str = "Whenever one or more creatures a player controls deal combat damage to the player who has the \
    initiative, the controller of those creatures takes the initiative.";

/// The definition of the initiative's object: the two inherent triggered abilities, each "venture into Undercity",
/// working from the command zone.
fn w15a_definition() -> Arc<CardDefinition> {
    static DEFINITION: OnceLock<Arc<CardDefinition>> = OnceLock::new();
    Arc::clone(DEFINITION.get_or_init(|| {
        let venture = vec![Effect::Venture {
            who: Ref::You,
            undercity: true,
        }];
        let on = |when| trigger(when, None, None, venture.clone());
        worded(
            W15A_INITIATIVE_NAME,
            vec![
                (on(TriggerPattern::TakesInitiative { who: Ref::You }), TAKEN),
                (
                    on(TriggerPattern::StepBegins {
                        step: Step::Upkeep,
                        whose: Ref::You,
                    }),
                    UPKEEP,
                ),
                (
                    trigger(
                        TriggerPattern::Batch(Box::new(TriggerPattern::DealsDamage {
                            source: Selector(vec![Pred::Type(CardType::Creature)]),
                            to: Some(Ref::You),
                            combat: Some(true),
                        })),
                        None,
                        None,
                        vec![Effect::TakeInitiative {
                            who: Ref::ControllerOf(Box::new(Ref::Dealer)),
                        }],
                    ),
                    IS_HIT,
                ),
            ],
        )
    }))
}

/// The event of `player` taking the initiative from `held`: the object stays when they have it, else a new one is made
/// with the next object id.
pub(crate) fn w15a_take(held: Option<W15aHeld>, player: PlayerId, next_object: &mut u64) -> Event {
    let object = match held {
        Some(held) if held.player == player => held.object,
        _ => take_id(next_object),
    };
    Event::InitiativeTaken { player, object }
}

/// Folds `InitiativeTaken`: the old holder's object leaves the game and the new holder's is made.
pub(crate) fn w15a_fold_taken(
    state: &mut GameState,
    player: PlayerId,
    object: ObjectId,
) -> Result<(), EngineError> {
    if let Some(held) = state.w15a_initiative
        && held.object != object
    {
        drop_from(state, held.player, held.object);
    }
    if !state.objects.contains_key(&object) {
        put(
            state,
            player,
            object,
            ObjectKind::Initiative,
            &w15a_definition(),
        )?;
    }
    state.w15a_initiative = Some(W15aHeld { player, object });
    reset_passes(state);
    Ok(())
}

/// The state-based check of CR 725.4: when the player who has the initiative has left the game, the active player
/// takes it, or the next player in turn order when the active player is the one who left.
pub(crate) fn w15a_sba(state: &GameState) -> Vec<Event> {
    let Some(holder) = state.w15a_initiative() else {
        return Vec::new();
    };
    if state.is_alive(holder) {
        return Vec::new();
    }
    crate::monarch::successor(state, holder)
        .map(|taker| w15a_take(state.w15a_initiative, taker, &mut state.next_object.clone()))
        .into_iter()
        .collect()
}
