//! Choices of modes whose header the plain "choose one —" writer does not word: Spree (CR 702.172) and Tiered (CR
//! 702.183), where each mode adds its own cost ("+ {1} — Draw a card.", "• Fire — {0} — ..."), and a choice that widens
//! while a condition holds ("Choose one. If this spell was kicked, choose both instead."). Written from the data only.

use super::amounts::{count_word, number_word};
use super::choices::bullets;
use super::conditional::condition_texts;
use super::modal::{self, BULLET, DASH};
use super::tokens::Reader;
use super::{conditional, costs};
use crate::cost::{Cost, CostItem};
use crate::effect::{Effect, Mode};
use crate::refs::{Bounds, Ref};
use crate::value::{Amount, Condition};

/// At most this many wordings of the whole choice are kept: the product of every mode's lines grows fast.
const MOST: usize = 64;

/// Each header with a line for each mode after it, each mode in every wording `line` gives it; the last line has no
/// period, which the sentence that holds the text adds. The headers go in front once the lines are written, so their
/// wordings do not use up the room for the wordings of the modes.
fn with_lines(
    heads: &[String],
    modes: &[Mode],
    line: impl Fn(usize, &Mode) -> Vec<String>,
) -> Vec<String> {
    let mut texts = vec![String::new()];
    for (at, mode) in modes.iter().enumerate() {
        let lines = line(at, mode);
        let stop = if at + 1 == modes.len() { "" } else { "." };
        texts = texts
            .iter()
            .flat_map(|so_far| {
                lines
                    .iter()
                    .map(move |line| format!("{so_far}\n{line}{stop}"))
            })
            .take(MOST)
            .collect();
    }
    heads
        .iter()
        .flat_map(|head| texts.iter().map(move |text| format!("{head}{text}")))
        .collect()
}

/// The mana of a cost that is only mana, as printed ("{2}{R}").
fn mana(cost: &Cost) -> Option<String> {
    let [CostItem::Mana(mana)] = cost.0.as_slice() else {
        return None;
    };
    serde_json::to_value(mana).ok()?.as_str().map(str::to_owned)
}

/// The lines of a mode without the name the card may print before it.
fn unnamed(mode: &Mode) -> Vec<String> {
    let plain = Mode {
        label: None,
        ..mode.clone()
    };
    bullets(&plain)
}

/// "Spree" and a "+ {cost} — ..." line for each mode, for one or more of modes that each add a cost; "Tiered" and a
/// "• Name — {cost} — ..." line for each mode, for exactly one of named modes that each add a cost. Empty for any other
/// choice.
fn mo1_cost_texts(choose: &Bounds, modes: &[Mode], costs: &[Cost]) -> Vec<String> {
    let Some(costs) = costs.iter().map(mana).collect::<Option<Vec<String>>>() else {
        return Vec::new();
    };
    if costs.len() != modes.len() || modes.len() < 2 {
        return Vec::new();
    }
    if choose.is_one() {
        if modes.iter().any(|mode| mode.label.is_none()) {
            return Vec::new();
        }
        return with_lines(&["Tiered".to_owned()], modes, |at, mode| {
            let (Some(cost), Some(label)) = (costs.get(at), &mode.label) else {
                return Vec::new();
            };
            unnamed(mode)
                .into_iter()
                .map(|line| format!("{BULLET} {label} {DASH} {cost} {DASH} {line}"))
                .collect()
        });
    }
    let every = match &choose.max {
        None => true,
        Some(Amount::Fixed(most)) => usize::try_from(*most).ok() == Some(modes.len()),
        Some(_) => false,
    };
    if choose.fixed_min() != Some(1) || !every {
        return Vec::new();
    }
    with_lines(&["Spree".to_owned()], modes, |at, mode| {
        let Some(cost) = costs.get(at) else {
            return Vec::new();
        };
        bullets(mode)
            .into_iter()
            .map(|line| format!("+ {cost} {DASH} {line}"))
            .collect()
    })
}

/// The wordings of a choice of modes with plain flags that the plain writer does not word: modes that add a cost, or a
/// choice that widens while a condition holds.
pub(super) fn mo1_texts(
    plain: bool,
    choose: &Bounds,
    modes: &[Mode],
    costs: &[Cost],
) -> Vec<String> {
    match (plain, costs.is_empty()) {
        (false, _) => Vec::new(),
        (true, false) => mo1_cost_texts(choose, modes, costs),
        (true, true) => mo1_instead_texts(choose, modes),
    }
}

/// A bound as a fixed number, or as two numbers chosen by a condition: `(condition, when it holds, otherwise)`.
fn split(amount: &Amount) -> Option<(Option<&Condition>, i32, i32)> {
    match amount {
        Amount::Fixed(number) => Some((None, *number, *number)),
        Amount::When {
            condition,
            then,
            otherwise,
        } => match (&**then, &**otherwise) {
            (Amount::Fixed(then), Amount::Fixed(otherwise)) => {
                Some((Some(condition), *then, *otherwise))
            }
            _ => None,
        },
        _ => None,
    }
}

/// What the choice becomes while the condition holds, as the card words it after "If ..., ": none for bounds no card
/// words.
fn widened(least: i32, most: i32, modes: usize) -> Vec<String> {
    let modes = i32::try_from(modes).unwrap_or(0);
    let word = |number: i32| u32::try_from(number).ok().and_then(count_word);
    match (least, most) {
        (2, 2) if modes == 2 => vec!["choose both instead".to_owned()],
        (1, 2) if modes == 2 => vec!["you may choose both instead".to_owned()],
        (1, most) if most == modes && modes >= 3 => vec!["choose one or more instead".to_owned()],
        (0, most) if most == modes => vec!["choose any number instead".to_owned()],
        (least, most) if least == most && least >= 2 && least < modes => word(least)
            .map(|word| format!("choose {word} instead"))
            .into_iter()
            .collect(),
        (1, most) if most >= 2 && most < modes => word(most)
            .map(|word| format!("you may choose {word} instead"))
            .into_iter()
            .collect(),
        _ => Vec::new(),
    }
}

/// The condition in each wording a card gives it in the header of a choice: as the condition reads after "if", said of
/// the spell as it is cast ("as you cast this spell") or of a trigger's spell ("it was kicked").
fn said(condition: &Condition) -> Vec<String> {
    let mut texts = Vec::new();
    for text in condition_texts(condition) {
        if let Some(rest) = text.strip_prefix("this spell ") {
            texts.push(format!("it {rest}"));
        }
        if !text.contains("this spell") {
            texts.push(format!("{text} as you cast this spell"));
        }
        texts.push(text);
    }
    if *condition == Condition::AdditionalCostPaid {
        texts.push("this spell's additional cost was paid".to_owned());
        texts.push("this spell was cast using teamwork".to_owned());
    }
    texts
}

/// "choose one. If <condition>, choose both instead." and the bullets, for a choice of one that widens while a condition
/// holds; empty for any other choice.
fn mo1_instead_texts(choose: &Bounds, modes: &[Mode]) -> Vec<String> {
    let Some(max) = &choose.max else {
        return Vec::new();
    };
    let (Some((low_if, least, low_else)), Some((high_if, most, high_else))) =
        (split(&choose.min), split(max))
    else {
        return Vec::new();
    };
    let condition = match (low_if, high_if) {
        (Some(low), Some(high)) if low == high => low,
        (None, Some(high)) => high,
        _ => return Vec::new(),
    };
    if low_else != 1 || high_else != 1 || modes.len() < 2 {
        return Vec::new();
    }
    let heads: Vec<String> = said(condition)
        .iter()
        .flat_map(|held| {
            widened(least, most, modes.len())
                .into_iter()
                .map(move |wide| format!("choose one. If {held}, {wide}."))
        })
        .collect();
    with_lines(&heads, modes, |_, mode| {
        bullets(mode)
            .into_iter()
            .map(|line| format!("{BULLET} {line}"))
            .collect()
    })
}

/// "Spree" and its "+ {cost} — ..." lines, or "Tiered" and its "• Name — {cost} — ..." lines, as one choice whose modes
/// each add their cost.
pub(super) fn mo1_read_costs(r: &mut Reader<'_>) -> Option<Vec<Effect>> {
    let tiered = if r.word("spree") {
        false
    } else if r.word("tiered") {
        true
    } else {
        return None;
    };
    let (mut modes, mut costs) = (Vec::new(), Vec::new());
    while r.punct(if tiered { BULLET } else { '+' }) {
        let label = if tiered {
            Some(r.attempt(modal::label)?)
        } else {
            None
        };
        costs.push(Cost(vec![CostItem::Mana(costs::mana(r)?)]));
        r.punct(DASH).then_some(())?;
        let mut mode = modal::mode_until(r, if tiered { BULLET } else { '+' })?;
        mode.label = label;
        modes.push(mode);
    }
    (modes.len() >= 2).then_some(())?;
    let choose = if tiered {
        Bounds::default()
    } else {
        Bounds {
            min: Amount::Fixed(1),
            max: Some(Amount::Fixed(i32::try_from(modes.len()).ok()?)),
        }
    };
    Some(vec![Effect::Modal {
        who: Ref::You,
        choose,
        repeat: false,
        at_random: false,
        different_players: false,
        none_or_most: false,
        once_each_turn: false,
        once_ever: false,
        all_if: None,
        mode_costs: costs,
        extra_mode_cost: None,
        pawprints: Vec::new(),
        modes,
    }])
}

/// What a widened choice allows, as read after "If ..., ": the fewest and the most, the most as every mode (`None`).
fn widening(r: &mut Reader<'_>) -> Option<(i32, Option<i32>)> {
    let may = r.words("you may");
    r.need("choose")?;
    let bounds = if r.words("one or more") {
        (1, None)
    } else if r.words("any number") {
        (0, None)
    } else if r.word("both") {
        (if may { 1 } else { 2 }, Some(2))
    } else {
        let number = i32::try_from(number_word(r.take_word()?)?).ok()?;
        (number >= 2).then_some(())?;
        (if may { 1 } else { number }, Some(number))
    };
    r.need("instead")?;
    r.punct('.').then_some(bounds)
}

/// "this spell's additional cost was paid" and "this spell was cast using teamwork", the source read as one token.
fn paid(r: &mut Reader<'_>) -> Option<()> {
    r.source().then_some(())?;
    if r.punct('\'') {
        r.word("s").then_some(())?;
        r.need("additional cost was paid")
    } else {
        r.need("was cast using teamwork")
    }
}

/// The condition of a widened choice: the cost of the spell as it was cast, or how the game stands, with "as you cast
/// this spell" after it.
fn widened_condition(r: &mut Reader<'_>) -> Option<Condition> {
    if r.attempt(paid).is_some() {
        return Some(Condition::AdditionalCostPaid);
    }
    if r.words("it was kicked") {
        return Some(Condition::Kicked);
    }
    let condition = conditional::if_condition(r)?;
    if r.words("as you cast") {
        r.source().then_some(())?;
    }
    Some(condition)
}

/// ". If <condition>, choose both instead." after "choose one": the bounds of the choice, each the widened number while
/// the condition holds and one otherwise; `modes` is the number of modes, which "one or more" allows at most.
pub(super) fn mo1_read_widened(r: &mut Reader<'_>) -> Option<(Condition, i32, Option<i32>)> {
    r.punct('.').then_some(())?;
    r.need("if")?;
    let condition = widened_condition(r)?;
    r.punct(',').then_some(())?;
    let (least, most) = widening(r)?;
    Some((condition, least, most))
}

/// The bounds of a widened choice once the number of modes is known.
pub(super) fn mo1_widened_bounds(
    condition: &Condition,
    least: i32,
    most: Option<i32>,
    modes: usize,
) -> Option<Bounds> {
    let modes = i32::try_from(modes).ok()?;
    let most = most.unwrap_or(modes);
    (most <= modes).then_some(())?;
    let when = |then: i32| Amount::When {
        condition: Box::new(condition.clone()),
        then: Box::new(Amount::Fixed(then)),
        otherwise: Box::new(Amount::Fixed(1)),
    };
    let min = if least == 1 {
        Amount::Fixed(1)
    } else {
        when(least)
    };
    Some(Bounds {
        min,
        max: Some(when(most)),
    })
}
