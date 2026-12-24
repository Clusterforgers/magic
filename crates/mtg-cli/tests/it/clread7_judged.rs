//! Goal: drafts and cards a reading of the plays 601 to 756 found playing other than printed play as printed, one scenario table per cause: what each player gives up is chosen first and leaves together, attackers and dealers of damage count though they have died, a group of cards is fixed before the first is played, a choice under a total is offered no more, manifested cards and permanents turned down follow their own rules, "gains haste" is no part of a copy, and the single faults of the drafts around them.
#![allow(clippy::unwrap_used, clippy::expect_used)]

use std::sync::Arc;

use mtg_cards::CardDefinition;
use mtg_cards::ability::Ability;
use mtg_cards::keyword::Keyword;
use mtg_cards::value::CounterKind;
use mtg_core::card::{CardType, Subtype};
use mtg_core::ids::ObjectId;
use mtg_engine::characteristics::characteristics;
use mtg_engine::choose::{CardsChoice, ModeChoice, NumberChoice, TargetChoice};
use mtg_engine::combat::AttackTarget;
use mtg_engine::decision::{Answer, DecisionKind, PayChoice, PriorityAction};
use mtg_engine::effects::Modification;
use mtg_engine::turn::Step;
use mtg_engine::zones::Zone;
use mtg_testkit::cards::{burn, cost, creature, forest, free_creature, island, mountain};
use mtg_testkit::{Driver, ScriptError, ready, with_counters};
use rstest::rstest;

use crate::rk3_judged::{
    all, bear, hand, held, lands, life, named, pid, run, run_with, spell, strict, table,
};

/// The draft or card `slug` with a mana cost of {0}.
fn free(slug: &str) -> Arc<CardDefinition> {
    Arc::new((*strict(slug)).clone().with_mana_cost(cost(0, &[])))
}

/// An enchantment with the ability, written as JSON.
fn watcher(name: &str, ability: &str) -> Arc<CardDefinition> {
    let ability: Ability = serde_json::from_str(ability).unwrap();
    Arc::new(
        CardDefinition::new(name)
            .with_type(CardType::Enchantment)
            .with_mana_cost(cost(1, &[]))
            .with_rules(ability),
    )
}

/// The creature card with the subtype.
fn kind_of(card: &Arc<CardDefinition>, kind: &str) -> Arc<CardDefinition> {
    Arc::new((**card).clone().with_subtype(kind))
}

fn attack_with(driver: &mut Driver, attacks: &[(ObjectId, usize)]) -> Result<(), ScriptError> {
    let answer = Answer::DeclareAttackers(
        attacks
            .iter()
            .map(|(id, seat)| (*id, AttackTarget::Player(pid(*seat))))
            .collect(),
    );
    driver.answer(answer)?;
    Ok(())
}

/// Answers passively until the attackers of the turn are declared, at which it stops.
fn to_attackers(driver: &mut Driver, turn: u32) -> Result<(), ScriptError> {
    for _ in 0..300 {
        let decision = driver.decision()?.clone();
        if matches!(decision.kind, DecisionKind::DeclareAttackers(_))
            && driver.state().turn().number() == turn
        {
            return Ok(());
        }
        driver.answer(Driver::passive_answer(&decision))?;
    }
    panic!("no attack in turn {turn}: {:?}", driver.decision());
}

/// The creatures on the battlefield, tokens included.
fn creatures(driver: &Driver) -> usize {
    let state = driver.state();
    let ids = state.zone(Zone::Battlefield).iter();
    ids.filter(|id| characteristics(state, **id).is_some_and(|c| c.is_creature()))
        .count()
}

/// Every card in a hand and every creature on the battlefield.
fn kept(driver: &Driver, seats: usize) -> usize {
    creatures(driver) + (0..seats).map(|seat| hand(driver, seat)).sum::<usize>()
}

/// Each player's choice of what they give up is made while everything is still there.
#[rstest]
#[case::zodiark("zodiark_umbral_god", 2, 2, 3, 0)]
#[case::shadowgrange("shadowgrange_archfiend", 4, 3, 3, 0)]
#[case::olorin("olorins_searing_light", 4, 3, 3, 4)]
#[case::will_of_the_abzan("will_of_the_abzan", 4, 3, 3, 3)]
#[case::vonas_hunger("vonas_hunger", 4, 2, 3, 0)]
#[case::fraying_omnipotence("fraying_omnipotence", 2, 2, 1, 10)]
#[case::pox_plague("pox_plague", 2, 2, 2, 10)]
#[case::snort("snort", 4, 4, 5, 5)]
fn clread7_each_player_gives_up_cards_together(
    #[case] slug: &str,
    #[case] mine: usize,
    #[case] theirs: usize,
    #[case] their_hand: usize,
    #[case] lost: i32,
    #[values(2, 3, 4)] seats: usize,
) -> Result<(), ScriptError> {
    let card = free(slug);
    let name = card.name.clone();
    let blessed = slug == "vonas_hunger";
    let mut scenario = table(seats).graveyard(0, [burn("One", 1), burn("Two", 2)]);
    if blessed {
        scenario = scenario.battlefield(0, lands(10, island));
    }
    for seat in 0..seats {
        scenario = scenario.battlefield(
            seat,
            (1..=4)
                .map(|p| ready(creature(&format!("S{seat} P{p}"), 2, &[], p, p)))
                .collect::<Vec<_>>(),
        );
        let own = (seat == 0).then(|| card.clone());
        scenario = scenario.hand(
            seat,
            [island(), forest(), mountain()].into_iter().chain(own),
        );
    }
    let mut driver = Driver::from_scenario(scenario)?;
    driver.begin_cast(&name)?;
    let mut before = None;
    run_with(&mut driver, |driver, kind| match kind {
        DecisionKind::ChooseCards(_) | DecisionKind::YesNo(_) => {
            let seen = kept(driver, seats);
            // Discarding half a hand is one step and the sacrifice after it another.
            let steps = matches!(slug, "fraying_omnipotence" | "pox_plague");
            let same = *before.get_or_insert(seen);
            assert!(
                seen == same
                    || (steps && seen == same - seats * if slug == "pox_plague" { 1 } else { 2 }),
                "chosen with everything still there: {seen} of {same}"
            );
            None
        }
        DecisionKind::ChooseMode(_) => Some(Answer::ChooseMode(ModeChoice::Modes(vec![0]))),
        DecisionKind::ChooseTargets(options) if slug == "will_of_the_abzan" => Some(
            Answer::ChooseTargets(TargetChoice::Targets(options.legal.clone())),
        ),
        _ => None,
    })?;
    assert_eq!(
        (0..=4)
            .map(|p| named(&driver, Zone::Battlefield, &format!("S0 P{p}")))
            .sum::<usize>(),
        mine
    );
    for seat in 1..seats {
        let left = (1..=4)
            .map(|p| named(&driver, Zone::Battlefield, &format!("S{seat} P{p}")))
            .sum::<usize>();
        assert_eq!(left, theirs, "seat {seat}");
        assert_eq!(hand(&driver, seat), their_hand, "seat {seat}");
        assert_eq!(life(&driver, seat), 20 - lost, "seat {seat}");
    }
    if slug == "shadowgrange_archfiend" {
        assert_eq!(
            life(&driver, 0),
            24,
            "the greatest power among those sacrificed"
        );
    }
    Ok(())
}

/// Every opponent discards at once, and only one whose hand was empty loses the life.
#[rstest]
fn clread7_an_opponent_who_can_not_discard_loses_life(
    #[values(2, 3, 4)] seats: usize,
) -> Result<(), ScriptError> {
    let mut scenario = table(seats).battlefield(
        0,
        [with_counters(
            ready(strict("entropic_battlecruiser")),
            CounterKind::Charge,
            8,
        )],
    );
    for seat in 2..seats {
        scenario = scenario.hand(seat, [island(), forest()]);
    }
    let mut driver = Driver::from_scenario(scenario)?;
    to_attackers(&mut driver, 1)?;
    driver.attack(&[("Entropic Battlecruiser", 1)])?;
    run(&mut driver)?;
    for seat in 1..seats {
        assert_eq!(
            life(&driver, seat),
            17,
            "seat {seat}: once, for the empty hand or for the discard"
        );
        assert_eq!(hand(&driver, seat), usize::from(seat > 1));
    }
    Ok(())
}

/// The attack counts though the attacker has died since; an attack at another player does not.
#[rstest]
#[case::no_attack(None, false, 0)]
#[case::attacked(Some(0), false, 3)]
#[case::attacked_and_died(Some(0), true, 3)]
#[case::another_player(Some(2), false, 0)]
fn clread7_an_attacker_that_died_attacked_you(
    #[case] at: Option<usize>,
    #[case] dies: bool,
    #[case] soldiers: usize,
) -> Result<(), ScriptError> {
    let mut driver = Driver::from_scenario(
        table(3)
            .battlefield(
                0,
                [
                    ready(strict("faramir_prince_of_ithilien")),
                    ready(mountain()),
                ],
            )
            .battlefield(1, [ready(bear())])
            .hand(0, [burn("Zap", 5)]),
    )?;
    let cards = hand(&driver, 0);
    to_attackers(&mut driver, 2)?;
    let bear = driver.id_of("Bear")?;
    attack_with(
        &mut driver,
        &at.map(|seat| (bear, seat)).into_iter().collect::<Vec<_>>(),
    )?;
    for _ in 0..40 {
        let decision = driver.decision()?.clone();
        if dies
            && decision.player == pid(0)
            && matches!(decision.kind, DecisionKind::Priority(_))
            && driver.state().stack().is_empty()
            && named(&driver, Zone::Battlefield, "Bear") == 1
        {
            let bear = driver.target_named("Bear")?;
            driver.cast_at("Zap", &[bear])?;
        } else if driver.state().turn().number() == 3 {
            break;
        } else {
            driver.answer(Driver::passive_answer(&decision))?;
        }
    }
    assert_eq!(held(&driver, 0, "Human Soldier"), soldiers);
    assert_eq!(
        hand(&driver, 0),
        cards - usize::from(dies) + usize::from(soldiers == 0)
    );
    Ok(())
}

/// A source that dealt the damage counts as it was then: one that has died, one that is no such creature.
#[rstest]
#[case::shelob_spider("shelob_child_of_ungoliant", "Spider", false, true)]
#[case::shelob_dead_spider("shelob_child_of_ungoliant", "Spider", true, true)]
#[case::shelob_no_spider("shelob_child_of_ungoliant", "Elf", false, false)]
#[case::aegar_giant("aegar_the_freezing_flame", "Giant", false, true)]
#[case::aegar_dead_giant("aegar_the_freezing_flame", "Giant", true, true)]
#[case::aegar_no_giant("aegar_the_freezing_flame", "Elf", true, false)]
fn clread7_a_dealer_that_died_dealt_the_damage(
    #[case] slug: &str,
    #[case] kind: &str,
    #[case] dies: bool,
    #[case] counts: bool,
) -> Result<(), ScriptError> {
    let bites = r#"{"DealDamage":{"source":{"Each":[{"Named":"Biter"}]},"to":{"Each":[{"Named":"Prey"}]},"amount":1}}"#;
    let ends = r#"{"DealDamage":{"source":{"Each":[{"Named":"Ender"}]},"to":{"Each":[{"Named":"Prey"}]},"amount":9}}"#;
    let gone = r#"{"Destroy":{"what":{"Each":[{"Named":"Biter"}]}}}"#;
    let mut driver = Driver::from_scenario(
        table(2)
            .battlefield(
                0,
                [
                    ready(strict(slug)),
                    ready(kind_of(&creature("Biter", 1, &[], 1, 1), kind)),
                    ready(creature("Ender", 1, &[], 1, 1)),
                ],
            )
            .battlefield(1, [ready(creature("Prey", 2, &[], 2, 4))])
            .hand(
                0,
                [
                    spell("Bites", bites),
                    spell("Gone", gone),
                    spell("Ends", ends),
                ],
            ),
    )?;
    for name in ["Bites", "Gone", "Ends"] {
        if name != "Gone" || dies {
            driver.cast(name)?;
            run(&mut driver)?;
        }
    }
    if slug.starts_with("aegar") {
        assert_eq!(hand(&driver, 0), usize::from(!dies) + usize::from(counts));
    } else {
        assert_eq!(held(&driver, 0, "Prey"), usize::from(counts));
    }
    Ok(())
}

/// Which cards may be played is fixed as the ability resolves: playing yours first closes none of the others.
#[rstest]
#[case::yours_first(true)]
#[case::yours_last(false)]
fn clread7_the_playable_cards_are_fixed_at_once(
    #[case] mine_first: bool,
) -> Result<(), ScriptError> {
    let mut scenario = table(4)
        .at(1, 0, Step::Untap)
        .battlefield(0, [ready(strict("triple_triad"))]);
    for (seat, (name, value)) in [("Mine", 3), ("Lesser", 2), ("Equal", 3), ("Greater", 4)]
        .iter()
        .enumerate()
    {
        scenario = scenario.library(
            seat,
            [creature(name, *value, &[], 1, 1), island(), island()],
        );
    }
    let mut driver = Driver::from_scenario(scenario)?;
    driver.idle_until(1, Step::Main1)?;
    let order = if mine_first {
        ["Mine", "Lesser"]
    } else {
        ["Lesser", "Mine"]
    };
    for name in order {
        driver.cast(name)?;
        run(&mut driver)?;
        assert_eq!(held(&driver, 0, name), 1, "{name}");
    }
    for name in ["Equal", "Greater"] {
        assert!(driver.cast(name).is_err(), "{name}");
    }
    Ok(())
}

/// The choice is offered under its total, so a set over it is never taken and lost.
#[test]
fn clread7_cards_over_the_total_are_not_chosen() -> Result<(), ScriptError> {
    let mut driver = Driver::from_scenario(
        table(2)
            .battlefield(0, [ready(strict("ao_the_dawn_sky"))])
            .library(
                0,
                [
                    bear(),
                    creature("Cub", 2, &[], 2, 2),
                    creature("Ogre", 3, &[], 3, 3),
                ],
            )
            .hand(
                0,
                [spell(
                    "End",
                    r#"{"Destroy":{"what":{"Each":[{"Type":"Creature"}]}}}"#,
                )],
            ),
    )?;
    driver.cast("End")?;
    let mut asked = false;
    run_with(&mut driver, |driver, kind| match kind {
        DecisionKind::ChooseCards(options) => {
            assert_eq!(options.total.as_ref().map(|total| total.most), Some(4));
            asked = true;
            let small = |id: &ObjectId| driver.state().object(*id).unwrap().card().name != "Ogre";
            let two = options.from.iter().copied().filter(small).collect();
            Some(Answer::ChooseCards(CardsChoice(two)))
        }
        _ => None,
    })?;
    assert!(asked);
    assert_eq!(held(&driver, 0, "Bear") + held(&driver, 0, "Cub"), 2);
    Ok(())
}

/// A manifested creature card is turned face up for its mana cost, a land card is not (CR 701.40b).
#[rstest]
#[case::creature(bear(), true)]
#[case::land(island(), false)]
fn clread7_a_card_manifested_from_hand_can_be_turned_up(
    #[case] card: Arc<CardDefinition>,
    #[case] turns: bool,
) -> Result<(), ScriptError> {
    let name = card.name.clone();
    let mut driver = Driver::from_scenario(
        table(2)
            .battlefield(0, [ready(strict("scroll_of_fate"))])
            .battlefield(0, lands(2, forest))
            .hand(0, [card]),
    )?;
    driver.begin_activation("Scroll of Fate")?;
    run(&mut driver)?;
    let state = driver.state();
    let mut down = state.zone(Zone::Battlefield).iter().copied();
    let down: Vec<ObjectId> = down
        .by_ref()
        .filter(|id| state.object(*id).unwrap().face_down().is_some())
        .collect();
    assert_eq!(down.len(), 1, "{name}");
    let DecisionKind::Priority(options) = &driver.decision()?.kind else {
        panic!("a priority");
    };
    assert_eq!(options.turnable.contains(&down[0]), turns);
    if turns {
        driver.answer(Answer::Priority(PriorityAction::TurnFaceUp(down[0])))?;
        driver.answer(Answer::PayMana(PayChoice::Auto))?;
        assert!(
            driver
                .state()
                .object(down[0])
                .unwrap()
                .face_down()
                .is_none()
        );
    }
    Ok(())
}

/// The face-down Cyberman is itself again once it is turned face up.
#[test]
fn clread7_a_cyberman_turned_face_up_is_itself_again() -> Result<(), ScriptError> {
    let mut driver = Driver::from_scenario(
        table(2)
            .battlefield(1, [ready(creature("Ogre", 5, &[], 5, 5))])
            .hand(
                0,
                [
                    free("cyber_conversion"),
                    spell("Up", r#"{"TurnFaceUp":{"what":{"Each":["FaceDown"]}}}"#),
                ],
            ),
    )?;
    let ogre = driver.id_of("Ogre")?;
    let at = driver.target_named("Ogre")?;
    driver.cast_at("Cyber Conversion", &[at])?;
    run(&mut driver)?;
    let is = characteristics(driver.state(), ogre).unwrap();
    assert_eq!((is.power, is.toughness), (Some(2), Some(2)));
    assert!(is.types.contains(CardType::Artifact));
    assert!(is.has_subtype(&[], &Subtype("Cyberman".to_owned())));
    driver.cast("Up")?;
    run(&mut driver)?;
    let is = characteristics(driver.state(), ogre).unwrap();
    assert_eq!((is.power, is.toughness), (Some(5), Some(5)));
    assert!(!is.types.contains(CardType::Artifact));
    assert!(!is.has_subtype(&[], &Subtype("Cyberman".to_owned())));
    Ok(())
}

/// "That token gains haste" is no copiable value: a copy of the token has none.
#[rstest]
#[case::cadric("cadric_soul_kindler")]
#[case::flameshadow("flameshadow_conjuring")]
fn clread7_a_copy_of_a_token_that_gained_haste_has_none(
    #[case] slug: &str,
) -> Result<(), ScriptError> {
    let legend = (*free_creature("Hero", 2, 2))
        .clone()
        .with_supertype(mtg_core::card::Supertype::Legendary);
    let again =
        r#"{"CreateToken":{"token":{"CopyOf":{"of":{"Each":["Token",{"Named":"Hero"}]}}}}}"#;
    let mut driver = Driver::from_scenario(
        table(2)
            .battlefield(0, [ready(strict(slug)), ready(strict("mirror_gallery"))])
            .battlefield(0, lands(2, mountain))
            .hand(0, [Arc::new(legend), spell("Again", again)]),
    )?;
    driver.cast("Hero")?;
    run(&mut driver)?;
    assert_eq!(held(&driver, 0, "Hero"), 2);
    driver.cast("Again")?;
    run(&mut driver)?;
    let heroes = all(&driver, Zone::Battlefield, "Hero");
    assert_eq!(heroes.len(), 3);
    let hasty = heroes
        .iter()
        .filter(|id| mtg_engine::keywords::has_keyword(driver.state(), **id, &Keyword::Haste))
        .count();
    assert_eq!(hasty, 1, "the first token alone");
    Ok(())
}

/// Tokens made for each of several opponents enter as one event.
#[rstest]
fn clread7_tokens_for_each_opponent_enter_together(
    #[values("notorious_throng", "shredder_shadow_master")] slug: &str,
    #[values(3, 4)] seats: usize,
) -> Result<(), ScriptError> {
    let once = r#"{"Triggered":{"when":{"Batch":{"ZoneChange":{"what":["Token"],"to":"Battlefield"}}},"effects":[{"GainLife":{"amount":1}}]}}"#;
    let card = free(slug);
    let shredder = slug.starts_with("shredder");
    let mut scenario = table(seats).battlefield(0, [ready(watcher("Counting", once))]);
    scenario = if shredder {
        scenario.battlefield(0, [ready(card)])
    } else {
        scenario.hand(
            0,
            [
                card,
                spell("Sting", r#"{"DealDamage":{"to":"Opponents","amount":2}}"#),
            ],
        )
    };
    let mut driver = Driver::from_scenario(scenario)?;
    if shredder {
        to_attackers(&mut driver, 1)?;
        driver.attack(&[("Shredder, Shadow Master", 1)])?;
        run(&mut driver)?;
        assert_eq!(held(&driver, 0, "Shredder, Shadow Master"), seats - 1);
    } else {
        driver.cast("Sting")?;
        run(&mut driver)?;
        driver.cast("Notorious Throng")?;
        run(&mut driver)?;
        assert_eq!(held(&driver, 0, "Faerie Rogue"), 2 * (seats - 1));
    }
    assert_eq!(life(&driver, 0), 21, "one event");
    if shredder {
        driver.idle_until(1, Step::Main2)?;
        assert_eq!(held(&driver, 0, "Shredder, Shadow Master"), 1);
    }
    Ok(())
}

/// Each creature attacks another player than you if able, one that arrives later too, and none is goaded.
#[rstest]
fn clread7_a_forced_attack_elsewhere_reaches_later_arrivals(
    #[values("maximum_carnage", "kardur_doomscourge")] slug: &str,
    #[values(false, true)] later: bool,
) -> Result<(), ScriptError> {
    let card = free(slug);
    let name = card.name.clone();
    let mut scenario = table(3).hand(0, [card]);
    let hasty = Arc::new(
        (*free_creature("Runner", 2, 2))
            .clone()
            .with_rules(Ability::Keyword(Keyword::Haste)),
    );
    scenario = if later {
        scenario.hand(1, [hasty])
    } else {
        scenario.battlefield(1, [ready(hasty)])
    };
    let mut driver = Driver::from_scenario(scenario)?;
    driver.cast(&name)?;
    run(&mut driver)?;
    if later {
        driver.idle_until(2, Step::Main1)?;
        driver.cast("Runner")?;
        run(&mut driver)?;
    }
    to_attackers(&mut driver, 2)?;
    let runner = driver.id_of("Runner")?;
    assert!(attack_with(&mut driver, &[]).is_err(), "it must attack");
    assert!(attack_with(&mut driver, &[(runner, 0)]).is_err(), "not you");
    attack_with(&mut driver, &[(runner, 2)])?;
    Ok(())
}

/// Equip planeswalker attaches Luxior to a planeswalker, which is a 0/0 creature with a bonus for each counter.
#[test]
fn clread7_luxior_equips_a_planeswalker() -> Result<(), ScriptError> {
    let mut driver = Driver::from_scenario(
        table(2)
            .battlefield(
                0,
                [
                    ready(strict("luxior_giadas_gift")),
                    with_counters(ready(strict("saheeli_rai")), CounterKind::Loyalty, 3),
                ],
            )
            .battlefield(0, lands(1, island)),
    )?;
    let offered = driver.offered_abilities("Luxior, Giada's Gift")?;
    driver.begin_ability("Luxior, Giada's Gift", offered[0])?;
    let at = driver.target_named("Saheeli Rai")?;
    if matches!(driver.decision()?.kind, DecisionKind::ChooseTargets(_)) {
        driver.choose_targets(&[at])?;
    }
    run(&mut driver)?;
    let walker = driver.id_of("Saheeli Rai")?;
    let is = characteristics(driver.state(), walker).unwrap();
    assert!(is.is_creature() && !is.types.contains(CardType::Planeswalker));
    assert_eq!((is.power, is.toughness), (Some(3), Some(3)));
    Ok(())
}

/// The cards exiled for the activation come back when the token leaves, the Core itself does not.
#[test]
fn clread7_mechtitan_returns_the_other_cards() -> Result<(), ScriptError> {
    let relic = |name: &str| {
        Arc::new(
            (*free_creature(name, 1, 1))
                .clone()
                .with_type(CardType::Artifact),
        )
    };
    let mut driver = Driver::from_scenario(
        table(2)
            .battlefield(0, [ready(strict("mechtitan_core"))])
            .battlefield(0, ["A", "B", "C", "D"].map(|name| ready(relic(name))))
            .battlefield(0, lands(5, island))
            .hand(
                0,
                [spell("End", r#"{"Destroy":{"what":{"Each":["Token"]}}}"#)],
            ),
    )?;
    driver.begin_activation("Mechtitan Core")?;
    run(&mut driver)?;
    assert_eq!(held(&driver, 0, "Mechtitan"), 1);
    assert_eq!(held(&driver, 0, "A"), 0);
    driver.cast("End")?;
    run(&mut driver)?;
    for name in ["A", "B", "C", "D"] {
        assert_eq!(held(&driver, 0, name), 1, "{name}");
    }
    assert_eq!(held(&driver, 0, "Mechtitan Core"), 0);
    Ok(())
}

/// "If you do": the copy is made for a card that was exiled, and for none when there was no target.
#[rstest]
#[case::a_target(true, 2)]
#[case::no_target(false, 1)]
fn clread7_uchuulon_copies_itself_for_an_exiled_card(
    #[case] target: bool,
    #[case] copies: usize,
) -> Result<(), ScriptError> {
    let mut driver = Driver::from_scenario(
        table(2)
            .battlefield(0, [ready(strict("uchuulon"))])
            .graveyard(1, target.then(bear)),
    )?;
    for _ in 0..60 {
        let decision = driver.decision()?.clone();
        if driver.state().turn().number() == 2 {
            break;
        }
        let answer = match &decision.kind {
            DecisionKind::ChooseTargets(options) => {
                Answer::ChooseTargets(TargetChoice::Targets(options.legal.clone()))
            }
            _ => Driver::passive_answer(&decision),
        };
        driver.answer(answer)?;
    }
    assert_eq!(held(&driver, 0, "Uchuulon"), copies);
    Ok(())
}

/// Gilgamesh attaches one of the Equipment he found to a Samurai.
#[test]
fn clread7_gilgamesh_attaches_what_he_found() -> Result<(), ScriptError> {
    let mut driver = Driver::from_scenario(
        table(2)
            .library(
                0,
                [
                    strict("bonesplitter"),
                    island(),
                    island(),
                    island(),
                    island(),
                    island(),
                    island(),
                ],
            )
            .hand(0, [free("gilgamesh_master_at_arms")]),
    )?;
    driver.cast("Gilgamesh, Master-at-Arms")?;
    run(&mut driver)?;
    let sword = driver.id_of("Bonesplitter")?;
    let samurai = driver.id_of("Gilgamesh, Master-at-Arms")?;
    assert_eq!(driver.state().host_of(sword), Some(samurai));
    Ok(())
}

/// Permanent spells become enchantments on the stack, so the other door sees them, instants do not.
#[rstest]
#[case::creature_spell(free_creature("Cub", 1, 1), 1)]
#[case::instant(spell("Nothing", r#"{"GainLife":{"amount":1}}"#), 0)]
fn clread7_secret_arcade_reaches_permanent_spells(
    #[case] card: Arc<CardDefinition>,
    #[case] seen: i32,
) -> Result<(), ScriptError> {
    let name = card.name.clone();
    let gains = r#"{"Triggered":{"when":{"SpellCast":{"what":[{"Type":"Enchantment"}],"by":"You"}},"effects":[{"LoseLife":{"who":"Opponents","amount":1}}]}}"#;
    let arcade = strict("secret_arcade_dusty_parlor");
    let mut driver = Driver::from_scenario(
        table(2)
            .battlefield(0, [ready(watcher("Watcher", gains))])
            .battlefield(0, lands(5, mtg_testkit::cards::plains))
            .hand(0, [arcade, card]),
    )?;
    driver.begin_cast("Secret Arcade // Dusty Parlor")?;
    run(&mut driver)?;
    let before = life(&driver, 1);
    driver.cast(&name)?;
    run(&mut driver)?;
    assert_eq!(before - life(&driver, 1), seen);
    Ok(())
}

/// The Auras are counted as they were attached when the creature died.
#[test]
fn clread7_hateful_eidolon_counts_the_auras_that_were_there() -> Result<(), ScriptError> {
    let aura = |name: &str| {
        let enchant: Ability =
            serde_json::from_str(r#"{"Keyword":{"Enchant":[{"Type":"Creature"}]}}"#).unwrap();
        Arc::new(
            CardDefinition::new(name)
                .with_type(CardType::Enchantment)
                .with_subtype("Aura")
                .with_mana_cost(cost(1, &[]))
                .with_rules(enchant),
        )
    };
    let on = |name: &str| mtg_testkit::attached_to(ready(aura(name)), 1, 0);
    let mut driver = Driver::from_scenario(
        table(2)
            .battlefield(1, [ready(bear()), on("Theirs")])
            .battlefield(0, [ready(strict("hateful_eidolon")), on("One"), on("Two")])
            .hand(
                0,
                [spell(
                    "End",
                    r#"{"Destroy":{"what":{"Each":[{"Named":"Bear"}]}}}"#,
                )],
            ),
    )?;
    driver.cast("End")?;
    run(&mut driver)?;
    assert_eq!(hand(&driver, 0), 2);
    Ok(())
}

/// A creature that was cast enters, a token enters, any other creature card is exiled.
#[test]
fn clread7_containment_priest_exiles_what_was_not_cast() -> Result<(), ScriptError> {
    let raise = r#"{"Move":{"what":{"Each":[{"In":"Graveyard"},{"Type":"Creature"}]},"to":{"Battlefield":{}}}}"#;
    let token = r#"{"CreateToken":{"token":{"Custom":{"name":"Soldier","types":["Creature"],"power":1,"toughness":1}}}}"#;
    let mut driver = Driver::from_scenario(
        table(2)
            .battlefield(0, [ready(strict("containment_priest"))])
            .graveyard(1, [bear()])
            .hand(
                0,
                [
                    spell("Raise", raise),
                    spell("Token", token),
                    free_creature("Cast", 1, 1),
                ],
            ),
    )?;
    for name in ["Raise", "Token", "Cast"] {
        driver.cast(name)?;
        run(&mut driver)?;
    }
    assert_eq!(named(&driver, Zone::Battlefield, "Bear"), 0);
    assert_eq!(named(&driver, Zone::Exile, "Bear"), 1);
    assert_eq!(held(&driver, 0, "Soldier") + held(&driver, 0, "Cast"), 2);
    Ok(())
}

/// Under Hallowed Moonlight a token goes to exile too and ceases to exist, a creature that was cast enters; Mistcaller
/// lets tokens enter.
#[rstest]
#[case::hallowed("hallowed_moonlight", 0)]
#[case::mistcaller("mistcaller", 1)]
fn clread7_a_shield_exiles_what_was_not_cast(
    #[case] slug: &str,
    #[case] tokens: usize,
) -> Result<(), ScriptError> {
    let raise = r#"{"Move":{"what":{"Each":[{"In":"Graveyard"},{"Type":"Creature"}]},"to":{"Battlefield":{}}}}"#;
    let token = r#"{"CreateToken":{"token":{"Custom":{"name":"Soldier","types":["Creature"],"power":1,"toughness":1}}}}"#;
    let card = free(slug);
    let name = card.name.clone();
    let mut driver = Driver::from_scenario(
        table(2)
            .graveyard(1, [bear()])
            .library(0, [island(), island()])
            .hand(
                0,
                [
                    card,
                    spell("Raise", raise),
                    spell("Token", token),
                    free_creature("Cast", 1, 1),
                ],
            ),
    )?;
    driver.cast(&name)?;
    run(&mut driver)?;
    if slug == "mistcaller" {
        driver.begin_activation(&name)?;
        run(&mut driver)?;
    }
    for name in ["Raise", "Token", "Cast"] {
        driver.cast(name)?;
        run(&mut driver)?;
    }
    assert_eq!(named(&driver, Zone::Battlefield, "Bear"), 0);
    assert_eq!(named(&driver, Zone::Exile, "Bear"), 1);
    assert_eq!(held(&driver, 0, "Soldier"), tokens);
    assert_eq!(held(&driver, 0, "Cast"), 1);
    Ok(())
}

/// The name stays banned for its owner until your next turn, after the creature has left the battlefield.
#[test]
fn clread7_reflector_mage_bans_the_name() -> Result<(), ScriptError> {
    let mut driver = Driver::from_scenario(
        table(2)
            .battlefield(1, [ready(free_creature("Cub", 2, 2))])
            .hand(1, [free_creature("Elk", 2, 2)])
            .hand(0, [free("reflector_mage")]),
    )?;
    driver.cast("Reflector Mage")?;
    run(&mut driver)?;
    assert_eq!(named(&driver, Zone::Hand(pid(1)), "Cub"), 1);
    driver.idle_until(2, Step::Main1)?;
    assert!(driver.cast("Cub").is_err(), "the name is banned");
    driver.cast("Elk")?;
    run(&mut driver)?;
    driver.idle_until(4, Step::Main1)?;
    driver.cast("Cub")?;
    Ok(())
}

/// The chosen creature takes what you and your permanents would be dealt, one that came later included.
#[test]
fn clread7_gideons_sacrifice_takes_the_damage() -> Result<(), ScriptError> {
    let late = r#"{"CreateToken":{"token":{"Custom":{"name":"Late","types":["Creature"],"power":3,"toughness":3}}}}"#;
    let storm =
        r#"{"DealDamage":{"to":{"Union":["You",{"Each":[{"Type":"Creature"}]}]},"amount":1}}"#;
    let mut driver = Driver::from_scenario(
        table(2)
            .battlefield(
                0,
                [
                    ready(creature("Wall", 2, &[], 0, 9)),
                    ready(creature("Cub", 2, &[], 2, 2)),
                ],
            )
            .hand(
                0,
                [
                    free("gideons_sacrifice"),
                    spell("Late", late),
                    spell("Storm", storm),
                ],
            ),
    )?;
    for name in ["Gideon's Sacrifice", "Late", "Storm"] {
        driver.cast(name)?;
        run(&mut driver)?;
    }
    let damage = |name: &str| crate::fb27_reported::damage_on(&driver, name);
    assert_eq!((damage("Cub"), damage("Late")), (0, 0));
    assert_eq!(damage("Wall"), 4);
    assert_eq!(life(&driver, 0), 20);
    Ok(())
}

/// X of the monstrosity is the X of the ability that made it monstrous: that many creatures are goaded.
#[rstest]
fn clread7_death_kiss_goads_x_creatures(#[values(0, 1, 2)] x: u32) -> Result<(), ScriptError> {
    let mana = usize::try_from(2 * x + 1).unwrap();
    let mut driver = Driver::from_scenario(
        table(2)
            .battlefield(0, [ready(strict("death_kiss"))])
            .battlefield(0, lands(mana, mountain))
            .battlefield(
                1,
                ["A", "B", "C"].map(|name| ready(creature(name, 2, &[], 1, 1))),
            ),
    )?;
    driver.begin_activation("Death Kiss")?;
    run_with(&mut driver, |_, kind| match kind {
        DecisionKind::ChooseNumber(_) => Some(Answer::ChooseNumber(NumberChoice::Number(x))),
        DecisionKind::ChooseTargets(options) => {
            let most = usize::try_from(options.max).unwrap();
            let legal = options.legal.iter().take(most).copied().collect();
            Some(Answer::ChooseTargets(TargetChoice::Targets(legal)))
        }
        _ => None,
    })?;
    let effects = driver.state().effects().iter();
    let goaded: usize = effects
        .filter(|effect| matches!(effect.modification, Modification::Goaded { .. }))
        .map(|effect| match &effect.selector {
            mtg_engine::effects::Selector::Objects(objects) => objects.len(),
            _ => 0,
        })
        .sum();
    assert_eq!(u32::try_from(goaded).unwrap(), x);
    Ok(())
}

/// The copy has the total power and toughness of the chosen creatures and is a creature and an Eldrazi alone.
#[test]
fn clread7_benthic_anomaly_copies_without_the_other_types() -> Result<(), ScriptError> {
    let golem = Arc::new(
        (*kind_of(&creature("Golem", 3, &[], 2, 3), "Golem"))
            .clone()
            .with_type(CardType::Artifact),
    );
    let mut driver = Driver::from_scenario(
        table(2)
            .battlefield(1, [ready(golem)])
            .hand(0, [free("benthic_anomaly")]),
    )?;
    driver.cast("Benthic Anomaly")?;
    run(&mut driver)?;
    let copy = all(&driver, Zone::Battlefield, "Golem")
        .into_iter()
        .find(|id| driver.state().object(*id).unwrap().controller() == pid(0))
        .unwrap();
    let chars = characteristics(driver.state(), copy).unwrap();
    assert_eq!((chars.power, chars.toughness), (Some(2), Some(3)));
    assert!(!chars.types.contains(CardType::Artifact));
    let card = driver.state().object(copy).unwrap().card();
    assert_eq!(card.subtypes, [Subtype("Eldrazi".into())]);
    Ok(())
}

/// "Sacrifice it at the beginning of the next end step" reaches every token when an effect doubles them.
#[rstest]
#[case::kiki_jiki("kiki_jiki_mirror_breaker")]
#[case::feldon("feldon_of_the_third_path")]
#[case::jaxis("jaxis_the_troublemaker")]
#[case::tempestra("tempestra_dame_of_games")]
fn clread7_every_doubled_token_is_sacrificed(#[case] slug: &str) -> Result<(), ScriptError> {
    let card = strict(slug);
    let name = card.name.clone();
    let relic = Arc::new(CardDefinition::new("Relic").with_type(CardType::Artifact));
    let mut driver = Driver::from_scenario(
        table(2)
            .battlefield(
                0,
                [
                    ready(card),
                    ready(strict("anointed_procession")),
                    ready(bear()),
                ],
            )
            .battlefield(0, lands(4, mountain))
            .battlefield(0, [ready(relic)])
            .graveyard(0, [free_creature("Cub", 1, 1)])
            .hand(0, [island()]),
    )?;
    let before = creatures(&driver);
    driver.begin_activation(&name)?;
    run(&mut driver)?;
    assert_eq!(creatures(&driver), before + 2);
    driver.idle_until(2, Step::Main1)?;
    assert_eq!(creatures(&driver), before);
    Ok(())
}
