//! The zone a triggered ability is written to work from when its trigger condition is an event of its own card that
//! can't happen on the battlefield (CR 113.6j): the stack for its own cast ("When you cast this spell, if it was
//! kicked"), the graveyard for its own discard, cycling or mill ("When a spell or ability an opponent controls causes
//! you to discard this card"), and the zone it goes to for a move between two other zones ("is put into your graveyard
//! from your library", "is put into your hand from your graveyard") or from anywhere. The engine runs such a condition
//! where it triggers whatever zone the ability names; the reader and the translator write this one.

use crate::refs::{Pred, ZoneKind};
use crate::trigger::TriggerPattern;

/// The zone an ability whose trigger condition is `pattern` works from when every event of it is one of its own card
/// that can't happen on the battlefield, all in that zone; `None` otherwise.
pub fn r1136j_own_zone(pattern: &TriggerPattern) -> Option<ZoneKind> {
    match pattern {
        TriggerPattern::AnyOf(events) => {
            let mut zones = events.iter().map(r1136j_own_zone);
            let first = zones.next()??;
            zones.all(|zone| zone == Some(first)).then_some(first)
        }
        TriggerPattern::SpellCast { what, .. } if what.0.contains(&Pred::This) => {
            Some(ZoneKind::Stack)
        }
        TriggerPattern::Discarded { what, .. }
        | TriggerPattern::Cycled { what, .. }
        | TriggerPattern::Milled { what, .. }
            if what.0.contains(&Pred::This) =>
        {
            Some(ZoneKind::Graveyard)
        }
        TriggerPattern::ZoneChange {
            what,
            from,
            to: Some(to),
        } if what.0.contains(&Pred::This)
            && *from != Some(ZoneKind::Battlefield)
            && !matches!(to, ZoneKind::Battlefield | ZoneKind::Outside) =>
        {
            Some(*to)
        }
        TriggerPattern::Caused { inner, .. } => r1136j_own_zone(inner),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    //! Goal: an event of the card itself off the battlefield names the zone it triggers in, an `AnyOf` only when all
    //! of its events agree, and an event that can happen on the battlefield names none.
    use super::*;
    use rstest::rstest;

    #[rstest]
    #[case::own_cast(r#"{"SpellCast":{"what":["This"],"by":"You"}}"#, Some(ZoneKind::Stack))]
    #[case::own_kicked_cast(r#"{"SpellCast":{"what":["This","Kicked"]}}"#, Some(ZoneKind::Stack))]
    #[case::own_discard(
        r#"{"Discarded":{"what":["This"],"by":"You"}}"#,
        Some(ZoneKind::Graveyard)
    )]
    #[case::own_discard_an_opponent_causes(
        r#"{"Caused":{"inner":{"Discarded":{"what":["This"],"by":"You"}},"by":"Opponents"}}"#,
        Some(ZoneKind::Graveyard)
    )]
    #[case::own_cycling(
        r#"{"Cycled":{"what":["This"],"by":"You"}}"#,
        Some(ZoneKind::Graveyard)
    )]
    #[case::milled_into_the_graveyard(
        r#"{"ZoneChange":{"what":["This"],"from":"Library","to":"Graveyard"}}"#,
        Some(ZoneKind::Graveyard)
    )]
    #[case::returned_to_hand_from_the_graveyard(
        r#"{"ZoneChange":{"what":["This"],"from":"Graveyard","to":"Hand"}}"#,
        Some(ZoneKind::Hand)
    )]
    #[case::into_a_graveyard_from_anywhere(
        r#"{"ZoneChange":{"what":["This"],"to":"Graveyard"}}"#,
        Some(ZoneKind::Graveyard)
    )]
    #[case::cast_or_cycle(
        r#"{"AnyOf":[{"SpellCast":{"what":["This"]}},{"Cycled":{"what":["This"]}}]}"#,
        None
    )]
    #[case::discarded_or_milled(r#"{"AnyOf":[{"ZoneChange":{"what":["This"],"from":"Hand","to":"Graveyard"}},{"ZoneChange":{"what":["This"],"from":"Library","to":"Graveyard"}}]}"#, Some(ZoneKind::Graveyard))]
    #[case::dies_or_discarded(r#"{"AnyOf":[{"ZoneChange":{"what":["This"],"from":"Battlefield","to":"Graveyard"}},{"Discarded":{"what":["This"]}}]}"#, None)]
    #[case::enters(r#"{"ZoneChange":{"what":["This"],"to":"Battlefield"}}"#, None)]
    #[case::enters_from_the_graveyard(
        r#"{"ZoneChange":{"what":["This"],"from":"Graveyard","to":"Battlefield"}}"#,
        None
    )]
    #[case::dies(
        r#"{"ZoneChange":{"what":["This"],"from":"Battlefield","to":"Graveyard"}}"#,
        None
    )]
    #[case::leaves_the_graveyard(r#"{"ZoneChange":{"what":["This"],"from":"Graveyard"}}"#, None)]
    #[case::another_cards_discard(r#"{"Discarded":{"what":[{"Type":"Creature"}]}}"#, None)]
    #[case::a_spell_you_cast(r#"{"SpellCast":{"by":"You"}}"#, None)]
    fn the_zone_of_an_own_event(#[case] json: &str, #[case] zone: Option<ZoneKind>) {
        let pattern: TriggerPattern =
            serde_json::from_str(json).unwrap_or_else(|error| panic!("{json}: {error}"));
        assert_eq!(r1136j_own_zone(&pattern), zone, "{json}");
    }
}
