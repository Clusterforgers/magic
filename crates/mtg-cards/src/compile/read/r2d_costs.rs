//! Parts of the cost of an activated ability (r2d): "Discard another card named ~" (grandeur), "Untap two tapped creatures
//! you control", "Tap enchanted creature", "Sacrifice enchanted creature", "Put a card an opponent owns from exile into
//! that player's graveyard" (processors), "Exile the top two cards of your library", "Blight 2" (CR 701.66) and the
//! choice of one permanent of two kinds to sacrifice ("Sacrifice another creature or an artifact", `CostItem::OneOf`).
//! Read before the other worded parts and written back the same way.

use mtg_core::card::CardType;

use super::amounts::{count_word, number_word};
use super::selectors::{Form, phrase, phrase_text};
use super::tokens::Reader;
use super::triggers::article;
use crate::cost::{Cost, CostItem};
use crate::refs::{Pred, Ref, Selector};
use crate::value::Amount;

/// The card's own name on another card in hand: "another card named ~".
fn namesake() -> Selector {
    Selector(vec![Pred::Other, Pred::SharesName(Ref::This)])
}

/// The permanent the source is attached to, of a card type: "enchanted creature", "enchanted land".
fn enchanted(card_type: CardType) -> Selector {
    Selector(vec![Pred::Is(Ref::Attached), Pred::Type(card_type)])
}

/// The card type of "enchanted creature" and "enchanted land".
fn enchanted_type(r: &mut Reader<'_>) -> Option<CardType> {
    r.need("enchanted")?;
    if r.word("creature") {
        Some(CardType::Creature)
    } else {
        r.word("land").then_some(CardType::Land)
    }
}

/// The word of the card type `enchanted_type` reads.
fn enchanted_word(filter: &Selector) -> Option<&'static str> {
    match filter.0.as_slice() {
        [Pred::Is(Ref::Attached), Pred::Type(CardType::Creature)] => Some("creature"),
        [Pred::Is(Ref::Attached), Pred::Type(CardType::Land)] => Some("land"),
        _ => None,
    }
}

/// The exiled cards an opponent owns, which go to their owner's graveyard.
fn opponents_exiled() -> Selector {
    Selector(vec![Pred::OwnedBy(Ref::Opponents)])
}

/// A number of the part: "a"/"an" for one, else a number word above one.
fn count(r: &mut Reader<'_>) -> Option<u32> {
    if r.word("a") || r.word("an") {
        return Some(1);
    }
    number_word(r.take_word()?).filter(|number| *number > 1)
}

/// A fixed amount of a count.
fn fixed(number: u32) -> Option<Amount> {
    i32::try_from(number).ok().map(Amount::Fixed)
}

/// One part this module reads, after its verb.
pub(super) fn r2d_item(r: &mut Reader<'_>) -> Option<CostItem> {
    r.attempt(namesake_discard)
        .or_else(|| r.attempt(untap))
        .or_else(|| r.attempt(tap_enchanted))
        .or_else(|| r.attempt(sacrifice_enchanted))
        .or_else(|| r.attempt(exiled_to_graveyard))
        .or_else(|| r.attempt(exile_top))
        .or_else(|| r.attempt(blight))
}

/// "Discard another card named ~".
fn namesake_discard(r: &mut Reader<'_>) -> Option<CostItem> {
    r.need("discard another card named")?;
    r.source().then_some(())?;
    Some(CostItem::Discard {
        count: Amount::one(),
        filter: Some(namesake()),
    })
}

/// "Untap a tapped creature you control", "Untap two tapped blue creatures you control".
fn untap(r: &mut Reader<'_>) -> Option<CostItem> {
    verb(r, "untap", "Untap").then_some(())?;
    let number = count(r)?;
    let form = if number == 1 {
        Form::Subject
    } else {
        Form::Targets
    };
    let mut filter = phrase(r, form)?;
    for pred in [Pred::Tapped, Pred::ControlledBy(Ref::You)] {
        let at = filter.0.iter().position(|found| *found == pred)?;
        filter.0.remove(at);
    }
    (!filter.0.is_empty()).then_some(())?;
    Some(CostItem::UntapPermanents {
        filter,
        count: fixed(number)?,
    })
}

/// "Tap enchanted creature", "Tap enchanted land".
fn tap_enchanted(r: &mut Reader<'_>) -> Option<CostItem> {
    r.need("tap")?;
    Some(CostItem::TapPermanents {
        filter: enchanted(enchanted_type(r)?),
        count: Amount::one(),
    })
}

/// "Sacrifice enchanted creature".
fn sacrifice_enchanted(r: &mut Reader<'_>) -> Option<CostItem> {
    r.need("sacrifice")?;
    Some(CostItem::Sacrifice {
        filter: enchanted(enchanted_type(r)?),
        count: Amount::one(),
    })
}

/// "Put a card an opponent owns from exile into that player's graveyard".
fn exiled_to_graveyard(r: &mut Reader<'_>) -> Option<CostItem> {
    r.need("put a card an opponent owns from exile into that player's graveyard")?;
    Some(CostItem::ExiledToGraveyard {
        filter: opponents_exiled(),
        count: Amount::one(),
    })
}

/// "Exile the top card of your library", "Exile the top two cards of your library".
fn exile_top(r: &mut Reader<'_>) -> Option<CostItem> {
    r.need("exile the top")?;
    let number = if r.word("card") {
        1
    } else {
        let number = number_word(r.take_word()?).filter(|number| *number > 1)?;
        r.need("cards")?;
        number
    };
    r.need("of your library")?;
    Some(CostItem::ExileTop(fixed(number)?))
}

/// "Blight 2" (CR 701.66): -1/-1 counters on a creature the payer controls; one counter is worded as putting it.
fn blight(r: &mut Reader<'_>) -> Option<CostItem> {
    verb(r, "blight", "Blight").then_some(())?;
    let number = r.number().filter(|number| *number > 1)?;
    Some(CostItem::Blight(fixed(number)?))
}

/// The words of a part this module reads; `None` for another part.
pub(super) fn r2d_item_text(item: &CostItem) -> Option<String> {
    match item {
        CostItem::Discard {
            count,
            filter: Some(filter),
        } if count.is_one() && *filter == namesake() => {
            Some("Discard another card named ~".to_owned())
        }
        CostItem::UntapPermanents {
            filter,
            count: Amount::Fixed(number),
        } => {
            let mut said = filter.clone();
            // "two tapped blue creatures": the state comes before a color.
            if !said.0.contains(&Pred::Tapped) {
                said.0.insert(0, Pred::Tapped);
            }
            if !said.0.contains(&Pred::ControlledBy(Ref::You)) {
                said.0.push(Pred::ControlledBy(Ref::You));
            }
            let number = u32::try_from(*number).ok()?;
            Some(if number == 1 {
                let text = phrase_text(&said, Form::Subject)?;
                format!("Untap {} {text}", article(&text))
            } else {
                let text = phrase_text(&said, Form::Targets)?;
                format!("Untap {} {text}", count_word(number)?)
            })
        }
        CostItem::TapPermanents { filter, count }
            if count.is_one() && enchanted_word(filter).is_some() =>
        {
            Some(format!("Tap enchanted {}", enchanted_word(filter)?))
        }
        CostItem::Sacrifice { filter, count }
            if count.is_one() && enchanted_word(filter).is_some() =>
        {
            Some(format!("Sacrifice enchanted {}", enchanted_word(filter)?))
        }
        CostItem::ExiledToGraveyard { filter, count }
            if count.is_one() && *filter == opponents_exiled() =>
        {
            Some("Put a card an opponent owns from exile into that player's graveyard".to_owned())
        }
        CostItem::ExileTop(Amount::Fixed(1)) => {
            Some("Exile the top card of your library".to_owned())
        }
        CostItem::ExileTop(Amount::Fixed(number)) => Some(format!(
            "Exile the top {} cards of your library",
            count_word(u32::try_from(*number).ok()?)?
        )),
        CostItem::Blight(Amount::Fixed(number)) if *number > 1 => Some(format!("Blight {number}")),
        CostItem::Sacrifice { filter, count } if filter.0.is_empty() => match count {
            Amount::Fixed(1) => Some("Sacrifice a permanent".to_owned()),
            Amount::Fixed(number) => Some(format!(
                "Sacrifice {} permanents",
                count_word(u32::try_from(*number).ok()?)?
            )),
            _ => None,
        },
        CostItem::TapPermanents {
            filter,
            count: Amount::Fixed(number @ 2..),
        } if filter.0.contains(&Pred::Other) => {
            let mut said = filter.clone();
            said.0.retain(|pred| *pred != Pred::Other);
            said.0
                .extend([Pred::Untapped, Pred::ControlledBy(Ref::You)]);
            Some(format!(
                "Tap {} other {}",
                count_word(u32::try_from(*number).ok()?)?,
                phrase_text(&said, Form::Targets)?
            ))
        }
        CostItem::ReturnToHand {
            filter,
            count: Amount::Fixed(number @ 2..),
        } => {
            let mut said = filter.clone();
            said.0.push(Pred::ControlledBy(Ref::You));
            Some(format!(
                "Return {} {} to their owner's hand",
                count_word(u32::try_from(*number).ok()?)?,
                phrase_text(&said, Form::Targets)?
            ))
        }
        CostItem::OneOf(costs) => sacrifice_either_text(costs),
        _ => None,
    }
}

/// "or an artifact", "or a Treasure", "or another creature" after the first permanent of "Sacrifice another creature or an
/// artifact": the payer sacrifices one permanent of either kind, as one of two costs (`CostItem::OneOf`).
pub(super) fn r2d_sacrifice_or(r: &mut Reader<'_>, first: &CostItem) -> Option<CostItem> {
    let CostItem::Sacrifice { filter, count } = first else {
        return None;
    };
    count.is_one().then_some(())?;
    r.need("or")?;
    let other = r.word("another");
    if !other {
        (r.word("a") || r.word("an")).then_some(())?;
    }
    let mut second = phrase(r, Form::Subject)?;
    if other {
        second.0.push(Pred::Other);
    }
    let costs = [filter.clone(), second].map(|filter| {
        Cost(vec![CostItem::Sacrifice {
            filter,
            count: Amount::one(),
        }])
    });
    let item = CostItem::OneOf(costs.to_vec());
    // Only what is written back the same way is read.
    sacrifice_either_text(&costs).map(|_| item)
}

/// "Sacrifice another creature or an artifact": two single sacrifices as one sentence.
fn sacrifice_either_text(costs: &[Cost]) -> Option<String> {
    let [first, second] = costs else {
        return None;
    };
    let one = |cost: &Cost| -> Option<String> {
        let [
            CostItem::Sacrifice {
                filter: Selector(preds),
                count,
            },
        ] = cost.0.as_slice()
        else {
            return None;
        };
        count.is_one().then_some(())?;
        let other = preds.contains(&Pred::Other);
        let kind = Selector(
            preds
                .iter()
                .filter(|pred| **pred != Pred::Other)
                .cloned()
                .collect(),
        );
        (!kind.0.is_empty()).then_some(())?;
        let text = phrase_text(&kind, Form::Subject)?;
        Some(if other {
            format!("another {text}")
        } else {
            format!("{} {text}", article(&text))
        })
    };
    Some(format!("Sacrifice {} or {}", one(first)?, one(second)?))
}

/// The verb of a part, which after a comma is capitalized and held as a name by the tokens ("{T}, Untap ...").
fn verb(r: &mut Reader<'_>, word: &str, capitalized: &str) -> bool {
    r.word(word)
        || r.attempt(|r| (r.name() == Some(capitalized)).then_some(()))
            .is_some()
}
