//! Goal: a permanent that enters with counters as many as something counted in the game reads back as the printed clause ("for each", "a number of ... equal to"), and a clause with another count or factor does not.
use super::*;

/// Whether some wording the checker accepts for the rules is the clause.
fn written(json: &str, clause: &str) -> bool {
    written_variants(&ability(json))
        .iter()
        .any(|wording| same_text(wording, clause))
}

/// The card entering with +1/+1 counters as many as the count.
fn enters(count: &str) -> String {
    format!(
        r#"{{"Replacement":{{"when":{{"Enters":{{"what":["This"]}}}},"by":{{"WithCounters":{{"counter":"+1/+1","count":{count}}}}}}}}}"#
    )
}

const DIED: &str =
    r#"{"Tally":{"event":"Died","who":"EachPlayer","filter":[{"Type":"Creature"}]}}"#;
const MANA: &str = r#"{"ManaSpent":{"of":null}}"#;

#[rstest]
#[case::died(DIED.to_owned(), "~ enters with a +1/+1 counter on it for each creature that died this turn.")]
#[case::died_equal(DIED.to_owned(), "~ enters with a number of +1/+1 counters on it equal to the number of creatures that died this turn.")]
#[case::mana_equal(MANA.to_owned(), "~ enters with a number of +1/+1 counters on it equal to the amount of mana spent to cast it.")]
#[case::mana_each(MANA.to_owned(), "~ enters with a +1/+1 counter on it for each mana spent to cast it.")]
#[case::convoked(r#"{"Times":{"by":2,"of":{"CountOf":{"of":"Convoked","filter":[]}}}}"#.to_owned(), "~ enters with two +1/+1 counters on it for each creature that convoked it.")]
#[case::lands(r#"{"Count":[{"Type":"Land"},{"ControlledBy":"You"}]}"#.to_owned(), "~ enters with a +1/+1 counter on it for each land you control.")]
fn counted_counters_read_back(#[case] count: String, #[case] clause: &str) {
    let json = enters(&count);
    assert!(
        written(&json, clause),
        "{:?}",
        written_variants(&ability(&json))
    );
}

#[rstest]
#[case::factor(
    r#"{"Times":{"by":2,"of":{"CountOf":{"of":"Convoked","filter":[]}}}}"#,
    "~ enters with a +1/+1 counter on it for each creature that convoked it."
)]
#[case::other_count(
    DIED,
    "~ enters with a +1/+1 counter on it for each creature you control."
)]
fn near_misses_do_not(#[case] count: &str, #[case] clause: &str) {
    assert!(!written(&enters(count), clause));
}
