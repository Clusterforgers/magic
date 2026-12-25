//! The playing style: a few axes, each a number between two named poles, from the facts of a player's games.
//!
//! Each axis is measured per game against fixed marks, averaged over the games with the weight each carries, and pulled
//! to the middle while the games are few. How sure it is falls with the spread between the games.

use mtg_protocol::rest::{StatKey, StatsStyle, StyleKey, StyleValue};

use crate::facts::{GameFacts, SeatFacts};

/// How many games it takes before a style shows.
pub const GAMES_FOR_A_STYLE: u32 = 5;

/// Games' worth of the middle that every value is mixed with.
const PULL: f64 = 4.0;

/// Every axis, in the order of [`StyleKey`].
const AXES: [StyleKey; 5] = [
    StyleKey::Attack,
    StyleKey::Pace,
    StyleKey::Focus,
    StyleKey::Answers,
    StyleKey::Size,
];

/// The reading at -100 and at 100 of an axis; the middle lies where bots of the usual level play at tables of four.
const fn marks(axis: StyleKey) -> (f64, f64) {
    match axis {
        // The share of the creatures that could attack and did.
        StyleKey::Attack => (0.2, 1.0),
        // The own turn the average point of damage falls on.
        StyleKey::Pace => (12.5, 6.5),
        // How uneven the attacks fall on the opponents: 0 as an even split, 1 all on one.
        StyleKey::Focus => (0.0, 0.75),
        // The share of answers among answers and threats.
        StyleKey::Answers => (0.0, 0.5),
        // The size of a hit, as its logarithm to base 2: 1 damage and 6.
        StyleKey::Size => (0.0, 2.6),
    }
}

fn number(value: i32) -> f64 {
    f64::from(value.max(0))
}

/// The reading of `axis` in one game and how much of a game it is worth (0 to 1); `None` where the game shows nothing.
fn reading(axis: StyleKey, seat: &SeatFacts) -> Option<(f64, f64)> {
    let of = |key| number(seat.value(key));
    // A reading that rests on `seen` chances out of the `full` a whole game gives.
    let share =
        |part: f64, all: f64, full: f64| (all > 0.0).then(|| (part / all, (all / full).min(1.0)));
    match axis {
        StyleKey::Attack => {
            let attacks = of(StatKey::Attacks);
            share(attacks, attacks + of(StatKey::AttacksLeft), 8.0)
        }
        StyleKey::Pace => share(
            f64::from(seat.style.damage_turns),
            of(StatKey::DamageToPlayers),
            20.0,
        ),
        StyleKey::Focus => {
            // Opponents that were out before the first attack are no choice.
            let there: Vec<(f64, f64)> = seat
                .against
                .iter()
                .filter(|one| one.attacks_all > 0)
                .map(|one| (f64::from(one.attacks), f64::from(one.attacks_even) / 1000.0))
                .collect();
            let attacks: f64 = there.iter().map(|(attacks, _)| attacks).sum();
            let even: f64 = there.iter().map(|(_, even)| even).sum();
            // With one opponent there is nobody to choose, and one creature is always sent at one player.
            if there.len() < 2 || attacks < 3.0 {
                return None;
            }
            let beyond: f64 = there
                .iter()
                .map(|(attacks, even)| (attacks - even).max(0.0))
                .sum();
            // All on one of k opponents puts (k - 1) / k of the attacks beyond the even split.
            let most = attacks - even / f64::from(u32::try_from(there.len()).ok()?);
            share(beyond, most, 8.0)
        }
        StyleKey::Answers => {
            let answers = of(StatKey::Counterspells) + of(StatKey::Removal);
            let threats = of(StatKey::CreatureSpells) + of(StatKey::PlaneswalkerSpells);
            share(answers, answers + threats, 8.0)
        }
        StyleKey::Size => {
            let hits = f64::from(seat.style.hits);
            (hits > 0.0).then(|| {
                let size = of(StatKey::CombatDamage) / hits;
                (size.max(1.0).log2(), (hits / 6.0).min(1.0))
            })
        }
    }
}

/// Where one game of `seat` stands on `axis`, from -1 to 1, and the weight it carries; `None` where it shows nothing.
pub fn axis_of_game(axis: StyleKey, seat: &SeatFacts) -> Option<(f64, f64)> {
    let (reading, weight) = reading(axis, seat)?;
    let (low, high) = marks(axis);
    let place = 2.0 * (reading - low) / (high - low) - 1.0;
    Some((place.clamp(-1.0, 1.0), weight))
}

/// The value of `axis` over games; `None` where none of them shows it.
fn value(axis: StyleKey, games: &[(&GameFacts, usize)]) -> Option<StyleValue> {
    let seen: Vec<(f64, f64)> = games
        .iter()
        .filter_map(|(game, seat)| axis_of_game(axis, game.seats.get(*seat)?))
        .collect();
    let weight: f64 = seen.iter().map(|(_, weight)| weight).sum();
    if weight <= 0.0 {
        return None;
    }
    let mean = seen.iter().map(|(at, weight)| at * weight).sum::<f64>() / weight;
    let spread = (seen
        .iter()
        .map(|(at, weight)| weight * (at - mean).powi(2))
        .sum::<f64>()
        / weight)
        .sqrt();
    let pulled = mean * weight / (weight + PULL);
    // The side is sure when the value is many standard errors from the middle; the pull stands in for a few games of
    // the widest spread, so three games that agree by chance are not sure.
    let error = ((spread * spread * weight + PULL * 0.25) / (weight + PULL) / weight).sqrt();
    let sure = (pulled.abs() / (2.0 * error)).min(1.0);
    Some(StyleValue {
        key: axis,
        value: percent(pulled),
        sure: percent(sure).unsigned_abs(),
        games: u32::try_from(seen.len()).unwrap_or(u32::MAX),
    })
}

/// A share as whole hundredths.
#[allow(clippy::cast_possible_truncation)] // Between -100 and 100 by construction.
fn percent(share: f64) -> i32 {
    (share.clamp(-1.0, 1.0) * 100.0).round() as i32
}

/// The style of the player who sat at the given seat of each game; no axis before [`GAMES_FOR_A_STYLE`] games show it.
pub fn style(games: &[(&GameFacts, usize)]) -> StatsStyle {
    let mut axes: Vec<StyleValue> = AXES
        .into_iter()
        .filter_map(|axis| value(axis, games))
        .filter(|axis| axis.games >= GAMES_FOR_A_STYLE)
        .collect();
    axes.sort_by_key(|axis| (std::cmp::Reverse(axis.sure), axis.key));
    StatsStyle {
        needed: GAMES_FOR_A_STYLE,
        axes,
    }
}
