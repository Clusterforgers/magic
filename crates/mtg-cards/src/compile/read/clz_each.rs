//! clz: what is done for each of several, told of them as one subject: "each creature you control deals 1 damage to that
//! creature", "for each land destroyed this way, ...", "each player who controls an artifact ...".

use serde_json::{Value, json};

use super::clx_groups::owner_in;
use super::clx_names::{many, plain, someone};
use super::clx_steps::list;
use super::clx_text::{Doer, Place, Said};
use super::clx_toward::Script;

impl Script<'_> {
    /// "Each of those creatures deals damage equal to its power to ~": one step of damage by each of several.
    pub(super) fn each_deals(
        &self,
        over: &Value,
        name: &Value,
        effects: &[Value],
        place: &Place,
    ) -> Vec<Place> {
        let mut found = Vec::new();
        let [step] = effects else {
            return found;
        };
        let body = &step["DealDamage"];
        if Self::fields(body, &["source", "to", "amount"]).is_none()
            || body["source"] != *name
            || body["to"] == *name
            || body["amount"] == "Divided"
        {
            return found;
        }
        let one = |nouns: Vec<String>| Said {
            now: vec![name.clone()],
            was: Vec::new(),
            nouns,
            many: false,
            player: false,
        };
        let mut starts = Vec::new();
        let sel = list(over, "Each");
        if let Some(index) = place.find(plain(over), false) {
            let said = &place.said[index];
            if said.many && !said.player {
                let mut heads = vec!["each of them".to_owned()];
                for noun in said.nouns.iter().filter(|noun| !noun.contains(' ')) {
                    heads.push(format!("each of those {}", many(noun)));
                }
                for head in heads {
                    starts.extend(
                        self.lit(place, &head)
                            .map(|on| on.saying(one(said.nouns.clone()))),
                    );
                }
            }
        } else if !sel.is_empty()
            && let Some(on) = self.lit(place, "each")
        {
            for (on, nouns) in self.group(sel, false, &on) {
                let on = on.owned(name, owner_in(sel));
                // What it is dealt to is another by the data, so "that creature" is not the one that deals it.
                starts.push(on.clone().saying(one(Vec::new())));
                starts.push(on.saying(one(nouns)));
            }
        }
        for on in starts {
            if let Some(mut on) = self.lit(&on, "deals") {
                on.doer = None;
                found.extend(
                    self.so_much_to(body, name, &on)
                        .into_iter()
                        .map(|on| Self::after_each(effects, on, place)),
                );
            }
        }
        found
    }

    /// The places after "for each ... ," of several a step before did something to: "of those tokens", "land destroyed
    /// this way".
    pub(super) fn for_each_done(&self, index: usize, place: &Place) -> Vec<Place> {
        let mut found = Vec::new();
        for noun in &place.said[index].nouns {
            let words = match noun.split_once(' ') {
                Some((done, noun)) if place.alone(index, done) => {
                    format!("{noun} {done} this way ,")
                }
                Some(_) => continue,
                None if !place.said[index].many => continue,
                None => format!("of those {} ,", many(noun)),
            };
            found.extend(self.lit(place, &words));
        }
        found
    }

    /// "Each player who controls an artifact or enchantment creates ...": the steps under a condition on what they
    /// control, for each player.
    pub(super) fn each_who_controls(
        &self,
        over: &Value,
        name: &Value,
        effects: &[Value],
        place: &Place,
    ) -> Vec<Place> {
        let mut found = Vec::new();
        let (head, noun) = match over.as_str() {
            Some("EachPlayer") => ("each player who controls", "player"),
            Some("Opponents") => ("each opponent who controls", "opponent"),
            _ => return found,
        };
        let [step] = effects else {
            return found;
        };
        let body = &step["If"];
        if Self::fields(body, &["condition", "then"]).is_none() {
            return found;
        }
        let asked = &body["condition"]["Compare"];
        let sel = list(&asked["left"], "Count");
        let theirs = json!({ "ControlledBy": name });
        let rest: Vec<Value> = sel
            .iter()
            .filter(|item| **item != theirs)
            .cloned()
            .collect();
        if rest.len() + 1 != sel.len() || rest.is_empty() || asked["op"] != "Ge" {
            return found;
        }
        let Some(on) = self.lit(place, head) else {
            return found;
        };
        let told: Vec<Place> = if asked["right"] == json!(1) {
            Self::firsts(self.one_of(&rest, false, &on))
        } else if asked["right"].is_u64() {
            self.number(&asked["right"], &on)
                .iter()
                .filter_map(|on| self.lit(on, "or more"))
                .flat_map(|on| self.group(&rest, true, &on))
                .map(|(on, _)| on)
                .collect()
        } else {
            Vec::new()
        };
        for on in told {
            let mut on = on.saying(someone(name, noun, false));
            on.doer = Some(Doer {
                who: name.clone(),
                bare: false,
            });
            let then = list(body, "then");
            found.extend(
                self.inside(then, &on)
                    .into_iter()
                    .map(|on| Self::after_each(effects, on, place)),
            );
        }
        found
    }

    /// Only the places.
    fn firsts(found: Vec<(Place, Vec<String>)>) -> Vec<Place> {
        found.into_iter().map(|(on, _)| on).collect()
    }

    /// The condition after the steps it is asked before ("return it if its mana value is 2 or less"): what the steps moved
    /// is still what it was when the condition is asked, a target the steps are the first to name among it.
    pub(super) fn asked_after(
        &self,
        condition: &Value,
        before: &Place,
        after: &Place,
    ) -> Vec<Place> {
        let Some(on) = self.lit(after, "if") else {
            return Vec::new();
        };
        let mut old = on.clone();
        for said in &mut old.said {
            let still: Vec<Value> = said
                .was
                .iter()
                .filter(|name| {
                    before.find(name, false).is_some() || before.find(name, true).is_none()
                })
                .filter(|name| !said.now.contains(name))
                .cloned()
                .collect();
            said.now.extend(still);
        }
        old.zones.clone_from(&before.zones);
        self.condition(condition, &old)
            .into_iter()
            .map(|end| Place {
                at: end.at,
                ..on.clone()
            })
            .collect()
    }
}
