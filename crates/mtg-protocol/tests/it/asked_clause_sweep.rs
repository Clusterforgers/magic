//! Goal: across seeded bot games with the precon decks and the fuzz decks of many corpus cards, every clause a decision
//! marks in the asking rules text belongs to what asks: whole words and mana symbols, the target's own words (the one
//! of its place among the targets, inside its mode's line), the "you may" or the words of a yes-or-no question, what
//! cards are chosen for, the mode list for a choice of modes and the scry for a scry.
#![allow(clippy::unwrap_used, clippy::expect_used)]

use std::collections::BTreeSet;

use crate::common::{Step, run_game};
use mtg_cards::compile::mode_line;
use mtg_engine::{DecisionKind, GameSetup};
use mtg_protocol::AskingView;
use mtg_testkit::fixture_decks::{commander_game, fixture_deck};
use rstest::rstest;

/// A decision's marked clause: the card, the decision and the text with the clause in brackets.
type Case = (String, String, String);

/// The UTF-16 span `clause` of `text` as a byte span; `None` when it splits a character or lies past the text.
fn byte_span(text: &str, (start, end): (u32, u32)) -> Option<(usize, usize)> {
    let mut units = 0u32;
    let (mut from, mut to) = (None, None);
    for (at, c) in text.char_indices().chain([(text.len(), '\0')]) {
        if units == start {
            from = Some(at);
        }
        if units == end {
            to = Some(at);
        }
        units += u32::try_from(c.len_utf16()).unwrap();
    }
    Some((from?, to?)).filter(|(from, to)| from < to)
}

/// Whether `at` lies inside a word or a `{…}` symbol of `text`.
fn splits(text: &str, at: usize) -> bool {
    let before = text[..at].chars().next_back();
    let after = text[at..].chars().next();
    let open = text[..at]
        .rfind('{')
        .is_some_and(|open| !text[open..at].contains('}'));
    open || before
        .zip(after)
        .is_some_and(|(b, a)| b.is_alphanumeric() && a.is_alphanumeric())
}

/// The starts of the word "target" (not "targets", not "the target of") in `text`, in bytes.
fn target_words(lower: &str) -> Vec<usize> {
    lower
        .match_indices("target")
        .map(|(at, _)| at)
        .filter(|&at| {
            let before = lower[..at].chars().next_back();
            let after = lower[at + 6..].chars().next();
            !before.is_some_and(char::is_alphanumeric) && !after.is_some_and(char::is_alphanumeric)
        })
        .collect()
}

/// Why the clause `(start, end)` of `text` does not belong to what `kind` asks; `None` when it does.
fn wrong(text: &str, kind: &DecisionKind, start: usize, end: usize) -> Option<&'static str> {
    let marked = text[start..end].to_ascii_lowercase();
    if marked.trim().is_empty() || splits(text, start) || splits(text, end) {
        return Some("splits a word or symbol");
    }
    let lower = text.to_ascii_lowercase();
    match kind {
        DecisionKind::ChooseTargets(options) if !options.wording.is_empty() => {
            if lower.contains("target of") || lower.contains("targets") {
                return None;
            }
            let (range, index) = match options.mode {
                Some((mode, index)) => (
                    mode_line(text, usize::from(mode)).unwrap_or(0..text.len()),
                    usize::from(index),
                ),
                None => (0..text.len(), options.spec),
            };
            if start < range.start || end > range.end {
                return Some("outside the mode of the target");
            }
            let before = target_words(&lower[range.start..start]).len();
            let inside = target_words(&marked).len();
            (inside == 0 || before != index).then_some("not the target's own words")
        }
        DecisionKind::YesNo(options) => {
            let stem = options
                .text
                .trim()
                .trim_end_matches('?')
                .to_ascii_lowercase();
            let named = !stem.is_empty() && lower.contains(&stem);
            let fits = if named {
                marked.contains(&stem)
            } else {
                marked.contains("may") || marked.contains("unless") || marked.contains("if ")
            };
            (!fits).then_some("not the question's words")
        }
        DecisionKind::ChooseMode(_) => {
            (lower.contains('•') && !marked.contains('•')).then_some("not the modes")
        }
        DecisionKind::Scry(_) => (!marked.contains("scry")).then_some("not the scry"),
        DecisionKind::ChooseCards(options) => {
            // The verb of what the choice is for ("Discard a card."), by its stem: "discard", "sacrifice", "exile".
            let verb: String = options
                .text
                .to_ascii_lowercase()
                .chars()
                .take_while(char::is_ascii_alphabetic)
                .collect();
            let stem = verb.get(..verb.len().min(5)).unwrap_or_default();
            (stem.len() >= 4 && lower.contains(stem) && !marked.contains(stem))
                .then_some("not what the cards are chosen for")
        }
        _ => None,
    }
}

/// The decision's name for a report.
fn kind_name(kind: &DecisionKind) -> String {
    match kind {
        DecisionKind::YesNo(options) => format!("YesNo[{}]", options.text),
        DecisionKind::ChooseCards(options) => format!("Cards[{}]", options.text),
        DecisionKind::ChooseTargets(options) => {
            format!(
                "Targets[{} #{} {:?}]",
                options.wording, options.spec, options.mode
            )
        }
        other => format!("{other:?}")
            .chars()
            .take_while(char::is_ascii_alphanumeric)
            .collect(),
    }
}

/// Plays `setup` and adds each marked clause to `checked` and each wrong one, with why, to `wrongs`.
fn sweep(
    setup: GameSetup,
    seed: u64,
    checked: &mut BTreeSet<Case>,
    wrongs: &mut BTreeSet<(Case, &str)>,
) {
    run_game(setup, seed, |step: &Step| {
        let Some(decision) = step.decision else {
            return;
        };
        let Some(view) = AskingView::of(step.after, decision.player, decision) else {
            return;
        };
        let (Some(text), Some(clause)) = (view.text.as_deref(), view.clause) else {
            return;
        };
        let span = byte_span(text, clause);
        let shown = span.map_or_else(
            || format!("{text} {clause:?}"),
            |(start, end)| {
                format!(
                    "{}[[{}]]{}",
                    &text[..start],
                    &text[start..end],
                    &text[end..]
                )
            },
        );
        let case = (view.name.clone(), kind_name(&decision.kind), shown);
        let why = match span {
            None => Some("not on the text's characters"),
            Some((start, end)) => wrong(text, &decision.kind, start, end),
        };
        if let Some(why) = why {
            wrongs.insert((case.clone(), why));
        }
        checked.insert(case);
    });
}

/// The fuzz decks swept, two seats each.
const FUZZ: [fn(usize, u64) -> GameSetup; 10] = [
    |players, seed| mtg_testkit::cascade_fuzz_setup(players, seed),
    |players, seed| mtg_testkit::extra_cost_fuzz_setup(players, seed),
    |players, seed| mtg_testkit::choice_fuzz_setup(players, seed),
    |players, seed| mtg_testkit::fight_fuzz_setup(players, seed).unwrap(),
    |players, seed| mtg_testkit::pay_fuzz_setup(players, seed).unwrap(),
    |players, seed| mtg_testkit::triggered_fuzz_setup(players, seed).unwrap(),
    |players, seed| mtg_testkit::gap_fuzz_setup(players, seed).unwrap(),
    |players, seed| mtg_testkit::third_fuzz_setup(players, seed).unwrap(),
    |players, seed| mtg_testkit::keyword_triggers_fuzz_setup(players, seed).unwrap(),
    |players, seed| mtg_testkit::recursion_fuzz_setup(players, seed),
];

#[rstest]
#[case::precons(0)]
#[case::fuzz_decks(1)]
fn every_marked_clause_belongs_to_what_asks(#[case] part: usize) {
    let (mut checked, mut wrongs) = (BTreeSet::new(), BTreeSet::new());
    if part == 0 {
        let names = [
            "owner",
            "precon_calling_all_angels",
            "precon_wretched_ranks",
            "precon_tramplesaurus_rex",
        ];
        let decks: Vec<_> = names
            .iter()
            .map(|name| fixture_deck(name).unwrap())
            .collect();
        let decks: Vec<_> = decks.iter().collect();
        for seed in 0..8 {
            sweep(
                commander_game(&decks, seed),
                seed,
                &mut checked,
                &mut wrongs,
            );
        }
    } else {
        for setup in FUZZ {
            for seed in 0..6 {
                sweep(setup(2, seed), seed, &mut checked, &mut wrongs);
            }
        }
    }
    let report: Vec<String> = wrongs
        .iter()
        .map(|((name, kind, text), why)| format!("{why}: {name} {kind}: {text}"))
        .collect();
    println!("{} wrong of {} marked clauses", wrongs.len(), checked.len());
    assert!(
        wrongs.is_empty(),
        "{} wrong of {}:\n{}",
        wrongs.len(),
        checked.len(),
        report.join("\n")
    );
    assert!(
        checked.len() > 40,
        "test must not be vacuous: {} clauses",
        checked.len()
    );
}
