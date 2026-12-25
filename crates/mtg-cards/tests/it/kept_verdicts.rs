//! Goal: a kept verdict is used only while nothing it hangs on changed: a change of a card judges that card, a change of a
//! type, a reader, a writer or a table of words every card, and a change of a test or a note none; a kept verdict that
//! differs from a fresh one is found, and lines of several processes and torn ones do no harm.
#![allow(clippy::unwrap_used, clippy::expect_used)]

#[path = "../../build/version.rs"]
mod version;

use std::collections::BTreeSet;
use std::fs;
use std::path::{Path, PathBuf};

use rstest::rstest;

use crate::common::kept::{Kept, Mode, digest};
use version::{COMPILER, KINDS, READ_BACK, version};

/// A card as a judge reads it: its name, rules, printed text, and whether the card it names is known.
type Input = [String; 3];

/// A change of the cards or of the code.
type Change = fn(&mut Vec<(&'static str, Input)>, &mut Vec<Vec<u8>>);

/// No card.
const NONE: [&str; 0] = [];

fn cards() -> Vec<(&'static str, Input)> {
    ["Opt", "Shock", "Island"]
        .map(|name| {
            (
                name,
                [
                    format!("rules {name}"),
                    format!("text {name}"),
                    "known".into(),
                ],
            )
        })
        .to_vec()
}

/// The names of the cards a run judges, given what is kept in `dir`; the verdict of a card is its inputs.
fn judged(dir: &Path, code: &[&[u8]], cards: &[(&'static str, Input)]) -> Vec<&'static str> {
    let kept = Kept::at(Some(dir.to_owned()), "probe", Mode::Keep, code);
    let mut judged = Vec::new();
    for (name, input) in cards {
        let verdict = kept.verdict(name, input, || {
            judged.push(*name);
            input.join("/")
        });
        assert_eq!(verdict, input.join("/"), "{name}");
    }
    assert_eq!(kept.counts(), (judged.len(), cards.len() - judged.len()));
    judged
}

const CODE: [&[u8]; 3] = [b"version", b"the judging test", b"the lock file"];

#[rstest]
#[case::nothing(|_: &mut Vec<_>, _: &mut Vec<_>| {}, &[])]
#[case::the_rules_of_a_card(|cards: &mut Vec<(&str, Input)>, _: &mut Vec<_>| cards[1].1[0].push('x'), &["Shock"])]
#[case::the_text_of_a_card(|cards: &mut Vec<(&str, Input)>, _: &mut Vec<_>| cards[2].1[1].push('x'), &["Island"])]
#[case::a_card_it_names(|cards: &mut Vec<(&str, Input)>, _: &mut Vec<_>| cards[0].1[2] = "unknown".into(), &["Opt"])]
#[case::a_new_card(
    |cards: &mut Vec<(&'static str, Input)>, _: &mut Vec<_>| cards.push(("Duress", ["r".into(), "t".into(), String::new()])),
    &["Duress"]
)]
#[case::a_letter_moved_from_one_input_to_the_next(
    |cards: &mut Vec<(&str, Input)>, _: &mut Vec<_>| { let last = cards[0].1[0].pop().unwrap(); cards[0].1[1].insert(0, last); },
    &["Opt"]
)]
#[case::the_code(|_: &mut Vec<_>, code: &mut Vec<Vec<u8>>| code[0].push(b'x'), &["Opt", "Shock", "Island"])]
#[case::the_judging_test(|_: &mut Vec<_>, code: &mut Vec<Vec<u8>>| code[1].push(b'x'), &["Opt", "Shock", "Island"])]
#[case::the_libraries(|_: &mut Vec<_>, code: &mut Vec<Vec<u8>>| code[2].push(b'x'), &["Opt", "Shock", "Island"])]
fn a_change_judges_the_cards_it_can_change(#[case] change: Change, #[case] again: &[&str]) {
    let dir = tempfile::tempdir().unwrap();
    let mut cards = cards();
    assert_eq!(judged(dir.path(), &CODE, &cards).len(), 3);
    let mut code: Vec<Vec<u8>> = CODE.iter().map(|part| part.to_vec()).collect();
    change(&mut cards, &mut code);
    let code: Vec<&[u8]> = code.iter().map(Vec::as_slice).collect();
    assert_eq!(judged(dir.path(), &code, &cards), again);
    assert_eq!(judged(dir.path(), &code, &cards), NONE);
}

/// A crate with one file of each kind, as the build script finds them.
fn tree(root: &Path) -> PathBuf {
    let manifest = root.join("mtg-cards");
    for file in [
        "src/ability.rs",
        "src/wording/mod.rs",
        "src/compile/read/reader.rs",
        "src/compile/read/render/writer.rs",
        "src/compile/read/wholes.json",
        "src/compile/read/words.txt",
        "src/compile/read/tests/reader.rs",
        "src/compile/read/render/tests.rs",
        "src/compile/README.md",
        "src/proposal/pairing.rs",
        "cards/opt.json",
        "cards/tokens/clue.json",
        "tests/it/reader.rs",
        "../mtg-core/src/mana.rs",
        "../mtg-engine/src/lib.rs",
    ]
    .into_iter()
    .chain(
        COMPILER
            .iter()
            .copied()
            .filter(|root| Path::new(root).extension().is_some()),
    ) {
        let path = manifest.join(file);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(path, file).unwrap();
    }
    manifest
}

#[rstest]
#[case::a_type("src/ability.rs", true, true)]
#[case::a_reader("src/compile/read/reader.rs", true, true)]
#[case::a_writer("src/compile/read/render/writer.rs", true, true)]
#[case::a_table_of_wholes("src/compile/read/wholes.json", true, true)]
#[case::a_table_of_words("src/compile/read/words.txt", true, true)]
#[case::the_checker("src/proposal/pairing.rs", false, true)]
#[case::a_token("cards/tokens/clue.json", false, true)]
#[case::a_shared_value("../mtg-core/src/mana.rs", false, true)]
#[case::a_card("cards/opt.json", false, false)]
#[case::a_test_of_the_readers("src/compile/read/tests/reader.rs", false, false)]
#[case::a_test_module("src/compile/read/render/tests.rs", false, false)]
#[case::an_integration_test("tests/it/reader.rs", false, false)]
#[case::a_note("src/compile/README.md", false, false)]
#[case::the_engine("../mtg-engine/src/lib.rs", false, false)]
fn the_version_follows_every_kind_of_source(
    #[case] file: &str,
    #[case] compiler: bool,
    #[case] read_back: bool,
) {
    let versions =
        |manifest: &Path| [COMPILER, READ_BACK].map(|roots| version(manifest, roots).unwrap());
    let dir = tempfile::tempdir().unwrap();
    let manifest = tree(dir.path());
    let before = versions(&manifest);
    fs::write(manifest.join(file), "changed").unwrap();
    let after = versions(&manifest);
    assert_eq!(before[0] != after[0], compiler, "the compiler's version");
    assert_eq!(before[1] != after[1], read_back, "the read-backs' version");
    fs::write(manifest.join(file), file).unwrap();
    assert_eq!(versions(&manifest), before);
    // A renamed file is another source, whatever it holds.
    fs::rename(manifest.join(file), manifest.join(format!("{file}.old"))).unwrap();
    if COMPILER.contains(&file) {
        assert!(version(&manifest, COMPILER).is_err(), "a source is gone");
    } else {
        assert_eq!(versions(&manifest)[1] != before[1], read_back);
    }
}

/// Whatever the sources take in at build time is of a kind the version reads.
#[test]
fn no_source_takes_in_a_file_the_version_does_not_read() {
    fn below(dir: &Path, found: &mut Vec<PathBuf>) {
        for entry in fs::read_dir(dir).unwrap() {
            let path = entry.unwrap().path();
            if path.is_dir() {
                below(&path, found);
            } else {
                found.push(path);
            }
        }
    }
    let manifest = Path::new(env!("CARGO_MANIFEST_DIR"));
    let mut files = Vec::new();
    for root in ["src", "../mtg-core/src"] {
        below(&manifest.join(root), &mut files);
    }
    let mut taken = BTreeSet::new();
    for path in files
        .iter()
        .filter(|path| path.extension().is_some_and(|e| e == "rs"))
    {
        let text = fs::read_to_string(path).unwrap();
        for call in ["include_str!(\"", "include_bytes!(\"", "include!(\""] {
            for (at, _) in text.match_indices(call) {
                let name = text[at + call.len()..].split('"').next().unwrap();
                taken.insert(name.to_owned());
            }
        }
    }
    assert!(
        taken.len() > 10,
        "the sources take in their tables: {taken:?}"
    );
    let missed: Vec<_> = taken
        .iter()
        .filter(|name| {
            !KINDS
                .iter()
                .any(|kind| Path::new(name).extension().is_some_and(|e| e == *kind))
        })
        .collect();
    assert!(
        missed.is_empty(),
        "add the kind to build/version.rs: {missed:?}"
    );
}

#[test]
fn a_comparing_run_judges_every_card_and_finds_a_kept_verdict_that_differs() {
    let dir = tempfile::tempdir().unwrap();
    let run = |mode, verdict: u32| {
        let kept = Kept::at(Some(dir.path().to_owned()), "probe", mode, &CODE);
        let found = kept.verdict("Opt", &["rules"], || verdict);
        (found, kept.counts())
    };
    assert_eq!(run(Mode::Keep, 1), (1, (1, 0)));
    assert_eq!(run(Mode::Keep, 2), (1, (0, 1)), "the kept verdict");
    assert_eq!(run(Mode::Fresh, 2), (2, (1, 0)), "judged and not kept");
    assert_eq!(run(Mode::Keep, 3), (1, (0, 1)));
    assert_eq!(run(Mode::Compare, 1), (1, (1, 0)));
    let differs = std::panic::catch_unwind(|| run(Mode::Compare, 2)).unwrap_err();
    let message = differs.downcast_ref::<String>().unwrap();
    assert!(
        message.contains("Opt") && message.contains("is not in its key"),
        "{message}"
    );
}

#[test]
fn processes_that_judge_side_by_side_share_their_verdicts() {
    let dir = tempfile::tempdir().unwrap();
    let open = || Kept::at(Some(dir.path().to_owned()), "probe", Mode::Keep, &CODE);
    let (first, second) = (open(), open());
    std::thread::scope(|scope| {
        for kept in [&first, &second] {
            scope.spawn(|| {
                for at in 0..300 {
                    let text = "long ".repeat(at);
                    assert_eq!(
                        kept.verdict("card", &[at.to_string()], || text.clone()),
                        text
                    );
                }
            });
        }
    });
    let (third, mut again) = (open(), 0);
    for at in 0..300 {
        let _: String = third.verdict("card", &[at.to_string()], || {
            again += 1;
            String::new()
        });
    }
    assert_eq!(again, 0);
}

/// The one file of kept verdicts in `dir`.
fn only_file(dir: &Path) -> PathBuf {
    let files: Vec<_> = fs::read_dir(dir)
        .unwrap()
        .map(|entry| entry.unwrap().path())
        .filter(|path| path.extension().is_some_and(|e| e == "jsonl"))
        .collect();
    assert_eq!(files.len(), 1, "{files:?}");
    files[0].clone()
}

#[rstest]
#[case::cut_off(|text: String| text[..text.len() - 5].to_owned())]
#[case::another_verdict(|text: String| text.replace("rules Shock", "rules Stock"))]
#[case::no_text(|_: String| "\u{0}\u{0}\n".to_owned())]
#[case::empty(|_: String| String::new())]
fn a_line_that_is_not_as_it_was_written_is_no_verdict(#[case] spoil: fn(String) -> String) {
    let dir = tempfile::tempdir().unwrap();
    let cards = cards();
    judged(dir.path(), &CODE, &cards);
    let file = only_file(dir.path());
    fs::write(&file, spoil(fs::read_to_string(&file).unwrap())).unwrap();
    assert_ne!(judged(dir.path(), &CODE, &cards), NONE);
}

#[test]
fn only_the_newest_versions_are_kept() {
    let dir = tempfile::tempdir().unwrap();
    fs::write(dir.path().join("other-1.jsonl"), "another kind").unwrap();
    for version in 0..20_u32 {
        judged(dir.path(), &[&version.to_le_bytes()], &cards());
    }
    assert_eq!(
        fs::read_dir(dir.path()).unwrap().count(),
        10,
        "eight, the other kind and the seconds"
    );
    assert_eq!(judged(dir.path(), &[&19_u32.to_le_bytes()], &cards()), NONE);
}

#[test]
fn a_digest_tells_its_parts_apart() {
    let digests: BTreeSet<String> = [
        vec!["ab", "c"],
        vec!["a", "bc"],
        vec!["abc"],
        vec!["abc", ""],
    ]
    .iter()
    .map(|parts| digest(parts))
    .collect();
    assert_eq!(digests.len(), 4);
}

#[test]
fn a_run_that_judged_most_cards_notes_its_seconds_and_one_that_found_them_kept_does_not() {
    let dir = tempfile::tempdir().unwrap();
    let notes = || fs::read_to_string(dir.path().join("judging-secs")).unwrap_or_default();
    judged(dir.path(), &CODE, &cards());
    let kept_notes = notes();
    let (test, secs) = kept_notes.trim_end().split_once('\t').unwrap();
    assert!(
        test.ends_with("one_that_found_them_kept_does_not"),
        "{kept_notes}"
    );
    assert!(secs.parse::<f64>().is_ok(), "{kept_notes}");
    judged(dir.path(), &CODE, &cards());
    let mut changed = cards();
    changed[0].1[0].push('x');
    judged(dir.path(), &CODE, &changed);
    assert_eq!(notes(), kept_notes);
}
