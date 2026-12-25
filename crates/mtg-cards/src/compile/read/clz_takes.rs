//! clz: some of the cards a step before showed or found, taken in fewer words: "put one into your hand and the other into
//! your graveyard", "exile any number of those cards", "an opponent chooses one of them", "discard any number of cards".

use serde_json::{Value, json};

use super::clx_steps::{list, who};
use super::clx_text::{Owed, Place};
use super::clx_toward::Script;

/// The words a card goes on with after "one": where it is put.
const WHERE: [&str; 4] = ["into", "onto", "on", "back"];

impl Script<'_> {
    /// The places after how many are taken and before what they are taken from is told: "one", when its place comes next.
    pub(super) fn one_alone(&self, index: usize, place: &Place) -> Option<Place> {
        let newest = place.said[index + 1..].iter().all(|said| said.player);
        if !place.said[index].many || !newest {
            return None;
        }
        let on = self.lit(place, "one")?;
        let next = self.words.get(on.at)?;
        WHERE.contains(&next.as_str()).then_some(on)
    }

    /// Whether the last word before this place is "of": "any number of" has said it already.
    pub(super) fn of_said(&self, place: &Place) -> bool {
        place
            .at
            .checked_sub(1)
            .is_some_and(|at| self.words[at] == "of")
    }

    /// "An opponent chooses one of them": one opponent, where the choice is not made by each for themself.
    pub(super) fn opponent_chooses(&self, owed: &Owed, place: &Place) -> Option<Vec<Place>> {
        if owed.who != "Opponents" || owed.from.to_string().contains("\"Chooser\"") {
            return None;
        }
        let on = self.lit(place, "an opponent chooses");
        Some(
            on.map(|mut on| {
                on.doer = None;
                on
            })
            .into_iter()
            .collect(),
        )
    }

    /// "Discard any number of cards": all of the hand at most.
    pub(super) fn any_discarded(&self, body: &Value, place: &Place) -> Vec<Place> {
        let mut found = Vec::new();
        let by = who(body, "who");
        let hand = list(&body["count"], "Count");
        let whole = hand.len() == 2
            && hand.contains(&json!({ "In": "Hand" }))
            && hand.contains(&json!({ "OwnedBy": by }));
        let known = Self::fields(body, &["who", "count", "optional", "as"]).is_some();
        if !known || !whole || body["optional"] != json!(true) {
            return found;
        }
        let step = json!({ "Discard": body });
        for on in self.doing(&by, "discard", place) {
            found.extend(
                self.lit(&on, "any number of cards")
                    .map(|on| Self::told(std::slice::from_ref(&step), on)),
            );
        }
        found
    }

    /// "... onto the battlefield. It enters tapped and attacking": how a card enters, in a sentence of its own.
    pub(super) fn enters_so(&self, effects: &[Value], place: &Place) -> Vec<(usize, Place)> {
        let mut found = Vec::new();
        let [first, second, ..] = effects else {
            return found;
        };
        let put = &first["Move"];
        let name = json!({ "Bound": put["as"] });
        if !name["Bound"].is_string()
            || put["to"]["Battlefield"]["tapped"] != json!(true)
            || *second != json!({ "JoinAttack": { "what": name } })
        {
            return found;
        }
        let mut plain = first.clone();
        if let Some(to) = plain["Move"]["to"]["Battlefield"].as_object_mut() {
            to.remove("tapped");
        }
        for (count, on) in self.run(std::slice::from_ref(&plain), place) {
            if count != 1 {
                continue;
            }
            let Some(on) = self.lit(&on, ".") else {
                continue;
            };
            for (on, many) in self.object(&name, &on) {
                let words = if many {
                    "enter tapped and attacking"
                } else {
                    "enters tapped and attacking"
                };
                found.extend(self.lit(&on, words).map(|on| (2, on)));
            }
        }
        found
    }
}
