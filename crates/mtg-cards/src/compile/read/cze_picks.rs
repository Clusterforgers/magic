//! cze: a choice and what its player does with it in one sentence: "that player chooses and sacrifices one of those
//! creatures". The step after the choice is any the walk words; it has to be done by the player who chose.

use serde_json::{Value, json};

use super::clx_steps::{entry, mentions};
use super::clx_text::Place;
use super::clx_toward::Script;

impl Script<'_> {
    /// The places after "who chooses and does", with the number of steps said.
    pub(super) fn chooses_and(&self, effects: &[Value], place: &Place) -> Vec<(usize, Place)> {
        let mut found = Vec::new();
        let [choice, next, ..] = effects else {
            return found;
        };
        let (Some(("Choose", body)), Some((_, done))) = (entry(choice), entry(next)) else {
            return found;
        };
        // The search is made only for a clause that holds the words.
        if !self.words[place.at..]
            .windows(2)
            .any(|pair| matches!(pair[0].as_str(), "chooses" | "choose") && pair[1] == "and")
        {
            return found;
        }
        let Some(owed) = Self::owes(body).filter(|owed| owed.count == json!(1)) else {
            return found;
        };
        let doer = done.get("who").cloned().unwrap_or_else(|| json!("You"));
        if doer != owed.who || !mentions(next, &json!({ "Bound": owed.name })) {
            return found;
        }
        for on in self.doing(&owed.who, "choose", place) {
            let Some(mut on) = self.lit(&on, "and") else {
                continue;
            };
            on.owed.push(owed.clone());
            let ends = self.run(std::slice::from_ref(next), &on).into_iter();
            found.extend(
                ends.filter(|(_, on)| on.owed.is_empty())
                    .map(|(count, on)| (count + 1, on)),
            );
        }
        found
    }
}
