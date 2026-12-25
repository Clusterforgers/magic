//! cza: small steps in their own words: "discards the rest", "discards those cards", "remove all +1/+1 counters from ~",
//! "double your life total", and whose creature "sacrifice it" means.

use serde_json::{Value, json};

use super::clx_groups::counter;
use super::clx_names::plain;
use super::clx_steps::{list, who};
use super::clx_text::{Owed, Place};
use super::clx_toward::Script;

/// What stands before a noun of something chosen.
const CHOSEN: &str = "chosen ";

/// What stands before the name of a choice for how many it took.
const TOOK: &str = "took ";

/// Adds the nouns of something chosen by a word of the clause.
pub(super) fn called_chosen(said: &mut super::clx_text::Said) {
    if said.player || said.nouns.iter().any(|noun| noun.starts_with(CHOSEN)) {
        return;
    }
    let more: Vec<String> = said
        .nouns
        .iter()
        .filter(|noun| !noun.contains(' '))
        .map(|noun| format!("{CHOSEN}{noun}"))
        .collect();
    said.nouns.extend(more);
}

impl Script<'_> {
    /// "If you do" after counters were put on something or it was given to a player: whether it is there, or is theirs.
    pub(super) fn did_to(count: &Value, place: &Place) -> Option<bool> {
        let object = &count["subject"];
        if count["op"] != "Ge" || count["right"] != json!(1) {
            return None;
        }
        let [one] = list(count, "selector") else {
            return None;
        };
        let asked = super::cza_taken::given(object, one.get("ControlledBy")?);
        place.did.contains(&asked).then_some(true)
    }

    /// "Exile the chosen cards": the same step on each of two cards chosen before.
    pub(super) fn exile_chosen(&self, effects: &[Value], place: &Place) -> Vec<(usize, Place)> {
        let mut found = Vec::new();
        let (Some(one), Some(two)) = (effects.first(), effects.get(1)) else {
            return found;
        };
        let (Some(a), Some(b)) = (one["Exile"].get("what"), two["Exile"].get("what")) else {
            return found;
        };
        let alone = |step: &Value| Self::fields(&step["Exile"], &["what"]).is_some();
        let chosen: Vec<&super::clx_text::Said> = place
            .said
            .iter()
            .filter(|said| said.nouns.iter().any(|noun| noun.starts_with(CHOSEN)))
            .collect();
        // Those two are all that was chosen.
        let both = chosen.len() == 2
            && a != b
            && chosen
                .iter()
                .all(|said| said.is(a, false) || said.is(b, false));
        if !alone(one) || !alone(two) || !both {
            return found;
        }
        for on in self.doing(&super::clx_names::you(), "exile", place) {
            for words in ["the chosen cards", "those cards", "both cards"] {
                if let Some(on) = self.lit(&on, words) {
                    found.push((2, Self::told(&effects[..2], on)));
                }
            }
        }
        found
    }

    /// The place with how many a choice took, when that is one number.
    pub(super) fn took(owed: &Owed, mut place: Place) -> Place {
        // "The chosen creature", "the chosen permanents".
        if let Some(at) = place.find(&json!({ "Bound": owed.name }), false) {
            called_chosen(&mut place.said[at]);
        }
        let count = &owed.count;
        let exact = if count.is_null() {
            json!(1)
        } else {
            count.clone()
        };
        let number = match (exact.as_u64(), count["min"].as_u64(), count["max"].as_u64()) {
            (Some(number), _, _) => number,
            (None, Some(least), Some(most)) if least == most => least,
            _ => return place,
        };
        place
            .lets
            .push((format!("{TOOK}{}", owed.name), json!(number)));
        place
    }

    /// "Discards the rest" of a hand some cards were chosen from, and "discards those cards", all that were chosen.
    pub(super) fn discard_all(&self, body: &Value, place: &Place) -> Vec<Place> {
        let mut found = Vec::new();
        let [one] = list(body, "filter") else {
            return found;
        };
        if Self::fields(body, &["filter", "who", "count", "as"]).is_none() {
            return found;
        }
        let doer = who(body, "who");
        if let Some(name) = one.get("Is") {
            let took = name["Bound"].as_str().map(|name| format!("{TOOK}{name}"));
            let all = place.lets.iter().any(|(known, count)| {
                Some(known) == took.as_ref() && Some(count) == body.get("count")
            });
            if all
                && place
                    .find(plain(name), false)
                    .is_some_and(|at| place.said[at].many)
            {
                for on in self.doing(&doer, "discard", place) {
                    found.extend(Self::places(self.object(name, &on)));
                }
            }
            return found;
        }
        let Some(kept) = one.get("Not").and_then(|not| not.get("Is")) else {
            return found;
        };
        let hand = list(&body["count"], "Count");
        let whole = hand.len() == 3
            && [
                json!({ "In": "Hand" }),
                json!({ "OwnedBy": doer }),
                one.clone(),
            ]
            .iter()
            .all(|item| hand.contains(item));
        // The cards kept were chosen from that hand.
        let from = place
            .zones
            .iter()
            .any(|(name, zone)| name == plain(kept) && zone == "Hand")
            && super::clx_steps::known_owner(place, plain(kept)).as_ref() == Some(&doer);
        if whole && from && place.find(plain(kept), false).is_some() {
            for on in self.doing(&doer, "discard", place) {
                found.extend(self.lit(&on, "the rest"));
                found.extend(self.lit(&on, "the other cards"));
            }
        }
        found
    }

    /// "Remove all +1/+1 counters from ~", "remove all counters from it".
    pub(super) fn remove_all(&self, body: &Value, place: &Place) -> Vec<Place> {
        let mut found = Vec::new();
        if Self::fields(body, &["from", "counter"]).is_none() {
            return found;
        }
        let kind = body.get("counter").map_or(String::new(), counter);
        for on in self.doing(&super::clx_names::you(), "remove", place) {
            if let Some(on) = self.lit(&on, &format!("all {kind} counters from")) {
                found.extend(Self::places(self.object(plain(&body["from"]), &on)));
            }
        }
        found
    }

    /// "Double your life total": a life total set to twice itself (CR 701.10d).
    pub(super) fn double_life(&self, body: &Value, place: &Place) -> Vec<Place> {
        let owner = who(body, "who");
        let twice = json!({ "Times": { "by": 2, "of": { "Life": owner } } });
        if Self::fields(body, &["who", "amount"]).is_none() || body["amount"] != twice {
            return Vec::new();
        }
        self.doing(&super::clx_names::you(), "double", place)
            .iter()
            .flat_map(|on| self.owner(&owner, on))
            .filter_map(|on| self.lit(&on, "life total"))
            .collect()
    }

    /// "Then sacrifice it" after a step between a creature you control and another: only your own can be sacrificed.
    pub(super) fn sacrifice_mine(&self, body: &Value, place: &Place) -> Vec<Place> {
        let [one] = list(body, "filter") else {
            return Vec::new();
        };
        let Some(name) = one.get("Is").map(plain) else {
            return Vec::new();
        };
        let you = super::clx_names::you();
        let doer = who(body, "who");
        let mine = |name: &Value| {
            self.known_controller(&json!({ "ControllerOf": name })) == Some(you.clone())
        };
        let doer_is_mine = doer == you || self.known_controller(&doer).as_ref() == Some(&you);
        if Self::fields(body, &["who", "filter", "as"]).is_none() || !mine(name) || !doer_is_mine {
            return Vec::new();
        }
        let Some(index) = place.find(name, false) else {
            return Vec::new();
        };
        let another = place.said.iter().enumerate().any(|(at, said)| {
            at != index
                && !said.player
                && (said.is(&json!("This"), false) || said.now.iter().any(mine))
        });
        if another {
            return Vec::new();
        }
        let step = json!({ "Exile": { "what": name, "as": body.get("as") } });
        self.doing(&you, "sacrifice", place)
            .iter()
            .filter_map(|on| self.lit(on, "it"))
            .map(|on| Self::told(std::slice::from_ref(&step), on.again(index)))
            .collect()
    }
}
