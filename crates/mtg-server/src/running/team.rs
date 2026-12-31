//! Priority by team (CR 805.5): while the holder of priority is asked, each teammate who holds their team's priority
//! with them and whom the table would ask there is sent a priority decision of their own beside it, without a clock.

use mtg_engine::state::Stage;
use mtg_protocol::DecisionId;

use super::{Issued, Pending, Running};
use crate::pace;
use crate::stops::Stops;
use crate::windows::Verdict;
use crate::yields::Yields;

impl Running {
    /// Aligns the teammates' priority decisions with the engine's after [`settle`](Running::settle): a decision still
    /// asked keeps its id, every new one gets a fresh id and is returned to be sent. A teammate the table would pass for
    /// there (no stop, a yield) is not asked: their pass comes in turn once the holder passes.
    pub(crate) fn settle_team(&mut self, stops: &Stops, yields: &Yields) -> Vec<Issued> {
        if self.engine.state().stage() == Stage::Mulligan {
            return Vec::new();
        }
        // With a dwell they are asked with the seats ahead, so that the table sees their passes in turn (`ahead.rs`).
        if !self.pace.dwell.is_off() {
            self.rejoin_ahead();
            return Vec::new();
        }
        let mut was = std::mem::take(&mut self.side);
        let asked = self
            .pending
            .as_ref()
            .is_some_and(|p| !p.hidden && pace::is_priority(&p.decision));
        if !asked {
            return Vec::new();
        }
        let mut issued = Vec::new();
        for decision in self.engine.decisions().into_iter().skip(1) {
            if self.verdict(&decision, stops, &mut yields.clone()) != Verdict::Ask {
                continue;
            }
            if let Some(at) = was.iter().position(|p| p.decision == decision) {
                self.side.push(was.swap_remove(at));
                continue;
            }
            self.last_id += 1;
            let id = DecisionId(self.last_id);
            self.side.push(Pending {
                id,
                decision: decision.clone(),
                asked: tokio::time::Instant::now(),
                due: None,
                shown_at: None,
                hidden: false,
                given: None,
            });
            issued.push(Issued {
                id,
                decision,
                deadline_ms: None,
                show_after_ms: None,
            });
        }
        issued
    }

    /// Whether the decision `id` is a teammate's priority decision asked beside the holder's.
    pub(super) fn is_team_side(&self, id: DecisionId) -> bool {
        self.engine.state().stage() != Stage::Mulligan && self.side.iter().any(|p| p.id == id)
    }
}
