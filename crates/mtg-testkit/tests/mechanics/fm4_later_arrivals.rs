//! Goal: a rule from a resolved spell that changes no characteristic and no controller reaches the objects that arrive after it, judged as they are when it is read (CR 611.2c): "creatures can't block this turn", "creatures you control must be blocked", "your lands don't untap"; the near misses stay with the objects named as it began: "those creatures", a power bonus, a chosen creature, and a spell exempted by name. X, the target player and the chosen exception are what the resolution made them, and the log replays to the live state.
#![allow(clippy::unwrap_used, clippy::expect_used)]

use mtg_core::card::CardType;
use mtg_engine::characteristics::characteristics;
use mtg_engine::decision::DecisionKind;
use mtg_engine::replay;
use mtg_engine::turn::Step;
use mtg_testkit::cards::{free_creature, island};
use mtg_testkit::{Driver, Scenario, ScriptError, ready, tapped};
use rstest::rstest;

use crate::common::spell;

const NONE: &str = "[]";
const PLAYER: &str = r#"[{"what":"Player"}]"#;
const CREATURE: &str = r#"[{"what":{"Object":[{"Type":"Creature"}]}}]"#;

/// An instant of seat `seat` that makes a creature token named Late with these keywords.
fn raise(keywords: &str) -> std::sync::Arc<mtg_cards::CardDefinition> {
    spell(
        "Raise",
        CardType::Instant,
        NONE,
        &format!(
            r#"[{{"CreateToken":{{"token":{{"Custom":{{"name":"Late","colors":[],"types":["Creature"],"subtypes":["Soldier"],"power":2,"toughness":2,"abilities":{keywords}}}}}}}}}]"#
        ),
    )
}

/// Seat 0 with an Attacker, seat 1 with Old (2/2): the trick `(targets, effects)` resolves for seat 0, aimed at seat 1 or
/// at Old, and then the creature Late arrives for seat `late`.
fn after(
    seats: usize,
    (targets, effects): (&str, &str),
    late: usize,
    keywords: &str,
) -> Result<Driver, ScriptError> {
    let mut scenario = Scenario::new(seats)
        .at(1, 0, Step::Main1)
        .battlefield(0, [ready(free_creature("Attacker", 3, 3))])
        .battlefield(1, [ready(free_creature("Old", 2, 2))])
        .hand(0, [spell("Trick", CardType::Instant, targets, effects)])
        .hand(late, [raise(keywords)]);
    for seat in 0..seats {
        scenario = scenario.library(seat, (0..8).map(|_| island()).collect::<Vec<_>>());
    }
    let setup = scenario.setup().unwrap();
    let mut driver = Driver::new(mtg_engine::engine::Engine::new(setup.clone()).unwrap())?;
    play_trick(&mut driver, targets)?;
    while driver.decision()?.player.index() != late {
        driver.pass()?;
    }
    driver.cast("Raise")?;
    settle(&mut driver)?;
    let replayed = replay(&setup, driver.engine().events()).unwrap();
    assert_eq!(
        replayed.state_hash(),
        driver.state().state_hash(),
        "the log replays"
    );
    Ok(driver)
}

/// Seat 0 casts the trick, aimed at seat 1 or at Old when it has a target, and it resolves.
fn play_trick(driver: &mut Driver, targets: &str) -> Result<(), ScriptError> {
    if targets == NONE {
        driver.cast("Trick")?;
    } else {
        let target = if targets == PLAYER {
            driver.target_player(1)
        } else {
            driver.target_named("Old")?
        };
        driver.cast_at("Trick", &[target])?;
    }
    settle(driver)
}

fn settle(driver: &mut Driver) -> Result<(), ScriptError> {
    while !driver.state().stack().is_empty() {
        driver.answer_passively()?;
    }
    Ok(())
}

/// The creatures seat 1 may block with, by name, when the Attacker attacks it.
fn blockers(driver: &mut Driver) -> Result<Vec<String>, ScriptError> {
    driver.pass_until(Step::DeclareAttackers)?;
    driver.attack(&[("Attacker", 1)])?;
    while driver.state().turn().step() == Step::DeclareAttackers {
        driver.pass()?;
    }
    let DecisionKind::DeclareBlockers(options) = &driver.decision()?.kind else {
        return Ok(Vec::new());
    };
    let mut names: Vec<String> = options
        .blockers
        .iter()
        .map(|blocker| {
            let object = driver.state().object(blocker.object).unwrap();
            object.card().name.clone()
        })
        .collect();
    names.sort();
    Ok(names)
}

#[rstest]
#[case::creatures((NONE, r#"[{"Continuous":{"affected":{"Each":[{"Type":"Creature"}]},"mods":["CantBlock"],"duration":"UntilEndOfTurn"}}]"#), "[]", &[])]
#[case::creatures_without_flying((NONE, r#"[{"Continuous":{"affected":{"Each":[{"Type":"Creature"},{"Not":{"HasKeyword":"Flying"}}]},"mods":["CantBlock"],"duration":"UntilEndOfTurn"}}]"#), "[]", &[])]
#[case::a_flier_arrives_among_those_without_flying((NONE, r#"[{"Continuous":{"affected":{"Each":[{"Type":"Creature"},{"Not":{"HasKeyword":"Flying"}}]},"mods":["CantBlock"],"duration":"UntilEndOfTurn"}}]"#), r#"[{"Keyword":"Flying"}]"#, &["Late"])]
#[case::creatures_target_player_controls((PLAYER, r#"[{"Continuous":{"affected":{"Each":[{"Type":"Creature"},{"ControlledBy":{"Target":0}}]},"mods":["CantBlock"],"duration":"UntilEndOfTurn"}}]"#), "[]", &[])]
#[case::creatures_you_control((NONE, r#"[{"Continuous":{"affected":{"Each":[{"Type":"Creature"},{"ControlledBy":"You"}]},"mods":["CantBlock"],"duration":"UntilEndOfTurn"}}]"#), "[]", &["Late", "Old"])]
#[case::other_creatures((CREATURE, r#"[{"Continuous":{"affected":{"Each":[{"Type":"Creature"},{"Not":{"Is":{"Target":0}}}]},"mods":["CantBlock"],"duration":"UntilEndOfTurn"}}]"#), "[]", &["Old"])]
#[case::the_target((CREATURE, r#"[{"Continuous":{"affected":{"Target":0},"mods":["CantBlock"],"duration":"UntilEndOfTurn"}}]"#), "[]", &["Late"])]
#[case::those_creatures((NONE, r#"[{"Bind":{"what":{"Each":[{"Type":"Creature"}]},"as":"those"}},{"Continuous":{"affected":{"Bound":"those"},"mods":["CantBlock"],"duration":"UntilEndOfTurn"}}]"#), "[]", &["Late"])]
#[case::a_power_as_it_was_counted((NONE, r#"[{"Continuous":{"affected":{"Each":[{"Type":"Creature"},{"Compare":{"stat":"Power","op":"Le","to":{"Count":[{"Type":"Creature"}]}}}]},"mods":["CantBlock"],"duration":"UntilEndOfTurn"}}]"#), "[]", &[])]
#[case::a_power_the_newcomer_exceeds((NONE, r#"[{"Continuous":{"affected":{"Each":[{"Type":"Creature"},{"Compare":{"stat":"Power","op":"Le","to":1}}]},"mods":["CantBlock"],"duration":"UntilEndOfTurn"}}]"#), "[]", &["Late", "Old"])]
#[case::granting_the_ability_to_those_there((NONE, r#"[{"Continuous":{"affected":{"Each":[{"Type":"Creature"}]},"mods":[{"GrantAbility":{"Static":{"affected":"This","mods":["CantBlock"]}}}],"duration":"UntilEndOfTurn"}}]"#), "[]", &["Late"])]
fn a_creature_that_arrives_later_is_held_by_a_rule_and_not_by_a_change_of_the_creatures(
    #[case] trick: (&str, &str),
    #[case] keywords: &str,
    #[case] may_block: &[&str],
    #[values(2, 4)] seats: usize,
) -> Result<(), ScriptError> {
    let mut driver = after(seats, trick, 1, keywords)?;
    assert_eq!(blockers(&mut driver)?, may_block);
    Ok(())
}

#[rstest]
fn a_bonus_and_the_rule_beside_it_each_take_their_own_creatures() -> Result<(), ScriptError> {
    let mut driver = after(
        2,
        (
            NONE,
            r#"[{"Continuous":{"affected":{"Each":[{"Type":"Creature"},{"ControlledBy":"Opponents"}]},"mods":[{"ModifyPT":{"power":3,"toughness":3}}],"duration":"UntilEndOfTurn"}},{"Rule":{"rule":{"MustBlock":{"Each":[{"Type":"Creature"},{"ControlledBy":"Opponents"}]}},"duration":"UntilEndOfTurn"}}]"#,
        ),
        1,
        NONE,
    )?;
    let power = |driver: &Driver, name: &str| {
        characteristics(driver.state(), driver.id_of(name).unwrap())
            .unwrap()
            .power
    };
    assert_eq!(power(&driver, "Old"), Some(5));
    assert_eq!(
        power(&driver, "Late"),
        Some(2),
        "the bonus is for those there"
    );
    blockers(&mut driver)?;
    let DecisionKind::DeclareBlockers(options) = &driver.decision()?.kind else {
        panic!("seat 1 was expected to declare blockers");
    };
    assert_eq!(options.required.len(), 2, "both must block");
    Ok(())
}

#[rstest]
#[case::your_lands("You", 0, true)]
#[case::the_target_players("Target", 1, true)]
fn a_hold_on_a_players_lands_lasts_one_untap_step_and_takes_the_land_that_came_later(
    #[case] whose: &str,
    #[case] seat: usize,
    #[case] held: bool,
) -> Result<(), ScriptError> {
    let (targets, who) = if whose == "You" {
        (NONE, r#""You""#)
    } else {
        (PLAYER, r#"{"Target":0}"#)
    };
    let hold = format!(
        r#"[{{"Continuous":{{"affected":{{"Each":[{{"Type":"Land"}},{{"ControlledBy":{who}}}]}},"mods":["DoesntUntap"],"duration":"NextUntapStep"}}}}]"#
    );
    // The land is put onto the battlefield tapped, with nothing for the hold to name as it began.
    let fetch = spell(
        "Fetch",
        CardType::Instant,
        NONE,
        r#"[{"CreateToken":{"token":{"Custom":{"name":"Late","colors":[],"types":["Land"]}},"tapped":true}}]"#,
    );
    let mut hands = [
        vec![spell("Trick", CardType::Instant, targets, &hold)],
        vec![],
    ];
    hands[seat].push(fetch);
    let mut scenario = Scenario::new(2)
        .at(1, 0, Step::Main1)
        .battlefield(1 - seat, [tapped(island())])
        .hand(0, hands[0].clone())
        .hand(1, hands[1].clone());
    for player in 0..2 {
        scenario = scenario.library(player, (0..8).map(|_| island()).collect::<Vec<_>>());
    }
    let mut driver = Driver::from_scenario(scenario)?;
    play_trick(&mut driver, targets)?;
    while driver.decision()?.player.index() != seat {
        driver.pass()?;
    }
    driver.cast("Fetch")?;
    settle(&mut driver)?;
    let is_tapped = |driver: &Driver| {
        let late = driver.id_of("Late").unwrap();
        let object = driver.state().object(late).unwrap();
        object.permanent().unwrap().tapped()
    };
    let turn = if seat == 0 { 3 } else { 2 };
    driver.idle_until(turn, Step::Upkeep)?;
    assert_eq!(is_tapped(&driver), held);
    driver.idle_until(turn + 2, Step::Upkeep)?;
    assert!(!is_tapped(&driver), "the hold was for one untap step");
    assert!(driver.state().effects().is_empty(), "nothing is left of it");
    Ok(())
}

#[test]
fn a_bonus_and_a_restriction_of_one_effect_each_take_their_own_creatures() -> Result<(), ScriptError>
{
    let mut driver = after(
        2,
        (
            NONE,
            r#"[{"Continuous":{"affected":{"Each":[{"Type":"Creature"},{"ControlledBy":"Opponents"}]},"mods":[{"ModifyPT":{"power":3,"toughness":3}},"CantBlock"],"duration":"UntilEndOfTurn"}}]"#,
        ),
        1,
        NONE,
    )?;
    for (name, power) in [("Old", 5), ("Late", 2)] {
        let traits = characteristics(driver.state(), driver.id_of(name)?).unwrap();
        assert_eq!(traits.power, Some(power), "{name}");
    }
    assert!(blockers(&mut driver)?.is_empty(), "neither may block");
    Ok(())
}

#[rstest]
#[case::two_blockers_or_none(r#"{"MinBlockers":2}"#, &[])]
#[case::fliers_only(r#"{"CanBlockOnly":[{"HasKeyword":"Flying"}]}"#, &[])]
#[case::no_restriction_of_a_vanilla_blocker(r#"{"CantBeBlockedBy":[{"HasKeyword":"Flying"}]}"#, &["Late"])]
fn the_other_restrictions_reach_later_arrivals_too(
    #[case] restriction: &str,
    #[case] may_block: &[&str],
) -> Result<(), ScriptError> {
    // Nothing is in the group as the effect begins: the attacker or the blocker arrives later.
    let blocks = restriction.contains("CanBlockOnly");
    let whose = if blocks { "Opponents" } else { "You" };
    let effects = format!(
        r#"[{{"Continuous":{{"affected":{{"Each":[{{"Type":"Creature"}},{{"ControlledBy":"{whose}"}}]}},"mods":[{restriction}],"duration":"UntilEndOfTurn"}}}}]"#
    );
    let arrives = |name: &str| {
        spell(
            "Raise",
            CardType::Instant,
            NONE,
            &format!(
                r#"[{{"CreateToken":{{"token":{{"Custom":{{"name":"{name}","colors":[],"types":["Creature"],"subtypes":["Soldier"],"power":2,"toughness":2,"abilities":[{{"Keyword":"Haste"}}]}}}}}}}}]"#
            ),
        )
    };
    let (mut attacker, mut blocker) = (vec![], vec![]);
    let mut hands = [
        vec![spell("Trick", CardType::Instant, NONE, &effects)],
        vec![],
    ];
    if blocks {
        attacker.push(ready(free_creature("Attacker", 3, 3)));
        hands[1].push(arrives("Late"));
    } else {
        blocker.push(ready(free_creature("Late", 2, 2)));
        hands[0].push(arrives("Attacker"));
    }
    let [mine, theirs] = hands;
    let mut scenario = Scenario::new(2)
        .at(1, 0, Step::Main1)
        .battlefield(0, attacker)
        .battlefield(1, blocker)
        .hand(0, mine)
        .hand(1, theirs);
    for seat in 0..2 {
        scenario = scenario.library(seat, (0..8).map(|_| island()).collect::<Vec<_>>());
    }
    let mut driver = Driver::from_scenario(scenario)?;
    play_trick(&mut driver, NONE)?;
    if blocks {
        driver.pass()?;
    }
    driver.cast("Raise")?;
    settle(&mut driver)?;
    assert_eq!(blockers(&mut driver)?, may_block);
    Ok(())
}
