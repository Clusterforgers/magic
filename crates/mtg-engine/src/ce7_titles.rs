//! The objects that stand for a title in its holder's command zone and carry its inherent triggered abilities.
//!
//! The monarch (CR 725.2), the initiative (CR 726.2) and a player's speed (CR 702.179d) and radiation (CR 728.1) have triggered abilities without
//! a source, controlled by the player who held the title as they triggered. Each title is an object of the holder's command
//! zone, so its abilities trigger, wait on the stack, are answered and are countered like any other. The object of a title that moves
//! leaves the game as the new holder gets one; an ability of it on the stack resolves all the same.

use std::sync::{Arc, OnceLock};

use mtg_cards::CardDefinition;
use mtg_cards::ability::{Ability, Limit};
use mtg_cards::assemble::token_definition;
use mtg_cards::card::TokenSpec;
use mtg_cards::effect::Effect;
use mtg_cards::printed_lines::{PrintedLine, PrintedLines};
use mtg_cards::refs::{Pred, Ref, Selector, ZoneKind};
use mtg_cards::trigger::{Step, TriggerPattern};
use mtg_cards::value::{Amount, Cmp, Condition};
use mtg_core::card::CardType;
use mtg_core::ids::{ObjectId, PlayerId};

use crate::error::EngineError;
use crate::fold::invalid;
use crate::object::{GameObject, ObjectKind};
use crate::state::GameState;
use crate::zones::{Placement, Zone};

/// The name of the object that stands for the monarch's title.
pub const CE7_MONARCH_NAME: &str = "The Monarch";

/// The name of the object that stands for a player's speed.
pub const CE7_SPEED_NAME: &str = "Speed";

/// The name of the object that stands for a player's radiation.
pub const CE8_RADIATION_NAME: &str = "Radiation";

/// What the cards radiation mills are bound to.
const MILLED: &str = "milled";

/// A title's object: its name and its triggered abilities, which work from the command zone.
pub(crate) fn definition(name: &str, abilities: Vec<Ability>) -> Arc<CardDefinition> {
    let spec = TokenSpec {
        name: name.to_owned(),
        colors: Vec::new(),
        supertypes: Vec::new(),
        types: Vec::new(),
        subtypes: Vec::new(),
        power: None,
        toughness: None,
        abilities,
        mana_cost: None,
    };
    Arc::new(token_definition(&spec, &crate::caps::caps()))
}

// The words of the abilities, as the rules give them.
const MONARCH_DRAWS: &str = "At the beginning of the monarch's end step, that player draws a card.";
const MONARCH_IS_HIT: &str =
    "Whenever a creature deals combat damage to the monarch, its controller becomes the monarch.";
const SPEED_RISES: &str = "Whenever one or more opponents lose life during your turn, if your speed is less than 4, your speed \
    increases by 1. This ability triggers only once each turn.";

const RADIATION_MILLS: &str = "At the beginning of each player's precombat main phase, if that player has one or more rad \
    counters, that player mills a number of cards equal to the number of rad counters they have. For each nonland card \
    milled this way, that player loses 1 life and removes one rad counter from themselves.";

/// The definition of a title whose abilities come with their words, shown on the stack where the card writer has none.
pub(crate) fn worded(name: &str, abilities: Vec<(Ability, &str)>) -> Arc<CardDefinition> {
    let rules = abilities
        .iter()
        .map(|(ability, _)| ability.clone())
        .collect();
    let mut made = (*definition(name, rules)).clone();
    made.printed = PrintedLines::new(
        abilities
            .into_iter()
            .map(|(ability, text)| {
                let line = PrintedLine {
                    text: text.to_owned(),
                    modes: Vec::new(),
                };
                (Arc::new(ability), line)
            })
            .collect(),
    );
    Arc::new(made)
}

/// An inherent triggered ability of a title.
pub(crate) fn trigger(
    when: TriggerPattern,
    intervening_if: Option<Condition>,
    limit: Option<Limit>,
    effects: Vec<Effect>,
) -> Ability {
    Ability::Triggered {
        when,
        intervening_if,
        limit,
        from: ZoneKind::Command,
        targets: Vec::new(),
        effects,
    }
}

/// The monarch's two abilities (CR 725.2): the draw at the beginning of their end step, and the title for the controller
/// of each creature that deals combat damage to them.
fn monarch() -> Arc<CardDefinition> {
    static MADE: OnceLock<Arc<CardDefinition>> = OnceLock::new();
    Arc::clone(MADE.get_or_init(|| {
        worded(
            CE7_MONARCH_NAME,
            vec![
                (
                    trigger(
                        TriggerPattern::StepBegins {
                            step: Step::End,
                            whose: Ref::You,
                        },
                        None,
                        None,
                        vec![Effect::Draw {
                            who: Ref::You,
                            count: Amount::Fixed(1),
                            bind: None,
                        }],
                    ),
                    MONARCH_DRAWS,
                ),
                (
                    trigger(
                        TriggerPattern::DealsDamage {
                            source: Selector(vec![Pred::Type(CardType::Creature)]),
                            to: Some(Ref::You),
                            combat: Some(true),
                        },
                        None,
                        None,
                        vec![Effect::BecomeMonarch {
                            who: Ref::ControllerOf(Box::new(Ref::Dealer)),
                        }],
                    ),
                    MONARCH_IS_HIT,
                ),
            ],
        )
    }))
}

/// The ability of a player with speed (CR 702.179d).
fn speed() -> Arc<CardDefinition> {
    static MADE: OnceLock<Arc<CardDefinition>> = OnceLock::new();
    Arc::clone(MADE.get_or_init(|| {
        let raise = trigger(
            TriggerPattern::LifeLost {
                who: Ref::Opponents,
            },
            Some(Condition::All(vec![
                Condition::YourTurn,
                Condition::Compare {
                    left: Amount::Speed(Ref::You),
                    op: Cmp::Lt,
                    right: Amount::Fixed(i32::from(crate::speed::MAX_SPEED)),
                },
            ])),
            Some(Limit::OncePerTurn),
            vec![Effect::IncreaseSpeed { who: Ref::You }],
        );
        worded(CE7_SPEED_NAME, vec![(raise, SPEED_RISES)])
    }))
}

/// The ability of a player with rad counters (CR 728.1).
fn radiation() -> Arc<CardDefinition> {
    static MADE: OnceLock<Arc<CardDefinition>> = OnceLock::new();
    Arc::clone(MADE.get_or_init(|| {
        let rad = || Amount::Counters {
            on: Ref::You,
            counter: crate::w7b_rad::w7b_rad(),
        };
        let nonland = || Amount::CountOf {
            of: Ref::Bound(MILLED.to_owned()),
            filter: Selector(vec![Pred::Not(Box::new(Pred::Type(CardType::Land)))]),
        };
        let mills = trigger(
            TriggerPattern::StepBegins {
                step: Step::Main1,
                whose: Ref::You,
            },
            Some(Condition::Compare {
                left: rad(),
                op: Cmp::Ge,
                right: Amount::Fixed(1),
            }),
            None,
            vec![
                Effect::Mill {
                    who: Ref::You,
                    count: rad(),
                    bind: Some(MILLED.to_owned()),
                },
                Effect::LoseLife {
                    who: Ref::You,
                    amount: nonland(),
                },
                Effect::RemoveCounters {
                    from: Ref::You,
                    counter: Some(crate::w7b_rad::w7b_rad()),
                    count: nonland(),
                    up_to: false,
                },
            ],
        );
        worded(CE8_RADIATION_NAME, vec![(mills, RADIATION_MILLS)])
    }))
}

/// Makes the title object `id` in `player`'s command zone.
pub(crate) fn put(
    state: &mut GameState,
    player: PlayerId,
    id: ObjectId,
    kind: ObjectKind,
    definition: &Arc<CardDefinition>,
) -> Result<(), EngineError> {
    if state.objects.contains_key(&id) || state.ceased.contains_key(&id) {
        return Err(invalid(format!("{id:?} already existed")));
    }
    let zone = Zone::Command(player);
    let mut made = GameObject::new(id, player, Arc::clone(definition), zone);
    made.kind = kind;
    crate::copies::note_definition(state, definition);
    state.objects.insert(id, made);
    state.zones.insert(zone, id, Placement::Top);
    state.next_object = state.next_object.max(id.get() + 1);
    Ok(())
}

/// Takes the title object `id` out of `player`'s command zone and the game.
pub(crate) fn drop_from(state: &mut GameState, player: PlayerId, id: ObjectId) {
    state.zones.remove(Zone::Command(player), id);
    state.objects.remove(&id);
}

/// Makes the monarch's object for `player`.
pub(crate) fn put_monarch(
    state: &mut GameState,
    player: PlayerId,
    id: ObjectId,
) -> Result<(), EngineError> {
    put(state, player, id, ObjectKind::Monarch, &monarch())
}

/// Makes the object of `player`'s speed.
pub(crate) fn put_speed(
    state: &mut GameState,
    player: PlayerId,
    id: ObjectId,
) -> Result<(), EngineError> {
    put(state, player, id, ObjectKind::Speed, &speed())
}

/// Makes the object of `player`'s radiation.
pub(crate) fn put_radiation(
    state: &mut GameState,
    player: PlayerId,
    id: ObjectId,
) -> Result<(), EngineError> {
    put(state, player, id, ObjectKind::Radiation, &radiation())
}

/// The next object id of `next`, which moves on.
pub(crate) const fn take_id(next: &mut u64) -> ObjectId {
    let id = ObjectId(*next);
    *next += 1;
    id
}
