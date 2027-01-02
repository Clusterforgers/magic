//! The board evaluation a brain searches with: one number for how well a position stands for the seat's team, read only
//! from what the seat may see ([`Seen`]).

use std::cell::Cell;
use std::collections::BTreeMap;

use mtg_core::card::CardType;
use mtg_core::ids::PlayerId;
use mtg_engine::characteristics::goaded_by;
use mtg_engine::combat::{blockers_needed, pair_may_block};
use mtg_engine::state::GameState;

use super::again;
use super::bound;
use super::combo;
use super::kept::lent;
use super::knobs::{Rule, follows};
use super::later;
use super::peril;
use super::seen::{Body, Seen};
use super::threat::{DANGER_SCALE, danger_of, engine_beside, held_interaction, nearing};

/// The share of its [`super::threat::hold_value`] a piece of interaction in the seat's hand counts for.
const HELD_SHARE: f64 = 1.0;

/// What a decided game is worth: far above any position still in play.
pub const DECIDED: f64 = 1_000_000.0;

/// What a card in hand is worth.
pub(super) const CARD: f64 = 2.2;

/// Mana sources counted at the higher rate; past them a source is worth [`LATE_SOURCE`].
const RAMP_SOURCES: usize = 6;
/// What each of the first [`RAMP_SOURCES`] mana sources is worth: high, so ramp is played first.
const EARLY_SOURCE: f64 = 3.0;
/// What each mana source past the first [`RAMP_SOURCES`] is worth.
const LATE_SOURCE: f64 = 0.6;

/// The difference in standing that makes an opposing team as likely again as another to win: Euler's number times.
const RIVAL_SCALE: f64 = 25.0;

/// What `life` is worth: each point counts more the lower the total, and none is the loss of the game.
pub fn life_value(life: i32) -> f64 {
    if life <= 0 {
        return -40.0;
    }
    9.0 * f64::from(life).sqrt()
}

/// What an opponent's `life` is worth at a table of several opponents: [`life_value`]'s slope at 20 life all the way,
/// so a point of damage is worth the same at any opponent and the strongest team's extra weight decides whom to hurt.
pub fn flat_life_value(life: i32) -> f64 {
    if life <= 0 {
        return -40.0;
    }
    let at = 20.0_f64;
    9.0 * at.sqrt() + (f64::from(life) - at) * 4.5 / at.sqrt()
}

/// How much more the seat's own life counts among several opponents ([`Rule::Beset`]).
const BESET: f64 = 1.5;

/// What the seat's own `life` is worth: [`life_value`], more where several opponents may come for it.
pub fn own_life(life: i32) -> f64 {
    if among_several() && follows(Rule::Beset) {
        BESET * life_value(life)
    } else {
        life_value(life)
    }
}

/// What losing `damage` of its `life` costs the seat.
pub fn own_loss(life: i32, damage: i32) -> f64 {
    own_life(life) - own_life(life - damage)
}

/// What losing `damage` of `life` costs.
pub fn life_loss(life: i32, damage: i32) -> f64 {
    life_value(life) - life_value(life - damage)
}

/// What a creature is worth: its body, its combat keywords, its other rules and its cost.
pub fn creature_value(body: &Body) -> f64 {
    let power = f64::from(body.strength());
    let toughness = f64::from(body.toughness());
    let keys = body.keys;
    let mut value = 1.0 + 1.5 * power + toughness;
    let mut per_power = 0.0;
    if keys.flying {
        per_power += 0.6;
    }
    if keys.double_strike {
        per_power += 1.0;
    } else if keys.first_strike {
        per_power += 0.5;
    }
    if keys.lifelink {
        per_power += 0.5;
    }
    if keys.trample {
        per_power += 0.25;
    }
    if keys.menace {
        per_power += 0.3;
    }
    if keys.vigilance {
        per_power += 0.3;
    }
    if keys.defender || body.cant_attack {
        per_power -= 1.2;
    }
    value += per_power * power;
    if keys.deathtouch {
        value += 2.0;
    }
    if keys.indestructible {
        value += 3.0;
    }
    if keys.hexproof {
        value += 1.0;
    }
    if keys.reach {
        value += 0.3;
    }
    if body.cant_attack && body.cant_block {
        // It only stands there: what is left is its rules.
        return 0.5 + rules_value(body) * 0.5;
    }
    let idle = keys.defender || body.cant_attack || power <= 0.0;
    if body.cant_block || (idle && follows(Rule::Walls)) {
        value -= 0.5 * toughness;
    }
    value + rules_value(body)
}

/// What a permanent's printed rules and cost add: a rough measure of what it does beyond its body.
fn rules_value(body: &Body) -> f64 {
    let rules = u32::try_from(body.rules.min(4)).unwrap_or(4);
    0.5 * f64::from(rules) + 0.3 * f64::from(body.mana_value)
}

/// What any permanent is worth to its controller, its mana aside ([`mana_value_of`]).
pub fn permanent_value(body: &Body) -> f64 {
    if body.is_creature() {
        return creature_value(body);
    }
    if body.is_land() {
        return 0.3;
    }
    if body.chars.types.contains(CardType::Planeswalker) {
        return 2.0 + f64::from(body.loyalty) + 0.4 * f64::from(body.mana_value);
    }
    let rules = 0.3 * f64::from(u32::try_from(body.rules.min(4)).unwrap_or(4));
    let worth = 1.0 + 0.6 * f64::from(body.mana_value) + rules;
    // A card of its own is worth casting; a token is not worth more than what it is made for, and an Aura is what it
    // does to its host.
    if follows(Rule::Deploy) && body.mana_value > 0 && !body.aura {
        worth.max(CARD + 0.5 + 0.2 * f64::from(body.mana_value) + rules)
    } else {
        worth
    }
}

/// What `sources` mana sources are worth.
pub fn mana_value_of(sources: usize) -> f64 {
    let early = sources.min(RAMP_SOURCES);
    let late = sources.saturating_sub(RAMP_SOURCES);
    EARLY_SOURCE * count(early) + LATE_SOURCE * count(late)
}

/// A small count as a float.
fn count(n: usize) -> f64 {
    f64::from(u32::try_from(n).unwrap_or(u32::MAX))
}

/// The weights of the evaluation's terms ([`Terms`]); [`Weights::NORMAL`] is tuned by self-play (`docs/bots.md`).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Weights {
    /// The share of the life the seat's team stands to lose that counts against it.
    pub defend: f64,
    /// The share of the life an opposing team stands to lose that counts for the seat.
    pub press: f64,
    /// What a card in hand is worth.
    pub card: f64,
    /// How much life counts against the rest of a team's standing.
    pub life: f64,
    /// How much permanents count against the rest of a team's standing.
    pub board: f64,
    /// What each of a player's first [`RAMP_SOURCES`] mana sources is worth.
    pub early_source: f64,
    /// What each mana source past those is worth.
    pub late_source: f64,
    /// The share of its hold value interaction in the seat's hand counts for.
    pub held: f64,
    /// How much more the strongest opposing team counts than the others.
    pub strongest: f64,
    /// What a lethal attack threatened against the seat's team costs.
    pub lethal_against: f64,
    /// What a lethal attack the seat's team threatens is worth.
    pub lethal_for: f64,
    /// What each point of a team's creature power adds beyond the bodies.
    pub power: f64,
    /// What each point of evasive (flying, menace, trample) power adds.
    pub evasion: f64,
}

impl Weights {
    /// The hand-set weights before tuning, kept as a yardstick.
    pub const HAND_SET: Weights = Weights {
        defend: 0.5,
        press: 0.25,
        card: CARD,
        life: 1.0,
        board: 1.0,
        early_source: EARLY_SOURCE,
        late_source: LATE_SOURCE,
        held: HELD_SHARE,
        strongest: 0.5,
        lethal_against: 30.0,
        lethal_for: 8.0,
        power: 0.0,
        evasion: 0.0,
    };

    /// The weights of [`evaluate`].
    pub const NORMAL: Weights = Weights::HAND_SET;
}

/// One team's standing as raw sums, before weighting.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct TeamTerms {
    /// Cards in hand (up to eight a player).
    pub cards: f64,
    /// Permanents' values with their engine values ([`permanent_value`], [`engine_beside`]).
    pub board: f64,
    /// Each player's first mana sources.
    pub early: f64,
    /// The mana sources past those.
    pub late: f64,
    /// [`life_value`] of the team's life (once for a shared total).
    pub life: f64,
    /// Fixed terms: an empty library, poison counters, the nearness to a combo.
    pub fixed: f64,
    /// Creature power.
    pub power: f64,
    /// Evasive creature power.
    pub evasion: f64,
    /// How near it is to winning ([`super::threat::danger`]), of an opposing team at a table of several.
    pub danger: f64,
}

impl TeamTerms {
    /// The weighted standing.
    pub fn score(&self, w: &Weights) -> f64 {
        w.card * self.cards
            + w.board * self.board
            + w.early_source * self.early
            + w.late_source * self.late
            + w.life * self.life
            + self.fixed
            + w.power * self.power
            + w.evasion * self.evasion
    }
}

/// The next attacks between the seat's team and one opposing team.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct Threats {
    /// What the life the seat's team stands to lose is worth, unless lethal.
    pub against: f64,
    /// Whether that attack is lethal.
    pub against_lethal: bool,
    /// Its damage beside the life of the seat's team, 1 and more where it is lethal.
    pub against_share: f64,
    /// What the life the opposing team stands to lose is worth, unless lethal.
    pub ours: f64,
    /// Whether that attack is lethal.
    pub ours_lethal: bool,
}

/// A position's evaluation as raw terms: [`Terms::score`] with [`Weights`] is [`evaluate_with`], so the weights can be
/// fitted to game results (Texel tuning, `examples/eval_tune.rs`).
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Terms {
    /// A decided game: `Some(true)` won, `Some(false)` lost.
    pub decided: Option<bool>,
    /// The opposing teams the seat faced as its decision was asked: they count by their chance to win when several did.
    pub faced: usize,
    /// The seat's team.
    pub own: TeamTerms,
    /// Each opposing team still in the game.
    pub others: Vec<TeamTerms>,
    /// Interaction held in the seat's hand at its full hold value.
    pub held: f64,
    /// The next attacks with each opposing team.
    pub threats: Vec<Threats>,
}

impl Terms {
    /// What the opposing teams, whose standings are `scores`, come to for the seat when each counts by its chance to win:
    /// the chances, and together a little more than the strongest, so that a weak team's end is worth little and harm to
    /// the likely winner most; none where they count alike.
    fn rivals(&self, scores: &[f64]) -> Option<(Vec<f64>, f64)> {
        if scores.is_empty() || self.faced < 2 || !follows(Rule::Rivals) {
            return None;
        }
        let scale = RIVAL_SCALE / super::knobs::knobs().keen.max(0.01);
        // Half as the evaluation reads a team, half as the winners of whole games were told from the others.
        let standing = |(team, score): (&TeamTerms, &f64)| {
            0.5 * score + 0.5 * RIVAL_SCALE * team.danger / DANGER_SCALE
        };
        let standings: Vec<f64> = self.others.iter().zip(scores).map(standing).collect();
        let most = standings.iter().copied().fold(f64::MIN, f64::max);
        let odds: Vec<f64> = standings
            .iter()
            .map(|x| ((x - most) / scale).exp())
            .collect();
        let all: f64 = odds.iter().sum();
        let chances = odds.iter().map(|odd| odd / all).collect();
        Some((chances, most + scale * all.ln()))
    }

    /// The evaluation with `w`.
    pub fn score(&self, w: &Weights) -> f64 {
        if let Some(won) = self.decided {
            return if won { DECIDED } else { -DECIDED };
        }
        let scores: Vec<f64> = self.others.iter().map(|team| team.score(w)).collect();
        let rivals = self.rivals(&scores);
        // As much in all as the rivals of the decision counted one by one, however many of them a simulation ends.
        let weight = super::knobs::knobs().rivals * (count(self.faced) + w.strongest);
        let others = match &rivals {
            Some((_, together)) => weight * together,
            None if scores.is_empty() => 0.0,
            None => {
                let strongest = scores.iter().copied().fold(f64::MIN, f64::max);
                scores.iter().sum::<f64>() + w.strongest * strongest
            }
        };
        let own = self.own.score(w);
        let fallen = self.fallen(own, w);
        let mut balance = -fallen.unwrap_or(0.0);
        for (nth, threat) in self.threats.iter().enumerate() {
            balance -= if fallen.is_some() && (threat.against_lethal || follows(Rule::Looming)) {
                0.0
            } else if threat.against_lethal {
                w.lethal_against
            } else {
                w.defend * threat.against
            };
            let chance = rivals.as_ref().and_then(|(chances, _)| chances.get(nth));
            balance += chance.map_or(1.0, |chance| weight * chance)
                * if threat.ours_lethal {
                    w.lethal_for
                } else {
                    w.press * threat.ours
                };
        }
        own + w.held * self.held - others + balance
    }

    /// What the attacks to come cost together where the seat stands to lose all its team has, worth `own`: a share of it
    /// for each, and of what the others leave. By [`Rule::Deadly`] only lethal ones count, for the share
    /// [`Weights::defend`]; by [`Rule::Looming`] each for how often a seat falls to its like ([`falls`]), or for the life
    /// it takes. None where each counts for itself.
    fn fallen(&self, own: f64, w: &Weights) -> Option<f64> {
        let looming = follows(Rule::Looming);
        if self.faced < 2 || !(looming || follows(Rule::Deadly)) {
            return None;
        }
        let own = own.max(w.lethal_against / w.defend);
        let share = |threat: &Threats| match (looming, threat.against_lethal) {
            (true, true) => falls(threat.against_share),
            (true, false) => falls(threat.against_share).max(w.defend * threat.against / own),
            (false, true) => w.defend,
            (false, false) => 0.0,
        };
        let kept: f64 = self
            .threats
            .iter()
            .map(|threat| 1.0 - share(threat))
            .product();
        Some(own * (1.0 - kept))
    }
}

/// How many of a hundred seats fell before their next turn whose hardest attack to come stood so beside their life: those
/// of 300 pods of Normal (`docs/bots.md`, Judgement of a table).
const FALLS: [(f64, f64); 7] = [
    (0.0, 0.0),
    (0.375, 6.0),
    (0.625, 15.0),
    (0.875, 28.0),
    (1.0, 50.0),
    (1.125, 62.0),
    (2.0, 84.0),
];

/// The share of seats that fall to an attack whose damage is `share` of their life, a line between the bands of [`FALLS`].
fn falls(share: f64) -> f64 {
    let after = FALLS.iter().position(|(at, _)| *at >= share);
    let hundred = match after {
        Some(0) => 0.0,
        Some(nth) => {
            let ((from, low), (to, high)) = (FALLS[nth - 1], FALLS[nth]);
            low + (high - low) * (share - from) / (to - from)
        }
        None => FALLS[FALLS.len() - 1].1,
    };
    hundred / 100.0
}

/// The position as `seen`'s seat reads it, from its team's side: its team's standing (engines and combo pieces counted
/// by the threat model, interaction in the seat's hand counted for what keeping it is worth) less the opposing
/// teams', the strongest of them counted half again, and the damage each side's creatures threaten the other with next
/// turn.
pub fn evaluate(seen: &Seen<'_>) -> f64 {
    evaluate_with(seen, Weights::NORMAL)
}

/// [`evaluate`] with `weights`.
pub fn evaluate_with(seen: &Seen<'_>, weights: Weights) -> f64 {
    terms(seen).score(&weights)
}

/// Where a position is judged.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Place {
    /// At the end of a playout of the tree search, and at its root.
    Playout,
    /// At the end of any other simulation.
    Simulation,
}

/// [`evaluate_with`] `weights`, or what the model of who wins makes of the position in the same points where the knob
/// [`super::knobs::Knobs::winner`] puts it at `place`.
pub fn judged(seen: &Seen<'_>, weights: Weights, place: Place) -> f64 {
    let knobs = super::knobs::knobs();
    let least = if place == Place::Playout { 0.5 } else { 1.5 };
    if knobs.winner < least {
        return evaluate_with(seen, weights);
    }
    if let Some(terms) = ended(seen) {
        return terms.score(&weights);
    }
    super::winner::points(seen, place, weights.held)
}

/// The terms of a position that is decided for the seat's team; none while it plays on.
fn ended(seen: &Seen<'_>) -> Option<Terms> {
    let lost = || {
        let alive = seen.alive();
        alive.iter().all(|player| !seen.is_teammate(*player))
    };
    let won = seen.over().or_else(|| lost().then_some(false))?;
    Some(Terms {
        decided: Some(won),
        ..Terms::default()
    })
}

/// The raw terms of the position as `seen`'s seat reads it ([`Terms`]).
pub fn terms(seen: &Seen<'_>) -> Terms {
    if let Some(ended) = ended(seen) {
        return ended;
    }
    let bodies = seen.bodies();
    let own_team = seen.team_of(seen.seat());
    let mut own = TeamTerms::default();
    let mut others = Vec::new();
    for (team, terms) in team_terms(seen, &bodies) {
        if team == own_team {
            own = terms;
        } else {
            others.push(terms);
        }
    }
    Terms {
        decided: None,
        faced: faced(seen),
        own,
        others,
        held: held_interaction(seen, &bodies, 1.0),
        threats: threats(seen, &bodies),
    }
}

thread_local! {
    /// The opposing teams alive as the decision under way was asked ([`facing`]).
    static FACED: Cell<Option<usize>> = const { Cell::new(None) };
    /// Whether its teams share their life ([`facing`]).
    static SHARED: Cell<bool> = const { Cell::new(false) };
    /// Whether the brain under way searches ahead ([`facing`]).
    static AHEAD: Cell<bool> = const { Cell::new(true) };
}

/// Runs `work`, a decision of `seen`'s seat, with the evaluation scaled to the opposing teams alive now, so that a
/// simulation in which some of them die compares with one in which they live. `ahead` tells whether its brain searches
/// the game tree ([`looks_ahead`]).
pub fn facing<T>(seen: &Seen<'_>, ahead: bool, work: impl FnOnce() -> T) -> T {
    let faced = Some(opposing(seen));
    lent(&FACED, faced, || {
        lent(&SHARED, seen.shares_life(), || lent(&AHEAD, ahead, work))
    })
}

/// Whether the decision under way is a brain's that searches the game tree; true where none is.
pub fn looks_ahead() -> bool {
    AHEAD.with(Cell::get)
}

/// Whether the decision under way was asked with several opposing teams in the game; false where none is under way.
pub fn among_several() -> bool {
    FACED.with(Cell::get).is_some_and(|teams| teams > 1)
}

/// Whether the decision under way was asked where a fight has more than two seats in it: several opposing teams, or a
/// team of several heads with one life.
pub fn in_a_melee() -> bool {
    among_several() || SHARED.with(Cell::get)
}

/// The opposing teams of the decision under way, those in the game now where none is.
fn faced(seen: &Seen<'_>) -> usize {
    FACED.with(Cell::get).unwrap_or_else(|| opposing(seen))
}

/// The opposing teams still in the game.
fn opposing(seen: &Seen<'_>) -> usize {
    let own = seen.team_of(seen.seat());
    let mut teams: Vec<u32> = seen.alive().into_iter().map(|p| seen.team_of(p)).collect();
    teams.sort_unstable();
    teams.dedup();
    teams.iter().filter(|team| **team != own).count()
}

/// Each team still in the game and its standing's terms.
fn team_terms(seen: &Seen<'_>, bodies: &[Body]) -> BTreeMap<u32, TeamTerms> {
    let own_team = seen.team_of(seen.seat());
    let flat = super::knobs::knobs().archenemy > 0.0 && super::threat::many_opponents(seen);
    let mut teams: BTreeMap<u32, TeamTerms> = BTreeMap::new();
    let mut life_counted: Vec<u32> = Vec::new();
    for player in seen.alive() {
        let team = seen.team_of(player);
        let standing = teams.entry(team).or_default();
        add_standing(seen, player, bodies, standing);
        // Two-Headed Giant: one life total for the team, counted once.
        if !seen.shares_life() || !life_counted.contains(&team) {
            let life = peril::life_left(seen, player);
            standing.life += if flat && team != own_team {
                flat_life_value(life)
            } else if team == own_team {
                own_life(life)
            } else {
                life_value(life)
            };
            standing.fixed -= 4.0 * f64::from(seen.poison(player));
            life_counted.push(team);
        }
    }
    if faced(seen) > 1 {
        for (team, standing) in teams.iter_mut().filter(|(team, _)| **team != own_team) {
            let life = seen
                .alive()
                .into_iter()
                .filter(|player| seen.team_of(*player) == *team)
                .map(|player| seen.life(player))
                .max()
                .unwrap_or(0);
            let sources = standing.early + standing.late;
            let nearest = seen
                .alive()
                .into_iter()
                .filter(|player| seen.team_of(*player) == *team)
                .map(|player| nearing(seen, player, bodies))
                .fold(0.0, f64::max);
            standing.danger = nearest + danger_of(standing.board, standing.cards, sources, life);
        }
    }
    teams
}

/// What `player` has apart from life: cards in hand, permanents and mana sources.
pub fn player_standing(seen: &Seen<'_>, player: PlayerId, bodies: &[Body]) -> f64 {
    let mut terms = TeamTerms::default();
    add_standing(seen, player, bodies, &mut terms);
    terms.score(&Weights::NORMAL)
}

/// Adds `player`'s cards in hand, permanents and mana sources to `terms`.
fn add_standing(seen: &Seen<'_>, player: PlayerId, bodies: &[Body], terms: &mut TeamTerms) {
    terms.cards += count(seen.hand_size(player).min(8));
    if seen.library_size(player) == 0 {
        terms.fixed -= 30.0;
    }
    terms.fixed += later::worth(seen, player) + bound::worth(seen, player);
    if follows(Rule::Graves) {
        terms.fixed += again::worth(seen, player);
    }
    let nearness = follows(if seen.is_teammate(player) {
        Rule::Assemble
    } else {
        Rule::Pieces
    });
    if nearness {
        terms.fixed += combo::WORTH * combo::near(seen, player, bodies).peril();
    }
    let mut sources = 0;
    for body in bodies.iter().filter(|body| body.controller == player) {
        terms.board += permanent_value(body) + engine_beside(seen, body, bodies, nearness);
        if follows(Rule::Stages) {
            terms.fixed += later::abilities(seen, body);
        }
        if body.source {
            sources += 1;
        }
        if body.is_creature() && !body.keys.defender && !body.cant_attack {
            let power = f64::from(body.strength().max(0));
            terms.power += power;
            if body.keys.flying || body.keys.menace || body.keys.trample {
                terms.evasion += power;
            }
        }
    }
    terms.early += count(sources.min(RAMP_SOURCES));
    terms.late += count(sources.saturating_sub(RAMP_SOURCES));
}

/// The team whose turn it is while its combat is still to come ([`Rule::Ready`]).
fn at_hand(seen: &Seen<'_>) -> Option<u32> {
    let turn = seen.turn();
    let before = turn.step() == mtg_engine::turn::Step::Main1 && follows(Rule::Ready);
    before.then(|| seen.team_of(turn.active()))
}

/// A creature that can attack.
struct Attacker<'b> {
    body: &'b Body,
    team: u32,
    /// The teams that goad it.
    goaded_by: Vec<u32>,
    /// The damage it still has to deal to one player of each team to win as a commander.
    finishes: Vec<(u32, i32)>,
}

/// The creatures of a table as attackers and blockers, read once for every two teams.
pub struct Field<'b> {
    state: &'b GameState,
    /// Whether the rules on who may block whom are asked, beyond flying and menace.
    evasion: bool,
    /// Whether what a trampler deals past its blocker counts.
    trample: bool,
    /// The strongest first.
    attackers: Vec<Attacker<'b>>,
    /// Each with its team.
    blockers: Vec<(u32, &'b Body)>,
    /// The teams with a permanent, and whether the turn is theirs.
    teams: Vec<(u32, bool)>,
    /// The team of each player in the game.
    alive: Vec<u32>,
    /// The team whose combat is still to come this turn, where that is read ([`Rule::Ready`]).
    at_hand: Option<u32>,
}

impl<'b> Field<'b> {
    /// The field `bodies` make.
    pub fn new(seen: &Seen<'b>, bodies: &'b [Body]) -> Field<'b> {
        let goads = follows(Rule::Goads);
        let mut field = Field {
            state: seen.state(),
            evasion: follows(Rule::Unblocked),
            trample: follows(Rule::Trample),
            attackers: Vec::new(),
            blockers: Vec::new(),
            teams: Vec::new(),
            alive: Vec::new(),
            at_hand: at_hand(seen),
        };
        if goads {
            let alive = seen.alive().into_iter();
            field.alive = alive.map(|player| seen.team_of(player)).collect();
        }
        for body in bodies {
            let team = seen.team_of(body.controller);
            if !field.teams.iter().any(|(other, _)| *other == team) {
                field.teams.push((team, seen.is_active(body.controller)));
            }
            if !body.is_creature() {
                continue;
            }
            if !body.cant_block {
                field.blockers.push((team, body));
            }
            if !body.keys.defender && !body.cant_attack {
                let by = goads.then(|| goaded_by(seen.state(), body.id));
                let by = by.into_iter().flatten();
                field.attackers.push(Attacker {
                    body,
                    team,
                    goaded_by: by.map(|player| seen.team_of(player)).collect(),
                    finishes: peril::finishes(seen, body.id),
                });
            }
        }
        let strongest = |attacker: &Attacker<'_>| std::cmp::Reverse(attacker.body.strength());
        field.attackers.sort_by_key(strongest);
        field
    }

    /// The damage the creatures of `attackers` could deal to `defender` on their next attack, after `defender`'s team
    /// blocks one attacker with each creature able to: the biggest attackers are blocked first, a flyer only by a flyer
    /// or reach, a menace attacker only by two. A team whose turn it is now blocks with its untapped creatures only (its
    /// attackers stay tapped through the other team's turn); otherwise its creatures untap first.
    pub fn pressure(&self, attackers: u32, defender: u32) -> i32 {
        self.strike(attackers, defender).through
    }

    /// [`Field::pressure`], with what the blockers stop and whether a commander gets through to win.
    fn strike(&self, attackers: u32, defender: u32) -> Strike {
        // A creature goaded by the defender attacks another player if there is one.
        let mut others = self.alive.iter();
        let elsewhere = others.any(|team| ![attackers, defender].contains(team));
        let mut attacking = self.attackers.iter().filter(|attacker| {
            attacker.team == attackers && !(elsewhere && attacker.goaded_by.contains(&defender))
        });
        let Some(first) = attacking.next() else {
            return Strike::default();
        };
        let now = self.teams.iter().find(|(team, _)| *team == defender);
        let now = now.is_some_and(|(_, active)| *active);
        // Creatures that are tapped as the attackers' own combat comes do not block it.
        let now = now || self.at_hand == Some(attackers);
        let mut blockers: Vec<&Body> = self
            .blockers
            .iter()
            .filter(|(team, body)| *team == defender && !(now && body.tapped))
            .map(|(_, body)| *body)
            .collect();
        let mut strike = Strike::default();
        for attacker in std::iter::once(first).chain(attacking) {
            let body = attacker.body;
            let needs = if self.evasion {
                blockers_needed(self.state, body.id).max(1)
            } else {
                1 + usize::from(body.keys.menace)
            };
            let able: Vec<usize> = blockers
                .iter()
                .enumerate()
                .filter(|(_, blocker)| {
                    body.blockable_by(blocker)
                        && (!self.evasion || pair_may_block(self.state, body.id, blocker.id))
                })
                .map(|(at, _)| at)
                .take(needs)
                .collect();
            let strikes = if body.keys.double_strike { 2 } else { 1 };
            let hit = if able.len() < needs {
                body.strength() * strikes
            } else {
                let mut soaked = 0;
                for at in able.into_iter().rev() {
                    soaked += match blockers.remove(at).toughness() {
                        0 => 0,
                        _ if body.keys.deathtouch => 1,
                        toughness => toughness,
                    };
                }
                if self.trample && body.keys.trample {
                    (body.strength() * strikes - soaked).max(0)
                } else {
                    0
                }
            };
            strike.through += hit;
            strike.stopped += (body.strength() * strikes - hit).max(0);
            let left = attacker.finishes.iter().find(|(team, _)| *team == defender);
            strike.beheads |= left.is_some_and(|(_, left)| hit >= *left);
        }
        strike
    }
}

/// The next attack of one team at another.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
struct Strike {
    /// The damage that gets through.
    through: i32,
    /// The damage blockers stop.
    stopped: i32,
    /// Whether a commander gets through for the rest of the damage that wins the game.
    beheads: bool,
}

/// How many points of power stopped by blockers count as one that gets through ([`Rule::Breach`]): blockers fall or
/// turn to attack and attackers grow before the attack comes, which a third tells best over the turns of whole games.
const STOPPED: i32 = 3;

impl Strike {
    /// The damage a seat reckons with from this attack at it.
    fn feared(self) -> i32 {
        if among_several() && follows(Rule::Breach) {
            self.through + self.stopped / STOPPED
        } else {
            self.through
        }
    }
}

/// [`Field::pressure`] of the field `bodies` make.
pub fn pressure(seen: &Seen<'_>, bodies: &[Body], attackers: u32, defender: u32) -> i32 {
    Field::new(seen, bodies).pressure(attackers, defender)
}

/// The life the seat's team stands to lose to each opposing team's next attack, and what it threatens them with: the
/// losses at their life totals, or whether the attack is lethal.
fn threats(seen: &Seen<'_>, bodies: &[Body]) -> Vec<Threats> {
    let own_team = seen.team_of(seen.seat());
    let flat = super::knobs::knobs().archenemy > 0.0 && super::threat::many_opponents(seen);
    let mut teams: Vec<(u32, i32)> = Vec::new();
    for player in seen.alive() {
        let team = seen.team_of(player);
        if !teams.iter().any(|(t, _)| *t == team) {
            teams.push((team, seen.life(player)));
        }
    }
    let own = teams
        .iter()
        .find(|(team, _)| *team == own_team)
        .map_or(0, |(_, life)| *life);
    let field = Field::new(seen, bodies);
    teams
        .iter()
        .filter(|(team, _)| *team != own_team)
        .map(|(team, life)| {
            let theirs = field.strike(*team, own_team);
            let against_us = theirs.feared();
            let Strike {
                through: ours,
                beheads,
                ..
            } = field.strike(own_team, *team);
            Threats {
                against: own_loss(own, against_us),
                against_lethal: theirs.beheads || against_us >= own,
                against_share: {
                    let share = f64::from(against_us) / f64::from(own.max(1));
                    share.max(if theirs.beheads { 1.0 } else { 0.0 })
                },
                ours: if flat {
                    flat_life_value(*life) - flat_life_value(*life - ours)
                } else {
                    life_loss(*life, ours)
                },
                ours_lethal: beheads || ours >= *life,
            }
        })
        .collect()
}

#[cfg(test)]
mod tests {
    //! Goal: the evaluation ranks bodies by size and keywords, prizes the first mana sources, and charges a team for the
    //! unblocked damage it faces. At a table of several opponents harm to the likely winner is worth most, and the end of a
    //! weak one little.
    use mtg_core::ids::ObjectId;
    use rstest::rstest;

    use super::*;
    use crate::brain::seen::Keys;

    fn body(power: i32, toughness: i32, keys: Keys) -> Body {
        let mut chars = mtg_engine::characteristics::Characteristics {
            types: mtg_core::card::CardTypes::default().with(CardType::Creature),
            subtypes: Vec::new(),
            supertypes: Vec::new(),
            supertypes_removed: Vec::new(),
            subtypes_removed: Vec::new(),
            creature_types_set: false,
            land_types_set: false,
            artifact_types_set: false,
            all_creature_types: false,
            colors: mtg_core::color::ColorSet::default(),
            power: Some(power),
            toughness: Some(toughness),
            abilities: Vec::new(),
            name_words: Vec::new(),
            ce6_name_after: Vec::new(),
            name_set: None,
            r2013_names: mtg_engine::characteristics::R2013Names::Own,
        };
        chars.power = Some(power);
        Body {
            id: ObjectId(1),
            controller: PlayerId(0),
            chars,
            tapped: false,
            mana_value: 2,
            rules: 0,
            makes_mana: false,
            source: false,
            aura: false,
            loyalty: 0,
            keys,
            cant_attack: false,
            cant_block: false,
            by_toughness: false,
        }
    }

    #[rstest]
    #[case::bigger_is_better(body(3, 3, Keys::default()), body(2, 2, Keys::default()))]
    #[case::flying_beats_ground(body(2, 2, Keys { flying: true, ..Keys::default() }), body(2, 2, Keys::default()))]
    #[case::deathtouch_counts(body(1, 1, Keys { deathtouch: true, ..Keys::default() }), body(1, 1, Keys::default()))]
    #[case::defender_counts_less(body(2, 2, Keys::default()), body(2, 2, Keys { defender: true, ..Keys::default() }))]
    fn creatures_rank_by_body_and_keywords(#[case] better: Body, #[case] worse: Body) {
        assert!(creature_value(&better) > creature_value(&worse));
    }

    #[rstest]
    fn the_first_mana_sources_are_worth_more_than_later_ones(#[values(1, 3, 5)] sources: usize) {
        let early = mana_value_of(sources + 1) - mana_value_of(sources);
        let late = mana_value_of(sources + 10) - mana_value_of(sources + 9);
        assert!(early > late);
    }

    #[rstest]
    #[case(20, 3)]
    #[case(5, 3)]
    #[case(2, 1)]
    fn a_point_of_life_counts_more_the_lower_the_total(#[case] life: i32, #[case] damage: i32) {
        assert!(life_loss(life, damage) > 0.0);
        assert!(life_loss(life - damage, damage) > life_loss(life, damage));
    }

    /// An opposing team whose standing and danger go together.
    fn team(board: f64, life: i32) -> TeamTerms {
        TeamTerms {
            board,
            life: life_value(life),
            danger: danger_of(board, 3.0, 5.0, life),
            ..TeamTerms::default()
        }
    }

    /// The evaluation of a table with these opposing teams.
    fn table(others: Vec<TeamTerms>) -> f64 {
        let terms = Terms {
            decided: None,
            faced: 3,
            own: team(40.0, 30),
            others,
            held: 0.0,
            threats: Vec::new(),
        };
        terms.score(&Weights::NORMAL)
    }

    #[rstest]
    fn harm_to_the_leader_is_worth_most(
        #[values(60.0, 90.0, 150.0)] leader: f64,
        #[values(8, 14, 20)] low: i32,
        #[values(5.0, 15.0)] harm: f64,
    ) {
        let before = table(vec![team(leader, 36), team(20.0, low), team(35.0, 28)]);
        let leader_hit = table(vec![
            team(leader - harm, 36),
            team(20.0, low),
            team(35.0, 28),
        ]);
        let weak_hit = table(vec![
            team(leader, 36),
            team(20.0 - harm, low),
            team(35.0, 28),
        ]);
        assert!(leader_hit > weak_hit && weak_hit > before);
    }

    #[rstest]
    fn the_end_of_an_opponent_is_a_gain_and_more_the_stronger_they_were(
        #[values(60.0, 90.0, 150.0)] leader: f64,
        #[values(8, 14, 20)] low: i32,
    ) {
        let (strong, weak, middle) = (team(leader, 36), team(20.0, low), team(35.0, 28));
        let before = table(vec![strong, weak, middle]);
        let without_weak = table(vec![strong, middle]);
        let without_strong = table(vec![weak, middle]);
        assert!(without_strong > without_weak && without_weak > before);
    }
}
