//! Goal: cards an effect puts somewhere together ("put those cards into your graveyard") are moved by one effect, so that
//! what watches them sees them at once: no rules file, and no draft, moves one bound group after another to the same place.
//! A text that repeats itself ("then repeat this process") puts them one after another and searches or looks in between.
#![allow(clippy::unwrap_used)]

use std::collections::BTreeSet;
use std::fs;
use std::path::{Path, PathBuf};

use mtg_cards::proposal::{Verdict, check_exact};
use mtg_cards::support::Caps;
use rstest::rstest;
use serde_json::{Value, json};

use crate::common::{Corpus, cards_dir};

/// Where an effect that does nothing but move one bound group puts it.
fn put(effect: &Value) -> Option<&Value> {
    let moved = effect.get("Move")?.as_object()?;
    let plain = moved.len() == 2 && moved["what"].get("Bound").is_some();
    plain.then(|| moved.get("to")).flatten()
}

/// Whether the effects of some list in `rules` put two groups into the same place, one right after the other.
fn apart(rules: &Value) -> bool {
    match rules {
        Value::Array(list) => {
            list.windows(2)
                .any(|two| put(&two[0]).is_some_and(|to| Some(to) == put(&two[1])))
                || list.iter().any(apart)
        }
        Value::Object(map) => map.values().any(apart),
        _ => false,
    }
}

fn files(dir: &Path) -> Vec<PathBuf> {
    let listed = fs::read_dir(dir)
        .unwrap()
        .map(|entry| entry.unwrap().path());
    listed
        .filter(|path| path.extension().is_some_and(|kind| kind == "json"))
        .collect()
}

#[rstest]
#[case::cards(cards_dir())]
#[case::drafts(Path::new(env!("CARGO_MANIFEST_DIR")).join("../mtg-cli/drafts"))]
fn what_is_put_together_is_one_move(#[case] dir: PathBuf) {
    let files = files(&dir);
    assert!(files.len() > 500);
    let apart: Vec<&PathBuf> = files
        .iter()
        .filter(|path| apart(&serde_json::from_slice(&fs::read(path).unwrap()).unwrap()))
        .collect();
    assert!(apart.is_empty(), "moved one after another: {apart:?}");
}

#[rstest]
#[case::two_groups(json!([{"Move":{"what":{"Bound":"a"},"to":"Hand"}},{"Move":{"what":{"Bound":"b"},"to":"Hand"}}]), true)]
#[case::inside_a_choice(json!({"May":{"effects":[{"Move":{"what":{"Bound":"a"},"to":"Graveyard"}},{"Move":{"what":{"Bound":"b"},"to":"Graveyard"}}]}}), true)]
#[case::one_move(json!([{"Move":{"what":{"Union":[{"Bound":"a"},{"Bound":"b"}]},"to":"Hand"}}]), false)]
#[case::two_places(json!([{"Move":{"what":{"Bound":"a"},"to":"Hand"}},{"Move":{"what":{"Bound":"b"},"to":"Graveyard"}}]), false)]
#[case::something_between(json!([{"Move":{"what":{"Bound":"a"},"to":"Hand"}},{"Shuffle":{}},{"Move":{"what":{"Bound":"b"},"to":"Hand"}}]), false)]
fn moves_right_after_another_are_found(#[case] rules: Value, #[case] found: bool) {
    assert_eq!(apart(&rules), found);
}

/// Cards whose effects put two groups of cards somewhere at once.
const TOGETHER: &[&str] = &[
    "Aang's Journey",
    "Benefaction of Rhonas",
    "Conflux",
    "Don & Leo, Problem Solvers",
    "Elesh Norn, Mother of Machines",
    "Gem of Becoming",
    "Gift of the Gargantuan",
    "Harper Recruiter",
    "In the Presence of Ages",
    "Invert // Invent",
    "Kaalia, Zenith Seeker",
    "Keen Duelist",
    "Kiora, Master of the Depths",
    "Ravenloft Adventurer",
    "Relentless Pursuit",
    "Shard Convergence",
    "Sword of Hearth and Home",
    "Wandering Archaic // Explore the Vastlands",
];

/// What each card prints is still what its rules say once its two groups are one move.
#[test]
fn a_card_that_moves_two_groups_at_once_reads_back_as_printed() {
    let corpus = Corpus::repo();
    let library = corpus.library();
    let printed = corpus.printed();
    let names: BTreeSet<String> = printed
        .iter()
        .map(|card| card.name.to_lowercase())
        .collect();
    let mut wrong = Vec::new();
    for name in TOGETHER {
        let card = printed.iter().find(|card| card.name == *name).unwrap();
        let rules = serde_json::to_string(library.card(&card.oracle_id).unwrap()).unwrap();
        let report = check_exact(&rules, card, &library, &names, &Caps::everything());
        if report.verdict() != Verdict::Accepted {
            wrong.push(format!(
                "{name}: {:?} {:?}",
                report.verdict(),
                report.clauses
            ));
        }
    }
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
}
