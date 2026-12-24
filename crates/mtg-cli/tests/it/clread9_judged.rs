//! Goal: drafts and cards a reading of the plays 915 to 1085 found playing other than printed play as printed, one scenario table per cause: a hand is revealed before a card of it is chosen, spells are cast in any order, a creature joins the attack on the player attacked, each owner plays their own card, "if they do" fails when they did not, and the single faults of the drafts around them.
#![allow(clippy::unwrap_used, clippy::expect_used)]

use std::sync::Arc;

use mtg_cards::CardDefinition;
use mtg_cards::ability::Ability;
use mtg_cards::value::CounterKind;
use mtg_core::card::CardType;
use mtg_core::ids::{ObjectId, PlayerId};
use mtg_engine::choose::{
    CardsChoice, CostsChoice, NameChoice, NumberChoice, OptionChoice, Target, TargetChoice,
    YesNoChoice,
};
use mtg_engine::decision::{Answer, DecisionKind, PayChoice};
use mtg_engine::events::Event;
use mtg_engine::turn::Step;
use mtg_engine::zones::Zone;
use mtg_testkit::cards::{burn, cost, creature, forest, free_creature, island, swamp};
use mtg_testkit::{Driver, ScriptError, ready, with_counters};
use rstest::rstest;

use crate::rk3_judged::{
    all, artifact, bear, counters, hand, held, lands, life, named, pid, run, run_with, spell,
    strict, table,
};

const DOOM: &str = r#"{"Destroy":{"what":{"Each":[{"Type":"Creature"}]}}}"#;

/// The draft or card `slug` with a mana cost of {0}.
fn free(slug: &str) -> Arc<CardDefinition> {
    Arc::new((*strict(slug)).clone().with_mana_cost(cost(0, &[])))
}

/// A creature with a creature type.
fn typed(name: &str, subtype: &str, power: i32, toughness: i32) -> Arc<CardDefinition> {
    Arc::new(
        (*creature(name, 1, &[], power, toughness))
            .clone()
            .with_subtype(subtype),
    )
}

/// A creature that gains its controller 1 life whenever another creature dies.
fn mourner(name: &str) -> Arc<CardDefinition> {
    let gains: Ability = serde_json::from_str(
        r#"{"Triggered":{"when":{"ZoneChange":{"what":[{"Type":"Creature"},"Other"],"from":"Battlefield","to":"Graveyard"}},"effects":[{"GainLife":{"amount":1}}]}}"#,
    )
    .unwrap();
    Arc::new((*creature(name, 1, &[], 1, 1)).clone().with_rules(gains))
}

fn balm() -> Arc<CardDefinition> {
    spell("Balm", r#"{"GainLife":{"amount":1}}"#)
}

fn number(x: u32) -> Answer {
    Answer::ChooseNumber(NumberChoice::Number(x))
}

/// Everything revealed in the events, by name.
fn revealed(driver: &Driver, events: &[Event]) -> Vec<String> {
    let mut names: Vec<String> = events
        .iter()
        .filter_map(|event| match event {
            Event::Revealed(revealed) => Some(revealed.cards.clone()),
            _ => None,
        })
        .flatten()
        .filter_map(|id| driver.state().object(id))
        .map(|object| object.card().name.clone())
        .collect();
    names.sort();
    names
}

/// Casts the free spell and settles the stack.
fn cast(driver: &mut Driver, name: &str) -> Result<Vec<Event>, ScriptError> {
    let mut events = driver.cast(name)?;
    events.extend(run(driver)?);
    Ok(events)
}

/// Seat 0 attacks and the combat damage is dealt, `other` answering what it knows.
fn fight(
    driver: &mut Driver,
    attacks: &[(&str, usize)],
    other: impl FnMut(&Driver, &DecisionKind) -> Option<Answer>,
) -> Result<(), ScriptError> {
    driver.pass_until(Step::DeclareAttackers)?;
    driver.attack(attacks)?;
    run_with(driver, other)?;
    while driver.state().turn().step() != Step::CombatDamage {
        driver.answer_passively()?;
    }
    run(driver)?;
    Ok(())
}

fn castable(driver: &Driver, card: ObjectId) -> bool {
    match &driver.decision().unwrap().kind {
        DecisionKind::Priority(options) => options.castable.contains(&card),
        other => panic!("no priority: {other:?}"),
    }
}

/// Passes the priority on to the seat, on the turn that runs.
fn priority_of(driver: &mut Driver, seat: usize) -> Result<(), ScriptError> {
    while driver.decision()?.player != pid(seat) {
        driver.pass()?;
    }
    Ok(())
}

/// "Target opponent reveals their hand.": the whole hand is shown, also when no card of it can be chosen.
#[rstest]
#[case::cruelclaws_heist("cruelclaws_heist")]
#[case::covetous_urge("covetous_urge")]
#[case::severance_priest("severance_priest")]
#[case::psychic_intrusion("psychic_intrusion")]
#[case::psychic_theft("psychic_theft")]
#[case::null_summoner("null_summoner")]
#[case::pick_the_brain("pick_the_brain")]
#[case::lost_hours("lost_hours")]
#[case::treacherous_urge("treacherous_urge")]
#[case::lifebane_zombie("lifebane_zombie")]
#[case::aggressive_negotiations("aggressive_negotiations")]
#[case::never_happened("never_happened")]
#[case::reap_intellect("reap_intellect")]
fn clread9_a_hand_is_revealed_before_a_card_of_it_is_chosen(
    #[case] slug: &str,
    #[values(true, false)] only_lands: bool,
) -> Result<(), ScriptError> {
    let card = free(slug);
    let name = card.name.clone();
    let theirs = if only_lands {
        vec![forest(), island()]
    } else {
        vec![forest(), balm(), bear()]
    };
    let mut expected: Vec<String> = theirs.iter().map(|card| card.name.clone()).collect();
    expected.sort();
    let mut driver = Driver::from_scenario(table(2).hand(0, [card]).hand(1, theirs))?;
    driver.begin_cast(&name)?;
    let mut events = Vec::new();
    let target = driver.target_player(1);
    events.extend(run_with(&mut driver, |_, kind| match kind {
        DecisionKind::ChooseTargets(options) if options.legal.contains(&target) => {
            Some(Answer::ChooseTargets(TargetChoice::Targets(vec![target])))
        }
        DecisionKind::ChooseNumber(_) => Some(number(0)),
        // No gift is promised.
        DecisionKind::ChooseCosts(_) => Some(Answer::ChooseCosts(CostsChoice::Costs(Vec::new()))),
        _ => None,
    })?);
    assert_eq!(revealed(&driver, &events), expected);
    Ok(())
}

/// "You may cast any number of spells from among them": every spell is offered at once and the last may go first.
#[rstest]
#[case::etali("etali_primal_storm", true, 2)]
#[case::kylox("kylox_visionary_inventor", true, 2)]
#[case::epic_experiment("epic_experiment", false, 2)]
fn clread9_the_spells_are_cast_in_the_order_the_player_chooses(
    #[case] slug: &str,
    #[case] attacks: bool,
    #[case] offered: usize,
) -> Result<(), ScriptError> {
    let card = free(slug);
    let name = card.name.clone();
    let zap = || burn("Zap", 1);
    let zap = Arc::new((*zap()).clone().with_mana_cost(cost(1, &[])));
    let mine = [balm(), zap.clone(), island(), island()];
    let scenario = table(2).library(1, [zap, island(), island()]);
    let mut asked: Vec<usize> = Vec::new();
    let mut answers = |_: &Driver, kind: &DecisionKind| match kind {
        DecisionKind::ChooseCards(options) if options.text.contains("spell to cast") => {
            asked.push(options.from.len());
            Some(Answer::ChooseCards(CardsChoice(
                options.from.last().copied().into_iter().collect(),
            )))
        }
        DecisionKind::ChooseNumber(_) => Some(number(2)),
        DecisionKind::ChooseCards(options) => Some(Answer::ChooseCards(CardsChoice(
            options.from[..options.max.min(1) as usize].to_vec(),
        ))),
        _ => None,
    };
    let mut driver;
    if attacks {
        driver = Driver::from_scenario(
            scenario
                .library(0, mine)
                .battlefield(0, [ready(card), ready(bear())]),
        )?;
        driver.pass_until(Step::DeclareAttackers)?;
        driver.attack(&[(&name, 1)])?;
    } else {
        driver = Driver::from_scenario(
            scenario
                .library(0, mine)
                .battlefield(0, lands(4, island))
                .hand(
                    0,
                    [Arc::new(
                        (*strict(slug))
                            .clone()
                            .with_mana_cost(cost(0, &[]))
                            .with_x_in_cost(1),
                    )],
                ),
        )?;
        driver.begin_cast(&name)?;
    }
    run_with(&mut driver, &mut answers)?;
    assert_eq!(asked, (1..=offered).rev().collect::<Vec<_>>());
    Ok(())
}

/// "Attacking that player": nobody is asked whom the creature attacks.
#[rstest]
#[case::owlbear("owlbear_cub", "Owlbear Cub")]
#[case::kaalia("kaalia_of_the_vast", "Kaalia of the Vast")]
fn clread9_a_creature_joins_the_attack_on_the_player_attacked(
    #[case] slug: &str,
    #[case] name: &str,
    #[values(1, 2)] at: usize,
) -> Result<(), ScriptError> {
    let angel = || typed("Seraph", "Angel", 4, 4);
    let mut driver = Driver::from_scenario(
        table(3)
            .library(0, [island(), angel(), island(), island()])
            .hand(0, [angel()])
            .battlefield(0, [ready(strict(slug))])
            .battlefield(1, lands(8, island))
            .battlefield(2, lands(8, island)),
    )?;
    driver.pass_until(Step::DeclareAttackers)?;
    driver.attack(&[(name, at)])?;
    run_with(&mut driver, |_, kind| match kind {
        DecisionKind::ChooseOption(options) => panic!("asked {options:?}"),
        _ => None,
    })?;
    let seraph = all(&driver, Zone::Battlefield, "Seraph");
    assert_eq!(seraph.len(), 1);
    let combat = driver.state().combat();
    let aims: Vec<_> = (combat.attackers().iter())
        .map(|attacker| attacker.defender(driver.state()))
        .collect();
    assert_eq!(aims, [Some(pid(at)); 2]);
    Ok(())
}

/// "Each player may play the card they exiled", "its owner may play it": nobody plays the card of another.
#[rstest]
#[case::rocco("rocco_street_chef")]
#[case::extraordinary_journey("extraordinary_journey")]
#[case::soul_partition("soul_partition")]
fn clread9_each_owner_plays_their_own_card(
    #[case] slug: &str,
    #[values(0, 1)] seat: usize,
) -> Result<(), ScriptError> {
    let of = |seat: usize| {
        let name = if seat == 0 { "Mine" } else { "Theirs" };
        spell(name, r#"{"GainLife":{"amount":1}}"#)
    };
    let mut driver = if slug == "rocco_street_chef" {
        let mut driver = Driver::from_scenario(
            table(2)
                .library(0, [of(0), island(), island()])
                .library(1, [of(1), island(), island()])
                .battlefield(0, [ready(strict(slug))]),
        )?;
        driver.idle_until(1, Step::End)?;
        run(&mut driver)?;
        driver
    } else {
        let walker = |seat: usize| {
            Arc::new((*free_creature(if seat == 0 { "Mine" } else { "Theirs" }, 1, 1)).clone())
        };
        let mut scenario = table(2);
        if slug == "extraordinary_journey" {
            scenario = scenario
                .battlefield(0, [ready(walker(0))])
                .battlefield(1, [ready(walker(1))]);
        } else {
            scenario = scenario.battlefield(seat, [ready(walker(seat))]);
        }
        let card = if slug == "extraordinary_journey" {
            Arc::new(
                (*strict(slug))
                    .clone()
                    .with_mana_cost(cost(0, &[]))
                    .with_x_in_cost(1),
            )
        } else {
            free(slug)
        };
        let name = card.name.clone();
        let mut driver =
            Driver::from_scenario(scenario.battlefield(0, lands(2, island)).hand(0, [card]))?;
        driver.begin_cast(&name)?;
        run_with(&mut driver, |_, kind| match kind {
            DecisionKind::ChooseNumber(_) => Some(number(2)),
            DecisionKind::ChooseTargets(options) => {
                Some(Answer::ChooseTargets(TargetChoice::Targets(
                    options
                        .legal
                        .iter()
                        .take(options.max as usize)
                        .copied()
                        .collect(),
                )))
            }
            _ => None,
        })?;
        driver
    };
    if slug != "rocco_street_chef" && seat == 1 {
        driver.idle_until(2, Step::Main1)?;
    }
    priority_of(&mut driver, seat)?;
    for (owner, name) in [(0, "Mine"), (1, "Theirs")] {
        for card in all(&driver, Zone::Exile, name) {
            // An opponent whose permanent Soul Partition took owes {2} they do not have.
            let open = owner == seat && !(slug == "soul_partition" && seat == 1);
            assert_eq!(castable(&driver, card), open, "seat {seat}, {name}");
        }
    }
    Ok(())
}

/// The {2} more is owed by an opponent alone.
#[rstest]
#[case::none(0, false)]
#[case::two(2, true)]
fn clread9_an_opponent_pays_more_for_a_partitioned_card(
    #[case] islands: usize,
    #[case] open: bool,
) -> Result<(), ScriptError> {
    let mut driver = Driver::from_scenario(
        table(2)
            .battlefield(1, lands(islands, island))
            .battlefield(1, [ready(free_creature("Theirs", 1, 1))])
            .hand(0, [free("soul_partition")]),
    )?;
    let target = driver.target_named("Theirs")?;
    driver.cast_at("Soul Partition", &[target])?;
    run(&mut driver)?;
    driver.idle_until(2, Step::Main1)?;
    priority_of(&mut driver, 1)?;
    let card = all(&driver, Zone::Exile, "Theirs")[0];
    assert_eq!(castable(&driver, card), open);
    Ok(())
}

/// "If one or more of the chosen permanents are still on the battlefield".
#[rstest]
#[case::kept(false, 1)]
#[case::exiled(true, 0)]
fn clread9_an_exiled_permanent_is_no_longer_on_the_battlefield(
    #[case] exiled: bool,
    #[case] found: usize,
) -> Result<(), ScriptError> {
    let mut driver = Driver::from_scenario(
        table(2)
            .library(0, [forest(), forest(), forest()])
            .battlefield(1, [ready(artifact("Cog"))])
            .hand(0, [free("disorienting_choice")]),
    )?;
    driver.begin_cast("Disorienting Choice")?;
    run_with(&mut driver, |_, kind| match kind {
        DecisionKind::YesNo(_) => Some(Answer::YesNo(YesNoChoice(exiled))),
        _ => None,
    })?;
    assert_eq!(held(&driver, 0, "Forest"), found);
    assert_eq!(named(&driver, Zone::Exile, "Cog"), usize::from(exiled));
    Ok(())
}

/// "If they do, you draw a card.": nothing is drawn when the permanent has left in response.
#[rstest]
#[case::given(false, 1)]
#[case::gone(true, 0)]
fn clread9_no_card_for_a_permanent_that_was_not_given(
    #[case] gone: bool,
    #[case] drawn: usize,
) -> Result<(), ScriptError> {
    let smash = spell(
        "Smash",
        r#"{"Destroy":{"what":{"Each":[{"Type":"Artifact"}]}}}"#,
    );
    let mut driver = Driver::from_scenario(
        table(2)
            .battlefield(0, [ready(strict("stiltzkin_moogle_merchant"))])
            .battlefield(0, [ready(artifact("Cog"))])
            .battlefield(0, lands(2, island))
            .hand(0, [smash]),
    )?;
    driver.begin_activation("Stiltzkin, Moogle Merchant")?;
    let cog = driver.target_named("Cog")?;
    while !matches!(driver.decision()?.kind, DecisionKind::Priority(_)) {
        match &driver.decision()?.kind {
            DecisionKind::ChooseTargets(options) if options.legal.contains(&cog) => {
                driver.choose_targets(&[cog])?;
            }
            DecisionKind::ChooseTargets(_) => {
                let foe = driver.target_player(1);
                driver.choose_targets(&[foe])?;
            }
            _ => {
                driver.pay_tapping(&["Island", "Island"], 0)?;
            }
        }
    }
    let before = hand(&driver, 0);
    if gone {
        driver.cast("Smash")?;
    }
    run(&mut driver)?;
    assert_eq!(hand(&driver, 0) + usize::from(gone), before + drawn);
    assert_eq!(held(&driver, 1, "Cog"), usize::from(!gone));
    Ok(())
}

/// Creatures sacrificed or destroyed by one effect go together: a creature sees those that go with it.
#[rstest]
#[case::winnowing("winnowing", 2)]
#[case::killing_wave("killing_wave", 3)]
fn clread9_creatures_go_together(#[case] slug: &str, #[case] gone: i32) -> Result<(), ScriptError> {
    let card = free(slug);
    let name = card.name.clone();
    let mut driver = Driver::from_scenario(
        table(2)
            .battlefield(
                0,
                [
                    ready(typed("Elk", "Elk", 1, 1)),
                    ready(Arc::new((*mourner("First")).clone().with_subtype("Ox"))),
                    ready(Arc::new((*mourner("Second")).clone().with_subtype("Cat"))),
                ],
            )
            .hand(0, [card]),
    )?;
    driver.begin_cast(&name)?;
    let elk = driver.id_of("Elk")?;
    run_with(&mut driver, |_, kind| match kind {
        DecisionKind::ChooseNumber(_) => Some(number(0)),
        DecisionKind::ChooseCards(options) if options.from.contains(&elk) => {
            Some(Answer::ChooseCards(CardsChoice(vec![elk])))
        }
        DecisionKind::YesNo(_) => Some(Answer::YesNo(YesNoChoice(false))),
        DecisionKind::ChooseOption(_) => Some(Answer::ChooseOption(OptionChoice(0))),
        _ => None,
    })?;
    // Each of the two sees all the others that go.
    assert_eq!(life(&driver, 0), 20 + 2 * (gone - 1));
    Ok(())
}

/// The creatures whose coins came up tails die together, and those whose coins came up heads stay.
#[test]
fn clread9_rakdos_destroys_what_came_up_tails() -> Result<(), ScriptError> {
    let mut driver = Driver::from_scenario(
        table(2)
            .battlefield(1, (0..6).map(|_| ready(bear())).collect::<Vec<_>>())
            .battlefield(1, [ready(typed("Pit", "Devil", 1, 1))])
            .hand(0, [free("rakdos_the_showstopper")]),
    )?;
    let events = cast(&mut driver, "Rakdos, the Showstopper")?;
    let tails = events
        .iter()
        .filter(|event| matches!(event, Event::CoinFlipped { won: false, .. }))
        .count();
    assert_eq!(named(&driver, Zone::Graveyard(pid(1)), "Bear"), tails);
    assert_eq!(held(&driver, 1, "Pit"), 1);
    Ok(())
}

/// "Whenever your opponents are dealt combat damage": once, however many opponents are hit.
#[rstest]
#[case::one(&[("Ann", 1)], 1)]
#[case::two(&[("Ann", 1), ("Ben", 2)], 1)]
#[case::no_warrior(&[("Cid", 1)], 0)]
fn clread9_mindblade_render_triggers_once_a_combat(
    #[case] attacks: &[(&str, usize)],
    #[case] drawn: i32,
) -> Result<(), ScriptError> {
    let mut driver = Driver::from_scenario(table(3).battlefield(
        0,
        [
            ready(strict("mindblade_render")),
            ready(typed("Ann", "Warrior", 1, 1)),
            ready(typed("Ben", "Warrior", 1, 1)),
            ready(typed("Cid", "Elf", 1, 1)),
        ],
    ))?;
    fight(&mut driver, attacks, |_, _| None)?;
    assert_eq!(life(&driver, 0), 20 - drawn);
    assert_eq!(hand(&driver, 0), usize::try_from(drawn).unwrap());
    Ok(())
}

/// A type chosen from a printed list is "the chosen type".
#[rstest]
#[case::the_type("Elf", 1)]
#[case::another("Goblin", 0)]
fn clread9_a_type_chosen_from_a_list_is_the_chosen_type(
    #[case] entering: &str,
    #[case] gained: i32,
) -> Result<(), ScriptError> {
    let walker = Arc::new(
        (*free_creature("Walker", 1, 1))
            .clone()
            .with_subtype(entering),
    );
    let mut driver =
        Driver::from_scenario(table(2).hand(0, [free("dawn_blessed_pennant"), walker]))?;
    driver.cast("Dawn-Blessed Pennant")?;
    // Elf is the second of the printed types.
    run_with(&mut driver, |_, kind| match kind {
        DecisionKind::ChooseOption(_) => Some(Answer::ChooseOption(OptionChoice(1))),
        _ => None,
    })?;
    cast(&mut driver, "Walker")?;
    assert_eq!(life(&driver, 0), 20 + gained);
    Ok(())
}

/// "You can't win the game and your opponents can't lose the game."
#[rstest]
#[case::with_it(true)]
#[case::without_it(false)]
fn clread9_the_controller_of_the_persecutor_cant_win(
    #[case] with: bool,
    #[values(r#"{"WinGame":{}}"#, r#"{"LoseLife":{"who":"Opponents","amount":50}}"#)] end: &str,
) -> Result<(), ScriptError> {
    let mut scenario = table(2).hand(0, [spell("End", end)]);
    if with {
        scenario = scenario.battlefield(0, [ready(strict("abyssal_persecutor"))]);
    }
    let mut driver = Driver::from_scenario(scenario)?;
    driver.cast("End")?;
    while driver.decision().is_ok() && !driver.state().stack().is_empty() {
        driver.pass()?;
    }
    assert_eq!(driver.decision().is_ok(), with);
    Ok(())
}

/// "When you do, exile that card.": the card copied leaves its graveyard, no other does.
#[test]
fn clread9_the_copied_card_is_exiled() -> Result<(), ScriptError> {
    let mut driver = Driver::from_scenario(
        table(2)
            .graveyard(1, [creature("Ogre", 3, &[], 5, 5), bear()])
            .hand(0, [free("superior_spider_man")]),
    )?;
    driver.cast("Superior Spider-Man")?;
    run(&mut driver)?;
    assert_eq!(
        named(&driver, Zone::Exile, "Ogre") + named(&driver, Zone::Exile, "Bear"),
        1
    );
    assert_eq!(driver.state().zone(Zone::Graveyard(pid(1))).len(), 1);
    Ok(())
}

/// "The spell's controller may choose new targets for it": the player who has just gained the spell does.
#[test]
fn clread9_the_new_controller_of_the_spell_retargets_it() -> Result<(), ScriptError> {
    let zap = Arc::new((*burn("Zap", 3)).clone().with_mana_cost(cost(0, &[])));
    let mut driver = Driver::from_scenario(
        table(2)
            .battlefield(1, [ready(bear())])
            .hand(0, [zap, free("sudden_substitution")]),
    )?;
    let me = driver.target_player(1);
    driver.cast_at("Zap", &[me])?;
    driver.begin_cast("Sudden Substitution")?;
    let mut asked: Vec<PlayerId> = Vec::new();
    run_with(&mut driver, |driver, kind| {
        if driver.state().resolving().is_some() && !matches!(kind, DecisionKind::Priority(_)) {
            asked.push(driver.decision().unwrap().player);
        }
        None
    })?;
    assert!(!asked.is_empty(), "nobody is asked");
    assert!(asked.iter().all(|who| *who == pid(1)), "{asked:?}");
    assert_eq!(held(&driver, 0, "Bear"), 1);
    Ok(())
}

/// "Exchange control of this creature and that spell": a creature spell taken enters under its new controller, and
/// nothing changes hands when the offer is declined.
#[rstest]
fn clread9_a_permanent_is_exchanged_for_a_spell(
    #[values(true, false)] accept: bool,
) -> Result<(), ScriptError> {
    let ogre = Arc::new((*creature("Ogre", 0, &[], 5, 5)).clone());
    let mut driver = Driver::from_scenario(
        table(2)
            .battlefield(1, [ready(strict("perplexing_chimera"))])
            .hand(0, [ogre]),
    )?;
    driver.cast("Ogre")?;
    run_with(&mut driver, |_, kind| match kind {
        DecisionKind::YesNo(_) => Some(Answer::YesNo(YesNoChoice(accept))),
        _ => None,
    })?;
    let (taker, giver) = if accept { (1, 0) } else { (0, 1) };
    assert_eq!(held(&driver, taker, "Ogre"), 1);
    assert_eq!(held(&driver, giver, "Perplexing Chimera"), 1);
    Ok(())
}

/// With X 5 or more both cards go to one place, chosen once.
#[rstest]
#[case::battlefield(0, 1, 0)]
#[case::hand(1, 0, 2)]
fn clread9_both_cards_of_the_twilight_go_to_one_place(
    #[case] option: usize,
    #[case] entered: usize,
    #[case] to_hand: usize,
) -> Result<(), ScriptError> {
    let card = Arc::new(
        (*strict("green_suns_twilight"))
            .clone()
            .with_mana_cost(cost(0, &[]))
            .with_x_in_cost(1),
    );
    let mut driver = Driver::from_scenario(
        table(2)
            .library(
                0,
                [
                    forest(),
                    bear(),
                    island(),
                    island(),
                    island(),
                    island(),
                    island(),
                ],
            )
            .battlefield(0, lands(5, island))
            .hand(0, [card]),
    )?;
    driver.begin_cast("Green Sun's Twilight")?;
    let forest = all(&driver, Zone::Library(pid(0)), "Forest")[0];
    let mut asked = 0;
    run_with(&mut driver, |_, kind| match kind {
        DecisionKind::ChooseNumber(_) => Some(number(5)),
        DecisionKind::ChooseCards(options) if options.from.contains(&forest) => {
            Some(Answer::ChooseCards(CardsChoice(vec![forest])))
        }
        DecisionKind::ChooseOption(_) => {
            asked += 1;
            Some(Answer::ChooseOption(OptionChoice(option)))
        }
        DecisionKind::YesNo(_) => {
            asked += 1;
            Some(Answer::YesNo(YesNoChoice(option == 0)))
        }
        _ => None,
    })?;
    assert_eq!(asked, 1, "one choice for both");
    assert_eq!(held(&driver, 0, "Bear"), entered);
    assert_eq!(held(&driver, 0, "Forest"), entered);
    assert_eq!(hand(&driver, 0), to_hand);
    Ok(())
}

/// The life of the player who controlled the creature is doubled, also when the Aura has left.
#[rstest]
#[case::it_stays(false)]
#[case::it_left(true)]
fn clread9_the_mantle_doubles_the_life_of_the_creatures_controller(
    #[case] left: bool,
) -> Result<(), ScriptError> {
    let mantle = free("celestial_mantle");
    let smash = spell(
        "Smash",
        r#"{"Destroy":{"what":{"Each":[{"Type":"Enchantment"}]}}}"#,
    );
    let mut driver = Driver::from_scenario(
        table(2)
            .battlefield(0, [ready(bear())])
            .hand(0, [mantle, smash]),
    )?;
    let bear = driver.target_named("Bear")?;
    driver.cast_at("Celestial Mantle", &[bear])?;
    run(&mut driver)?;
    driver.pass_until(Step::DeclareAttackers)?;
    driver.attack(&[("Bear", 1)])?;
    while driver.state().turn().step() != Step::CombatDamage {
        driver.answer_passively()?;
    }
    if left {
        driver.cast("Smash")?;
    }
    run(&mut driver)?;
    assert_eq!(life(&driver, 0), 40);
    assert_eq!(life(&driver, 1), 15);
    Ok(())
}

/// "Reveal the top card. If it's a creature card, gain its toughness, lose its power, put it into your hand."
#[rstest]
#[case::creature(creature("Wall", 2, &[], 1, 4), 23, 1)]
#[case::no_creature(forest(), 20, 0)]
fn clread9_sapling_reads_the_card_in_the_library(
    #[case] top: Arc<CardDefinition>,
    #[case] total: i32,
    #[case] to_hand: usize,
) -> Result<(), ScriptError> {
    let name = top.name.clone();
    let mut driver = Driver::from_scenario(
        table(2)
            .library(0, [top, island()])
            .battlefield(0, [ready(strict("sapling_of_colfenor"))]),
    )?;
    driver.pass_until(Step::DeclareAttackers)?;
    driver.attack(&[("Sapling of Colfenor", 1)])?;
    run(&mut driver)?;
    assert_eq!(life(&driver, 0), total);
    assert_eq!(named(&driver, Zone::Hand(pid(0)), &name), to_hand);
    Ok(())
}

/// "When you do, choose one": the mode is chosen as the ability goes on the stack, before anyone may respond.
#[test]
fn clread9_hylda_chooses_the_mode_before_a_response() -> Result<(), ScriptError> {
    let chill = spell(
        "Chill",
        r#"{"Tap":{"what":{"Each":[{"Type":"Creature"},{"ControlledBy":"Opponents"}]}}}"#,
    );
    let mut driver = Driver::from_scenario(
        table(2)
            .battlefield(0, [ready(strict("hylda_of_the_icy_crown"))])
            .battlefield(0, lands(1, island))
            .battlefield(1, [ready(bear())])
            .hand(0, [chill]),
    )?;
    driver.cast("Chill")?;
    let mut modes = 0;
    run_with(&mut driver, |driver, kind| match kind {
        DecisionKind::ChooseMode(_) => {
            modes += 1;
            assert!(driver.state().resolving().is_none());
            None
        }
        _ => None,
    })?;
    assert_eq!(modes, 1);
    Ok(())
}

/// The three cards go to the hand only when the spell itself was cast from another zone than the hand.
#[rstest]
#[case::cast_from_hand(false, 1)]
#[case::and_copied(true, 2)]
fn clread9_a_copy_of_see_the_truth_was_not_cast(
    #[case] copied: bool,
    #[case] drawn: usize,
) -> Result<(), ScriptError> {
    let twin = spell(
        "Twin",
        r#"{"CopySpell":{"what":{"Each":["Spell",{"In":"Stack"},"Other"]}}}"#,
    );
    let mut truth = (*free("see_the_truth")).clone();
    truth.types = std::iter::once(CardType::Instant).collect();
    let mut driver = Driver::from_scenario(table(2).hand(0, [Arc::new(truth), twin]))?;
    driver.cast("See the Truth")?;
    if copied {
        driver.cast("Twin")?;
    }
    run(&mut driver)?;
    assert_eq!(hand(&driver, 0), drawn + usize::from(!copied));
    Ok(())
}

/// Damage to the opponents and what they control is dealt at once.
#[test]
fn clread9_sarkhans_unsealing_hits_every_opponent_and_creature() -> Result<(), ScriptError> {
    let mut driver = Driver::from_scenario(
        table(3)
            .battlefield(0, [ready(strict("sarkhans_unsealing")), ready(bear())])
            .battlefield(1, [ready(bear())])
            .battlefield(2, [ready(bear())])
            .hand(0, [free_creature("Wurm", 7, 7)]),
    )?;
    cast(&mut driver, "Wurm")?;
    assert_eq!([1, 2].map(|seat| life(&driver, seat)), [16, 16]);
    assert_eq!([0, 1, 2].map(|seat| held(&driver, seat, "Bear")), [1, 0, 0]);
    Ok(())
}

/// Each opponent who neither sacrifices nor discards loses 3 life.
#[test]
fn clread9_perforating_artist_asks_every_opponent() -> Result<(), ScriptError> {
    let mut driver = Driver::from_scenario(
        table(3)
            .battlefield(0, [ready(strict("perforating_artist")), ready(bear())])
            .hand(1, [island()]),
    )?;
    fight(&mut driver, &[("Bear", 1)], |_, _| None)?;
    driver.idle_until(1, Step::End)?;
    run_with(&mut driver, |_, kind| match kind {
        DecisionKind::ChooseOption(_) => Some(Answer::ChooseOption(OptionChoice(1))),
        DecisionKind::YesNo(options) => Some(Answer::YesNo(YesNoChoice(!options.only_no))),
        _ => None,
    })?;
    assert_eq!([1, 2].map(|seat| life(&driver, seat)), [18, 17]);
    assert_eq!(hand(&driver, 1), 0);
    Ok(())
}

/// What leaves with its object is still read: the card, its counters and its controller.
#[rstest]
fn clread9_cards_that_look_back_find_what_left(
    #[values("champion", "skyfisher", "tome", "ochre", "auntie")] which: &str,
) -> Result<(), ScriptError> {
    match which {
        "champion" => {
            let card = free("champion_of_the_path");
            let mut driver = Driver::from_scenario(table(2).hand(
                0,
                [card, typed("Spark", "Elemental", 1, 1), spell("Doom", DOOM)],
            ))?;
            driver.begin_cast("Champion of the Path")?;
            run(&mut driver)?;
            assert_eq!(named(&driver, Zone::Exile, "Spark"), 1);
            cast(&mut driver, "Doom")?;
            assert_eq!(named(&driver, Zone::Hand(pid(0)), "Spark"), 1);
        }
        "skyfisher" => {
            let mut driver = Driver::from_scenario(
                table(2)
                    .battlefield(0, [ready(strict("skyfisher_spider"))])
                    .graveyard(0, [bear()])
                    .hand(0, [spell("Doom", DOOM)]),
            )?;
            cast(&mut driver, "Doom")?;
            assert_eq!(life(&driver, 0), 22);
            assert_eq!(named(&driver, Zone::Exile, "Skyfisher Spider"), 1);
        }
        "tome" => {
            let tome = with_counters(
                ready(strict("mazemind_tome")),
                CounterKind::Other("page".into()),
                3,
            );
            let mut driver = Driver::from_scenario(table(2).battlefield(0, [tome]))?;
            driver.begin_ability("Mazemind Tome", 0)?;
            run(&mut driver)?;
            assert_eq!(named(&driver, Zone::Exile, "Mazemind Tome"), 1);
            assert_eq!(life(&driver, 0), 24);
        }
        "ochre" => {
            let jelly = with_counters(ready(strict("ochre_jelly")), CounterKind::PlusOnePlusOne, 5);
            let mut driver = Driver::from_scenario(
                table(2)
                    .battlefield(0, [jelly])
                    .hand(0, [spell("Doom", DOOM)]),
            )?;
            cast(&mut driver, "Doom")?;
            driver.idle_until(1, Step::End)?;
            run(&mut driver)?;
            assert_eq!(held(&driver, 0, "Ochre Jelly"), 1);
            assert_eq!(
                counters(&driver, "Ochre Jelly", &CounterKind::PlusOnePlusOne),
                2
            );
        }
        _ => {
            let blight = spell(
                "Blight",
                r#"{"PutCounters":{"on":{"Each":[{"Type":"Creature"},{"Not":{"Supertype":"Legendary"}}]},"counter":"-1/-1","count":2}}"#,
            );
            let mut driver = Driver::from_scenario(
                table(2)
                    .battlefield(0, [ready(strict("auntie_ool_cursewretch")), ready(bear())])
                    .battlefield(1, [ready(bear())])
                    .hand(0, [blight]),
            )?;
            cast(&mut driver, "Blight")?;
            assert_eq!((hand(&driver, 0), life(&driver, 1)), (1, 19));
        }
    }
    Ok(())
}

/// Every spell and ability of the opponents is countered, and a Faerie comes for each.
#[test]
fn clread9_glen_elendra_counters_the_spells_of_the_opponents() -> Result<(), ScriptError> {
    let mut driver = Driver::from_scenario(
        table(2)
            .hand(0, [free("glen_elendras_answer"), balm()])
            .hand(1, [balm(), balm()]),
    )?;
    driver.cast("Balm")?;
    driver.pass()?;
    for _ in 0..2 {
        driver.cast("Balm")?;
    }
    driver.pass()?;
    driver.cast("Glen Elendra's Answer")?;
    run(&mut driver)?;
    assert_eq!((life(&driver, 0), life(&driver, 1)), (21, 20));
    assert_eq!(held(&driver, 0, "Faerie"), 2);
    Ok(())
}

/// The spell cast from the hand is exiled and one other card of the pool is cast in its place.
#[test]
fn clread9_knowledge_pool_trades_the_spell_for_one_of_the_pool() -> Result<(), ScriptError> {
    let salve = || spell("Salve", r#"{"GainLife":{"amount":5}}"#);
    let mut driver = Driver::from_scenario(
        table(2)
            .library(0, [salve(), salve(), island(), island()])
            .hand(0, [free("knowledge_pool"), balm()]),
    )?;
    cast(&mut driver, "Knowledge Pool")?;
    cast(&mut driver, "Balm")?;
    assert_eq!(life(&driver, 0), 25);
    assert_eq!(named(&driver, Zone::Exile, "Balm"), 1);
    assert_eq!(named(&driver, Zone::Exile, "Salve"), 1);
    Ok(())
}

/// A free instant with a target of the filter that gains its controller 1 life.
fn pointing(object: &str, mana: u32) -> Arc<CardDefinition> {
    let ability: Ability = serde_json::from_str(&format!(
        r#"{{"Spell":{{"targets":[{{"what":{{"Object":{object}}}}}],"effects":[{{"GainLife":{{"amount":1}}}}]}}}}"#
    ))
    .unwrap();
    Arc::new(
        CardDefinition::new("Point")
            .with_type(CardType::Instant)
            .with_mana_cost(cost(mana, &[]))
            .with_rules(ability),
    )
}

/// The filter of a spell, a creature card in a graveyard or a creature.
fn target_kind(kind: &str) -> &'static str {
    match kind {
        "spell" => r#"["Spell"]"#,
        "card" => r#"[{"Type":"Creature"},{"In":"Graveyard"}]"#,
        _ => r#"[{"Type":"Creature"},{"In":"Battlefield"},{"ControlledBy":"Opponents"}]"#,
    }
}

/// "A permanent you control" is on the battlefield: a creature spell or a creature card in your graveyard that becomes a
/// target wakes nothing.
#[rstest]
fn clread9_a_permanent_that_becomes_a_target_is_on_the_battlefield(
    #[values(
        "leovold_emissary_of_trest",
        "leyline_of_combustion",
        "rayne_academy_chancellor",
        "mila_crafty_companion_lukka_wayward_bonder"
    )]
    watcher: &str,
    #[values("spell", "card", "permanent")] target: &str,
) -> Result<(), ScriptError> {
    let mut driver = Driver::from_scenario(
        table(2)
            .battlefield(0, [ready(strict(watcher)), ready(bear())])
            .graveyard(0, [free_creature("Shade", 1, 1)])
            .hand(0, [free_creature("Sprite", 1, 1)])
            .hand(1, [pointing(target_kind(target), 0)]),
    )?;
    driver.cast("Sprite")?;
    driver.pass()?;
    driver.begin_cast("Point")?;
    let DecisionKind::ChooseTargets(options) = driver.decision()?.kind.clone() else {
        panic!("no target is asked for");
    };
    let bear = all(&driver, Zone::Battlefield, "Bear");
    let aim = options.legal.iter().find(|legal| {
        target != "permanent" || matches!(legal, Target::Object(o) if bear.contains(&o.id))
    });
    driver.answer(Answer::ChooseTargets(TargetChoice::Targets(vec![
        *aim.unwrap(),
    ])))?;
    driver.answer(Answer::PayMana(PayChoice::Auto))?;
    run(&mut driver)?;
    let woke = hand(&driver, 0) > 0 || life(&driver, 1) < 21;
    assert_eq!(woke, target == "permanent", "{watcher}, {target}");
    Ok(())
}

/// "Spells you cast that target a creature cost {2} less": a spell that targets a creature card does not.
#[rstest]
#[case::a_creature("permanent", true)]
#[case::a_creature_card("card", false)]
fn clread9_a_spell_that_targets_a_creature_targets_a_permanent(
    #[case] target: &str,
    #[case] cheaper: bool,
) -> Result<(), ScriptError> {
    let mut driver = Driver::from_scenario(
        table(2)
            .battlefield(0, [ready(strict("killian_ink_duelist"))])
            .battlefield(1, [ready(bear())])
            .graveyard(1, [bear()])
            .hand(0, [pointing(target_kind(target), 2)]),
    )?;
    assert_eq!(driver.begin_cast("Point").is_ok(), cheaper);
    Ok(())
}

/// A spell whose own target is a card in a graveyard names it so ("if it targets a creature card").
#[rstest]
fn clread9_a_creature_card_in_a_graveyard_makes_the_spell_cheaper(
    #[values("no_one_left_behind", "revoke_demise")] slug: &str,
    #[values(3, 4)] mana: u32,
) -> Result<(), ScriptError> {
    let card = strict(slug);
    let lands = if slug == "revoke_demise" { 3 } else { 2 };
    let mut driver = Driver::from_scenario(
        table(2)
            .battlefield(0, lands_of(lands))
            .graveyard(0, [creature("Shade", mana, &[], 1, 1)])
            .hand(0, [card.clone()]),
    )?;
    assert_eq!(driver.begin_cast(&card.name).is_ok(), mana == 3);
    Ok(())
}

/// Lands that give black mana.
fn lands_of(count: usize) -> Vec<mtg_engine::setup::PresetPermanent> {
    lands(count, swamp)
}

/// "A player or permanent becomes the target of an ability you control": Loki draws for either, once each turn, and not
/// for a spell.
#[rstest]
#[case::a_player("Pinger", "player", 1)]
#[case::a_permanent("Pinger", "permanent", 1)]
#[case::by_a_spell("Point", "permanent", 0)]
fn clread9_loki_draws_when_an_ability_targets_a_player_or_permanent(
    #[case] by: &str,
    #[case] at: &str,
    #[case] drawn: usize,
) -> Result<(), ScriptError> {
    let pings: Ability = serde_json::from_str(
        r#"{"Activated":{"cost":["Tap"],"targets":[{"what":"AnyTarget"}],"effects":[{"DealDamage":{"to":{"Target":0},"amount":1}}]}}"#,
    )
    .unwrap();
    let pinger = Arc::new(
        (*creature("Pinger", 1, &[], 1, 1))
            .clone()
            .with_rules(pings),
    );
    let mut driver = Driver::from_scenario(
        table(2)
            .battlefield(0, [ready(strict("loki_god_of_mischief")), ready(pinger)])
            .battlefield(1, [ready(bear())])
            .hand(0, [pointing(target_kind("permanent"), 0)]),
    )?;
    if by == "Point" {
        driver.begin_cast(by)?;
    } else {
        driver.begin_activation(by)?;
    }
    let target = if at == "player" {
        driver.target_player(1)
    } else {
        driver.target_named("Bear")?
    };
    let before = hand(&driver, 0) - usize::from(by == "Point" && hand(&driver, 0) > 0);
    driver.choose_targets(&[target])?;
    run(&mut driver)?;
    assert_eq!(hand(&driver, 0) - before, drawn);
    Ok(())
}

/// Every card of the chosen name leaves the graveyard, hand and library at once, the others stay, and only the cards
/// exiled from the hand are counted.
#[rstest]
#[case::memoricide("memoricide", 0, 0)]
#[case::slaughter_games("slaughter_games", 0, 0)]
#[case::infinite_obliteration("infinite_obliteration", 0, 0)]
#[case::stain_the_mind("stain_the_mind", 0, 0)]
#[case::dispossess("dispossess", 0, 0)]
#[case::lost_legacy("lost_legacy", 1, 0)]
#[case::necromentia("necromentia", 0, 1)]
fn clread9_every_card_of_a_chosen_name_is_exiled(
    #[case] slug: &str,
    #[case] drawn: usize,
    #[case] zombies: usize,
) -> Result<(), ScriptError> {
    let gone = || {
        if slug == "dispossess" {
            artifact("Relic")
        } else {
            creature("Relic", 1, &[], 1, 1)
        }
    };
    let card = free(slug);
    let mut driver = Driver::from_scenario(
        table(2)
            .hand(0, [card.clone(), gone()])
            .graveyard(1, [gone(), bear()])
            .hand(1, [gone(), bear()])
            .library(1, [gone(), gone(), bear(), island()]),
    )?;
    driver.begin_cast(&card.name)?;
    let opponent = driver.target_player(1);
    driver.choose_targets(&[opponent])?;
    run_with(&mut driver, |_, kind| match kind {
        DecisionKind::ChooseName(_) => Some(Answer::ChooseName(NameChoice("Relic".to_owned()))),
        DecisionKind::ChooseCards(options) => Some(Answer::ChooseCards(CardsChoice(
            options.from[..options.max as usize].to_vec(),
        ))),
        _ => None,
    })?;
    assert_eq!(named(&driver, Zone::Exile, "Relic"), 4, "{slug}");
    assert_eq!(hand(&driver, 0), 1, "your own stays");
    assert_eq!(hand(&driver, 1), 1 + drawn);
    assert_eq!(held(&driver, 1, "Zombie"), zombies);
    Ok(())
}
