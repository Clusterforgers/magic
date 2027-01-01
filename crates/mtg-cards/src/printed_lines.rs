//! The printed line of each rule of a face, for the abilities and modes the card writer has no words for.
//!
//! A rule is matched to its line once, as the card is assembled: by its kind, by the symbols of its cost and by its
//! place among the rules and lines alike in both, two rules in a row that do the same counting as one where the lines
//! are fewer. A match stands only while as many lines as rules are alike and both name a target or neither does; any
//! doubt leaves the rule without a line, since a wrong line is worse than none.

use std::sync::Arc;

use crate::ability::{Ability, LoyaltyCost};
use crate::compile::{ClauseKind, classify_clause, render_cost};
use crate::cost::Cost;
use crate::effect::{Effect, Mode, branches};
use crate::frame_words::frame_words;
use crate::refs::Pred;
use crate::trigger::{ReplaceWhen, Step, TriggerPattern};
use serde_json::Value;

/// The printed words of one rule.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PrintedLine {
    /// The words as printed without reminder text, an ability word ahead of a cost left out; the modes of a modal one
    /// follow it as bullet lines.
    pub text: String,
    /// The words of each mode without its bullet and its cost, in printed order; empty for a rule that is not modal.
    pub modes: Vec<String>,
}

/// The printed lines of the rules of a face, each kept with its rule, so that a copy with other rules never shows a
/// line that is not its own: equal to any other and hashed as nothing, since only the table shows them, so they change
/// no deck fingerprint and no state hash.
#[derive(Debug, Clone, Default)]
pub struct PrintedLines {
    rules: Arc<[(Arc<Ability>, PrintedLine)]>,
    /// What each "When you do, ..." of a rule does, with its own words: it is an ability of its own once it triggers.
    then: Arc<[(Vec<Effect>, PrintedLine)]>,
    /// What each delayed trigger a rule sets up does, with the sentence that sets it up.
    later: Arc<[(Vec<Effect>, String)]>,
    /// The words chosen as the card enters, each with the ability it gives ("Khans", "At the beginning of ...").
    given: Arc<[(String, String)]>,
    /// The triggered abilities the face gives to objects, with what stands in quotes for each.
    granted: Arc<[(Ability, String)]>,
    /// What opens the other price of the spell, where exactly one line sets a condition for it.
    opens: Option<Arc<str>>,
}

impl PartialEq for PrintedLines {
    fn eq(&self, _: &Self) -> bool {
        true
    }
}

impl Eq for PrintedLines {}

impl std::hash::Hash for PrintedLines {
    fn hash<H: std::hash::Hasher>(&self, _: &mut H) {}
}

impl PrintedLines {
    /// The lines with the rules they print.
    pub fn new(lines: Vec<(Arc<Ability>, PrintedLine)>) -> PrintedLines {
        let then = lines
            .iter()
            .filter_map(|(rules, line)| when_you_do(rules, line))
            .collect();
        let later = lines
            .iter()
            .flat_map(|(rules, line)| set_up_later(rules, &line.text))
            .collect();
        PrintedLines {
            rules: lines.into(),
            then,
            later,
            given: Arc::default(),
            granted: Arc::default(),
            opens: None,
        }
    }

    /// The lines with the words of each triggered ability that `rules` give to objects, read from the whole text of the
    /// face: the quote that waits for its event, or the one at its place where quotes and abilities are as many.
    #[must_use]
    pub fn with_granted(mut self, oracle: &str, rules: &[Arc<Ability>]) -> PrintedLines {
        let quotes = quoted_triggers(&without_reminder(oracle));
        if quotes.is_empty() {
            return self;
        }
        let mut granted: Vec<Ability> = Vec::new();
        for rule in rules {
            if let Ok(value) = serde_json::to_value(&**rule) {
                granted_triggers(&value, &mut granted);
            }
        }
        let as_many = granted.len() == quotes.len();
        let words = granted.iter().enumerate().filter_map(|(at, ability)| {
            let Ability::Triggered { when, .. } = ability else {
                return None;
            };
            let event = event_words(when);
            let told: Vec<&String> = quotes
                .iter()
                .filter(|quote| event.as_ref().is_some_and(|event| tells(quote, event)))
                .collect();
            let quote = match told.as_slice() {
                [only] => *only,
                _ => quotes.get(at).filter(|_| as_many)?,
            };
            Some((ability.clone(), quote.clone()))
        });
        self.granted = words.collect();
        self
    }

    /// The words, as printed, of the triggered ability `rules` that the face gives to an object.
    pub fn granted(&self, rules: &Ability) -> Option<&str> {
        let mut granted = self.granted.iter();
        let found = granted.find(|(known, _)| known == rules);
        found.map(|(_, words)| words.as_str())
    }

    /// The lines with what each word chosen as the card enters gives and what opens the spell's other price, read from the
    /// whole text of the face.
    #[must_use]
    pub fn with_choices(mut self, oracle: &str) -> PrintedLines {
        let mut below = false;
        let mut given = Vec::new();
        for line in oracle.lines() {
            let line = without_reminder(line);
            match line.strip_prefix('\u{2022}').filter(|_| below) {
                Some(bullet) => given.extend(
                    bullet
                        .split_once(" \u{2014} ")
                        .map(|(word, does)| (word.trim().to_owned(), does.trim().to_owned())),
                ),
                None => below = chooses_name(&line),
            }
        }
        self.given = given.into();
        let mut opens = oracle.lines().filter_map(other_price_if);
        self.opens = opens.next().filter(|_| opens.next().is_none());
        self
    }

    /// What lets the spell be cast for its other price, in the words of the card: "an opponent gained life this turn".
    pub fn other_price_if(&self) -> Option<&str> {
        self.opens.as_deref()
    }

    /// What the word `chosen` as the card enters gives it.
    pub fn given_by(&self, chosen: &str) -> Option<&str> {
        self.given
            .iter()
            .find(|(word, _)| word == chosen)
            .map(|(_, does)| does.as_str())
    }

    /// The line that prints `rules`.
    pub fn of(&self, rules: &Ability) -> Option<&PrintedLine> {
        let whole = self.rules.iter().find(|(known, _)| **known == *rules);
        whole.map(|(_, line)| line).or_else(|| {
            // It waits for no event of its own.
            let Ability::Triggered {
                when: TriggerPattern::AnyOf(none),
                effects,
                ..
            } = rules
            else {
                return None;
            };
            self.then
                .iter()
                .find(|(does, _)| none.is_empty() && does == effects)
                .map(|(_, line)| line)
        })
    }

    /// The sentence that sets up the delayed trigger that does `effects`.
    pub fn later(&self, effects: &[Effect]) -> Option<&str> {
        self.later
            .iter()
            .find(|(does, _)| does == effects)
            .map(|(_, sentence)| sentence.as_str())
    }

    /// The line of the modal rule whose modes are `modes`.
    pub fn of_modes(&self, modes: &[Mode]) -> Option<&PrintedLine> {
        self.rules
            .iter()
            .find(|(rules, _)| modal(rules.effects()).is_some_and(|known| known == modes))
            .map(|(_, line)| line)
    }
}

/// The condition of a line that lets its spell be cast for another price: "If an opponent gained life this turn, you may
/// pay {B} rather than pay this spell's mana cost."
fn other_price_if(line: &str) -> Option<Arc<str>> {
    const PRICES: [&str; 3] = [
        " rather than pay this spell's mana cost",
        "cast it without paying its mana cost",
        "cast this spell without paying its mana cost",
    ];
    let line = without_reminder(line);
    let line = line.strip_suffix('.')?;
    let (condition, offer) = if let Some(rest) = line.strip_prefix("If ") {
        rest.split_once(", you may ")?
    } else {
        let (offer, condition) = line.strip_prefix("You may ")?.rsplit_once(" if ")?;
        (condition, offer)
    };
    let plain = !condition.contains(". ") && !condition.contains('"');
    (plain && PRICES.iter().any(|price| offer.ends_with(price))).then(|| condition.into())
}

/// The event of a delayed trigger as a sentence names it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Later {
    /// "at the beginning of the next end step", "at end of combat": the words that name the step.
    Step(&'static str),
    /// "When that creature dies, ...", "Whenever you cast a spell this turn, ...".
    Event,
}

impl Later {
    /// The event a pattern waits for.
    fn of(when: &TriggerPattern) -> Later {
        match when {
            // "your next main phase" is the first or the second.
            TriggerPattern::AnyOf(ways)
                if ways
                    .iter()
                    .all(|way| matches!(way, TriggerPattern::StepBegins { .. })) =>
            {
                ways.first().map_or(Later::Event, Later::of)
            }
            TriggerPattern::R110ThatCombatBegins(_) => Later::Step("beginning of combat"),
            TriggerPattern::StepBegins { step, .. } => Later::Step(match step {
                Step::Upkeep => "upkeep",
                Step::Draw => "draw step",
                Step::Main1 | Step::Main2 => "main phase",
                Step::BeginCombat => "beginning of combat",
                Step::EndCombat => "end of combat",
                Step::End => "end step",
                Step::Cleanup => "cleanup step",
                _ => "step",
            }),
            _ => Later::Event,
        }
    }

    /// Whether a sentence sets up a trigger on this event, read outside quotes; `way` is how it may say so.
    fn stands_in(self, sentence: &str, way: Said) -> bool {
        let said = unquoted(sentence);
        let has = |words: &[&str]| words.iter().any(|word| said.contains(word));
        match (way, self) {
            (Said::Plainly, Later::Step(step)) => {
                (said.contains("t the beginning of ") || step == "end of combat")
                    && said.contains(step)
            }
            (Said::Plainly, Later::Event) => EVENT_LEADS.iter().any(|lead| said.starts_with(lead)),
            // "At the beginning of that combat, untap ...", "During your next untap step, ...".
            (Said::Within, Later::Step(step)) => {
                step == "beginning of combat"
                    && said.contains("t the beginning of ")
                    && has(&[" of that combat", " of the next combat"])
                    || said.starts_with("During ") && has(&[" next untap step", " next turn"])
                    || step == "main phase" && said.starts_with("After the ") && said.contains(step)
            }
            // "Until end of turn, whenever a player gains life, ...", "Exile that token when ~ leaves the battlefield."
            (Said::Within, Later::Event) => {
                has(&[" when ", " whenever "]) && !has(&[" when you do", " when they do"])
            }
            // "Exile target creature until target enchantment you control leaves the battlefield."
            (Said::Until, Later::Event) => said
                .split_once(" until ")
                .is_some_and(|(_, end)| end.contains(" leaves the battlefield")),
            (Said::Until, Later::Step(_)) => false,
        }
    }
}

/// How a sentence may set up a delayed trigger, the plainest first.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Said {
    /// The event leads the sentence, or the step stands in it by its name.
    Plainly,
    /// The event stands somewhere in the sentence.
    Within,
    /// The sentence says how long something lasts.
    Until,
}

/// How a sentence that waits for an event begins.
const EVENT_LEADS: [&str; 3] = ["When ", "Whenever ", "The next time "];

/// The sentences of `text`, one with quotes whole.
fn sentences(text: &str) -> Vec<&str> {
    let mut found = Vec::new();
    for line in text.split(['\n', '\u{2022}']) {
        let mut from = 0;
        for (at, _) in line.match_indices(' ') {
            let before = &line[from..at];
            let quoted = before.matches('"').count() % 2 == 1;
            if !quoted && before.trim_end_matches(['"', '\'']).ends_with('.') {
                found.push(before);
                from = at + 1;
            }
        }
        found.push(&line[from..]);
    }
    // When an ability may be activated is nothing it does.
    found.retain(|sentence| {
        !sentence.trim().is_empty() && !sentence.trim_start().starts_with("Activate only ")
    });
    found.iter().map(|sentence| sentence.trim()).collect()
}

/// The ability in the one pair of quotes of `sentence`, when it waits for an event: what an object a card makes "gains".
fn quoted_event(sentence: &str) -> Option<&str> {
    let mut parts = sentence.split('"');
    let (_, given) = (parts.next()?, parts.next()?);
    let waits = EVENT_LEADS.iter().any(|lead| given.starts_with(lead));
    (waits && parts.count() == 1).then_some(given)
}

/// What stands in quotes in `text` and waits for an event, each wording once.
fn quoted_triggers(text: &str) -> Vec<String> {
    let mut found: Vec<String> = Vec::new();
    for line in text.lines() {
        for quote in line.split('"').skip(1).step_by(2) {
            let quote = quote.trim_end_matches(',');
            let waits = EVENT_LEADS.iter().any(|lead| quote.starts_with(lead))
                || quote.starts_with("At the ");
            if waits && !found.iter().any(|known| known == quote) {
                found.push(quote.to_owned());
            }
        }
    }
    found
}

/// The triggered abilities the rules `value` give to objects, at any depth, each once.
fn granted_triggers(value: &Value, found: &mut Vec<Ability>) {
    match value {
        Value::Object(fields) => {
            for (name, inner) in fields {
                if name == "GrantAbility"
                    && let Ok(given) = serde_json::from_value::<Ability>(inner.clone())
                    && matches!(given, Ability::Triggered { .. })
                    && !found.contains(&given)
                {
                    found.push(given);
                }
                granted_triggers(inner, found);
            }
        }
        Value::Array(list) => {
            for inner in list {
                granted_triggers(inner, found);
            }
        }
        _ => {}
    }
}

/// The delayed triggers among `effects`, at any depth, in order.
fn delayed<'a>(effects: &'a [Effect], found: &mut Vec<(&'a TriggerPattern, &'a Vec<Effect>)>) {
    for effect in effects {
        if let Effect::DelayedTrigger { when, effects, .. } = effect {
            found.push((when, effects));
        } else {
            for inner in branches(effect) {
                delayed(inner, found);
            }
        }
    }
}

/// The delayed triggers `rules` set up, each with the sentence of `text` that sets it up; none where the sentences and the
/// triggers do not match one to one.
fn set_up_later(rules: &Ability, text: &str) -> Vec<(Vec<Effect>, String)> {
    let mut found = Vec::new();
    delayed(rules.effects(), &mut found);
    if found.is_empty() {
        return Vec::new();
    }
    // The event and the cost of the rule itself are no trigger it sets up.
    let own = match rules {
        Ability::Triggered { .. } => effect_start(text),
        _ => colon(text).map(|at| at + 1),
    };
    let sentences = sentences(text.get(own.unwrap_or(0)..).unwrap_or(text));
    let kinds: Vec<Later> = found.iter().map(|(when, _)| Later::of(when)).collect();
    let mut made = Vec::new();
    for (at, (kind, (_, effects))) in kinds.iter().zip(&found).enumerate() {
        let alike = kinds.iter().filter(|other| *other == kind).count();
        let before = kinds[..at].iter().filter(|other| *other == kind).count();
        let fitting = [Said::Plainly, Said::Within, Said::Until]
            .into_iter()
            .map(|way| {
                let fits = |said: &&&str| kind.stands_in(said, way);
                sentences.iter().filter(fits).copied().collect::<Vec<_>>()
            })
            .chain([sentences
                .iter()
                .filter(|_| *kind == Later::Event)
                .filter_map(|said| quoted_event(said))
                .collect()])
            .find(|fitting| !fitting.is_empty())
            .filter(|fitting| fitting.len() == alike);
        if let Some(sentence) = fitting.and_then(|fitting| fitting.get(before).copied()) {
            let mut said = whole_sentence(sentence);
            // "If you do, ..." carries on the sentence before it.
            let next = sentences
                .iter()
                .position(|other| *other == sentence)
                .and_then(|at| sentences.get(at + 1));
            if let Some(next) = next.filter(|next| {
                let carries = [
                    "If you do, ",
                    "If they do, ",
                    "You may choose new targets ",
                    "You may cast the copy ",
                ];
                carries.iter().any(|lead| next.starts_with(lead))
                    && !kinds.iter().any(|kind| kind.stands_in(next, Said::Within))
            }) {
                said = format!("{said} {next}");
            }
            made.push(((*effects).clone(), said));
        }
    }
    made
}

/// A sentence that follows another as one that stands alone: without its "Then" or "If you do", a capital first.
fn whole_sentence(sentence: &str) -> String {
    let rest = ["Then ", "If you do, "]
        .iter()
        .find_map(|lead| sentence.strip_prefix(lead))
        .unwrap_or(sentence);
    let mut chars = rest.chars();
    chars
        .next()
        .map_or_default(|first| first.to_uppercase().chain(chars).collect())
}

/// The effects of the one reflexive ability in `rules` with its words in `line`; `None` where either is not alone.
fn when_you_do(rules: &Ability, line: &PrintedLine) -> Option<(Vec<Effect>, PrintedLine)> {
    fn find<'a>(effects: &'a [Effect], found: &mut Vec<&'a Effect>) {
        for effect in effects {
            if matches!(effect, Effect::Reflexive { .. }) {
                found.push(effect);
            }
            for inner in branches(effect) {
                find(inner, found);
            }
        }
    }
    /// How an ability begins that triggers as another resolves.
    const LEADS: [&str; 2] = [
        "When you do, ",
        "When you pay this cost one or more times, ",
    ];
    let mut found = Vec::new();
    find(rules.effects(), &mut found);
    let leads: Vec<usize> = LEADS
        .iter()
        .flat_map(|lead| line.text.match_indices(lead).map(|(at, _)| at))
        .collect();
    let (
        [
            Effect::Reflexive {
                effects,
                condition: None,
                ..
            },
        ],
        [at],
    ) = (found.as_slice(), leads.as_slice())
    else {
        return None;
    };
    let text = &line.text[*at..];
    // The modes under the line are chosen as this ability triggers, or are none of its own.
    let text = match (modal(effects).is_some(), line.modes.is_empty()) {
        (true, false) => text,
        (false, true) => text.lines().next().unwrap_or(text),
        _ => return None,
    };
    let line = PrintedLine {
        text: text.to_owned(),
        modes: line.modes.clone(),
    };
    Some((effects.clone(), line))
}

/// A paragraph of rules text with the bullets under it.
struct Paragraph {
    text: String,
    modes: Vec<String>,
}

/// What a rule and its line are compared by.
#[derive(Debug, PartialEq, Eq)]
enum Key {
    /// An activated ability by the symbols of its cost, in order.
    Activated(Vec<String>),
    /// A loyalty ability by its cost as printed, with a plain hyphen for the minus sign.
    Loyalty(String),
    /// A saga chapter by its numbers.
    Chapter(Vec<u32>),
    /// Any other triggered ability.
    Triggered,
    /// The text of an instant or sorcery.
    Spell,
    /// An additional cost of the spell.
    ExtraCost,
    /// A replacement effect on an object entering (CR 614.12): the card itself ("~ enters tapped.") or others
    /// ("Creatures your opponents control enter tapped.").
    Enters { itself: bool },
    /// Any other replacement or prevention effect ("If you would draw a card, ...").
    Replacement,
}

impl Key {
    /// Whether a line of this key prints a rule of `rule`: the same, or for a chapter one of the line's numbers.
    fn prints(&self, rule: &Key) -> bool {
        match (self, rule) {
            (Key::Chapter(line), Key::Chapter(numbers)) => {
                numbers.iter().all(|number| line.contains(number))
            }
            _ => self == rule,
        }
    }
}

/// The printed line of each of `abilities`, the rules of a face printed with `oracle`; `spell` for an instant or sorcery.
pub fn printed_lines(oracle: &str, spell: bool, abilities: &[Ability]) -> Vec<Option<PrintedLine>> {
    let triggered = abilities
        .iter()
        .any(|ability| matches!(ability, Ability::Triggered { .. }));
    let mut lines: Vec<(Key, Paragraph)> = Vec::new();
    // The triggers told in the middle of a line, by the number of lines before them.
    let mut within: Vec<(usize, Paragraph)> = Vec::new();
    for paragraph in paragraphs(oracle) {
        let found = line_key(&paragraph.text, spell);
        if !matches!(
            found,
            Some((Key::Triggered | Key::Chapter(_) | Key::Spell, _))
        ) && let Some(text) = later_trigger(&paragraph.text)
        {
            let modes = Vec::new();
            within.push((lines.len(), Paragraph { text, modes }));
        }
        let Some((key, text)) = found else {
            continue;
        };
        // "At the beginning of each of that player's upkeeps, ...": of a spell without a trigger, what it sets up.
        let sets_up = spell && !triggered && !paragraph.text.starts_with("When you cast ");
        let key = if sets_up && key == Key::Triggered {
            Key::Spell
        } else {
            key
        };
        // The lines of a spell are one ability.
        if key == Key::Spell
            && let Some((_, whole)) = lines.iter_mut().find(|(known, _)| *known == Key::Spell)
        {
            whole.text = format!("{}\n{text}", with_bullets(whole));
            if whole.modes.is_empty() {
                whole.modes = paragraph.modes;
            }
            continue;
        }
        lines.push((
            key,
            Paragraph {
                text,
                modes: paragraph.modes,
            },
        ));
    }
    // The trigger of a keyword or a frame stands on no line of its own.
    let keys: Vec<Option<Key>> = abilities
        .iter()
        .map(|ability| rule_key(ability).filter(|_| frame_words(ability).is_none()))
        .collect();
    // A line with two events ("When ~ enters or dies, ...") is two triggers with none between them that do the same, or do
    // it to the other creature ("Whenever ~ blocks or becomes blocked by a creature, ...").
    let again = |at: usize| {
        keys[at] == Some(Key::Triggered)
            && (0..at)
                .rev()
                .find(|&before| keys[before] == Some(Key::Triggered))
                .is_some_and(|before| {
                    abilities[at].effects() == abilities[before].effects()
                        && abilities[at].targets() == abilities[before].targets()
                        || fights(&abilities[at]) && fights(&abilities[before])
                })
    };
    let firsts = |to: usize, key: &Key, merged: bool| {
        (0..to)
            .filter(|&other| keys[other].as_ref() == Some(key) && !(merged && again(other)))
            .count()
    };
    abilities
        .iter()
        .enumerate()
        .map(|(at, ability)| {
            let key = keys.get(at)?.as_ref()?;
            let found: Vec<&Paragraph> = lines
                .iter()
                .filter(|(other, _)| other.prints(key))
                .map(|(_, line)| line)
                .collect();
            if let Key::Chapter(_) = key {
                // Each chapter stands on one line, which may be the line of others too: "I, II \u{2014} ...".
                return match found.as_slice() {
                    [line] => fitting(ability, line),
                    _ => None,
                };
            }
            let merged = firsts(keys.len(), key, false) != found.len();
            if firsts(keys.len(), key, merged) != found.len() {
                return (*key == Key::Triggered)
                    .then(|| by_event(at, abilities, &keys, &found, &within))
                    .flatten();
            }
            // The place of the first rule of its line.
            let place = firsts(at + 1, key, merged).checked_sub(1)?;
            fitting(ability, found.get(place)?)
        })
        .collect()
}

/// The line of the trigger at `at` where triggers and lines are not as many: with the ones told in the middle of a line they
/// are, all wait for one event and one line tells it, or its event is that of one line and no other trigger.
fn by_event(
    at: usize,
    abilities: &[Ability],
    keys: &[Option<Key>],
    lines: &[&Paragraph],
    within: &[(usize, Paragraph)],
) -> Option<PrintedLine> {
    let others: Vec<(usize, &TriggerPattern)> = abilities
        .iter()
        .enumerate()
        .filter(|(other, _)| keys.get(*other) == Some(&Some(Key::Triggered)))
        .filter_map(|(other, ability)| match ability {
            Ability::Triggered { when, .. } => Some((other, when)),
            _ => None,
        })
        .collect();
    let (_, own) = others.iter().find(|(other, _)| *other == at)?;
    let ability = abilities.get(at)?;
    if lines.is_empty()
        && let [(_, told)] = within
        && others.len() == 1
    {
        return fitting(ability, told);
    }
    let same = others.iter().filter(|(_, when)| when == own).count();
    let every = lines
        .iter()
        .copied()
        .chain(within.iter().map(|(_, line)| line));
    if same == others.len()
        && let [only] = every.clone().collect::<Vec<_>>().as_slice()
    {
        return fitting(ability, only);
    }
    if same != 1 {
        return None;
    }
    let event = event_words(own)?;
    let mut told = every.filter(|line| tells(&line.text, &event));
    let line = told.next()?;
    told.next().is_none().then(|| fitting(ability, line))?
}

/// The event of a trigger as the card writer says it: "When ~ enters".
fn event_words(when: &TriggerPattern) -> Option<String> {
    let plain = Ability::Triggered {
        when: when.clone(),
        intervening_if: None,
        limit: None,
        from: crate::refs::ZoneKind::Battlefield,
        targets: Vec::new(),
        effects: vec![Effect::Draw {
            who: crate::refs::Ref::You,
            count: crate::value::Amount::Fixed(1),
            bind: None,
        }],
    };
    let text = crate::compile::table_words(&plain)?;
    let event = text.get(..effect_start(&text)?)?;
    Some(event.trim_end_matches(", ").to_owned())
}

/// Whether the printed `line` waits for `event`, its source by any name for the `~` of the event.
fn tells(line: &str, event: &str) -> bool {
    let Some(told) = effect_start(line).and_then(|at| line.get(..at)) else {
        return false;
    };
    let told = told.trim_end_matches(", ");
    // An ability word before the event: "Landfall \u{2014} Whenever ...".
    let told = told.rsplit(" \u{2014} ").next().unwrap_or(told);
    // A card says "When" of what the writer says "Whenever" of.
    let bare = |event: &str| event.replacen("Whenever ", "When ", 1);
    let (told, event) = (bare(told), bare(event));
    match event.split_once('~') {
        None => told == event,
        Some((before, after)) => told
            .strip_prefix(before)
            .and_then(|rest| rest.strip_suffix(after))
            .is_some_and(|name| {
                let another = ["a ", "an ", "another ", "one or more "];
                !name.is_empty() && !another.iter().any(|lead| name.starts_with(lead))
            }),
    }
}

/// The trigger the line `text` tells after another sentence: "You may reveal the first card you draw each turn. Whenever
/// you reveal an instant card this way, ...".
fn later_trigger(text: &str) -> Option<String> {
    let told = sentences(text);
    let (first, rest) = told.split_first()?;
    let at = rest.iter().position(|sentence| {
        ["When ", "Whenever ", "At the beginning of "]
            .iter()
            .any(|lead| sentence.starts_with(lead))
    })?;
    // What an activated ability sets up as it resolves is no ability of the card.
    (colon(first).is_none()).then(|| rest[at..].join(" "))
}

/// Whether `ability` waits for an attack or a block.
fn fights(ability: &Ability) -> bool {
    matches!(
        ability,
        Ability::Triggered {
            when: TriggerPattern::Attacks { .. }
                | TriggerPattern::Blocks { .. }
                | TriggerPattern::BecomesBlocked { .. },
            ..
        }
    )
}

/// Where the effect of a chapter begins: after its numbers ("I, II \u{2014} Draw a card.").
fn chapter_start(text: &str) -> Option<usize> {
    let (numbers, effect) = text.split_once(" \u{2014} ")?;
    let numeral = |part: &str| {
        !part.is_empty()
            && part
                .chars()
                .all(|sign| matches!(sign, 'I' | 'V' | 'X' | 'L' | 'C'))
    };
    (!effect.is_empty() && numbers.split(", ").all(numeral)).then(|| text.len() - effect.len())
}

/// Where the effect of the triggered ability `text` begins, after the event it waits for; `None` when no event can be
/// told from the effect.
pub fn effect_start(text: &str) -> Option<usize> {
    if let Some(at) = chapter_start(text) {
        return Some(at);
    }
    // The event ends at the first comma that is no part of a list ("creatures, planeswalkers, or battles"): one
    // before "or" or "and", or before an item of a word or two that such a comma follows.
    let joins = |rest: &str| rest.starts_with("or ") || rest.starts_with("and ");
    let mut from = 0;
    loop {
        let at = from + text[from..].find(", ")? + 2;
        let rest = &text[at..];
        let item = rest.find(", ").is_some_and(|next| {
            joins(&rest[next + 2..]) && rest[..next].split_whitespace().count() <= 2
        });
        if joins(rest) || item {
            from = at;
            continue;
        }
        return (!rest.is_empty()).then_some(at);
    }
}

/// The words of `whole` in which `ability` would name its targets: those of a triggered ability without its event
/// ("becomes the target of a spell") and without what triggers as it resolves ("When you do, ...").
fn aiming<'a>(ability: &Ability, whole: &'a str) -> &'a str {
    if !matches!(ability, Ability::Triggered { .. }) {
        return whole;
    }
    let effect = effect_start(whole).map_or(whole, |at| &whole[at..]);
    effect
        .split(". When you ")
        .next()
        .and_then(|first| first.split(", when you do, ").next())
        .unwrap_or(effect)
}

/// Whether `ability` speaks of targets it does not choose itself: those of a copy or of a spell it reads, or those of an
/// ability it makes ("When you do, ...", "Whenever you cast a spell this turn, ...").
fn aims_later(ability: &Ability) -> bool {
    fn speaks(value: &Value) -> bool {
        match value {
            Value::Object(fields) => fields.iter().any(|(name, inner)| match name.as_str() {
                "CopySpell" | "CopyAbility" | "ChangeTargets" | "R114CopySpellOnto"
                | "Targeting" | "BeTargeted" | "TargetedBy" | "R115RevealContest" | "NextSpell" => {
                    true
                }
                "targets" => inner.as_array().is_some_and(|list| !list.is_empty()),
                _ => speaks(inner),
            }),
            Value::Array(list) => list.iter().any(speaks),
            _ => false,
        }
    }
    // "if it targets one or more other permanents": the condition speaks of the targets of the spell it waits for.
    let condition = match ability {
        Ability::Triggered { intervening_if, .. } => intervening_if.as_ref(),
        _ => None,
    };
    serde_json::to_value((ability.effects(), condition)).is_ok_and(|read| speaks(&read))
}

/// Whether `text` has the keyword action whose target stands in its reminder text alone.
fn earthbends(text: &str) -> bool {
    text.to_ascii_lowercase().contains("earthbend")
}

/// Whether the words of a mode choose a target, outside an ability in quotes.
fn aims_at(words: &str) -> bool {
    names_target(&unquoted(words)) || earthbends(words)
}

/// The words of `line` for `ability` while they agree on what they can be compared by.
fn fitting(ability: &Ability, line: &Paragraph) -> Option<PrintedLine> {
    let whole = with_bullets(line);
    let modes = modal(ability.effects());
    let aims = !ability.targets().is_empty()
        || modes.is_some_and(|modes| modes.iter().any(|mode| !mode.targets.is_empty()));
    if aims && !names_target(&whole) && !earthbends(&whole) {
        return None;
    }
    // A target the rule lacks belongs to an ability in quotes or to another line.
    if !aims && !aims_later(ability) && names_target(&unquoted(aiming(ability, &whole))) {
        return None;
    }
    let words = modes
        .filter(|modes| modes.len() == line.modes.len())
        .filter(|modes| {
            modes
                .iter()
                .zip(&line.modes)
                .all(|(mode, words)| mode.targets.is_empty() != aims_at(words))
        })
        .map_or_default(|_| line.modes.clone());
    // The bullets belong to a rule without as many modes: the line is another's.
    if modes.is_some() == line.modes.is_empty() || (modes.is_some() && words.is_empty()) {
        return None;
    }
    Some(PrintedLine {
        text: whole,
        modes: words,
    })
}

/// The modes of the one modal effect of `effects`, at any depth; `None` with none or with two.
fn modal(effects: &[Effect]) -> Option<&[Mode]> {
    fn collect<'a>(effects: &'a [Effect], found: &mut Vec<&'a [Mode]>) {
        for effect in effects {
            if let Effect::Modal { modes, .. } = effect {
                found.push(modes);
            }
            // "When you do, choose one \u{2014}": the line under which the modes stand is the whole ability's.
            if let Effect::Reflexive { effects, .. } = effect {
                collect(effects, found);
            }
            for branch in branches(effect) {
                collect(branch, found);
            }
        }
    }
    let mut found = Vec::new();
    collect(effects, &mut found);
    match found.as_slice() {
        [only] => Some(only),
        _ => None,
    }
}

/// The text of a paragraph with its modes as bullet lines.
fn with_bullets(paragraph: &Paragraph) -> String {
    let mut text = paragraph.text.clone();
    for mode in &paragraph.modes {
        text.push_str("\n\u{2022} ");
        text.push_str(mode);
    }
    text
}

/// The paragraphs of `oracle` without reminder text, each with the modes listed under it.
fn paragraphs(oracle: &str) -> Vec<Paragraph> {
    let mut found: Vec<Paragraph> = Vec::new();
    for line in oracle.lines() {
        let line = without_reminder(line);
        // "1\u{2014}9 | You draw a card.", "\u{2022} 2 \u{2014} menace": what a die gives belongs to the line that rolls it.
        if is_result(&line)
            && let Some(above) = found.last_mut()
            && above.text.to_ascii_lowercase().contains("roll")
        {
            above.text = format!("{}\n{line}", above.text);
            continue;
        }
        let line = without_charge(&line).to_owned();
        if line.is_empty() {
            continue;
        }
        // "As ~ enters, choose Khans or Dragons.": each bullet is the ability the choice gives.
        if let Some(given) = line
            .strip_prefix('\u{2022}')
            .filter(|_| found.iter().any(|above| chooses_name(&above.text)))
            .and_then(|given| given.split_once(" \u{2014} "))
        {
            found.push(Paragraph {
                text: given.1.trim().to_owned(),
                modes: Vec::new(),
            });
            continue;
        }
        match (mode_words(&line), found.last_mut()) {
            (Some(words), Some(above)) => above.modes.push(words),
            _ => found.push(Paragraph {
                text: line,
                modes: Vec::new(),
            }),
        }
    }
    found
}

/// Whether `line` is a row of a table of results: "1 | ...", "2\u{2014}9 | ...", "15+ | ...".
fn is_result(line: &str) -> bool {
    let row = match line.strip_prefix('\u{2022}') {
        Some(bullet) => bullet.split_once(" \u{2014} "),
        None => line.split_once(" | "),
    };
    row.is_some_and(|(rolled, _)| {
        let rolled = rolled.trim();
        !rolled.is_empty()
            && rolled
                .chars()
                .all(|sign| sign.is_ascii_digit() || matches!(sign, '\u{2014}' | '\u{2013}' | '+'))
    })
}

/// `line` without the charge counters a spacecraft needs for it: "8+ | Whenever ~ attacks, ...".
fn without_charge(line: &str) -> &str {
    line.split_once("+ | ")
        .filter(|(needs, _)| !needs.is_empty() && needs.bytes().all(|digit| digit.is_ascii_digit()))
        .map_or(line, |(_, does)| does)
}

/// Whether the line `text` has a name chosen as its card enters, each with an ability below it.
fn chooses_name(text: &str) -> bool {
    text.starts_with("As ")
        && text.contains(" enters, choose ")
        && text.contains(" or ")
        && !text.contains("choose a ")
}

/// The words of a mode without its bullet, its Spree or Tiered cost or its pawprints; `None` for any other line.
fn mode_words(line: &str) -> Option<String> {
    const DASH: &str = " \u{2014} ";
    if let Some(words) = line.strip_prefix('\u{2022}') {
        let words = words.trim_start();
        // "Cure \u{2014} {1} \u{2014} Target creature ...": the cost is shown beside the words.
        let parts: Vec<&str> = words.splitn(3, DASH).collect();
        return Some(match parts.as_slice() {
            [name, cost, rest] if is_symbols(cost) => format!("{name}{DASH}{rest}"),
            _ => words.to_owned(),
        });
    }
    let (cost, words) = line.strip_prefix("+ ").unwrap_or(line).split_once(DASH)?;
    (line.starts_with("+ ") || cost.starts_with("{P}"))
        .then(|| is_symbols(cost).then(|| words.to_owned()))
        .flatten()
}

/// Whether `text` is mana or pawprint symbols alone.
fn is_symbols(text: &str) -> bool {
    text.starts_with('{') && text.ends_with('}') && !text.replace("}{", "").contains(' ')
}

/// `line` without the text in parentheses outside quotes.
fn without_reminder(line: &str) -> String {
    let mut kept = String::with_capacity(line.len());
    let mut depth = 0_usize;
    for c in line.chars() {
        match c {
            '(' => depth += 1,
            ')' if depth > 0 => depth -= 1,
            _ if depth == 0 => kept.push(c),
            _ => {}
        }
    }
    kept.trim().replace("  ", " ")
}

/// `text` without what stands in quotes.
fn unquoted(text: &str) -> String {
    text.split('"').step_by(2).collect()
}

/// Whether `text` names a target as a whole word.
fn names_target(text: &str) -> bool {
    text.to_ascii_lowercase()
        .split(|c: char| !c.is_ascii_alphanumeric())
        .any(|word| word == "target" || word == "targets")
}

/// The first colon outside quotes that ends a cost.
fn colon(text: &str) -> Option<usize> {
    let mut quoted = false;
    text.char_indices().find_map(|(at, c)| {
        if c == '"' {
            quoted = !quoted;
        }
        (c == ':' && !quoted).then_some(at)
    })
}

/// The symbols in `cost`, sorted, since a card prints them in the order of its colors: `{2}`, `{T}`.
fn symbols(cost: &str) -> Vec<String> {
    let mut found: Vec<String> = cost
        .split('{')
        .skip(1)
        .filter_map(|part| part.split_once('}'))
        .map(|(symbol, _)| symbol.to_owned())
        .collect();
    found.sort_unstable();
    found
}

/// What the printed line `text` is compared by, and its words; `None` for a line that is no ability of these kinds.
fn line_key(text: &str, spell: bool) -> Option<(Key, String)> {
    let whole = || text.to_owned();
    // The level of a Class is an ability of its own: "{3}{W}: Level 2".
    if let Some(end) = colon(text)
        && text[end + 1..].trim_start().starts_with("Level ")
    {
        return Some((Key::Activated(symbols(&text[..end])), whole()));
    }
    if text.starts_with("As an additional cost") {
        return Some((Key::ExtraCost, whole()));
    }
    // "You may exert this creature as it attacks. When you do, ...": the trigger is the second sentence.
    if let Some((_, does)) = text
        .strip_prefix("You may exert ")
        .and_then(|exerted| exerted.split_once(" attacks. When you do, "))
    {
        return Some((Key::Triggered, format!("When you do, {does}")));
    }
    match classify_clause(text, spell) {
        ClauseKind::Activated => {
            let end = colon(text)?;
            // "Channel \u{2014} {1}{G}, Discard this card: ...": the cost is what follows the ability word.
            let start = text[..end].rfind(" \u{2014} ").map_or(0, |at| at + 5);
            Some((
                Key::Activated(symbols(text.get(start..end)?)),
                text.get(start..)?.to_owned(),
            ))
        }
        ClauseKind::Loyalty => {
            let cost = text
                .get(..colon(text)?)?
                .replace(['\u{2212}', '\u{2013}'], "-");
            Some((Key::Loyalty(cost), whole()))
        }
        ClauseKind::Triggered => match crate::compile::chapter_numbers(text) {
            Some(numbers) => Some((Key::Chapter(numbers), whole())),
            None => Some((Key::Triggered, whole())),
        },
        ClauseKind::Spell => Some((Key::Spell, whole())),
        ClauseKind::Modal if spell => Some((Key::Spell, whole())),
        // "Whenever you attack, you may sacrifice another creature. When you do, choose two \u{2014}"
        ClauseKind::Modal
            if ["When ", "Whenever ", "At the "]
                .iter()
                .any(|event| text.starts_with(event)) =>
        {
            Some((Key::Triggered, whole()))
        }
        ClauseKind::Static => replacement_key(text).map(|key| (key, whole())),
        _ => None,
    }
}

/// What a line that replaces an event is compared by, read outside quotes: "would" or "Prevent" for an event, "enters"
/// for an object that enters.
fn replacement_key(text: &str) -> Option<Key> {
    let text = unquoted(text);
    let says = |word: &str| {
        text.split(|c: char| !c.is_ascii_alphanumeric())
            .any(|one| one.eq_ignore_ascii_case(word))
    };
    if says("would") || says("prevent") {
        Some(Key::Replacement)
    } else if says("enters") || says("enter") {
        Some(Key::Enters {
            itself: enters_itself(&text),
        })
    } else {
        None
    }
}

/// Whether the line `text` says how its own card enters.
fn enters_itself(text: &str) -> bool {
    let first = text.split(". ").next().unwrap_or(text);
    let own = [
        "As ~ ",
        "As this ",
        "~ ",
        "This ",
        "You may have ",
        "If ~ ",
        "If this ",
    ]
    .iter()
    .any(|lead| first.starts_with(lead));
    own && (first.contains(" enters") || first.contains(" enter "))
}

/// What the rule `ability` is compared by; `None` for a rule of another kind.
fn rule_key(ability: &Ability) -> Option<Key> {
    Some(match ability {
        Ability::Activated { cost, .. } => Key::Activated(symbols(
            &cost
                .0
                .iter()
                .filter_map(|item| render_cost(&Cost(vec![item.clone()])))
                .collect::<Vec<_>>()
                .join(", "),
        )),
        Ability::Loyalty { cost, .. } => Key::Loyalty(match cost {
            LoyaltyCost::Plus(n) => format!("+{n}"),
            LoyaltyCost::Minus(n) => format!("-{n}"),
            LoyaltyCost::Zero => "0".to_owned(),
            LoyaltyCost::MinusX => "-X".to_owned(),
        }),
        Ability::Triggered { when, .. } => match when {
            TriggerPattern::Chapter { number } => Key::Chapter(vec![*number]),
            // "I, II \u{2014} ...": one ability for two chapters.
            TriggerPattern::AnyOf(ways) if !ways.is_empty() => {
                let numbers: Option<Vec<u32>> = ways
                    .iter()
                    .map(|way| match way {
                        TriggerPattern::Chapter { number } => Some(*number),
                        _ => None,
                    })
                    .collect();
                numbers.map_or(Key::Triggered, Key::Chapter)
            }
            _ => Key::Triggered,
        },
        Ability::Spell { .. } => Key::Spell,
        Ability::AdditionalCost { .. } => Key::ExtraCost,
        Ability::Replacement {
            when: ReplaceWhen::Enters { what },
            ..
        } => Key::Enters {
            itself: what.0.contains(&Pred::This),
        },
        Ability::Replacement { .. } => Key::Replacement,
        _ => return None,
    })
}

#[cfg(test)]
mod tests {
    //! Goal: each rule, also one a card asks by as it enters or is cast, finds its own printed line by kind, cost and place, with reminder text, ability words, mode bullets and mode costs left out, and a rule whose line is in doubt (another number of lines, a target only one of them names, other modes) finds none.
    use rstest::rstest;

    use super::*;

    const DRAW: &str = r#"{"Draw":{}}"#;

    fn activated(cost: &str, targets: &str, effects: &str) -> String {
        format!(r#"{{"Activated":{{"cost":{cost},"targets":[{targets}],"effects":[{effects}]}}}}"#)
    }

    fn lines(oracle: &str, spell: bool, abilities: &[String]) -> Vec<Option<PrintedLine>> {
        let abilities: Vec<Ability> = abilities
            .iter()
            .map(|json| serde_json::from_str(json).unwrap())
            .collect();
        printed_lines(oracle, spell, &abilities)
    }

    fn texts(found: &[Option<PrintedLine>]) -> Vec<Option<&str>> {
        found
            .iter()
            .map(|line| line.as_ref().map(|line| line.text.as_str()))
            .collect()
    }

    #[rstest]
    #[case::by_cost_whatever_the_order(
        "{1}: Look at the top three cards of your library.\n{T}: Draw a card.",
        &[activated(r#"["Tap"]"#, "", DRAW), activated(r#""{1}""#, "", DRAW)],
        &[Some("{T}: Draw a card."), Some("{1}: Look at the top three cards of your library.")]
    )]
    #[case::by_cost_in_another_order_of_colors(
        "{2}{G}{W}, {T}: Draw a card.\n{G}{W}: Level 2",
        &[activated(r#"["Tap",{"Mana":"{2}{W}{G}"}]"#, "", DRAW), activated(r#""{W}{G}""#, "", DRAW)],
        &[Some("{2}{G}{W}, {T}: Draw a card."), Some("{G}{W}: Level 2")]
    )]
    #[case::alike_by_place(
        "{T}: Add {G}.\n{T}: Draw a card.",
        &[activated(r#"["Tap"]"#, "", DRAW), activated(r#"["Tap"]"#, "", DRAW)],
        &[Some("{T}: Add {G}."), Some("{T}: Draw a card.")]
    )]
    #[case::without_ability_word_and_reminder(
        "Channel \u{2014} {1}{G}, Discard this card: Draw a card. (Really.)",
        &[activated(r#"[{"Mana":"{1}{G}"},"DiscardSelf"]"#, "", DRAW)],
        &[Some("{1}{G}, Discard this card: Draw a card.")]
    )]
    #[case::more_lines_than_rules(
        "{T}: Add {G}.\n{T}: Draw a card.",
        &[activated(r#"["Tap"]"#, "", DRAW)],
        &[None]
    )]
    #[case::another_cost("{2}: Draw a card.", &[activated(r#""{1}""#, "", DRAW)], &[None])]
    #[case::a_target_only_the_line_names(
        "{1}: Target player draws a card.",
        &[activated(r#""{1}""#, "", DRAW)],
        &[None]
    )]
    #[case::a_target_only_the_rule_has(
        "{1}: Draw a card.",
        &[activated(r#""{1}""#, r#"{"what":"Player"}"#, DRAW)],
        &[None]
    )]
    #[case::a_quoted_target_is_no_target(
        "{1}: Creatures you control gain \"{T}: Tap target land.\" until end of turn.",
        &[activated(r#""{1}""#, "", DRAW)],
        &[Some("{1}: Creatures you control gain \"{T}: Tap target land.\" until end of turn.")]
    )]
    fn a_rule_finds_its_line_or_none(
        #[case] oracle: &str,
        #[case] abilities: &[String],
        #[case] expected: &[Option<&str>],
    ) {
        assert_eq!(texts(&lines(oracle, false, abilities)), expected);
    }

    fn triggered(when: &str, targets: &str, effects: &str) -> String {
        format!(r#"{{"Triggered":{{"when":{when},"targets":[{targets}],"effects":[{effects}]}}}}"#)
    }

    const ENTERS: &str = r#"{"ZoneChange":{"what":["This"],"to":"Battlefield"}}"#;
    const DIES: &str = r#"{"ZoneChange":{"what":["This"],"from":"Battlefield","to":"Graveyard"}}"#;
    const GAIN: &str = r#"{"GainLife":{"amount":1}}"#;

    #[rstest]
    #[case::two_events_of_one_line(
        "When ~ enters or dies, draw a card.\nWhen ~ dies, you gain 1 life.",
        &[triggered(ENTERS, "", DRAW), triggered(DIES, "", DRAW), triggered(DIES, "", GAIN)],
        &[
            Some("When ~ enters or dies, draw a card."),
            Some("When ~ enters or dies, draw a card."),
            Some("When ~ dies, you gain 1 life."),
        ]
    )]
    #[case::either_side_of_a_block(
        "Whenever ~ blocks or becomes blocked by a creature, draw a card.",
        &[
            triggered(r#"{"BecomesBlocked":{"what":[{"Type":"Creature"}],"by":["This"]}}"#, "", DRAW),
            triggered(r#"{"BecomesBlocked":{"what":["This"],"by":[{"Type":"Creature"}]}}"#, "", GAIN),
        ],
        &[Some("Whenever ~ blocks or becomes blocked by a creature, draw a card."); 2]
    )]
    #[case::two_lines_that_do_the_same(
        "When ~ enters, draw a card.\nWhen ~ dies, draw a card.",
        &[triggered(ENTERS, "", DRAW), triggered(DIES, "", DRAW)],
        &[Some("When ~ enters, draw a card."), Some("When ~ dies, draw a card.")]
    )]
    #[case::a_line_too_many(
        "When ~ enters, draw a card.\nWhen ~ dies, you gain 1 life.\nWhenever ~ attacks, you lose 1 life.",
        &[triggered(ENTERS, "", DRAW), triggered(r#"{"Cycled":{"what":["This"]}}"#, "", GAIN)],
        &[Some("When ~ enters, draw a card."), None]
    )]
    #[case::by_the_event_of_another_name(
        "When Storm Crow enters, draw a card.\nWhenever Storm Crow attacks, you gain 1 life.\nWhen another creature enters, you lose 1 life.",
        &[triggered(ENTERS, "", DRAW), triggered(r#"{"Attacks":{"what":["This"]}}"#, "", GAIN)],
        &[
            Some("When Storm Crow enters, draw a card."),
            Some("Whenever Storm Crow attacks, you gain 1 life."),
        ]
    )]
    #[case::told_after_another_sentence(
        "You may reveal the first card you draw each turn. Whenever you reveal a land card this way, draw a card.",
        &[triggered(ENTERS, "", DRAW)],
        &[Some("Whenever you reveal a land card this way, draw a card.")]
    )]
    #[case::what_an_activated_ability_sets_up_is_no_line(
        "{1}: Tap target land. When you do, draw a card.",
        &[triggered(ENTERS, "", DRAW)],
        &[None]
    )]
    #[case::a_table_of_results(
        "When ~ enters, roll a d20.\n1\u{2014}9 | Draw a card.\n10+ | You gain 1 life.",
        &[triggered(ENTERS, "", DRAW)],
        &[Some("When ~ enters, roll a d20.\n1\u{2014}9 | Draw a card.\n10+ | You gain 1 life.")]
    )]
    #[case::one_ability_for_two_chapters(
        "I, II \u{2014} Draw a card.\nIII \u{2014} You gain 1 life.",
        &[
            triggered(r#"{"AnyOf":[{"Chapter":{"number":1}},{"Chapter":{"number":2}}]}"#, "", DRAW),
            triggered(r#"{"Chapter":{"number":3}}"#, "", GAIN),
        ],
        &[Some("I, II \u{2014} Draw a card."), Some("III \u{2014} You gain 1 life.")]
    )]
    #[case::chapters_of_one_line(
        "I, II \u{2014} Draw a card.\nIII \u{2014} You gain 1 life.",
        &[
            triggered(r#"{"Chapter":{"number":1}}"#, "", DRAW),
            triggered(r#"{"Chapter":{"number":2}}"#, "", DRAW),
            triggered(r#"{"Chapter":{"number":3}}"#, "", GAIN),
        ],
        &[
            Some("I, II \u{2014} Draw a card."),
            Some("I, II \u{2014} Draw a card."),
            Some("III \u{2014} You gain 1 life."),
        ]
    )]
    #[case::a_target_in_the_event(
        "Whenever ~ becomes the target of a spell, draw a card.",
        &[triggered(ENTERS, "", DRAW)],
        &[Some("Whenever ~ becomes the target of a spell, draw a card.")]
    )]
    #[case::a_target_of_what_it_triggers(
        "When ~ enters, you may pay {1}. When you do, destroy target land.",
        &[triggered(ENTERS, "", DRAW)],
        &[Some("When ~ enters, you may pay {1}. When you do, destroy target land.")]
    )]
    #[case::the_target_of_a_copy(
        "Whenever you cast a spell, copy it. You may choose new targets for the copy. Destroy target land.",
        &[triggered(ENTERS, "", r#"{"CopySpell":{"what":"Triggering"}}"#)],
        &[Some(
            "Whenever you cast a spell, copy it. You may choose new targets for the copy. Destroy target land.",
        )]
    )]
    #[case::either_side_of_a_fight(
        "Whenever ~ attacks or blocks, draw a card.",
        &[
            triggered(r#"{"Attacks":{"what":["This"]}}"#, "", DRAW),
            triggered(r#"{"Blocks":{"what":["This"]}}"#, "", GAIN),
        ],
        &[Some("Whenever ~ attacks or blocks, draw a card."); 2]
    )]
    #[case::the_name_chosen_as_it_enters(
        "As ~ enters, choose Khans or Dragons.\n\u{2022} Khans \u{2014} When ~ enters, draw a card.\n\u{2022} Dragons \u{2014} When ~ dies, you gain 1 life.",
        &[triggered(ENTERS, "", DRAW), triggered(DIES, "", GAIN)],
        &[Some("When ~ enters, draw a card."), Some("When ~ dies, you gain 1 life.")]
    )]
    #[case::exerted_as_it_attacks(
        "You may exert ~ as it attacks. When you do, draw a card.",
        &[triggered(r#"{"Attacks":{"what":["This"]}}"#, "", DRAW)],
        &[Some("When you do, draw a card.")]
    )]
    #[case::either_side_of_a_block_with_a_rule_between(
        "Whenever equipped creature blocks or becomes blocked by a creature, draw a card.\nWhen ~ dies, you gain 1 life.",
        &[
            triggered(r#"{"BecomesBlocked":{"what":[{"Type":"Creature"}],"by":["This"]}}"#, "", DRAW),
            r#"{"Keyword":"Flying"}"#.to_owned(),
            triggered(r#"{"BecomesBlocked":{"what":["This"],"by":[{"Type":"Creature"}]}}"#, "", DRAW),
            triggered(DIES, "", GAIN),
        ],
        &[
            Some("Whenever equipped creature blocks or becomes blocked by a creature, draw a card."),
            None,
            Some("Whenever equipped creature blocks or becomes blocked by a creature, draw a card."),
            Some("When ~ dies, you gain 1 life."),
        ]
    )]
    #[case::behind_the_charge_of_a_spacecraft(
        "Station (Tap another creature.)\n1+ | Whenever ~ attacks, draw a card.\n8+ | Flying\nWhen ~ dies, you gain 1 life.",
        &[triggered(ENTERS, "", DRAW), triggered(DIES, "", GAIN)],
        &[Some("Whenever ~ attacks, draw a card."), Some("When ~ dies, you gain 1 life.")]
    )]
    #[case::the_targets_a_condition_reads(
        "Whenever you cast a spell, if it targets one or more permanents, draw a card.",
        &[format!(
            r#"{{"Triggered":{{"when":{ENTERS},"if":{{"Matches":{{"subject":"Triggering","selector":[{{"Targeting":["Other"]}}]}}}},"effects":[{DRAW}]}}}}"#
        )],
        &[Some("Whenever you cast a spell, if it targets one or more permanents, draw a card.")]
    )]
    #[case::a_target_of_its_own_that_the_rule_lacks(
        "When ~ enters, destroy target land.",
        &[triggered(ENTERS, "", DRAW)],
        &[None]
    )]
    fn a_trigger_finds_the_line_it_shares(
        #[case] oracle: &str,
        #[case] abilities: &[String],
        #[case] expected: &[Option<&str>],
    ) {
        assert_eq!(texts(&lines(oracle, false, abilities)), expected);
    }

    const NAMES_COLOR: &str =
        r#"{"Replacement":{"when":{"Enters":{"what":["This"]}},"by":{"Choose":"Color"}}}"#;
    const TAPPED: &str = r#"{"Replacement":{"when":{"Enters":{"what":["This"]}},"by":"Tapped"}}"#;
    const DISCARDS: &str = r#"{"AdditionalCost":{"cost":[{"Discard":{"filter":[{"Type":"Land"}],"count":1}}],"required":true}}"#;

    #[rstest]
    #[case::as_it_enters(
        "Flying\nAs ~ enters, choose a color. (Any.)",
        false,
        &[NAMES_COLOR],
        &[Some("As ~ enters, choose a color.")]
    )]
    #[case::two_by_place(
        "This land enters tapped.\nAs this land enters, choose a color.",
        false,
        &[TAPPED, NAMES_COLOR],
        &[Some("This land enters tapped."), Some("As this land enters, choose a color.")]
    )]
    #[case::two_in_one_line("~ enters tapped. As it enters, choose a color.", false, &[TAPPED, NAMES_COLOR], &[None, None])]
    #[case::another_card_enters("Creatures you control enter tapped.", false, &[TAPPED], &[None])]
    #[case::an_extra_cost_is_no_part_of_the_spell(
        "As an additional cost to cast this spell, discard a land card.\nDraw a card.",
        true,
        &[DISCARDS, r#"{"Spell":{"effects":[{"Draw":{}}]}}"#],
        &[Some("As an additional cost to cast this spell, discard a land card."), Some("Draw a card.")]
    )]
    fn what_a_card_asks_by_itself_finds_its_line(
        #[case] oracle: &str,
        #[case] spell: bool,
        #[case] abilities: &[&str],
        #[case] expected: &[Option<&str>],
    ) {
        let abilities: Vec<String> = abilities.iter().map(|&json| json.to_owned()).collect();
        assert_eq!(texts(&lines(oracle, spell, &abilities)), expected);
    }

    fn charm(modes: usize) -> String {
        let mode = format!(r#"{{"effects":[{DRAW}]}}"#);
        format!(
            r#"{{"Spell":{{"effects":[{{"Modal":{{"modes":[{}]}}}}]}}}}"#,
            vec![mode; modes].join(",")
        )
    }

    #[rstest]
    #[case::bullets("Choose one \u{2014}\n\u{2022} Draw a card.\n\u{2022} Gain 2 life.", 2, &["Draw a card.", "Gain 2 life."])]
    #[case::pawprints(
        "Choose up to five {P} worth of modes.\n{P} \u{2014} Draw a card.\n{P}{P} \u{2014} Gain 2 life.",
        2,
        &["Draw a card.", "Gain 2 life."]
    )]
    #[case::spree("Spree (Choose one or more.)\n+ {2} \u{2014} Draw a card.\n+ {W} \u{2014} Gain 2 life.", 2, &["Draw a card.", "Gain 2 life."])]
    #[case::other_modes("Choose one \u{2014}\n\u{2022} Draw a card.\n\u{2022} Gain 2 life.", 3, &[])]
    fn a_mode_finds_its_bullet_or_none(
        #[case] oracle: &str,
        #[case] modes: usize,
        #[case] expected: &[&str],
    ) {
        let found = lines(oracle, true, &[charm(modes)]);
        let words = found[0].as_ref().map_or(&[][..], |line| &line.modes[..]);
        assert_eq!(words, expected);
    }

    #[rstest]
    #[case::earthbend("Earthbend 3.", true)]
    #[case::named("Exile target artifact.", true)]
    #[case::none("Draw a card.", false)]
    fn a_mode_with_a_target_needs_words_that_aim(#[case] words: &str, #[case] found: bool) {
        let modal = format!(
            r#"{{"Spell":{{"effects":[{{"Modal":{{"modes":[{{"targets":[{{"what":"Opponent"}}],"effects":[{DRAW}]}},{{"effects":[{DRAW}]}}]}}}}]}}}}"#
        );
        let oracle = format!("Choose one \u{2014}\n\u{2022} {words}\n\u{2022} You gain 2 life.");
        assert_eq!(lines(&oracle, true, &[modal])[0].is_some(), found);
    }

    #[rstest]
    #[case::an_event(
        "Flying\nIf an opponent would lose life during your turn, they lose twice that much life instead.",
        &[r#"{"Replacement":{"when":{"LifeLoss":{"who":"Opponents"}},"by":{"LossTimes":2}}}"#],
        &[Some("If an opponent would lose life during your turn, they lose twice that much life instead.")]
    )]
    #[case::entering_and_an_event(
        "Creatures you control enter tapped.\nPrevent all damage that would be dealt to you.",
        &[
            r#"{"Replacement":{"when":{"LifeLoss":{"who":"You"}},"by":{"LossTimes":0}}}"#,
            r#"{"Replacement":{"when":{"Enters":{"what":[{"Type":"Creature"},{"ControlledBy":"You"}]}},"by":"Tapped"}}"#,
        ],
        &[Some("Prevent all damage that would be dealt to you."), Some("Creatures you control enter tapped.")]
    )]
    #[case::two_lines_for_one_rule(
        "If you would lose life, gain it instead.\nIf you would draw a card, skip it instead.",
        &[r#"{"Replacement":{"when":{"LifeLoss":{"who":"You"}},"by":{"LossTimes":2}}}"#],
        &[None]
    )]
    #[case::words_in_quotes_are_another_abilitys(
        "Equipped creature has \"If you would lose life, lose twice that much instead.\"",
        &[r#"{"Replacement":{"when":{"LifeLoss":{"who":"You"}},"by":{"LossTimes":2}}}"#],
        &[None]
    )]
    fn a_replacement_effect_finds_its_line(
        #[case] oracle: &str,
        #[case] rules: &[&str],
        #[case] expected: &[Option<&str>],
    ) {
        let rules: Vec<String> = rules.iter().map(|rule| (*rule).to_owned()).collect();
        assert_eq!(texts(&lines(oracle, false, &rules)), expected);
    }

    #[rstest]
    #[case::its_own_words(
        "When ~ enters, you may pay {1}. When you do, destroy target land. You gain 1 life.",
        1,
        Some("When you do, destroy target land. You gain 1 life.")
    )]
    #[case::two_of_them("When you do, draw a card. When you do, destroy target land.", 1, None)]
    #[case::two_abilities(
        "When ~ enters, you may pay {1}. When you do, destroy target land.",
        2,
        None
    )]
    #[case::none_said("When ~ enters, draw a card.", 1, None)]
    fn an_ability_a_line_makes_has_the_words_of_its_sentence(
        #[case] text: &str,
        #[case] made: usize,
        #[case] expected: Option<&str>,
    ) {
        let does = format!(r#"{{"Reflexive":{{"targets":[],"effects":[{GAIN}]}}}}"#);
        let rules: Ability =
            serde_json::from_str(&triggered(ENTERS, "", &vec![does; made].join(","))).unwrap();
        let line = PrintedLine {
            text: text.to_owned(),
            modes: Vec::new(),
        };
        let printed = PrintedLines::new(vec![(Arc::new(rules), line)]);
        let waits: Ability = serde_json::from_str(&triggered(r#"{"AnyOf":[]}"#, "", GAIN)).unwrap();
        let of = |rules: &Ability| printed.of(rules).map(|line| line.text.clone());
        assert_eq!(of(&waits).as_deref(), expected);
        let another: Ability = serde_json::from_str(&triggered(ENTERS, "", GAIN)).unwrap();
        assert_eq!(of(&another), None);
    }

    #[rstest]
    #[case::after_the_event("When ~ enters, draw a card.", Some("draw a card."))]
    #[case::after_a_list(
        "Whenever a land, artifact, or creature enters, draw a card.",
        Some("draw a card.")
    )]
    #[case::a_chapter_with_a_comma(
        "III \u{2014} Draw two cards, then discard a card.",
        Some("Draw two cards, then discard a card.")
    )]
    #[case::two_chapters("I, II \u{2014} Draw a card.", Some("Draw a card."))]
    #[case::no_event("Draw a card.", None)]
    fn an_effect_begins_after_its_event(#[case] text: &str, #[case] effect: Option<&str>) {
        assert_eq!(effect_start(text).map(|at| &text[at..]), effect);
    }

    #[rstest]
    #[case::the_step_by_its_name(
        "Exile target creature. Return that card at the beginning of the next end step.",
        r#"{"StepBegins":{"step":"End"}}"#,
        Some("Return that card at the beginning of the next end step.")
    )]
    #[case::in_the_middle(
        "Until end of turn, whenever a player gains life, draw a card.",
        r#"{"LifeGained":{"who":"EachPlayer"}}"#,
        Some("Until end of turn, whenever a player gains life, draw a card.")
    )]
    #[case::with_what_carries_it_on(
        "When you next cast a spell this turn, copy it. You may choose new targets for the copy. Draw a card.",
        r#"{"LifeGained":{"who":"You"}}"#,
        Some(
            "When you next cast a spell this turn, copy it. You may choose new targets for the copy."
        )
    )]
    #[case::how_long_it_lasts(
        "Exile target creature until ~ leaves the battlefield.",
        r#"{"LifeGained":{"who":"You"}}"#,
        Some("Exile target creature until ~ leaves the battlefield.")
    )]
    #[case::what_a_token_has(
        "Create a token with \"When this token dies, draw a card.\" Sacrifice it at the beginning of the next end step.",
        r#"{"StepBegins":{"step":"End"}}"#,
        Some("Sacrifice it at the beginning of the next end step.")
    )]
    #[case::another_step(
        "Return that card at the beginning of the next end step.",
        r#"{"StepBegins":{"step":"Upkeep"}}"#,
        None
    )]
    fn a_delayed_ability_has_the_sentence_that_sets_it_up(
        #[case] text: &str,
        #[case] when: &str,
        #[case] expected: Option<&str>,
    ) {
        let sets_up = format!(r#"{{"DelayedTrigger":{{"when":{when},"effects":[{GAIN}]}}}}"#);
        let rules: Ability = serde_json::from_str(&activated(r#""{1}""#, "", &sets_up)).unwrap();
        let line = PrintedLine {
            text: text.to_owned(),
            modes: Vec::new(),
        };
        let printed = PrintedLines::new(vec![(Arc::new(rules), line)]);
        let does: Vec<Effect> = serde_json::from_str(&format!("[{GAIN}]")).unwrap();
        assert_eq!(printed.later(&does), expected);
    }

    #[rstest]
    #[case::a_siege(
        "As ~ enters, choose Khans or Dragons. (Any.)\n\u{2022} Khans \u{2014} Draw a card.\n\u{2022} Dragons \u{2014} You gain 1 life.",
        &[("Khans", Some("Draw a card.")), ("Dragons", Some("You gain 1 life.")), ("Sultai", None)]
    )]
    #[case::the_bullets_of_modes(
        "Choose one \u{2014}\n\u{2022} Khans \u{2014} Draw a card.",
        &[("Khans", None)]
    )]
    fn a_word_chosen_as_the_card_enters_says_what_it_gives(
        #[case] oracle: &str,
        #[case] words: &[(&str, Option<&str>)],
    ) {
        let lines = PrintedLines::default().with_choices(oracle);
        for (word, gives) in words {
            assert_eq!(lines.given_by(word), *gives, "{word}");
        }
    }

    #[rstest]
    #[case::when_you_do(
        "you may sacrifice a creature. When you do, choose one \u{2014}",
        2,
        true
    )]
    #[case::when_you_pay(
        "you may pay {G} up to three times. When you pay this cost one or more times, choose up to that many \u{2014}",
        2,
        true
    )]
    #[case::other_modes("you may pay {1}. When you do, choose one \u{2014}", 3, false)]
    fn an_ability_a_line_makes_has_the_modes_under_it(
        #[case] says: &str,
        #[case] modes: usize,
        #[case] found: bool,
    ) {
        let mode = format!(r#"{{"effects":[{DRAW}]}}"#);
        let modal = format!(
            r#"{{"Modal":{{"modes":[{}]}}}}"#,
            vec![mode; modes].join(",")
        );
        let rules = triggered(
            ENTERS,
            "",
            &format!(r#"{{"Reflexive":{{"targets":[],"effects":[{modal}]}}}}"#),
        );
        let oracle =
            format!("Whenever ~ attacks, {says}\n\u{2022} Draw a card.\n\u{2022} You gain 2 life.");
        let whole = lines(&oracle, false, std::slice::from_ref(&rules));
        assert_eq!(whole[0].is_some(), found);
        let Some(line) = whole.into_iter().next().flatten() else {
            return;
        };
        let printed = PrintedLines::new(vec![(
            Arc::new(serde_json::from_str(&rules).unwrap()),
            line,
        )]);
        let waits: Ability =
            serde_json::from_str(&triggered(r#"{"AnyOf":[]}"#, "", &modal)).unwrap();
        let line = printed.of(&waits).unwrap();
        assert!(line.text.starts_with("When you "), "{}", line.text);
        assert!(
            line.text
                .ends_with("\n\u{2022} Draw a card.\n\u{2022} You gain 2 life.")
        );
        assert_eq!(line.modes, ["Draw a card.", "You gain 2 life."]);
    }

    #[test]
    fn the_lines_of_a_spell_are_one_rule() {
        let found = lines(
            "This spell costs {1} less to cast.\nYou gain 2 life.\nDraw a card.",
            true,
            &[format!(r#"{{"Spell":{{"effects":[{DRAW}]}}}}"#)],
        );
        assert_eq!(texts(&found), [Some("You gain 2 life.\nDraw a card.")]);
    }

    #[rstest]
    #[case::ahead(
        "If an opponent gained life this turn, you may pay {B} rather than pay this spell's mana cost.\nTarget player loses 5 life and you gain 5 life.",
        Some("an opponent gained life this turn")
    )]
    #[case::behind(
        "You may pay {B} rather than pay this spell's mana cost if there are thirteen or more creatures on the battlefield.\nEach player sacrifices thirteen creatures of their choice.",
        Some("there are thirteen or more creatures on the battlefield")
    )]
    #[case::for_nothing(
        "If this spell is the first spell you've cast this game, you may cast it without paying its mana cost.",
        Some("this spell is the first spell you've cast this game")
    )]
    #[case::a_comma_inside(
        "If you control a Plains, an Island, or a Swamp, you may cast this spell without paying its mana cost.",
        Some("you control a Plains, an Island, or a Swamp")
    )]
    #[case::no_condition("You may pay 1 life rather than pay this spell's mana cost.", None)]
    #[case::two_prices(
        "If you control a Plains, you may cast this spell without paying its mana cost.\nIf you control a Forest, you may pay {G} rather than pay this spell's mana cost.",
        None
    )]
    #[case::another_spell(
        "If you control a Plains, you may cast that card without paying its mana cost.",
        None
    )]
    fn the_condition_of_another_price_is_the_cards_own(
        #[case] oracle: &str,
        #[case] wanted: Option<&str>,
    ) {
        let lines = PrintedLines::default().with_choices(oracle);
        assert_eq!(lines.other_price_if(), wanted);
    }
}
