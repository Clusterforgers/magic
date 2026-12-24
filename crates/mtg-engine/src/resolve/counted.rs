//! The variable amounts a step works out ("X", "for each", "the number of"), noted with what they count so the log and
//! the stack say why an effect did as much as it did (`docs/engine.md`, Counted amounts).

use std::cell::RefCell;

use mtg_cards::value::Amount;
use mtg_core::ids::ObjectId;

use super::{Cx, Resolving, Scope, prim, rules_of, scope_of, tree};
use crate::events::Counted;
use crate::object::ObjectRef;
use crate::state::GameState;

/// The most amounts one step notes; a step that counts more says the first ones.
const MOST: usize = 4;

/// Notes that `amount` stood for `value`, once, when it varies and reads nothing hidden.
pub(super) fn note(noted: &RefCell<Vec<Counted>>, amount: &Amount, value: i64) {
    if !varies(amount) || reads_hidden(amount) {
        return;
    }
    let counted = Counted {
        value,
        reason: mtg_cards::read::amount_words(amount),
    };
    let mut list = noted.borrow_mut();
    if list.len() < MOST && !list.contains(&counted) {
        list.push(counted);
    }
}

/// Whether the amount is more than a printed number or a share announced with the spell.
fn varies(amount: &Amount) -> bool {
    !matches!(
        amount,
        Amount::Fixed(_) | Amount::Divided | Amount::EvenShare(_) | Amount::Drafted(_)
    )
}

/// Whether the amount looks into a hand or a library, whose count of a kind of card is no one else's to read.
fn reads_hidden(amount: &Amount) -> bool {
    serde_json::to_string(amount)
        .is_ok_and(|json| json.contains("\"Hand\"") || json.contains("\"Library\""))
}

/// The noted amounts with the name of `source` for `~`.
pub(super) fn named(state: &GameState, source: ObjectRef, noted: Vec<Counted>) -> Vec<Counted> {
    let name = state
        .object(source.id)
        .map_or_else(|| "this".to_owned(), |object| object.card().name.clone());
    noted
        .into_iter()
        .map(|counted| Counted {
            reason: counted.reason.replace('~', &name),
            ..counted
        })
        .collect()
}

/// The variable amounts the spell or ability `id` on the stack would work out if it resolved now, each effect of its
/// rules read in the state as it is: a preview that changes with the game, empty when it counts nothing.
pub fn amounts_ahead(state: &GameState, id: ObjectId) -> Vec<Counted> {
    crate::faces::remembered(state, crate::faces::amounts_table, id, || {
        amounts_now(state, id)
    })
}

/// [`amounts_ahead`], worked out afresh.
fn amounts_now(state: &GameState, id: ObjectId) -> Vec<Counted> {
    let Some(object) = state
        .object(id)
        .filter(|object| state.stack().contains(&object.id()))
    else {
        return Vec::new();
    };
    let Some(rules) = rules_of(state, object) else {
        return Vec::new();
    };
    let resolving = Resolving::begin(id);
    let noted = RefCell::new(Vec::new());
    let effects = rules.effects();
    let chosen = &object.choices().modes;
    for position in steps_ahead(effects, chosen) {
        let Some(effect) = tree::effect_at(effects, chosen, &position) else {
            continue;
        };
        let at = Resolving {
            position,
            ..resolving.clone()
        };
        let scope = Scope {
            noted: Some(&noted),
            ..scope_of(state, object, &at, &rules)
        };
        let source = scope.source;
        let cx = Cx {
            scope,
            resolving: &at,
        };
        // A step that asks or needs an earlier step's names still notes what it counted before it stopped.
        let _ = prim::run(&cx, effect);
        if noted.borrow().len() >= MOST {
            return named(state, source, noted.take());
        }
    }
    let source = object.ability().map_or_else(
        || object.reference(),
        crate::abilities::AbilityObject::source,
    );
    named(state, source, noted.take())
}

/// The positions `amounts_ahead` reads: each effect of the list, and for a `Modal` the effects of the modes chosen in
/// the order they happen (a branch per mode chosen, `tree`), since which run is known from the announcement.
fn steps_ahead(effects: &[mtg_cards::effect::Effect], chosen: &[usize]) -> Vec<Vec<usize>> {
    let mut positions = Vec::new();
    for (index, effect) in effects.iter().enumerate() {
        let mtg_cards::effect::Effect::Modal { modes, .. } = effect else {
            positions.push(vec![index]);
            continue;
        };
        for (branch, mode) in chosen.iter().enumerate() {
            let steps = modes.get(*mode).map_or(0, |mode| mode.effects.len());
            positions.extend((0..steps).map(|step| vec![index, branch, step]));
        }
    }
    positions
}

impl<'a> Scope<'a> {
    /// The scope with the amounts it works out noted in `noted`.
    pub(super) fn noting(self, noted: &'a RefCell<Vec<Counted>>) -> Self {
        Scope {
            noted: Some(noted),
            ..self
        }
    }
}

/// How the step `effect` judged a condition on the way its source was cast, in words ("Desolation Giant was kicked");
/// none for a step that is no `If` or judges anything else.
pub(super) fn branch(cx: &Cx<'_>, effect: &mtg_cards::effect::Effect) -> Option<String> {
    let mtg_cards::effect::Effect::If { condition, .. } = effect else {
        return None;
    };
    let source = cx.scope.state.object(cx.scope.source.id)?;
    let held = cx.scope.holds(condition).ok()?;
    crate::announce::branch_words(&source.card().name, source.card(), condition, held)
}
