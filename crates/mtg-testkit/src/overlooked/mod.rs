//! The finder of overlooked moves: at decisions sampled from bot games it compares the bot's answer with a wide set of
//! legal ones made from the engine's options, by who wins the games played on from each, and names what won more often,
//! by how much and why the bot did not play it. `examples/bot_gaps.rs` runs it over games of every kind.
//!
//! No part of the verdict comes from the bots' evaluation or their lists of candidates: [`wide()`] makes the answers,
//! [`judge()`] plays them on to the end of the game in the same redealt worlds and proves the winner in fresh ones. The
//! policy that plays on is the bots', so a move that only a stronger player could use is not found, and one that
//! mends a later mistake of the policy is.

pub mod cause;
pub mod judge;
pub mod kinds;
pub mod playout;
pub mod plight;
pub mod report;
pub mod sample;
pub mod show;
pub mod wide;

use mtg_engine::Engine;

pub use cause::Cause;
pub use judge::{Care, Finalist, Gain, Judged, judge};
pub use playout::{Bounds, Policy};
pub use plight::Plight;
pub use sample::{Sort, Spot};
pub use wide::wide;

use crate::brain::Settings;

impl Care {
    /// A comparison that takes some ten seconds in a duel and a minute in a pod: the field is narrowed by the plainest
    /// games, the winner proven by quick ones. What it finds is worth a look by Normal's games ([`Care::sure`]).
    pub fn usual() -> Care {
        Care {
            field: 24,
            screen: Policy::Plain,
            ahead: 3,
            rounds: vec![(4, 10), (8, 5), (16, 2), (24, 1)],
            proof: Policy::Quick,
            looks: vec![12, 24, 48, 96],
            bounds: Bounds {
                answers: 6_000,
                turns: 80,
                permanents: 160,
            },
            seconds: 40.0,
        }
    }

    /// The comparison of one answer with the bot's over `worlds` new worlds, Normal at every seat, whatever it takes.
    pub fn sure(worlds: usize) -> Care {
        Care {
            field: 1,
            rounds: Vec::new(),
            proof: Policy::Bots(Settings::NORMAL.untimed()),
            looks: vec![worlds],
            seconds: f64::INFINITY,
            ..Care::usual()
        }
    }
}

/// A move that was ahead of the bot's.
#[derive(Debug, Clone)]
pub struct Overlooked {
    /// The move in words.
    pub answer: String,
    /// The kind of move ([`kinds::kind`]).
    pub kind: String,
    /// Why the bot did not play it.
    pub cause: Cause,
    /// What it gains.
    pub finalist: Finalist,
    /// What the evaluation says it gains ([`cause::opinion`]).
    pub opinion: [Option<f64>; 2],
}

/// One decision looked at.
#[derive(Debug, Clone)]
pub struct Examined {
    /// The answer's number in its game.
    pub nth: usize,
    /// The turn.
    pub turn: u32,
    /// The sort of decision.
    pub sort: Sort,
    /// The decisions of the game it stands for.
    pub weight: f64,
    /// What stood out at a table of several opponents.
    pub plight: Option<Plight>,
    /// What the bot did, in words.
    pub chosen: String,
    /// Different legal answers found.
    pub found: usize,
    /// Games played on.
    pub played: usize,
    /// How many of those in the fresh worlds came to no end.
    pub undecided: usize,
    /// Whether the race was given up for its cost.
    pub given_up: bool,
    /// How the seat stood on average at the end of the race after the bot's own answer, 1 for a won game.
    pub base: f64,
    /// The move that was ahead, if any.
    pub better: Option<Overlooked>,
}

/// Looks at `spot`: the wide set of answers, the race among them, the proof of the winner and why the bot did not play it;
/// `seed` draws the worlds. `None` when no decision is pending.
pub fn examine(spot: &Spot, care: &Care, seed: u64) -> Option<Examined> {
    let engine: &Engine = &spot.engine;
    let decision = engine.decision()?.clone();
    let seat = decision.player;
    // What may be answered is asked of a table the seat could imagine, not of the real one.
    let table = judge::redealt(engine, seat, seed, 0);
    let wide = wide(&table, &decision, &spot.chosen, care.field, seed);
    let judged = if wide.answers.len() < 2 {
        Judged::default()
    } else {
        judge(engine, seat, &wide.answers, care, seed)
    };
    let better = judged.finalist.and_then(|finalist| {
        let answer = wide.answers.get(finalist.at)?;
        let opinion = cause::opinion(engine, seat, &spot.chosen, answer, seed);
        Some(Overlooked {
            answer: show::words(engine, answer),
            kind: kinds::kind(engine, &decision, &spot.chosen, answer),
            cause: cause::cause(engine, &decision, answer, &spot.tried, opinion),
            finalist,
            opinion,
        })
    });
    Some(Examined {
        nth: spot.nth,
        turn: engine.state().turn().number(),
        sort: spot.sort,
        weight: spot.weight,
        plight: Plight::of(engine, seat),
        chosen: show::words(engine, &spot.chosen),
        found: wide.found,
        played: judged.played,
        undecided: judged.undecided,
        given_up: judged.given_up,
        base: judged.base,
        better,
    })
}
