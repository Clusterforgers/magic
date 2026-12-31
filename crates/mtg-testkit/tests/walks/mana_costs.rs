//! Goal: no mana ability chooses what its cost takes: every permanent of the pool whose mana ability sacrifices, taps, untaps, exiles, discards or returns something else pays for a spell by hand on a board with several things to take, and the player is asked which (CR 605.3a, 601.2h).

use std::collections::BTreeSet;
use std::sync::Arc;

use mtg_cards::CardDefinition;
use mtg_cards::ability::Ability;
use mtg_core::card::CardType;
use mtg_core::ids::ObjectId;
use mtg_engine::decision::{Answer, DecisionKind, PayChoice, PayOptions};
use mtg_engine::mana::{ManaOption, ManaSource, Payment};
use mtg_engine::turn::Step;
use mtg_testkit::cards::wastes;
use mtg_testkit::scenario::tapped;
use mtg_testkit::{Driver, Scenario, ready};
use rstest::rstest;
use serde_json::Value;

use crate::boards::{
    artifacts, cards_of_each_kind, creatures, in_play, is_permanent, plain, purse,
};
use crate::pool::{PARTS, part, report};

/// The parts of a cost that take one thing out of several.
const PICKS: [&str; 10] = [
    "Sacrifice",
    "TapPermanents",
    "UntapPermanents",
    "ExilePermanents",
    "ExileFromHand",
    "ExileFromGraveyard",
    "Discard",
    "Forage",
    "CollectEvidence",
    "RemoveCountersAmong",
];

const SPELL: &str = "Plain Bill";

/// How many mana abilities with such a part stand in the rules `value`.
fn picking(value: &Value) -> usize {
    match value {
        Value::Object(fields) => {
            let own = fields.get("cost").zip(fields.get("effects"));
            let picks = own.is_some_and(|(cost, effects)| {
                effects.to_string().contains("\"AddMana\"")
                    && cost.as_array().is_some_and(|parts| {
                        parts
                            .iter()
                            .filter_map(Value::as_object)
                            .any(|part| part.keys().any(|key| PICKS.contains(&key.as_str())))
                    })
            });
            usize::from(picks) + fields.values().map(picking).sum::<usize>()
        }
        Value::Array(values) => values.iter().map(picking).sum(),
        _ => 0,
    }
}

/// A board with several of everything a cost may take, `card` in play and a spell for {1} in the hand.
fn table(card: &Arc<CardDefinition>) -> Option<Driver> {
    let bill = Arc::new(plain(SPELL, "{1}", &[CardType::Instant], &[]));
    let filler = || (0..3).flat_map(|_| cards_of_each_kind());
    // Two of everything, so that what makes the same mana leaves a choice.
    let more = [
        ("Plain Loaf", "Food"),
        ("Plain Cake", "Food"),
        ("Plain Jewel", "Treasure"),
    ];
    let more = more
        .map(|(name, kind)| ready(Arc::new(plain(name, "{4}", &[CardType::Artifact], &[kind]))));
    // One of the legendary creature alone: two would ask which stays (CR 704.5j).
    let mut again = creatures();
    again.retain(|creature| creature.card.supertypes.is_empty());
    let mut mine = [creatures(), artifacts(), again, purse()].concat();
    mine.extend(more);
    let theirs = std::iter::repeat_n(tapped(wastes()), 2);
    Driver::from_scenario(
        Scenario::new(2)
            .seed(7)
            .hand(0, std::iter::once(bill).chain(cards_of_each_kind()))
            .library(0, filler())
            .library(1, filler())
            .graveyard(0, filler())
            .battlefield(0, mine)
            .battlefield(0, [ready(Arc::clone(&in_play(card).card))])
            .battlefield(1, creatures())
            .battlefield(1, theirs)
            .at(6, 0, Step::Main1),
    )
    .ok()
}

/// The payment of the spell on a new board, and the permanent of `card`.
fn paying(card: &Arc<CardDefinition>) -> Option<(Driver, PayOptions, ObjectId)> {
    let mut driver = table(card)?;
    driver.begin_cast(SPELL).ok()?;
    let options = driver.pay_options().ok()?.clone();
    let own = (driver.state().objects())
        .find(|object| object.permanent().is_some() && object.card().name == card.name)?
        .id();
    Some((driver, options, own))
}

/// Whether a part of `option` can take one thing or another: more than it needs are there, in the way itself or in one of
/// the same permanent that makes the same mana (a way for each land of Squandered Resources).
fn chooses(options: &PayOptions, option: &ManaOption) -> bool {
    // A forage lists one way it can be paid; the cards of the graveyard are always the other here.
    option.takes.iter().enumerate().any(|(at, take)| {
        let there: BTreeSet<ObjectId> = (options.sources.iter())
            .filter(|way| way.source.object == option.source.object && way.made() == option.made())
            .filter_map(|way| way.takes.get(at))
            .flat_map(|take| take.from.iter().copied())
            .collect();
        there.len() > usize::try_from(take.count).unwrap() || take.exile && take.count == 3
    })
}

/// Whether the player is asked what to take when `answer` pays.
fn asks(mut driver: Driver, answer: Answer) -> bool {
    driver.answer(answer).is_ok()
        && driver.engine().decision().is_some_and(|decision| {
            matches!(
                decision.kind,
                DecisionKind::ChooseCards(_)
                    | DecisionKind::Discard(_)
                    | DecisionKind::RemoveCounters(_)
            )
        })
}

/// What `card` takes without a question, `None` when the board offers none of its abilities for the payment.
fn walked(card: &Arc<CardDefinition>) -> Option<Vec<String>> {
    let (_, options, own) = paying(card)?;
    let lands: Vec<ManaSource> = (options.sources.iter())
        .filter(|option| option.takes.is_empty() && option.source.object != own)
        .map(|option| option.source)
        .take(3)
        .collect();
    let taken: Vec<&ManaOption> = (options.sources.iter())
        .filter(|option| option.source.object == own && chooses(&options, option))
        .collect();
    let mut found = Vec::new();
    let mut tried = 0;
    for option in taken {
        tried += 1;
        // Mana of its own cost comes from the lands.
        let asked = [0, lands.len()].into_iter().any(|with| {
            let taps = std::iter::once(option.source)
                .chain(lands[..with].iter().copied())
                .collect();
            let payment = Payment {
                taps,
                ..Payment::default()
            };
            paying(card).is_some_and(|(driver, ..)| {
                asks(driver, Answer::PayMana(PayChoice::Manual(payment)))
            })
        });
        if !asked {
            found.push(format!("{}\tits source {tried} takes unasked", card.name));
        }
    }
    for ability in options.announced.iter().filter(|a| a.object == own) {
        tried += 1;
        let asked = paying(card).is_some_and(|(driver, ..)| {
            asks(driver, Answer::PayMana(PayChoice::Activate(*ability)))
        });
        if !asked {
            found.push(format!("{}\tactivated, it takes unasked", card.name));
        }
    }
    (tried > 0).then_some(found)
}

/// The mana abilities of a card that take something, as its rules write them.
fn written(card: &CardDefinition) -> usize {
    serde_json::to_value(card).map_or(0, |value| picking(&value))
}

#[rstest]
fn every_mana_ability_asks_what_it_takes(
    #[values(0, 1, 2, 3, 4, 5, 6, 7)] tens: usize,
    #[values(0, 1, 2, 3, 4, 5)] ones: usize,
) {
    let at = tens * 6 + ones;
    assert!(at < PARTS);
    let cards: Vec<_> = part(at)
        .into_iter()
        .filter(|card| is_permanent(card) && written(card) > 0)
        .collect();
    let mut found = Vec::new();
    for card in &cards {
        match walked(card) {
            Some(wrong) => found.extend(wrong),
            None => println!("{}\tleaves no choice on this board", card.name),
        }
    }
    println!("part {at}: {} cards", cards.len());
    report("mana_costs", at, cards.len(), &found);
}

/// The walk sees what it is made for.
#[rstest]
#[case::several_creatures(r#"{"Sacrifice":{"filter":[{"Type":"Creature"}]}}"#, true)]
#[case::a_card_of_the_hand(r#"{"ExileFromHand":{"filter":[]}}"#, true)]
#[case::a_forage(r#""Forage""#, true)]
#[case::the_only_one_of_its_kind(r#"{"Sacrifice":{"filter":[{"Type":"Planeswalker"}]}}"#, false)]
fn a_cost_with_a_choice_is_asked(#[case] cost: &str, #[case] choice: bool) {
    let rules = format!(
        r#"{{"Activated":{{"cost":[{cost}],"effects":[{{"AddMana":{{"mana":{{"Fixed":["Red"]}}}}}}]}}}}"#
    );
    let card = plain("Plain Kiln", "{2}", &[CardType::Artifact], &[]);
    let card = Arc::new(card.with_rules(serde_json::from_str::<Ability>(&rules).unwrap()));
    let expected = choice.then(Vec::<String>::new);
    assert_eq!(walked(&card), expected);
}
