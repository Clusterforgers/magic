//! What a clause says and rules that read back as it may still get wrong, whichever writer read them: a color or type
//! named twice in place of another, a type of the enchanted object nobody names, "it" said of the enchanted or equipped object
//! and played as the card itself, an ability of a card in the graveyard or in exile that works on the battlefield, a
//! label whose limit is missing, and a backup that gives other abilities than those after it.

use serde_json::{Value, json};

use crate::ability::Ability;
use crate::keyword::Keyword;

/// The words a card calls itself by.
const ITSELF: [&str; 7] = [
    "~",
    "this aura",
    "this equipment",
    "this card",
    "this enchantment",
    "this artifact",
    "this permanent",
];

/// The words for what a card is attached to, in the texts of cards that are attached.
const HOST: [&str; 4] = ["enchanted ", "equipped ", "fortified ", "attached "];

/// Where the card lies while the ability works, by the words that say so.
const PLACES: [(&str, &str); 6] = [
    ("this card from your graveyard", "Graveyard"),
    ("~ from your graveyard", "Graveyard"),
    ("this card is in your graveyard", "Graveyard"),
    ("~ is in your graveyard", "Graveyard"),
    ("this card is suspended", "Exile"),
    ("~ is suspended", "Exile"),
];

/// The labels of an activated ability with the limit each stands for (CR 702.177a).
const LABELS: [(&str, &str); 2] = [("exhaust", "OncePerGame"), ("power-up", "PowerUp")];

/// What the ability gets wrong of the clause it was read as; `host` is the noun of what the card is attached to ("land"
/// for "Enchant land", "creature" for an Equipment), if it is a card that is attached.
pub(super) fn slip(ability: &Ability, clause: &str, host: Option<&str>) -> Option<&'static str> {
    let rules = serde_json::to_value(ability).ok()?;
    let clause = clause.to_lowercase();
    if named_twice(&rules) {
        return Some("SetColors, AddType: one twice");
    }
    if elsewhere(&rules, &clause) {
        return Some("from: the card is not on the battlefield");
    }
    if unlimited(&rules, &clause) {
        return Some("limit: the label says one");
    }
    match host {
        Some(host) if another_type(&rules, host, &clause) => Some("Attached: it has another type"),
        Some(_) if itself_for_host(&rules, &clause) => Some("This: the clause says the attached"),
        None if holds(&rules, &json!("Attached"))
            && !HOST.iter().any(|word| clause.contains(word)) =>
        {
            Some("Attached: the card is attached to nothing")
        }
        _ => None,
    }
}

/// Whether a backup lists other abilities than those after it on the face, which its target gains (CR 702.165a).
pub(super) fn gives_others(abilities: &[Ability], at: usize) -> bool {
    let backup = |ability: &&Ability| matches!(ability, Ability::Keyword(Keyword::Backup { .. }));
    let Some(Ability::Keyword(Keyword::Backup {
        abilities: given, ..
    })) = abilities.get(at)
    else {
        return false;
    };
    let after = abilities[at + 1..].iter().filter(|one| !backup(one));
    let by_hand = |ability: &Ability| matches!(ability, Ability::Manual { .. });
    !abilities.iter().any(by_hand) && !after.eq(given)
}

/// Whether the value is somewhere in the rules.
fn holds(rules: &Value, value: &Value) -> bool {
    rules == value
        || match rules {
            Value::Array(items) => items.iter().any(|item| holds(item, value)),
            Value::Object(map) => map.values().any(|item| holds(item, value)),
            _ => false,
        }
}

/// Whether a list of colors names one twice, or the changes of an object add one card type twice: another color or type
/// of the clause is missing.
fn named_twice(rules: &Value) -> bool {
    match rules {
        Value::Array(items) => items.iter().any(named_twice),
        Value::Object(map) => map.iter().any(|(key, value)| {
            let colors = matches!(key.as_str(), "SetColors" | "AddColors" | "colors");
            let twice = |items: &Vec<Value>| {
                (items.iter().enumerate()).any(|(at, item)| {
                    let counts = colors
                        || matches!(key.as_str(), "mods" | "except")
                            && item.get("AddType").is_some();
                    counts && items[..at].contains(item)
                })
            };
            value.as_array().is_some_and(twice) || named_twice(value)
        }),
        _ => false,
    }
}

/// Whether the clause speaks of the card in another zone and the ability works on the battlefield. A card that has just
/// been put there is found by the event, also when it is what the card is attached to (CR 603.10a, 704.5m).
fn elsewhere(rules: &Value, clause: &str) -> bool {
    let Some(body) = ["Activated", "Triggered", "Rule"]
        .iter()
        .find_map(|kind| rules.get(kind))
    else {
        return false;
    };
    let moved = body
        .get("when")
        .is_some_and(|when| holds(when, &json!("This")) || holds(when, &json!("Attached")));
    body.get("from").is_none() && !moved && PLACES.iter().any(|(words, _)| clause.contains(words))
}

/// Whether the clause has a label of a limit the ability does not have.
fn unlimited(rules: &Value, clause: &str) -> bool {
    let label = clause
        .split_once(" \u{2014} ")
        .map_or("", |(label, _)| label);
    LABELS.iter().any(|(word, limit)| {
        label == *word
            && rules
                .get("Activated")
                .is_some_and(|body| body.get("limit") != Some(&json!(limit)))
    })
}

/// Whether the attached object is asked for a type that is neither the noun it is named by nor a word of the clause.
fn another_type(rules: &Value, host: &str, clause: &str) -> bool {
    match rules {
        Value::Array(items) => {
            let attached = items.contains(&json!({ "Is": "Attached" }));
            let unsaid = |item: &Value| {
                item.get("Type")
                    .and_then(Value::as_str)
                    .map(str::to_lowercase)
                    .is_some_and(|word| word != host && !clause.contains(&word))
            };
            attached && items.iter().any(unsaid)
                || items.iter().any(|item| another_type(item, host, clause))
        }
        Value::Object(map) => map.values().any(|item| another_type(item, host, clause)),
        _ => false,
    }
}

/// Whether the clause says "it" of the enchanted or equipped object, never names the card, and the rules do something
/// with the card itself.
fn itself_for_host(rules: &Value, clause: &str) -> bool {
    let steps = match rules.get("Triggered") {
        Some(_) => clause.split_once(", ").map_or(clause, |(_, steps)| steps),
        None => clause,
    };
    let host = |text: &str| {
        let words = HOST.iter().take(3);
        words.filter_map(|word| text.find(word)).min()
    };
    let said = if host(steps).is_some() { steps } else { clause };
    let Some(at) = host(said) else {
        return false;
    };
    let mut words = said[at..].split(|c: char| !c.is_alphanumeric());
    let named = ITSELF.iter().any(|word| said.contains(word));
    !named && words.any(|word| matches!(word, "it" | "its")) && does_to_itself(rules)
}

/// Whether the rules do something with the card itself, outside the abilities they give and the tokens they make.
fn does_to_itself(rules: &Value) -> bool {
    match rules {
        Value::Array(items) => items.iter().any(does_to_itself),
        Value::Object(map) => map.iter().any(|(key, value)| match key.as_str() {
            "when" | "GrantAbility" | "token" | "cost" => false,
            "what" | "affected" | "subject" | "on" | "to" | "of" if *value == "This" => true,
            _ => does_to_itself(value),
        }),
        _ => false,
    }
}

#[cfg(test)]
mod tests {
    //! Goal: rules that read back as a clause are held to the colors, the types, the zone, the limit and the object the
    //! clause names, and the rules as the clause says them never are taken back.
    use rstest::rstest;

    use super::{Ability, gives_others, slip};

    fn ability(json: &str) -> Ability {
        serde_json::from_str(json).expect("an ability")
    }

    const BLACK_AND_GREEN: &str =
        "{3}{B}{G}: Until end of turn, this land becomes black and green.";
    const NO_AURAS: &str = "Enchanted land can't be enchanted by other Auras.";
    const TAP_IT: &str = "When this Aura enters, if enchanted creature is red, tap it.";
    const BITES: &str = "When this Aura enters, it deals 2 damage to any target.";
    const AS_LONG: &str = "Enchanted creature gets +1/+2 as long as it's white.";
    const RETURN: &str = "{1}{B}: Return this card from your graveyard to the battlefield tapped.";
    const HOST_DIES: &str =
        "When enchanted creature dies, return this card from your graveyard to your hand.";
    const CAST: &str =
        "You may cast this card from your graveyard as long as you gained life this turn.";
    const EXHAUST: &str = "Exhaust \u{2014} {4}: Put a +1/+1 counter on ~.";
    const OF_COUNTERS: &str = "As long as ~ has seven or more counters on it, it has flying.";

    fn colors(one: &str, two: &str) -> String {
        format!(
            r#"{{"Activated":{{"cost":"{{3}}","effects":[{{"Continuous":{{"affected":"This","mods":[{{"SetColors":["{one}","{two}"]}}],"duration":"UntilEndOfTurn"}}}}]}}}}"#
        )
    }

    fn types(first: &str) -> String {
        format!(
            r#"{{"Static":{{"affected":"This","mods":[{{"AddType":"{first}"}},{{"AddType":"Creature"}}]}}}}"#
        )
    }

    fn copy_types(first: &str) -> String {
        format!(
            r#"{{"Triggered":{{"when":{{"Attacks":{{"what":["This"]}}}},"effects":[{{"CreateToken":{{"token":{{"CopyOf":{{"of":{{"Target":0}},"except":[{{"AddType":"{first}"}},{{"AddType":"Creature"}}]}}}}}}}}]}}}}"#
        )
    }

    fn no_auras(kind: &str) -> String {
        format!(
            r#"{{"Rule":{{"rule":{{"Cant":{{"who":{{"Each":[{{"Type":"{kind}"}},{{"Is":"Attached"}}]}},"action":{{"BeAttachedBy":[{{"Subtype":"Aura"}},"Other"]}}}}}}}}}}"#
        )
    }

    fn enters(effect: &str) -> String {
        format!(
            r#"{{"Triggered":{{"when":{{"ZoneChange":{{"what":["This"],"to":"Battlefield"}}}},"effects":[{effect}]}}}}"#
        )
    }

    fn while_white(subject: &str) -> String {
        format!(
            r#"{{"Static":{{"affected":"Attached","mods":[{{"ModifyPT":{{"power":1,"toughness":2}}}}],"condition":{{"Matches":{{"subject":"{subject}","selector":[{{"Color":"White"}}]}}}}}}}}"#
        )
    }

    fn activated(rest: &str, effect: &str) -> String {
        format!(r#"{{"Activated":{{"cost":"{{4}}","effects":[{effect}]{rest}}}}}"#)
    }

    const BACK: &str =
        r#"{"Move":{"what":"This","to":{"Battlefield":{"tapped":true,"under":"You"}}}}"#;
    const COUNTER: &str = r#"{"PutCounters":{"on":"This","counter":"+1/+1"}}"#;
    const DAMAGE: &str = r#"{"DealDamage":{"to":"You","amount":2,"source":"This"}}"#;

    fn cast_from(rest: &str) -> String {
        format!(
            r#"{{"Rule":{{"rule":{{"MayCast":{{"what":["This"],"from":"Graveyard"}}}}{rest}}}}}"#
        )
    }

    fn host_dies() -> String {
        r#"{"Triggered":{"when":{"ZoneChange":{"what":[{"Is":"Attached"}],"from":"Battlefield","to":"Graveyard"}},"effects":[{"Move":{"what":"This","to":"Hand"}}]}}"#.to_owned()
    }

    fn counters_on(on: &str) -> String {
        format!(
            r#"{{"Static":{{"affected":"This","mods":[{{"AddKeyword":"Flying"}}],"condition":{{"Compare":{{"left":{{"Counters":{{"on":"{on}","counter":"+1/+1"}}}},"op":"Ge","right":7}}}}}}}}"#
        )
    }

    #[rstest]
    #[case::two_colors(colors("Black", "Green"), BLACK_AND_GREEN, None, false)]
    #[case::one_color_twice(colors("Black", "Black"), BLACK_AND_GREEN, None, true)]
    #[case::two_types(types("Artifact"), "~ becomes an artifact creature.", None, false)]
    #[case::one_type_twice(types("Creature"), "~ becomes an artifact creature.", None, true)]
    #[case::a_copys_two_types(
        copy_types("Artifact"),
        "create a token that's a copy, except it's an artifact creature.",
        None,
        false
    )]
    #[case::a_copys_type_twice(
        copy_types("Creature"),
        "create a token that's a copy, except it's an artifact creature.",
        None,
        true
    )]
    #[case::the_enchanted_land(no_auras("Land"), NO_AURAS, Some("land"), false)]
    #[case::another_type(no_auras("Enchantment"), NO_AURAS, Some("land"), true)]
    #[case::a_type_the_clause_says(
        no_auras("Artifact"),
        "Enchanted permanent can't be enchanted by other Auras as long as it's an artifact.",
        Some("permanent"),
        false
    )]
    #[case::taps_the_creature(
        enters(r#"{"Tap":{"what":"Attached"}}"#),
        TAP_IT,
        Some("creature"),
        false
    )]
    #[case::taps_the_aura(enters(r#"{"Tap":{"what":"This"}}"#), TAP_IT, Some("creature"), true)]
    #[case::the_aura_is_it(enters(DAMAGE), BITES, Some("creature"), false)]
    #[case::the_creature_is_white(while_white("Attached"), AS_LONG, Some("creature"), false)]
    #[case::the_aura_is_white(while_white("This"), AS_LONG, Some("creature"), true)]
    #[case::in_the_graveyard(activated(r#","from":"Graveyard""#, BACK), RETURN, None, false)]
    #[case::on_the_battlefield(activated("", BACK), RETURN, None, true)]
    #[case::put_there_with_its_host(host_dies(), HOST_DIES, Some("creature"), false)]
    #[case::cast_from_the_graveyard(cast_from(r#","from":"Graveyard""#), CAST, None, false)]
    #[case::allowed_on_the_battlefield(cast_from(""), CAST, None, true)]
    #[case::once(activated(r#","limit":"OncePerGame""#, COUNTER), EXHAUST, None, false)]
    #[case::again_and_again(activated("", COUNTER), EXHAUST, None, true)]
    #[case::its_own_counters(counters_on("This"), OF_COUNTERS, None, false)]
    #[case::counters_on_nothing(counters_on("Attached"), OF_COUNTERS, None, true)]
    fn rules_are_held_to_what_the_clause_says(
        #[case] json: String,
        #[case] clause: &str,
        #[case] host: Option<&str>,
        #[case] slips: bool,
    ) {
        let found = slip(&ability(&json), clause, host);
        assert_eq!(found.is_some(), slips, "{found:?}");
    }

    #[rstest]
    #[case::those_after_it(r#"["Haste","Reach"]"#, false)]
    #[case::none(r"[]", true)]
    #[case::another(r#"["Haste","Flying"]"#, true)]
    fn a_backup_gives_the_abilities_after_it(#[case] given: &str, #[case] others: bool) {
        let given: Vec<String> = serde_json::from_str(given).expect("names");
        let keyword = |name: &str| ability(&format!(r#"{{"Keyword":"{name}"}}"#));
        let listed: Vec<Ability> = given.iter().map(|name| keyword(name)).collect();
        let listed = serde_json::to_string(&listed).expect("abilities");
        let backup = ability(&format!(
            r#"{{"Keyword":{{"Backup":{{"count":1,"abilities":{listed}}}}}}}"#
        ));
        let second = ability(r#"{"Keyword":{"Backup":{"count":1}}}"#);
        let face = [
            keyword("Flying"),
            backup,
            second,
            keyword("Haste"),
            keyword("Reach"),
        ];
        assert!(!gives_others(&face, 0));
        assert_eq!(gives_others(&face, 1), others);
    }
}
