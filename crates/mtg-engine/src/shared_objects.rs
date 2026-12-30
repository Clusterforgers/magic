//! The objects of a state, each shared with the clones of the state until one of them changes it: a clone (a face
//! view, a hypothetical state, a snapshot) copies no object.

use std::collections::BTreeMap;
use std::sync::Arc;

use mtg_core::ids::ObjectId;

use crate::by_id::{ById, Pairs};
use crate::object::GameObject;

/// The objects of a state by id; a change copies the one object changed if a clone still shares it.
#[derive(Debug, Clone, Default, Hash)]
pub(crate) struct Objects(ById<GameObject>);

// The methods take ids by reference, as those of the map they stand in for do, so no caller changes.
#[allow(clippy::trivially_copy_pass_by_ref)]
impl Objects {
    /// No object.
    pub(crate) const fn new() -> Objects {
        Objects(ById::new())
    }

    /// The object `id`.
    pub(crate) fn get(&self, id: &ObjectId) -> Option<&GameObject> {
        self.0.get(*id).map(|object| &**object)
    }

    /// The object `id`, to change.
    pub(crate) fn get_mut(&mut self, id: &ObjectId) -> Option<&mut GameObject> {
        self.0.get_mut(*id).map(Arc::make_mut)
    }

    /// Whether there is an object `id`.
    pub(crate) fn contains_key(&self, id: &ObjectId) -> bool {
        self.0.get(*id).is_some()
    }

    /// Puts `object` in as `id`, returning the object it replaces.
    pub(crate) fn insert(&mut self, id: ObjectId, object: GameObject) -> Option<GameObject> {
        self.0
            .insert(id, Arc::new(object))
            .map(Arc::unwrap_or_clone)
    }

    /// Takes the object `id` out.
    pub(crate) fn remove(&mut self, id: &ObjectId) -> Option<GameObject> {
        self.0.remove(*id).map(Arc::unwrap_or_clone)
    }

    /// The number of objects.
    pub(crate) fn len(&self) -> usize {
        self.0.len()
    }

    /// The objects in id order.
    pub(crate) fn values(&self) -> impl DoubleEndedIterator<Item = &GameObject> + Clone {
        self.0.values().map(|object| &**object)
    }

    /// The objects in id order, to change.
    pub(crate) fn values_mut(&mut self) -> impl Iterator<Item = &mut GameObject> {
        self.0.values_mut().map(Arc::make_mut)
    }

    /// Takes every object out.
    pub(crate) fn clear(&mut self) {
        self.0.clear();
    }
}

/// A part of a state that grows with the game (its histories), shared with the clones of the state until one of them
/// changes it.
#[derive(Debug, Clone, Default, Hash)]
pub(crate) struct Shared<T: Clone>(Arc<T>);

impl<T: Clone> Shared<T> {
    /// `value`, not shared yet.
    pub(crate) fn new(value: T) -> Shared<T> {
        Shared(Arc::new(value))
    }
}

impl<T: Clone> std::ops::Deref for Shared<T> {
    type Target = T;

    fn deref(&self) -> &T {
        &self.0
    }
}

impl<T: Clone> std::ops::DerefMut for Shared<T> {
    fn deref_mut(&mut self) -> &mut T {
        Arc::make_mut(&mut self.0)
    }
}

impl FromIterator<(ObjectId, GameObject)> for Objects {
    fn from_iter<I: IntoIterator<Item = (ObjectId, GameObject)>>(iter: I) -> Self {
        Objects(
            iter.into_iter()
                .map(|(id, object)| (id, Arc::new(object)))
                .collect::<ById<GameObject>>()
                .settled(),
        )
    }
}

impl From<BTreeMap<ObjectId, GameObject>> for Objects {
    fn from(objects: BTreeMap<ObjectId, GameObject>) -> Self {
        objects.into_iter().collect()
    }
}

impl IntoIterator for Objects {
    type Item = (ObjectId, GameObject);
    type IntoIter = std::iter::Map<
        Pairs<GameObject>,
        fn((ObjectId, Arc<GameObject>)) -> (ObjectId, GameObject),
    >;

    fn into_iter(self) -> Self::IntoIter {
        self.0
            .into_iter()
            .map(|(id, object)| (id, Arc::unwrap_or_clone(object)))
    }
}

#[cfg(test)]
mod tests {
    //! Goal: a clone of the objects shares every object until one side changes it, and a change on one side never shows on the other.
    use super::*;

    #[test]
    fn a_change_after_a_clone_copies_only_the_changed_object() {
        let mut objects = Objects::new();
        for id in 1..=3 {
            objects.insert(
                ObjectId(id),
                GameObject::new(
                    ObjectId(id),
                    mtg_core::ids::PlayerId(0),
                    crate::fixtures::creature("Bear", 2, 2),
                    crate::zones::Zone::Hand(mtg_core::ids::PlayerId(0)),
                ),
            );
        }
        let clone = objects.clone();
        let shared = |a: &Objects, b: &Objects, id| {
            Arc::ptr_eq(
                a.0.get(ObjectId(id)).unwrap(),
                b.0.get(ObjectId(id)).unwrap(),
            )
        };
        assert!((1..=3).all(|id| shared(&objects, &clone, id)));
        objects.get_mut(&ObjectId(2)).unwrap().counter = 7;
        assert!(shared(&objects, &clone, 1) && shared(&objects, &clone, 3));
        assert!(!shared(&objects, &clone, 2));
        assert_eq!(clone.get(&ObjectId(2)).unwrap().counter, 0);
        assert_eq!(objects.get(&ObjectId(2)).unwrap().counter, 7);
        assert_eq!(objects.remove(&ObjectId(2)).unwrap().counter, 7);
        assert_eq!((objects.len(), clone.len()), (2, 3));
    }
}
