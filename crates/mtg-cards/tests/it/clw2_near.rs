//! Goal: cards proven by wordings several cards share are proven by their own rules alone: each reads back whole as it is
//! kept, and rules that differ from it in one place (whose, which zone, how long, how many, left out) are refused.
#![allow(clippy::unwrap_used, clippy::expect_used)]

use std::collections::{BTreeMap, BTreeSet};

use mtg_cards::Caps;
use mtg_cards::card::Card;
use mtg_cards::cores::par_map;
use mtg_cards::load::{Library, slug};
use mtg_cards::proposal::{Verdict, check};
use mtg_cards::support::Support;

use crate::common::{cards_dir, printed, token_sources};

/// The card's file, a part of its rules as compact JSON, and what stands there in the near miss.
const NEAR: &str = include_str!("../fixtures/near_misses.tsv");

#[test]
fn a_card_reads_back_and_its_near_misses_do_not() {
    let cards = printed();
    let tokens = Library::from_sources(&token_sources()).unwrap();
    let names: BTreeSet<String> = (cards.iter())
        .flat_map(|card| std::iter::once(&card.name).chain(card.faces.iter().map(|f| &f.name)))
        .map(|name| name.to_lowercase())
        .collect();
    let mut by_card: BTreeMap<&str, Vec<(&str, &str)>> = BTreeMap::new();
    for line in NEAR.lines() {
        let mut parts = line.split('\t');
        let (card, from, to) = (parts.next(), parts.next(), parts.next());
        by_card
            .entry(card.unwrap())
            .or_default()
            .push((from.unwrap(), to.unwrap_or_default()));
    }
    let by_card: Vec<_> = by_card.into_iter().collect();
    let problems: Vec<String> = par_map(&by_card, |(file, near)| {
        let text = std::fs::read_to_string(cards_dir().join(format!("{file}.json"))).unwrap();
        let card: Card = serde_json::from_str(&text).unwrap();
        let record = (cards.iter())
            .find(|record| slug(&record.name) == *file)
            .unwrap_or_else(|| panic!("no record of {file}"));
        let whole = |rules: &str| {
            let report = check(rules, record, &tokens, &names, &Caps::everything());
            report.verdict() == Verdict::Accepted
                && (report.support.as_ref())
                    .is_some_and(|support| support.support == Support::Verified)
        };
        let rules = serde_json::to_string(&card).unwrap();
        let mut told = Vec::new();
        if !whole(&rules) {
            told.push(format!("{file} does not read back"));
        }
        for (from, to) in near {
            assert!(rules.contains(from), "{file}: {from} is not in {rules}");
            if whole(&rules.replacen(from, to, 1)) {
                told.push(format!("{file} reads back with {to:?} for {from:?}"));
            }
        }
        told
    })
    .into_iter()
    .flatten()
    .collect();
    assert!(problems.is_empty(), "{}", problems.join("\n"));
}
