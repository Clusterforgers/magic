//! clw: sentences the print and the writers build differently and that mean the same whatever the card is: a duration
//! or an "instead" at the other end of its sentence, the kinds of a union in another order, two qualities of one group
//! in another order, one verb said once for two objects. `clw_phrases` applies the rules.

use super::clw_phrases::{Told, capital, orders, phrase};
use crate::seek::Seek as _;

/// The end of a sentence that lasts for the turn.
const TURN: &str = " until end of turn";

/// Phrases of which the second says what the first says.
pub(super) const SAME: [(&str, &str); 51] = [
    (
        " creature that was dealt damage this turn",
        " creature dealt damage this turn",
    ),
    (
        " spell or to activate an ability",
        " spell or activate an ability",
    ),
    (
        "tokens you control that's enchanted",
        "tokens you control that are enchanted",
    ),
    (" enchanted and/or equipped ", " enchanted or equipped "),
    (
        "target spell, activated ability, or triggered ability",
        "target spell or ability",
    ),
    (
        "an opponent's graveyard on the bottom of its owner's library",
        "an opponent's graveyard on the bottom of their library",
    ),
    (
        "It's still a land. It's still a land.",
        "It's still a land.",
    ),
    (
        "target creature other than this creature",
        "another target creature",
    ),
    (" also also also ", " "),
    (" also also ", " "),
    (". Then then ", ". Then "),
    (" you you may ", " you may "),
    ("When a player sacrifices ~,", "When you sacrifice ~,"),
    ("Whenever a player sacrifices ~,", "When you sacrifice ~,"),
    (
        "damage equal to its power to two target other creatures",
        "damage equal to its power to each of two other target creatures",
    ),
    (" card and discard another card", " card and another card"),
    ("an outlaw permanent you control", "an outlaw you control"),
    ("more cards in hand", "more cards in your hand"),
    (
        " and the rest on the bottom of your library in a random order",
        ", then put the rest on the bottom of your library in a random order",
    ),
    (
        "card with typecycling from your graveyard or cycling from your graveyard",
        "card with a cycling ability from your graveyard",
    ),
    (
        "target card with multikicker from your or target card with kicker from your graveyard",
        "target card with a kicker ability from your graveyard",
    ),
    ("' and '", "\" and \""),
    ("card each turn, return ~", "card in a turn, return ~"),
    (
        "ut ~ from your graveyard onto the battlefield",
        "eturn ~ from your graveyard to the battlefield",
    ),
    (" gets an additional ", " gets "),
    ("destroy each creature.", "destroy all creatures."),
    (
        "of life you gained this turn",
        "of life you've gained this turn",
    ),
    ("if you gained ", "if you've gained "),
    (", then it gains ", " and it gains "),
    (
        " into your hand and shuffle",
        " into your hand, then shuffle",
    ),
    (" for a battle card", " for a Battle card"),
    (" target creatures gain ", " target creatures each gain "),
    (" target creatures get ", " target creatures each get "),
    (
        " that are enchanted by an Aura you control ",
        " that are enchanted by Auras you control ",
    ),
    (
        "henever a permanent you control is put into a graveyard from the battlefield",
        "henever a permanent you control is put into a graveyard",
    ),
    ("you get an energy counter", "you get {E}"),
    ("reatures that has ", "reatures that have "),
    (
        "target creature other than this creature you control",
        "another target creature you control",
    ),
    (", all creatures can't ", ", creatures can't "),
    ("Until end of turn, then ", "Until end of turn, "),
    ("you control you control", "you control"),
    (" spell with flash", " spell that has flash"),
    (" entering causes ", " entering the battlefield causes "),
    (
        ", that ability triggers an additional time",
        ", it triggers an additional time",
    ),
    (", copy that spell", ", copy it"),
    (" die, ", " are put into a graveyard from the battlefield, "),
    (
        "Whenever one or more creatures attack, ",
        "Whenever a player attacks, ",
    ),
    (", draw a card and each ", ", you draw a card and each "),
    (
        "an Assassin or a Mercenary or a Pirate or a Rogue or a Warlock",
        "an outlaw",
    ),
    (" was spent to cast ~", " was spent to cast this spell"),
    (" attacking unblocked creature", " unblocked creature"),
];

/// The phrases of one meaning the text holds, those of the bits of `called` alone.
pub(super) fn same(text: &str, called: u128) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    for (at, (from, to)) in SAME.iter().enumerate() {
        let last = out.last().map_or(text, String::as_str);
        if called >> at & 1 == 1 && last.contains(from) {
            out.push(last.replace(from, to));
        }
    }
    out
}

/// The text without the "Then" that opens a sentence: steps are followed in their order.
pub(super) fn no_then(text: &str, _: &Told) -> Vec<String> {
    if !text.contains(". Then ") {
        return Vec::new();
    }
    let mut parts = text.split(". Then ");
    let mut out = parts.next().unwrap_or_default().to_owned();
    for part in parts {
        out.push_str(". ");
        out.push_str(&capital(part));
    }
    vec![out]
}

/// The text with each of its sentences rewritten by `rule` in turn. A quoted ability is no sentence of the text.
fn each_sentence(text: &str, rule: impl Fn(&str) -> Option<String>) -> Vec<String> {
    if text.contains('"') {
        return Vec::new();
    }
    let sentences: Vec<&str> = text.split(". ").collect();
    let mut changed: Vec<String> = sentences.iter().map(|&one| one.to_owned()).collect();
    let mut out = Vec::new();
    for (at, sentence) in sentences.iter().enumerate() {
        let (body, end) = sentence
            .strip_suffix('.')
            .map_or((*sentence, ""), |body| (body, "."));
        if let Some(new) = rule(body) {
            let mut one: Vec<String> = sentences.iter().map(|&one| one.to_owned()).collect();
            one[at] = format!("{new}{end}");
            changed[at].clone_from(&one[at]);
            out.push(one.join(". "));
        }
    }
    out.push(changed.join(". "));
    out.retain(|new| new != text);
    out
}

/// "Until end of turn, it gets +2/+2" as "it gets +2/+2 until end of turn".
pub(super) fn turn_last(text: &str, _: &Told) -> Vec<String> {
    if !text.contains("ntil end of turn, ") {
        return Vec::new();
    }
    each_sentence(text, |body| {
        let (head, rest) = ["Until end of turn, ", "until end of turn, "]
            .iter()
            .find_map(|word| body.split_once(word))?;
        // One change: a step after it would be under the duration's reach.
        if rest.contains("then ") || rest.contains("until ") || rest.contains("this turn") {
            return None;
        }
        // After "If you do, " the sentence goes on; "Then until" keeps its word.
        let rest = if head.is_empty() || head.ends_with(": ") {
            capital(rest)
        } else {
            rest.to_owned()
        };
        Some(format!("{head}{rest}{TURN}"))
    })
}

/// "It has base power and toughness 4/4 until end of turn" as "Until end of turn, it has base power and toughness 4/4".
pub(super) fn turn_first(text: &str, _: &Told) -> Vec<String> {
    if !text.contains(TURN) {
        return Vec::new();
    }
    each_sentence(text, |body| {
        let rest = body.strip_suffix(TURN)?;
        if rest.contains([',', ':', '•']) || rest.contains("ntil ") || rest.contains("then ") {
            return None;
        }
        let mut chars = rest.chars();
        let first = chars.next()?.to_lowercase();
        Some(format!("Until end of turn, {first}{}", chars.as_str()))
    })
}

/// "If C, instead S" and "If C, S instead" as "S instead if C".
pub(super) fn instead_if(text: &str, _: &Told) -> Vec<String> {
    if !text.contains("nstead") {
        return Vec::new();
    }
    each_sentence(text, |body| {
        let (condition, step) = body.strip_prefix("If ")?.cut_once(", ")?;
        let step = step
            .strip_prefix("instead ")
            .or_else(|| step.strip_suffix(" instead"))?;
        (!step.contains([',', '•']) && !step.contains(" if "))
            .then(|| format!("{} instead if {condition}", capital(step)))
    })
}

/// "If you exiled a creature card this way" after "exile up to one target creature card" as "If you do".
pub(super) fn if_you_do(text: &str, told: &Told) -> Vec<String> {
    const HEAD: &str = ". If you exiled a ";
    const TAIL: &str = " this way, ";
    if told.targets > 1 {
        return Vec::new();
    }
    let changed = text.split_once(HEAD).and_then(|(first, rest)| {
        let (kind, rest) = rest.split_once(TAIL)?;
        let one = first.contains(&format!("exile up to one target {kind}"));
        (one && !kind.contains([',', '.'])).then(|| format!("{first}. If you do, {rest}"))
    });
    changed.into_iter().collect()
}

/// "pays {X}, where X is 2 plus the number of Faeries you control" as "pays {2} plus an additional {1} for each Faerie
/// you control".
pub(super) fn pays_plus(text: &str, _: &Told) -> Vec<String> {
    const HEAD: &str = "pays {X}, where X is ";
    let changed = text.split_once(HEAD).and_then(|(head, rest)| {
        let (amount, rest) = rest.cut_once(" plus the number of ")?;
        let (group, rest) = phrase(rest);
        let (noun, place) = group.split_once(' ')?;
        let noun = super::clw_phrases::one_of(noun)?;
        amount.bytes().all(|digit| digit.is_ascii_digit()).then(|| {
            format!(
                "{head}pays {{{amount}}} plus an additional {{1}} for each {noun} {place}{rest}"
            )
        })
    });
    changed.into_iter().collect()
}

/// The controller of a group and its mana value in the other order.
pub(super) fn value_and_controller(text: &str, _: &Told) -> Vec<String> {
    const WHO: [&str; 4] = [
        " that player controls",
        " you control",
        " an opponent controls",
        " you don't control",
    ];
    let mut out = Vec::new();
    for side in [" or less", " or greater"] {
        let Some(end) = text.find(side).map(|at| at + side.len()) else {
            continue;
        };
        let Some(start) = text[..end].rfind(" with ") else {
            continue;
        };
        // " with mana value 3 or less": a stat and its number.
        let value = &text[start..end];
        if value.contains([',', '.', '"']) || value.split(' ').count() > 7 {
            continue;
        }
        for who in WHO {
            let rest = &text[end..];
            if let Some(rest) = rest.strip_prefix(who)
                && (rest.is_empty() || rest.starts_with([' ', '.', ',']))
            {
                out.push(format!("{}{who}{value}{rest}", &text[..start]));
            }
            if let Some(head) = text[..start].strip_suffix(who) {
                out.push(format!("{head}{value}{who}{rest}"));
            }
        }
    }
    out
}

/// One verb said for two objects: "it becomes a Plains until end of turn or it becomes an Island until end of turn" as
/// "it becomes a Plains or an Island until end of turn", and two keywords as "your choice of".
pub(super) fn either_change(text: &str, _: &Told) -> Vec<String> {
    let joint = format!("{TURN} or it ");
    let Some((first, second)) = text.cut_once(&joint) else {
        return Vec::new();
    };
    for verb in ["becomes ", "gains "] {
        let Some((other, tail)) = second
            .strip_prefix(verb)
            .and_then(|rest| rest.split_once(TURN))
        else {
            continue;
        };
        let Some((head, one)) = first.rsplit_once(&format!(" {verb}")) else {
            continue;
        };
        if one.contains([',', '.', '"']) || other.contains([',', '.', '"']) {
            continue;
        }
        let choice = if verb == "gains " {
            "your choice of "
        } else {
            ""
        };
        return vec![format!("{head} {verb}{choice}{one} or {other}{TURN}{tail}")];
    }
    Vec::new()
}

/// "Whenever you cast a Pegasus, you cast an Unicorn, or you cast a Horse creature spell" as "Whenever you cast a
/// Pegasus, Unicorn, or Horse creature spell".
pub(super) fn one_cast(text: &str, _: &Told) -> Vec<String> {
    if !text.contains(", or you cast a") {
        return Vec::new();
    }
    let changed = text
        .swap_all(", or you cast a ", ", or ")
        .swap_all(", or you cast an ", ", or ")
        .swap_all(", you cast a ", ", ")
        .swap_all(", you cast an ", ", ");
    let head = changed.split(", or ").next().unwrap_or_default();
    // Every kind but the last is one word: a longer one would lend its words to its neighbor.
    let kinds = head
        .strip_prefix("Whenever you cast a ")
        .or_else(|| head.strip_prefix("Whenever you cast an "));
    match kinds {
        Some(kinds) if changed != text && kinds.split(", ").all(|kind| !kind.contains(' ')) => {
            vec![changed]
        }
        _ => Vec::new(),
    }
}

/// The three kinds of a union in every order: "Advisors, Monks, and/or Artificers".
pub(super) fn union_order(text: &str, _: &Told) -> Vec<String> {
    for joint in [", and/or ", ", or "] {
        let Some((before, after)) = text.split_once(joint) else {
            continue;
        };
        let Some((before, second)) = before.rsplit_once(", ") else {
            continue;
        };
        let (head, first) = before
            .rsplit_once(' ')
            .map_or(("", before), |(head, one)| (head, one));
        let (third, tail) = after.split_once(' ').unwrap_or((after, ""));
        let words = [first, second, third];
        // A fourth kind before them, or a kind of two words, is another list.
        let one_word = words
            .iter()
            .all(|word| !word.is_empty() && word.chars().all(|c| c.is_alphabetic() || c == '-'));
        if head.ends_with(',') || !one_word {
            continue;
        }
        return orders(&words)
            .iter()
            .map(|order| {
                format!(
                    "{head} {}, {}{joint}{} {tail}",
                    order[0], order[1], order[2]
                )
            })
            .filter(|new| new != text)
            .collect();
    }
    Vec::new()
}

/// The source of a trigger at a step named by "it": "At the beginning of ..., if it's tapped" names nothing else.
pub(super) fn it_is_the_source(text: &str, _: &Told) -> Vec<String> {
    let changed = text.strip_prefix("At the beginning of ").and_then(|rest| {
        let (step, rest) = rest.cut_once(", if it's ")?;
        (!step.contains([',', '.'])).then(|| format!("At the beginning of {step}, if ~ is {rest}"))
    });
    changed.into_iter().collect()
}

/// "put a flying counter on ~ or put a lifelink counter on ~" as "put a flying or lifelink counter on ~".
pub(super) fn one_of_counters(text: &str, _: &Told) -> Vec<String> {
    let Some(at) = text.place_of("put a ") else {
        return Vec::new();
    };
    let (steps, rest) = phrase(&text[at..]);
    let kinds: Option<Vec<&str>> = steps
        .split(" or put a ")
        .map(|step| {
            let step = step.strip_prefix("put a ").unwrap_or(step);
            step.strip_suffix(" counter on ~")
                .or_else(|| step.strip_suffix(" counter on it"))
                .filter(|kind| !kind.contains(' '))
        })
        .collect();
    let Some(kinds) = kinds.filter(|kinds| kinds.len() > 1) else {
        return Vec::new();
    };
    orders(&kinds)
        .iter()
        .map(|kinds| {
            let list = match kinds.as_slice() {
                [a, b] => format!("{a} or {b}"),
                [a, b, c] => format!("{a}, {b}, or {c}"),
                _ => String::new(),
            };
            format!("{}put a {list} counter on ~{rest}", &text[..at])
        })
        .collect()
}

/// "Choose target creature. Detain the chosen creature" as "Detain target creature": the one step names it once.
pub(super) fn chosen_at_once(text: &str, told: &Told) -> Vec<String> {
    const HEAD: &str = "Choose target ";
    let Some(at) = text
        .rfind(HEAD)
        .filter(|_| told.targets == 1 || text.contains('•'))
    else {
        return Vec::new();
    };
    let line = text[at..].find('\n').map_or(text.len(), |end| at + end);
    let changed = text[at + HEAD.len()..line]
        .cut_once(". ")
        .and_then(|(target, step)| {
            let (before, after) = step.cut_once("the chosen ")?;
            let after = after.split_once(' ').map_or_else(
                || if after.ends_with('.') { "." } else { "" }.to_owned(),
                |(_, rest)| format!(" {rest}"),
            );
            let once =
                !after.contains("the chosen ") && !after.contains(" it") && !before.contains(". ");
            once.then(|| {
                format!(
                    "{}{before}target {target}{after}{}",
                    &text[..at],
                    &text[line..]
                )
            })
        });
    changed.into_iter().collect()
}

/// "has base power and toughness 5/5 and is a creature in addition to its other types" as "is a creature with base power
/// and toughness 5/5 in addition to its other types".
pub(super) fn creature_with_base(text: &str, _: &Told) -> Vec<String> {
    const HEAD: &str = " has base power and toughness ";
    const TAIL: &str = " in addition to its other types";
    let changed = text.split_once(HEAD).and_then(|(head, rest)| {
        let (size, rest) = rest.cut_once(" and is a creature")?;
        let tail = rest.strip_prefix(TAIL)?;
        (!size.contains(' ')).then(|| {
            format!("{head} is a creature with base power and toughness {size}{TAIL}{tail}")
        })
    });
    changed.into_iter().collect()
}

/// "... and then it is a Phyrexian in addition to its other creature types" as its own sentence, "It's a Phyrexian in
/// addition to its other types", and "becomes a black Nightmare" as "is black and is a Nightmare".
pub(super) fn it_is_also(text: &str, _: &Told) -> Vec<String> {
    let mut out = Vec::new();
    if !text.contains(" in addition to its other ") {
        return out;
    }
    for joint in [
        " and then it is a",
        ". Then it is a",
        ". It is a",
        ". Then it also is a",
    ] {
        if text.contains(joint) {
            out.push(text.replacen(joint, ". It's a", 1));
        }
    }
    for color in super::clw_phrases::COLORS {
        let head = format!(" becomes a {color} ");
        if let Some((before, after)) = text.cut_once(&head)
            && let Some((kind, tail)) = after.cut_once(" in addition to its other ")
            && !kind.contains([' ', ',', '.'])
        {
            let article = super::triggers::article(kind);
            let tail = tail.strip_prefix("creature ").unwrap_or(tail);
            out.push(format!(
                "{before} is {color} and is {article} {kind} in addition to its other creature {tail}"
            ));
        }
    }
    out
}

/// "deals damage to target creature equal to its power" as "deals damage equal to its power to target creature".
pub(super) fn damage_amount_first(text: &str, _: &Told) -> Vec<String> {
    for verb in [" deal damage to ", " deals damage to "] {
        let Some((head, rest)) = text.split_once(verb) else {
            continue;
        };
        for amount in ["its power", "~'s power"] {
            let equal = format!(" equal to {amount}");
            if let Some((to, tail)) = rest.cut_once(&equal)
                && !to.contains([',', '.', '"'])
                && (tail.is_empty() || tail.starts_with('.'))
            {
                let verb = verb.trim_end_matches("to ");
                return vec![
                    format!("{head}{verb}equal to its power to {to}{tail}"),
                    format!("{head}{verb}equal to ~'s power to {to}{tail}"),
                ];
            }
        }
    }
    Vec::new()
}

/// "Incubate 2 and then incubate 2" as "Incubate 2 twice".
pub(super) fn twice(text: &str, _: &Told) -> Vec<String> {
    for joint in [" and then ", ", then ", ". Then "] {
        if let Some(at) = text.find(joint) {
            let start = text[..at].rfind(['•', '.', ':']).map_or(0, |start| {
                start + text[start..].chars().next().map_or(1, char::len_utf8)
            });
            let step = text[start..at].trim_start();
            let after = &text[at + joint.len()..];
            let (again, tail) = after.split_at(after.find(['.', '\n']).unwrap_or(after.len()));
            let again = again.trim_end();
            // A fact said again ("It's still a land") is no step done twice.
            let fact = step.to_lowercase().starts_with("it's ");
            if fact
                || !step.contains([',', ' '])
                || step.contains(',')
                || !step.eq_ignore_ascii_case(again)
            {
                continue;
            }
            let gap = &after[again.len()..after.len() - tail.len()];
            return vec![format!("{} twice{gap}{tail}", &text[..at])];
        }
    }
    Vec::new()
}

/// "any player controls two or more Equipment attached to it" as "two or more Equipment are attached to it".
pub(super) fn are_attached(text: &str, _: &Told) -> Vec<String> {
    let changed = text
        .cut_once(" any player controls ")
        .and_then(|(head, rest)| {
            let (group, tail) = rest.cut_once(" attached to ")?;
            (group.contains(" or more ") && !group.contains([',', '.']))
                .then(|| format!("{head} {group} are attached to {tail}"))
        });
    changed.into_iter().collect()
}

/// "can't be blocked by Vampires and Zombies" as "can't be blocked by Vampires or Zombies".
pub(super) fn blocked_by_either(text: &str, _: &Told) -> Vec<String> {
    let changed = text
        .cut_once(" can't be blocked by ")
        .and_then(|(head, rest)| {
            let (group, tail) = phrase(rest);
            let (a, b) = group.cut_once(" and ")?;
            (!a.contains(' ') && !b.contains(' '))
                .then(|| format!("{head} can't be blocked by {a} or {b}{tail}"))
        });
    changed.into_iter().collect()
}

/// "loses X life. Then x is the number of" as "loses X life, where X is the number of": the value of X belongs to the
/// step that uses it.
pub(super) fn x_is(text: &str, _: &Told) -> Vec<String> {
    for joint in [
        " and x is ",
        ", then x is ",
        ". X is ",
        ". Then x is ",
        ". Then X is ",
    ] {
        if let Some((head, rest)) = text.split_once(joint)
            && !head.contains(", where X is ")
        {
            return vec![format!("{head}, where X is {rest}")];
        }
    }
    Vec::new()
}

/// "loses X life, where X is the number of Elves you control" as "loses 1 life for each Elf you control".
pub(super) fn one_for_each(text: &str, _: &Told) -> Vec<String> {
    const VALUE: &str = ", where X is the number of ";
    let Some((head, rest)) = text.split_once(VALUE) else {
        return Vec::new();
    };
    let (group, tail) = phrase(rest);
    let (noun, place) = group.split_once(' ').unwrap_or((group, ""));
    // "creature cards in their graveyard": the noun is the word "cards".
    let one = match place.strip_prefix("cards ") {
        Some(place) => Some(format!("{noun} card {place}")),
        None => super::clw_phrases::one_of(noun).map(|noun| format!("{noun} {place}")),
    };
    let Some(one) = one.filter(|_| !group.contains(" plus ") && !group.contains(" and ")) else {
        return Vec::new();
    };
    let one = one.trim_end();
    for (amount, unit) in [
        (" X life", " 1 life"),
        (" X damage", " 1 damage"),
        ("ills X cards", "ills a card"),
        ("raws X cards", "raws a card"),
        ("raw X cards", "raw a card"),
    ] {
        // One X: a second one would be left without its value.
        if let Some(at) = head.rfind(amount)
            && !head.replacen(amount, "", 1).contains('X')
            && !tail.contains('X')
        {
            let (before, after) = (&head[..at], &head[at + amount.len()..]);
            let line = format!("{before}{unit}{after} for each {one}{tail}");
            let theirs = line.swap_all(" in their graveyard", " in that player's graveyard");
            return vec![line, theirs];
        }
    }
    Vec::new()
}

/// "each opponent mills two cards and scry 2" as "each opponent mills two cards. Then you scry 2": the step of the
/// ability's controller has its own sentence.
pub(super) fn you_after_others(text: &str, _: &Told) -> Vec<String> {
    let mut out = Vec::new();
    for step in ["scry ", "surveil ", "draw "] {
        for joint in [" and ", ", then "] {
            let from = format!("{joint}{step}");
            let Some((head, rest)) = text.cut_once(&from) else {
                continue;
            };
            let sentence = head.rsplit([',', '.', '•']).next().unwrap_or(head);
            if sentence.contains("opponent ") || sentence.contains("player ") {
                out.push(format!("{head}. Then you {step}{rest}"));
                out.push(format!("{head}. You {step}{rest}"));
                out.push(format!("{head} and you {step}{rest}"));
                out.push(format!("{head}, then you {step}{rest}"));
            }
        }
    }
    out
}

/// "protection from white and has protection from blue and from red" as "protection from white, blue, and red".
pub(super) fn protections(text: &str, _: &Told) -> Vec<String> {
    const HEAD: &str = "protection from ";
    let Some((head, rest)) = text.split_once(HEAD) else {
        return Vec::new();
    };
    let list = rest.swap_all(" and has protection from ", " and from ");
    let words: Vec<&str> = list.split(" and from ").collect();
    let Some((final_word, colored)) = words.split_last() else {
        return Vec::new();
    };
    let (end, tail) = final_word
        .split_once([' ', '.', ','])
        .map_or((*final_word, ""), |(end, _)| {
            (end, &final_word[end.len()..])
        });
    let colors = super::clw_phrases::COLORS;
    if colored.is_empty()
        || !colored
            .iter()
            .chain([&end])
            .all(|word| colors.contains(word))
    {
        return Vec::new();
    }
    let line = match colored {
        [a] => vec![
            format!("{head}{HEAD}{a} and from {end}{tail}"),
            format!("{head}{HEAD}{a} and {end}{tail}"),
        ],
        many => vec![format!("{head}{HEAD}{}, and {end}{tail}", many.join(", "))],
    };
    line.into_iter().filter(|line| line != text).collect()
}

/// "a Wolf or a Werewolf" as "a Wolf or Werewolf".
pub(super) fn one_article(text: &str, _: &Told) -> Vec<String> {
    for (joint, len) in [(" or a ", 6), (" or an ", 7)] {
        let Some(at) = text.find(joint) else {
            continue;
        };
        let (before, after) = (&text[..at], &text[at + len..]);
        let mut words = before.rsplit(' ');
        // One word and its article before the "or": a longer group keeps its own.
        if words
            .next()
            .is_some_and(|word| word.chars().all(char::is_alphabetic))
            && matches!(words.next(), Some("a" | "an"))
            && !after.starts_with("player")
            && !before.ends_with("player")
        {
            return vec![format!("{before} or {after}")];
        }
    }
    Vec::new()
}

/// "it connives. When you do" as "it connives. When it connives this way".
pub(super) fn when_it_does(text: &str, _: &Told) -> Vec<String> {
    ["connives", "explores"]
        .iter()
        .filter_map(|verb| {
            let (head, rest) = text.cut_once(&format!("it {verb}. When you do, "))?;
            Some(format!("{head}it {verb}. When it {verb} this way, {rest}"))
        })
        .collect()
}

/// The one target of a spell as "it" at the start of a sentence and after a condition.
pub(super) fn spell_target_it(text: &str, told: &Told) -> Vec<String> {
    if !told.is_spell || told.targets != 1 {
        return Vec::new();
    }
    let mut out = Vec::new();
    // "that artifact or creature" is one object of either type.
    for (a, b) in [
        ("artifact", "creature"),
        ("creature", "artifact"),
        ("creature", "planeswalker"),
        ("artifact", "enchantment"),
        ("enchantment", "artifact"),
    ] {
        let either = format!("hat {a} or {b}");
        if text.contains(&either) {
            return vec![
                text.swap_all(&format!("T{either}"), "It")
                    .swap_all(&format!("t{either}"), "it"),
            ];
        }
    }
    for kind in ["creature", "permanent", "artifact", "land"] {
        let first = text.swap_once(&format!(". That {kind} "), ". It ");
        if first != text {
            out.push(first);
        }
        let all = text
            .swap_all(&format!(". That {kind} "), ". It ")
            .swap_all(&format!(", that {kind} "), ", it ")
            .swap_all(&format!(" that {kind} instead"), " it instead");
        if all != text {
            out.push(all);
        }
    }
    out
}

/// "Search your library for up to four basic land cards" as "... for four basic land cards": a player who searches for
/// cards of a kind may find fewer (CR 701.23b).
pub(super) fn search_for(text: &str, _: &Told) -> Vec<String> {
    let changed = text.swap_all(". Shuffle", ", then shuffle");
    let mut out = Vec::new();
    // One card is found: it is of either kind.
    if changed.contains("earch your library for a") && changed.contains(", reveal it, put it ") {
        for joint in [" and/or a ", " and/or an "] {
            if changed.contains(joint) {
                out.push(changed.replacen(joint, &joint.swap_all(" and/or", " or"), 1));
            }
        }
    }
    if changed != text && text.contains("earch your library ") {
        out.push(changed.clone());
    }
    for number in ["two", "three", "four", "five"] {
        let from = format!("earch your library for up to {number} ");
        if changed.contains(&from) && !changed.contains(&format!("{from}cards")) {
            out.push(changed.swap_all(&from, &format!("earch your library for {number} ")));
        }
    }
    out
}

/// "Until end of combat, target creature can't attack" as "target creature can't attack this combat", and the two
/// requirements of one creature as "attacks or blocks this combat if able".
pub(super) fn this_combat(text: &str, _: &Told) -> Vec<String> {
    if !text.contains(" combat") {
        return Vec::new();
    }
    let mut out = Vec::new();
    for joint in [". It blocks", ". That creature blocks", " and blocks"] {
        let both = format!(" attacks this combat if able{joint} this combat if able");
        if text.contains(&both) {
            out.push(text.swap_once(&both, " attacks or blocks this combat if able"));
        }
    }
    let whole = out.first().map_or(text, String::as_str).to_owned();
    out.extend(each_sentence(&whole, |body| {
        let (head, rest) = ["Until end of combat, ", "until end of combat, "]
            .iter()
            .find_map(|word| body.split_once(word))?;
        let whole =
            rest.contains(" can't ") && !rest.contains([',', ':']) && !rest.contains("then ");
        whole.then(|| {
            let rest = if head.is_empty() {
                capital(rest)
            } else {
                rest.to_owned()
            };
            format!("{head}{rest} this combat")
        })
    }));
    out
}

/// Two sentences joined by "and": "Target creature blocks this combat if able and up to one target creature can't block
/// this combat."
pub(super) fn two_joined(text: &str, _: &Told) -> Vec<String> {
    const LASTS: [&str; 5] = [
        " until end of turn",
        " this turn",
        " this combat",
        " until your next turn",
        " until end of combat",
    ];
    let Some((first, second)) = text.cut_once(". ") else {
        return Vec::new();
    };
    let plain = |part: &str| !part.contains(['•', '"', '\n']) && !part.contains(". ");
    let opens = [
        "If ",
        "When ",
        "Whenever ",
        "Then ",
        "Until ",
        "At ",
        "Activate ",
        "This ",
    ]
    .iter()
    .any(|word| second.starts_with(word));
    // A duration at the end would reach the first sentence as well.
    let reaches = LASTS
        .iter()
        .any(|word| second.contains(word) && !first.contains(word));
    let said = |word: &str| second.trim_end_matches('.').ends_with(word);
    if opens || reaches || !plain(first) || !plain(second) || said(" instead") {
        return Vec::new();
    }
    let mut chars = second.chars();
    let start = chars.next().map(char::to_lowercase);
    start
        .map(|start| {
            format!(
                "{first} and {}{}",
                start.collect::<String>(),
                chars.as_str()
            )
        })
        .into_iter()
        .collect()
}

/// "a creature that entered this turn you control" as "a creature you control that entered this turn", and "with a
/// counter on it" and "of the chosen type" in the same way: two qualities of one noun, in either order.
pub(super) fn who_first(text: &str, _: &Told) -> Vec<String> {
    const WHO: [&str; 5] = [
        " you control",
        " an opponent controls",
        " your opponents control",
        " that player controls",
        " you don't control",
    ];
    let mut out = Vec::new();
    for who in WHO {
        for (at, _) in text.match_indices(who) {
            let after = &text[at + who.len()..];
            if !(after.is_empty() || after.starts_with([' ', '.', ',', ';'])) {
                continue;
            }
            let Some(start) = [" that ", " with ", " of the chosen ", " that's "]
                .iter()
                .filter_map(|word| text[..at].rfind(word))
                .max()
            else {
                continue;
            };
            let quality = &text[start..at];
            // The quality is of the noun right before it, and says nothing of another player.
            let whole = !quality.contains([',', '.', '"', ':', '•'])
                && !quality.contains(" and ")
                && !quality.contains("player")
                && !quality.contains("opponent")
                && !quality.contains(" control")
                && (!quality.contains(" or ")
                    || quality.contains(" or less")
                    || quality.contains(" or greater")
                    || quality.contains(" or more"));
            let noun = text[..start].rsplit(' ').next().unwrap_or_default();
            let kinds = [
                "creature",
                "permanent",
                "artifact",
                "enchantment",
                "land",
                "token",
            ];
            if whole && kinds.contains(&noun.trim_end_matches('s').to_lowercase().as_str()) {
                out.push(format!("{}{who}{quality}{after}", &text[..start]));
            }
        }
    }
    out
}

/// "a red white spell" as "a spell that's both red and white", and one step for two counters: "put a +1/+1 counter and an
/// indestructible counter on ~".
pub(super) fn both_at_once(text: &str, _: &Told) -> Vec<String> {
    let mut out = Vec::new();
    let colors = super::clw_phrases::COLORS;
    let words: Vec<&str> = text.split(' ').collect();
    for (at, four) in words.windows(4).enumerate() {
        let ["a" | "an", one, two, noun] = four else {
            continue;
        };
        let object =
            ["spell", "creature", "permanent"].contains(&noun.trim_end_matches([',', '.']));
        if !object || !colors.contains(one) || !colors.contains(two) {
            continue;
        }
        let (noun, end) = noun.split_at(noun.trim_end_matches([',', '.']).len());
        for (one, two) in [(one, two), (two, one)] {
            let mut line: Vec<String> = words[..at].iter().map(|&word| word.to_owned()).collect();
            line.push(format!("a {noun} that's both {one} and {two}{end}"));
            line.extend(words[at + 4..].iter().map(|&word| word.to_owned()));
            out.push(line.join(" "));
        }
    }
    for object in ["~", "it"] {
        let joint = " counter on ~ and put a";
        let Some((head, rest)) = text.split_once(joint) else {
            continue;
        };
        let Some((kind, tail)) = rest.cut_once(&format!(" counter on {object}")) else {
            continue;
        };
        let one_kind = kind.trim_start_matches("n ").trim_start();
        if !one_kind.contains([' ', ',', '.']) && !tail.starts_with(char::is_alphabetic) {
            out.push(format!("{head} counter and a{kind} counter on ~{tail}"));
        }
    }
    out
}

/// "Return ~ to its owner's hand if you do" as "If you do, return ~ to its owner's hand".
pub(super) fn if_you_do_first(text: &str, _: &Told) -> Vec<String> {
    if !text.contains(" if you do") {
        return Vec::new();
    }
    each_sentence(text, |body| {
        let step = body.strip_suffix(" if you do")?;
        if step.contains([':', '•']) || step.contains(" may ") || step.contains(" if ") {
            return None;
        }
        let mut chars = step.chars();
        let first = chars.next()?.to_lowercase();
        Some(format!("If you do, {first}{}", chars.as_str()))
    })
}

/// "has base power and toughness 4/2 and gains first strike until end of turn" with the duration said for both changes.
pub(super) fn turn_twice(text: &str, _: &Told) -> Vec<String> {
    if !text.contains(TURN) {
        return Vec::new();
    }
    each_sentence(text, |body| {
        let (first, second) = body.strip_suffix(TURN)?.cut_once(" and gains ")?;
        let change = first.contains(" has base power ") || first.contains(" gets ");
        (change && !first.contains(TURN) && !second.contains(" and "))
            .then(|| format!("{first}{TURN} and gains {second}{TURN}"))
    })
}
