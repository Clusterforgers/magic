//! "When the last time counter is removed": there is one last counter, however many were removed at once with it, so the
//! ability triggers once, where "whenever a time counter is removed" triggers for each (CR 603.2c, 702.62a, 702.63a).

use mtg_cards::refs::Ref;
use mtg_cards::trigger::TriggerPattern;
use mtg_cards::value::{Amount, Cmp, Condition, CounterKind};

use super::Cause;

/// The causes of a trigger: only the first when it waits for the last counter, however many are removed together.
pub(super) fn one_for_the_last(
    mut causes: Vec<Cause>,
    when: &TriggerPattern,
    condition: Option<&Condition>,
) -> Vec<Cause> {
    if waits_for_the_last(when, condition) {
        causes.truncate(1);
    }
    causes
}

/// Whether the trigger waits for the last counter of its kind: a removal checked against none being left.
fn waits_for_the_last(when: &TriggerPattern, condition: Option<&Condition>) -> bool {
    match when {
        TriggerPattern::Caused { inner, .. } => waits_for_the_last(inner, condition),
        TriggerPattern::CountersRemoved {
            counter: Some(kind),
            ..
        } => condition.is_some_and(|condition| none_left(condition, kind)),
        _ => false,
    }
}

/// Whether the condition asks for no counter of the kind on the source.
fn none_left(condition: &Condition, kind: &CounterKind) -> bool {
    match condition {
        Condition::AtTrigger(inner) => none_left(inner, kind),
        Condition::All(all) => all.iter().any(|each| none_left(each, kind)),
        Condition::Compare { left, op, right } => {
            *op == Cmp::Eq
                && *right == Amount::Fixed(0)
                && matches!(left, Amount::Counters { on: Ref::This, counter } if counter == kind)
        }
        _ => false,
    }
}

#[cfg(test)]
mod tests {
    //! Goal: a removal checked against no counter of the removed kind being left waits for the last one; a removal alone, of another kind, or checked otherwise does not.
    use rstest::rstest;

    use super::*;

    const REMOVED: &str = r#"{"CountersRemoved":{"what":["This"],"counter":{"Other":"time"}}}"#;

    fn left(kind: &str, op: &str, number: i32) -> String {
        format!(
            r#"{{"Compare":{{"left":{{"Counters":{{"on":"This","counter":{{"Other":"{kind}"}}}}}},"op":"{op}","right":{number}}}}}"#
        )
    }

    #[rstest]
    #[case::the_last(REMOVED.to_owned(), Some(left("time", "Eq", 0)), true)]
    #[case::checked_as_it_triggers(REMOVED.to_owned(), Some(format!(r#"{{"AtTrigger":{}}}"#, left("time", "Eq", 0))), true)]
    #[case::and_something_else(REMOVED.to_owned(), Some(format!(r#"{{"All":["YourTurn",{}]}}"#, left("time", "Eq", 0))), true)]
    #[case::by_a_player(format!(r#"{{"Caused":{{"inner":{REMOVED},"by":"You"}}}}"#), Some(left("time", "Eq", 0)), true)]
    #[case::each(REMOVED.to_owned(), None, false)]
    #[case::another_kind(REMOVED.to_owned(), Some(left("ore", "Eq", 0)), false)]
    #[case::some_left(REMOVED.to_owned(), Some(left("time", "Ge", 1)), false)]
    fn the_last_counter_is_one(
        #[case] when: String,
        #[case] condition: Option<String>,
        #[case] last: bool,
    ) {
        let when: TriggerPattern = serde_json::from_str(&when).unwrap();
        let condition: Option<Condition> =
            condition.map(|condition| serde_json::from_str(&condition).unwrap());
        assert_eq!(waits_for_the_last(&when, condition.as_ref()), last);
    }
}
