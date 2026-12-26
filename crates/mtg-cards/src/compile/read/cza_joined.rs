//! cza: a sentence whose second half leaves out what the first said: "exile target creature and its controller's
//! graveyard", "you and another target player each draw a card", "exile it with a silver counter on it", and counters
//! named again as "those counters".

use serde_json::{Value, json};

use super::clx_groups::counter;
use super::clx_names::{plain, you};
use super::clx_steps::{entry, list, mentions, who};
use super::clx_text::Place;
use super::clx_toward::Script;

/// The steps whose verb a second object may share, with what each does it to.
const SHARED: [(&str, &str); 5] = [
    ("Exile", "what"),
    ("Destroy", "what"),
    ("Tap", "what"),
    ("Untap", "what"),
    ("PhaseOut", "what"),
];

/// The verbs two players may share, with the word for how many and what follows it.
const EACH: [(&str, &str, &str, &str, &str); 5] = [
    ("Draw", "draw", "count", "a card", "cards"),
    ("Mill", "mill", "count", "a card", "cards"),
    ("Discard", "discard", "count", "a card", "cards"),
    ("GainLife", "gain", "amount", "", "life"),
    ("LoseLife", "lose", "amount", "", "life"),
];

/// The body of a step without one field.
fn without(body: &Value, key: &str) -> Value {
    let mut body = body.clone();
    if let Some(fields) = body.as_object_mut() {
        fields.remove(key);
        fields.remove("as");
    }
    body
}

/// Whether two objects are both picked as the step is done: "a Human you control and an artifact you control" asks for
/// two objects, which two picks of their own do not see to (one of them could be missing, or be both).
fn two_picks(one: &Value, two: &Value, place: &Place) -> bool {
    [one, two].iter().all(|name| {
        let same = |owed: &super::clx_text::Owed| Some(&json!(owed.name)) == name.get("Bound");
        place.owed.iter().any(same)
    })
}

impl Script<'_> {
    /// Two steps of one verb with "and" between what they are done to.
    pub(super) fn shares_verb(&self, effects: &[Value], place: &Place) -> Vec<(usize, Place)> {
        let mut found = Vec::new();
        let (Some((kind, one)), Some((other, two))) = (
            effects.first().and_then(entry),
            effects.get(1).and_then(entry),
        ) else {
            return found;
        };
        let Some((_, key)) = SHARED.iter().find(|(known, _)| *known == kind) else {
            return found;
        };
        // What the first step made of its object is another object than the second is about.
        let apart = one
            .get("as")
            .is_none_or(|name| !mentions(two, &json!({ "Bound": name })));
        let picks = two_picks(&one[*key], &two[*key], place);
        if kind != other || picks || !apart || without(one, key) != without(two, key) {
            return found;
        }
        for (count, on) in self.run(&effects[..1], place) {
            if count != 1 || on.closed {
                continue;
            }
            let Some(on) = self.lit(&on, "and") else {
                continue;
            };
            // The verb said again is a step of its own.
            for (on, _) in self.object(&two[*key], &on) {
                found.push((2, Self::told(&effects[1..2], on)));
            }
        }
        found
    }

    /// "You and target opponent each draw a card".
    pub(super) fn both_do(&self, effects: &[Value], place: &Place) -> Vec<(usize, Place)> {
        let mut found = Vec::new();
        let (Some((kind, one)), Some((other, two))) = (
            effects.first().and_then(entry),
            effects.get(1).and_then(entry),
        ) else {
            return found;
        };
        let Some((_, verb, key, single, many)) = EACH.iter().find(|(known, ..)| *known == kind)
        else {
            return found;
        };
        if kind != other
            || without(one, "who") != without(two, "who")
            || Self::fields(one, &["who", key]).is_none()
            || Self::fields(two, &["who", key]).is_none()
        {
            return found;
        }
        let count = one.get(*key).cloned().unwrap_or(json!(1));
        for (first, second) in [(one, two), (two, one)] {
            for (on, _) in self.player(&who(first, "who"), place) {
                let Some(on) = self.lit(&on, "and") else {
                    continue;
                };
                for (on, _) in self.player(&who(second, "who"), &on) {
                    let Some(on) = self.lit(&on, &format!("each {verb}")) else {
                        continue;
                    };
                    if count == json!(1) && !single.is_empty() {
                        found.extend(self.lit(&on, single).map(|on| (2, on)));
                    } else {
                        for on in self.number(&count, &on) {
                            found.extend(self.lit(&on, many).map(|on| (2, on)));
                        }
                    }
                }
            }
        }
        found
    }

    /// "Exile it with a silver counter on it": the card and the counters it is exiled with (CR 122.6).
    pub(super) fn exiled_with(&self, effects: &[Value], place: &Place) -> Vec<(usize, Place)> {
        let mut found = Vec::new();
        let (Some(("Exile", one)), Some(("PutCounters", put))) = (
            effects.first().and_then(entry),
            effects.get(1).and_then(entry),
        ) else {
            return found;
        };
        let same = one
            .get("as")
            .is_some_and(|name| put["on"] == json!({ "Bound": name }));
        if !same || Self::fields(put, &["on", "counter", "count"]).is_none() {
            return found;
        }
        let count = put.get("count").cloned().unwrap_or(json!(1));
        let pair = json!([put["counter"], count]);
        for (steps, on) in self.run(&effects[..1], place) {
            if steps != 1 {
                continue;
            }
            let many = on.said.last().is_some_and(|said| said.many);
            found.extend(self.counted(&pair, many, &on).into_iter().map(|on| (2, on)));
        }
        found
    }

    /// "Put another +1/+1 counter on it", "that player gets an additional poison counter".
    pub(super) fn more_counters(&self, body: &Value, place: &Place) -> Vec<Place> {
        let mut found = Vec::new();
        if Self::fields(body, &["on", "counter", "count"]).is_none() {
            return found;
        }
        let kind = counter(&body["counter"]);
        let count = body.get("count").cloned().unwrap_or(json!(1));
        let so_many = |on: &Place| -> Vec<Place> {
            if count == json!(1) {
                return ["another", "an additional", "one more", "a", "an"]
                    .iter()
                    .filter_map(|word| self.lit(on, &format!("{word} {kind} counter")))
                    .collect();
            }
            let mut found = Vec::new();
            for on in self.number(&count, on) {
                for more in ["", "additional ", "more "] {
                    found.extend(self.lit(&on, &format!("{more}{kind} counters")));
                }
            }
            found
        };
        let on_it = &body["on"];
        for on in self.doing(&you(), "put", place) {
            // "Put a number of +1/+1 counters on it equal to the damage dealt".
            if !count.is_number()
                && let Some(on) = self.lit(&on, &format!("a number of {kind} counters on"))
            {
                for (on, _) in self.object(on_it, &on) {
                    if let Some(on) = self.lit(&on, "equal to") {
                        found.extend(self.amount(&count, &on));
                    }
                }
            }
            for on in so_many(&on) {
                if let Some(on) = self.lit(&on, "on") {
                    found.extend(Self::places(self.object(on_it, &on)));
                }
            }
        }
        // Only a player "gets" counters.
        let player = place.find(on_it, false).map_or_else(
            || super::clx_names::names_player(on_it),
            |at| place.said[at].player,
        );
        if player {
            for on in self.doing(on_it, "get", place) {
                found.extend(so_many(&on));
            }
        }
        found
    }

    /// "Remove all -1/-1 counters from it", "remove those counters" of the ones just counted.
    pub(super) fn remove_every(&self, body: &Value, place: &Place) -> Vec<Place> {
        let mut found = Vec::new();
        let (from, kind) = (&body["from"], &body["counter"]);
        let every = json!({ "Counters": { "on": from, "counter": kind } });
        if Self::fields(body, &["from", "counter", "count"]).is_none() || body["count"] != every {
            return found;
        }
        let kind = counter(kind);
        let mentioned = self.words[..place.at]
            .iter()
            .rposition(|word| word == "counter" || word == "counters");
        // The counters last named are of this kind and lie on the card itself.
        let known = mentioned.is_some_and(|at| {
            let named = self.words[..at].join(" ");
            let after = self.words[at + 1..].join(" ");
            let alone = place
                .said
                .iter()
                .all(|said| said.player || said.is(&json!("This"), false));
            *from == json!("This")
                && named.ends_with(&format!(" {kind}"))
                && (after.starts_with("on ~")
                    || (["on it", "on him", "on her"]
                        .iter()
                        .any(|on| after.starts_with(on))
                        && (alone || Self::just_put(&kind, &self.words[..at]))))
        });
        for on in self.doing(&you(), "remove", place) {
            if let Some(on) = self.lit(&on, &format!("all {kind} counters from")) {
                found.extend(Self::places(self.object(from, &on)));
            }
            if known {
                for words in ["those counters", "them"] {
                    if let Some(on) = self.lit(&on, words) {
                        found.push(on.saying(super::clx_names::this()));
                    }
                }
                if let Some(on) = self.lit(&on, "all of them") {
                    found.push(on.saying(super::clx_names::this()));
                }
            }
        }
        // What is done next needs no doer said: "remove those counters and transform it".
        for on in &mut found {
            on.doer.clone_from(&place.doer);
        }
        found
    }

    /// Whether the counters "on it" are those the sentence before put on the card: "put a time counter on ~. Then if there
    /// are seven or more time counters on it".
    fn just_put(kind: &str, before: &[String]) -> bool {
        let before = before.join(" ");
        let put = format!("put a {kind} counter on ~ . then if there are ");
        before
            .rfind(&put)
            .is_some_and(|at| !before[at + put.len()..].contains(" . "))
    }

    /// Whether a step skips a step of your next turn.
    pub(super) fn skips(step: &Value) -> bool {
        let cant = &step["Rule"]["rule"]["Cant"];
        cant["who"] == "You" && cant["action"].get("SkipStep").is_some()
    }

    /// "That player sacrifices a permanent of their choice", where the other writers leave the last words out.
    pub(super) fn of_their_choice(
        &self,
        effects: &[Value],
        place: &Place,
        found: &mut Vec<(usize, Place)>,
    ) {
        let theirs = |step: &Value| {
            step.get("Sacrifice").is_some_and(|body| {
                who(body, "who") != you()
                    && list(body, "filter")
                        .iter()
                        .all(|one| one.get("Is").is_none())
            })
        };
        let more: Vec<(usize, Place)> = found
            .iter()
            .filter(|(count, on)| on.at > place.at && effects[..*count].iter().all(theirs))
            .filter_map(|(count, on)| Some((*count, self.lit(on, "of their choice")?)))
            .collect();
        found.extend(more);
    }

    /// "~ deals 2 damage to each white creature and each player who controls a white creature": one amount of one source,
    /// dealt to two at once.
    pub(super) fn both_hurt(&self, body: &Value, place: &Place) -> Vec<Place> {
        let mut found = Vec::new();
        let [one, two] = list(body, "effects") else {
            return found;
        };
        let (Some(first), Some(second)) = (one.get("DealDamage"), two.get("DealDamage")) else {
            return found;
        };
        if Self::fields(body, &["effects"]).is_none()
            || first.get("as").is_some()
            || without(first, "to") != without(second, "to")
        {
            return found;
        }
        let to = &second["to"];
        for (count, on) in self.run(std::slice::from_ref(one), place) {
            if count != 1 || on.closed {
                continue;
            }
            let Some(on) = self.lit(&on, "and") else {
                continue;
            };
            let ends: Vec<(Place, bool)> = if to.get("PlayersWhere").is_some() || to.is_string() {
                self.player(to, &on)
            } else {
                self.object(to, &on)
            };
            found.extend(
                ends.into_iter()
                    .map(|(on, _)| Self::told(std::slice::from_ref(two), on)),
            );
        }
        found
    }

    /// "Its activated abilities can't be activated", for good or for a time said at the end.
    pub(super) fn silenced(&self, body: &Value, place: &Place) -> Vec<Place> {
        let mut found = Vec::new();
        let cant = &body["rule"]["Cant"];
        let kind = &cant["action"]["ActivateKind"];
        let [one] = list(kind, "sources") else {
            return found;
        };
        let (Some(name), Some(true)) = (
            one.get("Is"),
            cant.get("who").map(|who| who == "EachPlayer"),
        ) else {
            return found;
        };
        if Self::fields(body, &["rule", "duration"]).is_none()
            || Self::fields(&body["rule"], &["Cant"]).is_none()
            || Self::fields(cant, &["action", "who"]).is_none()
            || Self::fields(kind, &["kind", "sources"]).is_none()
            || kind["kind"] != "Every"
        {
            return found;
        }
        let ends: &[&str] = match body["duration"].as_str() {
            Some("UntilEndOfTurn") => &["this turn", "until end of turn"],
            Some("UntilYourNextTurn") => &["until your next turn"],
            Some("Forever") => &[""],
            _ => return found,
        };
        // "Until your next turn, those permanents can't attack and their activated abilities can't be activated".
        let opened = self.opened_by("until your next turn", place);
        let ahead = body["duration"] == "UntilYourNextTurn" && opened;
        if (opened && !ahead) || self.opened_by("until end of turn", place) {
            return found;
        }
        for on in self.owner(plain(name), place) {
            let Some(on) = self.lit(&on, "activated abilities can't be activated") else {
                continue;
            };
            found.extend(ends.iter().filter_map(|end| self.lit(&on, end)));
            if ahead {
                found.push(on);
            }
        }
        found
    }

    /// "It deals 3 damage instead", "~ deals twice that much damage instead": the same damage to the same one but for
    /// how much.
    pub(super) fn more_damage(&self, base: &[Value], other: &[Value], place: &Place) -> Vec<Place> {
        let mut found = Vec::new();
        let ([one], [two]) = (base, other) else {
            return found;
        };
        let (Some(one), Some(two)) = (one.get("DealDamage"), two.get("DealDamage")) else {
            return found;
        };
        let known = ["source", "to", "amount"];
        let same = ["source", "to"]
            .iter()
            .all(|key| one.get(key) == two.get(key));
        if !same || Self::fields(one, &known).is_none() || Self::fields(two, &known).is_none() {
            return found;
        }
        let this = json!("This");
        let source = plain(two.get("source").unwrap_or(&this));
        let twice = json!({ "Times": { "by": 2, "of": one["amount"] } });
        let doubled = one["amount"].as_i64().map(|amount| json!(amount * 2));
        for (on, bare) in self.object(source, place) {
            let Some(on) = self.lit(&on, if bare { "deal" } else { "deals" }) else {
                continue;
            };
            let mut after = Vec::new();
            if two["amount"] == twice || Some(&two["amount"]) == doubled.as_ref() {
                after.extend(self.lit(&on, "twice that much damage"));
            }
            for on in self.number(&two["amount"], &on) {
                after.extend(self.lit(&on, "damage").filter(|on| on.x.is_none()));
            }
            for on in after {
                if plain(&two["to"]) == source {
                    found.extend(self.lit(&on, "to itself"));
                } else {
                    found.extend(self.lit(&on, "to").map_or_else(Vec::new, |on| {
                        Self::places(self.object(plain(&two["to"]), &on))
                    }));
                }
                found.push(on);
            }
        }
        found
    }

    /// "That land was", "it wasn't", of an object that left: it is judged as it last was, and only in the past tense.
    pub(super) fn it_was(&self, subject: &Value, yes: bool, place: &Place) -> Vec<Place> {
        let name = plain(subject);
        if place.find(name, false).is_some() {
            return Vec::new();
        }
        let Some(at) = place.find(name, true) else {
            return Vec::new();
        };
        let mut then = place.clone();
        then.said[at].now.push(name.clone());
        let verbs = if yes {
            ["was", "were"]
        } else {
            ["wasn't", "weren't"]
        };
        let named = self.object(name, &then);
        let ends = named
            .iter()
            .flat_map(|(on, _)| verbs.iter().filter_map(|verb| self.lit(on, verb)));
        ends.map(|mut on| {
            for said in &mut on.said {
                if said.was.contains(name) {
                    said.now.retain(|now| now != name);
                }
            }
            on
        })
        .collect()
    }
}
