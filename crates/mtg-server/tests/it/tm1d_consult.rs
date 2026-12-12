//! Goal: during the opening hands of a table whose teams share their turns a seat's advice on a teammate's keep or mulligan (CR 805.3a) reaches the seats of that team only, with the adviser and the teammate named, and answers nothing; advice to an opponent, or at a table whose teams take their own turns, is refused to the adviser alone.
#![allow(clippy::unwrap_used, clippy::expect_used)]

use std::time::Duration;

use crate::common::{self, Client, windowed};
use mtg_core::house::HouseRules;
use mtg_core::ids::PlayerId;
use mtg_core::teams::{TeamMode, Teams};
use mtg_engine::tm1d_consult::OpeningAdvice;
use mtg_protocol::{ClientMessage, ErrorCode, ServerMessage};
use mtg_server::GameHandle;
use mtg_server::config::ServerConfig;
use mtg_server::demo;
use mtg_server::registry::{GameOptions, Registry, SeatRequest};
use rstest::rstest;

/// A four-seat table of `mode`, teams of seats 0 and 1 and of seats 2 and 3, started and at its opening hands.
async fn table(mode: TeamMode) -> (Registry, GameHandle, Vec<Client>) {
    let registry = Registry::new(&ServerConfig {
        game: windowed(),
        bot_delay: Duration::from_millis(50),
        fixed_seed: Some(3),
        ..ServerConfig::default()
    });
    let requests: Vec<SeatRequest> = (0..4)
        .map(|n| SeatRequest {
            name: format!("Player {n}"),
            deck: &demo::all()[n % demo::all().len()],
        })
        .collect();
    let options = GameOptions {
        house_rules: HouseRules {
            teams: Some(Teams {
                mode,
                seats: vec![0, 0, 1, 1],
            }),
            ..HouseRules::default()
        },
        ..GameOptions::default()
    };
    let created = registry
        .create_with(&requests, options, None)
        .await
        .unwrap();
    let handle = registry.handle(created.id).unwrap();
    let (clients, _) = common::start_table(&handle, 4).await;
    (registry, handle, clients)
}

/// One piece of advice heard: adviser, teammate advised, advice.
type Heard = (usize, usize, OpeningAdvice);

/// What each client was told since the last call: the advice it heard and whether it was refused.
fn heard(clients: &mut [Client]) -> Vec<(Vec<Heard>, bool)> {
    clients
        .iter_mut()
        .map(|client| {
            let mut advice = Vec::new();
            let mut refused = false;
            for message in client.drain_all() {
                match message {
                    ServerMessage::Consulted {
                        from,
                        to,
                        advice: a,
                    } => {
                        advice.push((from.index(), to.index(), a));
                    }
                    ServerMessage::Error {
                        code: ErrorCode::IllegalAnswer,
                        ..
                    } => refused = true,
                    _ => {}
                }
            }
            (advice, refused)
        })
        .collect()
}

async fn consult(handle: &GameHandle, client: &Client, to: usize, advice: OpeningAdvice) {
    client
        .say(
            handle,
            ClientMessage::Consult {
                to: PlayerId::from_index(to),
                advice,
            },
        )
        .await;
    handle.status().await.unwrap();
}

#[rstest]
#[case::giant(TeamMode::TwoHeadedGiant)]
#[case::shared(TeamMode::SharedTurns)]
#[tokio::test(start_paused = true)]
async fn advice_reaches_the_team_only(#[case] mode: TeamMode) {
    let (_registry, handle, mut clients) = table(mode).await;
    heard(&mut clients);
    let status = handle.status().await.unwrap();
    let before = status.events;
    // The starting team declares first (CR 805.3a): its seats consult now, the other team's later.
    let lead = status.waiting_on.unwrap().index();
    let ([a, b], [c, d]) = if lead < 2 {
        ([0, 1], [2, 3])
    } else {
        ([2, 3], [0, 1])
    };
    consult(&handle, &clients[a], b, OpeningAdvice::Mulligan).await;
    let told = heard(&mut clients);
    let note = vec![(a, b, OpeningAdvice::Mulligan)];
    assert_eq!(told[a], (note.clone(), false));
    assert_eq!(told[b], (note, false));
    assert_eq!(told[c], (vec![], false));
    assert_eq!(told[d], (vec![], false));
    // Advice answers nothing: the game has not moved.
    assert_eq!(handle.status().await.unwrap().events, before);

    consult(&handle, &clients[a], c, OpeningAdvice::Keep).await;
    let told = heard(&mut clients);
    assert_eq!(told[a], (vec![], true));
    assert!(
        (0..4)
            .filter(|seat| *seat != a)
            .all(|seat| told[seat] == (vec![], false))
    );

    // The waiting team may not consult before its turn to declare.
    consult(&handle, &clients[c], d, OpeningAdvice::Keep).await;
    let told = heard(&mut clients);
    assert_eq!(told[c], (vec![], true));
}

#[tokio::test(start_paused = true)]
async fn teams_that_take_their_own_turns_do_not_consult() {
    let (_registry, handle, mut clients) = table(TeamMode::Teams).await;
    heard(&mut clients);
    consult(&handle, &clients[0], 2, OpeningAdvice::Keep).await;
    let told = heard(&mut clients);
    assert_eq!(told[0], (vec![], true));
    assert!(told[1..].iter().all(|seat| *seat == (vec![], false)));
}
