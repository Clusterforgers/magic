//! Goal: the words a table shows stop at a bounded amount of work, also for abilities whose wordings take minutes; the bound is the table's alone: a write that ran out leaves the next one whole, and the checker's own bound neither takes from it nor is moved by it.
use super::super::table_work::bounded;
use super::super::written_memo::{self, whole_count, written_count};
use super::*;

const CAGEMAIL: &str = r#"{"Static":{"affected":"Attached","mods":[{"ModifyPT":{"power":2,"toughness":2}},"CantAttack"]}}"#;

macro_rules! corpus_card {
    ($slug:literal) => {
        include_str!(concat!("../../../../cards/", $slug, ".json"))
    };
}

macro_rules! draft {
    ($slug:literal) => {
        include_str!(concat!("../../../../../mtg-cli/drafts/", $slug, ".json"))
    };
}

/// The abilities of a corpus card.
fn abilities_of(card: &str) -> Vec<Ability> {
    let card: serde_json::Value = serde_json::from_str(card).expect("a corpus card");
    card["faces"]
        .as_array()
        .into_iter()
        .flatten()
        .flat_map(|face| face["abilities"].as_array().cloned().unwrap_or_default())
        .map(|value| serde_json::from_value::<Ability>(value).expect("an ability"))
        .collect()
}

/// Cards whose wordings take from a minute to many without a bound: the table shows no words instead of waiting.
#[rstest]
#[case::spinal_embrace(corpus_card!("spinal_embrace"))]
#[case::doom_foretold(corpus_card!("doom_foretold"))]
#[case::eshki(corpus_card!("eshki_temurs_roar"))]
#[case::thief_of_sanity(corpus_card!("thief_of_sanity"))]
#[case::yasova(corpus_card!("yasova_dragonclaw"))]
#[case::kellan_the_kid(corpus_card!("kellan_the_kid"))]
#[case::saruman_of_many_colors(draft!("saruman_of_many_colors"))]
fn the_words_the_table_shows_stop_at_the_bound(#[case] card: &str) {
    for ability in abilities_of(card) {
        let before = whole_count() + written_count();
        let _ = crate::compile::rules_words(&ability);
        let writes = whole_count() + written_count() - before;
        assert!(writes <= 300, "{writes} writes: {ability:?}");
    }
}

/// The table's bound at each size leaves the next write whole, and either bound inside the other takes nothing from it.
#[rstest]
#[case::nothing_left(1, false)]
#[case::in_the_middle(3_000, false)]
#[case::enough(100_000, true)]
fn the_bound_of_the_table_is_its_own(#[case] most: usize, #[case] worded: bool) {
    let cagemail = ability(CAGEMAIL);
    let whole = written_variants(&cagemail);
    let shown = bounded(most, || written_variants(&cagemail));
    assert_eq!(shown, worded.then(|| whole.clone()));
    assert_eq!(written_variants(&cagemail), whole);
    let checked = written_memo::bounded(1_000_000, || written_variants(&cagemail));
    assert_eq!(checked.as_ref(), Some(&whole));
    let inside = bounded(1_000_000, || {
        written_memo::bounded(1, || written_variants(&cagemail))
    });
    assert_eq!(inside, Some(None));
}

/// A write that nobody waits for any more ends, and leaves nothing behind that changes a later write.
#[rstest]
#[case::a_wording(CAGEMAIL)]
#[case::a_keyword(
    r#"{"Static":{"affected":{"Each":[{"Type":"Creature"}]},"mods":[{"AddKeyword":"Flying"}]}}"#
)]
fn a_halted_write_leaves_the_next_one_whole(#[case] json: &str) {
    use mtg_core::halt::{Halt, caught, until};
    use std::sync::Arc;
    use std::sync::atomic::AtomicBool;

    let ability = ability(json);
    let whole = written_variants(&ability);
    let shown = crate::compile::rules_words(&ability);
    let given_up = || Halt::when(Arc::new(AtomicBool::new(true)));
    assert_eq!(
        caught(|| until(given_up(), || written_variants(&ability))),
        None
    );
    assert_eq!(
        caught(|| until(given_up(), || crate::compile::rules_words(&ability))),
        None
    );
    assert_eq!(written_variants(&ability), whole);
    assert_eq!(crate::compile::rules_words(&ability), shown);
}
