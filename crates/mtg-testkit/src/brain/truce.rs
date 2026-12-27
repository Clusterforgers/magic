//! What an answer costs a seat whose creatures may not attack somebody because of it, now or in its next turn: the
//! counters of Orzhov Advokist or the card of The Second Doctor, taken turn after turn, keep the biggest army at home.

use mtg_cards::modify::{Duration, Prohibited};
use mtg_core::ids::{ObjectId, PlayerId};
use mtg_engine::Engine;
use mtg_engine::characteristics::cant_attack_defender;
use mtg_engine::choose::Target;
use mtg_engine::keywords::summoning_sick;
use mtg_engine::rules::{Rule as GameRule, RuleEffect};
use mtg_engine::state::GameState;
use mtg_engine::turn::Step;
use mtg_engine::zones::Zone;

use super::combat::sure_damage;
use super::eval::life_loss;
use super::knobs::{Rule, follows};
use super::seen::{Body, Seen};

/// What the attack that takes out an opponent is worth.
const KILL: f64 = 60.0;
/// What a point of life an opponent keeps counts, as in a combat forecast.
const LIFE_SHARE: f64 = 0.5;

/// An answer between two positions that may keep the creatures of a seat from attacking.
struct Barred<'a> {
    before: &'a GameState,
    after: &'a GameState,
    seat: PlayerId,
    /// The rules the answer began that last until an attack of the seat.
    begun: Vec<&'a RuleEffect>,
}

impl<'a> Barred<'a> {
    fn new(before: &'a Engine, after: &'a Engine, seat: PlayerId) -> Barred<'a> {
        let (before, after) = (before.state(), after.state());
        let ahead = attacks_now(before, seat);
        let lasts = |effect: &RuleEffect| {
            let short = matches!(
                effect.duration,
                Duration::UntilEndOfTurn | Duration::UntilEndOfCombat
            );
            ahead || !short
        };
        let held =
            |effect: &RuleEffect| before.rule_effects().iter().any(|old| old.id == effect.id);
        let begun = after.rule_effects().iter();
        Barred {
            before,
            after,
            seat,
            begun: begun
                .filter(|effect| lasts(effect) && !held(effect))
                .collect(),
        }
    }

    /// Whether the answer keeps the creature `id` from an attack at `player` it could make before.
    fn bars(&self, id: ObjectId, player: PlayerId) -> bool {
        // A creature that died or left is the evaluation's to count.
        let stays = self.after.object(id);
        if stays.is_none_or(|object| object.zone() != Zone::Battlefield)
            || cant_attack_defender(self.before, id, player, false)
        {
            return false;
        }
        cant_attack_defender(self.after, id, player, false)
            || self
                .begun
                .iter()
                .any(|effect| forbids(effect, (self.seat, id), player))
    }
}

/// Whether a rule keeps the creature of a seat from attacking `player`: "that player can't attack you during their next
/// turn".
fn forbids(effect: &RuleEffect, (seat, id): (PlayerId, ObjectId), player: PlayerId) -> bool {
    let GameRule::Cant { who, action } = &effect.rule else {
        return false;
    };
    let Prohibited::R118Attack { you, .. } = **action else {
        return false;
    };
    let about = who.iter().any(|subject| match subject {
        Target::Player(named) => *named == seat,
        Target::Object(named) => named.id == id,
    });
    about && (!you || effect.controller == player)
}

/// Whether `seat` has the attack of this turn ahead of it.
fn attacks_now(state: &GameState, seat: PlayerId) -> bool {
    state.turn().active() == seat && state.turn().step() < Step::DeclareAttackers
}

/// What `seat` loses by no longer being allowed the attacks it could make in `before` once an answer has led to
/// `after`: what the best of them is worth beyond the best that is left.
pub fn cost(before: &Engine, after: &Engine, seat: PlayerId) -> f64 {
    if !follows(Rule::Truce) || after.result().is_some() {
        return 0.0;
    }
    let seen = Seen::new(before.state(), seat);
    let foes = seen.opponents();
    let barred = Barred::new(before, after, seat);
    let own = |id: &&ObjectId| seen.controller(**id) == Some(seat);
    let news = |id: &ObjectId| foes.iter().any(|player| barred.bars(*id, *player));
    if !seen.battlefield().iter().filter(own).any(news) {
        return 0.0;
    }
    let bodies = seen.bodies();
    let now = attacks_now(before.state(), seat);
    let ready = |body: &&Body| {
        let rested = !body.tapped && !summoning_sick(before.state(), body.id);
        body.controller == seat && attacks(body) && (rested || !now)
    };
    let army: Vec<ObjectId> = bodies.iter().filter(ready).map(|body| body.id).collect();
    let going = |player: PlayerId, left: bool| -> Vec<ObjectId> {
        let goes = |id: &ObjectId| {
            let kept = left && barred.bars(*id, player);
            !kept && !cant_attack_defender(before.state(), *id, player, false)
        };
        army.iter().copied().filter(goes).collect()
    };
    let worth = |player: PlayerId, sent: &[ObjectId]| {
        let (life, damage) = (seen.life(player), sure_damage(&seen, &bodies, sent, player));
        if damage >= life {
            KILL
        } else {
            LIFE_SHARE * life_loss(life, damage)
        }
    };
    let best = |left: bool| {
        let worths = foes
            .iter()
            .map(|player| worth(*player, &going(*player, left)));
        worths.fold(0.0, f64::max)
    };
    (best(false) - best(true)).max(0.0)
}

/// Whether `body` is a creature that attacks in its controller's next combat.
fn attacks(body: &Body) -> bool {
    body.is_creature() && !body.cant_attack && !body.keys.defender
}
