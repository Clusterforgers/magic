//! What an answer costs a seat whose creatures may not attack somebody any more because of it: the counters of Orzhov
//! Advokist, taken turn after turn, keep the biggest army at home.

use mtg_core::ids::{ObjectId, PlayerId};
use mtg_engine::Engine;
use mtg_engine::characteristics::cant_attack_defender;
use mtg_engine::zones::Zone;

use super::combat::sure_damage;
use super::eval::life_loss;
use super::knobs::{Rule, follows};
use super::seen::{Body, Seen};

/// What the attack that takes out an opponent is worth.
const KILL: f64 = 60.0;
/// What a point of life an opponent keeps counts, as in a combat forecast.
const LIFE_SHARE: f64 = 0.5;

/// What `seat` loses by no longer being allowed the attacks it could make in `before` once an answer has led to
/// `after`: what the best of them is worth beyond the best that is left.
pub fn cost(before: &Engine, after: &Engine, seat: PlayerId) -> f64 {
    if !follows(Rule::Truce) || after.result().is_some() {
        return 0.0;
    }
    let seen = Seen::new(before.state(), seat);
    let foes = seen.opponents();
    let barred = |id: ObjectId, player: PlayerId| {
        let state = after.state();
        // A creature that died or left is the evaluation's to count.
        state
            .object(id)
            .is_some_and(|object| object.zone() == Zone::Battlefield)
            && cant_attack_defender(state, id, player, false)
            && !cant_attack_defender(before.state(), id, player, false)
    };
    let own = |id: &&ObjectId| seen.controller(**id) == Some(seat);
    let news = |id: &ObjectId| foes.iter().any(|player| barred(*id, *player));
    if !seen.battlefield().iter().filter(own).any(news) {
        return 0.0;
    }
    let bodies = seen.bodies();
    let sends = |player: PlayerId, engine: &Engine| -> Vec<ObjectId> {
        let own = bodies
            .iter()
            .filter(|body| body.controller == seat && attacks(body));
        own.map(|body| body.id)
            .filter(|id| !cant_attack_defender(engine.state(), *id, player, false))
            .collect()
    };
    let worth = |player: PlayerId, sent: &[ObjectId]| {
        let (life, damage) = (seen.life(player), sure_damage(&seen, &bodies, sent, player));
        if damage >= life {
            KILL
        } else {
            LIFE_SHARE * life_loss(life, damage)
        }
    };
    let best = |engine: &Engine| {
        let worths = foes
            .iter()
            .map(|player| worth(*player, &sends(*player, engine)));
        worths.fold(0.0, f64::max)
    };
    (best(before) - best(after)).max(0.0)
}

/// Whether `body` is a creature that attacks in its controller's next combat.
fn attacks(body: &Body) -> bool {
    body.is_creature() && !body.cant_attack && !body.keys.defender
}
