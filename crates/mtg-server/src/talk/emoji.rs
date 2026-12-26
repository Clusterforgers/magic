//! Whether a reaction is one emoji (`docs/chat.md`): the server passes any emoji and nothing else, so no words travel as
//! a reaction and a client may draw it large.

/// The most characters one emoji has: a family of four with its joiners has seven, with skin tones eleven.
const MAX_EMOJI_CHARS: usize = 11;

/// Whether `text` is exactly one emoji: a picture with its variation or skin tone, several joined to one, or a flag.
pub(super) fn is_one_emoji(text: &str) -> bool {
    let chars: Vec<char> = text.chars().take(MAX_EMOJI_CHARS + 1).collect();
    if chars.len() > MAX_EMOJI_CHARS {
        return false;
    }
    if let [first, second] = chars.as_slice()
        && is_flag_letter(*first)
    {
        return is_flag_letter(*second);
    }
    chars.split(|c| *c == '\u{200D}').all(|part| {
        part.split_first().is_some_and(|(picture, marks)| {
            is_picture(*picture) && marks.len() <= 2 && marks.iter().all(|c| is_mark(*c))
        })
    })
}

/// One of the letters two of which make a flag.
fn is_flag_letter(c: char) -> bool {
    matches!(c, '\u{1F1E6}'..='\u{1F1FF}')
}

/// What may follow a picture: the sign that it is drawn in colour, or a skin tone.
fn is_mark(c: char) -> bool {
    matches!(c, '\u{FE0F}' | '\u{1F3FB}'..='\u{1F3FF}')
}

/// A character of the blocks that hold pictures.
fn is_picture(c: char) -> bool {
    matches!(
        c,
        '\u{203C}'
            | '\u{2049}'
            | '\u{2122}'
            | '\u{2139}'
            | '\u{2194}'..='\u{21AA}'
            | '\u{231A}'..='\u{23FF}'
            | '\u{25AA}'..='\u{27BF}'
            | '\u{2934}'..='\u{2935}'
            | '\u{2B05}'..='\u{2B55}'
            | '\u{1F004}'
            | '\u{1F0CF}'
            | '\u{1F170}'..='\u{1F19A}'
            | '\u{1F201}'..='\u{1F251}'
            | '\u{1F300}'..='\u{1F3FA}'
            | '\u{1F400}'..='\u{1FAFF}'
    )
}

#[cfg(test)]
mod tests {
    //! Goal: every emoji the web client offers is taken, and no letters, no two emoji and no pile of marks are.
    use super::*;
    use rstest::rstest;

    #[rstest]
    #[case("😂", true)]
    #[case("❤️", true)]
    #[case("👍🏽", true)]
    #[case("👨‍👩‍👧‍👦", true)]
    #[case("🏳️‍🌈", true)]
    #[case("🇩🇪", true)]
    #[case("", false)]
    #[case("a", false)]
    #[case("1", false)]
    #[case("{W}", false)]
    #[case("😂😂", false)]
    #[case("😂 ", false)]
    #[case("🇩", false)]
    #[case("🇩a", false)]
    #[case("\u{200D}", false)]
    #[case("😂\u{200D}", false)]
    #[case("\u{FE0F}", false)]
    #[case("😂\u{FE0F}\u{FE0F}\u{FE0F}", false)]
    #[case("👨‍👩‍👧‍👦‍👨‍👩‍👧‍👦", false)]
    #[case("\u{202E}😂", false)]
    fn only_one_emoji_is_one(#[case] text: &str, #[case] expected: bool) {
        assert_eq!(is_one_emoji(text), expected);
    }

    #[test]
    fn every_emoji_of_the_web_client_is_taken() {
        let data = include_str!("../../../../web/src/features/chat/emojiData.ts");
        let offered: Vec<&str> = data
            .lines()
            .map(|line| line.trim_start_matches([' ', '`']))
            .filter_map(|line| line.split_once(' ').map(|(first, _)| first))
            .filter(|first| !first.is_ascii())
            .collect();
        assert!(offered.len() > 300, "the list was read");
        for emoji in offered {
            assert!(is_one_emoji(emoji), "{emoji} {:?}", emoji.escape_unicode());
        }
    }
}
