//! Goal: drafts a clause-by-clause reading found playing other than printed play as printed, one scenario table per cause: what the turn remembers of a spell that has left the stack, who puts counters, who orders cards put into a library, tokens that are no cards, and conditions read again on resolution.
#![allow(clippy::unwrap_used, clippy::expect_used)]

use std::sync::Arc;

use mtg_cards::CardDefinition;
use mtg_cards::ability::Ability;
use mtg_cards::value::CounterKind;
use mtg_core::card::CardType;
use mtg_core::ids::PlayerId;
use mtg_engine::choose::{CardsChoice, CostsChoice, NumberChoice, TargetChoice, YesNoChoice};
use mtg_engine::decision::{Answer, Decision, DecisionKind, PayChoice};
use mtg_engine::turn::Step;
use mtg_engine::zones::Zone;
use mtg_testkit::cards::{cost, forest, free_creature, instant, island, swamp};
use mtg_testkit::{Driver, Scenario, ScriptError, attached_to, ready};
use rstest::rstest;

use crate::fb27_reported::draft;

/// The definition of the draft `slug` with no fallback to the table: a resolution that fails fails the test.
fn strict(slug: &str) -> Arc<CardDefinition> {
    let mut definition = (*draft(slug)).clone();
    definition.read = false;
    Arc::new(definition)
}

fn pid(seat: usize) -> PlayerId {
    PlayerId::from_index(seat)
}

fn counters(driver: &Driver, name: &str) -> u32 {
    let object = driver.state().object(driver.id_of(name).unwrap()).unwrap();
    object
        .permanent()
        .map_or(0, |held| held.counters_of(&CounterKind::PlusOnePlusOne))
}

fn rules(json: &str) -> Ability {
    serde_json::from_str(json).unwrap()
}

/// A free instant with these abilities.
fn trick(name: &str, abilities: &[&str]) -> Arc<CardDefinition> {
    let base = (*instant(name, 0, &[])).clone();
    let with = |card: CardDefinition, json: &&str| card.with_rules(rules(json));
    Arc::new(abilities.iter().fold(base, with))
}

/// The answer of a willing player: yes, the first targets, modes and cards, and mana paid by itself.
fn willing(decision: &Decision) -> Answer {
    match &decision.kind {
        DecisionKind::YesNo(_) => Answer::YesNo(YesNoChoice(true)),
        DecisionKind::PayMana(_) => Answer::PayMana(PayChoice::Auto),
        DecisionKind::ChooseTargets(o) => Answer::ChooseTargets(TargetChoice::Targets(
            o.legal
                .iter()
                .copied()
                .take(o.min.max(1) as usize)
                .collect(),
        )),
        DecisionKind::ChooseCards(o) => Answer::ChooseCards(CardsChoice(
            o.from.iter().copied().take(o.min.max(1) as usize).collect(),
        )),
        _ => Driver::passive_answer(decision),
    }
}

/// Answers willingly until the stack is empty at a priority `done` accepts, and gives back what was asked.
fn settle(
    driver: &mut Driver,
    done: impl Fn(&Driver) -> bool,
) -> Result<Vec<Decision>, ScriptError> {
    let mut asked = Vec::new();
    for _ in 0..200 {
        let decision = driver.decision()?.clone();
        let quiet = driver.state().stack().is_empty();
        if matches!(decision.kind, DecisionKind::Priority(_)) && quiet && done(driver) {
            return Ok(asked);
        }
        driver.answer(willing(&decision))?;
        asked.push(decision);
    }
    panic!("the scenario did not settle at {:?}", driver.decision());
}

fn at(turn: u32, step: Step) -> impl Fn(&Driver) -> bool {
    move |driver| {
        let now = driver.state().turn();
        now.number() == turn && now.step() == step
    }
}

fn islands(count: usize) -> Vec<Arc<CardDefinition>> {
    (0..count).map(|_| island()).collect()
}

/// Seat 0 casts an instant from its hand, which resolves into the graveyard, or casts nothing.
#[rstest]
#[case::crab_idle("canyon_crab", false, true)]
#[case::crab_cast("canyon_crab", true, false)]
#[case::wrangler_idle("wrangler_of_the_damned", false, true)]
#[case::wrangler_cast("wrangler_of_the_damned", true, false)]
fn a_spell_cast_from_the_hand_is_remembered_after_it_has_resolved(
    #[case] slug: &str,
    #[case] casts: bool,
    #[case] triggers: bool,
) -> Result<(), ScriptError> {
    let mut driver = Driver::from_scenario(
        Scenario::new(2)
            .at(3, 0, Step::Main1)
            .battlefield(0, [ready(strict(slug))])
            .hand(0, [trick("Zap", &[])])
            .library(0, islands(3)),
    )?;
    if casts {
        driver.cast("Zap")?;
        settle(&mut driver, at(3, Step::Main1))?;
    }
    while driver.state().turn().step() != Step::End {
        driver.answer_passively()?;
    }
    assert_eq!(!driver.state().stack().is_empty(), triggers);
    Ok(())
}

/// Two spells paid with a Treasure's mana, or the first with a Forest's: only the first Treasure spell cascades.
#[rstest]
#[case::both_treasure("Treasure", [true, false])]
#[case::land_first("Forest", [false, true])]
fn the_first_spell_paid_with_a_treasure_cascades(
    #[case] first: &str,
    #[case] cascades: [bool; 2],
) -> Result<(), ScriptError> {
    let treasure = CardDefinition::new("Treasure")
        .with_type(CardType::Artifact)
        .with_subtype("Treasure")
        .with_rules(rules(
            r#"{"Activated":{"cost":["Tap"],"effects":[{"AddMana":{"mana":{"Fixed":["Red"]}}}]}}"#,
        ));
    let treasure = Arc::new(treasure);
    let mut driver = Driver::from_scenario(
        Scenario::new(2)
            .at(3, 0, Step::Main1)
            .battlefield(
                0,
                [
                    ready(strict("rain_of_riches")),
                    ready(treasure.clone()),
                    ready(treasure),
                    ready(forest()),
                ],
            )
            .hand(0, [instant("One", 1, &[]), instant("Two", 1, &[])])
            .library(0, islands(3)),
    )?;
    for (spell, source, cascade) in [
        ("One", first, cascades[0]),
        ("Two", "Treasure", cascades[1]),
    ] {
        driver.cast_tapping(spell, &[source])?;
        assert_eq!(driver.state().stack().len() == 2, cascade, "{spell}");
        settle(&mut driver, |_| true)?;
    }
    Ok(())
}

/// The first kicked spell, an instant, has resolved: the second costs its full mana.
#[test]
fn the_first_kicked_spell_is_remembered_after_it_has_resolved() -> Result<(), ScriptError> {
    let kicked = |name| {
        let card = (*instant(name, 1, &[])).clone();
        Arc::new(card.with_rules(rules(r#"{"Keyword":{"Kicker":"{1}"}}"#)))
    };
    let mut driver = Driver::from_scenario(
        Scenario::new(2)
            .at(3, 0, Step::Main1)
            .battlefield(0, [ready(strict("vine_gecko"))])
            .battlefield(0, (0..6).map(|_| ready(forest())))
            .hand(0, [kicked("One"), kicked("Two")]),
    )?;
    let tapped = |driver: &Driver| {
        let state = driver.state();
        let held = |id| state.object(id).and_then(|object| object.permanent());
        let lands = state.zone(Zone::Battlefield).iter().copied();
        lands.filter(|id| held(*id).unwrap().tapped()).count()
    };
    for (spell, mana) in [("One", 1), ("Two", 2)] {
        let before = tapped(&driver);
        driver.begin_cast(spell)?;
        let decision = driver.decision()?.clone();
        if matches!(decision.kind, DecisionKind::ChooseCosts(_)) {
            driver.answer(Answer::ChooseCosts(CostsChoice::Costs(vec![0])))?;
        }
        driver.answer(Answer::PayMana(PayChoice::Auto))?;
        assert_eq!(tapped(&driver) - before, mana, "{spell}");
        settle(&mut driver, |_| true)?;
    }
    Ok(())
}

/// Innkeeper's Talent at level 3: twice the counters its controller puts, and no more of an opponent's.
#[rstest]
#[case::yours(0, 2)]
#[case::theirs(1, 1)]
fn counters_double_for_the_player_who_puts_them(
    #[case] seat: usize,
    #[case] held: u32,
) -> Result<(), ScriptError> {
    let grow = trick(
        "Grow",
        &[
            r#"{"Spell":{"effects":[{"PutCounters":{"on":{"Each":[{"Type":"Creature"},{"ControlledBy":"You"}]},"counter":"+1/+1"}}]}}"#,
        ],
    );
    let talent = strict("innkeepers_talent");
    let name = talent.name.clone();
    let mut driver = Driver::from_scenario(
        Scenario::new(2)
            .at(3, 0, Step::Main1)
            .battlefield(0, [ready(talent)])
            .battlefield(0, (0..5).map(|_| ready(forest())))
            .battlefield(seat, [ready(free_creature("Ox", 2, 2))])
            .hand(seat, [grow]),
    )?;
    for _ in 0..2 {
        driver.begin_activation(&name)?;
        settle(&mut driver, |_| true)?;
    }
    while driver.decision()?.player != pid(seat) {
        driver.pass()?;
    }
    driver.cast("Grow")?;
    settle(&mut driver, |_| true)?;
    assert_eq!(counters(&driver, "Ox"), held);
    Ok(())
}

/// Who is asked for the order of cards put into seat 1's library.
#[rstest]
#[case::their_own_hand("teferis_puzzle_box", false, 1)]
#[case::their_own_reveal("proteus_staff", false, 1)]
#[case::your_pick_from_a_hand("agonizing_memories", true, 0)]
#[case::your_pick_from_a_library("ransack", true, 0)]
fn the_player_who_puts_cards_into_a_library_orders_them(
    #[case] slug: &str,
    #[case] spell: bool,
    #[case] orders: usize,
) -> Result<(), ScriptError> {
    let card = strict(slug);
    let name = card.name.clone();
    let mut library = islands(2);
    library.push(free_creature("Found", 1, 1));
    library.extend(islands(2));
    let mut scenario = Scenario::new(2)
        .at(3, 0, Step::Main1)
        .battlefield(0, (0..4).map(|_| ready(swamp())))
        .battlefield(0, (0..4).map(|_| ready(island())))
        .battlefield(1, [ready(free_creature("Ox", 2, 2))])
        .hand(1, [instant("One", 9, &[]), instant("Two", 9, &[])])
        .library(0, islands(4))
        .library(1, library);
    scenario = if spell {
        scenario.hand(0, [card])
    } else {
        scenario.battlefield(0, [ready(card)])
    };
    let mut driver = Driver::from_scenario(scenario)?;
    if spell {
        let foe = driver.target_player(1);
        driver.begin_cast(&name)?;
        driver.choose_targets(&[foe])?;
    } else if slug == "proteus_staff" {
        driver.begin_activation(&name)?;
    }
    let done = |driver: &Driver| slug != "teferis_puzzle_box" || at(4, Step::Main1)(driver);
    let mut asked = Vec::new();
    for _ in 0..200 {
        let decision = driver.decision()?.clone();
        let quiet = driver.state().stack().is_empty();
        if matches!(decision.kind, DecisionKind::Priority(_)) && quiet && done(&driver) {
            break;
        }
        let answer = match &decision.kind {
            // "Any number of them": two, so there is an order.
            DecisionKind::ChooseCards(o) if o.max >= 2 => {
                Answer::ChooseCards(CardsChoice(o.from.iter().copied().take(2).collect()))
            }
            _ => willing(&decision),
        };
        driver.answer(answer)?;
        if matches!(decision.kind, DecisionKind::OrderCards(_)) {
            asked.push(decision.player);
        }
    }
    assert_ne!(asked.len(), 0, "nobody was asked");
    assert!(
        asked.iter().all(|player| *player == pid(orders)),
        "{asked:?}"
    );
    Ok(())
}

/// Dauthi Voidwalker exiles an opponent's card, while a token is no card and dies.
#[rstest]
#[case::card(false, 0)]
#[case::token(true, 1)]
fn a_token_is_no_card_that_would_be_put_into_a_graveyard(
    #[case] token: bool,
    #[case] deaths: i32,
) -> Result<(), ScriptError> {
    let make = trick(
        "Make",
        &[
            r#"{"Spell":{"effects":[{"CreateToken":{"token":{"Custom":{"name":"Imp","colors":["Black"],"types":["Creature"],"subtypes":["Imp"],"power":1,"toughness":1}}}}]}}"#,
        ],
    );
    let wipe = trick(
        "Wipe",
        &[
            r#"{"Spell":{"effects":[{"Destroy":{"what":{"Each":[{"Type":"Creature"},{"ControlledBy":"You"}]}}}]}}"#,
        ],
    );
    let mourner = CardDefinition::new("Mourner")
        .with_type(CardType::Enchantment)
        .with_rules(rules(
            r#"{"Triggered":{"when":{"ZoneChange":{"what":[{"Type":"Creature"}],"from":"Battlefield","to":"Graveyard"}},"effects":[{"GainLife":{"amount":1}}]}}"#,
        ));
    let made = if token {
        make
    } else {
        free_creature("Imp", 1, 1)
    };
    let name = made.name.clone();
    let mut driver = Driver::from_scenario(
        Scenario::new(2)
            .at(3, 1, Step::Main1)
            .battlefield(0, [ready(strict("dauthi_voidwalker"))])
            .battlefield(1, [ready(Arc::new(mourner))])
            .hand(1, [made, wipe]),
    )?;
    let life = |driver: &Driver| driver.state().player(pid(1)).unwrap().life();
    let before = life(&driver);
    for spell in [name.as_str(), "Wipe"] {
        driver.cast(spell)?;
        settle(&mut driver, |driver| {
            driver.decision().unwrap().player == pid(1)
        })?;
    }
    assert_eq!(life(&driver) - before, deaths);
    let exiled = driver.state().zone(Zone::Exile);
    let imps = exiled
        .iter()
        .filter(|id| driver.state().object(**id).unwrap().card().name == "Imp");
    assert_eq!(imps.count(), usize::from(!token));
    Ok(())
}

/// Liberator (power 1) sees two spells, the second cast while its trigger for the first waits: the mana spent for the
/// first is compared with its power again as that trigger resolves.
#[rstest]
#[case::two_and_two(2, 1)]
#[case::three_and_three(3, 2)]
fn mana_spent_over_power_is_asked_again_on_resolution(
    #[case] mana: u32,
    #[case] held: u32,
) -> Result<(), ScriptError> {
    let liberator = strict("liberator_urzas_battlethopter");
    let name = liberator.name.clone();
    let mut driver = Driver::from_scenario(
        Scenario::new(2)
            .at(3, 0, Step::Main1)
            .battlefield(0, [ready(liberator)])
            .battlefield(0, (0..6).map(|_| ready(forest())))
            .hand(0, [instant("One", mana, &[]), instant("Two", mana, &[])]),
    )?;
    driver.cast("One")?;
    driver.cast("Two")?;
    settle(&mut driver, |_| true)?;
    assert_eq!(counters(&driver, &name), held);
    Ok(())
}

/// "Put a card from among those cards into your hand" leaves no choice to take none.
#[rstest]
#[case::ripples("ripples_of_undeath", Step::Main1)]
#[case::raker("glint_raker", Step::CombatDamage)]
fn a_card_that_must_be_taken_is_not_offered_to_be_left(
    #[case] slug: &str,
    #[case] step: Step,
) -> Result<(), ScriptError> {
    let card = strict(slug);
    let name = card.name.clone();
    let relic = || {
        let base = CardDefinition::new("Relic").with_type(CardType::Artifact);
        Arc::new(base.with_mana_cost(cost(2, &[])))
    };
    let mut driver = Driver::from_scenario(
        Scenario::new(2)
            .at(3, 0, Step::Upkeep)
            .battlefield(0, [ready(card), ready(relic()), ready(island())])
            .library(0, (0..5).map(|_| relic()).collect::<Vec<_>>()),
    )?;
    let mut picks = Vec::new();
    for _ in 0..60 {
        let decision = driver.decision()?.clone();
        if at(3, Step::Main2)(&driver) {
            break;
        }
        if matches!(decision.kind, DecisionKind::DeclareAttackers(_)) && slug == "glint_raker" {
            driver.attack(&[(&name, 1)])?;
            continue;
        }
        if let DecisionKind::ChooseCards(options) = &decision.kind {
            picks.push((driver.state().turn().step(), options.min, options.max));
        }
        driver.answer(willing(&decision))?;
    }
    assert_eq!(picks, [(step, 1, 1)]);
    Ok(())
}

/// Genji Glove untaps the creature that attacked, though the Equipment has moved to another since.
#[test]
fn it_is_the_creature_that_attacked_and_not_the_one_equipped_since() -> Result<(), ScriptError> {
    let shift = trick(
        "Shift",
        &[
            r#"{"Spell":{"effects":[{"Attach":{"what":{"Each":[{"Subtype":"Equipment"}]},"to":{"Each":[{"Named":"Idler"}]}}}]}}"#,
        ],
    );
    let mut driver = Driver::from_scenario(
        Scenario::new(2)
            .at(3, 0, Step::Main1)
            .battlefield(
                0,
                [
                    ready(free_creature("Ox", 2, 2)),
                    ready(free_creature("Idler", 1, 1)),
                    attached_to(ready(strict("genji_glove")), 0, 0),
                ],
            )
            .hand(0, [shift]),
    )?;
    while !matches!(driver.decision()?.kind, DecisionKind::DeclareAttackers(_)) {
        driver.pass()?;
    }
    driver.attack(&[("Ox", 1)])?;
    let tapped = |driver: &Driver| {
        let ox = driver.state().object(driver.id_of("Ox").unwrap()).unwrap();
        ox.permanent().unwrap().tapped()
    };
    assert!(tapped(&driver));
    driver.cast("Shift")?;
    settle(&mut driver, |_| true)?;
    assert!(!tapped(&driver));
    Ok(())
}

/// "Put that card on top of your library" and the rest elsewhere: the card kept is the top card, not one of the rest.
#[rstest]
#[case::revealed("silhana_wayfinder", 7)]
#[case::a_land("fertile_thicket", 7)]
#[case::another_land("planar_atlas", 7)]
#[case::rest_in_the_graveyard("gurmag_nightwatch", 5)]
#[case::graveyard_again("sage_of_days", 5)]
fn the_card_kept_on_top_stays_there(
    #[case] slug: &str,
    #[case] left: usize,
) -> Result<(), ScriptError> {
    let card = strict(slug);
    let name = &card.name;
    let enter = format!(
        r#"{{"Spell":{{"effects":[{{"Move":{{"what":{{"Each":[{{"In":"Hand"}},{{"OwnedBy":"You"}},{{"Named":"{name}"}}]}},"to":{{"Battlefield":{{}}}}}}}}]}}}}"#
    );
    // Second from either end, so the land is not the top card before.
    let deck = ["Zap", "Forest", "Zap", "Zap", "Zap", "Forest", "Zap"];
    let library = deck.map(|name| {
        if name == "Zap" {
            instant("Zap", 9, &[])
        } else {
            forest()
        }
    });
    let mut driver = Driver::from_scenario(
        Scenario::new(2)
            .at(3, 0, Step::Main1)
            .hand(0, [trick("Enter", &[&enter]), card])
            .library(0, library),
    )?;
    let named = |driver: &Driver, id| driver.state().object(id).unwrap().card().name == "Forest";
    driver.cast("Enter")?;
    let mut picks = 0;
    loop {
        let decision = driver.decision()?.clone();
        if matches!(decision.kind, DecisionKind::Priority(_)) && driver.state().stack().is_empty() {
            break;
        }
        let answer = match &decision.kind {
            DecisionKind::ChooseCards(o) => {
                picks += 1;
                let land = o.from.iter().copied().find(|id| named(&driver, *id));
                Answer::ChooseCards(CardsChoice(land.into_iter().collect()))
            }
            _ => willing(&decision),
        };
        driver.answer(answer)?;
    }
    assert_eq!(picks, 1);
    let library = driver.state().zone(Zone::Library(pid(0)));
    assert_eq!(library.len(), left);
    assert!(named(&driver, *library.last().unwrap()));
    Ok(())
}

/// A planeswalker that prints X as its loyalty enters with the X it was cast with, and dies when that is 0.
#[rstest]
#[case::two(2, Some(2))]
#[case::four(4, Some(4))]
#[case::zero(0, None)]
fn a_printed_loyalty_of_x_is_the_x_of_the_cast(
    #[case] x: u32,
    #[case] loyalty: Option<u32>,
) -> Result<(), ScriptError> {
    let mut lands: Vec<_> = islands(5).into_iter().map(ready).collect();
    lands.push(ready(forest()));
    let mut driver = Driver::from_scenario(
        Scenario::new(2)
            .at(3, 0, Step::Main1)
            .battlefield(0, lands)
            .hand(0, [strict("nissa_steward_of_elements")])
            .library(0, islands(3)),
    )?;
    driver.begin_cast("Nissa, Steward of Elements")?;
    for _ in 0..50 {
        let decision = driver.decision()?.clone();
        if matches!(decision.kind, DecisionKind::Priority(_)) && driver.state().stack().is_empty() {
            break;
        }
        driver.answer(match decision.kind {
            DecisionKind::ChooseNumber(_) => Answer::ChooseNumber(NumberChoice::Number(x)),
            _ => willing(&decision),
        })?;
    }
    let held = driver
        .state()
        .zone(Zone::Battlefield)
        .iter()
        .find_map(|id| {
            let object = driver.state().object(*id)?;
            (object.card().name == "Nissa, Steward of Elements").then(|| {
                object
                    .permanent()
                    .unwrap()
                    .counters_of(&CounterKind::Loyalty)
            })
        });
    assert_eq!(held, loyalty);
    Ok(())
}

const PICKED_LAND: &str = r#"{"Spell":{"effects":[{"LookAtTop":{"as":"top"}},{"Choose":{"from":{"Each":[{"In":"Library"},{"Is":{"Bound":"top"}},{"Type":"Land"}]},"count":{"min":0,"max":1},"as":"kept"}},{"Move":{"what":{"Bound":"kept"},"to":{"Battlefield":{"tapped":true}}}},{"Move":{"what":{"Bound":"top"},"to":{"Library":{"place":"Top","order":"Chosen"}}}}]}}"#;
const LAND_IF_ONE: &str = r#"{"Spell":{"effects":[{"LookAtTop":{"as":"top"}},{"If":{"condition":{"Matches":{"subject":{"Bound":"top"},"selector":[{"Type":"Land"}]}},"then":[{"May":{"effects":[{"Move":{"what":{"Bound":"top"},"to":{"Battlefield":{"tapped":true}}}}]}}]}}]}}"#;

/// A land taken from the top stays on the battlefield when the rest goes back on top, and another card stays on top.
#[rstest]
fn the_two_ways_to_take_a_land_from_the_top_play_the_same(
    #[values(PICKED_LAND, LAND_IF_ONE)] rules: &str,
    #[values(true, false)] land_on_top: bool,
) -> Result<(), ScriptError> {
    let bear = free_creature("Bear", 2, 2);
    let top = if land_on_top { forest() } else { bear };
    let mut driver = Driver::from_scenario(
        Scenario::new(2)
            .at(3, 0, Step::Main1)
            .hand(0, [trick("Glance", &[rules])])
            .library(0, [vec![top], islands(2)].concat()),
    )?;
    let first = driver.state().zone(Zone::Library(pid(0))).to_vec();
    driver.cast("Glance")?;
    for _ in 0..50 {
        let decision = driver.decision()?.clone();
        if matches!(decision.kind, DecisionKind::Priority(_)) && driver.state().stack().is_empty() {
            break;
        }
        driver.answer(match &decision.kind {
            DecisionKind::ChooseCards(o) => Answer::ChooseCards(CardsChoice(o.from.clone())),
            _ => willing(&decision),
        })?;
    }
    let state = driver.state();
    let taken: Vec<bool> = (state.zone(Zone::Battlefield).iter())
        .map(|id| state.object(*id).unwrap().permanent().unwrap().tapped())
        .collect();
    assert_eq!(taken, vec![true; usize::from(land_on_top)]);
    let left = state.zone(Zone::Library(pid(0))).to_vec();
    assert_eq!(left.len(), 3 - usize::from(land_on_top));
    if !land_on_top {
        assert_eq!(left, first);
    }
    Ok(())
}
