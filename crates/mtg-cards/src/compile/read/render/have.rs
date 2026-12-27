//! "You may have ~ deal 1 damage": the words of a choice whose step is another's doing, for the table.
//!
//! The writer puts "you may" before the sentence of a step, whoever the step is about ("you may ~ deals 1 damage"). The
//! reader compares its words with a card's in either form; a player reads the one below.

/// The first words of a sentence about somebody or something other than the one who chooses, each before its verb.
const SUBJECTS: [&str; 24] = [
    "~",
    "it",
    "they",
    "he",
    "she",
    "target",
    "another",
    "up",
    "any",
    "each",
    "that",
    "those",
    "this",
    "these",
    "the",
    "its",
    "their",
    "enchanted",
    "equipped",
    "defending",
    "all",
    "creatures",
    "players",
    "permanents",
];

/// The verbs a step may have in the third person, and the form each has after "have".
const VERBS: [(&str, &str); 32] = [
    ("deals", "deal"),
    ("gets", "get"),
    ("gains", "gain"),
    ("loses", "lose"),
    ("draws", "draw"),
    ("discards", "discard"),
    ("mills", "mill"),
    ("sacrifices", "sacrifice"),
    ("becomes", "become"),
    ("fights", "fight"),
    ("puts", "put"),
    ("creates", "create"),
    ("exiles", "exile"),
    ("reveals", "reveal"),
    ("returns", "return"),
    ("shuffles", "shuffle"),
    ("searches", "search"),
    ("scries", "scry"),
    ("surveils", "surveil"),
    ("adds", "add"),
    ("taps", "tap"),
    ("untaps", "untap"),
    ("connives", "connive"),
    ("explores", "explore"),
    ("investigates", "investigate"),
    ("transforms", "transform"),
    ("enters", "enter"),
    ("phases", "phase"),
    ("destroys", "destroy"),
    ("attacks", "attack"),
    ("blocks", "block"),
    ("has", "have"),
];

/// The plain form of a verb in the third person, with the comma or period behind it.
fn plain(word: &str) -> Option<String> {
    let bare = word.trim_end_matches([',', '.']);
    let (_, form) = VERBS.iter().find(|(verb, _)| *verb == bare)?;
    Some(format!("{form}{}", &word[bare.len()..]))
}

/// `text` with every "you may ~ deals ..." as "you may have ~ deal ...", the verbs an "and" joins to it too.
pub(super) fn have(text: String) -> String {
    const MAY: &str = "ou may ";
    if !text.contains(MAY) {
        return text;
    }
    let mut said = String::with_capacity(text.len() + 8);
    let mut rest = text.as_str();
    while let Some(at) = rest.find(MAY) {
        let (before, after) = rest.split_at(at + MAY.len());
        said.push_str(before);
        let end = after.find(['.', ';', '\n', ':']).unwrap_or(after.len());
        let (step, later) = after.split_at(end);
        match other_does(step) {
            Some(turned) => said.push_str(&turned),
            None => said.push_str(step),
        }
        rest = later;
    }
    said.push_str(rest);
    said
}

/// The step of a choice as "have ~ deal 1 damage", when its sentence has a subject of its own and a verb known here.
fn other_does(step: &str) -> Option<String> {
    let words: Vec<&str> = step.split(' ').collect();
    let first = words.first()?;
    if !SUBJECTS.contains(first) && !first.ends_with("'s") {
        return None;
    }
    // A relative clause has a verb of its own ("each creature that attacks").
    let verb = words.iter().enumerate().position(|(at, word)| {
        let relative = at > 1 && matches!(words.get(at - 1), Some(&("that" | "who" | "which")));
        !relative && plain(word).is_some()
    })?;
    let mut turned = vec!["have".to_owned()];
    // "They lose" is "have them lose".
    turned.push(match *first {
        "they" => "them".to_owned(),
        "he" => "him".to_owned(),
        "she" => "her".to_owned(),
        other => other.to_owned(),
    });
    for (at, word) in words.iter().enumerate().skip(1) {
        let joined = at > verb && matches!(words.get(at - 1), Some(&("and" | "then")));
        let form = if at == verb || joined {
            plain(word)
        } else {
            None
        };
        turned.push(form.unwrap_or_else(|| (*word).to_owned()));
    }
    Some(turned.join(" "))
}

#[cfg(test)]
mod tests {
    //! Goal: a choice about what another does reads "you may have it do that" with each verb of the step in its plain form, wherever it stands in the words, and a step of the one who chooses keeps its words.
    use rstest::rstest;

    use super::have;

    #[rstest]
    #[case::damage(
        "When ~ dies, you may ~ deals 1 damage to any target.",
        "When ~ dies, you may have ~ deal 1 damage to any target."
    )]
    #[case::a_targeted_player(
        "You may target player draws a card.",
        "You may have target player draw a card."
    )]
    #[case::two_verbs(
        "you may target creature gets +1/+1 and gains flying until end of turn.",
        "you may have target creature get +1/+1 and gain flying until end of turn."
    )]
    #[case::a_pronoun(
        "you may it deals 2 damage to you",
        "you may have it deal 2 damage to you"
    )]
    #[case::an_owner(
        "you may its controller loses 2 life. If you do, draw a card.",
        "you may have its controller lose 2 life. If you do, draw a card."
    )]
    #[case::both(
        "you may ~ deals 1 damage to you. You may each player discards a card.",
        "you may have ~ deal 1 damage to you. You may have each player discard a card."
    )]
    #[case::a_relative_clause(
        "you may target player who attacks draws a card",
        "you may have target player who attacks draw a card"
    )]
    #[case::ones_own(
        "you may draw a card and lose 1 life.",
        "you may draw a card and lose 1 life."
    )]
    #[case::ones_own_with_a_later_verb(
        "you may pay {2}. If you do, ~ deals 2 damage to any target.",
        "you may pay {2}. If you do, ~ deals 2 damage to any target."
    )]
    #[case::said_right("you may have ~ deal 1 damage", "you may have ~ deal 1 damage")]
    #[case::no_choice("~ deals 1 damage to any target.", "~ deals 1 damage to any target.")]
    fn the_words_of_a_choice(#[case] written: &str, #[case] read: &str) {
        assert_eq!(have(written.to_owned()), read);
    }
}
