//! clz: a thing with all like it ("target creature and all other creatures with the same name as that creature", "target
//! creature and all Auras attached to it"), targets chosen as a set ("two target creatures controlled by different
//! players"), what one did this turn ("that dealt damage to you this turn") and qualities said once for several kinds
//! ("creature or planeswalker that's black or red").

use serde_json::{Value, json};

use super::clx_names::plain;
use super::clx_steps::list;
use super::clx_text::{Place, Said};
use super::clx_toward::Script;

/// The quality that stands for the rule a set of targets keeps.
const SET: &str = "TargetsAs";

/// The parts of a quality that asks for all of them, written "not (not A or not B)"; one quality is its own part.
pub(super) fn parts(item: &Value) -> Vec<Value> {
    let all = list(&item["Not"], "AnyOf");
    let inner: Option<Vec<Value>> = all.iter().map(|part| part.get("Not").cloned()).collect();
    match inner {
        Some(inner) if !inner.is_empty() => inner,
        _ => vec![item.clone()],
    }
}

/// Two choices said one after the other, "A or B" and "C or D", of a quality that lists every pair of them.
pub(super) fn crossed(item: &Value) -> Option<[Value; 2]> {
    let ways: Vec<Vec<Value>> = list(item, "AnyOf").iter().map(parts).collect();
    let [one, other] = ways.first()?.as_slice() else {
        return None;
    };
    // Those that stand beside the second of the first pair, and those that stand beside the first of it.
    let beside = |with: &Value| -> Option<Vec<Value>> {
        let mut found = Vec::new();
        for way in &ways {
            let [a, b] = way.as_slice() else {
                return None;
            };
            if b == with {
                found.push(a.clone());
            } else if a == with {
                found.push(b.clone());
            }
        }
        Some(found)
    };
    let (left, right) = (beside(other)?, beside(one)?);
    let whole = left.len() > 1 && right.len() > 1 && ways.len() == left.len() * right.len();
    let every = left.iter().all(|a| {
        right.iter().all(|b| {
            ways.iter()
                .any(|way| way.contains(a) && way.contains(b) && a != b)
        })
    });
    (whole && every).then(|| [json!({ "AnyOf": left }), json!({ "AnyOf": right })])
}

/// The selector of targets chosen as a set, with the rule of the set as a quality of its own.
pub(super) fn as_a_set(set: &Value) -> Option<Vec<Value>> {
    Script::fields(set, &["what", "rule"])?;
    let mut sel = list(&set["what"], "Object").to_vec();
    let mut rule = set["rule"].clone();
    let foes = json!({ "ControlledBy": "Opponents" });
    if rule == "SameController" {
        if sel.contains(&json!({ "In": "Graveyard" })) {
            return None;
        }
        if sel.contains(&foes) {
            sel.retain(|item| *item != foes);
            rule = json!("SameOpponent");
        }
    }
    sel.push(json!({ SET: rule }));
    Some(sel)
}

impl Script<'_> {
    /// "Target creature and all other creatures with the same name as that creature": one thing with those like it.
    pub(super) fn with_its_like(&self, name: &Value, place: &Place) -> Vec<(Place, bool)> {
        let mut found = Vec::new();
        let sel = list(name, "Each");
        let Some((at, [first, like])) = sel.iter().enumerate().find_map(|(at, item)| {
            let two: &[Value; 2] = list(item, "AnyOf").try_into().ok()?;
            two[0].get("Is")?;
            Some((at, two))
        }) else {
            return found;
        };
        let one = plain(&first["Is"]);
        let mut shared = sel.to_vec();
        shared.remove(at);
        // What all of them have to be, the one named has to be by its own words.
        let own: Vec<Value> = one
            .get("Target")
            .and_then(Value::as_u64)
            .and_then(|index| self.targets.get(usize::try_from(index).ok()?))
            .map_or_default(|spec| list(&spec["what"], "Object").to_vec());
        let holder = json!({ "ControlledBy": { "ControllerOf": one } });
        if !shared
            .iter()
            .all(|item| own.contains(item) || *item == holder)
        {
            return found;
        }
        let mut like = parts(like);
        let bound = like.iter().any(|item| {
            [
                "SharesName",
                "SharesColor",
                "SharesSubtype",
                "AttachedTo",
                "Compare",
            ]
            .iter()
            .any(|key| item.get(key).is_some())
        });
        if !bound {
            return found;
        }
        // One attached to it is another anyway; else the print says "other".
        let other = json!({ "Not": { "Is": one } });
        let attached = like.iter().any(|item| item.get("AttachedTo").is_some());
        if !attached && !like.contains(&other) {
            like.push(other);
        }
        for item in shared {
            if !like.contains(&item) {
                like.push(item);
            }
        }
        for (on, _) in self.object(one, place) {
            let Some(on) = self.lit(&on, "and") else {
                continue;
            };
            for (word, many) in [("all", true), ("each", false)] {
                let Some(on) = self.lit(&on, word) else {
                    continue;
                };
                for (on, nouns) in self.group(&like, many, &on) {
                    let said = Said {
                        now: vec![name.clone()],
                        was: Vec::new(),
                        nouns,
                        many: true,
                        player: false,
                    };
                    found.push((on.saying(said), true));
                }
            }
        }
        found
    }

    /// A quality as a clause: the rule of a set of targets, a color shared, and what the thing did this turn.
    pub(super) fn done_or_shared(
        &self,
        item: &Value,
        many: bool,
        place: &Place,
    ) -> Option<Vec<Place>> {
        if let Some(rule) = item.get(SET) {
            return Some(self.set_rule(rule, place));
        }
        if let Some(with) = item.get("SharesColor") {
            let verb = if many { "that share" } else { "that shares" };
            let on = self.lit(place, &format!("{verb} a color with"))?;
            return Some(Self::places(self.object(with, &on)));
        }
        let blocked = json!({ "DidThisTurn": { "event": "Blocked" } });
        if let [a, b] = list(item, "AnyOf")
            && [a, b].contains(&&json!("AttackedThisTurn"))
            && [a, b].contains(&&blocked)
        {
            let on = self.lit(place, "that attacked or blocked this turn")?;
            return Some(vec![on]);
        }
        let did = item.get("DidThisTurn")?;
        let fields = Self::fields(did, &["event", "to", "combat"])?;
        let combat = fields.get("combat") == Some(&json!(true));
        let words = match (fields.get("event")?.as_str()?, combat) {
            ("Damaged", true) => "that dealt combat damage",
            ("Damaged", false) => "that dealt damage",
            ("Blocked", false) => "that blocked",
            _ => return None,
        };
        let on = self.lit(place, words)?;
        let Some(to) = fields.get("to") else {
            return Some(self.lit(&on, "this turn").into_iter().collect());
        };
        let mut ends = Vec::new();
        if words == "that blocked" {
            ends.extend(self.object(to, &on));
        } else if let Some(on) = self.lit(&on, "to") {
            if to == "You" {
                ends.extend(self.lit(&on, "you").map(|on| (on, false)));
            } else if to == "This" {
                ends.extend(self.object(to, &on));
            }
        }
        Some(
            ends.iter()
                .filter_map(|(on, _)| self.lit(on, "this turn"))
                .collect(),
        )
    }

    /// "Controlled by different players", "with different names", "with total mana value 3 or less".
    fn set_rule(&self, rule: &Value, place: &Place) -> Vec<Place> {
        if let Some(most) = rule.get("TotalManaValueAtMost") {
            let mut found = Vec::new();
            if let Some(on) = self.lit(place, "with total mana value") {
                for on in self.number(most, &on) {
                    found.extend(self.lit(&on, "or less"));
                }
            }
            return found;
        }
        let ways: &[&str] = match rule.as_str() {
            Some("SameController") => &["controlled by the same player"],
            Some("SameOpponent") => &["controlled by the same opponent"],
            Some("DifferentControllers") => &[
                "controlled by different players",
                "with different controllers",
            ],
            Some(super::czb_each::KIN) => &["that share a creature type"],
            Some("DifferentNames") => &["with different names"],
            Some("DifferentManaValues") => &["with different mana values"],
            _ => &[],
        };
        ways.iter()
            .filter_map(|words| self.lit(place, words))
            .collect()
    }
}
