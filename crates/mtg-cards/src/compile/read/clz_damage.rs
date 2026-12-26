//! clz: damage in the words of its parts, each read on its own: who deals it, how much and to whom. "That creature
//! deals damage equal to its power to ~", "~ deals 1 damage to target creature, 2 damage to another target".

use serde_json::{Value, json};

use super::clx_amounts::HURT;
use super::clx_names::plain;
use super::clx_steps::list;
use super::clx_text::Place;
use super::clx_toward::Script;

/// The players damage is dealt to by a word of the rules.
const PLAYERS: [&str; 4] = ["You", "Opponents", "EachPlayer", "Defending"];

/// Who deals the damage of a step: the card itself when the step names nobody.
fn source(body: &Value) -> Value {
    body.get("source").cloned().unwrap_or_else(|| json!("This"))
}

impl Script<'_> {
    /// The places after one or more steps that deal damage, all by the same source.
    pub(super) fn deals(&self, effects: &[Value], place: &Place) -> Vec<(usize, Place)> {
        let mut found = Vec::new();
        let Some(first) = damage(effects.first()) else {
            return found;
        };
        let by = source(first);
        let mut on: Vec<Place> = Vec::new();
        for (start, many) in self.object(&by, place) {
            if start.at > place.at {
                on.extend(self.lit(&start, if many { "deal" } else { "deals" }));
                // "You may have ~ deal 2 damage to it".
                if place.have {
                    on.extend(self.lit(&start, "deal"));
                }
            }
        }
        let mut count = 0;
        while let Some(body) = damage(effects.get(count)).filter(|body| source(body) == by) {
            if count > 0 {
                on = on
                    .iter()
                    .flat_map(|on| {
                        [",", "and", ", and"]
                            .iter()
                            .filter_map(|joint| self.lit(on, joint))
                    })
                    .collect();
            }
            on = on
                .iter()
                .flat_map(|on| self.so_much_to(body, &by, on))
                .collect();
            if on.is_empty() {
                break;
            }
            count += 1;
            for on in &on {
                let mut on = on.clone();
                on.have = false;
                found.push((count, Self::told(&effects[..count], on)));
            }
        }
        found
    }

    /// "2 damage to any target", "damage equal to its power to that player", "damage to target creature equal to ...".
    pub(super) fn so_much_to(&self, body: &Value, by: &Value, place: &Place) -> Vec<Place> {
        let (to, amount) = (&body["to"], &body["amount"]);
        let mut found = Vec::new();
        let mut sized = Vec::new();
        for on in self.number(amount, place) {
            sized.extend(self.lit(&on, "damage"));
        }
        if *amount == "Triggering" && place.lets.iter().any(|(name, _)| name == HURT) {
            sized.extend(self.lit(place, "that much damage"));
        }
        let plain_number = amount.is_number() || *amount == "X";
        if !plain_number {
            if let Some(on) = self.lit(place, "damage equal to") {
                sized.extend(self.amount(amount, &on));
            }
            if let Some(on) = self.lit(place, "damage") {
                for on in self.lands_on(to, by, &on) {
                    if let Some(on) = self.lit(&on, "equal to") {
                        found.extend(self.amount(amount, &on));
                    }
                }
            }
        }
        for on in sized {
            found.extend(self.lands_on(to, by, &on));
        }
        // "2 damage to that player for each card in their hand".
        if let Some(times) = amount
            .get("Times")
            .and_then(|times| Self::fields(times, &["by", "of"]))
        {
            let (each, of) = (&times["by"], &times["of"]);
            found.extend(self.so_much_each(each, of, to, by, place));
        } else if amount.get("Count").is_some() {
            found.extend(self.so_much_each(&json!(1), amount, to, by, place));
        }
        found
    }

    /// "2 damage to that player for each card in their hand".
    fn so_much_each(
        &self,
        each: &Value,
        of: &Value,
        to: &Value,
        by: &Value,
        place: &Place,
    ) -> Vec<Place> {
        let mut found = Vec::new();
        let Some(sel) = of.get("Count").and_then(Value::as_array) else {
            return found;
        };
        if !each.is_u64() {
            return found;
        }
        for on in self.number(each, place) {
            let Some(on) = self.lit(&on, "damage") else {
                continue;
            };
            for on in self.lands_on(to, by, &on) {
                if let Some(on) = self.lit(&on, "for each") {
                    found.extend(self.group(sel, false, &on).into_iter().map(|(on, _)| on));
                }
            }
        }
        found
    }

    /// "To any target", "to each creature blocking it", "to itself", "to its controller".
    fn lands_on(&self, to: &Value, by: &Value, place: &Place) -> Vec<Place> {
        let mut found = Vec::new();
        let Some(on) = self.lit(place, "to") else {
            return found;
        };
        if to == by {
            found.extend(self.lit(&on, "itself"));
            if place.by_name {
                for word in ["himself", "herself"] {
                    found.extend(self.lit(&on, word));
                }
            }
            return found;
        }
        let player = to.as_str().is_some_and(|who| PLAYERS.contains(&who))
            || to.get("ControllerOf").is_some()
            || to.get("OwnerOf").is_some()
            || to.get("PlayersWhere").is_some();
        if player {
            if to == "Opponents" {
                found.extend(self.lit(&on, "each of your opponents"));
            }
            // "Your opponents" together are no one the damage is dealt to: each of them is.
            for (on, _) in self.player(to, &on) {
                let words = self.words[place.at + 1..on.at].join(" ");
                let several = words.contains("opponents") || words.contains("players");
                if !several || words.starts_with("each of") {
                    found.push(on);
                }
            }
            return found;
        }
        found.extend(self.that_permanent_or_player(to, &on));
        let sel = list(to, "Each");
        let named = plain(to);
        if named.get("Each").is_none() {
            found.extend(Self::places(self.object(named, &on)));
            return found;
        }
        // Each of a group: "each creature blocking it", never "a creature" or "creatures".
        if self.words.get(on.at).is_some_and(|word| word == "each") {
            found.extend(Self::places(self.object(to, &on)));
            if let Some(on) = self.lit(&on, "each") {
                found.extend(self.group(sel, false, &on).into_iter().map(|(on, _)| on));
            }
        }
        found
    }
}

/// The damage of a step, when it is no more than dealt.
fn damage(step: Option<&Value>) -> Option<&Value> {
    let body = step?.get("DealDamage")?;
    Script::fields(body, &["source", "to", "amount"])?;
    (body["amount"] != "Divided").then_some(body)
}
