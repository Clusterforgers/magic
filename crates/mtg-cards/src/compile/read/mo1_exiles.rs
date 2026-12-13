//! What a player exiles of their own choice: "a card from their graveyard", "two cards from their hand", "a creature they
//! control". Read into the choice of that player and written back from it.

use super::amounts::{count_word, number_word};
use super::effects::describes_a_kind;
use super::selectors::{Form, phrase, phrase_text};
use super::tokens::Reader;
use crate::refs::{Bounds, Pred, Ref, Selector, ZoneKind};
use crate::value::Amount;

/// How many the player chooses, as the word before the noun: "a" for one, "two" and on for more; `None` for any other.
fn counted(r: &mut Reader<'_>) -> Option<u32> {
    if r.word("a") || r.word("an") {
        return Some(1);
    }
    let number = number_word(r.peek_word()?).filter(|number| (2..=9).contains(number))?;
    r.take_word()?;
    Some(number)
}

/// After "exiles": how many the player chooses and what from, a card of their graveyard or hand or a permanent of a
/// kind they control.
pub(super) fn chosen(r: &mut Reader<'_>, who: &Ref) -> Option<(Bounds, Selector)> {
    let number = counted(r)?;
    let count = if number == 1 {
        Bounds::default()
    } else {
        let number = Amount::Fixed(i32::try_from(number).ok()?);
        Bounds {
            min: number.clone(),
            max: Some(number),
        }
    };
    if r.word("card") || r.word("cards") {
        r.need("from their")?;
        let zone = if r.word("graveyard") {
            ZoneKind::Graveyard
        } else if r.word("hand") {
            ZoneKind::Hand
        } else {
            return None;
        };
        return Some((
            count,
            Selector(vec![Pred::In(zone), Pred::OwnedBy(who.clone())]),
        ));
    }
    let form = if number == 1 {
        Form::Subject
    } else {
        Form::All
    };
    let Selector(mut kind) = phrase(r, form)?;
    (!kind.is_empty() && kind.iter().all(plain_kind)).then_some(())?;
    r.need("they control")?;
    kind.push(Pred::ControlledBy(who.clone()));
    Some((count, Selector(kind)))
}

/// The words after "exiles" for a choice of `who` [`chosen`] reads: "a card from their graveyard", "two creatures they
/// control"; `None` for a choice it does not read.
pub(super) fn chosen_text(count: &Bounds, from: &Selector, who: &Ref) -> Option<String> {
    let number = match (count.fixed_min(), &count.max) {
        (Some(1), Some(Amount::Fixed(1))) => 1,
        (Some(least @ 2..=9), Some(Amount::Fixed(most)))
            if i64::from(least) == i64::from(*most) =>
        {
            least
        }
        _ => return None,
    };
    let zone = match from.0.as_slice() {
        [Pred::In(ZoneKind::Graveyard), Pred::OwnedBy(owner)] if owner == who => Some("graveyard"),
        [Pred::In(ZoneKind::Hand), Pred::OwnedBy(owner)] if owner == who => Some("hand"),
        _ => None,
    };
    if let Some(zone) = zone {
        let cards = if number == 1 {
            "a card".to_owned()
        } else {
            format!("{} cards", count_word(number)?)
        };
        return Some(format!("{cards} from their {zone}"));
    }
    let [kind @ .., Pred::ControlledBy(owner)] = from.0.as_slice() else {
        return None;
    };
    (owner == who && !kind.is_empty() && kind.iter().all(plain_kind)).then_some(())?;
    let kind = Selector(kind.to_vec());
    let named = if number == 1 {
        let text = phrase_text(&kind, Form::Subject)?;
        format!("{} {text}", super::triggers::article(&text))
    } else {
        format!("{} {}", count_word(number)?, phrase_text(&kind, Form::All)?)
    };
    Some(format!("{named} they control"))
}

/// A predicate that says the kind of permanent, without a comparison: a number compared there would be read or written
/// by another sentence ("with the greatest mana value among ...").
fn plain_kind(pred: &Pred) -> bool {
    describes_a_kind(pred) && !matches!(pred, Pred::Compare { .. })
}
