//! What rules read back as against a printed card, kept by all it depends on: the rules, the printed card and the
//! sources that compare them ([`READ_BACK_VERSION`]). Reading rules back runs every writer and costs milliseconds to
//! seconds, so a library, its clones and the libraries made of it share one table and read each pair once; a server
//! and the jobs of one release share the rows through the database (`docs/performance.md`, Read-backs).

use std::collections::HashMap;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex, MutexGuard, OnceLock, PoisonError};

use crate::card::Card;
use crate::proposal::{ClauseReport, differing};
use crate::support::{PrintedCard, digest};

/// The version of the code that reads rules back: a digest of the sources of this crate and of `mtg-core`, taken at
/// build time. A read-back kept under another version is another code's.
pub const READ_BACK_VERSION: &str = env!("MTG_READ_BACK_VERSION");

/// The most read-backs kept in memory, about four times the cards that have rules to read back; the table is emptied
/// when it is full.
pub const MOST_READ_BACKS: usize = 65_536;

/// A read-back, or the place of one being read: whoever asks meanwhile waits for it.
type Cell = Arc<OnceLock<Arc<[ClauseReport]>>>;

/// A read-back with its key, as [`ReadBacks::take_fresh`] gives it.
pub type KeyedReadBack = (String, Arc<[ClauseReport]>);

#[derive(Debug, Default)]
struct Held {
    cells: HashMap<String, Cell>,
    /// What was read here and not yet taken by [`ReadBacks::take_fresh`].
    fresh: Vec<KeyedReadBack>,
}

/// The read-backs a library and the libraries made of it share.
#[derive(Debug, Default)]
pub struct ReadBacks {
    held: Mutex<Held>,
    read: AtomicUsize,
}

/// The key of a read-back: a digest of everything the comparison reads but its own code.
fn key_of(rules: &Card, printed: &PrintedCard) -> Option<String> {
    let rules = serde_json::to_vec(rules).ok()?;
    let printed = serde_json::to_vec(printed).ok()?;
    Some(digest(&[&rules, &printed]))
}

impl ReadBacks {
    fn held(&self) -> MutexGuard<'_, Held> {
        self.held.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// The clauses of `printed` that `rules` read back as other text, what [`differing`] gives: kept, or read once
    /// for all who ask at the same time.
    pub fn differing(&self, rules: &Card, printed: &PrintedCard) -> Vec<ClauseReport> {
        let Some(key) = key_of(rules, printed) else {
            return differing(rules, printed);
        };
        let cell = {
            let mut held = self.held();
            if held.cells.len() >= MOST_READ_BACKS && !held.cells.contains_key(&key) {
                held.cells.clear();
            }
            Arc::clone(held.cells.entry(key.clone()).or_default())
        };
        let mut fresh = false;
        let found = cell.get_or_init(|| {
            fresh = true;
            self.read.fetch_add(1, Ordering::Relaxed);
            differing(rules, printed).into()
        });
        if fresh {
            let mut held = self.held();
            // Nobody keeps them elsewhere: past a full table the oldest are of no use.
            if held.fresh.len() >= MOST_READ_BACKS {
                held.fresh.clear();
            }
            held.fresh.push((key, Arc::clone(found)));
        }
        found.to_vec()
    }

    /// Whether the read-back of `rules` against `printed` is held, so that asking for it costs nothing.
    pub fn holds(&self, rules: &Card, printed: &PrintedCard) -> bool {
        key_of(rules, printed).is_some_and(|key| {
            let held = self.held();
            held.cells
                .get(&key)
                .is_some_and(|cell| cell.get().is_some())
        })
    }

    /// Adds read-backs of this version kept elsewhere; one already held stays.
    pub fn add(&self, rows: impl IntoIterator<Item = (String, Vec<ClauseReport>)>) {
        let mut held = self.held();
        for (key, clauses) in rows {
            if held.cells.len() >= MOST_READ_BACKS {
                return;
            }
            // A cell being read keeps what its reader finds, which is the same.
            let _ = held.cells.entry(key).or_default().set(clauses.into());
        }
    }

    /// The read-backs read here since the last call, to be kept elsewhere.
    pub fn take_fresh(&self) -> Vec<KeyedReadBack> {
        std::mem::take(&mut self.held().fresh)
    }

    /// Gives back what [`ReadBacks::take_fresh`] gave and could not be kept, for the next call.
    pub fn put_back(&self, rows: Vec<KeyedReadBack>) {
        self.held().fresh.extend(rows);
    }

    /// How many pairs were read here rather than found, for the bounds on repeated work.
    pub fn read(&self) -> usize {
        self.read.load(Ordering::Relaxed)
    }
}

#[cfg(test)]
mod tests {
    //! Goal: a kept read-back is the one read afresh, is read once however many ask and wherever it is kept, and hangs on the rules and every part of the printed card.
    use super::*;
    use crate::support::PrintedFace;
    use serde_json::json;

    fn printed(text: &str) -> PrintedCard {
        PrintedCard {
            layout: "normal".into(),
            oracle_id: "00000000-0000-0000-0000-000000000001".into(),
            name: "Test Card".into(),
            keywords: Vec::new(),
            faces: vec![PrintedFace {
                name: "Test Card".into(),
                mana_cost: "{1}{U}".into(),
                type_line: "Sorcery".into(),
                oracle_text: text.into(),
                ..PrintedFace::default()
            }],
        }
    }

    fn draws(count: u32) -> Card {
        serde_json::from_value(json!({
            "oracle_id": "00000000-0000-0000-0000-000000000001",
            "name": "Test Card",
            "impl_status": "Full",
            "faces": [{
                "name": "Test Card",
                "oracle_fingerprint": "",
                "abilities": [{"Spell": {"effects": [{"Draw": {"count": count}}]}}],
            }],
        }))
        .unwrap()
    }

    #[test]
    fn a_kept_read_back_is_the_one_read_afresh() {
        let kept = ReadBacks::default();
        let texts = [
            "Draw two cards.",
            "Draw three cards.",
            "Destroy target creature.",
        ];
        for _ in 0..3 {
            for (text, count) in texts.iter().flat_map(|text| [(text, 2), (text, 3)]) {
                let (rules, printed) = (draws(count), printed(text));
                assert_eq!(
                    kept.differing(&rules, &printed),
                    differing(&rules, &printed),
                    "{count} for {text}"
                );
            }
        }
        assert_eq!(kept.read(), 6);
    }

    #[test]
    fn a_pair_asked_by_many_at_once_is_read_once() {
        let kept = ReadBacks::default();
        std::thread::scope(|scope| {
            for _ in 0..8 {
                scope.spawn(|| kept.differing(&draws(3), &printed("Draw two cards.")));
            }
        });
        assert_eq!((kept.read(), kept.take_fresh().len()), (1, 1));
    }

    #[test]
    fn a_read_back_kept_elsewhere_is_not_read_again() {
        let (first, second) = (ReadBacks::default(), ReadBacks::default());
        let (rules, printed) = (draws(3), printed("Draw two cards."));
        assert!(!first.holds(&rules, &printed));
        let found = first.differing(&rules, &printed);
        assert_eq!(found.len(), 1);
        assert!(first.holds(&rules, &printed) && !second.holds(&rules, &printed));
        let rows = first.take_fresh();
        assert_eq!(first.take_fresh().len(), 0);
        let json = serde_json::to_string(&*rows[0].1).unwrap();
        second.add([(rows[0].0.clone(), serde_json::from_str(&json).unwrap())]);
        assert!(second.holds(&rules, &printed));
        assert_eq!(second.differing(&rules, &printed), found);
        assert_eq!((second.read(), second.take_fresh().len()), (0, 0));
    }

    #[test]
    fn the_key_hangs_on_the_rules_and_on_every_part_of_the_printed_card() {
        let changes: [fn(&mut PrintedCard); 9] = [
            |card| card.layout = "split".into(),
            |card| card.name = "Other".into(),
            |card| card.keywords = vec!["Flying".into()],
            |card| card.faces[0].name = "Other".into(),
            |card| card.faces[0].mana_cost = "{2}".into(),
            |card| card.faces[0].type_line = "Instant".into(),
            |card| card.faces[0].oracle_text = "Draw a card.".into(),
            |card| card.faces[0].power = Some("2".into()),
            |card| card.faces.push(PrintedFace::default()),
        ];
        let plain = printed("Draw two cards.");
        let mut keys = vec![key_of(&draws(2), &plain), key_of(&draws(3), &plain)];
        for change in changes {
            let mut card = plain.clone();
            change(&mut card);
            keys.push(key_of(&draws(2), &card));
        }
        keys.sort();
        keys.dedup();
        assert_eq!(keys.len(), 11);
    }
}
