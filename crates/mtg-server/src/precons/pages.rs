//! The pages of the precons as `GET /api/precons/{code}` answers them, kept for the whole process while the card data
//! stays the same.
//!
//! A page is a precon's deck judged and each of its cards worded for the view, which reads drafts back through the
//! writers; it depends on nothing but the stored precons, cards, printings, compiled rules, drafts and verdicts (the
//! [`Stamp`]) and on the server build. So a page is built once per stamp and kept by code in one table every thread
//! shares: a repeat request, and one on a blocking thread started after the pool's idle threads have exited, judges and
//! words nothing. Another stamp drops every page.

use std::collections::HashMap;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex, PoisonError};

use serde_json::value::RawValue;
use tokio::sync::OnceCell;

use super::Stamp;

/// One precon's page as the JSON the endpoint sends.
pub(crate) type Page = Arc<RawValue>;

/// The kept pages and how many were built.
#[derive(Default)]
pub(crate) struct Pages {
    held: Mutex<Held>,
    built: AtomicUsize,
}

/// The stamp the pages were built under and each page by code; a cell holds the build every request of its code
/// shares.
#[derive(Default)]
struct Held {
    stamp: Option<Stamp>,
    pages: HashMap<String, Arc<OnceCell<Page>>>,
}

impl Pages {
    /// The page kept for `code` under `stamp`.
    pub(super) fn kept(&self, stamp: &Stamp, code: &str) -> Option<Page> {
        let held = self.held.lock().unwrap_or_else(PoisonError::into_inner);
        if held.stamp.as_ref() != Some(stamp) {
            return None;
        }
        held.pages.get(code).and_then(|cell| cell.get().cloned())
    }

    /// The cell the page of `code` is kept in under `stamp`; the pages of another stamp are dropped first.
    pub(super) fn cell(&self, stamp: &Stamp, code: &str) -> Arc<OnceCell<Page>> {
        let mut held = self.held.lock().unwrap_or_else(PoisonError::into_inner);
        if held.stamp.as_ref() != Some(stamp) {
            held.stamp = Some(stamp.clone());
            held.pages.clear();
        }
        held.pages.entry(code.to_owned()).or_default().clone()
    }

    /// Counts a page built.
    pub(super) fn count_built(&self) {
        self.built.fetch_add(1, Ordering::Relaxed);
    }

    /// How many pages were built: each judged a precon and worded its cards.
    #[cfg(test)]
    pub(crate) fn built(&self) -> usize {
        self.built.load(Ordering::Relaxed)
    }
}
