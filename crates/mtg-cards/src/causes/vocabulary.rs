//! Types, keywords, colors and numbers: each one in the rules has its word in the text, and the reverse.

use mtg_core::subtypes::is_known_subtype;

use super::facts::Facts;
use super::text::Text;
use crate::compile::{plural_subtype, singular_subtype};

/// The numbers a text writes as words.
const NUMBERS: [(i64, &[&str]); 18] = [
    (
        2,
        &[
            "two", "twice", "both", "double", "doubled", "second", "half", "another",
        ],
    ),
    (3, &["three", "third", "triple", "thrice"]),
    (4, &["four", "fourth"]),
    (5, &["five", "fifth", "domain"]),
    (6, &["six", "sixth"]),
    (7, &["seven", "seventh"]),
    (8, &["eight", "eighth"]),
    (9, &["nine", "ninth"]),
    (10, &["ten", "tenth"]),
    (11, &["eleven"]),
    (12, &["twelve"]),
    (13, &["thirteen"]),
    (14, &["fourteen"]),
    (15, &["fifteen"]),
    (16, &["sixteen"]),
    (20, &["twenty"]),
    (25, &["twenty-five"]),
    (30, &["thirty"]),
];

/// The keys whose number a text always says.
const SAID: [&str; 9] = [
    "count",
    "max",
    "min",
    "right",
    "power",
    "toughness",
    "amount",
    "at_least",
    "otherwise",
];

/// The keywords a text always says when the rules give or take them.
const KEYWORDS: [&str; 21] = [
    "Deathtouch",
    "Defender",
    "DoubleStrike",
    "Fear",
    "FirstStrike",
    "Flash",
    "Flying",
    "Haste",
    "Hexproof",
    "Indestructible",
    "Infect",
    "Intimidate",
    "Lifelink",
    "Menace",
    "Prowess",
    "Reach",
    "Shroud",
    "Trample",
    "Vigilance",
    "Ward",
    "Wither",
];

/// Words that stand for several subtypes: the words, and the subtypes they allow in the rules.
const GROUPS: [(&[&str], &[&str]); 6] = [
    (
        &["outlaw", "outlaws"],
        &["Assassin", "Mercenary", "Pirate", "Rogue", "Warlock"],
    ),
    (&["party"], &["Cleric", "Rogue", "Warrior", "Wizard"]),
    (&["historic"], &["Saga"]),
    (
        &["domain", "basic", "nonbasic", "landwalk", "type", "types"],
        &["Plains", "Island", "Swamp", "Mountain", "Forest"],
    ),
    (
        &["modified", "equipped", "enchanted"],
        &["Aura", "Equipment"],
    ),
    (
        &["role", "bestow", "enchant", "bargain", "bargained"],
        &["Aura"],
    ),
];

/// Subtypes a text names for the sake of a sentence only, and rules answer in another way.
const SILENT: [&str; 14] = [
    "Aura",
    "Case",
    "Class",
    "Equipment",
    "Hero",
    "Mine",
    "Room",
    "Saga",
    "Spacecraft",
    "Vehicle",
    "Attraction",
    "Contraption",
    "Fish",
    "Mount",
];

/// The lowercase words of a name in one word (`FirstStrike`).
fn parts(name: &str) -> Vec<String> {
    let mut parts: Vec<String> = Vec::new();
    for c in name.chars() {
        if c.is_uppercase() || parts.is_empty() {
            parts.push(String::new());
        }
        if let Some(last) = parts.last_mut() {
            last.extend(c.to_lowercase());
        }
    }
    parts
}

fn names_subtype(text: &Text, subtype: &str) -> bool {
    let whole = |name: &str| {
        name.to_lowercase().split_whitespace().all(|word| {
            text.has(word) || text.has(&format!("non-{word}")) || text.has(&format!("{word}'s"))
        })
    };
    whole(subtype)
        || whole(&plural_subtype(subtype))
        || text.has(&format!("{}walk", subtype.to_lowercase()))
        || text.has("every")
        || GROUPS.iter().any(|(words, subtypes)| {
            subtypes.contains(&subtype) && words.iter().any(|word| text.has(word))
        })
}

fn names_color(text: &Text, color: &str) -> bool {
    let word = color.to_lowercase();
    let letter = if word == "blue" {
        "u"
    } else {
        word.get(..1).unwrap_or("")
    };
    text.has(&word)
        || text.has(&format!("non{word}"))
        || [
            "color",
            "colors",
            "monocolored",
            "multicolored",
            "colorless",
        ]
        .iter()
        .any(|word| text.has(word))
        || text
            .all
            .iter()
            .any(|symbol| symbol.starts_with('{') && symbol.contains(letter))
}

fn names_number(text: &Text, number: i64) -> bool {
    let digits = number.to_string();
    // Spree and escalate count the modes, "each color" and "each basic land type" the five there are.
    (2..=text.modes).contains(&number)
        || (number == 5 && (text.has("color") || text.has("type")))
        || (2..=text.run).contains(&number)
        || (number == 4 && text.has("party"))
        || (number == 2 && (text.has("manifest")))
        || NUMBERS
            .iter()
            .find(|(n, _)| *n == number)
            .is_some_and(|(_, words)| words.iter().any(|word| text.has(word)))
        || text.all.iter().any(|word| {
            word.split(|c: char| !c.is_ascii_digit())
                .any(|part| part == digits)
        })
}

/// The words that ask for a number printed on a card; what a keyword reads by itself is among them.
const STATS: &[(&str, &[&str])] = &[
    (
        "Power",
        &[
            "power",
            "powers",
            "fight/fights",
            "bite",
            "firebend/firebending",
            "crew/crews",
            "saddle/saddles",
            "station",
            "mentor",
            "training",
            "evolve",
            "coven",
            "formidable",
            "ferocious",
            "renown",
            "dethrone",
            "enlist",
        ],
    ),
    ("Toughness", &["toughness", "lethal", "excess", "evolve"]),
    (
        "ManaValue",
        &[
            "mana value/values",
            "mana cost/costs",
            "cascade",
            "ripple",
            "manifest",
            "discover",
            "total",
            "transmute",
            "evidence",
            "craft",
            "{X}",
        ],
    ),
];

/// The five colors.
const COLORS: [&str; 5] = ["White", "Blue", "Black", "Red", "Green"];

/// Subtypes, keywords, colors, stats and numbers of the rules no word of the text explains.
fn unexplained(text: &Text, facts: &Facts<'_>, found: &mut Vec<String>) {
    let mut report = |kind: &str, name: &str| {
        found.push(format!(
            "the rules have the {kind} {name}, which the text does not name"
        ));
    };
    // A token the rulebook or another card describes ("a Monster Role token", "Empower Jace 2", "a Walker token").
    let elsewhere = ["role", "empower", "walker"]
        .iter()
        .any(|word| text.has(word));
    // "Nonbasic land types" are a list of their own.
    let land_types = text.has("nonbasic") && text.has("type");
    for subtype in facts.words_below(&["Subtype", "AddSubtype", "subtypes"]) {
        // "Plainscycling".
        let cycled = text.has(&format!("{}cycling", subtype.to_lowercase()));
        let said = elsewhere || land_types || cycled || names_subtype(text, subtype);
        if !said && is_known_subtype(subtype) {
            report("subtype", subtype);
        }
    }
    for keyword in facts.words_below(&["AddKeyword", "keywords", "RemoveKeyword"]) {
        // Earthbending is one word for a land that becomes a creature with haste.
        let said = keyword == "Haste" && text.has("earthbend")
            || parts(keyword).iter().all(|word| text.has(word));
        if !elsewhere && KEYWORDS.contains(&keyword) && !said {
            report("keyword", keyword);
        }
    }
    for (stat, words) in STATS {
        if !elsewhere
            && facts.words_below(&["stat"]).any(|known| known == *stat)
            && !words.iter().any(|word| text.says(word))
            && !text.written.iter().any(|word| word.contains('/'))
        {
            report("stat", stat);
        }
    }
    // "Hexproof" asked of a card means each variant of it too (CR 702.11e): the five colors, none left out.
    let every_variant = text.has("hexproof")
        && COLORS
            .iter()
            .all(|color| facts.colors_warded.contains(color));
    for color in facts.words_below(&["Color", "AddColor", "colors", "SetColors"]) {
        if !elsewhere && !every_variant && COLORS.contains(&color) && !names_color(text, color) {
            report("color", color);
        }
    }
    for (key, number) in &facts.numbers {
        if *number > 1 && *number < 99 && SAID.contains(key)
            && !names_number(text, *number)
            // "Six or more" is also "more than five".
            && !(["right", "at_least"].contains(key) && (names_number(text, number - 1) || names_number(text, number + 1)))
        {
            report("number", &format!("{number} (`{key}`)"));
        }
    }
}

/// The number a word of the text writes, when it counts something the rules count too: "two target creatures" are two
/// targets, "one, two, or three targets" a range, "two piles" the two names of one step.
fn number_of(before: &str, word: &str, after: &str) -> Option<i64> {
    if matches!(after, "times" | "more" | "piles") || after.starts_with('{') || before == "all" {
        return None;
    }
    match word {
        "two" => [
            "additional",
            "basic",
            "card",
            "cards",
            "counters",
            "creatures",
            "damage",
            "life",
            "lands",
            "tokens",
        ]
        .contains(&after)
        .then_some(2),
        "three" if before != "or" => Some(3),
        "four" => Some(4),
        "five" => Some(5),
        "six" => Some(6),
        "seven" => Some(7),
        "eight" => Some(8),
        "ten" => Some(10),
        "twenty" => Some(20),
        word => word
            .parse()
            .ok()
            .filter(|n| *n > 1 && !word.starts_with('+')),
    }
}

/// Subtypes and numbers of the text the rules do not have.
fn unanswered(text: &Text, facts: &Facts<'_>, found: &mut Vec<String>) {
    let mut report = |kind: &str, name: &str| {
        found.push(format!(
            "the text names the {kind} {name}, which the rules do not have"
        ));
    };
    for (place, word) in text.words.iter().enumerate() {
        let before = |back: usize| {
            place
                .checked_sub(back)
                .and_then(|place| text.words.get(place))
                .map_or("", String::as_str)
        };
        let after = text.words.get(place + 1).map_or("", String::as_str);
        if let Some(number) = number_of(before(1), word, after)
            // A bound can be written from the other side, and "minus four" as adding -4.
            && !facts
                .numbers
                .iter()
                .any(|(_, n)| [number, number - 1, number + 1, -number].contains(n))
            && !facts.repeats(number)
            && !facts.any_name(|name| {
                name.split(|c: char| !c.is_ascii_digit())
                    .any(|part| part == number.to_string())
            })
            && before(1) != "level"
        {
            report("number", word);
        }
        let Some(written) = text.written.get(place) else {
            continue;
        };
        if !written.starts_with(char::is_uppercase) || before(1) == "named" || before(2) == "named"
        {
            continue;
        }
        let mut subtypes: Vec<String> = singular_subtype(written, is_known_subtype)
            .into_iter()
            .collect();
        // The first word of a sentence is written large anyway.
        if is_known_subtype(written) && !matches!(before(1), "" | ".") && written != "The" {
            subtypes.push(written.clone());
        }
        let answered = |subtype: &String| {
            let small = subtype.to_lowercase();
            SILENT.contains(&subtype.as_str())
                || text.type_line.contains(subtype)
                // Its own name in short ("Gideon"), a token's name, and what a keyword action makes.
                || text.name.contains(subtype)
                || after == "of"
                || subtype == "Army" && facts.has("Amass")
                || subtype == "Jace" && facts.has("Empower")
                || after == "role"
                // Also inside a name, a word the rules choose ("Khans or Dragons") or the name of a known token.
                || facts.any_name(|name| name.to_lowercase().contains(&small))
        };
        if let Some(subtype) = subtypes.first().filter(|_| !subtypes.iter().any(answered)) {
            report("subtype", subtype);
        }
    }
}

/// Words in front of "counter" that are no kind of counter.
const NO_KIND: [&str; 63] = [
    "a",
    "additional",
    "all",
    "another",
    "any",
    "are",
    "chosen",
    "control",
    "different",
    "each",
    "eight",
    "eleven",
    "every",
    "existing",
    "fewer",
    "five",
    "four",
    "had",
    "has",
    "have",
    "instead",
    "is",
    "its",
    "last",
    "many",
    "more",
    "moved",
    "nine",
    "no",
    "noted",
    "and",
    "get",
    "would",
    "creature's",
    "of",
    "or",
    "other",
    "those",
    "one",
    "out",
    "own",
    "put",
    "remove",
    "removed",
    "seven",
    "six",
    "such",
    "ten",
    "that",
    "the",
    "their",
    "them",
    "then",
    "these",
    "this",
    "three",
    "to",
    "twenty",
    "two",
    "was",
    "were",
    "with",
    "x",
];

/// Primitives whose counters are +1/+1 (Blight: -1/-1) counters without a word of it.
const UNNAMED: [&str; 13] = [
    "SpellEntersWith",
    "Devour",
    "Enters",
    "Blight",
    "Riot",
    "Tribute",
    "Bloodthirst",
    "Graft",
    "PlusOneCountersPut",
    "PlusOneCounterPut",
    "R6600AdaptsFresh",
    "R6012fPayAnyAmount",
    "MayPlusOneInstead",
];

/// The kinds of counters of the text the rules do not have.
fn counters(text: &Text, facts: &Facts<'_>, found: &mut Vec<String>) {
    for (place, pair) in text.words.windows(2).enumerate() {
        let [kind, counter] = pair else { continue };
        // "the first time counters have been put on it".
        let first_time = kind == "time"
            && place
                .checked_sub(1)
                .and_then(|back| text.words.get(back))
                .is_some_and(|word| word == "first");
        if !matches!(counter.as_str(), "counter" | "counters")
            || first_time
            || NO_KIND.contains(&kind.as_str())
            || !kind.starts_with(|c: char| c.is_ascii_alphabetic() || "+-".contains(c))
        {
            continue;
        }
        // Some primitives put +1/+1 or -1/-1 counters without naming the kind.
        let plain = matches!(kind.as_str(), "+1/+1" | "-1/-1");
        if plain && facts.any_name(|name| UNNAMED.contains(&name)) {
            continue;
        }
        let bare = kind.trim_matches('\'');
        if !facts.any_name(|name| name.to_lowercase().contains(bare)) {
            found.push(format!(
                "the text names the {kind} counter, which the rules do not have"
            ));
        }
    }
}

/// The symbols of a cost in one order; `None` for words that are not all symbols of mana.
fn symbols(cost: &str) -> Option<Vec<&str>> {
    let mut symbols: Vec<&str> = cost.split_inclusive('}').collect();
    let mana = |symbol: &&str| {
        symbol
            .strip_prefix('{')
            .and_then(|rest| rest.strip_suffix('}'))
            .is_some_and(|inside| {
                !inside.is_empty()
                    && inside
                        .chars()
                        .all(|c| c.is_ascii_digit() || "WUBRGCSXP/".contains(c))
            })
    };
    symbols.sort_unstable();
    symbols.iter().all(mana).then_some(symbols)
}

/// The mana costs in front of an ability the rules do not have.
fn costs(text: &Text, facts: &Facts<'_>, found: &mut Vec<String>) {
    let mut starts = true;
    for (place, word) in text.written.iter().enumerate() {
        let first = std::mem::replace(&mut starts, word == ".");
        // `{T}: Add {G}.` has its mana after the colon; the cost ends at a colon or a comma.
        let ends = text.colons.contains(&(place + 1))
            || text.written.get(place + 1).is_some_and(|next| next == ",");
        if !first || !ends || word == "{X}" {
            continue;
        }
        let Some(cost) = symbols(word) else { continue };
        if !facts.any_name(|name| symbols(name).is_some_and(|known| known == cost)) {
            found.push(format!(
                "the text has the cost {word}, which the rules do not have"
            ));
        }
    }
}

/// The types, keywords, colors, counters, costs and numbers only one side has.
pub(super) fn check(text: &Text, facts: &Facts<'_>, found: &mut Vec<String>) {
    // A subtype whose rule stands in the reminder text only: cast from the graveyard and from nowhere else, then exiled.
    if text.type_line.contains("Vengeance") && !facts.has("Aftermath") {
        found.push("clause_missing: a Vengeance is cast only from the graveyard".to_owned());
    }
    unexplained(text, facts, found);
    unanswered(text, facts, found);
    counters(text, facts, found);
    costs(text, facts, found);
}
