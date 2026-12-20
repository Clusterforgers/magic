//! Facts an activation condition or an intervening "if" asks (gn1k): "an opponent has three or more poison counters",
//! "~'s power is 4 or greater", "you've cast an instant or sorcery spell this turn", "you've discarded a card this
//! turn", "you created a token this turn", "you own a card in exile", "~ is attacking or blocking" and the permanents of
//! a kind that entered under your control this turn ("you had a creature enter the battlefield under your control this
//! turn", "two or more creatures entered ..."). Read from the wording and written back the same way.

use super::facts::{quantity, quantity_texts};
use super::selectors::{Form, phrase, phrase_text, subtype};
use super::tokens::Reader;
use super::triggers::article;
use crate::refs::{Pred, Ref, Selector, ZoneKind};
use crate::value::{Amount, Cmp, Condition, CounterKind, StatKind, TallyEvent, TurnTally};
use mtg_core::card::Subtype;

/// A number of the condition as a fixed amount.
fn fixed(number: u32) -> Option<Amount> {
    i32::try_from(number).ok().map(Amount::Fixed)
}

/// `left` at least `number`.
fn at_least(left: Amount, number: u32) -> Option<Condition> {
    Some(Condition::Compare {
        left,
        op: Cmp::Ge,
        right: fixed(number)?,
    })
}

/// The poison counters of the opponent who has the most.
fn opponents_poison() -> Amount {
    Amount::HighestCounters {
        who: Ref::Opponents,
        counter: CounterKind::Poison,
    }
}

/// The power of the card itself.
fn own_power() -> Amount {
    Amount::Stat {
        of: Ref::This,
        stat: StatKind::Power,
    }
}

/// The tally of what the controller did this turn, the wordings of one and the plural of several.
const YOU_DID: [(TurnTally, &[&str], &str); 2] = [
    (
        TurnTally::InstantsAndSorceriesCast,
        &[
            "you've cast an instant or sorcery spell this turn",
            "you cast an instant or sorcery spell this turn",
        ],
        "instant and/or sorcery spells",
    ),
    (
        TurnTally::Discarded,
        &[
            "you've discarded a card this turn",
            "you discarded a card this turn",
        ],
        "cards",
    ),
];

/// The tokens the controller created this turn.
fn tokens_created() -> Amount {
    Amount::Tally {
        event: TallyEvent::TokenCreated,
        who: Ref::You,
        filter: Selector::default(),
    }
}

/// The cards in exile the controller owns.
fn owned_in_exile() -> Selector {
    Selector(vec![Pred::In(ZoneKind::Exile), Pred::OwnedBy(Ref::You)])
}

/// The permanents of a kind that entered the battlefield under the controller's control this turn, as they entered.
fn entered_under_you(mut kind: Selector) -> Amount {
    kind.0.push(Pred::ControlledBy(Ref::You));
    Amount::Tally {
        event: TallyEvent::Entered,
        who: Ref::EachPlayer,
        filter: kind,
    }
}

/// The kind of permanent of `entered_under_you`, when the amount is one.
fn entered_kind(left: &Amount) -> Option<Selector> {
    let Amount::Tally {
        event: TallyEvent::Entered,
        who: Ref::EachPlayer,
        filter,
    } = left
    else {
        return None;
    };
    let (last, kind) = filter.0.split_last()?;
    (*last == Pred::ControlledBy(Ref::You) && !kind.is_empty()).then(|| Selector(kind.to_vec()))
}

/// The words after the kind of an entered permanent.
const ENTERED: &str = "entered the battlefield under your control this turn";

/// Reads one of the facts.
pub(super) fn gn1k_read(r: &mut Reader<'_>) -> Option<Condition> {
    if let Some(found) = YOU_DID
        .iter()
        .find(|(_, wordings, _)| wordings.iter().any(|words| r.words(words)))
    {
        return at_least(
            Amount::Tallied {
                who: Ref::You,
                what: found.0,
            },
            1,
        );
    }
    if r.words("you created a token this turn") {
        return at_least(tokens_created(), 1);
    }
    if r.words("you own a card in exile") {
        return at_least(Amount::Count(owned_in_exile()), 1);
    }
    r.attempt(counted_did)
        .or_else(|| r.attempt(poison))
        .or_else(|| r.attempt(attacking_or_blocking))
        .or_else(|| r.attempt(entered))
}

/// "you've cast three or more instant and/or sorcery spells this turn".
fn counted_did(r: &mut Reader<'_>) -> Option<Condition> {
    r.need("you've cast")?;
    let number = quantity(r).filter(|number| *number > 1)?;
    r.need("or more instant and")?;
    (r.punct('/') && r.word("or")).then_some(())?;
    r.need("sorcery spells this turn")?;
    at_least(
        Amount::Tallied {
            who: Ref::You,
            what: TurnTally::InstantsAndSorceriesCast,
        },
        number,
    )
}

/// "an opponent has three or more poison counters".
fn poison(r: &mut Reader<'_>) -> Option<Condition> {
    r.need("an opponent has")?;
    let number = quantity(r)?;
    r.need("or more poison counters")?;
    at_least(opponents_poison(), number)
}

/// "~'s power is 4 or greater".
fn power(r: &mut Reader<'_>) -> Option<Condition> {
    r.source().then_some(())?;
    (r.punct('\'') && r.word("s")).then_some(())?;
    r.need("power is")?;
    let number = quantity(r)?;
    r.need("or greater")?;
    at_least(own_power(), number)
}

/// "~ is attacking or blocking".
fn attacking_or_blocking(r: &mut Reader<'_>) -> Option<Condition> {
    r.source().then_some(())?;
    r.need("is attacking or blocking")?;
    Some(Condition::Matches {
        subject: Ref::This,
        selector: Selector(vec![Pred::AnyOf(vec![Pred::Attacking, Pred::Blocking])]),
    })
}

/// "an artifact entered the battlefield under your control this turn", "you had a creature enter the battlefield under
/// your control this turn", "two or more creatures entered ...", "this artifact or another artifact entered ...".
fn entered(r: &mut Reader<'_>) -> Option<Condition> {
    if r.words("you had") {
        let kind = articled(r)?;
        r.need("enter the battlefield under your control this turn")?;
        return at_least(entered_under_you(kind), 1);
    }
    if let Some(number) = r.attempt(|r| {
        let number = quantity(r).filter(|number| *number > 1)?;
        r.need("or more")?;
        Some(number)
    }) {
        let kind = phrase(r, Form::All)?;
        r.need(ENTERED)?;
        return at_least(entered_under_you(kind), number);
    }
    // "this artifact or another artifact": the card itself is one of the kind.
    let own = r
        .attempt(|r| {
            r.source().then_some(())?;
            r.need("or another")?;
            Some(())
        })
        .is_some();
    let kind = if own { one_kind(r)? } else { articled(r)? };
    if own && !matches!(kind.0.as_slice(), [Pred::Type(_)]) {
        return None;
    }
    r.need(ENTERED)?;
    at_least(entered_under_you(kind), 1)
}

/// The words of a fact `gn1k_read` reads; none for another condition.
pub(super) fn gn1k_texts(condition: &Condition) -> Vec<String> {
    if let Condition::Matches {
        subject: Ref::This,
        selector,
    } = condition
        && selector.0 == [Pred::AnyOf(vec![Pred::Attacking, Pred::Blocking])]
    {
        return vec!["~ is attacking or blocking".to_owned()];
    }
    let Condition::Compare {
        left,
        op: Cmp::Ge,
        right: Amount::Fixed(number),
    } = condition
    else {
        return Vec::new();
    };
    let Ok(number) = u32::try_from(*number) else {
        return Vec::new();
    };
    let counted = |pattern: &dyn Fn(&str) -> String| -> Vec<String> {
        quantity_texts(number)
            .iter()
            .map(|words| pattern(words))
            .collect()
    };
    if let Amount::Tallied {
        who: Ref::You,
        what,
    } = left
        && let Some((_, one, many)) = YOU_DID.iter().find(|(tally, ..)| tally == what)
    {
        return match number {
            1 => one.iter().map(|words| (*words).to_owned()).collect(),
            _ if *what == TurnTally::InstantsAndSorceriesCast => {
                counted(&|n| format!("you've cast {n} or more {many} this turn"))
                    .into_iter()
                    // Of several spells, "instant and sorcery spells" are those of either type.
                    .chain(counted(&|n| {
                        format!("you've cast {n} or more instant and sorcery spells this turn")
                    }))
                    .collect()
            }
            _ => Vec::new(),
        };
    }
    if *left == tokens_created() && number == 1 {
        return vec!["you created a token this turn".to_owned()];
    }
    if *left == Amount::Count(owned_in_exile()) && number == 1 {
        return vec!["you own a card in exile".to_owned()];
    }
    if *left == opponents_poison() {
        return counted(&|n| format!("an opponent has {n} or more poison counters"));
    }
    let Some(kind) = entered_kind(left) else {
        return Vec::new();
    };
    if number > 1 {
        let Some(what) = phrase_text(&kind, Form::All) else {
            return Vec::new();
        };
        return counted(&|n| format!("{n} or more {what} {ENTERED}"));
    }
    let Some(what) = phrase_text(&kind, Form::Subject) else {
        return Vec::new();
    };
    // "another creature" takes no article of its own.
    let one = if what.starts_with("another ") {
        what.clone()
    } else {
        format!("{} {what}", article(&what))
    };
    let mut texts = vec![
        format!("{one} {ENTERED}"),
        format!("you had {one} enter the battlefield under your control this turn"),
    ];
    if let [Pred::Type(_)] = kind.0.as_slice() {
        texts.push(format!("~ or another {what} {ENTERED}"));
    }
    texts
}

/// The kind of one entered permanent: a list of subtypes alone ("Angel or Berserker", "Bird, Frog, Otter, or Rat"), else
/// a phrase ("creature", "artifact").
fn one_kind(r: &mut Reader<'_>) -> Option<Selector> {
    r.attempt(subtypes_or).or_else(|| phrase(r, Form::Subject))
}

/// "Angel or Berserker", "Bird, Frog, Otter, or Rat": either of several subtypes.
fn subtypes_or(r: &mut Reader<'_>) -> Option<Selector> {
    let mut names = vec![subtype(r)?];
    loop {
        if r.punct(',') {
            r.word("or");
        } else if !r.word("or") {
            break;
        }
        names.push(subtype(r)?);
    }
    (names.len() > 1).then_some(())?;
    let list = names
        .into_iter()
        .map(|name| Pred::Subtype(Subtype(name)))
        .collect();
    Some(Selector(vec![Pred::AnyOf(list)]))
}

/// The facts of an activation condition: those of `gn1k_read`, and "~'s power is 4 or greater", which a condition
/// elsewhere words as "it has power 4 or greater".
pub(super) fn gn1k_activation_read(r: &mut Reader<'_>) -> Option<Condition> {
    r.attempt(power).or_else(|| gn1k_read(r))
}

/// The words of "~'s power is 4 or greater"; none for another condition.
pub(super) fn gn1k_power_texts(condition: &Condition) -> Vec<String> {
    match condition {
        Condition::Compare {
            left,
            op: Cmp::Ge,
            right: Amount::Fixed(number @ 0..),
        } if *left == own_power() => u32::try_from(*number).map_or_default(|number| {
            quantity_texts(number)
                .iter()
                .map(|n| format!("~'s power is {n} or greater"))
                .collect()
        }),
        _ => Vec::new(),
    }
}

/// "a creature", "an Angel or Berserker", "another creature": one entered permanent of a kind, the card itself excluded
/// after "another".
fn articled(r: &mut Reader<'_>) -> Option<Selector> {
    if r.word("another") {
        let mut kind = one_kind(r)?;
        kind.0.push(Pred::Other);
        return Some(kind);
    }
    (r.word("a") || r.word("an")).then_some(())?;
    one_kind(r)
}
