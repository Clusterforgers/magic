//! The printed line of each rule of a face, for the abilities and modes the card writer has no words for.
//!
//! A rule is matched to its line once, as the card is assembled: by its kind, by the symbols of its cost and by its
//! place among the rules and lines alike in both. A match stands only while as many lines as rules are alike and both
//! name a target or neither does; any doubt leaves the rule without a line, since a wrong line is worse than none.

use std::sync::Arc;

use crate::ability::{Ability, LoyaltyCost};
use crate::compile::{ClauseKind, classify_clause, render_cost};
use crate::cost::Cost;
use crate::effect::{Effect, Mode, branches};
use crate::refs::Pred;
use crate::trigger::{ReplaceWhen, TriggerPattern};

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
pub struct PrintedLines(Arc<[(Arc<Ability>, PrintedLine)]>);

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
        PrintedLines(lines.into())
    }

    /// The line that prints `rules`.
    pub fn of(&self, rules: &Ability) -> Option<&PrintedLine> {
        self.0
            .iter()
            .find(|(known, _)| **known == *rules)
            .map(|(_, line)| line)
    }

    /// The line of the modal rule whose modes are `modes`.
    pub fn of_modes(&self, modes: &[Mode]) -> Option<&PrintedLine> {
        self.0
            .iter()
            .find(|(rules, _)| modal(rules.effects()).is_some_and(|known| known == modes))
            .map(|(_, line)| line)
    }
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
    /// How the card itself enters: "As ~ enters, choose a color.".
    Enters,
}

/// The printed line of each of `abilities`, the rules of a face printed with `oracle`; `spell` for an instant or sorcery.
pub fn printed_lines(oracle: &str, spell: bool, abilities: &[Ability]) -> Vec<Option<PrintedLine>> {
    let mut lines: Vec<(Key, Paragraph)> = Vec::new();
    for paragraph in paragraphs(oracle) {
        let Some((key, text)) = line_key(&paragraph.text, spell) else {
            continue;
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
    let keys: Vec<Option<Key>> = abilities.iter().map(rule_key).collect();
    abilities
        .iter()
        .enumerate()
        .map(|(at, ability)| {
            let key = keys.get(at)?.as_ref()?;
            let alike = keys.iter().flatten().filter(|other| *other == key).count();
            let found: Vec<&Paragraph> = lines
                .iter()
                .filter(|(other, _)| other == key)
                .map(|(_, line)| line)
                .collect();
            let place = keys[..at]
                .iter()
                .flatten()
                .filter(|other| *other == key)
                .count();
            let line = found.get(place).filter(|_| found.len() == alike)?;
            fitting(ability, line)
        })
        .collect()
}

/// The words of `line` for `ability` while they agree on what they can be compared by.
fn fitting(ability: &Ability, line: &Paragraph) -> Option<PrintedLine> {
    let whole = with_bullets(line);
    let modes = modal(ability.effects());
    let aims = !ability.targets().is_empty()
        || modes.is_some_and(|modes| modes.iter().any(|mode| !mode.targets.is_empty()));
    if aims && !names_target(&whole) {
        return None;
    }
    // A target the rule lacks belongs to an ability in quotes or to another line.
    if !aims && names_target(&unquoted(&whole)) {
        return None;
    }
    let words = modes
        .filter(|modes| modes.len() == line.modes.len())
        .filter(|modes| {
            modes
                .iter()
                .zip(&line.modes)
                .all(|(mode, words)| mode.targets.is_empty() != names_target(&unquoted(words)))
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
        if line.is_empty() {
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
        ClauseKind::Static if enters_itself(text) => Some((Key::Enters, whole())),
        _ => None,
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
            _ => Key::Triggered,
        },
        Ability::Spell { .. } => Key::Spell,
        Ability::AdditionalCost { .. } => Key::ExtraCost,
        Ability::Replacement {
            when: ReplaceWhen::Enters { what },
            ..
        } if what.0.contains(&Pred::This) => Key::Enters,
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

    #[test]
    fn the_lines_of_a_spell_are_one_rule() {
        let found = lines(
            "This spell costs {1} less to cast.\nYou gain 2 life.\nDraw a card.",
            true,
            &[format!(r#"{{"Spell":{{"effects":[{DRAW}]}}}}"#)],
        );
        assert_eq!(texts(&found), [Some("You gain 2 life.\nDraw a card.")]);
    }
}
