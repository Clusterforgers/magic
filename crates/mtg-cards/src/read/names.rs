//! The names steps give what they find ("exiled2") as words a card could print ("the second exiled card"): what a step
//! calls its find says how it was found, and an ordinal keeps two finds apart.

use serde_json::{Map, Value};

use super::Step;
use crate::ability::Ability;

/// Stands before the noun of the one a pass of a repeat is for.
const LOOP: &str = "that ";

/// The kinds of card and permanent a selector may name.
const KINDS: [&str; 8] = [
    "Artifact",
    "Battle",
    "Creature",
    "Enchantment",
    "Instant",
    "Land",
    "Planeswalker",
    "Sorcery",
];

/// The only card type `value` names, in small letters.
fn kind(value: &Value) -> Option<String> {
    fn walk(value: &Value, found: &mut Vec<String>) {
        match value {
            Value::Object(fields) => {
                for (key, inner) in fields {
                    match (key.as_str(), inner.as_str()) {
                        ("Not", _) => {}
                        ("Type", Some(name)) if KINDS.contains(&name) => {
                            found.push(name.to_ascii_lowercase());
                        }
                        _ => walk(inner, found),
                    }
                }
            }
            Value::Array(items) => items.iter().for_each(|item| walk(item, found)),
            _ => {}
        }
    }
    let mut found = Vec::new();
    walk(value, &mut found);
    found.dedup();
    match found.as_slice() {
        [only] => Some(only.clone()),
        _ => None,
    }
}

/// Whether the count of a step takes one thing at most.
fn one(step: &Map<String, Value>) -> bool {
    match step.get("count") {
        None => true,
        Some(Value::Object(bounds)) => bounds.get("max").is_some_and(|most| *most == 1),
        Some(count) => *count == 1,
    }
}

/// Whether the reference is about players.
fn players(of: &Value) -> bool {
    match of {
        Value::String(name) => matches!(
            name.as_str(),
            "EachPlayer" | "Opponents" | "OtherPlayers" | "R6501PlayersFromYou" | "R6602FromYou"
        ),
        Value::Object(fields) => {
            fields.contains_key("PlayersWhere") || fields.contains_key("OpponentsOf")
        }
        _ => false,
    }
}

/// What an object only noted is, as a noun without its article; `targets` are those of the ability that notes it.
fn noted(of: &Value, targets: &Value) -> Option<String> {
    let named = match of {
        Value::String(name) => match name.as_str() {
            "Triggering" => "one that triggered this",
            "Dealer" => "source of the damage",
            "Paid" => "one paid with",
            "ActivePlayer" => "player whose turn it was",
            _ => return None,
        },
        Value::Object(fields) if fields.contains_key("Arrived") => "card it became",
        Value::Object(fields) if fields.contains_key("SourceOf") => "source of that ability",
        Value::Object(fields) => {
            let at = usize::try_from(fields.get("Target")?.as_u64()?).ok()?;
            let what = targets.get(at)?.get("what")?;
            return Some(match what.as_str() {
                Some("Player" | "Opponent") => "targeted player".to_owned(),
                Some(_) => "target chosen".to_owned(),
                None => format!(
                    "targeted {}",
                    kind(what).unwrap_or_else(|| "object".to_owned())
                ),
            });
        }
        _ => return None,
    };
    Some(named.to_owned())
}

/// The thing a step finds, as a noun without its article, and whether it is more than one.
#[allow(clippy::too_many_lines)] // one arm for every shape
fn noun(variant: &str, key: &str, step: &Map<String, Value>, targets: &Value) -> (String, bool) {
    let null = Value::Null;
    let field = |name: &str| step.get(name).unwrap_or(&null);
    let one = one(step);
    let thing = |how: &str, else_kind: &str, of: &Value| {
        let zone = of.to_string();
        let card = of.get("Bound").is_some()
            || [
                r#""In":"Library""#,
                r#""In":"Graveyard""#,
                r#""In":"Hand""#,
                r#""In":"Exile""#,
                r#""Is":{"Bound""#,
            ]
            .iter()
            .any(|zone_name| zone.contains(zone_name));
        let what = match kind(of) {
            Some(kind) if card => format!("{kind} card"),
            Some(kind) => kind,
            None if card => "card".to_owned(),
            None => else_kind.to_owned(),
        };
        let what = format!("{how} {what}");
        if one {
            (what, false)
        } else {
            (format!("{what}s"), true)
        }
    };
    match (variant, key) {
        ("Choose" | "SeparatePiles", "rest_as") => ("others".to_owned(), true),
        ("SeparatePiles", _) => ("chosen pile".to_owned(), true),
        ("Choose" | "ChooseAtRandom", _) if players(field("from")) => (
            if one {
                "chosen player"
            } else {
                "chosen players"
            }
            .to_owned(),
            !one,
        ),
        ("Choose" | "ChooseAtRandom", _) => thing("chosen", "permanent", field("from")),
        ("ChooseValue", _) => {
            let kind = match field("kind") {
                Value::String(name) => super::generic::words(name),
                Value::Object(fields) => match fields.keys().next().map(String::as_str) {
                    Some("CardName") => "card name".to_owned(),
                    Some("Number") => "number".to_owned(),
                    Some("Options" | "OptionsNotNoted") => "option".to_owned(),
                    Some("CreatureTypeExcept" | "R113CreatureTypeOfNotNoted") => {
                        "creature type".to_owned()
                    }
                    Some("CardTypeOf") => "card type".to_owned(),
                    _ => "value".to_owned(),
                },
                _ => "value".to_owned(),
            };
            (format!("chosen {kind}"), false)
        }
        ("LookAtTop", _) if one => ("card looked at".to_owned(), false),
        ("LookAtTop", _) => ("cards looked at".to_owned(), true),
        ("Search" | "RevealUntil", "as" | "bind") => {
            let (what, many) = thing("found", "card", field("filter"));
            let what = if what.contains("card") {
                what
            } else if many {
                format!("{} cards", what.trim_end_matches('s'))
            } else {
                format!("{what} card")
            };
            (what, many)
        }
        ("RevealUntil" | "Reveal", _) => ("revealed cards".to_owned(), true),
        ("Mill", _) => ("milled cards".to_owned(), true),
        ("Exile" | "ExileTop" | "ExileHidden" | "ExileUntil", _) => {
            if one {
                ("exiled card".to_owned(), false)
            } else {
                ("exiled cards".to_owned(), true)
            }
        }
        ("Discard", _) if one => ("discarded card".to_owned(), false),
        ("Discard", _) => ("discarded cards".to_owned(), true),
        ("Sacrifice" | "SacrificeUpTo", _) => thing("sacrificed", "permanent", field("filter")),
        ("Destroy", _) => ("destroyed permanents".to_owned(), true),
        ("CreateToken" | "R6602CreateAttached", _) if one => ("created token".to_owned(), false),
        ("CreateToken" | "R6602CreateAttached" | "Amass", _) => ("created tokens".to_owned(), true),
        ("Populate", _) => ("created token".to_owned(), false),
        ("CopyCard" | "CopySpell" | "CopyAbility", _) => ("copy".to_owned(), false),
        ("CastFromZone", _) => ("spell cast this way".to_owned(), false),
        ("Move", _) => match field("to") {
            Value::String(to) if to == "Hand" => ("returned card".to_owned(), false),
            to if to.to_string().contains("Battlefield") => {
                ("permanent put onto the battlefield".to_owned(), false)
            }
            _ => ("moved card".to_owned(), false),
        },
        ("Manifest" | "Cloak", _) => ("face-down creature".to_owned(), false),
        ("Draw", _) => ("drawn cards".to_owned(), true),
        ("RememberValue" | "R114StoreValue", _) => ("remembered number".to_owned(), false),
        ("Remember", _) => ("remembered objects".to_owned(), true),
        ("Let", _) => ("counted number".to_owned(), false),
        ("FlipCoin", _) => ("number of flips won".to_owned(), false),
        ("RepeatEach", _) if players(field("over")) => (format!("{LOOP}player"), false),
        ("RepeatEach", _) => (
            format!(
                "{LOOP}{}",
                kind(field("over")).unwrap_or_else(|| "one".to_owned())
            ),
            false,
        ),
        ("Bind", _) => {
            let of = field("what");
            if of.get("ControllerOf").is_some() || of.get("OwnerOf").is_some() || players(of) {
                return ("noted player".to_owned(), false);
            }
            if let Some(what) = noted(of, targets) {
                return (what, false);
            }
            let (what, many) = thing("noted", "object", of);
            if field("what").get("Each").is_some() || step.get("adds").is_some() {
                (format!("{}s", what.trim_end_matches('s')), true)
            } else {
                (what, many)
            }
        }
        ("Vote", "tally") => ("votes cast".to_owned(), true),
        ("Vote", _) => ("voted choice".to_owned(), false),
        ("Continuous", _) => ("changed permanents".to_owned(), true),
        ("Tap", _) => ("tapped permanents".to_owned(), true),
        ("Untap", _) => ("untapped permanents".to_owned(), true),
        ("PhaseOut", _) => ("phased-out permanents".to_owned(), true),
        _ => ("noted objects".to_owned(), true),
    }
}

/// The keys under which a step gives a name.
const KEYS: [&str; 10] = [
    "as",
    "bind",
    "rest_as",
    "chosen_as",
    "revealed_as",
    "exiled_as",
    "slot",
    "won_as",
    "excess_as",
    "tally",
];

/// Every name the steps of `value` give with its noun, in the order they are given.
fn given(value: &Value, variant: &str, targets: &Value, found: &mut Vec<(String, String)>) {
    match value {
        Value::Object(fields) => {
            let targets = fields
                .get("targets")
                .filter(|own| own.is_array())
                .unwrap_or(targets);
            let names = KEYS
                .iter()
                .filter_map(|key| Some((*key, fields.get(*key)?.as_str()?)));
            let reads = variant == "Remembered" || variant == "ChosenAs";
            for (key, name) in names.filter(|_| !reads) {
                if !found.iter().any(|(known, _)| known == name) {
                    found.push((name.to_owned(), noun(variant, key, fields, targets).0));
                }
            }
            for (key, inner) in fields {
                let tag = key.starts_with(|letter: char| letter.is_ascii_uppercase());
                given(inner, if tag { key } else { variant }, targets, found);
            }
        }
        Value::Array(items) => items
            .iter()
            .for_each(|item| given(item, variant, targets, found)),
        _ => {}
    }
}

/// Whether the repeat that gives `name` stands inside another.
fn nested(value: &Value, name: &str, inside: bool) -> bool {
    match value {
        Value::Object(fields) => fields.iter().any(|(key, inner)| {
            let repeat = key == "RepeatEach";
            (repeat && inside && inner.get("as").is_some_and(|own| own == name))
                || nested(inner, name, inside || repeat)
        }),
        Value::Array(items) => items.iter().any(|item| nested(item, name, inside)),
        _ => false,
    }
}

/// "second", "third" for the finds of one kind after the first.
fn ordinal(at: usize) -> String {
    const WORDS: [&str; 5] = ["second", "third", "fourth", "fifth", "sixth"];
    WORDS
        .get(at.saturating_sub(1))
        .map_or_else(|| format!("{}th", at + 1), |word| (*word).to_owned())
}

/// The words for a name no step of the ability gives: the engine or another ability gave it.
fn other_name(name: &str) -> String {
    let plain = name
        .trim_end_matches(|letter: char| letter.is_ascii_digit())
        .replace(['_', '~'], " ");
    let player = ["player", "opponent", "opp", "damager", "foe"];
    if player.contains(&plain.as_str()) {
        "that player".to_owned()
    } else {
        format!("the {plain} ones")
    }
}

/// Whether the text between quotes is a name a step gave, not a text of its own.
fn is_name(text: &str) -> bool {
    text.starts_with(|letter: char| letter.is_ascii_lowercase())
        && text.chars().all(|letter| {
            letter.is_ascii_lowercase() || letter.is_ascii_digit() || "_~".contains(letter)
        })
}

/// The names in the steps of `ability` as words.
pub(super) fn worded(ability: &Ability, steps: &mut [Step]) {
    if !steps.iter().any(|step| step.text.contains('\u{201c}')) {
        return;
    }
    let Ok(rules) = serde_json::to_value(ability) else {
        return;
    };
    let mut found = Vec::new();
    given(&rules, "", &Value::Null, &mut found);
    let mut words: Vec<(String, String, bool)> = Vec::new();
    let said = |phrase: &str| steps.iter().any(|step| step.text.contains(phrase));
    for (at, (name, noun)) in found.iter().enumerate() {
        if let Some(one) = noun.strip_prefix(LOOP) {
            // "that player" may be the player of the event as well, and a repeat may stand inside another.
            let inside = found.iter().take(at).any(|(_, other)| other == noun)
                && nested(&rules, name, false);
            let phrase = if inside {
                format!("the {one} of the inner repeat")
            } else if said(noun) {
                format!("the {one} of this repeat")
            } else {
                noun.clone()
            };
            words.push((name.clone(), phrase, false));
            continue;
        }
        let before = found.iter().take(at).filter(|(_, other)| other == noun);
        let place = before.count();
        words.push(if place == 0 {
            (name.clone(), format!("the {noun}"), true)
        } else {
            (
                name.clone(),
                format!("the {} {noun}", ordinal(place)),
                false,
            )
        });
    }
    for step in steps {
        step.text = renamed(&step.text, &words);
    }
}

/// `text` with the words for each name; a name given in the same breath as its find is left out while its words say so.
fn renamed(text: &str, words: &[(String, String, bool)]) -> String {
    let mut out = String::new();
    let mut rest = text;
    while let Some(open) = rest.find('\u{201c}') {
        let (before, quoted) = rest.split_at(open);
        let inner = &quoted['\u{201c}'.len_utf8()..];
        let end = inner.find('\u{201d}');
        let Some((name, after)) = end
            .map(|end| (&inner[..end], &inner[end + '\u{201d}'.len_utf8()..]))
            .filter(|(name, _)| is_name(name))
        else {
            out.push_str(before);
            out.push('\u{201c}');
            rest = inner;
            continue;
        };
        out.push_str(before);
        let known = words.iter().find(|(known, ..)| known == name);
        let phrase = known.map_or_else(|| other_name(name), |(_, phrase, _)| phrase.clone());
        let first = known.is_some_and(|(.., first)| *first);
        rest = after;
        if first {
            let given = [", called ", ", and the others ", ", all of them ", " as "];
            if let Some(lead) = given.iter().find(|lead| out.ends_with(**lead))
                && (*lead != " as " || out.starts_with("remember "))
            {
                out.truncate(out.len() - lead.len());
                continue;
            }
        }
        out.push_str(&phrase);
    }
    out.push_str(rest);
    out
}

#[cfg(test)]
mod tests {
    //! Goal: a name a step gives what it finds is shown as words that say how it was found; two finds of one kind are told
    //! apart, and the players of a repeat are "that player" unless the event has a player of its own.
    use rstest::rstest;

    use crate::ability::Ability;
    use crate::read::ability_steps;

    #[rstest]
    #[case::searched(
        r#"{"Spell":{"effects":[{"Search":{"filter":[{"Type":"Creature"}],"as":"x7"}},{"Move":{"what":{"Bound":"x7"},"to":"Hand"}}]}}"#,
        &["search your library for a creature card", "return the found creature card to its owner's hand"]
    )]
    #[case::two_of_a_kind(
        r#"{"Spell":{"effects":[{"Choose":{"from":{"Each":[{"Type":"Land"}]},"as":"a1"}},{"Choose":{"from":{"Each":[{"Type":"Land"}]},"as":"a2"}},{"Destroy":{"what":{"Bound":"a1"}}},{"Destroy":{"what":{"Bound":"a2"}}}]}}"#,
        &["choose one land", "choose one land, called the second chosen land", "destroy the chosen land", "destroy the second chosen land"]
    )]
    #[case::players_of_a_repeat(
        r#"{"Spell":{"effects":[{"RepeatEach":{"over":"EachPlayer","as":"p","effects":[{"Draw":{"who":{"Bound":"p"}}}]}}]}}"#,
        &["for each player (all choose first, then all of it happens at once):", "that player draws a card"]
    )]
    #[case::beside_the_player_of_the_event(
        r#"{"Triggered":{"when":{"StepBegins":{"step":"Upkeep"}},"effects":[{"GainLife":{"who":"Triggering","amount":1}},{"RepeatEach":{"over":"Opponents","as":"p","effects":[{"Draw":{"who":{"Bound":"p"}}}]}}]}}"#,
        &["when: the beginning of each player's upkeep", "that player gains 1 life", "for each opponent (all choose first, then all of it happens at once):", "the player of this repeat draws a card"]
    )]
    fn a_name_is_said_as_it_was_found(#[case] json: &str, #[case] shown: &[&str]) {
        let ability: Ability = serde_json::from_str(json).unwrap();
        let steps = ability_steps(&ability);
        let texts: Vec<&str> = steps.iter().map(|step| step.text.as_str()).collect();
        assert_eq!(texts, shown);
    }
}
