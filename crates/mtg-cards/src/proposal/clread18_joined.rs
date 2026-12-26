//! A clause that joins several static abilities, taken apart into a sentence for each: "Enchanted land has indestructible
//! and can't be enchanted by other Auras.", "During your turn, you and ~ have hexproof.", "Equipped creature gets +1/+1. As
//! long as it's red, it has trample." A condition ahead of the sentence is said with every part; one after it could
//! belong to the last part alone or to all, so that such a clause is not taken apart.

use crate::seek::Seek as _;

/// The verbs a static sentence says of its subject.
const VERBS: [&str; 19] = [
    "gets", "get", "has", "have", "can", "can't", "is", "are", "attacks", "attack", "doesn't",
    "don't", "costs", "cost", "loses", "lose", "must", "may", "do",
];
/// The words that say when a part is true.
const WHEN: [&str; 2] = [" as long as ", " if "];
/// The words that bound a part, or the whole sentence before them.
const BOUNDS: [&str; 6] = [
    " unless ",
    ", where ",
    " for each ",
    " until ",
    " except ",
    " rather than ",
];
/// The openings of a sentence that leans on the one before it.
const LEANING: [&str; 5] = ["Otherwise", "If ", "Then", "When", "Instead"];

/// The ways to take a clause apart, each as its parts in order; none for a clause that says one thing.
pub(super) fn joined_parts(clause: &str) -> Vec<Vec<String>> {
    let clause = clause.trim().trim_end_matches('.');
    if clause.contains('\n') {
        return Vec::new();
    }
    let sentences = split(clause, ". ");
    if sentences.len() > 1 {
        return sentences_apart(&sentences).into_iter().collect();
    }
    let (head, body) = headed(clause);
    let mut found: Vec<Vec<String>> = listed(head, body).into_iter().collect();
    for joint in [", and ", " and "] {
        for (left, right) in cuts(body, joint) {
            // The comma of ", and" is no word of the part before it.
            found.extend(
                (!left.ends_with(','))
                    .then(|| two(head, left, right))
                    .flatten(),
            );
        }
    }
    found.extend(neither(head, body));
    found.extend(shielded(body).filter(|_| head.is_empty()));
    found
}

/// The other ways the writers say a part: a condition by "as long as", a size without "an additional".
pub(super) fn said_alike(part: &str) -> Vec<String> {
    let mut found = vec![part.to_owned()];
    for (from, to) in [
        (" if ", " as long as "),
        (" also ", " "),
        (" an additional ", " "),
    ] {
        for at in 0..found.len() {
            if found[at].contains(from) && !found[at].contains(" if able") {
                let other = found[at].replacen(from, to, 1);
                found.push(other);
            }
        }
    }
    found
}

/// The byte offsets of the joints outside quotes.
fn joints(text: &str, joint: &str) -> Vec<usize> {
    text.match_indices(joint)
        .map(|(at, _)| at)
        .filter(|&at| text[..at].matches('"').count().is_multiple_of(2))
        .collect()
}

/// The text cut at every joint outside quotes.
fn split<'a>(text: &'a str, joint: &str) -> Vec<&'a str> {
    let mut found = Vec::new();
    let mut from = 0;
    for at in joints(text, joint) {
        found.push(&text[from..at]);
        from = at + joint.len();
    }
    found.push(&text[from..]);
    found
}

/// The two sides of each joint outside quotes.
fn cuts<'a>(text: &'a str, joint: &str) -> Vec<(&'a str, &'a str)> {
    joints(text, joint)
        .into_iter()
        .map(|at| (&text[..at], &text[at + joint.len()..]))
        .collect()
}

/// The condition ahead of a sentence with its comma, and the sentence.
fn headed(sentence: &str) -> (&str, &str) {
    let opens = ["As long as ", "During your turn, "]
        .iter()
        .any(|word| sentence.starts_with(word));
    match sentence.place_of(", ").filter(|_| opens) {
        Some(at) => sentence.split_at(at + 2),
        None => ("", sentence),
    }
}

/// The subject of a sentence, its first verb and the words after it.
fn parsed(sentence: &str) -> Option<(&str, &str, &str)> {
    let mut at = 0;
    for word in sentence.split(' ') {
        if VERBS.contains(&word) {
            let subject = sentence[..at].trim_end();
            return Some((subject, word, sentence[at + word.len()..].trim_start()));
        }
        at += word.len() + 1;
    }
    None
}

/// Whether words after a part bound it: they could bound the part before it too.
fn bounded(text: &str) -> bool {
    WHEN.iter()
        .chain(&BOUNDS)
        .any(|word| text.swap_all(" if able", "").contains(word))
}

/// Whether the part says when it is true.
fn timed(text: &str) -> bool {
    WHEN.iter()
        .any(|word| text.swap_all(" if able", "").contains(word))
}

/// The sentence of a part: the condition ahead, the words, and the first letter as a sentence has it.
fn sentence(head: &str, words: &str) -> String {
    let text = format!("{head}{words}.");
    let mut letters = text.chars();
    letters.next().map_or_else(String::new, |first| {
        first.to_uppercase().chain(letters).collect()
    })
}

/// A subject inside a sentence: "Enchanted land" is "enchanted land".
fn inside(subject: &str) -> String {
    let mut letters = subject.chars();
    letters.next().map_or_else(String::new, |first| {
        first.to_lowercase().chain(letters).collect()
    })
}

/// The first word that stands for the subject, said by its name; `None` when the words name it another way.
fn renamed(words: &str, subject: &str) -> Option<String> {
    let subject = inside(subject);
    // "You" are never "it", and two subjects are not one.
    if matches!(subject.as_str(), "" | "you") || subject.contains(" and ") {
        return None;
    }
    let mut done = false;
    let told: Vec<String> = words
        .split(' ')
        .map(|word| {
            let name = match word {
                _ if done => None,
                "It" | "it" | "They" | "they" => Some(subject.clone()),
                "It's" | "it's" => Some(format!("{subject} is")),
                "Its" | "its" => Some(format!("{subject}'s")),
                _ => None,
            };
            done |= name.is_some();
            name.unwrap_or_else(|| word.to_owned())
        })
        .collect();
    done.then(|| told.join(" "))
}

/// Each sentence on its own, a pronoun said by the subject of the first one.
fn sentences_apart(sentences: &[&str]) -> Option<Vec<String>> {
    let (_, first) = headed(sentences[0]);
    let (subject, ..) = parsed(first)?;
    let mut found = vec![sentence("", sentences[0])];
    for one in &sentences[1..] {
        if LEANING.iter().any(|word| one.starts_with(word)) {
            return None;
        }
        let (_, body) = headed(one);
        let (own, ..) = parsed(body)?;
        let stands = matches!(inside(own).split(' ').next(), Some("it" | "its" | "they"));
        let told = if stands {
            renamed(one, subject)?
        } else {
            (*one).to_owned()
        };
        found.push(sentence("", &told));
    }
    Some(found)
}

/// "~ has trample as long as you control a Beast, haste as long as you control a Goblin, and flying as long as ...": each
/// part with a condition of its own.
fn listed(head: &str, body: &str) -> Option<Vec<String>> {
    let items = split(body, ", ");
    if items.len() < 3 || !head.is_empty() {
        return None;
    }
    let (subject, verb, _) = parsed(items[0])?;
    let last = items.len() - 1;
    let mut found = Vec::new();
    for (at, item) in items.iter().enumerate() {
        let item = if at == last {
            item.strip_prefix("and ")?
        } else {
            item
        };
        if !timed(item) || BOUNDS.iter().any(|word| item.contains(word)) {
            return None;
        }
        found.push(sentence(
            "",
            &if at == 0 {
                item.to_owned()
            } else if VERBS.contains(&item.split(' ').next()?) {
                format!("{subject} {item}")
            } else {
                format!("{subject} {verb} {item}")
            },
        ));
    }
    Some(found)
}

/// The two sentences an "and" joins, whatever they share.
fn two(head: &str, left: &str, right: &str) -> Option<Vec<String>> {
    let opens = right.split(' ').next()?;
    let Some((subject, verb, _)) = parsed(left) else {
        return two_subjects(head, left, right);
    };
    // "Costs {1} less if you control an artifact and {1} less if you control an enchantment".
    if timed(left) && timed(right) {
        let right = if VERBS.contains(&opens) {
            format!("{subject} {right}")
        } else if parsed(right).is_none() {
            format!("{subject} {verb} {right}")
        } else {
            return None;
        };
        return Some(vec![sentence(head, left), sentence(head, &right)]);
    }
    if bounded(right) || bounded(left) {
        return None;
    }
    let right = if VERBS.contains(&opens) {
        format!("{subject} {right}")
    } else if matches!(opens, "it" | "its" | "they") {
        renamed(right, subject)?
    } else {
        // A sentence of its own, never an object the verb before it has too.
        parsed(right)?;
        right.to_owned()
    };
    Some(vec![sentence(head, left), sentence(head, &right)])
}

/// "You and ~ have hexproof": what is said of two subjects is said of each.
fn two_subjects(head: &str, left: &str, right: &str) -> Option<Vec<String>> {
    let (other, verb, rest) = parsed(right)?;
    // "Goblins and Elves you control": whose the first are is said once for both.
    let whose = |text: &str| {
        [" control", " with ", " of ", " in ", " cast"]
            .iter()
            .any(|word| text.contains(word))
    };
    let one = |text: &str| text == "~" || text.to_lowercase().starts_with("this ");
    if other.is_empty() || (whose(other) && !whose(left) && !one(left) && inside(left) != "you") {
        return None;
    }
    let said = |subject: &str| {
        let verb = match verb {
            "have" if one(subject) => "has",
            "get" if one(subject) => "gets",
            verb => verb,
        };
        sentence(head, &format!("{subject} {verb} {rest}"))
    };
    Some(vec![said(left), said(other)])
}

/// "Your opponents can't cast spells or activate abilities of artifacts": neither is allowed.
fn neither(head: &str, body: &str) -> Option<Vec<String>> {
    let (subject, "can't", rest) = parsed(body)? else {
        return None;
    };
    if bounded(rest) {
        return None;
    }
    let (first, second) = *cuts(rest, " or ").first()?;
    if first.contains(',') {
        return None;
    }
    Some(vec![
        sentence(head, &format!("{subject} can't {first}")),
        sentence(head, &format!("{subject} can't {second}")),
    ])
}

/// "Prevent all noncombat damage that would be dealt to you and other permanents you control": each is spared.
fn shielded(body: &str) -> Option<Vec<String>> {
    const TO: &str = " that would be dealt to ";
    if !body.starts_with("Prevent all ") {
        return None;
    }
    let (what, spared) = body.split_once(TO)?;
    let (spared, by) = match spared.cut_once(" by ") {
        Some((spared, by)) => (spared, format!(" by {by}")),
        None => (spared, String::new()),
    };
    let other = spared.strip_prefix("you and ")?;
    if bounded(other) || other.contains(" and ") || other.contains(',') {
        return None;
    }
    Some(
        ["you", other]
            .iter()
            .map(|to| sentence("", &format!("{what}{TO}{to}{by}")))
            .collect(),
    )
}

#[cfg(test)]
#[path = "clread18_joined_tests.rs"]
mod tests;
