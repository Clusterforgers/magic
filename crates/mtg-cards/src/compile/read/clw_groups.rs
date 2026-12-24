//! clw: how a sentence names the groups, the players and the amounts it speaks of: two groups that differ in one word
//! said as one, "they" and "that player", "for each" and "where X is", a quality of the enchanted permanent said by its
//! name. `clw_phrases` applies the rules.

use super::clw_phrases::{Told, capital, one_of, phrase};

/// The kinds of cards and permanents whose plural only adds an "s".
const KINDS: [&str; 5] = ["creature", "artifact", "enchantment", "land", "permanent"];

/// "Whenever ~, another creature you control, or another artifact you control enters" as "Whenever ~ or another creature
/// or artifact you control enters", and two groups that differ in the keyword they have: the card itself, and one group
/// with the one word that differs said for both.
pub(super) fn one_group(text: &str, _: &Told) -> Vec<String> {
    let Some(rest) = text.strip_prefix("Whenever ") else {
        return Vec::new();
    };
    let Some((list, third)) = rest.split_once(", or ") else {
        return Vec::new();
    };
    let Some((first, second)) = list.split_once(", ") else {
        return Vec::new();
    };
    if second.contains(", ") {
        return Vec::new();
    }
    let words_after: Vec<&str> = third.split(' ').collect();
    // The groups, and what follows the third of them.
    let (a, b, tail) = if first == "~" {
        let words: Vec<&str> = second.split(' ').collect();
        if words_after.len() <= words.len() {
            return Vec::new();
        }
        let (group, tail) = words_after.split_at(words.len());
        (words, group.to_vec(), tail.join(" "))
    } else if words_after.first() == Some(&"~") {
        (
            first.split(' ').collect(),
            second.split(' ').collect(),
            words_after[1..].join(" "),
        )
    } else {
        return Vec::new();
    };
    let differ: Vec<usize> = (0..a.len().min(b.len()))
        .filter(|&at| a[at] != b[at])
        .collect();
    let &[at] = differ.as_slice() else {
        return Vec::new();
    };
    // A noun or a keyword at the end of its "with": the words around it are of both.
    let noun = |word: &str| KINDS.contains(&word) || word.starts_with(char::is_uppercase);
    let own = noun(a[at]) && noun(b[at]) || at + 1 == a.len() && at > 0 && a[at - 1] == "with";
    if a.len() != b.len() || !own {
        return Vec::new();
    }
    [(a[at], b[at]), (b[at], a[at])]
        .iter()
        .map(|(x, y)| {
            let either = format!("{x} or {y}");
            let mut group = a.clone();
            group[at] = &either;
            format!("Whenever ~ or {} {tail}", group.join(" "))
        })
        .collect()
}

/// "they lose 1 life" as "that player loses 1 life", after an event or a step that names one player.
pub(super) fn that_player_does(text: &str, _: &Told) -> Vec<String> {
    const VERBS: [(&str, &str); 7] = [
        ("lose ", "loses "),
        ("discard ", "discards "),
        ("sacrifice ", "sacrifices "),
        ("draw ", "draws "),
        ("gain ", "gains "),
        ("mill ", "mills "),
        ("get ", "gets "),
    ];
    let Some((head, rest)) = text.split_once(" to a player, they ") else {
        return Vec::new();
    };
    VERBS
        .iter()
        .find_map(|(they, one)| {
            let rest = rest.strip_prefix(they)?;
            Some(format!("{head} to a player, that player {one}{rest}"))
        })
        .into_iter()
        .collect()
}

/// "Enchanted creature is ... as long as enchanted permanent is a land" as "Enchanted land is ...": the condition is the
/// permanent's name.
pub(super) fn enchanted_kind(text: &str, told: &Told) -> Vec<String> {
    if !told.is_static {
        return Vec::new();
    }
    let trimmed = text.trim_end_matches('.');
    for kind in ["land", "artifact", "creature", "enchantment"] {
        for article in ["a", "an"] {
            let condition = format!(" as long as enchanted permanent is {article} {kind}");
            if let Some(head) = trimmed.strip_suffix(&condition)
                && let Some(rest) = head
                    .strip_prefix("Enchanted creature ")
                    .or_else(|| head.strip_prefix("Enchanted permanent "))
            {
                return vec![format!("Enchanted {kind} {rest}.")];
            }
        }
    }
    Vec::new()
}

/// "no opponent controls a creature" as "your opponents control no creatures".
pub(super) fn opponents_control_none(text: &str, _: &Told) -> Vec<String> {
    let changed = KINDS.iter().find_map(|kind| {
        ["a", "an"].iter().find_map(|article| {
            let from = format!("no opponent controls {article} {kind}");
            let (head, tail) = text.split_once(&from)?;
            // "a creature with flying" keeps its words.
            (tail.is_empty() || tail.starts_with([',', '.']))
                .then(|| format!("{head}your opponents control no {kind}s{tail}"))
        })
    });
    changed.into_iter().collect()
}

/// "each card that's artifact and/or creature" as "each artifact and creature card".
pub(super) fn each_card_of_kinds(text: &str, _: &Told) -> Vec<String> {
    let changed = text
        .split_once("each card that's ")
        .and_then(|(head, rest)| {
            let mut words = rest.splitn(4, ' ');
            let (a, joint, b, tail) = (words.next()?, words.next()?, words.next()?, words.next()?);
            (joint == "and/or").then(|| {
                vec![
                    format!("{head}each {a} and {b} card {tail}"),
                    format!("{head}each {b} and {a} card {tail}"),
                ]
            })
        });
    changed.unwrap_or_default()
}

/// "Untap all creatures you control. Each creature you control gains flying" as "They gain flying".
pub(super) fn all_then_they(text: &str, _: &Told) -> Vec<String> {
    let Some((first, second)) = text.split_once(". ") else {
        return Vec::new();
    };
    let second = second.strip_prefix("Then ").unwrap_or(second);
    let Some(second) = second
        .strip_prefix("Each creature you control ")
        .or_else(|| second.strip_prefix("each creature you control "))
        .or_else(|| second.strip_prefix("Creatures you control "))
    else {
        return Vec::new();
    };
    // The first sentence is about all of them, and about nothing else.
    if !first.ends_with(" all creatures you control") || first.matches("creatures").count() != 1 {
        return Vec::new();
    }
    let second = second.strip_prefix("also ").unwrap_or(second);
    let rest = ["gains ", "gain "]
        .iter()
        .find_map(|verb| second.strip_prefix(verb));
    rest.into_iter()
        .flat_map(|rest| {
            [
                format!("{first}. They gain {rest}"),
                format!("{first}. Those creatures gain {rest}"),
            ]
        })
        .collect()
}

/// A static ability's "if there are" as "as long as there are", and "as long as it's your turn" as "during your turn".
pub(super) fn static_times(text: &str, told: &Told) -> Vec<String> {
    if !told.is_static {
        return Vec::new();
    }
    let mut out = Vec::new();
    if text.contains(" to cast if ") {
        out.push(text.replacen(" to cast if ", " to cast as long as ", 1));
    }
    if text.contains(" as long as it's your turn") {
        out.push(text.replacen(" as long as it's your turn", " during your turn", 1));
    }
    out
}

/// "Each permanent your opponents control can't" as "Permanents your opponents control can't".
pub(super) fn each_as_all(text: &str, _: &Told) -> Vec<String> {
    let changed = text.strip_prefix("Each ").and_then(|rest| {
        let (kind, rest) = rest.split_once(' ')?;
        let (group, _) = rest.split_once(" can't ")?;
        let whole =
            KINDS.contains(&kind) && !group.contains([',', '.', '"']) && !group.contains(" it");
        whole.then(|| format!("{}s {rest}", capital(kind)))
    });
    changed.into_iter().collect()
}

/// The quoted ability of a copy after its keyword: "except it has haste and "At the beginning of ..."".
pub(super) fn keyword_before_quote(text: &str, _: &Told) -> Vec<String> {
    let changed = text
        .split_once("except it has \"")
        .and_then(|(head, rest)| {
            let (quote, tail) = rest.split_once('"')?;
            let keyword = tail.strip_prefix(" and it has ")?;
            let (keyword, tail) = phrase(keyword);
            let quote = quote.trim_end_matches('.');
            (!keyword.contains(' ')).then(|| {
                format!(
                    "{head}except it has {keyword} and \"{quote}.\"{}",
                    tail.trim_start_matches('.')
                )
            })
        });
    changed.into_iter().collect()
}

/// "Draw two cards and each opponent may scry 1" as "You draw two cards. Then each opponent may scry 1".
pub(super) fn others_after_you(text: &str, _: &Told) -> Vec<String> {
    let mut out = Vec::new();
    for joint in [
        " and each opponent ",
        ". Each opponent ",
        ". Then each opponent ",
    ] {
        if let Some((head, rest)) = text.split_once(joint) {
            out.push(format!("{head}. Then each opponent {rest}"));
            out.push(format!("{head}. Each opponent {rest}"));
        }
    }
    for from in out.clone().iter().map(String::as_str).chain([text]) {
        for lead in ["", ": "] {
            let draw = format!("{lead}Draw ");
            let opens = if lead.is_empty() {
                from.starts_with(&draw)
            } else {
                from.contains(&draw)
            };
            if opens {
                out.push(from.replacen(&draw, &format!("{lead}You draw "), 1));
            }
        }
    }
    out
}

/// "All Forests have base power and toughness 1/1 and are creatures in addition to their other types" as "All Forests are
/// 1/1 creatures that are still lands".
pub(super) fn still_lands(text: &str, _: &Told) -> Vec<String> {
    const LANDS: [&str; 6] = [
        "Forests",
        "Islands",
        "Mountains",
        "Plains",
        "Swamps",
        "lands",
    ];
    let changed = text
        .split_once(" have base power and toughness ")
        .and_then(|(head, rest)| {
            let tail = " and are creatures in addition to their other types";
            let (size, tail) = rest.split_once(tail)?;
            let land = head.split(' ').any(|word| LANDS.contains(&word));
            (land && !size.contains(' '))
                .then(|| format!("{head} are {size} creatures that are still lands{tail}"))
        });
    changed.into_iter().collect()
}

/// "gets +X/+0. X is the number of Elves you control and has first strike" as "has first strike and gets +X/+0, where X
/// is the number of Elves you control": the value of X stands after the change it is of.
pub(super) fn keyword_before_x(text: &str, _: &Told) -> Vec<String> {
    let changed = [". X is ", ". Then x is ", " and x is ", ", where X is "]
        .iter()
        .find_map(|joint| {
            let (head, rest) = text.split_once(joint)?;
            let (subject, size) = head.split_once(" gets ")?;
            let (value, keyword) = rest.trim_end_matches('.').rsplit_once(" and has ")?;
            (!size.contains(' ') && !keyword.contains([' ', ',', '"'])
                || keyword == "first strike"
                || keyword == "double strike")
                .then(|| format!("{subject} has {keyword} and gets {size}, where X is {value}."))
        });
    changed.into_iter().collect()
}

/// "gets +X/+0 ..., where X is the number of Elves you control" as "gets +1/+0 for each Elf you control ...".
pub(super) fn size_for_each(text: &str, _: &Told) -> Vec<String> {
    let Some((head, rest)) = text.split_once(", where X is the number of ") else {
        return Vec::new();
    };
    let (group, tail) = phrase(rest);
    if group.contains(" plus ") || group.contains(" times ") {
        return Vec::new();
    }
    let one = if let Some((kinds, place)) = group.split_once(" cards ") {
        Some(format!("{kinds} card {place}"))
    } else {
        let (noun, place) = group.split_once(' ').unwrap_or((group, ""));
        (!group.contains(" and "))
            .then_some(())
            .and_then(|()| one_of(noun))
            .map(|noun| format!("{noun} {place}"))
    };
    let Some(one) = one else {
        return Vec::new();
    };
    let one = one.trim_end();
    for (size, unit) in [
        ("+X/+X", "+1/+1"),
        ("+X/+0", "+1/+0"),
        ("+0/+X", "+0/+1"),
        ("-X/-X", "-1/-1"),
        ("-X/-0", "-1/-0"),
    ] {
        let Some((before, after)) = head.split_once(size) else {
            continue;
        };
        // One X: a second one would be left without its value.
        if before.contains('X') || after.contains('X') || tail.contains('X') {
            continue;
        }
        return vec![
            format!("{before}{unit}{after} for each {one}{tail}"),
            format!("{before}{unit} for each {one}{after}{tail}"),
        ];
    }
    Vec::new()
}

/// "a legendary, artifact, or Saga card" as "a historic card": the kinds of "historic" (CR 700.6).
pub(super) fn historic(text: &str, _: &Told) -> Vec<String> {
    if !text.contains("legendary") || !text.contains("Saga") {
        return Vec::new();
    }
    let mut kinds = ["artifact", "legendary", "Saga"];
    kinds.sort_unstable();
    let words: Vec<&str> = text.split(' ').collect();
    for (at, five) in words.windows(5).enumerate() {
        let [article @ ("a" | "an" | "target"), one, two, "or", three] = five else {
            continue;
        };
        let (Some(one), Some(two)) = (one.strip_suffix(','), two.strip_suffix(',')) else {
            continue;
        };
        let mut said = [one, two, *three];
        said.sort_unstable();
        if said == kinds {
            let article = if *article == "an" { "a" } else { article };
            let mut line = words[..at].to_vec();
            line.extend([article, "historic"]);
            line.extend(&words[at + 5..]);
            return vec![line.join(" ")];
        }
    }
    Vec::new()
}
