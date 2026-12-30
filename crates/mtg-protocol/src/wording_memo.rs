//! The words of each ability the views show, written once per server however many objects, viewers, states, moves and
//! games show it.
//!
//! A batch builds every viewer's view of the state before it and of the state after it, and each view words the
//! activated abilities of the objects it shows (`ObjectView.activated`), the abilities effects grant, the abilities on
//! the stack and the rules of the tokens a seat may make. A writer words an ability from the ability alone, and writes
//! every wording of it on the way to the first, so the words are kept here by the ability: a move words only the
//! abilities no earlier view showed, and the views stay what the writers give. The table is every thread's: the threads
//! that carry the moves out end when they are idle, so words of their own would be gone after each long thought.

use std::cell::Cell;
use std::collections::HashMap;
use std::hash::Hash;
use std::ops::Range;
use std::sync::{LazyLock, PoisonError, RwLock};

use mtg_cards::CardDefinition;
use mtg_cards::ability::Ability;
use mtg_cards::compile::{AskedPlace, asked_clause, rules_words, table_words};
use mtg_cards::effect::{Effect, branches};
use mtg_cards::read::ability_wording;

/// How many abilities a table keeps at most, more than the decks of a hundred tables show; past it the table starts over.
const KEPT: usize = 16_384;

/// A writer whose words the views show.
#[derive(Clone, Copy)]
enum Writer {
    /// `table_words`: the words of an activated ability or of one an effect grants.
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
            Writer::Written => table_words(ability),
            Writer::Rules => rules_words(ability),
            Writer::Row => ability_wording(ability),
        }
    }
}

/// What was worked out for each key, for every thread.
struct Table<K, V> {
    kept: RwLock<HashMap<K, V>>,
    /// How many it holds at most.
    most: usize,
}

/// The words each writer gives an ability.
static WORDS: LazyLock<[Table<Ability, Option<String>>; 3]> =
    LazyLock::new(|| std::array::from_fn(|_| Table::holding(KEPT)));

/// All that the clause of a question hangs on: the ability, whether its place is a choice of modes, the path of the
/// place, the card's name and the words the clause lies in.
type Asked = (Ability, bool, Vec<usize>, String, String);

/// The clause each question asks about in the words of its ability. It costs more than the words: the ability is
/// written anew for each stand-in that finds the clause.
static CLAUSES: LazyLock<Table<Asked, Option<Range<usize>>>> =
    LazyLock::new(|| Table::holding(KEPT));

thread_local! {
    /// How many abilities this thread has worded.
    static WORDED: Cell<u64> = const { Cell::new(0) };
    /// Whether the views word every ability afresh and keep nothing (`with_fresh_wordings`).
    static FRESH: Cell<bool> = const { Cell::new(false) };
}

/// The words `table_words` gives `ability`, worded once.
pub(crate) fn written_words(ability: &Ability) -> Option<String> {
    kept(Writer::Written, ability)
}

/// The words `rules_words` gives `ability`, worded once.
pub(crate) fn rules_words_of(ability: &Ability) -> Option<String> {
    kept(Writer::Rules, ability)
}

/// The words `ability_wording` gives `ability`, worded once.
pub(crate) fn row_words(ability: &Ability) -> Option<String> {
    kept(Writer::Row, ability)
}

/// The clause `asked_clause` finds, looked for once.
pub(crate) fn clause_asked(
    ability: &Ability,
    place: AskedPlace<'_>,
    name: &str,
    text: &str,
) -> Option<Range<usize>> {
    let find = || {
        WORDED.set(WORDED.get().saturating_add(1));
        asked_clause(ability, place, name, text)
    };
    if FRESH.get() {
        return find();
    }
    let (modes, path) = match place {
        AskedPlace::Modes(path) => (true, path),
        AskedPlace::Effect(path) => (false, path),
    };
    let key = (
        ability.clone(),
        modes,
        path.to_vec(),
        name.to_owned(),
        text.to_owned(),
    );
    CLAUSES.of(&key, find)
}

/// Words the rules of `card` and of its faces as the views and the questions show them, so a game that comes to them
/// finds them kept: each ability, and the clause of every effect that may ask.
pub fn word_card(card: &CardDefinition) {
    for face in card.each_face() {
        for rules in &face.rules {
            written_words(rules);
            let text = rules_words_of(rules)
                .map(|words| crate::wording::named(&words, &face.name))
                .or_else(|| Some(card.printed_line(rules)?.text.clone()));
            let Some(text) = text else {
                continue;
            };
            for (modes, path) in places(rules) {
                let place = if modes {
                    AskedPlace::Modes(&path)
                } else {
                    AskedPlace::Effect(&path)
                };
                clause_asked(rules, place, &face.name, &text);
            }
        }
    }
}

/// The places a question may stand at in `rules`: its effects and those of their branches, and the modes of each modal
/// one (`true`).
fn places(rules: &Ability) -> Vec<(bool, Vec<usize>)> {
    let mut places = Vec::new();
    let mut lists = vec![(Vec::new(), rules.effects())];
    while let Some((holder, list)) = lists.pop() {
        for (at, effect) in list.iter().enumerate() {
            let mut path: Vec<usize> = holder.clone();
            path.push(at);
            if matches!(effect, Effect::Modal { .. }) {
                places.push((true, path.clone()));
            }
            for (branch, inner) in branches(effect).into_iter().enumerate() {
                let mut holder = path.clone();
                holder.push(branch);
                lists.push((holder, inner));
            }
            places.push((false, path));
        }
    }
    places
}

/// The words `writer` gives `ability`, from the table when it was worded before.
fn kept(writer: Writer, ability: &Ability) -> Option<String> {
    let write = || {
        WORDED.set(WORDED.get().saturating_add(1));
        writer.write(ability)
    };
    if FRESH.get() {
        return write();
    }
    WORDS[writer as usize].of(ability, write)
}

impl<K: Clone + Eq + Hash, V: Clone> Table<K, V> {
    fn holding(most: usize) -> Table<K, V> {
        Table {
            kept: RwLock::default(),
            most,
        }
    }

    /// What `work` gives for `key`, or gave before. No lock is held while it works, which can take long: two threads
    /// that ask for the same new key at once both work it out.
    fn of(&self, key: &K, work: impl FnOnce() -> V) -> V {
        let read = self.kept.read().unwrap_or_else(PoisonError::into_inner);
        if let Some(found) = read.get(key) {
            return found.clone();
        }
        drop(read);
        let value = work();
        let mut kept = self.kept.write().unwrap_or_else(PoisonError::into_inner);
        if kept.len() >= self.most {
            kept.clear();
        }
        kept.insert(key.clone(), value.clone());
        value
    }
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
    //! Goal: each writer words an ability once and the next view finds the words kept, on whatever thread it is built, fresh wording words again and keeps nothing, and the table starts over once it holds as many abilities as it may.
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
    fn a_thread_finds_the_words_of_one_that_ended() {
        let wording = || {
            std::thread::spawn(|| {
                let start = wordings_worded();
                let words = written_words(&toxic(77));
                (words, wordings_worded() - start)
            })
            .join()
            .unwrap()
        };
        assert_eq!(wording(), (table_words(&toxic(77)), 1));
        assert_eq!(wording(), (table_words(&toxic(77)), 0));
    }

    #[test]
    fn the_table_starts_over_once_full() {
        let words = Table::holding(20);
        let held = || words.kept.read().unwrap().len();
        for n in 0..20 {
            assert_eq!(words.of(&n, || n + 1), n + 1);
        }
        assert_eq!(held(), 20);
        assert_eq!(words.of(&3, || unreachable!()), 4, "it is kept");
        assert_eq!(words.of(&20, || 21), 21);
        assert_eq!(held(), 1);
    }
}
