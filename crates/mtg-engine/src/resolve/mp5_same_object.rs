//! "This" among the permanents a filter picks is the object the ability is of, and no later one of the same card: a
//! creature evoked and blinked in response to the sacrifice is not sacrificed (CR 400.7).

use super::value::Scope;
use crate::choose::Target;
use crate::object::ObjectRef;
use crate::zones::Zone;

impl Scope<'_> {
    /// Whether `found`, a permanent with the id of the ability's source, may be the "this" of a filter: the source
    /// itself, the permanent an earlier step made of it, or the permanent the spell it was has become (CR 400.7a).
    pub(super) fn mp5_same_object(&self, found: ObjectRef) -> bool {
        found == self.source
            || self.rk2_itself() == Target::Object(found)
            || (found.counter == self.source.counter + 1
                && self
                    .snapshot_of(self.source)
                    .is_some_and(|was| was.zone == Zone::Stack))
    }
}
