//! The words of each ability the views show, written once per thread however many objects, viewers, states and moves
//! show it.
//!
//! A batch builds every viewer's view of the state before it and of the state after it, and each view words the
//! activated abilities of the objects it shows (`ObjectView.activated`), the abilities effects grant, the abilities on
//! the stack and the rules of the tokens a seat may make. A writer words an ability from the ability alone, and writes
//! every wording of it on the way to the first, so the words are kept here by the ability: a move words only the
//! abilities no earlier view on its thread showed, and the views stay what the writers give.

use std::cell::{Cell, RefCell};
use std::collections::HashMap;

use mtg_cards::ability::Ability;
use mtg_cards::compile::{render_ability, rules_words};
use mtg_cards::read::ability_wording;

/// How many abilities are kept at most; past it the memo starts over, so a thread that serves many games holds a
/// bounded table.
const KEPT: usize = 4096;

/// A writer whose words the views show.
#[derive(Clone, Copy)]
enum Writer {
    /// `render_ability`: the words of an activated ability or of one an effect grants.
    Written,
    /// `rules_words`: the words of an ability on the stack.
    Rules,
    /// `ability_wording`: the words of the rules of a token a seat may make.
    Row,
}

impl Writer {
    /// The words this writer gives `ability`.
    fn write(self, ability: &Ability) -> Option<String> {
        match self {
            Writer::Written => render_ability(ability),
            Writer::Rules => rules_words(ability),
            Writer::Row => ability_wording(ability),
        }
    }
}

thread_local! {
    /// The words kept, by ability, a table per writer.
    static KEPT_WORDS: RefCell<[HashMap<Ability, Option<String>>; 3]> = RefCell::default();
    /// How many abilities this thread has worded.
    static WORDED: Cell<u64> = const { Cell::new(0) };
    /// Whether the views word every ability afresh and keep nothing (`with_fresh_wordings`).
    static FRESH: Cell<bool> = const { Cell::new(false) };
}

/// The words `render_ability` gives `ability`, worded once per thread.
pub(crate) fn written_words(ability: &Ability) -> Option<String> {
    kept(Writer::Written, ability)
}

/// The words `rules_words` gives `ability`, worded once per thread.
pub(crate) fn rules_words_of(ability: &Ability) -> Option<String> {
    kept(Writer::Rules, ability)
}

/// The words `ability_wording` gives `ability`, worded once per thread.
pub(crate) fn row_words(ability: &Ability) -> Option<String> {
    kept(Writer::Row, ability)
}

/// The words `writer` gives `ability`, from the table when this thread has worded it before.
fn kept(writer: Writer, ability: &Ability) -> Option<String> {
    let at = writer as usize;
    if !FRESH.get()
        && let Some(found) = KEPT_WORDS.with_borrow(|tables| tables[at].get(ability).cloned())
    {
        return found;
    }
    let words = writer.write(ability);
    WORDED.set(WORDED.get().saturating_add(1));
    if !FRESH.get() {
        KEPT_WORDS.with_borrow_mut(|tables| {
            if tables.iter().map(HashMap::len).sum::<usize>() >= KEPT {
                tables.iter_mut().for_each(HashMap::clear);
            }
            tables[at].insert(ability.clone(), words.clone());
        });
    }
    words
}

/// How many abilities this thread has worded rather than found kept; for tests of the cost per batch.
pub fn wordings_worded() -> u64 {
    WORDED.get()
}

/// Ends a stretch of fresh wording, also when the views panic.
struct Restore(bool);

impl Drop for Restore {
    fn drop(&mut self) {
        FRESH.set(self.0);
    }
}

/// `views()` with every ability worded afresh and nothing kept, as the views were built before the words were kept;
/// for tests that compare the views with and without them.
pub fn with_fresh_wordings<T>(views: impl FnOnce() -> T) -> T {
    let _restore = Restore(FRESH.replace(true));
    views()
}

#[cfg(test)]
mod tests {
    //! Goal: each writer words an ability once per thread and the next view finds the words kept, fresh wording words again and keeps nothing, and the table starts over once it holds `KEPT` abilities.
    use mtg_cards::keyword::Keyword;

    use super::*;

    fn toxic(n: usize) -> Ability {
        Ability::Keyword(Keyword::Toxic(u32::try_from(n).unwrap()))
    }

    #[test]
    fn each_writer_words_an_ability_once() {
        let start = wordings_worded();
        let words = written_words(&toxic(1));
        assert_eq!(written_words(&toxic(1)), words);
        assert_eq!(
            wordings_worded() - start,
            1,
            "the second view finds it kept"
        );
        assert_eq!(rules_words_of(&toxic(1)), rules_words(&toxic(1)));
        assert_eq!(row_words(&toxic(1)), ability_wording(&toxic(1)));
        assert_eq!(wordings_worded() - start, 3, "each writer words it once");
        assert_eq!(with_fresh_wordings(|| written_words(&toxic(1))), words);
        with_fresh_wordings(|| written_words(&toxic(2)));
        assert_eq!(wordings_worded() - start, 5, "fresh wording words again");
        written_words(&toxic(2));
        assert_eq!(wordings_worded() - start, 6, "and keeps nothing");
    }

    #[test]
    fn the_table_starts_over_once_full() {
        let held =
            || KEPT_WORDS.with_borrow(|tables| tables.iter().map(HashMap::len).sum::<usize>());
        for n in 0..KEPT {
            written_words(&toxic(n));
        }
        assert_eq!(held(), KEPT);
        written_words(&toxic(KEPT));
        assert_eq!(held(), 1);
    }
}
