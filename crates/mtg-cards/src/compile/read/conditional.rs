//! A condition on the effects after it: "If there are five or more hatchling counters on ~, remove all of them and
//! transform ~." is an `Effect::If`, also after "Then" when the sentence before it acted on the same card. The
//! condition counts the counters on the card; the effects are steps joined by "and" or one sentence. The lists
//! below add this part's shapes (transform, the look and reveal, the sentence itself) to those of `effects`.

use super::amounts::{count_word, number_word};
use super::as_long_as;
use super::cast;
use super::counters;
use super::effects::{self, Template};
use super::reveal;
use super::selectors::{Form, phrase_text};
use super::tokens::Reader;
use super::transform;
use super::triggers;
use crate::effect::Effect;
use crate::refs::{Ref, ZoneKind};
use crate::seek::Seek as _;
use crate::value::{Amount, Cmp, Condition, CounterKind};

/// The sentence shapes of this part, tried before those of `effects` (a look at the top card is read with the
/// reveal that follows it, not alone).
pub const TEMPLATES: [Template; 4] = [
    reveal::look_reveal,
    if_sentence,
    cast_if,
    transform::transform,
];

/// The shapes that begin with a verb, which "you may" can precede.
pub const IMPERATIVES: [Template; 1] = [transform::transform];

/// "If there are five or more hatchling counters on ~, remove all of them and transform ~.", also "Then if ...".
pub fn if_sentence(r: &mut Reader<'_>) -> Option<Vec<Effect>> {
    let then_if = r.word("then");
    r.need("if")?;
    let (condition, state) = match r.attempt(condition) {
        Some(counted) => (counted, false),
        None => (r.attempt(standing)?, true),
    };
    r.punct(',').then_some(())?;
    let then = consequence(r, &condition)?;
    // A state of the game is a condition of the resolution only after "Then" or before the cast of the exiled card;
    // at the start of an ability it is the intervening "if" of a trigger, which the table keeps.
    let casts = then
        .iter()
        .any(|effect| matches!(effect, Effect::CastFromZone { .. }));
    if state && !then_if && !casts {
        return None;
    }
    Some(vec![Effect::If {
        condition,
        then,
        otherwise: Vec::new(),
    }])
}

/// The condition after "if" in a sentence that replaces another: a cost paid, a count of counters, or how the game stands.
pub(super) fn if_condition(r: &mut Reader<'_>) -> Option<Condition> {
    r.attempt(condition).or_else(|| r.attempt(standing))
}

/// How the game stands: a count of cards, what a player controls, what happened this turn.
fn standing(r: &mut Reader<'_>) -> Option<Condition> {
    as_long_as::body(r, None)
}

/// "You may play the exiled card without paying its mana cost if you attacked with three or more creatures this turn.":
/// the condition after the sentence, which the card words as "if C, you may ..." in a trigger.
pub fn cast_if(r: &mut Reader<'_>) -> Option<Vec<Effect>> {
    let then = cast::exiled_card(r)?;
    r.need("if")?;
    let condition = r.attempt(condition).or_else(|| r.attempt(standing))?;
    Some(vec![Effect::If {
        condition,
        then,
        otherwise: Vec::new(),
    }])
}

/// "there are five or more hatchling counters on ~", "... two or fewer ... on it": a count of the counters on the
/// card, which "it" names when the sentence before acted on the card.
fn condition(r: &mut Reader<'_>) -> Option<Condition> {
    if let Some(won) = r.attempt(super::l293_events::l293_won_condition) {
        return Some(won);
    }
    if let Some(paid) = r.attempt(|r| triggers::cost_paid(r, true)) {
        return Some(paid);
    }
    if let Some(announced) = r.attempt(announced) {
        return Some(announced);
    }
    r.need("there are")?;
    let number = number_word(r.take_word()?).filter(|number| *number > 1)?;
    let op = if r.words("or more") {
        Cmp::Ge
    } else {
        r.need("or fewer")?;
        Cmp::Le
    };
    let counter = counters::kind(r)?;
    r.need("counters on")?;
    if !(r.source() || (r.it == Some(Ref::This) && r.word("it"))) {
        return None;
    }
    // The card is what "it" means in the effects that follow.
    r.it = Some(Ref::This);
    Some(Condition::Compare {
        left: Amount::Counters {
            on: Ref::This,
            counter,
        },
        op,
        right: Amount::Fixed(i32::try_from(number).ok()?),
    })
}

/// "X is 5 or more", "X is five or less": the X the spell or ability announced against a number (Martial Coup).
fn announced(r: &mut Reader<'_>) -> Option<Condition> {
    (r.x_free && r.word("x")).then_some(())?;
    r.need("is")?;
    let number = super::facts::quantity(r)?;
    let op = if r.words("or more") {
        Cmp::Ge
    } else {
        r.need("or less")?;
        Cmp::Le
    };
    Some(Condition::Compare {
        left: Amount::X,
        op,
        right: Amount::Fixed(i32::try_from(number).ok()?),
    })
}

/// What the effects after a condition do: steps joined by "and" ("remove all of them and transform ~") or one
/// sentence, up to the end of the sentence.
pub(super) fn consequence(r: &mut Reader<'_>, condition: &Condition) -> Option<Vec<Effect>> {
    let ends = |r: &Reader<'_>| r.at_punct('.') || r.end();
    r.attempt(|r| {
        let found = steps(r, condition)?;
        ends(r).then_some(found)
    })
    .or_else(|| {
        r.attempt(|r| {
            let found = effects::one_sentence(r)?;
            ends(r).then_some(found)
        })
    })
}

/// What the effects after a flip, a roll or a vote do, which no condition on the card shapes: steps joined by "and" or
/// one sentence, up to the end of the sentence.
pub(super) fn body(r: &mut Reader<'_>) -> Option<Vec<Effect>> {
    consequence(r, &Condition::All(Vec::new()))
}

/// Steps joined by "and" or in a list.
pub(super) fn steps(r: &mut Reader<'_>, condition: &Condition) -> Option<Vec<Effect>> {
    let mut found = step(r, condition)?;
    while let Some(more) = r.attempt(|r| {
        let listed = r.punct(',');
        let joined = r.word("and");
        (listed || joined).then_some(())?;
        // A step of "you" after "and": "put a +1/+1 counter on ~ and you gain 1 life".
        step(r, condition).or_else(|| {
            let you = r.lookahead(|r| r.word("you").then_some(()));
            (joined && you.is_some())
                .then(|| effects::player_effect(r))
                .flatten()
        })
    }) {
        found.extend(more);
    }
    Some(found)
}

/// One step: "remove all of them" for the counters the condition counts, or a verb of the imperative shapes.
fn step(r: &mut Reader<'_>, condition: &Condition) -> Option<Vec<Effect>> {
    if let Some(counter) = counted(condition)
        && r.words("remove all of them")
    {
        return Some(vec![Effect::RemoveCounters {
            from: Ref::This,
            count: Amount::Counters {
                on: Ref::This,
                counter: counter.clone(),
            },
            counter: Some(counter.clone()),
            up_to: false,
        }]);
    }
    effects::IMPERATIVES
        .into_iter()
        .chain(IMPERATIVES)
        .find_map(|template| r.attempt(template))
}

/// The kind of counter the condition counts on the card.
fn counted(condition: &Condition) -> Option<&CounterKind> {
    match condition {
        Condition::Compare {
            left:
                Amount::Counters {
                    on: Ref::This,
                    counter,
                },
            ..
        } => Some(counter),
        _ => None,
    }
}

/// The condition as the card words it, after "if", one text for each wording.
pub fn condition_texts(condition: &Condition) -> Vec<String> {
    if let Some(text) = super::bl1_conditions::bl1_condition_text(condition) {
        return vec![text];
    }
    if let Some(chosen) = super::r4700_writers::r4700_condition_text(condition) {
        return vec![chosen];
    }
    if let Some(won) = super::l293_events::l293_condition_text(condition) {
        return vec![won];
    }
    if let Some(turns) = super::rmt8_conditions::condition_text(condition) {
        return vec![turns];
    }
    if let Some(paid) = triggers::cost_paid_text(condition, true) {
        // The one optional additional cost of a spell is also its bargain (CR 702.166) or its teamwork.
        let mut texts = vec![paid];
        if *condition == Condition::AdditionalCostPaid {
            texts.extend(
                [
                    "this spell was bargained",
                    "this spell was cast using teamwork",
                ]
                .map(str::to_owned),
            );
        }
        return texts;
    }
    if *condition == Condition::Performed {
        return vec!["you do".to_owned()];
    }
    let announced = announced_texts(condition);
    if !announced.is_empty() {
        return announced;
    }
    // "If you search your library this way, shuffle." (r5b).
    if let Condition::Searched {
        who: Ref::You,
        zone: ZoneKind::Library,
    } = condition
    {
        return vec!["you search your library this way".to_owned()];
    }
    if let Some(time) = resolved_time(condition) {
        return vec![format!(
            "this is the {time} time this ability has resolved this turn"
        )];
    }
    if let Some(times) = cle3_activated_times(condition) {
        return vec![format!(
            "this ability has been activated {times} or more times this turn"
        )];
    }
    let texts =
        counters_text(condition).map_or_else(|| as_long_as::texts(condition), |text| vec![text]);
    if texts.is_empty() {
        triggers::both_conditions_texts(condition)
    } else {
        texts
    }
}

/// "four": how many activations of the ability this turn the condition asks for.
fn cle3_activated_times(condition: &Condition) -> Option<String> {
    let Condition::Compare {
        left: Amount::ActivatedThisTurn,
        op: Cmp::Ge,
        right: Amount::Fixed(number),
    } = condition
    else {
        return None;
    };
    super::facts::quantity_texts(u32::try_from(*number).ok()?)
        .into_iter()
        .next()
}

/// "first", "second", "third": the resolution of the ability this turn that the condition asks for (r5b).
pub(super) fn resolved_time(condition: &Condition) -> Option<&'static str> {
    let Condition::Compare {
        left: Amount::ResolvedThisTurn,
        op: Cmp::Eq,
        right: Amount::Fixed(number),
    } = condition
    else {
        return None;
    };
    ["first", "second", "third"]
        .get(usize::try_from(*number).ok()?.checked_sub(1)?)
        .copied()
}

/// "X is 5 or more", "X is five or less": the announced X against a number; "it's an Elf": the one target is of a kind.
fn announced_texts(condition: &Condition) -> Vec<String> {
    match condition {
        Condition::Compare {
            left: Amount::X,
            op: op @ (Cmp::Ge | Cmp::Le),
            right: Amount::Fixed(number),
        } => {
            let more = if *op == Cmp::Ge { "more" } else { "less" };
            u32::try_from(*number)
                .map_or_default(super::facts::quantity_texts)
                .iter()
                .map(|words| format!("X is {words} or {more}"))
                .collect()
        }
        Condition::Matches {
            subject: Ref::Target(0),
            selector,
        } => phrase_text(selector, Form::Subject)
            .map(|kind| format!("it's {} {kind}", triggers::article(&kind)))
            .into_iter()
            .collect(),
        _ => Vec::new(),
    }
}

/// The count of counters as the intervening "if" of a trigger; charge counters stay apart, for a station line has the same
/// data and other words.
pub(super) fn counted_if_text(condition: &Condition) -> Option<String> {
    (counted(condition)? != &CounterKind::Charge).then(|| counters_text(condition))?
}

/// "there are five or more hatchling counters on ~".
fn counters_text(condition: &Condition) -> Option<String> {
    let Condition::Compare {
        left: Amount::Counters {
            on: Ref::This,
            counter,
        },
        op,
        right: Amount::Fixed(number),
    } = condition
    else {
        return None;
    };
    let number = u32::try_from(*number).ok().filter(|number| *number > 1)?;
    let more = match op {
        Cmp::Ge => "more",
        Cmp::Le => "fewer",
        _ => return None,
    };
    Some(format!(
        "there are {} or {more} {} counters on ~",
        count_word(number)?,
        counters::kind_text(counter)?
    ))
}

/// "remove all of them": the effect takes away every counter the condition counted.
pub fn remove_all_text(condition: &Condition, effect: &Effect) -> Option<String> {
    let counter = counted(condition)?;
    let all = Effect::RemoveCounters {
        from: Ref::This,
        count: Amount::Counters {
            on: Ref::This,
            counter: counter.clone(),
        },
        counter: Some(counter.clone()),
        up_to: false,
    };
    (*effect == all).then(|| "remove all of them".to_owned())
}

/// Every way the sentences of an ability can be worded: "Then if" for "If" after another sentence, and "it" for the
/// card where a sentence has just spoken of it. The data records neither, so each wording is written; the first is
/// the plain one.
pub fn wordings(sentences: &[String]) -> Vec<Vec<String>> {
    let mut all: Vec<Vec<String>> = vec![Vec::new()];
    for (at, sentence) in sentences.iter().enumerate() {
        let options = sentence_wordings(sentence, at > 0);
        all = all
            .into_iter()
            .flat_map(|so_far| {
                options.iter().map(move |option| {
                    let mut next = so_far.clone();
                    next.push(option.clone());
                    next
                })
            })
            .take(64)
            .collect();
    }
    all
}

/// The wordings of one sentence; `later` says a sentence comes before it.
fn sentence_wordings(sentence: &str, later: bool) -> Vec<String> {
    let mut out = vec![sentence.to_owned()];
    if let Some(head) = sentence.strip_suffix("transform ~") {
        out.push(format!("{head}transform it"));
    }
    if sentence.starts_with("if there are ")
        && let Some((counted, rest)) = sentence.cut_once(", ")
    {
        let it = |text: &str| text.replace('~', "it");
        out.push(format!("{}, {rest}", it(counted)));
        out.push(format!("{counted}, {}", it(rest)));
        out.push(format!("{}, {}", it(counted), it(rest)));
    }
    if let Some(rest) = sentence.strip_prefix("if ")
        && let Some((condition, cast)) = rest.cut_once(", you may ")
        && cast::is_exiled_card_text(cast)
    {
        out.push(format!("you may {cast} if {condition}"));
    }
    for (from, to) in COPY_WORDINGS {
        let others: Vec<String> = out
            .iter()
            .filter_map(|text| replace_phrase(text, from, to))
            .collect();
        out.extend(others);
    }
    if later
        && (sentence.starts_with("if ")
            || sentence.starts_with("you may pay ")
            || sentence.starts_with("you may return any number of "))
    {
        let then: Vec<String> = out.iter().map(|text| format!("then {text}")).collect();
        out.extend(then);
    }
    out
}

/// The words of a copy that a card words two ways: the spell that was cast is "it" or "that spell", the exception of a
/// copy of a spell has "that" or not, and a creature that attacked becomes a copy as "it" or by its name.
const COPY_WORDINGS: [(&str, &str); 3] = [
    ("copy it", "copy that spell"),
    (", except that the copy", ", except the copy"),
    ("~ becomes a copy of", "it becomes a copy of"),
];

/// The text with the first `from` that stands alone as `to`.
fn replace_phrase(text: &str, from: &str, to: &str) -> Option<String> {
    let at = text.find(from)?;
    let (before, after) = (&text[..at], &text[at + from.len()..]);
    let word = |c: char| c.is_alphanumeric();
    let alone = !((from.starts_with(word) && before.ends_with(word))
        || (from.ends_with(word) && after.starts_with(word)));
    alone.then(|| format!("{before}{to}{after}"))
}
