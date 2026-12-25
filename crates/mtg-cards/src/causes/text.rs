//! The Oracle text of a face as words, for the checks that hold it against the rules.

use std::collections::HashSet;

use crate::support::PrintedFace;

/// The text of a face.
#[derive(Debug)]
pub(super) struct Text {
    /// The words without reminder text, lowercase, the face's own name as `~`; `.` ends a sentence, `,` is a comma.
    pub(super) words: Vec<String>,
    /// The same words as they are written.
    pub(super) written: Vec<String>,
    /// Where a `.` of `words` is a colon.
    pub(super) colons: Vec<usize>,
    /// Every word with the reminder text, the type line and the name, lowercase.
    pub(super) all: HashSet<String>,
    /// The most times one symbol stands in a row.
    pub(super) run: i64,
    /// How many modes the text lists.
    pub(super) modes: i64,
    /// The name of the face.
    pub(super) name: String,
    /// The type line.
    pub(super) type_line: String,
}

/// The text without what stands in parentheses.
fn without_reminders(text: &str) -> String {
    let mut depth = 0usize;
    text.chars()
        .filter(|c| {
            match c {
                '(' => depth += 1,
                ')' => {
                    depth = depth.saturating_sub(1);
                    return false;
                }
                _ => {}
            }
            depth == 0
        })
        .collect()
}

/// A line without the ability word or the name in front of its rules ("Landfall — ", "• Khans — ").
fn without_heading(line: &str) -> &str {
    match line.split_once(" \u{2014} ") {
        Some((heading, rules))
            if !heading.contains('{') && heading.split_whitespace().count() < 9 =>
        {
            rules
        }
        _ => line,
    }
}

/// The most times one mana symbol, or another one, stands in a row (`{E}{E}`).
fn longest_run(text: &str) -> i64 {
    let mut best = 0;
    let (mut last, mut run) = ("", 0);
    for part in text.split_inclusive('}') {
        let symbol = part.get(part.find('{').unwrap_or(0)..).unwrap_or("");
        run = if part.starts_with('{') && symbol == last {
            run + 1
        } else {
            1
        };
        last = symbol;
        best = best.max(run);
    }
    best
}

/// The words and the marks between them.
fn split(text: &str) -> (Vec<String>, Vec<usize>) {
    let mut words = Vec::new();
    let mut colons = Vec::new();
    let mut word = String::new();
    let mut symbol = false;
    for c in text.chars() {
        let c = match c {
            '\u{2019}' => '\'',
            '\u{2212}' => '-',
            other => other,
        };
        if symbol || c.is_alphanumeric() || "'-+/~{}*".contains(c) {
            symbol = c == '{' || (symbol && c != '}');
            word.push(c);
            continue;
        }
        if !word.is_empty() {
            words.push(std::mem::take(&mut word));
        }
        if c == ':' {
            colons.push(words.len());
        }
        match c {
            '.' | '\n' | ';' | ':' | '\u{2022}' => words.push(".".to_owned()),
            ',' => words.push(",".to_owned()),
            _ => {}
        }
    }
    if !word.is_empty() {
        words.push(word);
    }
    (words, colons)
}

/// The text with the name of its card, whole or up to the comma, as `~`.
fn unnamed(text: &str, name: &str) -> String {
    let text = text.replace(name, "~");
    match name.split_once(',') {
        Some((short, _)) => text.replace(short, "~"),
        None => text,
    }
}

impl Text {
    /// The text of a printed face.
    pub(super) fn of(shown: &PrintedFace) -> Self {
        let plain = without_reminders(&shown.oracle_text);
        let lines: Vec<&str> = plain.lines().map(without_heading).collect();
        let (written, colons) = split(&unnamed(&lines.join("\n"), &shown.name));
        let words = written.iter().map(|word| word.to_lowercase()).collect();
        let mut all: HashSet<String> = HashSet::with_capacity(128);
        let size = [&shown.power, &shown.toughness].into_iter().flatten();
        for part in [&shown.oracle_text, &shown.name, &shown.type_line]
            .into_iter()
            .chain(size)
        {
            for word in split(part).0 {
                let word = word.to_lowercase();
                all.extend(word.split(['-', '/']).map(str::to_owned));
                all.insert(word);
            }
        }
        Text {
            words,
            written,
            colons,
            all,
            modes: i64::try_from(
                shown
                    .oracle_text
                    .lines()
                    .filter(|line| line.starts_with(['\u{2022}', '+']))
                    .count(),
            )
            .unwrap_or(0),
            run: longest_run(&shown.oracle_text),
            name: shown.name.clone(),
            type_line: shown.type_line.clone(),
        }
    }

    /// Whether the text, reminder text and type line included, has the word.
    pub(super) fn has(&self, word: &str) -> bool {
        self.all.contains(word)
    }

    /// Whether the text has the words, as `words::Cue` reads them.
    pub(super) fn says(&self, cue: &str) -> bool {
        self.times(cue) > 0
    }

    /// How often the text has the words.
    pub(super) fn times(&self, cue: &str) -> usize {
        if self.lacks(cue) {
            return 0;
        }
        super::words::Cue::of(cue).count(&self.words)
    }

    /// Whether a word of the cue is nowhere on the face: far cheaper than a search, and true of nearly every cue.
    pub(super) fn lacks(&self, cue: &str) -> bool {
        cue.split_whitespace().any(|word| {
            !matches!(word, "_" | "*" | "." | ",")
                && !word.starts_with('!')
                && !word.contains('~')
                && !word.split('/').any(|word| self.has(word))
        })
    }

    /// How many sentences start with the word and go on with the words right after a comma.
    pub(super) fn openings(&self, start: &str, after_comma: &str) -> usize {
        if self.lacks(start) || self.lacks(after_comma) {
            return 0;
        }
        let cue = super::words::Cue::of(&format!(", {after_comma}"));
        self.words
            .split(|word| word == ".")
            .filter(|sentence| {
                sentence.first().is_some_and(|word| word == start) && cue.count(sentence) > 0
            })
            .count()
    }
}
