//! The wordings of an `If`'s condition, worked out once for all the combinations of joints and wordings that
//! `alternatives` tries: each combination picks one of them, and working them all out again for each pick costs the
//! square of their number.

use std::cell::RefCell;
use std::rc::Rc;

use crate::refs::TargetSpec;
use crate::value::Condition;

/// A condition with the targets of its ability, and its wordings.
type Kept = (Condition, Vec<TargetSpec>, Rc<[String]>);

thread_local! {
    /// The wordings the `alternatives` under way has worked out; `None` outside one.
    static KEPT: RefCell<Option<Vec<Kept>>> = const { RefCell::new(None) };
    /// How many times this thread has worked wordings out.
    #[cfg(test)]
    static WORKED: std::cell::Cell<usize> = const { std::cell::Cell::new(0) };
}

/// How many times this thread has worked the wordings of a condition out, for tests that bound the work.
#[cfg(test)]
pub(in crate::compile::read) fn worked_count() -> usize {
    WORKED.get()
}

/// The wordings an outer `alternatives` keeps, given back to it when this one ends.
pub(super) struct Outer(Option<Vec<Kept>>);

impl Drop for Outer {
    fn drop(&mut self) {
        KEPT.set(self.0.take());
    }
}

/// Starts keeping wordings for one `alternatives`, with none from outside it.
pub(super) fn keep() -> Outer {
    Outer(KEPT.replace(Some(Vec::new())))
}

/// The wordings `gn1js_if_texts` gives, kept until the `alternatives` under way ends.
pub(super) fn of(condition: &Condition, targets: &[TargetSpec]) -> Rc<[String]> {
    let found = KEPT.with_borrow(|kept| {
        kept.iter()
            .flatten()
            .find(|(of, with, _)| of == condition && with == targets)
            .map(|(_, _, texts)| Rc::clone(texts))
    });
    found.unwrap_or_else(|| {
        #[cfg(test)]
        WORKED.set(WORKED.get() + 1);
        let texts: Rc<[String]> =
            super::super::gn1js_objects::gn1js_if_texts(condition, targets).into();
        KEPT.with_borrow_mut(|kept| {
            if let Some(kept) = kept {
                kept.push((condition.clone(), targets.to_vec(), Rc::clone(&texts)));
            }
        });
        texts
    })
}
