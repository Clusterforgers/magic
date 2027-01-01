//! What outlasts a decision on its thread, so that no game depends on those its thread played before: values read once
//! from a card's rules, told apart by the rules themselves ([`Facts`]), and settings put back also when the work under
//! them is halted ([`lent`]).

use std::cell::{Cell, RefCell};
use std::collections::{BTreeSet, HashMap};
use std::rc::Rc;
use std::sync::Arc;
use std::thread::LocalKey;

use mtg_cards::CardDefinition;
use mtg_cards::ability::Ability;
use mtg_core::card::CardType;

/// The places by address, a power of two.
const PLACES: usize = 4_096;
/// The cards of one name that are kept: tokens of a name with other rules, and a card with an ability it was given.
const OF_A_NAME: usize = 16;

/// A card as far as its facts depend on it, and those facts.
#[derive(Debug)]
struct Entry<T> {
    name: String,
    x_in_cost: u8,
    types: BTreeSet<CardType>,
    /// Held here, so that no other rule can come to lie where one of these does.
    rules: Vec<Arc<Ability>>,
    facts: T,
}

impl<T> Entry<T> {
    /// Whether `card` prints the same beside its rules.
    fn alike(&self, card: &CardDefinition) -> bool {
        self.x_in_cost == card.x_in_cost && self.types == card.types && self.name == card.name
    }

    /// Whether `card` has the very rules read here.
    fn shares(&self, card: &CardDefinition) -> bool {
        let mut pairs = self.rules.iter().zip(&card.rules);
        self.rules.len() == card.rules.len() && pairs.all(|(a, b)| Arc::ptr_eq(a, b))
    }
}

/// Facts read from the name, the types, the cost and the rules of a card, each card read once.
#[derive(Debug)]
pub struct Facts<T> {
    /// By where the card lies in memory: the evaluation asks of every permanent.
    near: Vec<Option<(usize, Rc<Entry<T>>)>>,
    /// By name, the one asked for last at the end.
    all: HashMap<String, Vec<Rc<Entry<T>>>>,
}

impl<T> Default for Facts<T> {
    fn default() -> Self {
        Facts {
            near: Vec::new(),
            all: HashMap::new(),
        }
    }
}

impl<T: Copy> Facts<T> {
    /// What is kept of `card`.
    fn find(&mut self, card: &CardDefinition) -> Option<T> {
        let address = std::ptr::from_ref(card) as usize;
        if let Some(Some((held, entry))) = self.near.get(place(address))
            && *held == address
            && entry.shares(card)
            && entry.alike(card)
        {
            return Some(entry.facts);
        }
        let named = self.all.get(&card.name)?;
        let of = |entry: &&Rc<Entry<T>>| entry.alike(card);
        let known = named.iter().filter(of).find(|entry| entry.shares(card));
        if let Some(entry) = known.map(Rc::clone) {
            let facts = entry.facts;
            self.lay(address, entry);
            return Some(facts);
        }
        let equal = named
            .iter()
            .filter(of)
            .find(|entry| entry.rules == card.rules);
        let facts = equal?.facts;
        self.keep(card, facts);
        Some(facts)
    }

    /// Keeps `facts` of `card`, in place of those of an equal card with rules of its own.
    fn keep(&mut self, card: &CardDefinition, facts: T) {
        let entry = Rc::new(Entry {
            name: card.name.clone(),
            x_in_cost: card.x_in_cost,
            types: card.types.clone(),
            rules: card.rules.clone(),
            facts,
        });
        let named = self.all.entry(card.name.clone()).or_default();
        named.retain(|entry| !(entry.alike(card) && entry.rules == card.rules));
        if named.len() >= OF_A_NAME {
            named.remove(0);
        }
        named.push(Rc::clone(&entry));
        self.lay(std::ptr::from_ref(card) as usize, entry);
    }

    fn lay(&mut self, address: usize, entry: Rc<Entry<T>>) {
        if self.near.is_empty() {
            self.near.resize_with(PLACES, || None);
        }
        if let Some(slot) = self.near.get_mut(place(address)) {
            *slot = Some((address, entry));
        }
    }
}

/// The place of an address among [`PLACES`].
const fn place(address: usize) -> usize {
    (address >> 4).wrapping_mul(0x9E37_79B9_7F4A_7C15) >> 52
}

/// What `kept` holds of `card`, else what `read` finds in it.
pub fn facts<T: Copy>(
    kept: &'static LocalKey<RefCell<Facts<T>>>,
    card: &CardDefinition,
    read: impl FnOnce(&CardDefinition) -> T,
) -> T {
    if let Some(known) = kept.with_borrow_mut(|kept| kept.find(card)) {
        return known;
    }
    let found = read(card);
    kept.with_borrow_mut(|kept| kept.keep(card, found));
    found
}

/// Runs `work`, then `back`, also when `work` is halted or panics.
fn ending<R>(back: impl FnMut(), work: impl FnOnce() -> R) -> R {
    struct Back<F: FnMut()>(F);
    impl<F: FnMut()> Drop for Back<F> {
        fn drop(&mut self) {
            (self.0)();
        }
    }
    let _back = Back(back);
    work()
}

/// Runs `work` with `value` in `cell` and puts back what was there, also when `work` is halted or panics.
pub fn lent<T: Copy, R>(cell: &'static LocalKey<Cell<T>>, value: T, work: impl FnOnce() -> R) -> R {
    let before = cell.replace(value);
    ending(|| cell.set(before), work)
}

/// [`lent`] for a value that is read by reference.
pub fn lent_ref<T, R>(
    cell: &'static LocalKey<RefCell<T>>,
    value: T,
    work: impl FnOnce() -> R,
) -> R {
    let mut before = Some(cell.replace(value));
    let back = || {
        if let Some(before) = before.take() {
            cell.replace(before);
        }
    };
    ending(back, work)
}

#[cfg(test)]
mod tests {
    //! Goal: what is kept of a card is that of its own rules, whichever cards of its name were read before, also once
    //! another card lies where one did; a value lent to a work is put back when the work ends, is halted or panics.
    use mtg_core::halt::{self, Halt};
    use rstest::rstest;

    use super::*;
    use crate::brain::combo::decks::read;
    use crate::brain::threat::traits;
    use crate::commander_cards::playable;

    thread_local! {
        static COUNTS: RefCell<Facts<usize>> = RefCell::default();
        static NUMBER: Cell<u32> = const { Cell::new(1) };
        static WORDS: RefCell<Vec<u32>> = RefCell::new(vec![1]);
    }

    /// The rules of all cards, each on a card of one name, as tokens of a name differ.
    fn namesakes() -> Vec<CardDefinition> {
        let cards = playable().unwrap();
        cards
            .iter()
            .map(|card| CardDefinition {
                name: "Namesake".into(),
                ..(**card).clone()
            })
            .collect()
    }

    #[test]
    fn a_card_is_known_by_its_rules_not_by_its_name() {
        let cards = namesakes();
        let told = |card: &CardDefinition| {
            let read = read(card);
            (traits(card), read.answer, crate::brain::combo::seeks(card))
        };
        let forth: Vec<_> = cards.iter().map(told).collect();
        let mut back: Vec<_> = cards.iter().rev().map(told).collect();
        back.reverse();
        assert_eq!(forth, back);
        let alone: Vec<_> = std::thread::scope(|scope| {
            let mut told = Vec::new();
            for card in cards.iter().step_by(37) {
                told.push(scope.spawn(move || {
                    let read = read(card);
                    (traits(card), read.answer, crate::brain::combo::seeks(card))
                }));
            }
            told.into_iter().map(|one| one.join().unwrap()).collect()
        });
        let after: Vec<_> = forth.into_iter().step_by(37).collect();
        assert_eq!(after, alone);
    }

    #[test]
    fn another_card_in_the_same_place_is_read_anew() {
        let mut held = CardDefinition::new("Held");
        let count = |card: &CardDefinition| facts(&COUNTS, card, |card| card.rules.len());
        for card in namesakes().iter().take(200) {
            held.rules.clone_from(&card.rules);
            assert_eq!(count(&held), card.rules.len());
            held.rules = card.rules.iter().map(|r| Arc::new((**r).clone())).collect();
            assert_eq!(count(&held), card.rules.len());
        }
    }

    #[rstest]
    #[case::ends(false, false)]
    #[case::is_halted(true, false)]
    #[case::panics(false, true)]
    fn what_is_lent_is_put_back(#[case] halted: bool, #[case] panics: bool) {
        let work = || {
            lent(&NUMBER, 2, || {
                lent_ref(&WORDS, vec![2], || {
                    assert_eq!((NUMBER.get(), WORDS.with_borrow(Vec::len)), (2, 1));
                    if halted {
                        halt::until(Halt::at(std::time::Instant::now()), halt::check);
                    }
                    if panics {
                        std::panic::resume_unwind(Box::new(()));
                    }
                });
            });
        };
        let ended = std::panic::catch_unwind(|| halt::caught(work));
        assert_eq!(ended.is_err(), panics);
        assert_eq!(ended.is_ok_and(|ended| ended.is_none()), halted);
        assert_eq!(NUMBER.get(), 1);
        assert_eq!(WORDS.take(), [1]);
    }
}
