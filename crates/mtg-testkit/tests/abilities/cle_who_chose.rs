//! Goal: each player a card names chooses a word, all of them before anything is done, and the later steps act for the
//! players who chose each word (Master of Ceremonies, Seize the Spotlight, Archangel of Strife; CR 101.4) or for whom the
//! controller chose it (friend or foe): every split of the words over four seats, a word nobody chose, a player who left
//! before, friends before foes, and the choices of a permanent kept with it.
#![allow(clippy::unwrap_used, clippy::expect_used)]

use std::sync::Arc;

use mtg_cards::CardDefinition;
use mtg_cards::value::CounterKind;
use mtg_core::color::Color;
use mtg_core::ids::PlayerId;
use mtg_engine::characteristics::characteristics;
use mtg_engine::choose::{ChoiceOption, OptionChoice};
use mtg_engine::decision::{Answer, DecisionKind};
use mtg_engine::manual::{ManualAction, ManualZone};
use mtg_engine::turn::Step;
use mtg_engine::zones::Zone;
use mtg_testkit::cards::{creature, forest, island};
use mtg_testkit::{Driver, Scenario, ScriptError, ready};
use rstest::rstest;

use crate::common::cle_cards::{
    cle_all, cle_answer, cle_card, cle_controller, cle_count, cle_lands, cle_life,
};
use crate::common::pid;

/// Resolves what is on the stack; each question whose options hold `words` gets the next of `said`. Returns who was asked.
fn say(
    driver: &mut Driver,
    words: &[&str],
    said: &[&str],
) -> Result<Vec<(PlayerId, String)>, ScriptError> {
    let mut asked = Vec::new();
    for _ in 0..300 {
        let decision = driver.decision()?.clone();
        match &decision.kind {
            DecisionKind::ChooseOption(options)
                if options.options.first() == Some(&ChoiceOption::Label(words[0].to_owned())) =>
            {
                let word = said[asked.len()];
                let index = words.iter().position(|offered| *offered == word).unwrap();
                asked.push((decision.player, options.text.clone()));
                driver.answer(Answer::ChooseOption(OptionChoice(index)))?;
            }
            DecisionKind::Priority(_)
                if driver.state().stack().is_empty() && driver.state().resolving().is_none() =>
            {
                return Ok(asked);
            }
            _ => {
                cle_answer(driver)?;
            }
        }
    }
    panic!("the stack does not empty");
}

fn bear(name: &str) -> Arc<CardDefinition> {
    creature(name, 1, &[Color::Green], 2, 2)
}

fn hand(driver: &Driver, seat: usize) -> usize {
    driver.state().zone(Zone::Hand(pid(seat))).len()
}

fn held(driver: &Driver, seat: usize, name: &str) -> usize {
    cle_all(driver, name)
        .into_iter()
        .filter(|id| cle_controller(driver, *id) == seat)
        .count()
}

/// Four seats with `held[seat]` cards in each hand and `board` on the battlefield, seat 0 with lands and `spell` in hand.
fn table(spell: &str, cards: [usize; 4], board: Vec<Vec<Arc<CardDefinition>>>) -> Driver {
    let mut scenario = Scenario::new(4)
        .at(1, 0, Step::Main1)
        .battlefield(0, cle_lands(2));
    for (seat, count) in cards.into_iter().enumerate() {
        let mut held: Vec<_> = (0..count).map(|_| forest()).collect();
        if seat == 0 {
            held.push(cle_card(spell));
        }
        scenario = scenario
            .hand(seat, held)
            .library(seat, (0..20).map(|_| island()));
    }
    for (seat, cards) in board.into_iter().enumerate() {
        scenario = scenario.battlefield(seat, cards.into_iter().map(ready));
    }
    Driver::from_scenario(scenario).unwrap()
}

#[rstest]
#[case::one_each(["money", "friends", "secrets"])]
#[case::all_money(["money", "money", "money"])]
#[case::two_secrets(["secrets", "friends", "secrets"])]
fn cle_you_and_each_player_who_chose_get_the_same(
    #[case] said: [&str; 3],
    #[values(false, true)] one_left: bool,
) -> Result<(), ScriptError> {
    let mut scenario = Scenario::new(4)
        .at(4, 3, Step::End)
        .battlefield(0, [ready(cle_card("master_of_ceremonies"))]);
    for seat in 0..4 {
        scenario = scenario.library(seat, (0..20).map(|_| island()));
    }
    let mut driver = Driver::from_scenario(scenario)?;
    if one_left {
        driver.concede(pid(2))?;
    }
    driver.idle_until(5, Step::Upkeep)?;
    let choosers: Vec<usize> = (1..4).filter(|seat| !(one_left && *seat == 2)).collect();
    let words: Vec<&str> = choosers.iter().map(|seat| said[seat - 1]).collect();
    let before: Vec<usize> = (0..4).map(|seat| hand(&driver, seat)).collect();
    let asked = say(&mut driver, &["money", "friends", "secrets"], &words)?;
    let order: Vec<PlayerId> = choosers.iter().map(|seat| pid(*seat)).collect();
    assert_eq!(asked.iter().map(|(who, _)| *who).collect::<Vec<_>>(), order);
    let chose = |word: &str| words.iter().filter(|said| **said == word).count();
    assert_eq!(held(&driver, 0, "Treasure"), chose("money"));
    assert_eq!(held(&driver, 0, "Citizen"), chose("friends"));
    assert_eq!(hand(&driver, 0) - before[0], chose("secrets"));
    for seat in choosers {
        let word = |wanted: &str| usize::from(said[seat - 1] == wanted);
        assert_eq!(held(&driver, seat, "Treasure"), word("money"));
        assert_eq!(held(&driver, seat, "Citizen"), word("friends"));
        assert_eq!(hand(&driver, seat) - before[seat], word("secrets"));
    }
    Ok(())
}

#[rstest]
#[case::two_famous(["fame", "fortune", "fame"], 2, 1)]
#[case::nobody_famous(["fortune", "fortune", "fortune"], 0, 3)]
#[case::one_without_a_creature(["fame", "fame", "fame"], 2, 0)]
fn cle_fame_gives_a_creature_for_the_turn_and_fortune_a_card_and_a_treasure(
    #[case] said: [&str; 3],
    #[case] stolen: usize,
    #[case] fortunes: usize,
) -> Result<(), ScriptError> {
    // Seat 2 has no creature.
    let board = vec![
        Vec::new(),
        vec![bear("Bear")],
        Vec::new(),
        vec![bear("Bear")],
    ];
    let mut driver = table("seize_the_spotlight", [0; 4], board);
    driver.cast("Seize the Spotlight")?;
    say(&mut driver, &["fame", "fortune"], &said)?;
    assert_eq!(held(&driver, 0, "Bear"), stolen);
    assert_eq!(held(&driver, 0, "Treasure"), fortunes);
    assert_eq!(hand(&driver, 0), fortunes);
    driver.idle_until(2, Step::Upkeep)?;
    assert_eq!(held(&driver, 0, "Bear"), 0);
    Ok(())
}

#[rstest]
#[case::two_and_two(["friend", "foe", "friend", "foe"])]
#[case::no_foe(["friend", "friend", "friend", "friend"])]
#[case::no_friend(["foe", "foe", "foe", "foe"])]
fn cle_friends_wheel_and_foes_are_hurt_for_their_hands(
    #[case] said: [&str; 4],
) -> Result<(), ScriptError> {
    let cards = [2, 4, 0, 3];
    let mut driver = table("khorvaths_fury", cards, Vec::new());
    driver.cast("Khorvath's Fury")?;
    let asked = say(&mut driver, &["friend", "foe"], &said)?;
    assert_eq!(asked.len(), 4);
    assert!(asked.iter().all(|(who, _)| *who == pid(0)), "{asked:?}");
    for (seat, count) in cards.into_iter().enumerate() {
        let friend = said[seat] == "friend";
        let (left, life) = if friend {
            (count + 1, 20)
        } else {
            (count, 20 - count)
        };
        assert_eq!(hand(&driver, seat), left, "seat {seat}");
        assert_eq!(usize::try_from(cle_life(&driver, seat)).unwrap(), life);
        let discarded = cle_count(&driver, Zone::Graveyard(pid(seat)), "Forest");
        assert_eq!(discarded, if friend { count } else { 0 });
    }
    Ok(())
}

#[test]
fn cle_foes_keep_one_untapped_creature_and_friends_grow() -> Result<(), ScriptError> {
    let board = vec![
        vec![bear("Mine")],
        vec![bear("One"), bear("Two"), bear("Three")],
        Vec::new(),
        vec![bear("Theirs"), bear("Theirs")],
    ];
    let mut driver = table("regnas_sanction", [0; 4], board);
    driver.cast("Regna's Sanction")?;
    say(
        &mut driver,
        &["friend", "foe"],
        &["friend", "foe", "foe", "friend"],
    )?;
    let counters = |driver: &Driver, name: &str| -> u32 {
        cle_all(driver, name)
            .into_iter()
            .map(|id| {
                let object = driver.state().object(id).unwrap();
                object
                    .permanent()
                    .unwrap()
                    .counters_of(&CounterKind::PlusOnePlusOne)
            })
            .sum()
    };
    assert_eq!(
        (counters(&driver, "Mine"), counters(&driver, "Theirs")),
        (1, 2)
    );
    let untapped = ["One", "Two", "Three"]
        .into_iter()
        .filter(|name| {
            let id = cle_all(&driver, name)[0];
            !driver
                .state()
                .object(id)
                .unwrap()
                .permanent()
                .unwrap()
                .tapped()
        })
        .count();
    assert_eq!(untapped, 1);
    Ok(())
}

#[test]
fn cle_friends_copy_before_foes_return() -> Result<(), ScriptError> {
    let board = vec![
        vec![bear("Mine")],
        vec![bear("Yours")],
        Vec::new(),
        vec![bear("Theirs")],
    ];
    let mut driver = table("zndrsplts_judgment", [0; 4], board);
    driver.cast("Zndrsplt's Judgment")?;
    say(
        &mut driver,
        &["friend", "foe"],
        &["friend", "foe", "friend", "friend"],
    )?;
    assert_eq!(held(&driver, 0, "Mine"), 2);
    assert_eq!(held(&driver, 3, "Theirs"), 2);
    assert_eq!(cle_all(&driver, "Yours").len(), 0);
    assert_eq!(cle_count(&driver, Zone::Hand(pid(1)), "Yours"), 1);
    Ok(())
}

#[test]
fn cle_friends_fetch_and_foes_sacrifice() -> Result<(), ScriptError> {
    let relic = || mtg_testkit::corpus::card("Sol Ring").unwrap();
    let board = vec![Vec::new(), vec![relic()], vec![relic()], Vec::new()];
    let mut driver = table("pirs_whim", [0; 4], board);
    driver.cast("Pir's Whim")?;
    say(
        &mut driver,
        &["friend", "foe"],
        &["friend", "foe", "friend", "foe"],
    )?;
    assert_eq!(held(&driver, 1, "Sol Ring"), 0);
    assert_eq!(held(&driver, 2, "Sol Ring"), 1);
    Ok(())
}

/// The power and toughness of the Bear of each seat.
fn sizes(driver: &Driver) -> Vec<(i32, i32)> {
    (0..4)
        .map(|seat| {
            let id = cle_all(driver, "Bear")
                .into_iter()
                .find(|id| cle_controller(driver, *id) == seat)
                .unwrap();
            let found = characteristics(driver.state(), id).unwrap();
            (found.power.unwrap(), found.toughness.unwrap())
        })
        .collect()
}

#[rstest]
#[case::split(["war", "peace", "war", "peace"], [(5, 2), (2, 5), (5, 2), (2, 5)])]
#[case::all_war(["war"; 4], [(5, 2); 4])]
fn cle_war_and_peace_stay_with_the_archangel(
    #[case] said: [&str; 4],
    #[case] expected: [(i32, i32); 4],
) -> Result<(), ScriptError> {
    let board = (0..4).map(|_| vec![bear("Bear")]).collect();
    let mut driver = table("archangel_of_strife", [0; 4], board);
    driver.cast("Archangel of Strife")?;
    let asked = say(&mut driver, &["war", "peace"], &said)?;
    assert_eq!(asked.len(), 4);
    assert_eq!(asked[0].0, pid(0), "the active player chooses first");
    assert_eq!(sizes(&driver), expected);
    Ok(())
}

/// Two Archangels with choices of their own: both bonuses apply, and one that leaves takes only its own with it.
#[test]
fn cle_two_archangels_each_keep_their_choices() -> Result<(), ScriptError> {
    const ANGEL: &str = "Archangel of Strife";
    let mut scenario = Scenario::new(4).at(1, 0, Step::Main1).hand(
        0,
        vec![
            cle_card("archangel_of_strife"),
            cle_card("archangel_of_strife"),
        ],
    );
    for seat in 0..4 {
        scenario = scenario.battlefield(seat, [ready(bear("Bear"))]);
    }
    let mut driver = Driver::from_scenario(scenario.battlefield(0, cle_lands(4)))?;
    for said in [["war"; 4], ["peace"; 4]] {
        driver.cast(ANGEL)?;
        say(&mut driver, &["war", "peace"], &said)?;
    }
    assert_eq!(sizes(&driver), [(5, 5); 4]);
    let first = cle_all(&driver, ANGEL)[0];
    driver.manual(ManualAction::Move {
        object: first,
        to: ManualZone::Graveyard,
    })?;
    assert_eq!(sizes(&driver), [(2, 5); 4]);
    Ok(())
}
