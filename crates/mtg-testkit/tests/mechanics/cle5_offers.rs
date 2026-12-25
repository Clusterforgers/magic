//! Goal: every play a priority window offers is accepted when it is answered as offered: in random games of decks drawn from the whole corpus at two to four seats each offered cast, activation and special action is taken to the stack on a copy of the game, a list a brain has cut down (its castable cards taken out) still names the spell of a prepared permanent and no face of a card in hand as one, a spell whose second target must be another one is offered only while two can be targeted, and the four-seat Commander game of the fixture decks with seed 99 ends with easy seats.
#![allow(clippy::unwrap_used)]

use std::sync::Arc;

use mtg_cards::CardDefinition;
use mtg_core::ids::PlayerId;
use mtg_engine::GameSetup;
use mtg_engine::choose::NumberChoice;
use mtg_engine::decision::{Answer, DecisionKind, PriorityAction};
use mtg_engine::format::Normal;
use mtg_testkit::brain::{Level, brain};
use mtg_testkit::cards::{forest, island, mountain, plains, swamp};
use mtg_testkit::corpus::{card, corpus};
use mtg_testkit::fixture_decks::{FixtureDeck, commander_game, fixture_deck};
use mtg_testkit::harness::play_brains;
use mtg_testkit::{Driver, FailureKind, PlayOptions, RandomBot, Scenario, play_game_with, ready};
use rstest::rstest;

use crate::common::seeds::{for_each_seed, fuzz_games};

/// Spells in a deck of sixty beside six of each basic land.
const SPELLS: usize = 30;

/// Decks of corpus cards drawn by `seed` with a stride that visits the whole corpus.
fn corpus_decks(seats: usize, seed: u64) -> GameSetup {
    let corpus = corpus().unwrap();
    let names: Vec<&str> = corpus.names().collect();
    let seed_at = usize::try_from(seed).unwrap();
    let decks: Vec<Vec<Arc<CardDefinition>>> = (0..seats)
        .map(|seat| {
            let start = (seed_at * 7 + seat) * SPELLS;
            let spells = (0..SPELLS).map(|at| {
                let name = names[(start + at) * 7919 % names.len()];
                corpus.card(name).unwrap()
            });
            let lands = [plains(), island(), swamp(), mountain(), forest()];
            spells
                .chain(lands.into_iter().flat_map(|land| vec![land; 6]))
                .collect()
        })
        .collect();
    let mut setup = GameSetup::new(Arc::new(Normal), seed, decks);
    setup.validate_decks = false;
    setup
}

#[rstest]
fn every_offered_play_of_random_corpus_games_is_taken(#[values(2, 3, 4)] seats: usize) {
    let options = PlayOptions {
        check_offers: 3,
        max_answers: 3_000,
        ..PlayOptions::default()
    };
    for_each_seed(0..fuzz_games(12), |seed| {
        match play_game_with(corpus_decks(seats, seed), seed, options) {
            Ok(_) => {}
            // A long game is long enough.
            Err(failure) if matches!(failure.kind, FailureKind::StepLimit(_)) => {}
            Err(failure) => panic!("{failure}"),
        }
    });
}

/// A list with its castable cards taken out, as a brain cuts it: only the spell of a prepared permanent stays a play.
#[rstest]
#[case::adventure("Bonecrusher Giant // Stomp", false)]
#[case::split("Fire // Ice", false)]
#[case::prepared("Skycoach Conductor // All Aboard", true)]
fn a_cut_list_offers_only_the_spell_of_a_prepared_permanent(
    #[case] name: &str,
    #[case] prepared: bool,
) {
    let mut lands = Vec::new();
    for land in [island(), mountain(), swamp(), plains(), forest()] {
        lands.extend(vec![ready(land); 4]);
    }
    // Something for the spell to target beside the prepared Pilot.
    lands.push(ready(card("Grizzly Bears").unwrap()));
    let scenario = Scenario::new(2)
        .hand(0, [card(name).unwrap()])
        .battlefield(0, lands);
    let mut driver = Driver::from_scenario(scenario).unwrap();
    if prepared {
        // It enters prepared.
        driver.cast(name.split(" // ").next().unwrap()).unwrap();
        while !driver.state().stack().is_empty() {
            driver.pass().unwrap();
        }
    }
    let mut decision = driver.decision().unwrap().clone();
    let DecisionKind::Priority(options) = &mut decision.kind else {
        panic!("no priority");
    };
    assert_ne!(options.faces.len(), 0);
    assert_eq!(options.faces.iter().any(|face| face.prepared), prepared);
    options.castable.clear();
    let offered = (0..200).any(|seed| {
        let answer = RandomBot::new(seed, 1).choose(&decision);
        matches!(answer, Answer::Priority(PriorityAction::CastPrepared(_)))
    });
    assert_eq!(offered, prepared);
}

/// The spells and abilities whose later target depends on an earlier one are offered while some choice of both exists:
/// `foe` is what the opponent controls beside the lands of the caster.
#[rstest]
#[case::two_creatures("Fate Transfer", &["Grizzly Bears", "Grizzly Bears"], true)]
#[case::one_creature("Fate Transfer", &["Grizzly Bears"], false)]
#[case::the_other_has_hexproof_from_black("Fate Transfer", &["Grizzly Bears", "Garruk's Harbinger"], false)]
#[case::two_of_three("Fate Transfer", &["Garruk's Harbinger", "Grizzly Bears", "Grizzly Bears"], true)]
fn a_spell_is_offered_while_its_targets_can_be_chosen_together(
    #[case] name: &str,
    #[case] foe: &[&str],
    #[case] offered: bool,
    #[values(2, 3)] seats: usize,
) {
    let creatures = foe.iter().map(|creature| ready(card(creature).unwrap()));
    let scenario = Scenario::new(seats)
        .hand(0, [card(name).unwrap()])
        .battlefield(0, vec![ready(swamp()); 4])
        .battlefield(1, creatures.collect::<Vec<_>>());
    let driver = Driver::from_scenario(scenario).unwrap();
    let DecisionKind::Priority(options) = &driver.decision().unwrap().kind else {
        panic!("no priority");
    };
    assert_eq!(options.castable.len(), usize::from(offered));
    assert_eq!(options.unplayable.len(), usize::from(!offered));
}

/// A divided amount worked out during the announcement limits the targets asked for: each gets at least one of it
/// (CR 601.2d).
#[rstest]
#[case::x_plus_one_at_zero("Meteor Shower", 0, 1)]
#[case::x_plus_one_at_one("Meteor Shower", 1, 2)]
#[case::x_plus_one_at_two("Meteor Shower", 2, 3)]
#[case::x_alone("Rolling Thunder", 2, 2)]
#[case::x_alone_at_three("Rolling Thunder", 3, 3)]
fn a_divided_amount_limits_the_targets(#[case] name: &str, #[case] x: u32, #[case] most: u32) {
    let bears = (0..6).map(|_| ready(card("Grizzly Bears").unwrap()));
    let scenario = Scenario::new(2)
        .hand(0, [card(name).unwrap()])
        .battlefield(0, vec![ready(mountain()); 5])
        .battlefield(1, bears.collect::<Vec<_>>());
    let mut driver = Driver::from_scenario(scenario).unwrap();
    let DecisionKind::Priority(options) = &driver.decision().unwrap().kind else {
        panic!("no priority");
    };
    let spell = options.castable[0];
    driver
        .answer(Answer::Priority(PriorityAction::CastSpell(spell)))
        .unwrap();
    driver
        .answer(Answer::ChooseNumber(NumberChoice::Number(x)))
        .unwrap();
    let DecisionKind::ChooseTargets(options) = &driver.decision().unwrap().kind else {
        panic!("no targets: {:?}", driver.decision());
    };
    assert_eq!((options.min, options.max), (0, most));
}

/// The mana of an ability that discards a card (Bog Witch) counts for the face a card is cast as, as it does for the
/// offer: its payment is asked with that ability to activate. The card being cast is not there to discard.
#[rstest]
#[case::another_card(&["Harvest Hand // Scrounged Scythe", "Murder"], true)]
#[case::the_card_alone(&["Harvest Hand // Scrounged Scythe"], false)]
#[case::one_face(&["Arcade Cabinet", "Forest"], true)]
fn a_face_is_judged_with_the_mana_of_its_offer(#[case] hand: &[&str], #[case] offered: bool) {
    let hand = hand.iter().map(|name| card(name).unwrap());
    let scenario = Scenario::new(2)
        .hand(0, hand.collect::<Vec<_>>())
        .battlefield(0, vec![ready(swamp()), ready(card("Bog Witch").unwrap())]);
    let mut driver = Driver::from_scenario(scenario).unwrap();
    let DecisionKind::Priority(options) = &driver.decision().unwrap().kind else {
        panic!("no priority");
    };
    let castable = options.castable.clone();
    assert_eq!(!castable.is_empty(), offered);
    let Some(spell) = castable.first() else {
        return;
    };
    driver
        .answer(Answer::Priority(PriorityAction::CastSpell(*spell)))
        .unwrap();
    let DecisionKind::PayMana(options) = &driver.decision().unwrap().kind else {
        panic!("no payment: {:?}", driver.decision());
    };
    assert_eq!(options.announced.len(), 1);
}

#[test]
fn easy_seats_finish_the_commander_game_of_the_fixture_decks() {
    let decks: Vec<FixtureDeck> = [
        "owner",
        "precon_calling_all_angels",
        "precon_tramplesaurus_rex",
        "precon_wretched_ranks",
    ]
    .iter()
    .map(|name| fixture_deck(name).unwrap())
    .collect();
    for_each_seed(99..99 + fuzz_games(2), |seed| {
        let turned: Vec<&FixtureDeck> = (0..4)
            .map(|seat| &decks[(seat + usize::try_from(seed).unwrap()) % 4])
            .collect();
        let mut brains: Vec<_> = (0..4)
            .map(|seat| brain(Level::Easy, seed, PlayerId::from_index(seat), false))
            .collect();
        play_brains(
            commander_game(&turned, seed),
            seed,
            PlayOptions::default(),
            &mut brains,
        )
        .unwrap_or_else(|failure| panic!("{failure}"));
    });
}
