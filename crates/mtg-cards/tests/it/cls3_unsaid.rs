//! Goal: no rule of a corpus card or a draft holds a word its printed text never says: "legendary", "tapped", "other",
//! "once each turn", a controller, a card type or a creature type that the rule asks for and the text does not name is a
//! rule about something else. A word the text says another way is listed with the ways, a card that says it in none of
//! them with the reason.
#![allow(clippy::unwrap_used, clippy::expect_used)]

use std::collections::BTreeSet;
use std::path::{Path, PathBuf};

use rstest::rstest;
use serde_json::{Map, Value};

use crate::common;

/// A word of a rule: a key with a plain value (`"ControlledBy": "You"`), or a name alone (`"Tapped"`, with no value).
type Word = (String, Option<String>);

/// A word of the rules and the ways a text says it, in lower case and parted by `|`.
struct Said {
    key: &'static str,
    value: Option<&'static str>,
    ways: &'static str,
}

const fn alone(key: &'static str, ways: &'static str) -> Said {
    let value = None;
    Said { key, value, ways }
}

const fn pair(key: &'static str, value: &'static str, ways: &'static str) -> Said {
    let value = Some(value);
    Said { key, value, ways }
}

/// The words judged. A keyword action or a named token stands for the words of its own rules text (earthbend, recruit,
/// a Lander token), and a keyword ability for those of its reminder text (boast, sneak, web-slinging).
const WORDS: &[Said] = &[
    pair(
        "ControlledBy",
        "You",
        "you control|you don't control|your |yours|you and|you've|you haven't|you attack|you sacrifice|you play|\
         you cast|you create|you gain control|you activate|you pay|you own or control|you own and control|than you|\
         whenever you|spells you|defending player|earthbend|champion|empower|blight|web-slinging|equip|sacrifice|\
         support |convoke|role|raid|metalcraft|domain|coven|populate|proliferate|player who|cleave|own but don't control",
    ),
    pair(
        "ControlledBy",
        "Opponents",
        "opponent|you don't control|other player|another player|goad|encore",
    ),
    pair(
        "OwnedBy",
        "You",
        "you own|your|you |mill|library|hand|graveyard|draw|cycling|discard",
    ),
    alone(
        "Other",
        "other|different|rest|except|than|support |craft with|champion|attacking alone|and at least",
    ),
    alone(
        "Token",
        "token|card|cast|spell|populate|clue|food|treasure|blood|empower",
    ),
    alone("Untapped", "untapped|tap |convoke|improvise|{t}"),
    alone("Tapped", "tap|web-slinging|sneak"),
    // "can't be blocked as long as" stands on the creature that attacks.
    alone(
        "Attacking",
        "attack|battle cry|combat|sneak|can't be blocked as long as",
    ),
    alone("Blocking", "block"),
    alone("Legendary", "legend|commander|historic|the ring|worthy"),
    alone(
        "OncePerTurn",
        "once|first|only one|exhaust|each turn|boast|forecast",
    ),
    pair(
        "timing",
        "Sorcery",
        "sorcery|equip|fortify|level|main phase|reconfigure|scavenge|craft|outlast|class|adapt|exhaust|saddle|station|\
         transfigure|transmute|encore|embalm|eternalize|unearth|mutagen",
    ),
    // The turn of the player the text speaks of: "if it's not their turn", "only during an opponent's upkeep".
    alone(
        "YourTurn",
        "your|you|their turn|their own turn|their draw step|of their turns|player's turn|opponent's turn|\
         opponent's upkeep",
    ),
    pair(
        "order",
        "Random",
        "random|surveil|cascade|discover|hideaway",
    ),
    alone("CastFree", "without paying"),
    alone("Nonbasic", "nonbasic"),
    alone("Basic", "basic|cycling|snow|lander"),
    alone("Snow", "snow|{s}"),
    // A card in exile that is not face down is "face-up".
    alone(
        "FaceDown",
        "face down|face-down|manifest|morph|cloak|face up|face-up",
    ),
    alone("CastThisTurn", "this turn"),
    alone("Goblin", "goblin"),
    alone("Elf", "elf|elv"),
    alone("Zombie", "zombie|walker token"),
    alone("Human", "human|recruit"),
    alone("Vampire", "vampire"),
    alone("Dragon", "dragon"),
    alone("Equipment", "equipped|equipment"),
    alone("Aura", "aura|role|enchanted"),
    alone("Vehicle", "vehicle"),
    alone("Wizard", "wizard|party"),
    alone("Merfolk", "merfolk"),
    alone("Knight", "knight"),
    alone("Soldier", "soldier|recruit"),
    pair(
        "Type",
        "Artifact",
        "artifact|permanent|historic|equip|affinity|clue|food|treasure|vehicle|improvise|metalcraft|craft|fabricate|\
         reconfigure|fortif|blood|servo|thopter|gold|map|delirium|token|card type",
    ),
    pair(
        "Type",
        "Enchantment",
        "enchant|permanent|aura|constellation|modified|shrine|role|saga|room|delirium|card type",
    ),
    pair(
        "Type",
        "Planeswalker",
        "planeswalker|permanent|any target|any other target|battle|loyalty|historic|delirium|card type",
    ),
    pair(
        "Type",
        "Land",
        "land|permanent|forest|swamp|island|mountain|plains|domain|cycling|gate|locus|desert|ripple|explore|cave|\
         delirium|card type|earthbend|play a card",
    ),
    // A card that is cast is no land.
    pair(
        "Not",
        "Land",
        "land|permanent|cast|play|earthbend|discover|recruit|cascade|ripple|explore",
    ),
    pair(
        "Type",
        "Instant",
        "instant|noncreature|prowess|magecraft|delirium|adventure|cascade|discover|card type|permanent spell",
    ),
    pair(
        "Type",
        "Sorcery",
        "sorcer|noncreature|prowess|magecraft|delirium|adventure|card type|permanent spell",
    ),
];

/// The cards whose text says a word of [`WORDS`] in none of its ways: the face, the word and why the rule is right.
const EXCUSED: &[(&str, &str, &str)] = &[
    (
        "Dog Umbra",
        "ControlledBy: You",
        "what another player controls is what you do not",
    ),
    (
        "Growth Charm",
        "Basic",
        "a mode is the name of the card whose text it has",
    ),
    ("Growth Charm", "OwnedBy: You", "as above"),
    ("Growth Charm", "Type: Land", "as above"),
    (
        "Necrologia",
        "YourTurn",
        "the line of the end step stands beside the rule of the cost",
    ),
    (
        "Nissa Revane",
        "Type: Artifact",
        "a card put onto the battlefield is a permanent card",
    ),
    ("Nissa Revane", "Type: Enchantment", "as above"),
    ("Nissa Revane", "Type: Land", "as above"),
    (
        "Sarpadian Empires, Vol. VII",
        "Goblin",
        "the type is one of those the line before names",
    ),
    (
        "Soul Partition",
        "OwnedBy: You",
        "its owner is you or an opponent, who pays more",
    ),
    (
        "Sutured Ghoul",
        "Other",
        "a card that enters from the graveyard is not among the cards it exiles",
    ),
    (
        "Temporal Firestorm",
        "ControlledBy: You",
        "the line of the kicked spell stands beside the rule of the kicker",
    ),
    (
        "Tephraderm",
        "Type: Instant",
        "a spell that deals damage is an instant or a sorcery",
    ),
    ("Tephraderm", "Type: Sorcery", "as above"),
    (
        "The Trickster-God's Heist",
        "Other",
        "two targets of one word are two permanents",
    ),
    (
        "Unforgiving Overtake",
        "Vehicle",
        "the line of the cost stands beside the rule of the spell",
    ),
    (
        "Venture Forth",
        "Type: Artifact",
        "a card put onto the battlefield is a permanent card",
    ),
    ("Venture Forth", "Type: Enchantment", "as above"),
];

/// Whether the rule counts or asks for something of each player of a group ("each opponent who controls an Elf"): its
/// `You` is that player, whom the text calls "they".
fn of_each_player(fields: &Map<String, Value>) -> bool {
    fields.get("who").is_some_and(|who| who != "You")
        && (fields.contains_key("of") || fields.contains_key("test"))
}

/// Adds the words of `rule` to `found`. A denied land is a word of its own: `"Not": "Land"`.
fn gather(rule: &Value, found: &mut BTreeSet<Word>) {
    match rule {
        Value::Object(fields) if of_each_player(fields) => {
            let mut inner = BTreeSet::new();
            fields.values().for_each(|value| gather(value, &mut inner));
            inner.retain(|(_, value)| value.as_deref() != Some("You"));
            found.extend(inner);
        }
        Value::Object(fields) => {
            if let Some(kind) = rule.pointer("/Not/Type").filter(|kind| *kind == "Land") {
                found.insert(("Not".to_owned(), kind.as_str().map(str::to_owned)));
                return;
            }
            for (key, value) in fields {
                let plain = match value {
                    Value::String(text) => Some(text.clone()),
                    Value::Bool(_) | Value::Number(_) => Some(value.to_string()),
                    _ => None,
                };
                found.insert((key.clone(), plain));
                gather(value, found);
            }
        }
        Value::Array(items) => items.iter().for_each(|item| gather(item, found)),
        Value::String(name) => {
            found.insert((name.clone(), None));
        }
        _ => {}
    }
}

/// The words of `rule` that `text` (in lower case) says in no way.
fn unsaid(rule: &Value, text: &str) -> Vec<String> {
    let mut found = BTreeSet::new();
    gather(rule, &mut found);
    WORDS
        .iter()
        .filter(|word| {
            found.contains(&(word.key.to_owned(), word.value.map(str::to_owned)))
                && !word.ways.split('|').any(|way| text.contains(way))
        })
        .map(|word| match word.value {
            Some(value) => format!("{}: {value}", word.key),
            None => word.key.to_owned(),
        })
        .collect()
}

/// The text without its reminder text.
fn bare(line: &str) -> String {
    let mut out = String::new();
    let mut depth = 0usize;
    for letter in line.chars() {
        match letter {
            '(' => depth += 1,
            ')' => depth = depth.saturating_sub(1),
            _ if depth == 0 => out.push(letter),
            _ => {}
        }
    }
    out
}

/// The unsaid words of each face of a card file: a rule stands beside its line when the face has as many lines as rules,
/// and beside the whole text with the names of the keywords when not (or for chapters, levels, backup and cleave, whose
/// rules are said over several lines).
fn unsaid_of(card: &Value, printed: &Value) -> Vec<(String, String, String)> {
    let said = |value: &Value, key: &str| value[key].as_str().unwrap_or_default().to_owned();
    let no_faces = Vec::new();
    let sides = printed["card_faces"].as_array().unwrap_or(&no_faces);
    let keywords: Vec<String> = (printed["keywords"].as_array().into_iter().flatten())
        .filter_map(|word| word.as_str().map(str::to_owned))
        .collect();
    let mut found = Vec::new();
    for face in card["faces"].as_array().unwrap_or(&no_faces) {
        let side = (sides.iter())
            .find(|side| side["name"] == face["name"])
            .unwrap_or(printed);
        let text = said(side, "oracle_text");
        let whole = format!("{text} {}", keywords.join(" ")).to_lowercase();
        let lines: Vec<String> = text
            .lines()
            .map(|line| bare(line).to_lowercase())
            .filter(|line| !line.trim().is_empty())
            .collect();
        let rules = face["abilities"].as_array().unwrap_or(&no_faces);
        let spread = ["backup", "saga enters", "level", "cleave"]
            .iter()
            .any(|word| whole.contains(word));
        for (at, rule) in rules.iter().enumerate() {
            let line = match lines.get(at) {
                Some(line) if lines.len() == rules.len() && !spread => line,
                _ => &whole,
            };
            for word in unsaid(rule, line) {
                found.push((said(face, "name"), word, line.clone()));
            }
        }
    }
    found
}

/// The card files of `dir` that have a record in `records`.
fn files(dir: &Path, records: &Path) -> Vec<(PathBuf, PathBuf)> {
    let mut found: Vec<(PathBuf, PathBuf)> = std::fs::read_dir(dir)
        .unwrap()
        .map(|entry| entry.unwrap().path())
        .filter(|path| path.extension().is_some_and(|kind| kind == "json"))
        .filter_map(|path| {
            let record = records.join(path.file_name()?);
            record.is_file().then_some((path, record))
        })
        .collect();
    found.sort();
    found
}

#[test]
fn every_word_of_a_rule_is_said_by_its_text() {
    let read = |path: &Path| -> Value {
        serde_json::from_slice(&std::fs::read(path).unwrap())
            .unwrap_or_else(|e| panic!("{}: {e}", path.display()))
    };
    let drafts = Path::new(env!("CARGO_MANIFEST_DIR")).join("../mtg-cli/drafts");
    let mut cards = files(&common::cards_dir(), &common::fixture_dir());
    assert!(cards.len() > 10_000, "only {} corpus cards", cards.len());
    cards.extend(files(&drafts, &drafts.join("fixtures")));
    let found = common::par_map(&cards, |(card, record)| {
        unsaid_of(&read(card), &read(record))
    })
    .concat();
    let excused = |face: &str, word: &str| {
        EXCUSED
            .iter()
            .any(|(of, what, _)| *of == face && *what == word)
    };
    let mut problems: Vec<String> = found
        .iter()
        .filter(|(face, word, _)| !excused(face, word))
        .map(|(face, word, text)| {
            format!("{face}: the rule says {word}, the text does not: {text}")
        })
        .collect();
    problems.extend(
        EXCUSED
            .iter()
            .filter(|(face, word, _)| !found.iter().any(|(of, what, _)| of == face && what == word))
            .map(|(face, word, _)| format!("{face}: the excuse for {word} is not needed")),
    );
    assert!(
        problems.is_empty(),
        "{} words are not said (mend the rule, or add the way the text says it to WORDS or the card to EXCUSED):\n{}",
        problems.len(),
        problems.join("\n")
    );
}

#[rstest]
#[case::right(r#"{"Destroy":{"what":[{"Type":"Land"},"Tapped"]}}"#, "destroy target tapped land.", &[])]
#[case::a_word_too_many(
    r#"{"Destroy":{"what":[{"Type":"Creature"},"Tapped"]}}"#,
    "destroy target creature.",
    &["Tapped"]
)]
#[case::the_wrong_controller(
    r#"{"Sacrifice":{"filter":[{"Type":"Creature"},{"ControlledBy":"Opponents"},"Other"]}}"#,
    "destroy target creature you control.",
    &["ControlledBy: Opponents", "Other"]
)]
#[case::a_limit_nobody_reads(
    r#"{"Activated":{"limit":"OncePerTurn","timing":"Sorcery"}}"#,
    "{2}: draw a card.",
    &["OncePerTurn", "timing: Sorcery"]
)]
#[case::a_spell_is_no_land(r#"[{"Not":{"Type":"Land"}}]"#, "you may cast that card.", &[])]
#[case::a_land_is_not_cast(r#"[{"Type":"Land"}]"#, "you may cast that card.", &["Type: Land"])]
fn a_word_the_text_does_not_say_is_found(
    #[case] rule: &str,
    #[case] text: &str,
    #[case] words: &[&str],
) {
    assert_eq!(unsaid(&serde_json::from_str(rule).unwrap(), text), words);
}

#[test]
fn a_rule_stands_beside_its_own_line() {
    let card = serde_json::json!({"faces": [{"name": "Made Up", "abilities": [
        {"Static": {"affected": [{"Type": "Creature"}, "Tapped"]}},
        {"Activated": {"cost": "{T}"}},
    ]}]});
    let printed = serde_json::json!({
        "name": "Made Up",
        "keywords": ["Vigilance"],
        "oracle_text": "Creatures get +1/+1. (Tapped ones too.)\nTap an untapped creature: Draw a card.",
    });
    let found: Vec<(String, String)> = (unsaid_of(&card, &printed).into_iter())
        .map(|(face, word, _)| (face, word))
        .collect();
    assert_eq!(found, [("Made Up".to_owned(), "Tapped".to_owned())]);
}
