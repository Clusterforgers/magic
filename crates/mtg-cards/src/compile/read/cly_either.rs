//! cly: one of several ways that a player picks ("you may sacrifice an artifact or discard a card. If you do, ...", "put
//! your choice of a flying, lifelink, or +1/+1 counter on it", "gains your choice of flying or vigilance").

use serde_json::Value;

use super::clx_names::you;
use super::clx_steps::{entry, list};
use super::clx_text::Place;
use super::clx_toward::Script;

/// The ways of an `Either`, one inside the second way of the other.
fn ways(body: &Value) -> Option<Vec<&Value>> {
    let mut found = Vec::new();
    let mut body = body;
    loop {
        Script::fields(body, &["first", "second"])?;
        let ([first], [second]) = (list(body, "first"), list(body, "second")) else {
            return None;
        };
        found.push(first);
        if let Some(inner) = second.get("Either") {
            body = inner;
        } else {
            found.push(second);
            return Some(found);
        }
    }
}

impl Script<'_> {
    /// The places after one of several ways.
    pub(super) fn one_way(&self, body: &Value, place: &Place) -> Vec<Place> {
        let Some(ways) = ways(body) else {
            return Vec::new();
        };
        let mut found = self.either_paid(&ways, place);
        found.extend(self.either_counter(&ways, place));
        found.extend(self.either_keyword(&ways, place));
        Self::few(&mut found);
        found
    }

    /// Two payments for the same: "you may pay {2} or discard a card. If you do, ...".
    fn either_paid(&self, ways: &[&Value], place: &Place) -> Vec<Place> {
        let [Some(("Pay", one)), Some(("Pay", two))] = [entry(ways[0]), entry(ways[1])] else {
            return Vec::new();
        };
        let known = ["cost", "paid"];
        if ways.len() != 2
            || one["paid"] != two["paid"]
            || Self::fields(one, &known).is_none()
            || Self::fields(two, &known).is_none()
        {
            return Vec::new();
        }
        let paid = list(one, "paid");
        let mut found = Vec::new();
        for on in self.may(&you(), place) {
            if on.have {
                continue;
            }
            for (first, second) in [(one, two), (two, one)] {
                for before in self.cost_words(&first["cost"], true) {
                    let Some(on) = self.lit(&on, &format!("{before} or")) else {
                        continue;
                    };
                    for after in self.cost_words(&second["cost"], true) {
                        let Some(mut on) = self.lit(&on, &format!("{after} .")) else {
                            continue;
                        };
                        on.doer = None;
                        if let [one] = paid
                            && let Some(("Reflexive", when)) = entry(one)
                        {
                            if let Some(on) = self.lit(&on, "when you do ,") {
                                found.extend(self.reflexive(when, &on));
                            }
                        } else if let Some(on) = self.lit(&on, "if you do ,") {
                            found.extend(self.inside(paid, &on));
                        }
                    }
                }
            }
        }
        found
    }

    /// Every name of a list once, in any order: "flying, lifelink, or +1/+1", or as "a flying counter, ..." for `own`.
    fn listed_once(&self, names: &[String], own: bool, place: &Place) -> Vec<Place> {
        let mut rows = vec![(names.to_vec(), place.clone())];
        for left in (1..=names.len()).rev() {
            let mut next = Vec::new();
            for (names, on) in rows {
                let joint = match left {
                    _ if left == names.len() && on.at == place.at => "",
                    1 if self.lit(&on, ", or").is_some() => ", or",
                    1 => "or",
                    _ => ",",
                };
                let on = if joint.is_empty() {
                    Some(on)
                } else {
                    self.lit(&on, joint)
                };
                let Some(on) = on else { continue };
                for (at, name) in names.iter().enumerate() {
                    let on = if own {
                        ["a", "an"]
                            .iter()
                            .find_map(|a| self.lit(&on, &format!("{a} {name} counter")))
                    } else {
                        self.lit(&on, name)
                    };
                    if let Some(on) = on {
                        let mut rest = names.clone();
                        rest.remove(at);
                        next.push((rest, on));
                    }
                }
            }
            rows = next;
        }
        rows.into_iter().map(|(_, on)| on).collect()
    }

    /// One of several counters: "put a flying, lifelink, or +1/+1 counter on it".
    fn either_counter(&self, ways: &[&Value], place: &Place) -> Vec<Place> {
        let mut names: Vec<String> = Vec::new();
        for way in ways {
            let Some(("PutCounters", body)) = entry(way) else {
                return Vec::new();
            };
            let kind = &body["counter"];
            let name = kind.as_str().or_else(|| kind["Other"].as_str());
            let same = body["on"] == ways[0]["PutCounters"]["on"];
            let (Some(name), true) = (
                name,
                same && Self::fields(body, &["on", "counter"]).is_some(),
            ) else {
                return Vec::new();
            };
            let name = name.to_lowercase();
            if names.contains(&name) {
                return Vec::new();
            }
            names.push(name);
        }
        let mut found = Vec::new();
        for on in self.doing(&you(), "put", place) {
            let mut starts = vec![on.clone()];
            starts.extend(self.lit(&on, "your choice of"));
            for on in starts {
                let mut ends = self.listed_once(&names, true, &on);
                for article in ["a", "an"] {
                    if let Some(on) = self.lit(&on, article) {
                        let all = self.listed_once(&names, false, &on);
                        ends.extend(all.iter().filter_map(|on| self.lit(on, "counter")));
                    }
                }
                for on in ends {
                    if let Some(on) = self.lit(&on, "on") {
                        let all = self.object(&ways[0]["PutCounters"]["on"], &on);
                        found.extend(all.into_iter().filter(|(_, many)| !many).map(|(on, _)| on));
                    }
                }
            }
        }
        found
    }

    /// One of several keywords until end of turn: "target creature gains your choice of flying or vigilance".
    fn either_keyword(&self, ways: &[&Value], place: &Place) -> Vec<Place> {
        let mut names: Vec<String> = Vec::new();
        for way in ways {
            let Some(("Continuous", body)) = entry(way) else {
                return Vec::new();
            };
            let known = Self::fields(body, &["affected", "mods", "duration"]).is_some()
                && body["duration"] == "UntilEndOfTurn"
                && body["affected"] == ways[0]["Continuous"]["affected"];
            let [change] = list(body, "mods") else {
                return Vec::new();
            };
            let Some(keyword) = change.get("AddKeyword").filter(|word| word.is_string()) else {
                return Vec::new();
            };
            let words = self.keyword(keyword);
            let (true, [name]) = (known, words.as_slice()) else {
                return Vec::new();
            };
            if names.contains(name) {
                return Vec::new();
            }
            names.push(name.clone());
        }
        let time = "until end of turn";
        let mut found = Vec::new();
        for (on, many) in self.object(&ways[0]["Continuous"]["affected"], place) {
            let verb = if many { "gain" } else { "gains" };
            if let Some(on) = self.lit(&on, &format!("{verb} your choice of")) {
                for on in self.listed_once(&names, false, &on) {
                    found.extend(self.lit(&on, time));
                    if self.opened_by(time, place) {
                        found.push(on);
                    }
                }
            }
        }
        found
    }
}
