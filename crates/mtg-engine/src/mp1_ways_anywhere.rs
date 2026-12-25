//! Alternative costs that work wherever the card can be cast (CR 702.37c, 702.74a, 702.103a, 702.109a, 702.152a and the
//! like say "you may cast this card", with no zone): a commander is cast from the command zone for its dash cost, and a
//! card a permission opens in a graveyard, in exile or on top of a library for its evoke cost, with what the permission
//! adds. Flashback, escape, warp, sneak and miracle name their zone and are not here.

use mtg_cards::value::CastWay;
use mtg_core::mana::ManaCost;

use crate::permit_costs::Added;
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

/// The way as it is through the permissions that open the zone of the card: with what they add to the cost for a way
/// open in every zone, unchanged for a way of the card's own zone.
pub(crate) fn through(way: Way, added: &Added, printed: Option<&ManaCost>) -> Way {
    match way.alternative {
        Some(named) if open_anywhere(named) || named == CastWay::Alternative => {
            added.clone().onto(way, printed)
        }
        _ => way,
    }
}
