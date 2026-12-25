//! cly: discards of a player's choice or of a whole hand: "you may discard a card", "discard any number of creature
//! cards", "that player discards all the cards in their hand".

use serde_json::{Value, json};

use super::clx_names::you;
use super::clx_steps::{list, who};
use super::clx_text::Place;
use super::clx_toward::Script;

impl Script<'_> {
    /// The places after such a discard.
    pub(super) fn discards(&self, body: &Value, place: &Place) -> Vec<Place> {
        let mut found = Vec::new();
        let Some(fields) = Self::fields(body, &["who", "count", "filter", "optional", "as"]) else {
            return found;
        };
        let whom = who(body, "who");
        let filter = list(body, "filter");
        let count = body.get("count").cloned().unwrap_or(json!(1));
        let optional = fields.get("optional") == Some(&json!(true));
        // Every card of the hand the filter fits.
        let whole = count["Count"].as_array().is_some_and(|sel| {
            let hand = json!({ "In": "Hand" });
            let owner = json!({ "OwnedBy": whom });
            sel.len() == filter.len() + 2
                && sel.contains(&hand)
                && sel.contains(&owner)
                && filter.iter().all(|item| sel.contains(item))
        });
        let mut card = filter.to_vec();
        card.push(json!({ "In": "Pile" }));
        let cards = |on: &Place| -> Vec<Place> {
            let group = self.group(&card, true, on);
            group.into_iter().map(|(on, _)| on).collect()
        };
        let one = |on: &Place| -> Vec<Place> {
            let one = self.one_of(&card, false, on);
            one.into_iter().map(|(on, _)| on).collect()
        };
        let mut ends = Vec::new();
        if optional {
            for on in self.may(&whom, place) {
                for on in self.doing(&whom, "discard", &on) {
                    if whole {
                        for words in ["any number of", "one or more"] {
                            ends.extend(self.lit(&on, words).iter().flat_map(cards));
                        }
                    } else if count == json!(1) {
                        ends.extend(one(&on));
                    } else if let Some(on) = self.lit(&on, "up to") {
                        ends.extend(self.number(&count, &on).iter().flat_map(cards));
                    }
                }
            }
            if whole {
                for on in self.doing(&whom, "discard", place) {
                    ends.extend(self.lit(&on, "any number of").iter().flat_map(cards));
                }
            }
        } else if whole {
            for on in self.doing(&whom, "discard", place) {
                if filter.is_empty() {
                    let hand = if whom == you() { "your" } else { "their" };
                    ends.extend(self.lit(&on, &format!("all the cards in {hand} hand")));
                    ends.extend(self.lit(&on, &format!("{hand} hand")));
                } else {
                    ends.extend(self.lit(&on, "all").iter().flat_map(cards));
                }
            }
        }
        let step = [json!({ "Discard": body })];
        for on in ends {
            found.push(Self::told(&step, on));
        }
        found
    }
}
