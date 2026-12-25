//! clz: "If that creature would leave the battlefield, exile it instead of putting it anywhere else" and "if a card would
//! be put into your graveyard from anywhere this turn, exile that card instead".

use serde_json::{Value, json};

use super::clx_names::plain;
use super::clx_steps::list;
use super::clx_text::Place;
use super::clx_toward::Script;

/// What a player was allowed to cast, among what the steps before set.
pub(super) const MAY_CAST: &str = "may cast";

impl Script<'_> {
    /// What is exiled instead of going where it would go from the battlefield, or of going to a graveyard from anywhere.
    pub(super) fn exiled_anyway(&self, body: &Value, place: &Place) -> Vec<Place> {
        let mut found = Vec::new();
        let when = &body["when"]["ZoneChange"];
        if Self::fields(body, &["when", "by", "duration"]).is_none()
            || Self::fields(&body["when"], &["ZoneChange"]).is_none()
            || Self::fields(when, &["what", "from", "to"]).is_none()
            || body["by"] != json!({ "MoveTo": "Exile" })
        {
            return found;
        }
        let Some(on) = self.lit(place, "if") else {
            return found;
        };
        let what = list(when, "what");
        let part = |key: &str| when.get(key).and_then(Value::as_str);
        // The places after whom it is about and what would happen, and the words for it after.
        let mut heads: Vec<(Place, &[&str])> = Vec::new();
        match (part("from"), part("to"), body["duration"].as_str()) {
            (Some("Battlefield"), None, Some("Forever")) => {
                let [one] = what else {
                    return found;
                };
                let Some(name) = one.get("Is").map(plain) else {
                    return found;
                };
                if place
                    .find(name, false)
                    .is_none_or(|index| place.said[index].many)
                {
                    return found;
                }
                for (on, _) in self.object(name, &on) {
                    heads.extend(
                        self.lit(&on, "would leave the battlefield")
                            .map(|on| (on, &["it instead of putting it anywhere else"][..])),
                    );
                }
            }
            (None, Some("Graveyard"), Some("UntilEndOfTurn")) => {
                let mine = [json!({ "Not": "Token" }), json!({ "OwnedBy": "You" })];
                if what.len() == 2 && mine.iter().all(|item| what.contains(item)) {
                    let words = "a card would be put into your graveyard from anywhere this turn";
                    heads.extend(
                        self.lit(&on, words)
                            .map(|on| (on, &["that card instead", "it instead"][..])),
                    );
                }
            }
            (Some("Battlefield"), Some("Graveyard"), Some("UntilEndOfTurn")) => {
                heads.extend(self.would_die(what, &on));
            }
            _ => {}
        }
        for (on, ends) in heads {
            let Some(on) = self.lit(&on, ", exile") else {
                continue;
            };
            for on in ends.iter().filter_map(|words| self.lit(&on, words)) {
                found.push(Place {
                    said: place.said.clone(),
                    closed: true,
                    doer: None,
                    ..on
                });
            }
        }
        found
    }

    /// "A creature would die this turn", "that creature or planeswalker would die this turn", "a permanent dealt damage by ~
    /// would die this turn".
    fn would_die(&self, what: &[Value], place: &Place) -> Vec<(Place, &'static [&'static str])> {
        let mut found = Vec::new();
        let kinds = json!({ "AnyOf": [{ "Type": "Creature" }, { "Type": "Planeswalker" }] });
        let mut ends = Vec::new();
        let named = what
            .iter()
            .position(|item| item.get("Is").is_some())
            .map(|at| {
                let mut rest = what.to_vec();
                (plain(&rest.remove(at)["Is"]).clone(), rest)
            });
        match named {
            Some((name, rest)) => {
                let Some(index) = place.find(&name, false) else {
                    return found;
                };
                if place.said[index].many {
                    return found;
                }
                // What it has to be is what the words that chose it say of it.
                let own = name
                    .get("Target")
                    .and_then(Value::as_u64)
                    .and_then(|at| self.targets.get(usize::try_from(at).ok()?))
                    .map_or_default(|spec| list(&spec["what"], "Object"));
                let creature = rest == [json!({ "Type": "Creature" })];
                let either = rest == [kinds.clone()];
                // A planeswalker dies as well (CR 700.4): only a creature is spared the other half of the words.
                let wide = |on: &Place| {
                    self.words[place.at..on.at]
                        .iter()
                        .any(|word| word == "permanent")
                };
                let told = json!(own).to_string();
                let both = own.len() == 1
                    && told.contains(r#"{"Type":"Creature"}"#)
                    && told.contains(r#"{"Type":"Planeswalker"}"#);
                if rest.iter().all(|item| own.contains(item)) || either && both {
                    ends.extend(Self::places(self.object(&name, place)));
                } else if creature {
                    let words = Self::places(self.object(&name, place));
                    ends.extend(words.into_iter().filter(|on| !wide(on)));
                }
                if either && own.contains(&kinds) {
                    ends.extend(self.lit(place, "that creature or planeswalker"));
                }
            }
            None if what.iter().any(|item| item.get("Type").is_some()) => {
                ends.extend(
                    self.one_of(what, false, place)
                        .into_iter()
                        .map(|(on, _)| on),
                );
            }
            None => {
                if let [one] = what
                    && let Some(by) = one.get("DamagedBy")
                    && let Some(on) = self.lit(place, "a permanent dealt damage by")
                {
                    ends.extend(Self::places(self.object(by, &on)));
                }
            }
        }
        for on in ends {
            found.extend(
                self.lit(&on, "would die this turn")
                    .map(|on| (on, &["it instead", "that creature instead"][..])),
            );
        }
        found
    }
}
