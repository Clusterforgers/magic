//! Goal: while an X of the mana cost is still to come, the question for optional or repeated costs says for each answer the most X can still be, which is the most the X question then offers, for an X paid once and twice at two to four seats and for every corpus card that asks both; an X held at 0 is asked with 0 alone, says why, and steps back to the costs, and a spell without an X says nothing.
#![allow(clippy::unwrap_used, clippy::expect_used)]

use std::collections::BTreeSet;
use std::sync::Arc;

use mtg_cards::CardDefinition;
use mtg_core::card::CardType;
use mtg_core::mana::ManaCost;
use mtg_engine::Answer;
use mtg_engine::choose::{CostsChoice, ModeChoice, NumberChoice, NumberOptions, OptionChoice};
use mtg_engine::decision::DecisionKind;
use mtg_testkit::cards::{forest, free_creature, island, mountain, plains, swamp};
use mtg_testkit::corpus::{card, corpus};
use mtg_testkit::{Driver, Scenario, ready};
use rstest::rstest;

/// Seat 0 holds the card and `each` of the lands `colors` name; the others a creature each.
fn holding(players: usize, card: Arc<CardDefinition>, colors: &str, each: usize) -> Driver {
    let lands = colors.chars().flat_map(|color| {
        let land = match color {
            'W' => plains(),
            'U' => island(),
            'B' => swamp(),
            'R' => mountain(),
            _ => forest(),
        };
        std::iter::repeat_n(land, each).map(ready)
    });
    let mut scenario = Scenario::new(players).hand(0, [card]).battlefield(0, lands);
    for seat in 0..players {
        scenario = scenario.battlefield(seat, [ready(free_creature("Bear", 2, 2))]);
    }
    Driver::from_scenario(scenario).unwrap()
}

fn number(value: u32) -> Answer {
    Answer::ChooseNumber(NumberChoice::Number(value))
}

fn costs(chosen: &[usize]) -> Answer {
    Answer::ChooseCosts(CostsChoice::Costs(chosen.to_vec()))
}

fn asked(driver: &Driver) -> NumberOptions {
    match &driver.decision().unwrap().kind {
        DecisionKind::ChooseNumber(options) => options.clone(),
        other => panic!("{} was asked", other.name()),
    }
}

/// A sorcery that costs `symbols` times `{X}` and `{R}{R}` and has multikicker `{1}`, the shape of Comet Storm.
fn storm(symbols: u8) -> Arc<CardDefinition> {
    let rule = |json: &str| serde_json::from_str(json).unwrap();
    Arc::new(
        CardDefinition::new("Storm")
            .with_type(CardType::Sorcery)
            .with_mana_cost(ManaCost::parse("{R}{R}").unwrap())
            .with_x_in_cost(symbols)
            .with_rules(rule(r#"{"Keyword":{"Multikicker":"{1}"}}"#))
            .with_rules(rule(
                r#"{"Spell":{"effects":[{"GainLife":{"amount":"X"}}]}}"#,
            )),
    )
}

#[rstest]
#[case::six_lands(1, 6, &[4, 3, 2, 1, 0])]
#[case::one_more_land(1, 7, &[5, 4, 3, 2, 1, 0])]
#[case::an_x_paid_twice(2, 6, &[2, 1, 1, 0, 0])]
fn each_number_of_kicks_says_what_it_leaves_for_x(
    #[case] symbols: u8,
    #[case] lands: usize,
    #[case] left: &[u32],
    #[values(2, 3, 4)] players: usize,
) {
    for (kicks, most) in (0..).zip(left) {
        let mut driver = holding(players, storm(symbols), "R", lands);
        driver.begin_cast("Storm").unwrap();
        assert_eq!(*asked(&driver).x_left, *left);
        driver.answer(number(kicks)).unwrap();
        let x = asked(&driver);
        assert_eq!((x.min, x.max), (0, Some(*most)), "{kicks} kicks");
        assert_eq!(x.text.starts_with("X is 0: "), *most == 0, "{}", x.text);
        assert!(x.can_cancel && x.x_left.is_empty());
        driver.answer(Answer::Back(0)).unwrap();
        assert_eq!(*asked(&driver).x_left, *left, "back at the kicks");
    }
}

#[test]
fn a_spell_without_an_x_says_nothing_of_it() {
    let mut driver = holding(2, card("Skitter of Lizards").unwrap(), "R", 5);
    driver.begin_cast("Skitter of Lizards").unwrap();
    assert!(asked(&driver).x_left.is_empty());
}

/// Answers up to the X question of `card`, the costs by `pick`; whether they said the most the X question then offers.
/// `None` when the card asks no costs before an X.
fn told(card: &Arc<CardDefinition>, pick: usize) -> Option<bool> {
    let mut driver = holding(2, Arc::clone(card), "WUBRG", 4);
    let front = card.name.split(" // ").next()?;
    driver.begin_cast(front).ok()?;
    // The most X the last question for costs gave, once one was asked.
    let mut said: Option<Option<u32>> = None;
    for _ in 0..12 {
        let kind = driver.decision().ok()?.kind.clone();
        let answer = match &kind {
            DecisionKind::ChooseCosts(options) => {
                let set = match options.optional.get(pick % (options.optional.len() + 1)) {
                    Some(cost) => vec![cost.index],
                    None => Vec::new(),
                };
                let left = options.x_left.iter().find(|entry| entry.costs == set);
                said = Some(left.map(|entry| entry.x));
                costs(&set)
            }
            DecisionKind::ChooseNumber(options) if options.text.contains("how many times") => {
                let times = pick.min(options.max? as usize);
                said = Some(options.x_left.get(times).copied());
                number(u32::try_from(times).ok()?)
            }
            DecisionKind::ChooseNumber(options) if options.per_x > 0 => {
                return said.map(|left| left >= options.max && left.is_some());
            }
            DecisionKind::ChooseOption(_) => Answer::ChooseOption(OptionChoice(0)),
            DecisionKind::ChooseMode(options) => {
                let least = options.min.max(1) as usize;
                let modes = options.modes.iter().take(least).map(|mode| mode.index);
                Answer::ChooseMode(ModeChoice::Modes(modes.collect()))
            }
            _ => return None,
        };
        driver.answer(answer).ok()?;
    }
    None
}

#[test]
fn every_card_with_an_x_says_what_its_extra_costs_leave_for_it() {
    let corpus = corpus().unwrap();
    let mut asking = BTreeSet::new();
    let mut silent = BTreeSet::new();
    for name in corpus.names() {
        let card = corpus.card(name).unwrap();
        if card.x_in_cost == 0 {
            continue;
        }
        for pick in 0..4 {
            match told(&card, pick) {
                Some(true) => _ = asking.insert(name),
                Some(false) => _ = silent.insert(name),
                None => {}
            }
        }
    }
    println!(
        "{} cards ask extra costs before an X: {asking:?}",
        asking.len()
    );
    assert!(silent.is_empty(), "{silent:?}");
    assert!(asking.contains("Cut of the Profits"));
}
