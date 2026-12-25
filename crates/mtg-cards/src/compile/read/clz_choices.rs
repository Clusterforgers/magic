//! clz: choices made as an effect resolves: "each player chooses five lands they control, then sacrifices the rest",
//! "you may cast a spell from among them", "the creature with the least power", and the qualities such choices ask for
//! ("that shares a creature type with it", "with a kicker ability").

use serde_json::{Value, json};

use super::clx_groups::stat_word;
use super::clx_names::{plain, someone};
use super::clx_steps::{list, who};
use super::clx_text::{Place, Said};
use super::clx_toward::Script;

/// The name of each player of "each player chooses", whom "they control" means.
const CHOOSER: &str = "?chooser";

impl Script<'_> {
    /// Qualities asked of a card by what it shares or by its keyword's kind.
    pub(super) fn shared(&self, item: &Value, many: bool, place: &Place) -> Option<Vec<Place>> {
        let not = item
            .get("Not")
            .filter(|not| not.get("SharesSubtype").is_some());
        if let Some(with) = not.unwrap_or(item).get("SharesSubtype") {
            let verb = match (not.is_some(), many) {
                (false, false) => "that shares",
                (false, true) => "that share",
                (true, false) => "that doesn't share",
                (true, true) => "that don't share",
            };
            let on = self.lit(place, &format!("{verb} a creature type with"))?;
            return Some(match with.get("Each").and_then(Value::as_array) {
                Some(group) => self
                    .one_of(group, false, &on)
                    .into_iter()
                    .map(|(on, _)| on)
                    .collect(),
                None => Self::places(self.object(with, &on)),
            });
        }
        if many {
            return None;
        }
        // "With a kicker ability" is multikicker too (CR 702.33c).
        let kinds = [
            json!({ "HasKeywordNamed": "Kicker" }),
            json!({ "HasKeywordNamed": "Multikicker" }),
        ];
        let any = list(item, "AnyOf");
        (any.len() == 2 && kinds.iter().all(|kind| any.contains(kind))).then(|| {
            self.lit(place, "with a kicker ability")
                .into_iter()
                .collect()
        })
    }

    /// "The creature with the least power", which the clause has a sentence more about.
    pub(super) fn the_extreme(&self, sel: &[Value], place: &Place) -> Vec<(Place, Vec<String>)> {
        let mut found = Vec::new();
        let Some((at, most, word)) = extreme(sel) else {
            return found;
        };
        let mut rest = sel.to_vec();
        rest.remove(at);
        // Among those tied one that can be destroyed is destroyed: the rulings, not the words, say so.
        let destroys = place
            .at
            .checked_sub(1)
            .is_some_and(|before| self.words[before] == "destroy");
        if destroys {
            rest.retain(|item| *item != json!({ "Not": { "HasKeyword": "Indestructible" } }));
        }
        let Some(stat) = most.get("stat").and_then(stat_word) else {
            return found;
        };
        if most.get("group") != Some(&Value::Array(rest.clone())) {
            return found;
        }
        if let Some(on) = self.lit(place, "the") {
            for (on, nouns) in self.group(&rest, false, &on) {
                if let Some(on) = self.lit(&on, &format!("with the {word} {stat}")) {
                    let tie = format!(
                        "if two or more creatures are tied for {word} {stat} , you choose one of them"
                    );
                    if self.words[on.at..].join(" ").contains(&tie) {
                        found.push((on, nouns));
                    }
                }
            }
        }
        found
    }

    /// The sentence that says who chooses among those tied.
    pub(super) fn tied(&self, before: &Place, after: Vec<(usize, Place)>) -> Vec<(usize, Place)> {
        let tie = before.owed.iter().find_map(|owed| {
            let (_, most, word) = extreme(list(&owed.from, "Each"))?;
            let stat = stat_word(most.get("stat")?)?;
            Some(format!(
                ". if two or more creatures are tied for {word} {stat} , you choose one of them"
            ))
        });
        let Some(tie) = tie else {
            return after;
        };
        after
            .into_iter()
            .map(|(steps, on)| match self.lit(&on, &tie) {
                Some(mut on) => {
                    on.closed = true;
                    (steps, on)
                }
                None => (steps, on),
            })
            .collect()
    }

    /// "Each player chooses a creature they control, then sacrifices the rest", "... Destroy the rest".
    pub(super) fn keeps(&self, effects: &[Value], place: &Place) -> Vec<(usize, Place)> {
        let mut found = Vec::new();
        let Some(choose) = effects.first().and_then(|step| step.get("Choose")) else {
            return found;
        };
        if Self::fields(choose, &["who", "from", "count", "as"]).is_none() {
            return found;
        }
        let by = who(choose, "who");
        let words = match by.as_str() {
            Some("EachPlayer") => "each player chooses",
            Some("Opponents") => "each opponent chooses",
            _ => return found,
        };
        let sel = list(&choose["from"], "Each");
        let theirs = json!({ "ControlledBy": "Chooser" });
        if !sel.contains(&theirs) || !place.owed.is_empty() {
            return found;
        }
        let kept = json!({ "Bound": choose["as"] });
        let mut group: Vec<Value> = sel
            .iter()
            .filter(|item| **item != theirs)
            .cloned()
            .collect();
        // The rest: the same group without those kept.
        let mut rest = group.clone();
        rest.push(json!({ "Not": { "Is": kept } }));
        let shown = effects.get(1) == Some(&json!({ "Reveal": { "what": kept } }));
        let at = if shown { 2 } else { 1 };
        let mut ends: &[&str] = &[];
        if let Some(step) = effects.get(at) {
            let all = json!({ "Count": rest });
            if *step == json!({ "Sacrifice": { "who": by, "filter": rest, "count": all } }) {
                ends = &[", then sacrifices the rest", "and sacrifices the rest"];
            } else if by == "EachPlayer"
                && *step == json!({ "Destroy": { "what": { "Each": rest } } })
            {
                ends = &[". destroy the rest"];
            }
        }
        let seat = json!({ "Bound": CHOOSER });
        group.push(json!({ "ControlledBy": seat }));
        let Some(on) = self.lit(place, words) else {
            return found;
        };
        let on = on.saying(someone(&seat, "player", false));
        let count = choose.get("count");
        for (on, many) in self.how_many(count, &on) {
            let heads = if many {
                self.group(&group, true, &on)
            } else {
                self.one_of(&group, count.is_some(), &on)
            };
            for (mut on, _) in heads {
                on.said.retain(|said| !said.is(&seat, true));
                on.owners.retain(|(_, owner)| *owner != seat);
                on.doer = None;
                for end in ends {
                    if let Some(mut on) = self.lit(&on, end) {
                        on.did.clear();
                        found.push((at + 1, on));
                    }
                }
            }
        }
        found
    }

    /// "A spell from among them" of a card chosen for the cast alone.
    pub(super) fn cast_owed(
        &self,
        name: &Value,
        spells: &[Value],
        place: &Place,
    ) -> Vec<(Place, Value)> {
        let mut found = Vec::new();
        let Some(at) = place
            .owed
            .iter()
            .position(|owed| *name == json!({ "Bound": owed.name }))
        else {
            return found;
        };
        let owed = &place.owed[at];
        if owed.random || owed.rest.is_some() || owed.count != json!({ "min": 0, "max": 1 }) {
            return found;
        }
        let sel = list(&owed.from, "Each");
        let Some(of) = sel.iter().find_map(|item| item.get("Is")).map(plain) else {
            return found;
        };
        let lies = sel
            .iter()
            .filter_map(|item| item.get("In").and_then(Value::as_str))
            .all(|zone| place.lies(sel, zone));
        if !place
            .find(of, false)
            .is_some_and(|index| lies && place.said[index].many)
        {
            return found;
        }
        let mut spell = spells.to_vec();
        spell.extend(
            sel.iter()
                .filter(|item| {
                    item.get("Is").is_none()
                        && item.get("In").is_none()
                        && **item != json!({ "Not": { "Type": "Land" } })
                })
                .cloned(),
        );
        if spell.iter().any(|item| item.get("OwnedBy").is_some()) {
            return found;
        }
        spell.push(json!("Spell"));
        let mut start = place.clone();
        start.owed.remove(at);
        for (on, _) in self.one_of(&spell, false, &start) {
            let Some(on) = self.lit(&on, "from among") else {
                continue;
            };
            for (mut on, _) in self.object(of, &on) {
                on.leave(of, name["Bound"].as_str().unwrap_or_default());
                let said = Said {
                    now: vec![name.clone()],
                    was: Vec::new(),
                    nouns: vec!["spell".to_owned(), "card".to_owned()],
                    many: false,
                    player: false,
                };
                found.push((on.saying(said), name.clone()));
            }
        }
        found
    }
}

/// The item that asks for the least or the most of a group, where it stands, what it asks and its word.
fn extreme(sel: &[Value]) -> Option<(usize, &Value, &'static str)> {
    sel.iter().enumerate().find_map(|(at, item)| {
        [("LeastAmong", "least"), ("GreatestAmong", "greatest")]
            .iter()
            .find_map(|(key, word)| Some((at, item.get(key)?, *word)))
    })
}
