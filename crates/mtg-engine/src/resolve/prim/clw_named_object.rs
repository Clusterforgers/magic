//! A delayed trigger on an event of one object its spell or ability named waits for that object, whatever it has become by
//! then: "when target creature is put into your graveyard this turn" follows a creature that is only a land by now
//! (CR 603.7c). The word before the name says what was chosen, not what is asked later.

use mtg_cards::refs::{Pred, Ref, Selector};
use mtg_cards::trigger::TriggerPattern;

/// `when` with what it says of the types of an object it names left out.
pub(super) fn of(when: &TriggerPattern) -> TriggerPattern {
    let mut when = when.clone();
    untyped(&mut when);
    when
}

fn untyped(when: &mut TriggerPattern) {
    match when {
        TriggerPattern::Batch(inner) => untyped(inner),
        TriggerPattern::AnyOf(events) => events.iter_mut().for_each(untyped),
        TriggerPattern::ZoneChange { what, .. } => follow(what),
        TriggerPattern::DealsDamage { source, .. } => follow(source),
        _ => {}
    }
}

fn follow(what: &mut Selector) {
    let named = |pred: &Pred| matches!(pred, Pred::Is(Ref::Target(_) | Ref::Bound(_)));
    if what.0.iter().any(named) {
        what.0.retain(|pred| !matches!(pred, Pred::Type(_)));
    }
}

#[cfg(test)]
mod tests {
    //! Goal: a delayed trigger asks no type of the object it names, and every other word of it stays.

    use super::*;
    use rstest::rstest;

    #[rstest]
    #[case::a_target(
        r#"[{"Type":"Creature"},{"Is":{"Target":0}},{"OwnedBy":"You"}]"#,
        r#"[{"Is":{"Target":0}},{"OwnedBy":"You"}]"#
    )]
    #[case::a_bound_one(
        r#"[{"Type":"Creature"},{"Is":{"Bound":"dealt"}}]"#,
        r#"[{"Is":{"Bound":"dealt"}}]"#
    )]
    #[case::any_creature(
        r#"[{"Type":"Creature"},{"ControlledBy":"You"}]"#,
        r#"[{"Type":"Creature"},{"ControlledBy":"You"}]"#
    )]
    #[case::damaged_by_it(
        r#"[{"Type":"Creature"},{"DamagedBy":{"Target":0}}]"#,
        r#"[{"Type":"Creature"},{"DamagedBy":{"Target":0}}]"#
    )]
    fn types_are_asked_of_unnamed_objects_only(#[case] written: &str, #[case] asked: &str) {
        for shape in [
            r#"{"ZoneChange":{"what":@,"from":"Battlefield","to":"Graveyard"}}"#,
            r#"{"Batch":{"DealsDamage":{"source":@}}}"#,
            r#"{"AnyOf":[{"DealsDamage":{"source":@,"combat":true}}]}"#,
        ] {
            let read = |what: &str| -> TriggerPattern {
                serde_json::from_str(&shape.replace('@', what)).unwrap()
            };
            assert_eq!(of(&read(written)), read(asked));
        }
    }
}
