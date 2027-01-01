//! clw1: halves that are rounded the same way, which one sentence says for all of them: "target player draws cards equal
//! to half the number of cards in their library and loses half their life. Round up each time."

use serde_json::{Value, json};

use super::clx_steps::{entry, who};
use super::clx_text::Place;
use super::clx_toward::Script;

/// A half whose rounding a later sentence says.
const HALVED: &str = "?halved";

/// The step with its halves marked as rounded later, which all have to be rounded up or all down; how many there are.
fn marked(value: &Value, up: bool) -> Option<(Value, usize)> {
    match value {
        Value::Object(fields) => {
            if let Some(half) = fields.get("Half") {
                Script::fields(half, &["of", "up"])?;
                let (of, inner) = marked(half.get("of")?, up)?;
                let alone = inner == 0 && fields.len() == 1;
                let same = half.get("up") == Some(&json!(up));
                return (alone && same).then(|| (json!({ HALVED: of }), 1));
            }
            let mut all = serde_json::Map::new();
            let mut count = 0;
            for (key, item) in fields {
                let (item, more) = marked(item, up)?;
                count += more;
                all.insert(key.clone(), item);
            }
            Some((Value::Object(all), count))
        }
        Value::Array(items) => {
            let mut all = Vec::new();
            let mut count = 0;
            for item in items {
                let (item, more) = marked(item, up)?;
                count += more;
                all.push(item);
            }
            Some((Value::Array(all), count))
        }
        _ => Some((value.clone(), 0)),
    }
}

impl Script<'_> {
    /// Steps of one sentence with a half each, and the sentence after it that rounds them all.
    pub(super) fn rounds_each_time(&self, effects: &[Value], place: &Place) -> Vec<(usize, Place)> {
        let mut found = Vec::new();
        for (up, words) in [
            (true, ". round up each time"),
            (false, ". round down each time"),
        ] {
            let said = self.words[place.at..].join(" ");
            if !said.contains(words) {
                continue;
            }
            let steps: Vec<Value> = effects
                .iter()
                .map_while(|step| marked(step, up).filter(|(_, count)| *count == 1))
                .map(|(step, _)| step)
                .collect();
            // "Each time" is of more than one.
            for count in 2..=steps.len() {
                let start = Place {
                    fresh: true,
                    ..place.clone()
                };
                for on in self.steps(&steps[..count], &start) {
                    if self.words[place.at..on.at].iter().any(|word| word == ".") {
                        continue;
                    }
                    if let Some(mut on) = self.lit(&on, words) {
                        on.closed = true;
                        found.push((count, on));
                    }
                }
            }
        }
        found
    }

    /// "Half the number of cards in their library" of a half that is rounded later.
    pub(super) fn halved(&self, amount: &Value, place: &Place) -> Vec<Place> {
        let (Some(of), Some(on)) = (amount.get(HALVED), self.lit(place, "half")) else {
            return Vec::new();
        };
        self.amount(of, &on)
    }

    /// "Loses half their life" of a half that is rounded later.
    pub(super) fn loses_half(&self, step: &Value, place: &Place) -> Vec<Place> {
        let mut found = Vec::new();
        let Some(("LoseLife", body)) = entry(step) else {
            return found;
        };
        let by = who(body, "who");
        if Self::fields(body, &["who", "amount"]).is_none()
            || body["amount"] != json!({ HALVED: { "Life": by } })
        {
            return found;
        }
        for on in self.doing(&by, "lose", place) {
            for on in self
                .lit(&on, "half")
                .iter()
                .flat_map(|on| self.owner(&by, on))
            {
                found.extend(self.lit(&on, "life"));
            }
        }
        found
    }
}
