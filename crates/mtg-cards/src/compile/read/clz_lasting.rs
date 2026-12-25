//! clz: what lasts on a group or on two named together: "those creatures also gain trample", "each attacking creature
//! doesn't untap during its controller's next untap step", "~ and up to one other target creature can't be blocked",
//! "protection from the chosen color", and an earthbend by a counted amount.

use serde_json::{Value, json};

use super::clx_names::plain;
use super::clx_steps::list;
use super::clx_text::{Place, Said};
use super::clx_toward::Script;

/// The steps of an earthbend of a land by an amount (CR 701.66a).
fn earthbend(land: &Value, amount: &Value) -> [Value; 4] {
    let leaves = |zone: &str| json!({ "ZoneChange": { "what": [{ "Is": land }], "from": "Battlefield", "to": zone } });
    [
        json!({ "Continuous": {
            "affected": land,
            "mods": [
                { "AddType": "Creature" },
                { "SetPT": { "power": 0, "toughness": 0 } },
                { "AddKeyword": "Haste" },
            ],
            "duration": "Forever",
        } }),
        json!({ "PutCounters": { "on": land, "counter": "+1/+1", "count": amount } }),
        json!({ "DelayedTrigger": {
            "when": { "AnyOf": [leaves("Graveyard"), leaves("Exile")] },
            "effects": [{ "Move": {
                "what": "Triggering",
                "to": { "Battlefield": { "tapped": true, "under": "You" } },
            } }],
        } }),
        json!({ "Performed": { "action": "Earthbent" } }),
    ]
}

impl Script<'_> {
    /// The places after the subject of a change, with whether it is several: something named, "~ and" another, "creatures
    /// you control", "all creatures", "each attacking creature".
    pub(super) fn whom(&self, what: &Value, place: &Place) -> Vec<(Place, bool)> {
        let named = plain(what);
        let sel = list(named, "Each");
        let mut found: Vec<(Place, bool)> = self.object(named, place);
        if let [one] = sel
            && let Some([a, b]) = one
                .get("AnyOf")
                .and_then(Value::as_array)
                .map(Vec::as_slice)
        {
            let thing = |item: &Value| {
                (item == "This")
                    .then(|| json!("This"))
                    .or_else(|| item.get("Is").cloned())
            };
            if let (Some(a), Some(b)) = (thing(a), thing(b)) {
                for (on, _) in self.object(&a, place) {
                    if let Some(on) = self.lit(&on, "and") {
                        let ends = self.object(&b, &on).into_iter();
                        found.extend(ends.map(|(on, _)| (on, true)));
                    }
                }
            }
        } else if !sel.is_empty() {
            found.extend(
                self.group(sel, true, place)
                    .into_iter()
                    .map(|(on, _)| (on, true)),
            );
            for (word, many) in [("all", true), ("each", false)] {
                if let Some(on) = self.lit(place, word) {
                    let ends = self.group(sel, many, &on).into_iter();
                    found.extend(ends.map(|(on, _)| (on, many)));
                }
            }
        }
        found.retain(|(on, _)| on.at > place.at);
        found
    }

    /// "Those creatures don't untap during their controllers' next untap steps".
    pub(super) fn stays_tapped(&self, body: &Value, place: &Place) -> Vec<Place> {
        let mut found = Vec::new();
        if Self::fields(body, &["affected", "mods", "duration"]).is_none()
            || body["mods"] != json!(["DoesntUntap"])
            || body["duration"] != "NextUntapStep"
        {
            return found;
        }
        for (on, many) in self.whom(&body["affected"], place) {
            let words: &[&str] = if many {
                &[
                    "don't untap during their controllers ' next untap steps",
                    "don't untap during their controller 's next untap step",
                ]
            } else {
                &["doesn't untap during its controller 's next untap step"]
            };
            found.extend(words.iter().filter_map(|words| self.lit(&on, words)));
        }
        found
    }

    /// "Creatures you control gain protection from the chosen color until end of turn".
    pub(super) fn protected_by_choice(&self, body: &Value, place: &Place) -> Vec<Place> {
        let mut found = Vec::new();
        let [change] = list(body, "mods") else {
            return found;
        };
        let [from] = list(&change["AddKeyword"], "Protection") else {
            return found;
        };
        let (Some(name), true) = (
            from.get("ChosenAs").and_then(Value::as_str),
            Self::fields(body, &["affected", "mods", "duration"]).is_some()
                && body["duration"] == "UntilEndOfTurn",
        ) else {
            return found;
        };
        for (on, many) in self.whom(&body["affected"], place) {
            let head = if many {
                "gain protection from"
            } else {
                "gains protection from"
            };
            if let Some(on) = self.lit(&on, head)
                && let Some(on) = self.the_chosen_color(name, &on)
            {
                found.extend(self.lit(&on, "until end of turn"));
            }
        }
        found
    }

    /// "Earthbend X, where X is ...": the steps of an earthbend by a number, with an amount in its place.
    pub(super) fn earthbends(&self, effects: &[Value], place: &Place) -> Vec<(usize, Place)> {
        let mut found = Vec::new();
        let Some(steps) = effects.get(..4) else {
            return found;
        };
        let land = &steps[0]["Continuous"]["affected"];
        let amount = &steps[1]["PutCounters"]["count"];
        let spec = land["Target"]
            .as_u64()
            .and_then(|at| self.targets.get(usize::try_from(at).ok()?));
        let yours = json!({ "Object": [{ "Type": "Land" }, { "ControlledBy": "You" }] });
        let known = spec.is_some_and(|spec| *spec == json!({ "what": yours }));
        if !known || place.find(land, false).is_some() || *steps != earthbend(land, amount) {
            return found;
        }
        let words = if amount.is_number() || amount == "X" {
            "earthbend"
        } else {
            "earthbend x , where x is"
        };
        if let Some(on) = self.lit(place, words) {
            for on in self.amount(amount, &on) {
                found.push((
                    4,
                    on.saying(Said {
                        now: vec![land.clone()],
                        was: Vec::new(),
                        nouns: vec!["land".to_owned()],
                        many: false,
                        player: false,
                    }),
                ));
            }
        }
        found
    }
}

/// The group a change for a turn, a counter or a tap was said of, which "those creatures" means after it: only one that
/// the step itself leaves as it was.
pub(super) fn changed_group(kind: &str, body: &Value) -> Option<Said> {
    let of = match kind {
        "Continuous" => &body["affected"],
        "PutCounters" => &body["on"],
        "Tap" | "Untap" => &body["what"],
        _ => return None,
    };
    let sel = list(of, "Each");
    let steady = sel.iter().all(|item| {
        item == "Attacking"
            || item == "Other"
            || item.get("Type").is_some()
            || item.get("Subtype").is_some()
            || item.get("ControlledBy").is_some()
    });
    let mild = list(body, "mods")
        .iter()
        .all(|change| change.get("ModifyPT").is_some() || change.get("AddKeyword").is_some());
    if sel.is_empty() || !steady || !mild {
        return None;
    }
    let nouns: Vec<String> = sel
        .iter()
        .filter_map(|item| item.get("Type")?.as_str().map(str::to_lowercase))
        .collect();
    (!nouns.is_empty()).then(|| Said {
        now: vec![of.clone()],
        was: Vec::new(),
        nouns,
        many: true,
        player: false,
    })
}
