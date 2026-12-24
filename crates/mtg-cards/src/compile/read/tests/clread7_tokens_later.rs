//! Goal: tokens created last and a later step that sacrifices, exiles or destroys all of them are said as printed, with
//! haste gained between; near misses (a step that leaves some of the tokens, another player's step, another object, a
//! second trigger, haste for another time, tokens named by a step before) are never written so.
use super::*;

const COUNTED: &str = r#"{"Sacrifice":{"filter":[{"Is":{"Bound":"made"}}],"count":{"Count":[{"Is":{"Bound":"made"}}]}}}"#;
const NEXT_END: &str = r#"{"step":"End"}"#;

/// The wordings of a spell that creates `count` Goblins, does `between` and then `then` at `step`.
fn wordings(count: u32, between: &str, step: &str, then: &str) -> Vec<String> {
    let json = format!(
        r#"{{"Spell":{{"effects":[{{"CreateToken":{{"token":{{"Custom":{{"name":"Goblin","colors":["Red"],"types":["Creature"],"subtypes":["Goblin"],"power":1,"toughness":1}}}},"count":{count},"as":"made"}}}},{between}{{"DelayedTrigger":{{"when":{{"StepBegins":{step}}},"effects":[{then}]}}}}]}}}}"#
    );
    written_variants(&serde_json::from_str(&json).expect("an ability"))
}

/// The step that gives `who` haste for `duration`.
fn haste(who: &str, duration: &str) -> String {
    format!(
        r#"{{"Continuous":{{"affected":{who},"mods":[{{"AddKeyword":"Haste"}}],"duration":"{duration}"}}}},"#
    )
}

#[rstest]
#[case::it(
    1,
    NEXT_END,
    COUNTED,
    "Create a 1/1 red Goblin creature token. Sacrifice it at the beginning of the next end step."
)]
#[case::that_token(
    1,
    NEXT_END,
    COUNTED,
    "Create a 1/1 red Goblin creature token. Sacrifice that token at the beginning of the next end step."
)]
#[case::step_first(
    1,
    r#"{"step":"End","whose":"You"}"#,
    COUNTED,
    "Create a 1/1 red Goblin creature token. At the beginning of your next end step, sacrifice it."
)]
#[case::them(
    3,
    r#"{"step":"Upkeep","whose":"You"}"#,
    COUNTED,
    "Create three 1/1 red Goblin creature tokens. Sacrifice those tokens at the beginning of your next upkeep."
)]
#[case::exile(
    2,
    r#"{"step":"EndCombat"}"#,
    r#"{"Exile":{"what":{"Bound":"made"}}}"#,
    "Create two 1/1 red Goblin creature tokens. Exile them at end of combat."
)]
#[case::destroy(
    1,
    NEXT_END,
    r#"{"Destroy":{"what":{"Bound":"made"}}}"#,
    "Create a 1/1 red Goblin creature token. Destroy it at the beginning of the next end step."
)]
fn a_later_step_acts_on_every_token_made(
    #[case] count: u32,
    #[case] step: &str,
    #[case] then: &str,
    #[case] text: &str,
) {
    let said = wordings(count, "", step, then);
    assert!(said.contains(&text.to_owned()), "{said:#?}");
}

#[rstest]
#[case::for_good("Forever", "They gain haste.")]
#[case::this_turn("UntilEndOfTurn", "They gain haste until end of turn.")]
fn haste_is_gained_between(#[case] duration: &str, #[case] gained: &str) {
    let grant = haste(r#"{"Bound":"made"}"#, duration);
    let text = format!(
        "Create two 1/1 red Goblin creature tokens. {gained} Sacrifice them at the beginning of the next end step."
    );
    let said = wordings(2, &grant, NEXT_END, COUNTED);
    assert!(said.contains(&text), "{said:#?}");
    let other = if duration == "Forever" {
        "UntilEndOfTurn"
    } else {
        "Forever"
    };
    let grant = haste(r#"{"Bound":"made"}"#, other);
    assert!(!wordings(2, &grant, NEXT_END, COUNTED).contains(&text));
}

#[rstest]
#[case::one_of_them("", NEXT_END, r#"{"Sacrifice":{"filter":[{"Is":{"Bound":"made"}}]}}"#)]
#[case::another_name("", NEXT_END, r#"{"Exile":{"what":{"Bound":"other"}}}"#)]
#[case::the_source("", NEXT_END, r#"{"Exile":{"what":"This"}}"#)]
#[case::opponents_step("", r#"{"step":"End","whose":"Opponents"}"#, COUNTED)]
#[case::kept_exiled(
    "",
    NEXT_END,
    r#"{"Exile":{"what":{"Bound":"made"},"duration":"UntilEndOfTurn"}}"#
)]
#[case::haste_for_others(
    r#"{"Continuous":{"affected":"This","mods":[{"AddKeyword":"Haste"}],"duration":"Forever"}},"#,
    NEXT_END,
    COUNTED
)]
#[case::named_before(
    r#"{"PutCounters":{"on":{"Bound":"made"},"counter":"+1/+1"}},"#,
    NEXT_END,
    COUNTED
)]
fn a_near_miss_is_not_said(#[case] between: &str, #[case] step: &str, #[case] then: &str) {
    for count in [1, 2] {
        let said = wordings(count, between, step, then);
        for word in ["it", "them", "that token", "those tokens", "the tokens"] {
            for verb in ["Sacrifice", "Exile"] {
                let end = format!("{verb} {word} at the beginning of the next end step.");
                let odd: Vec<_> = said.iter().filter(|text| text.ends_with(&end)).collect();
                // What the steps between do is said, never left out.
                assert!(
                    odd.iter()
                        .all(|text| !between.is_empty() && text.contains("counter")),
                    "{odd:#?}"
                );
            }
        }
    }
}

#[test]
fn the_cost_of_a_loyalty_ability_stays_in_front() {
    let json = r#"{"Loyalty":{"cost":{"Plus":1},"effects":[{"CreateToken":{"token":{"Custom":{"name":"Elemental","colors":["Red"],"types":["Creature"],"subtypes":["Elemental"],"power":3,"toughness":1,"abilities":[{"Keyword":"Haste"}]}},"count":2,"as":"token"}},{"DelayedTrigger":{"when":{"StepBegins":{"step":"End"}},"effects":[{"Exile":{"what":{"Bound":"token"}}}]}}]}}"#;
    let said = written_variants(&serde_json::from_str(json).expect("an ability"));
    let text = "+1: Create two 3/1 red Elemental creature tokens with haste. Exile them at the beginning of the next end step.";
    assert!(said.contains(&text.to_owned()), "{said:#?}");
}
