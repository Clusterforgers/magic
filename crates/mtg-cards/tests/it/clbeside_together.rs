//! Goal: cards an effect puts somewhere together ("put those cards into your graveyard") are moved by one effect, so that
//! what watches them sees them at once: no rules file, and no draft, moves one bound group after another to the same place.
//! A text that repeats itself ("then repeat this process") puts them one after another and searches or looks in between.
#![allow(clippy::unwrap_used)]

use std::fs;
use std::path::{Path, PathBuf};

use rstest::rstest;
use serde_json::{Value, json};

use crate::common::cards_dir;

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
