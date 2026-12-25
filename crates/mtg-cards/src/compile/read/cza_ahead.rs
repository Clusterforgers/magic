//! cza: rules that hold for a time, with the time said ahead of them or after: "until your next turn, your opponents can't
//! cast spells with the chosen name", "spells your opponents cast cost {1} more to cast until your next turn"; and a copy
//! for each: "for each creature card exiled this way, create a token that's a copy of that card".

use serde_json::{Value, json};

use super::clx_names::you;
use super::clx_steps::{list, who};
use super::clx_text::Place;
use super::clx_toward::Script;

/// The times a rule holds for, as the print words them.
const TIMES: [(&str, &[&str]); 2] = [
    ("UntilYourNextTurn", &["until your next turn"]),
    ("UntilEndOfTurn", &["until end of turn", "this turn"]),
];

impl Script<'_> {
    /// The places after a sentence that holds for a time, said ahead of it or at its end.
    fn for_a_time(
        &self,
        time: &Value,
        place: &Place,
        sentence: &dyn Fn(&Place) -> Vec<Place>,
    ) -> Vec<Place> {
        let mut found = Vec::new();
        let Some((_, words)) = TIMES.iter().find(|(name, _)| time == name) else {
            return found;
        };
        // A sentence opened by a time holds for that time alone.
        if TIMES
            .iter()
            .any(|(_, words)| self.opened_by(words[0], place))
        {
            if self.opened_by(words[0], place) {
                found.extend(sentence(place));
            }
            return found;
        }
        if let Some(on) = self.lit(place, &format!("{} ,", words[0])) {
            found.extend(sentence(&on));
        }
        for on in sentence(place) {
            found.extend(words.iter().filter_map(|end| self.lit(&on, end)));
        }
        found
    }

    /// What a player can't cast, or what the spells of a player cost, for a time.
    pub(super) fn spells_for_a_time(&self, body: &Value, place: &Place) -> Vec<Place> {
        if Self::fields(body, &["rule", "duration"]).is_none() {
            return Vec::new();
        }
        let rule = &body["rule"];
        if Self::fields(rule, &["Cant"]).is_some() {
            return self.for_a_time(&body["duration"], place, &|on| {
                self.cant_cast(&rule["Cant"], on)
            });
        }
        if Self::fields(rule, &["SpellCost"]).is_some() {
            return self.for_a_time(&body["duration"], place, &|on| {
                self.spells_cost(&rule["SpellCost"], on)
            });
        }
        Vec::new()
    }

    /// "Your opponents can't cast noncreature spells", "that player can't cast spells with the chosen name".
    fn cant_cast(&self, cant: &Value, place: &Place) -> Vec<Place> {
        let mut found = Vec::new();
        let act = &cant["action"]["Cast"];
        let known = Self::fields(cant, &["who", "action"]).is_some()
            && Self::fields(&cant["action"], &["Cast"]).is_some()
            && Self::fields(act, &["filter"]).is_some();
        if !known || cant.get("who").is_none() {
            return found;
        }
        let mut spells = list(act, "filter").to_vec();
        spells.push(json!("Spell"));
        for (on, _) in self.player(&cant["who"], place) {
            let Some(on) = self.lit(&on, "can't cast") else {
                continue;
            };
            if spells.len() == 1 {
                found.extend(self.lit(&on, "spells"));
            } else {
                found.extend(self.group(&spells, true, &on).into_iter().map(|(on, _)| on));
            }
        }
        found
    }

    /// "Instant and sorcery spells that player casts cost {2} less to cast".
    fn spells_cost(&self, cost: &Value, place: &Place) -> Vec<Place> {
        let mut found = Vec::new();
        let change = match cost["change"].as_str() {
            Some("Reduce") => "less",
            Some("Increase") => "more",
            _ => return found,
        };
        let known = Self::fields(cost, &["applies_to", "change", "mana"]).is_some();
        let Some(mana) = cost["mana"].as_str().filter(|_| known) else {
            return found;
        };
        let sel = list(cost, "applies_to");
        let casters: Vec<&Value> = sel
            .iter()
            .filter_map(|item| item.get("ControlledBy"))
            .collect();
        let [caster] = casters.as_slice() else {
            return found;
        };
        let mut spells = sel.to_vec();
        spells.retain(|item| item.get("ControlledBy").is_none() && item != "Spell");
        let plain = spells.is_empty();
        spells.push(json!("Spell"));
        let mut starts: Vec<Place> = if plain {
            self.lit(place, "spells").into_iter().collect()
        } else {
            self.group(&spells, true, place)
                .into_iter()
                .map(|(on, _)| on)
                .collect()
        };
        Self::few(&mut starts);
        for on in starts {
            for (on, bare) in self.player(caster, &on) {
                let verb = if bare { "cast" } else { "casts" };
                let words = format!("{verb} cost {mana} {change} to cast");
                found.extend(self.lit(&on, &words));
            }
        }
        found
    }

    /// "For each creature card revealed this way, create a token that's a copy of that card, except it's 1/1".
    pub(super) fn copies_of_each(&self, body: &Value, place: &Place) -> Vec<Place> {
        let mut found = Vec::new();
        let copy = &body["token"]["CopyOf"];
        let known = Self::fields(body, &["token"]).is_some()
            && Self::fields(copy, &["of", "except"]).is_some()
            && who(body, "who") == you();
        if !known {
            return found;
        }
        let of = &copy["of"];
        let group = match of.get("Each").and_then(Value::as_array) {
            Some(sel) if sel.iter().any(|item| item.get("Is").is_some()) => sel.clone(),
            None if of.get("Bound").is_some() => vec![json!({ "Is": of })],
            _ => return found,
        };
        let mut starts = self.for_each(&[json!({ "Count": group })], place);
        if let Some(name) = of.get("Bound").and_then(Value::as_str) {
            let moved = json!({ "Bound": format!("{name}~moved") });
            starts.extend(self.for_each(&[moved], place));
        }
        // "If you exiled a card this way": of up to one card, a copy of the card there is.
        let before = self.words[..place.at.min(self.words.len())].join(" ");
        if let Some(index) = place.find(of, false)
            && place.alone(index, "exiled")
            && before.contains("exile up to one target")
        {
            starts.extend(self.lit(place, "if you exiled a card this way"));
        }
        for on in starts {
            for words in [
                ", create a token that's a copy of that card",
                ", create a token that's a copy of it",
            ] {
                if let Some(on) = self.lit(&on, words) {
                    found.extend(self.excepted(list(copy, "except"), &on));
                }
            }
        }
        found
    }

    /// "Shuffle your library, then exile the top four cards": of the library just shuffled.
    pub(super) fn top_of_the_shuffled(
        &self,
        effects: &[Value],
        place: &Place,
    ) -> Vec<(usize, Place)> {
        let Some(body) = effects.first().and_then(|step| step.get("ExileTop")) else {
            return Vec::new();
        };
        let before = self.words[..place.at.min(self.words.len())].join(" ");
        let known = Self::fields(body, &["count", "as"]).is_some();
        if !known || !before.ends_with("shuffle your library , then") {
            return Vec::new();
        }
        let Some(on) = self.lit(place, "exile the top") else {
            return Vec::new();
        };
        let ends: Vec<Place> = match body.get("count") {
            None => self.lit(&on, "card").into_iter().collect(),
            Some(count) => self
                .number(count, &on)
                .iter()
                .filter_map(|on| self.lit(on, "cards"))
                .collect(),
        };
        ends.into_iter()
            .map(|on| (1, Self::told(&effects[..1], on)))
            .collect()
    }
}
