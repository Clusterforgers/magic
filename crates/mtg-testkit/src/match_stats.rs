//! Statistics of bot matches as chess engines test them: Elo from a score, its 95% interval, and a sequential
//! probability ratio test (SPRT) that stops a match once it is significant.

/// The Elo difference a score (0 to 1) stands for, clamped to ±800 for a sweep.
pub fn elo(score: f64) -> f64 {
    let score = score.clamp(0.009_9, 0.990_1);
    -400.0 * (1.0 / score - 1.0).log10()
}

/// The expected score of a side `elo` points stronger.
pub fn score_of(elo: f64) -> f64 {
    1.0 / (1.0 + 10f64.powf(-elo / 400.0))
}

/// The mean score per game and its variance over `wins`, `draws` and `losses`.
fn mean_variance(wins: u64, draws: u64, losses: u64) -> Option<(f64, f64, f64)> {
    let games = wins + draws + losses;
    if games == 0 {
        return None;
    }
    let n = count(games);
    let mean = (count(wins) + 0.5 * count(draws)) / n;
    let variance = (count(wins) * (1.0 - mean).powi(2)
        + count(draws) * (0.5 - mean).powi(2)
        + count(losses) * mean.powi(2))
        / n;
    Some((n, mean, variance))
}

/// The Elo difference's 95% interval over `wins`, `draws` and `losses`.
pub fn elo_interval(wins: u64, draws: u64, losses: u64) -> (f64, f64) {
    let Some((n, mean, variance)) = mean_variance(wins, draws, losses) else {
        return (-800.0, 800.0);
    };
    let spread = 1.96 * (variance / n).sqrt();
    (elo(mean - spread), elo(mean + spread))
}

/// A sequential probability ratio test of H0 (the strong side is `elo0` stronger) against H1 (`elo1` stronger), with
/// the generalized log-likelihood ratio over win, draw and loss counts.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Sprt {
    elo0: f64,
    elo1: f64,
    lower: f64,
    upper: f64,
}

/// Games before the test may stop: a few games give a variance too rough to trust.
const LEAST_GAMES: u64 = 16;

impl Sprt {
    /// The test of `elo0` against `elo1` with false-positive rate `alpha` and false-negative rate `beta`.
    pub fn new(elo0: f64, elo1: f64, alpha: f64, beta: f64) -> Sprt {
        Sprt {
            elo0,
            elo1,
            lower: (beta / (1.0 - alpha)).ln(),
            upper: ((1.0 - beta) / alpha).ln(),
        }
    }

    /// The log-likelihood ratio of H1 over H0 after `wins`, `draws` and `losses`.
    pub fn llr(&self, wins: u64, draws: u64, losses: u64) -> f64 {
        let Some((n, mean, variance)) = mean_variance(wins, draws, losses) else {
            return 0.0;
        };
        self.ratio(n, mean, variance.max(1e-3))
    }

    /// The log-likelihood ratio of `n` results with this mean score and variance.
    fn ratio(&self, n: f64, mean: f64, variance: f64) -> f64 {
        let (s0, s1) = (score_of(self.elo0), score_of(self.elo1));
        n * (s1 - s0) * (2.0 * mean - s0 - s1) / (2.0 * variance)
    }

    /// `Some(true)` once H1 is accepted, `Some(false)` once H0 is, `None` while the match must go on.
    pub fn decide(&self, wins: u64, draws: u64, losses: u64) -> Option<bool> {
        if wins + draws + losses < LEAST_GAMES {
            return None;
        }
        self.verdict(self.llr(wins, draws, losses))
    }

    /// The hypothesis a log-likelihood ratio accepts, if any.
    fn verdict(&self, llr: f64) -> Option<bool> {
        if llr >= self.upper {
            Some(true)
        } else if llr <= self.lower {
            Some(false)
        } else {
            None
        }
    }
}

/// The scores of a match's deals, each played twice with the sides swapped: a deal's two games share its cards, so the
/// spread of the deals' scores is far below that of as many single games, and the test ends sooner (the pentanomial
/// model of chess engine matches).
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct Pairs {
    deals: u64,
    sum: f64,
    squares: f64,
}

/// Deals before a test on pairs may stop.
const LEAST_DEALS: u64 = 12;

impl Pairs {
    /// Adds a deal whose games gave the strong side `score` points on average (0 to 1).
    pub fn add(&mut self, score: f64) {
        self.deals += 1;
        self.sum += score;
        self.squares += score * score;
    }

    /// The deals played both ways.
    pub const fn deals(&self) -> u64 {
        self.deals
    }

    /// The mean score of a deal and its variance; none before the first deal.
    fn mean_variance(&self) -> Option<(f64, f64, f64)> {
        if self.deals == 0 {
            return None;
        }
        let n = count(self.deals);
        let mean = self.sum / n;
        Some((n, mean, (self.squares / n - mean * mean).max(0.0)))
    }

    /// The mean score with half the width of its 95% interval.
    pub fn score(&self) -> (f64, f64) {
        self.mean_variance()
            .map_or((0.5, 0.5), |(n, mean, variance)| {
                (mean, 1.96 * (variance / n).sqrt())
            })
    }

    /// The log-likelihood ratio of `sprt`'s H1 over its H0.
    pub fn llr(&self, sprt: &Sprt) -> f64 {
        self.mean_variance().map_or(0.0, |(n, mean, variance)| {
            sprt.ratio(n, mean, variance.max(0.01))
        })
    }

    /// What `sprt` accepts on these deals ([`Sprt::decide`]).
    pub fn decide(&self, sprt: &Sprt) -> Option<bool> {
        if self.deals < LEAST_DEALS {
            return None;
        }
        sprt.verdict(self.llr(sprt))
    }
}

/// A game count as a float.
fn count(n: u64) -> f64 {
    // Exact below 2^53 games.
    #[allow(clippy::cast_precision_loss)]
    let n = n as f64;
    n
}

#[cfg(test)]
mod tests {
    //! Goal: Elo and its interval follow the score, and the SPRT accepts the hypothesis the results come from.
    use rstest::rstest;

    use super::*;

    #[rstest]
    #[case(0.5, 0.0)]
    #[case(0.64, 100.0)]
    #[case(0.76, 200.0)]
    fn elo_follows_the_score(#[case] score: f64, #[case] expected: f64) {
        assert!((elo(score) - expected).abs() < 3.0);
        assert!((score_of(elo(score)) - score).abs() < 1e-9);
    }

    #[rstest]
    #[case(30, 10, 20)]
    #[case(100, 0, 100)]
    #[case(5, 5, 1)]
    fn the_interval_holds_the_estimate(#[case] wins: u64, #[case] draws: u64, #[case] losses: u64) {
        let games = wins + draws + losses;
        let score = (count(wins) + 0.5 * count(draws)) / count(games);
        let (low, high) = elo_interval(wins, draws, losses);
        assert!(low < elo(score) && elo(score) < high);
    }

    #[rstest]
    #[case::mostly_split_deals(70, 25, 5, Some(true))]
    #[case::even(250, 30, 30, Some(false))]
    #[case::too_few(6, 5, 0, None)]
    fn deals_played_both_ways_tell_more_than_their_games(
        #[case] split: u64,
        #[case] won: u64,
        #[case] lost: u64,
        #[case] expected: Option<bool>,
    ) {
        let mut pairs = Pairs::default();
        for (deals, score) in [(split, 0.5), (won, 1.0), (lost, 0.0)] {
            for _ in 0..deals {
                pairs.add(score);
            }
        }
        let sprt = Sprt::new(0.0, 50.0, 0.05, 0.05);
        assert_eq!(pairs.decide(&sprt), expected);
        let games = sprt.llr(2 * won + split, 0, 2 * lost + split);
        assert!(pairs.llr(&sprt).abs() >= games.abs());
        let (mean, half) = pairs.score();
        assert!((0.0..=1.0).contains(&mean) && half < 0.5);
    }

    #[rstest]
    #[case::clearly_stronger(700, 300, Some(true))]
    #[case::even(500, 500, Some(false))]
    #[case::too_few(9, 3, None)]
    fn the_test_accepts_what_the_results_show(
        #[case] wins: u64,
        #[case] losses: u64,
        #[case] expected: Option<bool>,
    ) {
        let sprt = Sprt::new(0.0, 50.0, 0.05, 0.05);
        assert_eq!(sprt.decide(wins, 0, losses), expected);
    }
}
