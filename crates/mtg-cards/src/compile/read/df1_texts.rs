//! df1: phrases of a written text said as the print says them: damage to each opponent and each permanent of theirs
//! with the players first ("deals 1 damage to each opponent and each creature and planeswalker they control"), the five
//! basic land types as one ("a land card with a basic land type") and the controller of a permanent an opponent
//! controls as "that player", three steps in one sentence and the steps after a search for a number the sentence works out.

use super::distinct::Distinct as _;
use crate::seek::Seek as _;

/// The phrase that closes damage to each permanent of the opponents and to each opponent, joined.
const OPPONENTS_LAST: &str = " your opponents control and each opponent";

/// The phrase that opens the permanents damage is dealt to.
const TO_EACH: &str = " damage to each ";

/// The five basic land types in a list, and the print's words for them.
const BASIC_TYPES: (&str, &str) = (
    "a Plains, Island, Swamp, Mountain, or Forest land card",
    "a land card with a basic land type",
);

/// The controller of a target an opponent controls, and the print's words for that player.
const ITS_CONTROLLER: (&str, &str) = (
    " an opponent controls. Its controller ",
    " an opponent controls. That player ",
);

/// The steps after a search, and the print's words for them where the search ends in what X is.
const FOUND_CARDS: (&str, &str) = (
    ", reveal them and put those cards into your hand. Then shuffle.",
    ". Reveal those cards, put them into your hand, then shuffle.",
);

/// The written texts with their phrases also said as the print says them.
pub(super) fn df1_text_wordings(texts: &mut Vec<String>) {
    let rules: &[fn(&str) -> Option<String>] = if super::written_memo::outer() {
        &[
            players_first,
            basic_types,
            that_player,
            three_steps,
            found_cards,
        ]
    } else {
        // Writers keep a few wordings of the steps they enclose: one more order of the steps would push out another.
        &[players_first, basic_types, that_player]
    };
    let mut more: Vec<String> = Vec::new();
    for text in texts.iter() {
        let mut said: Vec<String> = Vec::new();
        for rule in rules {
            let changed: Vec<String> = std::iter::once(text)
                .chain(&said)
                .filter_map(|text| rule(text))
                .collect();
            said.extend(changed);
        }
        more.extend(said);
    }
    texts.add_new(more);
}

/// "deals 1 damage to each opponent and each creature and planeswalker they control" for "deals 1 damage to each
/// creature or planeswalker your opponents control and each opponent".
fn players_first(text: &str) -> Option<String> {
    let end = text.find(OPPONENTS_LAST)?;
    let start = text[..end].rfind(TO_EACH)? + TO_EACH.len();
    let group = &text[start..end];
    if group.is_empty() || group.contains([',', '.']) {
        return None;
    }
    let group = group.swap_once(" or ", " and ");
    Some(format!(
        "{}opponent and each {group} they control{}",
        &text[..start],
        &text[end + OPPONENTS_LAST.len()..]
    ))
}

/// "a land card with a basic land type" for "a Plains, Island, Swamp, Mountain, or Forest land card".
fn basic_types(text: &str) -> Option<String> {
    text.contains(BASIC_TYPES.0)
        .then(|| text.replace(BASIC_TYPES.0, BASIC_TYPES.1))
}

/// "That player" for "Its controller" after a target an opponent controls.
fn that_player(text: &str) -> Option<String> {
    text.contains(ITS_CONTROLLER.0)
        .then(|| text.replace(ITS_CONTROLLER.0, ITS_CONTROLLER.1))
}

/// "You gain 7 life, draw seven cards, then put ..." for "You gain 7 life, then draw seven cards. Then put ...".
fn three_steps(text: &str) -> Option<String> {
    let first = text.place_of(", then ")?;
    let (head, rest) = (&text[..first], &text[first + ", then ".len()..]);
    let (second, third) = rest.cut_once(". Then ")?;
    let opening = head.rsplit(". ").next()?;
    if opening.contains(',') || opening.contains(" may ") || second.contains([',', '.']) {
        return None;
    }
    Some(format!("{head}, {second}, then {third}"))
}

/// "..., where X is A. Reveal those cards, put them into your hand, then shuffle." for "..., where X is A, reveal them and
/// put those cards into your hand. Then shuffle."
fn found_cards(text: &str) -> Option<String> {
    let (head, rest) = text.split_once(FOUND_CARDS.0)?;
    head.contains(", where X is ")
        .then(|| format!("{head}{}{rest}", FOUND_CARDS.1))
}
