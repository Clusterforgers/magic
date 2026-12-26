//! Goal: what follows the step under an "if" or a "may" is joined to it by "and" or "then" only when the rules hold both
//! under it: a step of its own needs a sentence of its own, whoever words the first.
use rstest::rstest;

use super::*;

/// "You control an artifact" as data.
const ARTIFACT: &str = r#"{"Compare":{"left":{"Count":[{"Type":"Artifact"},{"ControlledBy":"You"}]},"op":"Ge","right":1}}"#;

/// Whether the rules, first and second steps inside or after the opening one, are written toward the clause.
fn says(open: &str, first: &str, second: &str, both: bool, clause: &str) -> bool {
    let key = if open == "May" { "effects" } else { "then" };
    let asked = if open == "May" {
        String::new()
    } else {
        format!(r#""condition":{ARTIFACT},"#)
    };
    let effects = if both {
        format!(r#"{{"{open}":{{{asked}"{key}":[{first},{second}]}}}}"#)
    } else {
        format!(r#"{{"{open}":{{{asked}"{key}":[{first}]}}}},{second}"#)
    };
    let data = format!(r#"{{"Spell":{{"effects":[{effects}]}}}}"#);
    let ability = ability(&data);
    let written = written_variants(&ability);
    clx_says(&ability, clause) || written.iter().any(|text| text == clause)
}

#[rstest]
fn a_step_after_an_open_one_is_no_part_of_its_sentence(
    #[values(("If", "If you control an artifact, you "), ("May", "You may "))] open: (&str, &str),
    #[values(
        (r#"{"GainLife":{"amount":2}}"#, "gain 2 life"),
        (r#"{"Mill":{"count":3}}"#, "mill three cards")
    )]
    first: (&str, &str),
    #[values(
        (r#"{"Draw":{"count":2}}"#, "draw two cards", "Draw two cards"),
        (r#"{"Scry":{"count":2}}"#, "scry 2", "Scry 2")
    )]
    second: (&str, &str, &str),
) {
    let ask = |both: bool, clause: &str| says(open.0, first.0, second.0, both, clause);
    for joint in [" and ", ", then ", ", and ", ", "] {
        let clause = format!("{}{}{joint}{}.", open.1, first.1, second.1);
        assert!(!ask(false, &clause), "{clause}");
    }
    let apart = format!("{}{}. {}.", open.1, first.1, second.2);
    assert!(ask(false, &apart), "{apart}");
    assert!(!ask(true, &apart), "{apart}");
    let joined = format!("{}{} and {}.", open.1, first.1, second.1);
    assert!(ask(true, &joined), "{joined}");
}
