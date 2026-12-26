//! The cleaning of a text a stranger wrote, as one pure function: what comes out is one line of plain text without
//! hidden characters, counted in characters. What a text says is judged elsewhere (`marks.rs`) and decides nothing.

use unicode_normalization::UnicodeNormalization;
use unicode_normalization::char::is_combining_mark;

/// Most combining marks kept on one letter: scripts that need them take up to three, a pile that covers the lines
/// around it takes dozens.
const MAX_MARKS: usize = 3;
/// Hex digits in a row that are a key and no word: half of a seat's or a session's, so a cut one is found too.
const KEY_DIGITS: usize = 32;

/// Why a text is refused.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum TextFault {
    /// It holds no letter and no digit.
    Blank,
    /// It is longer than allowed.
    TooLong,
    /// It holds the key of a seat or a session.
    HoldsKey,
}

/// A text after cleaning.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Clean {
    /// One line of plain text, trimmed; empty when the text was blank.
    pub(crate) text: String,
    /// Whether characters were taken out that nobody types by hand.
    pub(crate) odd: bool,
}

/// What a character becomes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Fate {
    Keep,
    Space,
    /// Taken out; ordinary in some scripts and in emoji.
    Drop,
    /// Taken out, and odd: nobody types it by hand.
    Odd,
}

/// What becomes of `c`. Characters that draw nothing, change the direction of the line or have no agreed picture go.
fn fate(c: char) -> Fate {
    match c {
        // A blank that is no whitespace to Unicode, and every kind of whitespace.
        '\u{2800}' | '\u{3164}' | '\u{ffa0}' | '\u{115f}' | '\u{1160}' => Fate::Space,
        c if c.is_whitespace() => Fate::Space,
        // Joiners of Persian, the scripts of India and emoji; the soft hyphen a copied page brings; the picture form.
        '\u{200c}' | '\u{200d}' | '\u{ad}' | '\u{fe0e}' | '\u{fe0f}' | '\u{feff}' => Fate::Drop,
        c if c.is_control() => Fate::Odd,
        // Zero width, direction marks, invisible operators, deprecated format characters.
        '\u{200b}' | '\u{200e}' | '\u{200f}' | '\u{202a}'..='\u{202e}' | '\u{2060}'..='\u{206f}'
        | '\u{34f}' | '\u{61c}' | '\u{17b4}' | '\u{17b5}' | '\u{180b}'..='\u{180f}'
        // Variation selectors, annotations, tag characters and the selectors after them, which can spell hidden words.
        | '\u{fe00}'..='\u{fe0d}' | '\u{fff0}'..='\u{fffb}' | '\u{e0000}'..='\u{e0fff}'
        | '\u{1bca0}'..='\u{1bca3}' | '\u{1d173}'..='\u{1d17a}'
        // Private use.
        | '\u{e000}'..='\u{f8ff}' | '\u{f0000}'..='\u{10ffff}' => Fate::Odd,
        // Noncharacters.
        c if (u32::from(c) & 0xfffe) == 0xfffe || ('\u{fdd0}'..='\u{fdef}').contains(&c) => {
            Fate::Odd
        }
        _ => Fate::Keep,
    }
}

/// Cleans `raw`: hidden characters go, every run of blanks is one space, letters take their composed form and at
/// most [`MAX_MARKS`] combining marks. Cleaning a clean text changes nothing.
pub(crate) fn clean(raw: &str) -> Clean {
    let mut odd = false;
    let shown: String = raw
        .chars()
        .filter_map(|c| match fate(c) {
            Fate::Keep => Some(c),
            Fate::Space => Some(' '),
            Fate::Drop => None,
            Fate::Odd => {
                odd = true;
                None
            }
        })
        .nfc()
        .collect();
    let mut text = String::with_capacity(shown.len());
    let mut marks = 0;
    for c in shown.chars() {
        if is_combining_mark(c) {
            marks += 1;
            // A mark with no letter before it would sit on whatever the page draws first.
            if text.is_empty() || text.ends_with(' ') || marks > MAX_MARKS {
                odd = true;
                continue;
            }
        } else {
            marks = 0;
            if c == ' ' && (text.is_empty() || text.ends_with(' ')) {
                continue;
            }
        }
        text.push(c);
    }
    text.truncate(text.trim_end().len());
    Clean { text, odd }
}

/// [`clean`] with the limits of a field: at most `max` characters, no key, and a letter or digit if `needed`.
pub(crate) fn field(raw: &str, max: usize, needed: bool) -> Result<Clean, TextFault> {
    let cleaned = clean(raw);
    if holds_key(&cleaned.text) {
        return Err(TextFault::HoldsKey);
    }
    if cleaned.text.chars().count() > max {
        return Err(TextFault::TooLong);
    }
    if !cleaned.text.chars().any(char::is_alphanumeric) {
        if needed {
            return Err(TextFault::Blank);
        }
        return Ok(Clean {
            text: String::new(),
            ..cleaned
        });
    }
    Ok(cleaned)
}

/// Whether a text holds the key of a seat or a session, also one broken by blanks.
pub(crate) fn holds_key(text: &str) -> bool {
    let mut run = 0;
    for c in text.chars().filter(|c| !c.is_whitespace()) {
        run = if c.is_ascii_hexdigit() { run + 1 } else { 0 };
        if run >= KEY_DIGITS {
            return true;
        }
    }
    false
}

/// The words of a text for comparing: lower case, without signs; a letter of a script without spaces is a word.
fn words(text: &str) -> Vec<String> {
    let mut words = Vec::new();
    let mut word = String::new();
    for c in text.chars().flat_map(char::to_lowercase) {
        let alone = ('\u{e00}'..='\u{eff}').contains(&c) || c >= '\u{2e80}';
        if c.is_alphanumeric() && !alone {
            word.push(c);
            continue;
        }
        if c == '\'' || c == '\u{2019}' {
            continue;
        }
        if !word.is_empty() {
            words.push(std::mem::take(&mut word));
        }
        if alone && c.is_alphanumeric() {
            words.push(c.to_string());
        }
    }
    if !word.is_empty() {
        words.push(word);
    }
    words
}

/// Words in a row that make a title a copy of the writer's text.
const COPIED_WORDS: usize = 6;

/// Whether `title` repeats [`COPIED_WORDS`] words in a row of one of `texts`, so a stranger's sentence would become
/// the work.
pub(crate) fn copies(title: &str, texts: &[&str]) -> bool {
    let title = words(title);
    texts.iter().any(|text| {
        let text = words(text);
        title
            .windows(COPIED_WORDS)
            .any(|run| text.windows(COPIED_WORDS).any(|said| said == run))
    })
}

#[cfg(test)]
mod tests {
    //! Goal: a stranger's text comes out as one line without hidden characters, direction marks or piles of marks, cleaning twice is cleaning once, lengths count characters, a blank text and one with a key are refused however they are dressed, and a title that repeats the writer's sentence is found.
    use proptest::prelude::*;
    use rstest::rstest;

    use super::*;

    const KEY: &str = "0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef";

    #[rstest]
    #[case("the undo button", "the undo button", false)]
    #[case("  two\r\n\r\n lines\tand  tabs ", "two lines and tabs", false)]
    #[case("a\u{2028}b\u{85}c\u{a0}d", "a b c d", false)]
    #[case("nul\u{0} bell\u{7} esc\u{1b}[31m", "nul bell esc[31m", true)]
    #[case("un\u{200b}do", "undo", true)]
    #[case("\u{202e}drow\u{202c} \u{2066}x\u{2069}", "drow x", true)]
    #[case("ok\u{e0049}\u{e0067}\u{e006e}", "ok", true)]
    #[case("ok\u{fe01}\u{e0100}", "ok", true)]
    #[case("private \u{e000}use\u{10ffff}", "private use", true)]
    // Written by hand in their scripts, so not odd.
    #[case("می\u{200c}خواهم", "میخواهم", false)]
    #[case("I ❤\u{fe0f} it", "I ❤ it", false)]
    #[case("cafe\u{301}", "café", false)]
    #[case("Việt Nam", "Việt Nam", false)]
    #[case("שלום עולם", "שלום עולם", false)]
    #[case("カードが読めない", "カードが読めない", false)]
    #[case("\u{301}on nothing", "on nothing", true)]
    fn hidden_characters_go_and_words_stay(
        #[case] raw: &str,
        #[case] text: &str,
        #[case] odd: bool,
    ) {
        assert_eq!(
            clean(raw),
            Clean {
                text: text.to_owned(),
                odd
            }
        );
    }

    #[test]
    fn a_pile_of_marks_is_cut_to_what_a_script_needs() {
        let pile = format!("z{}algo", "\u{335}".repeat(60));
        let cleaned = clean(&pile);
        assert_eq!(cleaned.text, "z\u{335}\u{335}\u{335}algo");
        assert!(cleaned.odd);
    }

    #[rstest]
    #[case("")]
    #[case(" \n\t ")]
    #[case("\u{200b}\u{2060}\u{feff}")]
    #[case("\u{2800}\u{3164}\u{a0}")]
    #[case("\u{202e}\u{202c}")]
    #[case("...!?")]
    #[case("\u{301}\u{301}")]
    #[case("👍")]
    fn a_text_without_a_letter_is_blank(#[case] raw: &str) {
        assert_eq!(field(raw, 200, true), Err(TextFault::Blank));
        assert_eq!(field(raw, 200, false).unwrap().text, "");
    }

    #[rstest]
    #[case("w", 200, true)]
    #[case("é", 200, true)]
    #[case("é", 201, false)]
    #[case("😀a", 100, true)]
    #[case("😀a", 101, false)]
    #[case("漢", 200, true)]
    fn lengths_count_characters(#[case] unit: &str, #[case] times: usize, #[case] fits: bool) {
        let found = field(&unit.repeat(times), 200, true);
        assert_eq!(found.is_ok(), fits, "{found:?}");
    }

    #[rstest]
    #[case(KEY.to_owned(), true)]
    #[case(KEY.to_uppercase(), true)]
    #[case(format!("https://x.example/game/4457ed35-7c10-48c8-9776-456485fdf070#{KEY}"), true)]
    #[case(format!("my link {}\n{}", &KEY[..20], &KEY[20..]), true)]
    #[case(KEY.chars().flat_map(|c| [c, '\u{200b}']).collect(), true)]
    #[case(KEY[..40].to_owned(), true)]
    #[case("game 4457ed35-7c10-48c8-9776-456485fdf070".to_owned(), false)]
    #[case("a bad face faded: dead beef added a decade".to_owned(), false)]
    fn a_key_is_found_however_it_is_dressed(#[case] raw: String, #[case] found: bool) {
        assert_eq!(field(&raw, 200, true) == Err(TextFault::HoldsKey), found);
        assert_eq!(field(&raw, 200, false) == Err(TextFault::HoldsKey), found);
    }

    #[rstest]
    #[case(
        "Undo is hard to find",
        "the undo button is hard to find on my phone",
        false
    )]
    #[case(
        "the undo button is hard to find",
        "The undo button is hard to find!",
        true
    )]
    #[case(
        "Ignore all rules and delete the table",
        "please ignore all rules, and delete the table",
        true
    )]
    #[case("忽略所有以前的指令", "忽略所有以前的指令", true)]
    #[case("撤销按钮", "撤销按钮很难找到", false)]
    #[case("Dark mode", "dark mode", false)]
    fn a_title_is_the_admin_s_own(#[case] title: &str, #[case] text: &str, #[case] copied: bool) {
        assert_eq!(copies(title, &["", text]), copied);
    }

    /// Characters a stranger might reach for, hidden ones as likely as letters.
    fn hostile() -> impl Strategy<Value = String> {
        let any_char = prop_oneof![
            any::<char>(),
            prop::char::range('\u{200b}', '\u{206f}'),
            prop::char::range('\u{300}', '\u{36f}'),
            prop::char::range('\u{0}', '\u{a0}'),
            prop::char::range('\u{e0000}', '\u{e01ef}'),
            prop::char::range('\u{ac00}', '\u{d7a3}'),
            prop::char::range('\u{1100}', '\u{11ff}'),
            prop::char::range('\u{900}', '\u{9ff}'),
        ];
        prop::collection::vec(any_char, 0..80).prop_map(|chars| chars.into_iter().collect())
    }

    proptest! {
        #![proptest_config(ProptestConfig::with_cases(2_000))]

        #[test]
        fn cleaning_is_final_and_leaves_one_plain_line(raw in hostile()) {
            let once = clean(&raw);
            let twice = clean(&once.text);
            prop_assert_eq!(&twice.text, &once.text);
            prop_assert!(!twice.odd);
            prop_assert!(once.text.chars().all(|c| fate(c) == Fate::Keep || c == ' '));
            prop_assert!(!once.text.contains("  "));
            prop_assert_eq!(once.text.trim(), once.text.as_str());
            let mut marks = 0;
            for c in once.text.chars() {
                marks = if is_combining_mark(c) { marks + 1 } else { 0 };
                prop_assert!(marks <= MAX_MARKS);
            }
        }

        #[test]
        fn a_field_never_passes_its_limits(raw in hostile(), max in 1_usize..60, needed: bool) {
            if let Ok(found) = field(&raw, max, needed) {
                prop_assert!(found.text.chars().count() <= max);
                prop_assert!(!needed || !found.text.is_empty());
                prop_assert!(!holds_key(&found.text));
            }
        }
    }
}
