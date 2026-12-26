//! Goal: a card that reads back through the shared parts of `czc_words.txt` no longer does once its rules differ in a
//! player, an object, a zone, a number, a time, an order or one word.
#![allow(clippy::unwrap_used)]

use std::collections::BTreeSet;
use std::sync::LazyLock;

use mtg_cards::Caps;
use mtg_cards::load::{Library, slug};
use mtg_cards::proposal::{Verdict, check};
use mtg_cards::support::PrintedCard;
use rstest::rstest;
use serde_json::Value;

use crate::common;

/// What every case reads: the printed cards, the names they have and the tokens.
static CORPUS: LazyLock<(Vec<PrintedCard>, BTreeSet<String>, Library)> = LazyLock::new(|| {
    let cards = common::printed();
    let names = cards
        .iter()
        .flat_map(|card| std::iter::once(&card.name).chain(card.faces.iter().map(|f| &f.name)))
        .map(|name| name.to_lowercase())
        .collect();
    let tokens = Library::from_sources(&common::token_sources()).unwrap();
    (cards, names, tokens)
});

/// The rules of a corpus card, compact.
fn rules(name: &str) -> String {
    let path = common::cards_dir().join(format!("{}.json", slug(name)));
    let value: Value = serde_json::from_str(&std::fs::read_to_string(path).unwrap()).unwrap();
    value.to_string()
}

/// What the checker says of these rules under the printed text of that card.
fn verdict(name: &str, rules: &str) -> Verdict {
    let (cards, names, tokens) = &*CORPUS;
    let card = cards.iter().find(|card| card.name == name);
    let card = card.unwrap_or_else(|| panic!("the corpus has {name}"));
    check(rules, card, tokens, names, &Caps::everything()).verdict()
}

#[rstest]
#[case::your_creatures_only("Vigor", r#""Other""#, r#""Token""#)]
#[case::another_counter("Vigor", r#""+1/+1""#, r#""-1/-1""#)]
#[case::one_card_only("Immortal Coil", r#""min":"Triggering""#, r#""min":1"#)]
#[case::from_your_hand("Immortal Coil", r#"{"In":"Graveyard"}"#, r#"{"In":"Hand"}"#)]
#[case::an_opponent("Sulfuric Vortex", r#""EachPlayer""#, r#""Opponents""#)]
#[case::from_your_library(
    "Samurai of the Pale Curtain",
    r#""from":"Battlefield""#,
    r#""from":"Library""#
)]
#[case::to_a_hand("Samurai of the Pale Curtain", r#""to":"Graveyard""#, r#""to":"Hand""#)]
#[case::a_creature(
    "Samurai of the Pale Curtain",
    r#""what":[]"#,
    r#""what":[{"Type":"Creature"}]"#
)]
#[case::spells_too("Shanna, Sisay's Legacy", r#",{"Not":"Spell"}"#, "")]
#[case::your_own("Shanna, Sisay's Legacy", r#""Opponents""#, r#""You""#)]
#[case::twice(
    "Ojer Taq, Deepest Foundation // Temple of Civilization",
    r#""Multiply":3"#,
    r#""Multiply":2"#
)]
#[case::from_the_battlefield(
    "Banon, the Returners' Leader",
    r#"{"Not":{"ArrivedFrom":"Battlefield"}}"#,
    r#"{"ArrivedFrom":"Battlefield"}"#
)]
#[case::no_matter_when("Banon, the Returners' Leader", r#""ArrivedThisTurn","#, "")]
#[case::another_name(
    "Grolnok, the Omnivore",
    r#"{"HasCounter":{"Other":"croak"}}"#,
    r#"{"HasCounter":{"Other":"fuse"}}"#
)]
#[case::no_lands("Grolnok, the Omnivore", r#""play":true"#, r#""play":false"#)]
#[case::attackers_only(
    "Spore Cloud",
    r#"["Attacking","Blocking"]"#,
    r#"["Attacking","Tapped"]"#
)]
#[case::this_turn_only("Spore Cloud", r#""NextUntapStep""#, r#""UntilEndOfTurn""#)]
#[case::twice_as_much("Stench of Evil", r#""cost":"{2}""#, r#""cost":"{3}""#)]
#[case::it_can_regenerate("Murderous Spoils", r#""regenerate":false,"#, "")]
#[case::auras("Murderous Spoils", r#""Equipment""#, r#""Aura""#)]
#[case::two_of_them("Locke, Treasure Hunter", r#""limit":1"#, r#""limit":2"#)]
#[case::you_mill("Locke, Treasure Hunter", r#""EachPlayer""#, r#""You""#)]
#[case::face_down_unseen("Jacob Hauken, Inspector // Hauken's Insight", r#""held":true,"#, "")]
#[case::three_times("Collective Inferno", r#""Multiply":2"#, r#""Multiply":3"#)]
#[case::any_player("Collective Inferno", r#",{"ControlledBy":"You"}"#, "")]
#[case::plus_two(
    "An-Havva Inn",
    r#"{"Color":"Green"}]},1]"#,
    r#"{"Color":"Green"}]},2]"#
)]
#[case::mana_abilities_too(
    "Zirda, the Dawnwaker",
    r#""activating":"Any""#,
    r#""activating":"Every""#
)]
#[case::rounded_up("Curse of the Cabal", r#""up":false"#, r#""up":true"#)]
#[case::one_step_more("Skull Rend", r#","random":true"#, "")]
#[case::a_life_total("Worldfire", r#"{"SetLife":{"amount":1"#, r#"{"SetLife":{"amount":2"#)]
#[case::another_vote("Capital Punishment", r#"{"Bound":"taxes"}"#, r#"{"Bound":"death"}"#)]
#[case::another_player("New Frontiers", r#""EachPlayer""#, r#""Opponents""#)]
#[case::untapped("New Frontiers", r#"{"tapped":true}"#, "{}")]
#[case::shown("Noble Benefactor", r#""filter":[]"#, r#""filter":[],"reveal":true"#)]
#[case::onto_the_battlefield("Noble Benefactor", r#""to":"Hand""#, r#""to":"Graveyard""#)]
#[case::for_a_cost("Sins of the Past", r#""free":true,"#, "")]
#[case::another_time(
    "Sins of the Past",
    r#""UntilEndOfTurn","rule""#,
    r#""Forever","rule""#
)]
#[case::to_a_library("Sins of the Past", r#""to":"Graveyard""#, r#""to":"Library""#)]
#[case::by_you(
    "Vines of Vastwood",
    r#"{"ControlledBy":"Opponents"}"#,
    r#"{"ControlledBy":"You"}"#
)]
#[case::a_choice_again("Shrouded Lore", r#""ask":"You""#, r#""ask":"Opponents""#)]
#[case::the_first_choice("Shrouded Lore", r#"{"Forget":{"slot":"last"}},"#, "")]
#[case::all_attached(
    "Strip Bare",
    r#"{"AnyOf":[{"Subtype":"Aura"},{"Subtype":"Equipment"}]},"#,
    ""
)]
fn a_near_miss_does_not_read_back(#[case] name: &str, #[case] from: &str, #[case] to: &str) {
    let rules = rules(name);
    assert_eq!(verdict(name, &rules), Verdict::Accepted, "{name}");
    assert!(rules.contains(from), "{name} holds {from}: {rules}");
    let altered = rules.replacen(from, to, 1);
    assert_ne!(verdict(name, &altered), Verdict::Accepted, "{name}: {to}");
}

/// Two steps of a spell change places.
#[rstest]
#[case::counted_first("Subdue", 0, 1)]
#[case::untapped_first("Besmirch", 1, 2)]
#[case::goaded_first("Besmirch", 2, 3)]
#[case::hands_first("Decree of Annihilation", 1, 2)]
#[case::discarded_first("Skull Rend", 0, 1)]
fn another_order_does_not_read_back(#[case] name: &str, #[case] a: usize, #[case] b: usize) {
    let mut card: Value = serde_json::from_str(&rules(name)).unwrap();
    let steps = card
        .pointer_mut("/faces/0/abilities/0/Spell/effects")
        .unwrap();
    steps.as_array_mut().unwrap().swap(a, b);
    assert_ne!(
        verdict(name, &card.to_string()),
        Verdict::Accepted,
        "{name}"
    );
}
