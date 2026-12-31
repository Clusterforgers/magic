//! Which objects share a creature type or a land type (`Pred::SharesSubtype`, `Pred::SharesLandType`,
//! `Pred::SharesCreatureTypeWithEach`),
//! each read as it is, or as it last was once it has gone.

use mtg_cards::refs::Ref;
use mtg_core::card::Subtype;

use super::{Scope, Seen};
use crate::land_types::is_land_type;
use crate::resolve::ResolveError;

/// Whether the object seen has the subtype, printed or given by an effect.
fn has_subtype(seen: &Seen<'_>, subtype: &Subtype) -> bool {
    let printed = seen.printed_subtypes();
    seen.chars.has_subtype(printed, subtype)
}

/// The subtypes of the kind the object seen has, each it lists by name (a changeling lists none for being one).
fn subtypes_of(seen: &Seen<'_>, kind: fn(&Subtype) -> bool) -> Vec<Subtype> {
    let printed = seen.printed_subtypes();
    seen.chars
        .subtypes
        .iter()
        .chain(printed)
        .filter(|subtype| kind(subtype) && has_subtype(seen, subtype))
        .cloned()
        .collect()
}

/// Whether two objects share a creature type, every creature type counting for one with all of them (changeling).
fn share_creature_type(one: &Seen<'_>, other: &Seen<'_>) -> bool {
    let mine = subtypes_of(one, Subtype::is_creature_type);
    let theirs = subtypes_of(other, Subtype::is_creature_type);
    (one.chars.all_creature_types && other.chars.all_creature_types)
        || mine.iter().any(|subtype| has_subtype(other, subtype))
        || theirs.iter().any(|subtype| has_subtype(one, subtype))
}

impl Scope<'_> {
    /// Whether the object shares a creature type with one of the objects the reference names (`Pred::SharesSubtype`).
    pub(super) fn shares_subtype(
        &self,
        named: &Ref,
        seen: &Seen<'_>,
    ) -> Result<bool, ResolveError> {
        Ok(self
            .objects(named)?
            .into_iter()
            .filter_map(|other| self.seen(other))
            .any(|theirs| share_creature_type(seen, &theirs)))
    }

    /// Whether the object shares a land type with one of the objects the reference names (`Pred::SharesLandType`).
    pub(super) fn rf1a_shares_land_type(
        &self,
        named: &Ref,
        seen: &Seen<'_>,
    ) -> Result<bool, ResolveError> {
        Ok(self
            .objects(named)?
            .into_iter()
            .filter_map(|other| self.seen(other))
            .any(|theirs| {
                subtypes_of(&theirs, is_land_type)
                    .iter()
                    .any(|subtype| has_subtype(seen, subtype))
            }))
    }

    /// Whether the object seen shares a creature type with each object `named` names (`Pred::SharesCreatureTypeWithEach`).
    pub(super) fn r376_shares_creature_type(
        &self,
        named: &Ref,
        seen: &Seen<'_>,
    ) -> Result<bool, ResolveError> {
        Ok(self.objects(named)?.into_iter().all(|other| {
            self.seen(other)
                .is_some_and(|theirs| share_creature_type(seen, &theirs))
        }))
    }
}
