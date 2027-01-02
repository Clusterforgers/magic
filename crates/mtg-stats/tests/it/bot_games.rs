//! Goal: over bot games of every kind of table the facts agree with each other: damage dealt is damage taken, one first blood at most, every knock-out is one loss, one winning side, places without holes, a fold twice or from stored JSON is the same.

use std::collections::BTreeSet;

use mtg_engine::Event;
use mtg_protocol::rest::StatKey;
use mtg_stats::{GameFacts, Table, fold, fold_stored};

use crate::common::{Game, games};

fn facts(game: &Game) -> GameFacts {
    fold(&Table::from_setup(&game.setup).unwrap(), &game.events)
}

fn sum(facts: &GameFacts, key: StatKey) -> i32 {
    facts.seats.iter().map(|seat| seat.value(key)).sum()
}

#[test]
fn damage_dealt_is_damage_taken_seat_by_seat() {
    let mut dealt = 0;
    for game in games() {
        let facts = facts(game);
        for (index, seat) in facts.seats.iter().enumerate() {
            let taken: u32 = facts
                .seats
                .iter()
                .filter_map(|other| other.against(index))
                .map(|one| one.damage)
                .sum();
            let own: u32 = seat.against.iter().map(|one| one.damage).sum();
            let cards: u32 = seat.cards.iter().map(|card| card.damage).sum();
            let seed = game.seed;
            assert_eq!(
                seat.value(StatKey::DamageTaken),
                i32::try_from(taken).unwrap(),
                "{seed}"
            );
            assert_eq!(
                seat.value(StatKey::DamageToPlayers),
                i32::try_from(own).unwrap(),
                "{seed}"
            );
            assert!(cards <= own, "{seed}");
            assert!(seat.value(StatKey::BiggestHit) <= seat.value(StatKey::DamageToPlayers));
            assert!(seat.value(StatKey::CombatDamage) <= seat.value(StatKey::DamageToPlayers));
            assert!(seat.value(StatKey::CommanderDamage) <= seat.value(StatKey::CombatDamage));
            dealt += own;
        }
    }
    assert!(dealt > 500, "only {dealt} damage in all");
}

#[test]
fn first_blood_and_knock_outs_match_the_game() {
    let (mut blood, mut out) = (0, 0);
    for game in games() {
        let facts = facts(game);
        let seed = game.seed;
        let first = sum(&facts, StatKey::FirstBlood);
        assert_eq!(
            first,
            i32::from(sum(&facts, StatKey::DamageToPlayers) > 0),
            "{seed}"
        );
        let lost = game
            .events
            .iter()
            .filter(|event| matches!(event, Event::PlayerLost { .. }))
            .count();
        let gone = facts.seats.iter().filter(|seat| seat.out_on_turn.is_some());
        assert_eq!(gone.count(), lost, "{seed}");
        let by: Vec<usize> = facts.seats.iter().filter_map(|seat| seat.out_by).collect();
        assert_eq!(
            sum(&facts, StatKey::KnockOuts),
            i32::try_from(by.len()).unwrap(),
            "{seed}"
        );
        for (index, seat) in facts.seats.iter().enumerate() {
            let own = by.iter().filter(|by| **by == index).count();
            assert_eq!(seat.value(StatKey::KnockOuts), i32::try_from(own).unwrap());
            assert_ne!(seat.out_by, Some(index), "nobody knocks themself out");
        }
        blood += first;
        out += by.len();
    }
    assert!(blood > 10 && out > 15, "{blood} {out}");
}

#[test]
fn one_side_wins_and_the_places_have_no_holes() {
    for game in games() {
        let facts = facts(game);
        let side = |index: usize| {
            facts
                .teams
                .as_ref()
                .map_or(u32::try_from(index).unwrap(), |teams| teams[index])
        };
        let winners: BTreeSet<u32> = (0..facts.seats.len())
            .filter(|index| facts.seats[*index].won)
            .map(side)
            .collect();
        assert!(winners.len() <= 1, "{}", game.seed);
        for (index, seat) in facts.seats.iter().enumerate() {
            assert_eq!(seat.won, winners.contains(&side(index)));
            // A place is one more than the sides placed better.
            let better: BTreeSet<u32> = (0..facts.seats.len())
                .filter(|other| facts.seats[*other].place < seat.place)
                .map(side)
                .collect();
            assert_eq!(
                better.len() + 1,
                usize::try_from(seat.place).unwrap(),
                "{}",
                game.seed
            );
        }
    }
}

#[test]
fn counts_that_contain_each_other_do() {
    for game in games() {
        for seat in &facts(game).seats {
            let of = |key| seat.value(key);
            assert!(of(StatKey::CommanderCasts) <= of(StatKey::SpellsCast));
            assert!(of(StatKey::AttackTurns) <= of(StatKey::Attacks));
            assert!(of(StatKey::AttackTurns) <= of(StatKey::Turns));
            assert!(of(StatKey::LandsMissed) <= of(StatKey::Turns).min(6));
            let casts: u32 = seat.cards.iter().map(|card| card.casts).sum();
            assert!(i32::try_from(casts).unwrap() <= of(StatKey::SpellsCast));
            for one in &seat.against {
                assert!(one.attacks <= one.attacks_all);
            }
        }
    }
}

#[test]
fn a_second_fold_and_a_stored_log_give_the_same() {
    for game in games() {
        let table = Table::from_setup(&game.setup).unwrap();
        let once = fold(&table, &game.events);
        assert_eq!(once, fold(&table, &game.events));
        let stored = game
            .events
            .iter()
            .map(|event| serde_json::to_value(event).unwrap());
        assert_eq!(once, fold_stored(&table, stored));
        let text = serde_json::to_string(&once).unwrap();
        assert_eq!(once, serde_json::from_str::<GameFacts>(&text).unwrap());
    }
}

#[test]
fn a_log_with_unknown_events_folds_and_counts_them() {
    for game in games().iter().take(8) {
        let table = Table::from_setup(&game.setup).unwrap();
        let whole = fold(&table, &game.events);
        let stored = game.events.iter().enumerate().flat_map(|(at, event)| {
            let event = serde_json::to_value(event).unwrap();
            let strange = serde_json::json!({"FromAnotherVersion": {"player": 0}});
            if at % 50 == 0 {
                vec![strange, event]
            } else {
                vec![event]
            }
        });
        let mixed = fold_stored(&table, stored);
        assert_eq!(
            usize::try_from(mixed.skipped).unwrap(),
            game.events.len().div_ceil(50)
        );
        assert_eq!(mixed.seats, whole.seats);
    }
}
