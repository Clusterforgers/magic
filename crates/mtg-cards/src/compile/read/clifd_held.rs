//! Two kinds of rule that say more or less than their words (clifd). "Sacrifice it and attach ~ to a creature you control.
//! If you do, ..." asks for both, so an `If` after the two steps that asks for one of them is not that sentence (CR
//! 608.2c). And "other" in the rules leaves a thing out, so a wording that says nowhere that one is left out is not theirs.
//! "That creature" of a step "of enchanted creature's controller" is the creature enchanted, never the Aura itself.

use std::collections::BTreeSet;

use serde_json::Value;

use crate::ability::Ability;

/// The steps whose doing an "if you do" can ask for, with the verb each is said by.
const DONE: [(&str, &[&str]); 9] = [
    ("Sacrifice", &["sacrifice"]),
    ("Exile", &["exile"]),
    ("Move", &["return", "put", "exile"]),
    ("Destroy", &["destroy"]),
    ("Discard", &["discard"]),
    ("Attach", &["attach"]),
    ("RemoveCounters", &["remove"]),
    ("Tap", &["tap"]),
    ("Untap", &["untap"]),
];

/// The steps that only name something for the next one.
const NAMING: [&str; 4] = ["Choose", "Bind", "LookAtTop", "Reveal"];

/// The words that say something is left out of what is named, also as a keyword action has it ("support" puts counters
/// on other creatures, "craft" exiles other permanents, what attacks "alone" has no other beside it).
const APART: [&str; 12] = [
    "other",
    "others",
    "another",
    "rest",
    "else",
    "remaining",
    "except",
    "support",
    "craft",
    "alone",
    "elsewhere",
    "different",
];

/// Drops the wordings that say two things done where the rules ask for one, and those that leave nothing out where the
/// rules do.
pub(super) fn keep(ability: &Ability, texts: &mut Vec<String>) {
    let asks = |text: &String| joined(text);
    let apart = |text: &String| says_apart(text);
    let (joins, whole) = (texts.iter().any(asks), !texts.iter().all(apart));
    let hosted = |text: &String| text.contains("hat creature's ");
    let hosts = texts.iter().any(hosted);
    if !joins && !whole && !hosts {
        return;
    }
    let Ok(rules) = serde_json::to_value(ability) else {
        return;
    };
    if whole && leaves_out(&rules) {
        texts.retain(apart);
    }
    if hosts && measures_the_aura(&rules) {
        texts.retain(|text| !hosted(text));
    }
    if joins && asks_for_one(&rules) {
        texts.retain(|text| !asks(text));
    }
}

/// Whether `clause` says more or less than the rules in one of these ways.
pub(super) fn refuses(ability: &Ability, clause: &str) -> bool {
    let mut texts = vec![clause.to_owned()];
    keep(ability, &mut texts);
    texts.is_empty()
}

/// The words of a text, in small letters.
fn words(text: &str) -> impl Iterator<Item = String> + '_ {
    text.split(|letter: char| !letter.is_alphanumeric())
        .filter(|word| !word.is_empty())
        .map(str::to_lowercase)
}

fn says_apart(text: &str) -> bool {
    // "~ and at least two Zombies attack": the two are others.
    text.contains(" and at least ") || words(text).any(|word| APART.contains(&word.as_str()))
}

/// Whether a selector in the rules has "other" among its qualities. A card in hand that pays for a spell is always
/// another than the spell, which is on the stack by then (CR 601.2a), so its words leave "other" out; so do those of what
/// a permanent enters as a copy of, since it is not on the battlefield yet (CR 614.12).
fn leaves_out(rules: &Value) -> bool {
    match rules {
        Value::Array(items) => items.iter().any(|item| item == "Other" || leaves_out(item)),
        Value::Object(fields) => fields.iter().any(|(name, value)| match name.as_str() {
            "ExileFromHand" => false,
            "AsCopy" => (value.as_object()).is_some_and(|copy| {
                copy.iter()
                    .any(|(key, part)| key != "of" && leaves_out(part))
            }),
            _ => leaves_out(value),
        }),
        _ => false,
    }
}

/// Whether an ability that triggers at a step of the enchanted permanent's controller reads the power or toughness of the
/// Aura, which has none.
fn measures_the_aura(rules: &Value) -> bool {
    fn reads(value: &Value) -> bool {
        match value {
            Value::Array(items) => items.iter().any(reads),
            Value::Object(fields) => {
                fields.get("Stat").is_some_and(|stat| stat["of"] == "This")
                    || fields.values().any(reads)
            }
            _ => false,
        }
    }
    rules["Triggered"]["when"]["StepBegins"]["whose"]["ControllerOf"] == "Attached" && reads(rules)
}

/// Whether the sentence before an "if you do" has two things done: "sacrifice it and attach ~ to a creature you control".
fn joined(text: &str) -> bool {
    let text = text.to_lowercase();
    [
        "if you do",
        "if they do",
        "if that player does",
        "if the player does",
    ]
    .iter()
    .flat_map(|lead| text.match_indices(lead))
    .any(|(at, _)| {
        let before = text[..at].trim_end_matches([' ', '.']);
        let sentence = before.rsplit(". ").next().unwrap_or(before);
        let Some((first, second)) = sentence.split_once(" and ") else {
            return false;
        };
        let verb = |word: &String| {
            (DONE.iter().flat_map(|(_, verbs)| *verbs))
                .any(|verb| word == verb || word.strip_suffix('s') == Some(verb))
        };
        words(first).any(|word| verb(&word)) && words(second).next().is_some_and(|word| verb(&word))
    })
}

/// The name of a step and its fields.
fn step(value: &Value) -> Option<(&str, &Value)> {
    let (name, fields) = value.as_object()?.iter().next()?;
    Some((name, fields))
}

/// Every name the value reads by `Bound`, the count of what a step moved as the name of that step.
fn bound<'a>(value: &'a Value, found: &mut BTreeSet<&'a str>) {
    match value {
        Value::Array(items) => items.iter().for_each(|item| bound(item, found)),
        Value::Object(fields) => {
            if let Some(name) = fields.get("Bound").and_then(Value::as_str) {
                found.insert(name.strip_suffix("~moved").unwrap_or(name));
            }
            fields.values().for_each(|field| bound(field, found));
        }
        _ => {}
    }
}

/// The steps of `steps` that do something an "if you do" can ask for.
fn done(steps: &[Value]) -> Vec<&Value> {
    (steps.iter().rev())
        .map_while(|value| {
            let (name, fields) = step(value)?;
            let doing = DONE.iter().any(|(kind, _)| *kind == name);
            (doing || NAMING.contains(&name)).then_some((doing, fields))
        })
        .filter_map(|(doing, fields)| doing.then_some(fields))
        .collect()
}

/// Whether an `If` in the rules asks for one of two steps done before it, neither of which acts on what the other did.
fn asks_for_one(rules: &Value) -> bool {
    match rules {
        Value::Array(steps) => {
            (1..steps.len()).any(|at| one_of_two(&steps[..at], &steps[at]))
                || steps.iter().any(asks_for_one)
        }
        Value::Object(fields) => fields.values().any(asks_for_one),
        _ => false,
    }
}

fn one_of_two(before: &[Value], asked: &Value) -> bool {
    let Some(("If", fields)) = step(asked) else {
        return false;
    };
    let condition = &fields["condition"];
    // A choice of both is done or not done as a whole: only a name can ask for a part of it.
    let inside = (before.last())
        .and_then(|last| last.pointer("/May/effects")?.as_array())
        .map(Vec::as_slice);
    let steps = done(inside.unwrap_or(before));
    if steps.len() < 2 {
        return false;
    }
    let named = |fields: &Value| fields["as"].as_str().map(str::to_owned);
    let mut asked = BTreeSet::new();
    bound(condition, &mut asked);
    let asks: Vec<&&Value> = (steps.iter())
        .filter(|fields| named(fields).is_some_and(|name| asked.contains(name.as_str())))
        .collect();
    let latest = match (condition.as_str(), asks.as_slice()) {
        (Some("Performed"), _) if inside.is_none() => &steps[0],
        (_, [one]) => *one,
        _ => return false,
    };
    // "Exile her, then return her": the second is done only when the first was.
    let mut acts_on = BTreeSet::new();
    bound(latest, &mut acts_on);
    !(steps.iter())
        .filter(|fields| !std::ptr::eq(**fields, *latest))
        .all(|fields| named(fields).is_some_and(|name| acts_on.contains(name.as_str())))
}

#[cfg(test)]
mod tests {
    //! Goal: a wording that says two things done before "if you do" goes only with rules that ask for both, one that leaves nothing out never goes with "other", and "that creature" of an Aura's trigger never with the Aura.
    use rstest::rstest;

    use super::*;

    const BOTH: &str = "Whenever ~ attacks, sacrifice it and attach ~ to a creature you control. If you do, draw a card.";
    const TWO: &str = r#"{"Sacrifice":{"filter":["This"],"as":"a"}},{"Attach":{"what":"This","to":{"Bound":"c"},"as":"b"}}"#;
    const A: &str = r#"{"Compare":{"left":{"Bound":"a~moved"},"op":"Ge","right":1}}"#;
    const B: &str = r#"{"CountOf":{"subject":{"Bound":"b"},"selector":[],"op":"Ge","right":1}}"#;

    fn kept(steps: &str, condition: &str, text: &str) -> bool {
        let rules = format!(
            r#"{{"Spell":{{"effects":[{steps},{{"If":{{"condition":{condition},"then":[{{"Draw":{{}}}}]}}}}]}}}}"#
        );
        let mut texts = vec![text.to_owned()];
        keep(&serde_json::from_str(&rules).unwrap(), &mut texts);
        !texts.is_empty()
    }

    #[rstest]
    #[case::both(TWO, &format!(r#"{{"All":[{A},{B}]}}"#), BOTH, true)]
    #[case::the_first_alone(TWO, A, BOTH, false)]
    #[case::the_second_alone(TWO, B, BOTH, false)]
    #[case::the_step_before(TWO, r#""Performed""#, BOTH, false)]
    #[case::two_sentences(
        TWO,
        B,
        "Sacrifice ~. Attach ~ to a creature you control. If you do, draw a card.",
        true
    )]
    #[case::a_choice_of_both(&format!(r#"{{"May":{{"effects":[{TWO}]}}}}"#), r#""Performed""#, BOTH, true)]
    #[case::a_part_of_a_choice(&format!(r#"{{"May":{{"effects":[{TWO}]}}}}"#), A, BOTH, false)]
    #[case::the_second_on_the_first(
        r#"{"Exile":{"what":"This","as":"a"}},{"Move":{"what":{"Bound":"a"},"to":"Hand","as":"b"}}"#,
        B,
        "Exile ~ and return it to your hand. If you do, draw a card.",
        true
    )]
    fn if_you_do_asks_for_all_that_was_asked(
        #[case] steps: &str,
        #[case] condition: &str,
        #[case] text: &str,
        #[case] expected: bool,
    ) {
        assert_eq!(kept(steps, condition, text), expected);
    }

    #[rstest]
    #[case::the_host("Attached", true)]
    #[case::the_aura("This", false)]
    fn that_creature_is_the_one_enchanted(#[case] of: &str, #[case] expected: bool) {
        let rules = format!(
            r#"{{"Triggered":{{"when":{{"StepBegins":{{"step":"Upkeep","whose":{{"ControllerOf":"Attached"}}}}}},"effects":[{{"DealDamage":{{"to":"Triggering","amount":{{"Stat":{{"of":"{of}","stat":"Power"}}}}}}}}]}}}}"#
        );
        let said = "At the beginning of the upkeep of enchanted creature's controller, ~ deals damage equal to that creature's power to that player.";
        let mut texts = vec![said.to_owned()];
        keep(&serde_json::from_str(&rules).unwrap(), &mut texts);
        assert_eq!(!texts.is_empty(), expected);
    }

    #[rstest]
    #[case::said("Destroy each other creature.", true)]
    #[case::not_said("Destroy each creature.", false)]
    #[case::a_part_of_a_word("Destroy each motherly creature.", false)]
    fn other_is_said(#[case] text: &str, #[case] expected: bool) {
        let rules = r#"{"Spell":{"effects":[{"Destroy":{"what":{"Each":[{"Type":"Creature"},"Other"]}}}]}}"#;
        let mut texts = vec![text.to_owned()];
        keep(&serde_json::from_str(rules).unwrap(), &mut texts);
        assert_eq!(!texts.is_empty(), expected);
    }

    #[rstest]
    #[case::a_card_that_pays(
        r#"{"FreeCast":{"cost":[{"ExileFromHand":{"filter":[{"Color":"Blue"},"Other"]}}]}}"#,
        "You may exile a blue card from your hand rather than pay ~'s mana cost."
    )]
    #[case::a_copied_one(
        r#"{"Replacement":{"by":{"AsCopy":{"of":[{"Type":"Creature"},"Other"]}},"when":{"Enters":{"what":["This"]}}}}"#,
        "You may have ~ enter as a copy of any creature on the battlefield."
    )]
    #[case::beside_this(
        r#"{"Triggered":{"when":{"Attacks":{"what":["This"]}},"if":{"Compare":{"left":{"Count":["Attacking","Other"]},"op":"Ge","right":2}},"effects":[{"Draw":{}}]}}"#,
        "Whenever ~ and at least two creatures attack, draw a card."
    )]
    fn other_goes_without_saying(#[case] rules: &str, #[case] text: &str) {
        let mut texts = vec![text.to_owned()];
        keep(&serde_json::from_str(rules).unwrap(), &mut texts);
        assert_eq!(texts.len(), 1);
    }
}
