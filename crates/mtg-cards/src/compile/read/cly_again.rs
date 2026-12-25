//! cly: steps said again or of things named before: a step done "X times", "discard one of them", "destroy both
//! creatures", "creature tapped this way".

use serde_json::{Value, json};

use super::clx_names::{plain, you};
use super::clx_steps::{entry, list, who};
use super::clx_text::Place;
use super::clx_toward::Script;

/// The fewest rounds a limit on a repeated step must leave for it to be no limit in play.
const ROUNDS: u64 = 100;

/// Whether the condition holds always.
fn always(condition: &Value) -> bool {
    let sides = &condition["Compare"];
    sides["left"].is_number()
        && sides["left"] == sides["right"]
        && matches!(sides["op"].as_str(), Some("Eq" | "Ge" | "Le"))
}

/// The two objects of a group of two named ones: "this creature and that creature".
pub(super) fn both_of(name: &Value) -> Option<[Value; 2]> {
    let sel = name.get("Each")?.as_array()?;
    let [one] = sel.as_slice() else {
        return None;
    };
    let [a, b] = one.get("AnyOf")?.as_array()?.as_slice() else {
        return None;
    };
    let named = |item: &Value| {
        if item == "This" {
            return Some(json!("This"));
        }
        let only = item.as_object().is_some_and(|fields| fields.len() == 1);
        item.get("Is").filter(|_| only).cloned()
    };
    Some([named(a)?, named(b)?])
}

impl Script<'_> {
    /// "Populate X times", "it explores twice": the same steps a number of times.
    pub(super) fn times(&self, body: &Value, place: &Place) -> Vec<Place> {
        let mut found = Vec::new();
        let fits = Self::fields(body, &["condition", "effects", "most", "times"]).is_some()
            && always(&body["condition"])
            && body["most"].as_u64().is_some_and(|most| most >= ROUNDS);
        let Some(times) = body.get("times").filter(|_| fits) else {
            return found;
        };
        let steps = list(body, "effects");
        for (count, on) in self.run(steps, place) {
            if count != steps.len() || !on.owed.is_empty() {
                continue;
            }
            if *times == json!(2) {
                found.extend(self.lit(&on, "twice"));
            }
            for on in self.number(times, &on) {
                found.extend(self.lit(&on, "times"));
            }
        }
        found
    }

    /// "Discard that card", "discard one of them": of the cards a step before named and no other.
    pub(super) fn discard_named(&self, body: &Value, place: &Place) -> Vec<Place> {
        let mut found = Vec::new();
        let [one] = list(body, "filter") else {
            return found;
        };
        let Some(name) = one
            .get("Is")
            .filter(|_| Self::fields(body, &["filter", "who", "count", "as"]).is_some())
        else {
            return found;
        };
        let Some(at) = place.find(plain(name), false) else {
            return found;
        };
        let many = place.said[at].many;
        let count = body.get("count").cloned().unwrap_or(json!(1));
        for on in self.doing(&who(body, "who"), "discard", place) {
            if many {
                for on in self.number(&count, &on) {
                    if let Some(on) = self.lit(&on, "of") {
                        found.extend(Self::places(self.object(name, &on)));
                    }
                }
            } else if count == json!(1) {
                found.extend(Self::places(self.object(name, &on)));
            }
        }
        found
    }

    /// "Both creatures", "that creature and ~": two things named before, or the card and one of them.
    pub(super) fn both(&self, name: &Value, place: &Place) -> Vec<(Place, bool)> {
        let mut found = Vec::new();
        let Some([a, b]) = both_of(name) else {
            return found;
        };
        for (first, second) in [(&a, &b), (&b, &a)] {
            for (on, _) in self.object(first, place) {
                if let Some(on) = self.lit(&on, "and") {
                    found.extend(
                        self.object(second, &on)
                            .into_iter()
                            .map(|(on, _)| (on, true)),
                    );
                }
            }
        }
        // The two and no third.
        let things: Vec<_> = place.said.iter().filter(|said| !said.player).collect();
        let two = things.len() == 2
            && things.iter().all(|said| !said.many)
            && things.iter().any(|said| said.is(plain(&a), false))
            && things.iter().any(|said| said.is(plain(&b), false));
        if two {
            for words in ["both creatures", "both permanents"] {
                found.extend(self.lit(place, words).map(|on| (on, true)));
            }
        }
        found
    }

    /// "Attach an Equipment you control to it": what goes on something is not what it goes on.
    pub(super) fn onto(&self, what: &Value, to: &Value, before: &Place, on: &Place) -> Vec<Place> {
        let mut found = Self::places(self.object(to, on));
        let name = plain(what);
        if found.is_empty() && plain(to) != name && before.find(plain(to), false).is_some() {
            let mut bare = on.clone();
            bare.said.clone_from(&before.said);
            bare.said.retain(|said| !said.is(name, false));
            for (mut end, _) in self.object(to, &bare) {
                end.said.clone_from(&on.said);
                found.push(end);
            }
        }
        found
    }

    /// The doers and places a step of a player starts at when it goes on from the step before.
    pub(super) fn does_it(&self, steps: &[Value], place: &Place) -> Vec<Place> {
        let Some((kind, body)) = steps.first().and_then(entry) else {
            return Vec::new();
        };
        match kind {
            "RepeatWhile" => self.times(body, place),
            "Discard" => {
                let mut found = self.discard_named(body, place);
                found.extend(self.as_many("discard", body, place));
                found
            }
            "Mill" => self.as_many("mill", body, place),
            "GainLife" | "LoseLife" => self.as_much(kind, body, place),
            _ => Vec::new(),
        }
    }

    /// "That player mills cards equal to its power".
    fn as_many(&self, verb: &str, body: &Value, place: &Place) -> Vec<Place> {
        let mut found = Vec::new();
        let count = &body["count"];
        if !count.is_object() || Self::fields(body, &["who", "count"]).is_none() {
            return found;
        }
        for on in self.doing(&who(body, "who"), verb, place) {
            if let Some(on) = self.lit(&on, "cards equal to") {
                found.extend(self.amount(count, &on));
            }
        }
        found
    }

    /// "You gain that much life" after a step of the same amount of life.
    fn as_much(&self, kind: &str, body: &Value, place: &Place) -> Vec<Place> {
        let mut found = Vec::new();
        let same = place
            .lets
            .last()
            .is_some_and(|(name, amount)| name == LIFE && Some(amount) == body.get("amount"));
        if !same || Self::fields(body, &["who", "amount"]).is_none() {
            return found;
        }
        let verb = if kind == "GainLife" { "gain" } else { "lose" };
        let whom = body.get("who").cloned().unwrap_or_else(you);
        for on in self.doing(&whom, verb, place) {
            found.extend(self.lit(&on, "that much life"));
        }
        found
    }
}

/// What stands for the amount of life the step before was of.
pub(super) const LIFE: &str = "?life";
