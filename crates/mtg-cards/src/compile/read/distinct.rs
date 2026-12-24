//! Lists of wordings without a wording twice: the writers add to one list in turn, and a list of thousands is looked up,
//! not read through, for each wording added.

use std::collections::HashSet;

use super::written_memo::walk;

/// The most wordings looked for by reading through the list; more than that repay a table of it.
const FEW: usize = 32;

/// A list of wordings each of which stands in it once.
pub(super) trait Distinct {
    /// Adds each wording the list does not hold yet, in order.
    fn add_new(&mut self, more: impl IntoIterator<Item = String>);

    /// The wordings the list does not hold, in order.
    fn absent(&self, more: impl IntoIterator<Item = String>) -> Vec<String>;

    /// The first `most` wordings the list does not hold, each once; none past them is worded.
    fn first_new(&self, most: usize, more: impl IntoIterator<Item = String>) -> Vec<String>;
}

impl Distinct for Vec<String> {
    fn add_new(&mut self, more: impl IntoIterator<Item = String>) {
        let more: Vec<String> = more.into_iter().collect();
        if !walk(self.len() + more.len()) {
            self.clear();
            return;
        }
        if more.len() <= FEW {
            for text in more {
                if !self.contains(&text) {
                    self.push(text);
                }
            }
            return;
        }
        let fresh: Vec<bool> = {
            let mut seen: HashSet<&str> = self.iter().map(String::as_str).collect();
            more.iter().map(|text| seen.insert(text)).collect()
        };
        self.extend(
            more.into_iter()
                .zip(fresh)
                .filter_map(|(text, fresh)| fresh.then_some(text)),
        );
    }

    fn absent(&self, more: impl IntoIterator<Item = String>) -> Vec<String> {
        let mut more: Vec<String> = more.into_iter().collect();
        if more.len() <= FEW {
            more.retain(|text| !self.contains(text));
        } else {
            let held: HashSet<&str> = self.iter().map(String::as_str).collect();
            more.retain(|text| !held.contains(text.as_str()));
        }
        more
    }

    fn first_new(&self, most: usize, more: impl IntoIterator<Item = String>) -> Vec<String> {
        let mut found: Vec<String> = Vec::new();
        if !walk(self.len()) {
            return found;
        }
        let mut held: Option<HashSet<&str>> = None;
        let mut more = more.into_iter();
        while found.len() < most {
            let Some(text) = more.next() else {
                break;
            };
            let known = if self.len() <= FEW {
                self.contains(&text)
            } else {
                held.get_or_insert_with(|| self.iter().map(String::as_str).collect())
                    .contains(text.as_str())
            };
            if !known && !found.contains(&text) {
                found.push(text);
            }
        }
        found
    }
}

/// The wordings in order, each once.
pub(super) fn once(texts: Vec<String>) -> Vec<String> {
    let mut found = Vec::new();
    found.add_new(texts);
    found
}

#[cfg(test)]
mod tests {
    //! Goal: wordings are added once each, in order, however long the list and whatever it held twice before, and those the list does not hold, all or the first few, are told apart the same way.
    use super::Distinct;
    use proptest::prelude::*;

    proptest! {
        #[test]
        fn wordings_are_added_as_by_reading_through(
            before in proptest::collection::vec(0..60u32, 0..400),
            more in proptest::collection::vec(0..600u32, 0..400),
            most in 0..100usize,
        ) {
            let words = |numbers: &[u32]| numbers.iter().map(u32::to_string).collect::<Vec<_>>();
            let mut read_through = words(&before);
            let absent: Vec<String> = words(&more)
                .into_iter()
                .filter(|text| !read_through.contains(text))
                .collect();
            let mut first: Vec<String> = Vec::new();
            for text in &absent {
                if first.len() < most && !first.contains(text) {
                    first.push(text.clone());
                }
            }
            prop_assert_eq!(read_through.first_new(most, words(&more)), first);
            prop_assert_eq!(read_through.absent(words(&more)), absent);
            for text in words(&more) {
                if !read_through.contains(&text) {
                    read_through.push(text);
                }
            }
            let mut looked_up = words(&before);
            looked_up.add_new(words(&more));
            prop_assert_eq!(looked_up, read_through);
        }
    }
}
