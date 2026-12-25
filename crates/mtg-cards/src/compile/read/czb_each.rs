//! czb: steps each player of several does for themselves ("any number of target players each mill half their library",
//! "starting with you, each player chooses a creature"), a copy of each of a group, and two targets chosen as a pair
//! ("two target creatures that share a creature type").

use serde_json::{Value, json};

use super::clx_names::{someone, you};
use super::clx_steps::{entry, list, who};
use super::clx_text::{Doer, Place, Said};
use super::clx_toward::Script;

/// The rule of a pair of targets that share a creature type.
pub(super) const KIN: &str = "SharesSubtype";

/// The steps with one target in the place of a pair of them, or none when a step does not treat both alike.
fn of_both(effects: &[Value]) -> Option<Vec<Value>> {
    let second = |step: &Value| -> Option<Value> {
        let told = step.to_string();
        (told.contains(r#"{"Target":0}"#) && !told.contains(r#"{"Target":1}"#))
            .then(|| told.replace(r#"{"Target":0}"#, r#"{"Target":1}"#))
            .and_then(|told| serde_json::from_str(&told).ok())
    };
    (effects.len().is_multiple_of(2) && !effects.is_empty())
        .then(|| {
            effects
                .chunks(2)
                .map(|pair| (second(&pair[0]).as_ref() == Some(&pair[1])).then(|| pair[0].clone()))
                .collect()
        })
        .flatten()
}

/// The ability with its two targets of a kind as one choice of two.
pub(super) fn paired(body: &Value) -> Option<Value> {
    let [first, second] = list(body, "targets") else {
        return None;
    };
    let another = Script::fields(second, &["what"]).and(second["what"].get("Another"))?;
    let sel = Script::fields(&first["what"], &["Object"]).and(first["what"].get("Object"))?;
    let kin = json!({ "SharesSubtype": { "Target": 0 } });
    let mut rest = list(&another["what"], "Object").to_vec();
    let at = rest.iter().position(|item| *item == kin)?;
    rest.remove(at);
    let fits = Script::fields(first, &["what"]).is_some()
        && another["earlier"] == json!([0])
        && Some(&rest) == sel.as_array();
    if !fits {
        return None;
    }
    let mut body = body.clone();
    body["effects"] = json!(of_both(list(&body, "effects"))?);
    body["targets"] = json!([{
        "what": { "Together": { "what": first["what"], "rule": KIN } },
        "bounds": { "min": 2, "max": 2 },
    }]);
    Some(body)
}

impl Script<'_> {
    /// Steps repeated for each target player: "any number of target opponents each discard a card".
    pub(super) fn each_target(&self, body: &Value, place: &Place) -> Vec<Place> {
        let over = &body["over"];
        let index = over.get("Target").and_then(Value::as_u64);
        let (Some(index), Some(_)) = (index, Self::fields(body, &["over", "as", "effects"])) else {
            return Vec::new();
        };
        let name = json!({ "Bound": body["as"] });
        let effects = list(body, "effects");
        let mut found = Vec::new();
        if place.find(over, false).is_some() {
            return found;
        }
        for (on, many) in self.target(index, place) {
            let Some(said) = on.said.last().filter(|said| many && said.player).cloned() else {
                continue;
            };
            let noun = said.nouns.first().cloned().unwrap_or_default();
            // "Any number of target players may each search ...".
            let may = match effects {
                [step] if step["May"]["who"] == name => {
                    Self::fields(&step["May"], &["who", "effects"])
                        .and_then(|_| self.lit(&on, "may each"))
                        .map(|on| (on, list(&step["May"], "effects")))
                }
                _ => None,
            };
            // The words before may have ended with "each" or before it.
            let after = self.words[..on.at]
                .last()
                .is_some_and(|word| word == "each");
            let each = after.then(|| (on.clone(), effects));
            for (on, steps) in may.into_iter().chain(each) {
                let mut start = on.saying(someone(&name, &noun, false));
                start.doer = Some(Doer {
                    who: name.clone(),
                    bare: true,
                });
                for mut on in self.inside(steps, &start) {
                    // What each did is known of all of them after.
                    on = Self::after_each(steps, on, place);
                    on.said.retain(|known| !known.now.contains(&name));
                    on = on.saying(said.clone());
                    found.push(on);
                }
            }
        }
        found
    }

    /// "Starting with you, each player ...": the turns go from the controller on.
    pub(super) fn starting_with_you(&self, body: &Value, place: &Place) -> Option<(Value, Place)> {
        if body["over"] != "R6501PlayersFromYou" {
            return None;
        }
        let on = self.lit(place, "starting with you ,")?;
        let mut body = body.clone();
        body["over"] = json!("EachPlayer");
        Some((body, on))
    }

    /// "Any number of target players' graveyards".
    pub(super) fn graveyards_of_targets(&self, name: &Value, place: &Place) -> Vec<(Place, bool)> {
        let Some([one, other]) = name
            .get("Each")
            .and_then(Value::as_array)
            .map(Vec::as_slice)
        else {
            return Vec::new();
        };
        let grave = json!({ "In": "Graveyard" });
        let owner = [one, other]
            .iter()
            .find_map(|item| item.get("OwnedBy")?.get("Target")?.as_u64());
        let (Some(index), true) = (owner, *one == grave || *other == grave) else {
            return Vec::new();
        };
        if place.find(&json!({ "Target": index }), false).is_some() {
            return Vec::new();
        }
        let targets = self.target(index, place).into_iter();
        targets
            .filter(|(_, many)| *many)
            .filter_map(|(on, _)| self.lit(&on, "' graveyards"))
            .map(|on| {
                let said = Said {
                    now: vec![name.clone()],
                    was: Vec::new(),
                    nouns: vec!["card".to_owned()],
                    many: true,
                    player: false,
                };
                (on.saying(said), true)
            })
            .collect()
    }

    /// "For each nontoken creature you control, create a token that's a copy of that creature".
    pub(super) fn copy_of_every(&self, body: &Value, place: &Place) -> Vec<Place> {
        let copy = &body["token"]["CopyOf"];
        let known = ["who", "token", "as", "tapped", "attacking"];
        let of = &copy["of"];
        let fits = Self::fields(body, &known).is_some()
            && Self::fields(&body["token"], &["CopyOf"]).is_some()
            && Self::fields(copy, &["of", "except"]).is_some()
            && who(body, "who") == you();
        let Some(sel) = of.get("Each").and_then(Value::as_array).filter(|_| fits) else {
            return Vec::new();
        };
        let Some(on) = self.lit(place, "for each") else {
            return Vec::new();
        };
        let is = |key: &str| body.get(key) == Some(&json!(true));
        let state = match (is("tapped"), is("attacking")) {
            (false, false) => "",
            (true, false) => "tapped ",
            (true, true) => "tapped and attacking ",
            (false, true) => return Vec::new(),
        };
        let one = json!({ "Unnamed": "Copied" });
        let mut found = Vec::new();
        for (on, nouns) in self.group(sel, false, &on) {
            let Some(on) = self.lit(&on, &format!(", create a {state}token that's a copy of"))
            else {
                continue;
            };
            let on = on.saying(Said {
                now: vec![one.clone()],
                was: Vec::new(),
                nouns,
                many: false,
                player: false,
            });
            for (on, _) in self.object(&one, &on) {
                for mut on in self.excepted(list(copy, "except"), &on) {
                    on.said.retain(|said| !said.now.contains(&one));
                    if let Some(bound) = body.get("as") {
                        on = on.saying(Said {
                            now: vec![json!({ "Bound": bound })],
                            was: Vec::new(),
                            nouns: vec!["token".to_owned()],
                            many: true,
                            player: false,
                        });
                    }
                    on.did.push("done".to_owned());
                    found.push(on);
                }
            }
        }
        found
    }

    /// Whether the step only looks at a card the step before exiled face down.
    pub(super) fn looks_at(step: &Value) -> Option<&Value> {
        let (kind, body) = entry(step)?;
        let rule = &body["rule"]["LookAtExiled"];
        let fits = kind == "Rule"
            && Self::fields(body, &["rule", "duration"]).is_some()
            && Self::fields(rule, &["what", "only"]).is_some()
            && rule["what"] == json!([{ "In": "Exile" }])
            && body["duration"] == "Forever";
        fits.then(|| &rule["only"])
    }
}
