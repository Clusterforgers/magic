//! What a permanent has become for good and no counter shows: the level a Class has reached, a stone that is harnessed.

use mtg_cards::effect::Effect;
use mtg_core::ids::ObjectId;
use mtg_engine::GameState;
use mtg_engine::characteristics::goaded_by;

use super::rules;
use super::seen::{Body, Seen};

/// What one more level gives beside [`PER_MANA`] for what it cost.
const LEVEL: f64 = 1.0;
/// What each mana paid for a level is worth.
const PER_MANA: f64 = 0.2;
/// What an ability that works once its permanent is harnessed is worth.
const HARNESSED: f64 = 9.0;

/// The level of the permanent `id`, whether it is harnessed and how many players goaded it.
pub fn reached(state: &GameState, id: ObjectId) -> (u32, bool, usize) {
    let permanent = state.object(id).and_then(|object| object.permanent());
    permanent.map_or((0, false, 0), |permanent| {
        let goaded = goaded_by(state, id).len();
        (permanent.level(), permanent.harnessed(), goaded)
    })
}

/// What the levels `body` has reached and its being harnessed are worth to its controller.
pub fn worth(seen: &Seen<'_>, body: &Body) -> f64 {
    let Some(card) = seen.card(body.id) else {
        return 0.0;
    };
    let (level, harnessed, _) = reached(seen.state(), body.id);
    let mut worth = if harnessed { HARNESSED } else { 0.0 };
    if level > 1 {
        for rule in &card.rules {
            let gives = |effect: &Effect| matches!(effect, Effect::BecomeLevel { level: given } if *given <= level);
            if rules::any(rule.effects(), &gives) {
                worth += LEVEL + PER_MANA * f64::from(rules::mana(rule));
            }
        }
    }
    worth
}
