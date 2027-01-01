//! cly: copies in the words of a clause: "~ becomes a copy of that card, except it has this ability", "create two tapped
//! tokens that are copies of it, except they're 3/3 Golem artifact creatures in addition to their other types".

use serde_json::{Value, json};

use super::clx_names::{plain, you};
use super::clx_steps::list;
use super::clx_text::{Place, Said};
use super::clx_toward::Script;

impl Script<'_> {
    /// The places after a step that makes a thing a copy of another.
    pub(super) fn becomes_a_copy(&self, body: &Value, place: &Place) -> Vec<Place> {
        let mut found = Vec::new();
        let known = ["what", "of", "except", "duration"];
        if Self::fields(body, &known).is_none() {
            return found;
        }
        let time = match body.get("duration").and_then(Value::as_str) {
            Some("Forever") => "",
            Some("UntilEndOfTurn") => "until end of turn",
            Some("UntilYourNextTurn") => "until your next turn",
            _ => return found,
        };
        let mut starts = vec![(place.clone(), time.is_empty())];
        if !time.is_empty() {
            starts.extend(self.lit(place, &format!("{time} ,")).map(|on| (on, true)));
        }
        for (start, timed) in starts {
            for (on, _) in self.object(&body["what"], &start) {
                for verb in ["becomes a copy of", "become a copy of", "become copies of"] {
                    let Some(on) = self.lit(&on, verb) else {
                        continue;
                    };
                    for on in self.copied(&body["of"], &on) {
                        // The time stands before the exceptions, or after a copy without any.
                        let on = if timed { Some(on) } else { self.lit(&on, time) };
                        if let Some(on) = on {
                            found.extend(self.excepted(list(body, "except"), &on));
                        }
                    }
                }
            }
        }
        found
    }

    /// "Copy ~ twice. You may choose new targets for the copies", "that player copies it and may choose ...".
    pub(super) fn copies_a_spell(&self, body: &Value, place: &Place) -> Vec<Place> {
        let mut found = Vec::new();
        let known = ["what", "who", "count", "new_targets"];
        if Self::fields(body, &known).is_none() {
            return found;
        }
        let who = body.get("who").cloned().unwrap_or_else(you);
        let one = json!(1);
        let count = body.get("count").unwrap_or(&one);
        let mut starts = Vec::new();
        if who == you() {
            starts.extend(self.lit(place, "copy"));
            starts.extend(self.lit(place, "you copy"));
        } else {
            for (on, bare) in self.player(&who, place) {
                starts.extend(self.lit(&on, if bare { "copy" } else { "copies" }));
            }
        }
        for on in starts {
            for (on, _) in self.object(&body["what"], &on) {
                let mut after = Vec::new();
                match count.as_i64() {
                    Some(1) => after.push(on),
                    Some(2) => after.extend(self.lit(&on, "twice")),
                    _ => {
                        for on in self.number(count, &on) {
                            after.extend(self.lit(&on, "times"));
                        }
                    }
                }
                for on in after {
                    if body.get("new_targets") != Some(&json!(true)) {
                        found.push(on);
                        continue;
                    }
                    found.extend(self.new_targets(&who, *count == one, &on));
                }
            }
        }
        found
    }

    /// "You may choose new targets for the copy" after the copy, by the player who made it.
    fn new_targets(&self, who: &Value, one: bool, place: &Place) -> Vec<Place> {
        let mut found = Vec::new();
        let mut starts: Vec<Place> = self.lit(place, "and may").into_iter().collect();
        for joint in [".", ", and", "and"] {
            if let Some(on) = self.lit(place, joint) {
                for (on, _) in self.player(who, &on) {
                    starts.extend(self.lit(&on, "may"));
                }
            }
        }
        let copies: &[&str] = if one {
            &["the copy", "that copy"]
        } else {
            &["the copies", "those copies"]
        };
        for on in starts {
            for what in ["choose new targets for", "choose a new target for"] {
                for copies in copies {
                    found.extend(self.lit(&on, &format!("{what} {copies}")));
                }
            }
        }
        found
    }

    /// "You may have ~ enter as a copy of any creature on the battlefield, except it has haste", "... of any creature on
    /// the battlefield with mana value 3 or less", "... of any creature card in a graveyard. When you do, exile that card".
    pub(super) fn enters_as_a_copy(&self, body: &Value, place: &Place) -> Vec<Place> {
        let mut found = Vec::new();
        let copy = body.get("by").and_then(|by| by.get("AsCopy"));
        let Some(copy) = copy.filter(|copy| {
            Self::fields(copy, &["of", "except", "r707_when_you_do"]).is_some()
                && Self::fields(body, &["when", "by"]).is_some()
                && body["when"] == json!({ "Enters": { "what": ["This"] } })
        }) else {
            return found;
        };
        let of = list(copy, "of");
        let zoned = of.iter().any(|item| item.get("In").is_some());
        for article in ["any", "a", "an"] {
            let words = format!("you may have ~ enter as a copy of {article}");
            let Some(on) = self.lit(place, &words) else {
                continue;
            };
            let mut chosen = Vec::new();
            for (on, _) in self.group(of, false, &on) {
                let here = self.lit(&on, "on the battlefield").filter(|_| !zoned);
                chosen.extend(here.into_iter().chain([on]));
            }
            // A quality said after the place.
            for at in (0..of.len()).filter(|_| !zoned && of.len() > 1) {
                let mut others = of.to_vec();
                let quality = others.remove(at);
                for (on, _) in self.group(&others, false, &on) {
                    if let Some(on) = self.lit(&on, "on the battlefield") {
                        chosen.extend(self.clause(&quality, false, &on));
                    }
                }
            }
            for on in chosen {
                for on in self.excepted(list(copy, "except"), &on) {
                    found.extend(self.once_copied(list(copy, "r707_when_you_do"), zoned, &on));
                }
            }
        }
        found
    }

    /// The places after what happens once a permanent entered as a copy, the place itself when nothing does.
    fn once_copied(&self, steps: &[Value], card: bool, place: &Place) -> Vec<Place> {
        if steps.is_empty() {
            return vec![place.clone()];
        }
        let Some(on) = self.lit(place, ". when you do ,") else {
            return Vec::new();
        };
        let noun = if card { "card" } else { "creature" };
        let on = on.saying(Said {
            now: vec![json!({ "Bound": "copied" })],
            was: Vec::new(),
            nouns: vec![noun.to_owned()],
            many: false,
            player: false,
        });
        self.inside(steps, &on)
    }

    /// The places after a step that creates tokens that are copies.
    pub(super) fn copy_tokens(&self, body: &Value, place: &Place) -> Vec<Place> {
        let mut found = Vec::new();
        let known = ["token", "count", "who", "tapped", "attacking", "as"];
        let Some(copy) = body
            .get("token")
            .and_then(|token| token.get("CopyOf"))
            .filter(|copy| Self::fields(copy, &["of", "except"]).is_some())
            .filter(|_| Self::fields(body, &known).is_some())
        else {
            return found;
        };
        let is = |key: &str| match body.get(key) {
            None | Some(Value::Bool(false)) => Some(false),
            Some(Value::Bool(true)) => Some(true),
            _ => None,
        };
        let (Some(tapped), Some(attacking)) = (is("tapped"), is("attacking")) else {
            return found;
        };
        let how = match (tapped, attacking) {
            (false, false) => "",
            (true, false) => "tapped",
            (true, true) => "tapped and attacking",
            (false, true) => "attacking",
        };
        let one = json!(1);
        let count = body.get("count").unwrap_or(&one);
        let maker = body.get("who").cloned().unwrap_or_else(you);
        for on in self.doing(&maker, "create", place) {
            let mut after = Vec::new();
            if *count == one {
                for article in ["a", "an"] {
                    // "Create a token that's a copy of it and that's tapped and attacking".
                    let words = format!("{article} {how} token that's a copy of");
                    after.extend(self.lit(&on, &words).map(|on| (on, false)));
                    if !how.is_empty() {
                        let words = format!("{article} token that's a copy of");
                        after.extend(self.lit(&on, &words).map(|on| (on, true)));
                    }
                }
            } else {
                for on in self.number(count, &on) {
                    let words = format!("{how} tokens that are copies of");
                    after.extend(self.lit(&on, &words).map(|on| (on, false)));
                }
            }
            for (on, owes) in after {
                for on in self.copied(&copy["of"], &on) {
                    // "Create a token that's a copy of it. The token enters tapped and attacking".
                    if owes {
                        let ends = self.excepted(list(copy, "except"), &on).into_iter();
                        let words = format!(". the token enters {how}");
                        found.extend(ends.filter_map(|on| self.lit(&on, &words)));
                    }
                    let on = if owes {
                        self.lit(&on, &format!("and that's {how}"))
                    } else {
                        Some(on)
                    };
                    if let Some(on) = on {
                        found.extend(self.excepted(list(copy, "except"), &on));
                    }
                }
            }
        }
        found
    }

    /// The places after what is copied.
    fn copied(&self, of: &Value, place: &Place) -> Vec<Place> {
        let mut found = Self::places(self.object(of, place));
        // "The exiled card" is the one this permanent exiled, or the one its cost did.
        let kept = json!({ "Each": [{ "ExiledWith": "This" }, { "In": "Exile" }] });
        let imprinted = of
            .get("Remembered")
            .is_some_and(|slot| slot["on"] == "This");
        if *of == kept || imprinted {
            found.extend(self.lit(place, "the exiled card"));
        }
        // What it was before it left: "that creature".
        if let Some(gone) = of.get("Departed")
            && let Some(index) = place.find(gone, true)
        {
            found.extend(Self::places(self.again(index, place)));
        }
        if *plain(of) == "Paid" {
            let cost = self.words.split(|word| word == ":").next();
            let cost = cost.filter(|cost| cost.len() < self.words.len());
            let costs = |verb: &str| cost.is_some_and(|cost| cost.iter().any(|word| word == verb));
            for (verb, noun) in [
                ("exile", "the exiled card"),
                ("sacrifice", "the sacrificed creature"),
                ("sacrifice", "the sacrificed artifact"),
                ("discard", "the discarded card"),
            ] {
                if costs(verb) {
                    found.extend(self.lit(place, noun));
                }
            }
        }
        found
    }

    /// The places after the exceptions of a copy, the place itself when it has none.
    pub(super) fn excepted(&self, except: &[Value], place: &Place) -> Vec<Place> {
        if except.is_empty() {
            return vec![place.clone()];
        }
        let mut found = Vec::new();
        for words in [", except", "except"] {
            if let Some(on) = self.lit(place, words) {
                found.extend(self.exceptions(except, &on));
            }
        }
        found
    }
}
