//! What the tree searches of a match's strong side did with their budget (`mtg_testkit::brain::deep::last_report`) and
//! how well the evaluation they started from foretold the game.

use std::sync::Mutex;

use mtg_engine::decision::{Answer, DecisionKind};
use mtg_engine::{Decision, Engine};
use mtg_testkit::brain::SeatBrain;
use mtg_testkit::brain::deep::{Report, last_report};

/// One search: its report, the kind of its decision, the turn and, once the game is over, the strong side's points.
type Search = (Report, &'static str, u32, f64);

/// The searches of every finished game.
static DONE: Mutex<Vec<Search>> = Mutex::new(Vec::new());

thread_local! {
    /// The searches of the game this thread plays.
    static GAME: std::cell::RefCell<Vec<Search>> = const { std::cell::RefCell::new(Vec::new()) };
}

/// A brain whose tree searches are noted.
pub struct Probed {
    pub inner: Box<dyn SeatBrain>,
}

impl SeatBrain for Probed {
    fn choose(&mut self, decision: &Decision, table: Option<&Engine>) -> Answer {
        last_report();
        let answer = self.inner.choose(decision, table);
        if let (Some(report), Some(engine)) = (last_report(), table) {
            let kind = match &decision.kind {
                DecisionKind::Priority(_) => "priority",
                DecisionKind::DeclareAttackers(_) => "attack",
                DecisionKind::DeclareBlockers(_) => "block",
                _ => "target",
            };
            let turn = engine.state().turn().number();
            GAME.with(|game| game.borrow_mut().push((report, kind, turn, 0.0)));
        }
        answer
    }

    fn holds_priority(&self) -> bool {
        self.inner.holds_priority()
    }
}

/// Ends this thread's game, which gave the strong side `points` (0 to 1).
pub fn game_over(points: f64) {
    let mut game = GAME.with(std::cell::RefCell::take);
    for search in &mut game {
        search.3 = points;
    }
    DONE.lock().unwrap().extend(game);
}

fn share(searches: &[&Search], holds: impl Fn(&Search) -> bool) -> f64 {
    let held = searches.iter().filter(|s| holds(s)).count();
    100.0 * held as f64 / searches.len().max(1) as f64
}

fn mean(searches: &[&Search], value: impl Fn(&Search) -> f64) -> f64 {
    searches.iter().map(|s| value(s)).sum::<f64>() / searches.len().max(1) as f64
}

/// The squared error of a logistic of the evaluation over `scale` against the results.
fn error(searches: &[&Search], scale: f64) -> f64 {
    mean(searches, |s| {
        (s.3 - 1.0 / (1.0 + (-s.0.base / scale).exp())).powi(2)
    })
}

/// The evaluation that parts `searches` in halves. The seat's chances are even there, not at 0: the opponents count
/// for more than the seat itself.
fn even(searches: &[&Search]) -> f64 {
    let mut read: Vec<f64> = searches.iter().map(|s| s.0.base).collect();
    read.sort_by(f64::total_cmp);
    read[read.len() / 2]
}

/// Prints what the searches did, by kind of decision, and how the evaluation did against the results, by turn.
pub fn report() {
    let done = DONE.lock().unwrap();
    for kind in ["priority", "attack", "block", "target", "all"] {
        let some: Vec<&Search> = done
            .iter()
            .filter(|s| kind == "all" || s.1 == kind)
            .collect();
        println!(
            "searches {kind}: {}, answers {:.1}, rollouts {:.0}, work {:.0}, depth {:.1}; heuristic answer kept \
             {:.0}%; the pick differs from a quarter's budget {:.0}%, from half's {:.0}%; override gains {:.3}",
            some.len(),
            mean(&some, |s| s.0.answers as f64),
            mean(&some, |s| f64::from(s.0.iterations)),
            mean(&some, |s| s.0.work as f64),
            mean(&some, |s| s.0.depth as f64),
            share(&some, |s| s.0.picks[2] == 0),
            share(&some, |s| s.0.picks[0] != s.0.picks[2]),
            share(&some, |s| s.0.picks[1] != s.0.picks[2]),
            mean(&some, |s| s.0.means[0] - s.0.means[1])
                / (share(&some, |s| s.0.picks[2] != 0) / 100.0).max(1e-9),
        );
    }
    let last = done.iter().map(|s| s.2).max().unwrap_or(0);
    let step = (last / 5).max(4);
    for from in (0..=last).step_by(step as usize) {
        let some: Vec<&Search> = done
            .iter()
            .filter(|s| (from..from + step).contains(&s.2))
            .collect();
        if some.len() < 20 {
            continue;
        }
        let (scale, squared) = (1..=60)
            .map(|k| (f64::from(k) * 4.0, error(&some, f64::from(k) * 4.0)))
            .min_by(|a, b| a.1.total_cmp(&b.1))
            .unwrap();
        let (won, even) = (mean(&some, |s| s.3), even(&some));
        println!(
            "evaluation, turns {from} to {}: {} positions, names the winner {:.0}%, squared error {squared:.3} at scale \
             {scale:.0} (a constant guess {:.3})",
            from + step - 1,
            some.len(),
            share(&some, |s| (s.0.base > even) == (s.3 > 0.5)),
            won * (1.0 - won),
        );
    }
}
