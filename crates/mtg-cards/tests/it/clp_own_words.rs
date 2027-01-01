//! Goal: a text that asks what really happened ("destroyed this way", "countered this way", "put into a graveyard this way") has rules that read just that, and not a stand-in that agrees with it only while nothing interferes; a card whose rules read it another way stands in a list, each of them played with something in the way.
#![allow(clippy::unwrap_used, clippy::expect_used)]

use rstest::rstest;
use serde_json::{Value, json};

/// The words of a question, and the parts of the rules that read its answer.
struct Question {
    words: &'static [&'static str],
    /// Words that make the sentence no question.
    but: &'static [&'static str],
    read_by: &'static [&'static str],
}

const QUESTIONS: &[Question] = &[
    Question {
        words: &["excess damage"],
        but: &[],
        read_by: &["excess", "Excess"],
    },
    Question {
        words: &["lost this way"],
        but: &[],
        read_by: &["LifeLostThisWay", "ana"],
    },
    Question {
        words: &["destroyed this way"],
        but: &["destroyed this way can't be regenerated"],
        read_by: &["Destroyed", "CleDied", "~died"],
    },
    Question {
        words: &[
            "into a graveyard this way",
            "into graveyards this way",
            "dies this way",
            "died this way",
        ],
        but: &[],
        read_by: &[
            "CleDied",
            "~died",
            "Destroyed",
            "Mill",
            "\"graved",
            "In\":\"Graveyard",
        ],
    },
    Question {
        words: &["countered this way"],
        but: &[],
        read_by: &["Countered", "countered", "In\":\"Stack", "\"as\":\"c"],
    },
    Question {
        words: &["prevented this way"],
        but: &[],
        read_by: &["Prevent"],
    },
    // "If you do" asks whether the player chose to draw (CR 118.12), and this asks for the card.
    Question {
        words: &["drew a card this way", "draw a card this way"],
        but: &[],
        read_by: &["\"Draw\":{\"as\"", "\"as\":\"d"],
    },
];

/// The cards that read the answer another way, which is right: what a `Destroy` or `Move` names follows what is left of it
/// after the replacement effects.
const READ_OTHERWISE: &[&str] = &[
    "cleansing_meditation",
    "cosmic_horror",
    "descent_of_the_dragons",
    "from_the_ashes",
    "march_of_souls",
    "rain_of_daggers",
    "rampage_of_the_clans",
    "red_suns_twilight",
    "shredders_technique",
    "smashing_success",
    "stench_of_evil",
    "sylvan_primordial",
    "the_curse_of_fenric",
    "the_elderspell",
    "the_phasing_of_zhalfir",
];

/// The text without its reminders, which ask nothing.
fn without_reminders(text: &str) -> String {
    let mut inside = 0_u32;
    text.chars()
        .filter(|letter| match letter {
            '(' => {
                inside += 1;
                false
            }
            ')' => {
                inside = inside.saturating_sub(1);
                false
            }
            _ => inside == 0,
        })
        .collect()
}

/// The words of the questions the text asks that no part of the rules answers.
fn unread(text: &str, rules: &Value) -> Vec<&'static str> {
    let (text, rules) = (without_reminders(text), rules.to_string());
    let asked = QUESTIONS.iter().filter(|question| {
        text.split(['.', '\n']).any(|sentence| {
            question.words.iter().any(|words| sentence.contains(words))
                && !question.but.iter().any(|words| sentence.contains(words))
        })
    });
    asked
        .filter(|question| !question.read_by.iter().any(|part| rules.contains(part)))
        .map(|question| question.words[0])
        .collect()
}

#[rstest]
#[case::no_words("Draw a card.", json!({"Draw": {}}), 0)]
#[case::a_stand_in("If a creature card is put into a graveyard this way, draw a card.", json!({"Matches": {"subject": {"Target": 0}}}), 1)]
#[case::read("If a creature card is put into a graveyard this way, draw a card.", json!({"CleDied": []}), 0)]
#[case::no_question("Destroy it. A creature destroyed this way can't be regenerated.", json!({"Destroy": {}}), 0)]
#[case::a_reminder("Trample. (It can deal excess damage to the player.)", json!({}), 0)]
#[case::two_questions("If a spell is countered this way, draw a card.\nYou gain life equal to the excess damage.", json!({}), 2)]
fn a_question_is_read_or_named(#[case] text: &str, #[case] rules: Value, #[case] wrong: usize) {
    assert_eq!(unread(text, &rules).len(), wrong);
}

#[test]
fn every_question_of_what_happened_is_read_by_what_happened() {
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR"));
    let mut named = Vec::new();
    let mut read = 0;
    for entry in std::fs::read_dir(root.join("cards")).unwrap().flatten() {
        let file = entry.file_name().to_string_lossy().into_owned();
        let Some(slug) = file.strip_suffix(".json") else {
            continue;
        };
        let Ok(record) = std::fs::read_to_string(root.join("tests/fixtures/corpus").join(&file))
        else {
            continue;
        };
        read += 1;
        // Only the few texts that ask are worth reading the rules for.
        if !record.contains(" this way") && !record.contains("excess damage") {
            continue;
        }
        let record: Value = serde_json::from_str(&record).unwrap();
        let faces = record["card_faces"].as_array().into_iter().flatten();
        let texts: Vec<&str> = std::iter::once(&record)
            .chain(faces)
            .filter_map(|face| face["oracle_text"].as_str())
            .collect();
        let rules: Value =
            serde_json::from_str(&std::fs::read_to_string(entry.path()).unwrap()).unwrap();
        // A part left to the table is read by nobody.
        if rules.to_string().contains("\"Manual\"") || READ_OTHERWISE.contains(&slug) {
            continue;
        }
        for words in unread(&texts.join("\n"), &rules["faces"]) {
            named.push(format!("{slug}: {words}"));
        }
    }
    assert!(read > 15_000, "{read} cards read");
    assert!(named.is_empty(), "{named:#?}");
}
