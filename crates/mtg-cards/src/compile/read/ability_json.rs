//! The JSON of the abilities under write: about two hundred writers read the ability they are asked for as JSON, so
//! what one serializes is kept for the next.

use std::cell::RefCell;
use std::ops::{Deref, DerefMut};
use std::rc::Rc;

use serde::Deserialize as _;
use serde_json::Value;
use serde_json::value::Index;

use crate::ability::Ability;

/// The abilities whose JSON is kept, the last asked first: the writers of one ability ask in turn, with a few changed
/// abilities between them.
const KEPT: usize = 6;

/// An ability's JSON value, copied only when a writer changes it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct Shared(Rc<Value>);

impl Shared {
    /// The field or item to change; the value is copied only when it has one.
    pub(super) fn get_mut(&mut self, index: impl Index) -> Option<&mut Value> {
        self.0.get(&index)?;
        Rc::make_mut(&mut self.0).get_mut(index)
    }

    /// The value a pointer names, to change; the value is copied only when it has one.
    pub(super) fn pointer_mut(&mut self, pointer: &str) -> Option<&mut Value> {
        self.0.pointer(pointer)?;
        Rc::make_mut(&mut self.0).pointer_mut(pointer)
    }
}

impl Deref for Shared {
    type Target = Value;

    fn deref(&self) -> &Value {
        &self.0
    }
}

impl DerefMut for Shared {
    fn deref_mut(&mut self) -> &mut Value {
        Rc::make_mut(&mut self.0)
    }
}

impl PartialEq<Value> for Shared {
    fn eq(&self, other: &Value) -> bool {
        *self.0 == *other
    }
}

impl PartialEq<Shared> for Value {
    fn eq(&self, other: &Shared) -> bool {
        *self == *other.0
    }
}

impl From<Value> for Shared {
    fn from(value: Value) -> Self {
        Self(Rc::new(value))
    }
}

impl From<Shared> for Value {
    fn from(shared: Shared) -> Self {
        Rc::unwrap_or_clone(shared.0)
    }
}

/// An ability and what was asked of it.
struct Entry {
    ability: Ability,
    value: Option<Shared>,
    text: Option<Rc<str>>,
}

thread_local! {
    static ENTRIES: RefCell<Vec<Entry>> = const { RefCell::new(Vec::new()) };
}

/// What `read` finds in the entry of an equal ability, which is made first when there is none.
fn entry<T>(ability: &Ability, read: impl FnOnce(&mut Entry) -> T) -> T {
    ENTRIES.with_borrow_mut(|entries| {
        let at = entries.iter().position(|entry| entry.ability == *ability);
        let mut entry = if let Some(at) = at {
            entries.remove(at)
        } else {
            entries.truncate(KEPT - 1);
            Entry {
                ability: ability.clone(),
                value: None,
                text: None,
            }
        };
        let found = read(&mut entry);
        entries.insert(0, entry);
        found
    })
}

/// The ability as a JSON value.
pub(super) fn value_of(ability: &Ability) -> Option<Shared> {
    entry(ability, |entry| {
        if entry.value.is_none() {
            entry.value = serde_json::to_value(ability)
                .ok()
                .map(|value| Shared(Rc::new(value)));
        }
        entry.value.clone()
    })
}

/// The ability as JSON text.
pub(super) fn text_of(ability: &Ability) -> Option<Rc<str>> {
    entry(ability, |entry| {
        if entry.text.is_none() {
            entry.text = serde_json::to_string(ability).ok().map(Rc::from);
        }
        entry.text.clone()
    })
}

/// The ability a JSON value says.
pub(super) fn ability_of(value: &Value) -> serde_json::Result<Ability> {
    Ability::deserialize(value)
}

/// Forgets every ability: the write from outside the writers is over.
pub(super) fn forget() {
    ENTRIES.with_borrow_mut(Vec::clear);
}

#[cfg(test)]
mod tests {
    //! Goal: what is kept of an ability is what serializing it gives, also after a writer changed its copy, after more abilities than are kept, and once everything is forgotten.
    use super::{KEPT, ability_of, forget, text_of, value_of};
    use crate::ability::Ability;
    use rstest::rstest;
    use serde_json::{Value, json};

    fn draws(count: usize) -> Ability {
        serde_json::from_value(json!({"Spell": {"effects": [{"Draw": {"count": count}}]}})).unwrap()
    }

    #[rstest]
    #[case::one(1)]
    #[case::all_kept(KEPT)]
    #[case::more_than_kept(KEPT * 3)]
    fn the_json_kept_is_the_abilitys(#[case] abilities: usize) {
        for round in 0..3 {
            for ability in (2..abilities + 2).map(draws) {
                let plain = serde_json::to_value(&ability).unwrap();
                let mut value = value_of(&ability).unwrap();
                assert_eq!(*value, plain, "round {round}");
                assert!(value.get_mut("Triggered").is_none());
                assert!(value.pointer_mut("/Triggered/effects").is_none());
                *value.pointer_mut("/Spell/effects").unwrap() = Value::Array(Vec::new());
                assert_ne!(*value, plain);
                assert_eq!(*value_of(&ability).unwrap(), plain, "a changed copy");
                assert_eq!(ability_of(&plain).unwrap(), ability);
                assert_eq!(
                    *text_of(&ability).unwrap(),
                    *serde_json::to_string(&ability).unwrap()
                );
            }
            forget();
        }
    }
}
