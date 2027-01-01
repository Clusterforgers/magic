//! An ability that triggers as a card leaves a graveyard looks back in time (CR 603.10a): a permanent that comes onto the
//! battlefield with the same events was not there before them and does not see the cards leave, itself among them.

use std::borrow::Cow;

use mtg_cards::refs::ZoneKind;
use mtg_cards::trigger::TriggerPattern;
use mtg_core::ids::ObjectId;

use crate::events::Event;
use crate::zones::Zone;

/// The permanents that came onto the battlefield with `events`, when a card leaves a graveyard among them.
pub(super) fn arrived(events: &[Event]) -> Vec<ObjectId> {
    let from_graveyard = |event: &Event| {
        matches!(
            event,
            Event::ZoneChanged {
                from: Zone::Graveyard(_),
                ..
            }
        )
    };
    if !events.iter().any(from_graveyard) {
        return Vec::new();
    }
    let entered = events.iter().filter_map(|event| match event {
        Event::ZoneChanged {
            object,
            to: Zone::Battlefield,
            ..
        } => Some(*object),
        _ => None,
    });
    entered.collect()
}

/// The part of `when` that the object `source` in `zone` may trigger on: for one of the permanents that `arrived`,
/// without what looks back at a graveyard.
pub(super) fn kept<'a>(
    when: Cow<'a, TriggerPattern>,
    zone: ZoneKind,
    source: ObjectId,
    arrived: &[ObjectId],
) -> Option<Cow<'a, TriggerPattern>> {
    if !zone.is_battlefield() || !arrived.contains(&source) {
        return Some(when);
    }
    of_an_arrival(&when).map(|kept| Cow::Owned(kept.into_owned()))
}

/// The trigger condition `when` for a permanent that came with the events: without the events that look back at a
/// graveyard. What enters from a graveyard is seen as it is on the battlefield, so that condition stays.
fn of_an_arrival(when: &TriggerPattern) -> Option<Cow<'_, TriggerPattern>> {
    match when {
        TriggerPattern::ZoneChange {
            from: Some(ZoneKind::Graveyard),
            to,
            ..
        } if *to != Some(ZoneKind::Battlefield) => None,
        TriggerPattern::Batch(inner) => match of_an_arrival(inner)? {
            Cow::Borrowed(_) => Some(Cow::Borrowed(when)),
            Cow::Owned(inner) => Some(Cow::Owned(TriggerPattern::Batch(Box::new(inner)))),
        },
        TriggerPattern::AnyOf(events) => {
            let kept: Vec<Cow<'_, TriggerPattern>> =
                events.iter().filter_map(of_an_arrival).collect();
            let whole = kept.len() == events.len()
                && kept.iter().all(|event| matches!(event, Cow::Borrowed(_)));
            match kept.len() {
                0 => None,
                _ if whole => Some(Cow::Borrowed(when)),
                _ => Some(Cow::Owned(TriggerPattern::AnyOf(
                    kept.into_iter().map(Cow::into_owned).collect(),
                ))),
            }
        }
        _ => Some(Cow::Borrowed(when)),
    }
}

#[cfg(test)]
mod tests {
    //! Goal: a permanent that arrives with the events keeps every condition but the ones that look back at a graveyard,
    //! alone, in a batch and among others, and arrivals count only while a card leaves a graveyard.
    use mtg_core::ids::PlayerId;
    use rstest::rstest;

    use super::*;
    use crate::events::ZoneCause;

    const LEFT: &str = r#"{"ZoneChange":{"what":[],"from":"Graveyard"}}"#;
    const EXILED: &str = r#"{"ZoneChange":{"what":[],"from":"Graveyard","to":"Exile"}}"#;
    const RETURNED: &str = r#"{"ZoneChange":{"what":[],"from":"Graveyard","to":"Battlefield"}}"#;
    const ENTERED: &str = r#"{"ZoneChange":{"what":[],"to":"Battlefield"}}"#;
    const DIED: &str = r#"{"ZoneChange":{"what":[],"from":"Battlefield","to":"Graveyard"}}"#;

    fn any(events: &[&str]) -> String {
        format!(r#"{{"AnyOf":[{}]}}"#, events.join(","))
    }

    fn batch(inner: &str) -> String {
        format!(r#"{{"Batch":{inner}}}"#)
    }

    #[rstest]
    #[case::a_card_left(LEFT.to_owned(), None)]
    #[case::cards_left(batch(LEFT), None)]
    #[case::a_card_exiled(EXILED.to_owned(), None)]
    #[case::one_that_returned(RETURNED.to_owned(), Some(RETURNED.to_owned()))]
    #[case::one_that_entered(batch(ENTERED), Some(batch(ENTERED)))]
    #[case::left_or_died(any(&[LEFT, DIED]), Some(any(&[DIED])))]
    #[case::left_or_exiled(any(&[LEFT, EXILED]), None)]
    #[case::in_a_batch(batch(&any(&[EXILED, ENTERED])), Some(batch(&any(&[ENTERED]))))]
    fn an_arrival_does_not_look_back_at_a_graveyard(
        #[case] when: String,
        #[case] kept: Option<String>,
    ) {
        let read = |json: &str| serde_json::from_str::<TriggerPattern>(json).unwrap();
        let when = read(&when);
        assert_eq!(
            of_an_arrival(&when).map(Cow::into_owned),
            kept.as_deref().map(read)
        );
    }

    #[rstest]
    #[case::from_a_graveyard(Zone::Graveyard(PlayerId::from_index(0)), 1)]
    #[case::from_a_hand(Zone::Hand(PlayerId::from_index(0)), 0)]
    fn arrivals_count_while_a_card_leaves_a_graveyard(#[case] from: Zone, #[case] count: usize) {
        let events = [Event::ZoneChanged {
            object: ObjectId(1),
            from,
            to: Zone::Battlefield,
            cause: ZoneCause::Moved,
        }];
        assert_eq!(arrived(&events).len(), count);
    }
}
