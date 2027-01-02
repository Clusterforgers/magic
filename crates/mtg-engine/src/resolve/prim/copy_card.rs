//! `Effect::CopyCard`: a card in exile, a hand or a graveyard is copied into a token card the player may cast (CR 707.12).

use std::sync::Arc;

use mtg_cards::effect::Effect;

use super::wrong_effect;
use crate::choose::Target;
use crate::copies::{CardCopy, KeptSpell};
use crate::events::Event;
use crate::object::{GameObject, ObjectKind, ObjectRef};
use crate::resolve::{Cx, Next, ResolveError, Run};
use crate::zones::Zone;

/// Each card the effect names that still lies face up in exile, a hand or a graveyard is copied once, and the copies are bound as
/// the objects
/// they become: token cards in exile, owned by the player `who` names (the controller by default). The copy is not
/// cast; the step that follows (`CastFromZone`) asks whether to cast it, and a copy that is not cast ceases to exist at
/// the next state-based check (CR 704.5e). A card that left exile, a card that lies face down (its owner may look at it,
/// the others may not) and a token are passed over.
pub(super) fn run(cx: &Cx<'_>, effect: &Effect) -> Result<Run, ResolveError> {
    let Effect::CopyCard { who, what, bind } = effect else {
        return Err(wrong_effect("CopyCard"));
    };
    let state = cx.state();
    let Some(owner) = cx
        .scope
        .players(who)?
        .into_iter()
        .find(|player| state.is_alive(*player))
    else {
        return Ok(Run::events(Vec::new()));
    };
    let cards: Vec<_> = cx
        .scope
        .live_objects(what)?
        .into_iter()
        .filter(|card| {
            // A card revealed from a hand (God-Eternal Kefnet) or lying in a graveyard (Spellweaver Volute) is copied as
            // well (CR 707.12).
            matches!(
                card.zone(),
                Zone::Exile | Zone::Hand(_) | Zone::Graveyard(_)
            ) && card.kind() == ObjectKind::Card
                && card.face_down().is_none()
        })
        .collect();
    let cards = if cards.is_empty() {
        ce9c_wherever(cx).into_iter().collect()
    } else {
        cards
    };
    if cards.is_empty()
        && let Some(copied) = clparad_kept(cx)
    {
        let object = state.next_object();
        let made = Event::CardCopied(Box::new(CardCopy {
            object,
            of: cx.scope.source,
            owner,
            definition: Arc::clone(&copied.definition),
            outside: true,
        }));
        let copy = Target::Object(ObjectRef {
            id: object,
            counter: 0,
        });
        return Ok(Run::Done {
            events: vec![made],
            bound: vec![(bind.clone(), vec![copy])],
            snapshots: Vec::new(),
            next: Next::Sibling,
        });
    }
    let mut events = Vec::with_capacity(cards.len());
    let mut copies = Vec::with_capacity(cards.len());
    for (id, card) in (state.next_object().get()..).zip(cards) {
        let object = mtg_core::ids::ObjectId(id);
        events.push(Event::CardCopied(Box::new(CardCopy {
            object,
            of: card.reference(),
            owner,
            definition: Arc::new(card.whole_card().clone()),
            outside: false,
        })));
        // A new object: its zone-change counter starts at 0.
        copies.push(Target::Object(ObjectRef {
            id: object,
            counter: 0,
        }));
    }
    Ok(Run::Done {
        events,
        bound: vec![(bind.clone(), copies)],
        snapshots: Vec::new(),
        next: Next::Sibling,
    })
}

/// The copy of a spell that set up the paradigm trigger which resolves, as the trigger keeps it: no card of it lies in exile
/// (CR 608.2h, 707.10).
fn clparad_kept<'a>(cx: &Cx<'a>) -> Option<&'a KeptSpell> {
    let state = cx.scope.state;
    let ability = state.object(cx.resolving.object())?;
    let rules = crate::resolve::rules_of(state, ability)?;
    let waiting = ability.ability()?.delayed()?;
    let delayed = (state.delayed.iter()).find(|delayed| delayed.id() == waiting)?;
    delayed
        .kept()
        .filter(|_| crate::replace::is_paradigm_cast(&rules))
}

/// The card of a paradigm spell for the trigger that copies it: it is copied as it was in exile, also once it has left
/// (CR 608.2h).
fn ce9c_wherever<'a>(cx: &Cx<'a>) -> Option<&'a GameObject> {
    let state = cx.scope.state;
    let ability = state.object(cx.resolving.object())?;
    let rules = crate::resolve::rules_of(state, ability)?;
    ability.ability()?.delayed()?;
    if !crate::replace::is_paradigm_cast(&rules) {
        return None;
    }
    state
        .object(cx.scope.source.id)
        .filter(|card| card.kind() == ObjectKind::Card)
}

/// `Effect::CopyNamedCard`: the card of the name the resolution chose, taken from the cards the game can conjure, is copied into a token card in
/// exile owned by the player `who` names, bound as `CopyCard` binds its copies; a name the game cannot resolve makes no
/// copy, nor does a choice that chose nothing (every name noted), and binds nothing.
pub(super) fn run_named(cx: &Cx<'_>, effect: &Effect) -> Result<Run, ResolveError> {
    let Effect::CopyNamedCard { who, chosen, bind } = effect else {
        return Err(wrong_effect("CopyNamedCard"));
    };
    let state = cx.state();
    let name = match cx.scope.chosen_value(chosen) {
        Some(crate::object::Chosen::Word(name)) => Some(name.as_str()),
        _ => None,
    };
    let owner = cx
        .scope
        .players(who)?
        .into_iter()
        .find(|player| state.is_alive(*player));
    let (Some(owner), Some(definition)) = (owner, name.and_then(|name| state.conjurable.get(name)))
    else {
        return Ok(Run::Done {
            events: Vec::new(),
            bound: vec![(bind.clone(), Vec::new())],
            snapshots: Vec::new(),
            next: Next::Sibling,
        });
    };
    let object = state.next_object();
    let event = Event::CardCopied(Box::new(CardCopy {
        object,
        of: cx.scope.source,
        owner,
        definition: Arc::clone(definition),
        outside: true,
    }));
    Ok(Run::Done {
        events: vec![event],
        bound: vec![(
            bind.clone(),
            vec![Target::Object(ObjectRef {
                id: object,
                counter: 0,
            })],
        )],
        snapshots: Vec::new(),
        next: Next::Sibling,
    })
}

/// `Effect::R6008CopyNoted`: the card with the name noted on the source is copied into a token card in exile owned by the
/// player `who` names, bound as `CopyCard` binds its copies; a source that noted no name makes no copy and binds nothing.
pub(super) fn run_noted(cx: &Cx<'_>, effect: &Effect) -> Result<Run, ResolveError> {
    let Effect::R6008CopyNoted { who, bind } = effect else {
        return Err(wrong_effect("R6008CopyNoted"));
    };
    let state = cx.state();
    let source = cx.scope.source;
    let noted = state
        .object(source.id)
        .filter(|object| object.counter() == source.counter)
        .and_then(|_| crate::r6008_face_down::noted_card(state, source.id));
    let owner = cx
        .scope
        .players(who)?
        .into_iter()
        .find(|player| state.is_alive(*player));
    let (Some(owner), Some(definition)) = (owner, noted) else {
        return Ok(Run::Done {
            events: Vec::new(),
            bound: vec![(bind.clone(), Vec::new())],
            snapshots: Vec::new(),
            next: Next::Sibling,
        });
    };
    let object = state.next_object();
    let event = Event::CardCopied(Box::new(CardCopy {
        object,
        of: source,
        owner,
        definition,
        outside: true,
    }));
    Ok(Run::Done {
        events: vec![event],
        bound: vec![(
            bind.clone(),
            vec![Target::Object(ObjectRef {
                id: object,
                counter: 0,
            })],
        )],
        snapshots: Vec::new(),
        next: Next::Sibling,
    })
}

#[cfg(test)]
mod tests {
    //! Goal: copying makes one token card in exile for each face-up card of exile, a hand or a graveyard the effect names and binds the copies as new objects, passes over what lies elsewhere or face down, and the fold makes a castable copy of the card that ceases to exist when it is anywhere but on the stack.
    use std::sync::Arc;

    use mtg_cards::CardDefinition;
    use mtg_core::card::CardType;
    use mtg_core::ids::{ObjectId, PlayerId};
    use rstest::rstest;

    use super::*;
    use crate::events::ZoneCause;
    use crate::fixtures::{creature, state};
    use crate::fold::apply_event;
    use crate::resolve::{Resolving, Scope};
    use crate::state::GameState;

    const ME: PlayerId = PlayerId(0);

    /// Seat 0 holds a sorcery and controls a creature.
    fn game() -> GameState {
        let sorcery = Arc::new(CardDefinition::new("Veil").with_type(CardType::Sorcery));
        state(
            vec![vec![sorcery], vec![]],
            vec![vec![creature("Source", 1, 1)], vec![]],
        )
    }

    fn sent(game: &mut GameState, to: Zone, cause: ZoneCause) -> ObjectId {
        let card = game.zone(Zone::Hand(ME))[0];
        let event = Event::ZoneChanged {
            object: card,
            from: Zone::Hand(ME),
            to,
            cause,
        };
        apply_event(game, &event).unwrap();
        card
    }

    fn copied(game: &GameState) -> (Vec<Event>, Vec<(String, Vec<Target>)>) {
        copied_in(game, "Exile")
    }

    fn copied_in(game: &GameState, zone: &str) -> (Vec<Event>, Vec<(String, Vec<Target>)>) {
        let source = game.object(game.zone(Zone::Battlefield)[0]).unwrap();
        let resolving = Resolving::begin(source.id());
        let cx = Cx {
            scope: Scope::announcing(game, ME, source.reference()),
            resolving: &resolving,
        };
        let json =
            format!(r#"{{"CopyCard":{{"what":{{"Each":[{{"In":"{zone}"}}]}},"as":"copy"}}}}"#);
        let effect: Effect = serde_json::from_str(&json).unwrap();
        let Run::Done {
            events,
            bound,
            next,
            ..
        } = run(&cx, &effect).unwrap()
        else {
            panic!("copying asks nothing");
        };
        assert_eq!(next, Next::Sibling);
        (events, bound)
    }

    #[rstest]
    #[case::a_face_up_card_in_exile(Zone::Exile, ZoneCause::Exiled, 1)]
    #[case::a_card_face_down_in_exile(Zone::Exile, ZoneCause::Foretold, 0)]
    #[case::a_card_in_a_graveyard(Zone::Graveyard(ME), ZoneCause::Moved, 1)]
    #[case::a_card_in_a_library(Zone::Library(ME), ZoneCause::Moved, 0)]
    fn only_a_face_up_card_outside_the_library_is_copied(
        #[case] to: Zone,
        #[case] cause: ZoneCause,
        #[case] copies: usize,
    ) {
        let mut game = game();
        sent(&mut game, to, cause);
        let zone = match to {
            Zone::Graveyard(_) => "Graveyard",
            Zone::Library(_) => "Library",
            _ => "Exile",
        };
        let (events, bound) = copied_in(&game, zone);
        assert_eq!(events.len(), copies);
        assert_eq!(bound.len(), 1);
        assert_eq!(bound[0].0, "copy");
        assert_eq!(bound[0].1.len(), copies);
    }

    #[test]
    fn a_card_in_a_hand_is_copied() {
        let game = game();
        let (events, bound) = copied_in(&game, "Hand");
        assert_eq!((events.len(), bound[0].1.len()), (1, 1));
    }

    #[test]
    fn the_copy_is_a_castable_token_card_that_ceases_to_exist_elsewhere() {
        let mut game = game();
        let card = sent(&mut game, Zone::Exile, ZoneCause::Exiled);
        let (events, bound) = copied(&game);
        for event in &events {
            apply_event(&mut game, event).unwrap();
        }
        let Some(Target::Object(made)) = bound[0].1.first().copied() else {
            panic!("one copy is bound");
        };
        let copy = game.object(made.id).unwrap();
        assert_eq!(copy.counter(), made.counter);
        assert_eq!(copy.zone(), Zone::Exile);
        assert_eq!(copy.owner(), ME);
        assert!(copy.is_card_copy());
        assert_eq!(copy.card().name, "Veil");
        assert_eq!(
            copy.copied_from(),
            Some(game.object(card).unwrap().reference())
        );
        apply_event(&mut game, &Event::CopyCeased { object: made.id }).unwrap();
        assert!(game.object(made.id).is_none() && game.has_ceased(made.id));
        assert!(game.zone(Zone::Exile).contains(&card));
    }
}
