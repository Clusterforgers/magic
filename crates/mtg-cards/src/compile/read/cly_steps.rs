//! cly: steps the walk says in its own words: cards sought in the library and the named tokens that enter tapped.

use serde_json::{Value, json};

use super::clx_names::you;
use super::clx_steps::{list, who};
use super::clx_text::Place;
use super::clx_toward::Script;

impl Script<'_> {
    /// "Seek a nonland card", "seek two Vampire cards".
    pub(super) fn seek(&self, body: &Value, place: &Place) -> Vec<Place> {
        let mut found = Vec::new();
        if Self::fields(body, &["filter", "count", "who", "as"]).is_none() {
            return found;
        }
        let one = json!(1);
        let count = body.get("count").unwrap_or(&one);
        let mut filter = list(body, "filter").to_vec();
        // Where a sought card lies goes unsaid.
        filter.push(json!({ "In": "Pile" }));
        for on in self.doing(&who(body, "who"), "seek", place) {
            if *count == one {
                found.extend(
                    self.one_of(&filter, false, &on)
                        .into_iter()
                        .map(|(on, _)| on),
                );
            } else {
                for on in self.number(count, &on) {
                    found.extend(self.group(&filter, true, &on).into_iter().map(|(on, _)| on));
                }
            }
        }
        // What is sought is a card, and the clause says so.
        found.retain(|on| {
            self.words[place.at..on.at]
                .iter()
                .any(|word| word == "card" || word == "cards")
        });
        found
    }

    /// "Create a tapped Treasure token", "create two tapped Powerstone tokens".
    pub(super) fn tapped_token(&self, body: &Value, place: &Place) -> Vec<Place> {
        let mut found = Vec::new();
        let fits = Self::fields(body, &["token", "count", "who", "tapped", "as"]).is_some()
            && body.get("tapped") == Some(&json!(true));
        let Some(name) = body
            .get("token")
            .and_then(|token| token.get("Named"))
            .and_then(Value::as_str)
            .filter(|_| fits)
            .map(str::to_lowercase)
        else {
            return found;
        };
        let one = json!(1);
        let count = body.get("count").unwrap_or(&one);
        let maker = body.get("who").cloned().unwrap_or_else(you);
        for on in self.doing(&maker, "create", place) {
            if *count == one {
                found.extend(self.lit(&on, &format!("a tapped {name} token")));
            } else {
                for on in self.number(count, &on) {
                    found.extend(self.lit(&on, &format!("tapped {name} tokens")));
                }
                // "For each" said after the token.
                if let Some(on) = self.lit(&on, &format!("a tapped {name} token")) {
                    found.extend(self.for_each(std::slice::from_ref(count), &on));
                }
            }
        }
        found
    }

    /// "~ deals X damage divided as you choose among any number of targets".
    pub(super) fn divided(&self, body: &Value, place: &Place) -> Vec<Place> {
        let mut found = Vec::new();
        let known = ["source", "to", "amount"];
        let index = body["to"].get("Target").and_then(Value::as_u64);
        let Some(index) = index.and_then(|index| usize::try_from(index).ok()) else {
            return found;
        };
        let Some(share) = self.targets.get(index).and_then(|spec| spec.get("divide")) else {
            return found;
        };
        if Self::fields(body, &known).is_none() || body["amount"] != "Divided" {
            return found;
        }
        let share = share.clone();
        let mut targets = self.targets.to_vec();
        if let Some(spec) = targets[index].as_object_mut() {
            spec.remove("divide");
            // More targets than there is damage cannot be chosen.
            if let Some(bounds) = spec.get_mut("bounds")
                && bounds["max"] == share
                && !share.is_number()
            {
                bounds["max"] = Value::Null;
            }
        }
        let inner = self.with_targets(&targets);
        let this = json!("This");
        let source = body.get("source").unwrap_or(&this);
        for (on, _) in self.object(source, place) {
            let Some(on) = self.lit(&on, "deals") else {
                continue;
            };
            let mut after = self.number(&share, &on);
            after.extend(self.amount(&share, &on));
            for on in after {
                let Some(on) = self.lit(&on, "damage divided as you choose among") else {
                    continue;
                };
                for (on, _) in inner.target(index as u64, &on) {
                    // The damage is shared out while the spell is cast.
                    if on.x.is_some() {
                        for on in self.settled(&on) {
                            found.extend(self.lit(&on, "as you cast ~"));
                        }
                    }
                    found.push(on);
                }
            }
        }
        found
    }

    /// "Any number of target players each draw two cards", "they lose life equal to its power".
    pub(super) fn counted_step(&self, kind: &str, body: &Value, place: &Place) -> Vec<Place> {
        let mut found = Vec::new();
        let (verb, key, one, noun) = match kind {
            "Draw" => ("draw", "count", "a card", "cards"),
            "Mill" => ("mill", "count", "a card", "cards"),
            "Discard" => ("discard", "count", "a card", "cards"),
            "LoseLife" => ("lose", "amount", "1 life", "life"),
            "GainLife" => ("gain", "amount", "1 life", "life"),
            _ => return found,
        };
        if Self::fields(body, &["who", key, "as"]).is_none() {
            return found;
        }
        let single = json!(1);
        let count = body.get(key).unwrap_or(&single);
        for on in self.doing(&who(body, "who"), verb, place) {
            if *count == single {
                found.extend(self.lit(&on, one));
                continue;
            }
            for on in self.number(count, &on) {
                found.extend(self.lit(&on, noun));
            }
            if count.is_number() || *count == "X" {
                continue;
            }
            for words in [
                format!("{noun} equal to"),
                format!("a number of {noun} equal to"),
            ] {
                if let Some(on) = self.lit(&on, &words) {
                    found.extend(self.amount(count, &on));
                }
            }
        }
        found
    }
}
