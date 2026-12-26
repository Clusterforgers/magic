//! Goal: a target that is a permanent or a suspended card reads back in each kind of ability, and another zone, group,
//! number or counter in the clause or in the data is refused.
use rstest::rstest;

use super::*;

#[rstest]
#[case::any_permanent(
    r#"{"Spell":{"targets":[{"what":{"Either":[{"Object":[]},{"Object":[{"In":"Exile"},"Suspended"]}]}}],"effects":[{"RemoveCounters":{"from":{"Target":0},"counter":{"Other":"time"},"count":2}}]}}"#,
    "Remove two time counters from target permanent or suspended card.",
    &[("permanent or", "creature or"), ("two time", "three time"), (" or suspended card", ""), ("suspended card", "exiled card"), ("target permanent", "target permanent with a time counter on it")],
    &[(r#""Object":[]"#, r#""Object":[{"In":"Graveyard"}]"#), (r#"{"In":"Exile"},"#, ""), (r#","Suspended""#, ""), (r#""Suspended""#, r#""Suspended",{"OwnedBy":"You"}"#), (r#""time""#, r#""fade""#)],
)]
#[case::one_that_has_a_counter(
    r#"{"Spell":{"targets":[{"what":{"Either":[{"Object":[{"HasCounter":{"Other":"time"}}]},{"Object":["Suspended",{"In":"Exile"}]}]}}],"effects":[{"PutCounters":{"on":{"Target":0},"counter":{"Other":"time"},"count":2}}]}}"#,
    "Put two time counters on target permanent with a time counter on it or suspended card.",
    &[(" with a time counter on it", ""), ("Put two", "Put a"), ("or suspended", "and suspended"), ("target permanent", "up to one target permanent")],
    &[(r#"{"HasCounter":{"Other":"time"}}"#, ""), (r#""In":"Exile""#, r#""In":"Hand""#)],
)]
#[case::the_modes_of_a_trigger(
    r#"{"Triggered":{"when":{"ZoneChange":{"what":["This"],"to":"Battlefield"}},"effects":[{"Modal":{"modes":[{"targets":[{"what":{"Either":[{"Object":[]},{"Object":[{"In":"Exile"},"Suspended"]}]}}],"effects":[{"RemoveCounters":{"from":{"Target":0},"counter":{"Other":"time"},"count":2}}]},{"targets":[{"what":{"Either":[{"Object":[{"HasCounter":{"Other":"time"}}]},{"Object":[{"In":"Exile"},"Suspended"]}]}}],"effects":[{"PutCounters":{"on":{"Target":0},"counter":{"Other":"time"},"count":2}}]}]}}]}}"#,
    "When ~ enters, choose one —\n• Remove two time counters from target permanent or suspended card.\n• Put two time counters on target permanent with a time counter on it or suspended card.",
    &[("choose one —", "choose one or both —"), ("permanent or", "artifact or")],
    &[(r#""Object":[]"#, r#""Object":[{"Type":"Creature"}]"#)],
)]
fn clread18_a_permanent_or_a_suspended_card(
    #[case] data: &str,
    #[case] clause: &str,
    #[case] clauses: &[(&str, &str)],
    #[case] others: &[(&str, &str)],
) {
    let ability = |data: &str| serde_json::from_str::<Ability>(data).unwrap();
    assert!(clx_says(&ability(data), clause), "refused: {clause}");
    for (from, to) in clauses {
        let near = clause.replacen(from, to, 1);
        assert_ne!(near, clause, "{from} is not in the clause");
        assert!(!clx_says(&ability(data), &near), "accepted: {near}");
    }
    for (from, to) in others {
        let near = data.replacen(from, to, 1);
        assert_ne!(near, data, "{from} is not in the data");
        if let Ok(near) = serde_json::from_str::<Ability>(&near) {
            assert!(!clx_says(&near, clause), "accepted: {near:?}");
        }
    }
}
