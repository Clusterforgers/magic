//! gn1j joins: the last two steps said of one subject are one sentence of two predicates ("gets +2/+0 and gain all
//! creature types until end of turn", "Until end of turn, it gets +1/+1 and becomes a Doctor."), and several targets
//! are also "each of them".

use crate::seek::Seek as _;
use std::cmp::Reverse;

/// The durations a sentence may close with, the longest first.
const GN1J_DURATIONS: [&str; 3] = ["until your next turn", "until end of turn", "this turn"];

/// A sentence in its parts.
struct Parts<'a> {
    /// What opens it before the subject ("Until end of turn, "), or nothing.
    opening: &'a str,
    /// The words the predicate says something of ("it", "Up to two target creatures each").
    subject: &'a str,
    /// What it says, without its closing duration.
    predicate: &'a str,
    /// The duration it closes with, or nothing.
    closing: &'a str,
}

/// The first letter in upper case.
fn gn1j_capital(text: &str) -> String {
    let mut chars = text.chars();
    chars
        .next()
        .map_or_default(|first| first.to_uppercase().chain(chars).collect())
}

/// The words a sentence may say of the target, longest first, in lower case and with a capital: the target's own, a
/// pronoun, "that" or "those" with its noun, each also followed by "each".
pub(super) fn gn1j_subjects(phrase: &str, nouns: &[&str]) -> Vec<String> {
    let mut subjects = Vec::new();
    let mut bases = vec![phrase.to_owned(), "it".to_owned(), "they".to_owned()];
    for noun in nouns {
        bases.push(format!("that {noun}"));
        bases.push(format!("those {noun}"));
    }
    for base in bases {
        for subject in [base.clone(), format!("{base} each")] {
            subjects.push(gn1j_capital(&subject));
            subjects.push(subject);
        }
    }
    subjects.sort_by_key(|subject| Reverse(subject.len()));
    subjects.dedup();
    subjects
}

/// The sentence as its parts; none when it is not one sentence of a subject and a predicate.
fn gn1j_parts<'a>(sentence: &'a str, subjects: &[String]) -> Option<Parts<'a>> {
    let body = sentence.strip_suffix('.')?;
    if body.contains(". ") {
        return None;
    }
    let (opening, rest) = match body
        .strip_prefix("Until ")
        .and_then(|_| body.place_of(", "))
    {
        Some(at) => body.split_at(at + 2),
        None => ("", body),
    };
    let subject = subjects.iter().find(|subject| {
        rest.strip_prefix(subject.as_str())
            .is_some_and(|after| after.starts_with(' '))
    })?;
    let predicate = &rest[subject.len() + 1..];
    let closing = GN1J_DURATIONS.into_iter().find(|duration| {
        predicate
            .strip_suffix(duration)
            .is_some_and(|before| before.ends_with(' '))
    });
    Some(match closing {
        Some(closing) => Parts {
            opening,
            subject: &rest[..subject.len()],
            predicate: &predicate[..predicate.len() - closing.len() - 1],
            closing,
        },
        None => Parts {
            opening,
            subject: &rest[..subject.len()],
            predicate,
            closing: "",
        },
    })
}

/// The two sentences as one with both predicates, when they open the same way and say something of the same words:
/// the duration they share closes it, else each keeps its own.
fn gn1j_joined(first: &str, second: &str, subjects: &[String]) -> Option<String> {
    let (a, b) = (gn1j_parts(first, subjects)?, gn1j_parts(second, subjects)?);
    // "each" belongs to the first predicate: "each get +1/+0 and can't be blocked".
    let same = |subject: &str| subject.strip_suffix(" each").unwrap_or(subject).to_owned();
    let each = |parts: &Parts<'_>| parts.subject.ends_with(" each");
    if a.opening != b.opening || same(a.subject) != same(b.subject) || (each(&b) && !each(&a)) {
        return None;
    }
    let kept = |parts: &Parts<'_>| match parts.closing {
        "" => parts.predicate.to_owned(),
        closing => format!("{} {closing}", parts.predicate),
    };
    let tail = match (a.closing == b.closing, a.closing) {
        (true, "") => format!("{} and {}", a.predicate, b.predicate),
        (true, closing) => format!("{} and {} {closing}", a.predicate, b.predicate),
        (false, _) => format!("{} and {}", kept(&a), kept(&b)),
    };
    Some(format!("{}{} {tail}.", a.opening, a.subject))
}

/// The wordings of the head's last sentence and the last step's sentence (or its pronoun forms) as one sentence; the
/// cost that opens an activated or loyalty ability stays in front.
pub(super) fn gn1j_joins(
    head: &str,
    last: &str,
    again: &[String],
    subjects: &[String],
) -> Vec<String> {
    let (before, sentence) = head
        .rsplit_once(". ")
        .map_or(("", head), |(before, sentence)| {
            (&head[..before.len() + 2], sentence)
        });
    let (cost, sentence) = match sentence.cut_once(": ") {
        Some((cost, sentence)) if before.is_empty() && !cost.contains(". ") => {
            (&head[..cost.len() + 2], sentence)
        }
        _ => ("", sentence),
    };
    std::iter::once(last)
        .chain(again.iter().map(String::as_str))
        .filter_map(|other| gn1j_joined(sentence, other, subjects))
        .map(|joined| format!("{before}{cost}{joined}"))
        .collect()
}

/// "Each of them gets +1/+1 until end of turn." for a sentence that opens with several targets "each" doing it.
pub(super) fn gn1j_each_of_them(sentence: &str, phrase_capital: &str) -> Option<String> {
    let rest = sentence
        .strip_prefix(phrase_capital)?
        .strip_prefix(" each ")?;
    let (verb, tail) = rest.split_once(' ')?;
    let verb = match verb {
        "get" => "gets",
        "gain" => "gains",
        "lose" => "loses",
        "have" => "has",
        "become" => "becomes",
        _ => return None,
    };
    Some(format!("Each of them {verb} {tail}"))
}
