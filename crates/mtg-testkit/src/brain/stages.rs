//! What a permanent has become for good and no counter shows: the level a Class has reached, a stone that is harnessed.

use mtg_cards::effect::Effect;
use mtg_engine::object::PermanentState;

use super::rules;
use super::seen::{Body, Seen};

/// What one more level gives beside [`PER_MANA`] for what it cost.
const LEVEL: f64 = 1.0;
/// What each mana paid for a level is worth.
const PER_MANA: f64 = 0.2;
/// What an ability that works once its permanent is harnessed is worth.
const HARNESSED: f64 = 4.0;

/// The level of `permanent` and whether it is harnessed.
pub fn reached(permanent: &PermanentState) -> (u32, bool) {
    (permanent.level(), permanent.harnessed())
}

/// What the levels `body` has reached and its being harnessed are worth to its controller.
pub fn worth(seen: &Seen<'_>, body: &Body) -> f64 {
    let object = seen.state().object(body.id);
    let (Some(permanent), Some(card)) = (
        object.and_then(|object| object.permanent()),
        seen.card(body.id),
    ) else {
        return 0.0;
    };
    let (level, harnessed) = reached(permanent);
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
