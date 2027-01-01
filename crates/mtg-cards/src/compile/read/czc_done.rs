//! czc: what a step did, asked by what it did it to: "if a creature card is discarded this way", "when you exile a
//! nonland card this way", "if you put a Cave onto the battlefield this way". The verb is the one of the step that named
//! the object, "you" is said only of what is yours, and the words fit one such step of the clause and no other.

use serde_json::{Value, json};

use super::clx_names::{plain, you};
use super::clx_steps::{entry, known_owner};
use super::clx_text::{LEFT, Place, Said};
use super::clx_toward::Script;

/// The name, among the amounts bound, for where a step moved what it named: no name of the data has a blank at its end.
const WENT: &str = "?went ";

/// A verb of "this way": of the thing done, of one who does it, and what follows the object.
struct Verb {
    /// "Discarded".
    done: &'static str,
    /// "Discard", of "you".
    bare: &'static str,
    /// "Discards", of another.
    third: &'static str,
    /// "Discarded", of what lies behind.
    past: &'static str,
    /// Words after the object: "onto the battlefield".
    tail: &'static [&'static str],
}

/// The verbs of the steps that name what they took.
const VERBS: [Verb; 5] = [
    verb("discarded", "discard", "discards"),
    verb("milled", "mill", "mills"),
    verb("exiled", "exile", "exiles"),
    verb("revealed", "reveal", "reveals"),
    verb("sacrificed", "sacrifice", "sacrifices"),
];

/// A verb whose object ends the words.
const fn verb(done: &'static str, bare: &'static str, third: &'static str) -> Verb {
    Verb {
        done,
        bare,
        third,
        past: done,
        tail: &[""],
    }
}

/// The verb of a move to a zone.
fn put(zone: &str) -> Option<Verb> {
    let tail: &[&str] = match zone {
        "Battlefield" => &["onto the battlefield"],
        "Hand" => &["into your hand"],
        _ => return None,
    };
    Some(Verb {
        done: "put",
        bare: "put",
        third: "puts",
        past: "put",
        tail,
    })
}

/// How many are asked for: at least so many or none, and whether it may be said of the one object there is.
fn asked(op: &str, right: i64, many: bool) -> Option<(&'static str, i64)> {
    match (op, right) {
        ("Ge", 1..) => Some(("Ge", right)),
        ("Gt", 0..) => Some(("Ge", right + 1)),
        ("Eq", 1) if !many => Some(("Ge", 1)),
        ("Eq" | "Le", 0) | ("Lt", 1) => Some(("Eq", 0)),
        _ => None,
    }
}

/// The object a condition asks about, the qualities, and how many are asked for.
fn question<'v>(
    condition: &'v Value,
    place: &Place,
) -> Option<(usize, Vec<Value>, &'static str, i64)> {
    let (subject, sel, op, right): (&'v Value, &'v Value, &str, i64) = match entry(condition)? {
        ("Matches", body) if body.as_object()?.len() == 2 => {
            (body.get("subject")?, body.get("selector")?, "Ge", 1)
        }
        ("CountOf", body) if body.as_object()?.len() == 4 => (
            body.get("subject")?,
            body.get("selector")?,
            body.get("op")?.as_str()?,
            body.get("right")?.as_i64()?,
        ),
        _ => return None,
    };
    subject.get("Bound")?;
    let index = place.find(plain(subject), true)?;
    let (op, number) = asked(op, right, place.said[index].many)?;
    Some((index, sel.as_array()?.clone(), op, number))
}

/// Whether no other thing the clause named was done the same to; what a card was found among is the same step's.
fn alone(place: &Place, index: usize, done: &str) -> bool {
    let is = |said: &Said| {
        said.nouns.iter().any(|noun| {
            noun.strip_prefix(done)
                .is_some_and(|rest| rest.starts_with(' '))
        })
    };
    let names: Vec<String> = place.said[index]
        .now
        .iter()
        .chain(&place.said[index].was)
        .filter_map(|name| Some(format!("{LEFT} {}", name.get("Bound")?.as_str()?)))
        .collect();
    is(&place.said[index])
        && place.said.iter().enumerate().all(|(at, said)| {
            at == index || !is(said) || said.nouns.iter().any(|noun| names.contains(noun))
        })
}

/// Notes where a step moved what it names.
pub(super) fn note_move(kind: &str, body: &Value, place: &mut Place) {
    let (Some(name), "Move") = (body.get("as").and_then(Value::as_str), kind) else {
        return;
    };
    let to = &body["to"];
    let zone = to
        .as_str()
        .or_else(|| entry(to).map(|(zone, _)| zone))
        .unwrap_or_default();
    place.lets.push((format!("{WENT}{name}"), json!(zone)));
}

/// Whether the condition asks for what a step put onto the battlefield without asking that it lies there: an arrival can be
/// replaced by another zone (CR 614.6), and then nothing "is put onto the battlefield this way".
fn arrival_unasked(condition: &Value, place: &Place) -> bool {
    let Some((index, sel, ..)) = question(condition, place) else {
        return false;
    };
    let entered = place.said[index].now.iter().any(|name| {
        let name = (name.get("Bound").and_then(Value::as_str)).map(|name| format!("{WENT}{name}"));
        name.is_some_and(|name| place.lets.contains(&(name, json!("Battlefield"))))
    });
    entered && !sel.contains(&json!({ "In": "Battlefield" }))
}

impl Script<'_> {
    /// The places after "a land card is discarded this way", "you put a Cave onto the battlefield this way" for a
    /// condition about what a step took; `now` asks for the words of a trigger, which has no past.
    fn done_ways(&self, condition: &Value, now: bool, place: &Place) -> Vec<Place> {
        let mut found = Vec::new();
        if !self.words[place.at.min(self.words.len())..]
            .windows(2)
            .any(|two| two == ["this", "way"])
        {
            return found;
        }
        let Some((index, mut sel, op, number)) = question(condition, place) else {
            return found;
        };
        let said = &place.said[index];
        let went: Vec<&str> = place
            .lets
            .iter()
            .filter(|(name, _)| name.starts_with(WENT))
            .filter_map(|(_, zone)| zone.as_str())
            .collect();
        let zone = said.now.iter().find_map(|name| {
            let name = format!("{WENT}{}", name.get("Bound")?.as_str()?);
            let (_, zone) = place.lets.iter().find(|(known, _)| *known == name)?;
            let zone = zone.as_str()?;
            (went.iter().filter(|other| **other == zone).count() == 1).then_some(zone)
        });
        // That it lies where the step put it says nothing.
        let there = zone.unwrap_or("Exile");
        sel.retain(|item| *item != json!({ "In": there }));
        let mut verbs: Vec<Verb> = VERBS
            .into_iter()
            .filter(|verb| alone(place, index, verb.done))
            .collect();
        verbs.extend(zone.and_then(put));
        let owner = said
            .now
            .iter()
            .chain(&said.was)
            .find_map(|name| known_owner(place, name));
        for verb in verbs {
            let sets = Self::asked_kinds(&sel, said, &verb, zone);
            for sel in &sets {
                // "A creature card is discarded this way".
                if zone != Some("Hand") {
                    for (on, several) in self.so_many_of(op, number, sel, place) {
                        let be: &[&str] = match (several, now) {
                            (true, true) => &["are"],
                            (true, false) => &["are", "were"],
                            (false, true) => &["is"],
                            (false, false) => &["is", "was"],
                        };
                        for be in be {
                            for tail in verb.tail {
                                let words = format!("{be} {} {tail} this way", verb.done);
                                found.extend(self.lit(&on, &words));
                            }
                            if verb.done == "exiled" {
                                found.extend(
                                    self.lit(&on, &format!("{be} put into exile this way")),
                                );
                            }
                        }
                    }
                }
                // "You discard a creature card this way", "that player discards an artifact card this way".
                let Some(owner) = &owner else {
                    continue;
                };
                for (on, bare) in self.player(owner, place) {
                    let mut said = vec![if bare { verb.bare } else { verb.third }];
                    if !now && !said.contains(&verb.past) {
                        said.push(verb.past);
                    }
                    if *owner != you() && zone.is_some() {
                        continue;
                    }
                    for word in said {
                        let Some(on) = self.lit(&on, word) else {
                            continue;
                        };
                        for (on, _) in self.so_many_of(op, number, sel, &on) {
                            for tail in verb.tail {
                                found.extend(self.lit(&on, &format!("{tail} this way")));
                            }
                        }
                    }
                }
            }
        }
        found
    }

    /// The qualities as the words for them ask: a card where it is one, what it was named by where nothing is asked.
    fn asked_kinds(sel: &[Value], said: &Said, verb: &Verb, zone: Option<&str>) -> Vec<Vec<Value>> {
        let mut card = sel.to_vec();
        card.push(json!({ "In": "Pile" }));
        let lies = verb.done == "sacrificed" || zone == Some("Battlefield");
        let mut sets = vec![if lies { sel.to_vec() } else { card }];
        if sel.is_empty() && !lies && verb.done != "exiled" {
            return sets;
        }
        if sel.is_empty() {
            if lies {
                sets.clear();
            }
            for kind in [
                "Artifact",
                "Creature",
                "Enchantment",
                "Land",
                "Planeswalker",
            ] {
                if said.nouns.contains(&kind.to_lowercase()) {
                    sets.push(vec![json!({ "Type": kind })]);
                }
            }
        }
        sets
    }

    /// A condition about what a step took.
    pub(super) fn done_this_way(&self, condition: &Value, place: &Place) -> Vec<Place> {
        self.done_ways(condition, false, place)
    }

    /// "When you exile a nonland card this way, ...": a trigger of its own for what a step took.
    pub(super) fn when_this_way(
        &self,
        condition: &Value,
        then: &[Value],
        place: &Place,
    ) -> Vec<Place> {
        let Some((step, before)) = then.split_last() else {
            return Vec::new();
        };
        let Some(("Reflexive", body)) = entry(step) else {
            return Vec::new();
        };
        let Some(on) = self.lit(place, "when") else {
            return Vec::new();
        };
        let mut found = Vec::new();
        if arrival_unasked(condition, place) {
            return found;
        }
        let mut asked = self.done_ways(condition, true, &on);
        // "When a creature is put onto the battlefield this way": worded like an "if", but only of what was done.
        asked.extend(self.condition(condition, &on).into_iter().filter(|on| {
            let before = &self.words[..on.at.min(self.words.len())];
            before.last().is_some_and(|word| word == "way")
        }));
        for on in asked {
            let Some(mut on) = self.lit(&on, ",") else {
                continue;
            };
            on.doer = None;
            let silent = before.iter().try_fold(on, |on, step| {
                step.get("Bind").or_else(|| step.get("Let"))?;
                Self::silent(step, &on)
            });
            if let Some(on) = silent {
                found.extend(self.reflexive(body, &on));
            }
        }
        found
    }
}
