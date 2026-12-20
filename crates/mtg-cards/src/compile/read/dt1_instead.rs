//! dt1: damage and tokens whose amount changes under a condition (`Amount::When`), written as the card prints them:
//! the ability with the amount it has otherwise, then the other amount "instead" ("~ deals 3 damage to any target.
//! ~ deals 5 damage instead if a creature died this turn.", "If that creature has toxic, ~ deals 4 damage to that
//! creature instead.", "If this spell was kicked, create twelve of those tokens instead."). The condition is worded by
//! the writers of an `If` (`gn1js_if_texts`).

use super::render::capitalize;
use crate::ability::Ability;
use crate::effect::Effect;
use crate::refs::{Pred, Ref, Selector, TargetSpec, Targetable};
use crate::trigger::Step;
use crate::value::{Amount, Cmp, Condition, StatKind, TurnTally};

/// The most wordings of one part taken.
const DT1_TAKE: usize = 6;

/// The amount of a damage or token effect that changes under a condition.
fn when_of(effect: &Effect) -> Option<(&Condition, &Amount, &Amount)> {
    let amount = match effect {
        Effect::DealDamage { amount, .. } => amount,
        Effect::CreateToken { count, .. } => count,
        _ => return None,
    };
    match amount {
        Amount::When {
            condition,
            then,
            otherwise,
        } => Some((condition, then, otherwise)),
        _ => None,
    }
}

/// The effect with the amount of one branch in place of the conditional one.
fn with_amount(effect: &Effect, branch: &Amount) -> Effect {
    let mut changed = effect.clone();
    match &mut changed {
        Effect::DealDamage { amount, .. } => *amount = branch.clone(),
        Effect::CreateToken { count, .. } => *count = branch.clone(),
        _ => {}
    }
    changed
}

/// What a card calls the one target after naming it: "that creature", "that permanent", "that player".
fn target_nouns(targets: &[TargetSpec]) -> Vec<&'static str> {
    let Some(spec) = targets.first() else {
        return Vec::new();
    };
    let mut nouns = vec!["it"];
    match &spec.what {
        Targetable::Player | Targetable::Opponent => nouns.push("that player"),
        Targetable::AnyTarget => nouns.extend(["that permanent or player", "that target"]),
        Targetable::Object(selector) => {
            let creature = selector
                .0
                .contains(&Pred::Type(mtg_core::card::CardType::Creature));
            if creature && selector.0.len() <= 4 {
                nouns.push("that creature");
            }
            nouns.extend(["that permanent", "that target"]);
        }
        _ => {}
    }
    nouns
}

/// The sentences of the other branch, without the period: as written, and with what an earlier sentence named said
/// again ("~ deals 5 damage to it", "it deals 4 damage to that creature", "~ deals 5 damage", "create twelve of those
/// tokens").
fn branch_sentences(text: &str, targets: &[TargetSpec]) -> Vec<String> {
    let mut out = vec![text.to_owned()];
    let nouns = target_nouns(targets);
    if let Some((head, to)) = text.split_once(" damage to ") {
        // The source again: "~ deals" or "it deals"; the recipient left out or named again.
        let heads = [head.to_owned(), head.replacen("~ deals", "it deals", 1)];
        for head in heads.iter().filter(|head| head.contains(" deals ")) {
            out.push(format!("{head} damage"));
            out.push(format!("{head} damage to {to}"));
            for noun in &nouns {
                out.push(format!("{head} damage to {noun}"));
            }
        }
    }
    // "create twelve of those tokens": the count of the tokens the first sentence describes.
    if let Some(rest) = text.strip_prefix("create ") {
        let count = rest.split(' ').next().unwrap_or_default();
        if !matches!(count, "a" | "an") && rest.contains(" tokens") {
            out.push(format!("create {count} of those tokens"));
        }
        if matches!(count, "a" | "an") && rest.contains(" token") {
            out.push("create one of those tokens".to_owned());
        }
    }
    out.dedup();
    out
}

/// Adds the wordings of an ability whose last effects change their amount under one condition: the ability with the
/// amounts they have otherwise, then a sentence with the other amounts "instead".
pub(super) fn dt1_instead_wordings(
    ability: &Ability,
    written: fn(&Ability) -> Vec<String>,
    texts: &mut Vec<String>,
) {
    let effects = ability.effects();
    let trailing = effects
        .iter()
        .rev()
        .take_while(|effect| when_of(effect).is_some())
        .count();
    if trailing == 0 || !super::written_memo::may_join() {
        return;
    }
    let (lead, changing) = effects.split_at(effects.len() - trailing);
    let Some((condition, ..)) = when_of(&changing[0]) else {
        return;
    };
    // One condition for all of them, and no amount of nothing ("instead it deals 10 damage" is another step).
    let one = changing.iter().all(|effect| {
        when_of(effect).is_some_and(|(other, then, otherwise)| {
            other == condition && *then != Amount::Fixed(0) && *otherwise != Amount::Fixed(0)
        })
    });
    if !one || lead.iter().any(contains_when) {
        return;
    }
    // The amount it has otherwise first; or, for a condition that has an opposite, the other amount first and the
    // opposite condition with the amount it has otherwise ("If you control a snow Swamp, ... 2 damage ... instead").
    let mut orders = vec![(false, condition.clone())];
    if let Some(opposite) = opposite(condition) {
        orders.push((true, opposite));
    }
    for (swapped, condition) in orders {
        let mut first = ability.clone();
        let mut later = Vec::with_capacity(changing.len());
        if let Some(list) = first.effects_mut() {
            for (at, effect) in changing.iter().enumerate() {
                let Some((_, then, otherwise)) = when_of(effect) else {
                    return;
                };
                let (now, after) = if swapped {
                    (then, otherwise)
                } else {
                    (otherwise, then)
                };
                list[lead.len() + at] = with_amount(effect, now);
                later.push(with_amount(effect, after));
            }
        }
        instead_texts(ability, &first, later, &condition, written, texts);
    }
}

/// The condition that holds exactly when this one does not, for a comparison with a number.
fn opposite(condition: &Condition) -> Option<Condition> {
    let Condition::Compare { left, op, right } = condition else {
        return None;
    };
    let Amount::Fixed(number) = right else {
        return None;
    };
    let (op, number) = match (op, number) {
        // "you control no snow Swamps" against "you control a snow Swamp".
        (Cmp::Eq, 0) => (Cmp::Ge, 1),
        (Cmp::Ge, 1) => (Cmp::Eq, 0),
        (Cmp::Ge, n) => (Cmp::Lt, *n),
        (Cmp::Lt, n) => (Cmp::Ge, *n),
        (Cmp::Gt, n) => (Cmp::Le, *n),
        (Cmp::Le, n) => (Cmp::Gt, *n),
        _ => return None,
    };
    Some(Condition::Compare {
        left: left.clone(),
        op,
        right: Amount::Fixed(number),
    })
}

/// The wordings of the ability `first` then the sentence of the `later` effects under the condition, with "instead".
fn instead_texts(
    ability: &Ability,
    first: &Ability,
    later: Vec<Effect>,
    condition: &Condition,
    written: fn(&Ability) -> Vec<String>,
    texts: &mut Vec<String>,
) {
    let targets = ability.targets().to_vec();
    let conditions = condition_texts(condition, ability);
    super::written_memo::as_parts(|| {
        let firsts: Vec<String> = written(first).into_iter().take(DT1_TAKE).collect();
        let alone = Ability::Spell {
            targets: targets.clone(),
            effects: later,
        };
        let mut seconds = Vec::new();
        for text in written(&alone).into_iter().take(DT1_TAKE) {
            let Some(sentence) = text.strip_suffix('.') else {
                continue;
            };
            let sentence = lower_first(sentence);
            for branch in branch_sentences(&sentence, &targets) {
                if !seconds.contains(&branch) {
                    seconds.push(branch);
                }
            }
        }
        for head in &firsts {
            // A sentence that ends in a quoted ability ends with the quote's period.
            let head = head
                .strip_suffix(".\".")
                .map_or_else(|| head.clone(), |quoted| format!("{quoted}.\""));
            for condition in conditions.iter().take(DT1_TAKE) {
                for second in &seconds {
                    for tail in [
                        format!("If {condition}, {second} instead."),
                        format!("{} instead if {condition}.", capitalize(second)),
                        format!("If {condition}, instead {second}."),
                    ] {
                        let text = format!("{head} {tail}");
                        if !texts.contains(&text) {
                            texts.push(text);
                        }
                    }
                }
            }
        }
    });
}

/// The wordings of the condition: those of the `If` writers, then the ones cards print beside an amount that changes
/// ("If that creature has toxic", "If the creature had power 4 or greater", "If at least three red mana was spent to
/// cast this spell", "If five or more mana was spent to cast that spell", "If you cast this spell during your main
/// phase", "if this spell's additional cost was paid").
pub(super) fn condition_texts(condition: &Condition, ability: &Ability) -> Vec<String> {
    let ifs = super::gn1js_objects::gn1js_if_texts(condition, ability.targets());
    let spell = matches!(ability, Ability::Spell { .. });
    let more: Vec<String> = match condition {
        Condition::AdditionalCostPaid if spell => {
            vec!["this spell's additional cost was paid".to_owned()]
        }
        Condition::All(parts) if spell && is_main_phase(parts) => {
            vec!["you cast this spell during your main phase".to_owned()]
        }
        Condition::Compare {
            left,
            op: Cmp::Ge,
            right: Amount::Fixed(number),
        } => at_least_texts(left, *number, ability),
        // "If that creature is a Kraken, Leviathan, Octopus, or Serpent" (Krothuss, Lord of the Deep).
        Condition::Matches {
            subject: Ref::Target(0),
            selector,
        } => target_quality_texts(selector, ability.targets()),
        // A party of four is full (CR 700.8).
        Condition::Compare {
            left: Amount::Party(Ref::You),
            op: Cmp::Eq,
            right: Amount::Fixed(4),
        } => vec!["you have a full party".to_owned()],
        _ => Vec::new(),
    };
    let mut texts = more;
    for text in ifs {
        if !texts.contains(&text) {
            texts.push(text);
        }
    }
    texts
}

/// Whether the conditions are "it's your turn and your main phase".
fn is_main_phase(parts: &[Condition]) -> bool {
    matches!(parts, [Condition::YourTurn, Condition::Any(steps)]
        if *steps == [Condition::Step(Step::Main1), Condition::Step(Step::Main2)])
}

/// The wordings of an amount at least a number, as cards print them beside a changed amount.
fn at_least_texts(left: &Amount, number: i32, ability: &Ability) -> Vec<String> {
    let word = u32::try_from(number)
        .ok()
        .and_then(super::amounts::count_word);
    match left {
        // "If that creature has toxic": a quality of the one target, its card types left to the target's words.
        Amount::CountOf {
            of: Ref::Target(0),
            filter,
        } if number == 1 => target_quality_texts(filter, ability.targets()),
        Amount::Stat {
            of: Ref::Triggering,
            stat: StatKind::Power,
        } => vec![
            format!("the creature had power {number} or greater"),
            format!("that creature had power {number} or greater"),
        ],
        Amount::Stat {
            of: Ref::Triggering,
            stat: StatKind::ManaSpent,
        } => word.map_or_default(|word| {
            vec![format!("{word} or more mana was spent to cast that spell")]
        }),
        Amount::Tallied {
            who: Ref::You,
            what: TurnTally::Drawn,
        } => {
            word.map_or_default(|word| vec![format!("you've drawn {word} or more cards this turn")])
        }
        Amount::Tallied {
            who: Ref::You,
            what: TurnTally::DungeonsCompleted,
        } if number == 1 => vec!["you've completed a dungeon".to_owned()],
        Amount::ManaSpent {
            of: Some(kind),
            from: None,
        } if matches!(ability, Ability::Spell { .. }) => {
            let (Some(word), Some(color)) = (word, kind.color()) else {
                return Vec::new();
            };
            let color = super::selectors::color_name(color);
            vec![format!(
                "at least {word} {color} mana was spent to cast this spell"
            )]
        }
        _ => Vec::new(),
    }
}

/// "that creature has toxic", "that permanent is green", "it's white or blue": a quality of the one target in the
/// words a card says it with, the target's own card types left out.
fn target_quality_texts(filter: &Selector, targets: &[TargetSpec]) -> Vec<String> {
    let Some(spec) = targets.first() else {
        return Vec::new();
    };
    let named: Vec<&Pred> = match &spec.what {
        Targetable::Object(selector) => selector.0.iter().collect(),
        _ => Vec::new(),
    };
    let mut qualities = Vec::new();
    for pred in &filter.0 {
        if matches!(pred, Pred::Type(_)) && named.contains(&pred) {
            continue;
        }
        let Some(quality) = quality_texts(pred) else {
            return Vec::new();
        };
        qualities.push(quality);
    }
    let [quality] = qualities.as_slice() else {
        return Vec::new();
    };
    let mut out = Vec::new();
    for subject in target_nouns(targets) {
        for said in quality {
            let said = match (subject, said.strip_prefix("is ")) {
                ("it", Some(rest)) => format!("it's {rest}"),
                _ => format!("{subject} {said}"),
            };
            out.push(said);
        }
    }
    out
}

/// The predicate words of one quality: "is green", "is white or blue", "has a +1/+1 counter on it", "has flying".
fn quality_texts(pred: &Pred) -> Option<Vec<String>> {
    Some(match pred {
        Pred::Color(color) => vec![format!("is {}", super::selectors::color_name(*color))],
        Pred::AnyOf(options) => {
            let subtypes: Option<Vec<&str>> = options
                .iter()
                .map(|option| match option {
                    Pred::Subtype(subtype) => Some(subtype.0.as_str()),
                    _ => None,
                })
                .collect();
            if let Some(names) = subtypes {
                return subtypes_text(&names).map(|said| vec![said]);
            }
            let colors: Vec<&str> = options
                .iter()
                .map(|option| match option {
                    Pred::Color(color) => Some(super::selectors::color_name(*color)),
                    _ => None,
                })
                .collect::<Option<_>>()?;
            let [first, second] = colors.as_slice() else {
                return None;
            };
            vec![
                format!("is {first} or {second}"),
                format!("is {first} and/or {second}"),
            ]
        }
        Pred::HasCounter(kind) => {
            let kind = super::counters::kind_text(kind)?;
            vec![format!(
                "has {} {kind} counter on it",
                super::triggers::article(kind)
            )]
        }
        Pred::HasKeyword(keyword) => {
            vec![format!("has {}", super::selectors::keyword_text(keyword)?)]
        }
        Pred::HasKeywordNamed(name) => vec![format!("has {}", name.to_lowercase())],
        Pred::Subtype(subtype) => {
            let name = &subtype.0;
            let article = super::triggers::article(name);
            vec![format!("is {article} {name}")]
        }
        _ => return None,
    })
}

/// "is a Kraken, Leviathan, Octopus, or Serpent" for two or more subtypes.
fn subtypes_text(names: &[&str]) -> Option<String> {
    let (final_name, others) = names.split_last()?;
    let first = others.first()?;
    let listed = match others {
        [only] => format!("{only} or {final_name}"),
        _ => format!("{}, or {final_name}", others.join(", ")),
    };
    Some(format!("is {} {listed}", super::triggers::article(first)))
}

/// Whether an effect changes an amount under a condition.
fn contains_when(effect: &Effect) -> bool {
    when_of(effect).is_some()
}

/// The text with its first letter in lower case, as a sentence that goes on after other words.
fn lower_first(text: &str) -> String {
    let mut chars = text.chars();
    match chars.next() {
        Some(first) if !text.starts_with('~') => {
            first.to_lowercase().chain(chars).collect::<String>()
        }
        _ => text.to_owned(),
    }
}
