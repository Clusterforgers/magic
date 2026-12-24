//! Goal: the rules files whose steps name damage dealt "this way", a sacrifice that sets off its own trigger, a source a
//! shield chooses and a permission to spend mana as though read back as the card prints them, clause for clause.
#![allow(clippy::unwrap_used, clippy::expect_used)]

use rstest::rstest;

use mtg_cards::proposal::{ClauseState, check_exact};

use crate::common;

#[rstest]
#[case::the_creature_dealt_damage("Marauding Raptor")]
#[case::the_target_dealt_damage("Provoke the Trolls")]
#[case::a_target_after_the_sacrifice("Heart-Piercer Manticore")]
#[case::the_source_of_the_shield("Harm's Way")]
#[case::mana_as_though("Vizier of the Menagerie")]
fn each_clause_reads_back(#[case] name: &str) {
    let library = common::Corpus::repo().library();
    let printed = common::printed();
    let printed = printed.iter().find(|card| card.name == name).unwrap();
    let card = library.card(&printed.oracle_id).unwrap();
    let text = mtg_cards::load::canonical(card);
    let names = std::collections::BTreeSet::from([name.to_owned()]);
    let caps = mtg_cards::support::Caps::everything();
    let report = check_exact(&text, printed, &library, &names, &caps);
    assert!(report.problems.is_empty(), "{:?}", report.problems);
    let unread: Vec<_> = report
        .clauses
        .iter()
        .filter(|clause| !matches!(clause.state, ClauseState::Reads { .. }))
        .collect();
    assert!(unread.is_empty(), "{unread:#?}");
}
