//! Making a film: the log is read once to know how far it goes, then every step is projected for each seat and for the
//! table without hands, page by page, each page packed as soon as it is full.

use std::io::{self, Read as _, Write as _};
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::sync::Arc;
use std::time::{Duration, Instant};

use flate2::Compression;
use flate2::read::ZlibDecoder;
use flate2::write::ZlibEncoder;
use mtg_core::halt::{self, Halt};
use mtg_core::ids::{ObjectId, PlayerId};
use mtg_engine::{Event, GameSetup, replay};
use mtg_protocol::chat::ChatPerson;
use mtg_protocol::film::FilmHead;
use mtg_protocol::rest::{ReplayReaction, ReplaySource};
use mtg_protocol::{EventBatch, StepProjector};
use mtg_stats::stood_at;
use serde_json::Value;

use super::reading::{self, CUT_SHORT};
use super::{Making, moments};
use crate::replay::{PAGE_STEPS, ReplayError, cut};

/// How long one film may take; it ends where it stands then. The longest game known takes half a minute.
const LIMIT: Duration = Duration::from_mins(10);

/// The most a page may unpack to; the largest known is under 2 MB.
const PAGE_LIMIT: u64 = 256 << 20;

/// A page as it is stored: the JSON array of its steps, compressed (zlib).
pub(crate) type Packed = Arc<[u8]>;

/// A game to make a film of.
pub(crate) struct Reel {
    pub(crate) setup: GameSetup,
    /// The stored log as far as this server reads its events.
    events: Vec<Event>,
    /// Why the stored log goes on past `events`.
    torn: Option<String>,
    /// Whether the cards of `setup` are the very ones the game was played with.
    same_cards: bool,
    /// What people showed the table meanwhile, in order.
    reactions: Vec<Shown>,
}

/// An emoji shown to the table of a game.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Shown {
    /// How many events the game had then.
    pub(crate) events: usize,
    pub(crate) emoji: String,
    pub(crate) by: ChatPerson,
    /// The object on the stack it was about.
    pub(crate) about: Option<ObjectId>,
}

impl Reel {
    /// The game of `setup` with its log as it is stored; `same_cards` tells whether the setup holds the cards the game
    /// was played with.
    pub(crate) fn new(setup: GameSetup, log: Vec<Value>, same_cards: bool) -> Reel {
        let mut events = Vec::with_capacity(log.len());
        let mut torn = None;
        for (at, event) in log.into_iter().enumerate() {
            match serde_json::from_value(event) {
                Ok(event) => events.push(event),
                Err(error) => {
                    torn = Some(format!("event {at} does not decode: {error}"));
                    break;
                }
            }
        }
        Reel {
            setup,
            events,
            torn,
            same_cards,
            reactions: Vec::new(),
        }
    }

    /// The same game with what people showed its table, in order.
    #[must_use]
    pub(crate) fn with_reactions(mut self, reactions: Vec<Shown>) -> Reel {
        self.reactions = reactions;
        self
    }
}

/// What is known of a film before its pages are made.
#[derive(Debug, Clone)]
pub(crate) struct Outline {
    pub(crate) source: ReplaySource,
    /// How many steps it has; 0 when nothing of the log folds.
    pub(crate) steps: usize,
    pub(crate) head: FilmHead,
}

/// A film ready to be stored.
#[derive(Debug, Clone)]
pub(crate) struct Film {
    pub(crate) source: ReplaySource,
    pub(crate) steps: usize,
    pub(crate) head: FilmHead,
    /// The pages of each viewer: the seats, then the table without hands.
    pub(crate) pages: Vec<Vec<Packed>>,
    /// Where and why the log stopped folding or what was left out of it, for the operator.
    pub(crate) detail: Option<String>,
}

impl Film {
    /// The film of a game of which nothing can be shown, for the reason `detail`.
    pub(crate) fn none(detail: String) -> Film {
        Film {
            source: ReplaySource::Rebuilt,
            steps: 0,
            head: FilmHead::default(),
            pages: Vec::new(),
            detail: Some(detail),
        }
    }
}

/// `json` compressed.
pub(crate) fn pack(json: &[u8]) -> io::Result<Vec<u8>> {
    let mut packer = ZlibEncoder::new(Vec::new(), Compression::default());
    packer.write_all(json)?;
    packer.finish()
}

/// The JSON that was [`pack`]ed.
pub(crate) fn unpack(packed: &[u8]) -> io::Result<String> {
    let mut json = String::new();
    ZlibDecoder::new(packed)
        .take(PAGE_LIMIT)
        .read_to_string(&mut json)?;
    Ok(json)
}

/// Makes the film of `reel` on the calling thread, which takes from a tenth of a second to half a minute. `making` hears of
/// the outline and of each page as they are ready; `pause` is called now and then and may keep the thread waiting.
pub(crate) fn shoot(reel: Reel, making: &Making, pause: &dyn Fn()) -> Film {
    halt::until(Halt::at(Instant::now() + LIMIT), || {
        shoot_now(reel, making, pause)
    })
}

fn shoot_now(reel: Reel, making: &Making, pause: &dyn Fn()) -> Film {
    let Reel {
        setup,
        events,
        torn,
        same_cards,
        reactions,
    } = reel;
    let read = match reading::read(&setup, events, torn, pause) {
        Ok(read) => read,
        Err(detail) => return Film::none(detail),
    };
    let steps = cut(&read.events);
    if steps.is_empty() {
        return Film::none(read.detail.unwrap_or_else(|| "the log is empty".to_owned()));
    }
    let reactions = placed(&read.events, reactions);
    let as_played = same_cards && read.left_out == 0 && !read.stopped;
    let mut outline = Outline {
        source: if as_played {
            ReplaySource::Recorded
        } else {
            ReplaySource::Rebuilt
        },
        steps: steps.len(),
        head: FilmHead {
            turns: read.turns,
            life: read.life,
            moments: catch_unwind(AssertUnwindSafe(|| {
                moments::find(&setup, &steps, &reactions)
            }))
            .unwrap_or_default(),
            reactions,
            cut_short: read.stopped.then(|| CUT_SHORT.to_owned()),
        },
    };
    making.outlined(outline.clone());
    let (pages, shot, fault) = shoot_pages(&setup, &steps, making, pause);
    let mut detail = read.detail;
    if let Some(fault) = fault {
        detail = Some(format!("step {shot} cannot be shown: {fault}"));
        outline.end_at(shot);
    }
    if outline.steps == 0 {
        return Film::none(detail.unwrap_or_default());
    }
    Film {
        source: outline.source,
        steps: outline.steps,
        head: outline.head,
        pages,
        detail,
    }
}

/// Each of `shown` at the step the table stood at.
fn placed(events: &[Event], mut shown: Vec<Shown>) -> Vec<ReplayReaction> {
    // A game that went back a step holds fewer events than when somebody reacted.
    shown.sort_by_key(|one| one.events);
    let at: Vec<usize> = shown.iter().map(|one| one.events).collect();
    stood_at(events, &at)
        .into_iter()
        .zip(shown)
        .map(|(step, one)| ReplayReaction {
            step,
            emoji: one.emoji,
            by: one.by,
            about: one.about,
        })
        .collect()
}

impl Outline {
    /// The outline of a film that ends after its first `steps` steps.
    fn end_at(&mut self, steps: usize) {
        let kept = u32::try_from(steps).unwrap_or(u32::MAX);
        self.steps = steps;
        self.source = ReplaySource::Rebuilt;
        self.head.turns.retain(|turn| turn.step < kept);
        for seat in &mut self.head.life {
            seat.retain(|life| life.step < kept);
        }
        self.head.moments.retain(|moment| moment.to < kept);
        self.head.reactions.retain(|reaction| reaction.step < kept);
        self.head.cut_short = Some(CUT_SHORT.to_owned());
    }
}

/// The pages of `steps` for every viewer, how many steps they hold, and why that is not all of them.
fn shoot_pages(
    setup: &GameSetup,
    steps: &[&[Event]],
    making: &Making,
    pause: &dyn Fn(),
) -> (Vec<Vec<Packed>>, usize, Option<String>) {
    let viewers: Vec<PlayerId> = (0..=setup.players.len())
        .map(PlayerId::from_index)
        .collect();
    let mut pages: Vec<Vec<Packed>> = vec![Vec::new(); viewers.len()];
    let mut projector = match replay(setup, &[]) {
        Ok(state) => StepProjector::new(state, viewers, 0),
        Err(error) => return (pages, 0, Some(error.to_string())),
    };
    let mut shot = 0;
    for page in steps.chunks(PAGE_STEPS) {
        let mut batches: Vec<Vec<EventBatch>> = vec![Vec::with_capacity(page.len()); pages.len()];
        let mut fault = None;
        for step in page {
            pause();
            match catch_unwind(AssertUnwindSafe(|| projector.step(step))) {
                Ok(Ok(seen)) => {
                    for (list, batch) in batches.iter_mut().zip(seen) {
                        list.push(batch);
                    }
                    shot += 1;
                }
                Ok(Err(error)) => fault = Some(error.to_string()),
                Err(_) => fault = Some("the projection panicked".to_owned()),
            }
            if fault.is_some() {
                break;
            }
        }
        if batches.iter().any(|steps| !steps.is_empty()) {
            let packed: Result<Vec<Packed>, ReplayError> = batches
                .iter()
                .map(|steps| Ok(Packed::from(pack(&serde_json::to_vec(steps)?)?)))
                .collect();
            match packed {
                Ok(packed) => {
                    making.page_made(&packed);
                    for (viewer, page) in pages.iter_mut().zip(packed) {
                        viewer.push(page);
                    }
                }
                Err(error) => {
                    // The whole page is missing.
                    shot -= shot.min(batches.first().map_or(0, Vec::len));
                    fault = Some(error.to_string());
                }
            }
        }
        if fault.is_some() {
            return (pages, shot, fault);
        }
    }
    (pages, shot, None)
}

#[cfg(test)]
mod tests {
    //! Goal: the film of a bot game of 2 to 4 seats holds for every seat and for the table exactly the batches a projection of its log gives, under one numbering, with the turns where they begin and each life as the views show it; a page can be watched while later ones are still made; a log that breaks ends the film at the last whole step and says so, wherever it breaks, and one that starts no game has no film; events that only explain a move are left out when they do not fold, and the film goes on; one film of every format is committed.
    #![allow(clippy::unwrap_used, clippy::expect_used)]

    use std::sync::mpsc;

    use mtg_protocol::StateView;
    use mtg_protocol::film::FILM_FORMAT;
    use mtg_testkit::{commander_fuzz_setup, fuzz_setup, play_game};
    use rstest::rstest;
    use serde_json::json;

    use super::*;
    use crate::films::Awaited;
    use crate::replay;

    fn game(seats: usize, seed: u64) -> (GameSetup, Vec<Event>) {
        let setup = if seats == 4 {
            commander_fuzz_setup(seats, seed).unwrap()
        } else {
            fuzz_setup(seats, seed)
        };
        let events = play_game(setup.clone(), seed).unwrap().events;
        (setup, events)
    }

    fn log(events: &[Event]) -> Vec<Value> {
        events
            .iter()
            .map(|event| serde_json::to_value(event).unwrap())
            .collect()
    }

    fn film(setup: &GameSetup, log: Vec<Value>) -> Film {
        shoot(
            Reel::new(setup.clone(), log, true),
            &Making::default(),
            &|| {},
        )
    }

    fn seen(film: &Film, viewer: usize) -> Vec<EventBatch> {
        film.pages[viewer]
            .iter()
            .flat_map(|page| {
                serde_json::from_str::<Vec<EventBatch>>(&unpack(page).unwrap()).unwrap()
            })
            .collect()
    }

    /// Whether they are equal, for what is too long to print when they are not.
    fn same<T: PartialEq + ?Sized>(left: &T, right: &T) -> bool {
        left == right
    }

    /// The views the batches fold into, one after each step.
    fn views(batches: &[EventBatch]) -> Vec<StateView> {
        let mut view = StateView::from_first_batch(&batches[0]).unwrap();
        let mut views = vec![view.clone()];
        for batch in &batches[1..] {
            view.apply(batch);
            views.push(view.clone());
        }
        views
    }

    #[rstest]
    fn a_film_is_what_every_viewer_saw(#[values(2, 3, 4)] seats: usize, #[values(1, 2)] seed: u64) {
        let (setup, events) = game(seats, seed);
        // As the log keeps them: a card copied in the game comes back without its printed lines.
        let events: Vec<Event> = log(&events)
            .into_iter()
            .map(|event| serde_json::from_value(event).unwrap())
            .collect();
        let film = film(&setup, log(&events));
        assert_eq!(film.source, ReplaySource::Recorded);
        assert_eq!((&film.detail, &film.head.cut_short), (&None, &None));
        assert_eq!(film.pages.len(), seats + 1);
        for viewer in 0..=seats {
            let want = replay::steps(&setup, &events, PlayerId::from_index(viewer)).unwrap();
            assert_eq!(film.steps, want.len());
            assert_eq!(film.pages[viewer].len(), film.steps.div_ceil(PAGE_STEPS));
            for (page, want) in film.pages[viewer].iter().zip(want.chunks(PAGE_STEPS)) {
                // As JSON: that is what a client gets, and some of a batch is only the engine's.
                assert!(same(
                    &unpack(page).unwrap(),
                    &serde_json::to_string(want).unwrap()
                ));
            }
        }

        let steps = cut(&events);
        let begun: Vec<(u32, u32)> = steps
            .iter()
            .enumerate()
            .flat_map(|(step, events)| {
                events.iter().filter_map(move |event| match event {
                    Event::TurnBegan { number, .. } => Some((*number, count(step))),
                    _ => None,
                })
            })
            .collect();
        let told: Vec<(u32, u32)> = film.head.turns.iter().map(|t| (t.turn, t.step)).collect();
        assert_ne!(told, []);
        assert_eq!(told, begun);
        for (step, view) in views(&seen(&film, seats)).iter().enumerate() {
            for (seat, life) in film.head.life.iter().enumerate() {
                let now = life.iter().rfind(|life| life.step <= count(step)).unwrap();
                assert_eq!(now.life, view.table.players[seat].life, "step {step}");
            }
        }
        assert!(film.head.life.iter().all(|life| {
            life.windows(2)
                .all(|two| two[0].step < two[1].step && two[0].life != two[1].life)
        }));
    }

    fn count(step: usize) -> u32 {
        u32::try_from(step).unwrap()
    }

    #[test]
    fn a_page_is_watched_while_the_next_ones_are_made() {
        let (setup, events) = game(3, 1);
        let total = cut(&events).len();
        assert!(total > 2 * PAGE_STEPS, "{total}");
        let making = Arc::new(Making::default());
        let (go, wait) = mpsc::channel::<()>();
        let filming = {
            let (making, setup, log) = (Arc::clone(&making), setup.clone(), log(&events));
            std::thread::spawn(move || {
                // It stops at the first step after a page was made, until it is told to go on.
                let held = std::cell::Cell::new(false);
                shoot(Reel::new(setup, log, true), &making, &|| {
                    if !making.progress.borrow().pages.is_empty() && !held.replace(true) {
                        wait.recv().unwrap();
                    }
                })
            })
        };
        let runtime = tokio::runtime::Builder::new_current_thread()
            .build()
            .unwrap();
        let first = runtime.block_on(async {
            assert_eq!(making.outline().await.unwrap().steps, total);
            assert_eq!(making.page(0, 999).await, Awaited::Missing);
            assert_eq!(making.page(9, 0).await, Awaited::Missing);
            making.page(1, 0).await
        });
        assert_eq!(making.progress.borrow().pages.len(), 1);
        go.send(()).unwrap();
        let film = filming.join().unwrap();
        assert_eq!(first, Awaited::Page(Arc::clone(&film.pages[1][0]), total));
    }

    #[rstest]
    #[case::unreadable(json!({"NoSuchEvent": {}}), "does not decode")]
    #[case::another_table(json!({"CardDrawn": {"player": 0, "object": 4_000_000_000_u32}}), "CardDrawn")]
    fn a_log_that_breaks_ends_the_film_at_the_last_whole_step(
        #[case] fault: Value,
        #[case] told: &str,
        #[values(0, 1, 3, 7, 10)] tenths: usize,
    ) {
        let (setup, events) = game(3, 2);
        let whole = film(&setup, log(&events));
        let at = (events.len() * tenths / 10).min(events.len() - 1);
        let mut broken = log(&events);
        broken[at] = fault;
        let short = film(&setup, broken);
        let kept = cut(&events[..at]).len().saturating_sub(1);
        assert_eq!(short.steps, kept);
        assert!(short.detail.as_ref().unwrap().contains(told));
        assert_eq!(short.source, ReplaySource::Rebuilt);
        if kept == 0 {
            assert_eq!(short.pages.len(), 0);
            return;
        }
        assert_eq!(short.head.cut_short.as_deref(), Some(CUT_SHORT));
        for viewer in 0..4 {
            assert!(same(
                &seen(&short, viewer)[..],
                &seen(&whole, viewer)[..kept]
            ));
        }
        let turns = whole.head.turns.iter().filter(|t| t.step < count(kept));
        assert!(short.head.turns.iter().eq(turns));
        for (short, whole) in short.head.life.iter().zip(&whole.head.life) {
            assert!(
                short
                    .iter()
                    .eq(whole.iter().filter(|l| l.step < count(kept)))
            );
        }
    }

    #[test]
    fn what_only_explains_a_move_is_left_out_when_it_does_not_fold() {
        let (setup, events) = game(3, 2);
        let whole = film(&setup, log(&events));
        // The end of an ability and of an effect nobody made, at many places of the log.
        let strays = [
            json!({"ResolutionEnded": {"object": 4_000_000_000_u32, "outcome": "Resolved"}}),
            json!({"EffectExpired": {"id": 4_000_000_000_u32}}),
        ];
        let mut odd = Vec::new();
        let mut added = 0;
        for (at, event) in log(&events).into_iter().enumerate() {
            odd.push(event);
            if at % 97 == 50 {
                odd.push(strays[added % strays.len()].clone());
                added += 1;
            }
        }
        assert!(added > 5);
        let film = film(&setup, odd);
        assert_eq!(film.head, whole.head);
        assert_eq!(film.source, ReplaySource::Rebuilt);
        let detail = film.detail.clone().unwrap();
        assert!(
            detail.contains(&format!("{added} events left out")),
            "{detail}"
        );
        for viewer in 0..4 {
            assert!(same(&seen(&film, viewer), &seen(&whole, viewer)));
        }
    }

    #[test]
    fn a_log_that_starts_no_game_has_no_film() {
        let (setup, _) = game(2, 1);
        let none = film(&setup, Vec::new());
        assert_eq!((none.steps, none.pages.len()), (0, 0));
        assert!(none.detail.is_some());
    }

    /// The film of format [`FILM_FORMAT`] is the first one made of it and is never made again: it stands for the pages
    /// servers stored before the types of a step grew.
    #[test]
    fn a_film_of_this_format_is_committed() {
        let committed = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../mtg-protocol/tests/fixtures/films")
            .join(format!("format-{FILM_FORMAT}.json.gz"));
        if std::env::var_os("MTG_UPDATE_FILM").is_some() && !committed.exists() {
            let size = |film: &Film| {
                film.pages
                    .iter()
                    .flatten()
                    .map(|page| page.len())
                    .sum::<usize>()
            };
            let film = (1..=12)
                .map(|seed| {
                    let setup = commander_fuzz_setup(2, seed).unwrap();
                    let events = play_game(setup.clone(), seed).unwrap().events;
                    film(&setup, log(&events))
                })
                .min_by_key(size)
                .unwrap();
            let pages: Vec<Vec<Value>> = film
                .pages
                .iter()
                .map(|pages| {
                    pages
                        .iter()
                        .map(|page| serde_json::from_str(&unpack(page).unwrap()).unwrap())
                        .collect()
                })
                .collect();
            let whole = json!({
                "format": FILM_FORMAT, "steps": film.steps, "head": film.head, "pages": pages,
            });
            let mut packer = flate2::write::GzEncoder::new(Vec::new(), Compression::best());
            serde_json::to_writer(&mut packer, &whole).unwrap();
            std::fs::write(&committed, packer.finish().unwrap()).unwrap();
        }
        assert!(
            committed.exists(),
            "run MTG_UPDATE_FILM=1 cargo test -p mtg-server --lib films::"
        );
    }
}
