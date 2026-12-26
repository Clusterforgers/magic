//! A later step joined by ", then": "Draw three cards, then discard four cards." The renderers write it as a sentence
//! of its own that opens with "Then". A condition or a choice covers its whole sentence ("If you control an Island, draw a
//! card, then discard a card"), so a step after it that always happens keeps its own sentence.

use crate::compile::read::distinct::Distinct as _;
use crate::seek::Seek as _;

/// Adds, for each wording with one sentence that opens with "Then", the wording with that sentence joined by ", then".
pub(super) fn add(texts: &mut Vec<String>) {
    let joined: Vec<String> = texts
        .iter()
        .filter(|text| text.matches(". Then ").count() == 1)
        .filter_map(|text| {
            let (before, after) = text.cut_once(". Then ")?;
            (!covers_more(before) || after.starts_with("if "))
                .then(|| format!("{before}, then {after}"))
        })
        .collect();
    let joined = texts.absent(joined);
    texts.extend(joined);
}

/// Whether the last sentence of `text` opens a condition or a choice that words joined to it would fall under.
pub(in crate::compile::read) fn covers_more(text: &str) -> bool {
    let last = text.rsplit(['.', '\n']).next().unwrap_or(text).trim_start();
    last.starts_with("If ") || last.starts_with("Otherwise, ") || last.contains(" may ")
}

#[cfg(test)]
mod tests {
    //! Goal: a step is joined by ", then" to the sentence before it, except to one that opens with a condition or offers a choice, which would then cover the step too.
    use rstest::rstest;

    #[rstest]
    #[case::plain(
        "Draw a card. Then discard a card.",
        Some("Draw a card, then discard a card.")
    )]
    #[case::event(
        "When ~ enters, draw a card. Then discard a card.",
        Some("When ~ enters, draw a card, then discard a card.")
    )]
    #[case::condition_before(
        "If you control an Island, draw a card. Scry 1. Then discard a card.",
        Some("If you control an Island, draw a card. Scry 1, then discard a card.")
    )]
    #[case::condition(
        "Scry 1. If you control an Island, draw a card. Then discard a card.",
        None
    )]
    #[case::otherwise("Otherwise, draw a card. Then discard a card.", None)]
    #[case::choice("When ~ enters, you may draw a card. Then discard a card.", None)]
    #[case::condition_of_its_own(
        "You may sacrifice a land. Then if you do, draw a card.",
        Some("You may sacrifice a land, then if you do, draw a card.")
    )]
    #[case::twice("Draw a card. Then scry 1. Then discard a card.", None)]
    fn a_step_joins_the_sentence_before_it(#[case] text: &str, #[case] joined: Option<&str>) {
        let mut texts = vec![text.to_owned()];
        super::add(&mut texts);
        assert_eq!(texts.get(1).map(String::as_str), joined);
    }
}
