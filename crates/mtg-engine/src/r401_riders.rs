//! The riders of a cast permission that change the permanent a spell cast through it becomes once it is on the
//! battlefield: a keyword until end of turn ("it gains haste until end of turn") and a subtype in addition to its other
//! types. The replacement riders are in `replace/r401_riders.rs`.

use mtg_cards::modify::CastRider;
use mtg_core::ids::{EffectId, ObjectId, PlayerId};

use crate::effects::{ContinuousEffect, Duration, Modification, Selector as Affected};
use crate::events::Event;
use crate::object::ObjectRef;
use crate::state::GameState;

/// The effects the spell `id` gives the permanent it becomes from the riders it was cast with, numbered after the
/// effects `before` already makes in the same batch.
pub(crate) fn r401_entering(state: &GameState, id: ObjectId, before: &[Event]) -> Vec<Event> {
    let Some(spell) = state.object(id) else {
        return Vec::new();
    };
    let mut effects = given(
        state,
        spell.reference(),
        spell.controller(),
        spell.cast_riders(),
        before,
    );
    let at = made(before) + made(&effects);
    effects.extend(crate::r372_suspend::mp5_haste(state, spell, at));
    effects
}

/// Gives the spell `spell`, just cast, the subtypes the permission it was cast through gives it: it has them on the stack
/// already (CR 601.2a), before the permanent it becomes does.
pub(crate) fn rf1a_on_the_spell(
    state: &mut GameState,
    player: PlayerId,
    spell: ObjectId,
) -> Result<(), crate::error::EngineError> {
    let Some((target, subtypes)) = state.object(spell).map(|spell| {
        let subtypes = spell.cast_riders().iter().filter_map(|rider| match rider {
            CastRider::AlsoSubtype(subtype) => Some(subtype.clone()),
            _ => None,
        });
        (spell.reference(), subtypes.collect::<Vec<_>>())
    }) else {
        return Ok(());
    };
    for subtype in subtypes {
        let effect = ContinuousEffect::new(
            EffectId(state.next_effect),
            Affected::Objects(vec![target]),
            Modification::AddSubtype(subtype),
            Duration::Forever,
            state.next_timestamp,
        )
        .begun(player, state.turn().number());
        crate::fold::create_effect(state, &effect)?;
        // The cast read the layers before the spell gained anything.
        state.layers.reset();
        state.rules_cache.reset();
    }
    Ok(())
}

/// How many effects the events make.
fn made(events: &[Event]) -> u64 {
    let effects = events
        .iter()
        .filter(|event| matches!(event, Event::EffectCreated { .. }));
    u64::try_from(effects.count()).unwrap_or(0)
}

/// The effects a land `player` plays through a permission has from its riders ("play a land ... it gains ..."), numbered as
/// [`r401_entering`] numbers a spell's.
pub(crate) fn played(
    state: &GameState,
    player: PlayerId,
    land: ObjectId,
    (face, through): (Option<u8>, Option<u8>),
    before: &[Event],
) -> Vec<Event> {
    let Some(card) = state.object(land) else {
        return Vec::new();
    };
    let riders = crate::rules::r401_cast_riders(
        state,
        player,
        land,
        card.zone(),
        match through {
            Some(_) => (crate::rules::PlayedAs::Land(face), through),
            None => (crate::rules::PlayedAs::Spell(None), None),
        },
    );
    given(state, card.reference(), player, &riders, before)
}

/// The effects `riders` give the permanent the object `from` becomes under `controller`.
fn given(
    state: &GameState,
    from: ObjectRef,
    controller: PlayerId,
    riders: &[CastRider],
    before: &[Event],
) -> Vec<Event> {
    let id = from.id;
    let permanent = ObjectRef {
        counter: from.counter + 1,
        ..from
    };
    riders
        .iter()
        .filter_map(|rider| match rider {
            CastRider::GainsThisTurn(keyword) => Some((
                Modification::AddKeyword(keyword.clone()),
                Duration::UntilEndOfTurn,
            )),
            CastRider::AlsoSubtype(subtype) => {
                Some((Modification::AddSubtype(subtype.clone()), Duration::Forever))
            }
            CastRider::R6103EquipmentGains(ability) if r6103_is_equipment(state, id) => Some((
                Modification::GrantAbility(ability.clone()),
                Duration::Forever,
            )),
            CastRider::Gains(ability) => Some((
                Modification::GrantAbility(ability.clone()),
                Duration::Forever,
            )),
            _ => None,
        })
        .zip(made(before)..)
        .map(|((modification, duration), at)| Event::EffectCreated {
            effect: ContinuousEffect::new(
                EffectId(state.next_effect + at),
                Affected::Objects(vec![permanent]),
                modification,
                duration,
                state.next_timestamp + at,
            )
            .begun(controller, state.turn().number())
            .into(),
        })
        .collect()
}

/// Whether the spell `id` is an Equipment spell: its characteristics as derived, else its card.
fn r6103_is_equipment(state: &GameState, id: ObjectId) -> bool {
    let equipment = |subtypes: &[mtg_core::card::Subtype]| {
        subtypes.iter().any(|subtype| subtype.0 == "Equipment")
    };
    crate::characteristics::characteristics(state, id).is_some_and(|now| equipment(&now.subtypes))
        || state
            .object(id)
            .is_some_and(|spell| equipment(&spell.card().subtypes))
}
