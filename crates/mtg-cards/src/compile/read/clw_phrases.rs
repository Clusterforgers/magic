//! clw: phrases the print and the writers say differently and that mean the same whatever the card is ("the number of
//! Elves you control plus 2" and "2 plus the number of Elves you control"). A rule rewrites a phrase of a wording the
//! writers made; one that names an object again by a pronoun or by "that player" first counts the ability's targets.

use super::clw_clauses as clauses;
use super::clw_events;
use super::clw_facts;
use super::clw_groups as groups;
use super::clw_sentences as more;
use super::subtypes::{is_subtype, singular_subtype};
use crate::seek::Seek as _;
use std::collections::HashMap;
use std::sync::LazyLock;

use crate::ability::Ability;

/// The most wordings of an ability that are rewritten, the shortest first: the print is terse.
const MOST_TEXTS: usize = 512;

/// The most wordings of an ability a writer asks for on its way to another, for it to be rephrased.
const MOST_INNER: usize = 48;
/// The most wordings rewritten of an ability with more than [`MANY`] of them.
const MOST_OF_MANY: usize = 32;
/// How many wordings are many: the writers multiplied the wordings of an ability of many parts.
const MANY: usize = 16_384;
/// The most wordings made of one.
const MOST_EACH: usize = 20;
/// The most wordings added to an ability.
const MOST_ADDED: usize = 4096;

/// The colors, in the order the print lists them in no fixed way.
pub(super) const COLORS: [&str; 5] = ["white", "blue", "black", "red", "green"];

/// What a rule knows of the ability besides the wording.
pub(super) struct Told {
    /// How many targets the ability chooses.
    pub(super) targets: usize,
    /// Whether the ability is a spell's.
    pub(super) is_spell: bool,
    /// Whether the ability is a static one, whose "if" is "as long as".
    pub(super) is_static: bool,
}

/// A rule: the wordings a wording also has.
type Rule = fn(&str, &Told) -> Vec<String>;

/// The rules, each applied to what the ones before it made, with the words one of which a wording it rewrites has (none:
/// any wording).
const RULES: [(Rule, &[&str]); 106] = [
    (grammar, &["may", "then", "Then", "also"]),
    (more::x_is, &["x", "X"]),
    (groups::keyword_before_x, &["x", "X"]),
    (more::one_for_each, &["X"]),
    (groups::size_for_each, &["X"]),
    (also, &["also"]),
    (articles, &["or"]),
    (attached, &["fortified"]),
    (as_long_as, &["If", "As"]),
    (relative, &["that", "that's"]),
    (colors, &["or", "and/or"]),
    (and_or, &["any", "up"]),
    (plus, &["plus"]),
    (mana_value, &["value"]),
    (any_number, &["sacrifice", "Sacrifice"]),
    (keyword_groups, &["get"]),
    (counters_on, &["counters"]),
    (that_player, &["controls"]),
    (same_player, &["That"]),
    (they_gain, &["gain"]),
    (another_card, &["Draw"]),
    (controls_none, &["no"]),
    (quotes, &["gains", "gain", "has", "have", "with"]),
    (same_rule, &["can't"]),
    (unless, &["sacrifice", "Sacrifice"]),
    (taps_for_mana, &["taps"]),
    (colored_subjects, &["Each"]),
    (more::turn_last, &["turn"]),
    (more::turn_first, &["turn"]),
    (more::instead_if, &["instead"]),
    (more::if_you_do, &["exiled"]),
    (more::pays_plus, &["pays"]),
    (more::value_and_controller, &["less", "greater"]),
    (more::who_first, &["control", "controls"]),
    (more::either_change, &["becomes", "gains"]),
    (more::one_cast, &["cast"]),
    (more::union_order, &["or", "and/or"]),
    (more::it_is_the_source, &["it's"]),
    (more::one_of_counters, &["counter"]),
    (more::chosen_at_once, &["chosen"]),
    (more::creature_with_base, &["base"]),
    (more::it_is_also, &["addition"]),
    (more::damage_amount_first, &["damage"]),
    (more::twice, &["then", "Then"]),
    (more::are_attached, &["attached"]),
    (more::blocked_by_either, &["blocked"]),
    (more::you_after_others, &["scry", "surveil", "draw"]),
    (more::protections, &["protection"]),
    (more::one_article, &["or"]),
    (more::when_it_does, &["connives", "explores"]),
    (more::spell_target_it, &["That", "that"]),
    (more::search_for, &["search", "Search"]),
    (groups::historic, &["Saga"]),
    (clauses::condition_last, &["As", "If"]),
    (clauses::its_controller, &["dies"]),
    (clauses::and_whenever, &["enters"]),
    (clauses::without, &["without"]),
    (clauses::same_step, &["Return"]),
    (clauses::types_at_once, &["addition", "legendary"]),
    (clauses::becomes_with_base, &["base"]),
    (clauses::all_of_them, &["each", "Each"]),
    (clauses::last_step_apart, &["and"]),
    (clauses::turn_once, &["turn"]),
    (groups::one_group, &["Whenever"]),
    (groups::that_player_does, &["they"]),
    (groups::enchanted_kind, &["Enchanted"]),
    (groups::opponents_control_none, &["opponent"]),
    (groups::each_card_of_kinds, &["and/or"]),
    (groups::all_then_they, &["all"]),
    (groups::static_times, &["cast", "turn"]),
    (groups::each_as_all, &["Each"]),
    (groups::keyword_before_quote, &["except"]),
    (groups::others_after_you, &["Draw", "each", "Each"]),
    (groups::still_lands, &["creatures"]),
    (more::if_you_do_first, &["do"]),
    (more::turn_twice, &["turn"]),
    (
        more::both_at_once,
        &["white", "blue", "black", "red", "green", "counter"],
    ),
    (more::this_combat, &["combat"]),
    (more::no_then, &["Then"]),
    (more::two_joined, &[]),
    (clw_events::that_opponent, &["opponent"]),
    (clw_events::on_the_battlefield, &["controls"]),
    (clw_events::any_number_in_cost, &["Remove"]),
    (clw_events::all_are, &["addition"]),
    (clw_events::puts_onto, &["graveyard"]),
    (clw_events::only_as_a_sorcery, &["sorcery"]),
    (clw_events::they_of_the_event, &["creatures"]),
    (clw_events::to_that_player, &["instead"]),
    (clw_events::same_is_true, &["control"]),
    (clw_facts::if_it_had, &["dies"]),
    (clw_facts::can_not_if, &["can't"]),
    (clw_facts::if_it_is, &["if"]),
    (clw_facts::the_exiled_card, &["Exile"]),
    (clw_facts::has_counters, &["counters"]),
    (clw_facts::sacrifice_own, &["sacrifice", "Sacrifice"]),
    (clw_facts::one_or_more_of, &["control"]),
    (clw_facts::prevent_all, &["Prevent"]),
    (clw_facts::spell_of_colors, &["cast"]),
    (
        clw_facts::verb_once,
        &["lose", "loses", "gain", "gains", "have"],
    ),
    (clw_facts::group_once, &["can't"]),
    (clw_facts::who_searched, &["shuffle"]),
    (clw_facts::turn_after_quote, &["becomes"]),
    (clw_facts::card_or_card, &["card"]),
    (clw_facts::if_you_can_not, &["unless"]),
    (clw_facts::can_not_block, &["block"]),
    (value_after_comma, &["where"]),
];

/// The wordings of the ability with their phrases said the other way.
pub(super) fn clw_phrase_wordings(ability: &Ability, texts: &mut Vec<String>) {
    if texts.is_empty() || super::written_memo::in_parts() {
        return;
    }
    // A writer on its way to another ability keeps a bounded number of wordings: more would push out its own.
    if texts.len() > MOST_INNER && !super::written_memo::outer() {
        return;
    }
    let told = Told {
        targets: targets(ability),
        is_spell: matches!(ability, Ability::Spell { .. }),
        is_static: matches!(
            ability,
            Ability::Static { .. } | Ability::CostModifier { .. } | Ability::Rule { .. }
        ),
    };
    let most = if texts.len() > MANY {
        MOST_OF_MANY
    } else {
        MOST_TEXTS
    };
    let mut added = Vec::new();
    let mut shortest: Vec<&String> = texts.iter().collect();
    shortest.sort_by_key(|text| text.len());
    for text in shortest.into_iter().take(most) {
        added.extend(rephrased(text, &told));
        if added.len() >= MOST_ADDED {
            break;
        }
    }
    let mut seen: std::collections::HashSet<String> = texts.iter().cloned().collect();
    added.retain(|text| seen.insert(text.clone()));
    texts.extend(added);
}

/// Which rules each word calls, a bit for each; the rules of [`RULES`] first and those of `SAME` second.
type Calls = HashMap<&'static str, (u128, u128)>;

/// The words of the rules, and the rules that need none.
static CALLS: LazyLock<(Calls, u128)> = LazyLock::new(|| {
    let mut calls = Calls::new();
    let mut always = 0;
    for (at, (_, words)) in RULES.iter().enumerate() {
        if words.is_empty() {
            always |= 1 << at;
        }
        for word in *words {
            calls.entry(word).or_default().0 |= 1 << at;
        }
    }
    for (at, (from, _)) in more::SAME.iter().enumerate() {
        if let Some(word) = whole_word(from) {
            calls.entry(word).or_default().1 |= 1 << at;
        }
    }
    (calls, always)
});

/// The word without the marks around it.
fn bare(word: &str) -> &str {
    word.trim_matches(|c: char| !c.is_alphanumeric())
}

/// The longest word a phrase holds whole: the ones at its ends may go on in a text.
fn whole_word(phrase: &'static str) -> Option<&'static str> {
    let words: Vec<&str> = phrase.split(' ').collect();
    let inner = words.get(1..words.len().saturating_sub(1))?;
    inner
        .iter()
        .map(|word| bare(word))
        .max_by_key(|word| word.len())
        .filter(|word| !word.is_empty())
}

/// The rules the words of a wording call.
fn called(text: &str) -> (u128, u128) {
    let (calls, always) = &*CALLS;
    text.split([' ', '\n'])
        .fold((*always, 0), |(rules, same), word| {
            let (more, other) = calls.get(bare(word)).copied().unwrap_or_default();
            (rules | more, same | other)
        })
}

/// The other wordings of one wording.
pub(super) fn rephrased(text: &str, told: &Told) -> Vec<String> {
    let mut forms = vec![(text.to_owned(), called(text))];
    let add = |forms: &mut Vec<(String, (u128, u128))>, form: String| {
        if forms.len() < MOST_EACH && forms.iter().all(|(known, _)| *known != form) {
            let calls = called(&form);
            forms.push((form, calls));
        }
    };
    let (_, same) = forms[0].1;
    for form in more::same(text, same) {
        add(&mut forms, form);
    }
    for (bit, (rule, _)) in RULES.iter().enumerate() {
        for at in 0..forms.len() {
            if forms[at].1.0 >> bit & 1 == 1 {
                for form in rule(&forms[at].0, told) {
                    add(&mut forms, form);
                }
            }
        }
    }
    // What the rules made may hold a phrase of one meaning too.
    for at in 1..forms.len() {
        let (_, same) = forms[at].1;
        for form in more::same(&forms[at].0, same) {
            add(&mut forms, form);
        }
    }
    forms.into_iter().skip(1).map(|(form, _)| form).collect()
}

/// How many targets the ability chooses, those of its inner abilities included.
fn targets(ability: &Ability) -> usize {
    fn count(value: &serde_json::Value) -> usize {
        match value {
            serde_json::Value::Object(map) => map
                .iter()
                .map(|(key, value)| {
                    let own = match value {
                        serde_json::Value::Array(all) if key == "targets" => all.len(),
                        _ => 0,
                    };
                    own + count(value)
                })
                .sum(),
            serde_json::Value::Array(all) => all.iter().map(count).sum(),
            _ => 0,
        }
    }
    serde_json::to_value(ability).map_or(usize::MAX, |value| count(&value))
}

/// The text with its first letter a capital.
pub(super) fn capital(text: &str) -> String {
    let mut chars = text.chars();
    chars.next().map_or_else(String::new, |first| {
        first.to_uppercase().chain(chars).collect()
    })
}

/// The singular of a plural type or subtype.
pub(super) fn one_of(many: &str) -> Option<String> {
    let types = ["artifact", "creature", "enchantment", "land"];
    singular_subtype(many, |one| is_subtype(one) || types.contains(&one))
}

/// The text with every `from` as `to`, if there is one.
fn swapped(text: &str, from: &str, to: &str) -> Vec<String> {
    if text.contains(from) {
        vec![text.replace(from, to)]
    } else {
        Vec::new()
    }
}

/// Where the phrase that starts at `at` ends: before a comma, a period, a quote or a line's end.
fn phrase_end(text: &str, at: usize) -> usize {
    text[at..]
        .find([',', '.', '"', '\n', ';', ':'])
        .map_or(text.len(), |end| at + end)
}

/// The rest of a text split into its phrase and what follows it.
pub(super) fn phrase(text: &str) -> (&str, &str) {
    text.split_at(phrase_end(text, 0))
}

/// The orders of up to three parts.
pub(super) fn orders<'a>(parts: &[&'a str]) -> Vec<Vec<&'a str>> {
    match *parts {
        [a, b] => vec![vec![a, b], vec![b, a]],
        [a, b, c] => [
            [a, b, c],
            [a, c, b],
            [b, a, c],
            [b, c, a],
            [c, a, b],
            [c, b, a],
        ]
        .map(|order| order.to_vec())
        .to_vec(),
        _ => Vec::new(),
    }
}

/// "A and/or B" and "A, B, and/or C".
fn listed(parts: &[&str]) -> String {
    match parts {
        [a, b] => format!("{a} and/or {b}"),
        [first @ .., last] => format!("{}, and/or {last}", first.join(", ")),
        [] => String::new(),
    }
}

/// Words said twice, and an activation limit joined to the steps as if it were one.
fn grammar(text: &str, _: &Told) -> Vec<String> {
    if !(text.contains("you may you may")
        || text.contains("hen then ")
        || text.contains(" also also ")
        || text.contains(", then activate only"))
    {
        return Vec::new();
    }
    let changed = text
        .swap_all("you may you may ", "you may ")
        .swap_all("Then then ", "Then ")
        .swap_all(" also also ", " also ")
        .swap_all(", then activate only ", ". Activate only ");
    if changed == text {
        Vec::new()
    } else {
        vec![changed]
    }
}

/// "Then that creature also gains" as "That creature gains": the steps are in their order either way.
fn also(text: &str, _: &Told) -> Vec<String> {
    if !text.contains(" also ") {
        return Vec::new();
    }
    let plain = text.swap_all(" also ", " ");
    let mut parts = plain.split(". Then ");
    let mut out = parts.next().unwrap_or_default().to_owned();
    for part in parts {
        out.push_str(". ");
        out.push_str(&capital(part));
    }
    vec![plain, out]
}

/// "a Knight, an Aura, or a legendary artifact card" as "a Knight, Aura, or legendary artifact card".
fn articles(text: &str, _: &Told) -> Vec<String> {
    let Some((or, len)) = [", or a ", ", or an "]
        .iter()
        .find_map(|word| Some((text.find(word)?, word.len())))
    else {
        return Vec::new();
    };
    let last = or + len;
    if !text[last..phrase_end(text, last)].contains(" card") {
        return Vec::new();
    }
    let sentence = text[..or].rfind(". ").map_or(0, |at| at + 2);
    let mut head = text[..or].to_owned();
    let mut dropped = false;
    while let Some((at, word)) = [", a ", ", an "]
        .iter()
        .filter_map(|word| Some((head.rfind(word)?, *word)))
        .max_by_key(|(at, _)| *at)
        .filter(|(at, _)| *at > sentence)
    {
        // Every item between is one noun: another comma ends the list.
        let item = &head[at + word.len()..];
        if item
            .split(", ")
            .next()
            .is_some_and(|item| item.contains(' '))
        {
            break;
        }
        head.replace_range(at..at + word.len(), ", ");
        dropped = true;
    }
    if dropped {
        vec![format!("{head}, or {}", &text[last..])]
    } else {
        Vec::new()
    }
}

/// What a permanent is attached to under the names of the other kinds of attachments: the data says "attached".
fn attached(text: &str, _: &Told) -> Vec<String> {
    const NAMES: [&str; 5] = [
        "enchanted creature",
        "equipped creature",
        "enchanted land",
        "enchanted artifact",
        "enchanted permanent",
    ];
    if !text.contains("fortified land") || NAMES.iter().any(|name| text.contains(name)) {
        return Vec::new();
    }
    let pronoun = text
        .swap_all("it's the first ", "")
        .split(|c: char| !c.is_alphanumeric())
        .any(|word| matches!(word, "it" | "It" | "its" | "Its"))
        || text
            .cut_once("fortified land")
            .is_some_and(|(_, rest)| rest.contains('~'));
    let land = text.contains(" that land");
    let mut out = Vec::new();
    for name in NAMES {
        // "That land" is the enchanted land, and no creature or artifact.
        if land && name != "enchanted land" {
            continue;
        }
        out.push(text.swap_all("fortified land", name));
        // An "it" the writers left may name the attachment: a second one would say both are one object.
        if !pronoun {
            out.push(
                text.swap_once("fortified land", name)
                    .swap_all("fortified land", "it"),
            );
        }
    }
    out
}

/// A static ability's "If it's tapped, ..." and "If C, this spell can't be countered".
fn as_long_as(text: &str, told: &Told) -> Vec<String> {
    if !told.is_static {
        return Vec::new();
    }
    if let Some(rest) = text.strip_prefix("If it's ") {
        return vec![format!("As long as ~ is {rest}")];
    }
    text.strip_prefix("As long as ")
        .filter(|rest| {
            rest.trim_end_matches('.')
                .ends_with(", ~ can't be countered")
        })
        .map(|rest| format!("If {rest}"))
        .into_iter()
        .collect()
}

/// "cards in your graveyard that are instant and/or sorcery" as "instant and/or sorcery cards in your graveyard", and
/// "noncreature permanent that's blue and/or black" as "blue or black noncreature permanent".
fn relative(text: &str, _: &Told) -> Vec<String> {
    const HEADS: [&str; 5] = [
        "the number of ",
        " or more ",
        "each ",
        "target ",
        "another ",
    ];
    let Some((at, word)) = [" that are ", " that's "]
        .iter()
        .filter_map(|word| Some((text.find(word)?, *word)))
        .min()
    else {
        return Vec::new();
    };
    let after = at + word.len();
    // The union is all the clause says: "and/or" with one word on each side.
    let words: Vec<&str> = text[after..phrase_end(text, after)].split(' ').collect();
    let (union, tail) = match words.as_slice() {
        [first, "and/or", second, tail @ ..] => ([*first, *second], tail.join(" ")),
        _ => return Vec::new(),
    };
    // What follows is no part of the group.
    if !(tail.is_empty() || tail.starts_with("plus ") || tail.starts_with("get")) {
        return Vec::new();
    }
    let Some(start) = HEADS
        .iter()
        .filter_map(|head| Some(text[..at].rfind(head)? + head.len()))
        .max()
    else {
        return Vec::new();
    };
    let group = &text[start..at];
    if group.contains([',', '.', '"']) {
        return Vec::new();
    }
    let rest = &text[after + union[0].len() + " and/or ".len() + union[1].len()..];
    let one = word == " that's ";
    let joint = if one { "or" } else { "and/or" };
    let kinds = union
        .iter()
        .all(|kind| kind.ends_with('s') || *kind == "Spacecraft");
    let mut out = Vec::new();
    for [a, b] in [union, [union[1], union[0]]] {
        let group = if one || !kinds {
            format!("{a} {joint} {b} {group}")
        } else if let Some(place) = group.strip_prefix("permanents") {
            format!("{a} {joint} {b}{place}")
        } else {
            continue;
        };
        out.push(format!("{}{group}{rest}", &text[..start]));
    }
    out
}

/// Two colors or two types in either order.
fn colors(text: &str, _: &Told) -> Vec<String> {
    const TYPES: [&str; 7] = [
        "artifact",
        "creature",
        "enchantment",
        "land",
        "planeswalker",
        "instant",
        "sorcery",
    ];
    let mut out = Vec::new();
    for joint in [" or ", " and/or "] {
        for (at, _) in text.match_indices(joint) {
            let (head, a) = text[..at].rsplit_once(' ').unwrap_or(("", &text[..at]));
            let after = &text[at + joint.len()..];
            let (b, tail) = after.split_at(after.find([' ', ',', '.']).unwrap_or(after.len()));
            // After a comma the two end a longer list.
            if a == b || head.ends_with(',') {
                continue;
            }
            let (before, word) = head.rsplit_once(' ').unwrap_or(("", head));
            if COLORS.contains(&a) && COLORS.contains(&b) {
                out.push(format!("{head} {b}{joint}{a}{tail}"));
            } else if TYPES.contains(&a)
                && TYPES.contains(&b)
                // A quality before or after the two could be of one of them.
                && !tail.starts_with(" with")
                && !tail.starts_with(" that")
            {
                match word {
                    "target" | "another" | "other" | "each" => {
                        out.push(format!("{head} {b}{joint}{a}{tail}"));
                    }
                    "a" | "an" => out.push(format!(
                        "{before} {} {b}{joint}{a}{tail}",
                        super::triggers::article(b)
                    )),
                    _ => {}
                }
            }
        }
    }
    out
}

/// "any number of creature or land cards" as "any number of creature and/or land cards".
fn and_or(text: &str, _: &Told) -> Vec<String> {
    let Some(at) = ["any number of ", "up to two ", "up to three "]
        .iter()
        .find_map(|head| Some(text.find(head)? + head.len()))
    else {
        return Vec::new();
    };
    let words: Vec<&str> = text[at..].splitn(5, ' ').collect();
    match words.as_slice() {
        [a, "or", b, "cards", rest] => vec![format!("{}{a} and/or {b} cards {rest}", &text[..at])],
        _ => Vec::new(),
    }
}

/// "the number of Elves you control plus 2" as "2 plus the number of Elves you control".
fn plus(text: &str, _: &Told) -> Vec<String> {
    const HEAD: &str = "the number of ";
    let Some(at) = text.find(HEAD) else {
        return Vec::new();
    };
    let (sum, rest) = phrase(&text[at..]);
    match sum.cut_once(" plus ") {
        Some((count, number))
            if !number.is_empty() && number.bytes().all(|digit| digit.is_ascii_digit()) =>
        {
            vec![format!("{}{number} plus {count}{rest}", &text[..at])]
        }
        _ => Vec::new(),
    }
}

/// "that spell's mana value" as "the mana value of that spell".
fn mana_value(text: &str, _: &Told) -> Vec<String> {
    const TAIL: &str = "'s mana value";
    let Some(end) = text.find(TAIL) else {
        return Vec::new();
    };
    let Some(start) = ["that ", "the sacrificed ", "the exiled ", "the discarded "]
        .iter()
        .filter_map(|word| text[..end].rfind(word))
        .max()
    else {
        return Vec::new();
    };
    let owner = &text[start..end];
    if owner.contains([',', '.', '"']) || owner.split(' ').count() > 4 {
        return Vec::new();
    }
    vec![format!(
        "{}the mana value of {owner}{}",
        &text[..start],
        &text[end + TAIL.len()..]
    )]
}

/// "you sacrifice any number of tokens, any number of artifacts, and/or any number of enchantments" as "sacrifice any
/// number of artifacts, enchantments, and/or tokens".
fn any_number(text: &str, _: &Told) -> Vec<String> {
    const EACH: &str = "any number of ";
    let Some(at) = text.place_of("sacrifice any number of ").map(|at| at + 10) else {
        return Vec::new();
    };
    let end = text[at..].find('.').map_or(text.len(), |end| at + end);
    let list = text[at..end]
        .swap_all(", and/or ", ", ")
        .swap_all(" and/or ", ", ");
    let parts: Option<Vec<&str>> = list
        .split(", ")
        .map(|part| part.strip_prefix(EACH))
        .collect();
    let Some(parts) = parts.filter(|parts| parts.iter().all(|part| !part.contains(' '))) else {
        return Vec::new();
    };
    let head = &text[..at];
    let imperative = head
        .strip_suffix("you sacrifice ")
        .map(|head| format!("{head}sacrifice "));
    let head = imperative.as_deref().unwrap_or(head);
    orders(&parts)
        .iter()
        .map(|parts| format!("{head}{EACH}{}{}", listed(parts), &text[end..]))
        .collect()
}

/// "Creatures you control with deathtouch, you control with lifelink, and you control with flying get" as "Each creature
/// you control with flying, deathtouch, and/or lifelink gets".
fn keyword_groups(text: &str, _: &Told) -> Vec<String> {
    const HEAD: &str = "reatures you control with ";
    let Some(at) = text.find(HEAD).and_then(|at| at.checked_sub(1)) else {
        return Vec::new();
    };
    let after = at + 1 + HEAD.len();
    let Some(end) = text[after..].place_of(" get ").map(|end| after + end) else {
        return Vec::new();
    };
    let list = text[after..end]
        .swap_all(", and you control with ", ", ")
        .swap_all(" and you control with ", ", ")
        .swap_all(", you control with ", ", ");
    let parts: Vec<&str> = list.split(", ").collect();
    if parts.iter().any(|part| part.contains([' ', '.'])) {
        return Vec::new();
    }
    let each = if text[at..].starts_with('C') {
        "Each"
    } else {
        "each"
    };
    orders(&parts)
        .iter()
        .map(|parts| {
            format!(
                "{}{each} creature you control with {} gets {}",
                &text[..at],
                listed(parts),
                &text[end + 5..]
            )
        })
        .collect()
}

/// "each creature you control with +1/+1 counters on them" as "... with a +1/+1 counter on it".
fn counters_on(text: &str, _: &Told) -> Vec<String> {
    if !text.contains("ach creature you control with +1/+1 counters on them") {
        return Vec::new();
    }
    vec![text.swap_all(
        "ach creature you control with +1/+1 counters on them",
        "ach creature you control with a +1/+1 counter on it",
    )]
}

/// The ability's one target player named again as "that player".
fn that_player(text: &str, told: &Told) -> Vec<String> {
    if !text.contains(" controls") {
        return Vec::new();
    }
    if told.targets != 1 {
        return Vec::new();
    }
    ["target player", "target opponent"]
        .iter()
        .filter_map(|name| {
            let first = text.to_lowercase().find(name)? + name.len();
            let rest = &text[first..];
            rest.contains(&format!("{name} controls")).then(|| {
                format!(
                    "{}{}",
                    &text[..first],
                    rest.swap_all(&format!("{name} controls"), "that player controls")
                )
            })
        })
        .collect()
}

/// "Target player discards a card. That player mills a card." as "Target player discards a card, then mills a card.",
/// and the controller of a countered spell as "that player" once the text named them.
fn same_player(text: &str, told: &Told) -> Vec<String> {
    if told.targets != 1 {
        return Vec::new();
    }
    if text.contains(" unless its controller pays ") {
        return swapped(text, ". That creature's controller ", ". That player ");
    }
    let Some((first, second)) = text.cut_once(". That player ") else {
        return Vec::new();
    };
    let one = ["Target player ", "Target opponent "]
        .iter()
        .any(|head| first.starts_with(head))
        && !first.contains([',', '.', '"'])
        && !second.trim_end_matches('.').contains(['.', '"']);
    if one {
        vec![
            format!("{first}, then {second}"),
            format!("{first} and {second}"),
        ]
    } else {
        Vec::new()
    }
}

/// "Create two 1/1 ... tokens. Those tokens gain haste" as "They gain haste": the sentence before names one group.
fn they_gain(text: &str, _: &Told) -> Vec<String> {
    for (made, again) in [
        ("tokens", ["Those tokens gain ", "Then those tokens gain "]),
        (
            "cards",
            ["That creature card gain ", "Then that creature card gain "],
        ),
        (
            "cards",
            ["Those creatures gain ", "Then those creatures gain "],
        ),
        ("cards", ["Those cards gain ", "Then those cards gain "]),
    ] {
        for again in again {
            let Some(at) = text.find(again) else {
                continue;
            };
            let Some(before) = text[..at].strip_suffix(". ") else {
                continue;
            };
            let sentence = &before[before.rfind([':', '•']).unwrap_or(0)..];
            let sentence = sentence.rsplit(". ").next().unwrap_or(sentence);
            let verb = match made {
                "tokens" => "reate ",
                "cards" => "eturn ",
                _ => "",
            };
            let earlier = made.starts_with("target") && before.matches(made).count() == 1;
            if earlier || sentence.contains(verb) && sentence.matches(made).count() == 1 {
                return vec![format!("{before}. They gain {}", &text[at + again.len()..])];
            }
        }
    }
    Vec::new()
}

/// "draw a card. Draw a card if" as "draw a card. Draw another card if".
fn another_card(text: &str, _: &Told) -> Vec<String> {
    swapped(
        text,
        "draw a card. Draw a card if ",
        "draw a card. Draw another card if ",
    )
}

/// "When you control no legendary Vampires" as "When you don't control a legendary Vampire".
fn controls_none(text: &str, _: &Told) -> Vec<String> {
    const HEAD: &str = "hen you control no ";
    let Some(at) = text.find(HEAD) else {
        return Vec::new();
    };
    let (group, rest) = phrase(&text[at + HEAD.len()..]);
    let (kind, noun) = group
        .rsplit_once(' ')
        .map_or(("", group), |(kind, noun)| (kind, noun));
    if kind.contains(' ') || !noun.ends_with('s') {
        return Vec::new();
    }
    let Some(noun) = one_of(noun) else {
        return Vec::new();
    };
    let one = if kind.is_empty() {
        noun
    } else {
        format!("{kind} {noun}")
    };
    let article = if one.to_lowercase().starts_with(['a', 'e', 'i', 'o', 'u']) {
        "an"
    } else {
        "a"
    };
    vec![format!(
        "{}hen you don't control {article} {one}{rest}",
        &text[..at]
    )]
}

/// The periods of quoted abilities: the one that ends the sentence is the last one's own.
fn quotes(text: &str, _: &Told) -> Vec<String> {
    if !text.contains(".\"") {
        return Vec::new();
    }
    let changed = text.swap_all(".\" and ", "\" and ").swap_all(".\".", ".\"");
    if changed == text {
        Vec::new()
    } else {
        vec![changed]
    }
}

/// "~ can't be blocked this turn, then target creature can't be blocked this turn" as "~ and target creature can't be
/// blocked this turn".
fn same_rule(text: &str, _: &Told) -> Vec<String> {
    const CANT: &str = " can't ";
    let Some(first) = text.find(CANT) else {
        return Vec::new();
    };
    let rest = &text[first..];
    for joint in [", then ", ". Then ", ". ", " and "] {
        let Some((rule, second)) = rest.split_once(joint) else {
            continue;
        };
        let Some((other, tail)) = second.split_once(CANT) else {
            continue;
        };
        let ends = rule
            .strip_prefix(CANT)
            .and_then(|said| tail.strip_prefix(said))
            .is_some_and(|tail| tail.is_empty() || tail.starts_with('.'));
        if ends && !rule.contains([',', '.', '"']) && !other.contains([',', '.', '"']) {
            let mut other = other.to_owned();
            if joint == ". " {
                other = other.to_lowercase();
            }
            return vec![format!("{} and {other}{CANT}{tail}", &text[..first])];
        }
    }
    Vec::new()
}

/// "with flying where X is the result" as "with flying, where X is the result".
fn value_after_comma(text: &str, _: &Told) -> Vec<String> {
    match text.cut_once(" where X is ") {
        Some((head, value)) if !head.ends_with([',', '.']) => {
            vec![format!("{head}, where X is {value}")]
        }
        _ => Vec::new(),
    }
}

/// "you may return a land you control to its owner's hand. Then sacrifice ~ if you can't" as "sacrifice ~ unless you
/// return a land you control to its owner's hand".
fn unless(text: &str, _: &Told) -> Vec<String> {
    let Some((head, tail)) = text.cut_once("you may return ") else {
        return Vec::new();
    };
    ["it", "~"]
        .iter()
        .find_map(|object| {
            let (returned, rest) =
                tail.cut_once(&format!(". Then sacrifice {object} if you can't"))?;
            (!returned.contains([',', '.', '"']) && head.matches(". ").count() == 0)
                .then(|| format!("{head}sacrifice ~ unless you return {returned}{rest}"))
        })
        .into_iter()
        .flat_map(|text| {
            [
                text.swap_once("sacrifice ~ unless", "sacrifice it unless"),
                text,
            ]
        })
        .collect()
}

/// "Whenever a player taps a Mountain for mana, that player adds" as "Whenever a Mountain is tapped for mana, its
/// controller adds": only its controller taps a land for mana.
fn taps_for_mana(text: &str, _: &Told) -> Vec<String> {
    let changed = text
        .strip_prefix("Whenever a player taps ")
        .and_then(|rest| {
            let (land, rest) = rest.cut_once(" for mana, that player adds ")?;
            (!land.contains([',', '.']))
                .then(|| format!("Whenever {land} is tapped for mana, its controller adds {rest}"))
        });
    changed.into_iter().collect()
}

/// "All creatures get -1/-1 until end of turn. Each green creature and each white creature get -2/-2 until end of turn."
/// as "... Creatures that are green and/or white get an additional -2/-2 until end of turn."
fn colored_subjects(text: &str, _: &Told) -> Vec<String> {
    let mut out = Vec::new();
    if !text.contains(" creature and each ") {
        return out;
    }
    for a in COLORS {
        for b in COLORS {
            let pair = format!("Each {a} creature and each {b} creature get ");
            if a == b || !text.contains(&pair) {
                continue;
            }
            for (a, b) in [(a, b), (b, a)] {
                let one = format!("Creatures that are {a} and/or {b} get ");
                out.push(text.swap_once(&pair, &one));
                if text.starts_with("All creatures get ") {
                    out.push(text.swap_once(&pair, &format!("{one}an additional ")));
                }
            }
        }
    }
    out
}
