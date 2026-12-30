//! Whether a triggered ability finds its own card after a zone change (CR 400.7). It does when the event it triggered on
//! was that move (400.7e), when it is of an Aura whose enchanted permanent left by that event (400.7f), or when an
//! earlier step of the same resolution moved it (400.7j). A card that left for another reason is a new object: a Saga
//! destroyed in response to its last chapter does not come back.

use super::value::Scope;
use crate::abilities::R111CauseEvent;
use crate::choose::Target;
use crate::object::{GameObject, ObjectKind, ObjectRef};
use crate::zones::Zone;

/// The bound name a delayed trigger keeps its source under when the ability that set it up had found the card again.
pub(crate) const CLS2_FOUND: &str = "?found";

impl<'a> Scope<'a> {
    /// The card `named`, the source of this triggered ability, became by the one move the ability may follow it through.
    /// None when it is where it was, moved for another reason, moved again or lies in a hidden zone.
    pub(crate) fn cls2_found_again(&self, named: ObjectRef) -> Option<&'a GameObject> {
        let now = self.state.object(named.id).filter(|now| {
            now.counter() == named.counter + 1
                && now.kind() != ObjectKind::Ability
                && matches!(now.zone(), Zone::Graveyard(_) | Zone::Exile)
        })?;
        let kept = self
            .bindings
            .get(CLS2_FOUND)
            .is_some_and(|kept| kept.contains(&Target::Object(named)));
        let moved_here = self.departed.iter().any(|shot| shot.reference() == named);
        (kept || moved_here || self.moved_by_event(named, now)).then_some(now)
    }

    /// Whether the event the ability triggered on moved its source where it lies now, or took what the Aura enchanted.
    fn moved_by_event(&self, named: ObjectRef, now: &GameObject) -> bool {
        let Some(cause) = self.cause else {
            return false;
        };
        let Some(R111CauseEvent::Moved { object, to }) = cause.event else {
            return false;
        };
        if object == named.id {
            return to == now.zone();
        }
        let card = now.card();
        let aura = (card.subtypes.iter())
            .chain(card.faces.iter().flat_map(|face| &face.subtypes))
            .any(|subtype| subtype.0 == "Aura");
        aura && to != Zone::Battlefield
            && cause.snapshots.iter().any(|shot| {
                shot.id == object
                    && shot.zone == Zone::Battlefield
                    && shot.attachments.contains(&named.id)
            })
    }
}

#[cfg(test)]
mod ce8_corpus {
    //! Goal: a card or draft that follows itself through a zone change by `Arrived` without a look at the cause does so only after a move of its own: the event it triggers on is that move, or its cost was (CR 400.7e, 400.7f, 400.7j).
    use serde_json::Value;

    /// Whether the move the ability follows its card through is its own event or its own cost.
    fn moves_itself(kind: &str, ability: &Value) -> bool {
        let said = |key: &str| ability.get(key).map_or_default(Value::to_string);
        if kind == "Activated" {
            return ["ExileSelf", "SacrificeSelf", "DiscardSelf"]
                .iter()
                .any(|cost| said("cost").contains(cost));
        }
        let when = said("when");
        ["ZoneChange", "Sacrificed", "Discarded"]
            .iter()
            .any(|event| when.contains(event))
            && ["\"This\"", "\"Attached\""]
                .iter()
                .any(|what| when.contains(what))
    }

    /// The abilities of `value` that follow their own card without its own move.
    fn astray(value: &Value, around: Option<(&str, &Value)>, name: &str, found: &mut Vec<String>) {
        match value {
            Value::Object(map) => {
                if map.get("Arrived").is_some_and(|by| by["of"] == "This")
                    && !around.is_some_and(|(kind, ability)| moves_itself(kind, ability))
                {
                    found.push(name.to_owned());
                }
                for (key, body) in map {
                    let inner = matches!(key.as_str(), "Triggered" | "Activated")
                        .then_some((key.as_str(), body))
                        .or(around);
                    astray(body, inner, name, found);
                }
            }
            Value::Array(items) => {
                for item in items {
                    astray(item, around, name, found);
                }
            }
            _ => {}
        }
    }

    #[test]
    fn a_card_that_follows_itself_does_so_through_its_own_move() {
        let mut found = Vec::new();
        let mut seen = 0;
        for dir in ["../mtg-cards/cards", "../mtg-cli/drafts"] {
            for file in std::fs::read_dir(dir).unwrap() {
                let path = file.unwrap().path();
                if path.extension().is_none_or(|kind| kind != "json") {
                    continue;
                }
                let text = std::fs::read_to_string(&path).unwrap();
                if text.contains("\"Arrived\"") {
                    seen += 1;
                    let card = serde_json::from_str(&text).unwrap();
                    let name = path.file_stem().unwrap().to_string_lossy();
                    astray(&card, None, &name, &mut found);
                }
            }
        }
        assert!(seen > 40, "{seen} cards name what arrived");
        assert!(found.is_empty(), "{found:?}");
    }
}
