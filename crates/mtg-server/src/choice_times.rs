//! How long people take over their choices ([server.md](../../../docs/server.md), Choice times): the game actor times
//! each answer of a person and each spell or ability they announce, and [`ChoiceCounts`] keeps sums that one
//! background task writes at most once a minute and at shutdown.
//!
//! A sum holds the release, the day, the kind of choice, the device class and a time bucket: nothing of the player, the
//! game or the cards, here, in the table or in a log line. A move only adds to a map in memory, so the database can
//! neither slow nor fail it; a failed write loses its counts.

use std::collections::BTreeMap;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::time::Duration;

use mtg_core::ids::{ObjectId, PlayerId};
use mtg_db::choice_times::{MAX_QUESTIONS, MAX_RELEASE_CHARS, bucket_of};
use mtg_db::{ChoiceKey, ChoiceTimesRepo, Device, FlowKey, FlowOutcome};
use mtg_engine::choose::{
    CostsChoice, CountersChoice, DivideChoice, ModeChoice, NumberChoice, TargetChoice,
};
use mtg_engine::decision::{PayChoice, PriorityAction};
use mtg_engine::take_back::TakeBackOffer;
use mtg_engine::{Answer, Engine, Event};
use mtg_protocol::DecisionId;
use tokio::sync::watch;
use tokio::task::JoinHandle;
use tokio::time::Instant;

use crate::actor::{Fatal, GameActor, Phase};
use crate::store::EventStore;

/// The shortest time between two writes.
pub const WRITE_EVERY: Duration = Duration::from_secs(60);

/// How long one write may wait for a connection, and then for the database, before its counts are given up.
pub const WRITE_LIMIT: Duration = Duration::from_secs(5);

/// The release of a server that was not told one.
pub const NO_RELEASE: &str = "dev";

/// `text` as a release name: the characters a tag may hold, cut to the longest name stored.
pub(crate) fn release_name(text: &str) -> String {
    let name: String = text
        .trim()
        .chars()
        .filter(|c| c.is_ascii_alphanumeric() || "._+-".contains(*c))
        .take(MAX_RELEASE_CHARS)
        .collect();
    if name.is_empty() {
        NO_RELEASE.to_owned()
    } else {
        name
    }
}

/// The counts since the last write.
#[derive(Debug, Default, Clone, PartialEq, Eq)]
pub struct Tally {
    /// Answers.
    pub choices: BTreeMap<ChoiceKey, u64>,
    /// Announced spells and abilities.
    pub flows: BTreeMap<FlowKey, u64>,
}

impl Tally {
    /// Whether nothing was counted.
    pub fn is_empty(&self) -> bool {
        self.choices.is_empty() && self.flows.is_empty()
    }
}

/// The counts of every game of a server, in memory. Cheap to clone.
#[derive(Debug, Clone, Default)]
pub struct ChoiceCounts {
    tally: Arc<Mutex<Tally>>,
}

impl ChoiceCounts {
    fn tally(&self) -> MutexGuard<'_, Tally> {
        // A count is added whole or not at all, so a poisoned lock is still sound.
        self.tally.lock().unwrap_or_else(PoisonError::into_inner)
    }

    fn choice(&self, kind: &'static str, device: Device, time: Duration) {
        let key = ChoiceKey {
            day: chrono::Utc::now().date_naive(),
            kind,
            device,
            bucket: bucket_of(time),
        };
        *self.tally().choices.entry(key).or_default() += 1;
    }

    fn flow(&self, flow: &Flow, outcome: FlowOutcome) {
        let key = FlowKey {
            day: chrono::Utc::now().date_naive(),
            questions: flow.questions.min(MAX_QUESTIONS),
            bucket: bucket_of(flow.last.saturating_duration_since(flow.began)),
            outcome,
        };
        *self.tally().flows.entry(key).or_default() += 1;
    }

    /// Takes the counts since the last call.
    pub fn take(&self) -> Tally {
        std::mem::take(&mut *self.tally())
    }

    /// Writes the counts since the last write under `release`; counts that cannot be written within
    /// [`WRITE_LIMIT`] are lost.
    pub async fn write(&self, repo: &ChoiceTimesRepo, release: &str) {
        let Tally { choices, flows } = self.take();
        if choices.is_empty() && flows.is_empty() {
            return;
        }
        let choices: Vec<_> = choices.into_iter().collect();
        let flows: Vec<_> = flows.into_iter().collect();
        match repo.add(release, &choices, &flows, WRITE_LIMIT).await {
            Ok(true) => {}
            Ok(false) => tracing::warn!("choice times are lost: the write took too long"),
            Err(error) => tracing::warn!(%error, "choice times are lost"),
        }
    }

    /// Writes every [`WRITE_EVERY`] until `stop` fires or its sender is dropped; the last counts are the caller's.
    pub(crate) fn spawn_writer(
        &self,
        repo: ChoiceTimesRepo,
        release: String,
        mut stop: watch::Receiver<bool>,
    ) -> JoinHandle<()> {
        let counts = self.clone();
        tokio::spawn(async move {
            loop {
                tokio::select! {
                    () = tokio::time::sleep(WRITE_EVERY) => counts.write(&repo, &release).await,
                    _ = stop.changed() => break,
                }
            }
        })
    }
}

/// What a press at priority announces.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Press {
    Spell,
    /// An ability of this object.
    Ability(ObjectId),
}

impl Press {
    /// The announcement `answer` starts; mana abilities, lands and special actions start none.
    fn of(answer: &Answer) -> Option<Press> {
        match answer {
            Answer::Priority(PriorityAction::CastSpell(_) | PriorityAction::CastPrepared(_)) => {
                Some(Press::Spell)
            }
            Answer::Priority(PriorityAction::Activate(ability)) => {
                Some(Press::Ability(ability.object))
            }
            _ => None,
        }
    }

    /// Whether `event` is `seat`'s announcement done: the spell cast or the ability activated.
    fn done_by(self, event: &Event, seat: PlayerId) -> bool {
        match (self, event) {
            (Press::Spell, Event::SpellCast { player, .. }) => *player == seat,
            (Press::Ability(object), Event::AbilityActivated { player, source, .. }) => {
                *player == seat && source.id == object
            }
            _ => false,
        }
    }
}

/// Whether `answer` backs out of the spell or ability being announced.
fn backs_out(answer: &Answer) -> bool {
    matches!(
        answer,
        Answer::Undo
            | Answer::PayMana(PayChoice::Cancel)
            | Answer::ChooseTargets(TargetChoice::Cancel)
            | Answer::ChooseMode(ModeChoice::Cancel)
            | Answer::ChooseNumber(NumberChoice::Cancel)
            | Answer::DivideAmount(DivideChoice::Cancel)
            | Answer::RemoveCounters(CountersChoice::Cancel)
            | Answer::ChooseCosts(CostsChoice::Cancel)
    )
}

/// A spell or ability a seat announces, from its press to its last answer.
#[derive(Debug, Clone, Copy)]
struct Flow {
    press: Press,
    began: Instant,
    last: Instant,
    questions: u8,
    /// Where its events begin in the log.
    from: usize,
    /// The question it waits for; another one means that the clock or the table ended it.
    next: DecisionId,
}

/// What one seat is timed by.
#[derive(Debug, Clone, Default)]
struct SeatTimes {
    device: Device,
    /// When its newest connection began.
    joined: Option<Instant>,
    /// The announcement it is in.
    open: Option<Flow>,
    /// The last one done, while it can be taken back.
    done: Option<(Flow, TakeBackOffer)>,
}

/// The timing of one game's seats; counts nothing until it is given [`ChoiceCounts`]. Never stored.
#[derive(Debug, Clone, Default)]
pub(crate) struct ChoiceTimes {
    counts: Option<ChoiceCounts>,
    seats: Vec<SeatTimes>,
}

/// An answer on its way through the game.
struct Timed {
    kind: &'static str,
    asked: Instant,
    answered: Instant,
    press: Option<Press>,
    backs_out: bool,
    from: usize,
}

impl ChoiceTimes {
    /// Counts into `counts` from now on.
    pub(crate) fn count_into(&mut self, counts: ChoiceCounts) {
        self.counts = Some(counts);
    }

    fn seat(&mut self, seat: PlayerId) -> &mut SeatTimes {
        if self.seats.len() <= seat.index() {
            self.seats.resize_with(seat.index() + 1, SeatTimes::default);
        }
        &mut self.seats[seat.index()]
    }

    /// Notes that a connection of `seat` begins: what it was asked before does not count.
    pub(crate) fn joined(&mut self, seat: PlayerId) {
        let times = self.seat(seat);
        times.joined = Some(Instant::now());
        times.open = None;
        times.device = Device::Unknown;
    }

    /// Notes the class of device `seat` plays on.
    pub(crate) fn device(&mut self, seat: PlayerId, device: Device) {
        self.seat(seat).device = device;
    }

    /// Notes that the action `offer` names was taken back.
    pub(crate) fn taken_back(&mut self, offer: &TakeBackOffer) {
        let taken = self
            .seat(offer.player)
            .done
            .take_if(|(_, done)| done == offer);
        if let (Some(counts), Some((flow, _))) = (&self.counts, taken) {
            counts.flow(&flow, FlowOutcome::TakenBack);
        }
    }

    /// Counts as finished what can no longer be taken back.
    fn settle_done(&mut self, engine: &Engine) {
        let Some(counts) = &self.counts else {
            return;
        };
        for (at, times) in self.seats.iter_mut().enumerate() {
            let gone = times.done.take_if(|(_, offer)| {
                engine.take_back_offer(PlayerId::from_index(at)).as_ref() != Ok(offer)
            });
            if let Some((flow, _)) = gone {
                counts.flow(&flow, FlowOutcome::Finished);
            }
        }
    }

    /// Counts `timed`, the answer of `seat` to `id` that the game took; `next` is the question the seat has now.
    fn took(
        &mut self,
        engine: &Engine,
        seat: PlayerId,
        id: DecisionId,
        timed: &Timed,
        next: Option<DecisionId>,
    ) {
        let Some(counts) = self.counts.clone() else {
            return;
        };
        let clock = self.seat(seat);
        if clock.joined.is_none_or(|joined| joined <= timed.asked) {
            let time = timed.answered.saturating_duration_since(timed.asked);
            counts.choice(timed.kind, clock.device, time);
        }
        let open = clock.open.take().filter(|flow| flow.next == id);
        let flow = match (timed.press, open) {
            (Some(press), _) => Flow {
                press,
                began: timed.answered,
                last: timed.answered,
                questions: 0,
                from: timed.from,
                next: id,
            },
            (None, Some(flow)) => Flow {
                last: timed.answered,
                questions: flow.questions.saturating_add(1),
                ..flow
            },
            (None, None) => return,
        };
        let since = engine.events().get(flow.from..).unwrap_or_default();
        if since.iter().any(|event| flow.press.done_by(event, seat)) {
            match engine.take_back_offer(seat) {
                Ok(offer) => clock.done = Some((flow, offer)),
                Err(_) => counts.flow(&flow, FlowOutcome::Finished),
            }
        } else if timed.backs_out {
            counts.flow(&flow, FlowOutcome::Cancelled);
        } else if let Some(next) = next
            && (engine.announcing() || engine.replacing())
        {
            clock.open = Some(Flow { next, ..flow });
        }
    }
}

impl<S: EventStore> GameActor<S> {
    /// [`GameActor::answer`], timed: counts the answer of a person once the game took it; `same` when it stands for the
    /// equal triggers that wait too.
    pub(crate) async fn timed_answer(
        &mut self,
        seat: PlayerId,
        id: DecisionId,
        answer: Answer,
        same: bool,
    ) -> Result<(), Fatal> {
        if let Phase::Running(running) = &mut self.phase
            && let Some(held) = running.hold(seat, id, &answer)
        {
            if let Err(rejection) = held {
                self.refuse(seat, rejection);
            }
            return Ok(());
        }
        self.time_answer(seat, id, answer, same, Instant::now())
            .await
    }

    /// Makes `answer`, which `seat` gave to the decision `id` at `answered`, before it held priority.
    pub(crate) async fn answer_at(
        &mut self,
        seat: PlayerId,
        id: DecisionId,
        answer: Answer,
        answered: Instant,
    ) -> Result<(), Fatal> {
        self.time_answer(seat, id, answer, false, answered).await
    }

    async fn time_answer(
        &mut self,
        seat: PlayerId,
        id: DecisionId,
        answer: Answer,
        same: bool,
        answered: Instant,
    ) -> Result<(), Fatal> {
        let timed = match &self.phase {
            Phase::Running(running)
                if self.choice_times.counts.is_some() && !self.go_backs.is_bot(seat) =>
            {
                running.asked_at(seat, id).map(|(kind, asked)| Timed {
                    kind,
                    asked,
                    answered,
                    press: Press::of(&answer),
                    backs_out: backs_out(&answer),
                    from: running.engine.events().len(),
                })
            }
            _ => None,
        };
        self.answer(seat, id, answer, same).await?;
        if let Phase::Running(running) = &self.phase {
            // First, so that what this answer did is not taken for what it settled.
            self.choice_times.settle_done(&running.engine);
            // A refused or unsaved answer leaves its question pending.
            if let Some(timed) = timed
                && running.asked_at(seat, id).is_none()
            {
                let next = running.sent_to(seat);
                self.choice_times
                    .took(&running.engine, seat, id, &timed, next);
            }
        }
        Ok(())
    }
}
