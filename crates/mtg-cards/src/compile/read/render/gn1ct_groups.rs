//! gn1ct: a group named by what it shares with one object, as the subject of a change: "target creature and each other
//! creature that shares a color with it" (radiance), "enchanted creature and other creatures that share a creature type
//! with it".

use mtg_core::card::CardType;

use super::Writer;
use crate::refs::{Pred, Ref, Selector};

impl Writer<'_> {
    /// The subject of a change of a group that is one object and the creatures sharing a quality with it.
    pub(super) fn gn1ct_shared_subject(&mut self, group: &Selector) -> Option<String> {
        let creature = Pred::Type(CardType::Creature);
        let [first, second] = group.0.as_slice() else {
            return None;
        };
        let either = if *first == creature {
            second
        } else if *second == creature {
            first
        } else {
            return None;
        };
        let Pred::AnyOf(sides) = either else {
            return None;
        };
        match sides.as_slice() {
            [Pred::Is(Ref::Target(0)), Pred::SharesColor(Ref::Target(0))] => Some(format!(
                "{} and each other creature that shares a color with it",
                self.name_target()?
            )),
            [Pred::Is(Ref::Attached), Pred::SharesSubtype(Ref::Attached)] => Some(
                "enchanted creature and other creatures that share a creature type with it"
                    .to_owned(),
            ),
            _ => None,
        }
    }
}
