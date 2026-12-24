//! clread12: a base size a step sets, said with "become": "this creature's base power and toughness become 4/2 until end
//! of turn", "its base power and toughness become equal to that creature's power and toughness", "this creature's base
//! toughness becomes equal to 1 plus the number of creature cards in your graveyard" (CR 613.4b).

use serde_json::{Value, json};

use super::clx_steps::{entry, list};
use super::clx_text::Place;
use super::clx_toward::Script;

/// The words of a duration, empty for one without an end; `None` for a duration these sentences do not say.
fn clread12_time(duration: &Value) -> Option<&'static str> {
    match duration.as_str()? {
        "UntilEndOfTurn" => Some("until end of turn"),
        "UntilYourNextTurn" => Some("until your next turn"),
        "Forever" => Some(""),
        _ => None,
    }
}

impl Script<'_> {
    /// The places after a step that sets a base power, a base toughness or both of one object, with what else the step
    /// does to it after "and".
    pub(super) fn clread12_becomes(&self, body: &Value, place: &Place) -> Vec<Place> {
        if Self::fields(body, &["affected", "mods", "duration"]).is_none() {
            return Vec::new();
        }
        let (Some((size, more)), Some(time)) = (
            list(body, "mods").split_first(),
            clread12_time(&body["duration"]),
        ) else {
            return Vec::new();
        };
        let mut found = Vec::new();
        let mut ends = Vec::new();
        for on in self.clread12_size(&body["affected"], size, place) {
            ends.extend(self.clread12_and(body, more, &on));
        }
        // Without an end nothing is said, and `lit` stays where it is.
        for on in &ends {
            found.extend(self.lit(on, time));
        }
        if !time.is_empty()
            && let Some(on) = self.lit(place, &format!("{time} ,"))
        {
            for on in self.clread12_size(&body["affected"], size, &on) {
                found.extend(self.clread12_and(body, more, &on));
            }
        }
        Self::few(&mut found);
        found
    }

    /// The place itself, or those after "and" and the other changes of the same object.
    fn clread12_and(&self, body: &Value, more: &[Value], place: &Place) -> Vec<Place> {
        if more.is_empty() {
            return vec![place.clone()];
        }
        let mut rest = body.clone();
        rest["mods"] = json!(more);
        self.lit(place, "and")
            .map_or_else(Vec::new, |on| self.changes_for_a_time(&rest, &on))
    }

    /// The places after "~'s base power and toughness become 4/2" and the like.
    fn clread12_size(&self, of: &Value, size: &Value, place: &Place) -> Vec<Place> {
        let Some((kind, value)) = entry(size) else {
            return Vec::new();
        };
        let what = match kind {
            "SetPT" => "base power and toughness",
            "SetPower" => "base power",
            "SetToughness" => "base toughness",
            _ => return Vec::new(),
        };
        let verb = if kind == "SetPT" || place.have {
            "become"
        } else {
            "becomes"
        };
        let mut found = Vec::new();
        for on in self.owner(of, place) {
            let Some(on) = self.lit(&on, &format!("{what} {verb}")) else {
                continue;
            };
            if kind == "SetPT" {
                found.extend(self.clread12_both(value, &on));
            } else {
                found.extend(self.clread12_one(value, &on));
            }
        }
        found
    }

    /// One size: "4", "equal to its power", "1 plus the greatest power among other creatures you control".
    fn clread12_one(&self, amount: &Value, place: &Place) -> Vec<Place> {
        let mut found = Vec::new();
        if let Some(on) = self.lit(place, "equal to") {
            found.extend(self.amount(amount, &on));
        }
        // Without "equal to" only a number or a sum is said.
        if amount.is_number() || amount.get("Sum").is_some() {
            found.extend(self.amount(amount, place));
        }
        found
    }

    /// Both sizes: "4/2", or "equal to" the power and toughness of one object.
    fn clread12_both(&self, size: &Value, place: &Place) -> Vec<Place> {
        let (Some(power), Some(toughness)) = (size.get("power"), size.get("toughness")) else {
            return Vec::new();
        };
        if let (Some(power), Some(toughness)) = (power.as_i64(), toughness.as_i64()) {
            return self
                .lit(place, &format!("{power}/{toughness}"))
                .into_iter()
                .collect();
        }
        let stat = |amount: &Value, stat: &str| {
            let fields = Self::fields(amount.get("Stat")?, &["of", "stat"])?;
            (fields.get("stat")? == stat).then(|| fields.get("of").cloned())?
        };
        let (Some(of), Some(same)) = (stat(power, "Power"), stat(toughness, "Toughness")) else {
            return Vec::new();
        };
        let mut found = Vec::new();
        if of != same {
            return found;
        }
        if let Some(on) = self.lit(place, "equal to") {
            for on in self.owner(&of, &on) {
                found.extend(self.lit(&on, "power and toughness"));
            }
            if let Some(on) = self.lit(&on, "the power and toughness of") {
                found.extend(self.object(&of, &on).into_iter().map(|(on, _)| on));
            }
        }
        found
    }
}
