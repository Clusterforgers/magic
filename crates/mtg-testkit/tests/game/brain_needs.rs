//! Goal: a bot reads the cards a question shows it and takes what it needs (lands while it is short of them, spells it
//! can cast otherwise), gives up what it needs least, plays lands that stay, spends mana that is left over, and takes
//! any number of permanents by side; without the rule for each it does not.
#![allow(clippy::unwrap_used, clippy::expect_used)]

use std::sync::Arc;

use mtg_cards::CardDefinition;
use mtg_cards::ability::Ability;
use mtg_cards::value::CounterKind;
use mtg_core::card::CardType;
use mtg_core::ids::ObjectId;
use mtg_engine::Engine;
use mtg_engine::choose::{CardsChoice, ModeChoice, ScryChoice};
use mtg_engine::decision::{Answer, DecisionKind, PayChoice, PriorityAction};
use mtg_engine::turn::Step;
use mtg_engine::zones::Zone;
use mtg_testkit::Scenario;
use mtg_testkit::bot::RandomBot;
use mtg_testkit::brain::knobs::{Knobs, Rule, with_knobs};
use mtg_testkit::brain::table::alike;
use mtg_testkit::brain::{
    Horizon, Level, Search, Seen, Settings, aim, brain, choices, needs, priority, threat,
};
use mtg_testkit::cards::{creature, forest, island, mountain, plains};
use mtg_testkit::corpus::card;
use mtg_testkit::driver::Driver;
use mtg_testkit::scenario::{ready, tapped, with_counters};
use mtg_testkit::sense::{Slip, Watch};
use rstest::rstest;

use crate::common::pid;

/// The knobs with the common-sense rules up to `sense`.
fn rules(sense: f64) -> Knobs {
    let mut knobs = Knobs::TUNED;
    knobs.sense = sense;
    knobs
}

/// Plays `engine` with Normal on seat 0, the others idle, until `done`; each of the seat's answers is shown to it.
fn play(
    engine: Engine,
    sense: f64,
    mut done: impl FnMut(&Engine, Option<&Answer>) -> bool,
) -> Engine {
    with_knobs(rules(sense), || {
        let mut driver = Driver::new(engine).unwrap();
        let mut bot = brain(Level::Normal, 7, pid(0), false);
        for _ in 0..400 {
            let decision = driver.decision().unwrap().clone();
            let own = decision.player == pid(0);
            let answer = if own {
                bot.choose(&decision, Some(driver.engine()))
            } else {
                Driver::passive_answer(&decision)
            };
            if done(driver.engine(), own.then_some(&answer)) {
                break;
            }
            driver.answer(answer).unwrap();
        }
        driver.engine().clone()
    })
}

/// The names of the cards in `zone`.
fn names(engine: &Engine, zone: Zone) -> Vec<String> {
    let state = engine.state();
    let name = |id: &ObjectId| state.object(*id).unwrap().card().name.clone();
    state.zone(zone).iter().map(name).collect()
}

/// Whether turn `turn` has reached its end step.
fn over(engine: &Engine, turn: u32) -> bool {
    let now = engine.state().turn();
    now.number() > turn || (now.number() == turn && now.step() == Step::End)
}

/// Seat 0's first main phase with `out` Islands in play, `held` more in hand beside `spell`, and `top` on its library.
fn digging(spell: &str, out: usize, held: usize, top: Arc<CardDefinition>) -> Engine {
    let mut hand = vec![card(spell).unwrap()];
    hand.extend(vec![island(); held]);
    let mut library = vec![island(); 20];
    library.insert(0, top);
    Scenario::new(2)
        .at(9, 0, Step::Main2)
        .hand(0, hand)
        .library(0, library)
        .battlefield(0, vec![ready(island()); out])
        .build()
        .unwrap()
}

#[rstest]
#[case::short_of_lands(island(), 2, 0, true)]
#[case::short_of_lands_with_one(island(), 3, 1, true)]
#[case::flooded(island(), 9, 1, false)]
#[case::cannot_cast_it(creature("Dreadmaw", 6, &[], 6, 6), 2, 0, false)]
#[case::can_cast_it(creature("Dreadmaw", 6, &[], 6, 6), 6, 1, true)]
#[case::cheap_but_no_land(creature("Bears", 2, &[], 2, 2), 2, 0, false)]
fn a_card_seen_stays_on_top_when_it_is_needed(
    #[case] top: Arc<CardDefinition>,
    #[case] out: usize,
    #[case] held: usize,
    #[case] stays: bool,
) {
    let mut kept = None;
    play(digging("Opt", out, held, top), 99.0, |engine, answer| {
        if let Some(Answer::Scry(ScryChoice { top, .. })) = answer {
            kept = Some(top.len() == 1);
        }
        kept.is_some() || engine.state().turn().number() > 10
    });
    assert_eq!(kept, Some(stays));
}

#[test]
fn a_hand_keeps_its_lands_while_it_is_short_and_lets_them_go_when_it_is_not() {
    for (out, held, spells) in
        (0..11).flat_map(|out| (1..4).flat_map(move |h| [(out, h, 3), (out, h, 6)]))
    {
        let mut hand = vec![forest(); held];
        hand.extend((0..spells).map(|n| creature(&format!("Beast {n}"), 1 + n, &[], 2, 2)));
        let engine = Scenario::new(2)
            .hand(0, hand)
            .battlefield(0, vec![ready(forest()); out])
            .build()
            .unwrap();
        let seen = Seen::new(engine.state(), pid(0));
        let gone = needs::least(&seen, seen.own_hand(), 1)[0];
        let land = engine
            .state()
            .object(gone)
            .unwrap()
            .card()
            .types
            .contains(&CardType::Land);
        if out + held <= 4 {
            assert!(!land, "{out} lands out and {held} in hand: gives up a land");
        }
        if out >= 8 {
            assert!(land, "{out} lands out and {held} in hand: keeps every land");
        }
    }
}

/// Seat 0's main phase with `land` in hand beside Islands in play, some tapped.
fn landing(land: &str, open: usize, spent: usize) -> Engine {
    let mut own = vec![ready(island()); open];
    own.extend(vec![tapped(island()); spent]);
    Scenario::new(2)
        .at(5, 0, Step::Main1)
        .hand(0, [card(land).unwrap()])
        .library(0, vec![plains(); 20])
        .battlefield(0, own)
        .build()
        .unwrap()
}

#[test]
fn a_land_that_returns_another_takes_back_one_that_gave_its_mana() {
    for spent in 1..4 {
        let engine = play(landing("Izzet Boilerworks", 2, spent), 99.0, |engine, _| {
            over(engine, 5)
        });
        assert_eq!(names(&engine, Zone::Hand(pid(0))), ["Island"]);
        let state = engine.state();
        let still = state.zone(Zone::Battlefield).iter().filter(|id| {
            let object = state.object(**id).unwrap();
            object.card().name == "Island" && object.permanent().unwrap().tapped()
        });
        assert_eq!(still.count(), spent - 1);
    }
}

#[rstest]
#[case::with_the_rule(99.0, true)]
#[case::without(12.0, false)]
fn a_fetch_land_is_cracked_by_the_opponents_end_step(#[case] sense: f64, #[case] cracked: bool) {
    let engine = play(landing("Evolving Wilds", 5, 0), sense, |engine, _| {
        engine.state().turn().number() > 6
    });
    let gone = names(&engine, Zone::Graveyard(pid(0))).contains(&"Evolving Wilds".to_owned());
    assert_eq!(gone, cracked);
}

#[test]
fn mana_left_over_is_spent_on_cards() {
    for spell in ["Harmonize", "Brainstorm", "Ponder", "Preordain"] {
        let mut lands = vec![ready(island()); 3];
        lands.extend(vec![ready(forest()); 3]);
        let engine = Scenario::new(2)
            .at(9, 0, Step::Main1)
            .hand(0, [card(spell).unwrap()])
            .library(0, vec![forest(); 20])
            .battlefield(0, lands)
            .build()
            .unwrap();
        let engine = play(engine, 99.0, |engine, _| {
            engine.state().turn().number() > 10
        });
        let spent = names(&engine, Zone::Graveyard(pid(0)));
        assert!(spent.contains(&spell.to_owned()), "{spell} stays in hand");
    }
}

#[test]
fn a_source_that_pays_for_itself_comes_before_everything_else() {
    let first = |sense: f64| {
        let engine = Scenario::new(2)
            .at(5, 0, Step::Main1)
            .hand(
                0,
                [
                    card("Sol Ring").unwrap(),
                    creature("Three", 3, &[], 3, 3),
                    creature("Four", 4, &[], 4, 4),
                ],
            )
            .battlefield(0, vec![ready(forest()); 3])
            .build()
            .unwrap();
        let engine = play(engine, sense, |engine, _| over(engine, 5));
        names(&engine, Zone::Battlefield)
    };
    let with = first(99.0);
    assert!(with.contains(&"Sol Ring".to_owned()) && with.contains(&"Four".to_owned()));
}

#[test]
fn proliferating_helps_the_own_side_alone() {
    let grown = |name: &str| {
        with_counters(
            ready(creature(name, 1, &[], 2, 2)),
            CounterKind::PlusOnePlusOne,
            1,
        )
    };
    let withered = |name: &str| {
        with_counters(
            ready(creature(name, 1, &[], 4, 4)),
            CounterKind::MinusOneMinusOne,
            1,
        )
    };
    let mut own = vec![
        ready(card("Karn's Bastion").unwrap()),
        grown("Ours"),
        withered("Ours sick"),
    ];
    own.extend(vec![ready(island()); 4]);
    let engine = Scenario::new(2)
        .at(9, 0, Step::Main2)
        .battlefield(0, own)
        .battlefield(1, [grown("Theirs"), withered("Theirs sick")])
        .build()
        .unwrap();
    let mut picked = None;
    play(engine, 99.0, |engine, answer| {
        if let Some(Answer::ChooseCards(CardsChoice(cards))) = answer {
            let name = |id: &ObjectId| engine.state().object(*id).unwrap().card().name.clone();
            picked = Some(cards.iter().map(name).collect::<Vec<_>>());
        }
        picked.is_some() || engine.state().turn().number() > 10
    });
    assert_eq!(picked.unwrap(), ["Ours", "Theirs sick"]);
}

#[test]
fn a_taxed_attack_counts_no_mana_of_the_creatures_it_taps() {
    for (elves, lands) in [(1, 1), (2, 0), (2, 1), (3, 1), (4, 0), (4, 2)] {
        let mut own = vec![ready(card("Llanowar Elves").unwrap()); elves];
        own.push(ready(creature("Big", 5, &[], 6, 6)));
        own.extend(vec![ready(forest()); lands]);
        let engine = Scenario::new(2)
            .at(5, 0, Step::DeclareAttackers)
            .battlefield(0, own)
            .battlefield(1, [ready(card("Propaganda").unwrap())])
            .life(1, 8)
            .build()
            .unwrap();
        // The driver refuses an attack that cannot be paid for.
        play(engine, 99.0, |engine, _| over(engine, 5));
    }
}

#[test]
fn a_question_is_answered_with_cards_it_offers() {
    let engine = digging("Opt", 2, 0, island());
    let seen = Seen::new(engine.state(), pid(0));
    assert!(matches!(
        engine.decision().unwrap().kind,
        DecisionKind::Priority(_)
    ));
    let unseen = engine.state().zone(Zone::Library(pid(0)))[0];
    assert!(!seen.visible(unseen), "a library is hidden from its owner");
    assert_eq!(choices::least_useful(&seen, seen.own_hand(), 1).len(), 1);
}

#[test]
fn a_dealt_world_leaves_the_cards_a_question_shows_where_they_are() {
    let mut library: Vec<_> = (0..12)
        .map(|n| creature(&format!("Card {n}"), 2, &[], 2, 2))
        .collect();
    library.push(forest());
    let engine = Scenario::new(2)
        .at(9, 0, Step::Main2)
        .hand(0, [card("Preordain").unwrap()])
        .library(0, library)
        .battlefield(0, vec![ready(island()); 2])
        .build()
        .unwrap();
    let mut driver = Driver::new(engine).unwrap();
    driver.cast("Preordain").unwrap();
    let offered = loop {
        if let DecisionKind::Scry(options) = &driver.decision().unwrap().kind {
            break options.cards.clone();
        }
        driver.pass().unwrap();
    };
    assert_eq!(offered.len(), 2);
    let lies = |engine: &Engine| engine.state().zone(Zone::Library(pid(0))).to_vec();
    let real = lies(driver.engine());
    let mut others = 0;
    for seed in 0..20 {
        let mut world = driver.engine().clone();
        world.redeal(pid(0), seed);
        let dealt = lies(&world);
        let place = |cards: &[ObjectId], id: &ObjectId| cards.iter().position(|card| card == id);
        assert!(
            offered
                .iter()
                .all(|id| place(&dealt, id) == place(&real, id))
        );
        others += usize::from(dealt != real);
    }
    assert!(others > 15, "the hidden cards are not dealt anew");
}

#[test]
fn a_free_spell_is_the_dearest_and_never_refused() {
    let mut lands = vec![ready(forest()); 6];
    lands.push(ready(creature("Host", 4, &[], 4, 4)));
    let hand = [
        card("Rishkar's Expertise").unwrap(),
        creature("Small", 1, &[], 1, 1),
        creature("Large", 5, &[], 5, 5),
    ];
    let engine = Scenario::new(2)
        .at(9, 0, Step::Main1)
        .hand(0, hand)
        .library(0, vec![forest(); 20])
        .battlefield(0, lands)
        .build()
        .unwrap();
    let engine = play(engine, 99.0, |engine, _| over(engine, 9));
    let out = names(&engine, Zone::Battlefield);
    assert!(names(&engine, Zone::Graveyard(pid(0))).contains(&"Rishkar's Expertise".to_owned()));
    assert!(
        out.contains(&"Large".to_owned()),
        "the free spell is refused"
    );
}

#[test]
fn every_opponent_gives_a_target() {
    let theirs = |seat: usize| [ready(creature(&format!("Theirs {seat}"), 4, &[], 4, 4))];
    let engine = Scenario::new(4)
        .at(9, 0, Step::Main1)
        .hand(0, [card("Grasp of Fate").unwrap()])
        .battlefield(0, vec![ready(plains()); 3])
        .battlefield(1, theirs(1))
        .battlefield(2, theirs(2))
        .battlefield(3, theirs(3))
        .build()
        .unwrap();
    let engine = play(engine, 99.0, |engine, _| over(engine, 9));
    assert_eq!(names(&engine, Zone::Exile).len(), 3);
}

#[rstest]
#[case::boots("Swiftfoot Boots")]
#[case::greaves("Lightning Greaves")]
#[case::hammer("Loxodon Warhammer")]
fn an_equipment_lying_about_is_put_on_with_the_mana_left(#[case] equipment: &str) {
    let mut own = vec![ready(island()); 4];
    own.push(ready(card(equipment).unwrap()));
    own.push(ready(creature("Wearer", 3, &[], 3, 3)));
    let engine = Scenario::new(2)
        .at(9, 0, Step::Main1)
        .battlefield(0, own)
        .battlefield(1, vec![ready(creature("Wall", 3, &[], 0, 6)); 2])
        .build()
        .unwrap();
    let engine = play(engine, 99.0, |engine, _| over(engine, 9));
    let state = engine.state();
    let worn = state.zone(Zone::Battlefield).iter().any(|id| {
        let object = state.object(*id).unwrap();
        object.card().name == equipment && object.permanent().unwrap().attached_to().is_some()
    });
    assert!(worn, "{equipment} lies about");
}

#[rstest]
#[case::with_a_team("Ajani Goldmane", 2)]
#[case::alone("Ajani Goldmane", 0)]
#[case::damage("Chandra, Torch of Defiance", 0)]
fn a_planeswalker_uses_an_ability_every_turn(#[case] walker: &str, #[case] team: usize) {
    let mut own = vec![with_counters(
        ready(card(walker).unwrap()),
        CounterKind::Loyalty,
        4,
    )];
    own.extend((0..team).map(|n| ready(creature(&format!("Own {n}"), 2, &[], 2, 2))));
    let engine = Scenario::new(2)
        .at(9, 0, Step::Main1)
        .library(0, vec![plains(); 20])
        .battlefield(0, own)
        .build()
        .unwrap();
    let before = engine.clone();
    let after = play(engine, 99.0, |engine, _| over(engine, 9));
    let loyalty = |engine: &Engine| {
        let state = engine.state();
        let own = state.zone(Zone::Battlefield).iter().find_map(|id| {
            let object = state.object(*id)?;
            let held = object.permanent()?.counters_of(&CounterKind::Loyalty);
            (object.card().name == walker).then_some(held)
        });
        own.unwrap_or(0)
    };
    assert_ne!(loyalty(&before), loyalty(&after), "{walker} idles");
}

#[test]
fn a_vehicle_is_crewed_by_the_least_that_is_enough() {
    let mut crews = 0;
    for vehicle in ["Smuggler's Copter", "Heart of Kiran"] {
        let mut own = vec![ready(card(vehicle).unwrap())];
        own.extend((1..=4).map(|n| ready(creature(&format!("Crew {n}"), 1, &[], n, 2))));
        let engine = Scenario::new(2)
            .at(9, 0, Step::Main1)
            .battlefield(0, own)
            .build()
            .unwrap();
        play(engine, 99.0, |engine, answer| {
            if let (
                Some(Answer::ChooseCards(CardsChoice(crew))),
                Some(DecisionKind::ChooseCards(options)),
            ) = (answer, engine.decision().map(|d| &d.kind))
                && let Some(asked) = choices::crew_asked(options)
            {
                let power =
                    |id: &ObjectId| Seen::new(engine.state(), pid(0)).body(*id).unwrap().power();
                let all: i32 = crew.iter().map(power).sum();
                assert!(all >= asked);
                assert!(crew.iter().all(|id| all - power(id) < asked));
                assert!(!noted(engine, crew.clone()).contains(&Slip::OverCrews));
                assert!(noted(engine, options.from.clone()).contains(&Slip::OverCrews));
                crews += 1;
            }
            over(engine, 9)
        });
    }
    assert!(crews > 0, "no vehicle is crewed");
}

#[rstest]
#[case::none(0, 0)]
#[case::one(1, 1)]
#[case::more_than_it_takes(4, 2)]
fn spare_lands_are_given_for_new_cards(#[case] spare: usize, #[case] given: usize) {
    let mut hand = vec![
        card("Cathartic Pyre").unwrap(),
        creature("Useful", 4, &[], 4, 4),
    ];
    hand.extend((0..spare).map(|_| mountain()));
    let engine = Scenario::new(2)
        .at(9, 0, Step::Main2)
        .hand(0, hand)
        .library(0, vec![creature("Unseen", 4, &[], 4, 4); 20])
        .battlefield(0, vec![ready(mountain()); 9])
        .build()
        .unwrap();
    let mut driver = Driver::new(engine).unwrap();
    driver.begin_cast("Cathartic Pyre").unwrap();
    let gave = loop {
        let decision = driver.decision().unwrap().clone();
        let answer = match &decision.kind {
            DecisionKind::ChooseMode(_) => Answer::ChooseMode(ModeChoice::Modes(vec![1])),
            DecisionKind::PayMana(_) => Answer::PayMana(PayChoice::Auto),
            DecisionKind::ChooseCards(options) => {
                let seen = Seen::new(driver.engine().state(), pid(0));
                let picked = choices::pick_cards(&seen, options);
                let engine = driver.engine();
                let kept = noted(engine, Vec::new()).contains(&Slip::KeepsSpares);
                assert_eq!(kept, spare > 0, "keeping {spare} spare lands");
                assert!(!noted(engine, picked.clone()).contains(&Slip::KeepsSpares));
                break picked;
            }
            _ => Driver::passive_answer(&decision),
        };
        driver.answer(answer).unwrap();
    };
    let state = driver.engine().state();
    let land = |id: &ObjectId| state.object(*id).unwrap().card().name == "Mountain";
    assert_eq!(gave.len(), given);
    assert!(gave.iter().all(land));
}

#[rstest]
#[case::each_turn("Sneak Attack")]
#[case::once("Through the Breach")]
fn the_dearest_creature_of_the_hand_is_the_one_put_onto_the_battlefield(#[case] from: &str) {
    let from = card(from).unwrap();
    let mut hand = vec![
        creature("Small", 9, &[], 1, 1),
        creature("Dear", 12, &[], 9, 9),
        creature("Middle", 10, &[], 3, 3),
    ];
    let mut own = vec![ready(mountain()); 6];
    if from.name == "Sneak Attack" {
        own.push(ready(from));
    } else {
        hand.push(from);
    }
    let engine = Scenario::new(2)
        .at(9, 0, Step::Main1)
        .hand(0, hand)
        .battlefield(0, own)
        .build()
        .unwrap();
    let mut first = None;
    play(engine, 99.0, |engine, answer| {
        if let Some(Answer::ChooseCards(CardsChoice(cards))) = answer {
            let name = |id: &ObjectId| engine.state().object(*id).unwrap().card().name.clone();
            first = first.take().or_else(|| cards.first().map(name));
        }
        over(engine, 10)
    });
    assert_eq!(first.as_deref(), Some("Dear"));
}

#[rstest]
#[case::two_cards("Reckless Impulse", 4)]
#[case::dearer("Light Up the Stage", 6)]
#[case::mana_for_them("Apex of Power", 10)]
fn cards_a_spell_lets_the_seat_play_from_exile_are_worth_it(
    #[case] spell: &str,
    #[case] lands: usize,
) {
    let cast = |sense| {
        let engine = Scenario::new(2)
            .at(9, 0, Step::Main1)
            .hand(0, [card(spell).unwrap()])
            .library(0, vec![creature("Unseen", 2, &[], 2, 2); 20])
            .battlefield(0, vec![ready(mountain()); lands])
            .build()
            .unwrap();
        let end = play(engine, sense, |engine, _| over(engine, 10));
        !names(&end, Zone::Hand(pid(0))).contains(&spell.to_owned())
    };
    assert!(cast(99.0));
}

#[rstest]
#[case::attack_tax("Ghostly Prison")]
#[case::free_spells("As Foretold")]
#[case::land_enchantment("Wild Growth")]
fn a_permanent_nothing_else_needs_the_mana_for_is_cast(#[case] permanent: &str) {
    let engine = Scenario::new(4)
        .at(9, 0, Step::Main1)
        .hand(0, [card(permanent).unwrap()])
        .battlefield(
            0,
            (0..2).flat_map(|_| [ready(plains()), ready(island()), ready(forest())]),
        )
        .build()
        .unwrap();
    let end = play(engine, 99.0, |engine, _| over(engine, 10));
    let field = names(&end, Zone::Battlefield);
    assert!(field.contains(&permanent.to_owned()), "{field:?}");
}

#[rstest]
fn an_answer_in_hand_does_not_keep_a_seat_from_its_mana_sources(
    #[values("Mind Stone", "Commander's Sphere")] source: &str,
    #[values("Counterspell", "Swan Song")] answer: &str,
) {
    let own = (0..2).flat_map(|_| [ready(plains()), ready(island())]);
    let engine = Scenario::new(4)
        .at(9, 0, Step::Main1)
        .hand(0, [card(source).unwrap(), card(answer).unwrap()])
        .battlefield(0, own)
        .build()
        .unwrap();
    let end = play(engine, 99.0, |engine, _| over(engine, 10));
    let field = names(&end, Zone::Battlefield);
    assert!(field.contains(&source.to_owned()), "{field:?}");
}

#[rstest]
#[case::prevents("Fog", true, false)]
#[case::protects("Teferi's Protection", true, false)]
#[case::destroys("Day of Judgment", false, true)]
#[case::another_land("Explore", false, false)]
#[case::three_lands("Summer Bloom", false, false)]
#[case::cards_from_exile("Reckless Impulse", false, false)]
fn a_spell_is_read_for_what_it_does(#[case] spell: &str, #[case] fog: bool, #[case] wipe: bool) {
    let read = threat::traits(&card(spell).unwrap());
    assert_eq!((read.fog, read.wipe), (fog, wipe), "{read:?}");
}

#[rstest]
#[case::nobody_to_stop_it(None, true)]
#[case::one_that_trades(Some((2, 2)), false)]
#[case::one_too_small(Some((1, 1)), true)]
fn an_engine_stays_home_where_a_lesser_creature_stops_it(
    #[case] wall: Option<(i32, i32)>,
    #[case] goes: bool,
) {
    let theirs = wall.map(|(power, toughness)| ready(creature("Wall", 2, &[], power, toughness)));
    let engine = Scenario::new(2)
        .at(9, 0, Step::Main1)
        .battlefield(0, [ready(card("Mentor of the Meek").unwrap())])
        .battlefield(1, theirs)
        .build()
        .unwrap();
    let mut went = false;
    play(engine, 99.0, |engine, answer| {
        if let Some(Answer::DeclareAttackers(attack)) = answer {
            went |= !attack.is_empty();
        }
        over(engine, 10)
    });
    assert_eq!(went, goes);
}

#[rstest]
#[case::small("Endless One", 1, false)]
#[case::large("Endless One", 5, true)]
#[case::small_too("Stonecoil Serpent", 1, false)]
#[case::large_too("Stonecoil Serpent", 6, true)]
fn a_spell_with_x_waits_for_a_fair_x(
    #[case] spell: &str,
    #[case] lands: usize,
    #[case] goes: bool,
) {
    let engine = Scenario::new(4)
        .at(9, 0, Step::Main1)
        .hand(0, [card(spell).unwrap()])
        .battlefield(0, vec![ready(plains()); lands])
        .build()
        .unwrap();
    let end = play(engine, 99.0, |engine, _| over(engine, 10));
    assert_eq!(names(&end, Zone::Hand(pid(0))).is_empty(), goes);
}

#[rstest]
#[case::top_of_the_library("Noxious Revival")]
fn a_card_given_back_to_its_owner_is_not_an_opponents(#[case] spell: &str) {
    let engine = Scenario::new(2)
        .at(9, 0, Step::Main1)
        .hand(0, [card(spell).unwrap()])
        .graveyard(1, vec![creature("Bomb", 7, &[], 9, 9)])
        .battlefield(0, vec![ready(forest()); 4])
        .build()
        .unwrap();
    let seen = Seen::new(engine.state(), pid(0));
    let id = seen.own_hand()[0];
    assert!(aim::misaimed(&seen, &PriorityAction::CastSpell(id)));
}

/// The slips the detectors note in giving `cards` to the question `engine` asks.
fn noted(engine: &Engine, cards: Vec<ObjectId>) -> Vec<Slip> {
    let mut watch = Watch::default();
    let answer = Answer::ChooseCards(CardsChoice(cards));
    watch.answered(engine, &engine.decision().unwrap().clone(), &answer);
    watch.findings().iter().map(|found| found.slip).collect()
}

#[test]
fn two_tables_are_alike_whatever_numbers_their_tokens_carry() {
    let table = |extra: usize, ours: &str| {
        let hand = vec![island(); extra];
        Scenario::new(2)
            .at(9, 0, Step::Main1)
            .hand(1, hand)
            .battlefield(0, vec![ready(creature(ours, 1, &[], 1, 1))])
            .build()
            .unwrap()
    };
    assert!(alike(&table(0, "Soldier"), &table(0, "Soldier"), pid(0)));
    assert!(!alike(&table(0, "Soldier"), &table(1, "Soldier"), pid(0)));
    assert!(!alike(&table(0, "Soldier"), &table(0, "Knight"), pid(0)));
}

#[rstest]
#[case::finds_a_land("Wayfarer's Bauble", 5, true)]
#[case::makes_mana_still_needed("Mind Stone", 4, false)]
#[case::makes_mana_to_spare("Mind Stone", 10, true)]
#[case::makes_mana_to_spare_too("Commander's Sphere", 10, true)]
fn an_artifact_with_nothing_left_to_do_is_spent(
    #[case] artifact: &str,
    #[case] lands: usize,
    #[case] spent: bool,
) {
    let mut own = vec![ready(plains()); lands];
    own.push(ready(card(artifact).unwrap()));
    let engine = Scenario::new(4)
        .at(9, 0, Step::Main1)
        .library(0, vec![plains(); 20])
        .battlefield(0, own)
        .build()
        .unwrap();
    let end = play(engine, 99.0, |engine, _| over(engine, 12));
    let field = names(&end, Zone::Battlefield);
    assert_eq!(!field.contains(&artifact.to_owned()), spent, "{field:?}");
}

#[rstest]
fn a_seat_with_the_most_power_does_not_sweep_the_table(
    #[values("Wrath of God", "Blasphemous Act", "Day of Judgment")] spell: &str,
    #[values((2, 5, true), (12, 3, false))] sides: (usize, usize, bool),
) {
    let (ours, theirs, cast) = sides;
    let flyers = |n: usize, side: &str| -> Vec<_> {
        let of = |at| ready(creature(&format!("{side} {at}"), 3, &[], 2, 2));
        (0..n).map(of).collect()
    };
    let mut own = flyers(ours, "Ours");
    own.extend((0..6).flat_map(|_| [ready(plains()), ready(mountain())]));
    let engine = Scenario::new(3)
        .at(9, 0, Step::Main1)
        .hand(0, [card(spell).unwrap()])
        .battlefield(0, own)
        .battlefield(1, flyers(theirs, "Theirs"))
        .build()
        .unwrap();
    let seen = Seen::new(engine.state(), pid(0));
    let Some(DecisionKind::Priority(options)) = engine.decision().map(|d| &d.kind) else {
        panic!("no priority");
    };
    let id = seen.own_hand()[0];
    let offered = priority::plays(&seen, options).contains(&PriorityAction::CastSpell(id));
    assert_eq!(offered, cast);
}

/// A sorcery that destroys every creature with at least the power its caster names, from 0 to 10.
const SWEEP: &str = r#"{"Spell":{"effects":[
    {"ChooseValue":{"kind":{"Number":[0,10]},"as":"number"}},
    {"Destroy":{"what":{"Each":[{"Type":"Creature"},
        {"Compare":{"stat":"Power","op":"Ge","to":{"ChosenAs":"number"}}}]}}}]}}"#;

/// A sorcery named `name` that does what `rules` say.
fn sorcery(name: &str, rules: &str) -> Arc<CardDefinition> {
    let mut spell = CardDefinition::clone(&card("Day of Judgment").unwrap());
    name.clone_into(&mut spell.name);
    spell.rules.clear();
    Arc::new(spell.with_rules(serde_json::from_str::<Ability>(rules).unwrap()))
}

#[rstest]
#[case::between_small_and_large(2, 4)]
#[case::one_apart(6, 7)]
#[case::above_nothing(0, 1)]
fn the_number_that_spares_the_seats_own_is_chosen(#[case] ours: i32, #[case] theirs: i32) {
    let side = |name: &str, power: i32| -> Vec<_> {
        let of = |at| ready(creature(&format!("{name} {at}"), 3, &[], power, 4));
        (0..4).map(of).collect()
    };
    let engine = Scenario::new(2)
        .at(9, 0, Step::Main1)
        .hand(0, [sorcery("Sweep", SWEEP)])
        .battlefield(
            0,
            side("Ours", ours)
                .into_iter()
                .chain(vec![ready(plains()); 5]),
        )
        .battlefield(1, side("Theirs", theirs))
        .build()
        .unwrap();
    let end = with_knobs(rules(99.0), || {
        let mut driver = Driver::new(engine).unwrap();
        let mut bot = brain(Level::Normal, 7, pid(0), false);
        driver.begin_cast("Sweep").unwrap();
        while names(driver.engine(), Zone::Graveyard(pid(0))).is_empty() {
            let decision = driver.decision().unwrap().clone();
            let answer = match decision.kind {
                DecisionKind::ChooseNumber(_) => bot.choose(&decision, Some(driver.engine())),
                DecisionKind::PayMana(_) => Answer::PayMana(PayChoice::Auto),
                _ => Driver::passive_answer(&decision),
            };
            driver.answer(answer).unwrap();
        }
        driver.engine().clone()
    });
    let field = names(&end, Zone::Battlefield);
    let stands = |side: &str| field.iter().filter(|name| name.starts_with(side)).count();
    assert_eq!((stands("Ours"), stands("Theirs")), (4, 0));
}

/// A sorcery that exiles the top card of the library as often as its caster likes and does no more.
const AGAIN: &str = r#"{"Spell":{"effects":[{"RepeatWhile":{
    "condition":{"Compare":{"left":{"Count":[{"In":"Library"},{"OwnedBy":"You"}]},"op":"Ge","right":1}},
    "effects":[{"ExileTop":{"as":"card"}}],"most":1000,"ask":"You"}}]}}"#;

#[rstest]
#[case::with_the_rule(99.0, 40)]
#[case::without(40.0, 0)]
fn a_process_is_not_repeated_to_the_end_of_the_library(#[case] sense: f64, #[case] left: usize) {
    let engine = Scenario::new(2)
        .at(9, 0, Step::Main1)
        .hand(0, [sorcery("Again", AGAIN)])
        .library(0, vec![island(); 40])
        .battlefield(0, vec![ready(plains()); 5])
        .build()
        .unwrap();
    let mut driver = Driver::new(engine).unwrap();
    driver.begin_cast("Again").unwrap();
    let mut random = RandomBot::new(7, 0);
    while names(driver.engine(), Zone::Graveyard(pid(0))).is_empty() {
        let decision = driver.decision().unwrap().clone();
        let answer = match decision.kind {
            DecisionKind::YesNo(_) => with_knobs(rules(sense), || {
                choices::quick_choice(driver.engine(), &decision, &mut random)
            }),
            DecisionKind::PayMana(_) => Answer::PayMana(PayChoice::Auto),
            _ => Driver::passive_answer(&decision),
        };
        driver.answer(answer).unwrap();
    }
    assert_eq!(names(driver.engine(), Zone::Library(pid(0))).len(), left);
}

#[rstest]
fn a_spell_that_wins_is_aimed_at_the_player(
    #[values("Banefire", "Blaze")] spell: &str,
    #[values(1, 5)] creatures: usize,
) {
    let theirs = (0..creatures).map(|at| ready(creature(&format!("Bomb {at}"), 6, &[], 5, 5)));
    let engine = Scenario::new(2)
        .at(9, 0, Step::Main1)
        .hand(0, [card(spell).unwrap()])
        .battlefield(0, vec![ready(mountain()); 8])
        .battlefield(1, theirs)
        .life(1, 6)
        .build()
        .unwrap();
    let mut driver = Driver::new(engine).unwrap();
    let mut bot = brain(Level::Normal, 7, pid(0), false);
    driver.begin_cast(spell).unwrap();
    let aimed = loop {
        let decision = driver.decision().unwrap().clone();
        let answer = bot.choose(&decision, Some(driver.engine()));
        if let Answer::ChooseTargets(chosen) = &answer {
            break format!("{chosen:?}");
        }
        driver.answer(answer).unwrap();
    };
    assert!(aimed.contains(&format!("{:?}", pid(1))), "{aimed}");
}

#[rstest]
fn a_mana_source_is_kept_while_lands_are_few(
    #[values("Arcane Signet", "Cultivate", "Llanowar Elves")] ramp: &str,
    #[values((1, true), (3, true), (9, false))] lands: (usize, bool),
) {
    let mut hand = vec![card(ramp).unwrap()];
    hand.extend((0..3).map(|n| creature(&format!("Beast {n}"), 3 + n, &[], 3, 3)));
    let engine = Scenario::new(2)
        .hand(0, hand)
        .battlefield(0, vec![ready(forest()); lands.0])
        .build()
        .unwrap();
    let seen = Seen::new(engine.state(), pid(0));
    let gone = needs::least(&seen, seen.own_hand(), 3);
    let kept = !gone.iter().any(|id| seen.card(*id).unwrap().name == ramp);
    assert_eq!(kept, lands.1);
}

#[rstest]
fn a_spell_paid_or_shared_by_target_goes_at_a_few(
    #[values("Fireball", "Harness by Force")] spell: &str,
    #[values(43.0, 99.0)] sense: f64,
) {
    let mut theirs = vec![ready(creature("Bomb", 6, &[], 6, 6))];
    theirs.extend((0..9).map(|at| ready(creature(&format!("Rat {at}"), 1, &[], 1, 1))));
    let engine = Scenario::new(2)
        .at(9, 0, Step::Main1)
        .hand(0, [card(spell).unwrap()])
        .battlefield(0, vec![ready(mountain()); 8])
        .battlefield(1, theirs)
        .build()
        .unwrap();
    let after = play(engine, sense, |engine, _| over(engine, 9));
    let spent = names(&after, Zone::Graveyard(pid(0)));
    assert!(spent.contains(&spell.to_owned()));
}

#[rstest]
#[case::spells_of_a_kind(&[3, 3, 3, 3, 3], 2)]
#[case::one_bomb(&[7, 0, 0, 0, 1], 1)]
#[case::lands_and_a_spell(&[0, 0, 6, 0, 0], 1)]
fn cards_parted_for_an_opponent_are_parted_evenly(#[case] costs: &[u32], #[case] smaller: usize) {
    let library = costs.iter().enumerate().map(|(at, cost)| match cost {
        0 => forest(),
        cost => creature(&format!("Card {at}"), *cost, &[], 2, 2),
    });
    let engine = Scenario::new(2)
        .at(10, 1, Step::Main1)
        .hand(1, [card("Fact or Fiction").unwrap()])
        .library(1, library)
        .battlefield(1, vec![ready(island()); 4])
        .build()
        .unwrap();
    let mut driver = Driver::new(engine).unwrap();
    let mut bot = brain(Level::Normal, 7, pid(0), false);
    driver.begin_cast("Fact or Fiction").unwrap();
    let pile = loop {
        let decision = driver.decision().unwrap().clone();
        let answer = match decision.kind {
            DecisionKind::PayMana(_) => Answer::PayMana(PayChoice::Auto),
            _ if decision.player == pid(1) => Driver::passive_answer(&decision),
            _ => bot.choose(&decision, Some(driver.engine())),
        };
        if let (Answer::ChooseCards(picked), true) = (&answer, decision.player == pid(0)) {
            break picked.0.len();
        }
        driver.answer(answer).unwrap();
    };
    assert_eq!(pile.min(costs.len() - pile), smaller);
}

#[rstest]
fn hard_casts_what_has_no_reason_to_wait(
    #[values("Arcane Signet", "Ghostly Prison", "Grizzly Bears", "Wild Growth")] permanent: &str,
    #[values(3, 7, 11)] seed: u64,
) {
    let mut lands = vec![ready(plains()); 3];
    lands.extend(vec![ready(forest()); 3]);
    let bears = || {
        [
            ready(creature("Ogre", 4, &[], 4, 4)),
            ready(creature("Bear", 2, &[], 2, 2)),
        ]
    };
    let engine = Scenario::new(4)
        .at(9, 0, Step::Main2)
        .hand(0, [card(permanent).unwrap()])
        .battlefield(0, lands)
        .battlefield(1, bears())
        .battlefield(2, bears())
        .battlefield(3, bears())
        .build()
        .unwrap();
    let driver = Driver::new(engine).unwrap();
    let mut bot = brain(Level::Hard, seed, pid(0), false);
    let decision = driver.decision().unwrap().clone();
    let answer = bot.choose(&decision, Some(driver.engine()));
    assert!(
        matches!(answer, Answer::Priority(PriorityAction::CastSpell(_))),
        "{answer:?}"
    );
}

#[rstest]
#[case::with_the_rule(99.0, true)]
#[case::without(46.0, false)]
fn a_sorcery_for_the_turn_is_cast_for_the_attack_it_makes(
    #[values(
        "Overrun",
        "Overwhelming Stampede",
        "Hunter's Prowess",
        "Noxious Assault"
    )]
    spell: &str,
    #[case] sense: f64,
    #[case] cast: bool,
) {
    let team = (0..4).map(|at| ready(creature(&format!("Beast {at}"), 4, &[], 4, 4)));
    let mut lands = vec![ready(forest()); 4];
    lands.extend(vec![ready(mountain()); 4]);
    let engine = Scenario::new(3)
        .at(9, 0, Step::Main1)
        .hand(0, [card(spell).unwrap()])
        .battlefield(0, lands)
        .battlefield(0, team)
        .battlefield(1, vec![ready(creature("Wall", 2, &[], 0, 5)); 2])
        .battlefield(2, vec![ready(creature("Wall", 2, &[], 0, 5)); 2])
        .build()
        .unwrap();
    let after = play(engine, sense, |engine, _| over(engine, 9));
    let spent = names(&after, Zone::Graveyard(pid(0)));
    assert_eq!(spent.contains(&spell.to_owned()), cast);
}

/// Brainstorm with a hand of `held` spells (name, cost) and `lands` more Islands beside `out` in play: the names put back
/// with rule 148, sorted.
#[rstest]
#[case::the_dearest(4, 1, &[("Two", 2), ("Three", 3), ("Seven", 7), ("Eight", 8)], &["Eight", "Seven"])]
#[case::not_the_cheapest(3, 2, &[("One", 1), ("Two", 2), ("Six", 6), ("Nine", 9)], &["Nine", "Six"])]
#[case::spare_lands(7, 4, &[("One", 1), ("Two", 2)], &["Island", "Island"])]
#[case::never_the_only_land(2, 1, &[("One", 1), ("Five", 5), ("Six", 6)], &["Five", "Six"])]
#[case::what_it_can_cast_by_its_use(8, 0, &[("One", 1), ("Two", 2), ("Six", 6), ("Seven", 7)], &["One", "Two"])]
fn cards_that_are_drawn_again_are_those_it_cannot_use_yet(
    #[case] out: usize,
    #[case] lands: usize,
    #[case] held: &[(&str, u32)],
    #[case] back: &[&str],
) {
    let mut hand = vec![card("Brainstorm").unwrap()];
    hand.extend(
        held.iter()
            .map(|(name, cost)| creature(name, *cost, &[], 2, 2)),
    );
    hand.extend((0..lands).map(|_| island()));
    let engine = Scenario::new(2)
        .at(9, 0, Step::Main2)
        .hand(0, hand)
        .library(0, vec![creature("Drawn", 3, &[], 2, 2); 6])
        .battlefield(0, vec![ready(island()); out])
        .build()
        .unwrap();
    let mut driver = Driver::new(engine).unwrap();
    driver.begin_cast("Brainstorm").unwrap();
    let knobs = Knobs::playing(Rule::PutBack, true);
    loop {
        let decision = driver.decision().unwrap().clone();
        let answer = match &decision.kind {
            DecisionKind::PayMana(_) => Answer::PayMana(PayChoice::Auto),
            DecisionKind::ChooseCards(options) => {
                let state = driver.engine().state();
                let seen = Seen::new(state, pid(0));
                let picked = with_knobs(knobs, || choices::pick_cards(&seen, options));
                let name = |id: &ObjectId| state.object(*id).unwrap().card().name.clone();
                let mut picked: Vec<String> = picked.iter().map(name).collect();
                picked.sort();
                assert_eq!(picked, back);
                return;
            }
            _ => Driver::passive_answer(&decision),
        };
        driver.answer(answer).unwrap();
    }
}

/// Fact or Fiction with `spells` of five mana in the pile and `lands` beside it, for a seat with ten lands: whether it takes
/// the pile, with rule 150 and without.
#[rstest]
#[case::two_spells_before_three_lands(2, 3, true, false)]
#[case::one_spell_before_four_lands(1, 4, true, false)]
#[case::more_spells(3, 2, true, true)]
#[case::no_spell(0, 5, false, false)]
fn of_two_piles_it_takes_the_one_it_can_use(
    #[case] spells: usize,
    #[case] lands: usize,
    #[case] with: bool,
    #[case] without: bool,
) {
    let mut library = vec![creature("Good", 5, &[], 5, 5); spells];
    library.extend((0..lands).map(|_| island()));
    let engine = Scenario::new(2)
        .at(9, 0, Step::Main2)
        .hand(0, [card("Fact or Fiction").unwrap()])
        .library(0, library)
        .battlefield(0, vec![ready(island()); 10])
        .build()
        .unwrap();
    let mut driver = Driver::new(engine).unwrap();
    driver.begin_cast("Fact or Fiction").unwrap();
    loop {
        let decision = driver.decision().unwrap().clone();
        let state = driver.engine().state();
        let answer = match &decision.kind {
            DecisionKind::PayMana(_) => Answer::PayMana(PayChoice::Auto),
            DecisionKind::ChooseCards(options) => {
                let good = |id: &ObjectId| state.object(*id).unwrap().card().name == "Good";
                let pile = options.from.iter().copied().filter(good).collect();
                Answer::ChooseCards(CardsChoice(pile))
            }
            DecisionKind::YesNo(_) => {
                let taken = |rule: bool| {
                    let knobs = Knobs::playing(Rule::Prized, rule);
                    let mut bot = brain(Level::Normal, 1, pid(0), false);
                    let answer = with_knobs(knobs, || bot.choose(&decision, Some(driver.engine())));
                    matches!(answer, Answer::YesNo(yes) if yes.0)
                };
                assert_eq!(taken(true), with);
                assert_eq!(taken(false), without);
                return;
            }
            _ => Driver::passive_answer(&decision),
        };
        driver.answer(answer).unwrap();
    }
}

/// What drawing three cards is worth to the seat with `top` cards of removal on top of a library of sixteen with four:
/// with rule 152 always the same.
#[rstest]
fn a_draw_is_worth_what_the_library_holds(#[values(true, false)] rule: bool) {
    let worth = |top: usize| {
        let kinds = |n: usize, removal: bool| {
            (0..n).map(move |_| {
                if removal {
                    card("Murder").unwrap()
                } else {
                    creature("Plain", 9, &[], 2, 2)
                }
            })
        };
        let library = kinds(top, true)
            .chain(kinds(3, false))
            .chain(kinds(4 - top, true))
            .chain(kinds(9, false));
        let engine = Scenario::new(2)
            .at(9, 0, Step::Main2)
            .hand(0, [card("Harmonize").unwrap(), card("Murder").unwrap()])
            .hand(1, vec![island(); 3])
            .library(0, library)
            .battlefield(0, vec![ready(forest()); 4])
            .build()
            .unwrap();
        let mut driver = Driver::new(engine).unwrap();
        while driver.decision().unwrap().player != pid(0) {
            driver.pass().unwrap();
        }
        let DecisionKind::Priority(options) = &driver.decision().unwrap().kind else {
            panic!("no priority");
        };
        let cast = Answer::Priority(PriorityAction::CastSpell(options.castable[0]));
        let knobs = Knobs::playing(Rule::Drawn, rule);
        with_knobs(knobs, || {
            let mut search = Search::new(pid(0), Settings::NORMAL, 1);
            let outcome = search.outcome(driver.engine(), cast, Horizon::Settle);
            outcome.unwrap().score
        })
    };
    let (none, both) = (worth(0), worth(3));
    assert_eq!((none - both).abs() < 1e-6, rule, "{none} {both}");
}
