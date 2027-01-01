//! Goal: no card asks one player the same question again and again where one answer could hold all of them, cast, activated
//! or resolving (CR 601.2b, 601.2c, 608.2); `WALK_REPORT=<path>` lists every question that follows another by its cause.

use std::collections::BTreeMap;
use std::sync::Arc;

use mtg_cards::CardDefinition;
use rstest::rstest;

use crate::pool::{PARTS, part, report};
use crate::walk::counted;

/// The questions of `card` that follow another with nothing learnt between, each once with how often it came.
fn following(card: &Arc<CardDefinition>) -> Vec<String> {
    let mut causes: BTreeMap<String, usize> = BTreeMap::new();
    for one in counted(card) {
        let (before, after) = (&one.before, &one.after);
        let said = format!(
            "{}\t{:?}\t{:?}\t{} > {}\t{} > {}",
            one.joined.unwrap_or("-"),
            one.cause,
            after.play,
            before.kind,
            after.kind,
            before.words,
            after.words
        );
        *causes.entry(said).or_default() += 1;
    }
    causes
        .into_iter()
        .map(|(said, times)| format!("{}\t{times}\t{said}", card.name))
        .collect()
}

#[rstest]
fn a_play_is_one_question(
    #[values(0, 1, 2, 3, 4, 5, 6, 7)] tens: usize,
    #[values(0, 1, 2, 3, 4, 5)] ones: usize,
) {
    let at = tens * 6 + ones;
    assert!(at < PARTS);
    let cards = part(at);
    let found: Vec<String> = cards.iter().flat_map(following).collect();
    report("once", at, cards.len(), &found);
}
