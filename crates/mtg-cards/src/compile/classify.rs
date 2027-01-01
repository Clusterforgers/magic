//! Stage 3: the shape of a clause, which decides how the compiler reads it.

use crate::seek::Seek as _;
use serde::{Deserialize, Serialize};

use super::keywords;

/// The shape of a clause of oracle text.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
pub enum ClauseKind {
    /// A keyword with its parameter.
    Keyword,
    /// The text of an instant or sorcery.
    Spell,
    /// "When", "whenever" or "at ...", and a saga chapter.
    Triggered,
    /// A cost, then a colon outside quotes, then an effect.
    Activated,
    /// A planeswalker's loyalty ability: `+N`, `−N`, `0` or `−X`, then a colon.
    Loyalty,
    /// A choice of modes: "Choose one —" and its bullets, or a Spree list.
    Modal,
    /// Anything else on a permanent: a static ability, a replacement effect, a level block.
    Static,
}

/// Costs start with a mana or tap symbol or with one of these words.
const COST_WORDS: [&str; 17] = [
    "Tap",
    "Untap",
    "Sacrifice",
    "Discard",
    "Pay",
    "Exile",
    "Remove",
    "Put",
    "Return",
    "Reveal",
    "Mill",
    "Exert",
    "Collect evidence",
    "Forage",
    "Behold",
    "Blight",
    "Waterbend",
];

/// Lines of a spell that are rules about the spell itself rather than what it does.
const SPELL_RULES: [&str; 10] = [
    "This spell ",
    "~ costs ",
    "~ can't be countered",
    "As an additional cost",
    "Cast this spell only ",
    "Spend only ",
    "X can't be greater than ",
    "If ~ would be put into a graveyard from anywhere, ",
    "As long as ~ is on the stack, ",
    // A rule of deck building stands on a card of any type.
    "A deck can have any number of cards named ",
];

/// Whether a line of a spell is a rule about the spell itself: one of `SPELL_RULES`, or the cast "If you control a commander, you
/// may cast this spell without paying its mana cost." ("If this spell is the first spell you've cast this game, you may
/// cast it ..."), or an alternative cost "..., you may pay 4 life rather than pay
/// this spell's mana cost.", or a cost change in some turns ("During turns other than yours, this spell costs {3} more to
/// cast."), or a permission to cast it as though it had flash ("You may cast this spell as though it had flash if ...",
/// "If there are two or more ..., you may cast this spell as though it had flash."), or a condition under
/// which the spell can't be countered ("If you controlled a Dragon as you cast this spell, this spell can't be countered."),
/// or its cast from a graveyard for another cost under a condition ("As long as you control a Giant, you may cast this card
/// from your graveyard by paying {U} rather than paying its mana cost.").
fn is_spell_rule(body: &str) -> bool {
    SPELL_RULES.iter().any(|rule| body.starts_with(rule))
        || (body.starts_with("If ")
            && body.contains(", you may cast this spell without paying its mana cost"))
        || body.contains(" rather than pay this spell's mana cost")
        || (body.starts_with("If this spell is ")
            && body.contains(", you may cast it without paying its mana cost"))
        || body.starts_with("You may reveal this card from your opening hand.")
        || (body.starts_with("During ") && body.contains(", this spell costs "))
        || (body.starts_with("You may cast ") && body.contains(" as though it had flash"))
        || (body.starts_with("If ")
            && body.contains(", you may cast this spell as though it had flash"))
        || r302c_conditional_rule(body)
        || (body.starts_with("As long as ")
            && (body.contains(", you may cast this card from your graveyard by paying ")
                || body.contains(", you may cast ~ from your graveyard by paying ")))
        // The card's own permission to be cast from its graveyard (Eelectrocute).
        || body.starts_with("You may cast this card from your graveyard as long as ")
        || body.starts_with("You may cast ~ from your graveyard as long as ")
        || body == "You may cast this card from your graveyard."
        // A spell's own color, which works in every zone (CR 604.3): "Awaken the Maelstrom is all colors."
        || matches!(body, "~ is all colors." | "~ is colorless.")
        // Its own flash while something holds ("Take for a Ride has flash as long as you've committed a crime this turn.").
        || body.starts_with("~ has flash as long as ")
        || (body.starts_with("If ") && body.contains(", this spell costs "))
        // An X the spell defines from an opponent's graveyard as it is cast (CR 107.3c): Spoils of War.
        || (body.starts_with("X is the number of ") && body.ends_with(" in an opponent's graveyard as you cast this spell."))
}

/// Whether a line is a rule about the spell under a condition: "If you revealed a Dragon card ..., this spell can't be
/// countered.", "If this spell was kicked, it has split second."
fn r302c_conditional_rule(body: &str) -> bool {
    body.starts_with("If ")
        && (body.ends_with(", this spell can't be countered.")
            || body.ends_with(", this spell can't be countered and the damage can't be prevented.")
            || body.ends_with(", it has split second."))
}

const CHAPTERS: [&str; 10] = ["I", "II", "III", "IV", "V", "VI", "VII", "VIII", "IX", "X"];

/// The kind of a clause's normalized text; `spell` is true on an instant or sorcery face.
///
/// A clause may run over several lines (modes, a level block, a station block); its first line decides.
pub fn classify(text: &str, spell: bool) -> ClauseKind {
    if text.starts_with("LEVEL ")
        || super::clauses::is_station_block(text)
        || super::clauses::is_class_block(text)
        || super::clauses::word_block(text).is_some()
    {
        return ClauseKind::Static;
    }
    let head = text.lines().next().unwrap_or_default();
    // "Max speed — A" grants A to its object while you have max speed (CR 702.179): a static ability.
    if head.starts_with("Max speed \u{2014} ") {
        return ClauseKind::Static;
    }
    let head = text.lines().next().unwrap_or_default();
    // A cost change of the equip or cycling abilities a player activates opens with the keyword's name but is a rule.
    if ((head.starts_with("Equip ")
        || head.starts_with("Cycling ")
        || head.starts_with("Ninjutsu "))
        && head.contains(" abilities you activate "))
        || head.starts_with("Equip costs you pay ")
        || head.starts_with("Dash costs you pay ")
        || head.starts_with("Blitz costs you pay ")
        || head.starts_with("Flashback costs you pay ")
        || head.starts_with("Flashback costs your opponents pay ")
        || head.starts_with("Buyback costs cost ")
    {
        return ClauseKind::Static;
    }
    // An ability word that opens with a keyword's name ("Protection Fighting Style — When ~ enters, ...") names a
    // triggered or activated ability, not the keyword.
    let r301_worded = ability_word_len(head)
        .and_then(|at| head.get(at..))
        .is_some_and(|body| is_triggered(body) || is_activated(body));
    if !text.contains('\n') && !r301_worded && keywords::is_keyword_line(head) {
        return ClauseKind::Keyword;
    }
    // A Case's "To solve — <condition>" is a triggered ability at its controller's end step (CR 719.2).
    if is_chapter(head)
        || head.starts_with("To solve \u{2014} ")
        || super::read::is_visit_line(head)
    {
        return ClauseKind::Triggered;
    }
    // An Infinity Stone's "∞ — A" works while the stone is harnessed: A's own kind (the glyph is no ability word).
    let body = head.strip_prefix("\u{221e} \u{2014} ").unwrap_or_else(|| {
        head.get(ability_word_len(head).unwrap_or(0)..)
            .unwrap_or(head)
    });
    if is_loyalty(body) {
        ClauseKind::Loyalty
    } else if is_triggered(body) && !(spell && r6e_delayed(body)) {
        // A spell that sets up a delayed trigger ("When you next cast an instant spell this turn, copy it") is its effect.
        ClauseKind::Triggered
    } else if is_activated(body) {
        ClauseKind::Activated
    } else if (body.starts_with("Choose ")
        && (body.contains('\u{2014}')
            || body.ends_with(", you may choose both instead.")
            || body.ends_with(". You may choose the same mode more than once.")))
        || body == "Spree"
        || (body == "Tiered" && text.contains('\n'))
    {
        ClauseKind::Modal
    } else if spell && !is_spell_rule(body) {
        ClauseKind::Spell
    } else {
        ClauseKind::Static
    }
}

/// Whether a trigger line of a spell is a delayed trigger the spell sets up: "When you next cast ...", a trigger event
/// limited to this turn or this combat ("Whenever a creature blocks this turn, ...") or the next upkeep ("At the beginning of your next
/// upkeep, pay {2}{B}. If you don't, you lose the game.").
fn r6e_delayed(body: &str) -> bool {
    let event = body.cut_once(", ").map_or(body, |(event, _)| event);
    body.starts_with("When you next cast ")
        || body.starts_with("At the beginning of your next ")
        || body.starts_with("At the beginning of the next ")
        || event.ends_with(" this turn")
        || event.ends_with(" this combat")
}

/// Whether the characters can be those of an ability word: letters, a space, an apostrophe, a hyphen, "!", the card's
/// own name (`~`) and a digit after a hyphen ("Nitro-9").
fn w20b_ability_letters(word: &str) -> bool {
    let mut before = ' ';
    word.chars().all(|c| {
        let fits = c.is_alphabetic()
            || matches!(c, ' ' | '\'' | '\u{2019}' | '-' | '!' | '~')
            || (c.is_ascii_digit() && matches!(before, '-' | '0'..='9'));
        before = c;
        fits
    })
}

/// Whether the text is a flavour name that holds a comma or a question mark ("In You, All Things Are Possible", "Do
/// You Like Squirrels?"): up to six words that each begin with a capital letter or the card's name, so a clause
/// ("At the beginning of your end step, draw a card") is never taken for one.
fn t16a_flavour_name(word: &str) -> bool {
    word.split(' ').count() <= 6
        && word.split(' ').all(|part| {
            part.chars()
                .next()
                .is_some_and(|c| c.is_uppercase() || c == '~')
        })
        && word.chars().all(|c| {
            c.is_alphabetic() || matches!(c, ' ' | '\'' | '\u{2019}' | '-' | '!' | '~' | ',' | '?')
        })
        || r372_stopped_name(word)
}

/// Whether the text is a flavour name of capitalised words each ended by a stop ("I. AM. TALKING!").
fn r372_stopped_name(word: &str) -> bool {
    word.split(' ').count() <= 5
        && word.split(' ').all(|part| {
            part.chars().next().is_some_and(char::is_uppercase)
                && part.ends_with(['.', '!'])
                && part
                    .trim_end_matches(['.', '!'])
                    .chars()
                    .all(char::is_uppercase)
        })
}

/// Whether the text is a flavour name that opens with a number written with thousands commas ("10,000 Needles"): the
/// number, then words that each begin with a capital letter.
fn r286_numbered_name(word: &str) -> bool {
    let Some((number, rest)) = word.split_once(' ') else {
        return false;
    };
    number.starts_with(|c: char| c.is_ascii_digit())
        && number.chars().all(|c| c.is_ascii_digit() || c == ',')
        && !rest.is_empty()
        && rest
            .split(' ')
            .all(|part| part.chars().next().is_some_and(char::is_uppercase))
        && w20b_ability_letters(rest)
}

/// Whether the word is the ability word Descend with its number ("Descend 4", CR 207.2c).
fn r6e_descend(word: &str) -> bool {
    word.strip_prefix("Descend ")
        .is_some_and(|number| !number.is_empty() && number.chars().all(|c| c.is_ascii_digit()))
}

/// The byte length of an ability word and its dash ("Landfall — "), when the line starts with one. Any name of up to
/// forty characters is one, known or not ("Genomic Enhancement — "): it is flavor and the line reads without it.
pub(crate) fn ability_word_len(line: &str) -> Option<usize> {
    const DASH: &str = " \u{2014} ";
    let (at, _) = line.match_indices(DASH).next()?;
    let word = line.get(..at)?;
    let is_word = word
        .chars()
        .next()
        .is_some_and(|c| c.is_uppercase() || c == '~' || c.is_ascii_digit())
        && word.chars().count() <= 40
        && (w20b_ability_letters(word)
            || t16a_flavour_name(word)
            || r6e_descend(word)
            || r286_numbered_name(word))
        && !word.starts_with("Choose");
    let is_word = is_word || lc4_ellipsis_word(word);
    let end = at + DASH.len();
    (is_word && end < line.len()).then_some(end)
}

/// Whether the text is an ability word split by an ellipsis across two abilities ("Throw ..." and "... Catch").
fn lc4_ellipsis_word(word: &str) -> bool {
    let rest = word
        .strip_suffix(" ...")
        .or_else(|| word.strip_prefix("... "))
        .unwrap_or_default();
    rest.chars().next().is_some_and(char::is_uppercase)
        && rest.chars().count() <= 36
        && w20b_ability_letters(rest)
}

/// A saga chapter: roman numerals, then a dash.
fn is_chapter(line: &str) -> bool {
    chapter(line).is_some()
}

/// A saga chapter line "I, II — text" as its chapter numbers (ascending) and its text.
pub(crate) fn chapter(line: &str) -> Option<(Vec<u32>, &str)> {
    let (numbers, text) = line.cut_once(" \u{2014} ")?;
    let numbers: Vec<u32> = numbers
        .split(", ")
        .map(|number| {
            let at = CHAPTERS.iter().position(|numeral| *numeral == number)?;
            u32::try_from(at + 1).ok()
        })
        .collect::<Option<_>>()?;
    numbers
        .windows(2)
        .all(|pair| pair[0] < pair[1])
        .then_some((numbers, text))
}

/// The roman numeral of a chapter number.
pub(crate) fn numeral(number: u32) -> Option<&'static str> {
    let at = usize::try_from(number).ok()?.checked_sub(1)?;
    CHAPTERS.get(at).copied()
}

/// Whether the line starts a triggered ability.
fn is_triggered(body: &str) -> bool {
    body.starts_with("When ")
        || body.starts_with("Whenever ")
        || (body.starts_with("At ") && !body.starts_with("At least"))
}

/// `+N:`, `−N:`, `0:` or `−X:`.
fn is_loyalty(body: &str) -> bool {
    let Some((cost, _)) = body.split_once(':') else {
        return false;
    };
    match cost.strip_prefix(['+', '\u{2212}', '-', '\u{2013}']) {
        Some(amount) => {
            amount == "X" || (!amount.is_empty() && amount.chars().all(|c| c.is_ascii_digit()))
        }
        None => cost == "0",
    }
}

/// Whether the line has a cost, then a colon outside quotes.
fn is_activated(body: &str) -> bool {
    let line = body.lines().next().unwrap_or_default();
    colon_outside_quotes(line).is_some_and(|at| line.get(..at).is_some_and(looks_like_cost))
}

/// The byte offset of the first colon that is not inside quoted ability text.
fn colon_outside_quotes(line: &str) -> Option<usize> {
    let mut quoted = false;
    for (at, c) in line.char_indices() {
        match c {
            '"' | '\u{201c}' | '\u{201d}' => quoted = !quoted,
            ':' if !quoted => return Some(at),
            _ => {}
        }
    }
    None
}

/// Whether the text before a colon is a cost: it starts with a symbol or a cost word.
fn looks_like_cost(before_colon: &str) -> bool {
    let first = before_colon.split(',').next().unwrap_or_default().trim();
    first.starts_with('{')
        || COST_WORDS.iter().any(|word| {
            first
                .strip_prefix(word)
                .is_some_and(|rest| rest.is_empty() || rest.starts_with(' '))
        })
}

#[cfg(test)]
mod tests {
    //! Goal: every wording of a clause lands in the right kind, with quotes, ability words, modes and keyword lists in the tricky positions.
    use super::*;
    use ClauseKind::{Activated, Keyword, Loyalty, Modal, Spell, Static, Triggered};
    use rstest::rstest;

    #[rstest]
    #[case::flying("Flying", false, Keyword)]
    #[case::r302_uncounterable_under_a_condition(
        "If you controlled a Dragon as you cast this spell, this spell can't be countered.",
        true,
        Static
    )]
    #[case::r302_uncounterable_and_more(
        "If X is 5 or more, this spell can't be countered and the damage can't be prevented.",
        true,
        Static
    )]
    #[case::r302_a_condition_on_an_effect("If X is 5 or more, draw a card.", true, Spell)]
    #[case::next_cast_on_a_spell(
        "When you next cast an instant spell this turn, copy it.",
        true,
        Spell
    )]
    #[case::next_cast_on_a_permanent(
        "When you next cast an instant spell this turn, copy it.",
        false,
        Triggered
    )]
    #[case::list("Vigilance, deathtouch, haste", false, Keyword)]
    #[case::equip("Equip {1}", false, Keyword)]
    #[case::equip_cost_change(
        "Equip abilities you activate cost {1} less to activate.",
        false,
        Static
    )]
    #[case::equip_costs_you_pay("Equip costs you pay cost {1} less.", false, Static)]
    #[case::r301_dash_costs("Dash costs you pay cost {2} less.", false, Static)]
    #[case::r111_blitz_costs(
        "Blitz costs you pay cost {1} less for each time you've cast your commander from the command zone this game.",
        false,
        Static
    )]
    #[case::r408_flashback_costs("Flashback costs you pay cost {2} less.", false, Static)]
    #[case::r5506_buyback_costs("Buyback costs cost {2} less.", false, Static)]
    #[case::r5506_buyback_keyword("Buyback {3}", false, Keyword)]
    #[case::r408_flashback_costs_of_opponents(
        "Flashback costs your opponents pay cost {2} more.",
        false,
        Static
    )]
    #[case::r301_ninjutsu_costs(
        "Ninjutsu abilities you activate cost {1} less to activate.",
        false,
        Static
    )]
    #[case::cycling_cost_change(
        "Cycling abilities you activate cost {2} less to activate.",
        false,
        Static
    )]
    #[case::equip_with_a_colon_free_cost("Equip {1}", true, Keyword)]
    #[case::unread_keyword("Undying", false, Keyword)]
    #[case::level_up("Level up {1}{U}", false, Keyword)]
    #[case::cost_in_words("Ward\u{2014}Pay 3 life.", false, Keyword)]
    #[case::companion(
        "Companion \u{2014} Each nonland card in your starting deck has a different name.",
        false,
        Keyword
    )]
    #[case::choose_a_background("Choose a Background", false, Keyword)]
    #[case::keyword_as_a_subject("Flying creatures you control get +1/+1.", false, Static)]
    #[case::enchanted_creature("Enchanted creature gets +2/+2.", false, Static)]
    fn keyword_lines(#[case] text: &str, #[case] spell: bool, #[case] expected: ClauseKind) {
        assert_eq!(classify(text, spell), expected);
    }

    #[rstest]
    #[case::when("When ~ enters, draw a card.", Triggered)]
    #[case::whenever("Whenever you cast a spell, you may draw a card.", Triggered)]
    #[case::at("At the beginning of your upkeep, you win the game.", Triggered)]
    #[case::case_to_solve(
        "To solve \u{2014} You control seven or more lands. (If unsolved, solve at the beginning of your end step.)",
        Triggered
    )]
    #[case::at_the_end("At the beginning of the next end step, sacrifice it.", Triggered)]
    #[case::at_least("At least two creatures must attack each combat if able.", Static)]
    #[case::ability_word(
        "Landfall \u{2014} Whenever a land you control enters, investigate.",
        Triggered
    )]
    #[case::r301_ability_word_named_like_a_keyword(
        "Protection Fighting Style \u{2014} When ~ enters, exile up to one target creature you control.",
        Triggered
    )]
    #[case::r301_keyword_after_an_ability_word(
        "Void Shields \u{2014} Protection from green and from red",
        Keyword
    )]
    #[case::two_word_ability_word("Spell mastery \u{2014} When ~ enters, draw a card.", Triggered)]
    #[case::chapter("I \u{2014} Create a 1/1 token.", Triggered)]
    #[case::chapters("II, III \u{2014} Draw a card.", Triggered)]
    #[case::modal_trigger(
        "Whenever ~ attacks, choose one \u{2014}\n\u{2022} Draw a card.\n\u{2022} Gain 2 life.",
        Triggered
    )]
    #[case::word_when_later("You may cast ~ whenever you could cast an instant.", Static)]
    fn triggered_abilities(#[case] text: &str, #[case] expected: ClauseKind) {
        assert_eq!(classify(text, false), expected);
    }

    #[rstest]
    #[case::mana("{T}: Add {G}.", Activated)]
    #[case::mana_cost("{R}: Draw a card.", Activated)]
    #[case::tap_and_sacrifice("{T}, Sacrifice this land: Search your library.", Activated)]
    #[case::pay_life("{T}, Pay 1 life, Sacrifice ~: Search your library.", Activated)]
    #[case::words_only("Sacrifice a creature: Draw a card.", Activated)]
    #[case::discard("Discard a card: Draw a card.", Activated)]
    #[case::ability_word("Boast \u{2014} {1}: Draw a card.", Activated)]
    #[case::activate_only("{2}: Draw a card. Activate only as a sorcery.", Activated)]
    #[case::quoted_colon_is_static("Enchanted land has \"{T}: Add {G}.\"", Static)]
    #[case::quoted_colon_after_text(
        "Creatures you control have \"{T}: Add one mana of any color.\"",
        Static
    )]
    #[case::curly_quotes("Equipped creature has \u{201c}{T}: Add {C}.\u{201d}", Static)]
    #[case::colon_in_prose("Draw a card: it is great.", Static)]
    #[case::colon_after_a_sentence("Foo bar baz. Tap: draw", Static)]
    #[case::colon_on_a_later_line_of_modes(
        "Choose one \u{2014}\n\u{2022} {T}: Draw a card.\n\u{2022} Gain 2 life.",
        Modal
    )]
    fn activated_abilities(#[case] text: &str, #[case] expected: ClauseKind) {
        assert_eq!(classify(text, false), expected);
    }

    #[rstest]
    #[case::plus("+2: Look at the top card of target player's library.", Loyalty)]
    #[case::zero("0: Draw three cards.", Loyalty)]
    #[case::minus("\u{2212}1: Return target creature to its owner's hand.", Loyalty)]
    #[case::minus_twelve("\u{2212}12: Exile all cards from target player's library.", Loyalty)]
    #[case::minus_x("\u{2212}X: ~ deals X damage to target creature.", Loyalty)]
    #[case::plus_x("+X: Draw X cards.", Loyalty)]
    #[case::ascii_minus("-3: Destroy target creature.", Loyalty)]
    #[case::en_dash("\u{2013}2: Draw two cards.", Loyalty)]
    #[case::with_modes(
        "\u{2212}2: Choose one \u{2014}\n\u{2022} Draw a card.\n\u{2022} Gain 2 life.",
        Loyalty
    )]
    #[case::plus_without_a_colon("+1/+1 counters are great.", Static)]
    #[case::number_is_not_loyalty("2: Draw a card.", Static)]
    #[case::minus_words("\u{2212}X is a number.", Static)]
    fn loyalty_abilities(#[case] text: &str, #[case] expected: ClauseKind) {
        assert_eq!(classify(text, false), expected);
    }

    #[rstest]
    #[case::choose_one("Choose one \u{2014}\n\u{2022} A.\n\u{2022} B.", Modal)]
    #[case::choose_both("Choose one or both \u{2014}\n\u{2022} A.\n\u{2022} B.", Modal)]
    #[case::choose_up_to(
        "Choose up to two \u{2014}\n\u{2022} A.\n\u{2022} B.\n\u{2022} C.",
        Modal
    )]
    #[case::spree(
        "Spree\n+ {1} \u{2014} Draw a card.\n+ {2} \u{2014} Gain 2 life.",
        Modal
    )]
    #[case::both_for_a_commander(
        "Choose one. If you control a commander as you cast this spell, you may choose both instead.\n\u{2022} A.\n\u{2022} B.",
        Modal
    )]
    #[case::c11d_three_with_repeats(
        "Choose three. You may choose the same mode more than once.\n\u{2022} A.\n\u{2022} B.",
        Modal
    )]
    fn modal_spells(#[case] text: &str, #[case] expected: ClauseKind) {
        assert_eq!(classify(text, true), expected);
        assert_eq!(classify(text, false), expected);
    }

    #[rstest]
    #[case::damage("~ deals 3 damage to any target.", true, Spell)]
    #[case::two_sentences(
        "Damage can't be prevented this turn. ~ deals 2 damage to any target.",
        true,
        Spell
    )]
    #[case::scry("Scry 1.", true, Spell)]
    #[case::choose_a_permanent(
        "Choose a nonlegendary creature on the battlefield. Target creature becomes a copy of that creature until end of turn.",
        true,
        Spell
    )]
    #[case::choose_without_modes(
        "Choose a creature or planeswalker, then destroy all other creatures and planeswalkers.",
        true,
        Spell
    )]
    #[case::cost_increase(
        "This spell costs {1} more to cast for each target beyond the first.",
        true,
        Static
    )]
    #[case::cost_with_name("~ costs {1} less to cast.", true, Static)]
    #[case::uncounterable("~ can't be countered.", true, Static)]
    #[case::r6001_while_on_the_stack(
        "As long as ~ is on the stack, spells that target it cost {2} more to cast.",
        true,
        Static
    )]
    #[case::r6001_not_on_the_battlefield(
        "As long as ~ is on the battlefield, creatures get +1/+1.",
        true,
        Spell
    )]
    #[case::r302c_uncounterable_if(
        "If you revealed a Dragon card or controlled a Dragon as you cast this spell, this spell can't be countered.",
        true,
        Static
    )]
    #[case::r302c_split_second_if("If this spell was kicked, it has split second.", true, Static)]
    #[case::r302c_an_effect_after_if(
        "If you control a Swamp, destroy target nonblack creature.",
        true,
        Spell
    )]
    #[case::r4701_graveyard_for_another_cost(
        "As long as you control a Giant, you may cast this card from your graveyard by paying {U} rather than paying its mana cost.",
        true,
        Static
    )]
    #[case::r6402_its_own_permission_from_the_graveyard(
        "You may cast this card from your graveyard as long as you've rolled a 6 this turn. If you cast it this way and it would be put into your graveyard, exile it instead.",
        true,
        Static
    )]
    #[case::from_the_graveyard("You may cast this card from your graveyard.", true, Static)]
    #[case::its_color("~ is colorless.", true, Static)]
    #[case::its_flash(
        "~ has flash as long as you've committed a crime this turn.",
        true,
        Static
    )]
    #[case::cost_under_a_condition(
        "If you weren't the starting player, this spell costs {1} less to cast.",
        true,
        Static
    )]
    #[case::an_effect_that_costs(
        "If you control a Giant, spells your opponents cast this turn cost {1} more to cast.",
        true,
        Spell
    )]
    #[case::r6402_a_graveyard_step_is_no_permission(
        "You may return target card from your graveyard to your hand.",
        true,
        Spell
    )]
    #[case::r4701_a_step_under_a_condition(
        "As long as you control a Giant, you may draw a card.",
        true,
        Spell
    )]
    #[case::ep29_flash_for_more(
        "You may cast this spell as though it had flash if you pay {2} more to cast it.",
        true,
        Static
    )]
    #[case::ep29_flash_under_a_condition(
        "You may cast ~ as though it had flash if you control a Faerie.",
        true,
        Static
    )]
    #[case::to_graveyard_instead(
        "If ~ would be put into a graveyard from anywhere, reveal ~ and shuffle it into its owner's library instead.",
        true,
        Static
    )]
    #[case::additional_cost(
        "As an additional cost to cast this spell, discard a card.",
        true,
        Static
    )]
    #[case::same_words_on_a_permanent("~ deals 3 damage to any target.", false, Static)]
    #[case::replacement(
        "If an effect would create one or more tokens under your control, it creates twice that many.",
        false,
        Static
    )]
    #[case::level_block("LEVEL 2-3\n2/4\n{U}{U}, {T}: Copy target spell.", false, Static)]
    #[case::station_block("8+ | Flying\nWhenever ~ attacks, draw a card.", false, Static)]
    #[case::class_level_block("{2}{W}: Level 2\nCreatures you control get +1/+1.", false, Static)]
    #[case::class_level_block_of_a_trigger(
        "{3}{U}: Level 2\nWhen ~ becomes level 2, draw a card.",
        false,
        Static
    )]
    #[case::station_block_of_one_line("3+ | Flying, haste", false, Static)]
    #[case::static_ability("Equipped creature gets +2/+0.", false, Static)]
    #[case::spell_text_with_a_trigger("When you cast this spell, draw a card.", true, Triggered)]
    fn spells_and_statics(#[case] text: &str, #[case] spell: bool, #[case] expected: ClauseKind) {
        assert_eq!(classify(text, spell), expected);
    }

    #[rstest]
    #[case::stopped_words("I. AM. TALKING! \u{2014} Whenever ~ attacks, draw a card.", Some(20))]
    #[case::a_lower_case_word("I. am. TALKING! \u{2014} Whenever ~ attacks, draw a card.", None)]
    #[case::a_word_without_a_stop("I AM. TALKING! \u{2014} Whenever ~ attacks, draw a card.", None)]
    #[case::a_sentence_before_the_dash("Flying. Haste \u{2014} draw a card.", None)]
    fn r372_a_flavour_name_of_stopped_words(#[case] line: &str, #[case] expected: Option<usize>) {
        assert_eq!(ability_word_len(line), expected);
    }

    #[rstest]
    #[case::opening_half("Throw ... \u{2014} {3}: Draw a card.", Some(14))]
    #[case::closing_half(
        "... Catch \u{2014} At the beginning of combat, draw a card.",
        Some(14)
    )]
    #[case::a_lower_case_word("... catch \u{2014} draw a card.", None)]
    #[case::a_bare_ellipsis("... \u{2014} draw a card.", None)]
    #[case::dots_inside("Throw...Catch \u{2014} draw a card.", None)]
    fn lc4_an_ability_word_split_by_an_ellipsis(
        #[case] line: &str,
        #[case] expected: Option<usize>,
    ) {
        assert_eq!(ability_word_len(line), expected);
    }
}
