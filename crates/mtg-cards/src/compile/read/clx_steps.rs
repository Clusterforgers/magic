//! clx: the steps of an ability in the words of a clause: the joints between them, and the steps that hold others ("if
//! ...", "you may ...", "for each ...", "at the beginning of the next end step ..."). What a condition or a choice covers
//! has to show in the words: a later sentence is inside only when it names something that began there.

use serde_json::{Value, json};

use super::clx_groups::{counter, owner_in};
use super::clx_names::{names_player, plain, someone, you};
use super::clx_text::{Doer, Owed, Place, Said, words_of};
use super::clx_toward::{Script, Whole, same_verb};

/// What stands for a step of the last sentence that "when you do" may ask about.
const DONE: &str = "done";

/// What stands for a sacrifice of yours, which "if you do" may ask about without a "may".
const GIVEN: &str = "given";

/// What stands for a "may" among what the last sentence did.
const MAY: &str = "may";

/// The most steps the other writers are asked to word as one.
const RUN: usize = 5;

/// The one entry of an effect or an ability.
pub(super) fn entry(value: &Value) -> Option<(&str, &Value)> {
    let map = value.as_object()?;
    if map.len() != 1 {
        return None;
    }
    map.iter().next().map(|(key, body)| (key.as_str(), body))
}

/// The list under the key, empty when there is none.
pub(super) fn list<'v>(body: &'v Value, key: &str) -> &'v [Value] {
    body.get(key)
        .and_then(Value::as_array)
        .map_or(&[], Vec::as_slice)
}

/// The player under the key, the controller when there is none.
pub(super) fn who(body: &Value, key: &str) -> Value {
    body.get(key).cloned().unwrap_or_else(you)
}

/// Whether the value names `name` anywhere.
fn mentions(value: &Value, name: &Value) -> bool {
    value == name
        || match value {
            Value::Object(map) => map.values().any(|child| mentions(child, name)),
            Value::Array(items) => items.iter().any(|item| mentions(item, name)),
            _ => false,
        }
}

/// The value with every number bound to a name in its place.
fn with_lets(value: &mut Value, lets: &[(String, Value)]) {
    if let Some(name) = value.get("Bound").and_then(Value::as_str)
        && let Some((_, amount)) = lets.iter().find(|(known, _)| known == name)
    {
        *value = amount.clone();
        return;
    }
    match value {
        Value::Object(map) => map.values_mut().for_each(|child| with_lets(child, lets)),
        Value::Array(items) => items.iter_mut().for_each(|item| with_lets(item, lets)),
        _ => {}
    }
}

/// The one step that stands for the steps inside another.
fn stand_in() -> Value {
    json!([{ "Proliferate": {} }])
}

impl Script<'_> {
    /// The places after all the steps.
    pub(super) fn steps(&self, effects: &[Value], place: &Place) -> Vec<Place> {
        let mut rows: Vec<Vec<Place>> = vec![Vec::new(); effects.len() + 1];
        rows[0].push(place.clone());
        for at in 0..effects.len() {
            let mut here = std::mem::take(&mut rows[at]);
            Self::few(&mut here);
            for place in here {
                if !self.work() {
                    return Vec::new();
                }
                if let Some(on) = Self::silent(&effects[at], &place) {
                    rows[at + 1].push(on);
                }
                // A choice is worded where the next step asks for it, never by a step after.
                let asks = |owed: &Owed| {
                    mentions(&effects[at], &json!({ "Bound": owed.name }))
                        || owed
                            .rest
                            .as_ref()
                            .is_some_and(|rest| mentions(&effects[at], &json!({ "Bound": rest })))
                };
                if !place.owed.is_empty() && !place.owed.iter().any(asks) {
                    continue;
                }
                for start in self.joints(&effects[at], &place) {
                    for (count, mut on) in self.run(&effects[at..], &start) {
                        // A choice made before a step that does not name it was made too early for the words.
                        if !on.owed.is_empty() {
                            continue;
                        }
                        on.fresh = false;
                        if let Some(row) = rows.get_mut(at + count) {
                            row.push(on);
                        }
                    }
                }
            }
        }
        let mut last = rows.pop().unwrap_or_default();
        last.retain(|on| !on.fresh || effects.is_empty());
        Self::few(&mut last);
        last
    }

    /// The place after a step no words are for: a name, a number to keep, or a choice a later step says.
    fn silent(effect: &Value, place: &Place) -> Option<Place> {
        let (kind, body) = entry(effect)?;
        let mut on = place.clone();
        match kind {
            "Bind" => {
                if body.as_object()?.len() != 2 {
                    return None;
                }
                let what = plain(&body["what"]);
                let name = json!({ "Bound": body.get("as")? });
                let index = on.find(what, false)?;
                let owner = on.owners.iter().find(|(known, _)| known == what).cloned();
                on.said[index].now.push(name.clone());
                Some(on.owned(&name, owner.as_ref().map(|(_, owner)| owner)))
            }
            "Let" => {
                if body.as_object()?.len() != 2 {
                    return None;
                }
                let mut amount = body.get("amount")?.clone();
                with_lets(&mut amount, &on.lets);
                on.lets.push((body.get("as")?.as_str()?.to_owned(), amount));
                Some(on)
            }
            "Performed" => Some(on),
            "Choose" | "ChooseAtRandom" => {
                let mut owed = Self::owes(body)?;
                owed.random = kind == "ChooseAtRandom";
                on.owed.push(owed);
                Some(on)
            }
            _ => None,
        }
    }

    /// The choice of a `Choose` step.
    fn owes(body: &Value) -> Option<Owed> {
        let fields = body.as_object()?;
        if fields
            .keys()
            .any(|key| !["who", "from", "count", "as", "rest_as"].contains(&key.as_str()))
        {
            return None;
        }
        Some(Owed {
            name: body.get("as")?.as_str()?.to_owned(),
            from: body.get("from")?.clone(),
            count: body.get("count").cloned().unwrap_or(json!(1)),
            who: who(body, "who"),
            may: false,
            random: false,
            rest: body
                .get("rest_as")
                .and_then(Value::as_str)
                .map(str::to_owned),
        })
    }

    /// The places where the next step may begin: after a period, "then", "and" or a comma.
    fn joints(&self, next: &Value, place: &Place) -> Vec<Place> {
        if place.fresh {
            return vec![place.clone()];
        }
        let mut found = Vec::new();
        let inside = place.inner.as_ref().is_none_or(|known| {
            place
                .said
                .iter()
                .flat_map(|said| &said.now)
                .chain(place.said.iter().flat_map(|said| &said.was))
                .any(|name| !known.contains(name) && *name != you() && mentions(next, name))
        });
        if inside {
            for on in self.settled(place) {
                for words in [".", ". then"] {
                    if let Some(mut on) = self.lit(&on, words) {
                        on.doer = None;
                        on.closed = false;
                        on.have = false;
                        // What "if you do" asks about is the sentence just before.
                        if self.lit(&on, "if").is_none() && self.lit(&on, "when").is_none() {
                            on.did.clear();
                        }
                        found.push(on);
                    }
                }
            }
        }
        // "Otherwise, put it into your hand": the step asks whether the card still lies where it was before.
        if place.closed
            && let Some((_, body)) = entry(next)
            && let Some(sel) = body
                .get("what")
                .and_then(|what| what.get("Each")?.as_array())
            && sel.len() == 2
        {
            let mut old = place.clone();
            old.said.clone_from(&place.before);
            let there = old.still(&body["what"]).is_some_and(|name| {
                old.find(name, false).is_some() && place.find(name, false).is_none()
            });
            if there {
                for words in [". otherwise ,", ". if you don't ,"] {
                    if let Some(mut on) = self.lit(&old, words) {
                        on.doer = None;
                        on.have = false;
                        found.push(on);
                    }
                }
            }
        }
        if !place.closed {
            for words in [
                ", then",
                ", and then",
                "and then",
                ", and",
                "and",
                ",",
                "then",
            ] {
                found.extend(self.lit(place, words));
            }
        }
        found
    }

    /// The places after the first step, or after several said as one, with how many that were.
    fn run(&self, effects: &[Value], place: &Place) -> Vec<(usize, Place)> {
        let mut effects = effects.to_vec();
        if !place.lets.is_empty() {
            for step in &mut effects {
                with_lets(step, &place.lets);
            }
        }
        let effects = effects.as_slice();
        let place = &Place {
            by_name: false,
            ..place.clone()
        };
        let mut found: Vec<(usize, Place)> = Vec::new();
        let Some((kind, body)) = effects.first().and_then(entry) else {
            return found;
        };
        // "You may put a creature card from your hand onto the battlefield": the choice may take none.
        let maybe = place.owed.iter().any(|owed| {
            !owed.may
                && owed.count.get("min") == Some(&json!(0))
                && mentions(&effects[0], &json!({ "Bound": owed.name }))
        });
        if maybe {
            let chooser = place
                .owed
                .iter()
                .find(|owed| !owed.may)
                .map(|owed| owed.who.clone());
            for mut on in chooser.map_or_else(Vec::new, |who| self.may(&who, place)) {
                on.owed.iter_mut().for_each(|owed| owed.may = true);
                for (count, mut on) in self.run(effects, &on) {
                    on.closed = true;
                    on.have = false;
                    found.push((count, on));
                }
            }
        }
        let one = match kind {
            "If" => self.if_step(body, place),
            "May" => self.may_step(body, place),
            "Pay" => self.pay_step(&effects[0], body, place),
            "RepeatEach" => self.each_step(&effects[0], body, place),
            "DelayedTrigger" => self.later_step(&effects[0], body, place),
            "Reflexive" => self.when_step(body, place),
            "Together" => self.together(body, place),
            "Choose" => self.choose_step(body, place),
            "Sacrifice" => self.sacrifice(body, place),
            "Shuffle" => self.shuffle(body, place),
            "Search" => self.search(body, place),
            "Reveal" => self.show_hand(body, place),
            "Modal" => self.modal(body, place),
            "Continuous" => self.step_changes(body, place),
            "R6602CreateAttached" => self.role_step(body, place),
            "Discard" => {
                let mut found = self.taken(body, place);
                found.extend(self.up_to(body, place));
                found
            }
            _ => Vec::new(),
        };
        found.extend(one.into_iter().map(|on| (1, on)));
        if let Some(both) = Self::either(effects) {
            found.extend(self.if_step(&both, place).into_iter().map(|on| (2, on)));
        }
        if Self::populates(effects) {
            for mut on in self.doing(&you(), "populate", place) {
                on.did.push(DONE.to_owned());
                found.push((2, on));
            }
        }
        if kind == "LookAtTop" {
            found.extend(self.look(effects, place));
        }
        if kind == "Move" {
            found.extend(self.move_step(effects, place));
        }
        for count in 1..=RUN.min(effects.len()) {
            let steps = &effects[..count];
            // "When you do" asks about the step before it alone, which the other writers leave open.
            if count > 1
                && steps[count - 1].get("Reflexive").is_some()
                && steps[count - 2].get("If").is_some()
            {
                break;
            }
            if Self::too_early(steps) {
                break;
            }
            // A name the last of them would leave unsaid is no wording of theirs.
            let bare = Self::unnamed(steps);
            for on in self.step_leaf(bare.as_deref().unwrap_or(steps), place) {
                found.push((count, Self::told(steps, on)));
            }
            for (who, on) in self.doers(steps, place) {
                for on in self.step_by(bare.as_deref().unwrap_or(steps), &who, &on) {
                    found.push((count, Self::told(steps, on)));
                }
            }
        }
        found
    }

    /// Whether a choice is made before a step that does not ask for it: the other writers may word it where it is used.
    fn too_early(steps: &[Value]) -> bool {
        steps.windows(2).any(|pair| {
            let Some(("Choose" | "ChooseAtRandom", body)) = entry(&pair[0]) else {
                return false;
            };
            let asks = body
                .get("as")
                .is_some_and(|name| mentions(&pair[1], &json!({ "Bound": name })));
            let silent = entry(&pair[1]).is_some_and(|(kind, _)| {
                matches!(kind, "Choose" | "ChooseAtRandom" | "Bind" | "Let")
            });
            !asks && !silent
        })
    }

    /// The steps without the names only later steps use, when they have any: they change no word.
    fn unnamed(steps: &[Value]) -> Option<Vec<Value>> {
        let mut steps = steps.to_vec();
        let mut changed = false;
        for at in 0..steps.len() {
            let Some((kind, body)) = entry(&steps[at]) else {
                continue;
            };
            let optional = matches!(
                kind,
                "CreateToken"
                    | "Exile"
                    | "Move"
                    | "Destroy"
                    | "Sacrifice"
                    | "Discard"
                    | "Mill"
                    | "Tap"
                    | "Untap"
            );
            let Some(name) = body.get("as").and_then(Value::as_str).filter(|_| optional) else {
                continue;
            };
            let (kind, name) = (kind.to_owned(), name.to_owned());
            let used = steps
                .iter()
                .any(|step| step.to_string().contains(&format!("\"Bound\":\"{name}")));
            if !used && let Some(fields) = steps[at][&kind].as_object_mut() {
                fields.remove("as");
                changed = true;
            }
        }
        changed.then_some(steps)
    }

    /// "Target opponent reveals their hand": the hand is what "from it" means after.
    fn show_hand(&self, body: &Value, place: &Place) -> Vec<Place> {
        let mut found = Vec::new();
        let sel = list(&body["what"], "Each");
        let (true, Some(owner)) = (
            sel.len() == 2 && body["what"]["Each"].is_array(),
            owner_in(sel),
        ) else {
            return found;
        };
        if !sel.contains(&json!({ "In": "Hand" })) || Self::fields(body, &["what"]).is_none() {
            return found;
        }
        for on in self.doing(owner, "reveal", place) {
            for on in self.owner(owner, &on) {
                if let Some(on) = self.lit(&on, "hand") {
                    found.push(on.saying(Said {
                        now: vec![json!({ "Hand": owner })],
                        was: Vec::new(),
                        nouns: Vec::new(),
                        many: false,
                        player: false,
                    }));
                }
            }
        }
        found
    }

    /// "You choose a nonland card from it. That player discards that card".
    fn taken(&self, body: &Value, place: &Place) -> Vec<Place> {
        let known = ["who", "filter", "by", "as"];
        if Self::fields(body, &known).is_none() || body.get("by") != Some(&you()) {
            return Vec::new();
        }
        let owner = who(body, "who");
        let hand = json!({ "Hand": owner });
        let mut found = Vec::new();
        for on in self.doing(&you(), "choose", place) {
            for (on, nouns) in self.of_hand(list(body, "filter"), &hand, &on) {
                let name = json!({ "Bound": body.get("as").cloned().unwrap_or(json!("?taken")) });
                let on = on.owned(&name, Some(&owner)).saying(Said {
                    now: vec![name.clone()],
                    was: Vec::new(),
                    nouns,
                    many: false,
                    player: false,
                });
                for joint in [".", ", then", "and"] {
                    let Some(mut on) = self.lit(&on, joint) else {
                        continue;
                    };
                    on.doer = None;
                    for on in self.doing(&owner, "discard", &on) {
                        for (on, _) in self.object(&name, &on) {
                            let step = json!({ "Discard": body });
                            found.push(Self::told(std::slice::from_ref(&step), on));
                        }
                    }
                }
            }
        }
        found
    }

    /// "A creature card from it", of the hand a step before revealed.
    pub(super) fn of_hand(
        &self,
        sel: &[Value],
        hand: &Value,
        place: &Place,
    ) -> Vec<(Place, Vec<String>)> {
        if Self::only(hand, place).is_none() {
            return Vec::new();
        }
        let mut card = sel.to_vec();
        card.push(json!({ "In": "Pile" }));
        self.one_of(&card, false, place)
            .into_iter()
            .filter_map(|(on, nouns)| self.lit(&on, "from it").map(|on| (on, nouns)))
            .collect()
    }

    /// "Look at the top four cards of your library", "that player reveals the top card of their library".
    fn look(&self, effects: &[Value], place: &Place) -> Vec<(usize, Place)> {
        let mut found = Vec::new();
        let body = &effects[0]["LookAtTop"];
        if Self::fields(body, &["who", "count", "as"]).is_none() {
            return found;
        }
        let owner = who(body, "who");
        let name = json!({ "Bound": body["as"] });
        let count = body.get("count").cloned().unwrap_or(json!(1));
        let revealed = effects.get(1) == Some(&json!({ "Reveal": { "what": name } }));
        let mut starts = Vec::new();
        for on in self.doing(&you(), "look", place) {
            starts.extend(self.lit(&on, "at").map(|on| (1, on)));
        }
        if revealed {
            for doer in [you(), owner.clone()] {
                starts.extend(
                    self.doing(&doer, "reveal", place)
                        .into_iter()
                        .map(|on| (2, on)),
                );
                if owner == you() {
                    break;
                }
            }
        }
        for (steps, on) in starts {
            let Some(on) = self.lit(&on, "the top") else {
                continue;
            };
            let counted: Vec<Place> = if count == json!(1) {
                self.lit(&on, "card of").into_iter().collect()
            } else {
                let after = self.number(&count, &on);
                after
                    .iter()
                    .filter_map(|on| self.lit(on, "cards of"))
                    .collect()
            };
            for on in counted {
                for on in self.owner(&owner, &on) {
                    if let Some(on) = self.lit(&on, "library") {
                        let mut on = Self::told(&effects[..1], on);
                        if steps == 2
                            && let Some(said) = on.said.last_mut()
                        {
                            said.nouns.push("revealed card".to_owned());
                        }
                        found.push((steps, on));
                    }
                }
            }
        }
        found
    }

    /// "Search your library for a creature card", "search target opponent's library for ... , reveal it".
    fn search(&self, body: &Value, place: &Place) -> Vec<Place> {
        let known = ["who", "of", "filter", "count", "reveal", "as"];
        if Self::fields(body, &known).is_none() {
            return Vec::new();
        }
        let searcher = who(body, "who");
        let of = body.get("of").cloned().unwrap_or_else(|| searcher.clone());
        let filter = list(body, "filter");
        let count = body.get("count").cloned();
        let one = count.is_none();
        let name = json!({ "Bound": body["as"] });
        let mut found = Vec::new();
        for on in self.doing(&searcher, "search", place) {
            for on in self.owner(&of, &on) {
                let Some(on) = self.lit(&on, "library for") else {
                    continue;
                };
                let mut card = filter.to_vec();
                card.push(json!({ "In": "Pile" }));
                let heads: Vec<(Place, Vec<String>, bool)> = if one {
                    self.one_of(&card, false, &on)
                        .into_iter()
                        .map(|(on, nouns)| (on, nouns, false))
                        .collect()
                } else {
                    self.how_many(count.as_ref(), &on)
                        .into_iter()
                        .flat_map(|(on, many)| {
                            self.group(&card, many, &on)
                                .into_iter()
                                .map(move |(on, nouns)| (on, nouns, many))
                        })
                        .collect()
                };
                for (on, nouns, many) in heads {
                    let on = on.owned(&name, Some(&of)).saying(Said {
                        now: vec![name.clone()],
                        was: Vec::new(),
                        nouns,
                        many,
                        player: false,
                    });
                    if body.get("reveal").is_none() {
                        found.push(on);
                        continue;
                    }
                    for joint in [
                        ", reveal",
                        "and reveal",
                        ". reveal",
                        ", reveals",
                        "and reveals",
                    ] {
                        if let Some(on) = self.lit(&on, joint) {
                            found.extend(self.object(&name, &on).into_iter().map(|(on, _)| on));
                        }
                    }
                }
            }
        }
        found
    }

    /// "Choose one —" and a line for each mode, the header from the other writers. A mode has its own targets, and
    /// nothing named in one is known in the next.
    fn modal(&self, body: &Value, place: &Place) -> Vec<Place> {
        let mut frame = body.clone();
        let modes = list(body, "modes");
        let known = [
            "modes",
            "choose",
            "repeat",
            "at_random",
            "once_each_turn",
            "once_ever",
        ];
        if Self::fields(body, &known).is_none()
            || !self.targets.is_empty()
            || !place.owed.is_empty()
        {
            return Vec::new();
        }
        let plain = (0..modes.len())
            .map(|at| json!({ "effects": [{ "GainLife": { "amount": 31 + at } }] }));
        frame["modes"] = plain.collect();
        let mut ends: Vec<Place> = Vec::new();
        for words in self
            .leaf(&json!({ "Spell": { "effects": [{ "Modal": frame }] } }))
            .iter()
        {
            let head = words.iter().position(|word| word == "•").unwrap_or(0);
            if let Some(on) = self
                .lit(place, &words[..head].join(" "))
                .filter(|_| head > 0)
                && !ends.iter().any(|known| known.at == on.at)
            {
                ends.push(on);
            }
        }
        for (index, mode) in modes.iter().enumerate() {
            if Self::fields(mode, &["label", "targets", "effects"]).is_none() {
                return Vec::new();
            }
            let mut next: Vec<Place> = Vec::new();
            for end in &ends {
                let marks: &[&str] = if index == 0 {
                    &["•"]
                } else {
                    &[". •", "•"]
                };
                for on in marks.iter().filter_map(|mark| self.lit(end, mark)) {
                    let on = match mode.get("label").and_then(Value::as_str) {
                        Some(label) => self.lit(&on, &format!("{} —", words_of(label).join(" "))),
                        None => Some(on),
                    };
                    let Some(on) = on else { continue };
                    let start = Place {
                        said: place.said.clone(),
                        x: place.x.clone(),
                        ..Place::start(on.at)
                    };
                    for on in self.body(mode, &start) {
                        if !next.iter().any(|known| known.at == on.at) {
                            next.push(on);
                        }
                    }
                }
            }
            ends = next;
        }
        ends.into_iter()
            .map(|on| Place {
                at: on.at,
                closed: true,
                ..place.clone()
            })
            .collect()
    }

    /// "Populate": a creature token chosen and copied (CR 701.36).
    fn populates(effects: &[Value]) -> bool {
        let (Some(choose), Some(create)) = (effects.first(), effects.get(1)) else {
            return false;
        };
        let name = &choose["Choose"]["as"];
        *choose
            == json!({ "Choose": {
                "from": { "Each": [{ "Type": "Creature" }, "Token", { "ControlledBy": "You" }] },
                "as": name,
            } })
            && *create
                == json!({ "CreateToken": { "token": { "CopyOf": { "of": { "Bound": name } } } } })
    }

    /// Two conditions in a row, the second true just when the first is not, as one with "otherwise".
    fn either(effects: &[Value]) -> Option<Value> {
        let (first, second) = (effects.first()?.get("If")?, effects.get(1)?.get("If")?);
        if first.get("otherwise").is_some() || second.get("otherwise").is_some() {
            return None;
        }
        let (yes, no) = (first.get("condition")?, second.get("condition")?);
        let count = |condition: &Value| {
            let fields = condition.get("CountOf")?;
            Some((
                fields.get("subject")?.clone(),
                fields.get("selector")?.clone(),
                fields.get("op")?.as_str()?.to_owned(),
                fields.get("right")?.as_i64()?,
            ))
        };
        let opposite = no.get("Not") == Some(yes)
            || match (count(yes), count(no)) {
                (Some((a, sel, op, one)), Some((b, other, not, zero))) => {
                    a == b
                        && sel == other
                        && one == 1
                        && matches!(op.as_str(), "Ge" | "Eq")
                        && ((not == "Eq" && zero == 0) || (not == "Lt" && zero == 1))
                }
                _ => false,
            };
        // The first case must leave alone what the second condition asks about, or the second its steps.
        let then = json!(first.get("then")?);
        let subject = yes
            .get("CountOf")
            .or_else(|| yes.get("Matches"))?
            .get("subject")?
            .clone();
        let quiet = ![
            "\"Move\"",
            "\"Exile\"",
            "\"Destroy\"",
            "\"Sacrifice\"",
            "\"Continuous\"",
            "\"Tap\"",
            "\"Untap\"",
        ]
        .iter()
        .any(|kind| then.to_string().contains(kind));
        let guarded = list(second, "then").iter().all(|step| {
            entry(step).is_some_and(|(_, body)| {
                list(&body["what"], "Each").contains(&json!({ "Is": subject }))
                    && body["what"].to_string().contains("\"In\"")
            })
        });
        (opposite && (quiet || guarded))
            .then(|| json!({ "condition": yes, "then": then, "otherwise": second["then"] }))
    }

    /// The other players who can be said to do these steps: who chooses what they name, or who does them already.
    fn doers(&self, steps: &[Value], place: &Place) -> Vec<(Value, Place)> {
        let chooser = place
            .owed
            .iter()
            .find(|owed| {
                steps
                    .iter()
                    .any(|step| mentions(step, &json!({ "Bound": owed.name })))
            })
            .map(|owed| owed.who.clone())
            .filter(|who| *who != you());
        let mut found = Vec::new();
        if let Some(who) = chooser {
            if let Some(doer) = place.doer.as_ref().filter(|doer| doer.who == who) {
                found.push((doer.who.clone(), place.clone()));
            }
            for (mut on, bare) in self.player(&who, place) {
                on.doer = Some(Doer {
                    who: who.clone(),
                    bare,
                });
                found.push((who.clone(), on));
            }
        }
        found
    }

    /// What the steps named and moved, as the clause may name it after.
    #[allow(clippy::too_many_lines)]
    pub(super) fn told(steps: &[Value], mut place: Place) -> Place {
        for step in steps {
            let Some((kind, body)) = entry(step) else {
                continue;
            };
            if kind == "If" {
                place.did.clear();
                continue;
            }
            let new = body.get("as").and_then(Value::as_str);
            // What a step makes without a name is still the last thing named.
            let name = new.map_or_else(
                || {
                    matches!(
                        kind,
                        "CreateToken"
                            | "R6602CreateAttached"
                            | "Search"
                            | "RevealUntil"
                            | "ExileTop"
                            | "LookAtTop"
                    )
                    .then(|| json!({ "Unnamed": kind }))
                },
                |name| Some(json!({ "Bound": name })),
            );
            place.did.push(DONE.to_owned());
            if kind == "Sacrifice" && who(body, "who") == you() {
                place.did.push(GIVEN.to_owned());
            }
            place.did.extend(new.map(str::to_owned));
            if let Some(shown) = body.get("revealed_as") {
                let shown = json!({ "Bound": shown });
                place = place.owned(&shown, Some(&who(body, "who"))).saying(Said {
                    now: vec![shown],
                    was: Vec::new(),
                    nouns: vec![
                        "rest".to_owned(),
                        "card".to_owned(),
                        "revealed card".to_owned(),
                    ],
                    many: true,
                    player: false,
                });
            }
            let gone = matches!(kind, "Exile" | "Move" | "Destroy" | "Sacrifice" | "Discard");
            if let Some(what) = body.get("what").or_else(|| body.get("on"))
                && let Some(index) = place.find(plain(what), false)
            {
                let old = plain(what).clone();
                let owner = place
                    .owners
                    .iter()
                    .find(|(known, _)| *known == old)
                    .map_or_else(|| json!({ "OwnerOf": old }), |(_, owner)| owner.clone());
                let said = &mut place.said[index];
                if gone {
                    let now = std::mem::take(&mut said.now);
                    for name in now {
                        if !said.was.contains(&name) {
                            said.was.push(name);
                        }
                    }
                    if !said.nouns.iter().any(|noun| noun == "card") {
                        said.nouns.push("card".to_owned());
                    }
                    let done = done(kind);
                    if !done.is_empty() {
                        said.nouns.push(format!("{done} card"));
                    }
                }
                if let Some(name) = name {
                    said.now.push(name.clone());
                    place = place.owned(&name, Some(&owner));
                }
                continue;
            }
            let Some(name) = name else {
                continue;
            };
            let many = |count: Option<&Value>| match count {
                None => false,
                Some(count) => *count != json!(1) && count.get("max") != Some(&json!(1)),
            };
            let (nouns, several, owner): (Vec<String>, bool, Option<Value>) = match kind {
                "CreateToken" | "R6602CreateAttached" => {
                    let mut nouns = vec!["token".to_owned(), "permanent".to_owned()];
                    if let Some(custom) = body["token"].get("Custom") {
                        for word in list(custom, "types").iter().chain(list(custom, "subtypes")) {
                            nouns.extend(word.as_str().map(str::to_lowercase));
                        }
                    } else if let Some(name) = body["token"].get("Named").and_then(Value::as_str) {
                        nouns.extend(["artifact".to_owned(), name.to_lowercase()]);
                    } else {
                        nouns.push("creature".to_owned());
                    }
                    (nouns, many(body.get("count")), None)
                }
                "Exile" | "Move" | "Destroy" | "Tap" | "Untap" => {
                    let sel = list(&body["what"], "Each");
                    let mut nouns = vec!["card".to_owned()];
                    if !done(kind).is_empty() {
                        nouns.push(format!("{} card", done(kind)));
                    }
                    for item in sel {
                        nouns.extend(
                            item.get("Type")
                                .and_then(Value::as_str)
                                .map(str::to_lowercase),
                        );
                    }
                    let top = sel.iter().any(|item| {
                        matches!(item.as_str(), Some("TopOfLibrary" | "BottomOfLibrary"))
                    });
                    let several = body["what"].get("Each").is_some() && !top;
                    (nouns, several, owner_in(sel).cloned())
                }
                "Choose" | "ChooseAtRandom" => {
                    let sel = list(&body["from"], "Each");
                    let mut nouns = vec!["card".to_owned(), "permanent".to_owned()];
                    for item in sel {
                        nouns.extend(
                            item.get("Type")
                                .and_then(Value::as_str)
                                .map(str::to_lowercase),
                        );
                    }
                    if names_player(&body["from"]) {
                        place = place.saying(someone(&name, "player", false));
                        continue;
                    }
                    (nouns, many(body.get("count")), owner_in(sel).cloned())
                }
                "Mill" | "LookAtTop" | "RevealTop" | "ExileTop" | "Discard" | "Search" | "Draw"
                | "Sacrifice" | "DiscardRandom" | "RevealUntil" => {
                    let mut nouns = vec!["card".to_owned()];
                    let done = done(kind);
                    if !done.is_empty() {
                        nouns.push(format!("{done} card"));
                    }
                    for item in list(body, "filter") {
                        nouns.extend(
                            item.get("Type")
                                .or_else(|| item.get("Subtype"))
                                .and_then(Value::as_str)
                                .map(str::to_lowercase),
                        );
                    }
                    if kind == "Sacrifice" {
                        nouns.push("permanent".to_owned());
                        let kinds: Vec<String> = nouns
                            .iter()
                            .map(|noun| format!("sacrificed {noun}"))
                            .collect();
                        nouns.extend(kinds);
                    }
                    let owner = body.get("of").cloned().unwrap_or_else(|| who(body, "who"));
                    (nouns, many(body.get("count")), Some(owner))
                }
                _ => continue,
            };
            place = place.owned(&name, owner.as_ref()).saying(Said {
                now: vec![name.clone()],
                was: Vec::new(),
                nouns,
                many: several,
                player: false,
            });
        }
        place
    }

    /// The places after who does a step and its verb.
    pub(super) fn doing(&self, who: &Value, verb: &str, place: &Place) -> Vec<Place> {
        let mut found = Vec::new();
        let third = match verb {
            "have" => "has".to_owned(),
            _ => format!("{verb}s"),
        };
        let mut took = |on: &Place, bare: bool| {
            let here = self.words.get(on.at);
            let fits = here.is_some_and(|here| {
                if bare {
                    here == verb
                } else {
                    *here == third && same_verb(verb, here)
                }
            });
            if fits {
                let mut on = on.on(1);
                on.doer = Some(Doer {
                    who: who.clone(),
                    bare,
                });
                found.push(on);
            }
        };
        let doer = place.doer.as_ref();
        if let Some(doer) = doer.filter(|doer| doer.who == *who) {
            took(place, doer.bare);
        }
        if *who == you() && doer.is_none() {
            took(place, true);
        }
        for (on, bare) in self.player(who, place) {
            took(&on, bare || on.have);
        }
        found
    }

    /// "You may", "that player may", or "may" of who does the sentence; with "have" for what others do.
    fn may(&self, who: &Value, place: &Place) -> Vec<Place> {
        let mut starts = Vec::new();
        if place.doer.as_ref().is_some_and(|doer| doer.who == *who) {
            starts.push(place.clone());
        }
        starts.extend(self.player(who, place).into_iter().map(|(on, _)| on));
        let mut found = Vec::new();
        for on in starts {
            let Some(mut on) = self.lit(&on, "may") else {
                continue;
            };
            on.doer = Some(Doer {
                who: who.clone(),
                bare: true,
            });
            if let Some(mut have) = self.lit(&on, "have") {
                have.have = true;
                have.doer = None;
                found.push(have);
            }
            found.push(on);
        }
        found
    }

    /// The names known here.
    fn known(place: &Place) -> Vec<Value> {
        place
            .said
            .iter()
            .flat_map(|said| said.now.iter().chain(&said.was))
            .cloned()
            .collect()
    }

    /// The places after the steps inside a condition or a choice that began at `place`.
    pub(super) fn inside(&self, effects: &[Value], place: &Place) -> Vec<Place> {
        let mut start = place.clone();
        start.fresh = true;
        start.closed = false;
        start.inner = Some(Self::known(place));
        let mut found = self.steps(effects, &start);
        for on in &mut found {
            on.inner.clone_from(&place.inner);
            on.did.clear();
            on.before.clone_from(&place.said);
            on.closed = true;
            on.fresh = false;
        }
        found
    }

    /// "If you do": the condition is whether the sentence before did anything; whether it asks for that or for nothing.
    fn did(condition: &Value, place: &Place) -> Option<bool> {
        if condition == "Performed" {
            return place
                .did
                .iter()
                .any(|did| did == MAY || did == GIVEN)
                .then_some(true);
        }
        if let Some(not) = condition.get("Not") {
            return Self::did(not, place).map(|yes| !yes);
        }
        let count = condition.get("CountOf")?;
        let bound = count.get("subject")?.get("Bound")?.as_str()?;
        if !list(count, "selector").is_empty() || !place.did.iter().any(|did| did == bound) {
            return None;
        }
        match (count.get("op")?.as_str()?, count.get("right")?.as_i64()?) {
            ("Ge" | "Eq", 1) => Some(true),
            ("Eq", 0) | ("Lt", 1) => Some(false),
            _ => None,
        }
    }

    /// An `If`: before its steps or, with nothing for the other case, after them.
    fn if_step(&self, body: &Value, place: &Place) -> Vec<Place> {
        let Some(fields) = Self::fields(body, &["condition", "then", "otherwise"]) else {
            return Vec::new();
        };
        let (Some(condition), then, otherwise) = (
            fields.get("condition"),
            list(body, "then"),
            list(body, "otherwise"),
        ) else {
            return Vec::new();
        };
        let mut starts = Vec::new();
        if let Some(on) = self.lit(place, "if") {
            for mut on in self.condition(condition, &on) {
                on.doer = None;
                starts.extend(self.lit(&on, ","));
            }
        }
        if let Some(yes) = Self::did(condition, place) {
            let all = if yes {
                ["if you do ,", "if they do ,", "if that player does ,"]
            } else {
                [
                    "if you don't ,",
                    "if they don't ,",
                    "if that player doesn't ,",
                ]
            };
            starts.extend(all.iter().filter_map(|words| self.lit(place, words)));
        }
        let mut found = Vec::new();
        for on in starts {
            for on in self.inside(then, &on) {
                if otherwise.is_empty() {
                    found.push(on);
                    continue;
                }
                for settled in self.settled(&on) {
                    if let Some(mut other) = self.lit(&settled, ". otherwise ,") {
                        other.doer = None;
                        other.said.clone_from(&place.said);
                        found.extend(self.inside(otherwise, &other));
                    }
                }
            }
        }
        if otherwise.is_empty() && !place.closed {
            for on in self.inside(then, place) {
                if let Some(on) = self.lit(&on, "if") {
                    found.extend(self.condition(condition, &on));
                }
            }
        }
        found
    }

    /// A `May`.
    fn may_step(&self, body: &Value, place: &Place) -> Vec<Place> {
        if Self::fields(body, &["who", "effects"]).is_none() {
            return Vec::new();
        }
        let mut found = Vec::new();
        for on in self.may(&who(body, "who"), place) {
            for mut on in self.inside(list(body, "effects"), &on) {
                on.have = place.have;
                on.did.push(MAY.to_owned());
                found.push(on);
            }
        }
        found
    }

    /// The words of a step around the steps it holds, from the other writers: `frame` has the one step that stands for
    /// them, and `inner` follows the clause through them.
    pub(super) fn around(
        &self,
        frame: &Value,
        place: &Place,
        inner: &dyn Fn(&Place) -> Vec<Place>,
    ) -> Vec<Place> {
        let mut found = Vec::new();
        let Some(stood) = self.stood(std::slice::from_ref(frame), place, Whole::Said) else {
            return found;
        };
        for (mut head, tail) in self.frames(&stood) {
            if head.last().is_some_and(|word| word == "you") {
                head.pop();
            }
            for start in self.follow(&head, &stood, place, !head.is_empty()) {
                if head.is_empty() {
                    if self.words.get(start.at).is_some_and(|word| word == "if") {
                        continue;
                    }
                } else if start.at == place.at {
                    continue;
                }
                for on in inner(&start) {
                    found.extend(self.follow(&tail, &stood, &on, false));
                }
            }
            if found.len() > 40 {
                break;
            }
        }
        Self::few(&mut found);
        found
    }

    /// A `Pay`: "you may pay {2}. If you do, ...", "... unless that player pays {2}".
    fn pay_step(&self, step: &Value, body: &Value, place: &Place) -> Vec<Place> {
        let (paid, unpaid) = (list(body, "paid"), list(body, "unpaid"));
        let mut frame = step.clone();
        let mut found = Vec::new();
        if paid.is_empty() && !unpaid.is_empty() {
            frame["Pay"]["unpaid"] = stand_in();
            return self.around(&frame, place, &|on| self.inside(unpaid, on));
        }
        if let [one] = paid
            && let Some(("Reflexive", when)) = entry(one)
        {
            frame["Pay"]["paid"] = json!([{ "Reflexive": { "effects": stand_in() } }]);
            found.extend(self.around(&frame, place, &|on| self.reflexive(when, on)));
        } else {
            frame["Pay"]["paid"] = stand_in();
            if let Some(frame) = frame["Pay"].as_object_mut() {
                frame.remove("unpaid");
            }
            found.extend(self.around(&frame, place, &|on| {
                let mut on = on.clone();
                on.doer = None;
                self.inside(paid, &on)
            }));
        }
        if unpaid.is_empty() {
            return found;
        }
        let mut all = Vec::new();
        for on in found {
            for words in [
                ". otherwise ,",
                ". if you don't ,",
                ". if they don't ,",
                ". if that player doesn't ,",
            ] {
                if let Some(mut on) = self.lit(&on, words) {
                    on.doer = None;
                    all.extend(self.inside(unpaid, &on));
                }
            }
        }
        all
    }

    /// The steps of a `Reflexive` after "when you do,", with its own targets.
    fn reflexive(&self, body: &Value, place: &Place) -> Vec<Place> {
        if Self::fields(body, &["targets", "effects", "if"]).is_none() {
            return Vec::new();
        }
        let mut starts = Vec::new();
        match body.get("if") {
            Some(condition) => {
                if let Some(on) = self.lit(place, "if") {
                    for on in self.condition(condition, &on) {
                        starts.extend(self.lit(&on, ","));
                    }
                }
            }
            None => starts.push(place.clone()),
        }
        let targets = list(body, "targets");
        let mut found = Vec::new();
        for mut on in starts {
            on.doer = None;
            if targets.is_empty() {
                found.extend(self.inside(list(body, "effects"), &on));
                continue;
            }
            let outer = on.clone();
            for said in &mut on.said {
                for name in said.now.iter_mut().chain(&mut said.was) {
                    if name.get("Target").is_some() {
                        *name = json!({ "Outer": name.clone() });
                    }
                }
            }
            let script = self.with_targets(targets);
            for mut on in script.inside(list(body, "effects"), &on) {
                let all =
                    (0..targets.len()).all(|at| on.find(&json!({ "Target": at }), true).is_some());
                if all {
                    on.said.clone_from(&outer.said);
                    found.push(on);
                }
            }
        }
        found
    }

    /// A `Reflexive` after a step: "when you do, ...".
    fn when_step(&self, body: &Value, place: &Place) -> Vec<Place> {
        if place.did.is_empty() {
            return Vec::new();
        }
        self.lit(place, "when you do ,")
            .map_or_else(Vec::new, |on| self.reflexive(body, &on))
    }

    /// A `DelayedTrigger`.
    fn later_step(&self, step: &Value, body: &Value, place: &Place) -> Vec<Place> {
        let mut frame = step.clone();
        frame["DelayedTrigger"]["effects"] = stand_in();
        if let Some(fields) = frame["DelayedTrigger"].as_object_mut() {
            fields.remove("targets");
        }
        let mut inner = body.clone();
        if let Some(fields) = inner.as_object_mut() {
            fields.retain(|key, _| key == "targets" || key == "effects");
        }
        let when = body.get("when").cloned().unwrap_or_default();
        let steps = |on: &Place| {
            let mut on = on.clone();
            on.doer = None;
            // The later event takes the names of the first, whose objects keep those they were bound to.
            for said in Self::event(&when) {
                for old in &mut on.said {
                    old.now.retain(|name| !said.now.contains(name));
                }
                let step = when.get("StepBegins").is_some();
                if !step {
                    on = on.saying(said);
                }
            }
            self.reflexive(&inner, &on)
        };
        let found = self.around(&frame, place, &steps);
        // "Exile those tokens when ~ leaves the battlefield".
        let mut found = found;
        if found.is_empty()
            && Self::fields(body, &["when", "effects"]).is_some()
            && self.lit(place, "when").is_none()
        {
            let stood = self.stood(std::slice::from_ref(&frame), place, Whole::Said);
            for (mut head, tail) in stood
                .as_ref()
                .map_or_else(Vec::new, |stood| self.frames(stood))
            {
                if !tail.is_empty() || head.pop().is_none_or(|word| word != ",") {
                    continue;
                }
                if head.first().is_none_or(|word| word != "when") {
                    continue;
                }
                for on in self.inside(list(body, "effects"), place) {
                    if let Some(stood) = &stood {
                        found.extend(self.follow(&head, stood, &on, false));
                    }
                }
            }
        }
        let turn = body.get("this_turn") == Some(&json!(true));
        let known = ["when", "this_turn", "once", "targets", "effects"];
        if !found.is_empty() || !turn || Self::fields(body, &known).is_none() {
            return found;
        }
        // The event as a trigger of its own, with "this turn" at its end.
        let word = if body.get("once") == Some(&json!(false)) {
            "whenever"
        } else {
            "when"
        };
        if self.lit(place, word).is_none() {
            return found;
        }
        let trigger = json!({ "when": when, "effects": stand_in() });
        let mut stoods = Self::stood_events(&trigger, place);
        stoods.push(Self::stood_whole(&json!({ "Triggered": trigger })));
        let mut found = Vec::new();
        for stood in stoods {
            for (mut head, tail) in self.frames(&stood) {
                if !tail.is_empty() || head.last().is_none_or(|word| word != ",") {
                    continue;
                }
                head.pop();
                let Some((first, head)) = head.split_first() else {
                    continue;
                };
                if first != "when" && first != "whenever" {
                    continue;
                }
                for on in self.follow(head, &stood, &place.on(1), false) {
                    if let Some(on) = self.lit(&on, "this turn ,") {
                        found.extend(steps(&on));
                    }
                }
            }
        }
        Self::few(&mut found);
        found
    }

    /// A `RepeatEach`: "each player ...", "for each opponent, ...", "for each creature you control, ...".
    fn each_step(&self, step: &Value, body: &Value, place: &Place) -> Vec<Place> {
        let Some(fields) = Self::fields(body, &["over", "as", "effects"]) else {
            return Vec::new();
        };
        let (Some(over), Some(bound)) = (fields.get("over"), fields.get("as")) else {
            return Vec::new();
        };
        let name = json!({ "Bound": bound });
        let effects = list(body, "effects");
        let mut found = Vec::new();
        let mut starts = Vec::new();
        if names_player(over) {
            for (mut on, bare) in self.player(over, place) {
                let Some(said) = on.said.last_mut() else {
                    continue;
                };
                said.now = vec![name.clone()];
                on.doer = Some(Doer {
                    who: name.clone(),
                    bare,
                });
                starts.push(on);
            }
            for (words, noun) in [
                ("for each opponent ,", "opponent"),
                ("for each player ,", "player"),
            ] {
                let fits = (*over == json!("Opponents")) == (noun == "opponent")
                    && (*over == json!("Opponents") || *over == json!("EachPlayer"));
                if fits && let Some(mut on) = self.lit(place, words) {
                    on.doer = None;
                    starts.push(on.saying(someone(&name, noun, false)));
                }
            }
        } else if let Some(on) = self.lit(place, "for each") {
            if let Some(sel) = over.get("Each").and_then(Value::as_array) {
                for (on, nouns) in self.group(sel, false, &on) {
                    if let Some(mut on) = self.lit(&on, ",") {
                        on.doer = None;
                        starts.push(on.owned(&name, owner_in(sel)).saying(Said {
                            now: vec![name.clone()],
                            was: Vec::new(),
                            nouns,
                            many: false,
                            player: false,
                        }));
                    }
                }
            }
            if let Some(index) = place.find(plain(over), false)
                && place.said[index].many
            {
                for words in [
                    "of them ,",
                    "of those cards ,",
                    "of those creatures ,",
                    "card exiled this way ,",
                ] {
                    if let Some(mut on) = self.lit(&on, words) {
                        on.doer = None;
                        let nouns = place.said[index].nouns.clone();
                        starts.push(on.saying(Said {
                            now: vec![name.clone()],
                            was: Vec::new(),
                            nouns,
                            many: false,
                            player: place.said[index].player,
                        }));
                    }
                }
            }
        }
        for on in starts {
            found.extend(self.inside(effects, &on));
        }
        let mut frame = step.clone();
        frame["RepeatEach"]["effects"] = stand_in();
        let _ = frame;
        found
    }

    /// Steps done as one: only "and" stands between them.
    fn together(&self, body: &Value, place: &Place) -> Vec<Place> {
        if Self::fields(body, &["effects"]).is_none() {
            return Vec::new();
        }
        let mut start = place.clone();
        start.fresh = true;
        let mut found = self.steps(list(body, "effects"), &start);
        found.retain(|on| {
            !self.words[place.at..on.at]
                .iter()
                .any(|word| word == "." || word == "then")
        });
        found
    }

    /// A choice said by itself: "choose a creature you control".
    fn choose_step(&self, body: &Value, place: &Place) -> Vec<Place> {
        let Some(owed) = Self::owes(body) else {
            return Vec::new();
        };
        let mut found = Vec::new();
        for on in self.doing(&owed.who, "choose", place) {
            for (mut on, _) in self.choice(&owed, &on) {
                on.did = vec![owed.name.clone()];
                found.push(on);
            }
        }
        found
    }

    /// "Discard up to two cards", which the player may take fewer of.
    fn up_to(&self, body: &Value, place: &Place) -> Vec<Place> {
        let mut found = Vec::new();
        let known = Self::fields(body, &["who", "count", "optional", "as"]).is_some();
        if !known || body.get("optional") != Some(&json!(true)) {
            return found;
        }
        let count = body.get("count").cloned().unwrap_or(json!(1));
        let word = if count == json!(1) { "card" } else { "cards" };
        for on in self.doing(&who(body, "who"), "discard", place) {
            for on in self
                .lit(&on, "up to")
                .map_or_else(Vec::new, |on| self.number(&count, &on))
            {
                let step = json!({ "Discard": body });
                found.extend(
                    self.lit(&on, word)
                        .map(|on| Self::told(std::slice::from_ref(&step), on)),
                );
            }
        }
        found
    }

    /// The sacrifice of something named: "sacrifice it", "that player sacrifices those tokens".
    fn sacrifice(&self, body: &Value, place: &Place) -> Vec<Place> {
        let Some(fields) = Self::fields(body, &["who", "filter", "count", "as"]) else {
            return Vec::new();
        };
        let filter = list(body, "filter");
        let what = match filter {
            [one] if one == "This" => return Vec::new(),
            [one] => one.get("Is"),
            _ => None,
        };
        let Some(what) = what else {
            return self.sacrifice_some(body, filter, place);
        };
        let all = fields
            .get("count")
            .is_none_or(|count| *count == json!({ "Count": filter }) || *count == json!(1));
        if !all {
            return Vec::new();
        }
        let mut found = Vec::new();
        for on in self.doing(&who(body, "who"), "sacrifice", place) {
            for (on, many) in self.object(what, &on) {
                if many && fields.get("count").is_none_or(Value::is_number) {
                    continue;
                }
                let step = json!([{ "Exile": { "what": what, "as": fields.get("as") } }]);
                found.push(Self::told(list(&json!({ "s": step }), "s"), on));
            }
        }
        found
    }

    /// The sacrifice of any of a group: "sacrifice a creature other than ~", "that player sacrifices two lands of their
    /// choice".
    fn sacrifice_some(&self, body: &Value, filter: &[Value], place: &Place) -> Vec<Place> {
        let mut found = Vec::new();
        let count = body.get("count").cloned().unwrap_or(json!(1));
        if filter.is_empty() || !(count.is_u64() || count == "X") {
            return found;
        }
        let who = who(body, "who");
        // Whose they are goes unsaid: a player sacrifices only what they control.
        let mut filter = filter.to_vec();
        filter.retain(|item| item.get("ControlledBy") != Some(&who));
        for on in self.doing(&who, "sacrifice", place) {
            let ends: Vec<Place> = if count == json!(1) {
                self.one_of(&filter, false, &on)
                    .into_iter()
                    .map(|(on, _)| on)
                    .collect()
            } else {
                let on = self.number(&count, &on);
                on.iter()
                    .flat_map(|on| self.group(&filter, true, on))
                    .map(|(on, _)| on)
                    .collect()
            };
            let step = json!({ "Sacrifice": body });
            for on in ends {
                let choice = if who == you() {
                    "of your choice"
                } else {
                    "of their choice"
                };
                found.extend(
                    self.lit(&on, choice)
                        .map(|on| Self::told(std::slice::from_ref(&step), on)),
                );
                found.push(Self::told(std::slice::from_ref(&step), on));
            }
        }
        found
    }

    /// "Then shuffle", "that player shuffles".
    fn shuffle(&self, body: &Value, place: &Place) -> Vec<Place> {
        if Self::fields(body, &["who"]).is_none() {
            return Vec::new();
        }
        let who = who(body, "who");
        let mut found = self.doing(&who, "shuffle", place);
        let mut library = Vec::new();
        for on in &found {
            for on in self.owner(&who, on) {
                library.extend(self.lit(&on, "library"));
            }
        }
        found.extend(library);
        found
    }

    /// A `Move`, with the attack it joins right after when the words say so.
    fn move_step(&self, effects: &[Value], place: &Place) -> Vec<(usize, Place)> {
        let mut found = Vec::new();
        let body = &effects[0]["Move"];
        let Some(fields) = Self::fields(body, &["what", "to", "as"]) else {
            return found;
        };
        let (Some(what), Some(to)) = (fields.get("what"), fields.get("to")) else {
            return found;
        };
        let attacks = effects.get(1).is_some_and(|next| {
            fields
                .get("as")
                .is_some_and(|name| *next == json!({ "JoinAttack": { "what": { "Bound": name } } }))
        });
        let mut doers = vec![you()];
        if let Some(doer) = &place.doer {
            doers.push(doer.who.clone());
        }
        doers.extend(place.owed.iter().map(|owed| owed.who.clone()));
        doers.extend(
            place
                .owners
                .iter()
                .filter(|(known, _)| known == plain(what))
                .map(|(_, owner)| owner.clone()),
        );
        doers.push(json!({ "OwnerOf": plain(what) }));
        doers.dedup();
        for doer in &doers {
            for (verb, joint) in [("put", "put"), ("return", "return"), ("shuffle", "shuffle")] {
                for on in self.doing(doer, verb, place) {
                    for (on, many) in self.object(what, &on) {
                        for (on, attacking) in self.goes(what, to, doer, many, joint, &on) {
                            if attacking && !attacks {
                                continue;
                            }
                            let on = Self::told(&effects[..1], on);
                            found.push((if attacking { 2 } else { 1 }, on));
                        }
                    }
                }
            }
        }
        found
    }

    /// The places after where a card goes, with whether it attacks there.
    #[allow(clippy::too_many_lines)]
    fn goes(
        &self,
        what: &Value,
        to: &Value,
        doer: &Value,
        many: bool,
        verb: &str,
        place: &Place,
    ) -> Vec<(Place, bool)> {
        let what = plain(what);
        let known = place
            .owners
            .iter()
            .find(|(known, _)| known == what)
            .map(|(_, owner)| owner.clone());
        let its = json!({ "OwnerOf": what });
        // "Its owner's hand", or the hand of the player known to own it.
        let owners = |on: &Place| -> Vec<Place> {
            let mut found: Vec<Place> = Vec::new();
            for on in self.owner(what, on) {
                for word in ["owner 's", "owners '", "owner '"] {
                    found.extend(self.lit(&on, word));
                }
            }
            if let Some(owner) = &known {
                found.extend(self.owner(owner, on));
            }
            found
        };
        let zone = |heads: &[&str], word: &str| -> Vec<(Place, bool)> {
            let mut found = Vec::new();
            for on in heads.iter().filter_map(|head| self.lit(place, head)) {
                for on in owners(&on) {
                    let several = format!("{word}s");
                    let on = self.lit(&on, word).or_else(|| self.lit(&on, &several));
                    found.extend(on.map(|on| (on, false)));
                }
            }
            found
        };
        match to.as_str() {
            Some("Hand") if verb == "put" => return zone(&["into"], "hand"),
            Some("Hand") if verb == "return" => return zone(&["to"], "hand"),
            Some("Graveyard") if verb == "put" => return zone(&["into"], "graveyard"),
            Some("Graveyard") if verb == "return" => return zone(&["to"], "graveyard"),
            Some(_) => return Vec::new(),
            None => {}
        }
        match entry(to) {
            Some(("Library", body)) => {
                let Some(fields) = Self::fields(body, &["place", "order"]) else {
                    return Vec::new();
                };
                let mut found = match (fields.get("place").and_then(Value::as_str), verb) {
                    (Some("Top"), "put") => zone(&["on top of"], "library"),
                    (Some("Bottom"), "put") => zone(&["on the bottom of"], "library"),
                    (Some("Shuffled"), "shuffle") => zone(&["into"], "library"),
                    _ => Vec::new(),
                };
                let tail = match fields.get("order").and_then(Value::as_str) {
                    Some("Random") => "in a random order",
                    Some("Chosen") => "in any order",
                    _ => "",
                };
                found = found
                    .into_iter()
                    .filter_map(|(on, _)| self.lit(&on, tail).map(|on| (on, false)))
                    .collect();
                found
            }
            Some(("BattlefieldAttached", body)) if verb != "shuffle" => {
                let head = if verb == "put" {
                    "onto the battlefield"
                } else {
                    "to the battlefield"
                };
                let (Some(on), Some(fields)) =
                    (self.lit(place, head), Self::fields(body, &["to", "under"]))
                else {
                    return Vec::new();
                };
                let Some(host) = fields.get("to") else {
                    return Vec::new();
                };
                let under = fields.get("under").cloned();
                let mine = match &under {
                    Some(under) => under == doer,
                    None => known_owner(place, what).as_ref() == Some(doer),
                };
                let left = [Part::Attached(host.clone())];
                let mut found = Vec::new();
                let control = under.unwrap_or(its);
                self.arrives(&control, mine, &left, many, false, &on, &mut found);
                found
            }
            Some(("Battlefield", body)) if verb != "shuffle" => {
                let head = if verb == "put" {
                    "onto the battlefield"
                } else {
                    "to the battlefield"
                };
                let Some(on) = self.lit(place, head) else {
                    return Vec::new();
                };
                let known = ["tapped", "under", "counters", "transformed"];
                let Some(fields) = Self::fields(body, &known) else {
                    return Vec::new();
                };
                let tapped = fields.get("tapped") == Some(&json!(true));
                let transformed = fields.get("transformed") == Some(&json!(true));
                let under = fields.get("under").cloned();
                let owner = known_owner(place, what);
                let mine = match &under {
                    Some(under) => under == doer,
                    None => owner.as_ref() == Some(doer),
                };
                let control = under.unwrap_or(its);
                let mut left = Vec::new();
                if tapped {
                    left.push(Part::Tapped);
                }
                if transformed {
                    left.push(Part::Transformed);
                }
                for one in list(body, "counters") {
                    left.push(Part::Counters(one.clone()));
                }
                let mut found = Vec::new();
                self.arrives(&control, mine, &left, many, false, &on, &mut found);
                found
            }
            _ => Vec::new(),
        }
    }

    /// What is said of a card put onto the battlefield, in any order.
    #[expect(clippy::too_many_arguments, reason = "the state of one short walk")]
    fn arrives(
        &self,
        control: &Value,
        mine: bool,
        left: &[Part],
        many: bool,
        attacking: bool,
        place: &Place,
        found: &mut Vec<(Place, bool)>,
    ) {
        if left.is_empty() && mine {
            found.push((place.clone(), attacking));
        }
        for (at, part) in left.iter().enumerate() {
            let mut rest = left.to_vec();
            rest.remove(at);
            match part {
                Part::Tapped => {
                    if let Some(on) = self.lit(place, "tapped") {
                        if let Some(on) = self.lit(&on, "and attacking") {
                            self.arrives(control, mine, &rest, many, true, &on, found);
                        }
                        self.arrives(control, mine, &rest, many, attacking, &on, found);
                    }
                }
                Part::Transformed => {
                    if let Some(on) = self.lit(place, "transformed") {
                        self.arrives(control, mine, &rest, many, attacking, &on, found);
                    }
                }
                Part::Attached(host) => {
                    if let Some(on) = self.lit(place, "attached to") {
                        for (on, _) in self.object(host, &on) {
                            self.arrives(control, mine, &rest, many, attacking, &on, found);
                        }
                    }
                }
                Part::Counters(pair) => {
                    for on in self.counted(pair, many, place) {
                        self.arrives(control, mine, &rest, many, attacking, &on, found);
                    }
                }
            }
        }
        // Who controls it: said once, and not again after.
        if control.is_null() {
            return;
        }
        if let Some(on) = self.lit(place, "under") {
            let mut ends = Vec::new();
            if let Some(of) = control.get("OwnerOf") {
                for on in self.owner(of, &on) {
                    for word in ["owner 's control", "owners ' control"] {
                        ends.extend(self.lit(&on, word));
                    }
                }
            } else {
                for on in self.owner(control, &on) {
                    ends.extend(self.lit(&on, "control"));
                }
            }
            for on in ends {
                self.arrives(&Value::Null, true, left, many, attacking, &on, found);
            }
        }
    }

    /// "With two +1/+1 counters on it".
    fn counted(&self, pair: &Value, many: bool, place: &Place) -> Vec<Place> {
        let (Some(kind), Some(count)) = (pair.get(0), pair.get(1)) else {
            return Vec::new();
        };
        let Some(on) = self.lit(place, "with") else {
            return Vec::new();
        };
        let kind = counter(kind);
        let mut found = Vec::new();
        let end = if many { "on them" } else { "on it" };
        if *count == json!(1) {
            for article in ["a", "an", "an additional"] {
                found.extend(self.lit(&on, &format!("{article} {kind} counter {end}")));
            }
        } else {
            for on in self.number(count, &on) {
                for more in ["", "additional "] {
                    found.extend(self.lit(&on, &format!("{more}{kind} counters {end}")));
                }
            }
        }
        found
    }
}

/// The word for the cards of a step.
fn done(kind: &str) -> &'static str {
    match kind {
        "Mill" => "milled",
        "Discard" | "DiscardRandom" => "discarded",
        "RevealTop" | "RevealUntil" => "revealed",
        "Sacrifice" => "sacrificed",
        "ExileTop" | "Exile" => "exiled",
        "Destroy" => "destroyed",
        "Tap" => "tapped",
        "Draw" => "drawn",
        _ => "",
    }
}

/// Who is known to own the card.
fn known_owner(place: &Place, what: &Value) -> Option<Value> {
    place
        .owners
        .iter()
        .find(|(known, _)| known == what)
        .map(|(_, owner)| owner.clone())
}

/// Something said of a card as it enters.
#[derive(Clone)]
enum Part {
    /// "Tapped".
    Tapped,
    /// "Transformed".
    Transformed,
    /// "Attached to ~".
    Attached(Value),
    /// "With a +1/+1 counter on it".
    Counters(Value),
}
