//! Goal: a choice made as an ability resolves ("your choice of A or B", "A or B") is worded so for a `OneOf` alone and never for modes, whose text says "Choose one" and its bullets, over triggered and activated abilities, with a target and without, of two options and three.
use super::*;

/// Whether some wording the checker accepts for the rules is the clause.
fn written(json: &str, clause: &str) -> bool {
    written_variants(&ability(json))
        .iter()
        .any(|wording| same_text(wording, clause))
}

/// The ability `kind` with the head `head`, the targets `targets` and the steps `options`, as options and as modes.
fn both(kind: &str, head: &str, targets: &str, options: &[&str]) -> [String; 2] {
    let steps: Vec<String> = options.iter().map(|step| format!("[{step}]")).collect();
    let modes: Vec<String> = options
        .iter()
        .map(|step| format!(r#"{{"targets":[{targets}],"effects":[{step}]}}"#))
        .collect();
    [
        format!(
            r#"{{"{kind}":{{{head},"targets":[{targets}],"effects":[{{"OneOf":{{"options":[{}]}}}}]}}}}"#,
            steps.join(",")
        ),
        format!(
            r#"{{"{kind}":{{{head},"effects":[{{"Modal":{{"modes":[{}]}}}}]}}}}"#,
            modes.join(",")
        ),
    ]
}

const FOOD: &str = r#"{"CreateToken":{"token":{"Named":"food"}}}"#;
const TREASURE: &str = r#"{"CreateToken":{"token":{"Named":"treasure"}}}"#;
const CLUE: &str = r#"{"CreateToken":{"token":{"Named":"clue"}}}"#;
const LANDFALL: &str =
    r#""when":{"ZoneChange":{"what":[{"Type":"Land"},{"ControlledBy":"You"}],"to":"Battlefield"}}"#;
const ENTERS: &str = r#""when":{"ZoneChange":{"what":["This"],"to":"Battlefield"}}"#;
const COMBAT: &str = r#""when":{"StepBegins":{"step":"BeginCombat","whose":"You"}}"#;
const CREATURE: &str = r#"{"what":{"Object":[{"Type":"Creature"}]}}"#;
const ARTIFACT: &str = r#"{"what":{"Object":[{"Type":"Artifact"}]}}"#;

#[rstest]
#[case::two_tokens(
    both("Triggered", LANDFALL, "", &[FOOD, TREASURE]),
    "Whenever a land you control enters, create a Food token or a Treasure token."
)]
#[case::three_tokens(
    both("Triggered", ENTERS, "", &[CLUE, FOOD, TREASURE]),
    "When ~ enters, create your choice of a Clue token, a Food token, or a Treasure token."
)]
#[case::counters_on_a_target(
    both("Triggered", COMBAT, ARTIFACT, &[
        r#"{"PutCounters":{"on":{"Target":0},"counter":"+1/+1"}}"#,
        r#"{"PutCounters":{"on":{"Target":0},"counter":"charge","count":2}}"#,
    ]),
    "At the beginning of combat on your turn, put your choice of a +1/+1 counter or two charge counters on target artifact."
)]
#[case::sizes_of_a_target(
    both("Triggered", ENTERS, CREATURE, &[
        r#"{"Continuous":{"affected":{"Target":0},"mods":[{"ModifyPT":{"power":2,"toughness":-2}}],"duration":"UntilEndOfTurn"}}"#,
        r#"{"Continuous":{"affected":{"Target":0},"mods":[{"ModifyPT":{"power":-2,"toughness":2}}],"duration":"UntilEndOfTurn"}}"#,
    ]),
    "When ~ enters, target creature gets +2/-2 or -2/+2 until end of turn."
)]
#[case::sizes_of_the_host(
    both("Activated", r#""cost":[{"Mana":"{1}"}]"#, "", &[
        r#"{"Continuous":{"affected":"Attached","mods":[{"ModifyPT":{"power":1,"toughness":-1}}],"duration":"UntilEndOfTurn"}}"#,
        r#"{"Continuous":{"affected":"Attached","mods":[{"ModifyPT":{"power":-1,"toughness":1}}],"duration":"UntilEndOfTurn"}}"#,
    ]),
    "{1}: Enchanted creature gets +1/-1 or -1/+1 until end of turn."
)]
#[case::three_keywords(
    both("Activated", r#""cost":[{"Mana":"{G}"}]"#, "", &[
        r#"{"Continuous":{"affected":"This","mods":[{"AddKeyword":"Reach"}],"duration":"UntilEndOfTurn"}}"#,
        r#"{"Continuous":{"affected":"This","mods":[{"AddKeyword":"Trample"}],"duration":"UntilEndOfTurn"}}"#,
        r#"{"Continuous":{"affected":"This","mods":[{"AddKeyword":"Haste"}],"duration":"UntilEndOfTurn"}}"#,
    ]),
    "{G}: This creature gains your choice of reach, trample, or haste until end of turn."
)]
fn a_choice_on_resolution_is_no_choice_of_modes(
    #[case] written_as: [String; 2],
    #[case] clause: &str,
) {
    let [options, modes] = written_as;
    assert!(written(&options, clause), "{clause}");
    assert!(!written(&modes, clause), "{clause}");
}

#[test]
fn modes_say_that_they_are_chosen() {
    let [options, modes] = both("Triggered", ENTERS, "", &[FOOD, TREASURE]);
    let clause = "When ~ enters, choose one —\n• Create a Food token.\n• Create a Treasure token.";
    assert!(written(&modes, clause));
    assert!(!written(&options, clause));
}
