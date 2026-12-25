//! cza: what more the event of a trigger names for its steps: the object that became a target, the creature that blocks,
//! the player whose source dealt damage, whoever is dealt damage by any source, the opponent who caused it.

use serde_json::{Value, json};

use super::clx_names::someone;
use super::clx_steps::{entry, list};
use super::clx_text::{Place, Said};
use super::clx_toward::Script;

/// Adds a name to the entry known by another.
fn also(said: &mut [Said], known: &str, name: &str) {
    for one in said.iter_mut().filter(|one| !one.player) {
        if one.is(&json!(known), false) && !one.is(&json!(name), false) {
            one.now.push(json!(name));
        }
    }
}

/// The noun of a player an event waits for.
fn noun(who: &Value) -> Option<&'static str> {
    match who.as_str()? {
        "Opponents" => Some("opponent"),
        "EachPlayer" => Some("player"),
        _ => None,
    }
}

/// What the event names, with what else of it the steps may ask by.
pub(super) fn named(when: &Value, mut said: Vec<Said>) -> Vec<Said> {
    let Some((kind, body)) = entry(when) else {
        return said;
    };
    match kind {
        // CR 603.7c: "it" of a becomes-the-target event is the object, and of a block the blocker (`binds`).
        "BecomesTarget" => also(&mut said, "Triggering", "TriggeringFirst"),
        "Blocks" => also(&mut said, "Triggering", "Dealer"),
        "Nth" if said.is_empty() => return named(&body["event"], Script::event(&body["event"])),
        "Caused" => {
            if let Some(noun) = noun(&body["by"]) {
                said.push(someone(&json!("R115Causer"), noun, false));
            }
        }
        "DealsDamage" => {
            let source = list(body, "source");
            if source.is_empty() && body["to"] == json!("This") {
                // "Whenever a source deals damage to ~, that source's controller ...".
                said.push(Said {
                    now: vec![json!("Dealer")],
                    was: Vec::new(),
                    nouns: vec!["source".to_owned()],
                    many: false,
                    player: false,
                });
            } else if source.is_empty() {
                if let Some(noun) = body.get("to").and_then(noun) {
                    let mut hurt = someone(&json!("Triggering"), noun, false);
                    hurt.now.push(json!("TriggeringPlayer"));
                    said.push(hurt);
                }
            } else if !said.iter().any(|one| one.player)
                && source.contains(&json!({ "ControlledBy": "Opponents" }))
            {
                let holder = json!({ "ControllerOf": "Dealer" });
                said.insert(0, someone(&holder, "opponent", false));
            }
        }
        "AnyOf" if said.is_empty() => {
            // One source of either damage: "deals damage to a player or planeswalker, ... that creature".
            let ways = when["AnyOf"].as_array().map_or(&[][..], Vec::as_slice);
            let sources: Vec<&Value> = ways
                .iter()
                .filter_map(|way| way["DealsDamage"].get("source"))
                .collect();
            if sources.len() == ways.len()
                && let [first, rest @ ..] = sources.as_slice()
                && rest.iter().all(|other| other == first)
            {
                let one = json!({ "DealsDamage": { "source": first, "to": "You" } });
                said = Script::event(&one);
            }
        }
        _ => {}
    }
    said
}

impl Script<'_> {
    /// "Each other player", next to the player an event is about, and "attacking player" of combat damage dealt to
    /// something of a player who is not attacking.
    pub(super) fn beside(&self, name: &Value, place: &Place) -> Vec<(Place, bool)> {
        let mut found = Vec::new();
        for (who, words, noun) in [
            ("EachPlayer", "each other player", "player"),
            ("Opponents", "each other opponent", "opponent"),
        ] {
            let of = |one: &str| json!({ "PlayersWhere": { "who": who, "test": { "Not": { "Among": one } } } });
            let next = ["TriggeringPlayer", "Triggering"].iter().any(|one| {
                *name == of(one)
                    && place
                        .find(&json!(one), false)
                        .is_some_and(|at| place.said[at].player)
            });
            if next && let Some(on) = self.lit(place, words) {
                found.push((on.saying(someone(name, noun, false)), false));
            }
        }
        found.extend(self.who_has_most(name, place));
        let before = self.words[..place.at].join(" ");
        if name == "ActivePlayer"
            && place.find(name, false).is_none()
            && before.starts_with("whenever")
            && before.contains(" dealt combat damage")
            && let Some(on) = self.lit(place, "attacking player")
        {
            found.push((on.saying(someone(name, "player", false)), false));
        }
        found
    }
}
