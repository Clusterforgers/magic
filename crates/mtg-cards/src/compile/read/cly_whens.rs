//! cly: a trigger of what a step did, asked by what it took ("when you discard a nonland card this way, ...").

use serde_json::{Value, json};

use super::clx_names::you;
use super::clx_steps::{entry, known_owner};
use super::clx_text::Place;
use super::clx_toward::Script;

/// The words of a card of a hand by one card type it has or lacks: "card", "creature card", "nonland card".
fn card_words(selector: &[Value]) -> Option<String> {
    let kind = |item: &Value| {
        let fields = item.as_object()?;
        (fields.len() == 1).then_some(fields.get("Type")?.as_str()?.to_lowercase())
    };
    match selector {
        [] => Some("card".to_owned()),
        [item] => match item.get("Not") {
            Some(not) => Some(format!("non{} card", kind(not)?)),
            None => Some(format!("{} card", kind(item)?)),
        },
        _ => None,
    }
}

impl Script<'_> {
    /// The places after "when you discard a nonland card this way, ...", or nothing for another condition or steps.
    pub(super) fn when_discarded(
        &self,
        condition: &Value,
        then: &[Value],
        place: &Place,
    ) -> Option<Vec<Place>> {
        let (step, before) = then.split_last()?;
        let ("Reflexive", body) = entry(step)? else {
            return None;
        };
        let asked = Self::fields(
            condition.get("CountOf")?,
            &["subject", "selector", "op", "right"],
        )?;
        let words = card_words(asked.get("selector")?.as_array()?)?;
        let subject = asked.get("subject")?;
        let said = &place.said[place.find(subject, true)?];
        let discarded = said.nouns.iter().any(|noun| noun.starts_with("discarded"));
        let mine = known_owner(place, subject) == Some(you());
        let one = asked.get("right") == Some(&json!(1))
            && match asked.get("op")?.as_str()? {
                "Ge" => true,
                "Eq" => !said.many,
                _ => false,
            };
        if !discarded || !mine || !one {
            return None;
        }
        let head = if said.many {
            format!("when you discard one or more {words}s this way ,")
        } else {
            let article = if words.starts_with(['a', 'e', 'i', 'o', 'u']) {
                "an"
            } else {
                "a"
            };
            format!("when you discard {article} {words} this way ,")
        };
        let mut on = self.lit(place, &head)?;
        on.doer = None;
        for step in before {
            step.get("Bind")?;
            on = Self::silent(step, &on)?;
        }
        Some(self.reflexive(body, &on))
    }
}
