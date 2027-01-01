//! What an answer in hand can do about the combo of an opponent: a counterspell meets the card still to be cast, removal
//! a piece that lies on the table and that it may be aimed at and takes away.

use mtg_cards::ability::Ability;
use mtg_cards::effect::Effect;
use mtg_core::ids::{ObjectId, PlayerId};
use mtg_engine::choose::{Target, legal_targets};

use super::super::aim::size;
use super::super::rules;
use super::super::seen::{Body, Seen};
use super::super::threat::traits;
use super::{Near, near, piece};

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
