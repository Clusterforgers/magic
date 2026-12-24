//! Goal: creatures told by what the group leaves out ("except by creatures with flying or reach", "creatures other than
//! Wolves") are said as printed for keywords, creature types and both; near misses (a kind missing or added, a group
//! that is not one of these, the kinds asked for instead of left out, creatures that lack only one of two) are not.
use super::*;

const FLYING: &str = r#"{"Not":{"HasKeyword":"Flying"}}"#;
const REACH: &str = r#"{"Not":{"HasKeyword":"Reach"}}"#;
const WALL: &str = r#"{"Not":{"Subtype":"Wall"}}"#;
const WOLF: &str = r#"{"Not":{"Subtype":"Wolf"}}"#;
const ELF: &str = r#"{"Not":{"Subtype":"Elf"}}"#;

fn blocked(affected: &str, nots: &[&str]) -> Vec<String> {
    let json = format!(
        r#"{{"Static":{{"affected":{affected},"mods":[{{"CantBeBlockedBy":[{{"Type":"Creature"}},{}]}}]}}}}"#,
        nots.join(",")
    );
    written_variants(&serde_json::from_str(&json).expect("an ability"))
}

#[rstest]
#[case::keywords(r#""Attached""#, &[FLYING, REACH], "Enchanted creature can't be blocked except by creatures with flying or reach.", true)]
#[case::types(r#""This""#, &[WALL, WOLF, ELF], "~ can't be blocked except by Walls, Wolves, and Elves.", true)]
#[case::both(r#""This""#, &[FLYING, WALL], "~ can't be blocked except by Walls and/or creatures with flying.", true)]
#[case::one_left_unsaid(r#""Attached""#, &[FLYING, REACH], "Enchanted creature can't be blocked except by creatures with flying.", false)]
#[case::one_added(r#""Attached""#, &[FLYING], "Enchanted creature can't be blocked except by creatures with flying or reach.", false)]
#[case::kinds_asked_for(r#""This""#, &[r#"{"Subtype":"Wall"}"#], "~ can't be blocked except by Walls.", false)]
#[case::lacks_one_of_two(r#""Attached""#, &[r#"{"AnyOf":[{"Not":{"HasKeyword":"Flying"}},{"Not":{"HasKeyword":"Reach"}}]}"#], "Enchanted creature can't be blocked except by creatures with flying or reach.", false)]
#[case::a_player_named(r#""This""#, &[WALL, r#"{"ControlledBy":"Opponents"}"#], "~ can't be blocked except by Walls.", false)]
fn an_exception_to_blocking_is_what_the_group_leaves_out(
    #[case] affected: &str,
    #[case] nots: &[&str],
    #[case] text: &str,
    #[case] said: bool,
) {
    let found = blocked(affected, nots);
    assert_eq!(found.contains(&text.to_owned()), said, "{found:#?}");
}

#[rstest]
#[case::two(&[WOLF, ELF], "Prevent all combat damage that would be dealt this turn by creatures other than Wolves and Elves.", true)]
#[case::one(&[WOLF], "Prevent all combat damage that would be dealt this turn by creatures other than Wolves.", true)]
#[case::another(&[WOLF], "Prevent all combat damage that would be dealt this turn by creatures other than Elves.", false)]
#[case::a_keyword(&[FLYING], "Prevent all combat damage that would be dealt this turn by creatures other than flying.", false)]
fn damage_of_the_other_creatures_is_prevented(
    #[case] nots: &[&str],
    #[case] text: &str,
    #[case] said: bool,
) {
    let json = format!(
        r#"{{"Spell":{{"effects":[{{"Shield":{{"when":{{"Damage":{{"source":[{{"Type":"Creature"}},{}],"combat":true}}}},"by":"Prevent","duration":"UntilEndOfTurn"}}}}]}}}}"#,
        nots.join(",")
    );
    let found = written_variants(&serde_json::from_str(&json).expect("an ability"));
    assert_eq!(found.contains(&text.to_owned()), said, "{found:#?}");
}
