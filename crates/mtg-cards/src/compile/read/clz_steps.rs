//! clz: steps with a shape of their own: cards revealed or exiled "until you reveal a land card", and targets chosen
//! "for each opponent".

use serde_json::{Value, json};

use super::clx_names::{plain, someone, you};
use super::clx_steps::{list, who};
use super::clx_text::{LEFT, Place, Said};
use super::clx_toward::Script;

/// The name of the player whose turn it is in "for each opponent".
const SEAT: &str = "?seat";

/// The names of what an `until` step finds and of all it turned up.
struct Turned {
    /// The names of the cards sought.
    found: Vec<Value>,
    /// The name of all cards turned up.
    all: Value,
    /// "reveal" or "exile".
    verb: &'static str,
    /// The steps the words are for.
    steps: usize,
}

/// What a run of steps turns up from the library, one card after another.
fn turned(effects: &[Value]) -> Option<(&Value, Turned)> {
    let bound = |name: &Value| json!({ "Bound": name });
    if let Some(body) = effects.first()?.get("ExileUntil") {
        let names = Turned {
            found: vec![bound(body.get("as")?)],
            all: bound(body.get("exiled_as")?),
            verb: "exile",
            steps: 1,
        };
        return Some((body, names));
    }
    let body = effects.first()?.get("RevealUntil")?;
    let mut names = Turned {
        found: vec![bound(body.get("as")?)],
        all: bound(body.get("revealed_as")?),
        verb: "reveal",
        steps: 1,
    };
    // Both exiled right after: they were exiled as they were turned up.
    if let [_, first, second, ..] = effects
        && first["Exile"]["what"] == names.found[0]
        && second["Exile"]["what"] == names.all
        && Script::fields(&first["Exile"], &["what", "as"]).is_some()
        && Script::fields(&second["Exile"], &["what"]).is_some()
    {
        names.found.extend(first["Exile"].get("as").map(bound));
        names.verb = "exile";
        names.steps = 3;
    }
    Some((body, names))
}

impl Script<'_> {
    /// "All cards revealed this way", "all other cards revealed this way", "the rest of the revealed cards".
    pub(super) fn all_revealed(&self, name: &Value, place: &Place) -> Vec<(Place, bool)> {
        let left = place.others(plain(name)) || place.all_but(name).is_some();
        let cards = plain(place.still(name).or(place.all_but(name)).unwrap_or(name));
        let Some(index) = place.find(cards, false) else {
            return Vec::new();
        };
        let nouns = &place.said[index].nouns;
        if !nouns.iter().any(|noun| noun == "revealed card") || !place.said[index].many {
            return Vec::new();
        }
        let words: &[&str] = if left {
            &[
                "all other cards revealed this way",
                "the rest of the revealed cards",
            ]
        } else {
            &["all cards revealed this way", "the cards revealed this way"]
        };
        words
            .iter()
            .filter_map(|words| self.lit(place, words))
            .map(|on| (on.again(index), true))
            .collect()
    }

    /// "Shuffles the rest into their library" of cards that go under the library as it is shuffled.
    pub(super) fn shuffled_in(&self, effects: &[Value], place: &Place) -> Vec<(usize, Place)> {
        let mut found = Vec::new();
        let [first, second, ..] = effects else {
            return found;
        };
        let (Some(moved), Some(shuffle)) = (first.get("Move"), second.get("Shuffle")) else {
            return found;
        };
        let under = moved["to"]["Library"]["place"] == "Bottom";
        let known = Self::fields(moved, &["what", "to"]).is_some()
            && Self::fields(shuffle, &["who"]).is_some();
        let what = &moved["what"];
        let owner = who(shuffle, "who");
        let cards = plain(place.still(what).unwrap_or(what));
        let theirs = place
            .owners
            .iter()
            .any(|(name, of)| name == cards && *of == owner);
        if !under || !known || !theirs {
            return found;
        }
        for on in self.doing(&owner, "shuffle", place) {
            for (on, _) in self.object(what, &on) {
                let Some(on) = self.lit(&on, "into") else {
                    continue;
                };
                for on in self.owner(&owner, &on) {
                    if let Some(on) = self.lit(&on, "library") {
                        found.push((2, Self::told(&effects[..2], on)));
                    }
                }
            }
        }
        found
    }

    /// "Reveal cards from the top of your library until you reveal a creature card", "... until four land cards are
    /// revealed", and the same with "exile".
    pub(super) fn until(&self, effects: &[Value], place: &Place) -> Vec<(usize, Place)> {
        let mut found = Vec::new();
        let Some((body, names)) = turned(effects) else {
            return found;
        };
        let known = ["who", "filter", "as", "revealed_as", "exiled_as", "count"];
        if Self::fields(body, &known).is_none() {
            return found;
        }
        let owner = who(body, "who");
        let several = body.get("count").is_some();
        let mut filter = list(body, "filter").to_vec();
        // Whose library it is says whose cards.
        filter.retain(|item| *item != json!({ "OwnedBy": owner }));
        filter.push(json!({ "In": "Pile" }));
        let done = if names.verb == "exile" {
            "exiled"
        } else {
            "revealed"
        };
        for on in self.doing(&owner, names.verb, place) {
            let Some(on) = self.lit(&on, "cards from the top of") else {
                continue;
            };
            for on in self.owner(&owner, &on) {
                let Some(on) = self.lit(&on, "library until") else {
                    continue;
                };
                let mut starts: Vec<(Place, bool)> = Vec::new();
                let doers: &[&str] = if owner == you() { &["you"] } else { &["they"] };
                for doer in doers {
                    starts.extend(
                        self.lit(&on, &format!("{doer} {}", names.verb))
                            .map(|on| (on, false)),
                    );
                }
                starts.push((on, true));
                for (on, passive) in starts {
                    let heads = match body.get("count") {
                        None => self.one_of(&filter, false, &on),
                        Some(count) => self
                            .number(count, &on)
                            .iter()
                            .flat_map(|on| self.group(&filter, true, on))
                            .collect(),
                    };
                    for (on, mut nouns) in heads {
                        let on = if passive {
                            let verb = if several { "are" } else { "is" };
                            self.lit(&on, &format!("{verb} {done}"))
                        } else {
                            Some(on)
                        };
                        let Some(on) = on else { continue };
                        let own: Vec<String> =
                            nouns.iter().map(|noun| format!("{done} {noun}")).collect();
                        nouns.extend(own);
                        let mut pile = vec!["rest".into(), "card".into(), format!("{done} card")];
                        pile.extend(
                            names
                                .found
                                .iter()
                                .filter_map(|name| name["Bound"].as_str())
                                .map(|name| format!("{LEFT} {name}")),
                        );
                        let mut on = on.owned(&names.all, Some(&owner)).saying(Said {
                            now: vec![names.all.clone()],
                            was: Vec::new(),
                            nouns: pile,
                            many: true,
                            player: false,
                        });
                        for name in &names.found {
                            on = on.owned(name, Some(&owner));
                        }
                        if names.verb == "exile" {
                            for name in names.found.iter().chain([&names.all]) {
                                on.zones.push((name.clone(), "Exile".to_owned()));
                            }
                        }
                        let mut on = on.saying(Said {
                            now: names.found.clone(),
                            was: Vec::new(),
                            nouns,
                            many: several,
                            player: false,
                        });
                        on.did.push("done".to_owned());
                        on.did.extend(
                            names
                                .found
                                .iter()
                                .filter_map(|name| name["Bound"].as_str().map(str::to_owned)),
                        );
                        found.push((names.steps, on));
                    }
                }
            }
        }
        found
    }

    /// "For each opponent, destroy up to one target creature that player controls", or the targets chosen first: "for
    /// each player, choose target creature that player controls. Those creatures ...".
    pub(super) fn seated(&self, effects: &[Value], place: &Place) -> Vec<(usize, Place)> {
        let mut found = Vec::new();
        let Some(step) = effects.first() else {
            return found;
        };
        for (index, spec) in self.targets.iter().enumerate() {
            let name = json!({ "Target": index });
            let per = &spec["what"]["PerPlayer"];
            if Self::fields(per, &["players", "what"]).is_none()
                || place.find(&name, true).is_some()
            {
                continue;
            }
            let (words, noun) = match per["players"].as_str() {
                Some("Opponents") => ("for each opponent ,", "opponent"),
                Some("EachPlayer") => ("for each player ,", "player"),
                _ => continue,
            };
            let Some(on) = self.lit(place, words) else {
                continue;
            };
            let sel = list(per, "what");
            let seat = json!({ "Bound": SEAT });
            let whose = if sel.iter().any(|item| item.get("In").is_some()) {
                "OwnedBy"
            } else {
                "ControlledBy"
            };
            let mut sel = sel.to_vec();
            sel.push(json!({ whose: seat }));
            let mut targets = self.targets.to_vec();
            targets[index]["what"] = json!({ "Object": sel });
            let inner = self.with_targets(&targets);
            let on = on.saying(someone(&seat, noun, false));
            // One of each player: they are several from here on.
            let end = |mut on: Place| -> Option<Place> {
                on.said.retain(|said| !said.is(&seat, true));
                on.owners.retain(|(_, owner)| *owner != seat);
                let at = on.find(&name, true)?;
                on.said[at].many = true;
                Some(on)
            };
            if let Some(on) = self.lit(&on, "choose") {
                for (on, _) in inner.target(index as u64, &on) {
                    let Some(mut on) = end(on) else { continue };
                    if let Some(said) = on.find(&name, true).map(|at| &mut on.said[at]) {
                        let chosen: Vec<String> = said
                            .nouns
                            .iter()
                            .map(|noun| format!("chosen {noun}"))
                            .collect();
                        said.nouns.extend(chosen);
                    }
                    for joint in [".", ", then"] {
                        if let Some(mut on) = self.lit(&on, joint) {
                            on.doer = None;
                            found.extend(self.run(effects, &on));
                        }
                    }
                }
            }
            for (steps, on) in inner.run(std::slice::from_ref(step), &on) {
                found.extend(end(on).map(|on| (steps, on)));
            }
        }
        found
    }
}
