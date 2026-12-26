//! czb: what happens in place of something else, said of a whole kind: "if a card would be put into an opponent's
//! graveyard from anywhere, exile it instead", "if a land is tapped for mana, it produces {B} instead of any other type",
//! and what is done "if you can't" do the step before.

use serde_json::{Value, json};

use super::clx_steps::{entry, list};
use super::clx_text::Place;
use super::clx_toward::Script;

/// The symbol of a type of mana.
fn symbol(kind: &Value) -> Option<&'static str> {
    Some(match kind.as_str()? {
        "White" => "{w}",
        "Blue" => "{u}",
        "Black" => "{b}",
        "Red" => "{r}",
        "Green" => "{g}",
        "Colorless" => "{c}",
        _ => return None,
    })
}

impl Script<'_> {
    /// A lasting replacement of a move to a graveyard with exile, with a counter or without.
    pub(super) fn exiles_each(&self, body: &Value, place: &Place) -> Vec<Place> {
        let when = &body["when"]["ZoneChange"];
        if Self::fields(body, &["when", "by"]).is_none()
            || Self::fields(&body["when"], &["ZoneChange"]).is_none()
            || Self::fields(when, &["what", "from", "to"]).is_none()
            || when["to"] != "Graveyard"
        {
            return Vec::new();
        }
        // What the exile is told with after "exile it": nothing, or the counter put on the card.
        let with = if body["by"] == json!({ "MoveTo": "Exile" }) {
            String::new()
        } else {
            let steps = list(&body["by"], "Instead");
            let [first, second] = steps else {
                return Vec::new();
            };
            let (exile, put) = (&first["Exile"], &second["PutCounters"]);
            let one = Self::fields(put, &["on", "counter"]).is_some()
                && Self::fields(exile, &["what", "as"]).is_some()
                && exile["what"] == "Triggering"
                && put["on"] == json!({ "Bound": exile["as"] });
            if !one {
                return Vec::new();
            }
            super::clx_groups::counter(&put["counter"])
        };
        let Some(on) = self.lit(place, "if") else {
            return Vec::new();
        };
        let what = list(when, "what");
        let mut heads = Vec::new();
        let creature = what.contains(&json!({ "Type": "Creature" }));
        match when.get("from") {
            Some(from) if from == "Battlefield" && creature => {
                for (on, _) in self.one_of(what, false, &on) {
                    heads.extend(self.lit(&on, "would die"));
                }
            }
            None => heads.extend(self.goes_to_a_graveyard(what, &on)),
            _ => {}
        }
        let mut found = Vec::new();
        for on in heads {
            let Some(on) = self.lit(&on, ",") else {
                continue;
            };
            for (before, after) in [("exile", " instead"), ("instead exile", "")] {
                for it in ["it", "that card"] {
                    let mut ways = Vec::new();
                    if with.is_empty() {
                        ways.push(format!("{before} {it}{after}"));
                    } else {
                        for a in ["a", "an"] {
                            ways.push(format!(
                                "{before} {it} with {a} {with} counter on it{after}"
                            ));
                        }
                    }
                    found.extend(ways.iter().filter_map(|words| self.lit(&on, words)));
                }
            }
        }
        found
    }

    /// "An instant or sorcery card would be put into your graveyard from anywhere": whose graveyard is whose card.
    fn goes_to_a_graveyard(&self, what: &[Value], place: &Place) -> Vec<Place> {
        let not_token = json!({ "Not": "Token" });
        let owners: Vec<&Value> = what.iter().filter_map(|item| item.get("OwnedBy")).collect();
        let whose: &[&str] = match owners.as_slice() {
            [] => &["a"],
            [one] if **one == "You" => &["your"],
            [one] if **one == "Opponents" => &["an opponent 's"],
            _ => return Vec::new(),
        };
        let mut card: Vec<Value> = what
            .iter()
            .filter(|item| **item != not_token && item.get("OwnedBy").is_none())
            .cloned()
            .collect();
        // No token is an instant or a sorcery; of any other kind the data has to leave tokens out of "a card".
        let spells = [json!({ "Type": "Instant" }), json!({ "Type": "Sorcery" })];
        let spell = card.iter().any(|item| {
            spells.contains(item)
                || !list(item, "AnyOf").is_empty()
                    && list(item, "AnyOf").iter().all(|part| spells.contains(part))
        });
        if !spell && !what.contains(&not_token) {
            return Vec::new();
        }
        card.push(json!({ "In": "Pile" }));
        let mut found = Vec::new();
        for (on, _) in self.one_of(&card, false, place) {
            for whose in whose {
                let words = format!("would be put into {whose} graveyard from anywhere");
                found.extend(self.lit(&on, &words));
            }
        }
        found
    }

    /// "If a land is tapped for mana, it produces {B} instead of any other type and amount."
    pub(super) fn mana_made(&self, body: &Value, place: &Place) -> Vec<Place> {
        let made = &body["rule"]["ManaProduced"];
        if Self::fields(body, &["rule"]).is_none()
            || Self::fields(&body["rule"], &["ManaProduced"]).is_none()
            || Self::fields(made, &["what", "who", "change"]).is_none()
            || made["who"] != "EachPlayer"
        {
            return Vec::new();
        }
        let Some((kind, mana)) = entry(&made["change"]) else {
            return Vec::new();
        };
        let (amount, tail) = match kind {
            "OnlyType" => ("mana", "instead of any other type"),
            "One" => ("mana", "instead of any other type and amount"),
            "SeveralToOne" => ("two or more mana", "instead of any other type and amount"),
            _ => return Vec::new(),
        };
        let (Some(symbol), Some(on)) = (symbol(mana), self.lit(place, "if")) else {
            return Vec::new();
        };
        self.one_of(list(made, "what"), false, &on)
            .into_iter()
            .filter_map(|(on, _)| {
                self.lit(
                    &on,
                    &format!("is tapped for {amount} , it produces {symbol} {tail}"),
                )
            })
            .collect()
    }

    /// "Exile two cards from your graveyard. If you can't, ...": steps under the condition that there is enough for them.
    pub(super) fn if_you_cant(&self, body: &Value, place: &Place) -> Vec<Place> {
        let compare = &body["condition"]["Compare"];
        let (then, other) = (list(body, "then"), list(body, "otherwise"));
        if Self::fields(body, &["condition", "then", "otherwise"]).is_none()
            || other.is_empty()
            || compare["op"] != "Ge"
        {
            return Vec::new();
        }
        let have = list(&compare["left"], "Count");
        let enough = &compare["right"];
        let mine = json!({ "ControlledBy": "You" });
        let same = |one: &[Value], two: &[Value]| {
            one.len() == two.len() && one.iter().all(|item| two.contains(item))
        };
        let one = json!(1);
        let takes = match then.first().and_then(entry) {
            Some(("Sacrifice", step)) => {
                let mut sel = list(step, "filter").to_vec();
                if !sel.contains(&mine) {
                    sel.push(mine);
                }
                Self::fields(step, &["filter", "count", "as"]).is_some()
                    && same(&sel, have)
                    && step.get("count").unwrap_or(&one) == enough
            }
            Some(("Choose", step)) => {
                let count = step.get("count").unwrap_or(&one);
                Self::fields(step, &["from", "count", "as"]).is_some()
                    && same(list(&step["from"], "Each"), have)
                    && (count == enough || *count == json!({ "min": enough, "max": enough }))
            }
            // "Pay {E}{E}. If you can't, ...".
            Some(("RemoveCounters", step)) => {
                let energy = json!({ "Other": "energy" });
                Self::fields(step, &["from", "counter", "count"]).is_some()
                    && step["from"] == "You"
                    && step["counter"] == energy
                    && compare["left"] == json!({ "Counters": { "on": "You", "counter": energy } })
                    && step.get("count").unwrap_or(&one) == enough
            }
            _ => false,
        };
        if !takes {
            return Vec::new();
        }
        let mut found = Vec::new();
        let mut starts = self.inside(then, place);
        if let Some(cost) = enough
            .as_u64()
            .filter(|_| compare["left"]["Counters"].is_object())
        {
            let cost = " {e}".repeat(usize::try_from(cost).unwrap_or(0).min(9));
            starts.extend(self.lit(place, &format!("pay{cost}")));
        }
        for on in starts {
            if let Some(mut on) = self.lit(&on, ". if you can't ,") {
                on.doer = None;
                on.said.clone_from(&place.said);
                found.extend(self.inside(other, &on));
            }
        }
        found
    }
}
