//! Goal: the statistics fixture the web builds on is exactly the wire shape of every `/api/stats` answer, and its numbers agree with each other the way the server's do.

#![allow(clippy::unwrap_used)]

use mtg_protocol::rest::{
    GameStats, MAX_STATS_CARDS, MAX_STATS_DECKS, MAX_STATS_GAMES, PlayerStats, StatKey,
    StatsBetween, StatsCircle, StatsGames, StatsSharing,
};
use rstest::rstest;
use serde::Serialize;
use serde::de::DeserializeOwned;
use serde_json::Value;

const FIXTURE: &str = include_str!("../fixtures/stats.json");

fn part(path: &str) -> Value {
    let all: Value = serde_json::from_str(FIXTURE).unwrap();
    all.pointer(path).unwrap().clone()
}

/// The part at `path` as its wire type, which must write back every field it read.
fn read<T: DeserializeOwned + Serialize>(path: &str) -> T {
    let value = part(path);
    let typed: T = serde_json::from_value(value.clone()).unwrap();
    assert_eq!(serde_json::to_value(&typed).unwrap(), value, "{path}");
    typed
}

fn players() -> Vec<PlayerStats> {
    part("/players")
        .as_object()
        .unwrap()
        .keys()
        .map(|user| read(&format!("/players/{user}")))
        .collect()
}

#[test]
fn every_answer_of_the_fixture_is_the_wire_shape() {
    let circle: StatsCircle = read("/circle");
    let shares: Vec<u32> = circle.players.iter().map(|player| player.games).collect();
    assert_eq!(shares, [40, 31, 22, 12, 5, 2]);
    assert_eq!(players().len(), 6);
    let empty: PlayerStats = read("/empty");
    assert_eq!((empty.kind, empty.games), (StatsGames::Bots, 0));
    for pair in ["ada~1bela", "dario~1cleo", "ada~1falk"] {
        let _: StatsBetween = read(&format!("/between/{pair}"));
    }
    let _: GameStats = read("/game");
    assert!(read::<StatsSharing>("/sharing").show);
}

#[test]
fn the_numbers_of_a_player_agree() {
    for player in players() {
        let user = &player.user;
        assert_eq!(
            player.tables.iter().map(|t| t.games).sum::<u32>(),
            player.games
        );
        assert_eq!(
            player.tables.iter().map(|t| t.wins).sum::<u32>(),
            player.wins
        );
        assert_eq!(
            player.decks.iter().map(|d| d.games).sum::<u32>(),
            player.games
        );
        for table in &player.tables {
            assert_eq!(table.places.iter().sum::<u32>(), table.games, "{user}");
            assert_eq!(table.places[0], table.wins, "{user}");
        }
        assert!(player.decks.len() <= MAX_STATS_DECKS && player.cards.len() <= MAX_STATS_CARDS);
        assert!(player.recent.len() <= MAX_STATS_GAMES);
        assert!(player.figures.is_sorted_by_key(|figure| figure.key));
        assert!(player.records.is_sorted_by_key(|record| record.key));
        assert!(player.records.iter().all(|record| record.holder == *user));
        assert_eq!(
            player.style.axes.is_empty(),
            player.games < player.style.needed
        );
        assert!(
            player
                .style
                .axes
                .iter()
                .all(|axis| axis.value.abs() <= 100 && axis.sure <= 100)
        );
    }
}

#[test]
fn a_game_deals_as_much_damage_as_it_takes() {
    let game: GameStats = read("/game");
    let sum = |key| -> i32 {
        game.seats
            .iter()
            .map(|seat| seat.values.get(&key).copied().unwrap_or(0))
            .sum()
    };
    assert_eq!(sum(StatKey::DamageToPlayers), sum(StatKey::DamageTaken));
    assert_eq!(sum(StatKey::FirstBlood), 1);
    let out = game
        .seats
        .iter()
        .filter(|seat| seat.out_by.is_some())
        .count();
    assert_eq!(usize::try_from(sum(StatKey::KnockOuts)).unwrap(), out);
}

#[test]
fn the_two_sides_of_a_pair_mirror_the_rivals_of_a_player() {
    let ada: PlayerStats = read("/players/ada");
    let pair: StatsBetween = read("/between/ada~1bela");
    let bela = ada.rivals.iter().find(|r| r.user == "bela").unwrap();
    assert_eq!(
        (bela.games, bela.wins, bela.losses),
        (pair.games, pair.sides[0].wins, pair.sides[1].wins)
    );
    assert_eq!(
        (bela.damage_to, bela.damage_from),
        (pair.sides[0].damage, pair.sides[1].damage)
    );
    assert_eq!(
        pair.sides[0].wins + pair.sides[1].wins + pair.neither,
        pair.games
    );
}

#[rstest]
#[case::unknown_field(r#"{"show": true, "x": 1}"#)]
#[case::missing(r"{}")]
fn a_sharing_body_that_says_something_else_is_refused(#[case] body: &str) {
    assert!(serde_json::from_str::<StatsSharing>(body).is_err());
}
