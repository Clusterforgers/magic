//! Facts a cost change of an activated ability asks (gn1l): "there are five or more mana values among cards in your
//! graveyard" and "you attacked with a Spacecraft this turn". Read from the wording and written back the same way.

use super::facts::{quantity, quantity_texts};
use super::selectors::subtype;
use super::tokens::Reader;
use super::triggers::article;
use crate::refs::{Pred, Ref, Selector, ZoneKind};
use crate::value::{Amount, Cmp, Condition, StatKind, TallyEvent};
use mtg_core::card::Subtype;

/// The cards in the controller's graveyard.
fn your_graveyard() -> Selector {
    Selector(vec![Pred::OwnedBy(Ref::You), Pred::In(ZoneKind::Graveyard)])
}

/// `left` at least `number`.
fn at_least(left: Amount, number: u32) -> Option<Condition> {
    Some(Condition::Compare {
        left,
        op: Cmp::Ge,
        right: Amount::Fixed(i32::try_from(number).ok()?),
    })
}

/// Reads one of the facts.
pub(super) fn gn1l_read(r: &mut Reader<'_>) -> Option<Condition> {
    r.attempt(mana_values).or_else(|| r.attempt(attacked_with))
}

/// "there are five or more mana values among cards in your graveyard".
fn mana_values(r: &mut Reader<'_>) -> Option<Condition> {
    r.need("there are")?;
    let number = quantity(r).filter(|number| *number > 1)?;
    r.need("or more mana values among cards in your graveyard")?;
    at_least(
        Amount::Distinct {
            of: your_graveyard(),
            stat: StatKind::ManaValue,
        },
        number,
    )
}

/// "you attacked with a Spacecraft this turn".
fn attacked_with(r: &mut Reader<'_>) -> Option<Condition> {
    r.need("you attacked with")?;
    (r.word("a") || r.word("an")).then_some(())?;
    let kind = subtype(r)?;
    r.need("this turn")?;
    at_least(
        Amount::Tally {
            event: TallyEvent::Attacked,
            who: Ref::You,
            filter: Selector(vec![Pred::Subtype(Subtype(kind))]),
        },
        1,
    )
}

/// The words of a fact `gn1l_read` reads; none for another condition.
pub(super) fn gn1l_texts(condition: &Condition) -> Vec<String> {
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
    match left {
        Amount::Distinct {
            of,
            stat: StatKind::ManaValue,
        } if number > 1 && same_cards(of, &your_graveyard()) => quantity_texts(number)
            .into_iter()
            .map(|n| format!("there are {n} or more mana values among cards in your graveyard"))
            .collect(),
        Amount::Tally {
            event: TallyEvent::Attacked,
            who,
            filter,
        } if number == 1 => attacker_kind(who, filter).map_or_else(Vec::new, |kind| {
            vec![format!(
                "you attacked with {} {kind} this turn",
                article(kind)
            )]
        }),
        _ => Vec::new(),
    }
}

/// Whether two selectors name the same cards in any order.
fn same_cards(one: &Selector, other: &Selector) -> bool {
    one.0.len() == other.0.len() && one.0.iter().all(|pred| other.0.contains(pred))
}

/// The subtype of the attackers a tally counts for the controller: its own attacks, or every player's attacks with
/// creatures the controller controls.
fn attacker_kind<'a>(who: &Ref, filter: &'a Selector) -> Option<&'a str> {
    let ((Ref::You, [Pred::Subtype(kind)])
    | (Ref::EachPlayer, [Pred::Subtype(kind), Pred::ControlledBy(Ref::You)])) =
        (who, filter.0.as_slice())
    else {
        return None;
    };
    Some(&kind.0)
}
