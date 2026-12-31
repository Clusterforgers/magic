//! Goal: a payment is made in one way only when every set of sources that pays is the same plain lands and mana artifacts (any number of equal ones, or exactly those the cost takes) and leaves the same mana over, at tables of two to four seats; it is a choice while two kinds of land could pay, a creature, an artifact beside enough lands, a Treasure, a land with another use beside enough others or one with life could help, a creature could convoke, mana that hurts its player (a painland's colors) is needed or could stand in for other mana, a counter tells two lands apart, mana floats, a symbol may be paid with life or a land would pay for its own ability.
#![allow(clippy::unwrap_used, clippy::expect_used)]

use mtg_engine::PresetPermanent;
use mtg_engine::choose::{ChoiceOption, CostsChoice, OptionChoice};
use mtg_engine::decision::{Answer, DecisionKind, PayChoice, PriorityAction};
use mtg_engine::turn::Step;
use mtg_testkit::{Driver, ScriptError, ready};
use rstest::rstest;

use super::refusal_detail::{card, table};

/// `mine` on the battlefield and `name` cast up to its payment: targets are the first legal ones, no extra cost and the
/// way or face `way`.
pub(crate) fn paying(
    players: usize,
    name: &str,
    way: &str,
    mine: &[&str],
) -> Result<Driver, ScriptError> {
    let mine = mine.iter().map(|name| ready(card(name))).collect();
    paying_from(players, name, way, mine)
}

fn paying_from(
    players: usize,
    name: &str,
    way: &str,
    permanents: Vec<PresetPermanent>,
) -> Result<Driver, ScriptError> {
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
/// Costs {4}.
const ARCHIVE: &str = "Hedron Archive";
/// Costs {3} and enters tapped.
const STONE: &str = "Worn Powerstone";
const RING: &str = "Sol Ring";
/// {C}, or {B} or {G} and a damage to its player.
const WASTES: &str = "Llanowar Wastes";
/// The same as an artifact.
const TALISMAN: &str = "Talisman of Resilience";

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
#[case::an_artifact_is_needed(ARCHIVE, "", &[M, M, RING], true)]
#[case::two_artifacts_are_needed(ARCHIVE, "", &[RING, STONE], true)]
#[case::a_land_beside_that_is_too_little(ARCHIVE, "", &[M, RING, STONE], true)]
#[case::equal_artifacts(ARCHIVE, "", &[RING, RING, RING], true)]
#[case::lands_instead_of_an_artifact(ARCHIVE, "", &[M, M, RING, STONE], false)]
#[case::an_artifact_that_leaves_mana(STONE, "", &[RING, RING], true)]
#[case::one_that_leaves_its_own_mana("Grizzly Bears", "", &[F, RING], true)]
#[case::one_that_leaves_this_or_that(STONE, "", &[RING, "Boros Garrison"], false)]
#[case::an_artifact_that_cannot_help("Llanowar Elves", "", &[F, RING], true)]
#[case::an_artifact_with_another_use_is_needed(ARCHIVE, "", &[M, M, M, "Mind Stone"], true)]
#[case::an_artifact_with_another_use(ARCHIVE, "", &[M, M, M, M, "Mind Stone"], false)]
#[case::a_land_with_another_use_is_needed("Grizzly Bears", "", &[F, "Mutavault"], true)]
#[case::an_artifact_creature(ARCHIVE, "", &[M, M, "Palladium Myr"], false)]
#[case::a_land_for_two_is_needed(ARCHIVE, "", &[M, M, "Boros Garrison"], true)]
#[case::a_land_for_two_or_two_lands(ARCHIVE, "", &[M, M, M, M, "Boros Garrison"], false)]
#[case::a_land_for_two_leaves_mana(STONE, "", &["Boros Garrison", "Boros Garrison"], false)]
#[case::a_signet_is_needed(STONE, "", &[F, F, "Izzet Signet"], true)]
#[case::a_signet_is_needed_for_its_color("Lightning Bolt", "", &[F, "Izzet Signet"], false)]
#[case::a_signet_would_pay_for_itself_alone("Llanowar Elves", "", &[F, "Izzet Signet"], true)]
#[case::a_signet_could_help(STONE, "", &[F, F, F, "Izzet Signet"], false)]
#[case::a_signet_that_cannot_help("Grizzly Bears", "", &[F, F, "Izzet Signet"], true)]
#[case::a_land_with_another_use("Grizzly Bears", "", &[F, F, "Mutavault"], false)]
#[case::such_a_land_that_cannot_help("Llanowar Elves", "", &[F, "Mutavault"], true)]
#[case::a_land_that_hurts("Grizzly Bears", "", &[F, F, WASTES], false)]
#[case::one_that_cannot_help("Lightning Bolt", "", &[M, WASTES], true)]
#[case::one_for_the_color_of_another("Llanowar Elves", "", &[F, WASTES], false)]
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

/// Mana that hurts its player costs them something, so it is spent by itself only where the colorless mana beside it pays.
#[rstest]
#[case::for_the_generic("Grizzly Bears", &[F, WASTES], true)]
#[case::two_of_them(STONE, &[WASTES, WASTES, WASTES], true)]
#[case::more_equal_ones(STONE, &[WASTES, WASTES, WASTES, WASTES], true)]
#[case::beside_an_artifact(ARCHIVE, &[RING, WASTES, WASTES], true)]
#[case::an_artifact_that_hurts(STONE, &[M, M, TALISMAN], true)]
#[case::two_kinds_that_hurt(STONE, &[M, WASTES, TALISMAN], true)]
#[case::its_color_is_needed("Grizzly Bears", &[M, WASTES], false)]
#[case::its_color_is_needed_twice("Grizzly Bears", &[WASTES, WASTES], false)]
#[case::one_kind_or_the_other(STONE, &[M, M, WASTES, TALISMAN], false)]
#[case::another_pays_too(STONE, &[M, M, M, WASTES], false)]
#[case::its_mana_costs_life(STONE, &[M, M, "Horizon Canopy"], false)]
#[case::the_spell_counts_the_colors("Tajuru Stalwart", &[F, "Island", WASTES], false)]
fn mana_that_hurts_is_never_spent_without_a_question(
    #[values(2, 4)] players: usize,
    #[case] name: &str,
    #[case] mine: &[&str],
    #[case] one_way: bool,
) -> Result<(), ScriptError> {
    let mut driver = paying(players, name, "", mine)?;
    assert_eq!(driver.engine().pays_one_way(), one_way);
    if one_way {
        let me = mtg_core::ids::PlayerId(0);
        let life = |driver: &Driver| driver.state().player(me).unwrap().life();
        let before = life(&driver);
        driver.answer(Answer::PayMana(PayChoice::Auto))?;
        assert_eq!(life(&driver), before, "the way taken hurts nobody");
        assert!(driver.engine().announcement().is_none(), "it is paid");
    }
    Ok(())
}

#[rstest]
#[case::a_land_that_can_attack(STONE, "Mutavault", 4, false)]
#[case::all_of_them_are_needed(STONE, "Mutavault", 3, true)]
#[case::a_plain_land(STONE, F, 4, true)]
fn a_land_with_another_use_that_came_this_turn_is_not_one_that_was_there(
    #[case] name: &str,
    #[case] land: &str,
    #[case] lands: usize,
    #[case] one_way: bool,
) -> Result<(), ScriptError> {
    let mut mine: Vec<PresetPermanent> = (0..lands).map(|_| ready(card(land))).collect();
    mine[0].summoning_sick = true;
    let driver = paying_from(2, name, "", mine)?;
    assert_eq!(driver.engine().pays_one_way(), one_way);
    Ok(())
}

#[rstest]
#[case::only_itself(&["Mutavault"], false)]
#[case::itself_or_a_land(&["Mutavault", F], false)]
#[case::another_land(&["Mutavault"], true)]
fn a_land_that_would_pay_for_its_own_ability_is_a_choice(
    #[case] mine: &[&str],
    #[case] tapped_before: bool,
) -> Result<(), ScriptError> {
    let mut permanents: Vec<PresetPermanent> = mine.iter().map(|name| ready(card(name))).collect();
    if tapped_before {
        permanents[0].tapped = true;
        permanents.push(ready(card(F)));
    }
    let mut driver =
        Driver::from_scenario(table(2, Step::Main1, Vec::new(), permanents, Vec::new()))?;
    let DecisionKind::Priority(options) = &driver.decision()?.kind else {
        panic!("seat 0 has priority");
    };
    let becomes = options
        .abilities
        .iter()
        .copied()
        .find(|ability| !mtg_engine::payment_mana(driver.state(), *ability))
        .unwrap();
    driver.answer(Answer::Priority(PriorityAction::Activate(becomes)))?;
    driver.expect_decision(0, "pay-mana")?;
    assert_eq!(driver.engine().pays_one_way(), tapped_before);
    Ok(())
}
