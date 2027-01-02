//! Goal: drafts and cards a third clause-by-clause reading found playing other than printed play as printed, one scenario table per cause: tokens made together, an exchange or a pair of targets that is gone, face-down cards their player looks at, spells cast in any order, a second door, "another target", and choices made before any is carried out.
#![allow(clippy::unwrap_used, clippy::expect_used)]

use std::sync::Arc;

use mtg_cards::CardDefinition;
use mtg_cards::ability::Ability;
use mtg_cards::value::CounterKind;
use mtg_core::card::{CardType, Supertype};
use mtg_core::color::Color;
use mtg_core::ids::{ObjectId, PlayerId};
use mtg_core::mana::ManaType;
use mtg_engine::characteristics::{characteristics, controller_of};
use mtg_engine::choose::{CardsChoice, ModeChoice, OptionChoice, TargetChoice, YesNoChoice};
use mtg_engine::decision::{Answer, DecisionKind, PayChoice, PriorityAction};
use mtg_engine::events::Event;
use mtg_engine::turn::Step;
use mtg_engine::zones::Zone;
use mtg_testkit::cards::{
    burn, cost, creature, forest, free_creature, island, mountain, plains, swamp,
};
use mtg_testkit::{Driver, Scenario, ScriptError, ready, with_counters};
use rstest::rstest;

use crate::fb27_reported::draft;

/// The definition of the draft or card `slug` with no fallback to the table: a resolution that fails fails the test.
pub fn strict(slug: &str) -> Arc<CardDefinition> {
    let mut definition = (*draft(slug)).clone();
    definition.read = false;
    Arc::new(definition)
}

pub fn pid(seat: usize) -> PlayerId {
    PlayerId::from_index(seat)
}

/// The cards named `name` in `zone`.
pub fn all(driver: &Driver, zone: Zone, name: &str) -> Vec<ObjectId> {
    let state = driver.state();
    let ids = state.zone(zone).iter().copied();
    ids.filter(|id| state.object(*id).unwrap().card().name == name)
        .collect()
}

pub fn named(driver: &Driver, zone: Zone, name: &str) -> usize {
    all(driver, zone, name).len()
}

/// How many permanents named `name` the seat controls.
pub fn held(driver: &Driver, seat: usize, name: &str) -> usize {
    all(driver, Zone::Battlefield, name)
        .into_iter()
        .filter(|id| controller_of(driver.state(), *id) == Some(pid(seat)))
        .count()
}

pub fn life(driver: &Driver, seat: usize) -> i32 {
    driver.state().player(pid(seat)).unwrap().life()
}

pub fn hand(driver: &Driver, seat: usize) -> usize {
    driver.state().zone(Zone::Hand(pid(seat))).len()
}

pub fn counters(driver: &Driver, name: &str, kind: &CounterKind) -> u32 {
    let id = driver.id_of(name).unwrap();
    let object = driver.state().object(id).unwrap();
    object.permanent().map_or(0, |held| held.counters_of(kind))
}

pub fn tapped(driver: &Driver, id: ObjectId) -> bool {
    let object = driver.state().object(id).unwrap();
    object.permanent().unwrap().tapped()
}

/// A 2/2 for {2}.
pub fn bear() -> Arc<CardDefinition> {
    creature("Bear", 2, &[], 2, 2)
}

/// A free instant with these steps, as JSON.
pub fn spell(name: &str, effects: &str) -> Arc<CardDefinition> {
    let ability: Ability =
        serde_json::from_str(&format!(r#"{{"Spell":{{"effects":[{effects}]}}}}"#)).unwrap();
    Arc::new(
        CardDefinition::new(name)
            .with_type(CardType::Instant)
            .with_mana_cost(cost(0, &[]))
            .with_rules(ability),
    )
}

pub fn artifact(name: &str) -> Arc<CardDefinition> {
    Arc::new(
        CardDefinition::new(name)
            .with_type(CardType::Artifact)
            .with_mana_cost(cost(1, &[])),
    )
}

pub fn lands(
    count: usize,
    land: fn() -> Arc<CardDefinition>,
) -> Vec<mtg_engine::setup::PresetPermanent> {
    (0..count).map(|_| ready(land())).collect()
}

/// A scenario of `seats` at seat 0's first main phase, with eight Islands in every library.
pub fn table(seats: usize) -> Scenario {
    let mut scenario = Scenario::new(seats).at(1, 0, Step::Main1);
    for seat in 0..seats {
        scenario = scenario.library(seat, (0..8).map(|_| island()).collect::<Vec<_>>());
    }
    scenario
}

/// Answers until the stack is empty at a priority: `other` first, else yes, the first legal targets, the fewest cards
/// but at least one, and the first option.
pub fn run_with(
    driver: &mut Driver,
    mut other: impl FnMut(&Driver, &DecisionKind) -> Option<Answer>,
) -> Result<Vec<Event>, ScriptError> {
    let mut events = Vec::new();
    for _ in 0..300 {
        let decision = driver.decision()?.clone();
        if matches!(decision.kind, DecisionKind::Priority(_)) && driver.state().stack().is_empty() {
            return Ok(events);
        }
        let answer = other(driver, &decision.kind).unwrap_or_else(|| match &decision.kind {
            DecisionKind::ChooseTargets(options) => Answer::ChooseTargets(TargetChoice::Targets(
                options.legal[..options.min.max(1) as usize].to_vec(),
            )),
            DecisionKind::ChooseCards(options) => Answer::ChooseCards(CardsChoice(
                options.from[..(options.min.max(1) as usize).min(options.from.len())].to_vec(),
            )),
            DecisionKind::ChooseOption(_) => Answer::ChooseOption(OptionChoice(0)),
            // Yes wherever it can be: nobody may do what is impossible (CR 608.2d).
            DecisionKind::YesNo(asked) => Answer::YesNo(YesNoChoice(!asked.only_no)),
            DecisionKind::PayMana(_) => Answer::PayMana(PayChoice::Auto),
            _ => Driver::passive_answer(&decision),
        });
        events.extend(driver.answer(answer)?);
    }
    panic!("the scenario did not settle at {:?}", driver.decision());
}

pub fn run(driver: &mut Driver) -> Result<Vec<Event>, ScriptError> {
    run_with(driver, |_, _| None)
}

/// "Return it. It's an enchantment.": it is one as it enters, so no creature entered.
#[rstest]
fn a_glimmer_returns_as_an_enchantment(
    #[values("courage", "curiosity", "innocence", "tenacity", "vitality")] which: &str,
) -> Result<(), ScriptError> {
    let glimmer = strict(&format!("enduring_{which}"));
    let name = glimmer.name.clone();
    let mut driver = Driver::from_scenario(
        table(2)
            .battlefield(
                0,
                [
                    ready(glimmer),
                    ready(strict("impact_tremors")),
                    ready(mountain()),
                ],
            )
            .hand(0, [burn("Zap", 5)]),
    )?;
    let at = driver.target_named(&name)?;
    driver.cast_at("Zap", &[at])?;
    run(&mut driver)?;
    let back = driver.id_of(&name)?;
    let is = characteristics(driver.state(), back).unwrap();
    assert!(is.types.contains(CardType::Enchantment));
    assert!(!is.types.contains(CardType::Creature));
    assert_eq!(life(&driver, 1), 20, "no creature entered");
    Ok(())
}

/// The copies of tokens that entered together enter together.
#[rstest]
#[case::one(1)]
#[case::three(3)]
fn kambal_copies_all_the_tokens_at_once(#[case] count: usize) -> Result<(), ScriptError> {
    let made = format!(
        r#"{{"CreateToken":{{"who":"Opponents","token":{{"Named":"treasure"}},"count":{count}}}}}"#
    );
    let mut driver = Driver::from_scenario(
        table(2)
            .battlefield(0, [ready(strict("kambal_profiteering_mayor"))])
            .hand(0, [spell("Gifts", &made)]),
    )?;
    driver.cast("Gifts")?;
    run(&mut driver)?;
    assert_eq!(held(&driver, 0, "Treasure"), count);
    let tokens = all(&driver, Zone::Battlefield, "Treasure");
    assert_eq!(
        tokens.iter().filter(|id| tapped(&driver, **id)).count(),
        count
    );
    assert_eq!((life(&driver, 0), life(&driver, 1)), (21, 19));
    Ok(())
}

/// Two lands add two combats; each untaps as it begins, the regular combat after them does not.
#[test]
fn moraug_untaps_at_each_added_combat_and_only_there() -> Result<(), ScriptError> {
    let both = r#"{"Move":{"what":{"Each":[{"In":"Hand"},{"Type":"Land"},{"OwnedBy":"You"}]},"to":{"Battlefield":{}}}}"#;
    let mut driver = Driver::from_scenario(
        table(2)
            .battlefield(0, [ready(strict("moraug_fury_of_akoum")), ready(bear())])
            .life(1, 100)
            .hand(0, [spell("Bloom", both), forest(), forest()]),
    )?;
    driver.cast("Bloom")?;
    run(&mut driver)?;
    let mut untapped = Vec::new();
    for _ in 0..2 {
        driver.pass_until(Step::DeclareAttackers)?;
        untapped.push(!tapped(&driver, driver.id_of("Bear")?));
        driver.attack(&[("Bear", 1)])?;
        run(&mut driver)?;
        driver.pass_until(Step::EndCombat)?;
        driver.pass()?;
        driver.pass()?;
    }
    assert_eq!(untapped, [true, true]);
    let bear = driver.id_of("Bear")?;
    run(&mut driver)?;
    assert!(tapped(&driver, bear), "the regular combat untaps nothing");
    // 2 power, +1 for each attack made this turn.
    assert_eq!(life(&driver, 1), 100 - 3 - 4);
    Ok(())
}

#[rstest]
#[case::both_there(None, 1)]
#[case::the_artifact_gone(Some(r#"{"Destroy":{"what":{"Each":[{"Type":"Artifact"}]}}}"#), 0)]
#[case::the_card_gone(Some(r#"{"Exile":{"what":{"Each":[{"In":"Graveyard"}]}}}"#), 0)]
fn goblin_welder_does_nothing_without_both_targets(
    #[case] response: Option<&str>,
    #[case] back: usize,
) -> Result<(), ScriptError> {
    let mut driver = Driver::from_scenario(
        table(2)
            .battlefield(0, [ready(strict("goblin_welder")), ready(artifact("Cog"))])
            .graveyard(0, [artifact("Engine")])
            .hand(
                0,
                [spell(
                    "Answer",
                    response.unwrap_or(r#"{"GainLife":{"amount":1}}"#),
                )],
            ),
    )?;
    driver.begin_activation("Goblin Welder")?;
    let cog = driver.target_named("Cog")?;
    driver.choose_targets(&[cog])?;
    let DecisionKind::ChooseTargets(options) = &driver.decision()?.kind else {
        panic!("the card is chosen");
    };
    let card = options.legal.clone();
    driver.choose_targets(&card)?;
    driver.cast("Answer")?;
    run(&mut driver)?;
    assert_eq!(named(&driver, Zone::Battlefield, "Engine"), back);
    let gone = response.is_some_and(|text| text.contains("Destroy"));
    let left = usize::from(back == 0 && !gone);
    assert_eq!(named(&driver, Zone::Battlefield, "Cog"), left);
    Ok(())
}

/// An exchange with a creature that is gone does not happen.
#[rstest]
#[case::perdition("tree_of_perdition", 1, 13, 20)]
#[case::evra("evra_halcyon_witness", 0, 4, 20)]
fn life_is_exchanged_only_with_a_creature_that_is_there(
    #[case] slug: &str,
    #[case] whose: usize,
    #[case] becomes: i32,
    #[case] stat: i32,
    #[values(true, false)] there: bool,
) -> Result<(), ScriptError> {
    let card = strict(slug);
    let name = card.name.clone();
    let mut driver = Driver::from_scenario(
        table(2)
            .battlefield(0, [ready(card)])
            .battlefield(0, lands(4, plains))
            .hand(
                0,
                [spell(
                    "Sweep",
                    r#"{"Destroy":{"what":{"Each":[{"Type":"Creature"}]}}}"#,
                )],
            ),
    )?;
    driver.begin_activation(&name)?;
    if matches!(driver.decision()?.kind, DecisionKind::ChooseTargets(_)) {
        let foe = driver.target_player(1);
        driver.choose_targets(&[foe])?;
    }
    if matches!(driver.decision()?.kind, DecisionKind::PayMana(_)) {
        driver.answer(Answer::PayMana(PayChoice::Auto))?;
    }
    if !there {
        driver.cast("Sweep")?;
    }
    run(&mut driver)?;
    assert_eq!(life(&driver, whose), if there { becomes } else { 20 });
    if there {
        let is = characteristics(driver.state(), driver.id_of(&name)?).unwrap();
        let now = if whose == 1 { is.toughness } else { is.power };
        assert_eq!(now, Some(stat));
    }
    Ok(())
}

/// Who may look at the cards a card exiles face down.
#[rstest]
#[case::ugin("ugin_the_ineffable", Some(1), 1)]
#[case::scepter("jesters_scepter", None, 5)]
#[case::rack("scroll_rack", Some(0), 1)]
fn a_card_exiled_face_down_is_looked_at_by_its_exiler_alone(
    #[case] slug: &str,
    #[case] ability: Option<usize>,
    #[case] count: usize,
) -> Result<(), ScriptError> {
    let card = strict(slug);
    let name = card.name.clone();
    let mut scenario = table(2).battlefield(0, lands(3, plains));
    scenario = if ability.is_some() {
        let there = ready(card);
        let there = if slug == "ugin_the_ineffable" {
            with_counters(there, CounterKind::Loyalty, 4)
        } else {
            there
        };
        scenario.battlefield(0, [there]).hand(0, [bear()])
    } else {
        scenario.hand(0, [card])
    };
    let mut driver = Driver::from_scenario(scenario)?;
    match ability {
        Some(at) => {
            driver.begin_ability(&name, at)?;
        }
        None => {
            driver.cast(&name)?;
        }
    }
    let mut seen = 0;
    run_with(&mut driver, |driver, _| {
        let state = driver.state();
        let exiled = state.zone(Zone::Exile).to_vec();
        for card in &exiled {
            assert!(state.may_look_at(pid(0), *card));
            assert!(!state.may_look_at(pid(1), *card));
        }
        seen = seen.max(exiled.len());
        None
    })?;
    let state = driver.state();
    for card in state.zone(Zone::Exile) {
        assert!(state.may_look_at(pid(0), *card));
        assert!(!state.may_look_at(pid(1), *card));
    }
    if slug != "scroll_rack" {
        seen = state.zone(Zone::Exile).len();
    }
    // The Rack's cards go back within its resolution, where nothing else is asked with one card.
    assert!(seen == count || slug == "scroll_rack");
    Ok(())
}

/// The controller of the creature that hit looks at the card, not the controller of Gonti.
#[test]
fn gontis_card_is_looked_at_by_the_creatures_controller() -> Result<(), ScriptError> {
    let mut driver = Driver::from_scenario(
        table(3)
            .battlefield(1, [ready(strict("gonti_night_minister"))])
            .battlefield(0, [ready(bear())]),
    )?;
    driver.pass_until(Step::DeclareAttackers)?;
    driver.attack(&[("Bear", 2)])?;
    run(&mut driver)?;
    driver.pass_until(Step::Main2)?;
    let state = driver.state();
    let card = state.zone(Zone::Exile)[0];
    let see: Vec<bool> = (0..3)
        .map(|seat| state.may_look_at(pid(seat), card))
        .collect();
    assert_eq!(see, [true, false, false]);
    let DecisionKind::Priority(options) = &driver.decision()?.kind else {
        panic!("a priority");
    };
    assert!(
        options.playable_lands.contains(&card),
        "an Island they may play"
    );
    Ok(())
}

/// Mana of a color among the legendary creature cards in the graveyard.
#[test]
fn the_grey_havens_adds_a_color_of_a_legend_in_the_graveyard() -> Result<(), ScriptError> {
    let mut legend = (*creature("Boss", 2, &[Color::Red], 2, 2)).clone();
    legend.supertypes.insert(Supertype::Legendary);
    let mut driver = Driver::from_scenario(
        table(2)
            .battlefield(0, [ready(strict("the_grey_havens"))])
            .battlefield(0, [ready(creature("Elf", 1, &[Color::Green], 1, 1))])
            .graveyard(
                0,
                [Arc::new(legend), creature("Imp", 1, &[Color::Black], 1, 1)],
            ),
    )?;
    driver.tap_for_mana_of("The Grey Havens", ManaType::Red)?;
    let pool = driver.state().player(pid(0)).unwrap().mana();
    assert_eq!((pool.total(), pool.get(ManaType::Red)), (1, 1));
    Ok(())
}

/// Every spell of the group is offered at once, whichever is cast first.
#[test]
fn any_number_of_spells_are_cast_in_any_order() -> Result<(), ScriptError> {
    for first in ["Zap", "Bolt"] {
        let mut driver = Driver::from_scenario(
            table(2)
                .battlefield(0, lands(3, swamp))
                .battlefield(0, lands(3, forest))
                .battlefield(0, lands(3, island))
                .library(1, [burn("Zap", 1), island(), burn("Bolt", 3)])
                .hand(0, [strict("villainous_wealth")]),
        )?;
        driver.begin_cast("Villainous Wealth")?;
        let mut offers = Vec::new();
        run_with(&mut driver, |driver, kind| match kind {
            DecisionKind::ChooseNumber(_) => Some(Answer::ChooseNumber(
                mtg_engine::choose::NumberChoice::Number(3),
            )),
            DecisionKind::ChooseTargets(_) => {
                let foe = driver.target_player(1);
                Some(Answer::ChooseTargets(TargetChoice::Targets(vec![foe])))
            }
            DecisionKind::ChooseCards(options) => {
                offers.push(options.from.len());
                assert_eq!(options.min, 0);
                let state = driver.state();
                let wanted = options.from.iter().copied().find(|id| {
                    options.from.len() == 1 || state.object(*id).unwrap().card().name == first
                });
                Some(Answer::ChooseCards(CardsChoice(
                    wanted.into_iter().collect(),
                )))
            }
            _ => None,
        })?;
        assert_eq!(offers, [2, 1], "both, then the other");
        assert_eq!(life(&driver, 1), 16);
    }
    Ok(())
}

/// A card that left the graveyard is not exiled, so the card exiled before stays.
#[rstest]
#[case::there(false, "Wolf")]
#[case::gone(true, "Bear")]
fn mimic_vat_keeps_its_card_when_it_exiles_no_other(
    #[case] gone: bool,
    #[case] kept: &str,
) -> Result<(), ScriptError> {
    let mut driver = Driver::from_scenario(
        table(2)
            .battlefield(
                0,
                [ready(strict("mimic_vat")), ready(bear()), ready(free_creature("Wolf", 1, 1)), ready(mountain()), ready(mountain())],
            )
            .hand(
                0,
                [
                    burn("Zap", 5),
                    burn("Bolt", 5),
                    spell("Crypt", r#"{"Move":{"what":{"Each":[{"In":"Graveyard"},{"Type":"Creature"}]},"to":"Hand"}}"#),
                ],
            ),
    )?;
    let at = driver.target_named("Bear")?;
    driver.cast_at("Zap", &[at])?;
    run(&mut driver)?;
    let at = driver.target_named("Wolf")?;
    driver.cast_at("Bolt", &[at])?;
    while driver.state().stack().len() != 1 || named(&driver, Zone::Battlefield, "Wolf") == 1 {
        driver.pass()?;
    }
    if gone {
        driver.cast("Crypt")?;
    }
    run(&mut driver)?;
    let exiled: Vec<String> = driver
        .state()
        .zone(Zone::Exile)
        .iter()
        .map(|id| driver.state().object(*id).unwrap().card().name.clone())
        .collect();
    assert_eq!(exiled, [kept]);
    Ok(())
}

/// Vanishing 3 is added only to a copy of a creature without vanishing.
#[rstest]
#[case::without("Bear", 3)]
#[case::with("Keldon Marauders", 2)]
fn flesh_duplicate_has_one_vanishing(
    #[case] copied: &str,
    #[case] time: u32,
) -> Result<(), ScriptError> {
    let original = if copied == "Bear" {
        bear()
    } else {
        strict("keldon_marauders")
    };
    let mut driver = Driver::from_scenario(
        table(2)
            .battlefield(1, [ready(original)])
            .battlefield(0, lands(2, island))
            .hand(0, [strict("flesh_duplicate")]),
    )?;
    driver.cast("Flesh Duplicate")?;
    run(&mut driver)?;
    let mine = all(&driver, Zone::Battlefield, copied)
        .into_iter()
        .find(|id| controller_of(driver.state(), *id) == Some(pid(0)))
        .expect("a copy");
    let object = driver.state().object(mine).unwrap();
    let kind = CounterKind::Other("time".to_owned());
    assert_eq!(object.permanent().unwrap().counters_of(&kind), time);
    Ok(())
}

/// The difference is counted from a discovered card, and there is none in a library of lands.
#[rstest]
#[case::a_card(true, 8)]
#[case::only_lands(false, 0)]
fn the_mother_lode_needs_a_discovered_card(
    #[case] card: bool,
    #[case] treasures: usize,
) -> Result<(), ScriptError> {
    let mut library = vec![island(), island()];
    if card {
        library.push(bear());
    }
    let mut driver = Driver::from_scenario(
        Scenario::new(2)
            .at(1, 0, Step::Main1)
            .library(0, library)
            .battlefield(0, lands(7, mountain))
            .hand(0, [strict("hit_the_mother_lode")]),
    )?;
    driver.cast("Hit the Mother Lode")?;
    run(&mut driver)?;
    assert_eq!(held(&driver, 0, "Treasure"), treasures);
    Ok(())
}

/// No mode or two, each for another player.
#[rstest]
#[case::none(&[])]
#[case::inkling_and_card(&[0, 1])]
#[case::inkling_and_counters(&[0, 2])]
#[case::card_and_counters(&[1, 2])]
fn shadrix_chooses_two_modes_or_none(#[case] pick: &[usize]) -> Result<(), ScriptError> {
    let mut driver = Driver::from_scenario(
        table(3)
            .battlefield(0, [ready(strict("shadrix_silverquill")), ready(bear())])
            .battlefield(1, [ready(free_creature("Wolf", 1, 1))]),
    )?;
    driver.pass_until(Step::BeginCombat)?;
    let mut specs = 0;
    run_with(&mut driver, |driver, kind| match kind {
        DecisionKind::ChooseMode(options) => {
            assert_eq!((options.min, options.max, options.modes.len()), (0, 2, 3));
            assert!(options.none_or_most, "one mode alone is no choice");
            Some(Answer::ChooseMode(ModeChoice::Modes(pick.to_vec())))
        }
        DecisionKind::ChooseTargets(options) => {
            // You first, then an opponent; the first player is no longer offered.
            assert_eq!(options.legal.len(), 3 - specs);
            let at = driver.target_player(specs);
            specs += 1;
            Some(Answer::ChooseTargets(TargetChoice::Targets(vec![at])))
        }
        _ => None,
    })?;
    let plus = CounterKind::PlusOnePlusOne;
    let found = (
        held(&driver, 0, "Inkling"),
        hand(&driver, 0) + hand(&driver, 1),
        counters(&driver, "Wolf", &plus),
        counters(&driver, "Bear", &plus),
    );
    let wanted = match pick {
        [] => (0, 0, 0, 0),
        [0, 1] => (1, 1, 0, 0),
        [0, 2] => (1, 0, 1, 0),
        _ => (0, 1, 1, 0),
    };
    assert_eq!(found, wanted);
    Ok(())
}

/// Your part of a tempting offer comes after every opponent has answered, once for each who took it.
#[rstest]
#[case::vengeance("tempt_with_vengeance", "Elemental", 2)]
#[case::reflections("tempt_with_reflections", "Bear", 1)]
#[case::immortality("tempt_with_immortality", "Wolf", 1)]
#[case::glory("tempt_with_glory", "Bear", 1)]
fn a_tempting_offer_pays_for_each_taker(
    #[case] slug: &str,
    #[case] token: &str,
    #[case] each: usize,
    #[values(0, 1, 3)] takers: usize,
) -> Result<(), ScriptError> {
    let card = strict(slug);
    let name = card.name.clone();
    let wolf = || free_creature("Wolf", 1, 1);
    let mut scenario = table(4)
        .battlefield(0, lands(2, mountain))
        .battlefield(0, lands(2, island))
        .battlefield(0, lands(2, swamp))
        .battlefield(0, lands(2, plains))
        .battlefield(0, [ready(bear())])
        .hand(0, [card]);
    for seat in 0..4 {
        scenario = scenario.graveyard(seat, (0..4).map(|_| wolf()).collect::<Vec<_>>());
    }
    let mut driver = Driver::from_scenario(scenario)?;
    driver.begin_cast(&name)?;
    let (mut asked, mut early) = (0, false);
    run_with(&mut driver, |driver, kind| {
        let by = driver.decision().unwrap().player;
        let took = |yes: &mut usize| {
            *yes += 1;
            *yes <= takers
        };
        match kind {
            DecisionKind::ChooseNumber(_) => Some(Answer::ChooseNumber(
                mtg_engine::choose::NumberChoice::Number(2),
            )),
            DecisionKind::YesNo(_) => {
                early |= held(driver, 0, token) > each + usize::from(token == "Bear");
                Some(Answer::YesNo(YesNoChoice(took(&mut asked))))
            }
            DecisionKind::ChooseCards(_) if by != pid(0) => {
                early |= held(driver, 0, token) > each;
                (!took(&mut asked)).then(|| Answer::ChooseCards(CardsChoice(Vec::new())))
            }
            _ => None,
        }
    })?;
    assert!(!early, "the caster's part waits for every answer");
    let mine = if slug == "tempt_with_glory" {
        counters(&driver, "Bear", &CounterKind::PlusOnePlusOne) as usize
    } else {
        held(&driver, 0, token) - usize::from(token == "Bear")
    };
    assert_eq!(mine, each * (1 + takers));
    Ok(())
}

/// Every opponent chooses before any choice is carried out.
#[rstest]
#[case::spotlight("seize_the_spotlight", &[0, 1, 0], (2, 1, 1))]
#[case::spotlight_all_fame("seize_the_spotlight", &[0, 0, 0], (3, 0, 0))]
#[case::spotlight_all_fortune("seize_the_spotlight", &[1, 1, 1], (0, 3, 3))]
fn opponents_choose_before_the_choices_are_carried_out(
    #[case] slug: &str,
    #[case] picks: &[usize],
    #[case] wanted: (usize, usize, usize),
) -> Result<(), ScriptError> {
    let card = strict(slug);
    let name = card.name.clone();
    let mut scenario = table(4).battlefield(0, lands(3, mountain)).hand(0, [card]);
    for seat in 1..4 {
        scenario = scenario.battlefield(seat, [ready(bear())]);
    }
    let mut driver = Driver::from_scenario(scenario)?;
    driver.cast(&name)?;
    let mut asked = 0;
    run_with(&mut driver, |driver, kind| match kind {
        DecisionKind::ChooseOption(_) => {
            assert_eq!(held(driver, 0, "Bear") + hand(driver, 0), 0);
            asked += 1;
            Some(Answer::ChooseOption(OptionChoice(picks[asked - 1])))
        }
        _ => None,
    })?;
    assert_eq!(asked, 3);
    let found = (
        held(&driver, 0, "Bear"),
        hand(&driver, 0),
        held(&driver, 0, "Treasure"),
    );
    assert_eq!(found, wanted);
    Ok(())
}

#[test]
fn master_of_ceremonies_pays_after_every_choice() -> Result<(), ScriptError> {
    let mut driver = Driver::from_scenario(
        table(4)
            .at(4, 3, Step::Main2)
            .battlefield(0, [ready(strict("master_of_ceremonies"))]),
    )?;
    let mut asked = 0;
    driver.pass_until(Step::Upkeep)?;
    run_with(&mut driver, |driver, kind| match kind {
        DecisionKind::ChooseOption(_) => {
            assert_eq!(held(driver, 0, "Treasure"), 0);
            asked += 1;
            Some(Answer::ChooseOption(OptionChoice(asked - 1)))
        }
        _ => None,
    })?;
    assert_eq!(asked, 3);
    for token in ["Treasure", "Citizen"] {
        assert_eq!(held(&driver, 0, token), 1);
        assert_eq!(named(&driver, Zone::Battlefield, token), 2);
    }
    assert_eq!(hand(&driver, 0), 1);
    Ok(())
}

/// "Endures 0" does nothing.
#[rstest]
#[case::no_counter(0, 0)]
#[case::two_counters(2, 1)]
fn enduring_nothing_makes_no_spirit(
    #[case] on: u32,
    #[case] spirits: usize,
) -> Result<(), ScriptError> {
    let warden = with_counters(
        ready(strict("warden_of_the_grove")),
        CounterKind::PlusOnePlusOne,
        on,
    );
    let mut driver = Driver::from_scenario(
        table(2)
            .battlefield(0, [warden])
            .hand(0, [free_creature("Wolf", 1, 1)]),
    )?;
    driver.cast("Wolf")?;
    let events = run_with(&mut driver, |_, kind| match kind {
        DecisionKind::ChooseOption(_) => Some(Answer::ChooseOption(OptionChoice(1))),
        _ => None,
    })?;
    assert_eq!(named(&driver, Zone::Battlefield, "Spirit"), spirits);
    let made = events
        .iter()
        .any(|event| matches!(event, Event::TokenCreated(_)));
    assert_eq!(made, spirits > 0);
    Ok(())
}

/// The second door's "when you unlock this door" is about the second door.
#[rstest]
#[case::greenhouse("greenhouse_rickety_gazebo", forest, 7, 1)]
#[case::closet("walk_in_closet_forgotten_cellar", forest, 8, 1)]
#[case::gym("moldering_gym_weight_room", forest, 9, 1)]
#[case::cistern("polluted_cistern_dim_oubliette", swamp, 7, 2)]
#[case::aquarium("underwater_tunnel_slimy_aquarium", island, 5, 1)]
fn the_second_door_triggers_as_it_is_unlocked(
    #[case] slug: &str,
    #[case] land: fn() -> Arc<CardDefinition>,
    #[case] count: usize,
    #[case] wanted: usize,
) -> Result<(), ScriptError> {
    let mut driver = Driver::from_scenario(
        table(2)
            .battlefield(0, lands(count, land))
            .hand(0, [strict(slug)]),
    )?;
    let card = driver.state().zone(Zone::Hand(pid(0)))[0];
    driver.answer(Answer::Priority(PriorityAction::CastSpell(card)))?;
    run(&mut driver)?;
    let events = [
        driver.answer(Answer::Priority(PriorityAction::UnlockDoor(card, 1)))?,
        run(&mut driver)?,
    ]
    .concat();
    let triggers = events
        .iter()
        .filter(|event| matches!(event, Event::AbilityTriggered(_)))
        .count();
    // Polluted Cistern sees the cards the Oubliette mills.
    assert_eq!(triggers, wanted);
    Ok(())
}

/// "Another target" is never the first target.
#[rstest]
#[case::guildmage("combine_guildmage", true)]
#[case::transfer("fate_transfer", false)]
#[case::biomantic("biomantic_mastery", false)]
#[case::saheeli("saheeli_sublime_artificer", true)]
fn another_target_is_another(
    #[case] slug: &str,
    #[case] permanent: bool,
) -> Result<(), ScriptError> {
    let card = strict(slug);
    let name = card.name.clone();
    let mut scenario = table(2)
        .battlefield(0, lands(3, mountain))
        .battlefield(0, lands(3, forest))
        .battlefield(0, lands(6, island))
        .battlefield(
            0,
            [
                ready(bear()),
                ready(free_creature("Wolf", 1, 1)),
                ready(artifact("Cog")),
                ready(artifact("Engine")),
            ],
        );
    scenario = if permanent {
        scenario.battlefield(0, [with_counters(ready(card), CounterKind::Loyalty, 5)])
    } else {
        scenario.hand(0, [card])
    };
    let mut driver = Driver::from_scenario(scenario)?;
    if permanent {
        let last = *driver.offered_abilities(&name)?.last().unwrap();
        driver.begin_ability(&name, last)?;
    } else {
        driver.begin_cast(&name)?;
    }
    let mut first = None;
    for _ in 0..10 {
        let decision = driver.decision()?.clone();
        let answer = match &decision.kind {
            DecisionKind::ChooseTargets(options) => {
                if let Some(first) = first {
                    assert!(!options.legal.contains(&first), "{name}");
                    return Ok(());
                }
                first = Some(options.legal[0]);
                Answer::ChooseTargets(TargetChoice::Targets(vec![options.legal[0]]))
            }
            DecisionKind::YesNo(_) => Answer::YesNo(YesNoChoice(true)),
            DecisionKind::ChooseCosts(options) => Answer::ChooseCosts(
                mtg_engine::choose::CostsChoice::Costs((0..options.optional.len()).collect()),
            ),
            _ => Driver::passive_answer(&decision),
        };
        driver.answer(answer)?;
    }
    panic!("{name} asked for one target only: {first:?}");
}

/// The steps after a move find the permanent the card became, and totals are of the dead.
#[test]
fn a_card_that_returned_gets_the_counter() -> Result<(), ScriptError> {
    let spirit = Arc::new(
        (*free_creature("Ghost", 1, 1))
            .clone()
            .with_subtype("Spirit"),
    );
    let mut driver = Driver::from_scenario(
        table(2)
            .battlefield(0, [ready(spirit), ready(island())])
            .hand(0, [strict("essence_flux")]),
    )?;
    let at = driver.target_named("Ghost")?;
    driver.cast_at("Essence Flux", &[at])?;
    run(&mut driver)?;
    assert_eq!(counters(&driver, "Ghost", &CounterKind::PlusOnePlusOne), 1);
    Ok(())
}

#[test]
fn creatures_that_die_together_are_added_up() -> Result<(), ScriptError> {
    let mut driver = Driver::from_scenario(
        table(2)
            .battlefield(
                0,
                [
                    ready(strict("the_skullspore_nexus")),
                    ready(bear()),
                    ready(free_creature("Ox", 5, 1)),
                ],
            )
            .hand(
                0,
                [spell(
                    "Sweep",
                    r#"{"Destroy":{"what":{"Each":[{"Type":"Creature"}]}}}"#,
                )],
            ),
    )?;
    driver.cast("Sweep")?;
    run(&mut driver)?;
    let token = characteristics(driver.state(), driver.id_of("Fungus Dinosaur")?).unwrap();
    assert_eq!((token.power, token.toughness), (Some(7), Some(7)));
    Ok(())
}

#[test]
fn a_found_equipment_attaches_as_it_enters() -> Result<(), ScriptError> {
    let mut driver = Driver::from_scenario(
        Scenario::new(2)
            .at(1, 0, Step::Main1)
            .library(0, [island(), strict("bonesplitter"), island()])
            .library(1, [island()])
            .battlefield(0, [ready(strict("armored_skyhunter"))]),
    )?;
    driver.pass_until(Step::DeclareAttackers)?;
    driver.attack(&[("Armored Skyhunter", 1)])?;
    run(&mut driver)?;
    let axe = driver.id_of("Bonesplitter")?;
    let on = driver
        .state()
        .object(axe)
        .unwrap()
        .permanent()
        .unwrap()
        .attached_to();
    assert_eq!(
        on.map(|host| host.id),
        Some(driver.id_of("Armored Skyhunter")?)
    );
    Ok(())
}

/// Abilities of cards in hand are no abilities of artifacts, creatures or enchantments on the battlefield.
#[test]
fn a_ban_on_abilities_of_creatures_leaves_cards_in_hand() -> Result<(), ScriptError> {
    let mut driver = Driver::from_scenario(
        table(2)
            .battlefield(0, [ready(strict("grand_abolisher"))])
            .battlefield(1, lands(3, swamp))
            .hand(1, [strict("gempalm_polluter")]),
    )?;
    driver.pass()?;
    assert_eq!(driver.offered_abilities("Gempalm Polluter")?.len(), 1);
    Ok(())
}

/// Every "when you unlock this door" of the cards and drafts names the door it is printed on.
#[test]
fn each_door_names_itself() {
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR"));
    let mut rooms = 0;
    for dir in [root.join("../mtg-cards/cards"), root.join("drafts")] {
        for entry in std::fs::read_dir(dir).unwrap() {
            let path = entry.unwrap().path();
            let Ok(text) = std::fs::read_to_string(&path) else {
                continue;
            };
            if !text.contains("\"door\"") {
                continue;
            }
            rooms += 1;
            let card: serde_json::Value = serde_json::from_str(&text).unwrap();
            let faces = card["faces"].as_array().unwrap();
            for (index, face) in faces.iter().enumerate() {
                let other = format!("\"door\":{}", 1 - index);
                assert!(!face.to_string().contains(&other), "{}", path.display());
            }
        }
    }
    assert!(rooms > 10, "only {rooms} Rooms were read");
}
