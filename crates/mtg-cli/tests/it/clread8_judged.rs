//! Goal: drafts a reading of the plays 757 to 914 found playing other than printed play as printed, one scenario table per cause: what a card returns as it is from the moment it enters, a permission that works once each turn and what follows its use, the turn a card went into exile, whose next spell a rule waits for, who chooses and in which order, and the single faults of the drafts around them.
#![allow(clippy::unwrap_used, clippy::expect_used)]

use std::sync::Arc;

use mtg_cards::CardDefinition;
use mtg_cards::ability::Ability;
use mtg_cards::keyword::Keyword;
use mtg_cards::value::CounterKind;
use mtg_core::card::{CardType, Supertype};
use mtg_core::color::Color;
use mtg_core::ids::{ObjectId, PlayerId};
use mtg_core::mana::ManaType;
use mtg_engine::characteristics::{characteristics, has_supertype};
use mtg_engine::choose::{CardsChoice, ModeChoice, NumberChoice, OptionChoice, TargetChoice};
use mtg_engine::decision::{Answer, DecisionKind};
use mtg_engine::keywords::keywords_of;
use mtg_engine::turn::Step;
use mtg_engine::zones::Zone;
use mtg_testkit::cards::{cost, creature, forest, instant, island, mountain, swamp};
use mtg_testkit::{Driver, ScriptError, ready, tapped as tapped_land, with_counters};
use rstest::rstest;

use crate::rk3_judged::{
    all, artifact, bear, counters, hand, held, lands, life, named, pid, run, run_with, spell,
    strict, table, tapped,
};

/// The draft or card `slug` with a mana cost of {0}.
fn free(slug: &str) -> Arc<CardDefinition> {
    Arc::new((*strict(slug)).clone().with_mana_cost(cost(0, &[])))
}

/// A permanent of the type with one ability, as JSON.
fn with_rules(name: &str, kind: CardType, ability: &str) -> Arc<CardDefinition> {
    let ability: Ability = serde_json::from_str(ability).unwrap();
    Arc::new(
        CardDefinition::new(name)
            .with_type(kind)
            .with_mana_cost(cost(1, &[]))
            .with_power_toughness(1, 1)
            .with_rules(ability),
    )
}

/// An enchantment that gains its controller 1 life whenever a permanent the selector matches enters.
fn watcher(entering: &str) -> Arc<CardDefinition> {
    with_rules(
        "Watcher",
        CardType::Enchantment,
        &format!(
            r#"{{"Triggered":{{"when":{{"ZoneChange":{{"what":{entering},"to":"Battlefield"}}}},"effects":[{{"GainLife":{{"amount":1}}}}]}}}}"#
        ),
    )
}

fn castable(driver: &Driver, card: ObjectId) -> bool {
    match &driver.decision().unwrap().kind {
        DecisionKind::Priority(options) => options.castable.contains(&card),
        other => panic!("no priority: {other:?}"),
    }
}

const DOOM: &str = r#"{"Destroy":{"what":{"Each":[{"Type":"Creature"}]}}}"#;

/// "It's an Angel in addition to its other types": a card returned is so as it enters, seen by what triggers on it.
#[rstest]
#[case::angel(
    "valkyries_call",
    r#"[{"Subtype":"Angel"},{"HasKeyword":"Flying"}]"#,
    1
)]
#[case::no_plain_creature(
    "valkyries_call",
    r#"[{"Type":"Creature"},{"Not":{"Subtype":"Angel"}}]"#,
    0
)]
#[case::spirit("fang_rokus_companion", r#"[{"Subtype":"Spirit"}]"#, 1)]
#[case::land("princess_yue", r#"[{"Type":"Land"}]"#, 1)]
#[case::no_creature("princess_yue", r#"[{"Type":"Creature"}]"#, 0)]
#[case::cyberman("missy", r#"[{"Type":"Artifact"},{"Subtype":"Cyberman"}]"#, 1)]
#[case::food(
    "supper_for_spiders",
    r#"[{"Subtype":"Food"},{"Not":{"Type":"Creature"}}]"#,
    1
)]
fn clread8_a_returned_card_enters_as_what_it_is(
    #[case] slug: &str,
    #[case] entering: &str,
    #[case] gained: i32,
) -> Result<(), ScriptError> {
    let mut scenario = table(2);
    let doom = spell("Doom", DOOM);
    scenario = match slug {
        "supper_for_spiders" => scenario
            .battlefield(0, [ready(watcher(entering))])
            .battlefield(1, [ready(bear())])
            .hand(0, [doom, free(slug)]),
        "fang_rokus_companion" | "princess_yue" => scenario
            .battlefield(0, [ready(watcher(entering)), ready(strict(slug))])
            .hand(0, [doom]),
        "missy" => scenario
            .battlefield(0, [ready(watcher(entering)), ready(strict(slug)), ready(bear())])
            .hand(
                0,
                [spell(
                    "Doom",
                    r#"{"Destroy":{"what":{"Each":[{"Type":"Creature"},{"Not":{"Supertype":"Legendary"}}]}}}"#,
                )],
            ),
        _ => scenario
            .battlefield(0, [ready(watcher(entering)), ready(strict(slug)), ready(bear())])
            .hand(0, [doom]),
    };
    let mut driver = Driver::from_scenario(scenario)?;
    driver.cast("Doom")?;
    run(&mut driver)?;
    if slug == "supper_for_spiders" {
        driver.cast("Supper for Spiders")?;
        run(&mut driver)?;
    }
    assert_eq!(life(&driver, 0), 20 + gained);
    Ok(())
}

/// What the returned card still is, its counters and the way it lies.
#[test]
fn clread8_princess_yue_is_a_land_named_moon() -> Result<(), ScriptError> {
    let mut driver = Driver::from_scenario(
        table(2)
            .battlefield(0, [ready(strict("princess_yue"))])
            .hand(0, [spell("Doom", DOOM)]),
    )?;
    let yue = driver.id_of("Princess Yue")?;
    driver.cast("Doom")?;
    run(&mut driver)?;
    assert!(tapped(&driver, yue));
    let is = characteristics(driver.state(), yue).unwrap();
    assert!(is.types.contains(CardType::Land) && !is.types.contains(CardType::Creature));
    assert!(has_supertype(driver.state(), yue, Supertype::Legendary));
    assert_eq!(is.name_for("Princess Yue"), "Moon");
    // She was no creature the second time, so she stays away.
    Ok(())
}

/// "If it's an artifact creature card, return it. Otherwise, it's a 3/3 Robot artifact creature with flying."
#[rstest]
#[case::a_plain_artifact(false, 3, true)]
#[case::an_artifact_creature(true, 1, false)]
fn clread8_brilliance_unleashed_makes_a_robot_of_what_was_none(
    #[case] creature_card: bool,
    #[case] power: i32,
    #[case] flies: bool,
) -> Result<(), ScriptError> {
    let cog = if creature_card {
        Arc::new(
            (*artifact("Cog"))
                .clone()
                .with_type(CardType::Creature)
                .with_power_toughness(1, 1),
        )
    } else {
        artifact("Cog")
    };
    let mut driver = Driver::from_scenario(
        table(2)
            .graveyard(0, [cog])
            .hand(0, [free("brilliance_unleashed")]),
    )?;
    driver.begin_cast("Brilliance Unleashed")?;
    run_with(&mut driver, |_, kind| match kind {
        DecisionKind::ChooseMode(_) => Some(Answer::ChooseMode(ModeChoice::Modes(vec![1]))),
        _ => None,
    })?;
    let cog = driver.id_of("Cog")?;
    assert_eq!(
        driver.state().object(cog).unwrap().zone(),
        Zone::Battlefield
    );
    let is = characteristics(driver.state(), cog).unwrap();
    assert_eq!(is.power, Some(power));
    assert_eq!(
        keywords_of(driver.state(), cog).contains(&&Keyword::Flying),
        flies
    );
    Ok(())
}

/// Drana's creature enters as a Vampire with the additional counter.
#[rstest]
#[case::a_vampire(r#"[{"Subtype":"Vampire"}]"#, 1)]
#[case::never_without(r#"[{"Not":{"Subtype":"Vampire"}}]"#, 0)]
fn clread8_drana_returns_a_vampire(
    #[case] entering: &str,
    #[case] gained: i32,
) -> Result<(), ScriptError> {
    let mut driver = Driver::from_scenario(
        table(2)
            .battlefield(
                0,
                [
                    ready(strict("drana_the_last_bloodchief")),
                    ready(watcher(entering)),
                ],
            )
            .graveyard(0, [bear()]),
    )?;
    driver.pass_until(Step::DeclareAttackers)?;
    driver.attack(&[("Drana, the Last Bloodchief", 1)])?;
    run(&mut driver)?;
    assert_eq!(life(&driver, 0), 20 + gained);
    assert_eq!(counters(&driver, "Bear", &CounterKind::PlusOnePlusOne), 1);
    Ok(())
}

/// "During each player's turn, that player may ...": one card a turn, the active player alone, and with Share the Spoils
/// the top card of their library follows.
#[rstest]
#[case::share("share_the_spoils", 1)]
#[case::ian("ian_malcolm_chaotician", 0)]
fn clread8_one_card_each_turn_through_the_permission(
    #[case] slug: &str,
    #[case] follows: usize,
    #[values(1, 2)] turn: u32,
) -> Result<(), ScriptError> {
    let active = usize::try_from(turn).unwrap() - 1;
    // Two cards of the other player lie exiled with it, both free to cast.
    let exile = r#"{"Exile":{"what":{"Each":[{"In":"Graveyard"}]}}}"#;
    let mut source = (*strict(slug)).clone();
    let gives: Ability = serde_json::from_str(&format!(
        r#"{{"Activated":{{"cost":[{{"Mana":"{{0}}"}}],"effects":[{exile}]}}}}"#
    ))
    .unwrap();
    source = source.with_rules(gives);
    let name = source.name.clone();
    let balm = || spell("Balm", r#"{"GainLife":{"amount":1}}"#);
    let mut driver = Driver::from_scenario(
        table(2)
            .battlefield(0, [ready(Arc::new(source))])
            .graveyard(1 - active, [balm(), balm()]),
    )?;
    driver.begin_activation(&name)?;
    run(&mut driver)?;
    driver.idle_until(turn, Step::Main1)?;
    while driver.decision()?.player != pid(active) {
        driver.pass()?;
    }
    let cards = all(&driver, Zone::Exile, "Balm");
    assert_eq!(cards.len(), 2);
    assert!(
        cards.iter().all(|card| castable(&driver, *card)),
        "both are offered"
    );
    let library = |driver: &Driver| driver.state().zone(Zone::Library(pid(active))).len();
    let before = library(&driver);
    driver.cast("Balm")?;
    run(&mut driver)?;
    assert_eq!(
        before - library(&driver),
        follows,
        "the top card follows the use"
    );
    let left: Vec<ObjectId> = all(&driver, Zone::Exile, "Balm");
    assert_eq!(left.len(), 1);
    assert!(!castable(&driver, left[0]), "only one a turn");
    Ok(())
}

/// A land played through the permission counts as its use, a card from the hand does not.
#[rstest]
#[case::from_exile(true, 1)]
#[case::from_hand(false, 0)]
fn clread8_a_land_played_from_the_spoils_uses_the_permission(
    #[case] spoils: bool,
    #[case] follows: usize,
) -> Result<(), ScriptError> {
    let mut driver = Driver::from_scenario(
        table(2)
            .library(
                0,
                [if spoils { forest() } else { island() }, island(), island()],
            )
            .library(1, [bear(), island()])
            .hand(0, [free("share_the_spoils"), mountain()]),
    )?;
    driver.cast("Share the Spoils")?;
    run(&mut driver)?;
    let before = driver.state().zone(Zone::Library(pid(0))).len();
    driver.play_land(if spoils { "Forest" } else { "Mountain" })?;
    run(&mut driver)?;
    let after = driver.state().zone(Zone::Library(pid(0))).len();
    assert_eq!(before - after, follows);
    Ok(())
}

/// "Exiled with Maralen this turn": the card counts from the turn it went into exile, on every turn, once.
#[test]
fn clread8_maralen_casts_one_card_exiled_this_turn() -> Result<(), ScriptError> {
    let balm = || spell("Balm", r#"{"GainLife":{"amount":1}}"#);
    let mut driver = Driver::from_scenario(
        table(2)
            .library(1, [balm(), balm(), island(), island(), island()])
            .hand(0, [free("maralen_fae_ascendant")]),
    )?;
    driver.cast("Maralen, Fae Ascendant")?;
    run(&mut driver)?;
    let cards = all(&driver, Zone::Exile, "Balm");
    assert_eq!(cards.len(), 2);
    assert!(cards.iter().all(|card| castable(&driver, *card)));
    driver.cast("Balm")?;
    run(&mut driver)?;
    assert_eq!(life(&driver, 0), 21);
    let left = all(&driver, Zone::Exile, "Balm")[0];
    assert!(!castable(&driver, left), "once each turn");
    driver.idle_until(3, Step::Main1)?;
    assert!(!castable(&driver, left), "exiled on an earlier turn");
    Ok(())
}

/// Banon reaches a creature card put into the graveyard this turn from anywhere but the battlefield.
#[rstest]
#[case::discarded(r#"{"Discard":{}}"#, true)]
#[case::died(DOOM, false)]
#[case::long_there(r#"{"GainLife":{"amount":1}}"#, false)]
fn clread8_banon_casts_what_went_there_this_turn(
    #[case] step: &str,
    #[case] open: bool,
) -> Result<(), ScriptError> {
    let elf = || creature("Elf", 0, &[], 1, 1);
    let died = step == DOOM;
    let mut scenario = table(2);
    let mut banon = (*strict("banon_the_returners_leader")).clone();
    banon = banon.with_power_toughness(1, 3);
    scenario = if died {
        // The creature dies; Banon stays.
        scenario
            .battlefield(0, [ready(Arc::new(banon)), ready(elf())])
            .hand(0, [spell("Step", r#"{"Destroy":{"what":{"Each":[{"Type":"Creature"},{"Not":{"Supertype":"Legendary"}}]}}}"#)])
    } else if open {
        scenario
            .battlefield(0, [ready(Arc::new(banon))])
            .hand(0, [spell("Step", step), elf()])
    } else {
        scenario
            .battlefield(0, [ready(Arc::new(banon))])
            .graveyard(0, [elf()])
            .hand(0, [spell("Step", step)])
    };
    let mut driver = Driver::from_scenario(scenario)?;
    driver.cast("Step")?;
    run(&mut driver)?;
    let card = all(&driver, Zone::Graveyard(pid(0)), "Elf")[0];
    assert_eq!(castable(&driver, card), open);
    Ok(())
}

/// "The next spell they cast this turn has cascade": the player targeted, whoever activated it.
#[rstest]
#[case::the_other_player(1, 1)]
#[case::yourself(0, 0)]
fn clread8_the_next_spell_of_the_player_named(
    #[case] target: usize,
    #[case] caster: usize,
    #[values(2, 3)] seats: usize,
) -> Result<(), ScriptError> {
    let rule = r#"{"Spell":{"targets":[{"what":"Player"}],"effects":[{"Rule":{"rule":{"NextSpell":{"who":{"Target":0},"benefit":{"Keyword":"Cascade"}}},"duration":"UntilEndOfTurn"}}]}}"#;
    let gives: Ability = serde_json::from_str(rule).unwrap();
    let gift = Arc::new(
        CardDefinition::new("Gift")
            .with_type(CardType::Instant)
            .with_mana_cost(cost(0, &[]))
            .with_rules(gives),
    );
    let balm = |name: &str, value: u32| {
        let gains: Ability =
            serde_json::from_str(r#"{"Spell":{"effects":[{"GainLife":{"amount":1}}]}}"#).unwrap();
        Arc::new(
            CardDefinition::new(name)
                .with_type(CardType::Instant)
                .with_mana_cost(cost(value, &[]))
                .with_rules(gains),
        )
    };
    let mut gift = Some(gift);
    let mut scenario = table(seats);
    for seat in 0..seats {
        scenario = scenario
            .battlefield(seat, lands(4, island))
            .library(seat, [balm("Small", 1), balm("Small", 1), island()])
            .hand(
                seat,
                gift.take()
                    .into_iter()
                    .chain([balm("Large", 2), balm("Large", 2)]),
            );
    }
    let mut driver = Driver::from_scenario(scenario)?;
    let at = driver.target_player(target);
    driver.cast_at("Gift", &[at])?;
    run(&mut driver)?;
    let mut order = vec![caster, 1 - caster];
    order.sort_unstable();
    // Each of the two casts two large spells; only the first of the player named cascades.
    for seat in order {
        for _ in 0..2 {
            while driver.decision()?.player != pid(seat) {
                driver.pass()?;
            }
            driver.cast("Large")?;
            run(&mut driver)?;
        }
    }
    for seat in 0..2 {
        assert_eq!(
            life(&driver, seat),
            22 + i32::from(seat == target),
            "seat {seat}"
        );
    }
    Ok(())
}

/// "Each opponent who cast a spell this turn can't attack": the one who cast, not the one attacked.
#[rstest]
#[case::cast_none(None, true)]
#[case::cast_one(Some(1), false)]
#[case::another_did(Some(0), true)]
fn clread8_an_opponent_who_cast_cannot_attack(
    #[case] who: Option<usize>,
    #[case] attacks: bool,
) -> Result<(), ScriptError> {
    let balm = || spell("Balm", r#"{"GainLife":{"amount":1}}"#);
    let mut driver = Driver::from_scenario(
        table(3)
            .at(1, 1, Step::Main1)
            .battlefield(0, [ready(strict("angelic_arbiter"))])
            .battlefield(1, [ready(bear())])
            .hand(0, [balm()])
            .hand(1, [balm()]),
    )?;
    if let Some(seat) = who {
        while driver.decision()?.player != pid(seat) {
            driver.pass()?;
        }
        driver.cast("Balm")?;
        run(&mut driver)?;
    }
    let asked = driver.pass_until(Step::DeclareAttackers).is_ok()
        && matches!(&driver.decision()?.kind, DecisionKind::DeclareAttackers(_));
    let fits = asked && driver.attack(&[("Bear", 2)]).is_ok();
    assert_eq!(fits, attacks);
    Ok(())
}

/// The controller of Radiant Lotus names the color; the target player gets three mana for each artifact.
#[rstest]
#[case::one(1)]
#[case::two(2)]
fn clread8_radiant_lotus_asks_its_controller(#[case] sacrificed: usize) -> Result<(), ScriptError> {
    let mut driver = Driver::from_scenario(table(2).battlefield(
        0,
        [
            ready(strict("radiant_lotus")),
            ready(artifact("Cog")),
            ready(artifact("Cog")),
        ],
    ))?;
    driver.begin_activation("Radiant Lotus")?;
    let x = u32::try_from(sacrificed).unwrap();
    let mut chose = 0;
    for _ in 0..40 {
        let decision = driver.decision()?.clone();
        if matches!(decision.kind, DecisionKind::Priority(_)) && driver.state().stack().is_empty() {
            break;
        }
        let answer = match &decision.kind {
            DecisionKind::ChooseNumber(_) => Answer::ChooseNumber(NumberChoice::Number(x)),
            DecisionKind::ChooseTargets(_) => {
                Answer::ChooseTargets(TargetChoice::Targets(vec![driver.target_player(1)]))
            }
            DecisionKind::ChooseCards(options) => {
                Answer::ChooseCards(CardsChoice(options.from[..options.min as usize].to_vec()))
            }
            DecisionKind::ChooseOption(options) => {
                assert_eq!(decision.player, pid(0), "the controller chooses the color");
                assert_eq!(options.options.len(), 5);
                chose += 1;
                Answer::ChooseOption(OptionChoice(3))
            }
            _ => Driver::passive_answer(&decision),
        };
        driver.answer(answer)?;
    }
    assert_eq!(chose, 1);
    let pool = driver.state().player(pid(1)).unwrap().mana().clone();
    assert_eq!(pool.total(), 3 * x, "{pool:?}");
    Ok(())
}

/// Vial Smasher's damage goes to the opponent, or to a planeswalker of theirs its controller names.
#[rstest]
#[case::the_player(false, 17, 5)]
#[case::the_walker(true, 20, 2)]
fn clread8_vial_smasher_may_hit_a_planeswalker(
    #[case] walker: bool,
    #[case] left: i32,
    #[case] loyalty: u32,
) -> Result<(), ScriptError> {
    let mut driver = Driver::from_scenario(
        table(2)
            .battlefield(
                0,
                [ready(strict("vial_smasher_the_fierce"))]
                    .into_iter()
                    .chain(lands(3, island)),
            )
            .battlefield(
                1,
                [with_counters(
                    ready(mtg_testkit::cards::walker("Sage", 3)),
                    CounterKind::Loyalty,
                    5,
                )],
            )
            .hand(0, [instant("Idea", 3, &[])]),
    )?;
    driver.cast("Idea")?;
    run_with(&mut driver, |_, kind| match kind {
        DecisionKind::ChooseCards(options) => Some(Answer::ChooseCards(CardsChoice(
            options.from[..usize::from(walker)].to_vec(),
        ))),
        _ => None,
    })?;
    assert_eq!(life(&driver, 1), left);
    assert_eq!(counters(&driver, "Sage", &CounterKind::Loyalty), loyalty);
    Ok(())
}

/// Half the life the target loses is the life gained.
#[rstest]
#[case::even(20, 10, 30)]
#[case::odd(7, 3, 24)]
fn clread8_shard_gains_what_was_lost(
    #[case] had: i32,
    #[case] left: i32,
    #[case] mine: i32,
) -> Result<(), ScriptError> {
    let mut driver = Driver::from_scenario(
        table(2)
            .life(1, had)
            .hand(0, [free("shard_of_the_nightbringer")]),
    )?;
    driver.cast("Shard of the Nightbringer")?;
    run(&mut driver)?;
    assert_eq!((life(&driver, 1), life(&driver, 0)), (left, mine));
    Ok(())
}

/// "Starting with the next opponent in turn order, each player chooses": the caster last, each among the same creatures.
#[rstest]
fn clread8_the_caster_of_the_shell_game_chooses_last(
    #[values(2, 3, 4)] seats: usize,
) -> Result<(), ScriptError> {
    let mut scenario = table(seats)
        .battlefield(0, [ready(creature("Mine", 1, &[], 1, 1))])
        .hand(0, [free("sadistic_shell_game")]);
    for seat in 1..seats {
        scenario = scenario.battlefield(seat, [ready(bear()), ready(bear()), ready(bear())]);
    }
    let mut driver = Driver::from_scenario(scenario)?;
    driver.cast("Sadistic Shell Game")?;
    let mut asked: Vec<PlayerId> = Vec::new();
    run_with(&mut driver, |driver, kind| match kind {
        DecisionKind::ChooseCards(options) => {
            let pick = options.from[asked.len()];
            asked.push(driver.decision().unwrap().player);
            Some(Answer::ChooseCards(CardsChoice(vec![pick])))
        }
        _ => None,
    })?;
    let wanted: Vec<PlayerId> = (1..seats).chain([0]).map(pid).collect();
    assert_eq!(asked, wanted);
    assert_eq!(
        named(&driver, Zone::Battlefield, "Bear"),
        3 * (seats - 1) - seats
    );
    assert_eq!(held(&driver, 0, "Mine"), 1);
    Ok(())
}

/// Every opponent's piles are made and chosen before anyone sacrifices.
#[rstest]
fn clread8_make_an_example_sacrifices_after_every_choice(
    #[values(2, 3, 4)] seats: usize,
) -> Result<(), ScriptError> {
    let mut scenario = table(seats).hand(0, [free("make_an_example")]);
    for seat in 1..seats {
        scenario = scenario.battlefield(seat, [ready(bear()), ready(bear()), ready(bear())]);
    }
    let total = 3 * (seats - 1);
    let mut driver = Driver::from_scenario(scenario)?;
    driver.cast("Make an Example")?;
    let mut separated: Vec<PlayerId> = Vec::new();
    let mut chosen = 0;
    run_with(&mut driver, |driver, kind| {
        let by = driver.decision().unwrap().player;
        if !matches!(kind, DecisionKind::Priority(_)) {
            assert_eq!(
                named(driver, Zone::Battlefield, "Bear"),
                total,
                "nobody yet"
            );
        }
        match kind {
            DecisionKind::ChooseCards(options) => {
                assert_ne!(by, pid(0));
                separated.push(by);
                Some(Answer::ChooseCards(CardsChoice(options.from[..1].to_vec())))
            }
            DecisionKind::ChooseOption(_) if by == pid(0) => {
                chosen += 1;
                None
            }
            _ => None,
        }
    })?;
    assert_eq!(chosen, seats - 1);
    separated.dedup();
    assert_eq!(separated, (1..seats).map(pid).collect::<Vec<_>>());
    assert_eq!(
        named(&driver, Zone::Battlefield, "Bear"),
        total - (seats - 1)
    );
    Ok(())
}

/// A step or a condition of the wrong player's turn: the end step is your own.
#[rstest]
#[case::attacked(true, 1)]
#[case::did_not(false, 2)]
fn clread8_raiders_wake_waits_for_your_end_step(
    #[case] attack: bool,
    #[case] cards: usize,
) -> Result<(), ScriptError> {
    let mut driver = Driver::from_scenario(
        table(2)
            .battlefield(0, [ready(strict("raiders_wake")), ready(bear())])
            .hand(1, [island(), island()]),
    )?;
    if attack {
        driver.pass_until(Step::DeclareAttackers)?;
        driver.attack(&[("Bear", 1)])?;
    }
    driver.idle_until(1, Step::End)?;
    run(&mut driver)?;
    assert_eq!(hand(&driver, 1), cards);
    Ok(())
}

/// Wolves come for each creature that is a Wolf or a Werewolf, and for nothing else.
#[rstest]
#[case::creature(CardType::Creature, 2)]
#[case::enchantment(CardType::Enchantment, 1)]
fn clread8_hollowhenge_overlord_counts_creatures(
    #[case] kind: CardType,
    #[case] wolves: usize,
) -> Result<(), ScriptError> {
    let other = with_rules(
        "Howl",
        kind,
        r#"{"Static":{"affected":"This","mods":[{"AddSubtype":"Werewolf"}]}}"#,
    );
    let mut driver = Driver::from_scenario(
        table(2)
            .at(1, 1, Step::End)
            .battlefield(0, [ready(strict("hollowhenge_overlord")), ready(other)]),
    )?;
    driver.idle_until(2, Step::Draw)?;
    assert_eq!(held(&driver, 0, "Wolf"), wolves);
    Ok(())
}

/// The mill reaches the X of the flashback, and what a replacement exiled is still among the cards milled.
#[rstest]
#[case::graveyard(false)]
#[case::exiled_instead(true)]
fn clread8_summons_of_saruman_casts_from_among_the_milled(
    #[case] exiled: bool,
) -> Result<(), ScriptError> {
    let rest = with_rules(
        "Rest",
        CardType::Enchantment,
        r#"{"Replacement":{"when":{"ZoneChange":{"what":[],"to":"Graveyard"}},"by":{"MoveTo":"Exile"}}}"#,
    );
    let balm = spell("Balm", r#"{"GainLife":{"amount":1}}"#);
    let mut permanents = lands(4, mountain);
    permanents.extend(lands(3, island));
    if exiled {
        permanents.push(ready(rest));
    }
    let mut driver = Driver::from_scenario(
        table(2)
            .battlefield(0, permanents)
            .library(0, [balm, island(), island(), island()])
            .hand(0, [strict("summons_of_saruman")]),
    )?;
    driver.begin_cast("Summons of Saruman")?;
    run_with(&mut driver, |_, kind| match kind {
        DecisionKind::ChooseNumber(_) => Some(Answer::ChooseNumber(NumberChoice::Number(2))),
        _ => None,
    })?;
    assert_eq!(life(&driver, 0), 21);
    Ok(())
}

/// The token or creature of the delayed trigger is sacrificed by the player told to, only while they control it.
#[rstest]
#[case::kept(false, 0)]
#[case::given_away(true, 1)]
fn clread8_you_sacrifice_only_what_you_control(
    #[case] given: bool,
    #[case] left: usize,
) -> Result<(), ScriptError> {
    let take = r#"{"Continuous":{"affected":{"Each":[{"Type":"Creature"},"Token"]},"mods":[{"SetController":"You"}],"duration":"Forever"}}"#;
    let elemental = with_rules(
        "Spark",
        CardType::Creature,
        r#"{"Static":{"affected":"This","mods":[{"AddSubtype":"Elemental"}]}}"#,
    );
    let mut driver = Driver::from_scenario(
        table(2)
            .battlefield(0, [ready(strict("ashling_the_limitless")), ready(elemental)])
            .hand(
                0,
                [spell(
                    "Offer",
                    r#"{"Sacrifice":{"filter":[{"Subtype":"Elemental"},{"Not":{"Supertype":"Legendary"}}]}}"#,
                )],
            )
            .hand(1, [spell("Take", take)]),
    )?;
    driver.cast("Offer")?;
    run(&mut driver)?;
    assert_eq!(held(&driver, 0, "Spark"), 1);
    if given {
        while driver.decision()?.player != pid(1) {
            driver.pass()?;
        }
        driver.cast("Take")?;
        run(&mut driver)?;
        assert_eq!(held(&driver, 1, "Spark"), 1);
    }
    driver.idle_until(2, Step::Main1)?;
    assert_eq!(named(&driver, Zone::Battlefield, "Spark"), left);
    Ok(())
}

/// X can't be 0: a cast that can pay for no more is not offered, and any other names an X of at least 1.
#[rstest]
#[case::nothing_for_x(2, None)]
#[case::one(3, Some(0))]
#[case::two(4, Some(1))]
fn clread8_mind_grind_needs_an_x_of_one(
    #[case] count: usize,
    #[case] asked: Option<usize>,
) -> Result<(), ScriptError> {
    let mut permanents = lands(count - 1, island);
    permanents.extend(lands(1, swamp));
    let mut driver = Driver::from_scenario(
        table(2)
            .battlefield(0, permanents)
            .library(1, [bear(), island(), bear(), island(), bear()])
            .hand(0, [strict("mind_grind")]),
    )?;
    let Some(asked) = asked else {
        assert!(matches!(
            driver.begin_cast("Mind Grind"),
            Err(ScriptError::NoSuchCard { .. })
        ));
        return Ok(());
    };
    driver.begin_cast("Mind Grind")?;
    let mut numbers = 0;
    run_with(&mut driver, |_, kind| match kind {
        DecisionKind::ChooseNumber(options) => {
            numbers += 1;
            assert_eq!(options.min, 1);
            Some(Answer::ChooseNumber(NumberChoice::Number(options.min)))
        }
        _ => None,
    })?;
    assert_eq!(numbers, asked);
    // One land and the card above it.
    let milled = driver.state().zone(Zone::Graveyard(pid(1))).len();
    assert_eq!(milled, 2);
    assert_eq!(hand(&driver, 0), 0);
    Ok(())
}

const NEGATE: &str = r#"{"Counter":{"what":{"Each":["Spell",{"Named":"Idea"}]}}}"#;

/// What a trigger reads of its spell stays readable once the spell has left the stack: its mana and its targets.
#[rstest]
#[case::mana_spent("manaform_hellkite", "Dragon Illusion", false)]
#[case::mana_spent_after_it_left("manaform_hellkite", "Dragon Illusion", true)]
#[case::its_targets("orvar_the_all_form", "Cog", false)]
#[case::its_targets_after_it_left("orvar_the_all_form", "Cog", true)]
fn clread8_a_trigger_reads_the_spell_after_it_left(
    #[case] slug: &str,
    #[case] made: &str,
    #[case] countered: bool,
) -> Result<(), ScriptError> {
    let idea: Ability = serde_json::from_str(
        r#"{"Spell":{"targets":[{"what":{"Object":[{"Type":"Artifact"}]}}],"effects":[{"Tap":{"what":{"Target":0}}}]}}"#,
    )
    .unwrap();
    let idea = Arc::new(
        CardDefinition::new("Idea")
            .with_type(CardType::Instant)
            .with_mana_cost(cost(3, &[]))
            .with_rules(idea),
    );
    let mut permanents = lands(3, island);
    permanents.extend([ready(strict(slug)), ready(artifact("Cog"))]);
    let mut driver = Driver::from_scenario(
        table(2)
            .battlefield(0, permanents)
            .hand(0, [idea])
            .hand(1, [spell("Negate", NEGATE)]),
    )?;
    let before = named(&driver, Zone::Battlefield, made);
    let cog = driver.target_named("Cog")?;
    driver.cast_at("Idea", &[cog])?;
    if countered {
        while driver.decision()?.player != pid(1) {
            driver.pass()?;
        }
        driver.cast("Negate")?;
        while driver
            .id_of("Idea")
            .is_ok_and(|id| driver.state().stack().contains(&id))
        {
            driver.pass()?;
        }
    }
    run(&mut driver)?;
    assert_eq!(named(&driver, Zone::Battlefield, made), before + 1);
    if slug == "manaform_hellkite" {
        let token = driver.id_of(made)?;
        let is = characteristics(driver.state(), token).unwrap();
        assert_eq!((is.power, is.toughness), (Some(3), Some(3)));
    }
    Ok(())
}

/// The cards of every opponent named, one a player, at every table size.
#[rstest]
#[case::suspicion("fevered_suspicion")]
#[case::ixhel("ixhel_scion_of_atraxa")]
fn clread8_each_opponent_named_gives_a_card(
    #[case] slug: &str,
    #[values(2, 3, 4)] seats: usize,
) -> Result<(), ScriptError> {
    let balm = || spell("Balm", r#"{"GainLife":{"amount":1}}"#);
    let mut scenario = table(seats);
    for seat in 1..seats {
        scenario = if slug == "fevered_suspicion" {
            scenario.library(seat, [island(), balm(), island(), balm()])
        } else {
            scenario
                .library(seat, [balm(), island(), island(), balm()])
                .counters(seat, CounterKind::Poison, 3)
        };
    }
    scenario = if slug == "fevered_suspicion" {
        scenario.hand(0, [free(slug)])
    } else {
        scenario.battlefield(0, [ready(strict(slug))])
    };
    let mut driver = Driver::from_scenario(scenario)?;
    if slug == "fevered_suspicion" {
        driver.cast("Fevered Suspicion")?;
        run_with(&mut driver, |_, kind| match kind {
            DecisionKind::ChooseCards(options) => {
                Some(Answer::ChooseCards(CardsChoice(options.from[..1].to_vec())))
            }
            _ => None,
        })?;
        assert_eq!(life(&driver, 0), 20 + i32::try_from(seats).unwrap() - 1);
    } else {
        driver.idle_until(1, Step::End)?;
        run(&mut driver)?;
        let cards = driver.state().zone(Zone::Exile).to_vec();
        assert_eq!(cards.len(), seats - 1);
        assert!(cards.iter().all(|card| castable(&driver, *card)));
    }
    Ok(())
}

/// The token stays while Sauron is the Ring-bearer, and goes when he is not or is gone.
#[rstest]
#[case::no_bearer(false, false, 0)]
#[case::bearer(true, false, 1)]
#[case::bearer_gone(true, true, 0)]
fn clread8_a_departed_sauron_is_no_ring_bearer(
    #[case] tempted: bool,
    #[case] gone: bool,
    #[case] left: usize,
) -> Result<(), ScriptError> {
    let mut driver = Driver::from_scenario(
        table(2)
            .battlefield(0, [ready(strict("sauron_the_necromancer"))])
            .graveyard(0, [creature("Elf", 1, &[], 1, 1)])
            .hand(
                0,
                [
                    spell("Temptation", r#"{"RingTempts":{}}"#),
                    spell(
                        "Doom",
                        r#"{"Destroy":{"what":{"Each":[{"Supertype":"Legendary"}]}}}"#,
                    ),
                ],
            ),
    )?;
    if tempted {
        driver.cast("Temptation")?;
        run(&mut driver)?;
    }
    driver.pass_until(Step::DeclareAttackers)?;
    driver.attack(&[("Sauron, the Necromancer", 1)])?;
    run(&mut driver)?;
    assert_eq!(held(&driver, 0, "Elf"), 1);
    if gone {
        driver.cast("Doom")?;
        run(&mut driver)?;
    }
    driver.idle_until(2, Step::Upkeep)?;
    assert_eq!(named(&driver, Zone::Battlefield, "Elf"), left);
    Ok(())
}

/// "Each spell that would cost less than three mana": a spell takes three, an ability what it says.
#[rstest]
#[case::a_spell_of_one(true, 1, 3)]
#[case::a_spell_for_nothing(true, 0, 3)]
#[case::a_spell_of_four(true, 4, 4)]
#[case::the_ability(false, 1, 1)]
fn clread8_trinisphere_holds_for_spells(
    #[case] cast: bool,
    #[case] printed: u32,
    #[case] mana: usize,
) -> Result<(), ScriptError> {
    let engine = with_rules(
        "Engine",
        CardType::Artifact,
        r#"{"Activated":{"cost":[{"Mana":"{1}"}],"effects":[{"GainLife":{"amount":1}}]}}"#,
    );
    let mut permanents = lands(4, island);
    permanents.extend([ready(strict("trinisphere")), ready(engine)]);
    let mut driver = Driver::from_scenario(
        table(2)
            .battlefield(0, permanents)
            .hand(0, [instant("Idea", printed, &[])]),
    )?;
    if cast {
        driver.cast("Idea")?;
    } else {
        driver.begin_activation("Engine")?;
    }
    run(&mut driver)?;
    let islands = all(&driver, Zone::Battlefield, "Island");
    let used = islands.iter().filter(|id| tapped(&driver, **id)).count();
    assert_eq!(used, mana);
    Ok(())
}

/// What is sacrificed for mana says which mana and how much of it.
#[rstest]
#[case::a_forest_gives_green("squandered_resources", ManaType::Green, 1)]
#[case::its_mana_value("soldevi_adnate", ManaType::Black, 3)]
fn clread8_the_sacrifice_says_the_mana(
    #[case] slug: &str,
    #[case] kind: ManaType,
    #[case] amount: u32,
) -> Result<(), ScriptError> {
    let card = strict(slug);
    let name = card.name.clone();
    let ghoul = creature("Ghoul", 2, &[Color::Black], 2, 2);
    let mut driver = Driver::from_scenario(
        table(2).battlefield(0, [ready(card), ready(forest()), ready(ghoul)]),
    )?;
    driver.begin_activation(&name)?;
    run_with(&mut driver, |driver, kind| match kind {
        DecisionKind::ChooseCards(options) => {
            let state = driver.state();
            let ghoul = options.from.iter().copied().find(|id| {
                slug == "soldevi_adnate" && state.object(*id).unwrap().card().name == "Ghoul"
            });
            Some(Answer::ChooseCards(CardsChoice(vec![
                ghoul.unwrap_or(options.from[0]),
            ])))
        }
        _ => None,
    })?;
    let pool = driver.state().player(pid(0)).unwrap().mana().clone();
    assert_eq!((pool.total(), pool.get(kind)), (amount, amount));
    Ok(())
}

/// "One mana of any type that land could produce", announced at priority: the land is read as it last was once the cost
/// took it, and as it is while it stays.
#[rstest]
#[case::a_basic_land("squandered_resources", None, 1)]
#[case::a_land_of_any_color(
    "squandered_resources",
    Some(r#"{"Activated":{"cost":["Tap"],"effects":[{"AddMana":{"mana":{"AnyColor":1}}}]}}"#),
    5
)]
#[case::a_land_of_two(
    "squandered_resources",
    Some(r#"{"Activated":{"cost":["Tap"],"effects":[{"AddMana":{"mana":{"OneOf":["Colorless","Red"]}}}]}}"#),
    2
)]
#[case::a_land_that_stays("benthic_explorers", None, 1)]
fn clread8_the_land_paid_says_the_type(
    #[case] slug: &str,
    #[case] rule: Option<&str>,
    #[case] types: usize,
) -> Result<(), ScriptError> {
    let card = strict(slug);
    let name = card.name.clone();
    let land = rule.map_or_else(forest, |rule| with_rules("Grove", CardType::Land, rule));
    let mut scenario = table(2);
    scenario = if slug == "benthic_explorers" {
        scenario
            .battlefield(0, [ready(card)])
            .battlefield(1, [tapped_land(land)])
    } else {
        scenario.battlefield(0, [ready(card), ready(land)])
    };
    let mut driver = Driver::from_scenario(scenario)?;
    driver.begin_activation(&name)?;
    let mut offered = 1;
    run_with(&mut driver, |_, kind| {
        if let DecisionKind::ChooseOption(options) = kind {
            offered = options.options.len();
        }
        None
    })?;
    let pool = driver.state().player(pid(0)).unwrap().mana();
    assert_eq!((pool.total(), offered), (1, types));
    Ok(())
}

/// "That creature's controller reveals cards from the top of their library until they reveal a creature card": the
/// creature the staff puts under the library is found last, and what is found is that player's.
#[rstest]
#[case::another_first(true, "Wolf")]
#[case::itself_last(false, "Elf")]
fn clread8_proteus_staff_finds_the_controllers_creature(
    #[case] wolf: bool,
    #[case] found: &str,
) -> Result<(), ScriptError> {
    let mut permanents = lands(3, island);
    permanents.push(ready(strict("proteus_staff")));
    let mut scenario = table(2)
        .battlefield(0, permanents)
        .battlefield(1, [ready(creature("Elf", 1, &[], 1, 1))]);
    if wolf {
        scenario = scenario.library(1, [island(), creature("Wolf", 2, &[], 2, 2), island()]);
    }
    let mut driver = Driver::from_scenario(scenario)?;
    let cards = driver.state().zone(Zone::Library(pid(1))).len();
    driver.begin_activation("Proteus Staff")?;
    run(&mut driver)?;
    assert_eq!(held(&driver, 1, found), 1);
    assert_eq!(driver.state().zone(Zone::Library(pid(1))).len(), cards);
    Ok(())
}
