//! The wordings of each ability written while one outer call writes its wordings: the writers call each other on
//! changed abilities (selectors reordered, changes sorted, stand-ins swapped in), and changes that meet again would
//! write the same ability once for every path to it. Each is written once per outer call; the table is emptied when
//! that call returns, so it holds only what one ability needs.
//!
//! A writer that joins the wordings of two parts of an ability ("gets +2/+2 and can't attack") writes the parts as
//! parts, and the Oracle text joins at most three ("gets +1/+1 and has flying and lifelink"): a part of a part joins
//! no parts of its own. Deeper joins would multiply the wordings by the number of each part's wordings at every level.
//!
//! The whole wordings of an ability, every writer's, are kept too, while the write that started outside the writers
//! lasts: the writers that rewrite an ability into another form and write that (ef1, bl1) would otherwise run every
//! writer again for each path to it, in every outer call. They are kept by whether an outer call is open, the joins,
//! the pass and whether the event writer is writing, which is all that changes them, with one exception: the table
//! keys an ability by its joins alone, so inside an outer call a write may take what the event writer's stand-ins
//! wrote. Such a write, and one under the event writer, is local: it is kept only for its own outer call, and an outer
//! call whose table holds one keeps what it writes after for itself and takes no wordings from another.

use std::cell::{Cell, RefCell};
use std::collections::HashMap;
use std::rc::Rc;

use super::ability_json::text_of;
use crate::ability::Ability;
use crate::effect::Effect;
use crate::refs::TargetSpec;

/// How many joins may enclose a wording that joins parts of its own: a sentence of three parts at most.
const MOST_JOINS: u8 = 2;

/// Whether an outer call is open, the joins around a whole write, whether it is the last-resort pass, whether the
/// event writer is writing, and the ability's JSON.
type Whole = (bool, u8, bool, bool, Rc<str>);

/// A whole write kept: its wordings, the outer call it was written in and whether it holds only there.
struct Kept {
    texts: Vec<String>,
    call: usize,
    local: bool,
}

/// Whether it is the last-resort pass and the JSON of what a plain writer words: all its words hang on.
type Plain = (bool, Rc<str>);

/// The abilities written so far in the outer call, by the joins around them and their JSON, with whether each is local;
/// how deep the calls are; the whole writes kept, which outer call is open and whether its table holds a local write,
/// how many whole writes are open, how many of them only keep what several outer writes share, and whether the write under way is local; what the plain writers worded while a write
/// lasts, and how often the other writers were asked.
#[derive(Default)]
struct Table {
    depth: usize,
    joins: u8,
    done: HashMap<(u8, Rc<str>), (Vec<String>, bool)>,
    kept: HashMap<Whole, Kept>,
    call: usize,
    tainted: bool,
    open: usize,
    around: usize,
    local: bool,
    plain: HashMap<Plain, Vec<String>>,
    sentences: HashMap<Plain, Vec<Vec<String>>>,
    asked: usize,
    #[cfg(test)]
    writes: usize,
    #[cfg(test)]
    wholes: usize,
    #[cfg(test)]
    locals: usize,
    #[cfg(test)]
    unkept: bool,
}

impl Table {
    /// Empties what the plain writers worded and the JSON of the abilities.
    fn forget_plain(&mut self) {
        self.plain.clear();
        self.sentences.clear();
        super::ability_json::forget();
    }
}

thread_local! {
    static TABLE: RefCell<Table> = RefCell::default();
}

/// Leaves a call: one level less, and an empty table when it was the outer one, also when the writer panics.
struct Leave;

impl Drop for Leave {
    fn drop(&mut self) {
        TABLE.with_borrow_mut(|table| {
            table.depth = table.depth.saturating_sub(1);
            if table.depth == 0 {
                table.done.clear();
                if table.open == 0 {
                    table.forget_plain();
                }
            }
        });
    }
}

thread_local! {
    /// The work left to the bounded write under way; `None` while no write is bounded.
    static LEFT: Cell<Option<usize>> = const { Cell::new(None) };
}

thread_local! {
    /// The work of writing one ability anew, beside its wordings.
    static ANEW: Cell<usize> = const { Cell::new(1) };
}

/// Restores the work left to the write around a bounded one, and what a write costs it, also when the writer panics.
struct Unbound(Option<usize>, usize);

impl Drop for Unbound {
    fn drop(&mut self) {
        LEFT.set(self.0);
        ANEW.set(self.1);
    }
}

/// `write()`, or `None` when it takes more than `most` work: one for each ability written anew and one for each wording
/// that gives. The work hangs on the ability alone, so every machine words the same abilities.
pub(super) fn bounded<T>(most: usize, write: impl FnOnce() -> T) -> Option<T> {
    bounded_by(most, 1, write)
}

/// [`bounded`] with `anew` work for each ability written anew: it is the writers asked that take the time, and few of
/// them are asked for a part they have words for.
pub(super) fn bounded_by<T>(most: usize, anew: usize, write: impl FnOnce() -> T) -> Option<T> {
    let _unbound = Unbound(LEFT.replace(Some(most)), ANEW.replace(anew));
    let written = write();
    (LEFT.get() != Some(0)).then_some(written)
}

/// `write()` with the work it took, or `None` for it when that is more than `most` ([`bounded_by`]).
pub(super) fn measured<T>(
    most: usize,
    anew: usize,
    write: impl FnOnce() -> T,
) -> (Option<T>, usize) {
    let _unbound = Unbound(LEFT.replace(Some(most)), ANEW.replace(anew));
    let written = write();
    let left = LEFT.get().unwrap_or(0);
    ((left > 0).then_some(written), most - left)
}

/// Whether the bounded write under way has no work left.
fn spent() -> bool {
    LEFT.get() == Some(0)
}

/// Whether the bounded write under way already holds more wordings than it has work left, which ends it: they are charged
/// once the writers are through, and each writer still to come goes over all of them.
pub(super) fn outgrown(wordings: usize) -> bool {
    let over = LEFT.get().is_some_and(|left| wordings >= left);
    if over {
        LEFT.set(Some(0));
    }
    over
}

/// Takes the work of one ability written anew into `wordings` from what is left.
fn charge(wordings: usize) {
    LEFT.set(
        LEFT.get()
            .map(|left| left.saturating_sub(wordings + ANEW.get())),
    );
}

/// What `write` words for the data of `json`, kept in the table `kept` picks while a write lasts: the plain writers are asked for the
/// same ability by many others. A write that asks the other writers hangs on more than its data and is not kept.
fn plainly<T: Clone>(
    json: impl FnOnce() -> Option<Rc<str>>,
    kept: fn(&mut Table) -> &mut HashMap<Plain, T>,
    write: impl FnOnce() -> T,
) -> T {
    let lasting = TABLE.with_borrow(|table| table.open > 0 || table.depth > 0);
    let Some(json) = lasting.then(json).flatten() else {
        return write();
    };
    let key = (LAST_RESORT.get(), json);
    let found = TABLE.with_borrow_mut(|table| kept(table).get(&key).cloned());
    if let Some(found) = found {
        return found;
    }
    let before = TABLE.with_borrow(|table| table.asked);
    let texts = write();
    TABLE.with_borrow_mut(|table| {
        if table.asked == before {
            kept(table).insert(key, texts.clone());
        }
    });
    texts
}

/// `write()`, the wordings of the readers for `ability`, or what it gave for an equal ability in the same write.
pub(super) fn plain(ability: &Ability, write: impl FnOnce() -> Vec<String>) -> Vec<String> {
    plainly(|| text_of(ability), |table| &mut table.plain, write)
}

/// `write()`, the sentences of these steps, or what it gave for equal targets and steps in the same write.
pub(super) fn sentences(
    targets: &[TargetSpec],
    effects: &[Effect],
    write: impl FnOnce() -> Vec<Vec<String>>,
) -> Vec<Vec<String>> {
    let json = || {
        serde_json::to_string(&(targets, effects))
            .ok()
            .map(Rc::from)
    };
    plainly(json, |table| &mut table.sentences, write)
}

/// `write(ability)`, or the wordings it gave for an equal ability earlier in the same outer call.
pub(super) fn written(ability: &Ability, write: fn(&Ability) -> Vec<String>) -> Vec<String> {
    TABLE.with_borrow_mut(|table| table.asked += 1);
    let Some(json) = text_of(ability) else {
        TABLE.with_borrow_mut(|table| table.local = true);
        return write(ability);
    };
    let key = (TABLE.with_borrow(|table| table.joins), json);
    let found = TABLE.with_borrow_mut(|table| {
        let (texts, local) = table.done.get(&key)?;
        table.local |= *local;
        Some(texts.clone())
    });
    if let Some(found) = found {
        return found;
    }
    mtg_core::halt::check();
    if spent() {
        return Vec::new();
    }
    let outer = TABLE.with_borrow_mut(|table| {
        table.depth += 1;
        if table.depth == 1 {
            table.call += 1;
            table.tainted = false;
        }
        #[cfg(test)]
        {
            table.writes += 1;
        }
        std::mem::replace(&mut table.local, super::zm1_events::zm1_writing())
    });
    let leave = Leave;
    let texts = write(ability);
    charge(texts.len());
    TABLE.with_borrow_mut(|table| {
        let local = table.local;
        table.local = outer || local;
        if table.depth > 1 {
            table.tainted |= local;
            if let Some((before, _)) = table.done.insert(key, (texts.clone(), local))
                && before != texts
            {
                // An ability written again inside its own writing is kept as the outer write gave it: what was written
                // meanwhile may hold the inner wordings.
                table.local = true;
                table.tainted = true;
                let call = table.call;
                table.kept.retain(|_, kept| kept.call != call);
            }
        }
    });
    drop(leave);
    texts
}

/// `write(ability)`, the wordings of every writer, or what it gave for an equal ability earlier in the same write from
/// outside the writers (see the module documentation).
pub(super) fn whole(ability: &Ability, write: impl FnOnce(&Ability) -> Vec<String>) -> Vec<String> {
    TABLE.with_borrow_mut(|table| table.asked += 1);
    #[cfg(test)]
    if TABLE.with_borrow(|table| table.unkept) {
        TABLE.with_borrow_mut(|table| table.open += 1);
        let _leave = LeaveWhole;
        return write(ability);
    }
    let json = text_of(ability);
    let key = TABLE.with_borrow(|table| {
        let inside = table.depth > 0;
        let writing = super::zm1_events::zm1_writing();
        json.map(|json| (inside, table.joins, LAST_RESORT.get(), writing, json))
    });
    let found = TABLE.with_borrow_mut(|table| {
        let key = key.as_ref()?;
        // What leaves the writers is judged, and what was written on the way to another ability was not.
        if table.open == table.around {
            return None;
        }
        let kept = table.kept.get(key)?;
        if key.0 && kept.call != table.call && (kept.local || table.tainted) {
            return None;
        }
        table.local |= kept.local;
        Some(kept.texts.clone())
    });
    if let Some(found) = found {
        return found;
    }
    if spent() {
        return Vec::new();
    }
    let outer = TABLE.with_borrow_mut(|table| {
        table.open += 1;
        #[cfg(test)]
        {
            table.wholes += 1;
        }
        let writing = key.as_ref().is_none_or(|key| key.3);
        std::mem::replace(&mut table.local, writing)
    });
    let leave = LeaveWhole;
    let texts = write(ability);
    charge(texts.len());
    TABLE.with_borrow_mut(|table| {
        let local = table.local;
        table.local = outer || local;
        if let Some(key) = key
            && table.open > table.around + 1
            && !spent()
        {
            // Between outer calls the table is empty: what is written there holds wherever it is asked again. Inside
            // a call whose table holds a local write, what the table holds besides may hang on it.
            let local = (local || table.tainted) && key.0;
            #[cfg(test)]
            {
                table.locals += usize::from(local);
            }
            let call = table.call;
            table.kept.insert(
                key,
                Kept {
                    texts: texts.clone(),
                    call,
                    local,
                },
            );
        }
    });
    drop(leave);
    texts
}

/// Leaves a whole write: one less open, and nothing kept once the write from outside the writers returns, also when
/// the writer panics.
struct LeaveWhole;

impl Drop for LeaveWhole {
    fn drop(&mut self) {
        TABLE.with_borrow_mut(|table| {
            table.open = table.open.saturating_sub(1);
            if table.open == 0 {
                table.kept.clear();
                table.local = false;
                table.forget_plain();
            }
        });
    }
}

/// Ends the last-resort pass, also when the writer panics.
struct EndLastResort;

impl Drop for EndLastResort {
    fn drop(&mut self) {
        LAST_RESORT.set(false);
    }
}

thread_local! {
    static LAST_RESORT: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
}

/// Whether the outer call is the last-resort pass: the wordings that would hide another writer's (a pronoun for a
/// target named before) are written only when no writer wrote the ability otherwise.
pub(super) fn last_resort() -> bool {
    LAST_RESORT.get()
}

/// The outer `write(ability)` again as the last-resort pass, when the first pass wrote nothing; a nested call or a
/// written ability gives `texts` back.
pub(super) fn or_last_resort(
    ability: &Ability,
    texts: Vec<String>,
    write: impl FnOnce(&Ability) -> Vec<String>,
) -> Vec<String> {
    let outer = TABLE.with_borrow(|table| table.depth == 0);
    if !texts.is_empty()
        || !outer
        || LAST_RESORT.get()
        || !super::wf24_token_bind::wf24_last_resort_shape(ability)
    {
        return texts;
    }
    LAST_RESORT.set(true);
    let _reset = EndLastResort;
    write(ability)
}

/// Whether the write under way is one asked from outside the writers, not one a writer makes on its way to another.
pub(super) fn outer() -> bool {
    TABLE.with_borrow(|table| table.open <= table.around + 1)
}

/// Whether the write about to begin is one asked from outside the writers ([`outer`] once it is under way).
pub(super) fn asked_from_outside() -> bool {
    TABLE.with_borrow(|table| table.open <= table.around)
}

/// Ends the time several outer writes share what they keep, also when a writer panics.
struct Apart;

impl Drop for Apart {
    fn drop(&mut self) {
        TABLE.with_borrow_mut(|table| table.around = table.around.saturating_sub(1));
    }
}

/// `writes()`, with the parts its outer writes have in common written once for all of them.
pub(super) fn sharing<T>(writes: impl FnOnce() -> T) -> T {
    // Inside another write its own table serves.
    if TABLE.with_borrow(|table| table.open > 0 || table.depth > 0) {
        return writes();
    }
    TABLE.with_borrow_mut(|table| {
        table.open += 1;
        table.around += 1;
    });
    // Dropped in the other order: the table empties once nothing is around it.
    let _leave = LeaveWhole;
    let _apart = Apart;
    writes()
}

/// Whether the wordings written now may join parts of their own.
pub(super) fn may_join() -> bool {
    TABLE.with_borrow(|table| table.joins < MOST_JOINS)
}

/// Whether the wordings written now are parts that a join encloses.
pub(super) fn in_parts() -> bool {
    TABLE.with_borrow(|table| table.joins > 0)
}

/// Restores the joins around the wordings, also when the writer panics.
struct Restore(u8);

impl Drop for Restore {
    fn drop(&mut self) {
        TABLE.with_borrow_mut(|table| table.joins = self.0);
    }
}

/// `write()` with the wordings it writes taken as parts of one more join.
pub(super) fn as_parts<T>(write: impl FnOnce() -> T) -> T {
    let before = TABLE.with_borrow_mut(|table| {
        let before = table.joins;
        table.joins = before.saturating_add(1);
        before
    });
    let _restore = Restore(before);
    write()
}

/// How many abilities this thread has written without the table, for tests that bound the work.
#[cfg(test)]
pub(super) fn written_count() -> usize {
    TABLE.with_borrow(|table| table.writes)
}

/// How many abilities this thread has written whole, every writer anew, for tests that bound the work.
#[cfg(test)]
pub(super) fn whole_count() -> usize {
    TABLE.with_borrow(|table| table.wholes)
}

/// How many whole writes inside an outer call were local to it, for tests that cover that path.
#[cfg(test)]
pub(super) fn local_count() -> usize {
    TABLE.with_borrow(|table| table.locals)
}

/// `write()` with no whole wordings kept, as every writer wrote before they were, for tests that hold the two equal.
#[cfg(test)]
pub(super) fn unkept<T>(write: impl FnOnce() -> T) -> T {
    TABLE.with_borrow_mut(|table| table.unkept = true);
    let texts = write();
    TABLE.with_borrow_mut(|table| table.unkept = false);
    texts
}
