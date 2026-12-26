//! cza: all cards of one name in three zones, "search its controller's graveyard, hand, and library for all cards with
//! the same name as that card and exile them": the graveyard's, then the hand's, then the library's.

use serde_json::{Value, json};

use super::clx_names::plain;
use super::clx_steps::{entry, list};
use super::clx_text::Place;
use super::clx_toward::Script;

/// The quality that names the cards: "with the same name as that card", "with that name".
fn naming(sel: &[Value]) -> Option<&Value> {
    let named = |item: &&Value| item.get("SharesName").is_some() || item.get("ChosenAs").is_some();
    sel.iter().find(named)
}

/// The zone and the owner of a group of cards of the name.
fn namesakes<'v>(sel: &'v [Value], name: &Value) -> Option<(&'v str, &'v Value)> {
    let find = |key: &str| sel.iter().find_map(|item| item.get(key));
    (sel.len() == 3 && naming(sel)? == name)
        .then(|| Some((find("In")?.as_str()?, find("OwnedBy")?)))?
}

/// Whether the next two steps let the player pick any number of a group and exile what was picked.
fn picks(steps: &[Value], sel: &[Value]) -> bool {
    let [pick, exile, ..] = steps else {
        return false;
    };
    let (Some(("Choose", pick)), Some(("Exile", exile))) = (entry(pick), entry(exile)) else {
        return false;
    };
    let most = &pick["count"]["max"];
    let count = pick["count"]["min"] == json!(0) && (most.is_null() || holds_all(most, sel));
    count && pick.get("who").is_none() && *exile == json!({ "what": { "Bound": pick["as"] } })
}

/// Whether a most is how many cards the whole zone holds, or those of that name in it.
fn holds_all(most: &Value, sel: &[Value]) -> bool {
    let count = list(most, "Count");
    let zone = |item: &Value| item.get("In").is_some() || item.get("OwnedBy").is_some();
    let kept: Vec<&Value> = count.iter().filter(|item| zone(item)).collect();
    kept.len() == 2 && count.iter().all(|item| sel.contains(item))
}

impl Script<'_> {
    /// "Search that player's graveyard, hand, and library for all cards with the same name as that card and exile them".
    pub(super) fn three_searched(&self, effects: &[Value], place: &Place) -> Vec<(usize, Place)> {
        let mut found = Vec::new();
        let first = effects.first().and_then(entry);
        let (all, sel) = match first {
            Some(("Exile", body)) if Self::fields(body, &["what"]).is_some() => {
                (true, list(&body["what"], "Each"))
            }
            Some(("Choose", body)) => (false, list(&body["from"], "Each")),
            _ => return found,
        };
        let Some(name) = naming(sel) else {
            return found;
        };
        let Some(("Graveyard", owner)) = namesakes(sel, name) else {
            return found;
        };
        if !all && !picks(effects, sel) {
            return found;
        }
        let mut at = if all { 1 } else { 2 };
        // The hand is picked from like a library: whether a card of that name is in it is the player's to say.
        let hand = json!([name, { "In": "Hand" }, { "OwnedBy": owner }]);
        let hand = list_of(&hand);
        let picked = effects.get(at).is_some_and(|step| {
            namesakes(list(&step["Choose"]["from"], "Each"), name) == Some(("Hand", owner))
        });
        if picked {
            if !picks(&effects[at..], hand) {
                return found;
            }
            at += 2;
        }
        let [search, exile, ..] = &effects[at.min(effects.len())..] else {
            return found;
        };
        let library = json!([{ "In": "Library" }, { "OwnedBy": owner }]);
        let body = &search["Search"];
        let both = body.get("zone") == Some(&json!("Hand"))
            && body.get("also") == Some(&json!(["Library"]));
        let zones = if picked {
            body.get("zone").is_none() && body.get("also").is_none()
        } else {
            both
        };
        let most = &body["count"]["max"];
        let known = Self::fields(body, &["of", "filter", "count", "as", "zone", "also"]).is_some()
            && body.get("of") == Some(owner)
            && body["filter"] == json!([name])
            && body["count"]["min"] == json!(0)
            && (most.is_null() || (picked && holds_all(most, list_of(&library))))
            && *exile == json!({ "Exile": { "what": { "Bound": body["as"] } } });
        if !zones || !known {
            return found;
        }
        let end = at + 2;
        let Some(on) = self.lit(place, "search") else {
            return found;
        };
        for on in self.owner(owner, &on) {
            let Some(on) = self.lit(&on, "graveyard , hand , and library for") else {
                continue;
            };
            let count = if all {
                "all cards"
            } else {
                "any number of cards"
            };
            let Some(on) = self.lit(&on, count) else {
                continue;
            };
            let ends = match name.get("SharesName").map(plain) {
                Some(with) => self
                    .lit(&on, "with the same name as")
                    .map_or_else(Vec::new, |on| self.namesake_of(with, &on)),
                None => Vec::from_iter(self.lit(&on, "with that name")),
            };
            for on in ends {
                if let Some(on) = self.lit(&on, "and exile them") {
                    found.push((end, Self::told(&effects[..end], on)));
                }
            }
        }
        found
    }

    /// The places after the object whose name the cards share. A permanent that was exiled is asked for as it was: a
    /// token's name is gone with it (CR 111.7), so the exiled object is named only as "that card".
    pub(super) fn namesake_of(&self, with: &Value, place: &Place) -> Vec<Place> {
        if let Some(on) = self.clread24_named_by_deed(with, place) {
            return vec![on];
        }
        if place.find(with, false).is_none()
            && let Some(index) = place.find(with, true)
        {
            return self
                .again(index, place)
                .into_iter()
                .map(|(on, _)| on)
                .collect();
        }
        let gone = |place: &Place| {
            let left = place
                .find(with, false)
                .is_some_and(|at| !place.said[at].was.is_empty());
            left && self.words[..place.at.min(self.words.len())]
                .last()
                .is_none_or(|word| word != "card")
        };
        self.object(with, place)
            .into_iter()
            .filter(|(on, many)| !many && !gone(on))
            .map(|(on, _)| on)
            .collect()
    }
}

/// The items of an array.
fn list_of(value: &Value) -> &[Value] {
    value.as_array().map_or(&[], Vec::as_slice)
}
