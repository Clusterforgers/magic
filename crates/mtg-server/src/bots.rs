//! Bot seats: a server-side driver that plays a seat of a game the way a client would, through its `GameHandle`.

use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::time::Duration;

use mtg_core::halt::{self, Halt};
use mtg_core::ids::PlayerId;
use mtg_engine::decision::{Answer, DecisionKind, PayChoice, PriorityAction};
use mtg_engine::turn::Step;
use mtg_engine::{Decision, Engine, Event};
use mtg_protocol::{
    ClientMessage, DecisionId, ErrorCode, EventView, FullControlMode, SeatList, ServerMessage,
    StopSide, TableView,
};
use mtg_testkit::brain::windows::before_its_turn;
use mtg_testkit::brain::{self, Level, SeatBrain};
use serde::{Deserialize, Serialize};
use tokio::sync::{Semaphore, watch};
use tokio::task::JoinHandle;
use tokio::time::{Instant, sleep, sleep_until};

use crate::dwell::{Dwell, Waits};
use crate::handle::{GameHandle, JoinError};
use crate::registry::Removal;

mod tries;

pub use tries::{MOST_TRIES, tries};

/// How long a bot waits after the table last showed something before it plays, so the people there can follow.
pub const BOT_DELAY: Duration = Duration::from_millis(800);

/// Between which waits a bot with `delay` lets something go ([`lets_go`]): there is nothing to follow in it. With
/// [`BOT_DELAY`] it is what a seat that cannot act waits ([`Dwell::DEFAULT`]), drawn the same way, so the pace of a bot
/// that passes tells neither that it holds an answer nor that it holds none.
fn letting_go(delay: Duration) -> Dwell {
    let ms = |span: Duration| u64::try_from(span.as_millis()).unwrap_or(u64::MAX);
    Dwell::between(ms(delay * 5 / 16), ms(delay * 7 / 8))
}

/// Whether `decision` is one that may be let go: a window at priority, an attack or a block.
const fn may_let_go(decision: &Decision) -> bool {
    matches!(
        decision.kind,
        DecisionKind::Priority(_)
            | DecisionKind::DeclareAttackers(_)
            | DecisionKind::DeclareBlockers(_)
    )
}

/// Whether `events` show the table something to follow: more than passes, steps and the course of a resolution, whose
/// object has been seen on the stack. A source tapped for mana shows nothing either: what the mana is for follows. An
/// event this list does not know shows something.
fn shows(events: &[EventView]) -> bool {
    let for_mana = events
        .iter()
        .any(|event| matches!(event, EventView::Public(Event::ManaAbilityActivated { .. })));
    !events.iter().all(|event| {
        matches!(
            event,
            EventView::Public(Event::PermanentTapped { .. }) if for_mana
        ) || matches!(
            event,
            EventView::Public(
                Event::PriorityPassed { .. }
                    | Event::PriorityGranted { .. }
                    | Event::StepBegan { .. }
                    | Event::NothingToDo { .. }
                    | Event::ManaAbilityActivated { .. }
                    | Event::ManaAdded { .. }
                    | Event::ManaPoolEmptied { .. }
                    | Event::CombatEnded
                    | Event::ResolutionBegan { .. }
                    | Event::StepDone { .. }
            )
        )
    })
}

/// Whether `answer` plays nothing: a pass, no attack, no block.
fn lets_go(answer: &Answer) -> bool {
    match answer {
        Answer::Priority(PriorityAction::Pass) => true,
        Answer::DeclareAttackers(attacks) => attacks.is_empty(),
        Answer::DeclareBlockers(blocks) => blocks.is_empty(),
        _ => false,
    }
}

/// Whether `answer` belongs to a play the table has not seen: mana made by hand for it, or its payment called off.
const fn begins_a_play(answer: &Answer) -> bool {
    matches!(
        answer,
        Answer::Priority(PriorityAction::ActivateMana(_)) | Answer::PayMana(PayChoice::Cancel)
    )
}

/// Whether the last answer to `held` belongs to a play the table has not seen.
fn has_begun(held: Option<&Waiting>) -> bool {
    held.and_then(|held| held.sent.last())
        .is_some_and(begins_a_play)
}

/// How many answers a bot gives in one turn before it only passes: a loop of free plays cannot hold a turn.
pub const TURN_ANSWERS: u32 = 120;

/// How long a bot thinks about one decision at most before it plays the safe answer ([`safe_answer`]).
pub const THINK_DEADLINE: Duration = Duration::from_secs(5);

/// How long a bot waits before it joins its seat again after its connection was dropped.
const REJOIN_AFTER: Duration = Duration::from_secs(1);

/// The least share of its budget a searching bot thinks with, however busy the server is.
const LEAST_SHARE: f64 = 0.2;

/// The share of its budget a searching bot thinks with while `queued` other bots wait for a thinking slot: all of it
/// on a quiet server, less the longer the queue, never under [`LEAST_SHARE`].
pub fn share_for(queued: usize) -> f64 {
    let queued = f64::from(u32::try_from(queued).unwrap_or(u32::MAX));
    (1.0 / (1.0 + queued)).max(LEAST_SHARE)
}

/// The server's slots for thinking bots: at most `capacity` bots search at once across the server and one at a time
/// per game ([`Thinkers::for_game`]), each on a blocking thread and never on the runtime's workers; a bot that finds
/// others waiting thinks with a smaller share of its budget ([`share_for`]). A slot is held until its thread ends, so a
/// search past its deadline still counts against the cap. Cheap to clone.
#[derive(Clone, Debug)]
pub struct Thinkers {
    permits: Arc<Semaphore>,
    queued: Arc<AtomicUsize>,
    /// The game's single search slot; `None` outside a game.
    table: Option<Arc<Semaphore>>,
}

impl Thinkers {
    /// Slots for `capacity` bots thinking at once (at least one).
    pub fn new(capacity: usize) -> Thinkers {
        Thinkers {
            permits: Arc::new(Semaphore::new(capacity.max(1))),
            queued: Arc::new(AtomicUsize::new(0)),
            table: None,
        }
    }

    /// The same server slots for the bots of one game, which search one at a time.
    #[must_use]
    pub fn for_game(&self) -> Thinkers {
        Thinkers {
            table: Some(Arc::new(Semaphore::new(1))),
            ..self.clone()
        }
    }

    /// The slots a server of this machine gives: half its cores, at least one, so requests, sockets and the database
    /// keep the other half.
    pub fn for_machine() -> usize {
        std::thread::available_parallelism()
            .map_or(1, |cores| cores.get() / 2)
            .max(1)
    }

    /// Runs `work` on a blocking thread once a slot of the server and one of the game are free, handing it the share
    /// of its budget to think with; `None` if the thread failed.
    pub async fn think<T: Send + 'static>(
        &self,
        work: impl FnOnce(f64) -> T + Send + 'static,
    ) -> Option<T> {
        let (table, permit) = {
            // Counts this bot as waiting until it holds a slot, also when the wait is cancelled (a think deadline).
            let _waiting = Queued::on(&self.queued);
            let table = match &self.table {
                Some(table) => Some(Arc::clone(table).acquire_owned().await.ok()?),
                None => None,
            };
            (table, Arc::clone(&self.permits).acquire_owned().await)
        };
        let permit = permit.ok()?;
        let share = share_for(self.queued.load(Ordering::SeqCst));
        tokio::task::spawn_blocking(move || {
            let _held = (permit, table);
            work(share)
        })
        .await
        .ok()
    }
}

/// One bot counted as waiting for a slot while it lives.
struct Queued<'a>(&'a AtomicUsize);

impl<'a> Queued<'a> {
    /// Counts one more waiting bot in `queued`.
    fn on(queued: &'a AtomicUsize) -> Queued<'a> {
        queued.fetch_add(1, Ordering::SeqCst);
        Queued(queued)
    }
}

impl Drop for Queued<'_> {
    fn drop(&mut self) {
        self.0.fetch_sub(1, Ordering::SeqCst);
    }
}

/// How well a server bot plays: the `level` of a bot seat on the create form.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum BotLevel {
    /// Random legal answers, a land whenever it can play one.
    Easy,
    /// Heuristics with a shallow search of engine copies (`mtg_testkit::brain`).
    #[default]
    Normal,
    /// Heuristics with a deeper search that looks through the next turn's combat.
    Hard,
    /// Monte Carlo search over sampled hidden cards for casts, attacks, blocks and targets.
    #[serde(rename = "very_hard")]
    VeryHard,
}

impl BotLevel {
    /// The brain level that plays it.
    const fn brain(self) -> Level {
        match self {
            BotLevel::Easy => Level::Easy,
            BotLevel::Normal => Level::Normal,
            BotLevel::Hard => Level::Hard,
            BotLevel::VeryHard => Level::VeryHard,
        }
    }
}

/// A seat a server bot plays, and how well. Stored in the recipe as `{seat, level}`; a bare seat number, as older
/// recipes hold, reads as an Easy bot (how bots played then).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
pub struct BotSeat {
    /// The seat.
    pub seat: PlayerId,
    /// How well its bot plays.
    pub level: BotLevel,
}

/// A bot seat as stored: a bare seat number or a seat with its level.
#[derive(Deserialize)]
#[serde(untagged)]
enum StoredBot {
    Seat(PlayerId),
    Leveled { seat: PlayerId, level: BotLevel },
}

impl<'de> Deserialize<'de> for BotSeat {
    fn deserialize<D: serde::Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        Ok(match StoredBot::deserialize(deserializer)? {
            StoredBot::Seat(seat) => BotSeat {
                seat,
                level: BotLevel::Easy,
            },
            StoredBot::Leveled { seat, level } => BotSeat { seat, level },
        })
    }
}

/// What the bot of one seat decides with: the [`SeatBrain`] of its level, and a pass once it has answered
/// [`TURN_ANSWERS`] times in a turn. A brain that panics or thinks past its deadline is replaced by a fresh one and the
/// decision gets the table's safe answer ([`safe_answer`]), so a bot always answers.
pub struct BotBrain {
    /// The brain; out of its place only while it thinks on a blocking thread.
    brain: Option<Box<dyn SeatBrain>>,
    level: BotLevel,
    seed: u64,
    seat: PlayerId,
    deadline: Duration,
    /// How many brains were replaced, which varies the seed of the next.
    restarts: u64,
    turn: Option<u32>,
    answers: u32,
    /// How long it waits before it lets something go; drawn as [`letting_go`] says once it first does.
    pauses: Option<Waits>,
    /// The players whose whole deck list the table shows this seat.
    lists: Vec<PlayerId>,
    /// Whether it told the table to ask it at every priority; kept over a dropped connection, as the table keeps it.
    holds: bool,
}

impl std::fmt::Debug for BotBrain {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("BotBrain")
            .field("level", &self.level)
            .field("seat", &self.seat)
            .field("restarts", &self.restarts)
            .field("turn", &self.turn)
            .field("answers", &self.answers)
            .finish_non_exhaustive()
    }
}

/// Hands the campaign content's Satchel cues to the bot brains, once per process.
fn install_satchel_cues() {
    static ONCE: std::sync::Once = std::sync::Once::new();
    ONCE.call_once(|| {
        if let Ok(content) = mtg_campaign::content::content() {
            brain::satchel::install(content.satchel_cues());
        }
    });
}

impl BotBrain {
    /// The brain of `seat` at `level` in a game shuffled with `seed`: an Easy bot's random choices replay with the seed;
    /// a searching bot is also capped by its clock.
    pub fn new(seed: u64, seat: PlayerId, level: BotLevel) -> BotBrain {
        install_satchel_cues();
        BotBrain {
            brain: Some(brain::brain(level.brain(), seed, seat, true)),
            level,
            seed,
            seat,
            deadline: THINK_DEADLINE,
            restarts: 0,
            turn: None,
            answers: 0,
            pauses: None,
            lists: Vec::new(),
            holds: false,
        }
    }

    /// The same bot, which waits as `pauses` says before it lets something go.
    #[must_use]
    pub fn with_pauses(mut self, pauses: Dwell) -> BotBrain {
        self.pauses = Some(Waits::fresh(pauses));
        self
    }

    /// How long the bot waits this time before it lets something go, answering plays after `delay`.
    fn pause(&mut self, delay: Duration) -> Duration {
        self.pauses
            .get_or_insert_with(|| Waits::fresh(letting_go(delay)))
            .wait(self.seat)
    }

    /// The same bot deciding with `brain` until it fails, as a test plugs in a brain that hangs or panics.
    #[must_use]
    pub fn with_brain(mut self, brain: Box<dyn SeatBrain>) -> BotBrain {
        self.brain = Some(brain);
        self
    }

    /// The same bot with `deadline` for each decision instead of [`THINK_DEADLINE`].
    #[must_use]
    pub fn with_deadline(mut self, deadline: Duration) -> BotBrain {
        self.deadline = deadline;
        self
    }

    /// Whether the brain searches the table, so the bot fetches a copy of the engine before it answers.
    pub fn reads_table(&self) -> bool {
        self.level != BotLevel::Easy
    }

    /// What it tells the table as it begins or stops to wait for an answer to its own spell or ability, where a table asks
    /// no seat by itself.
    fn control(&mut self) -> Option<ClientMessage> {
        let wants = self
            .brain
            .as_ref()
            .is_some_and(|brain| brain.holds_priority());
        control(wants, &mut self.holds)
    }

    /// Notes whose whole deck list the table shows this seat.
    pub fn shows(&mut self, lists: &[SeatList]) {
        let whole = lists.iter().filter(|list| list.whole);
        self.lists = whole.map(|list| list.seat).collect();
    }

    /// Notes the turn the table is in, which starts a new count of answers when it changes.
    pub fn turn_is(&mut self, turn: u32) {
        if self.turn != Some(turn) {
            self.turn = Some(turn);
            self.answers = 0;
        }
    }

    /// The answer to `decision`, pending in `table` when the bot has it; a pass at priority once the turn has had its
    /// answers.
    pub fn answer(&mut self, decision: &Decision, table: Option<&Engine>) -> Answer {
        self.answers += 1;
        if matches!(decision.kind, DecisionKind::Priority(_)) && self.answers > TURN_ANSWERS {
            return Answer::Priority(PriorityAction::Pass);
        }
        match self.brain.as_mut() {
            Some(brain) => brain.choose(decision, table),
            None => safe_answer(decision),
        }
    }

    /// [`BotBrain::answer`] on a blocking thread in one of `thinkers`' slots, so a search never holds up the runtime
    /// and the server's searches stay capped. A brain that panics or is not done within the deadline (the wait for a
    /// slot included) is replaced and the decision gets [`safe_answer`].
    pub async fn think(
        &mut self,
        decision: Decision,
        table: Option<Box<Engine>>,
        thinkers: &Thinkers,
    ) -> Answer {
        let Some(brain) = self.brain.take() else {
            self.restart();
            return safe_answer(&decision);
        };
        let mut alone = BotBrain {
            brain: Some(brain),
            level: self.level,
            seed: self.seed,
            seat: self.seat,
            deadline: self.deadline,
            restarts: self.restarts,
            turn: self.turn,
            answers: self.answers,
            pauses: None,
            lists: self.lists.clone(),
            holds: self.holds,
        };
        let asked_at = std::time::Instant::now();
        let asked = decision.clone();
        // Raised when the wait is given up, so a search past its deadline stops instead of burning its slot.
        let cancel = Arc::new(AtomicBool::new(false));
        let stop = brain::clock::Stop::at(asked_at + self.deadline).or_cancel(Arc::clone(&cancel));
        let given_up = Arc::clone(&cancel);
        let thinking = thinkers.think(move |share| {
            if let Some(brain) = alone.brain.as_mut() {
                brain.set_budget(share);
                brain.set_asked(asked_at);
                brain.set_lists(&alone.lists);
            }
            // A step of the engine that runs on after the wait ends too, so the slot comes back.
            let answer = halt::until(Halt::when(given_up), || {
                brain::clock::stopping(stop, || alone.answer(&asked, table.as_deref()))
            });
            (alone, answer)
        });
        let thought = tokio::time::timeout(self.deadline, thinking).await;
        cancel.store(true, Ordering::Relaxed);
        match thought {
            Ok(Some((alone, answer))) => {
                self.brain = alone.brain;
                self.answers = alone.answers;
                answer
            }
            Ok(None) => {
                tracing::warn!(
                    seat = self.seat.index(),
                    "bot brain failed; it plays the safe answer"
                );
                self.restart();
                safe_answer(&decision)
            }
            Err(_) => {
                tracing::warn!(
                    seat = self.seat.index(),
                    deadline_ms = self.deadline.as_millis(),
                    "bot brain ran past its deadline; it plays the safe answer"
                );
                self.restart();
                safe_answer(&decision)
            }
        }
    }

    /// A fresh brain of the level in place of one that failed (a thread past its deadline is left to finish alone).
    fn restart(&mut self) {
        self.restarts += 1;
        let seed = self.seed ^ self.restarts.wrapping_mul(0x9E37_79B9_7F4A_7C15);
        self.brain = Some(brain::brain(self.level.brain(), seed, self.seat, true));
    }
}

/// The answer that decides least and that a seat may give, for a decision whose own answer was refused; none when
/// nothing can be given.
pub fn fallback(decision: &Decision) -> Option<Answer> {
    tries::seat_fallback(decision)
}

/// What a bot plays when its brain fails: the table's fallback, else a pass.
pub fn safe_answer(decision: &Decision) -> Answer {
    fallback(decision).unwrap_or(Answer::Priority(PriorityAction::Pass))
}

/// What the bot knows of the table's pace.
#[derive(Clone, Copy)]
struct Shown {
    /// When the table last showed something to follow.
    at: Instant,
    /// Whether the table stands where only the bot's stop asks it.
    quiet: bool,
}

impl Shown {
    /// A table the bot sees from now on.
    fn new() -> Self {
        Self {
            at: Instant::now(),
            quiet: false,
        }
    }

    /// Notes how `table` stands for `seat`, after something it `shows` or after passes and steps alone.
    fn stands(&mut self, table: &TableView, seat: PlayerId, shows: bool) {
        if shows {
            self.at = Instant::now();
        }
        self.quiet = at_a_quiet_end(table, seat);
    }
}

/// A decision the bot holds and when it answers it.
struct Waiting {
    id: DecisionId,
    decision: Decision,
    due: Instant,
    /// When an answer that plays something goes out.
    played_at: Instant,
    /// The earliest an answer that lets go goes out.
    let_go_at: Instant,
    /// The answers the bot sent for it so far, the brain's first.
    sent: Vec<Answer>,
    /// Whether the bot conceded after the table refused every answer it tried; the table's clock moves the seat on.
    conceded: bool,
    /// How often the table could not finish an answer to it.
    unfinished: u32,
    /// Whether it is asked at [`END_STEP_STOP`] with an empty stack: a pass there goes out at once, so the table keeps the
    /// pace it has without the stop and shows nothing of what the bot holds.
    quiet: bool,
}

impl Waiting {
    /// `decision`, answered `delay` after the table last showed something, so the next question of a play nobody
    /// has seen yet (its targets, its modes, its payment) is answered at once. An answer that lets go comes after `pause`
    /// and a play no sooner, unless the play has `begun` unseen ([`begins_a_play`]); at a quiet end step the bot thinks at
    /// once.
    fn new(
        id: DecisionId,
        decision: Decision,
        shown: Shown,
        delay: Duration,
        pause: Duration,
        begun: bool,
    ) -> Self {
        let quiet = shown.quiet && matches!(decision.kind, DecisionKind::Priority(_));
        let now = Instant::now();
        let followed = (shown.at + delay).max(now);
        let window = may_let_go(&decision);
        let due = if quiet {
            now
        } else if window && !begun {
            now + pause
        } else if window {
            followed.min(now + pause)
        } else {
            followed
        };
        Self {
            id,
            decision,
            due,
            played_at: followed.max(due),
            let_go_at: if window && !quiet { now + pause } else { due },
            sent: Vec::new(),
            conceded: false,
            unfinished: 0,
            quiet,
        }
    }

    /// Notes that the table could not finish an answer. Nothing says the answers are illegal, so once all were sent they
    /// may be given again, [`UNFINISHED_TRIES`] times at most.
    fn unfinished(&mut self) {
        self.unfinished += 1;
        let all_sent = tries(&self.decision)
            .iter()
            .all(|answer| self.sent.contains(answer));
        if all_sent && self.unfinished < UNFINISHED_TRIES {
            self.sent.clear();
        }
    }
}

/// Plays the seat of `bot` in `handle` at its level until the game ends or leaves the registry (`removed` changes or
/// closes): joins the seat (again whenever its connection is dropped), says it is ready (again whenever the lobby shows it is
/// not), and answers each decision after the pace's delay with [`BotBrain`], thinking in the pace's slots. A refused
/// answer (illegal, or one the engine fails on) is followed by the table's fallback answer and then the other legal
/// answers the decision offers ([`tries`]), and only when every one is refused does the bot
/// concede, so a bot never stalls a game, and never keeps alive a game the registry let go. A bot whose task dies
/// starts again with a fresh brain and joins its seat anew.
pub fn spawn_bot_seat(
    handle: GameHandle,
    bot: BotSeat,
    seed: u64,
    pace: BotPace,
    removed: watch::Receiver<Removal>,
) -> JoinHandle<()> {
    let brain = BotBrain::new(seed, bot.seat, bot.level);
    spawn_bot_seat_with(handle, bot, seed, brain, pace, removed)
}

/// [`spawn_bot_seat`] whose first brain is `brain`; a brain made after a restart is the level's own.
pub fn spawn_bot_seat_with(
    handle: GameHandle,
    bot: BotSeat,
    seed: u64,
    brain: BotBrain,
    pace: BotPace,
    mut removed: watch::Receiver<Removal>,
) -> JoinHandle<()> {
    tokio::spawn(async move {
        tokio::select! {
            () = supervise(handle, bot, seed, brain, pace) => {}
            // A change or a dropped sender both mean the game left the registry.
            _ = removed.changed() => {}
        }
    })
}

/// A task that stops when its owner does: a dropped handle alone would leave it running, so a bot taken from its seat
/// would sit down there again.
struct EndsWithOwner(JoinHandle<()>);

impl Drop for EndsWithOwner {
    fn drop(&mut self) {
        self.0.abort();
    }
}

/// Runs [`run_seat`] and starts it again, with a fresh brain, whenever its task dies.
async fn supervise(handle: GameHandle, bot: BotSeat, seed: u64, brain: BotBrain, pace: BotPace) {
    let mut brain = Some(brain);
    let mut restarts: u64 = 0;
    loop {
        let first = brain
            .take()
            .unwrap_or_else(|| BotBrain::new(seed ^ restarts, bot.seat, bot.level));
        let seat = run_seat(handle.clone(), bot.seat, first, pace.clone());
        let mut run = EndsWithOwner(tokio::spawn(seat));
        match (&mut run.0).await {
            Ok(()) => return,
            Err(died) => {
                restarts += 1;
                tracing::warn!(seat = bot.seat.index(), error = %died, restarts, "bot seat died; it joins again");
                sleep(REJOIN_AFTER).await;
            }
        }
    }
}

/// How long a bot leaves a table alone that could not finish its answer.
const AFTER_UNFINISHED: Duration = Duration::from_secs(5);
/// How many times a bot hears that of one decision before it gives its answers up for good and concedes.
const UNFINISHED_TRIES: u32 = 8;

/// The stop of every bot that reads the table: it is asked at the end steps of the others, where a mana ability or an
/// instant kept through a turn is used before its own mana untaps.
const END_STEP_STOP: ClientMessage = ClientMessage::SetStop {
    side: StopSide::Opponent,
    step: Step::End,
    on: true,
    keep: true,
};

/// The body of [`spawn_bot_seat`]: joins and plays until the game ends or closes.
async fn run_seat(handle: GameHandle, seat: PlayerId, mut brain: BotBrain, pace: BotPace) {
    loop {
        let mut inbox = match handle.join(seat).await {
            Ok(inbox) => inbox,
            // The table could not be shown in time; it still wants its bot.
            Err(JoinError::Busy) => {
                sleep(AFTER_UNFINISHED).await;
                continue;
            }
            Err(_) => return,
        };
        handle.mark_bot(seat).await;
        // In a lobby this readies the seat; in a running game the table refuses it, which changes nothing.
        if handle.send(seat, ClientMessage::Ready).await.is_err() {
            return;
        }
        // Easy looks for no play there.
        if brain.reads_table() && handle.send(seat, END_STEP_STOP).await.is_err() {
            return;
        }
        match play(&handle, seat, &mut brain, &mut inbox, &pace).await {
            Ended::Over => return,
            Ended::Dropped => sleep(REJOIN_AFTER).await,
        }
    }
}

/// [`spawn_bot_seat`] for each of `seats`, each until its [`BotLife`] is dropped.
pub(crate) fn spawn_bot_seats(
    handle: &GameHandle,
    seats: &[BotSeat],
    seed: u64,
    pace: &BotPace,
) -> Vec<BotLife> {
    let pace = BotPace {
        delay: pace.delay,
        thinkers: pace.thinkers.for_game(),
    };
    seats
        .iter()
        .map(|bot| {
            let (alive, removed) = watch::channel(Removal::Dropped);
            spawn_bot_seat(handle.clone(), *bot, seed, pace.clone(), removed);
            BotLife {
                seat: bot.seat,
                _alive: alive,
            }
        })
        .collect()
}

/// Keeps the bot of a seat playing; dropped, it stops, with its game or because the host took it from its seat.
pub(crate) struct BotLife {
    /// The seat the bot plays.
    pub(crate) seat: PlayerId,
    _alive: watch::Sender<Removal>,
}

/// How the server's bots answer: the wait before each answer and the slots they think in.
#[derive(Clone, Debug)]
pub struct BotPace {
    /// How long a bot waits after the table last showed something before it plays ([`BOT_DELAY`]).
    pub delay: Duration,
    /// The server's thinking slots.
    pub thinkers: Thinkers,
}

/// How a run of [`play`] ended.
enum Ended {
    /// The game ended or closed.
    Over,
    /// The seat's connection was dropped (a full queue); the bot joins again.
    Dropped,
}

/// Answers the decisions that arrive on `inbox` until the game ends or the connection drops.
async fn play(
    handle: &GameHandle,
    seat: PlayerId,
    brain: &mut BotBrain,
    inbox: &mut tokio::sync::mpsc::Receiver<ServerMessage>,
    pace: &BotPace,
) -> Ended {
    let mut waiting: Option<Waiting> = None;
    let mut shown = Shown::new();
    loop {
        let message = match &waiting {
            Some(held) => {
                tokio::select! {
                    biased;
                    message = inbox.recv() => message,
                    () = sleep_until(held.due) => {
                        let Some(held) = waiting.take() else { continue };
                        let Ok(answer) = reply(handle, seat, brain, &held, pace).await else {
                            return Ended::Over;
                        };
                        waiting = Some(Waiting { due: far_future(), sent: vec![answer], ..held });
                        continue;
                    }
                }
            }
            None => inbox.recv().await,
        };
        let Some(message) = message else {
            return Ended::Dropped;
        };
        match message {
            ServerMessage::Decision { id, decision, .. } if decision.player == seat => {
                // The table asks again after it gave a move up; what this seat tried stays tried.
                if waiting.as_ref().is_some_and(|held| held.id == id) {
                    continue;
                }
                let (pause, begun) = (brain.pause(pace.delay), has_begun(waiting.as_ref()));
                waiting = Some(Waiting::new(id, decision, shown, pace.delay, pause, begun));
            }
            ServerMessage::DeckPictures { decks, .. } => brain.shows(&decks),
            // Asked ahead of its turn, and the round ended before that came.
            ServerMessage::Withdrawn { decision, .. } => {
                waiting.take_if(|held| held.id == decision);
            }
            ServerMessage::Events(batch) => {
                brain.turn_is(batch.table.turn.number);
                shown.stands(&batch.table, seat, shows(&batch.events));
            }
            ServerMessage::Snapshot { state, .. } => {
                brain.turn_is(state.table.turn.number);
                shown.stands(&state.table, seat, true);
            }
            // A friendly table: a bot agrees to every take-back at once.
            ServerMessage::TakeBackAsked { waiting, .. } if waiting.contains(&seat) => {
                let vote = ClientMessage::TakeBackVote { approve: true };
                if handle.send(seat, vote).await.is_err() {
                    return Ended::Over;
                }
            }
            // A bot's passes are never asked about; one asked all the same agrees.
            ServerMessage::GoBackAsked { waiting, .. } if waiting.contains(&seat) => {
                let vote = ClientMessage::GoBackVote { approve: true };
                if handle.send(seat, vote).await.is_err() {
                    return Ended::Over;
                }
            }
            // A change of teams takes every Ready back; the bot says it again so the lobby can still start.
            ServerMessage::Lobby { seats, .. }
                if seats.iter().any(|lobby| lobby.seat == seat && !lobby.ready) =>
            {
                if handle.send(seat, ClientMessage::Ready).await.is_err() {
                    return Ended::Over;
                }
            }
            // An answer refused as illegal, or one the engine failed on or could not finish: the next safer answer.
            ServerMessage::Error {
                code:
                    code @ (ErrorCode::IllegalAnswer | ErrorCode::Internal | ErrorCode::Unfinished),
                message,
                ..
            } => {
                let Some(mut held) = waiting.take() else {
                    continue;
                };
                tracing::warn!(
                    seat = seat.index(),
                    kind = held.decision.kind.name(),
                    ?code,
                    error = %message,
                    refused = ?held.sent.last(),
                    "bot answer was refused; it tries the next one"
                );
                if code == ErrorCode::Unfinished {
                    sleep(AFTER_UNFINISHED).await;
                    if message == crate::table::FULL {
                        // The people decide how a full game ends, so the bot asks again for as long as they think.
                        held.sent.clear();
                    } else {
                        held.unfinished();
                    }
                }
                if next_try(handle, seat, &mut held).await.is_none() {
                    return Ended::Over;
                }
                waiting = Some(held);
            }
            ServerMessage::GameOver { .. } | ServerMessage::EndedByAdmin { .. } => {
                return Ended::Over;
            }
            _ => {}
        }
    }
}

/// What the bot tells the table as it begins or stops to hold priority over its own spells and abilities: `holds` is what
/// it told last.
fn control(wants: bool, holds: &mut bool) -> Option<ClientMessage> {
    (std::mem::replace(holds, wants) != wants).then_some(ClientMessage::FullControl {
        mode: if wants {
            FullControlMode::Held
        } else {
            FullControlMode::Off
        },
    })
}

/// The brain's answer to `held`. At a quiet end step it passes unthought unless the seat's own turn is next, and a play
/// there waits as long as one elsewhere.
async fn answer_to(
    handle: &GameHandle,
    brain: &mut BotBrain,
    held: &Waiting,
    pace: &BotPace,
) -> Answer {
    let pass = Answer::Priority(PriorityAction::Pass);
    let table = if brain.reads_table() {
        handle.table(held.decision.player).await.ok().flatten()
    } else {
        None
    };
    let next = |table: &Engine| before_its_turn(table.state(), &held.decision);
    if held.quiet && !table.as_deref().is_some_and(next) {
        return pass;
    }
    let thought = brain.think(held.decision.clone(), table, &pace.thinkers);
    let answer = thought.await;
    if held.quiet && answer != pass {
        sleep(pace.delay).await;
    } else if lets_go(&answer) {
        sleep_until(held.let_go_at).await;
    } else {
        sleep_until(held.played_at).await;
    }
    answer
}

/// Whether `table` stands at the end step of another seat than `seat` with nothing on the stack.
fn at_a_quiet_end(table: &TableView, seat: PlayerId) -> bool {
    table.turn.step == Step::End && table.turn.active != seat && table.stack.count == 0
}

/// Sends what follows a refused answer to `held`: the next of its [`tries`] not sent yet, and a concession once every
/// one was refused. `None` when the game is gone.
async fn next_try(handle: &GameHandle, seat: PlayerId, held: &mut Waiting) -> Option<()> {
    if held.conceded {
        return Some(());
    }
    let next = tries(&held.decision)
        .into_iter()
        .find(|answer| !held.sent.contains(answer));
    if let Some(answer) = next {
        send_answer(handle, seat, held.id, answer.clone())
            .await
            .ok()?;
        held.sent.push(answer);
        return Some(());
    }
    tracing::warn!(
        seat = seat.index(),
        kind = held.decision.kind.name(),
        tried = held.sent.len(),
        "bot answers were refused; it concedes"
    );
    held.conceded = true;
    handle.send(seat, ClientMessage::Concede).await.ok()?;
    Some(())
}

/// Sends the brain's answer to `held` and gives it back.
async fn reply(
    handle: &GameHandle,
    seat: PlayerId,
    brain: &mut BotBrain,
    held: &Waiting,
    pace: &BotPace,
) -> Result<Answer, crate::handle::GameClosed> {
    let answer = answer_to(handle, brain, held, pace).await;
    // Before the answer, or the table passes for the bot over its own spell.
    if let Some(mode) = brain.control() {
        handle.send(seat, mode).await?;
    }
    send_answer(handle, seat, held.id, answer.clone()).await?;
    Ok(answer)
}

/// Sends `answer` to decision `id` for `seat`.
async fn send_answer(
    handle: &GameHandle,
    seat: PlayerId,
    id: DecisionId,
    answer: Answer,
) -> Result<(), crate::handle::GameClosed> {
    handle
        .send(
            seat,
            ClientMessage::Answer {
                decision: id,
                answer,
            },
        )
        .await
}

/// A time that never comes: an answered decision waits only for the table's reply.
fn far_future() -> Instant {
    Instant::now() + Duration::from_secs(60 * 60 * 24 * 365)
}

#[cfg(test)]
mod tests {
    //! Goal: an Easy bot plays a land whenever it can, and every bot after [`TURN_ANSWERS`] answers in one turn only passes until the turn changes, so a loop of free plays cannot hold the table; only a searching bot fetches the table, a stored bot seat reads back with its level (a bare seat as Easy), the thinking slots cap the bots searching at once (half the cores, one per game) and shrink their budgets while others wait, a search past its deadline is stopped and gives its slot back, and every level's clock ends well before the think deadline; a bot lets go after a wait drawn as that of a seat that cannot act is, and the mana it makes by hand for a play adds no wait to it; a bot brain reads the content's Satchel cues and is told the deck lists the table shows whole.
    #![allow(clippy::unwrap_used)]
    use mtg_core::ids::ObjectId;
    use mtg_engine::decision::PriorityOptions;
    use rstest::rstest;

    use super::*;

    const SEAT: PlayerId = PlayerId(1);

    fn priority(lands: Vec<ObjectId>, castable: Vec<ObjectId>) -> Decision {
        Decision {
            player: SEAT,
            kind: DecisionKind::Priority(Box::new(PriorityOptions {
                playable_lands: lands,
                castable,
                mana_abilities: Vec::new(),
                abilities: Vec::new(),
                suspendable: Vec::new(),
                foretellable: Vec::new(),
                plottable: Vec::new(),
                r120_discardable: Vec::new(),
                companion: false,
                turnable: Vec::new(),
                unlockable: Vec::new(),
                endable: Vec::new(),
                r114_payable: Vec::new(),
                ignorable: Vec::new(),
                faces: Vec::new(),
                unplayable: Vec::new(),
                inactive: Vec::new(),
                undo_mana: Vec::new(),
                can_act: true,
                can_pass: true,
            })),
        }
    }

    #[rstest]
    #[case::a_land_alone(vec![ObjectId(4)], vec![])]
    #[case::a_land_and_a_spell(vec![ObjectId(4), ObjectId(5)], vec![ObjectId(6)])]
    fn a_land_comes_first(#[case] lands: Vec<ObjectId>, #[case] castable: Vec<ObjectId>) {
        let mut brain = BotBrain::new(7, SEAT, BotLevel::Easy);
        let answer = brain.answer(&priority(lands, castable), None);
        assert_eq!(
            answer,
            Answer::Priority(PriorityAction::PlayLand(ObjectId(4)))
        );
    }

    #[rstest]
    fn it_only_passes_once_a_turn_has_had_its_answers(#[values(1, 2, 3)] seed: u64) {
        let mut brain = BotBrain::new(seed, SEAT, BotLevel::Easy);
        brain.turn_is(3);
        let busy = priority(vec![ObjectId(4)], vec![ObjectId(6)]);
        for _ in 0..TURN_ANSWERS {
            brain.answer(&busy, None);
        }
        assert_eq!(
            brain.answer(&busy, None),
            Answer::Priority(PriorityAction::Pass)
        );
        brain.turn_is(3);
        assert_eq!(
            brain.answer(&busy, None),
            Answer::Priority(PriorityAction::Pass)
        );
        brain.turn_is(4);
        assert_eq!(
            brain.answer(&busy, None),
            Answer::Priority(PriorityAction::PlayLand(ObjectId(4)))
        );
    }

    #[rstest]
    #[case::a_pass(Answer::Priority(PriorityAction::Pass), true)]
    #[case::no_attack(Answer::DeclareAttackers(Vec::new()), true)]
    #[case::no_block(Answer::DeclareBlockers(Vec::new()), true)]
    #[case::a_land(Answer::Priority(PriorityAction::PlayLand(ObjectId(4))), false)]
    #[case::a_choice(Answer::YesNo(mtg_engine::choose::YesNoChoice(false)), false)]
    fn a_bot_hurries_only_an_answer_that_plays_nothing(#[case] answer: Answer, #[case] soon: bool) {
        assert_eq!(lets_go(&answer), soon);
    }

    #[rstest]
    #[case::mana_by_hand(
        Answer::Priority(PriorityAction::ActivateMana(mtg_engine::mana::ManaSource { object: ObjectId(4), ability: 0 })),
        true
    )]
    #[case::a_payment_called_off(Answer::PayMana(PayChoice::Cancel), true)]
    #[case::a_payment(Answer::PayMana(PayChoice::Auto), false)]
    #[case::a_land(Answer::Priority(PriorityAction::PlayLand(ObjectId(4))), false)]
    #[case::a_pass(Answer::Priority(PriorityAction::Pass), false)]
    fn mana_and_a_called_off_payment_belong_to_a_play_to_come(
        #[case] answer: Answer,
        #[case] begins: bool,
    ) {
        assert_eq!(begins_a_play(&answer), begins);
    }

    #[rstest]
    #[case::a_question_right_after_something(bottom(), 0, false, [800, 800, 800])]
    #[case::a_question_a_while_after(bottom(), 500, false, [300, 300, 300])]
    #[case::the_next_question_of_a_play_nobody_saw(bottom(), 2000, false, [0, 0, 0])]
    #[case::a_window_right_after_something(priority(vec![], vec![]), 0, false, [300, 800, 300])]
    #[case::a_window_a_while_after(priority(vec![], vec![]), 400, false, [300, 400, 300])]
    #[case::a_window_long_after(priority(vec![], vec![]), 2000, false, [300, 300, 300])]
    #[case::mana_made_right_after_something(priority(vec![], vec![]), 0, true, [300, 800, 300])]
    #[case::the_next_step_of_a_play_begun_with_mana(priority(vec![], vec![]), 900, true, [0, 0, 300])]
    #[tokio::test(start_paused = true)]
    async fn a_bot_waits_from_what_the_table_showed_last(
        #[case] decision: Decision,
        #[case] ago: u64,
        #[case] begun: bool,
        #[case] waits: [u64; 3],
    ) {
        let shown = Shown::new();
        tokio::time::advance(Duration::from_millis(ago)).await;
        let pause = Duration::from_millis(300);
        let held = Waiting::new(DecisionId(1), decision, shown, BOT_DELAY, pause, begun);
        let after = |at: Instant| at.duration_since(Instant::now());
        // When it thinks, when a play goes out and when a pass does.
        let found = [held.due, held.played_at, held.let_go_at].map(after);
        assert_eq!(found, waits.map(Duration::from_millis));
    }

    #[rstest]
    #[case::nothing(vec![], false)]
    #[case::passes_and_steps(
        vec![Event::PriorityPassed { player: SEAT }, Event::StepBegan { step: Step::End }],
        false
    )]
    #[case::the_end_of_a_combat(vec![Event::CombatEnded, Event::StepBegan { step: Step::Main2 }], false)]
    #[case::a_loss_of_life_among_passes(
        vec![Event::PriorityPassed { player: SEAT }, Event::LifeLost { player: SEAT, amount: 2 }],
        true
    )]
    #[case::a_land_tapped_for_mana(vec![tapped(), for_mana()], false)]
    #[case::a_permanent_tapped_for_something_else(vec![tapped()], true)]
    #[case::mana_that_costs_life(
        vec![tapped(), for_mana(), Event::LifeLost { player: SEAT, amount: 1 }],
        true
    )]
    fn passes_steps_and_mana_show_nothing_to_follow(
        #[case] events: Vec<Event>,
        #[case] follow: bool,
    ) {
        let told: Vec<_> = events.into_iter().map(EventView::Public).collect();
        assert_eq!(shows(&told), follow);
    }

    fn tapped() -> Event {
        Event::PermanentTapped {
            object: ObjectId(4),
        }
    }

    fn for_mana() -> Event {
        Event::ManaAbilityActivated {
            player: SEAT,
            source: mtg_engine::object::ObjectRef {
                id: ObjectId(4),
                counter: 0,
            },
            tapped: true,
            r113_spent_from: vec![],
            r114_made: Default::default(),
        }
    }

    fn bottom() -> Decision {
        Decision {
            player: SEAT,
            kind: DecisionKind::BottomCards(mtg_engine::decision::BottomOptions {
                hand: vec![ObjectId(4)],
                count: 1,
            }),
        }
    }

    #[tokio::test(start_paused = true)]
    async fn a_question_that_may_be_let_go_is_thought_about_early_and_any_other_after_the_whole_delay()
     {
        let (delay, pause) = (Duration::from_millis(800), Duration::from_millis(300));
        let ask = |decision, quiet| {
            let shown = Shown {
                quiet,
                ..Shown::new()
            };
            let held = Waiting::new(DecisionId(1), decision, shown, delay, pause, false);
            held.played_at.duration_since(held.due)
        };
        let window = || priority(vec![ObjectId(4)], vec![]);
        assert_eq!(ask(window(), false), delay.checked_sub(pause).unwrap());
        assert_eq!(ask(window(), true), delay);
        assert_eq!(ask(bottom(), false), Duration::ZERO);
    }

    #[test]
    fn a_bot_lets_go_after_the_waits_of_a_seat_that_cannot_act() {
        assert_eq!(letting_go(BOT_DELAY), Dwell::DEFAULT);
        assert!(letting_go(Duration::ZERO).is_off());
        let mut bot = BotBrain::new(1, SEAT, BotLevel::Easy);
        let drawn: std::collections::BTreeSet<_> = (0..200).map(|_| bot.pause(BOT_DELAY)).collect();
        let (least, most) = Dwell::DEFAULT.range();
        assert!(drawn.iter().all(|wait| (least..=most).contains(wait)));
        assert!(drawn.len() > 100, "each wait is drawn: {}", drawn.len());
        let mut told = bot.with_pauses(Dwell::DEFAULT.seeded(7));
        let waits: Vec<_> = (0..9).map(|_| told.pause(BOT_DELAY)).collect();
        assert_eq!(waits, Dwell::DEFAULT.seeded(7).waits(SEAT, 9));
    }

    #[rstest]
    #[case::easy(BotLevel::Easy, false)]
    #[case::normal(BotLevel::Normal, true)]
    #[case::hard(BotLevel::Hard, true)]
    #[case::very_hard(BotLevel::VeryHard, true)]
    fn only_a_searching_bot_reads_the_table(#[case] level: BotLevel, #[case] reads: bool) {
        assert_eq!(BotBrain::new(1, SEAT, level).reads_table(), reads);
    }

    #[rstest]
    #[case::warrens("Rat Out", Some(mtg_core::cue::SatchelCue::Kill { toughness: 1 }))]
    #[case::spire("Sleep", Some(mtg_core::cue::SatchelCue::Lethal { reach: 0 }))]
    #[case::not_a_satchel_card("Grizzly Bears", None)]
    fn a_bot_brain_reads_the_contents_satchel_cues(
        #[case] card: &str,
        #[case] cue: Option<mtg_core::cue::SatchelCue>,
    ) {
        BotBrain::new(1, SEAT, BotLevel::Hard);
        assert_eq!(brain::satchel::cue_of(card), cue);
    }

    #[rstest]
    #[case::bare_seat(serde_json::json!(2), BotLevel::Easy)]
    #[case::leveled(serde_json::json!({"seat": 2, "level": "hard"}), BotLevel::Hard)]
    #[case::very_hard(serde_json::json!({"seat": 2, "level": "very_hard"}), BotLevel::VeryHard)]
    fn a_stored_bot_seat_reads_back(#[case] stored: serde_json::Value, #[case] level: BotLevel) {
        let bot: BotSeat = serde_json::from_value(stored).unwrap();
        assert_eq!(
            bot,
            BotSeat {
                seat: PlayerId(2),
                level
            }
        );
    }

    #[rstest]
    fn every_level_is_done_well_before_the_think_deadline(
        #[values(
            mtg_testkit::brain::Settings::NORMAL,
            mtg_testkit::brain::Settings::HARD,
            mtg_testkit::brain::Settings::VERY_HARD
        )]
        settings: mtg_testkit::brain::Settings,
    ) {
        let search = settings.time.unwrap();
        let deep = settings
            .deep
            .map_or(Duration::ZERO, |deep| deep.time.unwrap());
        assert!(search + deep <= THINK_DEADLINE.mul_f64(0.75));
    }

    #[rstest]
    fn a_longer_queue_leaves_a_smaller_share(#[values(0, 1, 3, 10, 1000)] queued: usize) {
        assert!(share_for(queued + 1) <= share_for(queued));
        assert!(share_for(queued) >= LEAST_SHARE);
        assert!((share_for(0) - 1.0).abs() < f64::EPSILON);
    }

    #[tokio::test(flavor = "multi_thread", worker_threads = 2)]
    async fn thinkers_cap_the_bots_thinking_at_once() {
        let thinkers = Thinkers::new(2);
        let running = Arc::new(AtomicUsize::new(0));
        let most = Arc::new(AtomicUsize::new(0));
        let mut tasks = Vec::new();
        for _ in 0..6 {
            let thinkers = thinkers.clone();
            let running = Arc::clone(&running);
            let most = Arc::clone(&most);
            tasks.push(tokio::spawn(async move {
                thinkers
                    .think(move |share| {
                        let now = running.fetch_add(1, Ordering::SeqCst) + 1;
                        most.fetch_max(now, Ordering::SeqCst);
                        std::thread::sleep(Duration::from_millis(40));
                        running.fetch_sub(1, Ordering::SeqCst);
                        share
                    })
                    .await
                    .unwrap()
            }));
        }
        let mut shares = Vec::new();
        for task in tasks {
            shares.push(task.await.unwrap());
        }
        assert!(most.load(Ordering::SeqCst) <= 2);
        assert!(shares.iter().any(|share| *share < 1.0), "{shares:?}");
    }

    #[tokio::test(flavor = "multi_thread", worker_threads = 2)]
    async fn a_game_searches_one_bot_at_a_time_and_games_share_the_server_slots() {
        let server = Thinkers::new(4);
        let total = Arc::new(AtomicUsize::new(0));
        let most_total = Arc::new(AtomicUsize::new(0));
        let mut games = Vec::new();
        for _ in 0..2 {
            let table = server.for_game();
            let running = Arc::new(AtomicUsize::new(0));
            let most = Arc::new(AtomicUsize::new(0));
            let mut tasks = Vec::new();
            for _ in 0..3 {
                let table = table.clone();
                let (running, most) = (Arc::clone(&running), Arc::clone(&most));
                let (total, most_total) = (Arc::clone(&total), Arc::clone(&most_total));
                tasks.push(tokio::spawn(async move {
                    table
                        .think(move |_| {
                            let now = running.fetch_add(1, Ordering::SeqCst) + 1;
                            most.fetch_max(now, Ordering::SeqCst);
                            let all = total.fetch_add(1, Ordering::SeqCst) + 1;
                            most_total.fetch_max(all, Ordering::SeqCst);
                            std::thread::sleep(Duration::from_millis(40));
                            total.fetch_sub(1, Ordering::SeqCst);
                            running.fetch_sub(1, Ordering::SeqCst);
                        })
                        .await
                        .unwrap();
                }));
            }
            games.push((most, tasks));
        }
        for (most, tasks) in games {
            for task in tasks {
                task.await.unwrap();
            }
            assert_eq!(most.load(Ordering::SeqCst), 1, "one search per game");
        }
        assert!(most_total.load(Ordering::SeqCst) <= 2);
    }

    #[test]
    fn a_server_leaves_half_its_cores_to_the_rest() {
        let cores = std::thread::available_parallelism().map_or(1, std::num::NonZero::get);
        let slots = Thinkers::for_machine();
        assert!(slots >= 1);
        assert!(slots <= (cores / 2).max(1));
    }

    /// A brain that searches until its decision's stop comes, then says it ended.
    struct Endless {
        ended: Arc<AtomicBool>,
    }

    impl SeatBrain for Endless {
        fn choose(&mut self, _decision: &Decision, _table: Option<&Engine>) -> Answer {
            while !brain::clock::stopped() {
                std::thread::sleep(Duration::from_millis(2));
            }
            self.ended.store(true, Ordering::SeqCst);
            Answer::Priority(PriorityAction::Pass)
        }
    }

    /// A brain whose engine step runs without end and never reads the clock of the search.
    struct Stuck {
        ended: Arc<AtomicBool>,
    }

    impl Drop for Stuck {
        fn drop(&mut self) {
            self.ended.store(true, Ordering::SeqCst);
        }
    }

    impl SeatBrain for Stuck {
        fn choose(&mut self, _decision: &Decision, _table: Option<&Engine>) -> Answer {
            loop {
                halt::check();
                std::hint::spin_loop();
            }
        }
    }

    #[tokio::test(flavor = "multi_thread", worker_threads = 2)]
    async fn an_engine_step_past_the_deadline_is_halted_and_gives_its_slot_back() {
        let ended = Arc::new(AtomicBool::new(false));
        let stuck = Stuck {
            ended: Arc::clone(&ended),
        };
        let mut bot = BotBrain::new(1, SEAT, BotLevel::Normal)
            .with_brain(Box::new(stuck))
            .with_deadline(Duration::from_millis(100));
        let thinkers = Thinkers::new(1);
        let decision = priority(vec![ObjectId(4)], vec![]);
        let answer = bot.think(decision.clone(), None, &thinkers).await;
        assert_eq!(answer, safe_answer(&decision));
        let freed = tokio::time::timeout(Duration::from_secs(5), thinkers.think(|_| ())).await;
        assert!(
            freed.is_ok_and(|done| done.is_some()),
            "the slot stayed taken"
        );
        assert!(ended.load(Ordering::SeqCst), "the step never ended");
    }

    #[tokio::test(flavor = "multi_thread", worker_threads = 2)]
    async fn a_search_past_its_deadline_is_stopped_and_gives_its_slot_back() {
        let ended = Arc::new(AtomicBool::new(false));
        let endless = Endless {
            ended: Arc::clone(&ended),
        };
        let mut bot = BotBrain::new(1, SEAT, BotLevel::Normal)
            .with_brain(Box::new(endless))
            .with_deadline(Duration::from_millis(100));
        let thinkers = Thinkers::new(1);
        let decision = priority(vec![ObjectId(4)], vec![]);
        let answer = bot.think(decision.clone(), None, &thinkers).await;
        assert_eq!(answer, safe_answer(&decision));
        // The search stopped at the deadline, so the one slot is free again at once.
        let freed = tokio::time::timeout(Duration::from_millis(500), thinkers.think(|_| ())).await;
        assert!(
            freed.is_ok_and(|done| done.is_some()),
            "the slot stayed taken"
        );
        assert!(ended.load(Ordering::SeqCst), "the search never ended");
    }

    /// A brain that keeps whose deck lists it was told before it answered.
    struct Reader {
        told: Arc<std::sync::Mutex<Vec<PlayerId>>>,
    }

    impl SeatBrain for Reader {
        fn choose(&mut self, _decision: &Decision, _table: Option<&Engine>) -> Answer {
            Answer::Priority(PriorityAction::Pass)
        }

        fn set_lists(&mut self, open: &[PlayerId]) {
            *self.told.lock().unwrap() = open.to_vec();
        }
    }

    #[tokio::test]
    async fn a_brain_is_told_the_lists_the_table_shows_whole() {
        let told = Arc::new(std::sync::Mutex::new(Vec::new()));
        let reader = Reader {
            told: Arc::clone(&told),
        };
        let mut bot = BotBrain::new(1, SEAT, BotLevel::Normal).with_brain(Box::new(reader));
        let list = |seat, whole| SeatList {
            seat,
            whole,
            cards: Vec::new(),
            tokens: Vec::new(),
        };
        bot.shows(&[list(PlayerId(0), true), list(PlayerId(2), false)]);
        let decision = priority(vec![ObjectId(4)], vec![]);
        bot.think(decision, None, &Thinkers::new(1)).await;
        assert_eq!(*told.lock().unwrap(), [PlayerId(0)]);
    }

    /// The table is told once as the bot begins to hold priority and once as it stops.
    #[test]
    fn a_bot_tells_the_table_when_it_holds_priority() {
        let mut holds = false;
        let told: Vec<_> = [false, true, true, false, false, true]
            .into_iter()
            .map(|wants| match control(wants, &mut holds) {
                Some(ClientMessage::FullControl { mode }) => Some(mode),
                _ => None,
            })
            .collect();
        let (on, off) = (Some(FullControlMode::Held), Some(FullControlMode::Off));
        assert_eq!(told, [None, on, None, off, None, on]);
    }
}
