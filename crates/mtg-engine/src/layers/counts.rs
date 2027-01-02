//! The counts of permanents a pass over the layers has already made: on a crowded table many effects count the same
//! permanents ("for each enchantment you control" on every Aura, "shares a creature type with it" for every creature),
//! and many apply to the same ones ("creatures you control"). A count and a set stand until an effect writes something
//! they read.

use std::cell::RefCell;
use std::collections::{BTreeMap, BTreeSet};

use mtg_cards::refs::{Pred, Ref, Selector, ZoneKind};
use mtg_core::card::{CardTypes, Subtype};
use mtg_core::ids::{ObjectId, PlayerId};

use super::Held;
use super::reads::{Traits, reads_of_selector};
use crate::object::GameObject;

/// All that `Pred::SharesSubtype` reads of the object a count is made for.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Kinds {
    types: CardTypes,
    printed: Vec<Subtype>,
    given: Vec<Subtype>,
    removed: Vec<Subtype>,
    set: (bool, bool, bool),
}

impl Kinds {
    /// The kinds of `object` as the pass has left it.
    pub(crate) fn of(object: &GameObject, held: &Held) -> Kinds {
        let chars = &held.chars;
        Kinds {
            types: chars.types,
            printed: object.card().subtypes.clone(),
            given: chars.subtypes.clone(),
            removed: chars.subtypes_removed.clone(),
            set: (
                chars.creature_types_set,
                chars.land_types_set,
                chars.all_creature_types,
            ),
        }
    }
}

/// One count: whose "you" it was made for, the kinds of the object it was made for when it compares them, how many.
type Made = (PlayerId, Option<Kinds>, i64);

/// What a pass has counted of one selector.
#[derive(Debug)]
struct Entry {
    selector: Selector,
    reads: Traits,
    how: Option<Countable>,
    made: Vec<Made>,
    /// What each object an effect was worked out for has read, of the player whose "you" it is.
    read: BTreeMap<(PlayerId, Option<ObjectId>), i64>,
    /// The selector without "other", where one that hangs on nothing else says it: its set is the same for every source.
    others: Option<Selector>,
    /// The permanents an effect of each "you" applies to when it is told apart by the selector alone, the source of one
    /// that says "other" among them.
    chosen: BTreeMap<PlayerId, BTreeSet<ObjectId>>,
}

/// The counts of a pass, by selector.
#[derive(Debug, Default)]
pub(crate) struct Counts(RefCell<Vec<Entry>>);

impl Counts {
    /// What is known of `selector`, worked out when it is first counted.
    fn entry<T>(&self, selector: &Selector, ask: impl FnOnce(&mut Entry) -> T) -> T {
        let mut kept = self.0.borrow_mut();
        let at = if let Some(at) = kept.iter().position(|entry| entry.selector == *selector) {
            at
        } else {
            kept.push(Entry {
                selector: selector.clone(),
                reads: reads_of_selector(selector),
                how: countable(selector),
                others: others(selector),
                made: Vec::new(),
                read: BTreeMap::new(),
                chosen: BTreeMap::new(),
            });
            kept.len() - 1
        };
        ask(&mut kept[at])
    }

    /// How a count of `selector` can be kept; none for one that must be made each time.
    pub(crate) fn how(&self, selector: &Selector) -> Option<Countable> {
        self.entry(selector, |entry| entry.how.clone())
    }

    /// What `you` have read of `selector` for this object, if this pass has asked before.
    pub(crate) fn read(
        &self,
        selector: &Selector,
        you: PlayerId,
        object: Option<ObjectId>,
    ) -> Option<i64> {
        self.entry(selector, |entry| entry.read.get(&(you, object)).copied())
    }

    /// Keeps what `you` read of `selector` for this object.
    pub(crate) fn note(
        &self,
        selector: &Selector,
        you: PlayerId,
        object: Option<ObjectId>,
        value: i64,
    ) {
        self.entry(selector, |entry| entry.read.insert((you, object), value));
    }

    /// The objects `selector` of an effect of `source` finds as `you` read it: those kept, else `find`'s, kept when they
    /// hang on nothing but the player, the source an "other" leaves out and what the layers hold.
    pub(crate) fn chosen(
        &self,
        selector: &Selector,
        you: PlayerId,
        source: ObjectId,
        find: impl FnOnce(&Selector) -> BTreeSet<ObjectId>,
    ) -> BTreeSet<ObjectId> {
        let anyones = |how: &Countable| !how.compares && !how.spares;
        let (kept, others, keep) = self.entry(selector, |entry| {
            let kept = entry.chosen.get(&you).cloned();
            let keep = entry.others.is_some() || entry.how.as_ref().is_some_and(anyones);
            (kept, entry.others.clone(), keep)
        });
        let mut set = kept.unwrap_or_else(|| {
            let found = find(others.as_ref().unwrap_or(selector));
            if keep {
                self.entry(selector, |entry| entry.chosen.insert(you, found.clone()));
            }
            found
        });
        if others.is_some() {
            set.remove(&source);
        }
        set
    }

    /// The count kept for `selector` as `you` and an object of these `kinds` read it.
    pub(crate) fn kept(
        &self,
        selector: &Selector,
        you: PlayerId,
        kinds: Option<&Kinds>,
    ) -> Option<i64> {
        self.entry(selector, |entry| {
            let made = entry.made.iter();
            made.filter(|(whose, of, _)| *whose == you && of.as_ref() == kinds)
                .map(|(_, _, count)| *count)
                .next()
        })
    }

    /// Keeps a count that was made.
    pub(crate) fn keep(
        &self,
        selector: &Selector,
        you: PlayerId,
        kinds: Option<Kinds>,
        count: i64,
    ) {
        self.entry(selector, |entry| entry.made.push((you, kinds, count)));
    }

    /// An effect that writes these traits has applied: the counts that read one of them are forgotten.
    pub(crate) fn written(&self, writes: Traits) {
        self.0
            .borrow_mut()
            .retain(|entry| !entry.reads.meets(writes));
    }

    /// Forgets every count.
    pub(crate) fn clear(&self) {
        self.0.borrow_mut().clear();
    }
}

/// How a count of a selector can be kept, for a selector that reads nothing but what the layers hold of the permanents
/// it looks at; none for any other.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Countable {
    /// The selector without "other than it": how many it finds is the same for every object of the same kinds.
    pub(crate) counted: Selector,
    /// Whether it compares each permanent with the object the effect is worked out for.
    pub(crate) compares: bool,
    /// Whether that object itself is left out.
    pub(crate) spares: bool,
}

/// `selector` without "other", when it says it and reads nothing else than a kept set may ([`countable`]).
fn others(selector: &Selector) -> Option<Selector> {
    let rest = selector.0.iter().filter(|pred| **pred != Pred::Other);
    let rest = Selector(rest.cloned().collect());
    let says_it = rest.0.len() < selector.0.len();
    (says_it && rest.0.iter().all(plain)).then_some(rest)
}

/// How a count of `selector` can be kept.
pub(crate) fn countable(selector: &Selector) -> Option<Countable> {
    let mut all = Countable {
        counted: Selector(Vec::new()),
        compares: false,
        spares: false,
    };
    for pred in &selector.0 {
        match pred {
            Pred::Not(inner) if matches!(&**inner, Pred::Is(Ref::Affected)) => {
                all.spares = true;
                continue;
            }
            Pred::SharesSubtype(Ref::Affected) => all.compares = true,
            pred if plain(pred) => {}
            _ => return None,
        }
        all.counted.0.push(pred.clone());
    }
    Some(all)
}

/// Whether whom `selector` names is told of each object by itself, by what it is and whose "you" and source ask.
pub(crate) fn each_alone(selector: &Selector) -> bool {
    fn alone(pred: &Pred) -> bool {
        match pred {
            Pred::Other | Pred::This | Pred::HasKeyword(_) | Pred::HasKeywordNamed(_) => true,
            Pred::Not(inner) => alone(inner),
            Pred::AnyOf(list) => list.iter().all(alone),
            pred => plain(pred),
        }
    }
    selector.0.iter().all(alone)
}

/// Whether the predicate reads only what the layers hold of a permanent, and whose "you" it is.
fn plain(pred: &Pred) -> bool {
    match pred {
        Pred::Type(_)
        | Pred::Supertype(_)
        | Pred::Subtype(_)
        | Pred::Color(_)
        | Pred::Colorless
        | Pred::Token
        | Pred::In(ZoneKind::Battlefield)
        | Pred::ControlledBy(Ref::You | Ref::Opponents | Ref::EachPlayer) => true,
        Pred::Not(inner) => plain(inner),
        Pred::AnyOf(list) => list
            .iter()
            .all(|one| plain(one) && !matches!(one, Pred::In(_))),
        _ => false,
    }
}
