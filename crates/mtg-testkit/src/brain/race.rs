//! The race at the root of a tree search: every root answer still open is played in the same redealt worlds, one world
//! a round, so two answers are compared by their differences world by world. Most of what a rollout scores comes from
//! the cards dealt, which both answers share, so the differences spread far less than the scores and a few rounds tell
//! what independent rollouts need many for. Answers clearly behind drop out, and the longer the race lasts the fewer
//! stay in it (sequential halving).

/// Rounds before an answer may drop out.
const LEAST_ROUNDS: usize = 4;

/// The standard errors by which the leader beats an answer that drops out.
const CLEAR: f64 = 2.0;

/// The spread of a difference before any was seen, counted as one round: a few equal rounds prove little.
const PRIOR_VARIANCE: f64 = 0.01;

/// The share of the budget spent and the answers that may still race from there on.
const FIELD: [(f64, usize); 4] = [(0.15, 6), (0.3, 4), (0.5, 3), (0.7, 2)];

/// The mean reward no open answer can beat the first by for the race to end early.
const NOTHING_TO_WIN: f64 = 0.01;

/// The root answers of one search racing.
#[derive(Debug, Clone)]
pub(crate) struct Race {
    /// Each answer's rewards by round; an answer that dropped out has fewer.
    rewards: Vec<Vec<f64>>,
    /// The answers still racing, in the order they play a round.
    open: Vec<usize>,
    /// The next of `open` to play this round.
    turn: usize,
    /// Whether the race is decided.
    over: bool,
}

impl Race {
    /// A race of the root answers in `order` (their indices); the first answer is the heuristic one, 0.
    pub(crate) fn new(order: &[usize]) -> Race {
        Race {
            rewards: vec![Vec::new(); order.len()],
            open: order.to_vec(),
            turn: 0,
            over: order.len() < 2,
        }
    }

    /// The answer to play next and its round, `None` once the race is decided.
    pub(crate) fn next(&self) -> Option<(usize, u32)> {
        let answer = *self.open.get(self.turn)?;
        let round = u32::try_from(self.rewards[answer].len()).unwrap_or(u32::MAX);
        (!self.over).then_some((answer, round))
    }

    /// Notes the `reward` of the answer [`Race::next`] named; the last of a round ends it, with `spent` of the budget
    /// gone. Whether a round ended.
    pub(crate) fn score(&mut self, reward: f64, spent: f64) -> bool {
        if let Some(answer) = self.open.get(self.turn) {
            self.rewards[*answer].push(reward);
        }
        self.turn += 1;
        if self.turn < self.open.len() {
            return false;
        }
        self.turn = 0;
        self.drop_out(spent);
        true
    }

    /// The mean by which answer `a` beats `b` over the rounds both played, and its standard error.
    fn lead(&self, a: usize, b: usize) -> (f64, f64) {
        let pairs = self.rewards[a].iter().zip(&self.rewards[b]);
        let (mut n, mut sum, mut squares) = (0.0, 0.0, PRIOR_VARIANCE);
        for (a, b) in pairs {
            let difference = a - b;
            n += 1.0;
            sum += difference;
            squares += difference * difference;
        }
        if n < 1.0 {
            return (0.0, 1.0);
        }
        let mean = sum / n;
        (mean, ((squares / n - mean * mean).max(0.0) / n).sqrt())
    }

    /// The open answer with the best mean reward, the earlier on a tie.
    fn leader(&self) -> usize {
        let mean = |answer: usize| {
            let rewards = &self.rewards[answer];
            let n = u32::try_from(rewards.len()).map_or(1.0, |n| f64::from(n.max(1)));
            rewards.iter().sum::<f64>() / n
        };
        let mut open = self.open.clone();
        open.sort_unstable();
        open.into_iter()
            .reduce(|best, at| if mean(at) > mean(best) { at } else { best })
            .unwrap_or(0)
    }

    /// Ends a round: answers clearly behind the leader drop out, then the furthest behind while more race than
    /// [`FIELD`] lets, and the race is over when one is left or nothing is left to win.
    fn drop_out(&mut self, spent: f64) {
        let leader = self.leader();
        if self.rewards[leader].len() >= LEAST_ROUNDS {
            let keep: Vec<usize> = self
                .open
                .iter()
                .copied()
                .filter(|at| {
                    let (mean, error) = self.lead(leader, *at);
                    *at == leader || mean <= CLEAR * error
                })
                .collect();
            self.open = keep;
        }
        let most = FIELD
            .iter()
            .filter(|(from, _)| spent >= *from)
            .map(|(_, most)| *most)
            .next_back()
            .unwrap_or(usize::MAX);
        while self.open.len() > most {
            // The heuristic answer stays: what replaces it is measured against it.
            let last = self
                .open
                .iter()
                .copied()
                .filter(|at| *at != leader && *at != 0)
                .max_by(|a, b| self.lead(leader, *a).0.total_cmp(&self.lead(leader, *b).0));
            let Some(last) = last else { break };
            self.open.retain(|at| *at != last);
        }
        let nothing_to_win = self.open.contains(&0)
            && self.rewards[0].len() >= 2 * LEAST_ROUNDS
            && self.open.iter().filter(|at| **at != 0).all(|at| {
                let (mean, error) = self.lead(*at, 0);
                mean + CLEAR * error < NOTHING_TO_WIN
            });
        self.over = self.open.len() < 2 || nothing_to_win;
    }

    /// The answer to play: the leader when it beats the heuristic answer by `trust` and `doubt` standard errors of
    /// their difference, else the heuristic answer; `None` before the first round.
    pub(crate) fn pick(&self, trust: f64, doubt: f64) -> Option<usize> {
        if self.rewards.iter().all(Vec::is_empty) {
            return None;
        }
        let leader = self.leader();
        if leader == 0 {
            return Some(0);
        }
        let (mean, error) = self.lead(leader, 0);
        Some(if mean > trust + doubt * error {
            leader
        } else {
            0
        })
    }
}

#[cfg(test)]
mod tests {
    //! Goal: answers that differ little in worlds that differ much are told apart in a few rounds, clear losers drop
    //! out, and the heuristic answer stands unless it is beaten by the margin asked for.
    use rstest::rstest;

    use super::*;

    /// Plays a race of answers worth `edges` over the shared luck of each world, for at most `rounds` rounds; the
    /// answer picked and the rollouts it took.
    fn run(edges: &[f64], rounds: u32, trust: f64) -> (usize, u32) {
        let order: Vec<usize> = (0..edges.len()).collect();
        let mut race = Race::new(&order);
        let mut played = 0;
        let most = rounds * u32::try_from(edges.len()).unwrap();
        while let Some((answer, round)) = race.next()
            && played < most
        {
            // The world's luck swings far more than the answers differ.
            let luck = 0.5 + 0.4 * f64::from(round * 7919).sin();
            let own = 0.02 * f64::from(round * 31 + u32::try_from(answer).unwrap() * 17).sin();
            played += 1;
            race.score(
                luck + own + edges[answer],
                f64::from(played) / f64::from(most),
            );
        }
        (race.pick(trust, 1.0).unwrap(), played)
    }

    #[rstest]
    #[case::a_better_one(&[0.0, 0.05, -0.05], 0.0, 1)]
    #[case::the_heuristic_one(&[0.0, -0.05, -0.1], 0.0, 0)]
    #[case::better_but_not_by_the_trust(&[0.0, 0.05, -0.05], 0.1, 0)]
    #[case::all_alike(&[0.0, 0.0, 0.0], 0.05, 0)]
    fn small_edges_show_under_big_shared_luck(
        #[case] edges: &[f64],
        #[case] trust: f64,
        #[case] expected: usize,
    ) {
        let (picked, _) = run(edges, 24, trust);
        assert_eq!(picked, expected);
    }

    #[test]
    fn a_race_with_a_clear_winner_ends_early() {
        let (picked, played) = run(&[0.0, 0.3], 200, 0.0);
        assert_eq!(picked, 1);
        assert!(played < 40, "{played} rollouts for a clear lead");
    }

    #[test]
    fn a_long_field_narrows_as_the_budget_goes() {
        let mut race = Race::new(&(0..12).collect::<Vec<_>>());
        for spent in [0.1, 0.2, 0.35, 0.55, 0.75] {
            while !race.score(0.5, spent) {}
        }
        assert_eq!(race.open.len(), 2);
        assert!(
            race.open.contains(&0),
            "the heuristic answer stays to be compared with"
        );
    }
}
