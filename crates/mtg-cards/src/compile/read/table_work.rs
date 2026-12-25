//! The work the words shown at a table may take: a count of its own, open only while a game waits for the words, so what
//! the compiler and the checker write never hangs on it.

use std::cell::Cell;

use super::ability_json::text_of;
use crate::ability::Ability;

/// The work of an ability written anew for each byte of its data, beside a wording a writer walks to reword it: every
/// writer reads the data, so its size tells the time a write takes.
const BYTE_WORK: usize = 6;

/// The pairs of wordings compared for one unit of work.
const PASS_WORK: usize = 3072;

thread_local! {
    /// The work left to the words under way; `None` while no table waits for any.
    static LEFT: Cell<Option<usize>> = const { Cell::new(None) };
}

/// Restores the work left to the words around these, also when a writer panics.
struct Restore(Option<usize>);

impl Drop for Restore {
    fn drop(&mut self) {
        LEFT.set(self.0);
    }
}

/// `write()`, or `None` when it takes more than `most` work: `BYTE_WORK` for each byte of an ability written anew, and
/// one for each wording a writer walks to say it another way. The work hangs on the ability alone, so every machine
/// words the same abilities.
pub(super) fn bounded<T>(most: usize, write: impl FnOnce() -> T) -> Option<T> {
    let _restore = Restore(LEFT.replace(Some(most)));
    let written = write();
    (!spent()).then_some(written)
}

/// Whether a table waits and no work is left.
fn spent() -> bool {
    LEFT.get() == Some(0)
}

fn take(work: usize) {
    mtg_core::halt::check();
    LEFT.set(LEFT.get().map(|left| left.saturating_sub(work)));
}

/// `write`, the work of writing the ability anew taken first; no wordings when none is left.
pub(super) fn anew(ability: &Ability, write: impl FnOnce(&Ability) -> Vec<String>) -> Vec<String> {
    if LEFT.get().is_some() {
        take(BYTE_WORK * text_of(ability).map_or(0, |json| json.len()));
        if spent() {
            return Vec::new();
        }
    }
    write(ability)
}

/// Takes the work of some writers that read all of `texts`, some of them once for each of the others; empties the list
/// when nothing is left, for the bounded write gives none.
pub(super) fn pass(texts: &mut Vec<String>) {
    let long = texts.len();
    take(long / 16 + long * long / PASS_WORK);
    if spent() {
        texts.clear();
    }
}

/// Takes the work of a writer that walks `texts` wordings; `false` when nothing is left, and the wordings are of no use.
pub(super) fn walk(texts: usize) -> bool {
    take(texts);
    !spent()
}

/// Takes the work of a list of wordings given to one more caller; empties it when nothing is left.
pub(super) fn shown(texts: &mut Vec<String>) {
    if !walk(1 + texts.len()) {
        texts.clear();
    }
}
