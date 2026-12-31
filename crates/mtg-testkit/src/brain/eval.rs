//! The board evaluation a brain searches with: one number for how well a position stands for the seat's team, read only
//! from what the seat may see ([`Seen`]).

use std::cell::Cell;
use std::collections::BTreeMap;

use mtg_core::card::CardType;
use mtg_core::ids::PlayerId;
use mtg_engine::characteristics::goaded_by;

use super::combo;
use super::knobs::{Rule, follows};
use super::later;
use super::seen::{Body, Seen};
use super::threat::{DANGER_SCALE, danger_of, engine_beside, held_interaction, nearing};

/// The share of its [`super::threat::hold_value`] a piece of interaction in the seat's hand counts for.
const HELD_SHARE: f64 = 1.0;

/// What a decided game is worth: far above any position still in play.
pub const DECIDED: f64 = 1_000_000.0;

/// What a card in hand is worth.
const CARD: f64 = 2.2;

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
        let mut balance = 0.0;
        for (nth, threat) in self.threats.iter().enumerate() {
            balance -= if threat.against_lethal {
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
        self.own.score(w) + w.held * self.held - others + balance
    }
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

/// The raw terms of the position as `seen`'s seat reads it ([`Terms`]).
pub fn terms(seen: &Seen<'_>) -> Terms {
    if let Some(won) = seen.over() {
        return Terms {
            decided: Some(won),
            ..Terms::default()
        };
    }
    if !seen.is_alive(seen.seat()) && seen.alive().iter().all(|p| !seen.is_teammate(*p)) {
        return Terms {
            decided: Some(false),
            ..Terms::default()
        };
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
    /// Whether the brain under way searches ahead ([`facing`]).
    static AHEAD: Cell<bool> = const { Cell::new(true) };
}

/// Runs `work`, a decision of `seen`'s seat, with the evaluation scaled to the opposing teams alive now, so that a
/// simulation in which some of them die compares with one in which they live. `ahead` tells whether its brain searches
/// the game tree ([`looks_ahead`]).
pub fn facing<T>(seen: &Seen<'_>, ahead: bool, work: impl FnOnce() -> T) -> T {
    let before = FACED.with(|cell| cell.replace(Some(opposing(seen))));
    let looked = AHEAD.with(|cell| cell.replace(ahead));
    let result = work();
    FACED.with(|cell| cell.set(before));
    AHEAD.with(|cell| cell.set(looked));
    result
}

/// Whether the decision under way is a brain's that searches the game tree; true where none is.
pub fn looks_ahead() -> bool {
    AHEAD.with(Cell::get)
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
            standing.life += if flat && team != own_team {
                flat_life_value(seen.life(player))
            } else {
                life_value(seen.life(player))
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
    terms.fixed += later::worth(seen, player);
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

/// The damage the creatures of `attackers` could deal to `defender` on their next attack, after `defender`'s team blocks
/// one attacker with each creature able to: the biggest attackers are blocked first, a flyer only by a flyer or reach, a
/// menace attacker only by two. A team whose turn it is now blocks with its untapped creatures only (its attackers stay
/// tapped through the other team's turn); otherwise its creatures untap first.
pub fn pressure(seen: &Seen<'_>, bodies: &[Body], attackers: u32, defender: u32) -> i32 {
    // A creature goaded by the defender attacks another player if there is one.
    let elsewhere = follows(Rule::Goads)
        && seen
            .alive()
            .into_iter()
            .any(|player| ![attackers, defender].contains(&seen.team_of(player)));
    let goaded = |body: &Body| {
        let by = goaded_by(seen.state(), body.id);
        by.into_iter()
            .any(|player| seen.team_of(player) == defender)
    };
    let mut attacking: Vec<&Body> = bodies
        .iter()
        .filter(|body| {
            body.is_creature()
                && !body.keys.defender
                && !body.cant_attack
                && seen.team_of(body.controller) == attackers
                && !(elsewhere && goaded(body))
        })
        .collect();
    attacking.sort_by_key(|body| std::cmp::Reverse(body.strength()));
    let defending_now = bodies
        .iter()
        .find(|body| seen.team_of(body.controller) == defender)
        .is_some_and(|body| seen.is_active(body.controller));
    let mut blockers: Vec<&Body> = bodies
        .iter()
        .filter(|body| {
            body.is_creature()
                && !body.cant_block
                && seen.team_of(body.controller) == defender
                && !(defending_now && body.tapped)
        })
        .collect();
    let mut through = 0;
    for attacker in attacking {
        let needed = if attacker.keys.menace { 2 } else { 1 };
        let able: Vec<usize> = blockers
            .iter()
            .enumerate()
            .filter(|(_, blocker)| attacker.blockable_by(blocker))
            .map(|(at, _)| at)
            .take(needed)
            .collect();
        if able.len() == needed {
            for at in able.into_iter().rev() {
                blockers.remove(at);
            }
        } else {
            through += attacker.strength() * if attacker.keys.double_strike { 2 } else { 1 };
        }
    }
    through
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
    let own_life = teams
        .iter()
        .find(|(team, _)| *team == own_team)
        .map_or(0, |(_, life)| *life);
    teams
        .iter()
        .filter(|(team, _)| *team != own_team)
        .map(|(team, life)| {
            let against_us = pressure(seen, bodies, *team, own_team);
            let ours = pressure(seen, bodies, own_team, *team);
            Threats {
                against: life_loss(own_life, against_us),
                against_lethal: against_us >= own_life,
                ours: if flat {
                    flat_life_value(*life) - flat_life_value(*life - ours)
                } else {
                    life_loss(*life, ours)
                },
                ours_lethal: ours >= *life,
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
