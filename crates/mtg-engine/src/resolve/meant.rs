//! What the words of an effect refer back to: the object "it" stands for, the player "that player" is, the number of
//! "that many" and of X, so that a question names them.

use mtg_cards::effect::Effect;
use mtg_cards::refs::Ref;
use mtg_cards::value::Amount;
use mtg_core::ids::{ObjectId, PlayerId};
use serde_json::Value;

use super::{Resolving, Scope, rules_of, scope_of};
use crate::announce::Announcing;
use crate::choose::Target;
use crate::state::GameState;

/// What an effect refers back to, as the game holds it now.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Meant {
    /// The objects of each reference, in the order the effect names them, each set once.
    pub objects: Vec<Vec<ObjectId>>,
    /// The players that single references name, each once.
    pub players: Vec<PlayerId>,
    /// The number the effect counts, when it counts one.
    pub number: Option<i64>,
    /// Whether that number is one of what happened ("that much damage"), which nothing changes any more.
    pub happened: bool,
    /// The X the spell or ability was announced with.
    pub x: Option<u32>,
}

/// What `effects`, which the spell or ability `stack` runs, refer back to; what is bound only later is left out.
pub fn meant(state: &GameState, stack: ObjectId, effects: &[Effect]) -> Meant {
    let Some(object) = state.object(stack) else {
        return Meant::default();
    };
    let Some(rules) = rules_of(state, object) else {
        return Meant::default();
    };
    let begun;
    let resolving = if let Some(now) = state.resolving().filter(|now| now.object() == stack) {
        now
    } else {
        begun = Resolving::begin(stack);
        &begun
    };
    read(&scope_of(state, object, resolving, &rules), effects)
}

/// What `effects` of the spell or ability `announcing` refer back to before it is on the stack: nothing it targets.
pub fn meant_ahead(state: &GameState, announcing: &Announcing<'_>, effects: &[Effect]) -> Meant {
    let source = match announcing.trigger {
        Some(trigger) => trigger.source,
        None => match state.object(announcing.source) {
            Some(object) => object.reference(),
            None => return Meant::default(),
        },
    };
    let scope = match announcing.trigger {
        Some(trigger) => Scope::triggered(state, announcing.player, source, &trigger.cause),
        None => Scope::announcing(state, announcing.player, source),
    };
    Meant {
        x: announcing.x,
        ..read(&scope, effects)
    }
}

fn read(scope: &Scope<'_>, effects: &[Effect]) -> Meant {
    let mut found = Found::default();
    for effect in effects {
        if let Ok(value) = serde_json::to_value(effect) {
            found.walk(&value, "");
        }
    }
    let mut meant = Meant {
        x: scope.announced_x(),
        ..Meant::default()
    };
    for named in &found.refs {
        // A name of a later step holds nothing yet.
        if let Ref::Bound(name) = named
            && !scope.bindings.contains_key(name)
        {
            continue;
        }
        let targets = scope.refs(named).unwrap_or_default();
        let objects: Vec<ObjectId> = targets
            .iter()
            .filter_map(|target| Some(target.object()?.id))
            .collect();
        // A question names its targets itself (`chosen_names`); a player among them may be "that player".
        if !objects.is_empty()
            && !matches!(named, Ref::Target(_))
            && !meant.objects.contains(&objects)
        {
            meant.objects.push(objects);
        }
        if let [Target::Player(player)] = targets.as_slice()
            && !meant.players.contains(player)
        {
            meant.players.push(*player);
        }
    }
    let known = |amount: &Amount| {
        let said = serde_json::to_string(amount).unwrap_or_default();
        // The targets of what is being announced are the ones the question asks for.
        (scope.runs() || !said.contains("\"Target\""))
            && match amount {
                Amount::Bound(name) => {
                    scope.bindings.contains_key(name)
                        || scope.chosen_value(name).is_some()
                        || scope.keeps_number(name)
                }
                _ => true,
            }
    };
    if let [amount] = found.amounts.as_slice()
        && known(amount)
    {
        meant.number = scope.amount(amount).ok().filter(|number| *number >= 0);
        meant.happened = matches!(amount, Amount::Triggering);
    }
    meant
}

/// The references and the counted amounts of an effect, in the order it holds them.
#[derive(Default)]
struct Found {
    refs: Vec<Ref>,
    amounts: Vec<Amount>,
}

impl Found {
    /// Reads the value the field `key` holds.
    fn walk(&mut self, value: &Value, key: &str) {
        // A spell that copies itself says "copy it" of itself.
        if key == "CopySpell" && value.get("what").is_some_and(|what| what == "This") {
            self.refs.push(Ref::This);
        }
        // What a condition reads or a step binds is no part of what is done, and a choice names its candidates itself.
        if matches!(key, "bind" | "as" | "rest_as" | "condition" | "otherwise") {
            return;
        }
        if matches!(key, "amount" | "count" | "x" | "plus" | "max" | "at_most")
            && !value.is_number()
            && let Ok(amount) = serde_json::from_value::<Amount>(value.clone())
        {
            if !matches!(amount, Amount::X | Amount::Fixed(_)) && !self.amounts.contains(&amount) {
                self.amounts.push(amount);
            }
            return;
        }
        if back(value)
            && let Ok(named) = serde_json::from_value::<Ref>(value.clone())
            && !self.refs.contains(&named)
        {
            self.refs.push(named);
        }
        match value {
            Value::Array(list) => list.iter().for_each(|inner| self.walk(inner, key)),
            Value::Object(fields) => {
                for (name, inner) in fields {
                    self.walk(inner, name);
                }
            }
            _ => {}
        }
    }
}

/// Whether `value` is a reference to something the effect itself does not introduce.
fn back(value: &Value) -> bool {
    match value {
        Value::String(name) => matches!(
            name.as_str(),
            "Triggering"
                | "TriggeringPlayer"
                | "TriggeringFirst"
                | "Dealer"
                | "Against"
                | "Attached"
                | "AttachedPlayer"
                | "Chosen"
                | "Defending"
                | "Paid"
                | "R115Causer"
        ),
        Value::Object(fields) => {
            fields.len() == 1
                && fields.keys().all(|name| {
                    matches!(
                        name.as_str(),
                        "Bound" | "Target" | "ControllerOf" | "OwnerOf"
                    )
                })
        }
        _ => false,
    }
}
