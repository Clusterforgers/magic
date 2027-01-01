//! Goal: no card asks one player the same question again and again where one answer could hold all of them, cast, activated
//! or resolving (CR 601.2b, 601.2c, 608.2); `WALK_REPORT=<path>` lists every question that follows another by its cause.

use std::collections::BTreeMap;

use crate::pool::{PARTS, part, report};
use crate::walk::counted;

#[rstest::rstest]
fn a_play_is_one_question(#[values(0)] first: usize) {
    for at in first..PARTS {
        let cards = part(at);
        let found: Vec<String> = mtg_cards::cores::par_map(&cards, |card| {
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
                .collect::<Vec<_>>()
        })
        .concat();
        report("once", at, cards.len(), &found);
    }
}
