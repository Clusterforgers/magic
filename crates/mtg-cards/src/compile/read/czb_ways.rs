//! czb: more wordings a few cards share: whose choice a target is, "a creature destroyed this way can't be regenerated",
//! "that player adds one mana of any type that land produced", "put a creature card and/or a land card from your hand onto
//! the battlefield", a counter put on or removed, and what is left of the cards revealed.

use serde_json::{Value, json};

use super::clx_groups::counter;
use super::clx_names::you;
use super::clx_steps::{entry, list, who};
use super::clx_text::{Place, Said};
use super::clx_toward::Script;

/// The steps without the one "regenerate": false among them, when there is exactly one.
fn may_be_regenerated(step: &Value) -> Option<Value> {
    fn strip(value: &mut Value, count: &mut usize) {
        match value {
            Value::Object(fields) => {
                if let Some(destroy) = fields.get_mut("Destroy").and_then(Value::as_object_mut)
                    && destroy.get("regenerate") == Some(&json!(false))
                {
                    destroy.remove("regenerate");
                    *count += 1;
                }
                fields.values_mut().for_each(|value| strip(value, count));
            }
            Value::Array(items) => items.iter_mut().for_each(|value| strip(value, count)),
            _ => {}
        }
    }
    let (kind, body) = entry(step)?;
    // "Destroy target creature if it's white": of two cases the sentence would not say which one it is about.
    let one_case = kind == "If" && body.get("otherwise").is_none();
    if !one_case && !matches!(kind, "Destroy" | "Pay" | "DelayedTrigger" | "RepeatEach") {
        return None;
    }
    let (mut plain, mut count) = (step.clone(), 0);
    strip(&mut plain, &mut count);
    (count == 1).then_some(plain)
}

impl Script<'_> {
    /// "Destroy target creature unless its controller pays 2 life. A creature destroyed this way can't be regenerated."
    pub(super) fn destroyed_for_good(&self, step: &Value, place: &Place) -> Vec<Place> {
        let tail = ". a creature destroyed this way can't be regenerated";
        let ahead = self.words[place.at.min(self.words.len())..].join(" ");
        if !ahead.contains(tail) {
            return Vec::new();
        }
        let Some(plain) = may_be_regenerated(step) else {
            return Vec::new();
        };
        let ends = self.steps(&[plain], place);
        ends.iter().filter_map(|on| self.lit(on, tail)).collect()
    }

    /// "A creature dealt damage this way can't block this turn", of the one target that may be a creature.
    pub(super) fn hurt_creature(&self, body: &Value, place: &Place) -> Vec<Place> {
        let of = &body["condition"]["CountOf"];
        let target = &of["subject"];
        let hurt = json!([{ "Type": "Creature" }, { "DamagedBy": "This" }]);
        let fits = Self::fields(body, &["condition", "then"]).is_some()
            && Self::fields(of, &["subject", "selector", "op", "right"]).is_some()
            && target.get("Target").is_some()
            && of["selector"] == hurt
            && of["op"] == "Ge"
            && of["right"] == json!(1)
            && place
                .said
                .iter()
                .any(|said| said.is(target, false) && !said.many);
        let [then] = list(body, "then") else {
            return Vec::new();
        };
        let time = "UntilEndOfTurn";
        let change = json!({ "Continuous": { "affected": target, "mods": ["CantBlock"], "duration": time } });
        let rule = json!({ "Rule": { "rule": { "CantBeRegenerated": target }, "duration": time } });
        let does = match then {
            _ if !fits => return Vec::new(),
            then if *then == change => "can't block",
            then if *then == rule => "can't be regenerated",
            _ => return Vec::new(),
        };
        let words = format!("a creature dealt damage this way {does} this turn");
        self.lit(place, &words).into_iter().collect()
    }

    /// "That player adds one mana of any type that land produced."
    pub(super) fn mana_of_the_land(&self, body: &Value, place: &Place) -> Vec<Place> {
        let who = &body["who"];
        if Self::fields(body, &["who", "mana"]).is_none()
            || body["mana"] != "OfTapped"
            || (who != "Triggering" && who != "TriggeringPlayer")
        {
            return Vec::new();
        }
        ["that player", "its controller"]
            .iter()
            .filter_map(|player| {
                let words = format!("{player} adds one mana of any type that land produced");
                self.lit(place, &words)
            })
            .collect()
    }

    /// "Put a creature card and/or a land card from your hand onto the battlefield": one choice of each kind, neither of
    /// them asked for, and both moved together.
    pub(super) fn one_and_or_one(&self, effects: &[Value], place: &Place) -> Vec<(usize, Place)> {
        let [first, second, both, ..] = effects else {
            return Vec::new();
        };
        let (first, second, both) = (&first["Choose"], &second["Choose"], &both["Move"]);
        let known = ["from", "count", "as"];
        let one = json!({ "min": 0, "max": 1 });
        let fits = [first, second].iter().all(|body| {
            Self::fields(body, &known).is_some() && body["count"] == one && body["as"].is_string()
        }) && Self::fields(both, &["what", "to"]).is_some()
            && both["to"] == json!({ "Battlefield": {} });
        if !fits {
            return Vec::new();
        }
        let is = |name: &Value| json!({ "Is": { "Bound": name } });
        let (one, two) = (is(&first["as"]), is(&second["as"]));
        let ours = list(&first["from"], "Each");
        let mut theirs = list(&second["from"], "Each").to_vec();
        let Some(at) = theirs
            .iter()
            .position(|item| *item == json!({ "Not": one }))
        else {
            return Vec::new();
        };
        theirs.remove(at);
        // What the two have in common is where they come from.
        let shared: Vec<&Value> = ours.iter().filter(|item| theirs.contains(item)).collect();
        let own = |sel: &[Value]| -> Option<String> {
            let mut left = sel.iter().filter(|item| !shared.contains(item));
            let kind = left.next().filter(|_| left.next().is_none())?;
            let word = kind.get("Type").or_else(|| kind.get("Subtype"))?.as_str()?;
            let article = if word.starts_with(['A', 'E', 'I', 'O', 'U']) {
                "an"
            } else {
                "a"
            };
            Some(format!("{article} {} card", word.to_lowercase()))
        };
        let (Some(a), Some(b)) = (own(ours), own(&theirs)) else {
            return Vec::new();
        };
        let mine = json!({ "OwnedBy": "You" });
        let hand = json!({ "In": "Hand" });
        let held = shared
            .iter()
            .find_map(|item| item["Is"].get("Bound").map(|_| &item["Is"]));
        let zone = shared
            .iter()
            .find(|item| item.get("In").is_some() || item.get("AnyOf").is_some());
        let moved = list(&both["what"], "Each");
        let whole = moved.contains(&json!({ "AnyOf": [one, two] }))
            && moved.len() == 2
            && zone.is_some_and(|zone| moved.contains(zone));
        let from = match held {
            Some(held) if whole && place.find(held, true).is_some_and(|at| place.said[at].many) => {
                "among them"
            }
            None if whole
                && shared.len() == 2
                && shared.contains(&&mine)
                && shared.contains(&&hand) =>
            {
                "your hand"
            }
            _ => return Vec::new(),
        };
        let words = format!("{a} and/or {b} from {from} onto the battlefield");
        let mut found = Vec::new();
        for on in self.may(&you(), place) {
            if let Some(on) = self.lit(&on, "put") {
                found.extend(self.lit(&on, &words).map(|on| (3, on)));
            }
        }
        found
    }

    /// "Put a charge counter on ~ or remove a charge counter from it."
    pub(super) fn counter_on_or_off(&self, body: &Value, place: &Place) -> Vec<Place> {
        let [one, two] = list(body, "options") else {
            return Vec::new();
        };
        let ([put], [take]) = (
            one.as_array().map_or(&[][..], Vec::as_slice),
            two.as_array().map_or(&[][..], Vec::as_slice),
        ) else {
            return Vec::new();
        };
        let (put, take) = (&put["PutCounters"], &take["RemoveCounters"]);
        let fits = Self::fields(body, &["options"]).is_some()
            && Self::fields(put, &["on", "counter"]).is_some()
            && Self::fields(take, &["from", "counter"]).is_some()
            && put["on"] == take["from"]
            && put["counter"] == take["counter"];
        if !fits {
            return Vec::new();
        }
        let kind = counter(&put["counter"]);
        let mut found = Vec::new();
        for on in self.doing(&you(), "put", place) {
            for article in ["a", "an"] {
                let Some(on) = self.lit(&on, &format!("{article} {kind} counter on")) else {
                    continue;
                };
                for (on, _) in self.object(&put["on"], &on) {
                    for taken in [format!("{article} {kind} counter"), "one".to_owned()] {
                        found.extend(self.lit(&on, &format!("or remove {taken} from it")));
                    }
                }
            }
        }
        found
    }

    /// "Put all revealed cards not cast this way on the bottom of your library in a random order."
    pub(super) fn the_uncast(&self, body: &Value, place: &Place) -> Vec<Place> {
        let below = json!({ "Library": { "place": "Bottom", "order": "Random" } });
        let said = self.words[..place.at.min(self.words.len())].join(" ");
        let fits = Self::fields(body, &["what", "to"]).is_some()
            && body["to"] == below
            && body["what"].get("Bound").is_some()
            && place
                .find(&body["what"], true)
                .is_some_and(|at| place.said[at].many)
            && said.contains("until you reveal")
            && said.contains("you may cast that card without paying its mana cost");
        let words = "put all revealed cards not cast this way on the bottom of your library in a random order";
        fits.then(|| self.lit(place, words))
            .flatten()
            .into_iter()
            .collect()
    }

    /// "Target creature gains protection from the color of its controller's choice until end of turn."
    pub(super) fn color_of_its_controller(
        &self,
        effects: &[Value],
        place: &Place,
    ) -> Vec<(usize, Place)> {
        let [choice, change, ..] = effects else {
            return Vec::new();
        };
        let (choice, change) = (&choice["ChooseValue"], &change["Continuous"]);
        let what = &change["affected"];
        let given = json!([{ "AddKeyword": { "Protection": [{ "ChosenAs": choice["as"] }] } }]);
        let fits = Self::fields(choice, &["who", "kind", "as"]).is_some()
            && Self::fields(change, &["affected", "mods", "duration"]).is_some()
            && choice["kind"] == "Color"
            && choice["who"] == json!({ "ControllerOf": what })
            && change["mods"] == given
            && change["duration"] == "UntilEndOfTurn";
        if !fits {
            return Vec::new();
        }
        let words = "gains protection from the color of its controller 's choice until end of turn";
        let ends = self.object(what, place).into_iter();
        ends.filter(|(on, _)| on.at > place.at)
            .filter_map(|(on, _)| self.lit(&on, words))
            .map(|on| (2, on))
            .collect()
    }

    /// "Target creature of their choice", "target creature of an opponent's choice they control".
    pub(super) fn aimed_by_another(&self, name: &Value, what: &Value, place: &Place) -> Vec<Place> {
        let (whose, spec) = match entry(what) {
            Some(("ChosenBy", by)) if Self::fields(by, &["who", "what"]).is_some() => {
                (Some(who(by, "who")), &by["what"])
            }
            Some(("R112OpponentChooses", of)) => (None, of),
            _ => return Vec::new(),
        };
        let mut sel = list(spec, "Object").to_vec();
        if sel.is_empty() || spec.as_object().is_none_or(|fields| fields.len() != 1) {
            return Vec::new();
        }
        let Some(start) = self.lit(place, "target") else {
            return Vec::new();
        };
        let theirs = json!({ "ControlledBy": "Chooser" });
        let kept = sel.len();
        sel.retain(|item| *item != theirs);
        let own = sel.len() < kept;
        // Whose the target is, is said for an opponent and of no one else.
        if own != whose.is_none()
            || sel
                .iter()
                .any(|item| item.to_string().contains("\"Chooser\""))
        {
            return Vec::new();
        }
        let mut found = Vec::new();
        for (on, nouns) in self.group(&sel, false, &start) {
            let ends = match &whose {
                Some(whose) => {
                    // "Their" is the player named last.
                    let theirs = place.doer.as_ref().is_some_and(|doer| doer.who == *whose)
                        || (place.said.iter())
                            .rfind(|said| said.player)
                            .is_some_and(|said| said.is(whose, false));
                    if let Some(on) = theirs.then(|| self.lit(&on, "of their choice")).flatten() {
                        found.push(on.saying(Said {
                            now: vec![name.clone()],
                            was: Vec::new(),
                            nouns,
                            many: false,
                            player: false,
                        }));
                        continue;
                    }
                    let after = self.lit(&on, "of").into_iter();
                    after
                        .flat_map(|on| self.owner(whose, &on))
                        .filter_map(|on| self.lit(&on, "choice"))
                        .collect::<Vec<_>>()
                }
                None => self
                    .lit(&on, "of an opponent 's choice they control")
                    .into_iter()
                    .collect(),
            };
            let said = Said {
                now: vec![name.clone()],
                was: Vec::new(),
                nouns,
                many: false,
                player: false,
            };
            found.extend(ends.into_iter().map(|on| on.saying(said.clone())));
        }
        found
    }
}
