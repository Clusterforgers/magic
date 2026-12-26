//! What enters with its back face up because it is night: a permanent with daybound enters transformed (CR 702.145b),
//! after what it enters as a copy of is known (CR 616.1c, 616.1d). A spell whose back face is no permanent's goes to the
//! graveyard instead, and a card like that from elsewhere stays where it is (CR 701.27j, 712.11b).

use mtg_cards::keyword::Keyword;
use mtg_core::ids::ObjectId;

use super::{Item, entering, enters_face_down};
use crate::ability_reader::printed_rules;
use crate::choose::Target;
use crate::copies::BecameCopy;
use crate::day_night::{DayNight, can_turn_over};
use crate::events::{Event, ZoneCause};
use crate::fold::apply_event;
use crate::keywords::has_keyword;
use crate::state::GameState;
use crate::zones::Zone;

/// The batch with the permanents that have daybound turned to their night face, and the ones this turned.
pub(super) fn turned(state: &GameState, proposed: Vec<Event>) -> (Vec<Event>, Vec<ObjectId>) {
    if state.day_night() != Some(DayNight::Night) {
        return (proposed, Vec::new());
    }
    let mut turned = Vec::new();
    let mut events = Vec::with_capacity(proposed.len());
    for mut event in proposed.clone() {
        if let Event::TokenCreated(token) = &mut event {
            token.back_up |= token.definition.turns_over() && daybound(token.definition.face(0));
        }
        let night = entering(state, &event)
            .map(|(object, _)| object)
            .filter(|object| {
                !turned_in(&proposed, *object)
                    && !enters_face_down(&Item::One(event.clone()))
                    && enters_daybound(state, &event, *object)
            });
        events.push(event);
        if let Some(object) = night {
            turned.push(object);
            events.push(night_face(object));
        }
    }
    (events, turned)
}

/// The batch the replacement effects left, where a permanent that enters as a copy has the face up that suits what it is
/// a copy of; `turned` are those `turned` turned over for what they were without the copy.
pub(super) fn copies_turned(
    state: &GameState,
    mut events: Vec<Event>,
    turned: &[ObjectId],
) -> Vec<Event> {
    if state.day_night() != Some(DayNight::Night) {
        return events;
    }
    let copies: Vec<BecameCopy> = events
        .iter()
        .filter_map(|event| match event {
            Event::BecameCopy(copy)
                if events.iter().any(|other| {
                    entering(state, other).is_some_and(|(object, _)| object == copy.object)
                }) =>
            {
                Some(copy.clone())
            }
            _ => None,
        })
        .collect();
    for copy in copies {
        let object = copy.object;
        if !daybound(copy.definition.face(0)) {
            if turned.contains(&object) {
                events.retain(|event| *event != night_face(object));
            }
            continue;
        }
        let Some(card) = state.object(object).filter(|card| card.turns_over()) else {
            continue;
        };
        if !can_turn_over(card) {
            events = kept_out(state, events, object);
        } else if !turned_in(&events, object)
            && let Some(at) = events
                .iter()
                .position(|event| matches!(event, Event::BecameCopy(copy) if copy.object == object))
        {
            events.insert(at + 1, night_face(object));
        }
    }
    events
}

/// The event that turns the card `object`, which enters, to its night face.
const fn night_face(object: ObjectId) -> Event {
    Event::Transformed {
        object,
        face: Some(1),
    }
}

/// Whether a batch already says which face of `object` is up.
fn turned_in(events: &[Event], object: ObjectId) -> bool {
    events
        .iter()
        .any(|event| matches!(event, Event::Transformed { object: named, .. } if *named == object))
}

/// Whether a face prints daybound.
fn daybound(face: &mtg_cards::CardDefinition) -> bool {
    printed_rules(face).any(|rules| {
        matches!(
            &**rules,
            mtg_cards::ability::Ability::Keyword(Keyword::Daybound)
        )
    })
}

/// Whether the double-faced card that enters by `event` has daybound on the battlefield, front face up (CR 614.12).
fn enters_daybound(state: &GameState, event: &Event, object: ObjectId) -> bool {
    let Some(card) = state.object(object) else {
        return false;
    };
    if !can_turn_over(card) || !daybound(card.card()) {
        return false;
    }
    let mut after = state.clone();
    apply_event(&mut after, event).is_ok() && has_keyword(&after, object, &Keyword::Daybound)
}

/// The batch without the entering of `object` and all that is said of the permanent: a spell is put into its owner's
/// graveyard, a card in another zone stays there.
fn kept_out(state: &GameState, events: Vec<Event>, object: ObjectId) -> Vec<Event> {
    let on = |target: &Target| matches!(target, Target::Object(named) if named.id == object);
    let mut kept = Vec::with_capacity(events.len());
    for event in events {
        if entering(state, &event).is_some_and(|(entered, _)| entered == object) {
            if let Some(spell) = state
                .object(object)
                .filter(|card| card.zone() == Zone::Stack)
            {
                kept.push(Event::ZoneChanged {
                    object,
                    from: Zone::Stack,
                    to: Zone::Graveyard(spell.owner()),
                    cause: ZoneCause::Moved,
                });
            }
            continue;
        }
        let gone = match &event {
            Event::Entered { object: named, .. }
            | Event::Transformed { object: named, .. }
            | Event::Attached { object: named, .. }
            | Event::AttachedToPlayer { object: named, .. } => *named == object,
            Event::BecameCopy(copy) => copy.object == object,
            Event::CountersChanged(changed) => on(&changed.on),
            _ => false,
        };
        if !gone {
            kept.push(event);
        }
    }
    kept
}
