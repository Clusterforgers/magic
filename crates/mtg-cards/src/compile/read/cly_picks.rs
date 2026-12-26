//! cly: choices the clause words as something else. A choice of none or one from the single card just shown is a question
//! about it ("If it's a land card, you may put it onto the battlefield"), a choice shown and then moved is one sentence
//! ("you may reveal a creature card from among them and put it into your hand"), and a -1/-1 counter on a chosen creature
//! is "blight 1". A value chosen ("choose a creature type") is what "of that type" means after.

use serde_json::{Value, json};

use super::clx_names::{plain, you};
use super::clx_steps::{entry, list, mentions, who};
use super::clx_text::{Place, Said};
use super::clx_toward::Script;

/// What stands before the name of a chosen value among the amounts bound to a name.
pub(super) const KIND: &str = "?kind ";

/// What stands before the name of cards looked at among the amounts bound to a name: how many they are.
pub(super) const SHOWN: &str = "?shown ";

/// The most steps after a choice that are said of the card chosen.
const AFTER: usize = 4;

/// The value with one name for another.
fn renamed(value: &Value, old: &Value, new: &Value) -> Value {
    if value == old {
        return new.clone();
    }
    match value {
        Value::Object(map) => Value::Object(
            map.iter()
                .map(|(key, child)| (key.clone(), renamed(child, old, new)))
                .collect(),
        ),
        Value::Array(items) => {
            Value::Array(items.iter().map(|item| renamed(item, old, new)).collect())
        }
        other => other.clone(),
    }
}

/// The steps in the shape the words are nearer to, where they differ: an Aura chosen for what it will be attached to is
/// one that can enchant it.
pub(super) fn plainer(effects: &[Value]) -> Option<Vec<Value>> {
    let mut steps = effects.to_vec();
    let mut changed = false;
    for at in 0..steps.len().saturating_sub(1) {
        let host = &steps[at + 1]["Move"];
        let could = json!({ "CanEnchant": host["to"]["BattlefieldAttached"]["to"] });
        let Some(choose) = steps[at].get("Choose") else {
            continue;
        };
        // As many as there are is no bound.
        let sel = list(&choose["from"], "Each");
        let most = list(&choose["count"]["max"], "Count");
        if !sel.is_empty() && sel.len() == most.len() && sel.iter().all(|item| most.contains(item))
        {
            steps[at]["Choose"]["count"]["max"] = Value::Null;
            changed = true;
            continue;
        }
        let taken = host["what"]["Bound"] == choose["as"] && host["what"]["Bound"].is_string();
        let sel = list(&choose["from"], "Each");
        let aura = sel.contains(&json!({ "Subtype": "Aura" }));
        if taken && aura && sel.contains(&could) {
            let mut sel = sel.to_vec();
            sel.retain(|item| *item != could);
            steps[at]["Choose"]["from"]["Each"] = Value::Array(sel);
            changed = true;
        }
    }
    // What lies in the library as it is shuffled needs no word of where it is put.
    let shown: Vec<Value> = steps
        .iter()
        .filter_map(|step| step.get("LookAtTop"))
        .filter(|body| body.get("who").is_none())
        .map(|body| json!({ "Bound": body["as"] }))
        .collect();
    let idle = steps.windows(2).position(|pair| {
        let to = &pair[0]["Move"]["to"]["Library"]["place"];
        shown.contains(&pair[0]["Move"]["what"])
            && (to == "Bottom" || to == "Top")
            && pair[1] == json!({ "Shuffle": {} })
    });
    if let Some(at) = idle {
        steps.remove(at);
        changed = true;
    }
    // A creature put onto the battlefield joins the attack as it comes, whatever is done with the other cards between.
    for at in 0..steps.len().saturating_sub(2) {
        let name = json!({ "Bound": steps[at]["Move"]["as"] });
        let joins = steps[at + 2] == json!({ "JoinAttack": { "what": name } });
        let others = steps[at + 1].get("Move").is_some() && !mentions(&steps[at + 1], &name);
        if joins && others && name["Bound"].is_string() {
            steps.swap(at + 1, at + 2);
            changed = true;
        }
    }
    changed.then_some(steps)
}

/// Where a search looks: "library for", "graveyard, hand, and/or library for" in any order of the zones.
pub(super) fn searched(body: &Value) -> Vec<String> {
    let also = list(body, "also");
    let mut zones: Vec<String> = also
        .iter()
        .filter_map(Value::as_str)
        .map(str::to_lowercase)
        .collect();
    if zones.len() != also.len() || zones.iter().any(|zone| zone == "library") {
        return Vec::new();
    }
    zones.push("library".to_owned());
    let mut found = Vec::new();
    let orders: Vec<Vec<&str>> = match zones.iter().map(String::as_str).collect::<Vec<_>>()[..] {
        [one] => return vec![format!("{one} for")],
        [a, b] => vec![vec![a, b], vec![b, a]],
        [a, b, c] => vec![vec![a, b, c], vec![b, a, c], vec![c, a, b], vec![c, b, a]],
        _ => Vec::new(),
    };
    for order in orders {
        let Some((last, first)) = order.split_last() else {
            continue;
        };
        for joint in ["and/or", "and", ", and/or", ", and"] {
            found.push(format!("{} {joint} {last} for", first.join(" , ")));
        }
    }
    found
}

/// The object of a counter, plain where only one is named.
fn one_object(on: &Value) -> &Value {
    match on.get("Each").and_then(Value::as_array).map(Vec::as_slice) {
        Some([one]) if one == "This" => one,
        Some([one]) => one.get("Is").unwrap_or(on),
        Some([kind, one]) if *kind == json!({ "Type": "Creature" }) => one.get("Is").unwrap_or(on),
        _ => on,
    }
}

impl Script<'_> {
    /// Whether this sentence searched a library and another zone, not only one of them.
    pub(super) fn both_searched(&self, place: &Place) -> bool {
        let said = &self.words[..place.at.min(self.words.len())];
        let from = said.iter().rposition(|word| word == ".").unwrap_or(0);
        let said = said[from..].join(" ");
        said.contains("search your")
            && (said.contains(" and library for ") || said.contains(" library and graveyard for "))
    }

    /// Two kinds of counters put at once: "put two +1/+1 counters and a flying counter on ~", "put a +1/+1 counter on
    /// target creature and a plan counter on ~".
    pub(super) fn two_counters(&self, effects: &[Value], place: &Place) -> Vec<Place> {
        let mut parts = Vec::new();
        for step in effects.iter().take(2) {
            let Some(("PutCounters", body)) = entry(step) else {
                return Vec::new();
            };
            if Self::fields(body, &["on", "counter", "count"]).is_none() {
                return Vec::new();
            }
            let count = body.get("count").cloned().unwrap_or(json!(1));
            parts.push((
                one_object(&body["on"]),
                super::clx_groups::counter(&body["counter"]),
                count,
            ));
        }
        let [(one, first, few), (two, second, more)] = &parts[..] else {
            return Vec::new();
        };
        if first == second {
            return Vec::new();
        }
        let put = |kind: &str, count: &Value, on: &Place| -> Vec<Place> {
            if *count == json!(1) {
                return ["a", "an"]
                    .iter()
                    .filter_map(|a| self.lit(on, &format!("{a} {kind} counter")))
                    .collect();
            }
            self.number(count, on)
                .iter()
                .filter_map(|on| self.lit(on, &format!("{kind} counters")))
                .collect()
        };
        let mut found = Vec::new();
        for on in self.doing(&you(), "put", place) {
            for on in put(first, few, &on) {
                if one != two
                    && let Some(on) = self.lit(&on, "on")
                {
                    for (on, _) in self.object(one, &on) {
                        let Some(on) = self.lit(&on, "and") else {
                            continue;
                        };
                        for on in put(second, more, &on) {
                            if let Some(on) = self.lit(&on, "on") {
                                found.extend(self.object(two, &on).into_iter().map(|(on, _)| on));
                            }
                        }
                    }
                }
                if one == two
                    && let Some(on) = self.lit(&on, "and")
                {
                    for on in put(second, more, &on) {
                        for on in self
                            .lit(&on, "on")
                            .iter()
                            .chain(&self.lit(&on, "on each of"))
                        {
                            found.extend(self.object(one, on).into_iter().map(|(on, _)| on));
                        }
                    }
                }
            }
        }
        found
    }

    /// The one card a selector asks about, named before and lying where it was, with what it asks.
    fn picked(from: &Value, place: &Place) -> Option<(Value, Vec<Value>)> {
        let single = |name: &Value| {
            place
                .find(plain(name), false)
                .is_some_and(|at| !place.said[at].many && !place.said[at].player)
        };
        if from.get("Bound").is_some() {
            return single(from).then(|| (from.clone(), Vec::new()));
        }
        let sel = from.get("Each")?.as_array()?;
        let is = sel.iter().find_map(|item| item.get("Is"))?;
        let zone = sel.iter().find_map(|item| item.get("In"))?.as_str()?;
        if !single(is) || !place.lies(sel, zone) {
            return None;
        }
        let asked = sel
            .iter()
            .filter(|item| item.get("Is").is_none() && item.get("In").is_none())
            .cloned()
            .collect();
        Some((plain(is).clone(), asked))
    }

    /// "If it's a land card, you may put it onto the battlefield", with how many steps of the data that says.
    pub(super) fn if_it_is(&self, effects: &[Value], place: &Place) -> Vec<(usize, Place)> {
        let mut found = Vec::new();
        if !place.owed.is_empty() {
            return found;
        }
        let Some((kind, body)) = effects.first().and_then(entry) else {
            return found;
        };
        let around = |asked: &[Value], card: &Value, then: Vec<Value>| -> Option<Value> {
            if asked.is_empty() {
                return match then.as_slice() {
                    [one] => Some(one.clone()),
                    _ => None,
                };
            }
            Some(json!({ "If": {
                "condition": { "Matches": { "subject": card, "selector": asked } }, "then": then,
            } }))
        };
        if kind == "Choose" {
            let Some(owed) = Self::owes(body) else {
                return found;
            };
            let Some((card, asked)) = Self::picked(&owed.from, place) else {
                return found;
            };
            let one = owed.count.is_null() || owed.count == json!(1);
            let may = owed.count == json!({ "min": 0, "max": 1 });
            if !(one || may) || owed.rest.is_some() || owed.random {
                return found;
            }
            let name = json!({ "Bound": owed.name });
            let steps: Vec<Value> = effects[1..]
                .iter()
                .take(AFTER)
                .take_while(|step| mentions(step, &name) && step.get("If").is_none())
                .map(|step| renamed(step, &name, &card))
                .collect();
            if steps.is_empty() {
                return found;
            }
            let count = steps.len() + 1;
            let mut names = vec![owed.name.clone()];
            names.extend(
                steps.iter().filter_map(entry).filter_map(|(_, body)| {
                    body.get("as").and_then(Value::as_str).map(str::to_owned)
                }),
            );
            let then = if may {
                vec![json!({ "May": { "who": owed.who, "effects": steps } })]
            } else {
                steps
            };
            if let Some(step) = around(&asked, &card, then) {
                for (_, mut on) in self.run(std::slice::from_ref(&step), place) {
                    on.did.extend(names.iter().cloned());
                    if may {
                        on.did.push(super::clx_steps::NONE.to_owned());
                    }
                    on.before.clone_from(&place.said);
                    on.closed = true;
                    found.push((count, on));
                }
            }
            return found;
        }
        if let Some(what) = body.get("what").filter(|what| what.get("Each").is_some())
            && let Some((card, asked)) = Self::picked(what, place)
            && !asked.is_empty()
        {
            let mut step = effects[0].clone();
            step[kind]["what"] = card.clone();
            if let Some(step) = around(&asked, &card, vec![step]) {
                for (_, mut on) in self.run(std::slice::from_ref(&step), place) {
                    // "If it's a creature card, put it onto the battlefield. That creature gains haste".
                    if body["to"].get("Battlefield").is_some()
                        && let Some(at) = on.find(plain(&card), true)
                    {
                        let mut nouns = super::clx_abilities::nouns_of(&asked);
                        nouns.retain(|noun| !on.said[at].nouns.contains(noun));
                        on.said[at].nouns.extend(nouns);
                    }
                    found.push((1, on));
                }
            }
        }
        found
    }

    /// The place after a step that leaves the one card looked at on top of the library, where it lies: no words say it.
    pub(super) fn left_on_top(body: &Value, place: &Place) -> Option<Place> {
        Self::fields(body, &["what", "to", "as"])?;
        let what = body.get("what")?;
        let card = plain(place.still(what).unwrap_or(what));
        let shown = format!("{SHOWN}{}", card.get("Bound")?.as_str()?);
        let one = place
            .lets
            .iter()
            .any(|(name, count)| *name == shown && *count == json!(1));
        let top = body.get("to")?.get("Library")?.get("place")? == "Top";
        if !one || !top || place.fresh {
            return None;
        }
        let mut on = place.clone();
        if let Some(name) = body.get("as") {
            let at = on.find(card, false)?;
            on.said[at].now.push(json!({ "Bound": name }));
        }
        Some(on)
    }

    /// "Reveal a creature card from among them", "reveal it": the card shown is "the revealed card" after.
    pub(super) fn reveal(&self, body: &Value, place: &Place) -> Vec<Place> {
        let mut found = Vec::new();
        if Self::fields(body, &["what"]).is_none() {
            return found;
        }
        let what = &body["what"];
        let mut doers = vec![you()];
        doers.extend(place.doer.iter().map(|doer| doer.who.clone()));
        doers.extend(place.owed.iter().map(|owed| owed.who.clone()));
        doers.sort_by_key(Value::to_string);
        doers.dedup();
        for doer in &doers {
            for on in self.doing(doer, "reveal", place) {
                for (mut on, _) in self.object(what, &on) {
                    if let Some(at) = on.find(plain(what), false) {
                        let noun = "revealed card".to_owned();
                        if !on.said[at].nouns.contains(&noun) {
                            on.said[at].nouns.push(noun);
                        }
                    }
                    found.push(on);
                }
            }
        }
        found
    }

    /// "Attach it to a creature you control", "attach an Equipment you control to it".
    pub(super) fn attach(&self, body: &Value, place: &Place) -> Vec<Place> {
        let mut found = Vec::new();
        if Self::fields(body, &["what", "to"]).is_none() {
            return found;
        }
        for on in self.doing(&you(), "attach", place) {
            for (on, _) in self.object(&body["what"], &on) {
                if let Some(on) = self.lit(&on, "to") {
                    found.extend(self.onto(&body["what"], &body["to"], place, &on));
                }
            }
        }
        found
    }

    /// "Blight 2": two -1/-1 counters on a creature the player controls, of their choice.
    pub(super) fn blight(&self, effects: &[Value], place: &Place) -> Vec<Place> {
        let mut found = Vec::new();
        let (Some(choose), Some(put)) = (
            effects.first().and_then(|step| step.get("Choose")),
            effects.get(1).and_then(|step| step.get("PutCounters")),
        ) else {
            return found;
        };
        let (Some(owed), Some(_)) = (
            Self::owes(choose),
            Self::fields(put, &["on", "counter", "count"]),
        ) else {
            return found;
        };
        let name = json!({ "Bound": owed.name });
        let theirs = json!({ "Each": [{ "Type": "Creature" }, { "ControlledBy": owed.who }] });
        if owed.count != json!(1)
            || owed.from != theirs
            || put["on"] != name
            || put["counter"] != "-1/-1"
        {
            return found;
        }
        let count = put.get("count").cloned().unwrap_or(json!(1));
        for on in self.doing(&owed.who, "blight", place) {
            for on in self.number(&count, &on) {
                found.push(on.saying(Said {
                    now: vec![name.clone()],
                    was: Vec::new(),
                    nouns: vec!["blighted creature".to_owned(), "creature".to_owned()],
                    many: false,
                    player: false,
                }));
            }
        }
        found
    }

    /// "Choose a creature type", "that player chooses a color", "choose a nonland card name".
    pub(super) fn choose_value(&self, body: &Value, place: &Place) -> Vec<Place> {
        let mut found = Vec::new();
        if Self::fields(body, &["who", "kind", "as"]).is_none() {
            return found;
        }
        let Some(name) = body.get("as").and_then(Value::as_str) else {
            return found;
        };
        let kind = &body["kind"];
        for on in self.doing(&who(body, "who"), "choose", place) {
            let (ends, known): (Vec<Place>, &str) = match kind.as_str() {
                Some("Color") => (self.lit(&on, "a color").into_iter().collect(), "color"),
                Some("CreatureType") => (
                    self.lit(&on, "a creature type").into_iter().collect(),
                    "type",
                ),
                Some("CardType") => (self.lit(&on, "a card type").into_iter().collect(), "type"),
                _ => {
                    let Some(filter) = kind.get("CardName").and_then(Value::as_array) else {
                        continue;
                    };
                    let mut card = filter.clone();
                    card.push(json!({ "In": "Pile" }));
                    let ends = self
                        .one_of(&card, false, &on)
                        .into_iter()
                        .filter_map(|(end, _)| {
                            let words = &self.words[on.at..end.at];
                            let card = words.last().is_some_and(|word| word == "card");
                            card.then(|| self.lit(&end, "name"))?
                        })
                        .collect();
                    (ends, "name")
                }
            };
            for mut on in ends {
                on.lets.push((format!("{KIND}{name}"), json!(known)));
                found.push(on);
            }
        }
        found
    }

    /// The words for a quality chosen: "of that type", "with the chosen name".
    pub(super) fn of_the_chosen(&self, name: &str, place: &Place) -> Vec<Place> {
        let key = format!("{KIND}{name}");
        let kinds: Vec<&(String, Value)> = place
            .lets
            .iter()
            .filter(|(known, _)| known.starts_with(KIND))
            .collect();
        // Of two values chosen, neither is "the chosen" one.
        let [(known, kind)] = kinds.as_slice() else {
            return Vec::new();
        };
        let Some(kind) = kind.as_str().filter(|_| *known == key) else {
            return Vec::new();
        };
        let head = if kind == "name" { "with" } else { "of" };
        ["that", "the chosen"]
            .iter()
            .filter_map(|that| self.lit(place, &format!("{head} {that} {kind}")))
            .collect()
    }

    /// "That color", "the chosen type": the one value chosen, by its kind.
    pub(super) fn chosen_words(&self, name: &str, place: &Place) -> Vec<Place> {
        let mut kinds = place
            .lets
            .iter()
            .filter(|(known, _)| known.starts_with(KIND));
        let (Some((known, kind)), None) = (kinds.next(), kinds.next()) else {
            return Vec::new();
        };
        let Some(kind) = kind.as_str().filter(|_| *known == format!("{KIND}{name}")) else {
            return Vec::new();
        };
        ["that", "the chosen"]
            .iter()
            .filter_map(|that| self.lit(place, &format!("{that} {kind}")))
            .collect()
    }

    /// "The chosen color" or "that color", when a color is all that was chosen.
    pub(super) fn the_chosen_color(&self, name: &str, place: &Place) -> Option<Place> {
        let mut kinds = place
            .lets
            .iter()
            .filter(|(known, _)| known.starts_with(KIND));
        let (known, kind) = kinds.next()?;
        if kinds.next().is_some() || *known != format!("{KIND}{name}") || kind != "color" {
            return None;
        }
        ["the chosen color", "that color"]
            .iter()
            .find_map(|words| self.lit(place, words))
    }

    /// Whether a step moves all cards of a kind out of the hand the first step showed.
    fn out_of_hand(body: &Value, effects: &[Value], who: &Value) -> bool {
        let what = list(&body["what"], "Each");
        effects
            .first()
            .is_some_and(|first| first.get("Reveal").is_some())
            && what.contains(&json!({ "In": "Hand" }))
            && what.contains(&json!({ "OwnedBy": who }))
    }

    /// "You may look at the top four cards of your library. If you do, ...": the first steps are always done when the
    /// player says so, and the choice covers the others.
    pub(super) fn may_and_if(&self, body: &Value, place: &Place) -> Vec<Place> {
        let may = body;
        let effects = list(body, "effects");
        let mut found = Vec::new();
        // A player can always search their own library, whatever they find.
        let searched = effects.first().is_some_and(|step| {
            step.get("Search").is_some_and(|search| {
                Self::fields(search, &["who", "filter", "count", "reveal", "as"]).is_some()
                    && who(search, "who") == who(body, "who")
            })
        });
        let sure = |step: &Value| {
            let Some((kind, body)) = entry(step) else {
                return false;
            };
            match kind {
                "Search" | "Shuffle" => searched,
                "Move" if searched && body["what"].get("Bound").is_some() => true,
                // Without a choice the steps about the chosen one do nothing.
                "Choose" => body.get("as").is_some_and(|name| {
                    let name = json!({ "Bound": name });
                    effects.len() > 1 && effects[1..].iter().all(|next| mentions(next, &name))
                }),
                "LookAtTop" | "Reveal" | "DealDamage" => true,
                // A change lasts, and counters are put, whatever else is so.
                "Continuous" | "PutCounters" => {
                    let what = body.get("affected").or_else(|| body.get("on"));
                    let some = body.get("count").is_none_or(Value::is_number);
                    some && what == Some(&json!({ "Target": 0 })) && self.targets.len() == 1
                }
                "Rule" => body["rule"].get("Combat").is_some(),
                // All of a kind out of a hand just shown: none is as good as some.
                "Move" if Self::out_of_hand(body, effects, &who(may, "who")) => true,
                // What is made after is made of the exiled card: without one nothing follows.
                "Exile" => {
                    let used = body.get("as").is_some_and(|name| {
                        let name = json!({ "Bound": name });
                        (effects.get(1)).is_some_and(|next| mentions(next, &name))
                    });
                    (body["what"] == json!({ "Target": 0 }) && self.targets.len() == 1) || used
                }
                "Move" => {
                    let what = &body["what"];
                    (what == &json!({ "Target": 0 }) && self.targets.len() == 1)
                        || body["to"]["Library"]["place"] == "Top"
                }
                _ => false,
            }
        };
        let sure = effects.iter().take_while(|step| sure(step)).count();
        for first in 1..=sure.min(effects.len().saturating_sub(1)) {
            let mut may = body.clone();
            may["effects"] = json!(effects[..first]);
            let steps = [
                json!({ "May": may }),
                json!({ "If": { "condition": "Performed", "then": effects[first..].to_vec() } }),
            ];
            let mut start = place.clone();
            start.fresh = true;
            found.extend(self.steps(&steps, &start));
        }
        found
    }

    /// "If you don't put the card onto the battlefield": where the step before would have put it.
    pub(super) fn not_put(&self, place: &Place) -> Vec<Place> {
        let mut found = Vec::new();
        for who in [
            "you don't",
            "you didn't",
            "they don't",
            "that player doesn't",
        ] {
            for what in ["it", "the card", "that card", "the revealed card"] {
                for to in [
                    "onto the battlefield",
                    "into your hand",
                    "into their hand",
                    "into your graveyard",
                ] {
                    for way in [" ,", " this way ,"] {
                        found.extend(self.lit(place, &format!("if {who} put {what} {to}{way}")));
                    }
                }
            }
        }
        // Only what the step before said it did: the same words stand there.
        found.retain(|on| {
            let to = &self.words[..on.at - 1];
            let to = match to {
                [to @ .., this, way] if this == "this" && way == "way" => to,
                _ => to,
            };
            let tail = &to[to.len().saturating_sub(3)..];
            let tail = if tail
                .first()
                .is_some_and(|word| word == "into" || word == "onto")
            {
                tail
            } else {
                &to[to.len().saturating_sub(2)..]
            };
            self.words[..place.at]
                .windows(tail.len())
                .any(|words| words == tail)
        });
        found
    }
}
