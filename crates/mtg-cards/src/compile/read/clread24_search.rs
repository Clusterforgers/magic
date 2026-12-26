//! clread24: any number of cards of one name searched for in three zones in one step, "search its controller's
//! graveyard, hand, and library for any number of cards with the same name as that card and exile them", and "that
//! player shuffles, then draws a card for each card exiled from their hand this way" after it.

use serde_json::{Value, json};

use super::clx_names::plain;
use super::clx_steps::list;
use super::clx_text::Place;
use super::clx_toward::Script;

impl Script<'_> {
    /// Both sentences, each as the two steps it tells.
    pub(super) fn clread24_name_searched(
        &self,
        effects: &[Value],
        place: &Place,
    ) -> Vec<(usize, Place)> {
        let mut found = self.clread24_one_search(effects, place);
        found.extend(self.clread24_draws_for_hand(effects, place));
        found
    }

    /// "Search that player's graveyard, hand, and library for any number of cards with the same name as that card and
    /// exile them", or ", exile those cards" with more to follow.
    fn clread24_one_search(&self, effects: &[Value], place: &Place) -> Vec<(usize, Place)> {
        let mut found = Vec::new();
        let [search, exile, ..] = effects else {
            return found;
        };
        let (body, exile) = (&search["Search"], &exile["Exile"]);
        let known = Self::fields(body, &["of", "zone", "also", "filter", "count", "as"]).is_some()
            && body["zone"] == "Graveyard"
            && body["also"] == json!(["Hand", "Library"])
            && body["count"] == json!({ "min": 0, "max": null })
            && Self::fields(exile, &["what", "as"]).is_some()
            && exile["what"] == json!({ "Bound": body["as"] });
        let ([name], Some(owner), true) = (list(body, "filter"), body.get("of"), known) else {
            return found;
        };
        let (Some(with), Some(on)) = (
            Self::fields(name, &["SharesName"]).and_then(|name| name.get("SharesName")),
            self.lit(place, "search"),
        ) else {
            return found;
        };
        for on in self.owner(owner, &on) {
            let words =
                "graveyard , hand , and library for any number of cards with the same name as";
            let Some(on) = self.lit(&on, words) else {
                continue;
            };
            for on in self.namesake_of(plain(with), &on) {
                for end in ["and exile them", ", exile those cards"] {
                    if let Some(on) = self.lit(&on, end) {
                        found.push((2, Self::told(&effects[..2], on)));
                    }
                }
            }
        }
        found
    }

    /// The one card a player chose or that was just exiled, named by that: "the chosen card", "the exiled card".
    pub(super) fn clread24_named_by_deed(&self, with: &Value, place: &Place) -> Option<Place> {
        let index = place.find(with, false)?;
        let said = &place.said[index];
        let card = with.get("Bound").is_some() && said.nouns.iter().any(|noun| noun == "card");
        let words = if said.was.is_empty() {
            "the chosen card"
        } else {
            "the exiled card"
        };
        let on = Self::only(with, place).filter(|_| card)?;
        self.lit(&on, words)
    }

    /// "That player shuffles, then draws a card for each card exiled from their hand this way".
    fn clread24_draws_for_hand(&self, effects: &[Value], place: &Place) -> Vec<(usize, Place)> {
        let [shuffle, draw, ..] = effects else {
            return Vec::new();
        };
        let (shuffle, draw) = (&shuffle["Shuffle"], &draw["Draw"]);
        let known = Self::fields(shuffle, &["who"]).is_some()
            && Self::fields(draw, &["who", "count"]).is_some()
            && draw["who"] == shuffle["who"]
            && Self::fields(&draw["count"], &["Count"]).is_some();
        let ([is, zone, from], true) = (list(&draw["count"], "Count"), known) else {
            return Vec::new();
        };
        let exiled = is.get("Is").filter(|name| {
            name.get("Bound").is_some()
                && place
                    .find(name, false)
                    .is_some_and(|at| !place.said[at].was.is_empty())
        });
        if exiled.is_none()
            || *zone != json!({ "In": "Exile" })
            || *from != json!({ "ArrivedFrom": "Hand" })
        {
            return Vec::new();
        }
        self.player(&shuffle["who"], place)
            .into_iter()
            .filter(|(_, many)| !many)
            .filter_map(|(on, _)| {
                let words =
                    "shuffles , then draws a card for each card exiled from their hand this way";
                Some((2, Self::told(&effects[..2], self.lit(&on, words)?)))
            })
            .collect()
    }
}
