//! clz: changes of an object the clause named before: "it gains haste", "those tokens gain haste", "the creature you
//! control gets +1/+1 until end of turn". The subject is read as any other mention, and only the changes are asked of
//! the other writers, as those of the card itself or of a group. A change of the object if it is of a kind reads as the
//! change under that condition: "if it's a creature, it can't block this turn".

use serde_json::{Value, json};

use super::clx_names::plain;
use super::clx_steps::list;
use super::clx_text::Place;
use super::clx_toward::{Script, Whole};

/// The words that end a change for a turn.
const TURN: [&str; 2] = ["until end of turn", "this turn"];

impl Script<'_> {
    /// Whether the sentence around a place says how long something lasts: a change for good in it would be read as
    /// lasting as long.
    fn sentence_has_a_time(&self, place: &Place) -> bool {
        let ends = |word: &String| [".", "\"", "•", "~~"].contains(&word.as_str());
        let at = place.at.min(self.words.len());
        let from = self.words[..at]
            .iter()
            .rposition(ends)
            .map_or(0, |last| last + 1);
        let to = self.words[at..]
            .iter()
            .position(ends)
            .map_or(self.words.len(), |next| at + next);
        let said = self.words[from..to].join(" ");
        said.contains("until ") || said.contains("this turn")
    }

    /// The places after a step that changes an object said before, or for the first time as a target.
    pub(super) fn named_changes(&self, body: &Value, place: &Place) -> Vec<Place> {
        let mut found = Vec::new();
        if Self::fields(body, &["affected", "mods", "duration"]).is_none() {
            return found;
        }
        let what = plain(&body["affected"]);
        let named = what.get("Bound").is_some() || what.get("Target").is_some();
        let group = !list(what, "Each").is_empty();
        if !(named || group || what == "Triggering") {
            return found;
        }
        let duration = body["duration"].as_str();
        let (asked, ends): (&str, &[&str]) = match duration {
            // "It gains haste" for good has no word of time.
            Some("UntilEndOfTurn" | "Forever") => ("UntilEndOfTurn", &TURN),
            Some("UntilYourNextTurn") => ("UntilYourNextTurn", &["until your next turn"]),
            _ => return found,
        };
        let forever = duration == Some("Forever");
        if forever && self.sentence_has_a_time(place) {
            return found;
        }
        // (the place the changes begin, whether their time is said before them)
        let mut starts = vec![(place.clone(), false)];
        if !forever {
            for end in ends {
                starts.extend(self.lit(place, &format!("{end} ,")).map(|on| (on, true)));
                if self.opened_by(end, place) {
                    starts.push((place.clone(), true));
                }
            }
        }
        for (start, timed) in starts {
            for (on, many) in self.whom(what, &start) {
                if on.at == start.at {
                    continue;
                }
                let mut body = body.clone();
                body["duration"] = json!(asked);
                body["affected"] = if many {
                    json!({ "Each": [{ "Type": "Creature" }, { "ControlledBy": "You" }] })
                } else {
                    json!("This")
                };
                let mut heads = vec![on.clone()];
                heads.extend(self.lit(&on, "also"));
                if many {
                    heads.extend(self.lit(&on, "each"));
                }
                for end in ends {
                    let tail: Vec<String> = end.split(' ').map(str::to_owned).collect();
                    for head in &heads {
                        let ways = self.changes(&body, &tail, place, Some(head), |changed| {
                            let steps = [json!({ "Continuous": changed })];
                            [Whole::Said, Whole::All]
                                .into_iter()
                                .filter_map(|whole| self.stood(&steps, place, whole))
                                .collect::<Vec<_>>()
                        });
                        for on in ways {
                            if timed || forever {
                                let more = self.words.get(on.at).map(String::as_str);
                                if matches!(more, None | Some("." | "," | "and" | "\"")) {
                                    found.push(on);
                                }
                            } else {
                                found.extend(self.lit(&on, end));
                            }
                        }
                    }
                }
            }
        }
        Self::few(&mut found);
        found
    }

    /// The places after a static ability whose subject no other writer words: "creatures you control but don't own get
    /// +2/+2", "each other creature you control without a +1/+1 counter on it has outlast".
    pub(super) fn static_named(&self, body: &Value, place: &Place) -> Vec<Place> {
        let mut found = Vec::new();
        if Self::fields(body, &["affected", "mods"]).is_none() || list(body, "mods").is_empty() {
            return found;
        }
        let what = &body["affected"];
        let sel = list(what, "Each");
        // (the place after the subject, whether it is several)
        let stack = json!({ "In": "Stack" });
        let starts = if sel.contains(&stack) {
            let mut spells: Vec<Value> = sel
                .iter()
                .filter(|item| **item != stack && **item != json!({ "WasCast": {} }))
                .cloned()
                .collect();
            spells.push(json!("Spell"));
            let mut found: Vec<(Place, bool)> = Vec::new();
            for on in self.spells_of(&spells, true, place) {
                found.push((on, true));
            }
            if let Some(each) = self.lit(place, "each") {
                for on in self.spells_of(&spells, false, &each) {
                    found.push((on, false));
                }
            }
            found
        } else if sel.is_empty() {
            self.object(what, place)
        } else {
            self.whom(what, place)
        };
        for (on, many) in starts {
            if on.at == place.at {
                continue;
            }
            let mut body = body.clone();
            body["affected"] = if many {
                json!({ "Each": [{ "Type": "Creature" }, { "ControlledBy": "You" }] })
            } else {
                json!("Attached")
            };
            found.extend(self.changes(&body, &[], place, Some(&on), Self::static_stoods));
        }
        Self::few(&mut found);
        found
    }

    /// "If it's a creature, it can't block this turn", "if it's an artifact creature, put a +1/+1 counter on it" of a step
    /// that asks the same of what it is done to.
    pub(super) fn changed_if(&self, kind: &str, body: &Value, place: &Place) -> Vec<Place> {
        let key = match kind {
            "Continuous" => "affected",
            "PutCounters" => "on",
            _ => "what",
        };
        let sel = list(&body[key], "Each");
        let Some(at) = sel.iter().position(|item| item.get("Is").is_some()) else {
            return Vec::new();
        };
        let mut asked = sel.to_vec();
        let of = asked.remove(at)["Is"].take();
        let one = place
            .find(plain(&of), false)
            .is_some_and(|index| !place.said[index].many);
        let lies = asked.iter().any(|item| item.get("In").is_some());
        if asked.is_empty()
            || lies
            || !one
            || self.words.get(place.at).is_none_or(|word| word != "if")
        {
            return Vec::new();
        }
        let mut change = body.clone();
        change[key] = of.clone();
        self.if_step(
            &json!({
                "condition": { "Matches": { "subject": of, "selector": asked } },
                "then": [{ kind: change }],
            }),
            place,
        )
    }

    /// "If it's an artifact creature" of a target that is a creature in any case.
    pub(super) fn of_its_kind(body: &Value, place: &Place) -> Option<Value> {
        let count = Self::fields(
            body["condition"].get("CountOf")?,
            &["subject", "selector", "op", "right"],
        )?;
        let of = count.get("subject")?;
        let index = place.find(plain(of), false)?;
        let known = &place.said[index];
        let creature = json!({ "Type": "Creature" });
        let mut sel = count.get("selector")?.as_array()?.clone();
        let one = count.get("op")? == "Ge" && *count.get("right")? == json!(1) && !known.many;
        let is_one = known.nouns.iter().any(|noun| noun == "creature");
        if !one || !is_one || of.get("Target").is_none() || sel.contains(&creature) {
            return None;
        }
        sel.push(creature);
        let mut body = body.clone();
        body["condition"] = json!({ "Matches": { "subject": of, "selector": sel } });
        Some(body)
    }
}
