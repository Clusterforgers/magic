//! Goal: a game whose log is full takes no play until its players take one back or concede; a game that computes for long, wherever it hangs, holds up nobody else: its own table is told, bots whose join or answer is given up play on, a work past the limit is taken back with the log and the question as they were, a move that was already saved stands, an answer given again is timed once, whoever waits is answered, a game that hangs again and again is refused its moves until its threads are free, and other games and `/healthz` answer all the while.
#![allow(clippy::unwrap_used, clippy::expect_used)]

use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::time::{Duration, Instant};

use mtg_cards::CardDefinition;
use mtg_db::Device;
use mtg_engine::decision::{DecisionKind, PayChoice, PriorityAction};
use mtg_engine::format::{DeckError, FormatRules, MulliganRule, Normal};
use mtg_engine::player::LossReason;
use mtg_engine::{Answer, Event, GameSetup, GameState, replay};
use mtg_protocol::{ClientMessage, DecisionId, ErrorCode, ServerMessage, WorkStage};
use mtg_testkit::stopwatch::Stopwatch;

use mtg_server::bots::{BotLevel, BotPace, BotSeat, Thinkers, spawn_bot_seat};
use mtg_server::choice_times::ChoiceCounts;
use mtg_server::registry::Removal;
use mtg_server::{
    EventStore, GameConfig, GameHandle, GameId, GamePool, GameStatus, JoinError, MemoryStore, Pace,
    PoolHealth, Probe, ServerConfig, StoreError, WorkLimits, spawn_game_on,
};
use mtg_testkit::cards::{bear, forest};
use mtg_testkit::{Scenario, ready};
use rstest::rstest;
use tokio::sync::watch;

use crate::common::{
    Client, game_id, passive_until_priority, roomy, seat, start_table, table_setup, timed,
};
use crate::net;

/// The longest a brake holds a thread, so a failed test still ends.
const HELD_AT_MOST: Duration = Duration::from_secs(30);
/// What a move of another game and `/healthz` may take while one game hangs, which it does for as long as the test wants.
const BOUND: Duration = Duration::from_secs(2);

/// Stops the threads that pass it, once per press, until it is released.
#[derive(Debug, Clone, Default)]
struct Brake(Arc<Pressed>);

#[derive(Debug, Default)]
struct Pressed {
    presses: AtomicUsize,
    released: AtomicBool,
    panics: AtomicBool,
}

impl Brake {
    /// Stops the next `threads` threads.
    fn press(&self, threads: usize) {
        self.0.released.store(false, Ordering::SeqCst);
        self.0.presses.store(threads, Ordering::SeqCst);
    }

    /// Lets every thread go on.
    fn release(&self) {
        self.0.presses.store(0, Ordering::SeqCst);
        self.0.released.store(true, Ordering::SeqCst);
    }

    /// The next thread panics instead of waiting.
    fn blow(&self) {
        self.0.panics.store(true, Ordering::SeqCst);
    }

    /// Where a thread passes.
    fn pass(&self) {
        assert!(
            !self.0.panics.swap(false, Ordering::SeqCst),
            "injected panic"
        );
        let caught = self
            .0
            .presses
            .try_update(Ordering::SeqCst, Ordering::SeqCst, |left| {
                left.checked_sub(1)
            })
            .is_ok();
        let begun = Instant::now();
        while caught && !self.0.released.load(Ordering::SeqCst) && begun.elapsed() < HELD_AT_MOST {
            std::thread::sleep(Duration::from_millis(2));
        }
    }
}

/// Normal rules that pass the brake in their check for lost players, a part of every engine step, and in their name.
#[derive(Debug)]
struct Braked(Brake);

impl FormatRules for Braked {
    fn name(&self) -> &'static str {
        self.0.pass(); // a part of every whole view of the table
        Normal.name()
    }
    fn starting_life(&self) -> i32 {
        Normal.starting_life()
    }
    fn validate_deck(&self, deck: &[Arc<CardDefinition>]) -> Result<(), DeckError> {
        Normal.validate_deck(deck)
    }
    fn mulligan_rule(&self, player_count: usize) -> MulliganRule {
        Normal.mulligan_rule(player_count)
    }
    fn skips_first_draw(&self, player_count: usize) -> bool {
        Normal.skips_first_draw(player_count)
    }
    fn loss_condition(&self, _: &GameState, _: mtg_core::ids::PlayerId) -> Option<LossReason> {
        self.0.pass();
        None
    }
}

/// A store that presses the brake once a cut of the log is written, while `armed`.
#[derive(Debug, Clone, Default)]
struct BrakingStore {
    inner: MemoryStore,
    brake: Brake,
    armed: Arc<AtomicBool>,
}

impl EventStore for BrakingStore {
    async fn append(&self, game: GameId, from: u64, events: &[Event]) -> Result<(), StoreError> {
        self.inner.append(game, from, events).await
    }

    async fn load(&self, game: GameId) -> Result<Vec<Event>, StoreError> {
        self.inner.load(game).await
    }

    async fn rewind(&self, game: GameId, keep: u64, events: &[Event]) -> Result<(), StoreError> {
        self.inner.rewind(game, keep, events).await?;
        if self.armed.swap(false, Ordering::SeqCst) {
            self.brake.press(1);
        }
        Ok(())
    }
}

/// Where a game hangs.
#[derive(Debug, Clone, Copy)]
enum Place {
    /// Before the engine is asked.
    Thread,
    /// Inside a step of the engine.
    Engine,
    /// Inside the views of a table with a spell to take back.
    Views,
}

const SLOW: u128 = 1;
const QUICK: u128 = 2;

/// Quick limits, so a test needs no patience.
fn limits() -> WorkLimits {
    WorkLimits {
        threads: 2,
        spare: 8,
        notice: Duration::from_millis(100),
        limit: Duration::from_millis(600),
        lost_per_game: 2,
        events: usize::MAX,
        probe: None,
    }
}

/// A game that hangs where its brake is and one that never does, on one pool.
struct Two {
    brake: Brake,
    pool: GamePool,
    store: BrakingStore,
    setup: GameSetup,
    slow: GameHandle,
    clients: Vec<Client>,
    quick: GameHandle,
    others: Vec<Client>,
}

impl Two {
    async fn start(place: Place, seats: usize, config: GameConfig, limits: WorkLimits) -> Two {
        let brake = Brake::default();
        let mut setup = Scenario::new(seats)
            .hand(0, [bear()])
            .battlefield(0, [ready(forest()), ready(forest())])
            .setup()
            .unwrap();
        if !matches!(place, Place::Views) {
            setup = table_setup(seats, 7);
        }
        let mut limits = limits;
        match place {
            Place::Engine | Place::Views => setup.format = Arc::new(Braked(brake.clone())),
            Place::Thread => {
                let brake = brake.clone();
                limits.probe = Some(Probe::new(move |game| {
                    if game == game_id(SLOW) {
                        brake.pass();
                    }
                }));
            }
        }
        let pool = GamePool::new(limits);
        let store = BrakingStore {
            brake: brake.clone(),
            ..BrakingStore::default()
        };
        let slow =
            spawn_game_on(game_id(SLOW), setup.clone(), store.clone(), config, &pool).unwrap();
        let quick = spawn_game_on(
            game_id(QUICK),
            table_setup(2, 8),
            MemoryStore::default(),
            roomy(),
            &pool,
        )
        .unwrap();
        let (clients, _) = start_table(&slow, seats).await;
        let (others, _) = start_table(&quick, 2).await;
        Two {
            brake,
            pool,
            store,
            setup,
            slow,
            clients,
            quick,
            others,
        }
    }

    /// Plays the slow game to a seat's priority and returns the seat and its question.
    async fn asked(&mut self) -> (usize, DecisionId) {
        let (at, id, _) = passive_until_priority(&self.slow, &mut self.clients).await;
        for client in &mut self.clients {
            client.drain();
        }
        (at, id)
    }

    async fn pass(&self, at: usize, decision: DecisionId) {
        self.clients[at].say(&self.slow, pass(decision)).await;
    }

    async fn log(&self) -> Vec<Event> {
        self.store.load(game_id(SLOW)).await.unwrap()
    }

    /// Plays `moves` moves of the quick game; each stays within the bound.
    async fn others_play(&mut self, moves: usize) {
        for _ in 0..moves {
            let begun = Stopwatch::start();
            let (at, id, _) = passive_until_priority(&self.quick, &mut self.others).await;
            self.others[at].say(&self.quick, pass(id)).await;
            self.quick.status().await.unwrap();
            assert!(begun.awake() < BOUND, "{:?}", begun.awake());
        }
    }

    /// Waits until the slow game has saved `events` more events.
    async fn log_grows_by(&self, events: usize) {
        let before = self.log().await.len();
        timed(async {
            while self.log().await.len() < before + events {
                tokio::time::sleep(Duration::from_millis(5)).await;
            }
        })
        .await;
    }

    /// Waits until no thread of the pool is slow any more.
    async fn all_threads_back(&self) {
        let free = PoolHealth {
            threads: self.pool.health().threads,
            ..PoolHealth::default()
        };
        timed(async {
            while self.pool.health() != free {
                tokio::time::sleep(Duration::from_millis(5)).await;
            }
        })
        .await;
    }

    /// The slow game goes on: the seat's pass is taken, saved and replays to a state the engine agrees with.
    async fn goes_on(&mut self, at: usize, decision: DecisionId) {
        let before = self.log().await.len();
        self.pass(at, decision).await;
        self.slow.status().await.unwrap();
        self.asked().await;
        let log = self.log().await;
        assert!(log.len() > before);
        replay(&self.setup, &log).unwrap();
    }
}

fn pass(decision: DecisionId) -> ClientMessage {
    ClientMessage::Answer {
        decision,
        answer: Answer::Priority(PriorityAction::Pass),
    }
}

/// The stages a client heard of, in order.
fn stages(messages: &[ServerMessage]) -> Vec<WorkStage> {
    messages
        .iter()
        .filter_map(|message| match message {
            ServerMessage::Working { stage } => Some(*stage),
            _ => None,
        })
        .collect()
}

/// The refusals a client heard.
fn refusals(messages: &[ServerMessage]) -> Vec<(ErrorCode, String)> {
    messages
        .iter()
        .filter_map(|message| match message {
            ServerMessage::Error { code, message, .. } => Some((*code, message.clone())),
            _ => None,
        })
        .collect()
}

/// The questions a client was asked.
fn questions(messages: &[ServerMessage]) -> Vec<DecisionId> {
    messages
        .iter()
        .filter_map(|message| match message {
            ServerMessage::Decision { id, .. } => Some(*id),
            _ => None,
        })
        .collect()
}

#[rstest]
#[tokio::test]
async fn a_move_past_the_limit_is_taken_back_and_the_game_goes_on(
    #[values(Place::Thread, Place::Engine)] place: Place,
    #[values(2, 4)] seats: usize,
) {
    let mut two = Two::start(place, seats, roomy(), limits()).await;
    let (at, id) = two.asked().await;
    let (log, status) = (two.log().await, two.slow.status().await.unwrap());

    two.brake.press(1);
    two.pass(at, id).await;
    two.others_play(10).await;
    assert_eq!(two.slow.status().await.unwrap(), status);

    assert_eq!(two.log().await, log);
    for (n, client) in two.clients.iter_mut().enumerate() {
        let heard = client.drain();
        assert_eq!(stages(&heard), [WorkStage::Started, WorkStage::GaveUp]);
        let (refused, asked) = (refusals(&heard), questions(&heard));
        if n == at {
            assert_eq!(refused.len(), 1);
            assert_eq!(refused[0].0, ErrorCode::Unfinished);
            assert_eq!(asked, [id]);
        } else {
            assert_eq!((refused.len(), asked.len()), (0, 0));
        }
    }
    // The lost thread still hangs, and the game goes on beside it.
    assert_eq!(two.pool.health().lost, 1);
    two.goes_on(at, id).await;
    two.brake.release();
    two.all_threads_back().await;
    let log = two.log().await;
    replay(&two.setup, &log).unwrap();
}

#[rstest]
#[tokio::test]
async fn an_answer_that_was_given_up_is_timed_once_when_it_is_given_again(
    #[values(Place::Thread, Place::Engine)] place: Place,
) {
    let mut two = Two::start(place, 2, roomy(), limits()).await;
    let counts = ChoiceCounts::default();
    two.slow.time_choices(counts.clone()).await;
    let (at, id) = two.asked().await;
    let seat = two.clients[at].seat;
    two.slow.device(seat, Device::Phone).await;
    two.slow.status().await.unwrap();
    counts.take();

    two.brake.press(1);
    two.pass(at, id).await;
    two.slow.status().await.unwrap();
    two.brake.release();
    two.all_threads_back().await;
    assert!(counts.take().is_empty());

    two.pass(at, id).await;
    two.slow.status().await.unwrap();
    let tally = counts.take();
    let counted: Vec<_> = tally
        .choices
        .iter()
        .map(|(key, n)| (key.device, *n))
        .collect();
    assert_eq!(counted, [(Device::Phone, 1)]);
}

#[rstest]
#[tokio::test]
async fn a_move_that_ends_before_the_limit_counts(
    #[values(Place::Thread, Place::Engine)] place: Place,
) {
    let patient = WorkLimits {
        limit: HELD_AT_MOST,
        ..limits()
    };
    let mut two = Two::start(place, 2, roomy(), patient).await;
    let (at, id) = two.asked().await;
    let log = two.log().await;
    two.brake.press(1);
    two.pass(at, id).await;
    for client in &mut two.clients {
        client
            .until(|m| {
                matches!(
                    m,
                    ServerMessage::Working {
                        stage: WorkStage::Started
                    }
                )
                .then_some(())
            })
            .await;
    }
    two.brake.release();
    two.slow.status().await.unwrap();
    assert!(two.log().await.len() > log.len());
    for client in &mut two.clients {
        let heard = client.drain();
        assert_eq!(stages(&heard), [WorkStage::Done]);
        assert_eq!(refusals(&heard), []);
    }
    two.all_threads_back().await;
}

/// What is asked of a game that hangs.
#[derive(Debug, Clone, Copy)]
enum Asked {
    Preview,
    Join,
    Watch,
    Status,
    Chat,
}

#[rstest]
#[tokio::test]
async fn whoever_waits_for_a_hanging_game_is_answered(
    #[values(Asked::Preview, Asked::Join, Asked::Watch, Asked::Status, Asked::Chat)] asked: Asked,
) {
    let mut two = Two::start(Place::Thread, 2, roomy(), limits()).await;
    let (at, id) = two.asked().await;
    let status = two.slow.status().await.unwrap();
    two.brake.press(1);
    match asked {
        Asked::Preview => {
            let ask = ClientMessage::Preview {
                decision: id,
                answer: Answer::Priority(PriorityAction::Pass),
            };
            two.clients[at].say(&two.slow, ask).await;
            let forecast = two.clients[at]
                .until(|m| match m {
                    ServerMessage::Forecast { forecast, .. } => Some(forecast.is_some()),
                    _ => None,
                })
                .await;
            assert!(!forecast);
        }
        Asked::Join => {
            let refused = timed(two.slow.join(seat(at))).await.unwrap_err();
            assert_eq!(refused, JoinError::Busy);
        }
        Asked::Watch => {
            let refused = timed(two.slow.watch()).await.unwrap_err();
            assert_eq!(refused, JoinError::Busy);
        }
        // The last status the game published, which carries no hash.
        Asked::Status => {
            let known = GameStatus {
                state_hash: None,
                ..status
            };
            assert_eq!(timed(two.slow.status()).await.unwrap(), known);
        }
        Asked::Chat => {
            let line = ClientMessage::Chat {
                text: "hello".to_owned(),
                calls: vec![],
            };
            two.clients[at].say(&two.slow, line).await;
            let refused = two.clients[at]
                .until(|m| refusals(std::slice::from_ref(m)).pop())
                .await;
            assert_eq!(refused.0, ErrorCode::Unfinished);
        }
    }
    two.goes_on(at, id).await;
    two.brake.release();
    two.all_threads_back().await;
}

#[rstest]
#[tokio::test]
async fn a_game_that_hangs_again_and_again_is_refused_its_moves_until_a_thread_is_free(
    #[values(false, true)] concedes: bool,
) {
    let mut two = Two::start(Place::Engine, 2, roomy(), limits()).await;
    let (at, id) = two.asked().await;
    let log = two.log().await;
    two.brake.press(2);
    for _ in 0..2 {
        two.pass(at, id).await;
        two.slow.status().await.unwrap();
    }
    assert_eq!(two.pool.health().lost, 2);
    two.clients[at].drain();

    // Refused unheard: the table does not work on it.
    let begun = Stopwatch::start();
    two.pass(at, id).await;
    two.slow.status().await.unwrap();
    assert!(begun.awake() < limits().limit);
    let heard = two.clients[at].drain();
    assert_eq!(stages(&heard), []);
    assert_eq!(refusals(&heard)[0].0, ErrorCode::Unfinished);
    assert_eq!(questions(&heard), [id]);
    assert_eq!(two.log().await, log);
    two.others_play(3).await;

    if concedes {
        // Nobody is held at such a table.
        let concede = ClientMessage::Concede;
        two.clients[at].say(&two.slow, concede).await;
        two.clients[at]
            .until(|m| matches!(m, ServerMessage::GameOver { .. }).then_some(()))
            .await;
        two.brake.release();
    } else {
        two.brake.release();
        two.all_threads_back().await;
        two.goes_on(at, id).await;
    }
    two.all_threads_back().await;
}

#[rstest]
#[tokio::test]
async fn a_move_saved_before_the_hang_stands(#[values(2, 4)] seats: usize) {
    let mut two = Two::start(Place::Views, seats, roomy(), limits()).await;
    let (at, id, decision) = passive_until_priority(&two.slow, &mut two.clients).await;
    assert_eq!(at, 0);
    let before = two.log().await;
    let DecisionKind::Priority(options) = decision.kind else {
        panic!("no priority")
    };
    let cast = Answer::Priority(PriorityAction::CastSpell(options.castable[0]));
    let cast = ClientMessage::Answer {
        decision: id,
        answer: cast,
    };
    two.clients[0].say(&two.slow, cast).await;
    let (decision, _) = two.clients[0].decision().await;
    let pay = ClientMessage::Answer {
        decision,
        answer: Answer::PayMana(PayChoice::Auto),
    };
    two.clients[0].say(&two.slow, pay).await;
    two.clients[0].say(&two.slow, ClientMessage::TakeBack).await;
    two.slow.status().await.unwrap();
    for client in &mut two.clients {
        client.drain();
    }

    // The last vote cuts the log, and the table shown after it hangs.
    two.store.armed.store(true, Ordering::SeqCst);
    for client in &two.clients[1..] {
        let vote = ClientMessage::TakeBackVote { approve: true };
        client.say(&two.slow, vote).await;
    }
    two.others_play(3).await;
    two.slow.status().await.unwrap();
    assert_eq!(two.pool.health().lost, 1);
    let after = two.log().await;
    assert_eq!(after[..before.len()], before[..]);
    assert_eq!(after.len(), before.len() + 1, "the cut stands: {after:?}");
    let mut question = None;
    for client in &mut two.clients {
        let heard = client.drain();
        assert_eq!(stages(&heard), [WorkStage::Started, WorkStage::Done]);
        assert_eq!(refusals(&heard), []);
        let shown = heard
            .iter()
            .any(|m| matches!(m, ServerMessage::Snapshot { .. }));
        assert!(shown, "the table is shown again");
        question = question.or(questions(&heard).pop());
    }
    two.goes_on(0, question.unwrap()).await;
    let log = two.log().await;
    two.brake.release();
    two.all_threads_back().await;
    // Nothing of the lost work reaches the log later.
    assert_eq!(two.log().await, log);
}

/// Casts seat 0's creature in the slow game and pays for it.
async fn cast(two: &mut Two) {
    let (at, id, decision) = passive_until_priority(&two.slow, &mut two.clients).await;
    assert_eq!(at, 0);
    let DecisionKind::Priority(options) = decision.kind else {
        panic!("no priority")
    };
    let cast = ClientMessage::Answer {
        decision: id,
        answer: Answer::Priority(PriorityAction::CastSpell(options.castable[0])),
    };
    two.clients[0].say(&two.slow, cast).await;
    let (decision, _) = two.clients[0].decision().await;
    let pay = ClientMessage::Answer {
        decision,
        answer: Answer::PayMana(PayChoice::Auto),
    };
    two.clients[0].say(&two.slow, pay).await;
    two.slow.status().await.unwrap();
}

/// A game whose log is full takes no more plays and says so; its players take a play back and go on, or concede.
#[rstest]
#[tokio::test]
async fn a_game_that_is_full_is_taken_back_or_ended_by_its_players(
    #[values(2, 4)] seats: usize,
    #[values(false, true)] concedes: bool,
) {
    let mut measured = Two::start(Place::Views, seats, roomy(), limits()).await;
    measured.asked().await;
    let room = measured.log().await.len() + 3;
    let full = WorkLimits {
        events: room,
        ..limits()
    };
    let mut two = Two::start(Place::Views, seats, roomy(), full).await;
    cast(&mut two).await;
    let log = two.log().await;
    assert!(log.len() >= room, "the play that fills the log stands");

    let (at, id, _) = passive_until_priority(&two.slow, &mut two.clients).await;
    for _ in 0..3 {
        two.pass(at, id).await;
        two.slow.status().await.unwrap();
        let heard = two.clients[at].drain();
        let refused = refusals(&heard);
        assert_eq!(refused.len(), 1);
        assert_eq!(refused[0].0, ErrorCode::Unfinished);
        assert!(refused[0].1.contains("as large as"), "{refused:?}");
        assert!(questions(&heard).contains(&id), "it is asked again");
    }
    assert_eq!(two.log().await, log);
    assert!(two.quick.status().await.is_ok(), "the other game answers");

    if concedes {
        for client in &two.clients[1..] {
            client.say(&two.slow, ClientMessage::Concede).await;
        }
        two.clients[0]
            .until(|m| matches!(m, ServerMessage::GameOver { .. }).then_some(()))
            .await;
        return;
    }
    two.clients[0].say(&two.slow, ClientMessage::TakeBack).await;
    for client in &two.clients[1..] {
        let vote = ClientMessage::TakeBackVote { approve: true };
        client.say(&two.slow, vote).await;
    }
    two.slow.status().await.unwrap();
    assert!(two.log().await.len() < room);
    let (at, id) = two.asked().await;
    two.goes_on(at, id).await;
}

#[rstest]
#[tokio::test]
async fn a_move_that_panics_is_taken_back(
    #[values(Place::Thread, Place::Engine)] place: Place,
    #[values(2, 4)] seats: usize,
) {
    let mut two = Two::start(place, seats, roomy(), limits()).await;
    let (at, id) = two.asked().await;
    let log = two.log().await;
    two.brake.blow();
    two.pass(at, id).await;
    two.slow.status().await.unwrap();
    assert_eq!(two.log().await, log);
    let heard = two.clients[at].drain();
    assert_eq!(refusals(&heard)[0].0, ErrorCode::Unfinished);
    assert_eq!(questions(&heard), [id]);
    two.goes_on(at, id).await;
    two.all_threads_back().await;
}

#[rstest]
#[tokio::test]
async fn bots_play_on_after_a_join_or_a_move_of_theirs_was_given_up(
    #[values(BotLevel::Easy, BotLevel::Normal)] level: BotLevel,
    #[values(true, false)] joining: bool,
) {
    let mut two = Two::start(Place::Engine, 2, roomy(), limits()).await;
    two.asked().await;
    let (_alive, removed) = watch::channel(Removal::Dropped);
    let pace = BotPace {
        delay: Duration::ZERO,
        thinkers: Thinkers::new(2),
    };
    if joining {
        two.brake.press(1);
    }
    for n in 0..2 {
        let bot = BotSeat {
            seat: seat(n),
            level,
        };
        spawn_bot_seat(two.slow.clone(), bot, 5, pace.clone(), removed.clone());
    }
    if !joining {
        two.log_grows_by(10).await;
        two.brake.press(1);
    }
    timed(async {
        while two.pool.health().lost == 0 {
            tokio::time::sleep(Duration::from_millis(5)).await;
        }
    })
    .await;
    // They play on beside the thread that still hangs, and neither gives the game up over it.
    two.log_grows_by(20).await;
    assert_eq!(two.pool.health().lost, 1);
    assert_eq!(two.slow.status().await.unwrap().result, None);
    two.brake.release();
}

#[rstest]
#[tokio::test]
async fn a_clock_does_not_run_for_the_time_the_table_lost() {
    let clock = Duration::from_mins(5);
    let config = GameConfig {
        pace: Pace {
            response: Some(clock),
            think: Some(clock),
            active: Some(clock),
            ..Pace::MANUAL
        },
        ..roomy()
    };
    let slow = WorkLimits {
        limit: Duration::from_secs(2),
        ..limits()
    };
    let mut two = Two::start(Place::Engine, 2, config, slow).await;
    let (at, id) = two.asked().await;
    let begun = Instant::now();
    two.brake.press(1);
    two.pass(at, id).await;
    let left = two.clients[at]
        .until(|m| match m {
            ServerMessage::Decision { deadline_ms, .. } => Some(*deadline_ms),
            _ => None,
        })
        .await
        .unwrap();
    assert!(begun.elapsed() >= Duration::from_secs(2));
    let left = Duration::from_millis(left);
    assert!(
        left <= clock && left + Duration::from_secs(1) > clock,
        "{left:?}"
    );
    two.brake.release();
    two.all_threads_back().await;
}

#[rstest]
#[case::spare_threads(8, 200, "ok (1 slow, 0 given up)")]
#[case::no_thread_left(0, 503, "stuck: ")]
#[tokio::test]
async fn healthz_tells_a_stuck_game_from_a_stuck_process(
    #[case] spare: usize,
    #[case] status: u16,
    #[case] says: &str,
) {
    let brake = Brake::default();
    let on_thread = brake.clone();
    let work = WorkLimits {
        threads: 1,
        spare,
        limit: HELD_AT_MOST,
        probe: Some(Probe::new(move |_| on_thread.pass())),
        ..limits()
    };
    let server = net::TestServer::start(ServerConfig {
        work,
        ..net::bot_config()
    })
    .await;
    let mut games = Vec::new();
    for _ in 0..2 {
        let (id, _) = net::create_game(server.addr, net::two_seats()).await;
        let game = server.registry.handle(id.parse().unwrap()).unwrap();
        // Its own start is over, so the brake meets the work asked for below.
        game.status().await.unwrap();
        games.push(game);
    }
    let healthz = async || {
        let begun = Stopwatch::start();
        let reply = Box::pin(net::get(server.addr, "/healthz")).await;
        assert!(begun.awake() < BOUND, "{:?}", begun.awake());
        (reply.status, reply.text())
    };
    assert_eq!(healthz().await, (200, "ok".to_owned()));

    brake.press(1);
    let slow = games[0].clone();
    let hangs = tokio::spawn(async move { slow.status().await });
    let told = timed(async {
        loop {
            let told = healthz().await;
            if told.1 != "ok" {
                return told;
            }
            tokio::time::sleep(Duration::from_millis(10)).await;
        }
    })
    .await;
    assert_eq!(told.0, status);
    assert!(told.1.starts_with(says), "{told:?}");
    if status == 200 {
        tokio::time::timeout(BOUND, games[1].status())
            .await
            .unwrap()
            .unwrap();
    }

    brake.release();
    timed(hangs).await.unwrap().unwrap();
    timed(games[1].status()).await.unwrap();
    timed(async {
        while healthz().await != (200, "ok".to_owned()) {
            tokio::time::sleep(Duration::from_millis(10)).await;
        }
    })
    .await;
}
