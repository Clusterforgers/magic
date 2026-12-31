//! Goal: no ward goes unasked: every permanent the pool gives ward (its own, or what a card gives the others) is aimed at by an opponent's spell and by an opponent's ability; the opponent is asked for the ward's cost, a refusal counters what aimed and leaves the permanent, a payment lets it through, and an opponent who has everything can pay (CR 702.21a).

use std::collections::BTreeSet;
use std::sync::Arc;

use mtg_cards::CardDefinition;
use mtg_cards::ability::Ability;
use mtg_cards::keyword::Keyword;
use mtg_cards::value::CounterKind;
use mtg_core::card::CardType;
use mtg_core::ids::{ObjectId, PlayerId};
use mtg_engine::characteristics::controller_of;
use mtg_engine::choose::{OptionChoice, Target, YesNoChoice};
use mtg_engine::decision::{Answer, DecisionKind, PayChoice, PriorityAction};
use mtg_engine::keywords::keywords_of;
use mtg_engine::turn::Step;
use mtg_engine::zones::Zone;
use mtg_testkit::scenario::attached_to;
use mtg_testkit::{Driver, RandomBot, Scenario, ready};
use rstest::rstest;
use serde_json::{Value, json};

use crate::boards::{artifacts, body, cards_of_each_kind, creatures, is_permanent, plain, purse};
use crate::pool::{PARTS, part, report};

/// The seat that aims and the seat whose permanents have ward.
const AIMS: PlayerId = PlayerId(0);
const HOLDS: PlayerId = PlayerId(1);

/// Answers one aim may take.
const ANSWERS: usize = 60;

const AIM: &str = r#"[{"what":{"Object":[]}}]"#;

/// What aims at a permanent: a spell, or the ability of an artifact.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Aim {
    Spell,
    Ability,
}

fn spell() -> Arc<CardDefinition> {
    let rules = format!(
        r#"{{"Spell":{{"targets":{AIM},"effects":[{{"Destroy":{{"what":{{"Target":0}}}}}}]}}}}"#
    );
    let card = plain("Plain Aim", "{B}", &[CardType::Instant], &[]);
    Arc::new(card.with_rules(serde_json::from_str::<Ability>(&rules).unwrap()))
}

fn wand() -> Arc<CardDefinition> {
    let rules = format!(
        r#"{{"Activated":{{"cost":["Tap"],"targets":{AIM},"effects":[{{"Destroy":{{"what":{{"Target":0}}}}}}]}}}}"#
    );
    let card = plain("Plain Wand", "{1}", &[CardType::Artifact], &[]);
    Arc::new(card.with_rules(serde_json::from_str::<Ability>(&rules).unwrap()))
}

/// The holder's board has `card` and one permanent of each kind; the other seat has everything a cost may ask for.
fn table(card: &Arc<CardDefinition>) -> Option<Driver> {
    let mut own = ready(Arc::clone(card));
    let rides = |name: &str| card.subtypes.iter().any(|subtype| subtype.0 == name);
    if rides("Aura") || rides("Equipment") {
        own = attached_to(own, 1, 0);
    }
    let others = [
        ready(Arc::new(body(
            "Plain Host",
            "{1}{W}",
            &["Human", "Knight"],
            2,
        ))),
        ready(Arc::new(plain(
            "Plain Pillar",
            "{3}",
            &[CardType::Artifact],
            &[],
        ))),
        ready(Arc::new(plain(
            "Plain Hymn",
            "{1}{W}",
            &[CardType::Enchantment],
            &[],
        ))),
    ];
    let hand = std::iter::once(spell()).chain(cards_of_each_kind());
    let filler = || (0..4).flat_map(|_| cards_of_each_kind());
    let mut mine = [creatures(), artifacts(), purse()].concat();
    mine.push(ready(wand()));
    Driver::from_scenario(
        Scenario::new(2)
            .seed(7)
            .hand(0, hand)
            .life(0, 40)
            .life(1, 40)
            .counters(0, CounterKind::Other("energy".to_owned()), 10)
            .counters(1, CounterKind::Other("experience".to_owned()), 2)
            .library(0, filler())
            .library(1, filler())
            .graveyard(0, filler())
            .battlefield(0, mine)
            .battlefield(1, others)
            .battlefield(1, [own])
            .at(6, 0, Step::Main1),
    )
    .ok()
}

/// The ward costs of a permanent, as written.
fn wards(driver: &Driver, id: ObjectId) -> Vec<String> {
    keywords_of(driver.state(), id)
        .into_iter()
        .filter_map(|keyword| match keyword {
            Keyword::Ward(cost) => Some(format!("{cost:?}")),
            _ => None,
        })
        .collect()
}

/// The permanents of the holder to aim at: each with ward that asks for something no earlier one asks for.
fn guarded(driver: &Driver) -> Vec<(ObjectId, String)> {
    let mut seen = BTreeSet::new();
    (driver.state().zone(Zone::Battlefield).iter().copied())
        .filter(|id| controller_of(driver.state(), *id) == Some(HOLDS))
        .filter_map(|id| {
            let wards = wards(driver, id);
            let own = driver.state().object(id)?.card().name.clone();
            (!wards.is_empty() && seen.insert(wards)).then_some((id, own))
        })
        .collect()
}

/// Announces `aim` at `target`; `None` when the target may not be chosen (hexproof, shroud, protection).
fn aimed(driver: &mut Driver, aim: Aim, target: ObjectId) -> Option<ObjectId> {
    let mut bot = RandomBot::new(3, 0);
    let started = match aim {
        Aim::Spell => driver.begin_cast("Plain Aim").is_ok(),
        Aim::Ability => driver.begin_activation("Plain Wand").is_ok(),
    };
    for _ in 0..ANSWERS {
        let decision = driver.engine().decision()?.clone();
        let answer = match &decision.kind {
            DecisionKind::ChooseTargets(options) => {
                let target = (options.legal.iter())
                    .find(|legal| matches!(legal, Target::Object(on) if on.id == target))?;
                driver.choose_targets(&[*target]).ok()?;
                continue;
            }
            DecisionKind::PayMana(_) => Answer::PayMana(PayChoice::Auto),
            DecisionKind::Priority(_) => break,
            _ => bot.choose_in(&decision, driver.engine().state()),
        };
        driver.answer(answer).ok()?;
    }
    // What aims lies under the triggers it set off.
    let stack = driver.state().stack();
    started.then(|| stack.first().copied()).flatten()
}

/// Whether the question comes from a trigger of `target`.
fn asks_for(driver: &Driver, target: ObjectId) -> bool {
    let source = match driver.engine().decision().map(|decision| &decision.kind) {
        Some(DecisionKind::YesNo(options)) => options.source,
        Some(DecisionKind::ChooseOption(options)) => options.source,
        _ => return false,
    };
    source == target
}

/// What goes wrong when the seat that aims at `target` pays for the ward or refuses to.
fn judged(card: &Arc<CardDefinition>, target: ObjectId, aim: Aim, pays: bool) -> Option<String> {
    let mut driver = table(card)?;
    let Some(aimer) = aimed(&mut driver, aim, target) else {
        return Some("cannot be aimed at".to_owned());
    };
    let mut bot = RandomBot::new(5, 0);
    let mut asked = 0usize;
    for _ in 0..ANSWERS {
        let decision = driver.engine().decision()?.clone();
        let waits = driver.state().stack().len() > 1;
        let on_stack = driver.state().stack().contains(&aimer);
        if !on_stack || !waits && matches!(decision.kind, DecisionKind::Priority(_)) {
            break;
        }
        let answer = if decision.player == AIMS && asks_for(&driver, target) {
            asked += 1;
            match &decision.kind {
                DecisionKind::YesNo(options) if pays && options.only_no => {
                    return Some(format!("cannot be paid: {}", options.text));
                }
                DecisionKind::YesNo(_) => Answer::YesNo(YesNoChoice(pays)),
                // The last option pays none of the costs.
                DecisionKind::ChooseOption(options) => {
                    let last = options.options.len() - 1;
                    if pays && last == 0 {
                        return Some("none of its costs can be paid".to_owned());
                    }
                    Answer::ChooseOption(OptionChoice(if pays { 0 } else { last }))
                }
                _ => return Some("asks in another way".to_owned()),
            }
        } else {
            match &decision.kind {
                DecisionKind::Priority(_) => Answer::Priority(PriorityAction::Pass),
                DecisionKind::PayMana(_) => Answer::PayMana(PayChoice::Auto),
                _ => bot.choose_in(&decision, driver.engine().state()),
            }
        };
        if let Err(error) = driver.answer(answer) {
            return Some(format!("the engine stops: {error}"));
        }
    }
    let through = driver.state().stack().contains(&aimer);
    match (asked, pays, through) {
        (0, ..) => Some("is never asked".to_owned()),
        (_, true, false) => Some("counters what was paid for".to_owned()),
        (_, false, true) => Some("lets through what was not paid for".to_owned()),
        _ => None,
    }
}

/// The aims at the permanents `card` gives ward, each paid for and refused, and what went wrong with them.
fn walked(card: &Arc<CardDefinition>) -> (usize, Vec<String>) {
    let Some(driver) = table(card) else {
        return (0, Vec::new());
    };
    let mut aims = 0;
    let mut found = Vec::new();
    for (target, name) in guarded(&driver) {
        for (aim, pays) in [
            (Aim::Spell, false),
            (Aim::Spell, true),
            (Aim::Ability, false),
            (Aim::Ability, true),
        ] {
            aims += 1;
            if let Some(wrong) = judged(card, target, aim, pays) {
                let paid = if pays { "paid" } else { "refused" };
                found.push(format!("{}\t{name}\t{aim:?}, {paid}\t{wrong}", card.name));
            }
        }
    }
    (aims, found)
}

/// Every ward in the rules `value`, as they write it.
fn written(value: &Value) -> Vec<Value> {
    match value {
        Value::Object(fields) => (fields.iter())
            .flat_map(|(name, field)| match name.as_str() {
                "Ward" => vec![json!({"Keyword": {"Ward": field}})],
                _ => written(field),
            })
            .collect(),
        Value::Array(values) => values.iter().flat_map(written).collect(),
        _ => Vec::new(),
    }
}

/// A plain creature with the ward `rules`.
fn keep(rules: &Value) -> Arc<CardDefinition> {
    let card = body("Plain Keep", "{2}{U}", &["Wall"], 3);
    Arc::new(card.with_rules(serde_json::from_value::<Ability>(rules.clone()).unwrap()))
}

/// Whether a card speaks of ward, so its board is worth a look.
fn names_ward(card: &CardDefinition) -> bool {
    is_permanent(card) && format!("{card:?}").to_lowercase().contains("ward")
}

#[rstest]
fn every_ward_asks_for_its_cost_and_counters_what_is_not_paid_for(
    #[values(0, 1, 2, 3, 4, 5, 6, 7)] tens: usize,
    #[values(0, 1, 2, 3, 4, 5)] ones: usize,
) {
    let at = tens * 6 + ones;
    assert!(at < PARTS);
    let cards: Vec<_> = part(at)
        .into_iter()
        .filter(|card| names_ward(card))
        .collect();
    let (mut aims, mut found) = (0, Vec::new());
    for card in &cards {
        let (mut made, mut wrong) = walked(card);
        // A ward the board does not bring about (a condition, a token, a back face) is asked of a plain creature.
        if made == 0 {
            for ward in written(&serde_json::to_value(card).unwrap()) {
                let (more, faults) = walked(&keep(&ward));
                made += more;
                wrong.extend(faults.iter().map(|fault| format!("{}\t{fault}", card.name)));
            }
        }
        aims += made;
        found.extend(wrong);
    }
    println!("part {at}: {} cards, {aims} aims", cards.len());
    report("wards", at, cards.len(), &found);
}

/// The walk sees what it is made for: a ward without a cost it can read is never asked, and one that asks is judged right.
#[rstest]
#[case::mana(r#"{"Keyword":{"Ward":"{2}"}}"#, true)]
#[case::life(r#"{"Keyword":{"Ward":[{"PayLife":3}]}}"#, true)]
#[case::helped_by_artifacts_and_creatures(r#"{"Keyword":{"Ward":[{"Waterbend":4}]}}"#, true)]
#[case::a_cost_nobody_can_pay(r#"{"Keyword":{"Ward":"{99}"}}"#, false)]
#[case::a_cost_the_engine_cannot_read(r#"{"Keyword":{"Ward":["DiscardSelf"]}}"#, false)]
fn a_ward_that_does_not_ask_is_found(#[case] ward: &str, #[case] right: bool) {
    let (aims, found) = walked(&keep(&serde_json::from_str(ward).unwrap()));
    assert_eq!(aims, 4);
    assert_eq!(found.is_empty(), right, "{found:?}");
}
