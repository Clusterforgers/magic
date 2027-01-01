//! What an answer in hand can do about the combo of an opponent: a counterspell meets the card still to be cast, removal
//! a piece that lies on the table and that it may be aimed at and takes away.

use mtg_cards::ability::Ability;
use mtg_cards::effect::Effect;
use mtg_core::card::CardType;
use mtg_core::ids::{ObjectId, PlayerId};
use mtg_engine::choose::{Target, legal_targets};
use mtg_engine::decision::PriorityOptions;

use super::super::aim::size;
use super::super::knobs::{Rule, follows};
use super::super::rules;
use super::super::seen::{Body, Seen};
use super::super::threat::traits;
use super::{Near, combo, near, piece};

/// Whether `effect` takes the permanent `body` away.
fn takes(effect: &Effect, body: &Body) -> bool {
    match effect {
        Effect::DealDamage { amount, .. } => {
            body.is_creature() && size(amount) >= f64::from(body.toughness())
        }
        effect => rules::removes(effect),
    }
}

/// The permanents among `bodies` that the spell `id` of the seat may be aimed at and takes away.
fn aimed<'b>(seen: &Seen<'_>, id: ObjectId, bodies: &'b [Body]) -> Vec<&'b Body> {
    let Some(card) = seen.card(id) else {
        return Vec::new();
    };
    let mut found: Vec<&Body> = Vec::new();
    for rule in &card.rules {
        let Ability::Spell { targets, .. } = rule.as_ref() else {
            continue;
        };
        for spec in targets {
            let legal = legal_targets(seen.state(), spec, id, seen.seat());
            let hit = |body: &&Body| {
                legal
                    .iter()
                    .any(|target| matches!(target, Target::Object(object) if object.id == body.id))
                    && rules::any(rule.effects(), &|effect| takes(effect, body))
            };
            found.extend(bodies.iter().filter(hit));
        }
    }
    found
}

/// The piece on the table of `player` that the spell `id` in the seat's hand takes away and that the most of the chance
/// `nearness` hangs on, with that share.
pub fn piece_met(
    seen: &Seen<'_>,
    id: ObjectId,
    player: PlayerId,
    nearness: &Near,
    bodies: &[Body],
) -> Option<(ObjectId, f64)> {
    let theirs: Vec<Body> = bodies
        .iter()
        .filter(|body| body.controller == player)
        .filter(|body| seen.card(body.id).and_then(piece).is_some())
        .cloned()
        .collect();
    if theirs.is_empty() {
        return None;
    }
    let share = |body: &Body| {
        let piece = seen.card(body.id).and_then(piece)?;
        let left = nearness.without(Some(piece));
        Some((body.id, nearness.chance() - left)).filter(|(_, share)| *share > 0.0)
    };
    let met = aimed(seen, id, &theirs).into_iter().filter_map(share);
    met.max_by(|a, b| a.1.total_cmp(&b.1))
}

/// The least chance of a combo that lies whole for which an answer is spent at once.
const CERTAIN: f64 = 0.5;

/// The answer among `options` that breaks the combo of an opponent who has it whole and a card of it on top of the stack,
/// with what it is aimed at: a counterspell meets that card, removal the piece on the table that most hangs on. Each round
/// of such a combo takes little, so that no look at the next plays shows what it comes to.
pub fn last_chance(seen: &Seen<'_>, options: &PriorityOptions) -> Option<(ObjectId, ObjectId)> {
    if !follows(Rule::LastChance) {
        return None;
    }
    let state = seen.state();
    let top = state.object(*state.stack().last()?)?;
    let player = top.controller();
    if !seen.opponents().contains(&player) {
        return None;
    }
    let source = top
        .ability()
        .map_or(top.id(), |ability| ability.source().id);
    let card = seen.card(source)?;
    let own = piece(card)?;
    let bodies = seen.bodies();
    let mut nearest = near(seen, player, &bodies);
    nearest.lines.retain(|line| {
        line.missing.is_none()
            && line.chance >= CERTAIN
            && combo(line.combo).is_some_and(|combo| combo.takes(own))
    });
    if nearest.lines.is_empty() {
        return None;
    }
    let spell = top.ability().is_none();
    // A permanent is met on the table, once its ability shows that the combo runs.
    let waits = spell
        && !card.types.contains(&CardType::Instant)
        && !card.types.contains(&CardType::Sorcery);
    let met = options.castable.iter().filter_map(|id| {
        let read = seen.card(*id).map(traits)?;
        let (at, share) = if spell && read.counter && reaches(seen, *id, top.id()) {
            (top.id(), 1.0)
        } else if read.removal && !waits {
            piece_met(seen, *id, player, &nearest, &bodies)?
        } else {
            return None;
        };
        Some((share, std::cmp::Reverse(seen.mana_value(*id)), *id, at))
    });
    let best = met.max_by(|a, b| a.0.total_cmp(&b.0).then(a.1.cmp(&b.1)));
    best.map(|(_, _, id, at)| (id, at))
}

/// Whether the spell `id` of the seat may be aimed at the object `at`.
fn reaches(seen: &Seen<'_>, id: ObjectId, at: ObjectId) -> bool {
    let specs = seen.card(id).into_iter().flat_map(|card| &card.rules);
    let specs = specs.filter_map(|rule| match rule.as_ref() {
        Ability::Spell { targets, .. } => Some(targets),
        _ => None,
    });
    specs.flatten().any(|spec| {
        let legal = legal_targets(seen.state(), spec, id, seen.seat());
        let hit = |target: &Target| target.object().is_some_and(|object| object.id == at);
        legal.iter().any(hit)
    })
}

/// The most of an opponent's chance to have a combo whole soon that the instant `id` in the seat's hand stops when its
/// mana is kept, from 0 to 1.
pub fn meets(seen: &Seen<'_>, id: ObjectId, bodies: &[Body]) -> f64 {
    let Some(read) = seen.card(id).map(traits) else {
        return 0.0;
    };
    let mut most: f64 = 0.0;
    for player in seen.opponents().into_iter().filter(|p| seen.is_alive(*p)) {
        let nearest = near(seen, player, bodies);
        if nearest.lines.is_empty() {
            continue;
        }
        if read.counter {
            // What lies on the table already is past countering.
            most = most.max(nearest.to_come());
        }
        if read.removal {
            let met = piece_met(seen, id, player, &nearest, bodies);
            most = most.max(met.map_or(0.0, |(_, share)| share));
        }
    }
    most
}
