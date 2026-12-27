//! What a play gives that no table shows: a card searched onto the top of the library, a look at the next draws, a card
//! chosen from the graveyard for the one spent.

use mtg_cards::ability::Ability;
use mtg_cards::cost::CostItem;
use mtg_cards::effect::{Destination, Effect, Place};
use mtg_cards::refs::{Pred, Ref, Selector, Targetable, ZoneKind};
use mtg_engine::decision::PriorityAction;
use mtg_engine::turn::Step;

use super::knobs::{Rule, follows};
use super::priority::Window;
use super::rules;
use super::seen::Seen;

/// What a chosen card on top of the library is worth: as much as the card that put it there, and a little for the choice.
const CHOSEN: f64 = 2.6;
/// What a look at the next draws, or a chosen card for a spent one, is worth with mana that is left over.
const LOOK: f64 = 0.3;

/// What `play` is worth to the seat beside the table it leaves, with mana that is left over at the end of a turn; 0 when it
/// does nothing of the kind.
pub(super) fn worth(seen: &Seen<'_>, window: Window, play: &PriorityAction) -> f64 {
    let rules: Vec<&Ability> = match play {
        PriorityAction::Activate(ability) => rules::printed(seen, *ability).into_iter().collect(),
        PriorityAction::CastSpell(id) => seen.card(*id).map_or_default(|card| {
            let spells = card.rules.iter().map(AsRef::as_ref);
            spells
                .filter(|rule| matches!(rule, Ability::Spell { .. }))
                .collect()
        }),
        _ => return 0.0,
    };
    let late =
        window == Window::EndStep || window == Window::Main && seen.turn().step() == Step::Main2;
    if !late {
        return 0.0;
    }
    let mut worth = 0.0;
    for rule in rules {
        if follows(Rule::OnTop) && searches_to_top(rule.effects()) {
            worth += CHOSEN;
        } else if follows(Rule::Peeks) && only_looks(rule)
            || follows(Rule::Recalls) && matches!(rule, Ability::Spell { .. }) && recalls(rule)
        {
            worth += LOOK;
        }
    }
    worth
}

/// Whether `play` uses an ability that only looks at the next draws: once a turn is enough.
pub(super) fn looks(seen: &Seen<'_>, play: &PriorityAction) -> bool {
    let PriorityAction::Activate(ability) = play else {
        return false;
    };
    follows(Rule::Peeks) && rules::printed(seen, *ability).is_some_and(only_looks)
}

/// Whether `effects` put a card they searched a library for where it is drawn next.
fn searches_to_top(effects: &[Effect]) -> bool {
    let each = rules::each(effects);
    each.iter().any(|effect| rules::searches(effect))
        && each.iter().any(|effect| {
            matches!(
                effect,
                Effect::Move {
                    to: Destination::Library {
                        place: Place::Top | Place::Below(1 | 2),
                        ..
                    },
                    ..
                }
            )
        })
}

/// Whether `rule` returns a card from a graveyard to the hand.
fn recalls(rule: &Ability) -> bool {
    let buried =
        |from: &Selector| rules::asks(from, &|pred| *pred == Pred::In(ZoneKind::Graveyard));
    let targets = rule.targets().iter();
    let mut objects = targets.filter_map(|target| match &target.what {
        Targetable::Object(from) => Some(from),
        _ => None,
    });
    let each = rules::each(rule.effects());
    let chosen = |effect: &&Effect| matches!(effect, Effect::Choose { from: Ref::Each(from), .. } if buried(from));
    (objects.any(buried) || each.iter().any(chosen))
        && each.iter().any(|effect| {
            matches!(
                effect,
                Effect::Move {
                    to: Destination::Hand,
                    ..
                }
            )
        })
}

/// Whether `rule` costs only mana and its own tap and does no more than show and order the top of a library.
fn only_looks(rule: &Ability) -> bool {
    let each = rules::each(rule.effects());
    let cheap = |item: &CostItem| matches!(item, CostItem::Mana(_) | CostItem::Tap);
    rules::costs(rule).iter().all(cheap)
        && each.iter().any(|effect| {
            matches!(
                effect,
                Effect::LookAtTop { .. } | Effect::Scry { .. } | Effect::Surveil { .. }
            )
        })
        && each.iter().all(|effect| {
            rules::shows(effect)
                || matches!(
                    effect,
                    Effect::Move {
                        to: Destination::Library { .. },
                        ..
                    }
                )
        })
}
