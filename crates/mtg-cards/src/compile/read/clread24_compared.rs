//! clread24: an object compared with the rest of the battlefield or with the spell: "if it shares a color with the most
//! common color among all permanents or a color tied for most common", "if it has the least power or is tied for least
//! power among creatures on the battlefield", "if another permanent with the same name is on the battlefield".

use serde_json::{Value, json};

use super::clx_steps::list;
use super::clx_text::Place;
use super::clx_toward::Script;

const COLORS: [&str; 5] = ["White", "Blue", "Black", "Red", "Green"];

/// "Is of a color no color outnumbers among all permanents": for each color, being of it while as many permanents are of
/// it as of each other one.
fn most_common(pred: &Value) -> bool {
    let of = |color: &str| json!({ "Count": [{ "Color": color }] });
    let each: Vec<Value> = COLORS
        .iter()
        .map(|color| {
            let mut fails = vec![json!({ "Not": { "Color": color } })];
            fails.extend(COLORS.iter().filter(|other| *other != color).map(|other| {
                json!({ "Not": { "Test": { "left": of(color), "op": "Ge", "right": of(other) } } })
            }));
            json!({ "Not": { "AnyOf": fails } })
        })
        .collect();
    *pred == json!({ "AnyOf": each })
}

/// The one object a comparison asks about: "at least one of it" of such a color.
fn asked(condition: &Value) -> Option<Value> {
    let compare = Script::fields(condition, &["Compare"])?.get("Compare")?;
    Script::fields(compare, &["left", "op", "right"])?;
    if compare["op"] != "Ge" || compare["right"] != 1 {
        return None;
    }
    let left = &compare["left"];
    if let [subject, color] = list(left, "Count") {
        Script::fields(left, &["Count"])?;
        let subject = Script::fields(subject, &["Is"])?.get("Is")?;
        return most_common(color).then(|| subject.clone());
    }
    let of = Script::fields(left, &["CountOf"])?.get("CountOf")?;
    Script::fields(of, &["of", "filter"])?;
    match list(of, "filter") {
        [color] if most_common(color) => Some(of["of"].clone()),
        _ => None,
    }
}

/// The one object asked whether it has a quality, and the quality.
fn quality(condition: &Value) -> Option<(&Value, &Value)> {
    let count = Script::fields(condition, &["CountOf"])?.get("CountOf")?;
    Script::fields(count, &["subject", "selector", "op", "right"])?;
    let yes = matches!(count["op"].as_str(), Some("Ge" | "Eq")) && count["right"] == 1;
    match list(count, "selector") {
        [one] if yes => Some((&count["subject"], one)),
        _ => None,
    }
}

impl Script<'_> {
    /// Each of the comparisons.
    pub(super) fn clread24_compared(&self, condition: &Value, place: &Place) -> Vec<Place> {
        let mut found = self.clread24_most_common(condition, place);
        found.extend(self.clread24_extreme(condition, place));
        found.extend(self.clread24_namesake(condition, place));
        found
    }

    /// "That permanent shares a color with the most common color among all permanents or a color tied for most common".
    fn clread24_most_common(&self, condition: &Value, place: &Place) -> Vec<Place> {
        let Some(subject) = asked(condition) else {
            return Vec::new();
        };
        let words = "shares a color with the most common color among all permanents or a color tied for most common";
        self.object(&subject, place)
            .into_iter()
            .filter(|(_, many)| !many)
            .filter_map(|(on, _)| self.lit(&on, words))
            .collect()
    }

    /// "It has the least power or is tied for least power among creatures on the battlefield", "no other creature has
    /// greater power" and "its mana value is less than or equal to the number of colors of mana spent to cast this spell".
    fn clread24_extreme(&self, condition: &Value, place: &Place) -> Vec<Place> {
        let Some((subject, one)) = quality(condition) else {
            return Vec::new();
        };
        let among = json!({ "stat": "Power", "group": [{ "Type": "Creature" }] });
        let spent = json!({ "stat": "ManaValue", "op": "Le", "to": "ColorsSpent" });
        for (key, most, other) in [
            ("LeastAmong", "least", "less"),
            ("GreatestAmong", "greatest", "greater"),
        ] {
            if *one != json!({ (key): among }) {
                continue;
            }
            let words = format!(
                "has the {most} power or is tied for {most} power among creatures on the battlefield"
            );
            let subjects = self.object(subject, place).into_iter();
            let mut found: Vec<Place> = subjects
                .filter(|(_, many)| !many)
                .filter_map(|(on, _)| self.lit(&on, &words))
                .collect();
            // The one it is no other than goes unsaid: only the thing last named can be meant.
            found.extend(Self::only(subject, place).and_then(|on| {
                let on = Place { at: place.at, ..on };
                self.lit(&on, &format!("no other creature has {other} power"))
            }));
            return found;
        }
        if *one == json!({ "Compare": spent }) {
            let words = "its mana value is less than or equal to the number of colors of mana spent to cast this spell";
            return Self::only(subject, place)
                .and_then(|on| self.lit(&Place { at: place.at, ..on }, words))
                .into_iter()
                .collect();
        }
        Vec::new()
    }

    /// "Another permanent with the same name is on the battlefield", of the one permanent just named.
    fn clread24_namesake(&self, condition: &Value, place: &Place) -> Vec<Place> {
        let compare = &condition["Compare"];
        let known = Self::fields(condition, &["Compare"]).is_some()
            && Self::fields(compare, &["left", "op", "right"]).is_some()
            && Self::fields(&compare["left"], &["Count"]).is_some()
            && compare["op"] == "Ge"
            && compare["right"] == 2;
        let ([one], true) = (list(&compare["left"], "Count"), known) else {
            return Vec::new();
        };
        let Some(of) = Self::fields(one, &["SharesName"]).and_then(|one| one.get("SharesName"))
        else {
            return Vec::new();
        };
        let on = Self::only(of, place).map(|on| Place { at: place.at, ..on });
        on.and_then(|on| {
            self.lit(
                &on,
                "another permanent with the same name is on the battlefield",
            )
        })
        .into_iter()
        .collect()
    }
}
