//! Goal: a fact that compares the target with the rest of the battlefield or with the spell ("shares a color with the
//! most common color ...", "has the least power or is tied ...", "another permanent with the same name ...") is written
//! after the step it decides about, and of an enchanted creature after "unless"; a comparison that leaves a color out,
//! asks for more than a tie, counts other permanents or asks for the opposite is refused, and so is another wording.
use rstest::rstest;

use super::*;

const COLORS: [&str; 5] = ["White", "Blue", "Black", "Red", "Green"];

/// "Of a color that compares so with each other color among the permanents counted", of the first `colors` colors.
fn common(colors: usize, op: &str, counted: &str) -> String {
    let count = |color: &str| format!(r#"{{"Count":[{{"Color":"{color}"}}{counted}]}}"#);
    let each: Vec<String> = COLORS[..colors]
        .iter()
        .map(|color| {
            let mut fails = vec![format!(r#"{{"Not":{{"Color":"{color}"}}}}"#)];
            fails.extend(COLORS.iter().filter(|other| *other != color).map(|other| {
                format!(
                    r#"{{"Not":{{"Test":{{"left":{},"op":"{op}","right":{}}}}}}}"#,
                    count(color),
                    count(other)
                )
            }));
            format!(r#"{{"Not":{{"AnyOf":[{}]}}}}"#, fails.join(","))
        })
        .collect();
    format!(r#"{{"AnyOf":[{}]}}"#, each.join(","))
}

/// "Return target permanent to its owner's hand if ..." of a comparison and what it is compared with.
fn returned(color: &str, op: &str, right: u8) -> String {
    format!(
        r#"{{"Spell":{{"targets":[{{"what":{{"Object":[]}}}}],"effects":[{{"If":{{"condition":{{"Compare":{{"left":{{"CountOf":{{"of":{{"Target":0}},"filter":[{color}]}}}},"op":"{op}","right":{right}}}}},"then":[{{"Move":{{"what":{{"Target":0}},"to":"Hand"}}}}]}}}}]}}}}"#
    )
}

/// "Enchanted creature gets +3/+3 unless ..." of the same.
fn enchanted(color: &str, op: &str, right: u8) -> String {
    format!(
        r#"{{"Static":{{"affected":"Attached","mods":[{{"ModifyPT":{{"power":3,"toughness":3}}}}],"condition":{{"Compare":{{"left":{{"Count":[{{"Is":"Attached"}},{color}]}},"op":"{op}","right":{right}}}}}}}}}"#
    )
}

const RETURNED: &str = "Return target permanent to its owner's hand if that permanent shares a color with the most common color among all permanents or a color tied for most common.";
const ENCHANTED: &str = "Enchanted creature gets +3/+3 unless it shares a color with the most common color among all permanents or a color tied for most common.";

#[rstest]
#[case::target(returned, ("Ge", 1), ("Eq", 0), RETURNED)]
#[case::enchanted(enchanted, ("Eq", 0), ("Ge", 1), ENCHANTED)]
fn the_most_common_color_is_written_and_its_near_misses_refused(
    #[case] ability_of: fn(&str, &str, u8) -> String,
    #[case] (op, right): (&str, u8),
    #[case] (other, zero): (&str, u8),
    #[case] clause: &str,
) {
    let rules = ability(&ability_of(&common(5, "Ge", ""), op, right));
    assert!(clx_says(&rules, clause), "{clause}");
    for (word, instead) in [
        ("shares a color", "shares no color"),
        ("most common color among", "least common color among"),
        ("all permanents", "permanents you control"),
        (" or a color tied for most common", ""),
    ] {
        let near = clause.replace(word, instead);
        assert_ne!(near, clause);
        assert!(!clx_says(&rules, &near), "accepted: {near}");
    }
    let yours = r#",{"ControlledBy":"You"}"#;
    for near in [
        ability_of(&common(4, "Ge", ""), op, right),
        ability_of(&common(5, "Gt", ""), op, right),
        ability_of(&common(5, "Ge", yours), op, right),
        ability_of(&common(5, "Ge", ""), other, zero),
    ] {
        assert!(!clx_says(&ability(&near), clause), "accepted: {near}");
    }
}

/// "[Step] target permanent if ..." of the condition and the step.
fn decided(what: &str, condition: &str, step: &str) -> String {
    format!(
        r#"{{"Spell":{{"targets":[{{"what":{{"Object":[{what}]}}}}],"effects":[{{"If":{{"condition":{condition},"then":[{step}]}}}}]}}}}"#
    )
}

/// The target has the quality.
fn has(quality: &str) -> String {
    format!(
        r#"{{"CountOf":{{"subject":{{"Target":0}},"selector":[{quality}],"op":"Eq","right":1}}}}"#
    )
}

const CREATURE: &str = r#"{"Type":"Creature"}"#;
const NONLAND: &str = r#"{"Not":{"Type":"Land"}}"#;
const DESTROY: &str = r#"{"Destroy":{"what":{"Target":0}}}"#;
const EXILE: &str = r#"{"Exile":{"what":{"Target":0}}}"#;
const LEAST: &str = r#"{"LeastAmong":{"stat":"Power","group":[{"Type":"Creature"}]}}"#;
const GREATEST: &str = r#"{"GreatestAmong":{"stat":"Power","group":[{"Type":"Creature"}]}}"#;
const SPENT: &str = r#"{"Compare":{"stat":"ManaValue","op":"Le","to":"ColorsSpent"}}"#;
const NAMESAKES: &str =
    r#"{"Compare":{"left":{"Count":[{"SharesName":{"Target":0}}]},"op":"Ge","right":2}}"#;

/// A part of a text and what stands there in a near miss.
type Swaps<'a> = &'a [(&'a str, &'a str)];

#[rstest]
#[case::least_power(
    decided(CREATURE, &has(LEAST), DESTROY),
    "Destroy target creature if it has the least power or is tied for least power among creatures on the battlefield.",
    &[
        ("least power or", "greatest power or"),
        ("least power or", "least toughness or"),
        (" or is tied for least power", ""),
        ("creatures on the battlefield", "creatures you control"),
        ("if it has", "unless it has"),
    ],
    &[
        ("LeastAmong", "GreatestAmong"),
        ("Power", "Toughness"),
        (r#""group":[{"Type":"Creature"}]"#, r#""group":[{"Type":"Creature"},{"ControlledBy":"You"}]"#),
        (r#""op":"Eq","right":1"#, r#""op":"Eq","right":0"#),
    ],
)]
#[case::greatest_power(
    decided(CREATURE, &has(GREATEST), DESTROY),
    "Destroy target creature if no other creature has greater power.",
    &[
        ("greater power", "less power"),
        ("no other creature", "another creature"),
        ("greater power", "greater toughness"),
    ],
    &[("GreatestAmong", "LeastAmong"), (r#""op":"Eq","right":1"#, r#""op":"Eq","right":0"#)],
)]
#[case::colors_of_mana_spent(
    decided(NONLAND, &has(SPENT), EXILE),
    "Exile target nonland permanent if its mana value is less than or equal to the number of colors of mana spent to cast this spell.",
    &[
        ("less than or equal to", "equal to"),
        ("less than or equal to", "greater than or equal to"),
        ("its mana value", "its power"),
        ("colors of mana", "mana"),
    ],
    &[(r#""op":"Le""#, r#""op":"Lt""#), ("ManaValue", "Power"), (r#""ColorsSpent""#, "3")],
)]
#[case::another_of_that_name(
    decided(NONLAND, NAMESAKES, DESTROY),
    "Destroy target nonland permanent if another permanent with the same name is on the battlefield.",
    &[
        ("another permanent", "another creature"),
        ("same name", "same mana value"),
        ("is on the battlefield", "is in a graveyard"),
        ("if another", "unless another"),
    ],
    &[
        (r#""right":2"#, r#""right":1"#),
        (r#""right":2"#, r#""right":3"#),
        (r#"[{"SharesName":{"Target":0}}]"#, r#"[{"SharesName":{"Target":0}},{"ControlledBy":"You"}]"#),
    ],
)]
#[case::destroyed_for_good(
    decided(CREATURE, &has(r#"{"Color":"White"}"#), r#"{"Destroy":{"what":{"Target":0},"regenerate":false}}"#),
    "Destroy target creature if it's white. A creature destroyed this way can't be regenerated.",
    &[
        (" A creature destroyed this way can't be regenerated.", ""),
        ("can't be regenerated", "can be regenerated"),
        ("it's white", "it's green"),
    ],
    &[(r#","regenerate":false"#, ""), (r#""right":1"#, r#""right":0"#)],
)]
#[case::a_plain_quality_of_what_moved(
    decided(CREATURE, &has(r#"{"Color":"White"}"#), EXILE),
    "Exile target creature if it's white.",
    &[("it's white", "it's black"), ("it's white", "it isn't white"), ("Exile", "Destroy")],
    &[(r#"{"Color":"White"}"#, r#"{"Color":"Red"}"#), (r#""right":1"#, r#""right":0"#)],
)]
fn a_target_first_named_by_a_step_is_compared_after_it(
    #[case] data: String,
    #[case] clause: &str,
    #[case] texts: Swaps<'_>,
    #[case] others: Swaps<'_>,
) {
    let rules = ability(&data);
    assert!(clx_says(&rules, clause), "{clause}");
    for (word, instead) in texts {
        let near = clause.replacen(word, instead, 1);
        assert_ne!(near, clause);
        assert!(!clx_says(&rules, &near), "accepted: {near}");
    }
    for (part, instead) in others {
        let near = data.replace(part, instead);
        assert_ne!(near, data);
        assert!(!clx_says(&ability(&near), clause), "accepted: {near}");
    }
}
