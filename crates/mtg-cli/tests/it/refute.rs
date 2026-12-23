//! Goal: `refute` reads our rules and phase-rs data as the same facts, weighs a difference by how seldom proven cards show it, and ranks a draft with a planted fault above sound ones without changing any file.
#![allow(clippy::unwrap_used, clippy::expect_used)]

use std::collections::BTreeSet;

use mtg_cards::card::Card;
use mtg_cards::support::{PrintedCard, PrintedFace};
use mtg_cli::refute::facts::{Difference, How, differences, ours, theirs};
use mtg_cli::refute::words::{Words, nodes, phrases};
use mtg_cli::refute::{failed_checks, p_value, refute, table};
use mtg_cli::semantic_audit::Entry;
use rstest::rstest;
use serde_json::{Value, json};

/// Our rules with one spell ability.
fn spell(effects: &Value) -> Value {
    json!({"faces": [{"abilities": [{"Spell": {"effects": effects}}]}]})
}

/// A phase-rs face with one spell ability.
fn face(effect: &Value) -> Value {
    json!({"abilities": [{"effect": effect}]})
}

#[rstest]
#[case::the_same_amount(json!([{"Draw": {"count": 2}}]), json!({"type": "Draw", "count": {"type": "Fixed", "value": 2}}), &[])]
#[case::an_unwritten_one(json!([{"Draw": {}}]), json!({"type": "Draw"}), &[])]
#[case::another_amount(
    json!([{"Draw": {"count": 2}}]),
    json!({"type": "Draw", "count": {"type": "Fixed", "value": 3}}),
    &[("amt:draw=2", How::OursOnly), ("amt:draw=3", How::PhaseOnly)]
)]
#[case::a_dropped_may(
    json!([{"Destroy": {"what": "Triggering"}}]),
    json!({"type": "Destroy", "optional": true}),
    &[("may", How::PhaseOnly)]
)]
#[case::a_dropped_duration(
    json!([{"Continuous": {"affected": "This", "duration": "Forever"}}]),
    json!({"type": "Pump", "duration": "UntilEndOfTurn"}),
    &[("dur:eot", How::PhaseOnly)]
)]
#[case::done_twice(
    json!([{"Shuffle": {}}, {"Shuffle": {}}]),
    json!({"type": "Shuffle"}),
    &[("act:shuffle", How::OursMore)]
)]
fn both_forms_read_as_the_same_facts(
    #[case] effects: Value,
    #[case] effect: Value,
    #[case] expected: &[(&str, How)],
) {
    let theirs = face(&effect);
    let (theirs, unread) = self::theirs(&[&theirs]);
    assert!(!unread);
    let expected: Vec<Difference> = expected
        .iter()
        .map(|(fact, how)| Difference {
            fact: (*fact).to_owned(),
            how: *how,
        })
        .collect();
    assert_eq!(differences(&ours(&spell(&effects)), &theirs), expected);
}

#[rstest]
#[case::whole(json!({"type": "Draw"}), false)]
#[case::a_part_left_out(json!({"type": "Unimplemented"}), true)]
fn a_card_phase_reads_in_part_is_marked(#[case] effect: Value, #[case] unread: bool) {
    assert_eq!(theirs(&[&face(&effect)]).1, unread);
}

#[test]
fn a_trigger_reads_as_its_event_zones_and_step() {
    let ours = ours(&json!({"faces": [{"abilities": [
        {"Triggered": {"when": {"ZoneChange": {"what": ["This"], "from": "Battlefield", "to": "Graveyard"}}, "effects": []}},
        {"Triggered": {"when": {"StepBegins": {"step": "Upkeep", "whose": "You"}}, "effects": []}},
    ]}]}));
    let phase = json!({"triggers": [
        {"mode": "ChangesZone", "origin": "Battlefield", "destination": "Graveyard", "trigger_zones": ["Battlefield"]},
        {"mode": "Phase", "phase": "Upkeep", "constraint": {"type": "OnlyDuringYourTurn"}, "trigger_zones": ["Battlefield"]},
    ]});
    assert_eq!(differences(&ours, &theirs(&[&phase]).0), []);
    assert_eq!(ours["zone:die"], 1);
    assert_eq!(ours["yourstep"], 1);
}

#[rstest]
#[case::a_name_and_a_symbol("Oona adds {B}.", "Oona", &["^ ~ adds", "{b} ."], &["oona"])]
#[case::reminder_text("Flying (It flies.)", "Oona", &["^ flying"], &["it", "("])]
#[case::an_open_parenthesis("Draw (two", "Oona", &["^ draw two"], &[])]
#[case::a_signed_number("Gets +2/-X", "Oona", &["+2 -x"], &["2"])]
#[case::twice("Draw a card. Draw a card.", "Oona", &["draw a card", "draw a card#2"], &["draw a card#3"])]
#[case::letters_of_other_scripts("Lim-Dûl’s é", "Oona", &["lim d l"], &["û"])]
fn an_oracle_text_reads_as_phrases(
    #[case] text: &str,
    #[case] name: &str,
    #[case] held: &[&str],
    #[case] absent: &[&str],
) {
    let phrases = phrases(text, name);
    for phrase in held {
        assert!(phrases.contains(*phrase), "{phrase} in {phrases:?}");
    }
    for phrase in absent {
        assert!(!phrases.contains(*phrase), "{phrase} in {phrases:?}");
    }
}

#[test]
fn rules_read_as_nodes_without_their_labels() {
    let nodes = nodes(&json!([{"Draw": {"count": 2, "as": "drawn", "who": []}}]));
    let expected: BTreeSet<String> = ["root.Draw", "Draw.count", "count=2", "Draw.count=2", "#2"]
        .map(str::to_owned)
        .into();
    assert_eq!(nodes, expected);
}

fn set(items: &[&str]) -> BTreeSet<String> {
    items.iter().map(|item| (*item).to_owned()).collect()
}

#[rstest]
#[case::sound(&["draw"], &["Draw"], false, false)]
#[case::a_node_too_many(&["draw"], &["Draw", "Mill"], true, false)]
#[case::a_node_missing(&["draw", "mill"], &["Draw"], false, true)]
fn the_word_model_doubts_what_the_phrases_do_not_ask_for(
    #[case] phrases: &[&str],
    #[case] nodes: &[&str],
    #[case] unexplained: bool,
    #[case] missing: bool,
) {
    let mut cards = vec![(set(&["draw"]), set(&["Draw"])); 60];
    cards.extend(vec![(set(&["mill"]), set(&["Mill"])); 12]);
    let doubt = Words::learn(&cards).doubt(&set(phrases), &set(nodes));
    assert_eq!(doubt.unexplained.0 > 1.0, unexplained, "{doubt:?}");
    assert_eq!(doubt.missing.0 > 1.0, missing, "{doubt:?}");
}

#[rstest]
#[case::above_all(5.0, 0.2)]
#[case::level_with_the_highest(3.0, 0.4)]
#[case::below_all(0.0, 1.0)]
fn a_value_is_as_likely_as_the_share_of_proven_cards_at_least_as_high(
    #[case] value: f64,
    #[case] expected: f64,
) {
    assert!((p_value(&[1.0, 1.0, 2.0, 3.0], value) - expected).abs() < 1e-9);
}

#[test]
fn an_audit_table_reads_back_by_source_and_card() {
    let tsv =
        "slug\tcheck\tclause\tnote\none\tmay\tYou may draw.\tno May (or choice) (draft, rank 7)\n";
    let found = failed_checks(tsv);
    assert_eq!(
        found[&("draft".to_owned(), "one".to_owned())],
        [("may".to_owned(), "no May (or choice)".to_owned())]
    );
}

/// A card that draws `draws` and prints `text`.
fn entry(number: usize, source: &'static str, text: &str, draws: u32, may: bool) -> Entry {
    let id = format!("{source}-{number}");
    let draw = json!({"Draw": {"count": draws}});
    let effects = if may {
        json!([{"May": {"effects": [draw]}}])
    } else {
        json!([draw])
    };
    let card: Card = serde_json::from_value(json!({
        "oracle_id": id, "name": id, "impl_status": "Full",
        "faces": [{"name": id, "abilities": [{"Spell": {"effects": effects}}]}],
    }))
    .unwrap();
    Entry {
        slug: id.clone(),
        source,
        card,
        printed: PrintedCard {
            oracle_id: id.clone(),
            name: id.clone(),
            layout: "normal".into(),
            faces: vec![PrintedFace {
                name: id,
                type_line: "Sorcery".into(),
                oracle_text: text.into(),
                ..PrintedFace::default()
            }],
            ..PrintedCard::default()
        },
    }
}

/// The phase-rs data of the cards, read as `draws` and `may` of each.
fn phase(cards: &[(&Entry, u32, bool)]) -> Value {
    let faces = cards.iter().map(|(card, draws, may)| {
        let face = json!({
            "scryfall_oracle_id": card.printed.oracle_id,
            "abilities": [{"optional": may, "effect": {"type": "Draw", "count": {"type": "Fixed", "value": draws}}}],
        });
        (card.slug.clone(), face)
    });
    Value::Object(faces.collect())
}

#[test]
fn a_draft_with_a_dropped_may_ranks_above_a_sound_one() {
    let one = "Draw a card.";
    let may = "You may draw a card.";
    let proven: Vec<Entry> = (0..80)
        .map(|n| {
            entry(
                n,
                "corpus",
                if n % 2 == 0 { one } else { may },
                1,
                n % 2 == 1,
            )
        })
        .collect();
    let drafts = [
        entry(0, "draft", one, 1, false),
        entry(1, "draft", may, 1, false),
        entry(2, "draft", may, 1, true),
    ];
    let mut read: Vec<(&Entry, u32, bool)> = proven
        .iter()
        .enumerate()
        .map(|(n, card)| (card, 1, n % 2 == 1))
        .collect();
    read.extend([
        (&drafts[0], 1, false),
        (&drafts[1], 1, true),
        (&drafts[2], 1, true),
    ]);
    let ranking = refute(&proven, &drafts, &phase(&read), None, 20);
    assert_eq!(ranking.proven, (60, 20));
    assert_eq!(ranking.suspects[0].slug, "draft-1");
    assert!(ranking.suspects[0].score > ranking.threshold);
    assert!(ranking.suspects[1].score < ranking.suspects[0].score);
    let reasons = ranking.suspects[0].reasons.join("; ");
    assert!(reasons.contains("map may only in phase-rs"), "{reasons}");
    assert!(reasons.contains("asks for"), "{reasons}");
    assert_eq!(table(&ranking.suspects).lines().count(), 4);
    // The map is silent without phase-rs data, and the draft still ranks first.
    let alone = refute(&proven, &drafts, &Value::Null, None, 20);
    assert_eq!(alone.suspects[0].slug, "draft-1");
    assert!((alone.suspects[0].p[2] - 0.5).abs() < 1e-9);
}
