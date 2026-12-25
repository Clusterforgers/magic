//! cza: a sentence that spreads one step over players or over time: "each player returns all creature cards from their
//! graveyard to the battlefield", "sacrifices a creature of their choice for each black creature you control", "at end
//! of combat, sacrifice it", and the size of one side of a creature ("~'s power is equal to ...").

use serde_json::{Value, json};

use super::clx_names::{someone, this, you};
use super::clx_steps::{list, who};
use super::clx_text::{Doer, Place};
use super::clx_toward::Script;

/// The name of the player whose own cards the sentence is about.
const OWNER: &str = "cza~player";

impl Script<'_> {
    /// Every player's cards moved out of every graveyard at once, said of each player's own.
    pub(super) fn each_returns(&self, body: &Value, place: &Place) -> Vec<Place> {
        let mut found = Vec::new();
        let sel = list(&body["what"], "Each");
        let to: &[&str] = match &body["to"] {
            to if *to == json!({ "Battlefield": {} }) => &["to the battlefield"],
            to if to == "Hand" => &["to their hand"],
            _ => return found,
        };
        let whose = |item: &Value| {
            let text = item.to_string();
            text.contains("\"OwnedBy\"") || text.contains("\"ControlledBy\"")
        };
        let known = Self::fields(body, &["what", "to"]).is_some()
            && sel.contains(&json!({ "In": "Graveyard" }))
            && !sel.iter().any(whose);
        if !known {
            return found;
        }
        let Some(on) = self.lit(place, "each player returns") else {
            return found;
        };
        let name = json!({ "Bound": OWNER });
        let mut on = on.saying(someone(&name, "player", false));
        on.doer = Some(Doer {
            who: name.clone(),
            bare: false,
        });
        let mut theirs = sel.to_vec();
        theirs.push(json!({ "OwnedBy": name }));
        for (word, many) in [("all", true), ("each", false)] {
            let Some(on) = self.lit(&on, word) else {
                continue;
            };
            for (on, _) in self.group(&theirs, many, &on) {
                found.extend(to.iter().filter_map(|words| self.lit(&on, words)));
            }
        }
        found
    }

    /// "That player sacrifices a permanent of their choice for each soot counter on ~".
    pub(super) fn sacrifices_for_each(&self, body: &Value, place: &Place) -> Vec<Place> {
        let mut found = Vec::new();
        let count = &body["count"];
        let known = Self::fields(body, &["who", "filter", "count"]).is_some()
            && count.is_object()
            && count.get("Times").is_none();
        if !known {
            return found;
        }
        let who = who(body, "who");
        let mut filter = list(body, "filter").to_vec();
        filter.retain(|item| item.get("ControlledBy") != Some(&who));
        let choice = if who == you() {
            "of your choice"
        } else {
            "of their choice"
        };
        for on in self.doing(&who, "sacrifice", place) {
            let mut ends: Vec<Place> = self
                .group(&filter, false, &on)
                .into_iter()
                .map(|(on, _)| on)
                .collect();
            for word in ["a", "an"] {
                if let Some(on) = self.lit(&on, word) {
                    ends.extend(
                        self.group(&filter, false, &on)
                            .into_iter()
                            .map(|(on, _)| on),
                    );
                    if filter.is_empty() {
                        ends.extend(self.lit(&on, "permanent"));
                    }
                }
            }
            for on in ends {
                let chosen = self.lit(&on, choice);
                for on in chosen.iter().chain([&on]) {
                    found.extend(self.for_each(std::slice::from_ref(count), on));
                }
            }
        }
        Self::few(&mut found);
        found
    }

    /// "Sacrifices a creature of their choice that's blocking it": what the choice is of goes on after whose it is.
    pub(super) fn sacrifices_theirs(&self, body: &Value, place: &Place) -> Vec<Place> {
        let mut found = Vec::new();
        let who = who(body, "who");
        let one = body.get("count").is_none_or(|count| *count == json!(1));
        let known = Self::fields(body, &["who", "filter", "count", "as"]).is_some();
        if !known || !one || who == you() {
            return found;
        }
        let kind = |item: &Value| item.get("Type").is_some() || item.get("Subtype").is_some();
        let (kinds, rest): (Vec<Value>, Vec<Value>) = list(body, "filter")
            .iter()
            .filter(|item| item.get("ControlledBy") != Some(&who))
            .cloned()
            .partition(kind);
        let ([_, ..], [rest]) = (kinds.as_slice(), rest.as_slice()) else {
            return found;
        };
        let step = json!([{ "Sacrifice": body }]);
        for on in self.doing(&who, "sacrifice", place) {
            for (on, _) in self.one_of(&kinds, false, &on) {
                if let Some(on) = self.lit(&on, "of their choice") {
                    for on in self.clause(rest, false, &on) {
                        found.push(Self::told(step.as_array().map_or(&[], Vec::as_slice), on));
                    }
                }
            }
        }
        found
    }

    /// "Exhaust — {4}: Earthbend 4. Activate only during your turn." (CR 702.177a): once in the game goes without saying.
    pub(super) fn exhausts(&self, body: &Value, place: &Place) -> Vec<Place> {
        if body.get("limit") != Some(&json!("OncePerGame")) {
            return Vec::new();
        }
        let mut free = body.clone();
        if let Some(fields) = free.as_object_mut() {
            fields.remove("limit");
        }
        self.lit(place, "exhaust \u{2014}")
            .map_or_else(Vec::new, |on| {
                self.framed("Activated", &free, &[], &on, None)
            })
    }

    /// "At end of combat, sacrifice it and it deals 5 damage to you", "exile it at end of combat, then return it".
    pub(super) fn at_end_of_combat(&self, body: &Value, place: &Place) -> Vec<Place> {
        let mut found = Vec::new();
        let known = Self::fields(body, &["when", "this_turn", "effects"]).is_some()
            && body["when"] == json!({ "StepBegins": { "step": "EndCombat" } });
        if !known {
            return found;
        }
        let effects = list(body, "effects");
        if let Some(mut on) = self.lit(place, "at end of combat ,") {
            on.doer = None;
            found.extend(self.inside(effects, &on));
        }
        // The time stands after the first of the steps it holds for.
        for count in 1..effects.len() {
            for on in self.inside(&effects[..count], place) {
                if let Some(on) = self.lit(&on, "at end of combat , then") {
                    found.extend(self.inside(&effects[count..], &on));
                }
            }
        }
        found
    }

    /// "~'s power is equal to the number of tapped lands the chosen player controls", with what its toughness is equal to
    /// when that varies too.
    pub(super) fn one_side(&self, body: &Value, place: &Place) -> Vec<Place> {
        let mut found = Vec::new();
        let [one] = list(body, "mods") else {
            return found;
        };
        let known = Self::fields(body, &["affected", "mods", "defining"]).is_some()
            && body["affected"] == "This"
            && body["defining"] == json!(true);
        let Some(size) = one.get("SetPT").filter(|_| known) else {
            return found;
        };
        let (power, toughness) = (&size["power"], &size["toughness"]);
        let (words, amount) = match (power.is_object(), toughness.is_object()) {
            (true, _) => ("power is equal to", power),
            (false, true) => ("toughness is equal to", toughness),
            (false, false) => return found,
        };
        for on in self.owner(&json!("This"), place) {
            let Some(on) = self.lit(&on, words) else {
                continue;
            };
            for on in self.amount(amount, &on.saying(this())) {
                if !(power.is_object() && toughness.is_object()) {
                    found.push(on);
                    continue;
                }
                let Some(on) = self.lit(&on, "and its toughness is equal to") else {
                    continue;
                };
                found.extend(self.amount(toughness, &on));
                if let [first, more] = list(toughness, "Sum")
                    && first == power
                    && more.as_i64().is_some_and(|more| more > 0)
                    && let Some(on) = self.lit(&on, "that number plus")
                {
                    found.extend(self.number(more, &on));
                }
            }
        }
        found
    }

    /// "As long as ~ is enchanted, it can attack as though it didn't have defender": a rule about the card in a state is
    /// a rule about it that holds as long as the state does.
    pub(super) fn rule_while(&self, body: &Value, place: &Place) -> Vec<Place> {
        let rule = &body["rule"];
        let sel = list(&rule["Combat"]["who"], "Each");
        let [first, state] = sel else {
            return Vec::new();
        };
        let known = Self::fields(body, &["rule"]).is_some()
            && Self::fields(rule, &["Combat"]).is_some()
            && first == "This";
        if !known {
            return Vec::new();
        }
        let mut free = body.clone();
        free["rule"]["Combat"]["who"] = json!("This");
        free["condition"] = json!({ "Matches": { "subject": "This", "selector": [state] } });
        self.as_long_as("Rule", &free, place)
    }
}
