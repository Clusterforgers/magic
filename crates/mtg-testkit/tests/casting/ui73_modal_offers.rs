//! Goal: a modal spell is offered to cast only while enough of its modes have their targets (CR 601.2c, 700.2a): every modal spell of the corpus of which each mode needs a permanent that is no land is refused at a table without one, for two and four seats, in its caster's turn and in another's, and most of them are offered as soon as another seat has permanents of every kind.
#![allow(clippy::unwrap_used, clippy::expect_used)]

use std::sync::Arc;

use mtg_cards::ability::Ability;
use mtg_cards::effect::Effect;
use mtg_cards::refs::{Pred, TargetSpec, Targetable};
use mtg_cards::value::Amount;
use mtg_cards::{CardDefinition, builtin};
use mtg_core::card::CardType;
use mtg_core::mana::ManaCost;
use mtg_engine::decision::DecisionKind;
use mtg_engine::turn::Step;
use mtg_testkit::cards::{creature, mountain};
use mtg_testkit::{Driver, Scenario, ready};
use rstest::rstest;

/// The kinds of permanent a table of lands does not have.
const KINDS: [CardType; 5] = [
    CardType::Creature,
    CardType::Artifact,
    CardType::Enchantment,
    CardType::Planeswalker,
    CardType::Battle,
];

/// Whether `spec` needs a permanent of one of `KINDS`.
fn needs_a_permanent(spec: &TargetSpec) -> bool {
    let Targetable::Object(filter) = &spec.what else {
        return false;
    };
    let elsewhere = filter.0.iter().any(|pred| matches!(pred, Pred::In(_)));
    let kind = |pred: &Pred| matches!(pred, Pred::Type(kind) if KINDS.contains(kind));
    !elsewhere && filter.0.iter().any(kind) && matches!(spec.bounds.min, Amount::Fixed(1..))
}

/// The modal spells of the corpus with a target of that kind in each mode, by the name of their card.
fn modal_spells() -> Vec<(String, Ability)> {
    let mut found = Vec::new();
    for card in builtin::library().unwrap().cards() {
        for rules in card.faces.iter().flat_map(|face| &face.abilities) {
            let Ability::Spell { effects, .. } = rules else {
                continue;
            };
            let [Effect::Modal { modes, choose, .. }] = effects.as_slice() else {
                continue;
            };
            let some = matches!(choose.min, Amount::Fixed(1..));
            if some
                && modes
                    .iter()
                    .all(|mode| mode.targets.iter().any(needs_a_permanent))
            {
                found.push((card.name.clone(), rules.clone()));
            }
        }
    }
    found.sort_by(|a, b| a.0.cmp(&b.0));
    found
}

/// Whether seat 0 is offered the spell with a Mountain untapped, in the main phase of `active`.
fn offered(rules: &Ability, seats: usize, active: usize, crowded: bool) -> bool {
    let spell = CardDefinition::new("Spell")
        .with_type(CardType::Instant)
        .with_mana_cost(ManaCost::parse("{R}").unwrap())
        .with_rules(rules.clone());
    let mut scenario = Scenario::new(seats)
        .hand(0, [Arc::new(spell)])
        .battlefield(0, [ready(mountain())])
        .at(4, active, Step::Main1);
    if crowded {
        let of = |kind| Arc::new(CardDefinition::new("Relic").with_type(kind));
        scenario = scenario.battlefield(
            seats - 1,
            [
                ready(creature("Colossus", 1, &[], 6, 6)),
                ready(creature("Mouse", 1, &[], 1, 1)),
                ready(of(CardType::Artifact)),
                ready(of(CardType::Enchantment)),
            ],
        );
    }
    let mut driver = Driver::from_scenario(scenario).unwrap();
    while driver.decision().unwrap().player.index() != 0 {
        driver.pass().unwrap();
    }
    match &driver.decision().unwrap().kind {
        DecisionKind::Priority(options) => !options.castable.is_empty(),
        other => panic!("no priority but {}", other.name()),
    }
}

#[rstest]
fn a_modal_spell_with_nothing_for_any_mode_is_not_offered(
    #[values(2, 4)] seats: usize,
    #[values(false, true)] own_turn: bool,
) {
    let spells = modal_spells();
    assert!(spells.len() >= 25, "only {} modal spells", spells.len());
    let active = usize::from(!own_turn);
    let wrong: Vec<&str> = spells
        .iter()
        .filter(|(_, rules)| offered(rules, seats, active, false))
        .map(|(name, _)| name.as_str())
        .collect();
    assert_eq!(wrong, Vec::<&str>::new());
    let open = spells
        .iter()
        .filter(|(_, rules)| offered(rules, seats, active, true))
        .count();
    assert!(
        open * 4 > spells.len() * 3,
        "{open} of {} are offered",
        spells.len()
    );
}
