//! The words of a text that ask for something in its rules, and the rules that answer them (`words.txt`).

use std::sync::LazyLock;

use super::facts::Facts;
use super::text::Text;

/// One place of a cue.
#[derive(Debug, Clone, PartialEq, Eq)]
enum Step {
    /// One of these words.
    Word(Vec<String>),
    /// Any one word.
    Any,
    /// Any words up to the end of the sentence.
    Gap,
    /// None of these words here; the place itself is not taken.
    Not(Vec<String>),
}

/// Words to look for in a text.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct Cue(Vec<Step>);

impl Cue {
    /// The cue as it is written: `a/b` either word, `!a/b` neither of them next, `_` any one word, `*` any words of the
    /// same sentence.
    pub(super) fn of(written: &str) -> Self {
        Cue(written
            .split_whitespace()
            .map(|word| match word {
                "_" => Step::Any,
                "*" => Step::Gap,
                // The text writes `and/or` as one word.
                "and/or" => Step::Word(["and", "or", "and/or"].map(str::to_owned).to_vec()),
                word => {
                    let either = |words: &str| words.split('/').map(str::to_owned).collect();
                    word.strip_prefix('!')
                        .map_or_else(|| Step::Word(either(word)), |not| Step::Not(either(not)))
                }
            })
            .collect())
    }

    /// Where the words after a match of `steps` at the start of `words` begin.
    fn end(steps: &[Step], words: &[String]) -> Option<usize> {
        let Some((step, rest)) = steps.split_first() else {
            return Some(0);
        };
        match step {
            Step::Gap => words
                .iter()
                .take_while(|word| *word != ".")
                .count()
                .checked_add(1)
                .and_then(|last| {
                    (0..last)
                        .find_map(|skip| Self::end(rest, words.get(skip..)?).map(|end| skip + end))
                }),
            Step::Not(none) => (!words.first().is_some_and(|word| none.contains(word)))
                .then(|| Self::end(rest, words))
                .flatten(),
            Step::Any => match words.split_first() {
                Some((word, after)) if word != "." && word != "," => {
                    Self::end(rest, after).map(|end| end + 1)
                }
                _ => None,
            },
            Step::Word(any) => match words.split_first() {
                Some((word, after)) if any.contains(word) => {
                    Self::end(rest, after).map(|end| end + 1)
                }
                _ => None,
            },
        }
    }

    /// How often the words have the cue.
    pub(super) fn count(&self, words: &[String]) -> usize {
        let mut from = 0;
        let mut count = 0;
        while let Some(rest) = words.get(from..).filter(|rest| !rest.is_empty()) {
            match Self::end(&self.0, rest) {
                Some(end) if end > 0 => {
                    count += 1;
                    from += end;
                }
                _ => from += 1,
            }
        }
        count
    }
}

/// What a line of the table asks of the rules.
#[derive(Debug, Clone, PartialEq, Eq)]
enum Rule {
    /// A key or a word.
    Name(String),
    /// A value of a key.
    Valued(String, String),
    /// A key right below another.
    Below(String, String),
}

/// A line of the table.
#[derive(Debug)]
struct Row {
    cause: String,
    written: String,
    cue: Cue,
    each: bool,
    rules: Vec<Rule>,
}

impl Row {
    fn of(line: &str) -> Option<Row> {
        let mut parts = line.split('|').map(str::trim);
        let (cause, words, rules) = (parts.next()?, parts.next()?, parts.next()?);
        let each = words.strip_prefix("each: ");
        let written = each.unwrap_or(words);
        let rules: Vec<Rule> = rules
            .split_whitespace()
            .map(|rule| {
                if let Some((key, value)) = rule.split_once('=') {
                    Rule::Valued(key.to_owned(), value.to_owned())
                } else if let Some((key, below)) = rule.split_once('>') {
                    Rule::Below(key.to_owned(), below.to_owned())
                } else {
                    Rule::Name(rule.replace('+', " "))
                }
            })
            .collect();
        (parts.next().is_none() && !rules.is_empty() && !written.is_empty()).then(|| Row {
            cause: cause.to_owned(),
            written: written.to_owned(),
            cue: Cue::of(written),
            each: each.is_some(),
            rules,
        })
    }

    /// How many places of the rules answer the words.
    fn answers(&self, facts: &Facts<'_>) -> usize {
        self.rules
            .iter()
            .map(|rule| match rule {
                Rule::Name(name) => facts.count(name),
                Rule::Valued(key, value) => facts.valued(key, value),
                Rule::Below(key, below) => facts.below(key, below),
            })
            .sum()
    }
}

const TABLE: &str = include_str!("words.txt");

fn lines() -> impl Iterator<Item = &'static str> {
    TABLE
        .lines()
        .filter(|line| !line.is_empty() && !line.starts_with('#'))
}

static ROWS: LazyLock<Vec<Row>> = LazyLock::new(|| lines().filter_map(Row::of).collect());

/// The words of the text no rule of the face answers.
pub(super) fn check(text: &Text, facts: &Facts<'_>) -> Vec<String> {
    let mut found = Vec::new();
    for row in ROWS.iter() {
        if text.lacks(&row.written) {
            continue;
        }
        let said = row.cue.count(&text.words);
        if said == 0 {
            continue;
        }
        let answers = row.answers(facts);
        if answers == 0 || (row.each && answers < said) {
            found.push(format!(
                "the text says `{}` {said} time(s), the rules {answers} ({})",
                row.written, row.cause
            ));
        }
    }
    found
}

#[cfg(test)]
pub(super) mod tests {
    //! Goal: every line of the table is read, its words are found in a text that says them, and its rules answer them.
    use serde_json::{Value, json};

    use super::*;
    use crate::support::PrintedFace;

    /// A text that says the words of the row, each time.
    fn saying(row: &Row, times: usize) -> Text {
        let once: Vec<String> = row
            .cue
            .0
            .iter()
            .map(|step| match step {
                Step::Word(any) => any.first().cloned().unwrap_or_default(),
                Step::Any => "thing".to_owned(),
                Step::Gap => "and so on".to_owned(),
                Step::Not(_) => String::new(),
            })
            .collect();
        Text::of(&PrintedFace {
            name: "Test Face".to_owned(),
            oracle_text: vec![once.join(" ").replace('~', "Test Face"); times].join(".\n"),
            ..PrintedFace::default()
        })
    }

    /// Rules with only what the rule names.
    fn answering(rule: &Rule) -> Value {
        match rule {
            Rule::Name(name) => json!([name]),
            Rule::Below(key, below) => json!([{ key: below }]),
            Rule::Valued(key, value) => {
                let value = serde_json::from_str(value).unwrap_or_else(|_| json!(value));
                json!([{ key: value }])
            }
        }
    }

    #[test]
    fn every_line_of_the_table_is_a_row() {
        let unread: Vec<_> = lines().filter(|line| Row::of(line).is_none()).collect();
        assert!(unread.is_empty(), "{unread:#?}");
        assert!(ROWS.len() > 100);
    }

    #[test]
    fn words_without_their_rules_are_found_and_each_answer_is_enough() {
        for row in ROWS.iter() {
            let text = saying(row, 1);
            let silent = json!(["Nothing"]);
            let reported = |rules: &Value| {
                check(&text, &Facts::of(rules))
                    .iter()
                    .any(|found| found.contains(&format!("`{}`", row.written)))
            };
            assert!(reported(&silent), "{row:?}");
            for rule in &row.rules {
                assert!(
                    !reported(&answering(rule)),
                    "{rule:?} answers {}",
                    row.written
                );
            }
        }
    }

    #[test]
    fn a_word_that_must_not_follow_leaves_the_longer_words_to_a_row_of_their_own() {
        let cue = Cue::of("power greater than !or/half");
        for (text, times) in [
            ("power greater than 3", 1),
            ("power greater than", 1),
            ("power greater than or equal to 3", 0),
            ("power greater than half", 0),
            (
                "power greater than 3 or power greater than or equal to 4",
                1,
            ),
        ] {
            let words: Vec<String> = text.split(' ').map(str::to_owned).collect();
            assert_eq!(cue.count(&words), times, "{text}");
        }
    }

    #[test]
    fn a_row_for_each_time_counts_its_answers() {
        for row in ROWS.iter().filter(|row| row.each) {
            let rules = answering(&row.rules[0]);
            let found = check(&saying(row, 2), &Facts::of(&rules));
            assert!(
                found
                    .iter()
                    .any(|found| found
                        .contains(&format!("`{}` 2 time(s), the rules 1", row.written))),
                "{}: {found:?}",
                row.written
            );
        }
    }
}
