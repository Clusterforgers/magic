//! Goal: in Two-Headed Giant the server asks the holder's teammate beside the holder wherever the windows ask that teammate (CR 805.5): both are sent a priority decision and listed as deciding, the table view names both as holding priority, the teammate's pass leaves the holder's decision (its id too) as it was and asks the teammate nothing more, and the holder's pass then goes through. Each game plays a fixed seed.
#![allow(clippy::unwrap_used, clippy::expect_used)]

use std::time::Duration;

use crate::common::{self, Client, windowed};
use mtg_core::house::HouseRules;
use mtg_core::ids::PlayerId;
use mtg_core::teams::{TeamMode, Teams};
use mtg_engine::decision::PriorityAction;
use mtg_engine::{Answer, Decision, DecisionKind};
use mtg_protocol::{ClientMessage, DecisionId, ServerMessage};
use mtg_server::config::ServerConfig;
use mtg_server::demo;
use mtg_server::registry::{GameOptions, Registry, SeatRequest};
use rstest::rstest;

const PASS: Answer = Answer::Priority(PriorityAction::Pass);

/// What one seat holds: its open decision and the seats the last table it saw names as holding priority.
#[derive(Default, Clone)]
struct Seat {
    open: Option<(DecisionId, Decision)>,
    holders: Vec<PlayerId>,
    deciding: Vec<PlayerId>,
    refused: bool,
}

fn read(client: &mut Client, seat: &mut Seat) {
    for message in client.drain_all() {
        match message {
            ServerMessage::Decision { id, decision, .. } => seat.open = Some((id, decision)),
            ServerMessage::Events(batch) => {
                seat.holders = batch.table.priority.map_or_else(Vec::new, |p| {
                    std::iter::once(p.holder).chain(p.team).collect()
                });
            }
            ServerMessage::Deciding { seats } => {
                seat.deciding = seats.iter().map(|d| d.seat).collect();
            }
            ServerMessage::Error { .. } => seat.refused = true,
            _ => {}
        }
    }
}

#[rstest]
#[case(1)]
#[case(2)]
#[tokio::test(start_paused = true)]
async fn the_teammate_is_asked_beside_the_holder_and_passes_for_themself(#[case] seed: u64) {
    let registry = Registry::new(&ServerConfig {
        game: windowed(),
        bot_delay: Duration::from_millis(50),
        fixed_seed: Some(seed),
        ..ServerConfig::default()
    });
    let table = Teams::even(TeamMode::TwoHeadedGiant, 2, 2);
    let requests: Vec<SeatRequest> = (0..4)
        .map(|n| SeatRequest {
            name: format!("Player {n}"),
            deck: &demo::all()[n % demo::all().len()],
        })
        .collect();
    let options = GameOptions {
        house_rules: HouseRules {
            teams: Some(table.clone()),
            ..HouseRules::default()
        },
        ..GameOptions::default()
    };
    let created = registry
        .create_with(&requests, options, None)
        .await
        .unwrap();
    let handle = registry.handle(created.id).unwrap();
    let (mut clients, _) = common::start_table(&handle, 4).await;
    let mut seats = vec![Seat::default(); 4];
    let mate = |seat: usize| {
        (0..4)
            .find(|other| {
                *other != seat
                    && table.team_of(PlayerId::from_index(*other))
                        == table.team_of(PlayerId::from_index(seat))
            })
            .unwrap()
    };
    let priority = |seat: &Seat| {
        seat.open
            .as_ref()
            .filter(|(_, d)| matches!(d.kind, DecisionKind::Priority(_)))
            .map(|(id, _)| *id)
    };
    for _ in 0..400 {
        let holder = handle.status().await.unwrap().waiting_on.unwrap().index();
        for (client, seat) in clients.iter_mut().zip(seats.iter_mut()) {
            read(client, seat);
        }
        let side = mate(holder);
        if let (Some(held), Some(beside)) = (priority(&seats[holder]), priority(&seats[side])) {
            let both = [PlayerId::from_index(holder), PlayerId::from_index(side)];
            assert!(
                both.iter()
                    .all(|seat| seats[holder].deciding.contains(seat))
            );
            assert!(both.iter().all(|seat| seats[holder].holders.contains(seat)));
            // The teammate passes: nobody is sent a new decision and the holder's stays open.
            clients[side]
                .say(
                    &handle,
                    ClientMessage::Answer {
                        decision: beside,
                        answer: PASS,
                    },
                )
                .await;
            handle.status().await.unwrap();
            seats[holder].open = None;
            seats[side].open = None;
            read(&mut clients[holder], &mut seats[holder]);
            read(&mut clients[side], &mut seats[side]);
            assert!(!seats[side].refused);
            assert!(seats[holder].open.is_none() && seats[side].open.is_none());
            assert_eq!(seats[holder].deciding, [PlayerId::from_index(holder)]);
            assert_eq!(seats[holder].holders, [PlayerId::from_index(holder)]);
            // The holder's first decision is still the one to answer.
            clients[holder]
                .say(
                    &handle,
                    ClientMessage::Answer {
                        decision: held,
                        answer: PASS,
                    },
                )
                .await;
            handle.status().await.unwrap();
            read(&mut clients[holder], &mut seats[holder]);
            assert!(!seats[holder].refused);
            return;
        }
        let Some((id, decision)) = seats[holder].open.take() else {
            continue;
        };
        clients[holder]
            .say(
                &handle,
                ClientMessage::Answer {
                    decision: id,
                    answer: common::passive(&decision),
                },
            )
            .await;
        handle.status().await.unwrap();
    }
    panic!("no teammate was asked beside the holder");
}
