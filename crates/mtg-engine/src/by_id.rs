//! Shared values by the id of their object, in a sorted list: a game looks one up hundreds of times for each time one is put
//! in or taken out, and ids are given out one after another, so most values lie where their id says.

use std::sync::Arc;

use mtg_core::ids::ObjectId;

/// A value for each object, in id order, each shared with the clones of the list until one of them changes it.
#[derive(Debug)]
pub(crate) struct ById<T> {
    ids: Vec<ObjectId>,
    /// The value of the object at the same place of `ids`.
    values: Vec<Arc<T>>,
    /// Where each value lies, for a list that was asked to know it ([`ById::settled`]); kept as values come and go.
    places: Option<Places>,
}

/// The place of each id of a list, looked up in one step.
#[derive(Debug, Clone)]
struct Places {
    /// The id the table begins with, none of the list before it.
    base: u64,
    /// For each id from there on its place, or [`NOWHERE`].
    at: Vec<u16>,
}

impl Places {
    /// The table of `ids`, or none when it would cost more than it saves.
    fn of(ids: &[ObjectId]) -> Option<Places> {
        let (first, last) = (ids.first()?, ids.last()?);
        let mut places = Places {
            base: first.0,
            at: Vec::with_capacity(
                usize::try_from(last.0 - first.0)
                    .ok()?
                    .min(ids.len() * SPAN),
            ),
        };
        ids.iter()
            .enumerate()
            .all(|(at, id)| places.push(*id, at))
            .then_some(places)
    }

    /// Notes that `id`, past every other, lies at `at`, the end of its list; `false` when the table would cost too much.
    fn push(&mut self, id: ObjectId, at: usize) -> bool {
        let straight = id.0.checked_sub(self.base).map(usize::try_from);
        let (Some(Ok(straight)), Ok(place)) = (straight, u16::try_from(at)) else {
            return false;
        };
        if place == NOWHERE || straight >= (at + 1).saturating_mul(SPAN).max(LEAST) {
            return false;
        }
        self.at.resize(straight, NOWHERE);
        self.at.push(place);
        true
    }

    /// The place of `id`.
    fn get(&self, id: ObjectId) -> Option<usize> {
        let straight = usize::try_from(id.0.checked_sub(self.base)?).ok()?;
        self.at
            .get(straight)
            .filter(|at| **at != NOWHERE)
            .map(|at| usize::from(*at))
    }

    /// Notes that `id` lies at `at` now, in front of the values that lay there and after, which moved down; `false` when the
    /// table does not reach it.
    fn put_between(&mut self, id: ObjectId, at: usize) -> bool {
        // The last place counts as none, so a list this long has no table.
        let full = usize::from(NOWHERE) - 1;
        let Some((place, later)) = self.since(id).filter(|(_, later)| later.len() < full) else {
            return false;
        };
        let Ok(at) = u16::try_from(at) else {
            return false;
        };
        *place = at;
        for at in later {
            *at += u16::from(*at != NOWHERE);
        }
        true
    }

    /// Notes that `id` has left its place, which the values after it moved up to.
    fn remove(&mut self, id: ObjectId) {
        if let Some((gone, later)) = self.since(id) {
            *gone = NOWHERE;
            for at in later {
                *at -= u16::from(*at != NOWHERE);
            }
        }
    }

    /// What the table says of `id`, and of the ids after it.
    fn since(&mut self, id: ObjectId) -> Option<(&mut u16, &mut [u16])> {
        let straight = usize::try_from(id.0.checked_sub(self.base)?).ok()?;
        self.at.get_mut(straight..)?.split_first_mut()
    }
}

/// The place of an id without a value.
const NOWHERE: u16 = u16::MAX;

/// How many ids a settled list may span for each value it holds: past it the table of places costs more than it saves.
const SPAN: usize = 64;

/// How many ids a table may span however few values its list holds.
const LEAST: usize = 1024;

impl<T: PartialEq> PartialEq for ById<T> {
    fn eq(&self, other: &Self) -> bool {
        self.ids == other.ids && self.values == other.values
    }
}

impl<T> Clone for ById<T> {
    fn clone(&self) -> Self {
        ById {
            ids: self.ids.clone(),
            values: self.values.clone(),
            places: self.places.clone(),
        }
    }
}

impl<T> Default for ById<T> {
    fn default() -> Self {
        ById::new()
    }
}

// As a map hashes: how many there are, then each id with its value.
impl<T: std::hash::Hash> std::hash::Hash for ById<T> {
    fn hash<H: std::hash::Hasher>(&self, state: &mut H) {
        state.write_usize(self.ids.len());
        for (id, value) in self.iter() {
            id.hash(state);
            value.hash(state);
        }
    }
}

impl<T> ById<T> {
    /// No value.
    pub(crate) const fn new() -> ById<T> {
        ById {
            ids: Vec::new(),
            values: Vec::new(),
            places: None,
        }
    }

    /// The number of values.
    pub(crate) fn len(&self) -> usize {
        self.ids.len()
    }

    /// Whether there is no value.
    pub(crate) fn is_empty(&self) -> bool {
        self.ids.is_empty()
    }

    /// Where the value of `id` is, or where it would go.
    fn place(&self, id: ObjectId) -> Result<usize, usize> {
        let Some(first) = self.ids.first().filter(|first| **first <= id) else {
            return Err(0);
        };
        if let Some(at) = self.places.as_ref().and_then(|places| places.get(id)) {
            return Ok(at);
        }
        // Without a gap in the ids before it, its place is its distance from the first; with gaps it comes before that.
        let straight = usize::try_from(id.0 - first.0).unwrap_or(usize::MAX);
        match self.ids.get(straight) {
            Some(there) if *there == id => Ok(straight),
            Some(_) => self.ids[..straight].binary_search(&id),
            None => self.ids.binary_search(&id),
        }
    }

    /// The list with a table of its places, kept from now on: for one that is read far more often than it changes. A value
    /// put in before all others drops it.
    pub(crate) fn settled(mut self) -> ById<T> {
        if self.places.is_none() {
            self.places = Places::of(&self.ids);
        }
        self
    }

    /// The value of `id`.
    #[inline]
    pub(crate) fn get(&self, id: ObjectId) -> Option<&Arc<T>> {
        match &self.places {
            Some(places) => self.values.get(places.get(id)?),
            None => self.values.get(self.place(id).ok()?),
        }
    }

    /// The value of `id`, to change.
    pub(crate) fn get_mut(&mut self, id: ObjectId) -> Option<&mut Arc<T>> {
        let at = self.place(id).ok()?;
        self.values.get_mut(at)
    }

    /// Puts `value` in for `id`, returning the one it replaces.
    pub(crate) fn insert(&mut self, id: ObjectId, value: Arc<T>) -> Option<Arc<T>> {
        match self.place(id) {
            Ok(at) => self
                .values
                .get_mut(at)
                .map(|kept| std::mem::replace(kept, value)),
            Err(at) => {
                let last = at == self.ids.len();
                let kept = self.places.as_mut().is_some_and(|places| {
                    if last {
                        places.push(id, at)
                    } else {
                        places.put_between(id, at)
                    }
                });
                if !kept {
                    self.places = None;
                }
                self.ids.insert(at, id);
                self.values.insert(at, value);
                None
            }
        }
    }

    /// Takes the value of `id` out.
    pub(crate) fn remove(&mut self, id: ObjectId) -> Option<Arc<T>> {
        let at = self.place(id).ok()?;
        if let Some(places) = &mut self.places {
            places.remove(id);
        }
        self.ids.remove(at);
        Some(self.values.remove(at))
    }

    /// The ids, in order.
    pub(crate) fn ids(&self) -> &[ObjectId] {
        &self.ids
    }

    /// The values, in id order.
    pub(crate) fn values(&self) -> std::slice::Iter<'_, Arc<T>> {
        self.values.iter()
    }

    /// The values, in id order, to change.
    pub(crate) fn values_mut(&mut self) -> std::slice::IterMut<'_, Arc<T>> {
        self.values.iter_mut()
    }

    /// Each id with its value, in order.
    pub(crate) fn iter(&self) -> impl Iterator<Item = (ObjectId, &Arc<T>)> {
        self.ids.iter().copied().zip(&self.values)
    }

    /// Each id with its value, in order, to change.
    pub(crate) fn iter_mut(&mut self) -> impl Iterator<Item = (ObjectId, &mut Arc<T>)> {
        self.ids.iter().copied().zip(&mut self.values)
    }

    /// Takes every value out.
    pub(crate) fn clear(&mut self) {
        self.places = None;
        self.ids.clear();
        self.values.clear();
    }
}

/// Each id with its value, in order.
pub(crate) type Pairs<T> = std::iter::Zip<std::vec::IntoIter<ObjectId>, std::vec::IntoIter<Arc<T>>>;

impl<T> IntoIterator for ById<T> {
    type Item = (ObjectId, Arc<T>);
    type IntoIter = Pairs<T>;

    fn into_iter(self) -> Pairs<T> {
        self.ids.into_iter().zip(self.values)
    }
}

impl<T> FromIterator<(ObjectId, Arc<T>)> for ById<T> {
    fn from_iter<I: IntoIterator<Item = (ObjectId, Arc<T>)>>(iter: I) -> Self {
        let mut all = ById::new();
        for (id, value) in iter {
            all.insert(id, value);
        }
        all
    }
}

#[cfg(test)]
mod tests {
    //! Goal: a value is found by its id exactly as in a map, and hashed as in one, in id order, whatever the order the
    //! values were put in, replaced and taken out, with ids that follow each other and with gaps between them.
    use std::collections::BTreeMap;
    use std::hash::{DefaultHasher, Hash, Hasher};

    use proptest::prelude::*;

    use super::*;

    fn hashed(value: &impl Hash) -> u64 {
        let mut hasher = DefaultHasher::new();
        value.hash(&mut hasher);
        hasher.finish()
    }

    proptest! {
        #[test]
        fn it_holds_what_a_map_holds(
            first in prop::sample::select(vec![0u64, 7, u64::MAX - 40]),
            apart in 1..3u64,
            begun in 0..12u64,
            settled in any::<bool>(),
            steps in prop::collection::vec((0..14u64, 0..4u32), 0..40),
        ) {
            let named = |at: u64| ObjectId(first + at * apart);
            let mut map: BTreeMap<ObjectId, Arc<u32>> =
                (0..begun).map(|at| (named(at), Arc::new(9))).collect();
            let mut list: ById<u32> = map.clone().into_iter().collect();
            for (at, value) in steps {
                let id = named(at);
                // A list settled halfway and changed again stays right.
                if settled && at == 3 {
                    list = list.settled();
                }
                if value == 0 {
                    prop_assert_eq!(list.remove(id), map.remove(&id));
                } else {
                    let value = Arc::new(value);
                    prop_assert_eq!(list.insert(id, Arc::clone(&value)), map.insert(id, value));
                }
            }
            prop_assert_eq!((list.len(), list.is_empty()), (map.len(), map.is_empty()));
            prop_assert_eq!(list.ids(), map.keys().copied().collect::<Vec<_>>());
            if settled {
                list = list.settled();
            }
            for id in (0..45).filter_map(|at| first.checked_add(at)).map(ObjectId) {
                prop_assert_eq!(list.get(id), map.get(&id));
                prop_assert_eq!(list.get_mut(id).is_some(), map.contains_key(&id));
            }
            prop_assert_eq!(hashed(&list), hashed(&map));
            let pairs: Vec<_> = list.iter().map(|(id, value)| (id, Arc::clone(value))).collect();
            prop_assert_eq!(&pairs, &map.into_iter().collect::<Vec<_>>());
            prop_assert_eq!(list.into_iter().collect::<Vec<_>>(), pairs);
        }
    }
}
