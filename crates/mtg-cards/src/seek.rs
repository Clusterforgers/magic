//! Searches of a text for words that are seldom in it, as the readers and writers of the cards make millions of: `str`'s
//! own `find`, `split_once` and `replace` set up a search table on every call, which takes five times as long as
//! [`str::contains`] takes to say that the words are not there. The answers are those of `str`.

/// What `str` answers under other names, asked only of a text that holds the words.
pub(crate) trait Seek {
    /// [`str::find`].
    fn place_of(&self, words: &str) -> Option<usize>;
    /// [`str::split_once`].
    fn cut_once(&self, words: &str) -> Option<(&str, &str)>;
    /// [`str::replace`].
    fn swap_all(&self, words: &str, with: &str) -> String;
    /// [`str::replacen`] of the first.
    fn swap_once(&self, words: &str, with: &str) -> String;
}

impl Seek for str {
    #[inline]
    fn place_of(&self, words: &str) -> Option<usize> {
        self.contains(words).then(|| self.find(words)).flatten()
    }

    #[inline]
    fn cut_once(&self, words: &str) -> Option<(&str, &str)> {
        self.contains(words)
            .then(|| self.split_once(words))
            .flatten()
    }

    #[inline]
    fn swap_all(&self, words: &str, with: &str) -> String {
        if self.contains(words) {
            self.replace(words, with)
        } else {
            self.to_owned()
        }
    }

    #[inline]
    fn swap_once(&self, words: &str, with: &str) -> String {
        if self.contains(words) {
            self.replacen(words, with, 1)
        } else {
            self.to_owned()
        }
    }
}

#[cfg(test)]
mod tests {
    //! Goal: every search answers as `str`'s own, for words that are there once, often, overlapping, at an end or not at
    //! all, and for no words.
    use super::*;
    use proptest::prelude::*;

    proptest! {
        #[test]
        fn every_search_answers_as_the_one_of_str(
            text in "[ab \u{2014}]{0,80}",
            words in "[ab \u{2014}]{0,4}",
            with in "[abc]{0,3}",
        ) {
            prop_assert_eq!(text.place_of(&words), text.find(&words));
            prop_assert_eq!(text.cut_once(&words), text.split_once(&words));
            prop_assert_eq!(text.swap_all(&words, &with), text.replace(&words, &with));
            prop_assert_eq!(text.swap_once(&words, &with), text.replacen(&words, &with, 1));
        }
    }
}
