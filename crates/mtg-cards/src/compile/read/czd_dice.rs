//! czd: what is chosen for a die before it is rolled ("choose target creature you control, then roll a d20. 1—14 | ..."):
//! the target the rows of the table name, said once ahead of the roll.

use serde_json::{Value, json};

use super::clx_steps::mentions;
use super::clx_text::Place;
use super::clx_toward::Script;

/// How many targets of one ability are looked for.
const TARGETS: usize = 4;

impl Script<'_> {
    /// The places after "choose ..., then" or "choose ... .", naming the one target of the roll not said before it.
    pub(super) fn chosen_for_the_roll(&self, roll: &Value, place: &Place) -> Vec<Place> {
        let Some(on) = self.lit(place, "choose") else {
            return Vec::new();
        };
        let said = place.aims();
        let mut open = (0..TARGETS)
            .map(|index| json!({ "Target": index }))
            .filter(|target| mentions(roll, target) && !said.contains(target));
        let (Some(target), None) = (open.next(), open.next()) else {
            return Vec::new();
        };
        let mut found = Vec::new();
        for (on, _) in self.object(&target, &on) {
            found.extend(self.lit(&on, ", then"));
            found.extend(self.lit(&on, "."));
        }
        found
    }
}
