//! The wordings of the abilities paired lately, kept per thread: a card is judged more than once in a row (a proposal, its
//! merge, the card that comes out), and most of its abilities are the same each time (`docs/performance.md`, Judging).

use std::cell::RefCell;
use std::collections::VecDeque;
use std::rc::Rc;

use super::pairing::MOST_WORK;
use crate::ability::Ability;
use crate::compile::written_within;

/// The most wordings a thread keeps: more than those of all but a few abilities.
const MOST_TEXTS: usize = 1 << 16;

/// The most abilities a thread keeps: those of a few cards, so a look-up stays short.
const MOST_ABILITIES: usize = 64;

/// The abilities written lately with their wordings, the last one first, and how many wordings they are together.
#[derive(Default)]
struct Lately {
    written: VecDeque<(Ability, Rc<[String]>)>,
    texts: usize,
}

thread_local! {
    static LATELY: RefCell<Lately> = RefCell::default();
}

impl Lately {
    /// Keeps the wordings and lets go of the oldest ones over the limits.
    fn keep(&mut self, ability: &Ability, texts: &Rc<[String]>) {
        self.texts += texts.len();
        self.written.push_front((ability.clone(), Rc::clone(texts)));
        while self.texts > MOST_TEXTS || self.written.len() > MOST_ABILITIES {
            let Some((_, oldest)) = self.written.pop_back() else {
                break;
            };
            self.texts -= oldest.len();
        }
    }
}

/// The wordings of the ability in at most [`MOST_WORK`], none when they take more: the ones kept, else written now.
pub(super) fn written(ability: &Ability) -> Rc<[String]> {
    let kept = LATELY.with_borrow(|lately| {
        let mut written = lately.written.iter();
        written.find_map(|(of, texts)| (of == ability).then(|| Rc::clone(texts)))
    });
    kept.unwrap_or_else(|| {
        // Not borrowed while the writers run: they may pair clauses themselves.
        let texts: Rc<[String]> = written_within(ability, MOST_WORK).0.into();
        LATELY.with_borrow_mut(|lately| lately.keep(ability, &texts));
        texts
    })
}

#[cfg(test)]
mod tests {
    //! Goal: the wordings kept are those written anew, whichever abilities came between, and a thread keeps no more than its
    //! limits.
    #![allow(clippy::unwrap_used, clippy::expect_used)]
    use super::*;
    use rstest::rstest;

    /// A spell that draws `count` cards.
    fn draws(count: u32) -> Ability {
        let json = format!(r#"{{"Spell": {{"effects": [{{"Draw": {{"count": {count}}}}}]}}}}"#);
        serde_json::from_str(&json).unwrap()
    }

    fn kept() -> (usize, usize) {
        LATELY.with_borrow(|lately| {
            let texts = lately.written.iter().map(|(_, texts)| texts.len()).sum();
            assert_eq!(lately.texts, texts, "the count of the wordings");
            (lately.written.len(), texts)
        })
    }

    #[rstest]
    fn kept_wordings_are_the_ones_written_anew(#[values(1, 3, 80)] others: u32) {
        for round in 0..2 {
            for count in 1..=others {
                let ability = draws(count);
                let fresh = written_within(&ability, MOST_WORK).0;
                // The writers have no word for a number over twenty: nothing is kept as nothing.
                assert_eq!(written(&ability).as_ref(), fresh, "round {round}");
            }
        }
        assert!(kept().0 <= MOST_ABILITIES);
    }

    #[test]
    fn the_oldest_wordings_go_first_and_a_list_over_the_limit_is_not_kept() {
        let mut lately = Lately::default();
        let texts = |many: usize| -> Rc<[String]> { vec![String::new(); many].into() };
        for (count, many) in [(1, MOST_TEXTS / 2), (2, MOST_TEXTS / 2), (3, 1)] {
            lately.keep(&draws(count), &texts(many));
        }
        let left: Vec<&Ability> = lately.written.iter().map(|(ability, _)| ability).collect();
        assert_eq!(left, [&draws(3), &draws(2)]);
        lately.keep(&draws(4), &texts(MOST_TEXTS + 1));
        assert_eq!((lately.written.len(), lately.texts), (0, 0));
    }
}
