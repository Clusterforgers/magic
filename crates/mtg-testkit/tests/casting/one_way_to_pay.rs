//! Goal: a payment is made in one way only when every set of sources that pays is the same plain lands (any number of equal lands, or exactly the lands the cost takes), at tables of two to four seats; it is a choice while two kinds of land could pay, a creature, an artifact, a Treasure, a land with another use or with life could help, a creature could convoke, a counter tells two lands apart, mana floats or a symbol may be paid with life.
#![allow(clippy::unwrap_used, clippy::expect_used)]

use mtg_engine::PresetPermanent;
use mtg_engine::choose::{ChoiceOption, CostsChoice, OptionChoice};
use mtg_engine::decision::{Answer, DecisionKind};
use mtg_engine::turn::Step;
use mtg_testkit::{Driver, ScriptError, ready};
use rstest::rstest;

use super::refusal_detail::{card, table};

/// `mine` on the battlefield and `name` cast up to its payment: targets are the first legal ones, no extra cost and the
/// way or face `way`.
fn paying(players: usize, name: &str, way: &str, mine: &[&str]) -> Result<Driver, ScriptError> {
    let permanents: Vec<PresetPermanent> = mine.iter().map(|name| ready(card(name))).collect();
    let mut driver = Driver::from_scenario(table(
        players,
        Step::Main1,
        vec![card(name)],
        permanents,
        Vec::new(),
    ))?;
    driver.begin_cast(name)?;
    for _ in 0..6 {
        let answer = match &driver.decision()?.kind {
            DecisionKind::PayMana(_) => break,
            DecisionKind::ChooseCosts(_) => Answer::ChooseCosts(CostsChoice::Costs(Vec::new())),
            DecisionKind::ChooseOption(asked) => {
                let at = asked.options.iter().position(
                    |option| matches!(option, ChoiceOption::Label(label) if label.starts_with(way)),
                );
                Answer::ChooseOption(OptionChoice(at.unwrap()))
            }
            DecisionKind::ChooseTargets(asked) => {
                let first = asked.legal[0];
                driver.choose_targets(&[first])?;
                continue;
            }
            other => panic!("{name} asks {}", other.name()),
        };
        driver.answer(answer)?;
    }
    driver.expect_decision(0, "pay-mana")?;
    Ok(driver)
}

const F: &str = "Forest";
const M: &str = "Mountain";

#[rstest]
#[case::exactly_the_lands("Grizzly Bears", "", &[F, F], true)]
#[case::more_equal_lands("Grizzly Bears", "", &[F, F, F, F, F], true)]
#[case::each_land_is_needed("Grizzly Bears", "", &[F, M], true)]
#[case::the_other_land_cannot_help("Llanowar Elves", "", &[F, F, M], true)]
#[case::with_a_target("Lightning Bolt", "", &[M, M, "Grizzly Bears"], true)]
#[case::a_way_chosen("Zurgo Bellstriker", "Cast for {R}", &[M, M], true)]
#[case::a_kicker_left_out("Torch Slinger", "", &[M, M, M, M, M, M], true)]
#[case::two_kinds_for_the_generic("Grizzly Bears", "", &[F, F, M], false)]
#[case::a_dual_land_beside("Llanowar Elves", "", &[F, "Cinder Glade"], false)]
#[case::a_dual_land_needed("Grizzly Bears", "", &[F, "Cinder Glade"], true)]
#[case::a_creature_could_help("Grizzly Bears", "", &[F, F, "Llanowar Elves"], false)]
#[case::a_creature_is_needed("Grizzly Bears", "", &[F, "Llanowar Elves"], false)]
#[case::an_artifact_could_help("Grizzly Bears", "", &[F, F, "Sol Ring"], false)]
#[case::a_signet_could_help("Grizzly Bears", "", &[F, F, "Izzet Signet"], false)]
#[case::a_land_with_another_use("Grizzly Bears", "", &[F, F, "Mutavault"], false)]
#[case::such_a_land_that_cannot_help("Llanowar Elves", "", &[F, "Mutavault"], true)]
#[case::a_land_that_hurts("Grizzly Bears", "", &[F, F, "Llanowar Wastes"], false)]
#[case::convoke("Conclave Tribunal", "", &["Plains", "Plains", "Plains", "Plains", "Grizzly Bears"], false)]
#[case::a_phyrexian_symbol("Birthing Pod", "", &[F, F, F, F], false)]
fn a_payment_is_made_in_one_way_when_no_other_lands_differ(
    #[values(2, 3, 4)] players: usize,
    #[case] name: &str,
    #[case] way: &str,
    #[case] mine: &[&str],
    #[case] one_way: bool,
) -> Result<(), ScriptError> {
    let mut driver = paying(players, name, way, mine)?;
    assert_eq!(driver.engine().pays_one_way(), one_way);
    // The automatic payment of such a cost is that one way.
    crate::common::casting::pay(&mut driver)?;
    Ok(())
}
