//! A trigger condition about the ability's own card that can't trigger from the battlefield functions in every zone it
//! can trigger from, whatever zone the ability's `from` names (CR 113.6j); the other conditions of the same ability keep
//! that zone. The zones are those the card is in when the engine judges the event: the stack for its own cast, the
//! graveyard (or exile, CR 702.35a, and a Leyline's replacement) for its own discard, cycling or mill, the zone it went
//! to for a move between two other zones, and for "is put into a graveyard from anywhere" the graveyard and the
//! battlefield, whose own death the battlefield looks back at (CR 603.6c, 603.10a).

use std::borrow::Cow;

use mtg_cards::refs::{Pred, Selector, ZoneKind};
use mtg_cards::trigger::TriggerPattern;

/// Where a discarded, cycled or milled card can be after the event.
const DISCARDED: &[ZoneKind] = &[ZoneKind::Graveyard, ZoneKind::Exile];

/// Whether the selector is the ability's own card, with or without a quality.
fn own(what: &Selector) -> bool {
    what.0.contains(&Pred::This)
}

/// The zones a move of the card itself into `to` is judged in: there, and for a move from anywhere also on the
/// battlefield, which looks back at the card's own departure.
fn into(to: ZoneKind, anywhere: bool) -> &'static [ZoneKind] {
    use ZoneKind::{Battlefield, Command, Exile, Graveyard, Hand, Library, Outside, Stack};
    match (to, anywhere) {
        (Graveyard, true) => &[Graveyard, Battlefield],
        (Graveyard, false) => &[Graveyard],
        (Hand, true) => &[Hand, Battlefield],
        (Hand, false) => &[Hand],
        (Library, true) => &[Library, Battlefield],
        (Library, false) => &[Library],
        (Exile, true) => &[Exile, Battlefield],
        (Exile, false) => &[Exile],
        (Command, true) => &[Command, Battlefield],
        (Command, false) => &[Command],
        (Stack, _) => &[Stack],
        (Battlefield | Outside, _) => &[],
    }
}

/// The zones `pattern` functions in when it is an event of the ability's own card that can't happen on the
/// battlefield; `None` for every other condition, which works from the ability's `from`.
pub(crate) fn r1136j_own_zones(pattern: &TriggerPattern) -> Option<&'static [ZoneKind]> {
    match pattern {
        TriggerPattern::SpellCast { what, .. } if own(what) => Some(&[ZoneKind::Stack]),
        TriggerPattern::Discarded { what, .. }
        | TriggerPattern::Cycled { what, .. }
        | TriggerPattern::Milled { what, .. }
            if own(what) =>
        {
            Some(DISCARDED)
        }
        TriggerPattern::ZoneChange { what, from, to } if own(what) => match (from, to) {
            (Some(ZoneKind::Battlefield), _) | (_, Some(ZoneKind::Battlefield) | None) => None,
            (from, Some(to)) => Some(into(*to, from.is_none())).filter(|zones| !zones.is_empty()),
        },
        TriggerPattern::Caused { inner, .. } => r1136j_own_zones(inner),
        _ => None,
    }
}

/// Whether the trigger condition `when` of an ability that works from `from` functions in `zone`: it does, or one of
/// the events of an `AnyOf`, nested ones too, does.
pub(crate) fn r1136j_triggers_in(when: &TriggerPattern, from: ZoneKind, zone: ZoneKind) -> bool {
    match when {
        TriggerPattern::AnyOf(events) => events
            .iter()
            .any(|event| r1136j_triggers_in(event, from, zone)),
        other => r1136j_own_zones(other).map_or(from == zone, |zones| zones.contains(&zone)),
    }
}

/// Whether the trigger condition functions in a zone other than the battlefield.
pub(crate) fn r1136j_triggers_elsewhere(when: &TriggerPattern, from: ZoneKind) -> bool {
    match when {
        TriggerPattern::AnyOf(events) => events
            .iter()
            .any(|event| r1136j_triggers_elsewhere(event, from)),
        other => r1136j_own_zones(other).map_or(!from.is_battlefield(), |zones| {
            zones.iter().any(|zone| !zone.is_battlefield())
        }),
    }
}

/// The trigger condition as it functions in `zone`: the whole of it, or the events of an `AnyOf` that function there
/// ("When you cast this spell and whenever it attacks": the cast on the stack, the attack on the battlefield).
pub(crate) fn r1136j_working(
    when: &TriggerPattern,
    from: ZoneKind,
    zone: ZoneKind,
) -> Option<Cow<'_, TriggerPattern>> {
    let TriggerPattern::AnyOf(events) = when else {
        return r1136j_triggers_in(when, from, zone).then_some(Cow::Borrowed(when));
    };
    let here: Vec<Cow<'_, TriggerPattern>> = events
        .iter()
        .filter_map(|event| r1136j_working(event, from, zone))
        .collect();
    let whole =
        here.len() == events.len() && here.iter().all(|event| matches!(event, Cow::Borrowed(_)));
    match here.len() {
        0 => None,
        _ if whole => Some(Cow::Borrowed(when)),
        1 => here.into_iter().next(),
        _ => Some(Cow::Owned(TriggerPattern::AnyOf(
            here.into_iter().map(Cow::into_owned).collect(),
        ))),
    }
}

#[cfg(test)]
mod tests {
    //! Goal: each event of the card itself that can't happen on the battlefield functions in the zones it can trigger
    //! from whatever `from` names, an `AnyOf` keeps only its events of the zone (nested ones too), and every other condition (an
    //! enters, a death, a leaves-the-battlefield, another card's discard) works from `from` alone.
    use super::*;
    use ZoneKind::{Battlefield, Exile, Graveyard, Hand, Library, Stack};
    use rstest::rstest;

    fn pattern(json: &str) -> TriggerPattern {
        serde_json::from_str(json).unwrap_or_else(|error| panic!("{json}: {error}"))
    }

    const OPPONENT_DISCARDS_IT: &str =
        r#"{"Caused":{"inner":{"Discarded":{"what":["This"],"by":"You"}},"by":"Opponents"}}"#;

    #[rstest]
    #[case::own_cast(r#"{"SpellCast":{"what":["This"]}}"#, &[Stack])]
    #[case::own_kicked_cast(r#"{"SpellCast":{"what":["This","Kicked"]}}"#, &[Stack])]
    #[case::own_cast_from_hand(r#"{"SpellCast":{"what":["This",{"WasCast":{"by":"You","from":"Hand"}},{"OwnedBy":"You"}],"by":"You"}}"#, &[Stack])]
    #[case::own_discard(r#"{"Discarded":{"what":["This"]}}"#, &[Graveyard, Exile])]
    #[case::own_discard_an_opponent_causes(OPPONENT_DISCARDS_IT, &[Graveyard, Exile])]
    #[case::own_cycling(r#"{"Cycled":{"what":["This"],"by":"You"}}"#, &[Graveyard, Exile])]
    #[case::own_mill(r#"{"Milled":{"what":["This"]}}"#, &[Graveyard, Exile])]
    #[case::milled_into_the_graveyard(r#"{"ZoneChange":{"what":["This"],"from":"Library","to":"Graveyard"}}"#, &[Graveyard])]
    #[case::returned_to_hand_from_the_graveyard(r#"{"ZoneChange":{"what":["This"],"from":"Graveyard","to":"Hand"}}"#, &[Hand])]
    #[case::into_a_graveyard_from_anywhere(r#"{"ZoneChange":{"what":["This"],"to":"Graveyard"}}"#, &[Graveyard, Battlefield])]
    #[case::into_a_library_from_anywhere(r#"{"ZoneChange":{"what":["This"],"to":"Library"}}"#, &[Library, Battlefield])]
    fn an_own_event_off_the_battlefield_functions_where_it_triggers(
        #[case] json: &str,
        #[case] zones: &[ZoneKind],
        #[values(Battlefield, Hand, Graveyard, Stack)] from: ZoneKind,
    ) {
        let when = pattern(json);
        assert_eq!(r1136j_own_zones(&when), Some(zones));
        // The zone a rule is written to work from is the first of them.
        assert_eq!(
            mtg_cards::r1136j_own_zone::r1136j_own_zone(&when),
            zones.first().copied()
        );
        for zone in [Battlefield, Hand, Library, Graveyard, Stack, Exile] {
            assert_eq!(
                r1136j_triggers_in(&when, from, zone),
                zones.contains(&zone),
                "{json} from {from:?} in {zone:?}"
            );
        }
        assert!(r1136j_triggers_elsewhere(&when, from));
    }

    #[rstest]
    #[case::enters(r#"{"ZoneChange":{"what":["This"],"to":"Battlefield"}}"#)]
    #[case::enters_from_the_graveyard(
        r#"{"ZoneChange":{"what":["This"],"from":"Graveyard","to":"Battlefield"}}"#
    )]
    #[case::dies(r#"{"ZoneChange":{"what":["This"],"from":"Battlefield","to":"Graveyard"}}"#)]
    #[case::leaves_the_battlefield(r#"{"ZoneChange":{"what":["This"],"from":"Battlefield"}}"#)]
    #[case::another_cards_discard(r#"{"Discarded":{"what":[{"Type":"Creature"}]}}"#)]
    #[case::any_discard_an_opponent_causes(
        r#"{"Caused":{"inner":{"Discarded":{"by":"You"}},"by":"Opponents"}}"#
    )]
    #[case::another_spell(r#"{"SpellCast":{"what":["Other"],"by":"You"}}"#)]
    #[case::this_or_another_enters(
        r#"{"ZoneChange":{"what":[{"AnyOf":["This","Other"]}],"to":"Battlefield"}}"#
    )]
    #[case::attacks(r#"{"Attacks":{"what":["This"]}}"#)]
    fn every_other_condition_works_from_its_zone(
        #[case] json: &str,
        #[values(Battlefield, Graveyard, Exile)] from: ZoneKind,
    ) {
        let when = pattern(json);
        assert_eq!(r1136j_own_zones(&when), None);
        for zone in [Battlefield, Hand, Graveyard, Stack, Exile] {
            assert_eq!(r1136j_triggers_in(&when, from, zone), zone == from);
        }
        assert_eq!(
            r1136j_triggers_elsewhere(&when, from),
            !from.is_battlefield()
        );
    }

    #[rstest]
    #[case::cast_or_attacks_on_the_stack(
        r#"{"AnyOf":[{"SpellCast":{"what":["This"]}},{"Attacks":{"what":["This"]}}]}"#,
        Stack,
        Some(r#"{"SpellCast":{"what":["This"]}}"#)
    )]
    #[case::cast_or_attacks_on_the_battlefield(
        r#"{"AnyOf":[{"SpellCast":{"what":["This"]}},{"Attacks":{"what":["This"]}}]}"#,
        Battlefield,
        Some(r#"{"Attacks":{"what":["This"]}}"#)
    )]
    #[case::cast_or_cycle_in_the_graveyard(
        r#"{"AnyOf":[{"SpellCast":{"what":["This"]}},{"Cycled":{"what":["This"]}}]}"#,
        Graveyard,
        Some(r#"{"Cycled":{"what":["This"]}}"#)
    )]
    #[case::dies_or_discarded_in_the_graveyard(r#"{"AnyOf":[{"ZoneChange":{"what":["This"],"from":"Battlefield","to":"Graveyard"}},{"Discarded":{"what":["This"]}}]}"#, Graveyard, Some(r#"{"Discarded":{"what":["This"]}}"#))]
    #[case::dies_or_milled_or_discarded(r#"{"AnyOf":[{"ZoneChange":{"what":["This"],"from":"Battlefield","to":"Graveyard"}},{"ZoneChange":{"what":["This"],"from":"Hand","to":"Graveyard"}},{"ZoneChange":{"what":["This"],"from":"Library","to":"Graveyard"}}]}"#, Graveyard, Some(r#"{"AnyOf":[{"ZoneChange":{"what":["This"],"from":"Hand","to":"Graveyard"}},{"ZoneChange":{"what":["This"],"from":"Library","to":"Graveyard"}}]}"#))]
    #[case::dies_or_put_into_the_graveyard_from_hand_or_library_in_the_graveyard(r#"{"AnyOf":[{"ZoneChange":{"what":["This"],"from":"Battlefield","to":"Graveyard"}},{"AnyOf":[{"ZoneChange":{"what":["This"],"from":"Hand","to":"Graveyard"}},{"ZoneChange":{"what":["This"],"from":"Library","to":"Graveyard"}}]}]}"#, Graveyard, Some(r#"{"AnyOf":[{"ZoneChange":{"what":["This"],"from":"Hand","to":"Graveyard"}},{"ZoneChange":{"what":["This"],"from":"Library","to":"Graveyard"}}]}"#))]
    #[case::dies_or_put_into_the_graveyard_from_hand_or_library_on_the_battlefield(r#"{"AnyOf":[{"ZoneChange":{"what":["This"],"from":"Battlefield","to":"Graveyard"}},{"AnyOf":[{"ZoneChange":{"what":["This"],"from":"Hand","to":"Graveyard"}},{"ZoneChange":{"what":["This"],"from":"Library","to":"Graveyard"}}]}]}"#, Battlefield, Some(r#"{"ZoneChange":{"what":["This"],"from":"Battlefield","to":"Graveyard"}}"#))]
    #[case::cast_or_nested_cycle_or_attacks_in_the_graveyard(r#"{"AnyOf":[{"SpellCast":{"what":["This"]}},{"AnyOf":[{"Cycled":{"what":["This"]}},{"Attacks":{"what":["This"]}}]}]}"#, Graveyard, Some(r#"{"Cycled":{"what":["This"]}}"#))]
    #[case::cast_or_attacks_in_hand(
        r#"{"AnyOf":[{"SpellCast":{"what":["This"]}},{"Attacks":{"what":["This"]}}]}"#,
        Hand,
        None
    )]
    fn an_any_of_keeps_its_events_of_the_zone(
        #[case] json: &str,
        #[case] zone: ZoneKind,
        #[case] kept: Option<&str>,
    ) {
        let when = pattern(json);
        let working = r1136j_working(&when, Battlefield, zone).map(Cow::into_owned);
        assert_eq!(working, kept.map(pattern));
    }
}
