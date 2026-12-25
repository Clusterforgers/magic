//! What each player at a table without teams has going for it, read as a list of numbers from what one seat may see:
//! what a fitted judgement of who wins is made of (`examples/foresight.rs`, `docs/bots.md`).

use mtg_core::card::CardType;
use mtg_core::ids::{ObjectId, PlayerId};
use mtg_engine::zones::Zone;

use super::eval::{creature_value, permanent_value, pressure};
use super::seen::{Body, Seen};
use super::threat::{engine_value, held_interaction, traits};

/// The numbers read of one player.
pub const FEATURES: usize = NAMES.len();

/// What each number of a player says.
pub const NAMES: [&str; 46] = [
    "life",
    "life_root",
    "low",
    "poison",
    "hand",
    "hand_first",
    "lands",
    "sources",
    "early",
    "untapped",
    "creatures",
    "body",
    "best",
    "power",
    "evasive",
    "guards",
    "permanents",
    "loyalty",
    "engines",
    "commander_out",
    "commander_ready",
    "commander_hits",
    "library_low",
    "grave",
    "material",
    "active",
    "next",
    "threatened",
    "doomed",
    "races",
    "kills",
    "ticks",
    "own",
    "own_hold",
    "own_lands",
    "own_castable",
    "own_worth",
    "round",
    "tapped_power",
    "flying",
    "toughness",
    "lifelink",
    "invested",
    "nontoken",
    "rules",
    "cards",
];

/// The most a number says, by its place in [`NAMES`]: a creature grown without end is worth no more than one that wins
/// anyway, and a judgement fitted on games stays within what it saw.
const MOST: [(usize, f64); 21] = [
    (39, 40.0),
    (40, 60.0),
    (41, 20.0),
    (42, 80.0),
    (43, 25.0),
    (44, 60.0),
    (6, 14.0),
    (7, 20.0),
    (9, 20.0),
    (10, 20.0),
    (11, 200.0),
    (12, 40.0),
    (13, 60.0),
    (14, 60.0),
    (15, 60.0),
    (16, 100.0),
    (17, 20.0),
    (18, 80.0),
    (21, 1.0),
    (3, 10.0),
    (38, 60.0),
];

/// One player's numbers, in the order of [`NAMES`].
pub type Reading = [f64; FEATURES];

/// A small count as a float.
fn count(n: usize) -> f64 {
    f64::from(u32::try_from(n).unwrap_or(u32::MAX))
}

/// A count of sources back as a whole number.
#[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
const fn sources_of(count: f64) -> usize {
    count as usize
}

/// A truth as a number.
fn is(truth: bool) -> f64 {
    f64::from(u8::from(truth))
}

/// Each living player with its numbers, in seat order.
pub fn readings(seen: &Seen<'_>) -> Vec<(PlayerId, Reading)> {
    let bodies = seen.bodies();
    let alive = seen.alive();
    let state = seen.state();
    let order: Vec<PlayerId> = state
        .active_player()
        .map_or_else(|| alive.clone(), |active| state.turn_order_from(active))
        .into_iter()
        .filter(|player| alive.contains(player))
        .collect();
    alive
        .iter()
        .map(|player| {
            let mut out = [0.0; FEATURES];
            standing(seen, *player, &bodies, &mut out);
            reach(seen, *player, &alive, &bodies, &mut out);
            let place = order.iter().position(|p| p == player).unwrap_or(0);
            out[25] = is(place == 0);
            out[26] = is(place == 1);
            out[37] = f64::from(seen.turn().number()) / count(state.players().len().max(1));
            if *player == seen.seat() {
                own(seen, out[7], &mut out);
            }
            out[24] = (super::eval::CARD * out[4].min(8.0)
                + super::eval::mana_value_of(sources_of(out[7]))
                + out[11]
                + out[16]
                + out[17]
                + out[18])
                / 10.0;
            for (at, most) in MOST {
                out[at] = out[at].min(most);
            }
            out[45] = out[4] + out[43];
            (*player, out)
        })
        .collect()
}

/// `player`'s life, cards, mana and permanents.
fn standing(seen: &Seen<'_>, player: PlayerId, bodies: &[Body], out: &mut Reading) {
    let life = f64::from(seen.life(player).clamp(0, 80));
    let hand = count(seen.hand_size(player).min(10));
    out[0] = life / 10.0;
    out[1] = life.sqrt();
    out[2] = (8.0 - life).max(0.0) / 4.0;
    out[3] = f64::from(seen.poison(player));
    out[4] = hand;
    out[5] = hand.min(2.0);
    for body in bodies.iter().filter(|body| body.controller == player) {
        let source = body.is_land() || body.makes_mana;
        out[6] += is(body.is_land());
        out[7] += is(source);
        out[9] += is(source && !body.tapped);
        out[18] += engine_value(seen, body, bodies);
        out[19] += is(seen.is_commander(body.id));
        if !body.is_land() {
            out[42] += f64::from(body.mana_value);
            out[43] += is(body.mana_value > 0);
            out[44] += count(body.rules.min(4));
        }
        if body.is_creature() {
            let worth = creature_value(body);
            let power = f64::from(body.power());
            out[10] += 1.0;
            out[11] += worth;
            out[12] = out[12].max(worth);
            if !body.keys.defender && !body.cant_attack {
                out[13] += power;
                if body.keys.flying || body.keys.menace || body.keys.trample {
                    out[14] += power;
                }
                out[38] += power * is(body.tapped);
            }
            out[39] += power * is(body.keys.flying);
            out[40] += f64::from(body.toughness());
            out[41] += power * is(body.keys.lifelink);
            out[15] += is(!body.cant_block && !body.tapped) * f64::from(body.toughness().min(6));
        } else if body.chars.types.contains(CardType::Planeswalker) {
            out[17] += f64::from(body.loyalty);
        } else if !body.is_land() {
            out[16] += permanent_value(body);
        }
    }
    out[8] = out[7].min(5.0);
    out[22] = is(seen.library_size(player) < 8);
    let grave = seen.state().zone(Zone::Graveyard(player));
    out[23] = count(grave.len().min(40)) / 10.0;
    for id in seen.state().zone(Zone::Command(player)) {
        let cost = seen.mana_value(*id) + seen.state().commander_tax(*id);
        out[20] += is(seen.is_commander(*id) && f64::from(cost) <= out[7] + 1.0);
    }
}

/// What the next attacks would do to `player`, and what its own would do to the others: life lost as a share of the life
/// there is, whether it kills, and how soon the race is over.
fn reach(
    seen: &Seen<'_>,
    player: PlayerId,
    alive: &[PlayerId],
    bodies: &[Body],
    out: &mut Reading,
) {
    let team = seen.team_of(player);
    let life = f64::from(seen.life(player).max(1));
    let (mut most, mut sum) = (0.0f64, 0.0f64);
    for other in alive.iter().filter(|other| **other != player) {
        let theirs = seen.team_of(*other);
        let taken = f64::from(pressure(seen, bodies, theirs, team).max(0));
        most = most.max(taken);
        sum += taken;
        let given = f64::from(pressure(seen, bodies, team, theirs).max(0));
        let share = given / f64::from(seen.life(*other).max(1));
        out[29] = out[29].max(share.min(1.0));
        out[30] += is(share >= 1.0);
        let commander = bodies.iter().filter(|body| body.controller == *other);
        for body in commander.filter(|body| seen.is_commander(body.id)) {
            let dealt = f64::from(seen.commander_damage(body.id, player));
            out[21] = out[21].max(dealt / 21.0);
        }
    }
    out[27] = (most / life).min(1.0);
    out[28] = is(most >= life);
    out[31] = (sum / life).min(2.0);
}

/// What only the seat itself knows: its hand.
fn own(seen: &Seen<'_>, sources: f64, out: &mut Reading) {
    out[32] = 1.0;
    out[33] = held_interaction(seen, 1.0) / 10.0;
    for id in seen.own_hand() {
        let Some(card) = seen.card(*id) else { continue };
        if card.is_type(CardType::Land) {
            out[34] += 1.0;
            continue;
        }
        let cost = f64::from(seen.mana_value(*id));
        out[35] += is(cost <= sources + 1.0);
        out[36] += worth(seen, *id, cost);
    }
}

/// A rough worth of a card in hand by its cost and what its rules do.
fn worth(seen: &Seen<'_>, id: ObjectId, cost: f64) -> f64 {
    let traits = seen.card(id).map_or_default(traits);
    0.2 * cost + 0.4 * is(traits.draws || traits.tokens) + 0.3 * is(traits.removal || traits.wipe)
}

/// A fitted judgement: one function of a player's numbers, shared by all, whose softmax over the living players is each
/// one's chance to win.
#[derive(Debug, Clone, Default)]
pub struct Model {
    /// The inputs: indices into a [`Reading`], each with the mean and spread it is taken by.
    pub inputs: Vec<(usize, f64, f64)>,
    /// Whether the inputs come again times the phase of the game.
    pub phase: bool,
    /// The hidden units.
    pub hidden: usize,
    /// The weights: linear ones, then each hidden unit's with its bias, then what each unit adds.
    pub weights: Vec<f64>,
}

impl Model {
    /// Reads the model `fit.mjs` writes: lines of `inputs`, `phase`, `hidden` and `weights`.
    pub fn parse(text: &str) -> Option<Model> {
        let mut lines = text.lines();
        let mut numbers = || -> Option<Vec<f64>> {
            lines
                .next()?
                .split_whitespace()
                .map(|v| v.parse().ok())
                .collect()
        };
        let head = numbers()?;
        let (at, mean, spread, weights) = (numbers()?, numbers()?, numbers()?, numbers()?);
        #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
        let whole = |v: f64| v as usize;
        Some(Model {
            phase: head[0] > 0.0,
            hidden: whole(head[1]),
            inputs: at
                .iter()
                .zip(mean)
                .zip(spread)
                .map(|((at, mean), spread)| (whole(*at), mean, spread))
                .collect(),
            weights,
        })
    }

    /// The number of a player with `reading` at a table of `alive`.
    pub fn score(&self, reading: &Reading, alive: usize) -> f64 {
        let phase = reading[37].min(15.0) / 10.0;
        let extra = if self.hidden > 0 { 2 } else { 0 };
        let plain = (self.inputs.len() - extra) / if self.phase { 2 } else { 1 };
        let mut z = [0.0f64; 2 * FEATURES + 2];
        for (slot, (n, (at, mean, spread))) in z.iter_mut().zip(self.inputs.iter().enumerate()) {
            let raw = match *at {
                1000 => phase,
                1001 => count(alive) / 4.0,
                at if self.phase && n >= plain => reading[at] * (phase - 0.7),
                at => reading[at],
            };
            *slot = if *spread > 1e-9 {
                (raw - mean) / spread
            } else {
                0.0
            };
        }
        let d = self.inputs.len();
        let dot =
            |weights: &[f64]| -> f64 { weights.iter().zip(&z[..d]).map(|(w, z)| w * z).sum() };
        let mut score = dot(&self.weights[..d]);
        for unit in 0..self.hidden {
            let from = d + unit * (d + 1);
            let bias = self.weights[from + d];
            score += (dot(&self.weights[from..from + d]) + bias).tanh()
                * self.weights[d + self.hidden * (d + 1) + unit];
        }
        score
    }
}

/// The model under trial, read from the file the environment names.
fn trial() -> Option<&'static Model> {
    static MODEL: std::sync::OnceLock<Option<Model>> = std::sync::OnceLock::new();
    MODEL
        .get_or_init(|| {
            let path = std::env::var("OUTLOOK").ok()?;
            Model::parse(&std::fs::read_to_string(path).ok()?)
        })
        .as_ref()
}

/// The log odds of `seen`'s seat to win a game it is alive in, at a table without teams.
pub fn odds(seen: &Seen<'_>) -> Option<f64> {
    let model = trial()?;
    let read = readings(seen);
    let mut own = f64::NEG_INFINITY;
    let mut others = f64::NEG_INFINITY;
    for (player, reading) in &read {
        let score = model.score(reading, read.len());
        let into = if *player == seen.seat() {
            &mut own
        } else {
            &mut others
        };
        // The sum of exponentials, taken without leaving their logarithms.
        let (high, low) = (into.max(score), into.min(score));
        *into = high + (low - high).exp().ln_1p();
    }
    (own.is_finite() && others.is_finite()).then_some(own - others)
}
