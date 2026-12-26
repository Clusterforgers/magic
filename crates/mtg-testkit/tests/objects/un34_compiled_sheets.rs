//! Goal: the Unfinity sticker sheets as the compiler reads them from their Oracle text play at tables of two to four
//! seats: a free name sticker, a keyword sticker, a run of keywords on one sticker and a power/toughness sticker each
//! change the permanent they are put on for their printed tickets, a trigger sticker mills twice the combat damage, one
//! counts the generic mana of the spell cast, and every sheet reads whole and is `Verified` by what the engine runs.
#![allow(clippy::unwrap_used, clippy::expect_used)]

use std::path::Path;
use std::sync::Arc;

use crate::common;

use common::pid;
use mtg_cards::CardDefinition;
use mtg_cards::card::ImplStatus;
use mtg_cards::compile::compile;
use mtg_cards::keyword::Keyword;
use mtg_cards::support::{PrintedCard, PrintedFace, Support, support};
use mtg_cards::value::CounterKind;
use mtg_core::color::Color;
use mtg_core::ids::ObjectId;
use mtg_engine::choose::{ChoiceOption, OptionChoice};
use mtg_engine::decision::{Answer, DecisionKind};
use mtg_engine::turn::Step;
use mtg_engine::zones::Zone;
use mtg_engine::{Event, replay};
use mtg_testkit::cards::un34_stickerer;
use mtg_testkit::{Driver, Scenario, ScriptError, ready};
use rstest::rstest;

/// The tickets seat 0 holds.
const HELD: u32 = 5;

fn ticket() -> CounterKind {
    CounterKind::Other("ticket".to_owned())
}

/// The sheets of the compiler's fixture, as printed.
fn printed_sheets() -> Vec<PrintedCard> {
    let path =
        Path::new(env!("CARGO_MANIFEST_DIR")).join("../mtg-cards/tests/fixtures/un34_sheets.jsonl");
    let file = std::fs::File::open(path).unwrap();
    mtg_import::scryfall::cards_jsonl(std::io::BufReader::new(file))
        .map(|record| {
            let record = record.unwrap();
            PrintedCard {
                layout: record.layout.keyword().to_owned(),
                oracle_id: record.oracle_id.to_string(),
                name: record.name.clone(),
                keywords: record.keywords.clone(),
                faces: record
                    .faces()
                    .map(|face| PrintedFace {
                        name: face.name.clone(),
                        type_line: face.type_line.clone(),
                        oracle_text: face.oracle_text.clone(),
                        ..PrintedFace::default()
                    })
                    .collect(),
            }
        })
        .collect()
}

/// The sheet with its compiled stickers.
fn sheet(name: &str) -> Arc<CardDefinition> {
    let printed = printed_sheets()
        .into_iter()
        .find(|sheet| sheet.name == name)
        .unwrap();
    let card = compile(&printed).card.unwrap();
    assert_eq!(card.impl_status, ImplStatus::Full, "{name}");
    let mut definition = CardDefinition::new(name);
    for ability in &card.faces[0].abilities {
        definition = definition.with_rules(ability.clone());
    }
    Arc::new(definition)
}

fn bear_of(driver: &Driver, seat: usize) -> ObjectId {
    driver
        .state()
        .zone(Zone::Battlefield)
        .iter()
        .copied()
        .find(|id| driver.state().object(*id).unwrap().owner() == pid(seat))
        .unwrap()
}

/// What the sticker does to the Bear.
#[derive(Debug, Clone, Copy)]
enum Change {
    Named(&'static str),
    Keywords(&'static [Keyword]),
    Stats(i32, i32),
}

#[rstest]
fn a_compiled_sticker_changes_the_permanent_for_its_tickets(
    #[values(2, 3, 4)] seats: usize,
    #[values(
        ("Ancestral Hot Dog Minotaur", "\u{201c}Hot Dog\u{201d}", 0, Change::Named("Hot Dog Grizzly Bears")),
        ("Ancestral Hot Dog Minotaur", "Flying", 3, Change::Keywords(&[Keyword::Flying])),
        ("Ancestral Hot Dog Minotaur", "8/6", 5, Change::Stats(8, 6)),
        ("Narrow-Minded Baloney Fireworks", "Vigilance, reach", 3, Change::Keywords(&[Keyword::Vigilance, Keyword::Reach])),
        ("Contortionist Otter Storm", "Deathtouch, lifelink", 4, Change::Keywords(&[Keyword::Deathtouch, Keyword::Lifelink])),
        ("Cool Fluffy Loxodon", "4/2", 2, Change::Stats(4, 2))
    )]
    case: (&str, &str, u32, Change),
) -> Result<(), ScriptError> {
    let (name, label, tickets, change) = case;
    let mut scenario = Scenario::new(seats)
        .at(1, 0, Step::Main1)
        .stickers(0, [sheet(name)])
        .counters(0, ticket(), HELD)
        .hand(0, [un34_stickerer("Stickerer")]);
    for seat in 0..seats {
        scenario = scenario.battlefield(seat, [ready(mtg_testkit::cards::bear())]);
    }
    let setup = scenario.clone().setup().unwrap();
    let mut driver = Driver::from_scenario(scenario)?;
    let bear = bear_of(&driver, 0);
    driver.cast("Stickerer")?;
    while !driver.state().stack().is_empty() {
        let decision = driver.decision()?.clone();
        if let DecisionKind::ChooseOption(options) = &decision.kind {
            // A name sticker goes before the name (CR 123.6b).
            if options.text == "Choose where in the name the sticker goes." {
                driver.answer(Answer::ChooseOption(OptionChoice(0)))?;
                continue;
            }
            let wanted = format!("{name}: {label}");
            let at = options
                .options
                .iter()
                .position(|option| {
                    matches!(option, ChoiceOption::Label(text) if text.starts_with(&wanted))
                })
                .unwrap_or_else(|| panic!("{wanted} among {:?}", options.options));
            driver.answer(Answer::ChooseOption(OptionChoice(at)))?;
        } else {
            driver.answer_passively()?;
        }
    }
    let state = driver.state();
    assert_eq!(state.stickers_on(bear).len(), 1);
    assert_eq!(
        state.player(pid(0)).unwrap().counters_of(&ticket()),
        HELD - tickets
    );
    match change {
        Change::Named(full) => assert_eq!(state.name_of(bear).unwrap(), full),
        Change::Keywords(keywords) => {
            for keyword in keywords {
                assert!(
                    mtg_engine::keywords::has_keyword(state, bear, keyword),
                    "{keyword:?}"
                );
            }
        }
        Change::Stats(power, toughness) => {
            let chars = mtg_engine::characteristics::characteristics(state, bear).unwrap();
            assert_eq!(
                (chars.power, chars.toughness),
                (Some(power), Some(toughness))
            );
        }
    }
    for seat in 1..seats {
        assert_eq!(driver.state().stickers_on(bear_of(&driver, seat)), []);
    }
    assert!(
        driver
            .engine()
            .events()
            .iter()
            .any(|event| matches!(event, Event::StickerPut { .. }))
    );
    let replayed = replay(&setup, driver.engine().events()).unwrap();
    assert_eq!(replayed.state_hash(), driver.engine().state_hash());
    Ok(())
}

#[test]
fn every_whole_sheet_is_verified_by_what_the_engine_runs() {
    let caps = mtg_engine::caps();
    let mut whole = 0;
    for printed in printed_sheets() {
        let card = compile(&printed).card.unwrap();
        if card.impl_status != ImplStatus::Full {
            continue;
        }
        whole += 1;
        let record = support(Some(&card), &printed, &caps);
        assert_eq!(
            record.support,
            Support::Verified,
            "{}: {:?}",
            printed.name,
            record.clauses
        );
    }
    assert_eq!(whole, 48);
}

/// Seat 0 casts the stickerer and puts the sticker of `sheet` whose words contain `words` on its Bear.
fn put_sticker(driver: &mut Driver, sheet: &str, words: &str) -> Result<(), ScriptError> {
    driver.cast("Stickerer")?;
    while !driver.state().stack().is_empty() {
        let decision = driver.decision()?.clone();
        if let DecisionKind::ChooseOption(options) = &decision.kind {
            let at = options
                .options
                .iter()
                .position(|option| {
                    matches!(option, ChoiceOption::Label(text)
                        if text.starts_with(&format!("{sheet}: ")) && text.contains(words))
                })
                .unwrap_or_else(|| panic!("{sheet}: {words} among {:?}", options.options));
            driver.answer(Answer::ChooseOption(OptionChoice(at)))?;
        } else {
            driver.answer_passively()?;
        }
    }
    Ok(())
}

#[rstest]
fn a_sticker_of_a_newly_read_line_plays(#[values(2, 4)] seats: usize) -> Result<(), ScriptError> {
    // "Whenever this creature deals combat damage to a player, that player mills twice that many cards." for 4 tickets.
    let sheet_name = "Unassuming Gelatinous Serpent";
    let library = || (0..10).map(|_| mtg_testkit::cards::bear());
    let mut scenario = Scenario::new(seats)
        .at(1, 0, Step::Main1)
        .stickers(0, [sheet(sheet_name)])
        .counters(0, ticket(), HELD)
        .hand(0, [un34_stickerer("Stickerer")])
        .battlefield(0, [ready(mtg_testkit::cards::bear())]);
    for seat in 1..seats {
        scenario = scenario.library(seat, library());
    }
    let setup = scenario.clone().setup().unwrap();
    let mut driver = Driver::from_scenario(scenario)?;
    put_sticker(&mut driver, sheet_name, "twice that many")?;
    assert_eq!(
        driver
            .state()
            .player(pid(0))
            .unwrap()
            .counters_of(&ticket()),
        HELD - 4
    );
    driver.pass_until(Step::DeclareAttackers)?;
    driver.attack(&[("Grizzly Bears", 1)])?;
    driver.idle_until(1, Step::EndCombat)?;
    let graveyard = |seat: usize| driver.state().zone(Zone::Graveyard(pid(seat))).len();
    // The Bear deals 2 to seat 1, who mills 4; no other seat mills.
    assert_eq!(graveyard(1), 4);
    for seat in 2..seats {
        assert_eq!(graveyard(seat), 0);
    }
    let replayed = replay(&setup, driver.engine().events()).unwrap();
    assert_eq!(replayed.state_hash(), driver.engine().state_hash());
    Ok(())
}

#[rstest]
#[case::three_generic(3, &[Color::Green], 3)]
#[case::only_colored(0, &[Color::Green, Color::Green], 0)]
#[case::one_generic(1, &[Color::Green, Color::Green], 1)]
fn a_sticker_counts_the_generic_mana_of_the_cast_spell(
    #[values(2, 3)] seats: usize,
    #[case] generic: u32,
    #[case] colored: &[Color],
    #[case] bonus: i32,
) -> Result<(), ScriptError> {
    // "Whenever you cast a spell, this creature gets +X/+X until end of turn, where X is the amount of generic mana in
    // that spell's mana cost." for 2 tickets.
    let sheet_name = "Misunderstood Trapeze Elf";
    let mut scenario = Scenario::new(seats)
        .at(1, 0, Step::Main1)
        .stickers(0, [sheet(sheet_name)])
        .counters(0, ticket(), HELD)
        .hand(
            0,
            [
                un34_stickerer("Stickerer"),
                mtg_testkit::cards::instant("Trick", generic, colored),
            ],
        )
        .battlefield(0, [ready(mtg_testkit::cards::bear())])
        .battlefield(0, (0..4).map(|_| ready(mtg_testkit::cards::forest())));
    for seat in 1..seats {
        scenario = scenario.battlefield(seat, [ready(mtg_testkit::cards::bear())]);
    }
    let mut driver = Driver::from_scenario(scenario)?;
    let bear = bear_of(&driver, 0);
    put_sticker(&mut driver, sheet_name, "generic mana")?;
    driver.cast("Trick")?;
    while !driver.state().stack().is_empty() {
        driver.answer_passively()?;
    }
    let chars = mtg_engine::characteristics::characteristics(driver.state(), bear).unwrap();
    assert_eq!(
        (chars.power, chars.toughness),
        (Some(2 + bonus), Some(2 + bonus))
    );
    Ok(())
}
