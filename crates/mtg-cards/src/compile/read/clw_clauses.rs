//! clw: clauses the print puts in another place or folds into one: a static ability's condition at its other end, two
//! types a creature becomes in one phrase, the same step for several cards said once. `clw_phrases` applies the rules.

use super::clw_phrases::{Told, capital};

/// The end of a change that adds types.
const ADDED: [&str; 2] = [
    " in addition to its other creature types",
    " in addition to its other types",
];

/// "As long as C, ~ has flying" as "~ has flying as long as C", and "there are 1 or more artifact cards in your graveyard"
/// as "an artifact card is in your graveyard".
pub(super) fn condition_last(text: &str, told: &Told) -> Vec<String> {
    if !told.is_static {
        return Vec::new();
    }
    let mut out = Vec::new();
    let body = text.trim_end_matches('.');
    if let Some((condition, rule)) = body
        .strip_prefix("As long as ")
        .and_then(|rest| rest.split_once(", ~ "))
        && !rule.contains([',', '"'])
        && !condition.contains(['"', '~'])
    {
        out.push(format!("~ {rule} as long as {condition}."));
        // "As long as you control no other Allies" as "unless you control another Ally".
        if let Some(kind) = condition
            .strip_prefix("you control no other ")
            .and_then(super::clw_phrases::one_of)
        {
            out.push(format!("~ {rule} unless you control another {kind}."));
        }
        if let Some((kind, zone)) = condition
            .strip_prefix("there are 1 or more ")
            .or_else(|| condition.strip_prefix("there are one or more "))
            .and_then(|rest| rest.split_once(" cards in "))
            && !kind.contains(' ')
        {
            let article = super::triggers::article(kind);
            out.push(format!(
                "~ {rule} as long as {article} {kind} card is in {zone}."
            ));
            out.push(format!(
                "~ {rule} as long as there is {article} {kind} card in {zone}."
            ));
        }
    }
    if let Some((condition, cost)) = body
        .strip_prefix("If ")
        .and_then(|rest| rest.split_once(", ~ costs "))
        && cost.ends_with(" less to cast")
        && !cost.contains(',')
    {
        out.push(format!("~ costs {cost} if {condition}."));
        if let Some(rest) = condition.strip_prefix("a card left ") {
            out.push(format!("~ costs {cost} if one or more cards left {rest}."));
        }
    }
    out
}

/// "When enchanted creature dies, that player may" as "that creature's controller may": the event names no player.
pub(super) fn its_controller(text: &str, _: &Told) -> Vec<String> {
    let changed = text
        .split_once(" dies, that player ")
        .and_then(|(head, rest)| {
            let creature = head.contains("creature");
            (creature && !head.contains("player") && !head.contains("opponent"))
                .then(|| format!("{head} dies, that creature's controller {rest}"))
        });
    changed.into_iter().collect()
}

/// "Whenever ~ enters or a Detective you control is turned face up" with "and whenever" between its events.
pub(super) fn and_whenever(text: &str, _: &Told) -> Vec<String> {
    let Some((event, _)) = text.split_once(", ") else {
        return Vec::new();
    };
    let Some(at) = event.find(" enters or ") else {
        return Vec::new();
    };
    let second = &event[at + " enters or ".len()..];
    // A second event names its own object: "enters or attacks" is one object's.
    if !["a ", "an ", "another ", "it "]
        .iter()
        .any(|word| second.starts_with(word))
    {
        return Vec::new();
    }
    let changed = format!(
        "{} enters and whenever {}",
        &text[..at],
        &text[at + " enters or ".len()..]
    );
    vec![changed]
}

/// "each creature without first strike or haste" as "each creature that doesn't have first strike or haste".
pub(super) fn without(text: &str, _: &Told) -> Vec<String> {
    let mut out = Vec::new();
    for noun in ["creature", "permanent"] {
        for word in ["each ", "target ", "another "] {
            let from = format!("{word}{noun} without ");
            if text.contains(&from) {
                out.push(text.replacen(&from, &format!("{word}{noun} that doesn't have "), 1));
            }
        }
    }
    out
}

/// "Return A from your graveyard to your hand. Return B from your graveyard to your hand." as "Return A and B from your
/// graveyard to your hand."
pub(super) fn same_step(text: &str, _: &Told) -> Vec<String> {
    const TAIL: &str = " from your graveyard to your hand";
    if text.matches(TAIL).count() < 2 {
        return Vec::new();
    }
    let mut cards = Vec::new();
    let mut rest = text;
    let mut verb = "Return ";
    while let Some((card, after)) = rest
        .strip_prefix(verb)
        .and_then(|rest| rest.split_once(TAIL))
    {
        if card.contains([',', '.', '"']) || card.contains(" and ") {
            return Vec::new();
        }
        cards.push(card);
        let next = ["Return ", "Then return "].iter().find_map(|word| {
            after
                .strip_prefix(". ")
                .filter(|next| next.starts_with(word))
                .map(|next| (next, *word))
        });
        let Some((next, word)) = next else {
            rest = after;
            break;
        };
        (rest, verb) = (next, word);
    }
    match cards.as_slice() {
        [] | [_] => Vec::new(),
        [a, b] => vec![format!("Return {a} and {b}{TAIL}{rest}")],
        [first @ .., last] => vec![format!(
            "Return {}, and {last}{TAIL}{rest}",
            first.join(", ")
        )],
    }
}

/// Two types added one after the other said as one: "is a Spider in addition to its other creature types and is a Hero in
/// addition to its other creature types" as "is a Spider Hero in addition to its other types", "legendary" with them.
pub(super) fn types_at_once(text: &str, _: &Told) -> Vec<String> {
    let mut out = Vec::new();
    for verb in ["is ", "becomes "] {
        for (added, joint) in ADDED
            .iter()
            .flat_map(|added| [" and ", ", ", ", and "].map(|joint| (added, joint)))
        {
            for article in ["a ", "an "] {
                let middle = format!("{added}{joint}{verb}{article}");
                let Some((head, rest)) = text.split_once(&middle) else {
                    continue;
                };
                let Some((second, tail)) = ADDED
                    .iter()
                    .find_map(|added| rest.split_once(added))
                    .filter(|(second, _)| !second.contains(' '))
                else {
                    continue;
                };
                let Some((before, first)) = ["a ", "an "]
                    .iter()
                    .find_map(|article| head.rsplit_once(&format!(" {verb}{article}")))
                    .filter(|(_, first)| !first.contains(' '))
                else {
                    continue;
                };
                for (a, b) in [(first, second), (second, first)] {
                    let article = super::triggers::article(a);
                    out.push(format!(
                        "{before} {verb}{article} {a} {b}{}{tail}",
                        ADDED[1]
                    ));
                }
            }
        }
    }
    let lines: Vec<String> = out.iter().cloned().chain([text.to_owned()]).collect();
    for line in lines {
        for joint in [", and is a ", " and is a ", ", is a "] {
            if let Some((head, rest)) = line.split_once(&format!(" is legendary{joint}"))
                && let Some((kind, tail)) = ADDED.iter().find_map(|added| rest.split_once(added))
                && !kind.contains([',', '.'])
            {
                let head = head.trim_end_matches(',');
                out.push(format!("{head} is a legendary {kind}{}{tail}", ADDED[1]));
                out.push(format!(
                    "{head}, and is a legendary {kind}{}{tail}",
                    ADDED[1]
                ));
            }
        }
    }
    out
}

/// "has base power and toughness 4/4 and becomes a Rhino and gains trample" as "becomes a Rhino with base power and
/// toughness 4/4 and gains trample".
pub(super) fn becomes_with_base(text: &str, _: &Told) -> Vec<String> {
    let mut out = Vec::new();
    let mut changed = text.to_owned();
    while let Some((head, rest)) = changed.split_once(" has base power and toughness ") {
        let Some((size, rest)) = rest.split_once(" and becomes ") else {
            break;
        };
        let end = rest.find([',', '.', '\n']).unwrap_or(rest.len());
        let kind_end = rest[..end].find(" and ").unwrap_or(end);
        let (kind, tail) = rest.split_at(kind_end);
        if size.contains(' ') || !kind.starts_with('a') || kind.contains(" in addition ") {
            break;
        }
        changed = format!("{head} becomes {kind} with base power and toughness {size}{tail}");
        out.push(changed.clone());
    }
    out
}

/// "Each creature you control gets +2/+0" as "Creatures you control get +2/+0".
pub(super) fn all_of_them(text: &str, _: &Told) -> Vec<String> {
    const GROUPS: [(&str, &str); 6] = [
        ("ach creature you control ", "reatures you control "),
        (
            "ach creature that player controls ",
            "reatures that player controls ",
        ),
        (
            "ach creature your opponents control ",
            "reatures your opponents control ",
        ),
        ("ach artifact you control ", "rtifacts you control "),
        ("ach land you control ", "ands you control "),
        ("ach permanent you control ", "ermanents you control "),
    ];
    const VERBS: [(&str, &str); 3] = [("gets ", "get "), ("gains ", "gain "), ("has ", "have ")];
    let mut out = Vec::new();
    for (each, all) in GROUPS {
        for (one, many) in VERBS {
            let Some((head, rest)) = text.split_once(&format!("{each}{one}")) else {
                continue;
            };
            let sentence = rest.split(". ").next().unwrap_or(rest);
            // "each ... on it" is of each one alone.
            if sentence.contains(" it") || sentence.contains('"') {
                continue;
            }
            let (head, letter) = head.split_at(head.len().saturating_sub(1));
            let first = all_letter(each);
            let first = if letter == "E" {
                capital(first)
            } else {
                first.to_owned()
            };
            // The verbs after the first agree with the many.
            let rest = rest.replacen(" and gains ", " and gain ", 1).replacen(
                " and has ",
                " and have ",
                1,
            );
            out.push(format!("{head}{first}{all}{many}{rest}"));
        }
    }
    out
}

/// The first letter of the group's noun ("c" of "each creature").
fn all_letter(each: &str) -> &str {
    each.strip_prefix("ach ")
        .and_then(|noun| noun.get(..1))
        .unwrap_or_default()
}

/// A last imperative step in its own sentence: "... and destroy all creatures" as "... . Then destroy all creatures".
pub(super) fn last_step_apart(text: &str, _: &Told) -> Vec<String> {
    const VERBS: [&str; 7] = [
        "destroy ",
        "create ",
        "exile ",
        "proliferate",
        "investigate",
        "sacrifice ",
        "return ",
    ];
    VERBS
        .iter()
        .find_map(|verb| {
            let (head, rest) = text.rsplit_once(&format!(" and {verb}"))?;
            let alone = !rest.trim_end_matches('.').contains(['.', '"', '•']);
            let open = head.rsplit(['.', ':']).next().unwrap_or(head);
            // Under an "if", a "may" or a duration, the step is part of the clause.
            let under = ["If ", "if ", " may ", "ntil ", "When", "\"", "•"]
                .iter()
                .any(|word| open.contains(word));
            (alone && !under).then(|| {
                vec![
                    format!("{head}. Then {verb}{rest}"),
                    format!("{head}. {}{rest}", capital(verb)),
                    format!("{head}, then {verb}{rest}"),
                ]
            })
        })
        .unwrap_or_default()
}

/// A duration said at both ends of its sentence said once.
pub(super) fn turn_once(text: &str, _: &Told) -> Vec<String> {
    const TURN: &str = "until end of turn";
    let Some((head, rest)) = text.split_once("ntil end of turn, ") else {
        return Vec::new();
    };
    let (sentence, tail) = rest
        .split_once(". ")
        .map_or((rest, ""), |(one, tail)| (one, tail));
    let plain = sentence.trim_end_matches('.');
    plain
        .strip_suffix(TURN)
        .map(|plain| {
            let plain = plain.trim_end();
            let tail = if tail.is_empty() {
                ".".to_owned()
            } else {
                format!(". {tail}")
            };
            format!("{head}ntil end of turn, {plain}{tail}")
        })
        .into_iter()
        .collect()
}
