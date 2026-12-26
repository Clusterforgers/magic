//! Goal: a card that reads back through the parts that say a static ability, a keyword, another cost, an entry with
//! counters, a mode with a price or a share of the whole no longer does once its rules differ in a player, an object, a
//! zone, a number, a time or one word.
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
#[case::more_than_one_mode_is_tiered(
    "Final Showdown",
    r#""mode_costs":["{1}","{1}","{3}{W}{W}"]"#,
    r#""mode_costs":["{1}","{3}{W}{W}","{1}"]"#
)]
#[case::fewer_than_all_modes("Rush of Dread", r#""max":3"#, r#""max":2"#)]
#[case::no_mode_chosen("Smuggler's Surprise", r#""min":1"#, r#""min":0"#)]
#[case::a_mode_costs_less("One Last Job", r#""{2}""#, r#""{1}""#)]
#[case::a_tier_by_another_name(
    "Cloud's Limit Break",
    r#""label":"Blade Beam""#,
    r#""label":"Blade beam""#
)]
#[case::a_tier_for_more("Cloud's Limit Break", r#""{0}""#, r#""{2}""#)]
#[case::any_opponent_or_you("Balor", r#"{"Players":"Opponents"}"#, r#"{"Players":"EachPlayer"}"#)]
#[case::modes_at_one_player(
    "Vindictive Lich",
    r#""different_players":true"#,
    r#""different_players":false"#
)]
#[case::one_mode_at_least("Vindictive Lich", r#""min":1"#, r#""min":0"#)]
#[case::another_way_to_cast(
    "Baleful Mastery",
    r#"{"CastWith":"Alternative"}"#,
    r#"{"CastWith":"Prowl"}"#
)]
#[case::another_cost_paid("Devastating Mastery", r#""{2}{W}{W}""#, r#""{2}{W}""#)]
#[case::from_your_hand_too("Breathless Knight", r#""from":"Graveyard""#, r#""from":"Hand""#)]
#[case::any_countered_spell("Remand", r#"{"MoveTo":"Hand"}"#, r#"{"MoveTo":"Exile"}"#)]
#[case::another_base_power(
    "Duskana, the Rage Mother",
    r#""stat":"BasePower","to":2"#,
    r#""stat":"BasePower","to":3"#
)]
#[case::its_power_now("Bess, Soul Nourisher", r#""stat":"BasePower""#, r#""stat":"Power""#)]
#[case::at_most_that_power("Bess, Soul Nourisher", r#""op":"Eq""#, r#""op":"Le""#)]
#[case::another_aura("The Rani", r#""name":"Mark of the Rani""#, r#""name":"Mark""#)]
#[case::an_aura_of_another_color(
    "Scriv, the Obligator",
    r#""colors":["White"]"#,
    r#""colors":["Black"]"#
)]
#[case::attacking_you(
    "Scriv, the Obligator",
    r#"{"AttackingPlayer":"Opponents"}"#,
    r#"{"AttackingPlayer":"You"}"#
)]
#[case::the_first_choice_second("Great Intelligence's Plan", r#""count":3"#, r#""count":2"#)]
#[case::another_player_faces_it(
    "Great Intelligence's Plan",
    r#""VillainousChoice":{"first":[{"Discard":{"count":3,"who":{"Target":0}}}]"#,
    r#""VillainousChoice":{"first":[{"Discard":{"count":3}}]"#
)]
#[case::a_choice_of_your_own(
    "Hunted by The Family",
    r#"{"ControllerOf":{"Bound":"it"}}"#,
    r#""You""#
)]
#[case::two_of_a_counter(
    "Perennation",
    r#"{"Other":"hexproof"},1"#,
    r#"{"Other":"hexproof"},2"#
)]
#[case::your_graveyard_alone(
    "Slime Against Humanity",
    r#"{"AnyOf":[{"In":"Graveyard"},{"In":"Exile"}]}"#,
    r#"{"In":"Graveyard"}"#
)]
#[case::three_plus("Slime Against Humanity", r#"},2]"#, r#"},3]"#)]
#[case::tapped_or_not(
    "Plargg, Dean of Chaos // Augusta, Dean of Order",
    r#""min":0"#,
    r#""min":1"#
)]
#[case::noncombat_damage_too("Great Train Heist", r#""combat":true"#, r#""combat":false"#)]
#[case::damage_to_you("Great Train Heist", r#""to":{"Target":0}"#, r#""to":"You""#)]
#[case::total_power("Command the Dreadhorde", r#""stat":"ManaValue""#, r#""stat":"Power""#)]
#[case::at_most_four("Super-Soldier Serum", r#""max":null"#, r#""max":4"#)]
#[case::a_quarter("Pox Plague", r#""up":false"#, r#""up":true"#)]
#[case::only_your_opponents("Fraying Omnipotence", r#""EachPlayer""#, r#""Opponents""#)]
#[case::one_card_named_so("Sphinx's Approach", r#""count":4"#, r#""count":3"#)]
#[case::a_deck_as_any_other(
    "Dragon's Approach",
    r#""rule":"AnyNumberInDeck""#,
    r#""rule":"CanBeCommander""#
)]
#[case::tapped("Echoing Return", r#""to":"Hand""#, r#""to":{"Battlefield":{}}"#)]
#[case::your_opponents_hands("Step Between Worlds", r#""count":7"#, r#""count":6"#)]
#[case::only_the_hand(
    "Turtles in Time",
    r#"{"AnyOf":[{"In":"Hand"},{"In":"Graveyard"}]}"#,
    r#"{"In":"Hand"}"#
)]
#[case::tapped_treasure("Vraska, the Silencer", r#""tapped":true,"#, r#""#)]
#[case::not_yours(
    "Vraska, the Silencer",
    r#"{"ControlledBy":"Opponents"}"#,
    r#"{"ControlledBy":"You"}"#
)]
#[case::another_artifact("Minimus Containment", r#"["Treasure"]"#, r#"["Food"]"#)]
#[case::an_excess_to_you(
    "Ravenous Tyrannosaurus",
    r#""excess":{"to":{"ControllerOf":{"Target":0}}}"#,
    r#""excess":{"to":"You"}"#
)]
#[case::damage_as_tough("Living Inferno", r#""stat":"Power""#, r#""stat":"Toughness""#)]
#[case::chosen_before(
    "Rejoin the Fight",
    r#",{"Not":{"Is":{"Remembered":{"on":"This","slot":"chosen"}}}}"#,
    r#""#
)]
#[case::evoke_for_less("Ashling, the Limitless", r#"{"Evoke":"{4}"}"#, r#"{"Evoke":"{3}"}"#)]
#[case::from_anywhere("Ashling, the Limitless", r#",{"In":"Hand"}"#, r#""#)]
#[case::the_third_time("Victor, Valgavoth's Seneschal", r#""right":3"#, r#""right":4"#)]
#[case::paying_two_life("Festival of Embers", r#"{"PayLife":1}"#, r#"{"PayLife":2}"#)]
#[case::the_whole_hand("Lord Xander, the Collector", r#""up":false"#, r#""up":true"#)]
#[case::another_twin("Stangg", r#""power":3"#, r#""power":4"#)]
#[case::a_revealed_creature(
    "Reality Scramble",
    r#"{"SharesType":{"Target":0}}"#,
    r#"{"SharesColor":{"Target":0}}"#
)]
#[case::one_more_saga_counter(
    "Chong and Lily, Nomads",
    r#"{"Subtype":"Bard"}"#,
    r#"{"Subtype":"Saga"}"#
)]
#[case::each_player_not_opponent("Mind Grind", r#""over":"Opponents""#, r#""over":"EachPlayer""#)]
#[case::at_least_none("Mind Grind", r#""XAtLeast":1"#, r#""XAtLeast":2"#)]
#[case::your_turn_or_not("Prized Amalgam", r#""tapped":true"#, r#""tapped":false"#)]
#[case::up_to_one_land("Secret Salvage", r#""max":null"#, r#""max":3"#)]
#[case::creatures_only(
    "Gideon's Sacrifice",
    r#"{"Each":[{"ControlledBy":"You"}]}"#,
    r#"{"Each":[{"Type":"Creature"},{"ControlledBy":"You"}]}"#
)]
#[case::for_good(
    "Gideon's Sacrifice",
    r#""duration":"UntilEndOfTurn""#,
    r#""duration":"UntilYourNextTurn""#
)]
#[case::not_to_you("Heroic Sacrifice", r#""to":"You""#, r#""to":"Opponents""#)]
#[case::two_targets("Heroic Sacrifice", r#""max":1,"min":0"#, r#""max":2,"min":0"#)]
#[case::its_own_counters("Heroic Sacrifice", r#""of":"Triggering""#, r#""of":"This""#)]
#[case::in_a_random_order(
    "Munda, Ambush Leader",
    r#""order":"Chosen","place":"Bottom""#,
    r#""order":"Random","place":"Bottom""#
)]
#[case::the_kept_ones(
    "Munda, Ambush Leader",
    r#"{"Not":{"Is":{"Bound":"kept2"}}}"#,
    r#"{"Is":{"Bound":"kept2"}}"#
)]
#[case::in_any_order("Nael, Avizoa Aeronaut", r#""order":"Random""#, r#""order":"Chosen""#)]
#[case::paid_for("Living Lore", r#""free":true,"#, r#""#)]
#[case::another_type(
    "Swindler's Scheme",
    r#"{"SharesType":"Triggering"}"#,
    r#"{"SharesColor":"Triggering"}"#
)]
#[case::you_cast_it("Swindler's Scheme", r#","who":"Triggering""#, r#""#)]
#[case::you_cast_it_free("Allure of the Unknown", r#","who":{"Bound":"opp"}"#, r#""#)]
#[case::mana_value_three(
    "Discover the Impossible",
    r#""op":"Le","stat":"ManaValue","to":2"#,
    r#""op":"Le","stat":"ManaValue","to":3"#
)]
#[case::a_sorcery(
    "Discover the Impossible",
    r#"{"Type":"Instant"}"#,
    r#"{"Type":"Sorcery"}"#
)]
#[case::to_the_graveyard("Discover the Impossible", r#""to":"Hand""#, r#""to":"Graveyard""#)]
#[case::every_time("Raul, Trouble Shooter", r#""once":true,"#, r#""#)]
#[case::ever_milled("Raul, Trouble Shooter", r#","MilledThisTurn""#, r#""#)]
#[case::from_the_hand(
    "Kagha, Shadow Archdruid",
    r#"{"ArrivedFrom":"Library"}"#,
    r#"{"ArrivedFrom":"Hand"}"#
)]
#[case::no_lands("Kagha, Shadow Archdruid", r#""play":true,"#, r#""#)]
#[case::any_turn(
    "Kagha, Shadow Archdruid",
    r#""once":true"#,
    r#""any_turn":true,"once":true"#
)]
#[case::not_shown("Rites of Spring", r#""reveal":true"#, r#""reveal":false"#)]
#[case::one_more(
    "Rites of Spring",
    r#""max":{"Bound":"discarded~moved"}"#,
    r#""max":{"Sum":[{"Bound":"discarded~moved"},1]}"#
)]
#[case::any_land("Rites of Spring", r#",{"Supertype":"Basic"}"#, r#""#)]
#[case::under_its_owner("Nomad Mythmaker", r#","under":"You""#, r#""#)]
#[case::any_host("Nomad Mythmaker", r#"{"ControlledBy":"You"},"#, r#""#)]
#[case::only_the_first_card("Lonis, Cryptozoologist", r#""order":"Random""#, r#""order":"Chosen""#)]
#[case::the_card_taken(
    "Lonis, Cryptozoologist",
    r#""what":{"Each":[{"Is":{"Bound":"top"}}"#,
    r#""what":{"Each":[{"Is":{"Bound":"card2"}}"#
)]
#[case::the_wrong_players_walker(
    "Curse of the Pierced Heart",
    r#"{"ControlledBy":"Triggering"}"#,
    r#"{"ControlledBy":"You"}"#
)]
#[case::two_to_the_walker(
    "Curse of the Pierced Heart",
    r#""DealDamage":{"amount":1,"to":{"Bound":"card"}}"#,
    r#""DealDamage":{"amount":2,"to":{"Bound":"card"}}"#
)]
#[case::must_be_a_walker(
    "Curse of the Pierced Heart",
    r#""max":1,"min":0"#,
    r#""max":1,"min":1"#
)]
#[case::creatures_that_entered(
    "Emergent Sequence",
    r#""filter":[{"Type":"Land"},{"ControlledBy":"You"}]"#,
    r#""filter":[{"Type":"Creature"},{"ControlledBy":"You"}]"#
)]
#[case::anyones_lands(
    "Emergent Sequence",
    r#""filter":[{"Type":"Land"},{"ControlledBy":"You"}]"#,
    r#""filter":[{"Type":"Land"}]"#
)]
#[case::untapped(
    "Emergent Sequence",
    r#"{"Battlefield":{"tapped":true}}"#,
    r#"{"Battlefield":{}}"#
)]
#[case::two_of_each("Doubling Chant", r#""max":1,"min":0"#, r#""max":2,"min":0"#)]
#[case::must_find("Doubling Chant", r#""max":1,"min":0"#, r#""max":1,"min":1"#)]
#[case::only_the_last("Doubling Chant", r#"{"Bind":{"adds":true,"#, r#"{"Bind":{"#)]
#[case::no_shuffle("Doubling Chant", r#",{"Shuffle":{}}"#, r#""#)]
#[case::untapped_too(
    "Clarion Ultimatum",
    r#"{"Battlefield":{"tapped":true}}"#,
    r#"{"Battlefield":{}}"#
)]
#[case::four_chosen("Clarion Ultimatum", r#""max":5,"min":5"#, r#""max":4,"min":4"#)]
#[case::into_the_hand("Clarion Ultimatum", r#"{"Battlefield":{"tapped":true}}"#, r#""Hand""#)]
#[case::you_gain("Genju of the Fields", r#","who":{"ControllerOf":"This"}"#, r#""#)]
#[case::no_land_any_more(
    "Rampaging Growth",
    r#"{"AddType":"Creature"}"#,
    r#"{"SetTypes":["Creature"]}"#
)]
#[case::for_good_growth(
    "Rampaging Growth",
    r#""duration":"UntilEndOfTurn""#,
    r#""duration":"Forever""#
)]
#[case::until_the_end_of_turn(
    "Nissa, Worldwaker",
    r#""duration":"Forever""#,
    r#""duration":"UntilEndOfTurn""#
)]
#[case::no_trample("Nissa, Worldwaker", r#",{"AddKeyword":"Trample"}"#, r#""#)]
fn a_near_miss_does_not_read_back(#[case] name: &str, #[case] from: &str, #[case] to: &str) {
    let rules = rules(name);
    assert_eq!(verdict(name, &rules), Verdict::Accepted, "{name}");
    assert!(rules.contains(from), "{name} holds {from}: {rules}");
    let altered = rules.replacen(from, to, 1);
    assert_ne!(verdict(name, &altered), Verdict::Accepted, "{name}: {to}");
}
