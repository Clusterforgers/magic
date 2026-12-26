//! One printed sentence that says what several abilities do, told apart into a full sentence for each of them: "you and
//! this creature have hexproof", "it gets +1/+1, has reach, and can't block", "whenever this creature attacks or blocks".
//! Each sentence keeps the condition the printed one states for all, and is proven like a clause of its own.

use crate::seek::Seek as _;

/// The most sentences one clause is told apart into, and the most ways that are tried.
const MOST: usize = 6;
const WAYS: usize = 48;

/// The words a predicate starts with.
const VERBS: [&str; 18] = [
    "gets ",
    "get ",
    "has ",
    "have ",
    "can't ",
    "can ",
    "is ",
    "are ",
    "doesn't ",
    "don't ",
    "loses ",
    "lose ",
    "must ",
    "attacks ",
    "attack each ",
    "blocks ",
    "block each ",
    "do so",
];

/// The words a second statement with its own subject starts with.
const STARTS: [&str; 9] = [
    "it ",
    "its ",
    "they ",
    "all creatures able to block ",
    "you may ",
    "equip abilities ",
    "prevent ",
    "abilities ",
    "creatures ",
];

/// The verbs after "can't ... or ...".
const CANT: [&str; 9] = [
    "activate ",
    "attack ",
    "be ",
    "block",
    "cast ",
    "crew ",
    "draw ",
    "gain ",
    "play ",
];

/// The events told together, each with the words it is told alone with.
const EVENTS: [(&str, [&str; 2]); 7] = [
    (
        " blocks or becomes blocked by ",
        [" blocks ", " becomes blocked by "],
    ),
    (
        " blocks or becomes blocked",
        [" blocks", " becomes blocked"],
    ),
    (" attacks or blocks", [" attacks", " blocks"]),
    (" enters or dies", [" enters", " dies"]),
    (
        " enters or is turned face up",
        [" enters", " is turned face up"],
    ),
    (" entering or dying ", [" entering ", " dying "]),
    (" dealt to and dealt by ", [" dealt to ", " dealt by "]),
];

/// Where `sep` stands in a text outside quotes.
fn outside(text: &str, sep: &str) -> Vec<usize> {
    text.match_indices(sep)
        .map(|(at, _)| at)
        .filter(|&at| text[..at].matches('"').count().is_multiple_of(2))
        .collect()
}

/// A text with its first letter as a sentence has it.
fn sentence(text: &str) -> String {
    let mut chars = text.trim().chars();
    let mut out: String = chars
        .next()
        .map_or_else(String::new, |first| first.to_uppercase().collect());
    out.push_str(chars.as_str());
    if !out.ends_with(['.', '"']) {
        out.push('.');
    }
    out
}

/// The condition a sentence starts with, with its comma, and what it says under it.
fn lead(text: &str) -> (&str, &str) {
    let starts = [
        "As long as ",
        "During your turn",
        "as long as ",
        "during your turn",
    ];
    if !starts.iter().any(|start| text.starts_with(start)) {
        return ("", text);
    }
    outside(text, ", ")
        .first()
        .map_or(("", text), |&at| text.split_at(at + 2))
}

/// The subject of a statement: the words before its first verb.
fn subject(main: &str) -> Option<&str> {
    VERBS
        .iter()
        .filter_map(|verb| main.place_of(&format!(" {verb}")))
        .min()
        .map(|at| &main[..at])
        .filter(|subject| !subject.is_empty() && !subject.contains([',', '"', '.']))
}

/// A list in words: "a", "a and b", "a, b, and c".
fn listed(parts: &[&str]) -> String {
    match parts {
        [] => String::new(),
        [one] => (*one).to_owned(),
        [one, two] => format!("{one} and {two}"),
        [first @ .., last] => format!("{}, and {last}", first.join(", ")),
    }
}

/// The condition a statement ends with.
fn tail(part: &str) -> Option<&str> {
    let as_long = outside(part, " as long as ").first().copied();
    as_long
        .or_else(|| {
            part.ends_with(" during your turn")
                .then(|| part.len() - " during your turn".len())
        })
        .map(|at| &part[at..])
}

/// The statements of a sentence with one subject and several predicates, in every way of keeping neighbors together.
fn predicates(text: &str) -> Vec<Vec<String>> {
    let (head, main) = lead(text.trim_end_matches('.'));
    let Some(who) = subject(main) else {
        return Vec::new();
    };
    let said = &main[who.len() + 1..];
    let mut cuts: Vec<(usize, usize)> = Vec::new();
    for sep in [", and ", ", ", " and "] {
        for at in outside(said, sep) {
            let after = &said[at + sep.len()..];
            let starts = VERBS
                .iter()
                .chain(&STARTS)
                .any(|start| after.starts_with(start));
            if starts
                && !cuts
                    .iter()
                    .any(|&(from, to)| at < to && from < at + sep.len())
            {
                cuts.push((at, at + sep.len()));
            }
        }
    }
    cuts.sort_unstable();
    if cuts.is_empty() || cuts.len() >= MOST {
        return Vec::new();
    }
    let mut parts = Vec::new();
    let mut from = 0;
    for &(at, next) in &cuts {
        parts.push(&said[from..at]);
        from = next;
    }
    parts.push(&said[from..]);
    // A condition at the end of a list is one for all of it, unless another part has its own.
    let last = parts.len() - 1;
    let shared =
        tail(parts[last]).filter(|_| parts[..last].iter().all(|part| tail(part).is_none()));
    if let Some(shared) = shared {
        parts[last] = parts[last].strip_suffix(shared).unwrap_or(parts[last]);
    }
    let shared = shared.unwrap_or_default();
    let mut found = Vec::new();
    let mut told_ways: Vec<Vec<Vec<&str>>> = Vec::new();
    for mask in 1..1_usize << cuts.len() {
        let mut ways = Vec::new();
        let mut group = vec![parts[0]];
        for (at, &part) in parts.iter().enumerate().skip(1) {
            if mask & (1 << (at - 1)) == 0 {
                group.push(part);
                continue;
            }
            ways.push(std::mem::replace(&mut group, vec![part]));
        }
        ways.push(group);
        told_ways.push(ways);
    }
    // The first and the last of three are one statement when the one between them is of another kind: "gets +3/+3, must be
    // blocked if able, and is goaded".
    if let [first, between, last] = parts.as_slice() {
        told_ways.push(vec![vec![*first, *last], vec![*between]]);
    }
    for ways in told_ways {
        let told = ways.iter().map(|group| {
            let own = STARTS.iter().find(|start| group[0].starts_with(*start));
            let words = listed(group);
            let words = match own {
                None => format!("{who} {words}"),
                Some(&"it " | &"they ") => {
                    format!(
                        "{who} {}",
                        words.split_once(' ').map_or("", |(_, rest)| rest)
                    )
                }
                Some(&"its ") => format!("{who}'s {}", &words["its ".len()..]),
                Some(_) => words.swap_all("to block it do so", &format!("to block {who} do so")),
            };
            sentence(&format!("{head}{words}{shared}"))
        });
        found.push(told.collect());
    }
    found
}

/// The verb of a statement as its subject asks for it.
fn agreed(text: &str) -> String {
    let one = [
        "this ",
        "This ",
        "~ ",
        "enchanted ",
        "Enchanted ",
        "equipped ",
        "Equipped ",
    ];
    let (head, main) = lead(text);
    let main = if one.iter().any(|start| main.starts_with(start)) {
        main.swap_once(" have ", " has ")
    } else {
        main.to_owned()
    };
    format!("{head}{main}")
}

/// Where a noun phrase that ends a text starts, for the phrases a statement lists: "you", "this creature", "creatures
/// you control".
fn phrase_before(text: &str) -> Option<usize> {
    for one in ["this creature", "enchanted creature", "~", "you"] {
        let start = text.len().checked_sub(one.len())?;
        if text.is_char_boundary(start)
            && text[start..].eq_ignore_ascii_case(one)
            && !text[..start].ends_with(|last: char| last.is_alphanumeric())
        {
            return Some(start);
        }
    }
    let kind = text.strip_suffix(" you control")?;
    // The nouns of the group: up to a word that belongs to the statement.
    let stops = ["to", "by", "of", "from", "block", "prevent", "that"];
    let mut start = kind.len();
    for word in kind.rsplit(' ') {
        if stops.contains(&word) || word.ends_with(',') {
            break;
        }
        start -= word.len();
        start = start.saturating_sub(1);
    }
    let start = if start == 0 { 0 } else { start + 1 };
    (start < kind.len()).then_some(start)
}

/// Where the noun phrase that starts a text ends.
fn phrase_after(text: &str) -> Option<usize> {
    let alone = ["this creature", "enchanted creature", "~"];
    if let Some(one) = alone.iter().find(|one| text.starts_with(**one)) {
        return Some(one.len());
    }
    let end = text.place_of(" you control")?;
    let nouns = &text[..end];
    (nouns.split(' ').count() <= 4 && !nouns.contains([',', '.', '"']))
        .then_some(end + " you control".len())
}

/// The two statements of a sentence that names two things it is true of: "you and this creature have hexproof".
fn two_things(text: &str) -> Vec<Vec<String>> {
    let mut found = Vec::new();
    for sep in [" and ", " or "] {
        for at in outside(text, sep) {
            let (before, after) = (&text[..at], &text[at + sep.len()..]);
            let (Some(from), Some(to)) = (phrase_before(before), phrase_after(after)) else {
                continue;
            };
            let first = format!("{before}{}", &after[to..]);
            let second = format!("{}{after}", &before[..from]);
            found.push(vec![sentence(&agreed(&first)), sentence(&agreed(&second))]);
        }
    }
    found
}

/// The two statements of "can't ... or ...": "your opponents can't cast spells or activate abilities".
fn two_bans(text: &str) -> Vec<Vec<String>> {
    let mut found = Vec::new();
    let Some(cant) = outside(text, " can't ")
        .first()
        .map(|at| at + " can't ".len())
    else {
        return found;
    };
    let (head, said) = text.split_at(cant);
    for sep in [", or ", " or "] {
        for at in outside(said, sep) {
            let after = &said[at + sep.len()..];
            if !CANT.iter().any(|verb| after.starts_with(verb)) {
                continue;
            }
            // "Can't attack, block, or crew Vehicles": what stays together is a list of two.
            let first = said[..at].swap_all(", ", " or ");
            found.push(vec![
                sentence(&format!("{head}{first}")),
                sentence(&format!("{head}{after}")),
            ]);
        }
    }
    found
}

/// A statement for each event of a sentence that names two of them.
fn two_events(text: &str) -> Vec<Vec<String>> {
    let mut found: Vec<Vec<String>> = Vec::new();
    for (both, [one, other]) in EVENTS {
        if let Some(&at) = outside(text, both).first() {
            let (head, rest) = (&text[..at], &text[at + both.len()..]);
            found.push(vec![
                format!("{head}{one}{rest}"),
                format!("{head}{other}{rest}"),
            ]);
        }
    }
    found
}

/// A statement for each "... if ..." of a list of keywords: "has lifelink if you control a Cleric, deathtouch if ...".
fn keywords_if(text: &str) -> Vec<Vec<String>> {
    let text = text.trim_end_matches('.');
    let Some(who) = subject(text) else {
        return Vec::new();
    };
    let Some(said) = text[who.len()..].strip_prefix(" has ") else {
        return Vec::new();
    };
    let parts: Vec<&str> = said
        .split(", ")
        .map(|part| part.strip_prefix("and ").unwrap_or(part))
        .collect();
    let mut told = Vec::new();
    for part in &parts {
        let Some((what, when)) = part.cut_once(" if ") else {
            return Vec::new();
        };
        let color = when.strip_prefix("it's ").zip(who.strip_prefix("Each "));
        told.push(match color {
            Some((color, kind)) if !color.contains(' ') => {
                format!("Each {color} {kind} has {what}.")
            }
            _ => format!("{who} has {what} as long as {when}."),
        });
    }
    (told.len() > 1).then_some(told).into_iter().collect()
}

/// A statement for each reduction of a spell's cost, and for each land that makes another color of mana.
fn costs_and_mana(text: &str) -> Vec<Vec<String>> {
    let mut found = Vec::new();
    let text = text.trim_end_matches('.');
    let less = " less to cast if ";
    if let Some((first, second)) = text
        .cut_once(" and {")
        .or_else(|| text.cut_once(". It also costs {"))
        && first.starts_with("This spell costs {")
        && first.contains(less)
        && second.contains(less)
    {
        found.push(vec![
            format!("{first}."),
            format!("This spell costs {{{second}."),
        ]);
    }
    if let Some(lands) = text
        .strip_prefix("If tapped for mana, ")
        .and_then(|rest| rest.strip_suffix(" instead of any other type"))
    {
        let told: Option<Vec<String>> = lands
            .split(", ")
            .map(|part| {
                let (land, mana) = part.strip_prefix("and ").unwrap_or(part).cut_once(" produce ")?;
                let land = if land == "Plains" { land } else { land.strip_suffix('s')? };
                let a = if land.starts_with('I') { "an" } else { "a" };
                Some(format!(
                    "If {a} {land} is tapped for mana, it produces {mana} instead of any other type."
                ))
            })
            .collect();
        found.extend(told.filter(|told| told.len() > 1));
    }
    found
}

/// Whether a sentence says what it says without the one before: nothing in it points back.
fn alone(sentence: &str) -> bool {
    let main = lead(sentence).1;
    let back = [
        " it ",
        " its ",
        " that ",
        " those ",
        " them",
        " they ",
        " this way",
        " instead",
        " also ",
    ];
    let starts = [
        "It ",
        "Its ",
        "That ",
        "Those ",
        "They ",
        "Then ",
        "Otherwise",
        "Repeat ",
    ];
    main.starts_with("it enters with ")
        || !starts.iter().any(|start| sentence.starts_with(start))
            && !back.iter().any(|word| sentence.contains(word))
}

/// The later sentences of a clause about the thing the first one names, each as a sentence of its own.
fn sentences(text: &str) -> Option<Vec<String>> {
    let mut parts: Vec<String> = Vec::new();
    let mut from = 0;
    for at in outside(text, ". ") {
        parts.push(text[from..=at].to_owned());
        from = at + 2;
    }
    parts.push(text[from..].to_owned());
    if parts.len() < 2 || parts.len() > MOST {
        return None;
    }
    let Some(who) = subject(lead(&parts[0]).1).map(str::to_owned) else {
        return parts[1..].iter().all(|part| alone(part)).then_some(parts);
    };
    for part in &mut parts[1..] {
        let (head, main) = lead(part);
        let head = head
            .swap_all(
                "s long as it's ",
                &format!("s long as {} is ", who.to_lowercase()),
            )
            .swap_all(" they're ", &format!(" {} are ", who.to_lowercase()));
        let started = !head.is_empty();
        let main = ["It ", "it ", "They ", "they ", "Its ", "its "]
            .iter()
            .find_map(|start| {
                let rest = main.strip_prefix(start)?;
                Some(match start.trim().to_lowercase().as_str() {
                    "its" => format!("{who}'s {rest}"),
                    _ if started && head.contains(&who.to_lowercase()) => format!("{start}{rest}"),
                    _ => format!("{who} {rest}"),
                })
            })
            .unwrap_or_else(|| main.to_owned());
        *part = sentence(&format!("{head}{main}"));
    }
    Some(parts)
}

/// The ways of saying one sentence as several.
fn split(text: &str) -> Vec<Vec<String>> {
    let mut found = predicates(text);
    found.extend(two_things(text));
    found.extend(two_bans(text));
    found.extend(two_events(text));
    found.extend(keywords_if(text));
    found.extend(costs_and_mana(text));
    found
}

/// The ways of telling a clause as at least two full sentences, one for each ability it stands for.
pub(super) fn apart(text: &str) -> Vec<Vec<String>> {
    let first = sentences(text).unwrap_or_else(|| vec![text.to_owned()]);
    let mut ways: Vec<Vec<String>> = vec![Vec::new()];
    for part in &first {
        let mut choices = vec![vec![part.clone()]];
        choices.extend(split(part));
        ways = ways
            .iter()
            .flat_map(|way| {
                choices.iter().map(move |choice| {
                    let mut way = way.clone();
                    way.extend(choice.iter().cloned());
                    way
                })
            })
            .take(WAYS)
            .collect();
    }
    let mut found: Vec<Vec<String>> = Vec::new();
    for way in ways {
        // One part of two may itself be two: "Creatures you control and ~ get +1/+1 and have haste".
        let more = (way.len() == 2).then(|| {
            (0..2).flat_map(|at| {
                split(&way[at]).into_iter().map({
                    let way = &way;
                    move |choice| {
                        let mut more = way.clone();
                        more.splice(at..=at, choice);
                        more
                    }
                })
            })
        });
        let more: Vec<Vec<String>> = more.into_iter().flatten().collect();
        for way in std::iter::once(way.clone()).chain(more) {
            let way: Vec<String> = way
                .iter()
                .map(|told| told.swap_all(" an additional +", " +"))
                .collect();
            if (2..=MOST).contains(&way.len()) && !found.contains(&way) {
                found.push(way);
            }
        }
    }
    found.truncate(WAYS);
    found
}

/// A clause with "Otherwise" as two sentences under the same condition: the second is true of the ability whose condition
/// is that of the first, denied.
pub(super) fn otherwise(text: &str) -> Option<[String; 2]> {
    let (first, second) = text.cut_once(". Otherwise, ")?;
    let (head, main) = lead(first);
    let who = subject(main)?;
    let when = tail(first).unwrap_or_default();
    if head.is_empty() == when.is_empty() || second.contains(". ") {
        return None;
    }
    let said = second.trim_end_matches('.');
    let said = match said.strip_prefix("it ") {
        Some(rest) => format!("{who} {rest}"),
        None => said.to_owned(),
    };
    Some([sentence(first), sentence(&format!("{head}{said}{when}"))])
}

#[cfg(test)]
mod tests {
    //! Goal: a printed sentence about several abilities is told apart into full sentences that keep its condition for
    //! all of them, and a sentence about one thing stays whole.

    use rstest::rstest;

    use super::{apart, otherwise};

    #[rstest]
    #[case::two_subjects("During your turn, you and this creature have hexproof.", &["During your turn, you have hexproof.", "During your turn, this creature has hexproof."])]
    #[case::groups("Goblins you control and Elementals you control have menace.", &["Goblins you control have menace.", "Elementals you control have menace."])]
    #[case::objects("Prevent all noncombat damage that would be dealt to you and creatures you control.", &["Prevent all noncombat damage that would be dealt to you.", "Prevent all noncombat damage that would be dealt to creatures you control."])]
    #[case::either("All creatures able to block this creature or enchanted creature do so.", &["All creatures able to block this creature do so.", "All creatures able to block enchanted creature do so."])]
    #[case::three_predicates("Enchanted creature gets +3/+3, must be blocked if able, and is goaded.", &["Enchanted creature gets +3/+3 and is goaded.", "Enchanted creature must be blocked if able."])]
    #[case::condition_first("As long as you have 30 or more life, this creature gets +2/+2, has flying, and attacks each combat if able.", &["As long as you have 30 or more life, this creature gets +2/+2 and has flying.", "As long as you have 30 or more life, this creature attacks each combat if able."])]
    #[case::condition_last("Equipped creature gets +0/+2 and can't block as long as you control a Rat.", &["Equipped creature gets +0/+2 as long as you control a Rat.", "Equipped creature can't block as long as you control a Rat."])]
    #[case::own_conditions("This creature gets +0/+2 as long as you control a Plains and has flying as long as you control an Island.", &["This creature gets +0/+2 as long as you control a Plains.", "This creature has flying as long as you control an Island."])]
    #[case::bans("Players can't draw cards or gain life.", &["Players can't draw cards.", "Players can't gain life."])]
    #[case::three_bans("Enchanted permanent can't attack, block, or crew Vehicles.", &["Enchanted permanent can't attack or block.", "Enchanted permanent can't crew Vehicles."])]
    #[case::events("Whenever enchanted creature blocks or becomes blocked, you gain 1 life.", &["Whenever enchanted creature blocks, you gain 1 life.", "Whenever enchanted creature becomes blocked, you gain 1 life."])]
    #[case::costs("This spell costs {1} less to cast if you control a Spirit. It also costs {1} less to cast if you control an enchantment.", &["This spell costs {1} less to cast if you control a Spirit.", "This spell costs {1} less to cast if you control an enchantment."])]
    #[case::keywords("Equipped creature has lifelink if you control a Cleric, and flying if you control a Wizard.", &["Equipped creature has lifelink as long as you control a Cleric.", "Equipped creature has flying as long as you control a Wizard."])]
    #[case::colors("Each creature you control has vigilance if it's white, and trample if it's green.", &["Each white creature you control has vigilance.", "Each green creature you control has trample."])]
    #[case::mana("If tapped for mana, Plains produce {R}, and Islands produce {G} instead of any other type.", &["If a Plains is tapped for mana, it produces {R} instead of any other type.", "If an Island is tapped for mana, it produces {G} instead of any other type."])]
    #[case::blocked_by("Whenever equipped creature blocks or becomes blocked by a creature, you gain 1 life.", &["Whenever equipped creature blocks a creature, you gain 1 life.", "Whenever equipped creature becomes blocked by a creature, you gain 1 life."])]
    #[case::no_subject("As an additional cost to cast this spell, you may pay {2}. This spell costs {2} less to cast if you control a Rat.", &["As an additional cost to cast this spell, you may pay {2}.", "This spell costs {2} less to cast if you control a Rat."])]
    #[case::later("Equipped creature gets +1/+1. As long as it's legendary, it gets an additional +2/+2.", &["Equipped creature gets +1/+1.", "As long as equipped creature is legendary, it gets +2/+2."])]
    #[case::its("Enchanted permanent doesn't untap during its controller's untap step and its activated abilities can't be activated.", &["Enchanted permanent doesn't untap during its controller's untap step.", "Enchanted permanent's activated abilities can't be activated."])]
    fn a_sentence_is_told_as_several(#[case] text: &str, #[case] wanted: &[&str]) {
        let found = apart(text);
        assert!(found.iter().any(|way| way == wanted), "{found:#?}");
    }

    #[rstest]
    #[case::one_statement("This creature has flying.")]
    #[case::one_list("This creature has flying and trample.")]
    #[case::one_kind("Creatures you control get +1/+1.")]
    #[case::inside_quotes(
        "This creature has \"Whenever this creature attacks or blocks, you gain 1 life.\""
    )]
    #[case::two_cards("Return an artifact card and a creature card to your hand.")]
    #[case::points_back("Exile the top card of your library. You may play that card this turn.")]
    #[case::pronoun("Destroy target artifact. Its controller draws a card.")]
    fn one_statement_stays_whole(#[case] text: &str) {
        assert_eq!(apart(text), Vec::<Vec<String>>::new());
    }

    /// A condition of the whole sentence is in every part of it.
    #[rstest]
    #[case(
        "As long as you control a Rat, this creature gets +1/+1 and can't block.",
        "you control a Rat"
    )]
    #[case(
        "This creature gets +1/+1 and can't block as long as you control a Rat.",
        "you control a Rat"
    )]
    #[case(
        "During your turn, your opponents can't cast spells or activate abilities of artifacts.",
        "uring your turn"
    )]
    fn every_part_keeps_the_condition(#[case] text: &str, #[case] when: &str) {
        let found = apart(text);
        assert_ne!(found, Vec::<Vec<String>>::new());
        assert!(
            found.iter().flatten().all(|told| told.contains(when)),
            "{found:#?}"
        );
    }

    #[rstest]
    #[case::last("Equipped creature has deathtouch during your turn. Otherwise, it has reach.", Some(["Equipped creature has deathtouch during your turn.", "Equipped creature has reach during your turn."]))]
    #[case::as_long("This creature has trample as long as it's red. Otherwise, it has hexproof.", Some(["This creature has trample as long as it's red.", "This creature has hexproof as long as it's red."]))]
    #[case::no_condition("Equipped creature has reach. Otherwise, it has flying.", None)]
    #[case::more(
        "This creature has trample as long as it's red. Otherwise, it has hexproof. Draw a card.",
        None
    )]
    fn the_other_case_is_told_under_the_same_condition(
        #[case] text: &str,
        #[case] wanted: Option<[&str; 2]>,
    ) {
        assert_eq!(otherwise(text), wanted.map(|both| both.map(str::to_owned)));
    }
}
