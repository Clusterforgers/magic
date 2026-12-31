//! Who wins from here: the chance of each side as a model fitted to the results of bot games foretells it from what the
//! seat may know (`docs/bots.md`, The model of who wins).

pub mod net;
pub mod read;

use std::sync::OnceLock;

use mtg_core::ids::PlayerId;

pub use net::Model;
pub use read::{NAMES, READS, Side, Table, read};

use super::eval::Place;
use super::seen::{Body, Seen};
use super::threat::DANGER_SCALE;

/// The weights `examples/who_wins` fitted.
const WEIGHTS: &str = include_str!("weights.txt");
/// The points of the evaluation that make the seat as likely again as the others to win, Euler's number times: at the end
/// of a playout as many as the tree search's own scale, so that its reward is the model's chance moved to an even one at
/// the root; elsewhere as many as the evaluation itself takes, because plays are weighed against costs in its points.
const POINTS: [f64; 2] = [25.0, 40.0];
/// The danger of a side whose score is that of the likeliest one.
const TOP: f64 = 60.0;

/// The model the bots judge by.
pub fn model() -> &'static Model {
    static MODEL: OnceLock<Model> = OnceLock::new();
    MODEL.get_or_init(|| Model::from_text(WEIGHTS).unwrap_or_default())
}

/// The chance of the seat's team to win.
pub fn chance(seen: &Seen<'_>) -> f64 {
    chance_at(seen, &read(seen, &seen.bodies()))
}

/// [`chance`] at the table as read.
fn chance_at(seen: &Seen<'_>, table: &Table) -> f64 {
    let own = table.sides.iter().zip(model().chances(table));
    own.filter(|(side, _)| seen.is_teammate(side.player))
        .map(|(_, chance)| chance)
        .sum()
}

/// [`chance`] in the points of the evaluation at `place`: none for an even one. After a simulated play the answers left in
/// the hand count with the share `held` of what they are worth to the evaluation: in the games the model learnt from they
/// go with games lost, so by its chance alone every answer is spent on the first target.
pub fn points(seen: &Seen<'_>, place: Place, held: f64) -> f64 {
    let table = read(seen, &seen.bodies());
    let chance = chance_at(seen, &table).clamp(1e-4, 1.0 - 1e-4);
    let logit = (chance / (1.0 - chance)).ln();
    let [playout, simulation] = POINTS;
    match place {
        Place::Playout => playout * logit,
        Place::Simulation => {
            let own = table.sides.iter().find(|side| side.player == seen.seat());
            simulation * logit + held * own.map_or(0.0, read::held_worth)
        }
    }
}

/// How near each player in the game is to winning, in the points of [`super::threat::danger`]: the shares of them are the
/// model's chances.
pub fn dangers(seen: &Seen<'_>, bodies: &[Body]) -> Vec<(PlayerId, f64)> {
    let table = read(seen, bodies);
    let scores = model().scores(&table);
    let most = scores.iter().copied().fold(f32::MIN, f32::max);
    let sides = table.sides.iter().zip(&scores);
    sides
        .map(|(side, score)| (side.player, TOP + DANGER_SCALE * f64::from(score - most)))
        .collect()
}
