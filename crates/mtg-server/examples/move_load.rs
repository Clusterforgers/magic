//! Load test of a move: seeded four-seat Commander games of random bots play side by side on a scratch database of the
//! local Postgres, and the actor's stages of every move (`mtg_server::moves`: the engine, the views, the event append,
//! the records and the announcement) are printed with the clients' serialisation of what they were sent
//! (`docs/performance.md`, Profile).
//!
//! `cargo run --profile profiling -p mtg-server --example move_load` with `GAMES` (default 4), `MOVES` (answers per
//! game, default 300), `SEATS` (default 4), `WORKERS` (runtime threads, default 4), `KEEP_MS` (how long a thread of
//! the pool lives idle, default tokio's 10,000; 0 moves as after a pause that long), `AHEAD` (0 words no card before a
//! move needs it), `LOOK_MS` (how long a seat looks at its opening hand, default 0), `TIMED` (1 counts the choice
//! times), `WATCH` (spectators of each game, default 0), `SIDES` (how many sides they spread over, default all seats),
//! `TURN` (after how many batches each moves to the next side, default 0: never) and `DATABASE_URL` (default the local
//! docker database; a scratch database `move_load_<pid>` is made beside it and dropped at the end).
#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::print_stdout,
    clippy::cast_possible_truncation,
    clippy::cast_sign_loss,
    clippy::cast_precision_loss
)]

use std::collections::HashMap;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex, OnceLock};
use std::time::{Duration, Instant};

use mtg_core::ids::PlayerId;
use mtg_protocol::{ClientMessage, ServerMessage, WatchSide};
use mtg_server::bots::safe_answer;
use mtg_server::choice_times::ChoiceCounts;
use mtg_server::{GameConfig, GameHandle, GameId, Pace, PgEventStore, Watcher, spawn_game_with};
use mtg_testkit::RandomBot;
use sqlx::postgres::PgPoolOptions;
use sqlx::{Connection, Executor, PgConnection};
use tokio::sync::watch;
use tracing::field::{Field, Visit};
use tracing_subscriber::layer::SubscriberExt;
use tracing_subscriber::util::SubscriberInitExt;

/// The stages of one move, in microseconds, by field name.
type Move = HashMap<&'static str, u64>;

/// Every move the actors logged.
static MOVES: OnceLock<Mutex<Vec<Move>>> = OnceLock::new();

/// Keeps the fields of each `move` event of the moves target.
struct Moves;

struct Fields(Move);

impl Visit for Fields {
    fn record_u64(&mut self, field: &Field, value: u64) {
        self.0.insert(field.name(), value);
    }

    fn record_debug(&mut self, _: &Field, _: &dyn std::fmt::Debug) {}
}

impl<S: tracing::Subscriber> tracing_subscriber::Layer<S> for Moves {
    fn on_event(&self, event: &tracing::Event<'_>, _: tracing_subscriber::layer::Context<'_, S>) {
        let meta = event.metadata();
        if meta.target() == "mtg_server::moves" && *meta.level() == tracing::Level::DEBUG {
            let mut fields = Fields(Move::new());
            event.record(&mut fields);
            MOVES
                .get_or_init(Mutex::default)
                .lock()
                .unwrap()
                .push(fields.0);
        }
    }
}

/// What the clients spent serialising the messages they were sent, as the socket task does for each one.
#[derive(Default)]
struct Wire {
    nanos: AtomicUsize,
    bytes: AtomicUsize,
    messages: AtomicUsize,
}

fn env(name: &str, default: u64) -> u64 {
    std::env::var(name)
        .ok()
        .and_then(|v| v.parse().ok())
        .unwrap_or(default)
}

fn main() {
    tracing_subscriber::registry()
        .with(
            tracing_subscriber::filter::Targets::new()
                .with_target("mtg_server::moves", tracing::Level::DEBUG),
        )
        .with(Moves)
        .init();
    let workers = usize::try_from(env("WORKERS", 4)).unwrap();
    tokio::runtime::Builder::new_multi_thread()
        .worker_threads(workers)
        .thread_keep_alive(Duration::from_millis(env("KEEP_MS", 10_000)))
        .enable_all()
        .build()
        .unwrap()
        .block_on(run());
}

async fn run() {
    let games = env("GAMES", 4);
    let moves = usize::try_from(env("MOVES", 300)).unwrap();
    let seats = usize::try_from(env("SEATS", 4)).unwrap();
    let url = std::env::var("DATABASE_URL")
        .unwrap_or_else(|_| "postgres://magic:magic@localhost:5432/magic".to_owned());
    let scratch = format!("move_load_{}", std::process::id());
    let mut admin = PgConnection::connect(&url).await.unwrap();
    admin
        .execute(sqlx::AssertSqlSafe(format!("CREATE DATABASE {scratch}")))
        .await
        .unwrap();
    let base = url.rsplit_once('/').map_or(url.as_str(), |(base, _)| base);
    let pool = PgPoolOptions::new()
        .max_connections(16)
        .connect(&format!("{base}/{scratch}"))
        .await
        .unwrap();
    mtg_server::migrate(&pool).await.unwrap();

    let config = GameConfig {
        seat_queue: 8192,
        command_queue: 64,
        pace: Pace {
            auto_pass: true,
            ..Pace::MANUAL
        },
        words_ahead: env("AHEAD", 1) == 1,
        gif_key: None,
    };
    let timed = env("TIMED", 0) == 1;
    let counts = ChoiceCounts::default();
    let wire = Arc::new(Wire::default());
    let shown = Arc::new(Mutex::new(Vec::new()));
    let started = Instant::now();
    let mut tables = Vec::new();
    for seed in 0..games {
        let setup = mtg_testkit::commander_fuzz_setup(seats, seed).unwrap();
        let id = GameId(uuid::Uuid::from_u128(u128::from(seed) + 1));
        let store = PgEventStore::new(pool.clone());
        let handle = spawn_game_with(id, setup, store, config).unwrap();
        if timed {
            handle.time_choices(counts.clone()).await;
        }
        let answered = Arc::new(AtomicUsize::new(0));
        let (stop, stopped) = watch::channel(false);
        let stop = Arc::new(stop);
        for seat in 0..seats {
            let table = Table {
                handle: handle.clone(),
                answered: Arc::clone(&answered),
                stop: Arc::clone(&stop),
                stopped: stopped.clone(),
                wire: Arc::clone(&wire),
            };
            let client = play(table, seat, seed, moves);
            tables.push(tokio::spawn(client));
        }
        let sides = usize::try_from(env("SIDES", seats as u64)).unwrap().max(1);
        for n in 0..usize::try_from(env("WATCH", 0)).unwrap() {
            tokio::spawn(look_on(
                handle.clone(),
                n % sides,
                sides,
                Arc::clone(&shown),
            ));
        }
    }
    for table in tables {
        table.await.unwrap();
    }
    let secs = started.elapsed().as_secs_f64();
    pool.close().await;
    admin
        .execute(sqlx::AssertSqlSafe(format!(
            "DROP DATABASE {scratch} WITH (FORCE)"
        )))
        .await
        .unwrap();
    report(&wire, secs);
    let mut shown = std::mem::take(&mut *shown.lock().unwrap());
    if !shown.is_empty() {
        shown.sort_unstable();
        let at = |part: usize| shown[(shown.len() * part / 100).min(shown.len() - 1)];
        println!(
            "{} views of a new side; p50 {:?}, p95 {:?}, slowest {:?}",
            shown.len(),
            at(50),
            at(95),
            at(100)
        );
    }
}

/// One spectator, from `side` of the first `sides` seats: it reads and serialises what it is sent and notes how long a
/// new side takes from the wish to the snapshot.
async fn look_on(
    handle: GameHandle,
    mut side: usize,
    sides: usize,
    shown: Arc<Mutex<Vec<Duration>>>,
) {
    let at = |side: usize| WatchSide::Player(PlayerId::from_index(side));
    let (id, mut inbox) = loop {
        match handle.watch_as(Watcher::default(), Some(at(side))).await {
            Ok(watch) => break watch,
            Err(_) => tokio::time::sleep(Duration::from_millis(5)).await,
        }
    };
    let (turn, mut batches) = (env("TURN", 0), 0);
    let mut asked = None;
    while let Some(message) = inbox.recv().await {
        let read = serde_json::to_string(&message).unwrap();
        std::hint::black_box(read);
        match message {
            ServerMessage::Snapshot { .. } => {
                if let Some(since) = asked.take() {
                    let since: Instant = since;
                    shown.lock().unwrap().push(since.elapsed());
                }
            }
            ServerMessage::Events(_) => batches += 1,
            _ => {}
        }
        if turn > 0 && batches >= turn && asked.is_none() {
            batches = 0;
            side = (side + 1) % sides;
            asked = Some(Instant::now());
            if handle.watch_from(id, at(side)).await.is_err() {
                break;
            }
        }
    }
}

/// What the seats of one table share: the game, the answers given, the stop once they reach the limit, and the wire.
struct Table {
    handle: GameHandle,
    answered: Arc<AtomicUsize>,
    stop: Arc<watch::Sender<bool>>,
    stopped: watch::Receiver<bool>,
    wire: Arc<Wire>,
}

/// One seat: joins, readies and answers its decisions with a random bot (the least answer after a refusal) until the
/// game ends or its table gave `moves` answers.
async fn play(mut table: Table, seat: usize, seed: u64, moves: usize) {
    let me = PlayerId::from_index(seat);
    let handle = table.handle.clone();
    let mut bot = RandomBot::new(seed, seat as u64);
    let mut inbox = handle.join(me).await.unwrap();
    handle.send(me, ClientMessage::Ready).await.unwrap();
    let mut last = None;
    loop {
        let message = tokio::select! {
            message = inbox.recv() => message,
            _ = table.stopped.changed() => None,
        };
        let Some(message) = message else {
            break;
        };
        let begun = Instant::now();
        let text = serde_json::to_string(&message).unwrap();
        let wire = &table.wire;
        wire.nanos
            .fetch_add(begun.elapsed().as_nanos() as usize, Ordering::Relaxed);
        wire.bytes.fetch_add(text.len(), Ordering::Relaxed);
        wire.messages.fetch_add(1, Ordering::Relaxed);
        let answer = match message {
            ServerMessage::Decision { id, decision, .. } if decision.player == me => {
                if last.is_none() {
                    tokio::time::sleep(Duration::from_millis(env("LOOK_MS", 0))).await;
                }
                let answer = bot.choose(&decision);
                last = Some((id, decision));
                Some((id, answer))
            }
            ServerMessage::Error { .. } => last
                .as_ref()
                .map(|(id, decision)| (*id, safe_answer(decision))),
            ServerMessage::GameOver { .. } => break,
            _ => None,
        };
        if let Some((decision, answer)) = answer {
            if table.answered.fetch_add(1, Ordering::Relaxed) >= moves {
                break;
            }
            let message = ClientMessage::Answer { decision, answer };
            if handle.send(me, message).await.is_err() {
                break;
            }
        }
    }
    table.stop.send_replace(true);
    handle.leave(me).await;
}
/// Prints the mean and the 50th, 95th and 100th percentiles of each stage and its share of the moves' time.
fn report(wire: &Wire, secs: f64) {
    let moves = MOVES.get_or_init(Mutex::default).lock().unwrap();
    let total: u64 = moves.iter().map(|m| m["total_us"]).sum();
    println!(
        "{} moves in {secs:.1} s; load {}",
        moves.len(),
        std::fs::read_to_string("/proc/loadavg")
            .unwrap_or_default()
            .split_whitespace()
            .take(3)
            .collect::<Vec<_>>()
            .join(" ")
    );
    if moves.is_empty() {
        println!(
            "no move was logged; {} messages reached the clients",
            wire.messages.load(Ordering::Relaxed)
        );
        return;
    }
    for stage in [
        "total_us",
        "engine_us",
        "asking_us",
        "views_us",
        "append_us",
        "records_us",
        "announce_us",
        "events",
        "viewers",
    ] {
        let mut values: Vec<u64> = moves.iter().map(|m| m[stage]).collect();
        values.sort_unstable();
        let at = |q: f64| values[((values.len() as f64 - 1.0) * q).round() as usize];
        let sum: u64 = values.iter().sum();
        println!(
            "{stage:<12} mean {:>8.0} p50 {:>7} p95 {:>7} max {:>8} share {:>5.1}%",
            sum as f64 / values.len().max(1) as f64,
            at(0.5),
            at(0.95),
            at(1.0),
            sum as f64 * 100.0 / total.max(1) as f64
        );
    }
    let mut slowest: Vec<_> = moves.iter().collect();
    slowest.sort_by_key(|m| std::cmp::Reverse(m["total_us"]));
    for m in slowest.iter().take(5) {
        println!(
            "slow: {} us, engine {}, asking {}, views {}, append {}, {} events",
            m["total_us"],
            m["engine_us"],
            m["asking_us"],
            m["views_us"],
            m["append_us"],
            m["events"]
        );
    }
    let messages = wire.messages.load(Ordering::Relaxed).max(1);
    println!(
        "serialisation: {} messages, {:.0} us per move, {:.1} us and {} bytes per message",
        messages,
        wire.nanos.load(Ordering::Relaxed) as f64 / 1000.0 / moves.len().max(1) as f64,
        wire.nanos.load(Ordering::Relaxed) as f64 / 1000.0 / messages as f64,
        wire.bytes.load(Ordering::Relaxed) / messages
    );
}
