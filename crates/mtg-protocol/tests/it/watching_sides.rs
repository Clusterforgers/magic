//! Goal: a spectator on a player's side is told what that player knows and never a card of a player who hides, in batches and snapshots all through seeded games of 2 to 4 seats, teams and a boss table, whoever hides and whenever they begin to; planted controls show that forgetting the hiding would be found.
#![allow(clippy::unwrap_used, clippy::expect_used)]

use mtg_core::ids::PlayerId;
use mtg_core::teams::{TeamMode, Teams};
use mtg_engine::GameSetup;
use mtg_protocol::{StateView, Viewer};
use mtg_testkit::{
    archon_fuzz_setup, fuzz_setup, loyalty_fuzz_setup, parts_fuzz_setup, rules_fuzz_setup,
    spell_fuzz_setup, zones_fuzz_setup,
};
use rstest::rstest;

use crate::common::sides::{Judged, judge};
use crate::common::{Step, run_game, with_unique_names};

/// After its opening a game is judged at one batch in this many, an odd number so that every set of players has its turn.
const STRIDE: usize = 23;

/// Plays `setup` and judges its batches, another set of players hiding at each.
fn play(setup: GameSetup, seed: u64) -> Judged {
    let seats = setup.players.len();
    let mut sum = Judged::default();
    run_game(with_unique_names(setup), seed, |step: &Step| {
        if step.answers > 12 && !step.answers.is_multiple_of(STRIDE) {
            return;
        }
        let set = (step.answers + usize::try_from(seed).unwrap()) % (1 << seats);
        let hiding: Vec<PlayerId> = (0..seats)
            .filter(|seat| set >> seat & 1 == 1)
            .map(PlayerId::from_index)
            .collect();
        let judged = judge(step.before, step.events, step.from_seq, &[hiding]);
        sum.batches += judged.batches;
        sum.withheld += judged.withheld;
        sum.shown += judged.shown;
    });
    assert!(sum.batches > 60 && sum.shown > 15, "vacuous: {sum:?}");
    sum
}

#[rstest]
#[case::two(fuzz_setup(2, 1), 1)]
#[case::three(fuzz_setup(3, 2), 2)]
#[case::four(fuzz_setup(4, 3), 3)]
#[case::spells(spell_fuzz_setup(3, 21), 21)]
#[case::piles(zones_fuzz_setup(3, 22).unwrap(), 22)]
#[case::looks_and_searches(parts_fuzz_setup(3, 23).unwrap(), 23)]
#[case::planeswalkers(loyalty_fuzz_setup(2, 24).unwrap(), 24)]
#[case::rules_of_cards(rules_fuzz_setup(4, 25).unwrap(), 25)]
#[case::archons(archon_fuzz_setup(3, 26).unwrap(), 26)]
fn no_side_shows_a_hiders_card(#[case] setup: GameSetup, #[case] seed: u64) {
    play(setup, seed);
}

/// A teammate who hides beside one who shows: the hand the team shares stops at the spectator, which is also the planted
/// control, since the seat beside them is told of it all game.
#[rstest]
#[case::two_v_two(TeamMode::Teams, vec![0, 1, 0, 1], 31)]
#[case::two_headed_giant(TeamMode::TwoHeadedGiant, vec![0, 0, 1, 1], 32)]
#[case::boss_table(TeamMode::SharedTurns, vec![0, 0, 0, 1], 33)]
fn a_teammate_who_hides_is_hidden_from_the_side_beside_them(
    #[case] mode: TeamMode,
    #[case] seats: Vec<u32>,
    #[case] seed: u64,
) {
    let mut setup = fuzz_setup(seats.len(), seed);
    setup.house_rules.teams = Some(Teams { mode, seats });
    let judged = play(setup, seed);
    assert!(judged.withheld > 15, "nothing was withheld: {judged:?}");
}

/// Each hand as a spectator sees it, for every side and every set of players who hide.
#[rstest]
#[case::duel(None, 2)]
#[case::four(None, 4)]
#[case::teams(Some((TeamMode::Teams, vec![0, 1, 0, 1])), 4)]
#[case::giants(Some((TeamMode::TwoHeadedGiant, vec![0, 0, 1, 1])), 4)]
#[case::boss(Some((TeamMode::SharedTurns, vec![0, 0, 0, 1])), 4)]
fn a_hand_is_listed_exactly_where_its_player_lets_it(
    #[case] teams: Option<(TeamMode, Vec<u32>)>,
    #[case] seats: usize,
    #[values(false, true)] open_hands: bool,
    #[values(false, true)] team_hands: bool,
) {
    let mut setup = with_unique_names(fuzz_setup(seats, 5));
    setup.house_rules.teams = teams.clone().map(|(mode, seats)| Teams { mode, seats });
    setup.house_rules.open_hands = open_hands.then_some(true);
    setup.house_rules.team_hands = (!team_hands).then_some(false);
    let engine = mtg_engine::Engine::new(setup).unwrap();
    let state = engine.state();
    for set in 0..1usize << seats {
        let hides = |seat: usize| set >> seat & 1 == 1;
        for side in (0..seats).map(Some).chain([None]) {
            let viewer = Viewer::spectator(
                seats,
                side.map(PlayerId::from_index),
                (0..seats)
                    .filter(|seat| hides(*seat))
                    .map(PlayerId::from_index),
            );
            let view = StateView::for_player(state, viewer);
            for owner in 0..seats {
                let beside = side.is_some_and(|side| {
                    let mates = team_hands
                        && teams
                            .as_ref()
                            .is_some_and(|(_, team)| team[side] == team[owner]);
                    !hides(side) && (side == owner || mates)
                });
                let listed = open_hands || (beside && !hides(owner));
                let hand = &view.table.players[owner].hand;
                assert!(hand.count > 0);
                assert_eq!(
                    hand.cards.is_some(),
                    listed,
                    "hand {owner} from side {side:?} with {set:b} hiding"
                );
                assert_eq!(
                    view.objects
                        .iter()
                        .any(|o| o.zone
                            == mtg_engine::zones::Zone::Hand(PlayerId::from_index(owner))),
                    listed
                );
            }
        }
    }
}

/// A side that is no seat is the table's, and so is a seat past any set a viewer can hold.
#[rstest]
#[case(Some(2))]
#[case(Some(7))]
#[case(None)]
fn a_side_that_is_no_seat_is_the_tables(#[case] side: Option<usize>) {
    let engine = mtg_engine::Engine::new(with_unique_names(fuzz_setup(2, 6))).unwrap();
    let viewer = Viewer::spectator(2, side.map(PlayerId::from_index), []);
    assert_eq!(
        StateView::for_player(engine.state(), viewer),
        StateView::for_spectator(engine.state())
    );
}
