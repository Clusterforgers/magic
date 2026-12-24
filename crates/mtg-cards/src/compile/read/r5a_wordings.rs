//! Other Oracle wordings of the same zone move: a card returned "with an additional +1/+1 counter" enters with that
//! counter as any other ("with a +1/+1 counter"), a card in an opponent's graveyard goes to "their hand", the hand of
//! its owner, of two cards looked at "the rest" is "the other", and counters "for each creature card in your graveyard"
//! are as many as those cards.

/// Each row is a phrase the writers give and the phrase the Oracle text uses for it.
const ROWS: &[(&str, &str)] = &[
    (
        " to the battlefield with a +1/+1 counter on ",
        " to the battlefield with an additional +1/+1 counter on ",
    ),
    (
        " to the battlefield with two +1/+1 counters on ",
        " to the battlefield with two additional +1/+1 counters on ",
    ),
    (
        " to the battlefield with three +1/+1 counters on ",
        " to the battlefield with three additional +1/+1 counters on ",
    ),
    (
        "the top two cards of your library. Put one of them into your hand and the rest into ",
        "the top two cards of your library. Put one of them into your hand and the other into ",
    ),
    (
        "Put a number of +1/+1 counters on each creature you control equal to the number of creature cards in your graveyard",
        "For each creature card in your graveyard, put a +1/+1 counter on each creature you control",
    ),
    (
        "Put a +1/+1 counter on each creature you control for each creature card in your graveyard",
        "For each creature card in your graveyard, put a +1/+1 counter on each creature you control",
    ),
    (
        " from an opponent's graveyard to its owner's hand",
        " from an opponent's graveyard to their hand",
    ),
    (
        " from an opponent's graveyard to their owners' hands",
        " from an opponent's graveyard to their hand",
    ),
];

/// Words one of which every phrase of the writers in [`ROWS`] holds.
const ANCHORS: [&str; 5] = [
    " to the battlefield with ",
    "the top two cards of your library. Put one of them ",
    "for each creature card in your graveyard",
    "the number of creature cards in your graveyard",
    " from an opponent's graveyard to ",
];

/// Adds "the other" of two cards looked at, which the reader takes as "the rest" (Pattern Buffer Preservation).
pub fn r117_the_other(texts: &mut Vec<String>) {
    let (written, oracle) = ROWS[3];
    let found: Vec<String> = texts
        .iter()
        .filter(|text| text.contains(written))
        .map(|text| text.replace(written, oracle))
        .collect();
    texts.extend(found);
}

/// Adds the Oracle wording of each row to the wordings that have the writers' phrase.
pub fn add(texts: &mut Vec<String>) {
    let found: Vec<String> = texts
        .iter()
        .filter(|text| ANCHORS.iter().any(|anchor| text.contains(anchor)))
        .flat_map(|text| {
            ROWS.iter()
                .filter(|(written, _)| text.contains(written))
                .map(|(written, oracle)| text.replace(written, oracle))
        })
        .collect();
    texts.extend(found);
}

#[cfg(test)]
mod tests {
    //! Goal: no row is passed over: the writers' phrase of each holds one of the words looked for first.
    use super::{ANCHORS, ROWS};

    #[test]
    fn every_row_holds_an_anchor() {
        for (written, _) in ROWS {
            assert!(
                ANCHORS.iter().any(|anchor| written.contains(anchor)),
                "{written}"
            );
        }
    }
}
