//! cly: when an ability that lasts holds, said as a time ("during your turn"), as its opposite ("can't attack unless you
//! control another Wolf") or as the first spell of a kind each turn.

use serde_json::{Value, json};

use super::clx_steps::list;
use super::clx_text::Place;
use super::clx_toward::Script;

/// The condition that holds whenever this one does not, for "unless".
pub(super) fn opposite(condition: &Value) -> Value {
    if let Some(inner) = condition.get("Not") {
        return inner.clone();
    }
    for key in ["Compare", "CountOf"] {
        let Some(body) = condition.get(key) else {
            continue;
        };
        let (Some(op), right) = (body["op"].as_str(), &body["right"]) else {
            continue;
        };
        let (op, right) = match (op, right.as_i64()) {
            ("Lt", _) => ("Ge", right.clone()),
            ("Ge", _) => ("Lt", right.clone()),
            ("Gt", _) => ("Le", right.clone()),
            ("Eq", Some(0)) => ("Ge", json!(1)),
            ("Le", Some(most)) => ("Ge", json!(most + 1)),
            ("Ne", _) => ("Eq", right.clone()),
            _ => continue,
        };
        let mut other = condition.clone();
        other[key]["op"] = json!(op);
        other[key]["right"] = right;
        return other;
    }
    if let Some(body) = condition.get("Matches")
        && let [one] = list(body, "selector")
        && let Some(inner) = one.get("Not")
    {
        return json!({ "Matches": { "subject": body["subject"], "selector": [inner] } });
    }
    json!({ "Not": condition })
}

/// The words for a time, with whether they stand before the rest.
pub(super) fn spans(condition: &Value) -> Vec<(bool, &'static str)> {
    if condition == "YourTurn" {
        return vec![(true, "during your turn ,"), (false, "during your turn")];
    }
    if *condition == json!({ "Not": "YourTurn" }) {
        return vec![
            (true, "during turns other than yours ,"),
            (false, "during turns other than yours"),
        ];
    }
    if condition == "InCombat" {
        return vec![(true, "during combat ,"), (false, "during combat")];
    }
    for (step, words) in [
        ("End", "during your end step"),
        ("Upkeep", "during your upkeep"),
    ] {
        if *condition == json!({ "All": ["YourTurn", { "Step": step }] }) {
            return vec![(false, words)];
        }
    }
    Vec::new()
}

impl Script<'_> {
    /// "The first creature spell you cast each turn costs {2} less to cast": none of that kind was cast before it.
    pub(super) fn first_each_turn(&self, kind: &str, body: &Value, place: &Place) -> Vec<Place> {
        let mut found = Vec::new();
        let known = ["applies_to", "change", "mana", "condition"];
        if kind != "CostModifier" || Self::fields(body, &known).is_none() {
            return found;
        }
        let compare = &body["condition"]["Compare"];
        let tally = &compare["left"]["Tally"];
        let mine = json!({ "ControlledBy": "You" });
        let (applies, counted) = (list(body, "applies_to"), list(tally, "filter"));
        let whose =
            tally["who"] == "You" || (tally["who"] == "EachPlayer" && counted.contains(&mine));
        if compare["op"] != "Eq"
            || compare["right"] != json!(0)
            || tally["event"] != "SpellCast"
            || !whose
            || !applies.contains(&mine)
        {
            return found;
        }
        // The spells counted are those that cost less, no more and no fewer.
        let bare = |sel: &[Value]| -> Vec<Value> {
            sel.iter()
                .filter(|item| **item != mine && *item != "Spell")
                .cloned()
                .collect()
        };
        let (mut spells, others) = (bare(applies), bare(counted));
        if spells.len() != others.len() || !spells.iter().all(|item| others.contains(item)) {
            return found;
        }
        let change = match body["change"].as_str() {
            Some("Reduce") => "less",
            Some("Increase") => "more",
            _ => return found,
        };
        let (Some(mana), Some(on)) = (body["mana"].as_str(), self.lit(place, "the first")) else {
            return found;
        };
        spells.push(json!("Spell"));
        for (on, _) in self.group(&spells, false, &on) {
            let words = format!("you cast each turn costs {mana} {change} to cast");
            found.extend(self.lit(&on, &words));
        }
        found
    }
}
