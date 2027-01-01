//! clw: a fact about an object said in the event or as its condition, damage that is prevented said of the one it would
//! be dealt to, and words a joined sentence repeats. `clw_phrases` applies the rules.

use super::clw_phrases::Told;
use super::subtypes::plural_subtype;
use crate::seek::Seek as _;

/// "Whenever another creature that has a +1/+1 counter on it dies" as "Whenever another creature dies, if it had a +1/+1
/// counter on it": a creature that died is looked at as it was.
pub(super) fn if_it_had(text: &str, _: &Told) -> Vec<String> {
    let changed = text.cut_once(" dies, ").and_then(|(event, effect)| {
        let whenever = event.starts_with("When") && !event.contains([',', '"']);
        let (group, fact) = ["that has ", "that's "].iter().find_map(|word| {
            let (group, fact) = event.cut_once(&format!(" {word}"))?;
            let was = if *word == "that's " { "was" } else { "had" };
            Some((group, format!("{was} {fact}")))
        })?;
        // The group's controller may stand after its quality.
        let (fact, group) = fact
            .strip_suffix(" you control")
            .map_or((fact.as_str(), group.to_owned()), |fact| {
                (fact, format!("{group} you control"))
            });
        let one =
            !group.contains(" or ") && !effect.starts_with("if ") && !effect.contains(", if ");
        (whenever && one).then(|| format!("{group} dies, if it {fact}, {effect}"))
    });
    changed.into_iter().collect()
}

/// "~ can't be blocked as long as C" as "~ can't be blocked if C".
pub(super) fn can_not_if(text: &str, told: &Told) -> Vec<String> {
    let mut parts = text.split(" as long as ");
    let (Some(rule), Some(condition), None) = (parts.next(), parts.next(), parts.next()) else {
        return Vec::new();
    };
    let plain = told.is_static && rule.starts_with("~ can't ") && !text.contains('"');
    plain
        .then(|| format!("{rule} if {condition}"))
        .into_iter()
        .collect()
}

/// "if ~ is a creature, ~ gets" as "if ~ is a creature, it gets".
pub(super) fn if_it_is(text: &str, _: &Told) -> Vec<String> {
    let Some((head, rest)) = text.cut_once("if ~ ") else {
        return Vec::new();
    };
    let changed = rest
        .cut_once(", ~ ")
        .filter(|(fact, _)| !fact.contains([',', '.', '"']));
    changed
        .map(|(fact, does)| format!("{head}if ~ {fact}, it {does}"))
        .into_iter()
        .collect()
}

/// "that creature's toughness" as "the exiled card's toughness", after the exile of a card.
pub(super) fn the_exiled_card(text: &str, told: &Told) -> Vec<String> {
    let card = text.starts_with("Exile target creature card ") && told.targets == 1;
    ["power", "toughness", "mana value"]
        .iter()
        .filter(|_| card)
        .map(|size| {
            (
                format!("that creature's {size}"),
                format!("the exiled card's {size}"),
            )
        })
        .filter(|(old, _)| text.contains(old))
        .map(|(old, new)| text.swap_all(&old, &new))
        .collect()
}

/// "there are five or more +1/+1 counters on it" as "it has five or more +1/+1 counters on it".
pub(super) fn has_counters(text: &str, _: &Told) -> Vec<String> {
    let Some((head, rest)) = text.cut_once("there are ") else {
        return Vec::new();
    };
    ["~", "it"]
        .iter()
        .find_map(|object| {
            let (count, tail) = rest.cut_once(&format!(" counters on {object}"))?;
            let plain = count.contains(" or more ") && !count.contains([',', '.']);
            let ends = tail.starts_with([',', '.', ' ']);
            (plain && ends).then(|| format!("{head}{object} has {count} counters on it{tail}"))
        })
        .into_iter()
        .collect()
}

/// "sacrifice an Egg you control" as "sacrifice an Egg": nobody sacrifices what another controls.
pub(super) fn sacrifice_own(text: &str, _: &Told) -> Vec<String> {
    let Some((head, rest)) = text.cut_once("acrifice a") else {
        return Vec::new();
    };
    let Some((kind, tail)) = rest.cut_once(" you control") else {
        return Vec::new();
    };
    let plain = !kind.contains([',', '.', '"']) && kind.split(' ').count() <= 3;
    let mut out = Vec::new();
    if plain && !tail.starts_with(" with") && !tail.starts_with(" of") {
        out.push(format!("{head}acrifice a{kind}{tail}"));
    }
    out
}

/// "if you control an Egg" as "if you control one or more Eggs".
pub(super) fn one_or_more_of(text: &str, _: &Told) -> Vec<String> {
    let changed = ["if you control an ", "if you control a "]
        .iter()
        .find_map(|words| {
            let (head, rest) = text.split_once(words)?;
            let (kind, tail) = rest.cut_once(", ")?;
            (!kind.contains(' ')).then(|| {
                format!(
                    "{head}if you control one or more {}, {tail}",
                    plural_subtype(kind)
                )
            })
        });
    changed.into_iter().collect()
}

/// "Prevent that damage if a source you control would deal damage to a creature you control." as "Prevent all damage that
/// would be dealt to creatures you control by sources you control."
pub(super) fn prevent_all(text: &str, told: &Told) -> Vec<String> {
    let changed = text
        .strip_prefix("Prevent that damage if ")
        .filter(|_| told.is_static || !text.contains("target"))
        .and_then(|rest| rest.strip_suffix('.')?.cut_once(" would deal "))
        .and_then(|(source, dealt)| {
            let (damage, to) = dealt.cut_once(" to ")?;
            if !matches!(damage, "damage" | "combat damage" | "noncombat damage") {
                return None;
            }
            let by = if source == "a source" {
                String::new()
            } else {
                format!(" by {}", many(source)?)
            };
            let to = match to {
                "a permanent or player" => String::new(),
                "you" | "~" | "enchanted creature" | "equipped creature" => format!(" to {to}"),
                _ => format!(" to {}", many(to)?),
            };
            Some(format!("Prevent all {damage} that would be dealt{to}{by}."))
        });
    changed.into_iter().collect()
}

/// "a creature you control" as "creatures you control", "a sorcery or instant spell" as "instant and sorcery spells"; what
/// is one object stays.
fn many(one: &str) -> Option<String> {
    if matches!(
        one,
        "an instant or sorcery spell" | "a sorcery or instant spell"
    ) {
        return Some("instant and sorcery spells".to_owned());
    }
    let group = match one.strip_prefix("a ").or_else(|| one.strip_prefix("an ")) {
        Some(group) if !group.contains(" or ") && !group.contains(',') => group,
        Some(_) => return None,
        None => {
            return matches!(one, "~" | "enchanted creature" | "equipped creature")
                .then(|| one.to_owned());
        }
    };
    let nouns = ["source", "creature", "permanent", "artifact", "land"];
    let at = group.split(' ').position(|word| nouns.contains(&word))?;
    let mut words: Vec<String> = group.split(' ').map(str::to_owned).collect();
    words[at] = plural_subtype(&words[at]);
    Some(words.join(" ").swap_all(" that's ", " that are "))
}

/// "Each spell that's green and/or red you cast" as "Each spell you cast that's red or green".
pub(super) fn spell_of_colors(text: &str, _: &Told) -> Vec<String> {
    let changed = text
        .cut_once("pell that's ")
        .and_then(|(head, rest)| Some((head, rest.cut_once(" you cast ")?)))
        .and_then(|(head, (colors, tail))| {
            let (a, b) = colors
                .cut_once(" and/or ")
                .or_else(|| colors.cut_once(" or "))?;
            (!a.contains(' ') && !b.contains(' ')).then(|| {
                [
                    format!("{head}pell you cast that's {a} or {b} {tail}"),
                    format!("{head}pell you cast that's {b} or {a} {tail}"),
                ]
            })
        });
    changed.into_iter().flatten().collect()
}

/// "All creatures lose flying and lose islandwalk" as "lose flying and islandwalk".
pub(super) fn verb_once(text: &str, _: &Told) -> Vec<String> {
    let mut out = Vec::new();
    for verb in ["lose ", "loses ", "gain ", "gains ", "have "] {
        let Some((head, second)) = text.cut_once(&format!(" and {verb}")) else {
            continue;
        };
        let Some((_, first)) = head.rsplit_once(&format!(" {verb}")) else {
            continue;
        };
        // Life is lost by a player, a keyword by a creature.
        let keyword = |word: &str| {
            let word = word.trim_end_matches('.');
            !word.contains([',', '.', '"'])
                && !word.contains(" life")
                && word.split(' ').count() <= 2
        };
        let next = second.split(" until ").next().unwrap_or(second);
        if keyword(first) && keyword(next) {
            out.push(format!("{head} and {second}"));
        }
    }
    out
}

/// "Creatures you control gain hexproof until end of turn, then creatures you control can't be blocked this turn." with
/// the group said once.
pub(super) fn group_once(text: &str, _: &Told) -> Vec<String> {
    const AGAIN: &str = " until end of turn, then creatures you control can't ";
    let Some((head, rest)) = text.split_once(AGAIN) else {
        return Vec::new();
    };
    let last = head.rsplit(['.', ':']).next().unwrap_or(head).trim_start();
    let same = last.starts_with("Creatures you control ") && !last.contains(',');
    same.then(|| format!("{head} until end of turn and can't {rest}"))
        .into_iter()
        .collect()
}

/// "each opponent may search ... and puts that card onto the battlefield and shuffle" with the shuffle in its own words.
pub(super) fn who_searched(text: &str, _: &Told) -> Vec<String> {
    const OLD: &str = " and puts that card onto the battlefield and shuffle.";
    let Some(head) = text.strip_suffix(OLD) else {
        return Vec::new();
    };
    if !head.contains("each ")
        || !head.contains(" may search their library for a")
        || head.contains(". ")
    {
        return Vec::new();
    }
    ["it", "that card"]
        .iter()
        .map(|card| {
            format!(
                "{head} and put {card} onto the battlefield. Then each player who searched their library this way shuffles."
            )
        })
        .collect()
}

/// A duration before a change that gives a quoted ability said after the quote: `~ becomes a 1/1 creature with "..."
/// until end of turn.`
pub(super) fn turn_after_quote(text: &str, _: &Told) -> Vec<String> {
    let Some((head, rest)) = text.cut_once("Until end of turn, ~ becomes ") else {
        return Vec::new();
    };
    let Some((change, tail)) = rest.cut_once(".\"") else {
        return Vec::new();
    };
    let tail = tail.strip_prefix('.').unwrap_or(tail);
    if change.matches('"').count() != 1
        || change.contains(". ")
        || !(tail.is_empty() || tail.starts_with(' '))
    {
        return Vec::new();
    }
    vec![format!(
        "{head}~ becomes {change}\" until end of turn.{tail}"
    )]
}

/// "return an Elf or land card" as "return a land card or Elf card".
pub(super) fn card_or_card(text: &str, _: &Told) -> Vec<String> {
    let mut out = Vec::new();
    for article in [" a ", " an "] {
        let Some((head, rest)) = text.split_once(article) else {
            continue;
        };
        let Some((kinds, tail)) = rest.cut_once(" card") else {
            continue;
        };
        let Some((a, b)) = kinds.cut_once(" or ") else {
            continue;
        };
        if a.contains(' ')
            || b.contains(' ')
            || !(tail.starts_with(' ') || tail.starts_with([',', '.']))
        {
            continue;
        }
        for (a, b) in [(a, b), (b, a)] {
            let article = super::triggers::article(a);
            out.push(format!("{head} {article} {a} card or {b} card{tail}"));
            out.push(format!(
                "{head} {article} {a} card or {} {b} card{tail}",
                super::triggers::article(b)
            ));
        }
    }
    out
}

/// "S and draw a card unless you do." after a step that is no choice as "S. If you can't, draw a card."
pub(super) fn if_you_can_not(text: &str, _: &Told) -> Vec<String> {
    let Some(head) = text.strip_suffix(" unless you do.") else {
        return Vec::new();
    };
    let Some((head, step)) = head.rsplit_once(" and draw ") else {
        return Vec::new();
    };
    (!head.contains(" may "))
        .then(|| format!("{head}. If you can't, draw {step}."))
        .into_iter()
        .collect()
}

/// "~ can block only noncreature or nonartifact permanents" as "~ can't block artifact creatures": what is neither is an
/// artifact and a creature.
pub(super) fn can_not_block(text: &str, _: &Told) -> Vec<String> {
    let changed = text
        .strip_prefix("~ can block only noncreature or non")
        .and_then(|rest| rest.strip_suffix(" permanents."))
        .filter(|kind| !kind.contains([' ', ',']));
    changed
        .map(|kind| format!("~ can't block {kind} creatures."))
        .into_iter()
        .collect()
}
