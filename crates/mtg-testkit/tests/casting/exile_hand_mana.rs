//! Goal: a mana ability whose cost exiles a card from the hand (Cadaverous Bloom: BB or GG) is a source of every payment only while the payer holds a card besides the spell being cast, the engine exiles a spell before a land and never the spell it pays for, one activation adds one list of mana, two such sources exile two cards, a card a Spirit Guide makes mana with or another cost takes is never also the card it exiles, and whole bot games with these sources finish and keep every invariant at tables of two, three and four seats.
#![allow(clippy::unwrap_used, clippy::expect_used)]

use crate::common;

use std::sync::{Arc, Mutex};

use common::pid;
use common::seeds::for_each_seed;
use mtg_cards::CardDefinition;
use mtg_core::card::CardType;
use mtg_core::mana::{ManaCost, ManaType};
use mtg_engine::choose::CardsChoice;
use mtg_engine::decision::{DecisionKind, PayChoice};
use mtg_engine::events::ZoneCause;
use mtg_engine::format::Normal;
use mtg_engine::mana::{ManaSource, Payment};
use mtg_engine::zones::Zone;
use mtg_engine::{Answer, Event, GameSetup};
use mtg_testkit::cards::{forest, island, mountain, plains, swamp};
use mtg_testkit::corpus::card;
use mtg_testkit::{Driver, PlayOptions, Scenario, ScriptError, play_game_with, ready};
use rstest::rstest;

fn definition(name: &str) -> Arc<CardDefinition> {
    match name {
        "Forest" => forest(),
        "Island" => island(),
        "Mountain" => mountain(),
        "Plains" => plains(),
        "Swamp" => swamp(),
        GUIDE => guide(),
        other => card(other).unwrap(),
    }
}

/// A Spirit Guide: exile it from the hand to add {R}.
fn guide() -> Arc<CardDefinition> {
    let rules: mtg_cards::ability::Ability = serde_json::from_str(
        r#"{"Activated":{"from":"Hand","cost":["ExileSelf"],"effects":[{"AddMana":{"mana":{"Fixed":["Red"]}}}]}}"#,
    )
    .unwrap();
    Arc::new(
        CardDefinition::new(GUIDE)
            .with_type(CardType::Creature)
            .with_mana_cost(ManaCost::parse("{2}{R}").unwrap())
            .with_rules(rules),
    )
}

fn spell(cost: &str) -> Arc<CardDefinition> {
    Arc::new(
        CardDefinition::new("Spell")
            .with_type(CardType::Instant)
            .with_mana_cost(ManaCost::parse(cost).unwrap()),
    )
}

/// Seat 0 holds `spells` spells of `cost` and the cards `others`, and has `mine` in play; every seat has a library.
fn table(
    seats: usize,
    cost: &str,
    spells: usize,
    others: &[&str],
    mine: &[&str],
) -> Result<Driver, ScriptError> {
    let hand: Vec<Arc<CardDefinition>> = (0..spells)
        .map(|_| spell(cost))
        .chain(others.iter().map(|name| definition(name)))
        .collect();
    let mut scenario = Scenario::new(seats)
        .hand(0, hand)
        .battlefield(0, mine.iter().map(|name| ready(definition(name))));
    for seat in 0..seats {
        scenario = scenario.library(seat, (0..12).map(|_| plains()));
    }
    Driver::from_scenario(scenario)
}

fn castable(driver: &Driver) -> bool {
    match &driver.decision().unwrap().kind {
        DecisionKind::Priority(options) => !options.castable.is_empty(),
        other => panic!("priority was expected, got {other:?}"),
    }
}

/// Casts a spell whenever one is castable and counts the casts.
fn casts(driver: &mut Driver) -> usize {
    let mut casts = 0;
    while castable(driver) {
        driver.cast("Spell").unwrap();
        casts += 1;
    }
    casts
}

fn hand(driver: &Driver) -> Vec<String> {
    common::names(driver.state(), Zone::Hand(pid(0)))
}

fn exiled(driver: &Driver) -> Vec<String> {
    common::names(driver.state(), Zone::Exile)
}

/// A card that no mana of these tests can cast, so it is only ever exiled.
const FILLER: &str = "Serra Angel";
const BLOOM: &str = "Cadaverous Bloom";
const GUIDE: &str = "Guide";

#[rstest]
#[case::a_card_besides_the_spell("{B}{B}", 1, &[FILLER], &[BLOOM], 1)]
#[case::the_spell_is_not_there_to_exile("{B}{B}", 1, &[], &[BLOOM], 0)]
#[case::a_second_spell_is_the_card("{B}{B}", 2, &[], &[BLOOM], 1)]
#[case::green_from_the_other_list("{G}{G}", 1, &[FILLER], &[BLOOM], 1)]
#[case::one_list_for_one_activation("{B}{G}", 1, &[FILLER], &[BLOOM], 0)]
#[case::two_lists_from_one_bloom("{B}{B}{G}{G}", 1, &[FILLER, FILLER], &[BLOOM], 1)]
#[case::two_lists_need_two_cards("{B}{B}{G}{G}", 1, &[FILLER], &[BLOOM], 0)]
#[case::one_list_twice("{B}{B}{B}{B}", 1, &[FILLER, FILLER], &[BLOOM], 1)]
#[case::three_uses("{B}{B}{B}{B}{B}{B}", 1, &[FILLER, FILLER, FILLER], &[BLOOM], 1)]
#[case::the_third_use_has_no_card("{B}{B}{B}{B}{B}{B}", 1, &[FILLER, FILLER], &[BLOOM], 0)]
#[case::a_land_beside_two_uses("{B}{B}{B}{G}{G}", 1, &[FILLER, FILLER], &[BLOOM, "Swamp"], 1)]
#[case::a_land_is_tapped_once("{B}{B}{B}{B}{B}", 1, &[FILLER, FILLER], &[BLOOM, "Swamp"], 1)]
#[case::a_land_is_one_mana("{B}{B}{B}{B}{B}{B}", 1, &[FILLER, FILLER], &[BLOOM, "Swamp"], 0)]
#[case::two_blooms_share_two_cards("{B}{B}{G}{G}", 1, &[FILLER, FILLER], &[BLOOM, BLOOM], 1)]
#[case::no_red("{R}{R}", 1, &[FILLER], &[BLOOM], 0)]
#[case::three_black_with_a_swamp("{B}{B}{B}", 1, &[FILLER], &[BLOOM, "Swamp"], 1)]
#[case::three_black_without_one("{B}{B}{B}", 1, &[FILLER], &[BLOOM], 0)]
#[case::two_blooms_make_both_lists("{B}{B}{G}{G}", 1, &[FILLER, FILLER], &[BLOOM, BLOOM], 1)]
#[case::two_blooms_need_two_cards("{B}{B}{G}{G}", 1, &[FILLER], &[BLOOM, BLOOM], 0)]
#[case::the_bloom_beside_a_land("{B}", 2, &[FILLER], &[BLOOM, "Swamp"], 2)]
#[case::a_guide_pays_its_red("{R}", 1, &[GUIDE], &[], 1)]
#[case::a_guide_and_a_card_to_exile("{B}{B}{R}", 1, &[GUIDE, FILLER], &[BLOOM], 1)]
#[case::the_guide_is_the_only_card_to_exile("{B}{B}{R}", 1, &[GUIDE], &[BLOOM], 0)]
#[case::the_guide_exiled_for_black("{B}{B}", 1, &[GUIDE], &[BLOOM], 1)]
#[case::two_guides_one_exiled("{B}{B}{R}", 1, &[GUIDE, GUIDE], &[BLOOM], 1)]
#[case::two_uses_and_a_guide_need_three_cards("{B}{B}{B}{B}{R}", 1, &[GUIDE, FILLER], &[BLOOM], 0)]
fn a_source_that_exiles_a_card_pays_only_with_a_card_to_exile(
    #[case] cost: &str,
    #[case] spells: usize,
    #[case] others: &[&str],
    #[case] mine: &[&str],
    #[case] expected: usize,
    #[values(2, 3, 4)] seats: usize,
) -> Result<(), ScriptError> {
    let mut driver = table(seats, cost, spells, others, mine)?;
    assert_eq!(casts(&mut driver), expected);
    Ok(())
}

/// An artifact whose ability costs {B}{B} and a card exiled from the hand, and gains 1 life.
fn pinger() -> Arc<CardDefinition> {
    let rules: mtg_cards::ability::Ability = serde_json::from_str(
        r#"{"Activated":{"cost":[{"Mana":"{B}{B}"},{"ExileFromHand":{"filter":[]}}],"effects":[{"GainLife":{"who":"You","amount":1}}]}}"#,
    )
    .unwrap();
    Arc::new(
        CardDefinition::new("Pinger")
            .with_type(CardType::Artifact)
            .with_rules(rules),
    )
}

#[rstest]
#[case::one_card_cannot_be_both(&[FILLER], false)]
#[case::a_guide_cannot_be_both(&[GUIDE], false)]
#[case::two_cards(&[FILLER, FILLER], true)]
#[case::a_guide_and_a_card(&[GUIDE, FILLER], true)]
fn a_card_an_ability_exiles_is_not_also_the_card_the_bloom_exiles(
    #[case] others: &[&str],
    #[case] offered: bool,
    #[values(2, 3, 4)] seats: usize,
) -> Result<(), ScriptError> {
    let hand: Vec<Arc<CardDefinition>> = others.iter().map(|name| definition(name)).collect();
    let mut scenario = Scenario::new(seats)
        .hand(0, hand)
        .battlefield(0, [ready(definition(BLOOM)), ready(pinger())]);
    for seat in 0..seats {
        scenario = scenario.library(seat, (0..12).map(|_| plains()));
    }
    let driver = Driver::from_scenario(scenario)?;
    assert_eq!(!driver.offered_abilities("Pinger")?.is_empty(), offered);
    Ok(())
}

#[rstest]
fn the_card_exiled_is_a_spell_before_a_land_and_never_the_spell_cast(
    #[values(2, 3, 4)] seats: usize,
) -> Result<(), ScriptError> {
    let mut driver = table(seats, "{B}{B}", 1, &["Swamp", FILLER], &[BLOOM])?;
    let events = driver.cast("Spell")?;
    assert_eq!(exiled(&driver), [FILLER], "the spell card, not the land");
    assert_eq!(hand(&driver), ["Swamp"]);
    let added = events
        .iter()
        .filter(|event| matches!(event, Event::ManaAdded { .. }))
        .count();
    assert_eq!(added, 2, "two black mana for one activation");
    Ok(())
}

#[rstest]
fn a_land_is_exiled_when_it_is_the_only_card(
    #[values(2, 3, 4)] seats: usize,
) -> Result<(), ScriptError> {
    let mut driver = table(seats, "{G}{G}", 1, &["Swamp"], &[BLOOM])?;
    driver.cast("Spell")?;
    assert_eq!(exiled(&driver), ["Swamp"]);
    assert_eq!(hand(&driver), Vec::<String>::new());
    Ok(())
}

#[rstest]
fn two_blooms_exile_two_different_cards(
    #[values(2, 3, 4)] seats: usize,
) -> Result<(), ScriptError> {
    let mut driver = table(
        seats,
        "{B}{B}{G}{G}",
        1,
        &[FILLER, "Doom Blade"],
        &[BLOOM, BLOOM],
    )?;
    let events = driver.cast("Spell")?;
    let mut gone = exiled(&driver);
    gone.sort();
    assert_eq!(gone, ["Doom Blade", FILLER]);
    let exiles = events
        .iter()
        .filter(|event| {
            matches!(
                event,
                Event::ZoneChanged {
                    to: Zone::Exile,
                    cause: ZoneCause::Exiled,
                    ..
                }
            )
        })
        .count();
    assert_eq!(exiles, 2);
    Ok(())
}

#[rstest]
fn one_bloom_exiles_a_card_for_each_use(
    #[values(2, 3, 4)] seats: usize,
) -> Result<(), ScriptError> {
    let mut driver = table(seats, "{B}{B}{G}{G}", 1, &[FILLER, "Doom Blade"], &[BLOOM])?;
    let events = driver.cast("Spell")?;
    let mut gone = exiled(&driver);
    gone.sort();
    assert_eq!(gone, ["Doom Blade", FILLER], "two different cards");
    assert_eq!(hand(&driver), Vec::<String>::new());
    let made: Vec<_> = events
        .iter()
        .filter_map(|event| match event {
            Event::ManaAdded { source, .. } => Some(*source),
            _ => None,
        })
        .collect();
    assert_eq!(made.len(), 4, "two lists of two mana");
    assert!(made[0].is_some() && made.iter().all(|source| *source == made[0]));
    Ok(())
}

/// The source of the Bloom that makes `mana`, as the payment decision lists it.
fn bloom_for(driver: &Driver, mana: ManaType) -> ManaSource {
    let sources = &driver.pay_options().unwrap().sources;
    sources.iter().find(|o| o.produces == mana).unwrap().source
}

#[rstest]
#[case::the_same_list_twice(&[ManaType::Black, ManaType::Black], "{B}{B}{B}{B}", true)]
#[case::both_lists(&[ManaType::Black, ManaType::Green], "{B}{B}{G}{G}", true)]
#[case::a_third_use_has_no_card(&[ManaType::Black, ManaType::Black, ManaType::Black], "{B}{B}{B}{B}", false)]
#[case::more_than_the_cost(&[ManaType::Black, ManaType::Black], "{B}{B}", false)]
fn a_payment_names_the_bloom_for_each_use(
    #[case] uses: &[ManaType],
    #[case] cost: &str,
    #[case] paid: bool,
    #[values(2, 3, 4)] seats: usize,
) -> Result<(), ScriptError> {
    let mut driver = table(seats, cost, 1, &[FILLER, FILLER], &[BLOOM])?;
    driver.begin_cast("Spell")?;
    let taps = uses.iter().map(|mana| bloom_for(&driver, *mana)).collect();
    let payment = Payment {
        taps,
        ..Payment::default()
    };
    let answered = driver.answer(Answer::PayMana(PayChoice::Manual(payment)));
    assert_eq!(answered.is_ok(), paid, "{answered:?}");
    if paid {
        assert_eq!(exiled(&driver).len(), uses.len(), "a card for each use");
    } else {
        assert!(
            exiled(&driver).is_empty(),
            "a refused payment exiles nothing"
        );
        driver.answer(Answer::PayMana(PayChoice::Cancel))?;
    }
    Ok(())
}

/// With more cards than the uses take, the payer picks one for each list, and only those go.
#[rstest]
fn a_payment_of_both_lists_asks_which_cards_go_when_one_may_stay(
    #[values(2, 3, 4)] seats: usize,
) -> Result<(), ScriptError> {
    let hand = [FILLER, "Doom Blade", "Swamp"];
    let mut driver = table(seats, "{B}{B}{G}{G}", 1, &hand, &[BLOOM])?;
    driver.begin_cast("Spell")?;
    let taps = [ManaType::Black, ManaType::Green].map(|mana| bloom_for(&driver, mana));
    let payment = Payment {
        taps: taps.to_vec(),
        ..Payment::default()
    };
    driver.answer(Answer::PayMana(PayChoice::Manual(payment)))?;
    for (name, left) in [("Swamp", 3), ("Doom Blade", 2)] {
        let DecisionKind::ChooseCards(options) = &driver.decision()?.kind else {
            panic!("asked which card goes");
        };
        assert_eq!((options.from.len(), options.min, options.max), (left, 1, 1));
        let state = driver.state();
        let card = options
            .from
            .iter()
            .find(|id| common::name_of(state, **id) == name);
        let choice = CardsChoice(vec![*card.unwrap()]);
        driver.answer(Answer::ChooseCards(choice))?;
    }
    let mut gone = exiled(&driver);
    gone.sort();
    assert_eq!(gone, ["Doom Blade", "Swamp"]);
    Ok(())
}

#[rstest]
fn a_partial_payment_is_finished_with_the_next_use(
    #[values(2, 3, 4)] seats: usize,
) -> Result<(), ScriptError> {
    let mut driver = table(seats, "{B}{B}{G}{G}", 1, &[FILLER, FILLER], &[BLOOM])?;
    driver.begin_cast("Spell")?;
    let partial = Payment {
        taps: vec![bloom_for(&driver, ManaType::Green)],
        ..Payment::default()
    };
    let events = driver.answer(Answer::PayMana(PayChoice::Complete(partial)))?;
    assert_eq!(exiled(&driver), [FILLER, FILLER]);
    let added = events
        .iter()
        .filter(|event| matches!(event, Event::ManaAdded { .. }))
        .count();
    assert_eq!(added, 4);
    Ok(())
}

#[rstest]
fn the_sources_name_the_cards_they_may_exile(
    #[values(2, 3, 4)] seats: usize,
) -> Result<(), ScriptError> {
    let mut driver = table(seats, "{B}{B}", 1, &[FILLER, "Swamp"], &[BLOOM])?;
    driver.begin_cast("Spell")?;
    let options = driver.pay_options()?;
    assert_eq!(options.sources.len(), 2, "one source for each list");
    for source in &options.sources {
        let [take] = source.takes.as_slice() else {
            panic!("one part exiles a card: {:?}", source.takes);
        };
        assert!(take.exile && !take.sacrifice);
        assert!(source.repeat, "a payment may use it again");
        assert_eq!(take.count, 1);
        assert_eq!(take.from.len(), 2, "the card and the land, not the spell");
        for id in &take.from {
            let object = driver.state().object(*id).unwrap();
            assert_eq!(object.zone(), Zone::Hand(pid(0)));
        }
    }
    Ok(())
}

fn deck() -> Vec<Arc<CardDefinition>> {
    [
        ("Forest", 11),
        ("Island", 4),
        ("Mountain", 5),
        ("Plains", 4),
        ("Swamp", 12),
        ("Cadaverous Bloom", 4),
        ("Llanowar Elves", 2),
        ("Grizzly Bears", 4),
        ("Serra Angel", 2),
        ("Giant Growth", 3),
        ("Lightning Bolt", 3),
        ("Counterspell", 3),
        ("Doom Blade", 3),
    ]
    .into_iter()
    .flat_map(|(name, copies)| (0..copies).map(move |_| definition(name)))
    .collect()
}

/// The cards exiled from a hand in a campaign, which only the cost of the Bloom does in these decks.
fn exiled_from_hands(events: &[Event]) -> u64 {
    events
        .iter()
        .filter(|event| {
            matches!(
                event,
                Event::ZoneChanged {
                    from: Zone::Hand(_),
                    to: Zone::Exile,
                    cause: ZoneCause::Exiled,
                    ..
                }
            )
        })
        .count() as u64
}

#[rstest]
#[case::two(2)]
#[case::three(3)]
#[case::four(4)]
fn bot_games_with_these_sources_finish_and_keep_every_invariant(#[case] players: usize) {
    let seen = Mutex::new(0u64);
    let games: u64 = std::env::var("MTG_FUZZ_GAMES")
        .ok()
        .and_then(|v| v.parse().ok())
        .unwrap_or(20);
    for_each_seed(0..games, |seed| {
        let decks = (0..players).map(|_| deck()).collect();
        let setup = GameSetup::new(Arc::new(Normal), seed, decks);
        let options = PlayOptions {
            partial_payments: seed % 2 == 0,
            ..PlayOptions::default()
        };
        let outcome =
            play_game_with(setup, seed, options).unwrap_or_else(|failure| panic!("{failure}"));
        *seen.lock().unwrap() += exiled_from_hands(&outcome.events);
    });
    assert!(
        seen.into_inner().unwrap() > 0,
        "the games should use these sources"
    );
}
