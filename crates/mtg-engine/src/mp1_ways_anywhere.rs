//! Alternative costs that work wherever the card can be cast (CR 702.37c, 702.74a, 702.103a, 702.109a, 702.152a and the
//! like say "you may cast this card", with no zone): a commander is cast from the command zone for its dash cost, and a
//! card a permission opens in a graveyard, in exile or on top of a library for its evoke cost, with what the permission
//! adds. Flashback, escape, warp, sneak and miracle name their zone and are not here.

use mtg_cards::refs::{Pred, Selector};
use mtg_cards::value::CastWay;
use mtg_core::card::CardType;
use mtg_core::mana::ManaCost;

use crate::permit_costs::Added;
use crate::rules::Cast;
use crate::ways::Way;

/// Whether the way of casting is open in every zone its card can be cast from for its mana cost.
pub(crate) const fn open_anywhere(way: CastWay) -> bool {
    matches!(
        way,
        CastWay::Evoke
            | CastWay::Overload
            | CastWay::Cleave
            | CastWay::Dash
            | CastWay::Bestow
            | CastWay::Blitz
            | CastWay::Mutate
            | CastWay::Prowl
            | CastWay::Spectacle
            | CastWay::Freerunning
            | CastWay::Awaken
            | CastWay::Prototype
            | CastWay::FaceDown
            | CastWay::Emerge
            | CastWay::Offering
            | CastWay::Surge
            | CastWay::WebSlinging
            | CastWay::Impending
    )
}

/// Whether one of the permissions opens the cast of a colorless creature spell with no name and mana value 0, which a
/// card cast face down is: a permission for spells of another quality does not.
fn face_down_permitted(permissions: &[&Cast]) -> bool {
    let plain = |what: &Selector| {
        what.0.iter().all(|pred| match pred {
            Pred::In(_) | Pred::OwnedBy(_) | Pred::Type(CardType::Creature) => true,
            Pred::Not(inner) => matches!(**inner, Pred::Type(CardType::Land)),
            _ => false,
        })
    };
    permissions.iter().any(|permission| plain(&permission.what))
}

/// The way as it is through the permissions that open the zone of the card: with what they add to the cost for a way
/// open in every zone, unchanged for a way of the card's own zone, `None` for a face-down cast they do not cover.
pub(crate) fn through(
    way: Way,
    added: &Added,
    permissions: &[&Cast],
    printed: Option<&ManaCost>,
) -> Option<Way> {
    match way.alternative {
        Some(CastWay::FaceDown) if !face_down_permitted(permissions) => None,
        Some(named) if open_anywhere(named) || named == CastWay::Alternative => {
            Some(added.clone().onto(way, printed))
        }
        _ => Some(way),
    }
}
