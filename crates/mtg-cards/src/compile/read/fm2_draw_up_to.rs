//! "That player may draw up to two cards": a number from none to a fixed most, chosen by a player as the step resolves
//! (`ChooseValue` of a `Number`), then that many cards drawn by that player (`Draw` of `ChosenAs` it), written as one
//! sentence. A player bound earlier in the resolution ("its controller" of a delayed trigger) is "that player".

use super::amounts::count_word;
use crate::compile::read::distinct::Distinct as _;
use crate::effect::{Effect, ValueKind};
use crate::refs::Ref;
use crate::seek::Seek as _;
use crate::value::Amount;

/// The player who chooses and draws, and the most cards, when the two steps are a draw of up to that many.
pub(super) fn fm2_draws<'a>(choose: &'a Effect, draw: &Effect) -> Option<(&'a Ref, u32)> {
    let (
        Effect::ChooseValue {
            who,
            kind: ValueKind::Number(Amount::Fixed(0), Amount::Fixed(most)),
            bind,
        },
        Effect::Draw {
            who: drawer,
            count: Amount::ChosenAs(chosen),
            bind: None,
        },
    ) = (choose, draw)
    else {
        return None;
    };
    (who == drawer && bind == chosen)
        .then(|| u32::try_from(*most).ok().filter(|most| *most >= 1))
        .flatten()
        .map(|most| (who, most))
}

/// "you may draw up to two cards": the sentence of a draw of up to `most` cards by `subject`.
pub(super) fn fm2_text(subject: &str, most: u32) -> Option<String> {
    let noun = if most == 1 { "card" } else { "cards" };
    Some(format!(
        "{subject} may draw up to {} {noun}",
        count_word(most)?
    ))
}

/// The twins of the texts with "may draw up to" as Oracle text also says them: "draw up to two cards" for you and
/// "each player draws up to seven cards" for another subject.
pub(super) fn fm2_wordings(texts: &mut Vec<String>) {
    let twins: Vec<String> = texts
        .iter()
        .filter(|text| text.contains("may draw up to "))
        .map(|text| {
            text.swap_all("You may draw up to ", "Draw up to ")
                .swap_all("you may draw up to ", "draw up to ")
                .swap_all(" may draw up to ", " draws up to ")
        })
        .collect();
    texts.add_new(twins);
}

#[cfg(test)]
mod tests {
    //! Goal: a choice of a number from none to a fixed most and a draw of that many by the same player are written as one
    //! "may draw up to" sentence with its "draws up to" twins, and a choice from another least, of another player, of
    //! another name, with a counted most or before a draw of another count is not.
    #![allow(clippy::unwrap_used)]
    use rstest::rstest;

    use super::*;

    fn effect(json: &str) -> Effect {
        serde_json::from_str(json).unwrap()
    }

    const DRAW: &str = r#"{"Draw":{"who":{"Bound":"p"},"count":{"ChosenAs":"n"}}}"#;

    #[rstest]
    #[case::two(
        r#"{"ChooseValue":{"who":{"Bound":"p"},"kind":{"Number":[0,2]},"as":"n"}}"#,
        DRAW,
        Some(2)
    )]
    #[case::seven(
        r#"{"ChooseValue":{"who":{"Bound":"p"},"kind":{"Number":[0,7]},"as":"n"}}"#,
        DRAW,
        Some(7)
    )]
    #[case::from_one(
        r#"{"ChooseValue":{"who":{"Bound":"p"},"kind":{"Number":[1,2]},"as":"n"}}"#,
        DRAW,
        None
    )]
    #[case::another_chooser(r#"{"ChooseValue":{"kind":{"Number":[0,2]},"as":"n"}}"#, DRAW, None)]
    #[case::another_name(
        r#"{"ChooseValue":{"who":{"Bound":"p"},"kind":{"Number":[0,2]},"as":"m"}}"#,
        DRAW,
        None
    )]
    #[case::a_counted_most(
        r#"{"ChooseValue":{"who":{"Bound":"p"},"kind":{"Number":[0,"X"]},"as":"n"}}"#,
        DRAW,
        None
    )]
    #[case::a_fixed_draw(
        r#"{"ChooseValue":{"who":{"Bound":"p"},"kind":{"Number":[0,2]},"as":"n"}}"#,
        r#"{"Draw":{"who":{"Bound":"p"},"count":2}}"#,
        None
    )]
    fn fm2_a_draw_of_up_to_the_most_is_one_sentence(
        #[case] choose: &str,
        #[case] draw: &str,
        #[case] most: Option<u32>,
    ) {
        let (choose, draw) = (effect(choose), effect(draw));
        assert_eq!(fm2_draws(&choose, &draw).map(|(_, most)| most), most);
    }

    #[rstest]
    #[case::you("you", 2, "you may draw up to two cards")]
    #[case::that_player("that player", 1, "that player may draw up to one card")]
    fn fm2_the_sentence(#[case] subject: &str, #[case] most: u32, #[case] text: &str) {
        assert_eq!(fm2_text(subject, most).as_deref(), Some(text));
    }

    #[test]
    fn fm2_the_twins_say_draws_up_to() {
        let mut texts = vec![
            "You may draw up to two cards.".to_owned(),
            "Then each player may draw up to seven cards.".to_owned(),
        ];
        fm2_wordings(&mut texts);
        assert_eq!(
            texts[2..],
            [
                "Draw up to two cards.".to_owned(),
                "Then each player draws up to seven cards.".to_owned()
            ]
        );
    }
}
