//! Goal: the sums name and count only the accounts the reader may see, keep the kinds of games apart, tell a deck's name only to its player or when its list is public, close every seat of a person outside the circle (one without an account included), keep the first to reach a record as its holder, and agree with each other: the sides of a pair, the rivals of either, the tables and the wins.

use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;

use mtg_protocol::rest::{RecordKey, StatKey, StatsCard, StatsGames};
use mtg_stats::{
    Against, FACTS_VERSION, GAMES_FOR_A_STYLE, GameFacts, Played, Seat, SeatFacts, between, circle,
    game_stats, player_stats,
};
use rstest::rstest;

/// One seat: who sits there, its place, and the damage it dealt to each seat.
type Line<'a> = (&'a str, u32, &'a [(usize, u32)]);

fn seat_facts(at: usize, place: u32, damage: &[(usize, u32)], winner: usize) -> SeatFacts {
    let total = i32::try_from(damage.iter().map(|(_, amount)| amount).sum::<u32>()).unwrap();
    SeatFacts {
        place,
        won: place == 1,
        out_by: (place > 1).then_some(winner),
        out_on_turn: (place > 1).then_some(9),
        hurt_on_turn: Some(3),
        values: BTreeMap::from([
            (StatKey::DamageToPlayers, total),
            (StatKey::BiggestHit, total),
            (StatKey::LowestLife, 0),
        ]),
        against: damage
            .iter()
            .map(|(seat, damage)| Against {
                seat: *seat,
                damage: *damage,
                attacks: 2,
                attacks_all: 4,
                attacks_even: 1500,
                removal: 1,
            })
            .collect(),
        hit_card: Some(StatsCard {
            name: format!("Card of {at}"),
            oracle_id: None,
        }),
        ..SeatFacts::default()
    }
}

/// A finished game; a name that starts with `!` is a person without an account the reader sees, `*` a bot.
fn game(id: u32, kind: StatsGames, seats: &[Line<'_>]) -> Played {
    let winner = seats.iter().position(|(_, place, _)| *place == 1).unwrap();
    Played {
        id: format!("game-{id}"),
        date: format!("2026-12-{id:02}T20:00:00Z"),
        kind,
        seats: seats
            .iter()
            .map(|(name, ..)| Seat {
                name: name.trim_start_matches(['!', '*']).to_owned(),
                user: (!name.starts_with(['!', '*'])).then(|| (*name).to_owned()),
                bot: name.starts_with('*'),
                deck: Some(format!("{name}'s deck")),
                deck_public: *name == "cy",
            })
            .collect(),
        facts: Arc::new(GameFacts {
            version: FACTS_VERSION,
            ended: true,
            turns: 10,
            skipped: 0,
            teams: None,
            seats: seats
                .iter()
                .enumerate()
                .map(|(at, (_, place, damage))| seat_facts(at, *place, damage, winner))
                .collect(),
        }),
    }
}

fn people() -> Vec<Played> {
    vec![
        game(
            1,
            StatsGames::People,
            &[
                ("ann", 1, &[(1, 7), (2, 3)]),
                ("bo", 2, &[(0, 4)]),
                ("!eve", 3, &[(0, 9)]),
            ],
        ),
        game(
            2,
            StatsGames::People,
            &[("bo", 1, &[(1, 8)]), ("ann", 2, &[(0, 7)]), ("cy", 3, &[])],
        ),
        game(
            3,
            StatsGames::Bots,
            &[("ann", 1, &[(1, 30)]), ("*Bot", 2, &[(0, 1)])],
        ),
        game(
            4,
            StatsGames::Delves,
            &[
                ("ann", 2, &[(2, 50)]),
                ("bo", 2, &[(2, 60)]),
                ("*Boss", 1, &[(0, 1)]),
            ],
        ),
        game(
            5,
            StatsGames::People,
            &[("bo", 1, &[(1, 5)]), ("cy", 2, &[(0, 10)])],
        ),
        game(
            6,
            StatsGames::People,
            &[("bo", 1, &[(1, 5)]), ("ann", 2, &[(0, 1)])],
        ),
    ]
}

fn names(names: &[&str]) -> BTreeSet<String> {
    names.iter().map(|name| (*name).to_owned()).collect()
}

#[rstest]
#[case("ann", StatsGames::People, 3, 1, 18)]
#[case("ann", StatsGames::Bots, 1, 1, 30)]
#[case("ann", StatsGames::Delves, 1, 0, 50)]
#[case("bo", StatsGames::People, 4, 3, 22)]
#[case("cy", StatsGames::Bots, 0, 0, 0)]
fn kinds_of_games_are_never_mixed(
    #[case] user: &str,
    #[case] kind: StatsGames,
    #[case] games: u32,
    #[case] wins: u32,
    #[case] damage: i32,
) {
    let visible = names(&["ann", "bo", "cy"]);
    let stats = player_stats(user, kind, "ann", &visible, &people(), 0);
    assert_eq!((stats.games, stats.wins), (games, wins));
    assert_eq!(
        stats.tables.iter().map(|table| table.games).sum::<u32>(),
        games
    );
    assert_eq!(
        stats
            .tables
            .iter()
            .flat_map(|table| &table.places)
            .sum::<u32>(),
        games
    );
    let told = stats
        .figures
        .iter()
        .find(|figure| figure.key == StatKey::DamageToPlayers)
        .map_or(0, |figure| figure.total);
    assert_eq!(told, damage);
    assert_eq!(stats.rivals.is_empty(), kind != StatsGames::People);
}

#[test]
fn an_account_out_of_sight_is_in_no_name_no_average_and_no_record() {
    let games = people();
    let all = names(&["ann", "bo", "cy"]);
    let without = names(&["ann", "cy"]);
    let told = |visible: &BTreeSet<String>| {
        let circle = circle("ann", true, visible, &games);
        let stats = player_stats("ann", StatsGames::People, "ann", visible, &games, 0);
        serde_json::to_string(&(circle, stats)).unwrap()
    };
    assert!(told(&all).contains("\"bo\""));
    assert!(!told(&without).contains("\"bo\""));
    // The rival is gone, the average is of cy alone, and the record of most damage goes to the next.
    let stats = player_stats("ann", StatsGames::People, "ann", &without, &games, 0);
    let rivals: Vec<&str> = stats
        .rivals
        .iter()
        .map(|rival| rival.user.as_str())
        .collect();
    assert_eq!(rivals, ["cy"]);
    let damage = stats
        .figures
        .iter()
        .find(|one| one.key == StatKey::DamageToPlayers)
        .unwrap();
    assert_eq!(damage.others, Some(5.0));
    let players: Vec<String> = circle("ann", true, &without, &games)
        .players
        .into_iter()
        .map(|player| player.user)
        .collect();
    assert_eq!(players, ["ann", "cy"]);
}

#[test]
fn a_seat_of_a_person_out_of_sight_tells_its_name_and_place_only() {
    let games = people();
    let told = game_stats(&games[0], &names(&["ann"]), None);
    assert_eq!(told.seats.len(), 3);
    for (seat, open) in told.seats.iter().zip([true, false, false]) {
        assert_eq!(seat.user.is_some(), open);
        assert_eq!(seat.values.is_empty(), !open);
        assert_eq!(seat.hit_card.is_some(), open);
        assert_eq!(seat.hurt_on_turn.is_some(), open);
        assert!(
            seat.against.is_empty(),
            "nobody it did something to is in sight"
        );
        assert_eq!((seat.out_by, seat.hardest.clone()), (None, None));
    }
    let places: Vec<u32> = told.seats.iter().map(|seat| seat.place).collect();
    assert_eq!(places, [1, 2, 3]);
    // A bot hides nothing.
    let bots = game_stats(&games[2], &names(&["ann"]), None);
    assert!(
        bots.seats
            .iter()
            .all(|seat| !seat.values.is_empty() && !seat.against.is_empty())
    );
}

#[rstest]
#[case::own("ann", "ann", Some("ann's deck"))]
#[case::private("bo", "ann", None)]
#[case::public("cy", "ann", Some("cy's deck"))]
fn a_deck_is_named_to_its_player_or_when_public(
    #[case] user: &str,
    #[case] reader: &str,
    #[case] name: Option<&str>,
) {
    let visible = names(&["ann", "bo", "cy"]);
    let stats = player_stats(user, StatsGames::People, reader, &visible, &people(), 0);
    assert!(stats.decks.iter().all(|deck| deck.name.as_deref() == name));
    assert_eq!(
        stats.decks.iter().map(|deck| deck.games).sum::<u32>(),
        stats.games
    );
}

#[test]
fn a_pair_and_the_rivals_of_either_say_the_same() {
    let games = people();
    let visible = names(&["ann", "bo", "cy"]);
    let pair = between("ann", "bo", &games);
    let back = between("bo", "ann", &games);
    assert_eq!((pair.games, pair.neither, pair.allied), (3, 0, 0));
    assert_eq!(
        [&pair.sides[0], &pair.sides[1]],
        [&back.sides[1], &back.sides[0]]
    );
    let rival = |user, other: &str| {
        player_stats(user, StatsGames::People, "ann", &visible, &games, 0)
            .rivals
            .into_iter()
            .find(|rival| rival.user == other)
            .unwrap()
    };
    let (ann, bo) = (rival("ann", "bo"), rival("bo", "ann"));
    let [own, theirs] = &pair.sides;
    assert_eq!((ann.wins, ann.losses), (own.wins, theirs.wins));
    assert_eq!(
        (ann.damage_to, ann.damage_from),
        (own.damage, theirs.damage)
    );
    assert_eq!(
        (ann.attacks_to, ann.attacks_from),
        (own.attacks, theirs.attacks)
    );
    assert_eq!(
        (ann.knocked_out, ann.knocked_out_by),
        (own.knock_outs, theirs.knock_outs)
    );
    assert_eq!(
        (bo.damage_to, bo.damage_from),
        (ann.damage_from, ann.damage_to)
    );
    assert_eq!(
        (bo.attacks_to, bo.attacks_from),
        (ann.attacks_from, ann.attacks_to)
    );
    assert_eq!((own.damage, theirs.damage), (15, 17));
    assert!((own.attacks_even - 4.5).abs() < 1e-9);
    assert_eq!(between("ann", "zoe", &games).games, 0);
}

#[test]
fn the_first_to_reach_a_record_keeps_it() {
    let games = people();
    let circle = circle("ann", false, &names(&["ann", "bo", "cy"]), &games);
    assert!(!circle.sharing);
    let record = |key| {
        circle
            .records
            .iter()
            .find(|record| record.key == key)
            .unwrap()
    };
    // Ann dealt 10 in the first game, cy 10 in the fifth.
    let damage = record(RecordKey::MostDamage);
    assert_eq!((damage.holder.as_str(), damage.value), ("ann", 10));
    assert_eq!(damage.game, "game-1");
    assert_eq!(
        record(RecordKey::BiggestHit).card.as_ref().unwrap().name,
        "Card of 0"
    );
    let streak = record(RecordKey::WinStreak);
    assert_eq!(
        (streak.holder.as_str(), streak.value, streak.game.as_str()),
        ("bo", 3, "game-6")
    );
}

#[test]
fn few_games_show_no_style_and_say_how_many_it_takes() {
    let visible = names(&["ann", "bo", "cy"]);
    let stats = player_stats("ann", StatsGames::People, "ann", &visible, &people(), 2);
    assert_eq!(stats.style.axes, []);
    assert_eq!(stats.style.needed, GAMES_FOR_A_STYLE);
    assert_eq!(stats.waiting, 2);
    assert_eq!(stats.streak, 0);
}
