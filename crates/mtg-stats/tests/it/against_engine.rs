//! Goal: the fold's own small picture of the table agrees with the engine's state over bot games: lowest life, turns, creatures lost, the most creatures at once, idle lands and who deals the damage.

use std::collections::BTreeMap;

use mtg_core::card::CardType;
use mtg_core::teams::TeamMode;
use mtg_engine::characteristics::{characteristics, controller_of};
use mtg_engine::events::Event;
use mtg_engine::object::PermanentState;
use mtg_engine::zones::Zone;
use mtg_engine::{apply_event, replay};
use mtg_protocol::rest::StatKey;
use mtg_stats::{Table, fold};

use crate::common::{Game, games};

/// What the engine's own state says about one seat.
#[derive(Debug, Default, Clone)]
struct Truth {
    lowest: i32,
    lost: i32,
    most: i32,
    damage: i32,
    idle: i32,
}

/// Replays `game` beside the engine and counts what its state says; the last turn's number comes with it.
fn truth_of(game: &Game) -> (Vec<Truth>, u32) {
    let mut state = replay(&game.setup, &[]).unwrap();
    let mut truth: Vec<Truth> = state
        .players()
        .iter()
        .map(|player| Truth {
            lowest: player.life(),
            ..Truth::default()
        })
        .collect();
    for event in &game.events {
        let creature = |id| {
            characteristics(&state, id)
                .is_some_and(|chars| chars.types.contains(CardType::Creature))
        };
        if let Event::ZoneChanged {
            object,
            from: Zone::Battlefield,
            to: Zone::Graveyard(_),
            ..
        }
        | Event::CreatureDied { object, .. } = event
            && creature(*object)
        {
            truth[controller_of(&state, *object).unwrap().index()].lost += 1;
        }
        if let Event::DamageDealt {
            source,
            target: mtg_engine::combat::DamageTarget::Player(player),
            amount,
            ..
        } = event
        {
            let dealer = controller_of(&state, *source);
            if let Some(dealer) = dealer.filter(|dealer| state.is_opponent(*dealer, *player)) {
                truth[dealer.index()].damage += i32::try_from(*amount).unwrap();
            }
        }
        if let Event::TurnBegan { active, .. } = event {
            for id in state.zone(Zone::Battlefield) {
                let land = characteristics(&state, *id)
                    .is_some_and(|chars| chars.types.contains(CardType::Land));
                let tapped = state
                    .object(*id)
                    .and_then(|object| object.permanent())
                    .is_some_and(PermanentState::tapped);
                if land && !tapped && controller_of(&state, *id) == Some(*active) {
                    truth[active.index()].idle += 1;
                }
            }
        }
        apply_event(&mut state, event).unwrap();
        for (seat, player) in truth.iter_mut().zip(state.players()) {
            if state.is_alive(player.id()) {
                seat.lowest = seat.lowest.min(player.life());
            }
        }
        if matches!(
            event,
            Event::ZoneChanged { .. }
                | Event::SpellResolved { .. }
                | Event::TokenCreated(_)
                | Event::Entered { .. }
        ) {
            let mut now = vec![0; truth.len()];
            for id in state.zone(Zone::Battlefield) {
                if characteristics(&state, *id)
                    .is_some_and(|chars| chars.types.contains(CardType::Creature))
                {
                    now[controller_of(&state, *id).unwrap().index()] += 1;
                }
            }
            for (seat, now) in truth.iter_mut().zip(now) {
                seat.most = seat.most.max(now);
            }
        }
    }
    (truth, state.turn().number())
}

#[test]
fn the_fold_sees_what_the_engine_sees() {
    let mut off: BTreeMap<&str, (i32, i32)> = BTreeMap::new();
    for game in games() {
        let (truth, turns) = truth_of(game);
        let facts = fold(&Table::from_setup(&game.setup).unwrap(), &game.events);
        assert_eq!(facts.turns, turns, "{}", game.seed);
        // Where a team shares its turn, its lands count for the seat that controls them; the engine names one player.
        let shared = matches!(
            &game.setup.house_rules.teams,
            Some(teams) if teams.mode == TeamMode::TwoHeadedGiant
        );
        for (seat, truth) in facts.seats.iter().zip(&truth) {
            if !shared {
                let sum = off.entry("idle").or_default();
                sum.0 += (seat.value(StatKey::LandsIdle) - truth.idle).abs();
                sum.1 += truth.idle;
            }
            assert_eq!(
                seat.value(StatKey::LowestLife),
                truth.lowest,
                "seed {}",
                game.seed
            );
            for (name, key, truth) in [
                ("lost", StatKey::CreaturesLost, truth.lost),
                ("most", StatKey::MostCreatures, truth.most),
                ("damage", StatKey::DamageToPlayers, truth.damage),
            ] {
                let sum = off.entry(name).or_default();
                sum.0 += (seat.value(key) - truth).abs();
                sum.1 += truth;
            }
        }
    }
    // Printed types and controllers stand in for the engine's layers, so a few may differ.
    for (name, (wrong, all)) in off {
        println!("{name}: {wrong} of {all} differ");
        assert!(
            all > 100 && wrong * 50 <= all,
            "{name}: {wrong} of {all} differ"
        );
    }
}
