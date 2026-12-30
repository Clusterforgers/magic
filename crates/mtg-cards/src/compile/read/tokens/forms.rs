//! The normal forms of the texts compared lately, kept per thread for each way of comparing: a reader compares one clause
//! with every wording of its tables and the checker each wording of an ability with the clauses of a card, so each side
//! would be normalized again for every comparison (`docs/performance.md`, Judging). A table is emptied when it is full;
//! it holds the wordings of the readers' tables and the texts of the last cards.

use std::cell::RefCell;
use std::collections::HashMap;
use std::rc::Rc;
use std::thread::LocalKey;

/// The most texts a table keeps before it is emptied: more than the wordings of any ability of the corpus, for the
/// checker asks for all of them once for each clause, and a smaller table would normalize every one again each time.
const KEPT: usize = 1 << 16;

/// The normal forms of one way of comparing, by text.
#[derive(Default)]
pub(super) struct Forms(HashMap<Box<str>, Rc<str>>);

thread_local! {
    /// The forms of [`super::same_text`].
    pub(super) static PLAIN: RefCell<Forms> = RefCell::default();
    /// The forms of [`super::same_written_text`].
    pub(super) static WRITTEN: RefCell<Forms> = RefCell::default();
}

/// Whether two texts have the same normal form, each normalized once while `table` keeps it.
pub(super) fn same(
    table: &'static LocalKey<RefCell<Forms>>,
    normal: fn(&str) -> String,
    left: &str,
    right: &str,
) -> bool {
    left == right || form(table, normal, left) == form(table, normal, right)
}

/// The normal form of `text`: the kept one, else normalized now and kept.
pub(super) fn form(
    table: &'static LocalKey<RefCell<Forms>>,
    normal: fn(&str) -> String,
    text: &str,
) -> Rc<str> {
    if let Some(found) = table.with_borrow(|forms| forms.0.get(text).cloned()) {
        return found;
    }
    // Normalizing may compare texts itself, so the table is not borrowed meanwhile.
    let found: Rc<str> = normal(text).into();
    table.with_borrow_mut(|forms| {
        if forms.0.len() >= KEPT {
            forms.0.clear();
        }
        forms.0.insert(text.into(), Rc::clone(&found));
    });
    found
}

#[cfg(test)]
mod tests {
    //! Goal: a kept form is the form normalized afresh, whatever was kept before, and a full table starts again.
    use super::*;
    use rstest::rstest;

    thread_local! {
        static TEST: RefCell<Forms> = RefCell::default();
    }

    /// Lowercase without spaces: a stand-in normalization whose forms are easy to tell apart.
    fn squeezed(text: &str) -> String {
        text.chars()
            .filter(|c| !c.is_whitespace())
            .flat_map(char::to_lowercase)
            .collect()
    }

    #[rstest]
    #[case::equal_texts("Draw a card.", "Draw a card.", true)]
    #[case::equal_forms("Draw a  card.", "draw A card.", true)]
    #[case::other_forms("Draw a card.", "Draw two cards.", false)]
    #[case::empty("", " ", true)]
    fn a_kept_form_compares_as_a_fresh_one(
        #[case] left: &str,
        #[case] right: &str,
        #[case] same_form: bool,
    ) {
        assert_eq!(squeezed(left) == squeezed(right), same_form);
        for _ in 0..3 {
            assert_eq!(same(&TEST, squeezed, left, right), same_form);
            assert_eq!(same(&TEST, squeezed, right, left), same_form);
        }
    }

    #[test]
    fn a_full_table_is_emptied_and_keeps_comparing() {
        TEST.with_borrow_mut(|forms| forms.0.clear());
        for at in 0..KEPT + 10 {
            let text = format!("Text {at}");
            assert!(same(&TEST, squeezed, &text, &text.to_uppercase()));
            assert!(!same(&TEST, squeezed, &text, "Text"));
        }
        TEST.with_borrow(|forms| assert!(forms.0.len() <= KEPT));
    }
}
