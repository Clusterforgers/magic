//! Goal: each printed Rulebreaker sentence lets a deck hold exactly the cards it names outside the commander's color identity (CR 903.5e): kinds by type, subtype and mana value, a changeling as every creature type, basic lands with each, one more color shared by all cards of a kind; a wording not known lets nothing in.
#![allow(clippy::unwrap_used)]

use mtg_cards::ce6_rulebreaker::{DeckCard, outside_identity, read_rulebreaker};
use mtg_core::color::{Color, ColorSet};
use rstest::rstest;

const ANGEL: &str = "A deck with this commander can have Angel cards of any color identity and any basic land cards.";
const BIG: &str = "A deck with this commander can have creature cards with mana value 7 or greater of any color identity and any basic land cards.";
const GEAR: &str = "A deck with this commander can have artifact creature and Equipment cards of any color identity and any basic land cards.";
const LAND: &str = "A deck with this commander can have any land cards.";
const ONE: &str = "If Tolabow, Loch Rascal is your commander, the color identity of instant and sorcery cards in your deck can include one color of your choice not in your commander's color identity, and your deck can have any basic land cards.";
const SIZE: &str = "A deck with this commander has no maximum deck size.";

/// A card of a white commander's deck: its type line, mana value and the letters of its color identity.
fn card(line: &str, mana_value: u32, colors: &str) -> DeckCard {
    let identity = colors.chars().fold(ColorSet::EMPTY, |all, letter| {
        all.with(match letter {
            'W' => Color::White,
            'U' => Color::Blue,
            'B' => Color::Black,
            'R' => Color::Red,
            _ => Color::Green,
        })
    });
    DeckCard {
        words: line.split(' ').map(str::to_owned).collect(),
        every_creature_type: line.contains("Shapeshifter"),
        mana_value,
        identity,
    }
}

#[rstest]
#[case::an_angel(ANGEL, "Creature Angel", 5, "R", true)]
#[case::a_changeling_angel(ANGEL, "Creature Shapeshifter", 2, "G", true)]
#[case::no_angel(ANGEL, "Creature Goblin", 1, "R", false)]
#[case::inside_anyway(ANGEL, "Creature Goblin", 1, "W", true)]
#[case::a_basic_land(ANGEL, "Basic Land Mountain", 0, "R", true)]
#[case::another_land(ANGEL, "Land Mountain", 0, "R", false)]
#[case::value_seven(BIG, "Creature Beast", 7, "G", true)]
#[case::value_six(BIG, "Creature Beast", 6, "G", false)]
#[case::seven_but_no_creature(BIG, "Sorcery", 7, "G", false)]
#[case::artifact_creature(GEAR, "Artifact Creature Golem", 3, "UB", true)]
#[case::equipment(GEAR, "Artifact Equipment", 3, "R", true)]
#[case::artifact_alone(GEAR, "Artifact", 3, "R", false)]
#[case::a_changeling_is_no_artifact(GEAR, "Creature Shapeshifter", 3, "U", false)]
#[case::any_land(LAND, "Land Mountain", 0, "RG", true)]
#[case::no_land(LAND, "Instant", 1, "R", false)]
#[case::an_instant(ONE, "Instant", 1, "R", true)]
#[case::two_colors_more(ONE, "Instant", 2, "RG", false)]
#[case::one_more_beside_its_own(ONE, "Sorcery", 2, "WR", true)]
#[case::no_spell_of_the_kind(ONE, "Creature Goblin", 1, "R", false)]
#[case::the_size_only(SIZE, "Instant", 1, "R", false)]
fn a_sentence_lets_in_what_it_names(
    #[case] sentence: &str,
    #[case] line: &str,
    #[case] mana_value: u32,
    #[case] colors: &str,
    #[case] fits: bool,
) {
    let rules = [read_rulebreaker(sentence).unwrap()];
    let white = ColorSet::EMPTY.with(Color::White);
    let outside = outside_identity(&rules, &[card(line, mana_value, colors)], white);
    assert_eq!(outside.is_empty(), fits);
}

#[test]
fn the_color_of_choice_is_one_for_the_whole_deck() {
    let rules = [read_rulebreaker(ONE).unwrap()];
    let white = ColorSet::EMPTY.with(Color::White);
    let deck = [
        card("Instant", 1, "R"),
        card("Sorcery", 1, "G"),
        card("Instant", 1, "RW"),
    ];
    assert_eq!(outside_identity(&rules, &deck, white), [1]);
}

#[rstest]
#[case::size(SIZE, true)]
#[case::kinds(ANGEL, false)]
fn only_one_sentence_lifts_the_size(#[case] sentence: &str, #[case] lifts: bool) {
    assert_eq!(read_rulebreaker(sentence).unwrap().no_maximum, lifts);
}

#[rstest]
#[case("A deck with this commander can have two commanders.")]
#[case("A deck with this commander can have cards with mana value 3.")]
#[case("Flying")]
fn another_wording_lets_nothing_in(#[case] sentence: &str) {
    assert_eq!(read_rulebreaker(sentence), None);
}
