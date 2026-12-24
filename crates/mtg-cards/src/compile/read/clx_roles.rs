//! clx: the Role tokens the rules name (CR 111.10): "create a Wicked Role token attached to target creature you control".
//! The clause says the name alone, so the token must do what the rules say that Role does.

use serde_json::{Value, json};

use super::clx_steps::{list, who};
use super::clx_text::Place;
use super::clx_toward::Script;

/// The Roles, each with what it gives beyond "enchant creature".
fn role(name: &str) -> Option<Vec<Value>> {
    let given = |mods: Value| json!({ "Static": { "affected": "Attached", "mods": mods } });
    let more = json!({ "ModifyPT": { "power": 1, "toughness": 1 } });
    let attacks = json!({ "Attacks": { "what": ["This"] } });
    let enchantments = json!({ "Count": [{ "Type": "Enchantment" }, { "ControlledBy": "You" }] });
    Some(match name {
        "Cursed" => vec![given(json!([{ "SetPT": { "power": 1, "toughness": 1 } }]))],
        "Monster" => vec![given(json!([more, { "AddKeyword": "Trample" }]))],
        "Royal" => vec![given(json!([more, { "AddKeyword": { "Ward": "{1}" } }]))],
        "Sorcerer" => vec![given(json!([
            more,
            { "GrantAbility": { "Triggered": { "when": attacks, "effects": [{ "Scry": {} }] } } }
        ]))],
        "Virtuous" => vec![given(json!([
            { "ModifyPT": { "power": enchantments, "toughness": enchantments } }
        ]))],
        "Wicked" => vec![
            given(json!([more])),
            json!({ "Triggered": {
                "when": { "ZoneChange": { "what": ["This"], "from": "Battlefield", "to": "Graveyard" } },
                "effects": [{ "LoseLife": { "who": "Opponents", "amount": 1 } }]
            } }),
        ],
        "Young Hero" => vec![given(json!([{ "GrantAbility": { "Triggered": {
            "when": attacks,
            "if": { "Compare": {
                "left": { "Count": ["This", { "Compare": { "op": "Le", "stat": "Toughness", "to": 3 } }] },
                "op": "Ge",
                "right": 1
            } },
            "effects": [{ "PutCounters": { "on": "This", "counter": "+1/+1" } }]
        } } }]))],
        _ => return None,
    })
}

/// The name of the Role a token is, when it does all and only what that Role does.
fn role_name(token: &Value) -> Option<&str> {
    let custom = token.get("Custom")?;
    let known = ["name", "types", "subtypes", "abilities"];
    if custom
        .as_object()?
        .keys()
        .any(|key| !known.contains(&key.as_str()))
        || custom.get("types") != Some(&json!(["Enchantment"]))
        || custom.get("subtypes") != Some(&json!(["Aura", "Role"]))
    {
        return None;
    }
    let name = custom.get("name")?.as_str()?;
    let name = name.strip_suffix(" Role").unwrap_or(name);
    let mut does = role(name)?;
    does.push(json!({ "Keyword": { "Enchant": [{ "Type": "Creature" }] } }));
    let has = list(custom, "abilities");
    (has.len() == does.len() && does.iter().all(|ability| has.contains(ability))).then_some(name)
}

impl Script<'_> {
    /// The places after "create a ... Role token attached to ...".
    pub(super) fn role_step(&self, body: &Value, place: &Place) -> Vec<Place> {
        let mut found = Vec::new();
        let (Some(_), Some(name)) = (
            Self::fields(body, &["who", "token", "to"]),
            role_name(&body["token"]),
        ) else {
            return found;
        };
        for on in self.doing(&who(body, "who"), "create", place) {
            if let Some(on) = self.lit(
                &on,
                &format!("a {} role token attached to", name.to_lowercase()),
            ) {
                found.extend(
                    self.object(&body["to"], &on)
                        .into_iter()
                        .filter(|(_, many)| !many)
                        .map(|(on, _)| on),
                );
            }
        }
        found
            .into_iter()
            .map(|on| Self::told(&[json!({ "R6602CreateAttached": body })], on))
            .collect()
    }
}
