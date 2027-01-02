//! Goal: every card beside two rules whose changes come to nothing together, and beside none:
//! a cost one dearer and one cheaper, creatures one larger and one smaller, replacements that leave the amount as it is,
//! and a permission given twice as against once. Whatever the card says, the two games go alike (CR 601.2f, 611.3, 613.4c,
//! 616.1).

use std::sync::Arc;

use mtg_cards::CardDefinition;
use mtg_core::card::CardType;
use mtg_engine::PresetPermanent;
use mtg_testkit::ready;
use rstest::rstest;

use crate::around::{held, says};
use crate::same::{Relation, Table, lands, made, walk};
use crate::twins::Twins;

/// An enchantment with each of the `rules`, which no card aims at or destroys.
fn neighbour(name: &str, rules: &[&str]) -> PresetPermanent {
    let mut whole = vec![r#"{"Keyword":"Shroud"},{"Keyword":"Indestructible"}"#];
    whole.extend(rules);
    ready(made(
        name,
        &[CardType::Enchantment],
        &format!("[{}]", whole.join(",")),
    ))
}

/// The game of `card` with the neighbours of `one`, and the same with those of `other`. What belongs together stands on
/// one permanent: a card that has its player sacrifice or exile one of their own takes both or none.
fn pair(
    card: &Arc<CardDefinition>,
    cast: bool,
    one: [&[&str]; 2],
    other: [&[&str]; 2],
) -> Option<Twins> {
    let table = |rules: [&[&str]; 2]| {
        let mut table = Table::with(2, card, cast);
        table.seats[0].field.extend(lands(2));
        for (name, rules) in ["Plain Neighbour", "Other Neighbour"].iter().zip(rules) {
            table.seats[0].field.push(neighbour(name, rules));
        }
        table.deal(0)
    };
    let mut twins = Twins::new(table(one)?, table(other)?, 0, held());
    twins.busy(&card.name);
    Some(twins)
}

/// A spell or ability that costs one more and one less costs what it costs: the increases are added before the reductions
/// (CR 601.2f).
fn evened(card: &Arc<CardDefinition>, cast: bool) -> Option<Twins> {
    let change = |change: &str| {
        format!(
            r#"{{"CostModifier":{{"applies_to":["Spell"],"change":"{change}","mana":"{{1}}"}}}},
                {{"CostModifier":{{"applies_to":[],"change":"{change}","mana":"{{1}}","activating":"Any"}}}}"#
        )
    };
    let (more, less) = (change("Increase"), change("Reduce"));
    pair(card, cast, [&[&more, &less], &[]], [&[], &[]])
}

/// Creatures that get +1/+1 and -1/-1 are as large as they are (CR 613.4c).
fn sized(card: &Arc<CardDefinition>, cast: bool) -> Option<Twins> {
    let change = |by: i32| {
        format!(
            r#"{{"Static":{{"affected":{{"Each":[{{"Type":"Creature"}}]}},"mods":[{{"ModifyPT":{{"power":{by},"toughness":{by}}}}}]}}}}"#
        )
    };
    let (up, down) = (change(1), change(-1));
    pair(card, cast, [&[&up, &down], &[]], [&[], &[]])
}

/// A replacement that makes the amount what it was changes nothing: tokens, counters, damage, life and mana come as often,
/// to the same and together (CR 614.6).
fn same_amount(card: &Arc<CardDefinition>, cast: bool) -> Option<Twins> {
    // Two replacements of one event are put in an order, which is a question more (CR 616.1).
    let orders = [
        "instead",
        "would",
        "prevent",
        "prevented",
        "twice",
        "enters with",
        "enter with",
        "as an additional",
        "additional",
        "shield",
        "absorb",
    ];
    if says(card, &orders) {
        return None;
    }
    let things = r#"{"Replacement":{"when":{"TokenCreation":{}},"by":{"Multiply":1}}},
        {"Replacement":{"when":{"CountersPut":{"on":{"Each":[]}}},"by":{"Multiply":1}}},
        {"Rule":{"rule":{"ManaProduced":{"what":[],"who":"You","change":{"Times":1}}}}}"#;
    let amounts = r#"{"Replacement":{"when":{"Damage":{}},"by":{"Multiply":1}}},
        {"Replacement":{"when":{"LifeGain":{}},"by":{"Multiply":1}}},
        {"Replacement":{"when":{"LifeLoss":{"who":"You"}},"by":{"LossTimes":1}}}"#;
    pair(card, cast, [&[things, amounts], &[]], [&[], &[]])
}

/// A permission its player has twice is the one they have once: nothing it opens is opened again, and what one of them
/// pays for the other need not (CR 601.3).
fn twice(card: &Arc<CardDefinition>, cast: bool) -> Option<Twins> {
    // The one who keeps or gives up one of the two permanents would rather give up the one without rules.
    let gives_up = [
        "sacrifice",
        "sacrifices",
        "sacrificed",
        "permanent you control",
        "permanents you control",
        "permanent you own",
        "permanents you own",
        "other permanents",
    ];
    if says(card, &gives_up) {
        return None;
    }
    let permissions = r#"{"Rule":{"rule":{"MayCast":{"flash":true}}}},
        {"Rule":{"rule":{"MayCast":{"what":[{"Type":"Land"}],"from":"Graveyard","play":true}}}},
        {"Rule":{"rule":{"NoMaxHandSize":"You"}}},
        {"Static":{"affected":{"Each":[{"Type":"Creature"},{"ControlledBy":"You"}]},"mods":[{"AddKeyword":"Vigilance"}]}}"#;
    let once: &[&str] = &[permissions];
    pair(card, cast, [once, once], [once, &[]])
}

#[rstest]
fn what_comes_to_nothing_changes_nothing(
    #[values("evened", "sized", "same_amount", "twice")] name: &str,
    #[values(0, 1, 2, 3, 4, 5, 6, 7)] tens: usize,
    #[values(0, 1, 2, 3, 4, 5)] ones: usize,
) {
    let relation: Relation = match name {
        "evened" => evened,
        "sized" => sized,
        "same_amount" => same_amount,
        _ => twice,
    };
    walk(name, tens * 6 + ones, relation);
}
