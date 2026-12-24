//! Goal: drafts and cards a reading of the plays 451 to 600 found playing other than printed play as printed, one scenario table per cause: one opponent makes a choice "an opponent" makes at every table size, cards every player puts onto the battlefield enter together, each of several cards is cast, "you attacked" counts your attacks alone, and the single faults of the drafts around them.
#![allow(clippy::unwrap_used, clippy::expect_used)]

use std::sync::Arc;

use mtg_cards::CardDefinition;
use mtg_cards::ability::Ability;
use mtg_cards::value::CounterKind;
use mtg_core::card::{CardType, Supertype};
use mtg_core::color::Color;
use mtg_core::ids::{ObjectId, PlayerId};
use mtg_engine::characteristics::characteristics;
use mtg_engine::choose::{CardsChoice, ChoiceOption, OptionChoice, TargetChoice, YesNoChoice};
use mtg_engine::decision::{Answer, DecisionKind};
use mtg_engine::events::Event;
use mtg_engine::turn::Step;
use mtg_engine::zones::Zone;
use mtg_testkit::cards::{
    burn, cost, creature, forest, free_creature, instant, island, mountain, plains, swamp,
};
use mtg_testkit::{Driver, ScriptError, ready, with_counters};
use rstest::rstest;

use crate::rk3_judged::{
    all, artifact, bear, hand, held, lands, life, named, pid, run, run_with, spell, strict, table,
};

/// The draft or card `slug` with a mana cost of {0}.
fn free(slug: &str) -> Arc<CardDefinition> {
    Arc::new((*strict(slug)).clone().with_mana_cost(cost(0, &[])))
}

/// A 1/1 that gains its controller 1 life whenever another creature enters.
fn warden() -> Arc<CardDefinition> {
    let gains: Ability = serde_json::from_str(
        r#"{"Triggered":{"when":{"ZoneChange":{"what":[{"Type":"Creature"},"Other"],"to":"Battlefield"}},"effects":[{"GainLife":{"amount":1}}]}}"#,
    )
    .unwrap();
    Arc::new(
        CardDefinition::new("Warden")
            .with_type(CardType::Creature)
            .with_mana_cost(cost(1, &[]))
            .with_power_toughness(1, 1)
            .with_rules(gains),
    )
}

/// The option that names the seat, when the question is which opponent.
fn seat_option(options: &[ChoiceOption], seat: usize) -> Option<usize> {
    options
        .iter()
        .position(|option| *option == ChoiceOption::Player(pid(seat)))
}

/// Whose cards the spell chooses among, and what becomes of them, on seat 0's side.
#[rstest]
#[case::murmurs("murmurs_from_beyond", 2, 1)]
#[case::steam_augury("steam_augury", 1, 4)]
#[case::hostile_negotiations("hostile_negotiations", 3, 3)]
#[case::realms_uncharted("realms_uncharted", 2, 2)]
#[case::elemental_teachings("elemental_teachings", 0, 2)]
#[case::threats_undetected("threats_undetected", 2, 0)]
#[case::guided_passage("guided_passage", 3, 0)]
fn clread6_an_opponent_you_pick_makes_the_choice(
    #[case] slug: &str,
    #[case] to_hand: usize,
    #[case] to_graveyard: usize,
    #[values(2, 3, 4)] seats: usize,
) -> Result<(), ScriptError> {
    let card = free(slug);
    let name = card.name.clone();
    let mut driver = Driver::from_scenario(
        table(seats)
            .library(
                0,
                [
                    forest(),
                    island(),
                    swamp(),
                    plains(),
                    creature("One", 1, &[], 1, 1),
                    creature("Two", 2, &[], 2, 2),
                    creature("Three", 3, &[], 3, 3),
                    creature("Four", 4, &[], 4, 4),
                    burn("Zap", 1),
                    burn("Bolt", 3),
                ],
            )
            .hand(0, [card]),
    )?;
    driver.cast(&name)?;
    let last = seats - 1;
    let mut asked: Vec<PlayerId> = Vec::new();
    let mut picked = 0;
    run_with(&mut driver, |driver, kind| {
        let by = driver.decision().unwrap().player;
        match kind {
            DecisionKind::ChooseOption(options)
                if seat_option(&options.options, last).is_some() =>
            {
                assert_eq!(by, pid(0), "the controller says who");
                assert_eq!(options.options.len(), seats - 1);
                picked += 1;
                let at = seat_option(&options.options, last).unwrap();
                Some(Answer::ChooseOption(OptionChoice(at)))
            }
            DecisionKind::ChooseCards(options) if by == pid(0) => {
                // A search finds as many as it may; the separation of piles puts one card alone.
                let most = options.max as usize;
                let take = if options.text.starts_with("Separate") {
                    1
                } else {
                    most
                };
                Some(Answer::ChooseCards(CardsChoice(
                    options.from[..take].to_vec(),
                )))
            }
            DecisionKind::ChooseCards(_) | DecisionKind::ChooseOption(_) if by != pid(0) => {
                asked.push(by);
                None
            }
            _ => None,
        }
    })?;
    assert_eq!(picked, usize::from(seats > 2), "which opponent, asked once");
    assert!(!asked.is_empty(), "the opponent chooses");
    assert!(asked.iter().all(|by| *by == pid(last)), "one opponent only");
    assert_eq!(hand(&driver, 0), to_hand);
    let mine = driver.state().zone(Zone::Graveyard(pid(0)));
    let others = mine
        .iter()
        .filter(|id| driver.state().object(**id).unwrap().card().name != name);
    assert_eq!(others.count(), to_graveyard);
    Ok(())
}

/// Every player picks before any card enters, and the cards enter at once: each Warden sees all the others.
#[rstest]
#[case::exhume("exhume", true, false)]
#[case::show_and_tell("show_and_tell", false, false)]
#[case::the_great_aurora_like("tempting_wurm", false, true)]
fn clread6_cards_each_player_puts_enter_together(
    #[case] slug: &str,
    #[case] from_graveyard: bool,
    #[case] opponents_only: bool,
    #[values(2, 3, 4)] seats: usize,
) -> Result<(), ScriptError> {
    let card = free(slug);
    let name = card.name.clone();
    let mut scenario = table(seats);
    for seat in 1..seats {
        scenario = if from_graveyard {
            scenario.graveyard(seat, [warden()])
        } else {
            scenario.hand(seat, [warden()])
        };
    }
    scenario = if from_graveyard {
        scenario.graveyard(0, [warden()]).hand(0, [card])
    } else {
        scenario.hand(0, [card, warden()])
    };
    let mut driver = Driver::from_scenario(scenario)?;
    driver.cast(&name)?;
    run(&mut driver)?;
    let entered = seats - usize::from(opponents_only);
    assert_eq!(named(&driver, Zone::Battlefield, "Warden"), entered);
    for seat in usize::from(opponents_only)..seats {
        assert_eq!(
            life(&driver, seat),
            20 + i32::try_from(entered).unwrap() - 1,
            "seat {seat} sees every other Warden"
        );
    }
    Ok(())
}

/// "Starting with you, each player may put a permanent card ... Repeat this process": one card after another.
#[rstest]
fn clread6_a_repeated_process_puts_one_card_after_another(
    #[values(2, 3, 4)] seats: usize,
) -> Result<(), ScriptError> {
    let mut scenario = table(seats).hand(0, [free("eureka"), warden()]);
    for seat in 1..seats {
        scenario = scenario.hand(seat, [warden()]);
    }
    let mut driver = Driver::from_scenario(scenario)?;
    driver.cast("Eureka")?;
    run(&mut driver)?;
    for seat in 0..seats {
        let later = i32::try_from(seats - 1 - seat).unwrap();
        assert_eq!(life(&driver, seat), 20 + later, "seat {seat}");
    }
    Ok(())
}

/// Each spell of the group is cast, and a rider of the cast meets each of them.
#[rstest]
#[case::one_a_player("diluvian_primordial", 3, 1, 3)]
#[case::two_players("diluvian_primordial", 4, 1, 3)]
#[case::within_the_total("invoke_calamity", 2, 2, 3)]
#[case::from_the_top("improvisation_capstone", 2, 2, 2)]
fn clread6_every_card_of_the_group_is_cast(
    #[case] slug: &str,
    #[case] seats: usize,
    #[case] each: usize,
    #[case] value: u32,
) -> Result<(), ScriptError> {
    let card = free(slug);
    let name = card.name.clone();
    let bolt = || {
        let gains: Ability =
            serde_json::from_str(r#"{"Spell":{"effects":[{"GainLife":{"amount":1}}]}}"#).unwrap();
        Arc::new(
            CardDefinition::new("Balm")
                .with_type(CardType::Instant)
                .with_mana_cost(cost(value, &[]))
                .with_rules(gains),
        )
    };
    let mut scenario = table(seats).hand(0, [card]);
    let mut wanted = each;
    if slug == "diluvian_primordial" {
        for seat in 1..seats {
            scenario = scenario.graveyard(seat, [bolt()]);
        }
        wanted = each * (seats - 1);
    } else if slug == "invoke_calamity" {
        scenario = scenario.graveyard(0, [bolt(), bolt()]);
    } else {
        scenario = scenario.library(0, [bolt(), bolt(), island()]);
    }
    let mut driver = Driver::from_scenario(scenario)?;
    driver.cast(&name)?;
    run_with(&mut driver, |_, kind| match kind {
        DecisionKind::ChooseTargets(options) => Some(Answer::ChooseTargets(TargetChoice::Targets(
            options.legal.clone(),
        ))),
        DecisionKind::ChooseCards(options) => {
            let take = (options.max as usize).min(options.from.len());
            Some(Answer::ChooseCards(CardsChoice(
                options.from[..take].to_vec(),
            )))
        }
        _ => None,
    })?;
    assert_eq!(life(&driver, 0), 20 + i32::try_from(wanted).unwrap());
    if slug != "improvisation_capstone" {
        assert_eq!(
            named(&driver, Zone::Exile, "Balm"),
            wanted,
            "exiled instead"
        );
    }
    Ok(())
}

/// Two spells with a total over six are never chosen together.
#[test]
fn clread6_invoke_calamity_keeps_to_its_total() -> Result<(), ScriptError> {
    let mut driver = Driver::from_scenario(
        table(2)
            .graveyard(0, [instant("Large", 4, &[]), instant("Small", 3, &[])])
            .hand(0, [free("invoke_calamity")]),
    )?;
    driver.cast("Invoke Calamity")?;
    while !matches!(driver.decision()?.kind, DecisionKind::ChooseCards(_)) {
        driver.pass()?;
    }
    let DecisionKind::ChooseCards(options) = driver.decision()?.kind.clone() else {
        panic!("the spells are chosen");
    };
    let both = Answer::ChooseCards(CardsChoice(options.from.clone()));
    assert!(driver.answer(both).is_err(), "seven is more than six");
    let one = Answer::ChooseCards(CardsChoice(options.from[..1].to_vec()));
    driver.answer(one)?;
    Ok(())
}

/// The permission of a card exiled earlier lasts for the turns you attacked, not those of an opponent.
#[rstest]
#[case::your_token(0, true)]
#[case::their_token(1, false)]
fn clread6_only_your_own_attack_opens_the_card(
    #[case] attacker: usize,
    #[case] open: bool,
) -> Result<(), ScriptError> {
    let token = r#"{"CreateToken":{"who":"EachPlayer","token":{"Custom":{"name":"Soldier","types":["Creature"],"subtypes":["Soldier"],"power":1,"toughness":1}}}}"#;
    let balm = spell("Balm", r#"{"GainLife":{"amount":1}}"#);
    let mut driver = Driver::from_scenario(
        table(2)
            .battlefield(0, [ready(strict("neyali_suns_vanguard"))])
            .library(0, [island(), balm, island(), island(), island()])
            .hand(0, [spell("Muster", token)]),
    )?;
    driver.cast("Muster")?;
    run(&mut driver)?;
    // Seat 0's token attacks on turn 3 and exiles the card; seat 1's attacks on turn 4.
    driver.idle_until(3, Step::DeclareAttackers)?;
    let mine = all(&driver, Zone::Battlefield, "Soldier")
        .into_iter()
        .find(|id| mtg_engine::characteristics::controller_of(driver.state(), *id) == Some(pid(0)))
        .unwrap();
    attack_with(&mut driver, mine, 1)?;
    run(&mut driver)?;
    assert_eq!(named(&driver, Zone::Exile, "Balm"), 1);
    if attacker == 1 {
        driver.idle_until(4, Step::DeclareAttackers)?;
        let theirs = all(&driver, Zone::Battlefield, "Soldier")
            .into_iter()
            .find(|id| {
                mtg_engine::characteristics::controller_of(driver.state(), *id) == Some(pid(1))
            })
            .unwrap();
        attack_with(&mut driver, theirs, 0)?;
        driver.pass()?;
    }
    let card = all(&driver, Zone::Exile, "Balm")[0];
    let DecisionKind::Priority(options) = &driver.decision()?.kind else {
        panic!("seat 0 has priority: {:?}", driver.decision()?);
    };
    assert_eq!(driver.decision()?.player, pid(0));
    assert_eq!(options.castable.contains(&card), open);
    Ok(())
}

/// Attacks the player in the seat with the creature.
fn attack_with(driver: &mut Driver, attacker: ObjectId, seat: usize) -> Result<(), ScriptError> {
    let answer = Answer::DeclareAttackers(vec![(
        attacker,
        mtg_engine::combat::AttackTarget::Player(pid(seat)),
    )]);
    driver.answer(answer)?;
    Ok(())
}

/// Two nonland cards repeat the mill when they share a color with each other, not each with itself.
#[rstest]
#[case::two_colors(&[Color::Red], &[Color::Green], 2)]
#[case::one_color(&[Color::Red], &[Color::Red], 4)]
#[case::one_of_two_colors(&[Color::Red, Color::Blue], &[Color::Blue], 4)]
#[case::colorless(&[], &[], 2)]
fn clread6_the_mill_repeats_for_a_shared_color(
    #[case] first: &[Color],
    #[case] second: &[Color],
    #[case] milled: usize,
) -> Result<(), ScriptError> {
    let mut driver = Driver::from_scenario(
        table(2)
            .battlefield(0, [ready(strict("sphinxs_tutelage"))])
            .library(
                1,
                [
                    creature("One", 1, first, 1, 1),
                    creature("Two", 1, second, 1, 1),
                    island(),
                    island(),
                    island(),
                ],
            )
            .hand(0, [spell("Study", r#"{"Draw":{}}"#)]),
    )?;
    driver.cast("Study")?;
    run(&mut driver)?;
    let gone = driver.state().zone(Zone::Graveyard(pid(1))).len();
    assert_eq!(gone, milled);
    Ok(())
}

/// "The same name as another": a card or permanent does not share a name with itself.
#[rstest]
#[case::eye("eye_of_singularity", 1)]
#[case::hint("hint_of_insanity", 1)]
fn clread6_a_name_is_shared_with_another(
    #[case] slug: &str,
    #[case] left: usize,
) -> Result<(), ScriptError> {
    let card = free(slug);
    let name = card.name.clone();
    let three = || [bear(), bear(), creature("Scout", 1, &[], 1, 1)];
    let scenario = table(2).hand(0, [card]);
    let hint = slug == "hint_of_insanity";
    let mut driver = Driver::from_scenario(if hint {
        scenario.hand(1, three())
    } else {
        scenario.battlefield(1, three().map(ready))
    })?;
    driver.begin_cast(&name)?;
    run_with(&mut driver, |driver, kind| match kind {
        DecisionKind::ChooseTargets(_) => Some(Answer::ChooseTargets(TargetChoice::Targets(vec![
            driver.target_player(1),
        ]))),
        _ => None,
    })?;
    let zone = if hint {
        Zone::Hand(pid(1))
    } else {
        Zone::Battlefield
    };
    assert_eq!(named(&driver, zone, "Bear"), 0);
    assert_eq!(named(&driver, zone, "Scout"), left);
    Ok(())
}

/// Every owner pays after the last cast, and only for the spells that were cast.
#[rstest]
fn clread6_kefka_makes_owners_pay_after_every_cast(
    #[values(0, 1, 2)] casts: usize,
) -> Result<(), ScriptError> {
    let mut scenario = table(3).battlefield(0, [ready(strict("kefka_dancing_mad"))]);
    for seat in 1..3 {
        scenario = scenario.graveyard(seat, [instant("Balm", 3, &[])]);
    }
    let mut driver = Driver::from_scenario(scenario)?;
    driver.idle_until(1, Step::End)?;
    let mut said = 0;
    let events = run_with(&mut driver, |_, kind| match kind {
        DecisionKind::YesNo(_) => {
            said += 1;
            Some(Answer::YesNo(YesNoChoice(said <= casts)))
        }
        _ => None,
    })?;
    let last_cast = events
        .iter()
        .rposition(|event| matches!(event, Event::SpellCast { .. }));
    let first_loss = events
        .iter()
        .position(|event| matches!(event, Event::LifeLost { .. }));
    assert_eq!(last_cast.is_some(), casts > 0);
    assert!(last_cast.is_none() || last_cast < first_loss);
    let lost = [1, 2].map(|seat| 20 - life(&driver, seat));
    assert_eq!(lost.iter().sum::<i32>(), 3 * i32::try_from(casts).unwrap());
    Ok(())
}

/// Ninjutsu triggers Satoru, another ability activated from the hand does not.
#[rstest]
#[case::ninjutsu(true)]
#[case::cycling(false)]
fn clread6_satoru_sees_ninjutsu_alone(#[case] ninjutsu: bool) -> Result<(), ScriptError> {
    let cycling: Ability = serde_json::from_str(r#"{"Keyword":{"Cycling":"{1}"}}"#).unwrap();
    let card = if ninjutsu {
        bear()
    } else {
        Arc::new((*bear()).clone().with_rules(cycling))
    };
    let mut driver = Driver::from_scenario(
        table(2)
            .battlefield(
                0,
                [
                    ready(strict("satoru_umezawa")),
                    ready(creature("Scout", 1, &[], 1, 1)),
                ],
            )
            .battlefield(0, lands(2, island))
            .battlefield(0, lands(2, swamp))
            .hand(0, [card]),
    )?;
    driver.pass_until(Step::DeclareAttackers)?;
    driver.attack(&[("Scout", 1)])?;
    driver.pass_until(Step::DeclareBlockers)?;
    if matches!(driver.decision()?.kind, DecisionKind::DeclareBlockers(_)) {
        driver.block(&[])?;
    }
    let offered = driver.offered_abilities("Bear")?;
    driver.begin_ability("Bear", offered[0])?;
    let mut looked = 0;
    run_with(&mut driver, |_, kind| {
        if matches!(kind, DecisionKind::ChooseCards(options) if options.from.len() == 3) {
            looked += 1;
        }
        None
    })?;
    assert_eq!(looked, usize::from(ninjutsu));
    Ok(())
}

/// The first activation of an artifact costs less, the second its full cost.
#[test]
fn clread6_only_the_first_activation_costs_less() -> Result<(), ScriptError> {
    let pump: Ability = serde_json::from_str(
        r#"{"Activated":{"cost":"{3}","effects":[{"GainLife":{"amount":1}}]}}"#,
    )
    .unwrap();
    let engine = Arc::new((*artifact("Engine")).clone().with_rules(pump));
    let mut driver = Driver::from_scenario(
        table(2)
            .battlefield(
                0,
                [ready(strict("tezzeret_betrayer_of_flesh")), ready(engine)],
            )
            .battlefield(0, lands(4, island)),
    )?;
    let untapped = |driver: &Driver| {
        let islands = all(driver, Zone::Battlefield, "Island");
        islands
            .into_iter()
            .filter(|id| !crate::rk3_judged::tapped(driver, *id))
            .count()
    };
    for left in [3, 0] {
        driver.begin_activation("Engine")?;
        run(&mut driver)?;
        assert_eq!(untapped(&driver), left);
    }
    assert_eq!(life(&driver, 0), 22);
    Ok(())
}

/// The Irencrag becomes the Equipment by its new name.
#[test]
fn clread6_the_irencrag_is_renamed() -> Result<(), ScriptError> {
    let legend = Arc::new(
        (*bear())
            .clone()
            .with_mana_cost(cost(0, &[]))
            .with_supertype(Supertype::Legendary),
    );
    let mut driver = Driver::from_scenario(
        table(2)
            .battlefield(0, [ready(strict("the_irencrag"))])
            .hand(0, [legend]),
    )?;
    let stone = driver.id_of("The Irencrag")?;
    driver.cast("Bear")?;
    run(&mut driver)?;
    let is = characteristics(driver.state(), stone).unwrap();
    assert_eq!(is.name_for("The Irencrag"), "Everflame, Heroes' Legacy");
    assert!(is.types.contains(CardType::Artifact));
    Ok(())
}

/// The coffin turns with three counters or more, each time anew, and with fewer stays.
#[rstest]
#[case::the_first(0, false)]
#[case::the_second(1, false)]
#[case::the_third(2, true)]
#[case::more(5, true)]
fn clread6_the_coffin_opens_at_three(
    #[case] on: u32,
    #[case] opens: bool,
) -> Result<(), ScriptError> {
    let kill = r#"{"Destroy":{"what":{"Each":[{"Type":"Creature"}]}}}"#;
    let mut driver = Driver::from_scenario(
        table(2)
            .battlefield(0, [ready(strict("edgar_charmed_groom_edgar_markovs_coffin"))])
            .hand(
                0,
                [
                    spell("Stake", kill),
                    spell(
                        "Wait",
                        &format!(
                            r#"{{"PutCounters":{{"on":{{"Each":[{{"Type":"Artifact"}}]}},"counter":{{"Other":"bloodline"}},"count":{on}}}}}"#
                        ),
                    ),
                ],
            ),
    )?;
    driver.cast("Stake")?;
    run(&mut driver)?;
    if on > 0 {
        driver.cast("Wait")?;
        run(&mut driver)?;
    }
    driver.idle_until(3, Step::Draw)?;
    let state = driver.state();
    let id = state
        .zone(Zone::Battlefield)
        .iter()
        .copied()
        .find(|id| {
            !state
                .object(*id)
                .unwrap()
                .card()
                .name
                .starts_with("Vampire")
        })
        .unwrap();
    let is = characteristics(driver.state(), id).unwrap();
    assert_eq!(is.types.contains(CardType::Creature), opens);
    let left = driver.state().object(id).unwrap().permanent().unwrap();
    let held = left.counters_of(&CounterKind::Other("bloodline".into()));
    assert_eq!(held, if opens { 0 } else { on + 1 });
    Ok(())
}

/// One token for each flip won, all at once, with haste that a copy of the token does not have.
#[test]
fn clread6_the_march_makes_a_token_for_each_win() -> Result<(), ScriptError> {
    let mut seen = std::collections::BTreeSet::new();
    for seed in 0..12 {
        let mut driver = Driver::from_scenario(
            table(2)
                .seed(seed)
                .battlefield(0, [ready(strict("mirror_march"))])
                .hand(0, [free_creature("Scout", 1, 1)]),
        )?;
        driver.cast("Scout")?;
        let events = run(&mut driver)?;
        let wins = events
            .iter()
            .filter(|event| matches!(event, Event::CoinFlipped { won: true, .. }))
            .count();
        assert_eq!(held(&driver, 0, "Scout"), 1 + wins);
        seen.insert(wins);
        driver.idle_until(1, Step::End)?;
        run(&mut driver)?;
        assert_eq!(held(&driver, 0, "Scout"), 1, "the tokens are exiled");
    }
    assert!(seen.len() > 1, "wins vary with the seed: {seen:?}");
    Ok(())
}

/// Protection comes from the opponents who put counters on a creature, not from one with none.
#[rstest]
fn clread6_noble_heritage_counts_who_did(
    #[values(true, false)] has_creature: bool,
) -> Result<(), ScriptError> {
    let leader = Arc::new((*bear()).clone().with_supertype(Supertype::Legendary));
    let mut scenario = table(2)
        .format(Arc::new(mtg_engine::format::Commander))
        .commanders(0, [leader])
        .battlefield(0, [ready(strict("noble_heritage"))])
        .battlefield(0, lands(2, island))
        .battlefield(1, lands(1, mountain))
        .hand(1, [burn("Zap", 3)]);
    if has_creature {
        scenario = scenario.battlefield(1, [ready(creature("Foe", 1, &[], 1, 1))]);
    }
    let mut driver = Driver::from_scenario(scenario)?;
    driver.cast("Bear")?;
    run(&mut driver)?;
    driver.pass()?;
    driver.begin_cast("Zap")?;
    let mut me = false;
    for _ in 0..5 {
        if let DecisionKind::ChooseTargets(options) = &driver.decision()?.kind {
            me = options.legal.contains(&driver.target_player(0));
            break;
        }
        driver.answer_passively()?;
    }
    assert_eq!(me, !has_creature, "protection from the one who did");
    Ok(())
}

/// The player who takes the extra turn can't target the player who gained protection from them; another opponent can.
#[rstest]
fn clread6_protection_from_the_targeted_player_lasts(
    #[values(1, 2)] zapper: usize,
) -> Result<(), ScriptError> {
    let mut driver = Driver::from_scenario(
        table(3)
            .hand(0, [free("eon_frolicker")])
            .battlefield(zapper, lands(1, mountain))
            .hand(zapper, [burn("Zap", 3)]),
    )?;
    driver.cast("Eon Frolicker")?;
    run(&mut driver)?;
    while driver.decision()?.player != pid(zapper) {
        driver.pass()?;
    }
    driver.begin_cast("Zap")?;
    let mut me = None;
    for _ in 0..5 {
        if let DecisionKind::ChooseTargets(options) = &driver.decision()?.kind {
            me = Some(options.legal.contains(&driver.target_player(0)));
            break;
        }
        driver.answer_passively()?;
    }
    assert_eq!(me, Some(zapper == 2));
    Ok(())
}

/// Creatures of other players that carry an Equipment are not counted.
#[rstest]
#[case::untouched(0)]
#[case::with_counters_on_the_attacker(5)]
fn clread6_cloud_makes_treasures_from_seven_power(#[case] grown: u32) -> Result<(), ScriptError> {
    let cloud = strict("cloud_ex_soldier");
    let name = cloud.name.clone();
    let mut driver = Driver::from_scenario(table(2).battlefield(
        0,
        [with_counters(
            ready(cloud),
            CounterKind::PlusOnePlusOne,
            grown,
        )],
    ))?;
    driver.pass_until(Step::DeclareAttackers)?;
    driver.attack(&[(&name, 1)])?;
    run(&mut driver)?;
    assert_eq!(held(&driver, 0, "Treasure"), if grown > 0 { 2 } else { 0 });
    assert_eq!(hand(&driver, 0), 0, "nothing is equipped");
    Ok(())
}

/// A card exiled by name is found again in exile by the steps after it.
#[rstest]
#[case::pod("synthesis_pod")]
#[case::kasmina("kasmina_enigma_sage")]
#[case::kefka("kefka_dancing_mad")]
fn clread6_a_card_exiled_by_name_is_cast_from_exile(#[case] slug: &str) -> Result<(), ScriptError> {
    let balm = || {
        let gains: Ability =
            serde_json::from_str(r#"{"Spell":{"effects":[{"GainLife":{"amount":5}}]}}"#).unwrap();
        Arc::new(
            CardDefinition::new("Balm")
                .with_type(CardType::Instant)
                .with_mana_cost(cost(1, &[Color::Blue]))
                .with_rules(gains),
        )
    };
    let card = strict(slug);
    let name = card.name.clone();
    let mut held = ready(card);
    // The pod finds a card of one more than the spell exiled for it.
    if slug == "kasmina_enigma_sage" {
        held = with_counters(held, CounterKind::Loyalty, 9);
    }
    let mut driver = Driver::from_scenario(
        table(2)
            .battlefield(0, [held])
            .battlefield(0, lands(3, island))
            .library(0, [island(), balm(), island()])
            .library(1, [island(), balm(), island()])
            .graveyard(1, [balm()])
            .hand(0, [creature("Small", 1, &[], 1, 1)]),
    )?;
    match slug {
        "kefka_dancing_mad" => driver.idle_until(1, Step::End)?,
        "synthesis_pod" => {
            driver.cast("Small")?;
            driver.begin_activation(&name)?;
        }
        _ => {
            driver.begin_ability(&name, 3)?;
        }
    }
    run(&mut driver)?;
    assert_eq!(life(&driver, 0), 25);
    Ok(())
}
