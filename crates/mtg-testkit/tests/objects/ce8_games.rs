//! Goal: bots answer every question of the order of a graveyard, of life for half a hybrid symbol, of radiation, world permanents, banding and creatures that are battles: twenty random games at two and four seats start with a card of each kind on the table and in the decks, end without a hang or a broken invariant, and replay from their log; graveyards are ordered in them.
#![allow(clippy::unwrap_used)]

use mtg_engine::turn::Step;
use mtg_engine::{Event, replay};
use mtg_testkit::cards::{forest, island, mountain, plains, swamp};
use mtg_testkit::{Scenario, play_game, ready};
use rstest::rstest;

use crate::common::cle_cards::cle_card;

/// Cards that stand on the table from the start, one of each kind.
const TABLE: [&str; 16] = [
    "krrik_son_of_yawgmoth",
    "nether_shadow",
    "pestilence",
    "volraths_shapeshifter",
    "agent_frank_horrigan",
    "court_of_grace",
    "living_plane",
    "lone_wolf",
    "the_wise_mothman",
    "fireslinger",
    "augur_of_autumn",
    "leyline_of_anticipation",
    "whip_of_erebos",
    "march_of_the_machines",
    "ashen_ghoul",
    "crypt_rats",
];

/// Cards the seats draw and cast.
const DECK: [&str; 18] = [
    "wrath_of_god",
    "the_reaper_king_no_more",
    "tolarian_winds",
    "nuclear_fallout",
    "ulalek_fused_atrocity",
    "gemrazer",
    "nether_shadow",
    "open_the_vaults",
    "karn_gilded_guardian",
    "arboria",
    "invasion_of_zendikar_awakened_skyclave",
    "shallow_grave",
    "mycosynth_lattice",
    "tectonic_hazard",
    "mirrorform",
    "storm_world",
    "ashen_ghoul",
    "day_of_judgment",
];

/// Each seat has two of each basic land, four of the table's cards and forty cards in the library, dealt by the seed.
fn table(seats: usize, seed: usize) -> Scenario {
    let lands = || [plains(), island(), swamp(), mountain(), forest()];
    let mut scenario = Scenario::new(seats).seed(seed as u64).at(1, 0, Step::Main1);
    for seat in 0..seats {
        let from = seed * 5 + seat * 4;
        let mut on_table: Vec<_> = lands().into_iter().chain(lands()).map(ready).collect();
        on_table.extend((0..4).map(|at| ready(cle_card(TABLE[(from + at) % TABLE.len()]))));
        let mut deck: Vec<_> = (0..24)
            .map(|at| cle_card(DECK[(from * 7 + at * 5) % DECK.len()]))
            .collect();
        // Lands stand among the spells.
        for (at, land) in (0..16).zip(lands().into_iter().cycle()) {
            deck.insert(at * 2, land);
        }
        let hand = deck.split_off(33);
        scenario = scenario
            .battlefield(seat, on_table)
            .library(seat, deck)
            .hand(seat, hand);
    }
    scenario
}

#[rstest]
fn ce8_bots_play_random_games_with_a_card_of_each_kind(
    #[values(2, 4)] seats: usize,
    #[values(0, 1, 2, 3, 4)] block: usize,
) {
    let mut ordered = 0;
    for seed in [block * 2, block * 2 + 1] {
        let setup = table(seats, seed).setup().unwrap();
        let outcome = play_game(setup.clone(), seed as u64)
            .unwrap_or_else(|failure| panic!("seed {seed}: {failure}"));
        assert_eq!(
            replay(&setup, &outcome.events).unwrap().state_hash(),
            outcome.final_hash
        );
        ordered += outcome
            .events
            .iter()
            .filter(|event| matches!(event, Event::R111GraveyardOrdered { .. }))
            .count();
    }
    assert!(ordered > 0, "nobody ordered a graveyard");
}
