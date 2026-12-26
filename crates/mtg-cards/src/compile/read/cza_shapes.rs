//! cza: the steps of an ability in the shape its sentence has: two steps on one condition as one, two on opposite states
//! as a step and its "otherwise", a trigger that asks for the step before it as "when you do", and what the rules do
//! by themselves left out.

use serde_json::{Value, json};

use super::clx_names::you;
use super::clx_steps::{entry, list, mentions, who};
use super::clx_text::Place;
use super::clx_toward::Script;

/// What stands for the number the step before was about.
const QUANTITY: &str = "that much";

/// Facts no step of an ability changes while it resolves.
const FIXED: [&str; 5] = [
    "\"WasCast\"",
    "\"Kicks\"",
    "\"Kicked\"",
    "\"CastWith\"",
    "\"ManaSpent\"",
];

/// Whether what the steps do leaves the condition as it was: it asks for how the spell was cast, or for a library that
/// none of them touches.
fn steady(condition: &Value, steps: &[Value]) -> bool {
    let asked = condition.to_string();
    if FIXED.iter().any(|fact| asked.contains(fact)) && !asked.contains("\"In\"") {
        return true;
    }
    // A graveyard with so many cards in it has them still when more go there.
    let more = condition["Compare"]["op"] == "Ge"
        && condition["Compare"]["right"].is_u64()
        && condition["Compare"]["left"]
            == json!({ "Count": list(&condition["Compare"]["left"], "Count") })
        && asked.contains("{\"In\":\"Graveyard\"}")
        && list(&condition["Compare"]["left"], "Count").len() == 2
        && asked.contains("{\"OwnedBy\":\"You\"}");
    let adds = |step: &Value| {
        entry(step).is_some_and(|(kind, body)| match kind {
            "GainLife" | "LoseLife" | "DealDamage" | "Mill" | "Discard" => true,
            "Sacrifice" => body["filter"] == json!(["This"]),
            _ => false,
        })
    };
    if more && steps.iter().all(adds) {
        return true;
    }
    let library = asked.contains("{\"In\":\"Library\"}") && asked.matches("\"In\"").count() == 1;
    library
        && steps.iter().all(|step| {
            entry(step).is_some_and(|(kind, body)| match kind {
                "GainLife" | "LoseLife" | "DealDamage" => true,
                "Exile" | "Sacrifice" => {
                    body["what"] == "This" || body["filter"] == json!(["This"])
                }
                _ => false,
            })
        })
}

/// Whether a step gives the object to another player.
fn gives_away(step: &Value, object: &Value) -> bool {
    let change = &step["Continuous"];
    change["affected"] == *object
        && list(change, "mods")
            .iter()
            .any(|one| one.get("SetController").is_some())
}

/// The steps in the shape of their sentence, where that is another.
pub(super) fn shaped(effects: &[Value]) -> Option<Vec<Value>> {
    let mut steps = effects.to_vec();
    let mut changed = false;
    let mut at = 0;
    while at + 1 < steps.len() {
        // A permanent whose controller changes leaves combat (CR 506.4c).
        if let Some(what) = steps[at + 1]["RemoveFromCombat"].get("what").cloned()
            && gives_away(&steps[at], &what)
        {
            steps.remove(at + 1);
            changed = true;
            continue;
        }
        let same = match (steps[at].get("If"), steps[at + 1].get("If")) {
            (Some(one), Some(two)) => {
                let bare = |body: &Value| {
                    body.as_object().is_some_and(|fields| fields.len() == 2)
                        && body.get("then").is_some()
                };
                bare(one)
                    && bare(two)
                    && one["condition"] == two["condition"]
                    && steady(&one["condition"], list(one, "then"))
            }
            _ => false,
        };
        if same {
            let mut then = list(&steps[at]["If"], "then").to_vec();
            then.extend(list(&steps[at + 1]["If"], "then").iter().cloned());
            steps[at]["If"]["then"] = Value::Array(then);
            steps.remove(at + 1);
            changed = true;
            continue;
        }
        at += 1;
    }
    changed.then_some(steps)
}

/// Whether two conditions ask whether one object is tapped and whether it is untapped.
pub(super) fn either_tapped(yes: &Value, no: &Value) -> bool {
    let state = |condition: &Value| {
        let count = condition.get("CountOf")?;
        if count["op"] != "Ge" || count["right"] != json!(1) {
            return None;
        }
        let mut sel = list(count, "selector").to_vec();
        let at = sel
            .iter()
            .position(|item| item == "Tapped" || item == "Untapped")?;
        let state = sel.remove(at);
        Some((count["subject"].clone(), sel, state))
    };
    match (state(yes), state(no)) {
        (Some((a, one, first)), Some((b, two, second))) => a == b && one == two && first != second,
        _ => false,
    }
}

/// Whether two conditions ask whether a step moved anything and whether it moved nothing: which it was is settled.
pub(super) fn moved_or_not(yes: &Value, no: &Value) -> bool {
    let (one, two) = (&yes["Compare"], &no["Compare"]);
    let kept = one["left"]["Bound"]
        .as_str()
        .is_some_and(|name| name.ends_with("~moved"));
    let some = one["op"] == "Ge" && one["right"] == json!(1);
    let none = [("Eq", 0), ("Le", 0), ("Lt", 1)]
        .iter()
        .any(|(op, right)| two["op"] == *op && two["right"] == json!(right));
    kept && one["left"] == two["left"] && some && none
}

impl Script<'_> {
    /// The words before the steps of the other case: "otherwise", and "if you don't" after "if you do".
    pub(super) fn other_words(condition: &Value, place: &Place) -> &'static [&'static str] {
        if Self::did(condition, place) == Some(true) {
            &[
                ". otherwise ,",
                ". if you don't ,",
                ". if they don't ,",
                ". if that player doesn't ,",
            ]
        } else {
            &[". otherwise ,"]
        }
    }

    /// "... unless an opponent has 10 or less life", after the steps the condition covers.
    pub(super) fn unless_it_is(&self, condition: &Value, place: &Place) -> Vec<Place> {
        // An amount paid or a choice after "unless" is another step.
        if self.lit(place, "unless").is_none() {
            return Vec::new();
        }
        let mut other = super::cly_whiles::opposite(condition);
        for key in ["Compare", "CountOf"] {
            let Some(body) = other.get_mut(key) else {
                continue;
            };
            // "Less than 11" is "10 or less".
            if body["op"] == "Lt"
                && let Some(right) = body["right"].as_i64()
            {
                body["op"] = json!("Le");
                body["right"] = json!(right - 1);
            }
        }
        self.lit(place, "unless")
            .map_or_else(Vec::new, |on| self.condition(&other, &on))
    }

    /// "When you do, ..." of a trigger asked for by whether the step before did anything.
    pub(super) fn when_done(&self, then: &[Value], place: &Place) -> Vec<Place> {
        let Some((last, names)) = then.split_last() else {
            return Vec::new();
        };
        let Some(when) = last.get("Reflexive") else {
            return Vec::new();
        };
        if names
            .iter()
            .any(|step| step.get("Bind").is_none() && step.get("Let").is_none())
        {
            return Vec::new();
        }
        let mut on = place.clone();
        for name in names {
            let Some(next) = Self::silent(name, &on) else {
                return Vec::new();
            };
            on = next;
        }
        self.lit(&on, "when you do ,")
            .map_or_else(Vec::new, |on| self.reflexive(when, &on))
    }

    /// The place with what number the steps just said were about, for "that much": an amount kept by name, or how many
    /// one step moved of a group counted before it.
    pub(super) fn noted(raw: &[Value], before: &Place, mut place: Place) -> Place {
        place.lets.retain(|(name, _)| name != QUANTITY);
        let [step] = raw else {
            return place;
        };
        let Some((kind, body)) = entry(step) else {
            return place;
        };
        let kept = |name: &str| before.lets.iter().find(|(known, _)| known == name);
        let name = match kind {
            "DealDamage" | "GainLife" | "LoseLife" => body["amount"]["Bound"].as_str(),
            "Draw" | "Mill" => body["count"]["Bound"].as_str(),
            "Move" | "Exile" | "Destroy" => {
                let moved = body["what"].get("Each");
                moved.and_then(|sel| {
                    let counted = |(_, amount): &&(String, Value)| amount.get("Count") == Some(sel);
                    before
                        .lets
                        .iter()
                        .find(counted)
                        .map(|(name, _)| name.as_str())
                })
            }
            _ => None,
        };
        if let Some((name, _)) = name.and_then(kept) {
            place.lets.push((QUANTITY.to_owned(), json!(name)));
        }
        place
    }

    /// "You gain that much life", "draw that many cards": the number the step before was about, kept by its name.
    pub(super) fn that_much(&self, raw: &Value, place: &Place) -> Vec<Place> {
        let Some((kind, body)) = entry(raw) else {
            return Vec::new();
        };
        let (verb, key, words) = match kind {
            "GainLife" => ("gain", "amount", "that much life"),
            "LoseLife" => ("lose", "amount", "that much life"),
            "Draw" => ("draw", "count", "that many cards"),
            "Mill" => ("mill", "count", "that many cards"),
            _ => return Vec::new(),
        };
        let name = body[key]["Bound"].as_str();
        let last = place.lets.iter().find(|(known, _)| known == QUANTITY);
        let same = last.is_some_and(|(_, last)| last.as_str() == name && name.is_some());
        if !same || Self::fields(body, &["who", key]).is_none() {
            return Vec::new();
        }
        self.doing(&who(body, "who"), verb, place)
            .iter()
            .filter_map(|on| self.lit(on, words))
            .collect()
    }

    /// "That player exiles that card", "exiles the rest": a step on a player's own cards said as done by them, with who
    /// does it.
    pub(super) fn owners_do(&self, steps: &[Value], place: &Place) -> Vec<(Value, Place)> {
        let Some(("Exile", body)) = steps.first().and_then(entry) else {
            return Vec::new();
        };
        let what = super::clx_names::plain(&body["what"]);
        let Some(owner) = super::clx_steps::known_owner(place, what) else {
            return Vec::new();
        };
        if owner == you()
            || place
                .owed
                .iter()
                .any(|owed| mentions(what, &json!({ "Bound": owed.name })))
        {
            return Vec::new();
        }
        let mut found = Vec::new();
        if place.doer.as_ref().is_some_and(|doer| doer.who == owner) {
            found.push((owner.clone(), place.clone()));
        }
        for (mut on, bare) in self.player(&owner, place) {
            on.doer = Some(super::clx_text::Doer {
                who: owner.clone(),
                bare,
            });
            found.push((owner.clone(), on));
        }
        found
    }
}
