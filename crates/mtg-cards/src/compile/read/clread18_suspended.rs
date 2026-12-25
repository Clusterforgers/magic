//! A target that is a permanent or a suspended card: "target permanent or suspended card", "target permanent with a time
//! counter on it or suspended card". A suspended card is one in exile that has suspend and a time counter (CR 702.62b).

use serde_json::{Value, json};

/// The filter of the permanent, when the target is that permanent or any suspended card.
pub(super) fn permanent_or(what: &Value) -> Option<&Vec<Value>> {
    let [first, second] = what.get("Either")?.as_array()?.as_slice() else {
        return None;
    };
    let permanent = first.get("Object")?.as_array()?;
    let card = second.get("Object")?.as_array()?;
    let exile = json!({ "In": "Exile" });
    let suspended =
        card.len() == 2 && card.contains(&exile) && card.iter().any(|item| item == "Suspended");
    let on_battlefield = !permanent.iter().any(|item| item.get("In").is_some());
    (suspended && on_battlefield).then_some(permanent)
}
