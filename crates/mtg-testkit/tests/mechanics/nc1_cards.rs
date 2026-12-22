//! Goal: eight Dune cards, Motivated Pony and Quicksilver Fountain play as printed at two to four seats: Shai-Hulud
//! searches once for each player who controlled a permanent it destroyed, Reverend Mother Jessica taps and goads
//! up to one weaker creature of each opponent and has prowess twice, Padishah Emperor Shaddam IV destroys only a
//! creature with the greatest power among the opponents', Mohiam mills a looked-at top card on request and plots
//! the nonland top cards it exiles, Motivated Pony untaps and pumps the attackers again only after a Food entered,
//! Quicksilver Fountain floods a land its active player chooses until every land is an Island, Muad'Dib plays the
//! top card only with delirium, Princess Irulan Corrino answers each player's second draw, Chani grants keywords
//! only for a Desert and Baron Vladimir Harkonnen draws for each nontoken creature an opponent sacrifices.
#![allow(clippy::unwrap_used, clippy::expect_used)]

use std::sync::Arc;

use mtg_cards::CardDefinition;
use mtg_cards::keyword::Keyword;
use mtg_cards::value::CounterKind;
use mtg_core::card::{CardType, Subtype, Supertype};
use mtg_core::ids::ObjectId;
use mtg_core::mana::ManaCost;
use mtg_engine::characteristics::characteristics;
use mtg_engine::choose::{CardsChoice, Target, TargetChoice, YesNoChoice};
use mtg_engine::decision::{Answer, Decision, DecisionKind, PayChoice, PriorityOptions};
use mtg_engine::effects::{Modification, Selector};
use mtg_engine::keywords::has_keyword;
use mtg_engine::object::PermanentState;
use mtg_engine::turn::Step;
use mtg_engine::zones::Zone;
use mtg_testkit::cards::{forest, free_creature, island, mountain, plains};
use mtg_testkit::corpus::card;
use mtg_testkit::{Driver, Scenario, ScriptError, ready};
use rstest::rstest;

use crate::common::{name_of, names, pid};

/// A corpus card for no mana.
fn free(name: &str) -> Arc<CardDefinition> {
    let mut definition = (*card(name).unwrap()).clone();
    definition.mana_cost = Some(ManaCost::parse("{0}").unwrap());
    Arc::new(definition)
}

/// A card with nothing but these types and subtypes, for no mana.
fn plain(name: &str, types: &[CardType], subtypes: &[&str]) -> Arc<CardDefinition> {
    let mut definition = CardDefinition::new(name).with_mana_cost(ManaCost::parse("{0}").unwrap());
    for kind in types {
        definition = definition.with_type(*kind);
    }
    for subtype in subtypes {
        definition = definition.with_subtype(*subtype);
    }
    Arc::new(definition)
}

/// The permanents of this name on the battlefield.
fn on_battlefield(driver: &Driver, name: &str) -> Vec<ObjectId> {
    let state = driver.state();
    state
        .zone(Zone::Battlefield)
        .iter()
        .copied()
        .filter(|id| name_of(state, *id) == name)
        .collect()
}

/// The one permanent of this name.
fn one(driver: &Driver, name: &str) -> ObjectId {
    let found = on_battlefield(driver, name);
    assert_eq!(found.len(), 1, "one {name}");
    found[0]
}

/// The power and toughness of a permanent.
fn size(driver: &Driver, id: ObjectId) -> (i32, i32) {
    let chars = characteristics(driver.state(), id).unwrap();
    (chars.power.unwrap(), chars.toughness.unwrap())
}

/// Whether the permanent is tapped.
fn tapped(driver: &Driver, id: ObjectId) -> bool {
    driver
        .state()
        .object(id)
        .and_then(|object| object.permanent())
        .is_some_and(PermanentState::tapped)
}

/// A player's life total.
fn life(driver: &Driver, seat: usize) -> i32 {
    driver.state().player(pid(seat)).unwrap().life()
}

/// Passes and answers until the stack is empty: `pick` answers a decision it knows, any other is answered passively and
/// mana is paid automatically. Returns the decisions `pick` answered, as the seat asked.
fn settle(
    driver: &mut Driver,
    mut pick: impl FnMut(&Driver, &Decision) -> Option<Answer>,
) -> Result<Vec<usize>, ScriptError> {
    let mut asked = Vec::new();
    for _ in 0..300 {
        let decision = driver.decision()?.clone();
        if matches!(decision.kind, DecisionKind::Priority(_))
            && driver.state().stack().is_empty()
            && driver.state().resolving().is_none()
        {
            return Ok(asked);
        }
        if let Some(answer) = pick(driver, &decision) {
            asked.push(decision.player.index());
            driver.answer(answer)?;
            continue;
        }
        match decision.kind {
            DecisionKind::Priority(_) => driver.pass()?,
            DecisionKind::PayMana(_) => driver.answer(Answer::PayMana(PayChoice::Auto))?,
            _ => driver.answer_passively()?,
        };
    }
    Err(ScriptError::Stuck("the stack".into()))
}

/// Answers a choice of targets with every legal one, a choice of cards with as many as it allows and "yes".
fn take_all(_: &Driver, decision: &Decision) -> Option<Answer> {
    match &decision.kind {
        DecisionKind::ChooseTargets(options) => Some(Answer::ChooseTargets(TargetChoice::Targets(
            options
                .legal
                .iter()
                .copied()
                .take(options.max as usize)
                .collect(),
        ))),
        DecisionKind::ChooseCards(options) => Some(Answer::ChooseCards(CardsChoice(
            options
                .from
                .iter()
                .copied()
                .take(options.max as usize)
                .collect(),
        ))),
        DecisionKind::YesNo(_) => Some(Answer::YesNo(YesNoChoice(true))),
        _ => None,
    }
}

#[rstest]
#[case::nothing(&[], 0)]
#[case::only_its_controller(&[0], 1)]
#[case::its_controller_and_one_opponent(&[0, 1], 2)]
#[case::one_opponent_twice(&[1, 1], 1)]
#[case::two_opponents(&[1, 2], 2)]
fn nc1_shai_hulud_searches_once_for_each_player_who_lost_a_permanent(
    #[values(3, 4)] seats: usize,
    #[case] relics: &[usize],
    #[case] searches: usize,
) -> Result<(), ScriptError> {
    let mut scenario = Scenario::new(seats).hand(0, [free("Shai-Hulud")]).library(
        0,
        [
            forest(),
            plain("Dune", &[CardType::Land], &["Desert"]),
            forest(),
            plain("Rock", &[CardType::Land], &[]),
        ],
    );
    for seat in 0..seats {
        let mine: Vec<_> = relics
            .iter()
            .filter(|owner| **owner == seat)
            .map(|_| ready(plain("Relic", &[CardType::Artifact], &[])))
            .collect();
        // An indestructible relic is not destroyed, so it counts nobody.
        let mut kept = vec![ready(Arc::new(
            CardDefinition::new("Shield")
                .with_type(CardType::Enchantment)
                .with_rules(serde_json::from_str(r#"{"Keyword":"Indestructible"}"#).unwrap()),
        ))];
        kept.extend(mine);
        scenario = scenario.battlefield(seat, kept);
    }
    let mut driver = Driver::from_scenario(scenario)?;
    driver.cast("Shai-Hulud")?;
    let mut offered = Vec::new();
    settle(&mut driver, |driver, decision| match &decision.kind {
        DecisionKind::ChooseCards(options) => {
            offered = options
                .from
                .iter()
                .map(|id| name_of(driver.state(), *id))
                .collect();
            offered.sort();
            assert_eq!((options.min, options.max as usize), (0, searches));
            take_all(driver, decision)
        }
        _ => None,
    })?;
    assert!(
        on_battlefield(&driver, "Relic").is_empty(),
        "every relic is destroyed"
    );
    assert_eq!(on_battlefield(&driver, "Shield").len(), seats);
    if searches > 0 {
        assert_eq!(
            offered,
            ["Dune", "Forest", "Forest"],
            "basic lands and Deserts"
        );
    }
    let found: Vec<ObjectId> = ["Dune", "Forest"]
        .iter()
        .flat_map(|name| on_battlefield(&driver, name))
        .collect();
    assert_eq!(found.len(), searches);
    assert!(
        found.iter().all(|id| tapped(&driver, *id)),
        "they enter tapped"
    );
    Ok(())
}

#[test]
fn nc1_shai_hulud_counts_a_token_its_controller_lost() -> Result<(), ScriptError> {
    let mut driver = Driver::from_scenario(
        Scenario::new(2)
            .hand(0, [free("Prosperous Innkeeper"), free("Shai-Hulud")])
            .library(0, [forest(), forest()]),
    )?;
    driver.cast("Prosperous Innkeeper")?;
    settle(&mut driver, |_, _| None)?;
    assert_eq!(on_battlefield(&driver, "Treasure").len(), 1);
    driver.cast("Shai-Hulud")?;
    settle(&mut driver, take_all)?;
    // The Treasure token ceased to exist, yet its controller was one player who controlled a destroyed permanent.
    assert!(
        on_battlefield(&driver, "Treasure").is_empty(),
        "the token is destroyed"
    );
    assert_eq!(on_battlefield(&driver, "Forest").len(), 1);
    Ok(())
}

/// Whether seat 0 goads the permanent.
fn goaded(driver: &Driver, id: ObjectId) -> bool {
    driver.state().effects().iter().any(|effect| {
        matches!(effect.modification, Modification::Goaded { by } if by == pid(0))
            && matches!(&effect.selector, Selector::Objects(objects) if objects.iter().any(|o| o.id == id))
    })
}

#[rstest]
fn nc1_jessica_taps_and_goads_one_weaker_creature_of_each_opponent(
    #[values(2, 3, 4)] seats: usize,
) -> Result<(), ScriptError> {
    let mut scenario = Scenario::new(seats)
        .at(2, 0, Step::DeclareAttackers)
        .battlefield(0, [ready(card("Reverend Mother Jessica").unwrap())]);
    for seat in 1..seats {
        scenario = scenario.battlefield(
            seat,
            [
                ready(free_creature("Elf", 1, 1)),
                ready(free_creature("Bear", 2, 2)),
                ready(free_creature("Ogre", 3, 3)),
            ],
        );
    }
    let mut driver = Driver::from_scenario(scenario)?;
    driver.attack(&[("Reverend Mother Jessica", 1)])?;
    let mut legal = Vec::new();
    settle(&mut driver, |driver, decision| match &decision.kind {
        DecisionKind::ChooseTargets(options) => {
            legal = options.legal.clone();
            assert_eq!((options.min, options.max as usize), (0, seats - 1));
            take_all(driver, decision)
        }
        _ => None,
    })?;
    let elves = on_battlefield(&driver, "Elf");
    let named: Vec<String> = legal
        .iter()
        .map(|target| match target {
            Target::Object(object) => name_of(driver.state(), object.id),
            Target::Player(_) => "a player".into(),
        })
        .collect();
    assert_eq!(
        named,
        vec!["Elf"; seats - 1],
        "only creatures with lesser power"
    );
    for elf in elves {
        assert!(tapped(&driver, elf) && goaded(&driver, elf));
    }
    for name in ["Bear", "Ogre"] {
        for id in on_battlefield(&driver, name) {
            assert!(!tapped(&driver, id) && !goaded(&driver, id), "{name}");
        }
    }
    Ok(())
}

#[test]
fn nc1_jessica_has_prowess_twice() -> Result<(), ScriptError> {
    let mut driver = Driver::from_scenario(
        Scenario::new(2)
            .battlefield(0, [ready(card("Reverend Mother Jessica").unwrap())])
            .hand(0, [plain("Trick", &[CardType::Instant], &[])]),
    )?;
    driver.cast("Trick")?;
    settle(&mut driver, |_, _| None)?;
    let jessica = one(&driver, "Reverend Mother Jessica");
    assert_eq!(size(&driver, jessica), (4, 4));
    Ok(())
}

#[rstest]
fn nc1_shaddam_destroys_a_creature_with_the_greatest_power_among_the_opponents(
    #[values(2, 3, 4)] seats: usize,
) -> Result<(), ScriptError> {
    let mut scenario = Scenario::new(seats).at(2, 0, Step::Main2).battlefield(
        0,
        [
            ready(card("Padishah Emperor Shaddam IV").unwrap()),
            ready(free_creature("Giant", 9, 9)),
        ],
    );
    for seat in 1..seats {
        let mut theirs = vec![ready(free_creature("Bear", 2, 2))];
        if seat == 1 || seat == 3 {
            theirs.push(ready(free_creature("Ogre", 5, 5)));
        }
        scenario = scenario.battlefield(seat, theirs);
    }
    let mut driver = Driver::from_scenario(scenario)?;
    driver.pass_until(Step::End)?;
    let mut legal = Vec::new();
    settle(&mut driver, |_, decision| match &decision.kind {
        DecisionKind::ChooseTargets(options) => {
            legal = options.legal.clone();
            Some(Answer::ChooseTargets(TargetChoice::Targets(vec![
                options.legal[0],
            ])))
        }
        _ => None,
    })?;
    let ogres = if seats == 4 { 2 } else { 1 };
    assert_eq!(legal.len(), ogres, "only the opponents' greatest power");
    assert_eq!(on_battlefield(&driver, "Ogre").len(), ogres - 1);
    assert_eq!(on_battlefield(&driver, "Giant").len(), 1);
    assert_eq!(on_battlefield(&driver, "Bear").len(), seats - 1);
    Ok(())
}

#[rstest]
#[case::paid(true)]
#[case::declined(false)]
fn nc1_shaddam_crowns_its_caster_and_pays_for_treasure_while_monarch(
    #[case] pays: bool,
) -> Result<(), ScriptError> {
    let mut driver = Driver::from_scenario(
        Scenario::new(2)
            .battlefield(0, [ready(free_creature("Bear", 2, 2))])
            .hand(0, [free("Padishah Emperor Shaddam IV"), free("Doom Blade")]),
    )?;
    driver.cast("Padishah Emperor Shaddam IV")?;
    settle(&mut driver, |_, _| None)?;
    assert_eq!(driver.state().monarch(), Some(pid(0)));
    let start = life(&driver, 0);
    let bear = driver.target_named("Bear")?;
    driver.cast_at("Doom Blade", &[bear])?;
    settle(&mut driver, |_, decision| match &decision.kind {
        DecisionKind::YesNo(_) => Some(Answer::YesNo(YesNoChoice(pays))),
        _ => None,
    })?;
    assert_eq!(on_battlefield(&driver, "Treasure").len(), usize::from(pays));
    assert_eq!(life(&driver, 0), start - i32::from(pays));
    Ok(())
}

#[rstest]
#[case::milled(true)]
#[case::kept(false)]
fn nc1_mohiam_looks_at_a_players_top_card_and_may_mill_it(
    #[case] mills: bool,
) -> Result<(), ScriptError> {
    let mut driver = Driver::from_scenario(
        Scenario::new(2)
            .battlefield(0, [ready(card("Mohiam, Imperial Truthsayer").unwrap())])
            .library(1, [free_creature("Top", 1, 1), forest()]),
    )?;
    driver.begin_activation("Mohiam, Imperial Truthsayer")?;
    settle(&mut driver, |driver, decision| match &decision.kind {
        DecisionKind::ChooseTargets(_) => Some(Answer::ChooseTargets(TargetChoice::Targets(vec![
            driver.target_player(1),
        ]))),
        DecisionKind::YesNo(_) => Some(Answer::YesNo(YesNoChoice(mills))),
        _ => None,
    })?;
    let graveyard = names(driver.state(), Zone::Graveyard(pid(1)));
    assert_eq!(graveyard.contains(&"Top".to_owned()), mills);
    assert_eq!(
        names(driver.state(), Zone::Library(pid(1))).len(),
        2 - usize::from(mills)
    );
    Ok(())
}

#[rstest]
#[case::paid(true)]
#[case::declined(false)]
fn nc1_mohiam_exiles_two_top_cards_and_plots_the_nonland_one(
    #[case] pays: bool,
) -> Result<(), ScriptError> {
    let mut driver = Driver::from_scenario(
        Scenario::new(3)
            .at(2, 0, Step::Main2)
            .battlefield(
                0,
                [
                    ready(card("Mohiam, Imperial Truthsayer").unwrap()),
                    ready(island()),
                    ready(island()),
                ],
            )
            .library(
                1,
                [
                    mtg_testkit::cards::creature("Pricey", 3, &[], 2, 2),
                    forest(),
                ],
            )
            .library(2, [forest(), forest()]),
    )?;
    let start = [life(&driver, 1), life(&driver, 2)];
    driver.pass_until(Step::End)?;
    settle(&mut driver, |driver, decision| match &decision.kind {
        DecisionKind::YesNo(_) => Some(Answer::YesNo(YesNoChoice(pays))),
        DecisionKind::ChooseTargets(_) => Some(Answer::ChooseTargets(TargetChoice::Targets(vec![
            driver.target_player(1),
            driver.target_player(2),
        ]))),
        _ => None,
    })?;
    let exiled: Vec<(String, bool)> = driver
        .state()
        .zone(Zone::Exile)
        .iter()
        .map(|id| {
            let object = driver.state().object(*id).unwrap();
            (name_of(driver.state(), *id), object.plotted().is_some())
        })
        .collect();
    if pays {
        assert_eq!(exiled.len(), 2, "{exiled:?}");
        assert!(exiled.contains(&("Pricey".to_owned(), true)), "{exiled:?}");
        assert!(exiled.contains(&("Forest".to_owned(), false)), "{exiled:?}");
        assert_eq!(
            [life(&driver, 1), life(&driver, 2)],
            [start[0] - 3, start[1]]
        );
    } else {
        assert!(exiled.is_empty(), "{exiled:?}");
        assert_eq!([life(&driver, 1), life(&driver, 2)], start);
    }
    Ok(())
}

#[rstest]
#[case::with_a_food(true, (6, 6), false)]
#[case::without_one(false, (4, 4), true)]
fn nc1_motivated_pony_untaps_and_pumps_again_after_a_food(
    #[values(2, 3)] seats: usize,
    #[case] food: bool,
    #[case] ogre: (i32, i32),
    #[case] stays_tapped: bool,
) -> Result<(), ScriptError> {
    let mut driver = Driver::from_scenario(
        Scenario::new(seats)
            .at(2, 0, Step::Main1)
            .battlefield(
                0,
                [
                    ready(card("Motivated Pony").unwrap()),
                    ready(free_creature("Ogre", 3, 3)),
                    ready(free_creature("Homebody", 1, 1)),
                ],
            )
            .hand(0, [plain("Snack", &[CardType::Artifact], &["Food"])]),
    )?;
    if food {
        driver.cast("Snack")?;
        settle(&mut driver, |_, _| None)?;
    }
    driver.pass_until(Step::DeclareAttackers)?;
    driver.attack(&[("Motivated Pony", 1), ("Ogre", 1)])?;
    settle(&mut driver, |_, _| None)?;
    let (pony, ogre_id) = (one(&driver, "Motivated Pony"), one(&driver, "Ogre"));
    assert_eq!(size(&driver, ogre_id), ogre);
    assert_eq!(size(&driver, pony), (ogre.0, ogre.1));
    assert_eq!(tapped(&driver, ogre_id), stays_tapped);
    assert_eq!(
        size(&driver, one(&driver, "Homebody")),
        (1, 1),
        "it did not attack"
    );
    Ok(())
}

/// The flood counters on a permanent.
fn floods(driver: &Driver, id: ObjectId) -> u32 {
    driver
        .state()
        .object(id)
        .and_then(|object| object.permanent())
        .map_or(0, |permanent| {
            permanent.counters_of(&CounterKind::Other("flood".to_owned()))
        })
}

/// Whether the permanent has the land type now, printed or given by an effect.
fn has_land_type(driver: &Driver, id: ObjectId, land_type: &str) -> bool {
    let state = driver.state();
    let printed = &state.object(id).unwrap().card().subtypes;
    characteristics(state, id)
        .unwrap()
        .has_subtype(printed, &Subtype(land_type.to_owned()))
}

#[test]
fn nc1_quicksilver_fountain_floods_a_land_of_each_active_player_until_all_are_islands()
-> Result<(), ScriptError> {
    let mut driver = Driver::from_scenario(
        Scenario::new(2)
            .at(1, 1, Step::End)
            .battlefield(
                0,
                [
                    ready(card("Quicksilver Fountain").unwrap()),
                    ready(forest()),
                ],
            )
            .battlefield(1, [ready(mountain()), ready(island())])
            .library(0, [plains(), plains(), plains()])
            .library(1, [plains(), plains(), plains()]),
    )?;
    let lands = [
        (one(&driver, "Forest"), "Forest"),
        (one(&driver, "Mountain"), "Mountain"),
    ];
    // Each upkeep its active player chooses one of their own non-Island lands.
    let mut chooser = Vec::new();
    for (turn, (land, printed)) in [2, 3].into_iter().zip(lands) {
        driver.idle_until(turn, Step::Upkeep)?;
        settle(&mut driver, |driver, decision| match &decision.kind {
            DecisionKind::ChooseTargets(options) => {
                chooser.push(decision.player.index());
                let ids: Vec<ObjectId> = options
                    .legal
                    .iter()
                    .filter_map(|target| match target {
                        Target::Object(object) => Some(object.id),
                        Target::Player(_) => None,
                    })
                    .collect();
                assert_eq!(ids, [land], "turn {turn}: only the {printed}");
                take_all(driver, decision)
            }
            _ => None,
        })?;
        assert_eq!(floods(&driver, land), 1);
        assert!(has_land_type(&driver, land, "Island") && !has_land_type(&driver, land, printed));
    }
    assert_eq!(chooser, [0, 1]);
    // At the end of the turn every land is an Island, so the counters go and the lands are what they were.
    driver.idle_until(4, Step::Upkeep)?;
    for (land, printed) in lands {
        assert_eq!(floods(&driver, land), 0);
        assert!(has_land_type(&driver, land, printed) && !has_land_type(&driver, land, "Island"));
    }
    Ok(())
}

/// The priority options of the deciding player.
fn options(driver: &Driver) -> PriorityOptions {
    match &driver.decision().unwrap().kind {
        DecisionKind::Priority(options) => (**options).clone(),
        other => panic!("priority expected, got {}", other.name()),
    }
}

#[rstest]
#[case::four_types(&[CardType::Land, CardType::Creature, CardType::Instant, CardType::Sorcery], true)]
#[case::three_types(&[CardType::Land, CardType::Creature, CardType::Instant], false)]
#[case::two_types_on_one_card(&[CardType::Artifact, CardType::Creature, CardType::Land, CardType::Land], false)]
fn nc1_muaddib_plays_the_top_card_only_with_delirium(
    #[case] kinds: &[CardType],
    #[case] plays: bool,
) -> Result<(), ScriptError> {
    let graveyard: Vec<_> = kinds
        .iter()
        .enumerate()
        .map(|(at, kind)| match (kind, kinds.get(at + 1)) {
            // An artifact creature counts two card types once.
            (CardType::Artifact, Some(CardType::Creature)) => {
                plain("Golem", &[CardType::Artifact, CardType::Creature], &[])
            }
            _ => plain(&format!("{kind:?}"), &[*kind], &[]),
        })
        .collect();
    for top in ["Bear", "Forest"] {
        let library = if top == "Bear" {
            free_creature("Bear", 2, 2)
        } else {
            forest()
        };
        let driver = Driver::from_scenario(
            Scenario::new(2)
                .at(2, 0, Step::Main1)
                .battlefield(0, [ready(card("Muad'Dib, Prophet Foretold").unwrap())])
                .graveyard(0, graveyard.clone())
                .library(0, [library, plains()]),
        )?;
        // The zone lists the bottom card first.
        let library = driver.state().zone(Zone::Library(pid(0))).to_vec();
        let (under, top_id) = (library[0], library[1]);
        assert_eq!(name_of(driver.state(), top_id), top);
        let options = options(&driver);
        let offered = |id| options.castable.contains(&id) || options.playable_lands.contains(&id);
        assert_eq!(offered(top_id), plays, "{top}");
        assert!(!offered(under), "only the top card");
    }
    Ok(())
}

#[rstest]
fn nc1_irulan_gains_on_her_second_draw_and_drains_the_drawing_opponent(
    #[values(2, 3, 4)] seats: usize,
) -> Result<(), ScriptError> {
    let mut scenario = Scenario::new(seats)
        .at(2, 0, Step::Main1)
        .battlefield(0, [ready(card("Princess Irulan Corrino").unwrap())]);
    for seat in 0..seats {
        scenario = scenario.library(seat, [forest(), forest(), forest(), forest()]);
    }
    let mut driver = Driver::from_scenario(scenario)?;
    let start: Vec<i32> = (0..seats).map(|seat| life(&driver, seat)).collect();
    driver.begin_activation("Princess Irulan Corrino")?;
    settle(&mut driver, |driver, decision| match &decision.kind {
        DecisionKind::ChooseTargets(_) => Some(Answer::ChooseTargets(TargetChoice::Targets(vec![
            driver.target_player(1),
        ]))),
        _ => None,
    })?;
    assert_eq!(life(&driver, 0), start[0] + 2, "her second card");
    assert_eq!(life(&driver, 1), start[1] - 2, "their second card");
    for (seat, before) in start.iter().enumerate().skip(2) {
        assert_eq!(life(&driver, seat), *before, "seat {seat} drew nothing");
    }
    assert_eq!(names(driver.state(), Zone::Hand(pid(1))).len(), 2);
    Ok(())
}

#[rstest]
#[case::a_desert("Dune", true)]
#[case::a_forest("Forest", false)]
fn nc1_chani_grants_keywords_only_for_a_desert(
    #[case] land: &str,
    #[case] granted: bool,
) -> Result<(), ScriptError> {
    let played = if land == "Dune" {
        plain("Dune", &[CardType::Land], &["Desert"])
    } else {
        forest()
    };
    let mut driver = Driver::from_scenario(
        Scenario::new(2)
            .at(2, 0, Step::Main1)
            .battlefield(
                0,
                [
                    ready(card("Chani, Blade of Sietch Tabr").unwrap()),
                    ready(free_creature("Bear", 2, 2)),
                ],
            )
            .hand(0, [forest(), played]),
    )?;
    // Chani lets a second land be played this turn.
    driver.play_land("Forest")?;
    settle(&mut driver, |driver, decision| match &decision.kind {
        DecisionKind::ChooseTargets(_) => Some(Answer::ChooseTargets(TargetChoice::Targets(vec![
            driver.target_named("Chani, Blade of Sietch Tabr").unwrap(),
        ]))),
        _ => None,
    })?;
    driver.play_land(land)?;
    settle(&mut driver, |driver, decision| match &decision.kind {
        DecisionKind::ChooseTargets(_) => Some(Answer::ChooseTargets(TargetChoice::Targets(vec![
            driver.target_named("Bear").unwrap(),
        ]))),
        _ => None,
    })?;
    let bear = one(&driver, "Bear");
    assert_eq!(size(&driver, bear), (3, 3), "a +1/+1 counter");
    for keyword in [Keyword::Vigilance, Keyword::Hexproof, Keyword::Haste] {
        assert_eq!(
            has_keyword(driver.state(), bear, &keyword),
            granted,
            "{keyword:?}"
        );
    }
    Ok(())
}

#[rstest]
fn nc1_baron_draws_for_each_nontoken_creature_an_opponent_sacrifices(
    #[values(2, 3)] seats: usize,
) -> Result<(), ScriptError> {
    let heir = Arc::new(
        CardDefinition::new("Heir")
            .with_type(CardType::Creature)
            .with_supertype(Supertype::Legendary)
            .with_power_toughness(1, 1),
    );
    let mut scenario = Scenario::new(seats)
        .at(2, 0, Step::Main1)
        .battlefield(
            0,
            [
                ready(card("Baron Vladimir Harkonnen").unwrap()),
                ready(heir),
            ],
        )
        .library(0, [forest(), forest(), forest()]);
    for seat in 1..seats {
        scenario = scenario.battlefield(seat, [ready(free_creature("Bear", 2, 2))]);
    }
    let mut driver = Driver::from_scenario(scenario)?;
    let (start, hand) = (
        life(&driver, 1),
        names(driver.state(), Zone::Hand(pid(0))).len(),
    );
    driver.begin_activation("Baron Vladimir Harkonnen")?;
    settle(&mut driver, |driver, decision| match &decision.kind {
        DecisionKind::ChooseTargets(_) => Some(Answer::ChooseTargets(TargetChoice::Targets(vec![
            driver.target_player(1),
        ]))),
        _ => None,
    })?;
    assert!(on_battlefield(&driver, "Heir").is_empty(), "the cost");
    assert_eq!(on_battlefield(&driver, "Bear").len(), seats - 2);
    assert_eq!(life(&driver, 1), start - 3);
    // Its own sacrifice is no opponent's; the opponent's Bear is.
    assert_eq!(names(driver.state(), Zone::Hand(pid(0))).len(), hand + 1);
    Ok(())
}
