//! clz: cards told by what happened to them and where they lie: one of several named before ("either of them"), a card
//! "put into a graveyard this way", every card of a name in three zones ("search target opponent's graveyard, hand, and
//! library for up to four cards with that name and exile them"), and fateseal.

use serde_json::{Value, json};

use super::clx_groups::stat_word;
use super::clx_names::plain;
use super::clx_steps::list;
use super::clx_text::Place;
use super::clx_toward::Script;

/// The words for a union of the graveyard, the hand and the library.
fn three_zones(item: &Value) -> bool {
    let zones: Vec<&str> = list(item, "AnyOf")
        .iter()
        .filter_map(|part| part.get("In").and_then(Value::as_str))
        .collect();
    zones.len() == 3
        && list(item, "AnyOf").len() == 3
        && ["Graveyard", "Hand", "Library"]
            .iter()
            .all(|zone| zones.contains(zone))
}

/// The sentence for how often a trigger works. One that counts what is done opens with the choice to do it.
pub(super) fn limit_words(kind: &str, body: &Value) -> Option<&'static str> {
    let choice = list(body, "effects")
        .first()
        .is_some_and(|step| ["May", "Pay"].iter().any(|kind| step.get(kind).is_some()));
    match body.get("limit").and_then(Value::as_str) {
        Some("OncePerTurn") if kind == "Triggered" => {
            Some(". this ability triggers only once each turn")
        }
        Some("OncePerTurnDone") if kind == "Triggered" && choice => {
            Some(". do this only once each turn")
        }
        _ => None,
    }
}

/// Whether the name is a group that lies on the battlefield, as a group of no other zone does.
pub(super) fn on_the_battlefield(name: &Value) -> bool {
    let sel = list(name, "Each");
    !sel.is_empty()
        && !sel
            .iter()
            .any(|item| item.get("In").is_some() || item.get("Is").is_some())
}

/// "Exiled creature" of a group of creatures; a group of several kinds is told by no single one of them.
pub(super) fn done_nouns(done: &str, nouns: &[String]) -> Vec<String> {
    let broad = ["card", "permanent"];
    let mut kinds: Vec<&String> = Vec::new();
    for noun in nouns.iter().filter(|noun| !noun.contains(' ')) {
        if !broad.contains(&noun.as_str()) && !kinds.contains(&noun) {
            kinds.push(noun);
        }
    }
    let mut found = vec![format!("{done} permanent")];
    if let [kind] = kinds.as_slice() {
        found.push(format!("{done} {kind}"));
    }
    found.retain(|noun| !nouns.contains(noun));
    found
}

impl Script<'_> {
    /// The steps without the one that puts the only card left back where it lies: "look at the top two cards of your
    /// library, then exile one of them" says nothing of the other, which stays on top.
    pub(super) fn other_stays(&self, effects: &[Value]) -> Option<Vec<Value>> {
        let at = effects.iter().position(|step| {
            step["Move"]["to"] == json!({ "Library": { "place": "Top", "order": "Chosen" } })
                || step["Move"]["to"] == json!({ "Library": { "place": "Top" } })
        })?;
        if self
            .words
            .iter()
            .any(|word| ["back", "rest", "other", "fateseal"].contains(&word.as_str()))
        {
            return None;
        }
        let body = effects[at].get("Move")?.as_object()?;
        let left = body.get("what")?.get("Bound").filter(|_| body.len() == 2)?;
        let choice = effects[..at]
            .iter()
            .filter_map(|step| step.get("Choose"))
            .find(|choice| choice["rest_as"] == *left)?;
        let shown = choice["from"].get("Bound")?;
        let looked = effects[..at]
            .iter()
            .filter_map(|step| step.get("LookAtTop"))
            .find(|look| look["as"] == *shown)?;
        let number = |value: Option<&Value>| value.map_or(Some(1), Value::as_u64);
        let least = match choice.get("count") {
            Some(count) if count.is_object() => count.get("min")?.as_u64()?,
            count => number(count)?,
        };
        let once = effects
            .iter()
            .filter(|step| {
                step.to_string()
                    .contains(&json!({ "Bound": left }).to_string())
            })
            .count()
            == 1;
        if !once || number(looked.get("count"))? > least + 1 {
            return None;
        }
        let mut steps = effects.to_vec();
        steps.remove(at);
        for step in &mut steps {
            if let Some(choice) = step.get_mut("Choose").and_then(Value::as_object_mut)
                && choice.get("rest_as") == Some(left)
            {
                choice.remove("rest_as");
            }
        }
        Some(steps)
    }

    /// Whether the sentence that starts here opens with "that many" of what the sentence before did, which did one thing.
    pub(super) fn that_many_next(&self, place: &Place) -> bool {
        let marks = ["done", "given", "may"];
        let mut named = place
            .did
            .iter()
            .filter(|did| !marks.contains(&did.as_str()));
        if named.next().is_none() || named.next().is_some() {
            return false;
        }
        let words = &self.words[place.at..];
        let at = words
            .windows(2)
            .position(|two| two[0] == "that" && ["many", "much"].contains(&two[1].as_str()));
        at.is_some_and(|at| {
            !words[..at]
                .iter()
                .any(|word| [".", ",", "and", "then"].contains(&word.as_str()))
        })
    }

    /// "That attacking player", after "whenever a player attacks one of your opponents".
    pub(super) fn attacking_player(&self, name: &Value, place: &Place) -> Option<Place> {
        let asked = *name == json!({ "ControllerOf": "Triggering" });
        let head: Vec<&str> = self.words[..place.at].iter().map(String::as_str).collect();
        if !asked || !head.starts_with(&["whenever", "a", "player", "attacks"]) {
            return None;
        }
        self.lit(place, "that attacking player")
            .map(|on| on.saying(super::clx_names::someone(name, "player", false)))
    }

    /// The several a choice is made from, when its selector asks nothing more than what they are in any case: that they
    /// lie where they were, or that targets which must be creatures are creatures.
    pub(super) fn just_them<'v>(&self, from: &'v Value, place: &Place) -> &'v Value {
        if let Some(still) = place.still(from) {
            return plain(still);
        }
        let sel = list(from, "Each");
        if let [one, two] = sel
            && let Some(of) = one.get("Is").or_else(|| two.get("Is"))
            && let Some(index) = of.get("Target").and_then(Value::as_u64)
            && let Some(target) = usize::try_from(index)
                .ok()
                .and_then(|at| self.targets.get(at))
        {
            let kind = if one.get("Is").is_some() { two } else { one };
            if kind.get("Type").is_some() && list(&target["what"], "Object").contains(kind) {
                return of;
            }
        }
        plain(from)
    }

    /// The place after an ability word in front of a sentence, which has no rules meaning (CR 207.2c).
    pub(super) fn past_label(&self, place: &Place) -> Option<Place> {
        (1..=2).find_map(|count| {
            let end = place.at + count;
            let label = self.words.get(place.at..end)?.join(" ");
            let known = super::w16b_labels::is_ability_word(&label)
                || ["addendum", "void"].contains(&label.as_str());
            if known && self.words.get(end)? == "\u{2014}" {
                return Some(Place {
                    at: end + 1,
                    ..place.clone()
                });
            }
            None
        })
    }

    /// "The creature you control", of two targets of which the player controls one.
    pub(super) fn target_you_control(&self, index: usize, place: &Place) -> Option<Place> {
        let said = &place.said[index];
        let at = said
            .now
            .iter()
            .find_map(|name| name.get("Target").and_then(Value::as_u64))?;
        let at = usize::try_from(at).ok()?;
        let yours = json!({ "ControlledBy": "You" });
        let mine = |spec: &Value| list(&spec["what"], "Object").contains(&yours);
        let others = self
            .targets
            .iter()
            .enumerate()
            .filter(|(one, _)| *one != at);
        if said.many || self.targets.len() < 2 || !mine(self.targets.get(at)?) {
            return None;
        }
        // The other targets must be ones the player does not control, or the words could mean either.
        let theirs = [
            json!({ "Not": { "ControlledBy": "You" } }),
            json!({ "ControlledBy": "Opponents" }),
        ];
        for (_, spec) in others {
            let sel = list(&spec["what"], "Object");
            if !theirs.iter().any(|item| sel.contains(item)) {
                return None;
            }
        }
        said.nouns.iter().find_map(|noun| {
            self.lit(place, &format!("the {noun} you control"))
                .map(|on| on.again(index))
        })
    }

    /// "Creature card put into a graveyard this way": the cards a step before destroyed or milled, where they lie now.
    pub(super) fn fallen(
        &self,
        sel: &[Value],
        many: bool,
        place: &Place,
    ) -> Vec<(Place, Vec<String>)> {
        let mut found = Vec::new();
        let Some(of) = sel.iter().find_map(|item| item.get("Is")).map(plain) else {
            return found;
        };
        let Some(index) = place.find(of, false).or_else(|| place.find(of, true)) else {
            return found;
        };
        let did = ["destroyed", "milled", "sacrificed"]
            .into_iter()
            .find(|did| {
                let noun = format!("{did} card");
                place.said[index].nouns.contains(&noun) && place.alone(index, did)
            });
        if did.is_none() || !sel.contains(&json!({ "In": "Graveyard" })) {
            return found;
        }
        let owner = sel.iter().find_map(|item| item.get("OwnedBy"));
        let mine = owner.is_some_and(|owner| owner == "You");
        let mut rest: Vec<Value> = sel
            .iter()
            .filter(|item| {
                // No token is a card.
                item.get("Is").is_none()
                    && item.get("In").is_none()
                    && **item != json!({ "Not": "Token" })
                    && item.get("OwnedBy").is_none()
            })
            .cloned()
            .collect();
        if rest.iter().any(|item| item.get("Type").is_none()) {
            return found;
        }
        rest.push(json!({ "In": "Pile" }));
        let tails: &[&str] = match (mine, many) {
            (true, _) => &["put into your graveyard this way"],
            (false, false) => &["put into a graveyard this way"],
            (false, true) => &[
                "put into graveyards this way",
                "put into a graveyard this way",
            ],
        };
        for (on, nouns) in self.group(&rest, many, place) {
            if owner.is_none() || mine {
                for tail in tails {
                    found.extend(self.lit(&on, tail).map(|on| (on, nouns.clone())));
                }
            }
            // "Put into their graveyard this way": theirs whom the data asks for.
            if let Some(owner) = owner.filter(|_| !mine)
                && let Some(on) = self.lit(&on, "put into")
            {
                for on in self.owner(owner, &on) {
                    found.extend(
                        self.lit(&on, "graveyard this way")
                            .map(|on| (on, nouns.clone())),
                    );
                }
            }
        }
        found
    }

    /// "A creature with the greatest power among creatures target opponent controls": the group is told once.
    pub(super) fn greatest_of(&self, sel: &[Value], place: &Place) -> Vec<(Place, Vec<String>)> {
        let mut found = Vec::new();
        let Some(at) = sel
            .iter()
            .position(|item| item.get("GreatestAmong").is_some())
        else {
            return found;
        };
        let mut rest = sel.to_vec();
        let most = rest.remove(at)["GreatestAmong"].take();
        let Some(stat) = most.get("stat").and_then(stat_word) else {
            return found;
        };
        let same = |one: &[Value], other: &[Value]| {
            one.len() == other.len() && one.iter().all(|item| other.contains(item))
        };
        if Self::fields(&most, &["stat", "group"]).is_none() || !same(list(&most, "group"), &rest) {
            return found;
        }
        // The one is told by its type; whose it is stands with the group.
        let kinds: Vec<Value> = rest
            .iter()
            .filter(|item| item.get("Type").is_some())
            .cloned()
            .collect();
        if kinds.is_empty() || kinds.len() == rest.len() {
            return found;
        }
        for article in ["a", "an"] {
            let Some(on) = self.lit(place, article) else {
                continue;
            };
            for (on, nouns) in self.group(&kinds, false, &on) {
                let Some(on) = self.lit(&on, &format!("with the greatest {stat} among")) else {
                    continue;
                };
                for (on, _) in self.group(&rest, true, &on) {
                    found.push((on, nouns.clone()));
                }
            }
        }
        found
    }

    /// Several steps told by one phrase: a name's cards exiled from three zones, and fateseal.
    pub(super) fn all_at_once(&self, effects: &[Value], place: &Place) -> Vec<(usize, Place)> {
        let mut found = self.name_searched(effects, place);
        found.extend(self.fateseal(effects, place));
        found.extend(self.investigate(effects, place));
        found.extend(self.enters_so(effects, place));
        found.extend(self.earthbends(effects, place));
        found.extend(self.three_searched(effects, place));
        found.extend(self.clread24_name_searched(effects, place));
        found.extend(self.next_time(effects, place));
        found
    }

    /// "Investigate" (CR 701.16a), "that player investigates", "investigate twice".
    fn investigate(&self, effects: &[Value], place: &Place) -> Vec<(usize, Place)> {
        let mut found = Vec::new();
        let [first, second, ..] = effects else {
            return found;
        };
        let (Some(token), Some(done)) = (first.get("CreateToken"), second.get("Performed")) else {
            return found;
        };
        let who = super::clx_steps::who(token, "who");
        let known = Self::fields(token, &["who", "token", "count"]).is_some()
            && token["token"] == json!({ "Named": "clue" })
            && Self::fields(done, &["action", "who"]).is_some()
            && done["action"] == "Investigated"
            && super::clx_steps::who(done, "who") == who;
        if !known {
            return found;
        }
        let count = token.get("count").cloned().unwrap_or(json!(1));
        for on in self.doing(&who, "investigate", place) {
            let on = match count.as_u64() {
                Some(1) => Some(on),
                Some(2) => self.lit(&on, "twice"),
                _ if count == "X" => self.lit(&on, "x times"),
                _ => None,
            };
            found.extend(on.map(|on| (2, Self::told(&effects[..2], on))));
        }
        found
    }

    /// "Search target opponent's graveyard, hand, and library for up to four cards with that name and exile them".
    fn name_searched(&self, effects: &[Value], place: &Place) -> Vec<(usize, Place)> {
        let mut found = Vec::new();
        let [first, second, ..] = effects else {
            return found;
        };
        let (Some(pick), Some(exile)) = (first.get("Choose"), second.get("Exile")) else {
            return found;
        };
        let known = Self::fields(pick, &["from", "count", "as"]).is_some()
            && Self::fields(exile, &["what", "as"]).is_some()
            && exile["what"] == json!({ "Bound": pick["as"] });
        let sel = list(&pick["from"], "Each");
        let owner = sel.iter().find_map(|item| item.get("OwnedBy"));
        let named = sel.iter().any(|item| item.get("ChosenAs").is_some());
        let (Some(owner), true) = (owner, known && named && sel.len() == 3) else {
            return found;
        };
        if !sel.iter().any(three_zones) {
            return found;
        }
        let Some(on) = self.lit(place, "search") else {
            return found;
        };
        for on in self.owner(owner, &on) {
            let Some(on) = self.lit(&on, "graveyard , hand , and library for") else {
                continue;
            };
            let mut counts = Vec::new();
            if pick["count"]["min"] == json!(0) {
                let most = &pick["count"]["max"];
                if most.is_u64()
                    && let Some(on) = self.lit(&on, "up to")
                {
                    counts.extend(self.number(most, &on));
                }
                if most.is_null() || *most == json!({ "Count": sel }) {
                    counts.extend(self.lit(&on, "any number of"));
                }
            }
            for on in counts {
                if let Some(on) = self.lit(&on, "cards with that name and exile them") {
                    found.push((2, Self::told(&effects[..2], on)));
                }
            }
        }
        found
    }

    /// "Fateseal 2" (CR 701.29a): an opponent's top cards, any number of them to the bottom, the rest on top.
    fn fateseal(&self, effects: &[Value], place: &Place) -> Vec<(usize, Place)> {
        let [whose, look, pick, under, over, ..] = effects else {
            return Vec::new();
        };
        let player = &whose["Choose"];
        let one = |name: &Value| json!({ "Bound": name });
        let top = &look["LookAtTop"];
        let kept = &pick["Choose"];
        let known = *player == json!({ "from": "Opponents", "as": player["as"] })
            && Self::fields(top, &["who", "count", "as"]).is_some()
            && top["who"] == one(&player["as"])
            && Self::fields(kept, &["from", "count", "as", "rest_as"]).is_some()
            && kept["from"] == one(&top["as"])
            && kept["count"]["min"] == json!(0)
            && kept["count"]["max"].is_null()
            && !kept["count"].is_null()
            && under["Move"]
                == json!({ "what": one(&kept["as"]), "to": { "Library": { "place": "Bottom" } } })
            && over["Move"]
                == json!({
                    "what": one(&kept["rest_as"]),
                    "to": { "Library": { "place": "Top", "order": "Chosen" } },
                });
        if !known {
            return Vec::new();
        }
        let count = top.get("count").and_then(Value::as_u64).unwrap_or(1);
        self.lit(place, &format!("fateseal {count}"))
            .map(|on| (5, Self::told(&effects[..5], on)))
            .into_iter()
            .collect()
    }
}
