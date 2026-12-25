//! cza: who takes and who has most: "that player gains control of ~", "the player who controls the most creatures",
//! "when you lose control of that artifact", "a Dragon is dealt damage this way", "put it into your hand or graveyard".

use serde_json::{Value, json};

use super::clx_names::{plain, someone, you};
use super::clx_steps::{entry, list};
use super::clx_text::Place;
use super::clx_toward::Script;

/// Who has more of a group than each other player, with the group.
fn most(name: &Value) -> Option<&[Value]> {
    let most = &name["PlayersWhere"];
    let (one, two) = (
        &most["test"]["Compare"]["left"],
        &most["test"]["Compare"]["right"],
    );
    let of = list(&two["Largest"], "of");
    let mut mine = of.to_vec();
    mine.push(json!({ "ControlledBy": "You" }));
    let fits = *name
        == json!({ "PlayersWhere": { "who": "EachPlayer", "test": { "Compare": {
            "left": one, "op": "Gt", "right": { "Largest": { "who": "OtherPlayers", "of": of } },
        } } } })
        && *one == json!({ "Count": mine });
    (fits && !of.is_empty()).then_some(of)
}

impl Script<'_> {
    /// "The player who controls the most creatures", and of an attacker "the player or planeswalker it's attacking".
    pub(super) fn who_has_most(&self, name: &Value, place: &Place) -> Vec<(Place, bool)> {
        let Some(of) = most(name) else {
            return self.who_has_one(name, place);
        };
        self.lit(place, "the player who controls the most")
            .map_or_else(Vec::new, |on| self.group(of, true, &on))
            .into_iter()
            .map(|(on, _)| (on.saying(someone(name, "player", false)), false))
            .collect()
    }

    /// "Each player who controls a white creature", as one name.
    fn who_has_one(&self, name: &Value, place: &Place) -> Vec<(Place, bool)> {
        let has = &name["PlayersWhere"];
        let left = &has["test"]["Compare"]["left"];
        let mine = json!({ "ControlledBy": "You" });
        let mut of = list(left, "Count").to_vec();
        of.retain(|item| *item != mine);
        let (words, noun) = match has["who"].as_str() {
            Some("EachPlayer") => ("each player who controls", "player"),
            Some("Opponents") => ("each opponent who controls", "opponent"),
            _ => return Vec::new(),
        };
        let test = json!({ "Compare": { "left": left, "op": "Ge", "right": 1 } });
        let fits = *name == json!({ "PlayersWhere": { "who": has["who"], "test": test } })
            && of.len() + 1 == list(left, "Count").len()
            && !of.is_empty();
        let on = self.lit(place, words).filter(|_| fits);
        on.map_or_else(Vec::new, |on| self.one_of(&of, false, &on))
            .into_iter()
            .map(|(on, _)| (on.saying(someone(name, noun, false)), false))
            .collect()
    }

    /// "Target opponent gains control of ~", "they gain control of it until end of turn".
    pub(super) fn takes_control(&self, body: &Value, place: &Place) -> Vec<Place> {
        let mut found = Vec::new();
        let [one] = list(body, "mods") else {
            return found;
        };
        let Some(who) = one.get("SetController").filter(|who| **who != you()) else {
            return found;
        };
        let end = match body["duration"].as_str() {
            Some("Forever") => "",
            Some("UntilEndOfTurn") => "until end of turn",
            _ => return found,
        };
        if Self::fields(body, &["affected", "mods", "duration"]).is_none()
            || self.lasts_beyond(&[json!({ "Continuous": body })], place)
        {
            return found;
        }
        for on in self.doing(who, "gain", place) {
            let Some(on) = self.lit(&on, "control of") else {
                continue;
            };
            for (on, _) in self.object(&body["affected"], &on) {
                if let Some(mut on) = self.lit(&on, end) {
                    on.did.push(given(&body["affected"], who));
                    found.push(on);
                }
            }
        }
        found
    }

    /// "When you lose control of that artifact, tap it": the control the ability itself took for a time.
    pub(super) fn control_lost(&self, body: &Value, place: &Place) -> Vec<Place> {
        let when = &body["when"];
        let [one] = list(&when["Did"], "what") else {
            return Vec::new();
        };
        let Some(name) = one.get("Is") else {
            return Vec::new();
        };
        let fits = Self::fields(body, &["when", "effects"]).is_some()
            && *when == json!({ "Did": { "action": "ChangedController", "what": [one] } });
        let took = self.words[..place.at.min(self.words.len())]
            .join(" ")
            .contains("gain control of");
        if !fits || !took {
            return Vec::new();
        }
        self.lit(place, "when you lose control of")
            .map_or_else(Vec::new, |on| self.object(name, &on))
            .iter()
            .filter_map(|(on, _)| self.lit(on, ","))
            .flat_map(|mut on| {
                on.doer = None;
                self.inside(list(body, "effects"), &on)
            })
            .collect()
    }

    /// "A Dragon is dealt damage this way", of the one target the step before dealt damage to.
    pub(super) fn hurt_this_way(&self, condition: &Value, place: &Place) -> Vec<Place> {
        let count = &condition["CountOf"];
        let subject = &count["subject"];
        let sel = list(count, "selector");
        let by = json!({ "DamagedBy": "This" });
        let known = place
            .find(plain(subject), false)
            .is_some_and(|at| !place.said[at].many);
        let dealt = self.words[..place.at.min(self.words.len())]
            .join(" ")
            .contains(" damage to ");
        if !known
            || !dealt
            || count["op"] != "Ge"
            || count["right"] != json!(1)
            || !sel.contains(&by)
        {
            return Vec::new();
        }
        let rest: Vec<Value> = sel
            .iter()
            .filter(|item| **item != by && item.get("Is") != Some(subject))
            .cloned()
            .collect();
        let index = place.find(plain(subject), false);
        self.one_of(&rest, false, place)
            .iter()
            .filter_map(|(on, _)| self.lit(on, "is dealt damage this way"))
            .filter_map(|on| {
                let mut said = on;
                said.said.clone_from(&place.said);
                index.map(|at| said.again(at))
            })
            .collect()
    }

    /// "Put it into your hand or graveyard", "put that card onto the battlefield or into your hand": a choice of two
    /// zones and the move to the one chosen.
    pub(super) fn either_zone(&self, effects: &[Value], place: &Place) -> Vec<(usize, Place)> {
        let mut found = Vec::new();
        let (Some(("ChooseValue", choose)), Some(("If", case))) = (
            effects.first().and_then(entry),
            effects.get(1).and_then(entry),
        ) else {
            return found;
        };
        let options = list(&choose["kind"], "Options");
        let word = &case["condition"]["ChosenWord"];
        let ([one], [two]) = (list(case, "then"), list(case, "otherwise")) else {
            return found;
        };
        let (first, second) = (&one["Move"], &two["Move"]);
        let zone = |to: &Value| match to {
            Value::String(zone) => Some(zone.clone()),
            _ => (*to == json!({ "Battlefield": {} })).then(|| "Battlefield".to_owned()),
        };
        let (Some(a), Some(b)) = (zone(&first["to"]), zone(&second["to"])) else {
            return found;
        };
        let what = &first["what"];
        let fits = options.len() == 2
            && a != b
            && [&a, &b].iter().all(|zone| options.contains(&json!(zone)))
            && *word == json!({ "name": choose["as"], "word": a })
            && Self::fields(choose, &["kind", "as"]).is_some()
            && Self::fields(case, &["condition", "then", "otherwise"]).is_some()
            && Self::fields(first, &["what", "to"]).is_some()
            && Self::fields(second, &["what", "to"]).is_some()
            && *what == second["what"]
            && super::clx_steps::known_owner(place, plain(what)).as_ref() == Some(&you());
        if !fits {
            return found;
        }
        let words = |zone: &str| match zone {
            "Hand" => Some("into your hand"),
            "Graveyard" => Some("into your graveyard"),
            "Battlefield" => Some("onto the battlefield"),
            _ => None,
        };
        let (Some(a), Some(b)) = (words(&a), words(&b)) else {
            return found;
        };
        for on in self.doing(&you(), "put", place) {
            for (on, _) in self.object(what, &on) {
                for (one, two) in [(a, b), (b, a)] {
                    let short = two
                        .strip_prefix("into your ")
                        .filter(|_| one.starts_with("into"));
                    for two in [Some(two), short].into_iter().flatten() {
                        found.extend(
                            self.lit(&on, &format!("{one} or {two}")).map(|on| {
                                (2, Self::told(std::slice::from_ref(&two_step(what)), on))
                            }),
                        );
                    }
                }
            }
        }
        found
    }
}

/// The move of a card to one of two zones, for what is known of it after.
fn two_step(what: &Value) -> Value {
    json!({ "Move": { "what": what, "to": "Hand" } })
}

/// What stands for an object given to a player, which "if they do" may ask about.
pub(super) fn given(object: &Value, who: &Value) -> String {
    format!("given {object} {who}")
}
