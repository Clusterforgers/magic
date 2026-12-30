//! Objects alike on the wire: a list of [`ObjectView`]s writes one that equals an earlier one of the list in all but its
//! id as `{"id": 102, "like": 101}`, so a move that makes hundreds of tokens sends what they share once. The web undoes it
//! where it reads a frame (`web/src/net/alike.ts`), so nothing behind either end meets the short form.

use std::collections::BTreeMap;

use mtg_core::ids::ObjectId;
use serde::de::Error;
use serde::ser::SerializeSeq;
use serde::{Deserialize, Deserializer, Serialize, Serializer};

use crate::view::ObjectView;

/// How many different objects of one name are looked through for one alike.
const KINDS: usize = 8;

/// An object that equals an earlier one of its list in all but its id.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Like {
    id: ObjectId,
    like: ObjectId,
}

#[derive(Deserialize)]
#[serde(untagged)]
enum Sent {
    Like(Like),
    Whole(Box<ObjectView>),
}

/// The objects of a list of which later ones may be like.
#[derive(Default)]
struct Firsts<'a>(BTreeMap<&'a str, Vec<First<'a>>>);

struct First<'a> {
    view: &'a ObjectView,
    /// A copy that takes the id of each object it is compared with, so all the rest is compared by `==`.
    probe: Option<ObjectView>,
}

impl<'a> Firsts<'a> {
    /// The earlier object `view` equals in all but its id; else it is one that later ones may be like.
    fn like(&mut self, view: &'a ObjectView) -> Option<ObjectId> {
        let named = self.0.entry(view.name.as_str()).or_default();
        for first in named.iter_mut() {
            // What tells most objects of a name apart, before the first is copied.
            if (
                first.view.controller,
                first.view.power,
                &first.view.permanent,
            ) != (view.controller, view.power, &view.permanent)
            {
                continue;
            }
            let probe = first.probe.get_or_insert_with(|| first.view.clone());
            probe.id = view.id;
            if probe == view {
                return Some(first.view.id);
            }
        }
        if named.len() < KINDS {
            named.push(First { view, probe: None });
        }
        None
    }
}

pub(crate) fn serialize<S: Serializer>(
    objects: &[ObjectView],
    serializer: S,
) -> Result<S::Ok, S::Error> {
    let mut list = serializer.serialize_seq(Some(objects.len()))?;
    let mut firsts = Firsts::default();
    for view in objects {
        match firsts.like(view) {
            Some(like) => list.serialize_element(&Like { id: view.id, like })?,
            None => list.serialize_element(view)?,
        }
    }
    list.end()
}

pub(crate) fn deserialize<'de, D: Deserializer<'de>>(
    deserializer: D,
) -> Result<Vec<ObjectView>, D::Error> {
    let sent = Vec::<Sent>::deserialize(deserializer)?;
    let mut objects: Vec<ObjectView> = Vec::with_capacity(sent.len());
    let mut places: BTreeMap<ObjectId, usize> = BTreeMap::new();
    for one in sent {
        let view = match one {
            Sent::Whole(view) => *view,
            Sent::Like(Like { id, like }) => {
                let first = places.get(&like).and_then(|at| objects.get(*at));
                let first = first.ok_or_else(|| {
                    D::Error::custom(format!("{id:?} is like {like:?}, which is not before it"))
                })?;
                ObjectView {
                    id,
                    ..first.clone()
                }
            }
        };
        places.insert(view.id, objects.len());
        objects.push(view);
    }
    Ok(objects)
}
