//! cza: what is done instead of damage, or after it was prevented: "the next time a source of your choice would deal damage
//! to you this turn, prevent that damage. If damage is prevented this way, ~ deals that much damage to that source's
//! controller", "that damage is dealt to that source's controller instead".

use serde_json::{Value, json};

use super::clx_names::you;
use super::clx_steps::{list, who};
use super::clx_text::{Place, Said};
use super::clx_toward::Script;
use super::cly_shields::{Hurt, any_source};

/// The words the source of the damage has afterwards.
fn dealt_by(names: Vec<Value>, noun: &str) -> Said {
    Said {
        now: names,
        was: Vec::new(),
        nouns: vec![noun.to_owned()],
        many: false,
        player: false,
    }
}

impl Script<'_> {
    /// The choice of a source and the shield against it, or the shield alone.
    pub(super) fn next_time(&self, effects: &[Value], place: &Place) -> Vec<(usize, Place)> {
        let mut found = Vec::new();
        let choice = effects.first().and_then(|step| step.get("Choose"));
        let count = 1 + usize::from(choice.is_some());
        let Some(body) = effects.get(count - 1).and_then(|step| step.get("Shield")) else {
            return found;
        };
        let by = &body["by"];
        let (prevents, steps) = match (by.get("PreventNextAnd"), by.get("InsteadNext")) {
            (Some(steps), None) => (true, steps.as_array()),
            (None, Some(steps)) => (false, steps.as_array()),
            _ => return found,
        };
        let whole = Self::fields(body, &["when", "by", "duration"]).is_some()
            && Self::fields(by, &["PreventNextAnd", "InsteadNext"]).is_some();
        let (Some(steps), Some(hurt)) = (
            steps,
            Hurt::of(body).filter(|hurt| whole && hurt.span == "this turn"),
        ) else {
            return found;
        };
        let Some(on) = self.lit(place, "the next time") else {
            return found;
        };
        let mut names = vec![json!("Dealer")];
        let mut starts = Vec::new();
        if let Some(choice) = choice {
            let name = json!({ "Bound": choice.get("as") });
            let known = Self::fields(choice, &["from", "as"]).is_some()
                && any_source(&choice["from"])
                && hurt.source == [json!({ "Is": name })];
            if !known {
                return found;
            }
            names.push(name);
            starts.extend(
                self.lit(&on, "a source of your choice")
                    .map(|on| (on, "source")),
            );
        } else if hurt.source.is_empty() {
            // "The next time damage would be dealt to target creature this turn, destroy that creature instead."
            if let (false, Some(to)) = (prevents, &hurt.to)
                && let Some(on) = self.lit(&on, "damage would be dealt to")
            {
                for on in self.dealt_to(to, &on) {
                    if let Some(on) = self.lit(&on, "this turn ,") {
                        for on in self.inside(steps, &on) {
                            found.extend(self.lit(&on, "instead").map(|on| (count, on)));
                        }
                    }
                }
            }
            return found;
        } else {
            for on in self.dealer(&hurt.source, &on) {
                let noun = self.words[on.at - 1].as_str();
                if noun == "spell" || noun == "source" {
                    starts.push((on, noun));
                }
            }
        }
        for (on, noun) in starts {
            for on in self.would_deal(&hurt, &on) {
                let on = on.saying(dealt_by(names.clone(), noun));
                let mut ends = Vec::new();
                if prevents {
                    // "When" is a trigger of its own, "if" goes on at once (CR 603.12).
                    let later = match steps.as_slice() {
                        [one] => one.get("Reflexive"),
                        _ => None,
                    };
                    let word = if later.is_some() { "when" } else { "if" };
                    let words =
                        format!(", prevent that damage . {word} damage is prevented this way ,");
                    ends.extend(self.lit(&on, &words));
                    let inner = later
                        .filter(|later| Self::fields(later, &["effects"]).is_some())
                        .map(|later| list(later, "effects").to_vec());
                    ends = self.so_much(inner.as_ref().unwrap_or(steps), &names, ends);
                } else if let [one] = steps.as_slice() {
                    ends = self.turned_back(one, &names, noun, &on);
                } else {
                    ends.extend(self.lit(&on, ", instead"));
                    ends = self.so_much(steps, &names, ends);
                }
                found.extend(ends.into_iter().map(|on| (count, on)));
            }
        }
        found
    }

    /// Steps that use the damage of the event, "and" between them: "~ deals that much damage to that source's controller
    /// and you draw that many cards".
    fn so_much(&self, steps: &[Value], names: &[Value], starts: Vec<Place>) -> Vec<Place> {
        let mut ends = starts;
        for (at, step) in steps.iter().enumerate() {
            let mut next = Vec::new();
            for on in &ends {
                let on = if at == 0 {
                    Some(on.clone())
                } else {
                    self.lit(on, "and")
                };
                next.extend(on.map_or_else(Vec::new, |on| self.one_so_much(step, names, &on)));
            }
            ends = next;
        }
        ends
    }

    /// One of the steps that use the damage of the event.
    fn one_so_much(&self, step: &Value, names: &[Value], place: &Place) -> Vec<Place> {
        let mut found = Vec::new();
        if let Some(draw) = step.get("Draw")
            && Self::fields(draw, &["who", "count"]).is_some()
            && draw["count"] == "Triggering"
            && who(draw, "who") == you()
        {
            found.extend(self.lit(place, "you draw that many cards"));
        }
        let Some(deal) = step.get("DealDamage") else {
            return found;
        };
        if Self::fields(deal, &["source", "to", "amount"]).is_none()
            || deal["amount"] != "Triggering"
        {
            return found;
        }
        let this = json!("This");
        let from = deal.get("source").unwrap_or(&this);
        let mut dealers = Vec::new();
        if *from == this {
            dealers.extend(self.lit(place, "~"));
        } else if names.contains(from) {
            dealers.extend(self.lit(place, "that source"));
        }
        for on in dealers {
            let Some(on) = self.lit(&on, "deals that much damage to") else {
                continue;
            };
            let to = &deal["to"];
            if *to == you() {
                found.extend(self.lit(&on, "you"));
            } else if to.get("ControllerOf").is_some_and(|of| names.contains(of)) {
                found.extend(self.lit(&on, "that source 's controller"));
            }
        }
        found
    }

    /// "That damage is dealt to that source's controller instead", "that spell deals that damage to its controller
    /// instead".
    fn turned_back(&self, step: &Value, names: &[Value], noun: &str, place: &Place) -> Vec<Place> {
        let deal = &step["DealDamage"];
        let back = Self::fields(deal, &["source", "to", "amount"]).is_some()
            && list(
                &json!({ "all": [deal["source"], deal["to"]["ControllerOf"]] }),
                "all",
            )
            .iter()
            .all(|name| names.contains(name))
            && deal["amount"] == "Triggering";
        if !back {
            return Vec::new();
        }
        [
            format!(", that damage is dealt to that {noun} 's controller instead"),
            format!(", that {noun} deals that damage to its controller instead"),
        ]
        .iter()
        .filter_map(|words| self.lit(place, words))
        .collect()
    }
}
