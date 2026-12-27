//! Goal: a rule names "that creature", "it", "its controller" or "that player" only where its event binds exactly that: a table over the kinds of trigger events, every rules file and every draft; the checker calls no rule proven that names the wrong side of its event, gives a card or a token its characteristics outside its own definition, returns a card nobody else is named for under its owner's control instead of yours, counts tokens as cards, counts "each other" beside the source where it is the changed one, lets a card be cast by a permission that does not work where it is cast from, or plays a Saga's chapter under another number or not at all.
#![allow(clippy::unwrap_used, clippy::expect_used)]

use std::collections::BTreeSet;

use rstest::rstest;
use serde_json::{Value, json};

use mtg_cards::ability::Ability;
use mtg_cards::card::Card;
use mtg_cards::load::Library;
use mtg_cards::proposal::{Verdict, check_exact};
use mtg_cards::support::Caps;
use mtg_cards::validate::misbound;

use crate::common;

/// Whether each of `Triggering`, `ControllerOf(Triggering)`, `TriggeringPlayer`, `Dealer` and `Against` stands for something
/// in a trigger on this event.
#[rstest]
#[case::enters(json!({"ZoneChange": {"what": [{"Type": "Creature"}], "to": "Battlefield"}}), [true, true, false, false])]
#[case::enters_itself(json!({"ZoneChange": {"what": ["This"], "to": "Battlefield"}}), [true, true, false, true])]
#[case::an_aura_enters(json!({"ZoneChange": {"what": [{"Subtype": "Aura"}], "to": "Battlefield"}}), [true, true, false, true])]
#[case::an_aura_leaves(json!({"ZoneChange": {"what": [{"Subtype": "Aura"}], "from": "Battlefield"}}), [true, true, false, false])]
#[case::attacks(json!({"Attacks": {"what": [{"Type": "Creature"}]}}), [true, true, false, true])]
#[case::blocks(json!({"Blocks": {"what": [{"Type": "Creature"}]}}), [true, true, true, true])]
#[case::damage_to_a_player(json!({"DealsDamage": {"source": [{"Type": "Creature"}], "to": "EachPlayer", "combat": true}}), [true, false, true, false])]
#[case::damage_to_a_named_one(json!({"DealsDamage": {"source": [{"Type": "Creature"}], "to": {"Bound": "?target0"}, "combat": true}}), [true, true, true, false])]
#[case::spell_cast(json!({"SpellCast": {"by": "Opponents"}}), [true, true, false, false])]
#[case::step(json!({"StepBegins": {"step": "Upkeep"}}), [true, false, false, false])]
fn a_trigger_names_what_its_event_binds(#[case] when: Value, #[case] bound: [bool; 4]) {
    let steps = [
        json!({"DealDamage": {"to": "Triggering", "amount": 1}}),
        json!({"LoseLife": {"who": {"ControllerOf": "Triggering"}, "amount": 1}}),
        json!({"LoseLife": {"who": {"ControllerOf": "Dealer"}, "amount": 1}}),
        json!({"DealDamage": {"to": "Against", "amount": 1}}),
    ];
    for (step, bound) in steps.into_iter().zip(bound) {
        let rule = json!({"Triggered": {"when": when, "effects": [step]}});
        let ability: Ability = serde_json::from_value(rule.clone()).unwrap();
        assert_eq!(
            misbound(&ability).is_empty(),
            bound,
            "{rule}: {:?}",
            misbound(&ability)
        );
    }
}

/// "For each other" of a change to many permanents counts beside the one that changes, not beside the source.
#[rstest]
#[case::the_source_alone("This", json!("Other"), true)]
#[case::beside_the_source(EACH, json!("Other"), false)]
#[case::beside_the_changed_one(EACH, json!({"Not": {"Is": "Affected"}}), true)]
#[case::all_of_them(EACH, json!({"Type": "Creature"}), true)]
fn rul6_each_other_counts_beside_the_changed_one(
    #[case] affected: &str,
    #[case] besides: Value,
    #[case] bound: bool,
) {
    let affected = match affected {
        EACH => json!({"Each": [{"Type": "Creature"}]}),
        one => json!(one),
    };
    let more = json!({"Count": [{"Type": "Creature"}, besides]});
    for (power, toughness) in [(&more, &json!(0)), (&json!(0), &more), (&more, &more)] {
        let rule = json!({"Static": {"affected": affected, "mods": [{"ModifyPT": {"power": power, "toughness": toughness}}]}});
        let ability: Ability = serde_json::from_value(rule.clone()).unwrap();
        assert_eq!(
            misbound(&ability).is_empty(),
            bound,
            "{rule}: {:?}",
            misbound(&ability)
        );
    }
}

/// The affected permanents are each creature.
const EACH: &str = "Each";

#[test]
fn every_rules_file_and_draft_names_what_its_events_bind() {
    let mut found = Vec::new();
    for dir in [
        common::cards_dir(),
        common::cards_dir().join("../../mtg-cli/drafts"),
    ] {
        for file in std::fs::read_dir(dir).unwrap() {
            let file = file.unwrap().path();
            if !file.is_file() {
                continue;
            }
            let card: Card =
                serde_json::from_str(&std::fs::read_to_string(&file).unwrap()).unwrap();
            for (_, ability) in card.abilities() {
                found.extend(
                    misbound(ability)
                        .iter()
                        .map(|fault| format!("{}: {fault}", card.name)),
                );
            }
        }
    }
    assert!(found.is_empty(), "{}", found.join("\n"));
}

/// The rules file of a card with each `from` in it written as `to`, which must be there.
fn verdict(name: &str, from: &str, to: &str) -> Verdict {
    let printed = common::printed()
        .into_iter()
        .find(|card| card.name == name)
        .unwrap();
    let library = common::Corpus::repo().library();
    let text = serde_json::to_string(library.card(&printed.oracle_id).unwrap()).unwrap();
    assert!(from.is_empty() || text.contains(from), "{name}: {text}");
    let text = if from.is_empty() {
        text
    } else {
        text.replace(from, to)
    };
    let names = BTreeSet::from([mtg_cards::load::slug(name)]);
    {
        let tokens = Library::from_sources(&common::token_sources()).unwrap();
        check_exact(&text, &printed, &tokens, &names, &Caps::everything()).verdict()
    }
}

/// A card returned by "you", nobody named, is under your control whoever owns it (CR 110.2a).
const UNDER_YOU: &str = r#"{"Battlefield":{"under":"You"}}"#;
const UNDER_ITS_OWNER: &str = r#"{"Battlefield":{}}"#;

const SECOND: &str = r#"{"Triggered":{"when":{"Chapter":{"number":2}}"#;
const THIRD: &str = r#"{"Triggered":{"when":{"Chapter":{"number":3}}"#;

#[rstest]
#[case::sphere_grid("Sphere Grid", r#""on":"Dealer""#, r#""on":"Triggering""#)]
#[case::edric(
    "Edric, Spymaster of Trest",
    r#""ControllerOf":"Dealer""#,
    r#""ControllerOf":"Triggering""#
)]
#[case::synapse_sliver(
    "Synapse Sliver",
    r#""ControllerOf":"Dealer""#,
    r#""ControllerOf":"Triggering""#
)]
#[case::burakos("Burakos, Party Leader", r#","defining":true"#, "")]
#[case::a_tokens_own_size("Hallowed Haunting", r#","defining":true"#, "")]
#[case::esper_terra("Terra, Magical Adept // Esper Terra", UNDER_YOU, UNDER_ITS_OWNER)]
#[case::the_grand_evolution("Vorinclex // The Grand Evolution", UNDER_YOU, UNDER_ITS_OWNER)]
#[case::the_great_synthesis("Jin-Gitaxias // The Great Synthesis", UNDER_YOU, UNDER_ITS_OWNER)]
#[case::the_true_scriptures("Sheoldred // The True Scriptures", UNDER_YOU, UNDER_ITS_OWNER)]
#[case::phoenix_warden_of_fire(
    "Joshua, Phoenix's Dominant // Phoenix, Warden of Fire",
    UNDER_YOU,
    UNDER_ITS_OWNER
)]
#[case::a_card_that_died("Reborn Hero", UNDER_YOU, UNDER_ITS_OWNER)]
#[case::heralds_horn(
    "Herald's Horn",
    r#","ChosenSubtype",{"ControlledBy":"You"}]"#,
    r#","ChosenSubtype"]"#
)]
#[case::flash_in_the_hand("Hungering Yeti", r#","from":"Hand""#, "")]
#[case::cast_from_the_graveyard("Quilled Greatwurm", r#"]}},"from":"Graveyard"}"#, r"]}}}")]
#[case::one_opponent_lacks(
    "Hagra Mauling // Hagra Broodpit",
    r#"{"Smallest":{"who":"Opponents","of":[{"Type":"Land"},{"Supertype":"Basic"},{"ControlledBy":"You"}]}}"#,
    r#"{"Count":[{"Type":"Land"},{"Supertype":"Basic"},{"ControlledBy":"Opponents"}]}"#
)]
#[case::a_token_is_no_card("The Gitrog Monster", r#",{"Not":"Token"}"#, "")]
#[case::chapter_too_late("History of Benalia", SECOND, THIRD)]
#[case::chapter_too_early("History of Benalia", THIRD, SECOND)]
fn a_card_is_proven_and_the_rule_that_names_another_thing_is_not(
    #[case] name: &str,
    #[case] from: &str,
    #[case] to: &str,
) {
    assert_eq!(verdict(name, "", ""), Verdict::Accepted, "{name}");
    assert_ne!(verdict(name, from, to), Verdict::Accepted, "{name}");
}
