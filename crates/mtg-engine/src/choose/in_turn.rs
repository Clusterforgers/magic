//! Whether targets chosen one after another can all be met (CR 601.2c): the search the offer of a spell and the look ahead
//! of its questions share.
//!
//! What a later specification offers is worked out once for all the targets before it that it reads alike: a creature
//! "controlled by the same player" is looked for once for each player, and "another target" is taken off the list
//! afterwards. So a board of hundreds of permanents is judged whole.

use std::collections::BTreeMap;
use std::rc::Rc;

use mtg_cards::refs::TargetSpec;
use mtg_core::ids::PlayerId;

use super::targets::{ReadOf, controls, is_apart, read_of};
use super::{Target, TargetOptions, asks};
use crate::state::GameState;

/// What a list of targets hangs on: the specification and what it reads of each target before it.
type Key = (usize, Vec<Read>);

/// What a specification reads of the targets of an earlier one.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) enum Read {
    /// Nothing.
    Nothing,
    /// Who controls each.
    Controllers(Vec<Option<PlayerId>>),
    /// Which they are.
    These(Vec<Target>),
}

/// What a later specification offers after some targets, but for those that must differ from them.
pub(crate) struct List {
    legal: Vec<Target>,
    min: usize,
    /// Whether it asks for a choice at all while a target is left.
    asks: bool,
    /// Whether it counts as met, whatever it offers: it takes several targets, or a Flagbearer is picked first.
    open: bool,
}

impl List {
    /// The list of the question `options`, which counts as met where `open` says so.
    pub(crate) fn of(options: TargetOptions, open: bool) -> List {
        List {
            open: open || options.min > 1,
            min: usize::try_from(options.min).unwrap_or(usize::MAX),
            asks: asks(&options),
            legal: options.legal,
        }
    }
}

/// Specifications whose targets are chosen one after another.
pub(crate) trait Chain {
    /// What the specification `index` offers after the targets `earlier`; `None` when it lacks a target.
    fn list(&self, earlier: &[Vec<Target>], index: usize) -> Option<List>;
    /// What the list of the specification `index` hangs on.
    fn reads(&self, earlier: &[Vec<Target>], index: usize) -> Vec<Read>;
    /// The targets among `earlier` that the specification `index` cannot take again.
    fn taken(&self, earlier: &[Vec<Target>], index: usize) -> Vec<Target>;
    /// Whether a later specification reads which target the one at `index` takes.
    fn is_read(&self, index: usize) -> bool;
    /// Whether another player or chance chooses its targets, which is not looked into.
    fn is_open(&self, index: usize) -> bool;
}

/// The search over one chain.
pub(crate) struct Search<C> {
    chain: C,
    /// The last specification looked at.
    last: usize,
    /// The most lists worked out, and the most targets still tried.
    bounds: (usize, usize),
    lists: BTreeMap<Key, Option<Rc<List>>>,
}

impl<C: Chain> Search<C> {
    /// The search over `chain` up to the specification `last`, with at most `lists` lists and `tries` targets tried.
    pub(crate) const fn new(chain: C, last: usize, lists: usize, tries: usize) -> Search<C> {
        Search {
            chain,
            last,
            bounds: (lists, tries),
            lists: BTreeMap::new(),
        }
    }

    /// Whether the specifications from the next one on can each be met after the targets `earlier`, by some choice of the
    /// ones between; else the first that no choice reaches past (CR 601.2c). Which of many sets of targets leaves enough
    /// is not looked for. A search past its bound counts as met.
    pub(crate) fn dead_end(&mut self, earlier: &mut Vec<Vec<Target>>) -> Option<usize> {
        let index = earlier.len();
        if index > self.last || self.bounds.1 == 0 || self.chain.is_open(index) {
            return None;
        }
        self.bounds.1 -= 1;
        let key = (index, self.chain.reads(earlier, index));
        let list = match self.lists.get(&key) {
            Some(list) => list.clone(),
            None if self.lists.len() >= self.bounds.0 => return None,
            None => {
                let list = self.chain.list(earlier, index).map(Rc::new);
                self.lists.insert(key, list.clone());
                list
            }
        };
        let Some(list) = list else {
            return Some(index);
        };
        if list.open {
            return None;
        }
        let taken = self.chain.taken(earlier, index);
        let left = || list.legal.iter().filter(|target| !taken.contains(target));
        let count = left().take(list.min.max(1)).count();
        if count < list.min {
            return Some(index);
        }
        if index == self.last {
            return None;
        }
        // The least that can be chosen leaves the most to the later ones.
        let none = (list.min == 0 || !list.asks || count == 0).then(Vec::new);
        // Which one is chosen matters only where a later specification reads it.
        let some = if self.chain.is_read(index) {
            usize::MAX
        } else {
            1
        };
        let ones = left().take(some).map(|target| vec![*target]);
        let mut furthest = index;
        for targets in none.into_iter().chain(ones) {
            earlier.push(targets);
            let end = self.dead_end(earlier);
            earlier.truncate(index);
            furthest = furthest.max(end?);
        }
        Some(furthest)
    }
}

/// What `spec`, whose mode begins with the specification `base`, reads of each of the targets `earlier`.
pub(crate) fn reads_of(
    state: &GameState,
    spec: &TargetSpec,
    base: usize,
    earlier: &[Vec<Target>],
) -> Vec<Read> {
    let read = |(at, targets): (usize, &Vec<Target>)| {
        let what = at
            .checked_sub(base)
            .map_or(ReadOf::Nothing, |at| read_of(spec, at));
        match what {
            ReadOf::Nothing => Read::Nothing,
            ReadOf::Controller if targets.iter().all(|target| target.object().is_some()) => {
                Read::Controllers(targets.iter().map(|one| controls(state, *one)).collect())
            }
            ReadOf::Controller | ReadOf::Itself => Read::These(targets.clone()),
        }
    };
    earlier.iter().enumerate().map(read).collect()
}

/// The targets among `earlier` that `spec`, whose mode begins with the specification `base`, must differ from.
pub(crate) fn apart_from(spec: &TargetSpec, base: usize, earlier: &[Vec<Target>]) -> Vec<Target> {
    (earlier.iter().enumerate().skip(base))
        .filter(|(at, _)| is_apart(spec, at - base))
        .flat_map(|(_, targets)| targets)
        .copied()
        .collect()
}
