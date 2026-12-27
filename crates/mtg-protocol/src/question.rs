//! The question of a decision in the words of the card: what happens to what is chosen, and Yes as the verb of the
//! clause (`docs/ui-design.md`, Flows of several steps, rule 6).
//!
//! The words come from the asked clause of the rules text the seat already reads (`AskingView.text`), so a question
//! names nothing the text does not; a question of the engine that says what happens is kept as it is.

use mtg_cards::effect::{Destination, Effect, Place, branches};
use mtg_cards::refs::Ref;
use mtg_cards::value::Condition;
use mtg_engine::DecisionKind;
use mtg_engine::choose::CardsOptions;

use crate::consequence;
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
    /// The names of the objects the spell or ability targets as one list ("Serra Angel and Craw Wurm"), as the seat
    /// reads them, and whether it is more than one.
    pub(crate) chosen: Option<(&'a str, bool)>,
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
        DecisionKind::ChooseCards(options) if says_little(&options.text) => parted(options, asked)
            .or_else(|| clause_question(asked))
            .or_else(|| {
                let purpose = chosen_for(asked)?;
                let text = options.text.trim_end_matches('.');
                (!text.is_empty()).then(|| format!("{text} {purpose}."))
            }),
        DecisionKind::ChooseOption(options) if says_little(&options.text) => clause_question(asked),
        DecisionKind::ChooseOption(options) if options.text == "Choose an opponent." => {
            consequence::opponent(asked.effects)
        }
        DecisionKind::ChooseNumber(options) if says_little(&options.text) => clause_question(asked),
        _ => None,
    }
}

/// The question of a spell or ability called `name` that gets another target of `wording`, or `keeps` the one it has.
pub(crate) fn new_target(name: &str, wording: &str, keeps: bool) -> String {
    let or_keep = if keeps {
        ", or keep the one it has"
    } else {
        ""
    };
    format!("Choose a new target for {name}: {wording}{or_keep}.")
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

/// `said` with the names of the targets already `chosen` for the words that ask for them: "return Ponder from your
/// graveyard to your hand", "put Serra Angel and Craw Wurm onto the battlefield".
fn with_chosen(said: &str, chosen: Option<(&str, bool)>) -> String {
    let spans = target_spans(said);
    let ([span], Some((name, several))) = (spans.as_slice(), chosen) else {
        return said.to_owned();
    };
    let words = &said[span.clone()];
    let phrase = said[span.start..].to_ascii_lowercase();
    // "that target's controller", "the target": the words refer back and stay.
    let leads = [
        "target ",
        "another target ",
        "any target",
        "up to ",
        "any number of target ",
    ];
    if !leads.iter().any(|lead| phrase.starts_with(lead)) {
        return said.to_owned();
    }
    // Where it lies is said after its name: "target card from your graveyard" keeps "from your graveyard".
    let rest = [" from ", " in ", " you control", " an opponent controls"]
        .iter()
        .filter_map(|mark| words.find(mark))
        .min()
        .map_or("", |at| &words[at..]);
    // Several cards may lie in the graveyards of several players ("from that player's graveyard").
    let rest = if rest.starts_with(" from ") && !several {
        rest
    } else {
        ""
    };
    let after = if rest.is_empty() {
        &said[span.end + other_kinds(&said[span.end..])..]
    } else {
        &said[span.end..]
    };
    format!("{}{name}{rest}{after}", &said[..span.start])
}

/// The kinds of things a target can be, as a text lists them ("target artifact, creature, or enchantment").
const KINDS: [&str; 10] = [
    "artifact",
    "battle",
    "creature",
    "enchantment",
    "land",
    "permanent",
    "planeswalker",
    "player",
    "spell",
    "vehicle",
];

/// How many bytes of `after`, the words after a target's first kind, list further kinds: " or enchantment".
fn other_kinds(after: &str) -> usize {
    let mut read = 0;
    let mut kinds = 0;
    while let Some(rest) = [", or ", " or ", ", "]
        .iter()
        .find_map(|joint| after[read..].strip_prefix(joint))
    {
        let word = rest
            .split(|letter: char| !letter.is_alphanumeric())
            .next()
            .unwrap_or_default();
        if !KINDS.contains(&word.to_ascii_lowercase().as_str()) {
            break;
        }
        read = after.len() - rest.len() + word.len();
        kinds = read;
    }
    kinds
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

/// The question of a choice that parts cards in two: "Choose a card to put onto the battlefield; the other goes to your
/// hand.", or, when a later choice decides what happens to either part, that they are split in two piles.
fn parted(options: &CardsOptions, asked: &Asked<'_>) -> Option<String> {
    let (first, rest) = asked.effects.split_first()?;
    let Effect::Choose {
        bind,
        rest_as: Some(others),
        ..
    } = first
    else {
        return None;
    };
    let lands = |name: &str| rest.iter().find_map(|effect| moved_to(effect, name));
    let hides = |name: &str| {
        rest.iter().any(|effect| {
            matches!(effect, Effect::ExileHidden { what: Ref::Bound(what), .. } if what == name)
        })
    };
    // Hideaway: what is chosen lies face down in exile.
    if hides(bind) {
        let head = match (options.min, options.max) {
            (1, 1) => "Choose a card".to_owned(),
            (0, max) => format!("Choose up to {max} cards"),
            (_, max) => format!("Choose {max} cards"),
        };
        return Some(
            match lands(others).and_then(|left| place(left, asked.own)) {
                Some(left) => format!("{head} to exile face down; the rest go {left}."),
                None => format!("{head} to exile face down."),
            },
        );
    }
    match (lands(bind), lands(others)) {
        (Some(chosen), Some(left)) => {
            let text = options.text.trim_end_matches('.');
            let head = if options.max == 1 {
                "Choose a card"
            } else {
                text
            };
            let goes = if u32::try_from(options.from.len())
                .is_ok_and(|offered| offered == options.max + 1)
                && options.min == options.max
            {
                "the other goes"
            } else {
                "the rest go"
            };
            Some(format!(
                "{head} to put {}; {goes} {}.",
                place(chosen, asked.own)?,
                place(left, asked.own)?
            ))
        }
        (None, None)
            if options.min == 0 && u32::try_from(options.from.len()) == Ok(options.max) =>
        {
            let [Effect::May { .. }, ..] = rest else {
                return None;
            };
            Some("Split these cards into two piles: choose the cards of one pile.".to_owned())
        }
        _ => None,
    }
}

/// Where the cards an `Effect::Choose` picks go and where the others go, when `effects` opens with one that parts them.
pub(crate) fn places(effects: &[Effect], own: bool) -> Option<[&'static str; 2]> {
    let (first, rest) = effects.split_first()?;
    let Effect::Choose {
        bind,
        rest_as: Some(others),
        ..
    } = first
    else {
        return None;
    };
    let lands = |name: &str| rest.iter().find_map(|effect| moved_to(effect, name));
    Some([place(lands(bind)?, own)?, place(lands(others)?, own)?])
}

/// What No does with a card that may be cast now and otherwise goes elsewhere (discover): "Put it into your hand".
pub(crate) fn uncast(effects: &[Effect], own: bool) -> Option<String> {
    let [
        Effect::CastFromZone {
            what: Ref::Bound(card),
            otherwise,
            ..
        },
        ..,
    ] = effects
    else {
        return None;
    };
    let to = otherwise.iter().find_map(|effect| moved_to(effect, card))?;
    Some(format!("Put it {}", place(to, own)?))
}

/// The question of a "may" that takes one of two piles, with the names both are bound under, that of Yes first: "Which
/// pile do you put into your hand? The other goes into the graveyard." `None` unless No does the same the other way round.
pub(crate) fn piles(effects: &[Effect], own: bool) -> Option<(String, &str, &str)> {
    let [
        Effect::May { effects: yes, .. },
        Effect::If {
            condition: Condition::Not(declined),
            then: no,
            ..
        },
        ..,
    ] = effects
    else {
        return None;
    };
    let (taken, other) = match (yes.as_slice(), &**declined) {
        (
            [
                Effect::Move {
                    what: Ref::Bound(taken),
                    ..
                },
                Effect::Move {
                    what: Ref::Bound(other),
                    ..
                },
            ],
            Condition::Performed,
        ) => (taken.as_str(), other.as_str()),
        _ => return None,
    };
    let to = |effects: &[Effect], name: &str| {
        effects
            .iter()
            .find_map(|effect| moved_to(effect, name))
            .and_then(|to| place(to, own))
    };
    let (first, second) = (to(yes, taken)?, to(yes, other)?);
    if first == second || to(no, other)? != first || to(no, taken)? != second {
        return None;
    }
    let question = format!("Which pile do you put {first}? The other goes {second}.");
    Some((question, taken, other))
}

/// The cards of a pile, by name while they can be seen: "Opt, Forest", "3 face-down cards", "No cards".
pub(crate) fn pile_words(cards: impl Iterator<Item = Option<String>>) -> String {
    let cards: Vec<Option<String>> = cards.collect();
    let hidden = cards.iter().filter(|card| card.is_none()).count();
    let mut words: Vec<String> = cards.into_iter().flatten().collect();
    match hidden {
        0 if words.is_empty() => words.push("No cards".to_owned()),
        0 => {}
        1 => words.push("1 face-down card".to_owned()),
        _ => words.push(format!("{hidden} face-down cards")),
    }
    words.join(", ")
}

/// Where `effect` itself moves the cards bound as `bind`.
fn moved_to<'a>(effect: &'a Effect, bind: &str) -> Option<&'a Destination> {
    match effect {
        Effect::Move {
            what: Ref::Bound(name),
            to,
            ..
        } if name == bind => Some(to),
        _ => None,
    }
}

/// The place `to` names, after "put" or "goes": "into your hand", "onto the battlefield tapped".
fn place(to: &Destination, own: bool) -> Option<&'static str> {
    Some(match to {
        Destination::Hand if own => "into your hand",
        Destination::Hand => "into its owner's hand",
        Destination::Graveyard => "into the graveyard",
        Destination::Battlefield { tapped: true, .. } => "onto the battlefield tapped",
        Destination::Battlefield { .. } => "onto the battlefield",
        Destination::Library { place, .. } => match place {
            Place::Top => "on top of the library",
            Place::Bottom => "on the bottom of the library",
            _ => "into the library",
        },
        _ => return None,
    })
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
    use mtg_engine::choose::{TargetOptions, YesNoOptions};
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
            keeps: false,
            ce7_why: None,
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
        Some(("Ponder", false)),
        "Return Ponder from your graveyard to your hand?"
    )]
    #[case::whose(
        "you may destroy target creature an opponent controls.",
        Some(("Ponder", false)),
        "Destroy Ponder?"
    )]
    #[case::unseen("you may destroy target creature.", None, "Destroy target creature?")]
    #[case::one_of_two_kinds(
        "you may destroy target artifact or enchantment.",
        Some(("Sol Ring", false)),
        "Destroy Sol Ring?"
    )]
    #[case::one_of_three_kinds(
        "you may exile target artifact, creature, or enchantment until ~ leaves the battlefield.",
        Some(("Sol Ring", false)),
        "Exile Sol Ring until ~ leaves the battlefield?"
    )]
    #[case::another_thing_to_do(
        "you may tap target creature or draw a card.",
        Some(("Bear", false)),
        "Tap Bear or draw a card?"
    )]
    #[case::none_in_the_clause("you may draw a card.", Some(("Ponder", false)), "Draw a card?")]
    #[case::one_for_each_player(
        "for each opponent, you may put up to one target creature card from that player's graveyard onto the battlefield under your control.",
        Some(("Serra Angel, Craw Wurm and Hill Giant", true)),
        "Put Serra Angel, Craw Wurm and Hill Giant onto the battlefield under your control?"
    )]
    #[case::up_to_two(
        "you may tap up to two target creatures.",
        Some(("Bear and Elf", true)),
        "Tap Bear and Elf?"
    )]
    #[case::any_number(
        "you may untap any number of target creatures.",
        Some(("Bear and Elf", true)),
        "Untap Bear and Elf?"
    )]
    fn a_may_names_the_target_already_chosen(
        #[case] text: &str,
        #[case] chosen: Option<(&str, bool)>,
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

    /// A choice of `max` of `of` cards, `least` at least, and the effects from it on.
    #[rstest]
    #[case::one_and_the_other(
        (1, 1, 2),
        r#"[{"Move":{"what":{"Bound":"a"},"to":{"Battlefield":{"tapped":true}}}},{"Move":{"what":{"Bound":"b"},"to":"Hand"}}]"#,
        Some("Choose a card to put onto the battlefield tapped; the other goes into your hand.")
    )]
    #[case::one_and_the_rest(
        (1, 1, 3),
        r#"[{"Move":{"what":{"Bound":"a"},"to":"Hand"}},{"Move":{"what":{"Bound":"b"},"to":"Graveyard"}}]"#,
        Some("Choose a card to put into your hand; the rest go into the graveyard.")
    )]
    #[case::two_and_the_rest(
        (2, 2, 5),
        r#"[{"Move":{"what":{"Bound":"a"},"to":"Hand"}},{"Move":{"what":{"Bound":"b"},"to":{"Library":{"place":"Bottom"}}}}]"#,
        Some("Choose 2 cards to put into your hand; the rest go on the bottom of the library.")
    )]
    #[case::one_hidden_in_exile(
        (1, 1, 4),
        r#"[{"ExileHidden":{"what":{"Bound":"a"}}},{"Move":{"what":{"Bound":"b"},"to":{"Library":{"place":"Bottom"}}}}]"#,
        Some("Choose a card to exile face down; the rest go on the bottom of the library.")
    )]
    #[case::two_hidden_in_exile(
        (2, 2, 4),
        r#"[{"ExileHidden":{"what":{"Bound":"a"}}}]"#,
        Some("Choose 2 cards to exile face down.")
    )]
    #[case::one_part_stays((1, 1, 2), r#"[{"Move":{"what":{"Bound":"a"},"to":"Hand"}}]"#, None)]
    #[case::nothing_moves((1, 1, 2), r#"[{"GainLife":{"who":"You","amount":1}}]"#, None)]
    fn a_choice_that_parts_cards_says_where_both_parts_go(
        #[case] (min, max, of): (u32, u32, u32),
        #[case] then: &str,
        #[case] expected: Option<&str>,
    ) {
        let text = if max == 1 {
            "Choose a card.".to_owned()
        } else {
            format!("Choose {max} cards.")
        };
        let DecisionKind::ChooseCards(options) = cards(&text) else {
            unreachable!()
        };
        let options = CardsOptions {
            min,
            max,
            from: (0..u64::from(of)).map(ObjectId).collect(),
            ..options
        };
        let mut effects: Vec<Effect> =
            serde_json::from_str(r#"[{"Choose":{"from":{"Bound":"top"},"as":"a","rest_as":"b"}}]"#)
                .unwrap();
        effects.extend(serde_json::from_str::<Vec<Effect>>(then).unwrap());
        let asked = Asked {
            effects: &effects,
            ..asked("Look at them.", "Look", true)
        };
        assert_eq!(parted(&options, &asked).as_deref(), expected);
    }

    #[rstest]
    #[case::to_the_hand(true, Some("Put it into your hand"))]
    #[case::nothing_of_its_own(false, None)]
    fn a_card_not_cast_says_where_it_goes(#[case] elsewhere: bool, #[case] expected: Option<&str>) {
        let mut effects = mtg_cards::effect::discover(mtg_cards::value::Amount::one());
        for effect in &mut effects {
            if let Effect::CastFromZone { otherwise, .. } = effect
                && !elsewhere
            {
                otherwise.clear();
            }
        }
        let at = effects
            .iter()
            .position(|effect| matches!(effect, Effect::CastFromZone { .. }))
            .unwrap();
        assert_eq!(uncast(&effects[at..], true).as_deref(), expected);
    }

    #[rstest]
    #[case::fact_or_fiction(
        "b",
        "a",
        Some("Which pile do you put into your hand? The other goes into the graveyard.")
    )]
    #[case::no_does_the_same("a", "b", None)]
    fn a_may_that_takes_one_of_two_piles_asks_which(
        #[case] kept: &str,
        #[case] left: &str,
        #[case] expected: Option<&str>,
    ) {
        let moves = |hand: &str, graveyard: &str| {
            format!(
                r#"[{{"Move":{{"what":{{"Bound":"{hand}"}},"to":"Hand"}}}},{{"Move":{{"what":{{"Bound":"{graveyard}"}},"to":"Graveyard"}}}}]"#
            )
        };
        let effects: Vec<Effect> = serde_json::from_str(&format!(
            r#"[{{"May":{{"effects":{}}}}},{{"If":{{"condition":{{"Not":"Performed"}},"then":{}}}}}]"#,
            moves("a", "b"),
            moves(kept, left)
        ))
        .unwrap();
        let found = piles(&effects, true);
        assert_eq!(found.as_ref().map(|(text, ..)| text.as_str()), expected);
        assert!(found.is_none_or(|(_, taken, other)| (taken, other) == ("a", "b")));
    }

    #[rstest]
    #[case::none(&[], "No cards")]
    #[case::seen(&[Some("Opt"), Some("Forest")], "Opt, Forest")]
    #[case::one_hidden(&[None], "1 face-down card")]
    #[case::some_hidden(&[Some("Opt"), None, None], "Opt, 2 face-down cards")]
    fn a_pile_is_the_names_that_can_be_seen(#[case] cards: &[Option<&str>], #[case] words: &str) {
        let cards = cards.iter().map(|card| card.map(str::to_owned));
        assert_eq!(pile_words(cards), words);
    }

    #[rstest]
    #[case::the_target_must_change(false, "Choose a new target for Bolt: any target.")]
    #[case::the_target_may_stay(
        true,
        "Choose a new target for Bolt: any target, or keep the one it has."
    )]
    fn a_new_target_says_whether_the_old_one_may_stay(#[case] keeps: bool, #[case] expected: &str) {
        assert_eq!(new_target("Bolt", "any target", keeps), expected);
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
