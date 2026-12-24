//! Goal: a table on a bad network plays the very game a quiet one plays: while answers are lost on the way, arrive twice or long after their decision, and clients lose what they were sent, ask for it again, or connect anew once or twice at any moment, no answer counts twice, nobody misses an event and the log ends as the undisturbed game's.
#![allow(clippy::unwrap_used, clippy::expect_used)]

use crate::common;

use common::{Bot, Progress, game_id, reference, roomy, table_setup};
use mtg_engine::rng::GameRng;
use mtg_engine::{Event, replay};
use mtg_protocol::{ClientMessage, ErrorCode};
use mtg_server::{EventStore, GameHandle, MemoryStore, spawn_game_with};
use rstest::rstest;

/// What went wrong on the way, by kind.
#[derive(Debug, Default)]
struct Trouble {
    lost_answers: usize,
    doubled: usize,
    stale: usize,
    lost_messages: usize,
    joined_twice: usize,
}

/// The connection of `bot` fails or delays something now and then.
async fn trouble(
    bot: &mut Bot,
    old: &[ClientMessage],
    handle: &GameHandle,
    dice: &mut GameRng,
    seen: &mut Trouble,
) {
    // What the others did is queued first, so all of it is lost or none.
    handle.status().await.unwrap();
    match dice.below(40) {
        0 => {
            // Everything on its way to the client is lost; it notices and asks for the state.
            while bot.try_next().is_some() {}
            handle.send(bot.seat, ClientMessage::Resync).await.unwrap();
            seen.lost_messages += 1;
        }
        1 => {
            while bot.try_next().is_some() {}
            bot.rejoin(handle).await;
            bot.rejoin(handle).await;
            seen.joined_twice += 1;
        }
        2 | 3 => {
            if let Some(sent) = bot.sent.clone() {
                handle.send(bot.seat, *sent).await.unwrap();
                seen.doubled += 1;
            }
        }
        4 if !old.is_empty() => {
            let late = old[dice.index(old.len())].clone();
            handle.send(bot.seat, late).await.unwrap();
            seen.stale += 1;
        }
        _ => {}
    }
}

/// The log with the mulligans in a fixed order: the seats decide on them side by side, whoever is quicker first.
fn told(log: &[Event]) -> (Vec<String>, &[Event]) {
    let ended = |event: &Event| matches!(event, Event::MulliganPhaseEnded);
    let (mulligans, game) = log.split_at(log.iter().position(ended).unwrap());
    let mut mulligans: Vec<String> = mulligans.iter().map(|e| format!("{e:?}")).collect();
    mulligans.sort();
    (mulligans, game)
}

#[rstest]
#[tokio::test]
async fn a_table_on_a_bad_network_plays_the_game_of_a_quiet_one(
    #[values(2, 4)] players: usize,
    #[values(5, 6, 7)] seed: u64,
) {
    let id = game_id(1);
    let setup = table_setup(players, seed);
    let store = MemoryStore::new();
    let handle = spawn_game_with(id, setup.clone(), store.clone(), roomy()).unwrap();
    let mut dice = GameRng::substream(seed, 99);
    let mut seen = Trouble::default();
    let mut bots = Vec::new();
    for seat in 0..players {
        let mut bot = Bot::join(&handle, seat, seed).await;
        bot.steady = true;
        bots.push(bot);
    }
    for bot in &bots {
        handle.send(bot.seat, ClientMessage::Ready).await.unwrap();
    }
    let mut old: Vec<Vec<ClientMessage>> = vec![Vec::new(); players];
    let mut over = None;
    while over.is_none() {
        // Every reply to what was sent so far is queued once this returns.
        handle.status().await.unwrap();
        for (bot, old) in bots.iter_mut().zip(&mut old) {
            trouble(bot, old, &handle, &mut dice, &mut seen).await;
            handle.status().await.unwrap();
            while let Some(message) = bot.try_next() {
                let decisions = bot.decisions;
                let arrives = dice.below(12) != 0;
                if let Progress::Over(result) = bot.handle(&handle, message, arrives).await {
                    over = Some(result);
                }
                if bot.decisions > decisions {
                    old.extend(bot.sent.as_deref().cloned());
                    if !arrives {
                        // The answer never left; the client connects again and is asked again.
                        seen.lost_answers += 1;
                        bot.rejoin(&handle).await;
                        break;
                    }
                }
            }
        }
    }
    let straight = reference(players, seed);
    let log = store.load(id).await.unwrap();
    assert_eq!(told(&log), told(&straight.events), "{seen:?}");
    assert_eq!(over, Some(straight.result));
    assert_eq!(
        replay(&setup, &log).unwrap().state_hash(),
        straight.final_hash
    );
    let refused = bots.iter().flat_map(|bot| &bot.errors);
    for (code, message) in refused {
        assert!(*code == ErrorCode::StaleDecision, "{code:?}: {message}");
    }
    assert!(
        seen.lost_answers > 5 && seen.doubled > 5 && seen.stale > 2 && seen.joined_twice > 2,
        "{seen:?}"
    );
}
