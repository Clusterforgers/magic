//! The question of a decision in the words of the card: what happens to what is chosen, and Yes as the verb of the
//! clause (`docs/ui-design.md`, Flows of several steps, rule 6).
//!
//! The words come from the asked clause of the rules text the seat already reads (`AskingView.text`), so a question
//! names nothing the text does not; a question of the engine that says what happens is kept as it is.

use std::borrow::Cow;

use mtg_cards::cost::CostItem;
use mtg_cards::effect::{Destination, Effect, Place, branches};
use mtg_cards::modify::{GameRule, Modification};
use mtg_cards::refs::{Pred, Ref};
use mtg_cards::trigger::{ReplaceBy, ReplaceWhen};
use mtg_cards::value::{Amount, Condition};
use mtg_engine::DecisionKind;
use mtg_engine::choose::CardsOptions;

use crate::consequence;
use crate::wording::target_spans;

/// The longest question; a longer sentence of the card is cut at a clause.
const LONGEST: usize = 150;

/// The longest words of a button that stands beside another in the narrowest home, in letters.
const LONGEST_LABEL: usize = 16;

/// The longest words for what an ability does behind the cost that is paid for it, in letters.
const LONGEST_PAID: usize = 100;

/// The words a cost opens with that takes cards.
const COSTS: [&str; 14] = [
    "Sacrifice",
    "Discard",
    "Exile",
    "Reveal",
    "Tap",
    "Untap",
    "Return",
    "Put",
    "Remove",
    "Blight",
    "Behold",
    "Unattach",
    "Collect",
    "Choose",
];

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
    /// Who the "you" of the text is, as the seat that answers reads it: "you", else "seat 2".
    pub(crate) you: &'a str,
    /// The names of the objects the spell or ability targets as one list ("Serra Angel and Craw Wurm"), as the seat
    /// reads them, and whether it is more than one.
    pub(crate) chosen: Option<(&'a str, bool)>,
    /// The effects that run after the asking one, for what a chosen card is for; the asking one first.
    pub(crate) effects: &'a [Effect],
    /// The effects that run once the list the asking one stands in is done, the nearest list first: a choice made for each
    /// player in turn is read after the last of them.
    pub(crate) later: Vec<&'a Effect>,
    /// What a card chosen before the spell or ability is on the stack pays for.
    pub(crate) pays: Option<Pays>,
}

/// What a cost paid in an announcement is for.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Pays {
    /// The spell being cast.
    Spell,
    /// The activated ability `Asked::text` holds.
    Ability,
}

/// The question of `kind` when the card says more than the decision does; `None` keeps the decision's own words.
pub(crate) fn question(kind: &DecisionKind, asked: &Asked<'_>) -> Option<String> {
    match kind {
        DecisionKind::ChooseTargets(options) if asked.own => {
            target_question(asked).or_else(|| unnamed_target(asked, &options.wording))
        }
        DecisionKind::YesNo(options)
            if options.text.is_empty() || tells_first_step(&options.text) =>
        {
            may_question(asked)
        }
        DecisionKind::ChooseCards(options) if asked.pays.is_some() => {
            paid_question(&options.text, asked)
        }
        DecisionKind::ChooseCards(options) if says_little(&options.text) => parted(options, asked)
            .or_else(|| clause_question(asked))
            .or_else(|| {
                let purpose = chosen_for(asked)?;
                let text = options.text.trim_end_matches('.');
                (!text.is_empty()).then(|| format!("{text} {purpose}."))
            }),
        DecisionKind::ChooseOption(options)
            if options.text == "Choose how to cast it." && !asked.name.is_empty() =>
        {
            Some(format!("Choose how to cast {}.", asked.name))
        }
        DecisionKind::ChooseOption(options) if says_little(&options.text) => clause_question(asked),
        DecisionKind::ChooseOption(options) if options.text == "Choose an opponent." => {
            consequence::opponent(asked.effects)
        }
        DecisionKind::ChooseNumber(options) if options.text == "Choose a value for X." => {
            x_question(asked)
        }
        DecisionKind::YesNo(options) if options.text == "Repeat this process?" => {
            repeat_question(asked)
        }
        DecisionKind::ChooseNumber(options) => times_question(&options.text).or_else(|| {
            says_little(&options.text)
                .then(|| clause_question(asked))
                .flatten()
        }),
        _ => None,
    }
}

/// Whether the engine's words tell only the first step of a "you may" about a library: the words of the card go on.
fn tells_first_step(text: &str) -> bool {
    [
        "Search your library for ",
        "Look at the top ",
        "Exile the top ",
        "Put that card ",
    ]
    .iter()
    .any(|start| text.starts_with(start))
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
    // What it leads to stands in the question: "Pay 2 life so that Steam Vents enters untapped?".
    let whole = whole
        .split_once(" so that ")
        .map_or(whole, |(lead, _)| lead);
    if fits(whole) {
        return Some(whole.to_owned());
    }
    // "Have its controller draw a card" says nothing by its verb.
    Some(if verb == "Have" { "Do it" } else { verb }.to_owned())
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
    // "Choose up to 2 lands." says how many, not what for.
    let text = &text.trim().replace(" up to ", " ");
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
        .find_map(|(at, mark)| match mark {
            "." => period(text, at),
            _ => Some(at + mark.len()),
        })
        .unwrap_or(0);
    let to = text[end..]
        .match_indices(['.', '\n'])
        .map(|(at, mark)| (end + at, mark))
        .find_map(|(at, mark)| match mark {
            // Without its period, but with the quote it closes.
            "." => period(text, at).map(|after| if after == at + 1 { at } else { after }),
            _ => Some(at),
        })
        .unwrap_or(text.len());
    let lead = text[from..start].len() - text[from..start].trim_start().len();
    (from + lead, to)
}

/// Where the sentence the period at `at` ends is over: after it, or after the quote it closes (`... with "{T}: Add {G}." Then
/// ...`); `None` for a period inside a sentence.
fn period(text: &str, at: usize) -> Option<usize> {
    if !quoted(text, at) {
        let next = text[at + 1..].chars().next();
        return next.is_none_or(char::is_whitespace).then_some(at + 1);
    }
    let rest = text[at + 1..].strip_prefix('"')?;
    // `Say "It's the . . ." and the name of a card.` goes on.
    let next = rest.trim_start().chars().next();
    let over = next.is_none_or(|next| next.is_uppercase() || next == '\u{2022}');
    let apart = rest.is_empty() || rest.starts_with(char::is_whitespace);
    (over && apart).then_some(at + 2)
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
    from += event_len(&text[from..start], asked.name);
    // One step of several: "Tap target artifact, then draw a card".
    if let Some(at) = text[from..start].rfind(", then ") {
        from += at + ", then ".len();
    }
    if let Some(at) = text[end..to].find(", then ") {
        to = end + at;
    }
    let said = text.get(from..to)?;
    let named = first_target_deals(&text[..from], said);
    let said = named.as_deref().unwrap_or(said);
    let first = first_target(said)?;
    let others = target_count(said);
    if others < 2 {
        return Some(finish(&imperative(said, asked)));
    }
    // "Destroy target artifact, target creature, and target land": each is asked with the verb they share.
    let lead = &said[..first];
    let own_at = start - from;
    let list = named.is_none()
        && own_at >= first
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
    // What to choose stands first: a narrow dock cuts the end of a long question.
    Some(format!(
        "Choose {}. {}",
        lower_first(phrase),
        finish(&imperative(said, asked))
    ))
}

/// `said` with the target before it named, where it is that one that deals the damage: "Put a +1/+1 counter on target
/// creature you control. It deals damage equal to its power to target creature you don't control." asks for its second target
/// as "The creature you chose deals damage equal to its power to target creature you don't control.".
fn first_target_deals(before: &str, said: &str) -> Option<String> {
    let line = before.rsplit('\n').next()?;
    let deals = ["It deals ", "Then it deals ", "it deals "]
        .iter()
        .find_map(|lead| said.strip_prefix(lead))?;
    let what = if line[first_target(line)?..]
        .to_ascii_lowercase()
        .contains("target creature")
    {
        "creature"
    } else {
        "target"
    };
    Some(format!("The {what} you chose deals {deals}"))
}

/// How the cost of crewing and saddling starts.
const CREWS: &str = "Tap any number of other untapped creatures";

/// The question for the cards a cost takes with what is paid with them: "Sacrifice a creature to cast Fling.", "Sacrifice a
/// creature to scry 1.", "Discard a card so that Wild Mongrel gets +1/+1 until end of turn.".
fn paid_question(text: &str, asked: &Asked<'_>) -> Option<String> {
    let (cost, more) = match text.match_indices(". ").find(|(at, _)| !quoted(text, *at)) {
        Some((at, _)) => (&text[..at], &text[at + 1..]),
        None => (text.trim_end_matches('.'), ""),
    };
    if !COSTS.contains(&cost.split(' ').next()?) || cost.contains(" to cast ") {
        return None;
    }
    // Crewing and saddling come without words of a card: the creatures that can be tapped are lit, so the rest is short.
    if let Some(power) = cost.strip_prefix(CREWS).filter(|_| !asked.name.is_empty()) {
        let crews = format!("Tap other creatures{power} to use {}", asked.name);
        return Some(format!("{}{more}", finish(&crews)));
    }
    let what = match asked.pays? {
        Pays::Spell if asked.name.is_empty() => return None,
        Pays::Spell => format!("to cast {}", asked.name),
        Pays::Ability => paid_effect(asked).or_else(|| {
            (!asked.name.is_empty()).then(|| format!("to use the ability of {}", asked.name))
        })?,
    };
    // What cannot be chosen, and why, stands after it.
    Some(format!("{}{more}", finish(&format!("{cost} {what}"))))
}

/// What the activated ability a cost is paid for does, after the words of the cost: "to scry 1", "so that each opponent
/// loses 1 life"; `None` where its first sentence says too little or too much for a question.
fn paid_effect(asked: &Asked<'_>) -> Option<String> {
    let text = asked.text?;
    let (at, _) = text
        .match_indices(": ")
        .find(|(at, _)| !quoted(text, *at))?;
    let from = at + 2;
    let (_, to) = sentence(text, from, from);
    let said = imperative(&text[from..to], asked);
    if said.contains(['\u{2014}', '\u{2022}', '"']) || said.chars().count() > LONGEST_PAID {
        return None;
    }
    let opens = said.split([' ', ',']).next()?;
    if VERBS.contains(&opens) {
        let whole = with_the_rest(&text[to..], &said, asked).unwrap_or(said);
        return Some(format!("to {}", lower_first(&whole)));
    }
    if ["If", "When", "Whenever", "Until", "As", "Choose", "For"].contains(&opens) {
        return None;
    }
    // Only what opens with a common word is said in small letters; a name keeps its capital.
    let common = [
        "Target",
        "This",
        "Each",
        "Another",
        "Up",
        "All",
        "Creatures",
        "Any",
        "The",
        "It",
    ];
    let said = if common.contains(&opens) {
        lower_first(&said)
    } else {
        said
    };
    Some(format!("so that {said}"))
}

/// `said`, the first sentence of what a cost pays for, with the sentences after it in `rest`: "Gain 1 life and draw a
/// card". `None` where there is none, or one that is no act of its own or makes the question too long.
fn with_the_rest(rest: &str, said: &str, asked: &Asked<'_>) -> Option<String> {
    let line = rest.split('\n').next()?;
    let mut acts = vec![said.to_owned()];
    let mut at = line.find(". ")? + 2;
    while let Some(next) = line.get(at..).filter(|next| !next.trim().is_empty()) {
        let (_, end) = sentence(next, 0, 0);
        let act = imperative(&next[..end], asked);
        // What can be done and when, and what hangs on an answer, are no part of what is paid for.
        if !VERBS.contains(&act.split(' ').next()?)
            || act.contains([',', ':', '"'])
            || next.starts_with("If ")
            || next.starts_with("You may ")
        {
            return None;
        }
        acts.push(lower_first(&act));
        at += (end + 2).min(next.len());
    }
    let last = acts.pop().filter(|_| !acts.is_empty())?;
    let whole = match acts.as_slice() {
        [one] if !one.contains(" and ") => format!("{one} and {last}"),
        [one] => format!("{one}, then {last}"),
        several => format!("{}, and {last}", several.join(", ")),
    };
    (whole.chars().count() <= LONGEST_PAID).then_some(whole)
}

/// The question of a process that may be done again: "Repeat: reveal the top card of your library?".
fn repeat_question(asked: &Asked<'_>) -> Option<String> {
    // A process that opens with a payment says what it costs: "Pay {B} to repeat this process?".
    let process = asked.effects.iter().find_map(|effect| match effect {
        Effect::RepeatWhile { effects, .. } => effects.first(),
        _ => None,
    });
    if let Some(Effect::Pay { cost, .. }) = process
        && let Some(cost) =
            mtg_cards::compile::render_cost(cost).filter(|cost| cost.starts_with('{'))
    {
        return Some(format!("Pay {cost} to repeat this process?"));
    }
    let text = asked.text?;
    let from = bytes_of(text, asked.clause?)?.0;
    let (from, to) = sentence(text, from, from);
    let from = from + event_len(&text[from..to], asked.name);
    let said = imperative(&text[from..to], asked);
    let said = lower_first(&said);
    let said = said.strip_prefix("you may ").unwrap_or(&said);
    (!said.is_empty() && !said.contains("this process"))
        .then(|| format!("Repeat: {}?", said.trim_end_matches(['.', ' '])))
}

/// The question how often a cost is paid that is something to do: "How many times do you sacrifice a creature?".
fn times_question(text: &str) -> Option<String> {
    let cost = text
        .strip_prefix("Choose how many times to pay ")?
        .trim_end_matches('.');
    VERBS
        .contains(&cost.split(' ').next()?)
        .then(|| format!("How many times do you {}?", lower_first(cost)))
}

/// The question for the X of a spell or ability with what the card does with it: "Choose X: destroy X target artifacts.".
fn x_question(asked: &Asked<'_>) -> Option<String> {
    let text = asked.text?;
    let mut said = text.match_indices('X').map(|(at, _)| at).filter(|at| {
        let near = |letter: Option<char>| letter.is_some_and(|c| c.is_alphanumeric() || c == '\'');
        !quoted(text, *at)
            && !near(text[..*at].chars().next_back())
            && !near(text[at + 1..].chars().next())
            && !text[..*at].ends_with('{')
            && !text[..*at].ends_with("where ")
    });
    // A cost says X first ("{X}, Discard X cards: …", "−X: …"): what the X does stands after it.
    let first = said.next()?;
    let at = if text[first..].contains(": ") {
        said.find(|at| text[first..*at].contains(": "))
            .unwrap_or(first)
    } else {
        first
    };
    let (mut from, to) = sentence(text, at, at + 1);
    if let Some(cost) = text[from..at].rfind(": ") {
        from += cost + 2;
    }
    from += event_len(&text[from..at], asked.name);
    let said = imperative(&text[from..to], asked);
    Some(finish(&format!(
        "Choose X: {}",
        after_colon(&said, asked.name)
    )))
}

/// `text` with only the modes `chosen` of its list, by their place in it; `None` for a text that lists none and while none
/// is chosen.
pub(crate) fn of_modes(text: &str, chosen: &[usize]) -> Option<String> {
    let listed = |line: &&str| line.trim_start().starts_with('\u{2022}');
    if chosen.is_empty() || !text.lines().any(|line| listed(&line)) {
        return None;
    }
    let mut place = 0;
    let kept: Vec<&str> = text
        .lines()
        .filter(|line| {
            if !listed(line) {
                return true;
            }
            place += 1;
            chosen.contains(&(place - 1))
        })
        .collect();
    Some(kept.join("\n"))
}

/// What a line that states an additional cost of the spell `name` has its caster do: "pay X life".
fn additional_cost<'a>(line: &'a str, name: &str) -> Option<&'a str> {
    // An ability word may stand before it: "Frenzied Metabolism — As an additional cost to cast this spell, …".
    let line = line
        .split_once(" \u{2014} ")
        .map_or(line, |(_, after)| after);
    line.strip_prefix("As an additional cost to cast ")?
        .trim_start_matches("this spell")
        .trim_start_matches(name)
        .strip_prefix(", ")
        .map(|cost| cost.trim_end_matches(['.', ' ']))
}

/// Whether `text` reads X as a number of its own, outside mana symbols and the loyalty a planeswalker loses.
fn counts_x(text: &str) -> bool {
    text.match_indices('X').any(|(at, _)| {
        let before = text[..at].chars().next_back();
        let after = text[at + 1..].chars().next();
        !before.is_some_and(|c| c.is_alphanumeric() || "{\u{2212}-+/'".contains(c))
            && !after.is_some_and(|c| c.is_alphanumeric() || "}/'".contains(c))
    })
}

/// What X costs beside mana as the additional cost one of the `lines` of the spell `name` states: "pay X life", and
/// "sacrifice X creatures" of a printed "you may sacrifice any number of creatures", whose number is the X asked for.
pub(crate) fn x_paid_for_spell(lines: &[String], name: &str) -> Option<String> {
    let paid = |cost: &str| {
        let Some(may) = cost.strip_prefix("you may ") else {
            return counts_x(cost).then(|| cost.to_owned());
        };
        // "This spell costs {1} less to cast for each permanent sacrificed this way." is what X is paid for.
        let (pays, buys) = may.split_once(". ").unwrap_or((may, ""));
        let pays = pays
            .contains("any number of ")
            .then(|| pays.replacen("any number of ", "X ", 1))?;
        Some(match buys {
            "" => pays,
            _ => format!("{pays}; {}", after_colon(buys, name)),
        })
    };
    lines
        .iter()
        .filter_map(|line| additional_cost(line, name))
        .find_map(paid)
}

/// What X costs beside mana in the cost of the activated ability `text`: "sacrifice X Squirrels".
pub(crate) fn x_paid_for_ability(text: &str) -> Option<String> {
    let (cost, _) = text.split_once(": ")?;
    cost.split(", ")
        .find(|part| counts_x(part) && !quoted(text, cost.len()))
        .map(lower_first)
}

/// The question for X with what X costs before what it does: "Choose X: pay X life; all creatures get -X/-X until end of
/// turn.".
pub(crate) fn x_with_cost(question: &str, cost: &str) -> String {
    match question.strip_prefix("Choose X: ") {
        Some(does) => format!("Choose X: {cost}; {does}"),
        None => format!("Choose X: {cost}."),
    }
}

/// `said` as it stands behind a colon: its first letter small unless it opens with the name of the card.
fn after_colon(said: &str, name: &str) -> String {
    let opens = said.split(' ').next().unwrap_or_default();
    if name.starts_with(opens) {
        said.to_owned()
    } else {
        lower_first(said)
    }
}

/// What a vote for `word` does by the card's `text`: "sacrifice a creature" of "For each death vote, …", and with its
/// condition of "If carnage gets more votes, …".
pub(crate) fn vote_gives(text: &str, word: &str) -> Option<String> {
    let rest_after = |lead: &str| {
        text.match_indices(lead)
            .map(|(at, _)| at)
            .find(|at| !quoted(text, *at))
            .map(|at| {
                let from = at + lead.len();
                text[from..sentence(text, at, from).1].trim()
            })
    };
    let each = [
        format!("For each {word} vote, "),
        format!("for each {word} vote, "),
    ];
    if let Some(does) = each.iter().find_map(|lead| rest_after(lead)) {
        return Some(finish(&format!("each vote, {}", lower_first(does))));
    }
    // "Each opponent sacrifices a creature for each death vote and discards a card for each taxes vote."
    if let Some(at) = text.find(&format!(" for each {word} vote")) {
        let from = sentence(text, at, at).0;
        let said = &text[from..at];
        let does = said
            .rfind(" vote and ")
            .map_or(said, |joined| &said[joined + 10..]);
        let who = ["Each opponent ", "Each player ", "You "]
            .into_iter()
            .find(|who| said.starts_with(who))
            .filter(|_| does.len() < said.len())
            .unwrap_or_default();
        return Some(finish(&format!(
            "each vote, {}",
            lower_first(&format!("{who}{does}"))
        )));
    }
    let more = rest_after(&format!("If {word} gets more votes"))?;
    let (tied, does) = more.split_once(", ")?;
    let when = if tied.is_empty() {
        "with more votes"
    } else {
        "with more votes or a tie"
    };
    Some(finish(&format!("{when}, {}", lower_first(does))))
}

/// The words a card goes back to a choice by, for the question that asks for it: "chosen type", "that color".
fn kept_as(question: &str) -> Option<&'static [&'static str]> {
    let asks = |word: &str| question.contains(word);
    let opens = question.starts_with("Choose a") || question.starts_with("Secretly choose a");
    if !opens || question.contains([':', ';']) {
        return None;
    }
    Some(if asks(" card type") {
        &["chosen card type", "chosen type", "that type"]
    } else if asks(" type") {
        &[
            "chosen type",
            "that type",
            "of the type of your choice",
            "type of your choice",
        ]
    } else if asks(" color") {
        &["chosen color", "that color", "color of your choice"]
    } else if asks(" name") {
        &["chosen name", "that name"]
    } else if asks(" number") {
        &["chosen number", "that number"]
    } else if asks(" opponent") || asks(" player") {
        &[
            "chosen player",
            "chosen opponent",
            "opponent of your choice",
            "opponent gains control",
        ]
    } else {
        return None;
    })
}

/// The question of a choice a card keeps, with the sentence of its `lines` that reads it: "Choose a creature type: other
/// creatures you control of the chosen type get +1/+1.". `None` where no line reads it or the question says it already.
pub(crate) fn kept_for(question: &str, lines: &[String], name: &str) -> Option<String> {
    // "Choose Elemental, Elf, or Faerie.": the types stand below as the options.
    let listed = question.starts_with("Choose ")
        && question.contains(", or ")
        && !question.contains([':', ';'])
        && kept_as(question).is_none();
    let question = if listed {
        "Choose a creature type."
    } else {
        question
    };
    let read_as = kept_as(question)?;
    let (line, at) = read_as.iter().find_map(|words| {
        lines.iter().find_map(|line| {
            let at = line
                .match_indices(words)
                .map(|(at, _)| at)
                .find(|at| !quoted(line, *at))?;
            Some((line, at))
        })
    })?;
    let (mut from, to) = sentence(line, at, at + 1);
    // A cost, the word that names an ability and the number of a chapter are no use the choice is put to.
    if let Some((cost, _)) = line[from..at]
        .match_indices(": ")
        .find(|(cost, _)| !quoted(line, from + cost))
    {
        from += cost + 2;
    }
    if let Some(word) = line[from..at].find(" \u{2014} ") {
        from += word + " \u{2014} ".len();
    }
    let said = line[from..to].trim().trim_start_matches('\u{2022}').trim();
    let said = said.strip_prefix("Then ").unwrap_or(said);
    let head = question.trim_end_matches(['.', ' ']);
    // The sentence that has it chosen as well says the use behind the choice.
    if said.to_ascii_lowercase().contains("choose a") && said.contains(" enters, ") {
        return None;
    }
    Some(finish(&format!("{head}: {}", after_colon(said, name))))
}

/// The question for the X of a card whose spell has no text, from the line of the card that reads it: "Choose X: Walking
/// Ballista enters with X +1/+1 counters on it.".
pub(crate) fn x_kept_for(lines: &[String], name: &str) -> Option<String> {
    let does = |line: &&String| additional_cost(line, name).is_none();
    lines.iter().filter(does).find_map(|line| {
        x_question(&Asked {
            text: Some(line),
            clause: None,
            name,
            own: true,
            you: "you",
            chosen: None,
            effects: &[],
            later: Vec::new(),
            pays: None,
        })
    })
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
    from += event_len(&text[from..to], asked.name);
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

/// The bytes ahead of what an ability does: the word that names it or its chapter ("Landfall \u{2014} ") and the event of a
/// triggered one ("When this creature enters, "), whose source is called `name`.
fn event_len(text: &str, name: &str) -> usize {
    let lead = text
        .find(" \u{2014} ")
        .filter(|at| {
            let word = &text[..*at];
            // "+ {1} — ": the price of a mode (spree).
            word.starts_with("+ {")
                || (word.split(' ').count() <= 4 && !word.contains([',', '.', ':', '{']))
        })
        .map_or(0, |at| at + " \u{2014} ".len());
    let text = &text[lead..];
    // What must hold ("If the gift was promised, instead return …") held as the question was asked.
    if text.starts_with("If ")
        && let Some(at) = text.find(", ")
    {
        let rest = &text[at + 2..];
        return lead + at + 2 + if rest.starts_with("instead ") { 8 } else { 0 };
    }
    if !["When ", "Whenever ", "At the "]
        .iter()
        .any(|lead| text.starts_with(lead))
    {
        return lead;
    }
    // A comma of the source's name ("Juri, Master of the Revue") or of a list ("creatures, planeswalkers, or battles")
    // does not end the event.
    let named = |at: usize| {
        !name.is_empty()
            && text
                .match_indices(name)
                .any(|(from, name)| (from..from + name.len()).contains(&at))
    };
    let mut from = 0;
    while let Some(at) = text[from..].find(", ") {
        let end = from + at + 2;
        let rest = &text[end..];
        let joins = |rest: &str| rest.starts_with("or ") || rest.starts_with("and ");
        let item = rest.find(", ").is_some_and(|next| {
            joins(&rest[next + 2..]) && rest[..next].split_whitespace().count() <= 2
        });
        if !joins(rest) && !item && !named(from + at) {
            // "At the beginning of your end step, if you gained life this turn, …"
            let held = rest
                .strip_prefix("if ")
                .and_then(|held| held.find(", "))
                .map_or(0, |at| "if ".len() + at + 2);
            return lead + end + held;
        }
        from = end;
    }
    lead
}

/// The question of a "may" whose words the engine lacks: "Put a +1/+1 counter on it?".
pub(crate) fn may_question(asked: &Asked<'_>) -> Option<String> {
    let text = asked.text?;
    let marked = asked.clause.and_then(|clause| bytes_of(text, clause));
    // A clause that offers nothing is what the offer follows: "Roll a d6."
    let marked = marked.and_then(|(start, end)| Some((start, may_in(text.get(start..end)?)?)));
    let (start, at) = match marked {
        Some(place) => place,
        // Without a "you may" the player it names answers, whose turn of phrase is "its controller may".
        None => match only_may(text, asked.own).or_else(|| only_may(text, false)) {
            Some(place) => place,
            None => return unless_question(text, asked),
        },
    };
    let (from, to) = sentence(text, start + at, start + at + 1);
    let said = text.get((start + at).max(from)..to)?;
    let said = said.strip_prefix("you may ").unwrap_or(said);
    // The targets of a copy are chosen by a question of their own.
    let said = [
        " and may choose a new target",
        " and may choose new targets",
    ]
    .iter()
    .find_map(|more| said.find(more))
    .map_or(said, |at| &said[..at]);
    let said = if said == "shuffle" {
        "shuffle your library"
    } else {
        said
    };
    let mut said = with_chosen(
        &spoken_to(said, asked, &text[start.max(from)..start + at])?,
        asked.chosen,
    );
    // "You may choose a token you control. If you do, ...": what it is chosen for is part of the question.
    if said.starts_with("choose ")
        && let Some(Effect::May { effects, .. }) = asked.effects.first()
        && let Some(purpose) = chosen_for(&Asked {
            effects,
            later: Vec::new(),
            ..*asked
        })
    {
        said = format!("{said} {purpose}");
    }
    Some(format!("{}?", cut(&capitalized(&said))))
}

/// The question of a text that says "may" with its one "unless": "Sacrifice that artifact?" for "~ deals 2 damage to that
/// player unless they sacrifice that artifact".
fn unless_question(text: &str, asked: &Asked<'_>) -> Option<String> {
    let lead = if asked.own {
        " unless you "
    } else {
        " unless they "
    };
    let (before, after) = text.split_once(lead)?;
    if quoted(text, before.len()) || after.contains(" unless ") || after.contains(" may ") {
        return None;
    }
    let (_, to) = sentence(text, before.len() + 1, before.len() + lead.len());
    let said = text.get(before.len() + lead.len()..to)?;
    let verb = capitalized(said.split(' ').next()?);
    if !VERBS.contains(&verb.as_str()) {
        return None;
    }
    let said = spoken_to(said, asked, if asked.own { "you may " } else { "" })?;
    Some(format!("{}?", cut(&capitalized(&said))))
}

/// Where the words after "may" begin in `text`.
fn may_in(text: &str) -> Option<usize> {
    text.find(" may ")
        .map(|at| at + 5)
        .or_else(|| text.starts_with("may ").then_some(4))
}

/// The one "may" of `text` for the seat that answers, when nothing marks it: its sentence and where the words after it
/// begin there. With `own` it is a "you may", else what another player may do ("That player may search ...").
fn only_may(text: &str, own: bool) -> Option<(usize, usize)> {
    let mut mays = text.match_indices(" may ").filter(|(at, _)| {
        let (from, _) = sentence(text, *at, *at + 1);
        let before = text[from..*at].to_ascii_lowercase();
        let you = before == "you" || before.ends_with(" you");
        // The targets of a copy are chosen by a question of their own.
        !quoted(text, *at) && you == own && !text[*at..].starts_with(" may choose new targets")
    });
    let (at, _) = mays.next()?;
    if mays.next().is_some() {
        return None;
    }
    let (from, _) = sentence(text, at, at + 1);
    Some((from, at + 5 - from))
}

/// `said` with the names of the targets already `chosen` for the words that ask for them: "return Ponder from your
/// graveyard to your hand", "put Serra Angel and Craw Wurm onto the battlefield".
fn with_chosen(said: &str, chosen: Option<(&str, bool)>) -> String {
    let spans = target_spans(said);
    let ([span], Some((name, several))) = (spans.as_slice(), chosen) else {
        return said.to_owned();
    };
    // "have target attacking creature gain double strike": what it does is no part of the target's words.
    let span = span.start
        ..[
            " gain ",
            " get ",
            " lose ",
            " deal ",
            " draw ",
            " become ",
            " discard ",
            " fight ",
        ]
        .iter()
        .filter_map(|verb| said[span.clone()].find(verb))
        .min()
        .map_or(span.end, |at| span.start + at);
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
    let marked = marked.get(event_len(marked, asked.name)..)?;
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
    if words(&["theirs", "they're"]) {
        return None;
    }
    // "search their library for up to two basic land cards, put them onto the battlefield": the cards, no players.
    if words(&["them"])
        && !said
            .find(" them")
            .is_some_and(|at| said[..at].contains(" cards"))
    {
        return None;
    }
    // "they own" is the reader's, and "you" of the text another player.
    let said = as_another(said, asked.you)?;
    Some(
        said.replace("their ", "your ")
            .replace("they control", "you control")
            .replace("they own", "you own"),
    )
}

/// The verbs a text has "you" do, as another player does them.
const DONE: [(&str, &str); 14] = [
    ("control", "controls"),
    ("create", "creates"),
    ("discard", "discards"),
    ("draw", "draws"),
    ("gain", "gains"),
    ("have", "has"),
    ("lose", "loses"),
    ("own", "owns"),
    ("pay", "pays"),
    ("put", "puts"),
    ("remove", "removes"),
    ("return", "returns"),
    ("reveal", "reveals"),
    ("sacrifice", "sacrifices"),
];

/// `said` with `name` for the "you" of the text: "gain control of a creature seat 2 controls", "have seat 2 put that card
/// into seat 2's hand"; `None` for a turn of phrase it does not know, and without a name for it.
fn as_another(said: &str, name: &str) -> Option<String> {
    let mut told = Vec::new();
    let mut last = "";
    let mut words = said.split(' ').peekable();
    while let Some(word) = words.next() {
        let bare = word.trim_end_matches([',', '.', '"', ')']);
        let mark = &word[bare.len()..];
        match bare {
            "you" | "your" if name == "you" => return None,
            "your" => told.push(format!("{name}'s{mark}")),
            "you" => {
                told.push(format!("{name}{mark}"));
                // "to you", "attack you": the one it is done to; "have you draw": what follows stays.
                let object = !mark.is_empty()
                    || ["to", "by", "from", "of", "for", "with", "attack", "on"].contains(&last)
                    || words.peek().is_none();
                if !object && !["have", "has"].contains(&last) {
                    let verb = words.next()?;
                    let plain = verb.trim_end_matches([',', '.']);
                    let (_, done) = DONE.iter().find(|(does, _)| *does == plain)?;
                    told.push(format!("{done}{}", &verb[plain.len()..]));
                }
            }
            "you're" | "you've" | "yours" | "yourself" | "You" | "Your" => return None,
            _ => told.push(word.to_owned()),
        }
        last = bare;
    }
    Some(told.join(" "))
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

/// A question whose names are in place as an order to its reader: "Lose 3 life?" for "Have yourself lose 3 life?".
pub(crate) fn ordered(said: &str) -> String {
    capitalized(said.strip_prefix("Have yourself ").unwrap_or(said))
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

/// `text` cut at the last clause that leaves it short enough, before a quoted ability rather than inside one.
fn cut(text: &str) -> String {
    if text.chars().count() <= LONGEST {
        return text.to_owned();
    }
    let ends = || {
        [". ", ", ", " unless ", " until ", " with \""]
            .iter()
            .flat_map(|mark| text.match_indices(mark).map(|(at, _)| at))
            .filter(|at| text[..*at].chars().count() <= LONGEST)
    };
    ends()
        .filter(|at| *at >= LONGEST / 3 && !quoted(text, *at))
        .max()
        .or_else(|| ends().max())
        .map_or_else(|| text.to_owned(), |at| text[..at].to_owned())
}

fn finish(text: &str) -> String {
    let said = cut(text);
    let said = said.trim_end_matches(['.', ',', ' ']);
    // A condition cut off from what it leads to says nothing ("… If you don't").
    let said = said
        .rfind(". If ")
        .filter(|at| !said[*at..].contains(','))
        .map_or(said, |at| &said[..at]);
    let said = said.strip_suffix(" instead").unwrap_or(said);
    // Words given to something stand in quotes; a cut leaves the last of them open.
    let close = if said.matches('"').count() % 2 == 1 {
        "\""
    } else {
        ""
    };
    // A quoted sentence ends the sentence around it: no second period stands after its quote.
    let period = if close.is_empty() && said.ends_with(".\"") {
        ""
    } else {
        "."
    };
    format!("{said}{close}{period}")
}

/// What the cards an effect chooses are for, from the first effect after it that reads them: "to put into your hand".
fn chosen_for(asked: &Asked<'_>) -> Option<Cow<'static, str>> {
    let (first, rest) = asked.effects.split_first()?;
    let (Effect::Choose { bind, rest_as, .. } | Effect::ChooseWithin { bind, rest_as, .. }) = first
    else {
        return None;
    };
    // What is chosen may be gathered under another name before anything happens to it ("those creatures").
    let mut names = vec![bind.as_str()];
    for effect in rest.iter().chain(asked.later.iter().copied()) {
        // "For each of those cards": each of them is what was chosen.
        if let Effect::RepeatEach {
            over: Ref::Bound(name),
            bind,
            ..
        } = effect
            && names.contains(&name.as_str())
        {
            names.push(bind);
        }
        if let Effect::Bind {
            what: Ref::Bound(name),
            bind,
            ..
        } = effect
            && names.contains(&name.as_str())
        {
            names.push(bind);
        }
        let kept = sacrificed(effect, &names, rest_as.as_deref()).map(Cow::Borrowed);
        let found = kept.or_else(|| {
            names
                .iter()
                .find_map(|name| purpose(effect, name, asked.own))
        });
        if found.is_some() {
            return found;
        }
    }
    // An opponent takes a card away from those that may be cast.
    let mut after = rest.iter().chain(asked.later.iter().copied());
    let kept_out = after.any(|effect| leaves_out(effect, bind));
    let casts = after.any(|effect| matches!(effect, Effect::CastFromZone { .. }));
    (kept_out && casts).then_some(Cow::Borrowed("that may not be cast"))
}

/// What a sacrifice after a choice makes of the permanents chosen, bound to `names`: they are what goes, or what stays
/// while those bound to `rest`, or all others, go.
fn sacrificed(effect: &Effect, names: &[&str], rest: Option<&str>) -> Option<&'static str> {
    let Effect::Sacrifice { filter, .. } = effect else {
        return None;
    };
    let is = |pred: &Pred, wanted: &[&str]| matches!(pred, Pred::Is(Ref::Bound(name)) if wanted.contains(&name.as_str()));
    filter.0.iter().find_map(|pred| match pred {
        Pred::Not(inner) if is(inner, names) => Some("to keep"),
        pred if is(pred, names) => Some("to sacrifice"),
        pred if rest.is_some_and(|rest| is(pred, &[rest])) => Some("to keep"),
        _ => None,
    })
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
            Some("Split the cards shown into two piles: choose the cards of one pile.".to_owned())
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

/// Whether `pred` takes the cards bound as `bind`, among others or alone.
fn is_one(pred: &Pred, bind: &str) -> bool {
    match pred {
        Pred::Is(Ref::Bound(name)) => name == bind,
        Pred::AnyOf(ways) => ways.iter().any(|way| is_one(way, bind)),
        _ => false,
    }
}

/// Whether the choice `effect` leaves out what is bound as `bind`: "from among the other cards exiled this way".
fn leaves_out(effect: &Effect, bind: &str) -> bool {
    matches!(effect, Effect::Choose { from: Ref::Each(among), .. }
        if among.0.iter().any(|pred| matches!(pred, Pred::Not(inner) if is_one(inner, bind))))
}

/// What `effect` does to the cards bound as `bind`.
fn purpose(effect: &Effect, bind: &str, own: bool) -> Option<Cow<'static, str>> {
    let reads = |what: &Ref| match what {
        Ref::Bound(name) => name == bind,
        // "Those cards" of several choices at once.
        Ref::Each(among) => among.0.iter().any(|pred| is_one(pred, bind)),
        _ => false,
    };
    // A price that keeps the card from what happens to it: "pay 4 life or put the card on top of your library".
    if let Effect::Pay { cost, unpaid, .. } = effect
        && let [CostItem::PayLife(Amount::Fixed(life))] = cost.0.as_slice()
        && let Some(to) = unpaid.iter().find_map(|effect| purpose(effect, bind, own))
    {
        return Some(format!("{to} or to pay {life} life for").into());
    }
    let said = match effect {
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
        Effect::ExileHidden { what, .. } if reads(what) => Some("to exile face down"),
        Effect::Continuous { affected, mods, .. }
            if own && reads(affected) && mods.contains(&Modification::SetController(Ref::You)) =>
        {
            Some("to gain control of")
        }
        Effect::Destroy { what, .. } if reads(what) => Some("to destroy"),
        Effect::Untap { what, .. } if reads(what) => Some("to untap"),
        Effect::Tap { what, .. } if reads(what) => Some("to tap"),
        Effect::Goad { what, .. } if reads(what) => Some("to goad"),
        Effect::Shield {
            when: ReplaceWhen::Damage { source, .. },
            by: ReplaceBy::Prevent | ReplaceBy::PreventNext | ReplaceBy::PreventNextAnd(_),
            ..
        } if source
            .0
            .iter()
            .any(|pred| matches!(pred, Pred::Is(what) if reads(what))) =>
        {
            Some("to prevent")
        }
        Effect::PutCounters {
            on, counter, count, ..
        } if reads(on) => {
            let kind = counter.name();
            return Some(match count {
                Amount::Fixed(1) if kind.starts_with(['a', 'e', 'i', 'o', 'u']) => {
                    format!("to put an {kind} counter on").into()
                }
                Amount::Fixed(1) => format!("to put a {kind} counter on").into(),
                Amount::Fixed(count) => format!("to put {count} {kind} counters on").into(),
                _ => format!("to put {kind} counters on").into(),
            });
        }
        Effect::Manifest {
            cards: Some(cards), ..
        } if reads(cards) => Some("to manifest"),
        Effect::Cloak {
            cards: Some(cards), ..
        } if reads(cards) => Some("to cloak"),
        Effect::CastFromZone { what, .. } if reads(what) => Some("to cast"),
        Effect::Rule {
            rule: GameRule::MayCast(may),
            ..
        } if may.only.as_ref().is_some_and(reads) => Some(match (own, may.play) {
            (true, true) => "that you may play",
            (true, false) => "that you may cast",
            (false, true) => "that may be played",
            (false, false) => "that may be cast",
        }),
        Effect::Pair { what, with } if reads(what) || reads(with) => Some("to pair with"),
        Effect::BecomeCopy { of, .. } if reads(of) => Some("to copy"),
        other => {
            return branches(other)
                .into_iter()
                .flatten()
                .find_map(|inner| purpose(inner, bind, own));
        }
    };
    said.map(Cow::Borrowed)
}

#[cfg(test)]
mod tests {
    //! Goal: a question says what happens to what is chosen, in the words of the card's clause, for every shape a clause takes (one target, a list, a trigger, an ability with a cost, a may, a choice of cards), its Yes is the verb of the clause, and a text that is not about the seat that answers keeps the decision's own words.
    use mtg_core::ids::ObjectId;
    use mtg_engine::choose::{NumberOptions, TargetOptions, YesNoOptions};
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
            you: if own { "you" } else { "seat 1" },
            chosen: None,
            effects: &[],
            later: Vec::new(),
            pays: None,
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
            apart: Box::default(),
            together: None,
            total: None,
            divide: None,
            paid: Box::default(),
            mode: None,
            keeps: false,
            ce7_why: None,
            barred: Box::default(),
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
            kinds: Vec::new(),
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
    #[case::the_first_target_deals(
        "Put a +1/+1 counter on target creature you control. It deals damage equal to its power to target creature you don't control.",
        "target creature you don't control",
        "The creature you chose deals damage equal to its power to target creature you don't control."
    )]
    #[case::the_first_target_then_deals(
        "Target creature you control gains reach until end of turn. Then it deals damage equal to its power to target creature with flying.",
        "target creature with flying",
        "The creature you chose deals damage equal to its power to target creature with flying."
    )]
    #[case::the_source_deals(
        "It deals 3 damage to target creature.",
        "target creature",
        "Deal 3 damage to target creature."
    )]
    #[case::two_with_different_parts(
        "Target creature you control fights target creature you don't control.",
        "target creature you don't control",
        "Choose target creature you don't control. Target creature you control fights target creature you don't control."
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
        Some("Have seat 1 draw a card?")
    )]
    #[case::they_about_what_is_yours(
        "An opponent may gain control of a creature you control of their choice.",
        "An opponent may gain control of a creature you control of their choice.",
        false,
        Some("Gain control of a creature seat 1 controls of your choice?")
    )]
    #[case::they_about_what_you_do(
        "Target opponent may choose that until your next upkeep, you remove a counter instead.",
        "Target opponent may choose that until your next upkeep, you remove a counter instead.",
        false,
        Some("Choose that until seat 1's next upkeep, seat 1 removes a counter instead?")
    )]
    #[case::they_about_you_in_other_words(
        "That player may let you scry 2.",
        "That player may let you scry 2.",
        false,
        None
    )]
    #[case::a_clause_that_offers_nothing(
        "Roll a d6. You may have it become an X/X.",
        "Roll a d6.",
        true,
        Some("Have it become an X/X?")
    )]
    #[case::unless_they(
        "Fury deals 2 damage to that player unless they sacrifice that artifact.",
        "Fury deals 2 damage",
        false,
        Some("Sacrifice that artifact?")
    )]
    #[case::what_a_token_has(
        "You may create a token with \"{T}: Add {G}.\" You can't attack.",
        "You may create a token",
        true,
        Some("Create a token with \"{T}: Add {G}.\"?")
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
            pays: None,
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
            pays: None,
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
            pays: None,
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
    #[rstest]
    #[case::asked_of_oneself("Have yourself lose 3 life?", "Lose 3 life?")]
    #[case::asked_of_another("Have seat 2 lose 3 life?", "Have seat 2 lose 3 life?")]
    #[case::said_low("reveal a card you own?", "Reveal a card you own?")]
    fn a_question_is_an_order_to_its_reader(#[case] said: &str, #[case] expected: &str) {
        assert_eq!(ordered(said), expected);
    }

    #[test]
    fn a_long_sentence_is_cut_before_what_it_quotes() {
        let text = format!(
            "Create a token that's a copy of target creature you control, except it has \"At the beginning of each end step, {}sacrifice this token.\"",
            "draw a card, ".repeat(9)
        );
        let found = question(
            &targets(),
            &asked(&text, "target creature you control", true),
        );
        assert_eq!(
            found.as_deref(),
            Some("Create a token that's a copy of target creature you control.")
        );
    }

    #[test]
    fn a_long_sentence_is_cut_at_a_clause() {
        let long =
            "destroy target creature, then \u{c6}ther ".to_owned() + &"and exile it, ".repeat(60);
        for text in [long.clone(), format!("{long}.")] {
            let found = question(&targets(), &asked(&text, "target creature", true)).unwrap();
            assert!(found.chars().count() <= LONGEST + 1, "{found}");
        }
    }

    fn number(text: &str) -> DecisionKind {
        DecisionKind::ChooseNumber(NumberOptions {
            source: ObjectId(1),
            min: 0,
            max: None,
            except: Vec::new(),
            text: text.into(),
            can_cancel: true,
            cost: None,
            per_x: 1,
            x_left: Box::default(),
            secret: false,
        })
    }

    fn yes_no(text: &str) -> DecisionKind {
        DecisionKind::YesNo(YesNoOptions::new(ObjectId(1), text))
    }

    #[rstest]
    #[case::what_it_does("Destroy X target artifacts.", "Choose X: destroy X target artifacts.")]
    #[case::by_the_card(
        "Fury, the Loud deals X damage to any target.",
        "Choose X: deal X damage to any target."
    )]
    #[case::the_cost_says_it_first(
        "{B}, Sacrifice X Squirrels: Target creature gets +X/-X until end of turn.",
        "Choose X: target creature gets +X/-X until end of turn."
    )]
    #[case::a_loyalty_cost(
        "\u{2212}X: Exile all permanents with mana value X or less.",
        "Choose X: exile all permanents with mana value X or less."
    )]
    fn an_x_is_asked_with_what_it_does(#[case] text: &str, #[case] expected: &str) {
        let asked = Asked {
            pays: None,
            clause: None,
            ..asked(text, "", true)
        };
        assert_eq!(
            question(&number("Choose a value for X."), &asked).as_deref(),
            Some(expected)
        );
    }

    #[rstest]
    #[case::each_vote("evidence", Some("each vote, investigate."))]
    #[case::each_vote_behind_another("bribery", Some("each vote, create a Treasure token."))]
    #[case::no_such_word("ignorance", None)]
    fn a_vote_says_what_each_vote_does(#[case] word: &str, #[case] expected: Option<&str>) {
        let text = "Each player votes for evidence or bribery. For each evidence vote, investigate. For each bribery \
                    vote, create a Treasure token.";
        assert_eq!(vote_gives(text, word).as_deref(), expected);
    }

    #[rstest]
    #[case::a_number_of_x("As an additional cost to cast Fury, pay X life.", Some("pay X life"))]
    #[case::any_number_as_printed(
        "As an additional cost to cast this spell, you may sacrifice any number of nonland permanents. This spell costs \
         {1} less to cast for each permanent sacrificed this way.",
        Some(
            "sacrifice X nonland permanents; this spell costs {1} less to cast for each permanent sacrificed this way"
        )
    )]
    #[case::behind_an_ability_word(
        "Frenzied Metabolism \u{2014} As an additional cost to cast this spell, you may remove any number of +1/+1 \
         counters from among creatures you control. This spell costs {2} less to cast for each counter removed this way.",
        Some(
            "remove X +1/+1 counters from among creatures you control; this spell costs {2} less to cast for each \
              counter removed this way"
        )
    )]
    #[case::a_may_without_a_number(
        "As an additional cost to cast this spell, you may sacrifice a creature. When you do, draw X cards.",
        None
    )]
    #[case::a_cost_without_x("As an additional cost to cast Fury, discard a card.", None)]
    #[case::no_cost("Draw X cards.", None)]
    fn the_x_of_an_additional_cost_is_named(#[case] line: &str, #[case] expected: Option<&str>) {
        let lines = ["Flying".to_owned(), line.to_owned()];
        assert_eq!(x_paid_for_spell(&lines, "Fury").as_deref(), expected);
    }

    #[rstest]
    #[case::the_first(
        "death",
        "each vote, each opponent sacrifices a creature of their choice."
    )]
    #[case::the_second("taxes", "each vote, each opponent discards a card.")]
    fn a_vote_behind_what_it_does_says_it_too(#[case] word: &str, #[case] expected: &str) {
        let text = "Each opponent sacrifices a creature of their choice for each death vote and discards a card for \
                    each taxes vote.";
        assert_eq!(vote_gives(text, word).as_deref(), Some(expected));
    }

    #[rstest]
    #[case::most("carnage", "with more votes, sacrifice this artifact.")]
    #[case::most_or_tied("homage", "with more votes or a tie, draw a card.")]
    fn a_vote_says_what_the_most_votes_do(#[case] word: &str, #[case] expected: &str) {
        let text = "Each player votes for carnage or homage. If carnage gets more votes, sacrifice this artifact. If \
                    homage gets more votes or the vote is tied, draw a card.";
        assert_eq!(vote_gives(text, word).as_deref(), Some(expected));
    }

    #[rstest]
    #[case::only_the_cost("{X}{1}{U}, Discard this card: Draw a card.")]
    #[case::nothing_said("")]
    fn an_x_its_words_do_not_read_asks_nothing_here(#[case] text: &str) {
        let asked = Asked {
            clause: None,
            ..asked(text, "", true)
        };
        assert_eq!(question(&number("Choose a value for X."), &asked), None);
    }

    #[rstest]
    #[case::the_card_goes_on(
        "When it enters, you may search your library for a basic land card, put it onto the battlefield tapped, then shuffle.",
        "Search your library for a basic land card?",
        Some(
            "Search your library for a basic land card, put it onto the battlefield tapped, then shuffle?"
        )
    )]
    #[case::the_engine_says_it_all("When it enters, you may draw a card.", "Draw a card?", None)]
    fn a_may_about_a_library_keeps_the_words_of_its_card(
        #[case] text: &str,
        #[case] engine: &str,
        #[case] expected: Option<&str>,
    ) {
        let clause = &text["When it enters, ".len()..text.len() - 1];
        assert_eq!(
            question(&yes_no(engine), &asked(text, clause, true)).as_deref(),
            expected
        );
    }

    fn paid(text: &str, by: Pays, cost: &str) -> Option<String> {
        paid_question(
            cost,
            &Asked {
                clause: None,
                pays: Some(by),
                ..asked(text, "", true)
            },
        )
    }

    #[rstest]
    #[case::a_spell(
        "Fury, the Loud deals 3 damage to any target.",
        Pays::Spell,
        "Sacrifice a creature.",
        Some("Sacrifice a creature to cast Fury, the Loud.")
    )]
    #[case::a_deed(
        "{T}, Sacrifice a creature: Scry 1. Draw a card.",
        Pays::Ability,
        "Sacrifice a creature.",
        Some("Sacrifice a creature to scry 1 and draw a card.")
    )]
    #[case::three_deeds(
        "{T}, Sacrifice a creature: Scry 1. Draw a card. You gain 1 life.",
        Pays::Ability,
        "Sacrifice a creature.",
        Some("Sacrifice a creature to scry 1, draw a card, and gain 1 life.")
    )]
    #[case::a_list_goes_on(
        "Sacrifice a creature: You gain 1 life and draw a card. Untap target land.",
        Pays::Ability,
        "Sacrifice a creature.",
        Some("Sacrifice a creature to gain 1 life and draw a card, then untap target land.")
    )]
    #[case::when_it_may_be_done_is_no_deed(
        "Sacrifice a creature: Scry 1. Activate only as a sorcery.",
        Pays::Ability,
        "Sacrifice a creature.",
        Some("Sacrifice a creature to scry 1.")
    )]
    #[case::what_becomes_so(
        "Discard a card: Each opponent loses 1 life.",
        Pays::Ability,
        "Discard a card.",
        Some("Discard a card so that each opponent loses 1 life.")
    )]
    #[case::a_condition_says_too_little(
        "Discard a card: If you control a Swamp, draw a card.",
        Pays::Ability,
        "Discard a card.",
        Some("Discard a card to use the ability of Fury, the Loud.")
    )]
    #[case::crewing_is_short(
        "Crew 3",
        Pays::Ability,
        "Tap any number of other untapped creatures you control with total power 3 or more.",
        Some("Tap other creatures you control with total power 3 or more to use Fury, the Loud.")
    )]
    #[case::what_cannot_be_chosen_stands_after(
        "Fury, the Loud deals 3 damage to any target.",
        Pays::Spell,
        "Tap a creature. Bear is tapped.",
        Some("Tap a creature to cast Fury, the Loud. Bear is tapped.")
    )]
    #[case::no_cost("Draw a card.", Pays::Spell, "Spread the damage.", None)]
    fn a_cost_says_what_it_pays_for(
        #[case] text: &str,
        #[case] by: Pays,
        #[case] cost: &str,
        #[case] expected: Option<&str>,
    ) {
        assert_eq!(paid(text, by, cost).as_deref(), expected);
    }

    #[rstest]
    #[case::a_type(
        "Choose a creature type.",
        "Other creatures you control of the chosen type get +1/+1.",
        Some("Choose a creature type: other creatures you control of the chosen type get +1/+1.")
    )]
    #[case::behind_a_cost(
        "Choose a color.",
        "{T}: Add one mana of the chosen color.",
        Some("Choose a color: add one mana of the chosen color.")
    )]
    #[case::the_card_keeps_its_capital(
        "Choose a color.",
        "Fury, the Loud has protection from the chosen color.",
        Some("Choose a color: Fury, the Loud has protection from the chosen color.")
    )]
    #[case::a_list_of_types(
        "Choose Elemental, Elf, or Faerie.",
        "{T}: Add one mana of any color. Spend this mana only to cast a spell of the chosen type.",
        Some("Choose a creature type: spend this mana only to cast a spell of the chosen type.")
    )]
    #[case::a_list_of_words(
        "Choose fame or fortune.",
        "Creatures of the chosen type have haste.",
        None
    )]
    #[case::who_gets_it(
        "Choose an opponent.",
        "An opponent gains control of Fury, the Loud.",
        Some("Choose an opponent: an opponent gains control of Fury, the Loud.")
    )]
    #[case::words_of_a_token(
        "Choose a color.",
        "Create a token with \"This has protection from the chosen color.\"",
        None
    )]
    #[case::no_line_reads_it("Choose a creature type.", "Draw a card.", None)]
    #[case::another_choice("Choose one.", "Creatures of the chosen type have haste.", None)]
    #[case::it_says_its_use(
        "Choose a color: gain 1 life.",
        "Spells of the chosen color cost {1} less.",
        None
    )]
    fn a_choice_that_is_kept_says_what_reads_it(
        #[case] question: &str,
        #[case] line: &str,
        #[case] expected: Option<&str>,
    ) {
        assert_eq!(
            kept_for(question, &[line.to_owned()], "Fury, the Loud").as_deref(),
            expected
        );
    }

    #[rstest]
    #[case::pays("Pay 2 life so that Steam Vents enters untapped?", Some("Pay 2 life"))]
    #[case::shows(
        "Reveal a card from your hand so that Fury enters untapped?",
        Some("Reveal")
    )]
    fn yes_leaves_out_what_the_deed_leads_to(#[case] text: &str, #[case] expected: Option<&str>) {
        assert_eq!(yes_label(text).as_deref(), expected);
    }

    #[rstest]
    #[case::a_deed(
        "Choose how many times to pay Sacrifice a creature.",
        Some("How many times do you sacrifice a creature?")
    )]
    #[case::a_keyword("Choose how many times to pay Multikicker {G}.", None)]
    fn a_cost_paid_often_is_asked_as_what_is_done(
        #[case] text: &str,
        #[case] expected: Option<&str>,
    ) {
        assert_eq!(
            question(&number(text), &asked("Draw a card.", "Draw", true)).as_deref(),
            expected
        );
    }

    #[rstest]
    #[case::mana(
        r#"{"Pay":{"cost":"{B}","paid":[{"Draw":{}}]}}"#,
        Some("Pay {B} to repeat this process?")
    )]
    #[case::no_payment(r#"{"Draw":{}}"#, Some("Repeat: draw a card?"))]
    fn a_process_that_costs_mana_says_so(#[case] first: &str, #[case] expected: Option<&str>) {
        let effects: Vec<Effect> = serde_json::from_str(&format!(
            r#"[{{"RepeatWhile":{{"condition":"InCombat","effects":[{first}],"most":100,"ask":"You"}}}}]"#
        ))
        .unwrap();
        let text = "Draw a card. You may repeat this process.";
        let mut asked = asked(text, "Draw a card.", true);
        asked.effects = &effects;
        assert_eq!(
            question(&yes_no("Repeat this process?"), &asked).as_deref(),
            expected
        );
    }

    #[rstest]
    #[case::a_step_again(
        "Reveal the top card of your library. You may repeat this process.",
        "Reveal the top card of your library.",
        Some("Repeat: reveal the top card of your library?")
    )]
    #[case::after_an_event(
        "At the beginning of your upkeep, you may move a counter from this creature onto another.",
        "you may move a counter from this creature onto another.",
        Some("Repeat: move a counter from this creature onto another?")
    )]
    fn a_process_done_again_says_what_it_does(
        #[case] text: &str,
        #[case] marked: &str,
        #[case] expected: Option<&str>,
    ) {
        assert_eq!(
            question(&yes_no("Repeat this process?"), &asked(text, marked, true)).as_deref(),
            expected
        );
    }

    #[rstest]
    #[case::an_ability_word(
        "Landfall \u{2014} Whenever a land you control enters, destroy target creature.",
        "Destroy target creature."
    )]
    #[case::a_name_with_a_comma(
        "Whenever Fury, the Loud attacks, destroy target creature.",
        "Destroy target creature."
    )]
    #[case::a_condition(
        "At the beginning of your end step, if you gained life this turn, destroy target creature.",
        "Destroy target creature."
    )]
    #[case::a_kicked_spell(
        "If Fury was kicked, destroy target creature instead.",
        "Destroy target creature."
    )]
    #[case::a_gift(
        "If the gift was promised, instead destroy target creature.",
        "Destroy target creature."
    )]
    #[case::the_price_of_a_mode(
        "+ {1} \u{2014} Destroy target creature.",
        "Destroy target creature."
    )]
    #[case::words_given(
        "Until end of turn, target creature gains \"When this creature dies, draw a card. Then discard a card.\"",
        "Until end of turn, target creature gains \"When this creature dies, draw a card. Then discard a card.\""
    )]
    fn a_target_is_asked_without_what_led_to_it(#[case] text: &str, #[case] expected: &str) {
        assert_eq!(
            question(&targets(), &asked(text, "target creature", true)).as_deref(),
            Some(expected)
        );
    }

    #[rstest]
    #[case::gathered_first(
        r#"[{"Bind":{"what":{"Bound":"a"},"as":"those","adds":true}},{"Exile":{"what":{"Bound":"those"}}}]"#,
        Some("to exile")
    )]
    #[case::the_rest_is_sacrificed(
        r#"[{"Sacrifice":{"filter":[{"Is":{"Bound":"b"}}]}}]"#,
        Some("to keep")
    )]
    #[case::all_others_are_sacrificed(
        r#"[{"Sacrifice":{"filter":[{"Type":"Creature"},{"Not":{"Is":{"Bound":"a"}}}]}}]"#,
        Some("to keep")
    )]
    #[case::it_is_sacrificed(
        r#"[{"Sacrifice":{"filter":[{"Is":{"Bound":"a"}}]}}]"#,
        Some("to sacrifice")
    )]
    #[case::taken_over(
        r#"[{"Continuous":{"affected":{"Bound":"a"},"mods":[{"SetController":"You"}],"duration":"UntilEndOfTurn"}}]"#,
        Some("to gain control of")
    )]
    #[case::each_of_them(
        r#"[{"RepeatEach":{"over":{"Bound":"a"},"as":"one","effects":[{"Exile":{"what":{"Bound":"one"}}}]}}]"#,
        Some("to exile")
    )]
    #[case::at_a_price(
        r#"[{"Pay":{"cost":[{"PayLife":4}],"unpaid":[{"Move":{"what":{"Bound":"a"},"to":{"Library":{"place":"Top"}}}}]}}]"#,
        Some("to put on top of the library or to pay 4 life for")
    )]
    #[case::to_play(
        r#"[{"Rule":{"rule":{"MayCast":{"from":"Exile","only":{"Bound":"a"},"play":true}},"duration":"UntilEndOfTurn"}}]"#,
        Some("that you may play")
    )]
    #[case::a_partner(
        r#"[{"Pair":{"what":"This","with":{"Bound":"a"}}}]"#,
        Some("to pair with")
    )]
    #[case::a_model(
        r#"[{"BecomeCopy":{"what":"This","of":{"Bound":"a"},"duration":"Forever"}}]"#,
        Some("to copy")
    )]
    #[case::with_those_of_another_choice(
        r#"[{"Move":{"what":{"Each":[{"AnyOf":[{"Is":{"Bound":"a"}},{"Is":{"Bound":"c"}}]},{"In":"Library"}]},"to":{"Battlefield":{}}}}]"#,
        Some("to put onto the battlefield")
    )]
    #[case::kept_from_a_cast(
        r#"[{"Choose":{"from":{"Each":[{"In":"Exile"},{"Not":{"Is":{"Bound":"a"}}}]},"as":"c"}},{"CastFromZone":{"what":{"Bound":"c"},"free":true}}]"#,
        Some("that may not be cast")
    )]
    #[case::something_else(r#"[{"Draw":{}}]"#, None)]
    fn a_choice_says_what_for(#[case] then: &str, #[case] expected: Option<&str>) {
        let mut effects: Vec<Effect> = serde_json::from_str(
            r#"[{"Choose":{"from":{"Each":[{"Type":"Creature"}]},"as":"a","rest_as":"b"}}]"#,
        )
        .unwrap();
        effects.extend(serde_json::from_str::<Vec<Effect>>(then).unwrap());
        let asked = Asked {
            pays: None,
            effects: &effects,
            ..asked("Choose.", "Choose", true)
        };
        assert_eq!(chosen_for(&asked).as_deref(), expected);
        // What is read once every player has chosen is what the choice is for too.
        let (first, then) = effects.split_at(1);
        let asked = Asked {
            effects: first,
            later: then.iter().collect(),
            ..asked
        };
        assert_eq!(chosen_for(&asked).as_deref(), expected);
    }

    #[test]
    fn creatures_chosen_within_a_total_say_what_for() {
        let effects: Vec<Effect> = serde_json::from_str(
            r#"[{"ChooseWithin":{"from":{"Each":[{"Type":"Creature"}]},"within":{"TotalPowerAtMost":4},"as":"a"}},{"Sacrifice":{"filter":[{"Not":{"Is":{"Bound":"a"}}}]}}]"#,
        )
        .unwrap();
        let asked = Asked {
            pays: None,
            effects: &effects,
            ..asked("Choose.", "Choose", true)
        };
        assert_eq!(chosen_for(&asked).as_deref(), Some("to keep"));
    }
}
