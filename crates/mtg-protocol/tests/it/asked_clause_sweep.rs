//! Goal: across seeded bot games with the precon decks (also led by commanders of one "you may" and holding Path to Exile) and the fuzz decks of many corpus cards, every clause a decision
//! marks in the asking rules text belongs to what asks: whole words and mana symbols, the target's own words (the one
//! of its place among the targets, inside its mode's line), the "you may" or the words of a yes-or-no question, what
//! cards are chosen for, the mode list for a choice of modes and the scry for a scry. A yes-or-no question the server
//! leaves unworded is checked as the table shows it, the "you may" of the card's own text, so a question that is not in
//! the card's words (a commander's return, a cast a resolution offers) marks nothing and any other marks words of the
//! question.
#![allow(clippy::unwrap_used, clippy::expect_used)]

use std::collections::{BTreeMap, BTreeSet};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, OnceLock};

use crate::common::{Step, run_game};
use mtg_cards::compile::mode_line;
use mtg_core::card::CardType;
use mtg_engine::{DecisionKind, GameSetup};
use mtg_protocol::AskingView;
use mtg_testkit::corpus::card;
use mtg_testkit::fixture_decks::{FixtureDeck, commander_game, deck_dir, fixture_deck};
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
            if !fits {
                return Some("not the question's words");
            }
            // A question in other words still shares one with its clause ("Have it enter tapped?": "enters tapped").
            let words: Vec<&str> = stem
                .split(|c: char| !c.is_alphanumeric())
                .filter(|word| word.len() >= 4 && !COMMON.contains(word))
                .collect();
            let shared = words.is_empty() || words.iter().any(|word| marked.contains(word));
            (!stem.is_empty() && !named && !shared)
                .then_some("about other words than the question's")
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
/// Words of a question too common to tie it to a clause.
const COMMON: [&str; 8] = [
    "your", "with", "that", "this", "into", "from", "card", "cards",
];

/// The Oracle text of each card of the corpus and the fixture decks, by name and by face name (the first face's text).
fn oracle_texts() -> &'static BTreeMap<String, String> {
    static TEXTS: OnceLock<BTreeMap<String, String>> = OnceLock::new();
    TEXTS.get_or_init(|| {
        let decks = std::fs::read_to_string(deck_dir().join("cards.json")).unwrap();
        let mut texts = BTreeMap::new();
        for array in [mtg_testkit::corpus::scryfall_array().unwrap(), decks] {
            let records: Vec<serde_json::Value> = serde_json::from_str(&array).unwrap();
            for record in &records {
                let faces = record["card_faces"].as_array();
                let text = record["oracle_text"]
                    .as_str()
                    .or_else(|| faces?.first()?["oracle_text"].as_str())
                    .unwrap_or_default();
                let mut names = vec![record["name"].as_str().unwrap_or_default()];
                names.extend(
                    faces
                        .into_iter()
                        .flatten()
                        .filter_map(|face| face["name"].as_str()),
                );
                for name in names {
                    texts
                        .entry(name.to_owned())
                        .or_insert_with(|| text.to_owned());
                }
            }
        }
        texts
    })
}

/// The table's "you may" of a card's own text for the question `question` (`mayClause` in
/// `web/src/features/table/prompt/detail/asking.ts`), in bytes: the question's words, else the text's one "you may"
/// outside reminder text, with the sentences that depend on it.
fn table_may(text: &str, question: &str) -> Option<(usize, usize)> {
    const MAY: &str = "you may ";
    const FOLLOW_UPS: [&str; 6] = [
        "If you do,",
        "If you don't,",
        "If you can't,",
        "When you do,",
        "If they do,",
        "If they don't,",
    ];
    let lower = text.to_ascii_lowercase();
    let in_reminder = |at: usize| {
        lower[..at]
            .rfind('(')
            .is_some_and(|open| Some(open) > lower[..at].rfind(')'))
    };
    let starts = |words: &str| -> Vec<usize> {
        lower
            .match_indices(words)
            .map(|(at, _)| at)
            .filter(|&at| !in_reminder(at))
            .collect()
    };
    let stem = question.trim().trim_end_matches('?').to_ascii_lowercase();
    let mut start = (!stem.is_empty())
        .then(|| starts(&stem).first().copied())
        .flatten();
    if let Some(at) = start
        && lower[..at].ends_with(MAY)
    {
        start = Some(at - MAY.len());
    }
    let start = match start {
        Some(at) => at,
        None => match starts(MAY)[..] {
            [only] => only,
            _ => return None,
        },
    };
    let sentence_end = |from: usize| {
        text[from..]
            .find(". ")
            .map_or(text.len(), |at| from + at + 1)
    };
    let mut end = sentence_end(start);
    loop {
        let rest = text[end..].trim_start();
        if !FOLLOW_UPS.iter().any(|lead| rest.starts_with(lead)) {
            break;
        }
        end = sentence_end(text.len() - rest.len());
    }
    Some((start, end))
}

/// The text the table shows for what asks `kind` and the clause it marks there in bytes (`None` when the server's
/// clause misses the text's characters): the server's, else for a yes-or-no question the card's own "you may" unless
/// the question is not in its words. `None` when nothing is marked.
fn shown(view: &AskingView, kind: &DecisionKind) -> Option<(String, Option<(usize, usize)>)> {
    match (view.text.as_deref(), view.clause) {
        (Some(text), Some(clause)) => Some((text.to_owned(), byte_span(text, clause))),
        (None, _) if !view.foreign => {
            let DecisionKind::YesNo(options) = kind else {
                return None;
            };
            let text = oracle_texts().get(&view.name)?;
            let span = table_may(text, &options.text)?;
            Some((text.clone(), Some(span)))
        }
        _ => None,
    }
}

/// What games found: each marked clause, each wrong one with why, and each yes-or-no question asked.
#[derive(Default)]
struct Found {
    checked: BTreeSet<Case>,
    wrongs: BTreeSet<(Case, &'static str)>,
    questions: BTreeSet<(String, String)>,
}

impl Found {
    /// What `self` and `other` found.
    fn merge(mut self, other: Found) -> Found {
        self.checked.extend(other.checked);
        self.wrongs.extend(other.wrongs);
        self.questions.extend(other.questions);
        self
    }
}

/// Plays the games `game` builds for `0..count` on every core and gathers what they found.
fn sweep_all(count: usize, game: impl Fn(usize) -> (GameSetup, u64) + Sync) -> Found {
    let next = AtomicUsize::new(0);
    let threads = std::thread::available_parallelism().map_or(1, usize::from);
    std::thread::scope(|scope| {
        let workers: Vec<_> = (0..threads.min(count))
            .map(|_| {
                scope.spawn(|| {
                    let mut found = Found::default();
                    loop {
                        let index = next.fetch_add(1, Ordering::Relaxed);
                        if index >= count {
                            break found;
                        }
                        let (setup, seed) = game(index);
                        sweep(setup, seed, &mut found);
                    }
                })
            })
            .collect();
        workers.into_iter().fold(Found::default(), |all, worker| {
            all.merge(
                worker
                    .join()
                    .unwrap_or_else(|panic| std::panic::resume_unwind(panic)),
            )
        })
    })
}

/// Plays `setup` and adds to `found` each marked clause, each wrong one with why, and each yes-or-no question asked.
fn sweep(setup: GameSetup, seed: u64, found: &mut Found) {
    let Found {
        checked,
        wrongs,
        questions,
    } = found;
    run_game(setup, seed, |step: &Step| {
        let Some(decision) = step.decision else {
            return;
        };
        let Some(view) = AskingView::of(step.after, decision.player, decision) else {
            return;
        };
        if matches!(decision.kind, DecisionKind::YesNo(_)) {
            questions.insert((view.name.clone(), kind_name(&decision.kind)));
        }
        let Some((text, span)) = shown(&view, &decision.kind) else {
            return;
        };
        let shown = span.map_or_else(
            || format!("{text} {:?}", view.clause),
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
            Some((start, end)) => wrong(&text, &decision.kind, start, end),
        };
        if let Some(why) = why {
            wrongs.insert((case.clone(), why));
        }
        checked.insert(case);
    });
}

/// The decks of the precon sweep, one seat each.
const PRECONS: [&str; 4] = [
    "owner",
    "precon_calling_all_angels",
    "precon_wretched_ranks",
    "precon_tramplesaurus_rex",
];

/// Commanders whose text has one "you may", which a question not in their words must leave unmarked.
const MAY_LEGENDS: [&str; 4] = [
    "Isperia, Supreme Judge",
    "Lu Xun, Scholar General",
    "Sygg, River Cutthroat",
    "Leovold, Emissary of Trest",
];

/// `deck` led by `legend`, with Path to Exile in place of its first eight nonland cards: commanders are exiled and
/// asked back to the command zone (CR 903.9a), and Path's "may search" is asked of their owners.
fn with_path_on_a_may_legend((deck, legend): (&mut FixtureDeck, &str)) {
    deck.commanders = vec![card(legend).unwrap()];
    let path = card("Path to Exile").unwrap();
    for slot in deck
        .cards
        .iter_mut()
        .filter(|card| !card.is_type(CardType::Land))
        .take(8)
    {
        *slot = Arc::clone(&path);
    }
}

/// The seeds each fuzz deck is swept with.
const FUZZ_SEEDS: usize = 6;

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
#[case::commanders_with_one_may(2)]
fn every_marked_clause_belongs_to_what_asks(#[case] part: usize) {
    // Each game is played on a core of its own.
    let Found {
        checked,
        wrongs,
        questions,
    } = if part == 1 {
        sweep_all(FUZZ.len() * FUZZ_SEEDS, |index| {
            let seed = (index % FUZZ_SEEDS) as u64;
            (FUZZ[index / FUZZ_SEEDS](2, seed), seed)
        })
    } else {
        let mut decks: Vec<_> = PRECONS
            .iter()
            .map(|name| fixture_deck(name).unwrap())
            .collect();
        if part == 2 {
            decks
                .iter_mut()
                .zip(MAY_LEGENDS)
                .for_each(with_path_on_a_may_legend);
        }
        let decks: Vec<_> = decks.iter().collect();
        sweep_all(8, |index| {
            let seed = index as u64;
            let mut setup = commander_game(&decks, seed);
            // Eight Paths break the one-copy rule; the deck check only warns at a table.
            setup.validate_decks = part == 0;
            (setup, seed)
        })
    };
    let report: Vec<String> = wrongs
        .iter()
        .map(|((name, kind, text), why)| format!("{why}: {name} {kind}: {text}"))
        .collect();
    println!(
        "{} wrong of {} marked clauses; {} yes-or-no questions",
        wrongs.len(),
        checked.len(),
        questions.len()
    );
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
