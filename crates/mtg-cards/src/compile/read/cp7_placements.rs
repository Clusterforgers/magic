//! cp7 conditional steps said where the print says their conditions. The print follows one rule for a step under a
//! condition, whatever the step: the condition goes before it ("If C, X."), after "Then" ("Then if C, X."), after it
//! ("X if C.", "Then X if C."), after it as "unless" for a condition that does not hold ("X unless C."), and two steps
//! under opposite conditions are a step and the one that replaces it ("X. If C, instead Y.", "X. If C, Y instead.", "X.
//! Y instead if C.", "If C, Y. Otherwise, X."). The writers word the ability with each condition replaced by a stand-in of
//! one fixed wording (an opposite condition by the stand-in's opposite), the stand-in's sentences are put where the
//! print puts conditions, and each stand-in becomes the condition's words in context (`cp7_conditions`).

use crate::compile::read::ability_json::{ability_of, value_of};
use crate::compile::read::distinct::Distinct as _;
use crate::seek::Seek as _;
use std::collections::HashSet;

use serde_json::{Value, json};

use crate::ability::Ability;
use crate::effect::Effect;

/// Stand-in conditions of one fixed wording each, held and not held, at most four per ability.
const CP7_STAND_INS: [(&str, &str, &str); 4] = [
    (
        r#"{"StartingPlayer":"You"}"#,
        "you were the starting player",
        "you weren't the starting player",
    ),
    (
        r#"{"Monarch":"You"}"#,
        "you're the monarch",
        "you're not the monarch",
    ),
    (
        r#"{"Initiative":"You"}"#,
        "you have the initiative",
        "you don't have the initiative",
    ),
    (
        r#"{"CitysBlessing":"You"}"#,
        "you have the city's blessing",
        "you don't have the city's blessing",
    ),
];

/// The most wordings this writer adds for one ability.
const CP7_MOST: usize = 1024;

/// The fewest wordings of one form of the ability.
const CP7_LEAST_SHARE: usize = 64;

/// How many of the twin's first wordings are placed anew.
const CP7_PLACE_FROM: usize = 4;

/// How many of the twin's next wordings are kept as written.
const CP7_KEEP: usize = 60;

/// The most placements of one wording.
const CP7_PLACED: usize = 400;

/// The latest places in the lists of words the words of a wording add up to.
const CP7_RANKS: usize = 6;

/// One condition of the ability and its stand-in: the condition held, the stand-in's wordings held and not, and the
/// condition's words held and not.
struct Stand {
    /// The condition the stand-in holds for.
    condition: Value,
    /// The stand-in's wording when it holds.
    held: &'static str,
    /// The stand-in's wording when it does not.
    unheld: &'static str,
    /// The condition's words when it holds.
    words: Vec<String>,
    /// The condition's words when it does not.
    unwords: Vec<String>,
}

/// Adds the wordings of an ability with conditional steps that only the writers of conditions in context word, if any
/// (`unwritten`): the ability and its forms written with stand-ins, each conditional sentence put where the print puts
/// conditions, then said in the condition's words, the likeliest words of every placement first.
pub(super) fn cp7_placement_wordings(
    ability: &Ability,
    written: fn(&Ability) -> Vec<String>,
    unwritten: bool,
    texts: &mut Vec<String>,
) {
    // Only an ability asked from outside the writers: a part another writer words on its way would make that writer
    // word the whole before the writers of conditions in context.
    if !super::written_memo::outer()
        || !unwritten
        || !ability
            .effects()
            .iter()
            .any(|effect| matches!(effect, Effect::If { .. }))
    {
        return;
    }
    let mut forms = vec![ability.clone()];
    forms.extend(super::cp7_conditions::cp7_joined(ability));
    forms.extend(super::cp7_conditions::cp7_picked(ability));
    forms.extend(super::cp2_forms::cp2_normals(ability));
    let noun = cp7_target_noun(ability);
    let mut placed: Vec<(Vec<String>, Vec<Stand>)> = Vec::new();
    for form in &forms {
        let Some((twin, stands)) = cp7_stood(form) else {
            continue;
        };
        let mut seen = HashSet::new();
        let mut list = Vec::new();
        // The writers place the stand-ins too: the plainest wordings are placed anew, the first others kept as written.
        let mut twins: Vec<(usize, String)> = written(&twin).into_iter().enumerate().collect();
        twins.sort_by_key(|(at, text)| (!cp7_plain(text, &stands), *at));
        twins.truncate(CP7_PLACE_FROM + CP7_KEEP);
        for (rank, (_, text)) in twins.into_iter().enumerate() {
            let more = if rank < CP7_PLACE_FROM {
                cp7_placed(&text, &stands, noun.as_deref())
            } else {
                vec![text]
            };
            for text in more {
                if seen.insert(text.clone()) {
                    list.push(text);
                }
            }
        }
        placed.push((list, stands));
    }
    // Each form has its share, the likeliest words of each placement first.
    let share = (CP7_MOST / placed.len().max(1)).max(CP7_LEAST_SHARE);
    let mut seen = HashSet::new();
    let mut out = Vec::new();
    for (list, stands) in &placed {
        let mut taken = 0;
        'ranks: for rank in 0..=CP7_RANKS {
            for text in list {
                for said in cp7_said(text, stands, rank) {
                    if seen.insert(said.clone()) {
                        out.push(said);
                        taken += 1;
                        if taken >= share {
                            break 'ranks;
                        }
                    }
                }
            }
        }
    }
    super::cp2_forms::cp2_extend(texts, out);
}

/// The ability with the condition of each conditional step, also inside another, replaced by a stand-in, and the
/// stand-ins; `None` when a condition has no words, the ability says a stand-in already, or it has more conditions than
/// stand-ins.
fn cp7_stood(ability: &Ability) -> Option<(Ability, Vec<Stand>)> {
    let mut value = value_of(ability)?;
    let said = value.to_string();
    if CP7_STAND_INS
        .iter()
        .any(|(stand, ..)| said.contains(stand.trim_start_matches('{').trim_end_matches('}')))
    {
        return None;
    }
    let head = value.as_object()?.keys().next()?.clone();
    let targets = value[&head].get("targets").cloned().unwrap_or(json!([]));
    let effects = value[&head].get_mut("effects")?;
    let mut stands: Vec<Stand> = Vec::new();
    cp7_stand_steps(effects, &[], &targets, ability, &mut stands)?;
    if stands.is_empty() {
        return None;
    }
    let twin = ability_of(&value).ok()?;
    Some((twin, stands))
}

/// Replaces the condition of each conditional step of `steps` and of the steps inside them by its stand-in; `outer`
/// holds the steps taken before these.
fn cp7_stand_steps(
    steps: &mut Value,
    outer: &[Value],
    targets: &Value,
    ability: &Ability,
    stands: &mut Vec<Stand>,
) -> Option<()> {
    let list = steps.as_array()?.clone();
    for (at, step) in list.iter().enumerate() {
        let Some(body) = step.get("If") else {
            continue;
        };
        let mut before = outer.to_vec();
        before.extend_from_slice(&list[..at]);
        let condition = body.get("condition")?;
        let stand_in = cp7_stand_for(condition, &before, targets, ability, stands)?;
        let slot = steps.get_mut(at)?.get_mut("If")?;
        slot["condition"] = stand_in;
        for branch in ["then", "otherwise"] {
            if let Some(inner) = slot.get_mut(branch) {
                cp7_stand_steps(inner, &before, targets, ability, stands)?;
            }
        }
    }
    Some(())
}

/// The stand-in a condition takes: the one of an equal condition, the opposite of the one of an opposite condition,
/// the opposite of a new one for a condition that does not hold, else a new one; `None` without words or stand-ins.
fn cp7_stand_for(
    condition: &Value,
    before: &[Value],
    targets: &Value,
    ability: &Ability,
    stands: &mut Vec<Stand>,
) -> Option<Value> {
    use super::cp7_conditions::{cp7_negations, cp7_normal, cp7_positive, cp7_words};
    let words_of = |condition: &Value| cp7_words(condition, before, targets, ability);
    // A condition that does not hold is said as the opposite of the one that does.
    let normal = cp7_normal(condition);
    let (positive, negated) = match cp7_positive(&normal) {
        Some(positive) => (positive, true),
        None => (normal.clone(), false),
    };
    for (index, stand) in stands.iter_mut().enumerate() {
        let stand_in: Value = serde_json::from_str(CP7_STAND_INS[index].0).ok()?;
        let same = stand.condition == positive;
        if !same
            && !super::cp2_forms::cp2_opposite(&stand.condition, &normal)
            && !super::cp2_forms::cp2_opposite(&stand.condition, condition)
        {
            continue;
        }
        let not = !same || negated;
        let more = words_of(condition);
        let list = if not {
            &mut stand.unwords
        } else {
            &mut stand.words
        };
        list.add_new(more);
        return Some(if not {
            json!({ "Not": stand_in })
        } else {
            stand_in
        });
    }
    let index = stands.len();
    let &(stand_in, held, unheld) = CP7_STAND_INS.get(index)?;
    let stand_in: Value = serde_json::from_str(stand_in).ok()?;
    // The condition's own words lead its list: the print says them most.
    let own = words_of(condition);
    let (mut words, mut unwords) = if negated {
        (Vec::new(), own)
    } else {
        (own, Vec::new())
    };
    words.extend(words_of(&positive));
    unwords.extend(words_of(&json!({ "Not": positive })));
    for negation in cp7_negations(&positive) {
        unwords.extend(words_of(&negation));
    }
    for list in [&mut words, &mut unwords] {
        let mut seen = Vec::new();
        list.retain(|text| {
            let new = !seen.contains(text);
            seen.push(text.clone());
            new
        });
    }
    if words.is_empty() && unwords.is_empty() {
        return None;
    }
    stands.push(Stand {
        condition: positive,
        held,
        unheld,
        words,
        unwords,
    });
    Some(if negated {
        json!({ "Not": stand_in })
    } else {
        stand_in
    })
}

/// The noun "that" and the noun say the ability's one target with again: "that creature", "that spell", "that
/// player"; `None` for more targets or none.
fn cp7_target_noun(ability: &Ability) -> Option<String> {
    let value = value_of(ability)?;
    let head = value.as_object()?.keys().next()?.clone();
    let [target] = value[&head].get("targets")?.as_array()?.as_slice() else {
        return None;
    };
    let what = target.get("what")?;
    if matches!(what.as_str(), Some("Player" | "Opponent")) {
        return Some("player".to_owned());
    }
    let preds = what.get("Object")?.as_array()?;
    if preds.iter().any(|pred| pred == &json!("Spell")) {
        return Some("spell".to_owned());
    }
    let types: Vec<&str> = preds
        .iter()
        .filter_map(|pred| pred.get("Type").and_then(Value::as_str))
        .collect();
    let any_of = preds.iter().any(|pred| pred.get("AnyOf").is_some());
    match types.as_slice() {
        [single] if !any_of => Some(single.to_lowercase()),
        _ => Some("permanent".to_owned()),
    }
}

/// Each stand-in in the text said in its condition's words, held and not, by the words whose places in their lists add
/// up to `rank` (the first words are the likeliest); none while a stand-in in the text has no words.
fn cp7_said(text: &str, stands: &[Stand], rank: usize) -> Vec<String> {
    let slots: Vec<(&str, &[String])> = stands
        .iter()
        .flat_map(|stand| {
            [
                (stand.unheld, &stand.unwords[..]),
                (stand.held, &stand.words[..]),
            ]
        })
        .filter(|(phrase, _)| text.contains(phrase))
        .collect();
    if slots.iter().any(|(_, words)| words.is_empty()) {
        return Vec::new();
    }
    let sizes: Vec<usize> = slots.iter().map(|(_, words)| words.len()).collect();
    cp7_picks(&sizes, rank)
        .into_iter()
        .map(|picks| {
            let mut said = text.to_owned();
            for ((phrase, words), pick) in slots.iter().zip(&picks) {
                said = said.replace(phrase, &words[*pick]);
            }
            said
        })
        .collect()
}

/// The picks of one word from lists of these sizes whose positions add up to `rank`.
fn cp7_picks(sizes: &[usize], rank: usize) -> Vec<Vec<usize>> {
    let Some((&size, rest)) = sizes.split_first() else {
        return if rank == 0 {
            vec![Vec::new()]
        } else {
            Vec::new()
        };
    };
    let mut out = Vec::new();
    for pick in 0..size.min(rank + 1) {
        for mut tail in cp7_picks(rest, rank - pick) {
            tail.insert(0, pick);
            out.push(tail);
        }
    }
    out
}

/// The wording and the wordings with each conditional sentence put where the print puts conditions, "instead" at
/// either end of a replacing step, "also" in a step that gives an object more, and the one target said again as
/// "that" and its noun.
fn cp7_placed(text: &str, stands: &[Stand], noun: Option<&str>) -> Vec<String> {
    let mut out = vec![text.to_owned()];
    out.extend(
        stands
            .iter()
            .filter_map(|stand| cp7_unless_as_if(text, stand)),
    );
    let grow = |out: &mut Vec<String>, more: Vec<String>| {
        for text in more {
            if out.len() >= CP7_PLACED {
                return;
            }
            if !out.contains(&text) {
                out.push(text);
            }
        }
    };
    for stand in stands {
        let mut more = Vec::new();
        for text in &out {
            more.extend(cp7_instead(text, stand));
            for (phrase, unless) in [
                (stand.held, None),
                (stand.unheld, None),
                (stand.unheld, Some(stand.held)),
            ] {
                more.extend(cp7_moved(text, phrase, unless));
            }
        }
        grow(&mut out, more);
    }
    let phrases: Vec<&str> = stands
        .iter()
        .flat_map(|stand| [stand.held, stand.unheld])
        .collect();
    let more = out
        .iter()
        .flat_map(|text| cp7_instead_swapped(text, &phrases))
        .collect();
    grow(&mut out, more);
    let more = out
        .iter()
        .flat_map(|text| cp7_also(text, &phrases, noun))
        .collect();
    grow(&mut out, more);
    if let Some(noun) = noun {
        let more = out
            .iter()
            .flat_map(|text| cp7_named_again(text, noun))
            .collect();
        grow(&mut out, more);
    }
    let more = out
        .iter()
        .flat_map(|text| cp7_then(text, &phrases))
        .collect();
    grow(&mut out, more);
    out
}

/// Where a sentence of the text starts at `at`: the start, after a sentence, a cost or an ability word.
fn sentence_start(text: &str, at: usize) -> bool {
    at == 0
        || text[..at].ends_with(". ")
        || text[..at].ends_with(": ")
        || text[..at].ends_with("— ")
}

/// The text with its first letter in upper case.
fn capital(text: &str) -> String {
    let mut chars = text.chars();
    chars.next().map_or_else(String::new, |first| {
        first.to_uppercase().chain(chars).collect()
    })
}

/// The text with its first letter in lower case, unless it names the card or a player's step that keeps it.
fn lower(text: &str) -> String {
    let mut chars = text.chars();
    chars.next().map_or_else(String::new, |first| {
        first.to_lowercase().chain(chars).collect()
    })
}

/// The sentence of the text from `start` to its period, and where it ends; `None` when it does not end in one.
fn sentence_end(text: &str, start: usize) -> Option<usize> {
    let rest = &text[start..];
    let mut quoted = false;
    for (at, c) in rest.char_indices() {
        match c {
            '"' => quoted = !quoted,
            '.' if !quoted && (rest[at + 1..].is_empty() || rest[at + 1..].starts_with(' ')) => {
                return Some(start + at);
            }
            _ => {}
        }
    }
    None
}

/// The text with a conditional sentence on the phrase moved: "If C, X." as "Then if C, X." after a sentence, "X if
/// C." and "Then X if C."; with `unless` (the phrase is the stand-in that does not hold) as "X unless C." and "Then X
/// unless C."; a trigger's first conditional step (", if C, x.") as ", x if C." and ", x unless C.".
fn cp7_moved(text: &str, phrase: &str, unless: Option<&str>) -> Vec<String> {
    let mut out = Vec::new();
    let word = unless.map_or("if", |_| "unless");
    let said = unless.unwrap_or(phrase);
    let opener = format!("If {phrase}, ");
    let inner = format!(", if {phrase}, ");
    let mut from = 0;
    while let Some(found) = text[from..].place_of(&opener) {
        let at = from + found;
        from = at + opener.len();
        if !sentence_start(text, at) {
            continue;
        }
        let body_at = at + opener.len();
        let Some(end) = sentence_end(text, body_at) else {
            continue;
        };
        let (before, after) = (&text[..at], &text[end..]);
        let follows = at > 0 && text[..at].ends_with(". ");
        if unless.is_none() && follows {
            out.push(format!(
                "{before}Then if {phrase}, {}{after}",
                &text[body_at..end]
            ));
        }
        for body in cp7_trailed(&text[body_at..end], word, said) {
            out.push(format!("{before}{}{after}", capital(&body)));
            if follows {
                out.push(format!("{before}Then {}{after}", lower(&body)));
            }
        }
    }
    let mut from = 0;
    while let Some(found) = text[from..].place_of(&inner) {
        let at = from + found;
        from = at + inner.len();
        let body_at = at + inner.len();
        let Some(end) = sentence_end(text, body_at) else {
            continue;
        };
        for body in cp7_trailed(&text[body_at..end], word, said) {
            out.push(format!("{}, {body}{}", &text[..at], &text[end..]));
        }
    }
    out
}

/// The step with its condition after it ("x if C"), and before the "instead" of a step that replaces another ("x if C
/// instead", "x if C instead if D").
fn cp7_trailed(body: &str, word: &str, said: &str) -> Vec<String> {
    let mut out = vec![format!("{body} {word} {said}")];
    if let Some(at) = body.place_of(" instead") {
        out.push(format!("{} {word} {said}{}", &body[..at], &body[at..]));
    }
    out
}

/// Two sentences under opposite stand-ins ("If C, X. If not C, Y." in either order, also a trigger's ", if C, x. If
/// not C, Y.") as a step and the one that replaces it: "X. If not C, instead Y.", "X. If not C, Y instead." and "X. Y
/// instead if not C.", each way round; "Otherwise" is the forms' (`cp2_normals`).
fn cp7_instead(text: &str, stand: &Stand) -> Vec<String> {
    let mut out = Vec::new();
    for (first, second) in [(stand.held, stand.unheld), (stand.unheld, stand.held)] {
        let Some((head, one, other, tail)) = cp7_pair(text, first, second) else {
            continue;
        };
        // The step said first is the one done otherwise; the other replaces it under its condition.
        for (kept, (phrase, replacing)) in [(one, (second, other)), (other, (first, one))] {
            let opener = if head.is_empty()
                || head.ends_with(". ")
                || head.ends_with(": ")
                || head.ends_with("— ")
            {
                capital(kept)
            } else {
                lower(kept)
            };
            let start = format!("{head}{opener}. ");
            out.push(format!(
                "{start}If {phrase}, instead {}.{tail}",
                lower(replacing)
            ));
            out.push(format!(
                "{start}If {phrase}, {} instead.{tail}",
                lower(replacing)
            ));
            out.push(format!(
                "{start}{} instead if {phrase}.{tail}",
                capital(replacing)
            ));
            out.push(format!(
                "{start}Then if {phrase}, instead {}.{tail}",
                lower(replacing)
            ));
        }
    }
    out
}

/// The text around two sentences under the two phrases, in this order: what goes before, the step under the first,
/// the step under the second, and what follows.
fn cp7_pair<'a>(
    text: &'a str,
    first: &str,
    second: &str,
) -> Option<(&'a str, &'a str, &'a str, &'a str)> {
    for opener in [format!("If {first}, "), format!("if {first}, ")] {
        let Some(at) = text.place_of(&opener) else {
            continue;
        };
        let lead = opener.starts_with('I');
        if lead && !sentence_start(text, at) {
            continue;
        }
        if !lead && !text[..at].ends_with(", ") {
            continue;
        }
        let one_at = at + opener.len();
        let one_end = sentence_end(text, one_at)?;
        // "Otherwise" says the opposite condition of the step before.
        let rest = &text[one_end..];
        let Some(next) = [format!(". If {second}, "), ". Otherwise, ".to_owned()]
            .into_iter()
            .find(|next| rest.starts_with(next.as_str()))
        else {
            continue;
        };
        let other_at = one_end + next.len();
        let other_end = sentence_end(text, other_at)?;
        return Some((
            &text[..at],
            &text[one_at..one_end],
            &text[other_at..other_end],
            &text[other_end + 1..],
        ));
    }
    None
}

/// The wordings with "instead" said at the other end of a replacing step: "If C, instead X." as "If C, X instead.", "X
/// instead if C." as "X if C instead." and back.
fn cp7_instead_swapped(text: &str, phrases: &[&str]) -> Vec<String> {
    let mut out = Vec::new();
    for phrase in phrases {
        let opener = format!("If {phrase}, ");
        if let Some(at) = text.place_of(&opener)
            && let Some(end) = sentence_end(text, at + opener.len())
        {
            let body = &text[at + opener.len()..end];
            let swapped = if let Some(rest) = body.strip_prefix("instead ") {
                Some(format!("{rest} instead"))
            } else {
                body.strip_suffix(" instead")
                    .map(|rest| format!("instead {rest}"))
            };
            if let Some(swapped) = swapped {
                out.push(format!("{}{opener}{swapped}{}", &text[..at], &text[end..]));
            }
        }
        for (from, to) in [
            (
                format!(" instead if {phrase}."),
                format!(" if {phrase} instead."),
            ),
            (
                format!(" if {phrase} instead."),
                format!(" instead if {phrase}."),
            ),
        ] {
            if text.contains(&from) {
                out.push(text.swap_once(&from, &to));
            }
        }
    }
    out
}

/// The wordings with "also" after the object a conditional step gives more to: "If C, it also gains flying".
fn cp7_also(text: &str, phrases: &[&str], noun: Option<&str>) -> Vec<String> {
    let mut subjects = vec!["it ".to_owned(), "~ ".to_owned()];
    if let Some(noun) = noun {
        subjects.push(format!("that {noun} "));
    }
    let mut out = Vec::new();
    for phrase in phrases {
        for opener in [format!("If {phrase}, "), format!("if {phrase}, ")] {
            let Some(at) = text.place_of(&opener) else {
                continue;
            };
            let body_at = at + opener.len();
            for subject in &subjects {
                if text[body_at..].starts_with(subject.as_str()) {
                    let verb_at = body_at + subject.len();
                    out.push(format!("{}also {}", &text[..verb_at], &text[verb_at..]));
                }
            }
        }
    }
    out
}

/// The wordings with the one target said again by "that" and its noun where a later sentence says "it": the first
/// such "it", and every one.
fn cp7_named_again(text: &str, noun: &str) -> Vec<String> {
    let Some(first_end) = sentence_end(text, 0) else {
        return Vec::new();
    };
    let (first, rest) = text.split_at(first_end);
    let named = format!(" that {noun}");
    let mut spots = Vec::new();
    for (at, _) in rest.match_indices(" it") {
        let next = rest[at + 3..].chars().next();
        if matches!(next, Some(' ' | '.' | ',')) {
            spots.push(at);
        }
    }
    let Some(&head) = spots.first() else {
        return Vec::new();
    };
    let mut once = rest.to_owned();
    once.replace_range(head..head + 3, &named);
    let mut every = rest.to_owned();
    for &at in spots.iter().rev() {
        every.replace_range(at..at + 3, &named);
    }
    let mut out = vec![format!("{first}{once}")];
    if spots.len() > 1 {
        out.push(format!("{first}{every}"));
    }
    out
}

/// The text with "X unless C." (the writers' wording of a stand-in that does not hold) said "If not C, X.", the
/// shape the other placements start from; `None` without it.
fn cp7_unless_as_if(text: &str, stand: &Stand) -> Option<String> {
    let unless = format!(" unless {}", stand.held);
    let at = text.place_of(&unless)?;
    let end = at + unless.len();
    if !(text[end..].is_empty() || text[end..].starts_with('.')) {
        return None;
    }
    let start = [". ", ": ", "— "]
        .iter()
        .filter_map(|mark| text[..at].rfind(mark).map(|found| found + mark.len()))
        .max()
        .unwrap_or(0);
    let sentence = &text[start..at];
    // A trigger's condition follows its event: "When ~ enters, if C, x."
    let trigger = ["When", "Whenever", "At "]
        .iter()
        .any(|word| sentence.starts_with(word));
    match sentence.place_of(", ").filter(|_| trigger) {
        Some(comma) => {
            let body_at = start + comma + 2;
            Some(format!(
                "{}if {}, {}{}",
                &text[..body_at],
                stand.unheld,
                &text[body_at..at],
                &text[end..]
            ))
        }
        None => Some(format!(
            "{}If {}, {}{}",
            &text[..start],
            stand.unheld,
            lower(&text[start..at]),
            &text[end..]
        )),
    }
}

/// Whether the wording says each conditional step plainly, "If C, x.", in the order of the rules: no step replaces
/// another and no condition follows its step.
fn cp7_plain(text: &str, stands: &[Stand]) -> bool {
    let placed = [" instead", "Otherwise", " unless ", "Then if "];
    !placed.iter().any(|word| text.contains(word))
        && stands.iter().all(|stand| {
            [stand.held, stand.unheld].iter().all(|phrase| {
                text.matches(phrase).count() == text.matches(&format!("f {phrase}, ")).count()
            })
        })
}

/// The wordings with two steps under one condition said in turn ("If C, discard a card, then draw a card.") where the
/// writers join them with "and".
fn cp7_then(text: &str, phrases: &[&str]) -> Vec<String> {
    let mut out = Vec::new();
    for phrase in phrases {
        for opener in [format!("If {phrase}, "), format!("if {phrase}, ")] {
            let Some(at) = text.place_of(&opener) else {
                continue;
            };
            let body_at = at + opener.len();
            let Some(end) = sentence_end(text, body_at) else {
                continue;
            };
            if let Some(and) = text[body_at..end].place_of(" and ") {
                let and = body_at + and;
                out.push(format!("{}, then {}", &text[..and], &text[and + 5..]));
            }
        }
    }
    out
}
