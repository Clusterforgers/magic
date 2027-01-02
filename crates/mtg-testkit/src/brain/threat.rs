//! The threat model: what a permanent is worth as a danger beyond its body (card-advantage and token engines, tutors,
//! combo pieces, commanders), what a card does as interaction (counters, removal, wipes, burn, fogs, tricks), how much
//! keeping interaction in hand is worth, and how much each player threatens the seat's team.

use std::cell::RefCell;

use mtg_cards::CardDefinition;
use mtg_cards::ability::Ability;
use mtg_cards::effect::Effect;
use mtg_cards::keyword::Keyword;
use mtg_cards::modify::GameRule;
use mtg_cards::refs::{Ref, Selector};
use mtg_cards::trigger::TriggerPattern;
use mtg_core::card::CardType;
use mtg_core::ids::{ObjectId, PlayerId};
use mtg_engine::GameState;
use mtg_engine::zones::Zone;

use super::combo;
use super::eval::{creature_value, looks_ahead, permanent_value};
use super::kept::{Facts, facts};
use super::knobs::{Rule, follows};
use super::rules;
use super::seen::{Body, Seen};

/// What a card does, read once from its rules.
// Independent facts about one card.
#[allow(clippy::struct_excessive_bools)]
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Traits {
    /// A permanent ability that draws cards again and again.
    pub draws: bool,
    /// Every ability of it that draws cards does so once: as it enters, or at the cost of itself.
    pub draws_once: bool,
    /// A permanent ability that makes tokens again and again.
    pub tokens: bool,
    /// Every ability of it that makes tokens does so once.
    pub tokens_once: bool,
    /// It searches a library.
    pub tutor: bool,
    /// Every ability of it that searches one does so once.
    pub tutor_once: bool,
    /// A spell that draws cards, searches a library or takes from the top of one.
    pub finds: bool,
    /// A spell that counters a spell or ability.
    pub counter: bool,
    /// It destroys, exiles or damages one target.
    pub removal: bool,
    /// A spell that destroys or exiles many permanents without a target.
    pub wipe: bool,
    /// It deals damage.
    pub burn: bool,
    /// A spell that prevents damage or changes a rule without a target (a fog).
    pub fog: bool,
    /// A spell that changes a target's characteristics until the turn ends (a pump, protection).
    pub trick: bool,
    /// It can be cast at instant speed (an instant or a card with flash).
    pub fast: bool,
    /// It is a permanent card.
    pub permanent: bool,
}

thread_local! {
    /// The traits of the cards met, read without [`Rule::Reads`].
    static PLAIN: RefCell<Facts<Traits>> = RefCell::default();
    /// Those read with it.
    static TRAITS: RefCell<Facts<Traits>> = RefCell::default();
}

/// The traits of `card`, read from its rules once.
pub fn traits(card: &CardDefinition) -> Traits {
    let reads = follows(Rule::Reads);
    let kept = if reads { &TRAITS } else { &PLAIN };
    facts(kept, card, |card| read_traits(card, reads))
}

/// Whether `rule` keeps a spell's caster or their team from harm.
fn protects(rule: &GameRule) -> bool {
    matches!(
        rule,
        GameRule::PlayersHave { .. }
            | GameRule::LifeTotalCantChange(_)
            | GameRule::CantLoseLife { .. }
            | GameRule::CantLoseGame { .. }
            | GameRule::LifeFloor { .. }
            | GameRule::Cant { .. }
    )
}

/// [`traits`] read afresh.
fn read_traits(card: &CardDefinition, reads: bool) -> Traits {
    let instant = card.types.contains(&CardType::Instant);
    let mut traits = Traits {
        permanent: !instant && !card.types.contains(&CardType::Sorcery),
        ..Traits::default()
    };
    for rule in &card.rules {
        let has = |look: &dyn Fn(&Effect) -> bool| rules::any(rule.effects(), look);
        match rule.as_ref() {
            Ability::Keyword(Keyword::Flash) => traits.fast = true,
            Ability::Spell { targets, .. } => {
                traits.counter |= has(&|effect| matches!(effect, Effect::Counter { .. }));
                traits.finds |= has(&|effect| {
                    rules::searches(effect)
                        || rules::draws(effect)
                        || matches!(effect, Effect::LookAtTop { .. })
                });
                traits.tutor |= has(&rules::searches);
                traits.burn |= has(&|effect| matches!(effect, Effect::DealDamage { .. }));
                if targets.is_empty() {
                    traits.wipe |= has(&|effect| match effect {
                        Effect::Destroy { .. } => true,
                        Effect::Exile { what, .. } => !(reads && *what == Ref::This),
                        _ => false,
                    });
                    traits.fog |= has(&|effect| match effect {
                        Effect::Rule { rule, .. } => !reads || protects(rule),
                        Effect::Shield { .. } => true,
                        _ => false,
                    });
                } else {
                    traits.removal |= has(&rules::removes);
                    traits.trick |= has(&|effect| matches!(effect, Effect::Continuous { .. }));
                }
            }
            Ability::Triggered { targets, .. } | Ability::Activated { targets, .. }
                if !rule.is_mana_ability() =>
            {
                let once = happens_once(rule);
                if has(&rules::draws) {
                    traits.draws_once = once && (!traits.draws || traits.draws_once);
                    traits.draws = true;
                }
                if has(&rules::makes_tokens) {
                    traits.tokens_once = once && (!traits.tokens || traits.tokens_once);
                    traits.tokens = true;
                }
                if has(&rules::searches) {
                    traits.tutor_once = once && (!traits.tutor || traits.tutor_once);
                    traits.tutor = true;
                }
                if !targets.is_empty() {
                    traits.removal |= has(&rules::removes);
                }
            }
            _ => {}
        }
    }
    traits.fast |= instant;
    traits
}

/// Whether an activated or triggered ability of a permanent works once: it costs the permanent itself, or waits for it
/// to enter or leave.
fn happens_once(rule: &Ability) -> bool {
    match rule {
        Ability::Activated { .. } => rules::gives_itself_up(rule),
        Ability::Triggered {
            when: TriggerPattern::ZoneChange { what, .. },
            ..
        } => *what == Selector::this(),
        _ => false,
    }
}

/// Pairs of cards that win or make infinite resources together: either half is worth far more beside the other. They
/// count where the rules on combos are left out ([`Rule::Pieces`], [`Rule::Shield`]).
const COMBOS: &[(&str, &str)] = &[
    ("Devoted Druid", "Vizier of Remedies"),
    ("Heliod, Sun-Crowned", "Walking Ballista"),
    ("Kiki-Jiki, Mirror Breaker", "Zealous Conscripts"),
    ("Kiki-Jiki, Mirror Breaker", "Pestermite"),
    ("Kiki-Jiki, Mirror Breaker", "Deceiver Exarch"),
    ("Splinter Twin", "Pestermite"),
    ("Splinter Twin", "Deceiver Exarch"),
    ("Thassa's Oracle", "Demonic Consultation"),
    ("Thassa's Oracle", "Tainted Pact"),
    ("Laboratory Maniac", "Demonic Consultation"),
    ("Sanguine Bond", "Exquisite Blood"),
    ("Niv-Mizzet, Parun", "Curiosity"),
    ("Isochron Scepter", "Dramatic Reversal"),
    ("Underworld Breach", "Brain Freeze"),
    ("Dockside Extortionist", "Temur Sabertooth"),
    ("Basalt Monolith", "Rings of Brighthearth"),
    ("Mikaeus, the Unhallowed", "Triskelion"),
    ("Food Chain", "Eternal Scourge"),
];

/// What a combo piece named `name` controlled by `controller` adds: much when its partner is on that player's
/// battlefield, a little alone.
fn combo_value(seen: &Seen<'_>, name: &str, controller: PlayerId, bodies: &[Body]) -> f64 {
    let partners: Vec<&str> = COMBOS
        .iter()
        .filter_map(|(a, b)| {
            if *a == name {
                Some(*b)
            } else if *b == name {
                Some(*a)
            } else {
                None
            }
        })
        .collect();
    if partners.is_empty() {
        return 0.0;
    }
    let assembled = bodies.iter().any(|body| {
        body.controller == controller
            && seen
                .card(body.id)
                .is_some_and(|card| partners.contains(&card.name.as_str()))
    });
    if assembled { 25.0 } else { 3.0 }
}

/// What `body` is worth as a danger beyond its body and cost: engines, tutors, combo pieces and commanders.
pub fn engine_value(seen: &Seen<'_>, body: &Body, bodies: &[Body]) -> f64 {
    let by_nearness = combo::counts(seen, body.controller);
    let hangs = seen
        .card(body.id)
        .filter(|_| by_nearness)
        .map_or(0.0, |card| {
            combo::piece_worth(seen, card, body.controller, bodies)
        });
    engine_beside(seen, body, bodies, by_nearness) + hangs
}

/// [`engine_value`] with the few combos of [`COMBOS`], or without any where `nearness` to one is counted apart
/// ([`combo::near`]).
pub fn engine_beside(seen: &Seen<'_>, body: &Body, bodies: &[Body], nearness: bool) -> f64 {
    let Some(card) = seen.card(body.id) else {
        return 0.0;
    };
    let traits = traits(card);
    let mut value = 0.0;
    let one_shot = follows(Rule::OneShot);
    if traits.draws && !(one_shot && traits.draws_once) {
        value += 7.0;
    }
    if traits.tokens && !(one_shot && traits.tokens_once) {
        value += 4.0;
    }
    if traits.tutor && !(follows(Rule::FindsOnce) && traits.tutor_once) {
        value += 3.0;
    }
    if traits.removal && traits.permanent {
        value += 2.0;
    }
    if !nearness {
        value += combo_value(seen, &card.name, body.controller, bodies);
    }
    if seen.is_commander(body.id) {
        let dealt = seen
            .alive()
            .into_iter()
            .filter(|player| seen.is_teammate(*player))
            .map(|player| seen.commander_damage(body.id, player))
            .max()
            .unwrap_or(0);
        value += 4.0 + f64::from(dealt) * 0.6;
    }
    value
}

/// What `body` threatens all told: its value to its controller ([`permanent_value`]) and [`engine_value`].
pub fn object_threat(seen: &Seen<'_>, body: &Body, bodies: &[Body]) -> f64 {
    body_worth(body) + engine_value(seen, body, bodies)
}

/// What `body` threatens where its player's nearness to a combo is counted apart when `nearness`.
fn threat_beside(seen: &Seen<'_>, body: &Body, bodies: &[Body], nearness: bool) -> f64 {
    body_worth(body) + engine_beside(seen, body, bodies, nearness)
}

/// What the permanent `body` is worth by itself.
fn body_worth(body: &Body) -> f64 {
    if body.is_creature() {
        creature_value(body)
    } else {
        permanent_value(body)
    }
}

/// What the spell `id` on the stack threatens the seat's team with if it resolves: a permanent spell its
/// [`object_threat`], a wipe what the team's creatures are worth beyond the opponents', anything else a share of its
/// mana value.
pub fn spell_threat(seen: &Seen<'_>, id: ObjectId) -> f64 {
    let Some(card) = seen.card(id) else {
        return 0.0;
    };
    let traits = traits(card);
    let bodies = seen.bodies();
    let stops = follows(Rule::Stops);
    let caster = seen.controller(id).filter(|_| stops);
    let completes = caster.map_or(0.0, |player| {
        let finds = if combo::seeks(card) {
            combo::tutor_worth(seen, player, &bodies)
        } else {
            0.0
        };
        finds + combo::piece_worth(seen, card, player, &bodies)
    });
    if traits.permanent {
        return seen.body(id).map_or(0.0, |body| {
            completes + threat_beside(seen, &body, &bodies, stops)
        });
    }
    if traits.wipe {
        let ours: f64 = bodies
            .iter()
            .filter(|body| body.is_creature())
            .map(|body| {
                let worth = object_threat(seen, body, &bodies);
                if seen.is_teammate(body.controller) {
                    worth
                } else {
                    -worth
                }
            })
            .sum();
        return completes + ours.max(0.0);
    }
    completes + 3.0 * f64::from(seen.mana_value(id))
}

/// How much interaction of `card`'s kind is worth keeping, as a share of [`hold_value`]: wipes most, then counters,
/// removal, fogs, burn and tricks; `None` for a card that is not interaction.
pub fn interaction(card: &CardDefinition) -> Option<f64> {
    let traits = traits(card);
    let knobs = super::knobs::knobs();
    if traits.wipe {
        Some(knobs.wipe)
    } else if traits.counter {
        Some(knobs.counter)
    } else if traits.removal && !traits.permanent {
        Some(knobs.removal)
    } else if traits.fog {
        Some(knobs.fog)
    } else if traits.burn {
        Some(knobs.burn)
    } else if traits.trick && !(follows(Rule::Recalls) && traits.finds) {
        Some(knobs.trick)
    } else {
        None
    }
}

/// What one piece of interaction in the seat's hand is worth beyond a card: more the more cards the opponents hold
/// that could still bring threats, up to [`HOLD_CARDS`] of them.
pub fn hold_value(seen: &Seen<'_>) -> f64 {
    let nearness = follows(Rule::Kept) || follows(Rule::Shield);
    let bodies = if nearness { seen.bodies() } else { Vec::new() };
    hold_beside(seen, &bodies)
}

/// [`hold_value`] beside the permanents `bodies`.
fn hold_beside(seen: &Seen<'_>, bodies: &[Body]) -> f64 {
    let cards: usize = seen
        .opponents()
        .into_iter()
        .filter(|player| seen.is_alive(*player))
        .map(|player| seen.hand_size(player))
        .sum();
    let knobs = super::knobs::knobs();
    let (theirs, own) = (follows(Rule::Kept), follows(Rule::Shield));
    // An answer meets the combo of an opponent and guards the seat's own.
    let stops = if theirs {
        combo::worst(seen, bodies)
    } else {
        0.0
    };
    let guards = if own {
        combo::near(seen, seen.seat(), bodies).chance()
    } else {
        0.0
    };
    knobs.hold_base
        + knobs.hold_per_card * count(cards.min(HOLD_CARDS))
        + knobs.hold_combo * (stops + guards)
}

/// The opponents' cards counted by [`hold_value`].
const HOLD_CARDS: usize = 5;
/// What the interaction in the seat's own hand is worth beyond its cards ([`interaction`], [`hold_value`]): the most
/// valuable piece in full, each further one the knob `hold_decay` of the one before, all at `share`; beside the permanents
/// `bodies`.
pub fn held_interaction(seen: &Seen<'_>, bodies: &[Body], share: f64) -> f64 {
    let held = seen.own_hand().iter().filter_map(|id| seen.card(*id));
    let factors: Vec<f64> = held.filter_map(interaction).collect();
    if factors.is_empty() {
        return 0.0;
    }
    share * piled(factors, hold_beside(seen, bodies))
}

/// What pieces of interaction of these `factors` are worth together at `hold` a piece.
fn piled(mut factors: Vec<f64>, hold: f64) -> f64 {
    factors.sort_by(|a, b| b.total_cmp(a));
    let mut keep = 1.0;
    let mut worth = 0.0;
    for factor in factors {
        worth += factor * hold * keep;
        keep *= super::knobs::knobs().hold_decay;
    }
    worth
}

/// What [`held_interaction`] in `after` has to be corrected by for the cards the seat drew unseen since `before`: a
/// simulation draws one card of many, so each counts as what the seat's library holds on average.
pub fn average_draw(before: &GameState, after: &Seen<'_>) -> f64 {
    let seat = after.seat();
    let (had, then) = (Seen::new(before, seat), after.own_hand());
    let unseen = |id: &ObjectId| !before.zone(Zone::Hand(seat)).contains(id) && !had.visible(*id);
    let drawn: Vec<ObjectId> = then.iter().copied().filter(unseen).collect();
    if drawn.is_empty() {
        return 0.0;
    }
    let factor = |id: &ObjectId| after.state().object(*id).map(|o| interaction(o.card()));
    let library = after.state().zone(Zone::Library(seat));
    let (mut cards, mut all) = (0.0, 0.0);
    for found in library.iter().chain(&drawn).filter_map(factor) {
        cards += 1.0;
        all += found.unwrap_or(0.0);
    }
    if all == 0.0 {
        return 0.0;
    }
    let of = |id: &ObjectId| factor(id).flatten();
    let known = then.iter().filter(|id| !drawn.contains(id));
    let mut average: Vec<f64> = known.filter_map(of).collect();
    average.extend(drawn.iter().map(|_| all / cards));
    let met = then.iter().filter_map(of).collect();
    let hold = hold_beside(after, &after.bodies());
    piled(average, hold) - piled(met, hold)
}

/// The seat's mana sources that are untapped now.
pub fn open_mana(seen: &Seen<'_>, bodies: &[Body]) -> u32 {
    let open = bodies
        .iter()
        .filter(|body| body.controller == seen.seat() && !body.tapped && body.source)
        .count();
    u32::try_from(open).unwrap_or(u32::MAX)
}

/// What the mana of a counterspell counts for while no opponent holds a card: the next one drawn may be one to stop.
const UNNEEDED: f64 = 0.25;

/// Whether no opponent has a card in hand or a commander to cast, so that a counterspell waits for the next draw.
fn nothing_to_counter(seen: &Seen<'_>) -> bool {
    follows(Rule::Unneeded)
        && seen.opponents().into_iter().all(|player| {
            let leads = |id: &ObjectId| seen.is_commander(*id);
            seen.hand_size(player) == 0
                && !seen.state().zone(Zone::Command(player)).iter().any(leads)
        })
}

/// The instant-speed interaction in the seat's hand other than `except`, as (mana value, share of [`hold_value`]).
pub fn fast_interaction(seen: &Seen<'_>, except: Option<ObjectId>) -> Vec<(u32, f64)> {
    seen.own_hand()
        .iter()
        .filter(|id| Some(**id) != except)
        .filter_map(|id| {
            let card = seen.card(*id)?;
            let idle = traits(card).counter && nothing_to_counter(seen);
            let factor = interaction(card)? * if idle { UNNEEDED } else { 1.0 };
            traits(card).fast.then(|| (seen.mana_value(*id), factor))
        })
        .collect()
}

/// What nearness to a combo adds to a player's threat, for each factor e that it makes them likelier to win.
const THREAT_SCALE: f64 = 35.0;
/// The same for the [`danger`] of a player, in its own points.
const NEARING_SCALE: f64 = 1.75 * DANGER_SCALE;

/// How much `player` threatens the seat's team: board power and engines, cards in hand, mana and life.
pub fn player_threat(seen: &Seen<'_>, player: PlayerId, bodies: &[Body]) -> f64 {
    let nearness = follows(Rule::Nearing);
    let mut threat = 0.0;
    let mut sources = 0;
    for body in bodies.iter().filter(|body| body.controller == player) {
        if body.is_land() || body.makes_mana {
            sources += 1;
        }
        if !body.is_land() {
            threat += threat_beside(seen, body, bodies, nearness);
        }
    }
    let peril = if nearness {
        combo::odds(combo::near(seen, player, bodies).peril(), THREAT_SCALE)
    } else {
        0.0
    };
    threat
        + peril
        + 2.2 * count(seen.hand_size(player).min(8))
        + 0.8 * count(sources)
        + 0.25 * f64::from(seen.life(player).max(0))
}

/// Whether the seat faces more than one opponent, where whom to pressure is a choice.
pub fn many_opponents(seen: &Seen<'_>) -> bool {
    seen.alive()
        .into_iter()
        .filter(|player| !seen.is_teammate(*player))
        .count()
        > 1
}

/// What the table's recent damage adds to `player`'s worth as a target ([`mtg_engine::rivalry`]): retaliation for the
/// damage they dealt the seat's team, less a mild share for each point they took past the least-hit opponent.
pub fn rivalry_lean(seen: &Seen<'_>, player: PlayerId) -> f64 {
    let state = seen.state();
    let knobs = super::knobs::knobs();
    let opponents: Vec<PlayerId> = seen
        .alive()
        .into_iter()
        .filter(|p| !seen.is_teammate(*p))
        .collect();
    let least = opponents
        .iter()
        .map(|p| mtg_engine::rivalry::received(state, *p))
        .min()
        .unwrap_or(0);
    let hit_us: u32 = seen
        .alive()
        .into_iter()
        .filter(|p| seen.is_teammate(*p))
        .map(|p| mtg_engine::rivalry::dealt(state, player, p))
        .fold(0, u32::saturating_add);
    let taken = mtg_engine::rivalry::received(state, player).saturating_sub(least);
    knobs.rival * f64::from(hit_us.min(12)) - knobs.spread * f64::from(taken.min(12))
}

/// What the root of the worth of a player's board adds to their [`danger`].
const DANGER_BOARD: f64 = 1.3;
/// What each card in hand adds to it.
const DANGER_CARD: f64 = 2.0;
/// What each mana source adds to it.
const DANGER_MANA: f64 = 1.7;
/// What each point of life adds to it.
const DANGER_LIFE: f64 = 0.45;
/// The danger that makes a player as likely again as another to win: Euler's number times.
pub const DANGER_SCALE: f64 = 10.0;

/// The [`danger`] of a side by the worth of its board, its cards in hand, its mana sources and its life.
pub fn danger_of(board: f64, cards: f64, sources: f64, life: i32) -> f64 {
    DANGER_BOARD * board.max(0.0).sqrt()
        + DANGER_CARD * cards
        + DANGER_MANA * sources
        + DANGER_LIFE * f64::from(life.max(0))
}

/// How near `player` is to winning, by what the winners of whole games had more of than the others while the game was
/// still open (`examples/aim_watch`): life, mana and cards in hand, and a board that counts less the bigger it is.
pub fn danger(seen: &Seen<'_>, player: PlayerId, bodies: &[Body]) -> f64 {
    let nearness = follows(Rule::Nearing);
    let (mut board, mut sources) = (0.0, 0);
    for body in bodies.iter().filter(|body| body.controller == player) {
        if body.is_land() || body.makes_mana {
            sources += 1;
        }
        if !body.is_land() {
            board += threat_beside(seen, body, bodies, nearness);
        }
    }
    danger_of(
        board,
        count(seen.hand_size(player).min(8)),
        count(sources),
        seen.life(player),
    ) + nearing(seen, player, bodies)
}

/// What nearness to a combo adds to the [`danger`] of `player` ([`Rule::Nearing`]).
pub fn nearing(seen: &Seen<'_>, player: PlayerId, bodies: &[Body]) -> f64 {
    if follows(Rule::Nearing) {
        combo::odds(combo::near(seen, player, bodies).peril(), NEARING_SCALE)
    } else {
        0.0
    }
}

/// The chance of each of several sides to win against the others, by the [`danger`] of each.
pub fn chances(dangers: &[f64]) -> Vec<f64> {
    let most = dangers.iter().copied().fold(f64::MIN, f64::max);
    let keen = super::knobs::knobs().keen / DANGER_SCALE;
    let odds: Vec<f64> = dangers.iter().map(|d| (keen * (d - most)).exp()).collect();
    let all: f64 = odds.iter().sum();
    odds.into_iter().map(|odd| odd / all).collect()
}

/// `player`'s worth as the target of the seat's attacks and harmful spells at a table of several opponents: how near
/// they are to winning ([`danger`]) and the [`rivalry_lean`]; low life alone adds nothing. A brain that does not search
/// ahead goes by the threat on the board ([`player_threat`]): it cannot see what an attack at the likely winner costs.
pub fn aim_worth(seen: &Seen<'_>, player: PlayerId, bodies: &[Body]) -> f64 {
    aim_worths(seen, &[player], bodies)
        .first()
        .copied()
        .unwrap_or(0.0)
}

/// [`aim_worth`] of each of `players`; with the knob [`super::knobs::Knobs::winner_aim`] by the chances the model of who
/// wins gives them.
pub fn aim_worths(seen: &Seen<'_>, players: &[PlayerId], bodies: &[Body]) -> Vec<f64> {
    if aims_by_the_model(seen, bodies) {
        let dangers = super::winner::dangers(seen, bodies);
        let of = |player: &PlayerId| {
            let danger = dangers.iter().find(|(of, _)| of == player);
            danger.map_or(0.0, |(_, danger)| *danger) + rivalry_lean(seen, *player)
        };
        return players.iter().map(of).collect();
    }
    let worth = |player: &PlayerId| read_worth(seen, *player, bodies);
    players.iter().map(worth).collect()
}

/// Whether the model of who wins says whom to go at: it tells a player who is about to win with a combo from the others.
fn aims_by_the_model(seen: &Seen<'_>, bodies: &[Body]) -> bool {
    let knobs = super::knobs::knobs();
    let near = |player: &PlayerId| combo::near(seen, *player, bodies).chance() >= knobs.winner_from;
    knobs.winner_aim > if looks_ahead() { 1.5 } else { 0.5 }
        && (knobs.winner_from <= 0.0 || seen.opponents().iter().any(near))
}

/// [`aim_worth`] without the model.
fn read_worth(seen: &Seen<'_>, player: PlayerId, bodies: &[Body]) -> f64 {
    let threat = if follows(Rule::Contender) && looks_ahead() {
        danger(seen, player, bodies)
    } else {
        player_threat(seen, player, bodies)
    };
    threat + rivalry_lean(seen, player)
}

/// A small count as a float.
fn count(n: usize) -> f64 {
    f64::from(u32::try_from(n).unwrap_or(u32::MAX))
}

#[cfg(test)]
mod tests {
    //! Goal: card traits are read from the rules of real cards, and interaction ranks wipes above counters above
    //! removal above tricks. A player's danger grows with everything the winners have more of, whoever sits there, and
    //! the chances to win follow it.
    use rstest::rstest;

    use super::*;
    use crate::corpus::card;

    #[rstest]
    #[case::counterspell("Counterspell", |t: Traits| t.counter && t.fast)]
    #[case::doom_blade("Doom Blade", |t: Traits| t.removal && t.fast)]
    #[case::wrath("Wrath of God", |t: Traits| t.wipe && !t.fast)]
    #[case::bolt("Lightning Bolt", |t: Traits| t.burn && t.removal)]
    #[case::growth("Giant Growth", |t: Traits| t.trick && !t.removal)]
    #[case::study("Rhystic Study", |t: Traits| t.draws && t.permanent)]
    #[case::bears("Grizzly Bears", |t: Traits| t == Traits { permanent: true, ..Traits::default() })]
    fn traits_are_read_from_the_rules(#[case] name: &str, #[case] holds: fn(Traits) -> bool) {
        let read = traits(&card(name).unwrap());
        assert!(holds(read), "{name}: {read:?}");
    }

    #[test]
    fn counters_are_worth_keeping_more_than_removal_and_tricks() {
        let worth = |name: &str| interaction(&card(name).unwrap()).unwrap_or(0.0);
        assert!(worth("Wrath of God") > worth("Counterspell"));
        assert!(worth("Counterspell") > worth("Doom Blade"));
        assert!(worth("Doom Blade") > worth("Giant Growth"));
        assert!(worth("Giant Growth") > worth("Grizzly Bears"));
    }

    #[rstest]
    #[case::board([40.0, 3.0, 5.0], 30, [20.0, 3.0, 5.0], 30)]
    #[case::cards([20.0, 5.0, 5.0], 30, [20.0, 3.0, 5.0], 30)]
    #[case::mana([20.0, 3.0, 8.0], 30, [20.0, 3.0, 5.0], 30)]
    #[case::life([20.0, 3.0, 5.0], 38, [20.0, 3.0, 5.0], 30)]
    #[case::the_builder_before_the_bigger_board([10.0, 6.0, 9.0], 36, [30.0, 1.0, 5.0], 20)]
    fn who_is_ahead_is_the_likelier_winner(
        #[case] ahead: [f64; 3],
        #[case] life: i32,
        #[case] behind: [f64; 3],
        #[case] lower: i32,
    ) {
        let more = danger_of(ahead[0], ahead[1], ahead[2], life);
        let less = danger_of(behind[0], behind[1], behind[2], lower);
        assert!(more > less);
        let chances = chances(&[less, more, less]);
        assert!(chances[1] > chances[0] && chances[0] > 0.0);
        assert!((chances[0] - chances[2]).abs() < 1e-12);
        assert!((chances.iter().sum::<f64>() - 1.0).abs() < 1e-9);
    }

    proptest::proptest! {
        #[test]
        fn chances_are_shares_of_one(dangers in proptest::collection::vec(0.0..500.0_f64, 1..6)) {
            let chances = chances(&dangers);
            proptest::prop_assert!((chances.iter().sum::<f64>() - 1.0).abs() < 1e-9);
            for (at, chance) in chances.iter().enumerate() {
                proptest::prop_assert!((0.0..=1.0 + 1e-9).contains(chance));
                for (other, theirs) in chances.iter().enumerate() {
                    proptest::prop_assert!(dangers[at] < dangers[other] || chance >= theirs);
                }
            }
        }
    }

    /// Equal boards are worth the same as a target in every seat.
    #[rstest]
    fn equal_boards_are_equal_targets(
        #[values(0, 1, 2, 3)] seat: usize,
        #[values(3, 40)] life: i32,
    ) {
        use crate::cards::{creature, forest};
        use crate::scenario::{Scenario, ready};
        let mut scenario = Scenario::new(4);
        for at in 0..4 {
            let mut board: Vec<_> = (0..4).map(|_| ready(forest())).collect();
            board.push(ready(creature("Bear", 2, &[], 2, 2)));
            scenario = scenario.battlefield(at, board).life(at, life);
        }
        let engine = scenario.build().unwrap();
        let seen = Seen::new(engine.state(), PlayerId::from_index(seat));
        let bodies = seen.bodies();
        let worths: Vec<f64> = (seen.opponents().into_iter())
            .map(|player| aim_worth(&seen, player, &bodies))
            .collect();
        assert_eq!(worths.len(), 3);
        assert!(worths.iter().all(|worth| (worth - worths[0]).abs() < 1e-9));
    }
}
