//! Goal: the cards whose choices of modes add a cost or widen (Spree, Tiered, Escalate, "choose both instead") read back as their printed text and the checker proves their rules whole, and Escalate's cost without its keyword line never reads back.
#![allow(clippy::unwrap_used, clippy::expect_used)]

use crate::common;

use std::collections::BTreeSet;

use mtg_cards::load::slug;
use mtg_cards::proposal::{Verdict, check_exact};
use mtg_cards::support::{Caps, PrintedCard};
use rstest::rstest;

/// The checker's verdict on the corpus rules file of `name` against its printed card as `edit` changes it.
fn verdict(name: &str, edit: impl Fn(&mut PrintedCard)) -> (Verdict, String) {
    let library = common::Corpus::repo().library();
    let printed = common::printed();
    let names: BTreeSet<String> = printed
        .iter()
        .map(|card| card.name.to_lowercase())
        .collect();
    let mut card = printed
        .iter()
        .find(|card| card.name == name)
        .unwrap_or_else(|| panic!("no fixture for {name}"))
        .clone();
    edit(&mut card);
    let path = common::cards_dir().join(format!("{}.json", slug(name)));
    let text = std::fs::read_to_string(&path).unwrap();
    let report = check_exact(&text, &card, &library, &names, &Caps::everything());
    (report.verdict(), report.render(true))
}

#[rstest]
#[case::escalate("Collective Resistance")]
#[case::escalate_by_tapping("Collective Effort")]
#[case::spree("Requisition Raid")]
#[case::tiered("Ice Magic")]
#[case::kicked_both("Depth Defiler")]
#[case::paid_both("Pyrrhic Strike")]
#[case::mode_said_whole("Run Ashore")]
#[case::colored_x_after_each_mode("Atalya, Samite Master")]
#[case::exiles_they_choose("Perfect Intimidation")]
fn mo1_card_is_verified(#[case] name: &str) {
    let (verdict, report) = verdict(name, |_| {});
    assert_eq!(verdict, Verdict::Accepted, "{report}");
}

#[test]
fn escalate_without_its_line_is_not_accepted() {
    let (verdict, report) = verdict("Collective Resistance", |card| {
        let face = &mut card.faces[0];
        face.oracle_text = face
            .oracle_text
            .lines()
            .filter(|line| !line.starts_with("Escalate"))
            .collect::<Vec<_>>()
            .join("\n");
    });
    assert_ne!(verdict, Verdict::Accepted, "{report}");
}
