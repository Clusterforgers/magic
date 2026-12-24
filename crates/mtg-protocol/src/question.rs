//! The question of a decision in the words of the card: what happens to what is chosen, and Yes as the verb of the
//! clause (`docs/ui-design.md`, Flows of several steps, rule 6).
//!
//! The words come from the asked clause of the rules text the seat already reads (`AskingView.text`), so a question
//! names nothing the text does not; a question of the engine that says what happens is kept as it is.

use mtg_cards::effect::{Destination, Effect, Place, branches};
use mtg_cards::refs::Ref;
use mtg_engine::DecisionKind;

use crate::wording::target_spans;

/// The longest question; a longer sentence of the card is cut at a clause.
const LONGEST: usize = 150;

/// The longest words of a button that stands beside another in the narrowest home, in letters.
const LONGEST_LABEL: usize = 16;

/// Verbs a question can open with and a button can say.
const VERBS: [&str; 62] = [
    "Add",
    "Attach",
    "Attack",
    "Cast",
    "Choose",
    "Copy",
    "Counter",
    "Create",
    "Deal",
    "Destroy",
    "Discard",
    "Discover",
    "Double",
    "Draw",
    "Exchange",
    "Exert",
    "Exile",
    "Explore",
    "Fight",
    "Flip",
    "Gain",
    "Give",
    "Goad",
    "Have",
    "Investigate",
    "Look",
    "Lose",
    "Mill",
    "Move",
    "Pair",
    "Pay",
    "Phase",
    "Play",
    "Prevent",
    "Proliferate",
    "Put",
    "Reassemble",
    "Regenerate",
    "Remove",
    "Repeat",
    "Reroll",
    "Return",
    "Reveal",
    "Reverse",
    "Roll",
    "Sacrifice",
    "Scry",
    "Search",
    "Set",
    "Shuffle",
    "Spend",
    "Support",
    "Surveil",
    "Switch",
    "Take",
    "Tap",
    "Transform",
    "Turn",
    "Unattach",
    "Untap",
    "Venture",
    "Exhaust",
];

/// What a question is worded from.
pub(crate) struct Asked<'a> {
    /// The rules text the seat reads and the clause marked in it, in UTF-16 code units.
    pub(crate) text: Option<&'a str>,
    /// The clause of `text`.
    pub(crate) clause: Option<(u32, u32)>,
    /// The name of the source as the seat reads it.
    pub(crate) name: &'a str,
    /// Whether the seat that answers is the "you" of the text.
    pub(crate) own: bool,
    /// The name of the one object the spell or ability targets, as the seat reads it.
    pub(crate) chosen: Option<&'a str>,
    /// The effects that run after the asking one, for what a chosen card is for; the asking one first.
    pub(crate) effects: &'a [Effect],
}

/// The question of `kind` when the card says more than the decision does; `None` keeps the decision's own words.
pub(crate) fn question(kind: &DecisionKind, asked: &Asked<'_>) -> Option<String> {
    match kind {
        DecisionKind::ChooseTargets(options) if asked.own => {
            target_question(asked).or_else(|| unnamed_target(asked, &options.wording))
        }
        DecisionKind::YesNo(options) if options.text.is_empty() => may_question(asked),
        DecisionKind::ChooseCards(options) if says_little(&options.text) => clause_question(asked)
            .or_else(|| {
                let purpose = chosen_for(asked)?;
                let text = options.text.trim_end_matches('.');
                (!text.is_empty()).then(|| format!("{text} {purpose}."))
            }),
        DecisionKind::ChooseOption(options) if says_little(&options.text) => clause_question(asked),
        DecisionKind::ChooseNumber(options) if says_little(&options.text) => clause_question(asked),
        _ => None,
    }
}

/// The question of a spell or ability called `name` that gets another target of `wording`.
pub(crate) fn new_target(name: &str, wording: &str) -> String {
    format!("Choose a new target for {name}: {wording}.")
}

/// The words of Yes for the question `question`: its verb and what it is done to while a button beside "Don't" has room
/// for them, else the verb alone.
pub(crate) fn yes_label(question: &str) -> Option<String> {
    let whole = question.trim().trim_end_matches('?').trim();
    let verb = whole.split([' ', ':']).next()?;
    if !VERBS.contains(&verb) || whole.contains("? ") {
        return None;
    }
    let whole = whole.split_once(": ").map_or(whole, |(lead, _)| lead);
    if fits(whole) {
        return Some(whole.to_owned());
    }
    // "Have its controller draw a card" says nothing by its verb.
    (verb != "Have").then(|| verb.to_owned())
}

/// Whether `words` fit a button; a symbol takes the room of two letters.
fn fits(words: &str) -> bool {
    let symbols = words.matches('{').count();
    let inside: usize = words
        .split('{')
        .skip(1)
        .filter_map(|part| part.split_once('}'))
        .map(|(symbol, _)| symbol.chars().count() + 2)
        .sum();
    words.chars().count() + 2 * symbols - inside <= LONGEST_LABEL
}

/// Whether the engine's `text` says no more than that something is chosen: "Choose 2 cards in your hand.".
fn says_little(text: &str) -> bool {
    let text = text.trim();
    text.is_empty()
        || (text.starts_with("Choose ")
            && ![
                " to ",
                " for ",
                " as ",
                ";",
                ":",
                " color",
                " type",
                " name",
                " player",
                " opponent",
            ]
            .iter()
            .any(|purpose| text.contains(purpose)))
}

/// The bytes of `text` a span of UTF-16 code units covers.
fn bytes_of(text: &str, (start, end): (u32, u32)) -> Option<(usize, usize)> {
    let mut units = 0_u32;
    let (mut from, mut to) = (None, None);
    for (at, c) in text.char_indices().chain([(text.len(), '\0')]) {
        if units == start {
            from = Some(at);
        }
        if units == end {
            to = Some(at);
        }
        units = units.saturating_add(u32::try_from(c.len_utf16()).unwrap_or(0));
    }
    Some((from?, to?)).filter(|(from, to)| from < to)
}

/// Whether `at` stands inside quotes of `text`.
fn quoted(text: &str, at: usize) -> bool {
    text.get(..at)
        .is_some_and(|before| before.matches('"').count() % 2 == 1)
}

/// The sentence of `text` that holds the bytes `start..end`, in bytes, without its period.
fn sentence(text: &str, start: usize, end: usize) -> (usize, usize) {
    let from = text[..start]
        .rmatch_indices(['.', '\n', '\u{2022}'])
        .find(|(at, mark)| {
            *mark != "." || (text[at + 1..].starts_with([' ', '\n']) && !quoted(text, *at))
        })
        .map_or(0, |(at, mark)| at + mark.len());
    let to = text[end..]
        .match_indices(['.', '\n'])
        .map(|(at, mark)| (end + at, mark))
        .find(|(at, mark)| {
            *mark == "\n"
                || (!quoted(text, *at)
                    && text[at + 1..]
                        .chars()
                        .next()
                        .is_none_or(char::is_whitespace))
        })
        .map_or(text.len(), |(at, _)| at);
    let lead = text[from..start].len() - text[from..start].trim_start().len();
    (from + lead, to)
}

/// The sentence that says what happens to the target the clause marks: "Destroy target artifact".
fn target_question(asked: &Asked<'_>) -> Option<String> {
    let text = asked.text?;
    let (start, end) = bytes_of(text, asked.clause?)?;
    let phrase = text.get(start..end)?;
    if quoted(text, start) || !names_target(phrase) {
        return None;
    }
    let (mut from, mut to) = sentence(text, start, end);
    // The cost of an activated ability and the event of a triggered one are no part of what happens.
    if let Some(at) = text[from..start].rfind(": ") {
        from += at + 2;
    }
    from += event_len(&text[from..start]);
    // One step of several: "Tap target artifact, then draw a card".
    if let Some(at) = text[from..start].rfind(", then ") {
        from += at + ", then ".len();
    }
    if let Some(at) = text[end..to].find(", then ") {
        to = end + at;
    }
    let said = text.get(from..to)?;
    let first = first_target(said)?;
    let others = target_count(said);
    if others < 2 {
        return Some(finish(&imperative(said, asked)));
    }
    // "Destroy target artifact, target creature, and target land": each is asked with the verb they share.
    let lead = &said[..first];
    let own_at = start - from;
    let list = own_at >= first
        && !lead.trim().is_empty()
        && said[first..own_at.max(first)].split(", ").all(|part| {
            let part = part
                .trim()
                .trim_start_matches("and ")
                .trim_start_matches("or ");
            part.is_empty() || starts_with_target(part)
        });
    if list {
        return Some(finish(&imperative(&format!("{lead}{phrase}"), asked)));
    }
    Some(finish(&format!(
        "{}: choose {}",
        cut(&imperative(said, asked)),
        lower_first(phrase)
    )))
}

/// The question for a target the text does not name, since the rules of its keyword action do: "Earthbend 2: choose
/// target land you control".
fn unnamed_target(asked: &Asked<'_>, wording: &str) -> Option<String> {
    let text = asked.text?.trim();
    if names_target(text) || wording.is_empty() {
        return None;
    }
    let (mut from, to) = sentence(text, 0, 0);
    // With several sentences nothing says which of them asks.
    if !text[to..].trim_matches(['.', ' ']).is_empty() {
        return None;
    }
    if let Some(at) = text[from..to].rfind(": ") {
        from += at + 2;
    }
    from += event_len(&text[from..to]);
    let said = imperative(&text[from..to], asked);
    // Only a keyword action with its number: any other text says by itself what it does, and to what.
    let mut words = said.split(' ');
    let action = words.next()?.chars().all(char::is_alphabetic);
    let number = words
        .next()
        .is_some_and(|word| word == "X" || word.parse::<u32>().is_ok());
    (action && number && words.next().is_none())
        .then(|| finish(&format!("{said}: choose {}", lower_first(wording))))
}

/// Whether `text` names a target as a whole word.
fn names_target(text: &str) -> bool {
    target_count(text) > 0
}

/// How many times `text` names a target as a whole word outside quotes.
fn target_count(text: &str) -> usize {
    let lower = text.to_ascii_lowercase();
    lower
        .match_indices("target")
        .filter(|(at, _)| {
            let after = lower[at + 6..]
                .strip_prefix('s')
                .unwrap_or(&lower[at + 6..]);
            !lower[..*at].ends_with(char::is_alphanumeric)
                && !lower[..*at].ends_with("new ")
                && !after.starts_with(char::is_alphanumeric)
                && !quoted(text, *at)
        })
        .count()
}

/// Whether a part of a list opens with a target's phrase.
fn starts_with_target(part: &str) -> bool {
    first_target(part) == Some(0)
}

/// Where the phrase of the first target begins in `text`, its count and "another" with it.
fn first_target(text: &str) -> Option<usize> {
    const BEFORE: [&str; 13] = [
        "up to",
        "another",
        "other",
        "any",
        "one",
        "two",
        "three",
        "four",
        "five",
        "X",
        "each of",
        "number of",
        "a",
    ];
    let lower = text.to_ascii_lowercase();
    let at = lower.match_indices("target").map(|(at, _)| at).find(|at| {
        let before = &lower[..*at];
        !before.ends_with(char::is_alphanumeric) && !before.ends_with("new ")
    })?;
    let mut kept = text[..at].trim_end();
    while let Some(word) = BEFORE.iter().find(|word| {
        kept.to_ascii_lowercase()
            .strip_suffix(&word.to_ascii_lowercase())
            .is_some_and(|rest| rest.is_empty() || rest.ends_with(' '))
    }) {
        kept = kept[..kept.len() - word.len()].trim_end();
    }
    Some(if kept.is_empty() { 0 } else { kept.len() + 1 })
}

/// The bytes of the event ahead of a triggered ability's effect: "When this creature enters, ".
fn event_len(text: &str) -> usize {
    if !["When ", "Whenever ", "At the "]
        .iter()
        .any(|lead| text.starts_with(lead))
    {
        return 0;
    }
    // A comma of a list ("creatures, planeswalkers, or battles") does not end the event.
    let mut from = 0;
    while let Some(at) = text[from..].find(", ") {
        let end = from + at + 2;
        let rest = &text[end..];
        let joins = |rest: &str| rest.starts_with("or ") || rest.starts_with("and ");
        let item = rest.find(", ").is_some_and(|next| {
            joins(&rest[next + 2..]) && rest[..next].split_whitespace().count() <= 2
        });
        if !joins(rest) && !item {
            return end;
        }
        from = end;
    }
    0
}

/// The question of a "may" whose words the engine lacks: "Put a +1/+1 counter on it?".
fn may_question(asked: &Asked<'_>) -> Option<String> {
    let text = asked.text?;
    let (start, end) = bytes_of(text, asked.clause?)?;
    let marked = text.get(start..end)?;
    let at = marked
        .find(" may ")
        .map(|at| at + 5)
        .or_else(|| marked.starts_with("may ").then_some(4))?;
    let (from, to) = sentence(text, start + at, start + at + 1);
    let said = text.get((start + at).max(from)..to)?;
    let said = with_chosen(&spoken_to(said, asked, &marked[..at])?, asked.chosen);
    Some(format!("{}?", cut(&capitalized(&said))))
}

/// `said` with the name of the target already `chosen` for the words that ask for one: "return Ponder from your graveyard
/// to your hand".
fn with_chosen(said: &str, chosen: Option<&str>) -> String {
    let spans = target_spans(said);
    let ([span], Some(name)) = (spans.as_slice(), chosen) else {
        return said.to_owned();
    };
    let words = &said[span.clone()];
    let phrase = said[span.start..].to_ascii_lowercase();
    // "that target's controller", "the target": the words refer back and stay.
    if !["target ", "another target ", "any target", "up to one"]
        .iter()
        .any(|lead| phrase.starts_with(lead))
    {
        return said.to_owned();
    }
    // Where it lies is said after its name: "target card from your graveyard" keeps "from your graveyard".
    let rest = [" from ", " in ", " you control", " an opponent controls"]
        .iter()
        .filter_map(|mark| words.find(mark))
        .min()
        .map_or("", |at| &words[at..]);
    let rest = if rest.starts_with(" from ") { rest } else { "" };
    format!("{}{name}{rest}{}", &said[..span.start], &said[span.end..])
}

/// The asked clause as something to do: "Put two cards from your hand on top of your library in any order.".
fn clause_question(asked: &Asked<'_>) -> Option<String> {
    let text = asked.text?;
    let (start, end) = bytes_of(text, asked.clause?)?;
    let marked = text.get(start..end)?.trim();
    if marked.contains(['\n', '\u{2022}', '"']) || !asked.own {
        return None;
    }
    let marked = marked.get(event_len(marked)..)?;
    let said = imperative(marked.trim_end_matches('.'), asked);
    // The clause says what to do only when it opens with a verb, and more than "choose a card" when it goes on.
    let verb = said.split(' ').next()?;
    (VERBS.contains(&verb) && !says_little(&said)).then(|| finish(&said))
}

/// `said` as the seat that answers reads it, `subject` being who may: the words as they are for "you", with "their"
/// read as "your" for another player; `None` when they speak of the controller as "you".
fn spoken_to(said: &str, asked: &Asked<'_>, subject: &str) -> Option<String> {
    let you = subject.to_ascii_lowercase().ends_with("you may ");
    if you {
        return asked.own.then(|| said.to_owned());
    }
    let words = |wanted: &[&str]| {
        said.split(|c: char| !c.is_alphanumeric() && c != '\'')
            .any(|word| wanted.contains(&word.to_ascii_lowercase().as_str()))
    };
    if words(&["you", "your", "them", "theirs", "they're"]) {
        return None;
    }
    Some(
        said.replace("their ", "your ")
            .replace("they control", "you control")
            .replace("they own", "you own"),
    )
}

/// `said` as something to do: "Deal 3 damage to any target" for "Lightning Bolt deals 3 damage to any target", "Gain
/// control of target creature" for "you gain control of target creature".
fn imperative(said: &str, asked: &Asked<'_>) -> String {
    let mut said = said.trim();
    for lead in [
        "Then ",
        "then ",
        "and ",
        "If you do, ",
        "When you do, ",
        "You may ",
        "you may ",
    ] {
        said = said.strip_prefix(lead).unwrap_or(said);
    }
    let lower = said.to_ascii_lowercase();
    if let Some(at) = lower.find(" deals ") {
        let subject = &said[..at];
        let name = asked.name.split([',', ' ']).next().unwrap_or_default();
        let itself = subject == asked.name
            || subject.eq_ignore_ascii_case("it")
            || (!name.is_empty() && asked.name.starts_with(subject))
            || (lower.starts_with("this ") && subject.split(' ').count() <= 2);
        if itself {
            return format!("Deal{}", &said[at + " deals".len()..]);
        }
    }
    if let Some(rest) = lower.starts_with("you ").then(|| &said[4..])
        && VERBS.contains(&capitalized(rest).split(' ').next().unwrap_or_default())
    {
        return capitalized(rest);
    }
    capitalized(said)
}

fn capitalized(text: &str) -> String {
    let mut letters = text.chars();
    letters.next().map_or_else(String::new, |first| {
        first.to_uppercase().chain(letters).collect()
    })
}

fn lower_first(text: &str) -> String {
    let mut letters = text.chars();
    letters.next().map_or_else(String::new, |first| {
        first.to_lowercase().chain(letters).collect()
    })
}

/// `text` cut at the last clause that leaves it short enough.
fn cut(text: &str) -> String {
    if text.chars().count() <= LONGEST {
        return text.to_owned();
    }
    [". ", ", ", " and ", " unless ", " until "]
        .iter()
        .flat_map(|mark| text.match_indices(mark).map(|(at, _)| at))
        .filter(|at| text[..*at].chars().count() <= LONGEST)
        .max()
        .map_or_else(|| text.to_owned(), |at| text[..at].to_owned())
}

fn finish(text: &str) -> String {
    format!("{}.", cut(text).trim_end_matches('.'))
}

/// What the cards an effect chooses are for, from the first effect after it that reads them: "to put into your hand".
fn chosen_for(asked: &Asked<'_>) -> Option<&'static str> {
    let (first, rest) = asked.effects.split_first()?;
    let Effect::Choose { bind, .. } = first else {
        return None;
    };
    rest.iter()
        .find_map(|effect| purpose(effect, bind, asked.own))
}

/// What `effect` does to the cards bound as `bind`.
fn purpose(effect: &Effect, bind: &str, own: bool) -> Option<&'static str> {
    let reads = |what: &Ref| matches!(what, Ref::Bound(name) if name == bind);
    match effect {
        Effect::Move { what, to, .. } if reads(what) => Some(match to {
            Destination::Hand if own => "to put into your hand",
            Destination::Hand => "to put into its owner's hand",
            Destination::Graveyard => "to put into the graveyard",
            Destination::Battlefield { .. } => "to put onto the battlefield",
            Destination::Library { place, .. } => match place {
                Place::Top => "to put on top of the library",
                Place::Bottom => "to put on the bottom of the library",
                _ => "to put into the library",
            },
            _ => return None,
        }),
        Effect::Exile { what, .. } if reads(what) => Some("to exile"),
        Effect::Destroy { what, .. } if reads(what) => Some("to destroy"),
        other => branches(other)
            .into_iter()
            .flatten()
            .find_map(|inner| purpose(inner, bind, own)),
    }
}

#[cfg(test)]
mod tests {
    //! Goal: a question says what happens to what is chosen, in the words of the card's clause, for every shape a clause takes (one target, a list, a trigger, an ability with a cost, a may, a choice of cards), its Yes is the verb of the clause, and a text that is not about the seat that answers keeps the decision's own words.
    use mtg_core::ids::ObjectId;
    use mtg_engine::choose::{CardsOptions, TargetOptions, YesNoOptions};
    use rstest::rstest;

    use super::*;

    fn asked<'a>(text: &'a str, marked: &str, own: bool) -> Asked<'a> {
        let at = text.find(marked).unwrap();
        let units = |to: usize| u32::try_from(text[..to].encode_utf16().count()).unwrap();
        Asked {
            text: Some(text),
            clause: Some((units(at), units(at + marked.len()))),
            name: "Fury, the Loud",
            own,
            chosen: None,
            effects: &[],
        }
    }

    fn targets() -> DecisionKind {
        DecisionKind::ChooseTargets(TargetOptions {
            source: ObjectId(1),
            spec: 0,
            legal: Vec::new(),
            min: 1,
            max: 1,
            can_cancel: false,
            wording: "target permanent".into(),
            triggered: false,
            apart: Vec::new(),
            together: None,
            total: None,
            divide: None,
            paid: Box::default(),
            mode: None,
        })
    }

    fn cards(text: &str) -> DecisionKind {
        DecisionKind::ChooseCards(CardsOptions {
            one_per_name: false,
            source: ObjectId(1),
            from: Vec::new(),
            min: 1,
            max: 1,
            text: text.into(),
            can_cancel: false,
            total: None,
            groups: Vec::new(),
            targeted: Box::default(),
        })
    }

    #[rstest]
    #[case::a_spell(
        "Destroy target artifact. Draw a card.",
        "target artifact",
        "Destroy target artifact."
    )]
    #[case::a_mode(
        "Choose two \u{2014}\n\u{2022} Draw a card.\n\u{2022} Destroy target artifact.",
        "target artifact",
        "Destroy target artifact."
    )]
    #[case::damage_by_the_card(
        "Fury deals 4 damage divided as you choose among up to four targets.",
        "up to four targets",
        "Deal 4 damage divided as you choose among up to four targets."
    )]
    #[case::damage_by_it(
        "When this creature enters, it deals 2 damage to any target.",
        "any target",
        "Deal 2 damage to any target."
    )]
    #[case::a_may(
        "You may choose new targets for target spell or ability.",
        "target spell or ability",
        "Choose new targets for target spell or ability."
    )]
    #[case::you_gain(
        "When Fury enters, you gain control of target creature.",
        "target creature",
        "Gain control of target creature."
    )]
    #[case::a_cost_ahead(
        "{1}{G}, Discard this card: Destroy target land.",
        "target land",
        "Destroy target land."
    )]
    #[case::an_event_with_a_list(
        "Whenever one or more artifacts, creatures, or lands enter, tap target creature.",
        "target creature",
        "Tap target creature."
    )]
    #[case::one_step_of_two(
        "Tap target creature, then draw a card.",
        "target creature",
        "Tap target creature."
    )]
    #[case::the_second_of_a_list(
        "Destroy target artifact, target creature, and target land.",
        "target creature",
        "Destroy target creature."
    )]
    #[case::two_with_different_parts(
        "Target creature you control fights target creature you don't control.",
        "target creature you don't control",
        "Target creature you control fights target creature you don't control: choose target creature you don't control."
    )]
    #[case::player_as_subject(
        "Target player draws two cards.",
        "Target player",
        "Target player draws two cards."
    )]
    fn a_target_is_asked_with_what_happens_to_it(
        #[case] text: &str,
        #[case] clause: &str,
        #[case] expected: &str,
    ) {
        let found = question(&targets(), &asked(text, clause, true));
        assert_eq!(found.as_deref(), Some(expected));
    }

    #[rstest]
    #[case::another_player_chooses(
        "Destroy target creature an opponent of yours controls.",
        "target creature",
        false
    )]
    #[case::in_quotes(
        "Creatures you control gain \"{T}: Tap target land.\"",
        "target land",
        true
    )]
    #[case::no_target_in_the_clause("Destroy a creature.", "a creature", true)]
    fn a_text_that_does_not_fit_keeps_the_decisions_words(
        #[case] text: &str,
        #[case] clause: &str,
        #[case] own: bool,
    ) {
        assert_eq!(question(&targets(), &asked(text, clause, own)), None);
    }

    #[rstest]
    #[case::you(
        "When Fury enters, you may put a +1/+1 counter on it.",
        "you may put a +1/+1 counter on it.",
        true,
        Some("Put a +1/+1 counter on it?")
    )]
    #[case::with_what_follows(
        "You may pay {1}. If you do, draw a card.",
        "You may pay {1}. If you do, draw a card.",
        true,
        Some("Pay {1}?")
    )]
    #[case::they(
        "That player may discard a card from their hand.",
        "That player may discard a card from their hand.",
        false,
        Some("Discard a card from your hand?")
    )]
    #[case::they_about_you(
        "That player may have you draw a card.",
        "That player may have you draw a card.",
        false,
        None
    )]
    #[case::you_is_another_player("You may draw a card.", "You may draw a card.", false, None)]
    fn a_may_without_words_is_asked_in_the_words_of_the_card(
        #[case] text: &str,
        #[case] clause: &str,
        #[case] own: bool,
        #[case] expected: Option<&str>,
    ) {
        let kind = DecisionKind::YesNo(YesNoOptions::new(ObjectId(1), String::new()));
        assert_eq!(
            question(&kind, &asked(text, clause, own)).as_deref(),
            expected
        );
    }

    #[rstest]
    #[case::from_a_zone(
        "you may return target card from your graveyard to your hand.",
        Some("Ponder"),
        "Return Ponder from your graveyard to your hand?"
    )]
    #[case::whose(
        "you may destroy target creature an opponent controls.",
        Some("Ponder"),
        "Destroy Ponder?"
    )]
    #[case::unseen("you may destroy target creature.", None, "Destroy target creature?")]
    #[case::none_in_the_clause("you may draw a card.", Some("Ponder"), "Draw a card?")]
    fn a_may_names_the_target_already_chosen(
        #[case] text: &str,
        #[case] chosen: Option<&str>,
        #[case] expected: &str,
    ) {
        let kind = DecisionKind::YesNo(YesNoOptions::new(ObjectId(1), String::new()));
        let asked = Asked {
            chosen,
            ..asked(text, text, true)
        };
        assert_eq!(question(&kind, &asked).as_deref(), Some(expected));
    }

    #[rstest]
    #[case::keyword_action(
        "When Badgermole enters, earthbend 2.",
        Some("Earthbend 2: choose target land you control.")
    )]
    #[case::activated(
        "{4}: Earthbend 2.",
        Some("Earthbend 2: choose target land you control.")
    )]
    #[case::two_sentences("Earthbend 2. Draw a card.", None)]
    #[case::named("Untap target land you control.", None)]
    fn a_target_the_text_does_not_name_is_asked_with_what_it_is_for(
        #[case] text: &str,
        #[case] expected: Option<&str>,
    ) {
        let asked = Asked {
            clause: None,
            ..asked(text, text, true)
        };
        assert_eq!(
            unnamed_target(&asked, "target land you control").as_deref(),
            expected
        );
    }

    #[rstest]
    #[case::says_what_for(
        "Choose 2 cards in your hand.",
        "Draw three cards, then put two cards from your hand on top of your library in any order.",
        "put two cards from your hand on top of your library in any order",
        Some("Put two cards from your hand on top of your library in any order.")
    )]
    #[case::the_decision_says_it(
        "Discard a card.",
        "Draw a card, then discard a card.",
        "discard a card",
        None
    )]
    #[case::the_clause_says_no_more("Choose a card.", "Choose a card.", "Choose a card.", None)]
    #[case::the_clause_does_nothing(
        "Choose a creature.",
        "Creatures get +1/+1.",
        "Creatures get +1/+1.",
        None
    )]
    fn a_choice_of_cards_says_what_happens_to_them(
        #[case] engine: &str,
        #[case] text: &str,
        #[case] clause: &str,
        #[case] expected: Option<&str>,
    ) {
        assert_eq!(
            question(&cards(engine), &asked(text, clause, true)).as_deref(),
            expected
        );
    }

    #[rstest]
    #[case("Draw a card?", Some("Draw a card"))]
    #[case("Pay {2}?", Some("Pay {2}"))]
    #[case(
        "Exile two creature cards from an opponent's graveyard and gain 3 life?",
        Some("Exile")
    )]
    #[case("Put Serra Angel on top? No puts it under.", None)]
    #[case("Is the number odd?", None)]
    #[case("", None)]
    fn yes_is_the_verb_of_the_question(#[case] question: &str, #[case] expected: Option<&str>) {
        assert_eq!(yes_label(question).as_deref(), expected);
    }

    /// Every question and label fits the panel, whatever the card says, and none cuts a word or panics on wide letters.
    #[test]
    fn a_long_sentence_is_cut_at_a_clause() {
        let long =
            "destroy target creature, then \u{c6}ther ".to_owned() + &"and exile it, ".repeat(60);
        for text in [long.clone(), format!("{long}.")] {
            let found = question(&targets(), &asked(&text, "target creature", true)).unwrap();
            assert!(found.chars().count() <= LONGEST + 1, "{found}");
        }
    }
}
