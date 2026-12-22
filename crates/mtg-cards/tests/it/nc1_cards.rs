//! Goal: eight Dune cards, Motivated Pony and Quicksilver Fountain read back as their printed text clause by
//! clause, and a near miss (another zone, count, size, chooser or kind) does not read back.
#![allow(clippy::unwrap_used, clippy::expect_used)]

use std::collections::BTreeSet;

use crate::common;

use mtg_cards::Caps;
use mtg_cards::load::{Library, slug};
use mtg_cards::proposal::{Report, Verdict, check};
use rstest::rstest;

/// The rules file of a corpus card.
fn nc1_file(name: &str) -> String {
    std::fs::read_to_string(common::cards_dir().join(format!("{}.json", slug(name)))).unwrap()
}

/// The checker's report of these rules for the corpus card.
fn nc1_report(name: &str, text: &str) -> Report {
    let cards = common::printed();
    let names: BTreeSet<String> = cards
        .iter()
        .flat_map(|card| std::iter::once(&card.name).chain(card.faces.iter().map(|f| &f.name)))
        .map(|name| name.to_lowercase())
        .collect();
    let tokens = Library::from_sources(&common::token_sources()).unwrap();
    let card = cards
        .iter()
        .find(|card| card.name == name)
        .unwrap_or_else(|| panic!("the corpus has {name}"));
    check(text, card, &tokens, &names, &Caps::everything())
}

#[rstest]
#[case("Princess Irulan Corrino")]
#[case("Muad'Dib, Prophet Foretold")]
#[case("Shai-Hulud")]
#[case("Chani, Blade of Sietch Tabr")]
#[case("Reverend Mother Jessica")]
#[case("Mohiam, Imperial Truthsayer")]
#[case("Padishah Emperor Shaddam IV")]
#[case("Baron Vladimir Harkonnen")]
#[case("Motivated Pony")]
#[case("Quicksilver Fountain")]
fn nc1_reads_back_whole(#[case] name: &str) {
    let report = nc1_report(name, &nc1_file(name));
    assert_eq!(
        report.verdict(),
        Verdict::Accepted,
        "{name}: {:#?}",
        report.clauses
    );
}

#[rstest]
#[case::irulan_first_draw("Princess Irulan Corrino", r#""nth": 2"#, r#""nth": 1"#)]
#[case::irulan_you_lose("Princess Irulan Corrino", r#""who": "Triggering""#, r#""who": "You""#)]
#[case::muaddib_spells_only("Muad'Dib, Prophet Foretold", r#""play": true"#, r#""play": false"#)]
#[case::muaddib_three_types("Muad'Dib, Prophet Foretold", r#""right": 4"#, r#""right": 3"#)]
#[case::hulud_opponents("Shai-Hulud", r#""who": "EachPlayer""#, r#""who": "Opponents""#)]
#[case::hulud_untapped("Shai-Hulud", r#""tapped": true"#, r#""tapped": false"#)]
#[case::chani_a_mountain("Chani, Blade of Sietch Tabr", r#""Desert""#, r#""Mountain""#)]
#[case::chani_forever("Chani, Blade of Sietch Tabr", r#""UntilEndOfTurn""#, r#""Forever""#)]
#[case::jessica_greater("Reverend Mother Jessica", r#""op": "Lt""#, r#""op": "Gt""#)]
#[case::jessica_no_goad(
    "Reverend Mother Jessica",
    r#"{ "Goad": { "what": { "Target": 0 } } }"#,
    r#"{ "Untap": { "what": { "Target": 0 } } }"#
)]
#[case::mohiam_to_hand(
    "Mohiam, Imperial Truthsayer",
    r#""to": "Graveyard""#,
    r#""to": "Hand""#
)]
#[case::mohiam_three_players(
    "Mohiam, Imperial Truthsayer",
    r#""bounds": { "min": 2, "max": 2 }"#,
    r#""bounds": { "min": 3, "max": 3 }"#
)]
#[case::shaddam_least("Padishah Emperor Shaddam IV", r#""GreatestAmong""#, r#""LeastAmong""#)]
#[case::shaddam_any_turn(
    "Padishah Emperor Shaddam IV",
    r#""step": "End", "whose": "You""#,
    r#""step": "End""#
)]
#[case::baron_tokens_too(
    "Baron Vladimir Harkonnen",
    r#""what": [{ "Type": "Creature" }, { "Not": "Token" }],"#,
    r#""what": [{ "Type": "Creature" }],"#
)]
#[case::pony_a_clue("Motivated Pony", r#""Food""#, r#""Clue""#)]
#[case::pony_less(
    "Motivated Pony",
    r#""power": 2, "toughness": 2"#,
    r#""power": 1, "toughness": 1"#
)]
#[case::fountain_controller_chooses(
    "Quicksilver Fountain",
    r#""who": "Triggering""#,
    r#""who": "You""#
)]
#[case::fountain_for_good(
    "Quicksilver Fountain",
    r#"{ "WhileHasCounter": { "Other": "flood" } }"#,
    r#""Forever""#
)]
fn nc1_a_near_miss_does_not_read_back(#[case] name: &str, #[case] from: &str, #[case] to: &str) {
    let file = nc1_file(name);
    assert!(file.contains(from), "{name} has {from}");
    let report = nc1_report(name, &file.replacen(from, to, 1));
    assert_ne!(report.verdict(), Verdict::Accepted, "{name}: {to}");
}
