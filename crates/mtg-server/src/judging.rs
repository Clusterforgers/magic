//! Judging cards apart from requests: the cores it may take, the read-backs it keeps in the database, and the run
//! that judges the drafts waiting for a read, which the lists of cards to read share and are served from while it goes
//! on (`docs/server.md`, Judging).

use std::collections::{HashSet, VecDeque};
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::{Arc, Condvar, Mutex, MutexGuard, PoisonError};
use std::time::{Duration, Instant};

use mtg_cards::card::Card;
use mtg_cards::deck::differs_of;
use mtg_cards::load::Library;
use mtg_cards::read::{ReadSheet, sheet};
use mtg_cards::read_backs::{KeyedReadBack, READ_BACK_VERSION};
use mtg_cards::wording::{ClauseMatch, bulk_candidate};
use mtg_cards::{PrintedCard, ReadState};
use mtg_db::{Database, DbError, IndexVersion, OTHER_VERSIONS_KEPT, StoredReadBack};
use mtg_import::ids::OracleId;
use tokio::sync::watch;

use crate::cards::{CardSource, CatalogError, Rules, StoredVersion, off_runtime, printed_card};
use crate::precons::FRESH_WAIT;

/// Judging takes at most one core in this many, and always one.
const CORES_PER_JUDGE: usize = 4;
/// How often a long run keeps the read-backs it made so far, so a stopped server loses only the last ones.
const KEEP_EVERY: Duration = Duration::from_secs(5);
/// Most read-backs one statement writes: a big write fills the write-ahead log the moves of games go through.
const ROWS_A_WRITE: usize = 200;

/// The cores of this process that judge.
struct Cores {
    free: Mutex<usize>,
    freed: Condvar,
}

/// One core while it judges a card.
struct Core;

/// How many cards the process judges at a time.
fn cores() -> usize {
    std::thread::available_parallelism().map_or(1, |all| (all.get() / CORES_PER_JUDGE).max(1))
}

fn all_cores() -> &'static Cores {
    static CORES: std::sync::OnceLock<Cores> = std::sync::OnceLock::new();
    CORES.get_or_init(|| Cores {
        free: Mutex::new(cores()),
        freed: Condvar::new(),
    })
}

impl Core {
    /// Waits for a core.
    fn take() -> Core {
        let all = all_cores();
        let mut free = all.free.lock().unwrap_or_else(PoisonError::into_inner);
        while *free == 0 {
            free = all.freed.wait(free).unwrap_or_else(PoisonError::into_inner);
        }
        *free -= 1;
        Core
    }
}

impl Drop for Core {
    fn drop(&mut self) {
        let all = all_cores();
        *all.free.lock().unwrap_or_else(PoisonError::into_inner) += 1;
        all.freed.notify_one();
    }
}

/// Does `work` for each of `items`, one at a time on each core judging may take, until `over`; every judging of the
/// process shares those cores, card by card.
pub(crate) fn on_judging_cores<T: Sync>(items: &[T], over: &AtomicBool, work: impl Fn(&T) + Sync) {
    let next = AtomicUsize::new(0);
    std::thread::scope(|scope| {
        for _ in 0..cores().min(items.len()) {
            scope.spawn(|| {
                while !over.load(Ordering::Relaxed) {
                    let core = Core::take();
                    let Some(item) = items.get(next.fetch_add(1, Ordering::Relaxed)) else {
                        return;
                    };
                    work(item);
                    drop(core);
                }
            });
        }
    });
}

/// Decides `cards` once, so the library holds their decisions before a deck check asks.
pub(crate) fn decide_cards(rules: &Rules, cards: &[PrintedCard]) {
    let (library, caps) = (rules.library(), rules.caps());
    on_judging_cores(cards, &AtomicBool::new(false), |card| {
        library.assemble(card, caps);
        library.draft_state(card, caps);
    });
}

/// Which read-backs of the database a source has: the `seq` of the last one.
#[derive(Debug, Default)]
pub(crate) struct ReadTo(tokio::sync::Mutex<i64>);

impl CardSource {
    /// Fills the table `library` shares with the read-backs the database got since the last call. A database that
    /// cannot say costs only the reading.
    pub(crate) async fn load_read_backs(&self, library: &Library) {
        let started = Instant::now();
        let mut seq = self.read_to().0.lock().await;
        match self
            .database()
            .read_backs()
            .since(READ_BACK_VERSION, *seq)
            .await
        {
            Ok((rows, last)) => {
                let loaded = rows.len();
                library.read_backs().add(rows.into_iter().filter_map(|row| {
                    let clauses = serde_json::from_str(&row.differs).ok()?;
                    Some((row.key, clauses))
                }));
                *seq = last;
                if loaded > 0 {
                    tracing::info!(
                        loaded,
                        elapsed_ms = started.elapsed().as_millis(),
                        "read-backs loaded"
                    );
                }
            }
            Err(error) => tracing::warn!(%error, "the read-backs could not be read"),
        }
    }
}

/// Writes the read-backs `library` made since the last call to the database, a few at a time; what could not be
/// written stays for the next call.
pub(crate) async fn keep_read_backs(database: &Database, library: &Library) {
    let mut fresh = library.read_backs().take_fresh();
    while !fresh.is_empty() {
        let rest = fresh.split_off(fresh.len().min(ROWS_A_WRITE));
        if let Err(error) = keep(database, &fresh).await {
            tracing::warn!(%error, "the read-backs could not be kept");
            fresh.extend(rest);
            library.read_backs().put_back(fresh);
            return;
        }
        fresh = rest;
    }
}

async fn keep(database: &Database, rows: &[KeyedReadBack]) -> Result<u64, DbError> {
    let rows: Vec<StoredReadBack> = rows
        .iter()
        .filter_map(|(key, clauses)| {
            Some(StoredReadBack {
                key: key.clone(),
                differs: serde_json::to_string(&**clauses).ok()?,
            })
        })
        .collect();
    database.read_backs().add(READ_BACK_VERSION, &rows).await
}

/// Removes the read-backs of older builds nobody goes back to.
pub(crate) async fn forget_old_read_backs(database: &Database) {
    let repo = database.read_backs();
    if let Err(error) = repo
        .forget_others(READ_BACK_VERSION, OTHER_VERSIONS_KEPT)
        .await
    {
        tracing::warn!(%error, "the read-backs of older builds could not be removed");
    }
}

/// Runs `work`, which judges cards under `rules`, off the runtime and keeps what it reads back in the database while
/// it runs and after.
pub(crate) async fn judged<T: Send + 'static>(
    source: &CardSource,
    rules: &Rules,
    work: impl FnOnce(&Rules) -> T + Send + 'static,
) -> Result<T, CatalogError> {
    let shared = rules.clone();
    let mut working = std::pin::pin!(off_runtime(move || work(&shared)));
    let done = loop {
        if let Ok(done) = tokio::time::timeout(KEEP_EVERY, working.as_mut()).await {
            break done;
        }
        keep_read_backs(source.database(), rules.library()).await;
        // What another process of this build read meanwhile, as the job after a release does.
        source.load_read_backs(rules.library()).await;
    };
    keep_read_backs(source.database(), rules.library()).await;
    done
}

/// Most sheets kept: the cards a few readers have open.
const MOST_SHEETS: usize = 128;

/// A sheet and all it hangs on.
struct KeptSheet {
    rules: Card,
    printed: PrintedCard,
    sheet: Arc<ReadSheet>,
}

/// The sheets of the drafts opened last. Writing one costs what reading the draft back does, and the answer to a
/// verdict shows the card's again.
#[derive(Default)]
pub(crate) struct Sheets {
    kept: Mutex<VecDeque<KeptSheet>>,
    written: AtomicUsize,
}

impl std::fmt::Debug for Sheets {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("Sheets")
    }
}

impl Sheets {
    fn kept(&self) -> MutexGuard<'_, VecDeque<KeptSheet>> {
        self.kept.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// The sheet of `rules` against `printed`, written when it is not kept; the oldest one goes for it.
    pub(crate) fn of(&self, rules: &Card, printed: &PrintedCard) -> Arc<ReadSheet> {
        let held = |kept: &VecDeque<KeptSheet>| {
            let mut kept = kept.iter();
            kept.find(|kept| kept.rules == *rules && kept.printed == *printed)
                .map(|kept| kept.sheet.clone())
        };
        if let Some(sheet) = held(&self.kept()) {
            return sheet;
        }
        self.written.fetch_add(1, Ordering::Relaxed);
        let sheet = Arc::new(sheet(rules, printed));
        let mut kept = self.kept();
        if kept.len() >= MOST_SHEETS {
            kept.pop_front();
        }
        kept.push_back(KeptSheet {
            rules: rules.clone(),
            printed: printed.clone(),
            sheet: sheet.clone(),
        });
        sheet
    }

    /// How many sheets were written.
    #[cfg(test)]
    pub(crate) fn written(&self) -> usize {
        self.written.load(Ordering::Relaxed)
    }
}

/// What the drafts waiting for a read were judged under: the stored rules with the drafts and verdicts, and the cards.
type WaitingStamp = (StoredVersion, IndexVersion);

/// A card whose draft waits for a first read.
#[derive(Debug, Clone)]
pub(crate) struct WaitingCard {
    /// The card.
    pub(crate) oracle_id: OracleId,
    /// Its name.
    pub(crate) name: String,
    /// The hash of its draft.
    pub(crate) read_hash: String,
    /// How many of its clauses a draft marked as differing reads back as other text.
    pub(crate) differs: u32,
    /// For such a draft whose every differing clause differs only in wording: those clauses.
    pub(crate) wording: Option<Arc<Vec<ClauseMatch>>>,
}

/// The drafts waiting for a read as a list is served them.
#[derive(Debug, Default)]
pub(crate) struct WaitingCards {
    /// The cards judged so far, all of them once `judging` is 0.
    pub(crate) cards: Vec<Arc<WaitingCard>>,
    /// How many drafts are still being judged.
    pub(crate) judging: u32,
    /// How many of those are marked as differing, which the bulk list is made of.
    pub(crate) judging_marked: u32,
}

/// One draft of a run.
struct Candidate {
    oracle_id: OracleId,
    name: String,
    printed: PrintedCard,
    /// Marked as differing without a proof, so the bulk list may hold it.
    marked: bool,
}

#[derive(Debug, Default)]
struct Progress {
    cards: Vec<Arc<WaitingCard>>,
    left: usize,
    left_marked: usize,
}

/// One judging of every draft that waits for a read, for one stamp.
struct Run {
    stamp: WaitingStamp,
    progress: Mutex<Progress>,
    /// Set when another stamp took its place: its cards are judged in the new run.
    over: AtomicBool,
    /// Whether it ended; an error is its message.
    ended: watch::Sender<Option<Result<(), String>>>,
}

impl Run {
    fn progress(&self) -> MutexGuard<'_, Progress> {
        self.progress.lock().unwrap_or_else(PoisonError::into_inner)
    }

    fn served(&self) -> WaitingCards {
        let progress = self.progress();
        let count = |left: usize| u32::try_from(left).unwrap_or(u32::MAX);
        WaitingCards {
            cards: progress.cards.clone(),
            judging: count(progress.left),
            judging_marked: count(progress.left_marked),
        }
    }
}

/// The drafts of every card that wait for a first read, judged once per state of the drafts, verdicts, rules and cards
/// however many ask, in a task of its own.
#[derive(Default)]
pub(crate) struct WaitingReads {
    run: tokio::sync::Mutex<Option<Arc<Run>>>,
    started: AtomicUsize,
}

impl std::fmt::Debug for WaitingReads {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("WaitingReads")
    }
}

impl WaitingReads {
    /// The cards judged so far, after at most [`FRESH_WAIT`]: all of them when nothing or little changed.
    pub(crate) async fn served(&self, source: &CardSource) -> Result<WaitingCards, CatalogError> {
        let run = self.run_of_now(source).await?;
        let mut ended = run.ended.subscribe();
        let wait = tokio::time::timeout(FRESH_WAIT, ended.wait_for(Option::is_some)).await;
        let failed = match wait {
            Ok(Ok(ended)) => ended.clone().and_then(Result::err),
            Ok(Err(_)) => Some("the judging of drafts stopped".to_owned()),
            Err(_) => None,
        };
        match failed {
            Some(message) => Err(CatalogError::Rules(message)),
            None => Ok(run.served()),
        }
    }

    /// Judges every waiting draft, so that no list waits for one.
    pub(crate) async fn warm(&self, source: &CardSource) -> Result<(), CatalogError> {
        let run = self.run_of_now(source).await?;
        let mut ended = run.ended.subscribe();
        let _ = ended.wait_for(Option::is_some).await;
        Ok(())
    }

    /// The run for the drafts, rules and cards of now, started when there is none; one that failed is tried again.
    async fn run_of_now(&self, source: &CardSource) -> Result<Arc<Run>, CatalogError> {
        let database = |error: DbError| CatalogError::Database(error.to_string());
        let rules = source.rules().await?;
        let cards = source.database().cards();
        let stamp = (
            rules.version().clone(),
            cards.index_version().await.map_err(database)?,
        );
        let mut held = self.run.lock().await;
        if let Some(run) = held.as_ref().filter(|run| run.stamp == stamp)
            && !matches!(*run.ended.borrow(), Some(Err(_)))
        {
            return Ok(run.clone());
        }
        let library = rules.library();
        let ids: Vec<OracleId> = library
            .drafts()
            .filter(|(_, draft)| draft.read == ReadState::Pending)
            .map(|(id, _)| OracleId(id.to_owned()))
            .collect();
        let marked: HashSet<&str> = library
            .drafts()
            .filter(|(_, draft)| draft.differs && draft.proof.is_none())
            .map(|(id, _)| id)
            .collect();
        let candidates: Vec<Candidate> = cards
            .get_many(&ids)
            .await
            .map_err(database)?
            .iter()
            .map(|card| Candidate {
                oracle_id: card.oracle_id.clone(),
                name: card.name.clone(),
                printed: printed_card(card),
                marked: marked.contains(card.oracle_id.as_str()),
            })
            .collect();
        let run = Arc::new(Run {
            stamp,
            progress: Mutex::new(Progress {
                cards: Vec::new(),
                left: candidates.len(),
                left_marked: candidates.iter().filter(|card| card.marked).count(),
            }),
            over: AtomicBool::new(false),
            ended: watch::Sender::new(None),
        });
        self.started.fetch_add(1, Ordering::Relaxed);
        if let Some(before) = held.replace(run.clone()) {
            before.over.store(true, Ordering::Relaxed);
        }
        drop(held);
        tokio::spawn(judge_run(source.clone(), rules, run.clone(), candidates));
        Ok(run)
    }

    /// How many runs were started.
    #[cfg(test)]
    pub(crate) fn runs(&self) -> usize {
        self.started.load(Ordering::Relaxed)
    }
}

/// Judges the drafts of `run`: first those whose read-back is held, which takes no time, then the others.
async fn judge_run(
    source: CardSource,
    rules: Rules,
    run: Arc<Run>,
    mut candidates: Vec<Candidate>,
) {
    let started = Instant::now();
    let (all, shared) = (candidates.len(), run.clone());
    #[cfg(test)]
    let gated = source.clone();
    let done = judged(&source, &rules, move |rules| {
        candidates.sort_by_cached_key(|card| !rules.library().draft_is_read_back(&card.printed));
        on_judging_cores(&candidates, &shared.over, |card| {
            #[cfg(test)]
            gated.pass_draft_gate(&card.name);
            let waiting = judge_draft(rules, card);
            let mut progress = shared.progress();
            progress.cards.extend(waiting.map(Arc::new));
            progress.left -= 1;
            progress.left_marked -= usize::from(card.marked);
        });
    })
    .await;
    tracing::info!(
        drafts = all,
        elapsed_ms = started.elapsed().as_millis(),
        judged = done.is_ok(),
        "waiting drafts judged"
    );
    run.ended
        .send_replace(Some(done.map_err(|error| error.to_string())));
}

/// What the lists say of a draft; none when it does not decide its card or waits for no read.
fn judge_draft(rules: &Rules, card: &Candidate) -> Option<WaitingCard> {
    let (library, caps) = (rules.library(), rules.caps());
    let state = library.draft_state(&card.printed, caps)?;
    let draft = library.draft(card.oracle_id.as_str())?;
    if state != ReadState::Pending {
        return None;
    }
    let differs = differs_of(library, &card.printed, caps).len();
    Some(WaitingCard {
        oracle_id: card.oracle_id.clone(),
        name: card.name.clone(),
        read_hash: draft.read_hash.clone(),
        differs: u32::try_from(differs).unwrap_or(u32::MAX),
        wording: card
            .marked
            .then(|| bulk_candidate(&library.draft_reads_back(&card.printed, caps)))
            .flatten()
            .map(Arc::new),
    })
}

#[cfg(test)]
mod tests;
