//! What a table of four looks like from the seat that decides: whether two others together could kill it on their next
//! turns, and whether one of the others is about to win.

use mtg_core::ids::PlayerId;
use mtg_engine::Engine;

use crate::brain::eval::pressure;
use crate::brain::seen::Seen;
use crate::brain::threat::{chances, danger};

/// What stands out at a table of several opponents.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Plight {
    /// One of the others is far likelier to win than everybody else together.
    Leader,
    /// The next attacks of two others together kill the seat.
    Exposed,
    /// Nothing of the kind.
    Open,
}

/// The chance to win from which a player is about to.
const LEADS: f64 = 0.6;

impl Plight {
    /// Its name in a log.
    pub const fn name(self) -> &'static str {
        match self {
            Plight::Leader => "leader",
            Plight::Exposed => "exposed",
            Plight::Open => "open",
        }
    }

    /// The plight of `seat` in `engine`; none in a duel. A leader comes first, as they are often one of the two.
    pub fn of(engine: &Engine, seat: PlayerId) -> Option<Plight> {
        let seen = Seen::new(engine.state(), seat);
        let bodies = seen.bodies();
        let own = seen.team_of(seat);
        let mut teams: Vec<u32> = Vec::new();
        for player in seen.opponents() {
            let team = seen.team_of(player);
            if seen.is_alive(player) && !teams.contains(&team) {
                teams.push(team);
            }
        }
        if teams.len() < 2 {
            return None;
        }
        let alive = seen.alive();
        let dangers: Vec<f64> = alive
            .iter()
            .map(|player| danger(&seen, *player, &bodies))
            .collect();
        let leads = (alive.iter().zip(chances(&dangers)))
            .any(|(player, chance)| !seen.is_teammate(*player) && chance >= LEADS);
        if leads {
            return Some(Plight::Leader);
        }
        let mut hits: Vec<i32> = teams
            .iter()
            .map(|team| pressure(&seen, &bodies, *team, own))
            .collect();
        hits.sort_unstable_by_key(|hit| std::cmp::Reverse(*hit));
        let two: i32 = hits.iter().take(2).sum();
        Some(if two >= seen.life(seat) {
            Plight::Exposed
        } else {
            Plight::Open
        })
    }
}

#[cfg(test)]
mod tests {
    //! Goal: a table of four is told apart by who could kill the seat together and by who is about to win; a duel has no
    //! such reading.
    #![allow(clippy::unwrap_used)]
    use mtg_core::ids::PlayerId;
    use rstest::rstest;

    use super::*;
    use crate::cards::keyworded_creature;
    use crate::scenario::{Scenario, ready};

    #[rstest]
    #[case::a_duel(2, &[(1, 9)], 5, None)]
    #[case::nobody(4, &[], 20, Some(Plight::Open))]
    #[case::one_strong(4, &[(1, 4)], 20, Some(Plight::Open))]
    #[case::two_together(4, &[(1, 5), (2, 5)], 10, Some(Plight::Exposed))]
    #[case::two_not_enough(4, &[(1, 5), (2, 5)], 11, Some(Plight::Open))]
    #[case::a_leader(4, &[(1, 9), (1, 9), (1, 9), (1, 9), (1, 9), (1, 9), (1, 9), (1, 9)], 200, Some(Plight::Leader))]
    fn the_table_is_read(
        #[case] players: usize,
        #[case] creatures: &[(usize, i32)],
        #[case] life: i32,
        #[case] expected: Option<Plight>,
    ) {
        let mut scenario = Scenario::new(players).life(0, life);
        for (owner, size) in creatures {
            let body = keyworded_creature("Brute", 0, &[], *size, *size, &[]);
            scenario = scenario.battlefield(*owner, [ready(body)]);
        }
        let engine = scenario.build().unwrap();
        assert_eq!(Plight::of(&engine, PlayerId::from_index(0)), expected);
    }
}
