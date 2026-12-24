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
/// how many whole writes are open and whether the write under way is local; what the plain writers worded while a write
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

/// Restores the work left to the write around a bounded one, also when the writer panics.
struct Unbound(Option<usize>);

impl Drop for Unbound {
    fn drop(&mut self) {
        LEFT.set(self.0);
    }
}

/// The work of an ability written anew for each byte of its data, in `written` and again in `whole`, beside a wording a
/// writer walks to reword it: every writer reads the data, so its size tells the time a write takes.
const BYTE_WORK: usize = 6;

/// The pairs of wordings compared for one unit of work.
const PASS_WORK: usize = 3072;

/// `write()`, or `None` when it takes more than `most` work: `BYTE_WORK` for each byte of an ability written anew, and
/// one for each wording a writer walks to say it another way. The work hangs on the ability alone, so every machine
/// words the same abilities.
pub(super) fn bounded<T>(most: usize, write: impl FnOnce() -> T) -> Option<T> {
    let _unbound = Unbound(LEFT.replace(Some(most)));
    let t0 = std::time::Instant::now();
    let written = write();
    if std::env::var("MW_LOG").is_ok() {
        eprintln!(
            "MW {} {} {:.2}",
            most,
            most - LEFT.get().unwrap_or(0),
            t0.elapsed().as_secs_f64() * 1e3
        );
    }
    (LEFT.get() != Some(0)).then_some(written)
}

/// Whether the bounded write under way has no work left.
fn spent() -> bool {
    LEFT.get() == Some(0)
}

/// Takes the work of one ability written anew, whose data is `size` bytes, from what is left; `false` when nothing is,
/// and the ability is not written.
fn charge(size: usize) -> bool {
    take(size * BYTE_WORK);
    !spent()
}

/// Takes the work of some writers that read all of `texts`, some of them once for each of the others, from what is left;
/// empties the list when nothing is, for the bounded write gives none.
pub(super) fn pass(texts: &mut Vec<String>) {
    let long = texts.len();
    take(long / 16 + long * long / PASS_WORK);
    if spent() {
        texts.clear();
    }
}

fn take(work: usize) {
    LEFT.set(LEFT.get().map(|left| left.saturating_sub(work)));
}

/// Takes the work of a writer that walks `texts` wordings to reword them from what is left; `false` when nothing is, and
/// the wordings are of no use: the bounded write gives none.
pub(super) fn walk(texts: usize) -> bool {
    take(texts);
    !spent()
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
        take(1);
        return found;
    }
    let before = TABLE.with_borrow(|table| table.asked);
    take(1);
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
    let size = json.len();
    let key = (TABLE.with_borrow(|table| table.joins), json);
    let found = TABLE.with_borrow_mut(|table| {
        let (texts, local) = table.done.get(&key)?;
        table.local |= *local;
        Some(texts.clone())
    });
    if let Some(found) = found {
        // Every caller gets a list of its own.
        take(1 + found.len());
        return found;
    }
    if !charge(size) {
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
    let size = json.as_ref().map_or(0, |json| json.len());
    let key = TABLE.with_borrow(|table| {
        let inside = table.depth > 0;
        let writing = super::zm1_events::zm1_writing();
        json.map(|json| (inside, table.joins, LAST_RESORT.get(), writing, json))
    });
    let found = TABLE.with_borrow_mut(|table| {
        let key = key.as_ref()?;
        let kept = table.kept.get(key)?;
        if key.0 && kept.call != table.call && (kept.local || table.tainted) {
            return None;
        }
        table.local |= kept.local;
        Some(kept.texts.clone())
    });
    if let Some(found) = found {
        // Every caller gets a list of its own.
        take(1 + found.len());
        return found;
    }
    if !charge(size) {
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
    TABLE.with_borrow_mut(|table| {
        let local = table.local;
        table.local = outer || local;
        if let Some(key) = key
            && table.open > 1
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
    TABLE.with_borrow(|table| table.open <= 1)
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
