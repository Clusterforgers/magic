//! Which of many answers wins more often than the one a bot gave. Every answer is played on in the same redealt worlds,
//! so two are compared by their differences; answers clearly behind drop out, and those left are played again in worlds
//! the choice did not see, since the best of many noisy ones looks good by luck. The race plays a few rounds of the table
//! on and asks who stands better; the proof plays to the end of the game and asks who won.

use std::time::Instant;

use mtg_core::ids::PlayerId;
use mtg_engine::Engine;
use mtg_engine::decision::Answer;

use super::playout::{Bounds, Ended, Policy, play_on};

/// How much a comparison may cost.
#[derive(Debug, Clone, PartialEq)]
pub struct Care {
    /// Answers compared with the bot's, at most.
    pub field: usize,
    /// Who plays on while the field is narrowed.
    pub screen: Policy,
    /// The rounds of the table a game is played on for while the field is narrowed, then told by who stands better.
    pub ahead: u32,
    /// The worlds after which at most so many others are still compared, in rising order; the last ends the race. None
    /// where there is no race: the first of the others is the finalist.
    pub rounds: Vec<(usize, usize)>,
    /// Who plays on in the fresh worlds.
    pub proof: Policy,
    /// The fresh worlds after which a finalist that no longer looks better is given up, in rising order; the last ends
    /// the comparison.
    pub looks: Vec<usize>,
    /// Where a game played on stops.
    pub bounds: Bounds,
    /// The seconds after which a race is given up, and the proof ends with the worlds it has; a crowded table costs
    /// more than it tells. Infinite where the same answer has to come out again.
    pub seconds: f64,
}

/// The standard errors by which an answer behind the bot's drops out of the race.
const CLEAR: f64 = 2.0;

/// The worlds after which answers that never came out differently are taken for equal.
const SAME: usize = 4;

/// The standard errors a finalist has to stay ahead by at each look at the fresh worlds.
const HOPE: f64 = 0.5;

/// The standard errors by which a finalist has to win in the fresh worlds to be a finding.
pub const PROVEN: f64 = 2.5;

/// The least gain worth a finding: two games in a hundred.
pub const LEAST_GAIN: f64 = 0.02;

/// What a mean difference is based on: a few equal worlds prove little, so one of this square counts beside them.
const PRIOR_SQUARE: f64 = 0.04;

/// Gains over the bot's answer, world by world.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct Gain {
    /// Worlds compared.
    pub worlds: usize,
    sum: f64,
    squares: f64,
}

impl Gain {
    /// Counts one more world.
    pub fn add(&mut self, difference: f64) {
        self.worlds += 1;
        self.sum += difference;
        self.squares += difference * difference;
    }

    /// A gain of `mean` with the standard error `error` over `worlds`, as a report tells it.
    pub fn told(worlds: usize, mean: f64, error: f64) -> Gain {
        let n = count(worlds);
        Gain {
            worlds,
            sum: mean * n,
            squares: (n * (mean * mean + error * error * n) - PRIOR_SQUARE).max(0.0),
        }
    }

    /// The mean difference.
    pub fn mean(&self) -> f64 {
        if self.worlds == 0 {
            0.0
        } else {
            self.sum / count(self.worlds)
        }
    }

    /// Its standard error.
    pub fn error(&self) -> f64 {
        if self.worlds == 0 {
            return 1.0;
        }
        let n = count(self.worlds);
        let mean = self.mean();
        (((self.squares + PRIOR_SQUARE) / n - mean * mean).max(0.0) / n).sqrt()
    }

    /// Whether a finding compared again won there beyond luck.
    pub fn holds(&self) -> bool {
        self.mean() >= 1.96 * self.error()
    }

    /// Whether the gain is there beyond luck and worth a finding.
    pub fn proven(&self) -> bool {
        self.mean() >= LEAST_GAIN && self.mean() >= PROVEN * self.error()
    }
}

/// A small count as a float.
pub(super) fn count(n: usize) -> f64 {
    f64::from(u32::try_from(n).unwrap_or(u32::MAX))
}

/// An answer that won the race, with what it gains over the bot's.
#[derive(Debug, Clone, PartialEq)]
pub struct Finalist {
    /// Its place among the answers compared.
    pub at: usize,
    /// Its gain while it was chosen: better than it is, being the best of many.
    pub race: Gain,
    /// Its gain in the fresh worlds, in the share of the opponents outlasted.
    pub fresh: Gain,
    /// Its gain there in games won.
    pub wins: Gain,
}

/// What a comparison found.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Judged {
    /// The answer that beat the bot's in the race, retested; none when none was ahead.
    pub finalist: Option<Finalist>,
    /// How the seat stood on average at the end of the race after the bot's own answer, 1 for a won game.
    pub base: f64,
    /// Games played on.
    pub played: usize,
    /// How many of those in the fresh worlds came to no end.
    pub undecided: usize,
    /// Whether the race took too long and named no answer.
    pub given_up: bool,
}

/// The seed of the redealt world number `world` of the comparison `key`.
fn deal(key: u64, world: usize) -> u64 {
    let world = u64::try_from(world).unwrap_or(0) + 1;
    key ^ world.wrapping_mul(0x9E37_79B9_7F4A_7C15)
}

/// The world number `world` of the comparison `key`: the table as `seat` knows it, the rest dealt anew.
pub fn redealt(engine: &Engine, seat: PlayerId, key: u64, world: usize) -> Engine {
    let mut table = engine.clone();
    table.redeal(seat, deal(key, world));
    table
}

/// The worlds of the proof are counted from here, so that no race sees one.
const FRESH: usize = 1 << 20;

/// Compares the first of `answers`, the one `seat` gave to the decision pending in `engine`, with the others.
pub fn judge(engine: &Engine, seat: PlayerId, answers: &[Answer], care: &Care, key: u64) -> Judged {
    let mut judged = Judged::default();
    let begun = Instant::now();
    let late = |times: f64| begun.elapsed().as_secs_f64() > times * care.seconds;
    let mut given_up = false;
    let seats = u32::try_from(engine.state().players().len()).unwrap_or(2);
    let near = Bounds {
        turns: care.ahead * seats,
        ..care.bounds
    };
    let play = |world: usize, at: usize, policy: Policy, bounds: Bounds| -> Option<Ended> {
        let table = redealt(engine, seat, key, world);
        play_on(
            table,
            answers.get(at)?.clone(),
            seat,
            policy,
            deal(key, world),
            bounds,
        )
    };
    let mut open: Vec<(usize, Gain)> = (1..answers.len()).map(|at| (at, Gain::default())).collect();
    let mut base = Gain::default();
    let (mut played, mut undecided) = (0, 0);
    let mut count_game = |ended: Ended| {
        played += 1;
        ended
    };
    let mut from = 0;
    for (until, keep) in &care.rounds {
        for world in from..*until {
            given_up |= late(1.0);
            if given_up {
                break;
            }
            let Some(own) = play(world, 0, care.screen, near).map(&mut count_game) else {
                continue;
            };
            base.add(own.standing);
            for (at, gain) in &mut open {
                if let Some(other) = play(world, *at, care.screen, near).map(&mut count_game) {
                    gain.add(other.standing - own.standing);
                }
            }
        }
        from = *until;
        if given_up {
            open.clear();
        }
        // A game that is won or lost whatever is answered tells nothing for more worlds.
        if from >= SAME && open.iter().all(|(_, gain)| gain.squares == 0.0) {
            break;
        }
        open.retain(|(_, gain)| gain.mean() + CLEAR * gain.error() > LEAST_GAIN);
        open.sort_by(|a, b| b.1.mean().total_cmp(&a.1.mean()));
        open.truncate(*keep);
        if open.is_empty() {
            break;
        }
    }
    let ahead = |(_, gain): &&(usize, Gain)| gain.worlds == 0 || gain.mean() > gain.error();
    let best = open.first().filter(ahead).copied();
    let finalist = best.map(|(at, race)| {
        let (mut fresh, mut wins) = (Gain::default(), Gain::default());
        let mut from = 0;
        for until in &care.looks {
            for world in from..*until {
                let own = play(FRESH + world, 0, care.proof, care.bounds).map(&mut count_game);
                let other = play(FRESH + world, at, care.proof, care.bounds).map(&mut count_game);
                if let (Some(own), Some(other)) = (own, other) {
                    undecided += usize::from(!own.decided) + usize::from(!other.decided);
                    fresh.add(other.share - own.share);
                    let won = |ended: Ended| f64::from(u8::from(ended.won));
                    wins.add(won(other) - won(own));
                }
            }
            from = *until;
            if fresh.mean() < HOPE * fresh.error() || late(3.0) {
                break;
            }
        }
        Finalist {
            at,
            race,
            fresh,
            wins,
        }
    });
    judged.base = base.mean();
    judged.played = played;
    judged.undecided = undecided;
    judged.given_up = given_up;
    judged.finalist = finalist;
    judged
}

#[cfg(test)]
mod tests {
    //! Goal: a gain is proven by its size against its error alone, a few lucky worlds prove nothing, and a report that
    //! is read back tells the same mean and error.
    use rstest::rstest;

    use super::*;

    #[rstest]
    #[case::always(&[(1.0, 12)], true)]
    #[case::three_lucky_worlds(&[(1.0, 1), (0.0, 2)], false)]
    #[case::even(&[(1.0, 30), (-1.0, 30)], false)]
    #[case::a_third_more(&[(1.0, 40), (0.0, 60)], true)]
    #[case::too_small_to_matter(&[(0.01, 500)], false)]
    #[case::worse(&[(-1.0, 40)], false)]
    fn a_gain_is_proven_beyond_luck(#[case] worlds: &[(f64, usize)], #[case] proven: bool) {
        let mut gain = Gain::default();
        for (difference, times) in worlds {
            (0..*times).for_each(|_| gain.add(*difference));
        }
        assert_eq!(gain.proven(), proven, "{} ± {}", gain.mean(), gain.error());
        let told = Gain::told(gain.worlds, gain.mean(), gain.error());
        assert!((told.mean() - gain.mean()).abs() < 1e-9);
        assert!((told.error() - gain.error()).abs() < 1e-6);
    }
}
