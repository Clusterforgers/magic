//! The names and numbers a question's words stand for: "Exile that card?" is "Exile Grizzly Bears?" and "Draw that many
//! cards?" is "Draw 3 cards?" (`docs/ui-design.md`, Flows of several steps, rule 6).
//!
//! The engine says what the asked effect refers back to (`mtg_engine::resolve::Meant`); a word is named only where the
//! question has not said before what it stands for, and never by a card its reader may not see.

/// What the words of a question stand for, as the seat that answers reads it.
#[derive(Default)]
pub(crate) struct Known {
    /// The names of the objects of each reference, in the order of the effect; without those the seat may not see.
    pub(crate) objects: Vec<Vec<String>>,
    /// The players the effect refers back to, as the page names them ("seat 2"), and "you" for the seat itself.
    pub(crate) players: Vec<String>,
    /// The number "that many" and "that much" stand for, or the X the text explains.
    pub(crate) number: Option<i64>,
    /// Whether that number is one of what happened, which nothing changes any more.
    pub(crate) happened: bool,
    /// The X announced.
    pub(crate) x: Option<u32>,
    /// The name of the source, for "this creature"; empty while hidden.
    pub(crate) source: String,
    /// Whether the numbers are settled: the effect asks as it resolves.
    pub(crate) settled: bool,
}

/// The most names a question lists for "them".
const LISTED: usize = 3;

/// What "that" and "this" are said of.
const NOUNS: [&str; 16] = [
    "card",
    "creature",
    "permanent",
    "spell",
    "token",
    "land",
    "artifact",
    "enchantment",
    "aura",
    "equipment",
    "vehicle",
    "planeswalker",
    "battle",
    "saga",
    "class",
    "source",
];

/// `question` with the names and numbers its words stand for.
pub(crate) fn named(question: &str, known: &Known) -> String {
    let said = numbered(question, known);
    let said = with_source(&said, &known.source);
    let said = with_player(&said, &known.players);
    with_object(&said, known)
}

/// A word of a text: where it stands, without the marks around it.
type Word<'a> = (usize, &'a str);

/// The words of `text` outside quotes, a possessive "'s" left off.
fn words(text: &str) -> Vec<Word<'_>> {
    let mut found = Vec::new();
    let mut quoted = false;
    let mut from = None;
    for (at, letter) in text.char_indices().chain([(text.len(), ' ')]) {
        let inside = letter.is_alphanumeric() || matches!(letter, '\'' | '-' | '{' | '}');
        match (inside, from) {
            (true, None) if !quoted => from = Some(at),
            (false, Some(start)) => {
                let word = text[start..at].trim_end_matches("'s");
                found.push((start, word));
                from = None;
            }
            _ => {}
        }
        if letter == '"' {
            quoted = !quoted;
        }
    }
    found
}

/// Whether `text` says something the words after it may go back to: "a creature", "target land", "two cards". Counters,
/// life, damage and mana are nothing an "it" goes back to.
fn introduces(text: &str) -> bool {
    const COUNTS: [&str; 15] = [
        "a", "an", "another", "target", "one", "two", "three", "four", "five", "each", "any",
        "all", "top", "up", "other",
    ];
    const NO_THING: [&str; 11] = [
        "counter", "counters", "life", "damage", "copy", "mana", "time", "times", "control",
        "turn", "energy",
    ];
    let words = words(text);
    words.iter().enumerate().any(|(at, (_, word))| {
        let word = word.to_ascii_lowercase();
        COUNTS.contains(&word.as_str())
            && words
                .iter()
                .skip(at + 1)
                .take_while(|(_, next)| {
                    !COUNTS.contains(&next.to_ascii_lowercase().as_str())
                        && !matches!(*next, "on" | "from" | "to" | "onto" | "into")
                })
                .all(|(_, next)| !NO_THING.contains(&next.to_ascii_lowercase().as_str()))
    })
}

/// "this creature" as the source's name.
fn with_source(text: &str, source: &str) -> String {
    if source.is_empty() {
        return text.to_owned();
    }
    let words = words(text);
    let this = words.windows(2).find(|pair| {
        pair[0].1.eq_ignore_ascii_case("this")
            && NOUNS.contains(&pair[1].1.to_ascii_lowercase().as_str())
    });
    match this {
        Some([(from, _), (at, noun)]) => {
            format!("{}{source}{}", &text[..*from], &text[at + noun.len()..])
        }
        _ => text.to_owned(),
    }
}

/// "that player" as the player, when the effect names one alone.
fn with_player(text: &str, players: &[String]) -> String {
    let [player] = players else {
        return text.to_owned();
    };
    let words = words(text);
    let that = words.windows(2).find(|pair| {
        pair[0].1.eq_ignore_ascii_case("that") && matches!(pair[1].1, "player" | "opponent")
    });
    let Some([(from, _), (at, noun)]) = that else {
        return text.to_owned();
    };
    // "target player ... that player" goes back to the player the question has said.
    let before = words.windows(2).take_while(|pair| pair[1].0 < *from);
    if before.into_iter().any(|pair| {
        !pair[0].1.eq_ignore_ascii_case("that")
            && matches!(pair[1].1, "player" | "players" | "opponent" | "opponents")
    }) {
        return text.to_owned();
    }
    let after = &text[at + noun.len()..];
    let (name, after) = match (player.as_str(), after.strip_prefix("'s")) {
        ("you", Some(rest)) => ("your", rest),
        (name, _) => (name, after),
    };
    format!("{}{name}{after}", &text[..*from])
}

/// The first "it", "that card" or "them" that nothing before it explains, as the names of what it is.
fn with_object(text: &str, known: &Known) -> String {
    let words = words(text);
    let lower = |at: usize| {
        words
            .get(at)
            .map_or_default(|(_, word)| word.to_ascii_lowercase())
    };
    // Where the words begin and end, whether they own what follows, and whether they are several.
    let found = (0..words.len()).find_map(|at| {
        let (from, word) = words[at];
        let end = |last: usize| words[last].0 + words[last].1.len();
        match lower(at).as_str() {
            "it" => Some((from, from + word.len(), false, false)),
            "its" => Some((from, from + word.len(), true, false)),
            "them" => Some((from, from + word.len(), false, true)),
            "that" if NOUNS.contains(&lower(at + 1).as_str()) => {
                Some((from, end(at + 1), false, false))
            }
            "that" if lower(at + 1) == "ability" => Some((from, end(at + 1), false, false)),
            // The engine's own words for a target its question does not describe.
            "the" if lower(at + 1) == "target" && !NOUNS.contains(&lower(at + 2).as_str()) => {
                Some((from, end(at + 1), false, false))
            }
            "the" if lower(at + 1) == "exiled" && lower(at + 2) == "card" => {
                Some((from, end(at + 2), false, false))
            }
            "the"
                if lower(at + 1) == "creature"
                    && lower(at + 2) == "that"
                    && lower(at + 3) == "entered" =>
            {
                Some((from, end(at + 3), false, false))
            }
            "those" | "these" if NOUNS.contains(&lower(at + 1).trim_end_matches('s')) => {
                Some((from, end(at + 1), false, true))
            }
            _ => None,
        }
    });
    let Some((from, to, owns, several)) = found else {
        return text.to_owned();
    };
    if introduces(&text[..from]) {
        return text.to_owned();
    }
    let said = |name: &String| text.contains(name.as_str());
    // The name already stands before the word: "Exile Grizzly Bears, then return that card".
    if known
        .objects
        .iter()
        .flatten()
        .any(|name| text[..from].contains(name.as_str()))
    {
        return text.to_owned();
    }
    let mut groups = known.objects.iter().filter(|names| {
        !names.is_empty() && (several || names.len() == 1) && !names.iter().any(said)
    });
    let (Some(names), None) = (groups.next(), groups.next()) else {
        return text.to_owned();
    };
    let Some(list) = listed(names) else {
        return text.to_owned();
    };
    // An ability has the name of the card it is of.
    let list = if text[from..to].ends_with("ability") {
        format!("the ability of {list}")
    } else {
        list
    };
    let owning = if owns { "'s" } else { "" };
    format!("{}{list}{owning}{}", &text[..from], &text[to..])
}

/// The names as a list, none when they are more than a question has room for.
fn listed(names: &[String]) -> Option<String> {
    let (last, others) = names.split_last()?;
    if names.len() > LISTED {
        return None;
    }
    Some(if others.is_empty() {
        last.clone()
    } else {
        format!("{} and {last}", others.join(", "))
    })
}

/// The numbers of the text: "that many", an X that was announced, and an X the text explains.
fn numbered(text: &str, known: &Known) -> String {
    let explained = [", where X is ", ", where X equals "]
        .iter()
        .find_map(|lead| text.find(lead));
    if let Some(at) = explained {
        let Some(number) = known.number else {
            return text.to_owned();
        };
        let end = text[at..]
            .find(['.', '?'])
            .map_or(text.len(), |len| at + len);
        if known.settled {
            return with_x(&format!("{}{}", &text[..at], &text[end..]), number);
        }
        // What a cost still to be paid takes has no number yet.
        if ["sacrificed", "exiled", "discarded", "revealed", "tapped"]
            .iter()
            .any(|taken| text[at..end].contains(&format!("the {taken} ")))
        {
            return text.to_owned();
        }
        // The count may change until the spell or ability resolves, so its words stay.
        return format!("{} ({number} now){}", &text[..end], &text[end..]);
    }
    let text = match known.x {
        Some(x) => with_x(text, i64::from(x)),
        None => text.to_owned(),
    };
    let (true, Some(number)) = (known.settled || known.happened, known.number) else {
        return text;
    };
    let words = words(&text);
    let Some([(from, _), (at, many)]) = words.windows(2).find(|pair| {
        pair[0].1.eq_ignore_ascii_case("that") && matches!(pair[1].1, "many" | "much")
    }) else {
        return text;
    };
    let after = &text[at + many.len()..];
    // "that many cards" for one is "a card".
    if number == 1
        && *many == "many"
        && let Some((_, noun)) = words.iter().find(|(place, _)| place > at)
        && let Some(single) = noun.strip_suffix('s')
        && let Some(rest) = after
            .strip_prefix(' ')
            .and_then(|after| after.strip_prefix(noun))
    {
        return format!("{}a {single}{rest}", &text[..*from]);
    }
    format!("{}{number}{after}", &text[..*from])
}

/// Every X of `text` that stands for a number as `number`: "{X}", "+X/+X", "X damage".
fn with_x(text: &str, number: i64) -> String {
    let mut said = String::with_capacity(text.len());
    let letters: Vec<char> = text.chars().collect();
    let mut quoted = false;
    for (at, letter) in letters.iter().enumerate() {
        quoted ^= *letter == '"';
        let near = |place: Option<usize>| {
            place
                .and_then(|place| letters.get(place))
                .is_some_and(|next| next.is_alphanumeric() || *next == '\'')
        };
        if *letter == 'X' && !quoted && !near(at.checked_sub(1)) && !near(Some(at + 1)) {
            said.push_str(&number.to_string());
        } else {
            said.push(*letter);
        }
    }
    if number == 1 {
        for noun in ["card", "creature token", "token", "counter", "creature"] {
            said = said.replace(&format!(" 1 {noun}s"), &format!(" 1 {noun}"));
        }
    }
    said
}

#[cfg(test)]
mod tests {
    //! Goal: a question names what its words stand for (an "it", "that card", "them", "that player", "this creature", "that many", an X) by the name and number the engine gives, only where the question has not said it before and nothing is unclear.
    use rstest::rstest;

    use super::*;

    fn known(objects: &[Vec<&str>]) -> Known {
        Known {
            objects: objects
                .iter()
                .map(|names| names.iter().map(|name| (*name).to_owned()).collect())
                .collect(),
            source: "Gravewright".into(),
            settled: true,
            ..Known::default()
        }
    }

    #[rstest]
    #[case::that_card("Exile that card?", &[vec!["Bear"]], "Exile Bear?")]
    #[case::it("Put it onto the battlefield tapped?", &[vec!["Forest"]], "Put Forest onto the battlefield tapped?")]
    #[case::that_ability("Copy that ability?", &[vec!["Bear"]], "Copy the ability of Bear?")]
    #[case::its("Pay its cost?", &[vec!["Bear"]], "Pay Bear's cost?")]
    #[case::a_counter_is_no_it("Put two +1/+1 counters on it?", &[vec!["Bear"]], "Put two +1/+1 counters on Bear?")]
    #[case::moved("Move a +1/+1 counter from Llanowar Reborn onto it?", &[vec!["Bear"]], "Move a +1/+1 counter from Llanowar Reborn onto Bear?")]
    #[case::the_one_not_said("Attach it to Bear?", &[vec!["Hammer"], vec!["Bear"]], "Attach Hammer to Bear?")]
    #[case::the_target("Return the target to its owner's hand?", &[vec!["Bear"]], "Return Bear to its owner's hand?")]
    #[case::the_target_with_its_kind("Tap the target creature?", &[vec!["Bear"]], "Tap the target creature?")]
    #[case::said_before("Exile Bear, then return that card?", &[vec!["Bear"]], "Exile Bear, then return that card?")]
    #[case::introduced("Search your library for a land card, reveal it?", &[vec!["Bear"]], "Search your library for a land card, reveal it?")]
    #[case::two_could_be_meant("Exile that card?", &[vec!["Bear"], vec!["Wurm"]], "Exile that card?")]
    #[case::nothing_seen("Exile that card?", &[vec![]], "Exile that card?")]
    #[case::several("Put them into your hand?", &[vec!["Bear", "Wurm"]], "Put Bear and Wurm into your hand?")]
    #[case::too_many("Exile those cards?", &[vec!["A", "B", "C", "D"]], "Exile those cards?")]
    #[case::the_source("Pair this creature with the creature that entered?", &[vec!["Bear"]], "Pair Gravewright with Bear?")]
    #[case::in_quotes("Have Wurm gain \"exile it\"?", &[vec!["Bear"]], "Have Wurm gain \"exile it\"?")]
    fn words_that_go_back_are_named(
        #[case] text: &str,
        #[case] objects: &[Vec<&str>],
        #[case] expected: &str,
    ) {
        assert_eq!(named(text, &known(objects)), expected);
    }

    #[rstest]
    #[case::that_many("Draw that many cards?", Some(3), None, true, "Draw 3 cards?")]
    #[case::one("Draw that many cards?", Some(1), None, true, "Draw a card?")]
    #[case::not_yet(
        "Deal that much damage to any target.",
        Some(3),
        None,
        false,
        "Deal that much damage to any target."
    )]
    #[case::explained(
        "Discover X, where X is that creature's toughness?",
        Some(4),
        None,
        true,
        "Discover 4?"
    )]
    #[case::may_change(
        "Deal X damage to any target, where X is the number of Dragons you control.",
        Some(2),
        None,
        false,
        "Deal X damage to any target, where X is the number of Dragons you control (2 now)."
    )]
    #[case::nothing_paid_yet(
        "Sacrifice another creature to draw X cards, where X is the sacrificed creature's power.",
        Some(0),
        None,
        false,
        "Sacrifice another creature to draw X cards, where X is the sacrificed creature's power."
    )]
    #[case::announced(
        "Deal X damage to any target.",
        None,
        Some(5),
        false,
        "Deal 5 damage to any target."
    )]
    #[case::in_a_symbol("Pay {X}?", None, Some(2), true, "Pay {2}?")]
    #[case::stats(
        "Target creature gets +X/-X until end of turn.",
        None,
        Some(2),
        false,
        "Target creature gets +2/-2 until end of turn."
    )]
    #[case::one_card(
        "Exile the top X cards of your library.",
        None,
        Some(1),
        false,
        "Exile the top 1 card of your library."
    )]
    #[case::unknown("Draw that many cards?", None, None, true, "Draw that many cards?")]
    fn numbers_are_said(
        #[case] text: &str,
        #[case] number: Option<i64>,
        #[case] x: Option<u32>,
        #[case] settled: bool,
        #[case] expected: &str,
    ) {
        let known = Known {
            number,
            x,
            settled,
            ..known(&[])
        };
        assert_eq!(named(text, &known), expected);
    }

    #[rstest]
    #[case::subject("Have that player lose 1 life?", "seat 2", "Have seat 2 lose 1 life?")]
    #[case::owner(
        "Goad target creature that player controls.",
        "seat 2",
        "Goad target creature seat 2 controls."
    )]
    #[case::said_before(
        "Have target player draw a card, then that player discards one?",
        "seat 2",
        "Have target player draw a card, then that player discards one?"
    )]
    #[case::of_theirs(
        "Put Bear from that player's graveyard onto the battlefield?",
        "seat 2",
        "Put Bear from seat 2's graveyard onto the battlefield?"
    )]
    #[case::yours("Look at that player's hand?", "you", "Look at your hand?")]
    fn a_player_is_named(#[case] text: &str, #[case] player: &str, #[case] expected: &str) {
        let known = Known {
            players: vec![player.to_owned()],
            ..known(&[])
        };
        assert_eq!(named(text, &known), expected);
    }
}
