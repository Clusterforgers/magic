//! Who puts counters: "that player puts a flood counter on target land" is that player's doing, not the one of the
//! controller of the ability (CR 122.6), which a card that halves, doubles or answers counters by player tells apart.

use super::facts::Facts;
use super::text::Text;

/// Words for a player other than the one who controls the ability.
const PLAYERS: &[&str] = &[
    "player",
    "players",
    "opponent",
    "opponents",
    "controller",
    "they",
    "friend",
    "friends",
    "foe",
    "foes",
];

/// Words with which a text tells of counters being put, rather than having a player put them.
const TOLD: &[&str] = &["one", "those", "half", "twice", "that"];

/// What ends the thing that is put.
const ENDS: &[&str] = &[".", ",", "on", "onto", "into", "from", "with"];

/// How many times the text has another player put counters on something.
fn said(words: &[String]) -> usize {
    (0..words.len())
        .filter(|&at| {
            let before =
                (words.iter().take(at).rev()).find(|word| *word != "may" && *word != "each");
            let another = match words.get(at).map(String::as_str) {
                Some("puts") => true,
                Some("put") => before.is_some_and(|word| PLAYERS.contains(&word.as_str())),
                _ => false,
            };
            let put = words.get(at + 1..).unwrap_or_default();
            another
                && !put
                    .first()
                    .is_some_and(|word| TOLD.contains(&word.as_str()))
                && (put.iter())
                    .take_while(|word| !ENDS.contains(&word.as_str()))
                    .any(|word| word == "counter" || word == "counters")
        })
        .count()
}

/// The counters another player puts by the text, and by the rules none or the controller.
pub(super) fn check(text: &Text, facts: &Facts<'_>, found: &mut Vec<String>) {
    let said = said(&text.words);
    let by = facts.below("PutCounters", "by") + facts.below("PutCountersOf", "by");
    if said > by + facts.count("Blight") || (said == 0 && by > 0) {
        found.push(format!(
            "another player puts counters {said} time(s) in the text, {by} in the rules (`by`)"
        ));
    }
}

#[cfg(test)]
mod tests {
    //! Goal: a text in which another player puts counters is told from one where you do, where a card is put somewhere
    //! with counters, and where counters are only told of.
    use rstest::rstest;

    use super::*;

    #[rstest]
    #[case::that_player("that player puts a flood counter on target land", 1)]
    #[case::two_words("each player puts a first strike counter on a creature", 1)]
    #[case::may("each player may put two +1/+1 counters on a creature", 1)]
    #[case::they("they put the same number and kind of counters on it", 1)]
    #[case::after_others(
        "target opponent gains control of ~ and puts a charge counter on it",
        1
    )]
    #[case::you("you may put a +1/+1 counter on it", 0)]
    #[case::told("whenever a player puts one or more counters on it", 0)]
    #[case::replaced("they put half that many counters on it instead", 0)]
    #[case::a_card("that player puts a card onto the battlefield with a counter on it", 0)]
    #[case::another_sentence("that player draws . put a counter on it", 0)]
    fn another_player_puts_counters(#[case] text: &str, #[case] times: usize) {
        let words: Vec<String> = text.split(' ').map(str::to_owned).collect();
        assert_eq!(said(&words), times);
    }
}
