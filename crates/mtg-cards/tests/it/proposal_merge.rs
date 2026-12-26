//! Goal: over the design corpus, a proposal that holds exactly the hand-written abilities the compiler does not read, merged with the compiler, keeps only hand-written abilities, loses and doubles no clause, and is a whole card whenever the compiler's own and the proposal's abilities cover every clause.
#![allow(clippy::unwrap_used, clippy::expect_used)]

use std::collections::BTreeSet;

use mtg_cards::Caps;
use mtg_cards::ability::Ability;
use mtg_cards::card::{Card, ImplStatus};
use mtg_cards::proposal::{check, merge};
use mtg_cards::support::PrintedCard;
use mtg_cards::validate::named_cards;
use rstest::rstest;

use crate::common::kept::Kept;
use crate::common::{Corpus, json_of, printed, repo_known, repo_names};

/// The ability without the labels of its modes, as data.
fn data(ability: &Ability) -> String {
    let mut text = serde_json::to_string(ability).unwrap();
    while let Some(at) = text.find("\"label\":") {
        let end = text[at..]
            .find([',', '}'])
            .map_or(text.len(), |n| at + n + 1);
        text.replace_range(at..end, "");
    }
    text
}

/// Whether the merge of the compiler and the rest of the hand-written file comes out whole; `None` for a card the
/// compiler reads whole or not at all.
fn merged_whole(printed: &PrintedCard, by_hand: &Card) -> Option<bool> {
    let library = Corpus::repo_library();
    let names = repo_names();
    let caps = Caps::everything();
    let compiled = crate::common::compiled(printed).card?;
    // The key of the verdict holds the known names found in the texts of the card.
    let known = repo_known().found_in(&[&json_of(by_hand), &json_of(printed)]);
    for name in named_cards(by_hand).iter().chain(&named_cards(&compiled)) {
        let name = name.to_lowercase();
        assert!(
            !names.contains(&name) || known.lines().any(|line| line == name),
            "{}: {name}",
            printed.name
        );
    }
    if compiled.impl_status == ImplStatus::Full {
        return None;
    }
    let read: BTreeSet<String> = compiled
        .abilities()
        .filter(|(_, ability)| !ability.is_manual())
        .map(|(_, ability)| data(ability))
        .collect();
    let mut rest = by_hand.clone();
    for face in &mut rest.faces {
        face.abilities.retain(|a| !read.contains(&data(a)));
    }
    let text = serde_json::to_string(&rest).unwrap();
    let proposal = check(&text, printed, library, names, &caps);
    let merged = merge(&proposal, printed, library, names, &caps)?;
    let card = merged.rules?;
    let written: BTreeSet<String> = by_hand.abilities().map(|(_, a)| data(a)).collect();
    for (_, ability) in card.abilities().filter(|(_, a)| !a.is_manual()) {
        assert!(
            written.contains(&data(ability)),
            "{}: {ability:?} is not in the hand-written file",
            printed.name
        );
    }
    // An ability is merged at most as many times as the hand-written face has it ("Cascade, cascade").
    let tally = |abilities: Vec<(usize, String)>| {
        let mut counts = std::collections::BTreeMap::<(usize, String), usize>::new();
        for key in abilities {
            *counts.entry(key).or_default() += 1;
        }
        counts
    };
    let merged_counts = tally(
        card.abilities()
            .filter(|(_, a)| !a.is_manual())
            .map(|(face, a)| (face, data(a)))
            .collect(),
    );
    let hand_counts = tally(
        by_hand
            .abilities()
            .map(|(face, a)| (face, data(a)))
            .collect(),
    );
    for (key, count) in &merged_counts {
        assert!(
            *count <= hand_counts.get(key).copied().unwrap_or(0),
            "{}: an ability twice",
            printed.name
        );
    }
    let whole = card.impl_status == ImplStatus::Full && merged.problems.is_empty();
    if whole {
        assert!(
            card.abilities().all(|(_, a)| !a.is_manual()),
            "{}: whole with a Manual ability",
            printed.name
        );
    }
    Some(whole)
}

#[rstest]
fn the_merge_of_the_compiler_and_the_rest_of_the_hand_written_file_is_the_hand_written_file(
    #[values(0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 14, 15)] part: usize,
) {
    let kept = Kept::of("merge", include_str!("proposal_merge.rs"));
    let (mut tried, mut whole) = (0, 0);
    for printed in crate::common::part(part) {
        let Some(by_hand) = Corpus::repo_library().card(&printed.oracle_id) else {
            continue;
        };
        let (rules, shown) = (json_of(by_hand), json_of(printed));
        let known = repo_known().found_in(&[&rules, &shown]);
        let merged = kept.verdict(&printed.name, &[&rules, &shown, &known], || {
            merged_whole(printed, by_hand)
        });
        tried += usize::from(merged.is_some());
        whole += usize::from(merged == Some(true));
    }
    eprintln!("{tried} merged, {whole} whole");
    assert!(tried >= 100, "only {tried} cards merged");
    assert!(
        whole >= 50,
        "only {whole} of {tried} merged cards are whole"
    );
}

mod refusal {
    //! Goal: a merged report is refused by name when it drops a clause the proposal covered or leaves an ability
    //! without a clause, and passes when it covers every clause once.
    use mtg_cards::proposal::{ClauseState, MergeRefusal, Report, Stray, refusal};
    use rstest::rstest;

    use super::*;

    const BOLT: &str = r#"{"faces":[{"abilities":[{"Spell":{"targets":[{"what":"AnyTarget"}],"effects":[{"DealDamage":{"to":{"Target":0},"amount":3}}]}}]}]}"#;

    fn same(_: &mut Report) {}

    fn lose(report: &mut Report) {
        report.clauses[0].state = ClauseState::Open;
    }

    fn manual(report: &mut Report) {
        report.clauses[0].state = ClauseState::Manual {
            reason: "by hand".into(),
        };
    }

    fn double(report: &mut Report) {
        report.strays.push(Stray {
            face: 0,
            ability: 1,
            construct: "Spell".into(),
        });
    }

    #[rstest]
    #[case::the_same_cover(same, None)]
    #[case::a_clause_lost(lose, Some("merge drops a clause"))]
    #[case::a_clause_left_to_the_table(manual, Some("merge drops a clause"))]
    #[case::an_ability_doubled(double, Some("merge doubles a clause"))]
    fn merges_are_judged_by_their_clauses(
        #[case] change: fn(&mut Report),
        #[case] refused: Option<&str>,
    ) {
        let library = Corpus::repo().library();
        let cards = printed();
        let names: BTreeSet<String> = cards.iter().map(|c| c.name.to_lowercase()).collect();
        let bolt = cards.iter().find(|c| c.name == "Lightning Bolt").unwrap();
        let proposal = check(BOLT, bolt, &library, &names, &Caps::everything());
        let mut merged = proposal.clone();
        change(&mut merged);
        let found: Option<MergeRefusal> = refusal(&proposal, &merged);
        assert_eq!(found.as_ref().map(MergeRefusal::word), refused);
        if let Some(found) = found {
            assert_ne!(found.named(), "");
        }
    }
}

mod shared_sentence {
    //! Goal: the second of two abilities read as one sentence (`static_pairs`) keeps that sentence in a merge, so the
    //! merge loses neither the ability nor the clause.
    use mtg_cards::proposal::refusal;
    use rstest::rstest;

    use super::*;

    #[rstest]
    #[case::arrest("Arrest")]
    #[case::aether_tunnel("Aether Tunnel")]
    fn the_second_ability_of_a_sentence_stays(#[case] name: &str) {
        let library = Corpus::repo().library();
        let cards = printed();
        let names: BTreeSet<String> = cards.iter().map(|c| c.name.to_lowercase()).collect();
        let printed = cards.iter().find(|c| c.name == name).unwrap();
        let by_hand = library.card(&printed.oracle_id).unwrap();
        let text = serde_json::to_string(by_hand).unwrap();
        let caps = Caps::everything();
        let proposal = check(&text, printed, &library, &names, &caps);
        let merged = merge(&proposal, printed, &library, &names, &caps).unwrap();
        assert_eq!(refusal(&proposal, &merged), None, "{name}");
        let card = merged.rules.unwrap();
        assert_eq!(card.faces[0].abilities.len(), 3, "{name}");
    }
}
