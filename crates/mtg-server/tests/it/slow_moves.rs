//! Goal: every move that stores events logs its stages under `mtg_server::moves`, and a move whose save stalls past
//! `SLOW_MOVE` is also logged as a warning that names its game and puts the stall in the append stage.
#![allow(clippy::unwrap_used, clippy::expect_used)]

use crate::common::{self, FlakyStore, capture_logs, game_id, passive, roomy, start_table};

use std::time::Duration;

use mtg_protocol::ClientMessage;
use mtg_server::{SLOW_MOVE, spawn_game_with};

/// The captured lines of the moves target that name `game`.
fn move_lines(game: &str) -> Vec<String> {
    let logs = capture_logs();
    let text = String::from_utf8_lossy(&logs.lock().unwrap()).into_owned();
    text.lines()
        .filter(|line| line.contains("mtg_server::moves") && line.contains(game))
        .map(str::to_owned)
        .collect()
}

#[tokio::test(start_paused = true)]
async fn a_stalled_save_is_logged_as_a_slow_move() {
    let _logs = capture_logs();
    let id = game_id(0x0051_05e5);
    let game = id.to_string();
    let store = FlakyStore::new();
    let handle = spawn_game_with(id, common::table_setup(2, 1), store.clone(), roomy()).unwrap();
    let (mut clients, _) = start_table(&handle, 2).await;
    let opening = move_lines(&game);
    assert!(
        opening
            .iter()
            .any(|line| line.contains("DEBUG") && line.contains("engine_us=")),
        "the opening logs its stages: {opening:#?}"
    );
    assert!(
        !opening.iter().any(|line| line.contains("slow move")),
        "{opening:#?}"
    );

    let stall = SLOW_MOVE + Duration::from_millis(50);
    store.stall(stall);
    for _ in 0..10 {
        let waiting = handle.status().await.unwrap().waiting_on.unwrap().index();
        let (decision, asked) = clients[waiting].decision().await;
        let answer = ClientMessage::Answer {
            decision,
            answer: passive(&asked),
        };
        clients[waiting].say(&handle, answer).await;
        handle.status().await.unwrap();
        if move_lines(&game)
            .iter()
            .any(|line| line.contains("slow move"))
        {
            break;
        }
    }
    let slow: Vec<String> = move_lines(&game)
        .into_iter()
        .filter(|line| line.contains("slow move"))
        .collect();
    assert_eq!(slow.len(), 1, "one stalled save, one warning: {slow:#?}");
    let line = &slow[0];
    assert!(line.contains("WARN"), "{line}");
    let ms = stall.as_millis();
    for field in [
        format!("total_ms={ms} "),
        format!("append_ms={ms} "),
        "engine_ms=0 ".to_owned(),
    ] {
        assert!(line.contains(&field), "{field} in {line}");
    }
}
