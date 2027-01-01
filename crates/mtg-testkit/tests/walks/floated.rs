//! Goal: the offer of plays counts all the mana a hand can float: with every permanent of the pool that makes mana, on a
//! board with a land of each type and something to sacrifice, a player taps the lands, then uses the permanent's mana
//! abilities as often as it lets them, and a spell that costs what floats then is castable before anything is tapped
//! (CR 601.2g, 605.3a).

use std::sync::Arc;

use mtg_cards::CardDefinition;
use mtg_cards::value::CounterKind;
use mtg_core::card::CardType;
use mtg_core::ids::{ObjectId, PlayerId};
use mtg_engine::choose::{CardsChoice, NumberChoice};
use mtg_engine::decision::{Answer, DecisionKind, PriorityAction, PriorityOptions};
use mtg_engine::turn::Step;
use mtg_testkit::cards::{forest, giant, island, mountain, plains, swamp};
use mtg_testkit::{Driver, Scenario, ready};
use rstest::rstest;
use serde_json::Value;

use crate::accepted::FLOATED;
use crate::boards::{in_play, is_permanent, plain};
use crate::pool::{PARTS, part, report};

/// How often the abilities of the card are used at most.
const USES: usize = 6;

const SPELL: &str = "Plain Bill";

/// The kinds of counters a cost of the rules `value` removes.
fn kinds(value: &Value, out: &mut Vec<CounterKind>) {
    match value {
        Value::Object(fields) => {
            if let Some(kind) = fields
                .get("RemoveCounters")
                .and_then(|cost| cost.get("counter"))
            {
                out.extend(serde_json::from_value::<CounterKind>(kind.clone()));
            }
            fields.values().for_each(|field| kinds(field, out));
        }
        Value::Array(values) => values.iter().for_each(|value| kinds(value, out)),
        _ => {}
    }
}

/// The board: a land of each basic type, a creature, an artifact and `card` with four of the counters its costs remove,
/// and a spell of the generic cost `price` in the hand.
fn table(card: &Arc<CardDefinition>, price: u32) -> Option<Driver> {
    let bill = plain(SPELL, &format!("{{{price}}}"), &[CardType::Sorcery], &[]);
    let mut own = in_play(card);
    let mut held = Vec::new();
    kinds(&serde_json::to_value(&**card).ok()?, &mut held);
    held.dedup();
    own.counters.extend(held.into_iter().map(|kind| (kind, 4)));
    let energy = CounterKind::Other("energy".to_owned());
    Driver::from_scenario(
        Scenario::new(2)
            .seed(7)
            .hand(0, [Arc::new(bill)])
            .counters(0, energy, 10)
            .library(0, (0..9).map(|_| island()))
            .library(1, (0..9).map(|_| island()))
            .battlefield(
                0,
                [plains(), island(), swamp(), mountain(), forest()].map(ready),
            )
            .battlefield(
                0,
                [
                    ready(giant()),
                    ready(Arc::new(plain(
                        "Plain Cup",
                        "{4}",
                        &[CardType::Artifact],
                        &[],
                    ))),
                ],
            )
            .battlefield(0, [own])
            .at(5, 0, Step::Main1),
    )
    .ok()
}

fn holding(driver: &Driver) -> Option<&PriorityOptions> {
    match &driver.decision().ok()?.kind {
        DecisionKind::Priority(options) => Some(options),
        _ => None,
    }
}

/// The mana of seat 0 that any spell may spend.
fn floating(driver: &Driver) -> u32 {
    let pool = driver.state().player(PlayerId(0)).unwrap().mana();
    let locked = u32::try_from(pool.restricted().len()).unwrap();
    pool.total().saturating_sub(locked)
}

/// Answers what the cost of an ability asks, tapped permanents first; `false` when it asks something else.
fn give(driver: &mut Driver) -> bool {
    for _ in 0..4 {
        if holding(driver).is_some() {
            return true;
        }
        let Ok(decision) = driver.decision() else {
            return false;
        };
        let answer = match &decision.kind {
            DecisionKind::ChooseCards(options) => {
                let state = driver.state();
                let untapped = |id: &ObjectId| {
                    let object = state.object(*id).unwrap();
                    object.permanent().is_some_and(|held| !held.tapped())
                };
                let mut from = options.from.clone();
                from.sort_by_key(untapped);
                Answer::ChooseCards(CardsChoice(
                    from.into_iter().take(options.min as usize).collect(),
                ))
            }
            DecisionKind::ChooseNumber(options) => {
                Answer::ChooseNumber(NumberChoice::Number(options.max.unwrap_or(5).min(5)))
            }
            _ => return false,
        };
        if driver.answer(answer).is_err() {
            return false;
        }
    }
    false
}

/// The most mana that floats at once as the lands are tapped, then the abilities of `card` used, the one that makes the
/// most first.
fn floated(card: &Arc<CardDefinition>) -> Option<u32> {
    let mut driver = table(card, 1)?;
    let own = (driver.state().objects())
        .find(|object| object.permanent().is_some() && object.own_card().name == card.name)?
        .id();
    let mut most = 0;
    for own_turn in [false, true] {
        for _ in 0..USES {
            let source = holding(&driver).and_then(|options| {
                (options.mana_abilities.iter())
                    .filter(|option| (option.source.object == own) == own_turn)
                    .max_by_key(|option| option.amount())
                    .map(|option| option.source)
            });
            let Some(source) = source else { break };
            let action = PriorityAction::ActivateMana(source);
            if driver.answer(Answer::Priority(action)).is_err() || !give(&mut driver) {
                return Some(most);
            }
            most = most.max(floating(&driver));
        }
    }
    Some(most)
}

/// What is wrong with the offer beside `card`: nothing when it counts what a hand floats.
fn short(card: &Arc<CardDefinition>) -> Option<String> {
    let most = floated(card).filter(|most| *most > 5)?;
    let driver = table(card, most)?;
    let castable = holding(&driver)?.castable.iter().any(|id| {
        (driver.state().object(*id)).is_some_and(|object| object.own_card().name == SPELL)
    });
    (!castable).then(|| {
        format!(
            "{}\t{most} mana float and {{{most}}} is not offered",
            card.name
        )
    })
}

#[rstest]
fn what_floats_by_hand_is_counted(
    #[values(0, 1, 2, 3, 4, 5, 6, 7)] tens: usize,
    #[values(0, 1, 2, 3, 4, 5)] ones: usize,
) {
    let at = tens * 6 + ones;
    assert!(at < PARTS);
    let cards: Vec<_> = part(at)
        .into_iter()
        .filter(|card| is_permanent(card) && format!("{:?}", card.rules).contains("AddMana"))
        .collect();
    let found: Vec<String> = (cards.iter())
        .filter(|card| !(FLOATED.iter()).any(|(_, names)| names.contains(&&*card.name)))
        .filter_map(short)
        .collect();
    report("floated", at, cards.len(), &found);
}

/// The walk sees the mana it is about: beside a card with four counters, each spent for a mana, four uses float and are offered.
#[test]
fn a_hand_floats_more_than_the_lands_make() {
    let card = crate::pool::every_card()
        .iter()
        .find(|card| card.name == "Crystalline Crawler")
        .unwrap();
    assert_eq!(floated(card), Some(5 + 4));
    assert_eq!(short(card), None);
}
