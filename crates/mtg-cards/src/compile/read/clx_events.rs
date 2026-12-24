//! clx: the events of triggers the other writers word otherwise than the print: who sacrifices, plays a land or creates a
//! token is said first ("whenever an opponent sacrifices an artifact"), and "when" is as good as "whenever".

use serde_json::{Value, json};

use super::clx_steps::{entry, list};
use super::clx_text::Place;
use super::clx_toward::Script;

/// Who does it, from the controller of what it is done to: the words, the verb with its "s" or not.
fn doer(sel: &[Value]) -> Option<(&'static str, bool)> {
    let held: Vec<&Value> = sel
        .iter()
        .filter_map(|item| item.get("ControlledBy"))
        .collect();
    match held.as_slice() {
        [] => Some(("a player", true)),
        [one] if **one == "You" => Some(("you", false)),
        [one] if **one == "Opponents" => Some(("an opponent", true)),
        _ => None,
    }
}

/// The wording with "when" for "whenever" or the other way round.
pub(super) fn either_when(words: &[String]) -> Option<Vec<String>> {
    let other = match words.first()?.as_str() {
        "when" => "whenever",
        "whenever" => "when",
        _ => return None,
    };
    let mut words = words.to_vec();
    other.clone_into(&mut words[0]);
    Some(words)
}

impl Script<'_> {
    /// The places after the event of a trigger that has nothing beside its event and steps, comma included.
    pub(super) fn event_words(&self, body: &Value, place: &Place) -> Vec<Place> {
        let mut found = Vec::new();
        let Some((kind, event)) = entry(&body["when"]) else {
            return found;
        };
        let action = event.get("action").and_then(Value::as_str);
        let verb = match (kind, action) {
            ("Sacrificed", None) if Self::fields(event, &["what"]).is_some() => "sacrifice",
            ("Did", Some("PlayedLand")) if Self::fields(event, &["action", "what"]).is_some() => {
                "play"
            }
            ("Did", Some("TokenCreated"))
                if Self::fields(event, &["action", "who", "what"]).is_some() =>
            {
                "create"
            }
            _ => return found,
        };
        let sel = list(event, "what");
        let Some((who, third)) = doer(sel) else {
            return found;
        };
        // Whose the tokens are is asked twice: of who creates them and of what is created.
        if verb == "create" && (event.get("who") != Some(&json!("You")) || who != "you") {
            return found;
        }
        let end = if third { "s" } else { "" };
        for when in ["when", "whenever"] {
            let Some(on) = self.lit(place, &format!("{when} {who} {verb}{end}")) else {
                continue;
            };
            let mut sel = sel.to_vec();
            sel.retain(|item| item.get("ControlledBy").is_none());
            let another = sel.iter().position(|item| item == "Other");
            let articles: &[&str] = match another {
                Some(at) => {
                    sel.remove(at);
                    &["another"]
                }
                None => &["a", "an"],
            };
            for on in articles.iter().filter_map(|article| self.lit(&on, article)) {
                for (on, _) in self.group(&sel, false, &on) {
                    found.extend(self.lit(&on, ","));
                }
            }
        }
        found
    }
}
