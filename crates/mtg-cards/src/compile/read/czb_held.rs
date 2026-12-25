//! czb: the card another ability of the permanent exiled, "the exiled card", and what is asked of it by "its" and "that
//! card" after.

use serde_json::{Value, json};

use super::clx_names::plain;
use super::clx_text::{Place, Said};
use super::clx_toward::Script;

/// Whether the name is of the one card the source keeps in exile (CR 607.2a).
pub(super) fn is_held(name: &Value) -> bool {
    let kept = |name: &Value| {
        Script::fields(name, &["Remembered"]).is_some() && name["Remembered"]["on"] == "This"
    };
    if kept(name) {
        return true;
    }
    let Some(sel) = name.get("Each").and_then(Value::as_array) else {
        return false;
    };
    let with = json!({ "ExiledWith": "This" });
    let zone = json!({ "In": "Exile" });
    let is = |item: &Value| item.get("Is").is_some_and(kept);
    sel.contains(&zone)
        && sel.len() > 1
        && sel
            .iter()
            .all(|item| *item == with || *item == zone || is(item))
}

impl Script<'_> {
    /// "The exiled card", where nothing else named was exiled.
    pub(super) fn held_card(&self, name: &Value, place: &Place) -> Option<(Place, bool)> {
        if !is_held(name) || place.find(name, false).is_some() {
            return None;
        }
        let other = |said: &Said| {
            said.nouns
                .iter()
                .any(|noun| noun == "exiled card" || noun.starts_with("exiled "))
        };
        if place.said.iter().any(other) {
            return None;
        }
        let on = self.lit(place, "the exiled card")?;
        let said = Said {
            now: vec![name.clone(), plain(name).clone()],
            was: Vec::new(),
            nouns: vec!["card".to_owned(), "exiled card".to_owned()],
            many: false,
            player: false,
        };
        Some((on.saying(said), false))
    }
}
