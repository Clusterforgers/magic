//! gn1q: counters a permanent enters with counted from the game written back: "~ enters with a +1/+1 counter on it for
//! each creature that died this turn", "~ enters with two +1/+1 counters on it for each creature that convoked it", "~
//! enters with a number of +1/+1 counters on it equal to the amount of mana spent to cast it".

use super::amounts::for_each_text;
use super::counters;
use super::defining::value_texts;
use mtg_core::card::CardType;

use super::selectors::{Form, phrase_text};
use crate::refs::{Pred, Ref, Selector};
use crate::value::{Amount, CounterKind, TallyEvent};

/// The words after "for each" of what the counted amount counts, with the wordings the amount writers leave out.
fn each(counted: &Amount) -> Vec<String> {
    let mut out: Vec<String> = for_each_text(counted).into_iter().collect();
    out.extend(died(counted).map(|(_, one)| one));
    match counted {
        Amount::ManaSpent {
            of: None,
            from: None,
        } => out.push("mana spent to cast it".to_owned()),
        Amount::CountOf {
            of: Ref::Convoked,
            filter,
        } if filter.0.is_empty() => {
            out.push("creature that convoked it".to_owned());
        }
        _ => {}
    }
    out
}

/// "the amount of mana spent to cast it": what "equal to" says of the amount.
fn equal(count: &Amount) -> Vec<String> {
    let mut out = value_texts(count);
    out.extend(died(count).map(|(many, _)| format!("the number of {many}")));
    if *count
        == (Amount::ManaSpent {
            of: None,
            from: None,
        })
    {
        out.push("the amount of mana spent to cast it".to_owned());
    }
    out
}

/// Every wording of the card entering with counters as many as a counted amount; empty for a fixed number or X.
pub(super) fn gn1q_enters_texts(counter: &CounterKind, count: &Amount) -> Vec<String> {
    if matches!(count, Amount::Fixed(_) | Amount::X) {
        return Vec::new();
    }
    let (factor, counted) = match count {
        Amount::Times { by, of } if *by > 1 => (*by, of.as_ref()),
        other => (1, other),
    };
    let mut out = Vec::new();
    if let Some(some) = counters::text(counter, &Amount::Fixed(factor)) {
        for counted in each(counted) {
            out.push(format!("~ enters with {some} on it for each {counted}"));
        }
    }
    if let Some(kind) = counters::kind_text(counter) {
        for amount in equal(count) {
            out.push(format!(
                "~ enters with a number of {kind} counters on it equal to {amount}"
            ));
        }
    }
    out
}

/// "creatures that died this turn" and "creature that died under your control this turn": the creatures of a tally of
/// deaths, in the plural and after "for each".
fn died(counted: &Amount) -> Option<(String, String)> {
    let Amount::Tally {
        event: TallyEvent::Died,
        who: Ref::EachPlayer,
        filter,
    } = counted
    else {
        return None;
    };
    let mine = Pred::ControlledBy(Ref::You);
    let whose = if filter.0.contains(&mine) {
        " under your control"
    } else {
        ""
    };
    let rest = Selector(
        filter
            .0
            .iter()
            .filter(|pred| **pred != mine)
            .cloned()
            .collect(),
    );
    // Only a creature dies (CR 700.4).
    if !rest.0.contains(&Pred::Type(CardType::Creature)) {
        return None;
    }
    let many = phrase_text(&rest, Form::All)?;
    let one = phrase_text(&rest, Form::Subject)?;
    Some((
        format!("{many} that died{whose} this turn"),
        format!("{one} that died{whose} this turn"),
    ))
}
