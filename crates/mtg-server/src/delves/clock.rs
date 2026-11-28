//! The clock of a party vote (`docs/delves.md`, Party votes): when it runs out every hero who has not voted abstains
//! and the vote closes, so one silent player never holds the party. Clocks live in memory; after a restart the next
//! read of the run sets a fresh one.

use std::collections::HashMap;
use std::sync::Mutex;
use std::time::{Duration, Instant};

use mtg_campaign::{Ballot, Run, RunEvent};
use uuid::Uuid;

use super::{advance, load, push, save};
use crate::server::AppState;

/// The clock set for each run's open vote: the vote's number and when it closes.
#[derive(Debug, Default)]
pub(crate) struct Clocks {
    set: Mutex<HashMap<Uuid, (u32, Instant)>>,
}

impl Clocks {
    /// The seconds left on the open vote of `run` (stored as `id`), setting its clock when none is set for it yet;
    /// `None` with no vote open or no clock under the run's timers.
    pub(super) fn arm(&self, app: &AppState, id: Uuid, run: &Run) -> Option<u32> {
        let ballot = run.ballot.as_ref()?;
        let seconds = Ballot::seconds(run.timers)?;
        let now = Instant::now();
        let mut set = self.set.lock().ok()?;
        let closes = match set.get(&id) {
            Some((number, closes)) if *number == ballot.number => *closes,
            _ => {
                let closes = now + Duration::from_secs(u64::from(seconds));
                set.insert(id, (ballot.number, closes));
                spawn_close(app.clone(), id, ballot.number, closes);
                closes
            }
        };
        Some(left(closes, now))
    }

    /// Forgets the clock of vote `number` of run `id`.
    fn clear(&self, id: Uuid, number: u32) {
        if let Ok(mut set) = self.set.lock()
            && set.get(&id).is_some_and(|(n, _)| *n == number)
        {
            set.remove(&id);
        }
    }
}

/// Whole seconds from `now` until `closes`, rounded up, so a vote with time left never reads 0.
fn left(closes: Instant, now: Instant) -> u32 {
    let millis = closes.saturating_duration_since(now).as_millis();
    u32::try_from(millis.div_ceil(1000)).unwrap_or(u32::MAX)
}

/// Waits for `closes`, then closes vote `number` of run `id` if it is still open.
fn spawn_close(app: AppState, id: Uuid, number: u32, closes: Instant) {
    tokio::spawn(async move {
        tokio::time::sleep_until(closes.into()).await;
        let Some(delves) = app.delves() else {
            return;
        };
        let _turn = delves.turn.lock().await;
        delves.clocks.clear(id, number);
        let Ok(mut loaded) = load(delves, id).await else {
            return;
        };
        if loaded.run.ballot.as_ref().map(|b| b.number) != Some(number) {
            return;
        }
        let from = loaded.events.len();
        let timed_out = push(&mut loaded, RunEvent::BallotClosed);
        if let Err(error) = timed_out {
            tracing::warn!(?error, delve = %id, "a party vote could not close on time");
            return;
        }
        if let Err(error) = advance(&app, &mut loaded).await {
            tracing::warn!(?error, delve = %id, "a run waits after its party vote closed");
        }
        if let Err(error) = save(delves, &loaded, from).await {
            tracing::warn!(?error, delve = %id, "a closed party vote was not saved");
        }
    });
}

#[cfg(test)]
mod tests {
    //! Goal: the seconds left round up, so a running clock never reads 0, and a passed one reads 0.
    use super::*;
    use rstest::rstest;

    #[rstest]
    #[case(0, 0)]
    #[case(1, 1)]
    #[case(999, 1)]
    #[case(1000, 1)]
    #[case(1001, 2)]
    #[case(119_500, 120)]
    fn seconds_left_round_up(#[case] millis: u64, #[case] seconds: u32) {
        let now = Instant::now();
        assert_eq!(left(now + Duration::from_millis(millis), now), seconds);
    }

    #[test]
    fn a_passed_clock_reads_zero() {
        let now = Instant::now() + Duration::from_secs(5);
        assert_eq!(left(Instant::now(), now), 0);
    }
}
