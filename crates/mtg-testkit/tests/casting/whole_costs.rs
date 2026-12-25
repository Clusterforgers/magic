//! Goal: a choice of costs names the whole mana cost of the spell for each set of optional costs, taxes and reductions included and what is then paid being that cost, and nothing while an X is open; the modes of a spell whose modes cost say the same for each set of them; a way to cast stands in its line with the whole cost of that way; and a mode that cannot be chosen (no legal target, a cost out of reach) is listed with its reason beside the modes on offer, never both, and is refused as an answer.
#![allow(clippy::unwrap_used, clippy::expect_used)]

use mtg_engine::choose::{CostsChoice, ModeBar, ModeChoice, ModeOptions};
use mtg_engine::decision::{Answer, DecisionKind};
use mtg_testkit::cards::{forest, free_creature, island, mountain, plains, swamp};
use mtg_testkit::{Driver, Scenario, ScriptError, corpus, ready};
use rstest::rstest;

/// Seat 0 holds `spell` and two free creatures over `lands` lands, Forest, Island, Mountain, Plains, Swamp in turn, and
/// controls `mine`; seat 1 controls a 2/2 Bear.
fn table(spell: &str, lands: usize, mine: &[&str]) -> Driver {
    let kinds = [forest, island, mountain, plains, swamp];
    let mut scenario = Scenario::new(2)
        .hand(
            0,
            [
                corpus::card(spell).unwrap(),
                free_creature("One", 1, 1),
                free_creature("Two", 1, 1),
            ],
        )
        .battlefield(0, (0..lands).map(|at| ready(kinds[at % kinds.len()]())))
        .battlefield_named(0, mine.iter().copied())
        .battlefield(1, [ready(free_creature("Bear", 2, 2))]);
    for seat in 0..2 {
        scenario = scenario.library(seat, (0..8).map(|_| forest()));
    }
    Driver::from_scenario(scenario).unwrap()
}

/// Each set of the costs on offer with its whole cost.
fn totals(driver: &Driver) -> Vec<(Vec<usize>, String)> {
    let DecisionKind::ChooseCosts(options) = &driver.decision().unwrap().kind else {
        panic!("costs, got {}", driver.decision().unwrap().kind.name());
    };
    options
        .totals
        .iter()
        .map(|total| (total.costs.clone(), total.mana.to_string()))
        .collect()
}

#[rstest]
#[case::kicker("Rite of Replication", &[], "{2}{U}{U}", "{7}{U}{U}")]
#[case::tax("Rite of Replication", &["Thalia, Guardian of Thraben"], "{3}{U}{U}", "{8}{U}{U}")]
#[case::reduction("Burst Lightning", &["Goblin Electromancer"], "{R}", "{3}{R}")]
#[case::colored("Into the Roil", &[], "{1}{U}", "{2}{U}{U}")]
fn each_set_of_costs_names_the_whole_cost_and_asks_for_it(
    #[case] spell: &str,
    #[case] mine: &[&str],
    #[case] plain: &str,
    #[case] kicked: &str,
    #[values(false, true)] kick: bool,
) -> Result<(), ScriptError> {
    let mut driver = table(spell, 15, mine);
    driver.begin_cast(spell)?;
    assert_eq!(
        totals(&driver),
        [(vec![], plain.to_owned()), (vec![0], kicked.to_owned())]
    );
    let costs = if kick { vec![0] } else { Vec::new() };
    driver.answer(Answer::ChooseCosts(CostsChoice::Costs(costs)))?;
    for _ in 0..8 {
        match &driver.decision()?.kind {
            DecisionKind::PayMana(options) => {
                assert_eq!(options.cost.to_string(), if kick { kicked } else { plain });
                return Ok(());
            }
            DecisionKind::ChooseTargets(_) => {
                let bear = driver.target_named("Bear")?;
                driver.choose_targets(&[bear])?;
            }
            _ => {
                driver.answer_passively()?;
            }
        }
    }
    panic!("the payment follows");
}

/// The modes of the announced spell.
fn modes(driver: &Driver) -> ModeOptions {
    match &driver.decision().unwrap().kind {
        DecisionKind::ChooseMode(options) => options.clone(),
        other => panic!("modes, got {}", other.name()),
    }
}

/// The places of the modes on offer and of the others with their reasons.
fn places(options: &ModeOptions) -> (Vec<usize>, Vec<(usize, ModeBar)>) {
    (
        options.modes.iter().map(|mode| mode.index).collect(),
        options.barred.iter().map(|m| (m.index, m.why)).collect(),
    )
}

#[rstest]
#[case::no_spell_to_counter("Izzet Charm", 10, &[], &[1, 2], &[(0, ModeBar::NoTarget)])]
#[case::no_enchantment("Requisition Raid", 5, &["Sol Ring"], &[0, 2], &[(1, ModeBar::NoTarget)])]
#[case::too_dear("Trash the Town", 2, &[], &[1, 2], &[(0, ModeBar::Cost)])]
#[case::all_open("Trash the Town", 5, &[], &[0, 1, 2], &[])]
fn a_mode_that_cannot_be_chosen_stands_with_its_reason(
    #[case] spell: &str,
    #[case] lands: usize,
    #[case] mine: &[&str],
    #[case] offered: &[usize],
    #[case] barred: &[(usize, ModeBar)],
) -> Result<(), ScriptError> {
    let mut driver = table(spell, lands, mine);
    driver.begin_cast(spell)?;
    let options = modes(&driver);
    assert_eq!(places(&options), (offered.to_vec(), barred.to_vec()));
    for mode in &options.barred {
        assert!(mode.label.is_some(), "{mode:?} has its words");
        let answer = Answer::ChooseMode(ModeChoice::Modes(vec![mode.index]));
        assert!(driver.answer(answer).is_err());
    }
    Ok(())
}

#[test]
fn a_mode_chosen_this_turn_stands_with_its_reason() -> Result<(), ScriptError> {
    let mut driver = table("Izzet Charm", 0, &["Lita, Little Orphan Amphibian"]);
    let mut seen = Vec::new();
    for creature in ["One", "Two"] {
        driver.cast(creature)?;
        for _ in 0..20 {
            if let DecisionKind::ChooseMode(options) = &driver.decision()?.kind {
                seen.push(places(options));
                let first = options.modes[0].index;
                driver.answer(Answer::ChooseMode(ModeChoice::Modes(vec![first])))?;
            } else if driver.state().stack().is_empty()
                && driver.state().pending_triggers().is_empty()
            {
                break;
            } else {
                driver.answer_passively()?;
            }
        }
    }
    assert_eq!(
        seen,
        [
            (vec![0, 1, 2], vec![]),
            (vec![1, 2], vec![(0, ModeBar::Used)])
        ]
    );
    Ok(())
}

/// Announces `spell` with `modes`, the first legal target for each and answers up to the payment, whose cost it returns.
fn asked_with(mut driver: Driver, spell: &str, modes: &[usize]) -> String {
    driver.begin_cast(spell).unwrap();
    driver
        .answer(Answer::ChooseMode(ModeChoice::Modes(modes.to_vec())))
        .unwrap();
    for _ in 0..8 {
        match &driver.decision().unwrap().kind {
            DecisionKind::PayMana(options) => return options.cost.to_string(),
            DecisionKind::ChooseTargets(options) => {
                let first = options.legal[0];
                driver.choose_targets(&[first]).unwrap();
            }
            other => panic!("targets or the payment, got {}", other.name()),
        }
    }
    panic!("the payment follows");
}

#[rstest]
#[case::spree("Trash the Town", 15, &[], 8)]
#[case::spree_with_a_tax("Trash the Town", 15, &["Thalia, Guardian of Thraben"], 8)]
#[case::escalate("Collective Resistance", 15, &["Sol Ring", "Sphere of Safety"], 8)]
#[case::no_more_modes_than_can_be_paid("Trash the Town", 3, &[], 7)]
#[case::modes_without_a_cost("Izzet Charm", 15, &[], 0)]
fn each_set_of_modes_names_the_whole_cost_and_asks_for_it(
    #[case] spell: &str,
    #[case] lands: usize,
    #[case] mine: &[&str],
    #[case] sets: usize,
) -> Result<(), ScriptError> {
    let mut driver = table(spell, lands, mine);
    driver.begin_cast(spell)?;
    let options = modes(&driver);
    assert_eq!(options.totals.len(), sets, "{:?}", options.totals);
    for total in options
        .totals
        .iter()
        .filter(|total| !total.modes.is_empty() && total.mana.mana_value() as usize <= lands)
    {
        let asked = asked_with(table(spell, lands, mine), spell, &total.modes);
        assert_eq!(asked, total.mana.to_string(), "modes {:?}", total.modes);
    }
    Ok(())
}
