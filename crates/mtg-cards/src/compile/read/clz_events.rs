//! clz: more events of triggers as the print says them: two events told as one ("dies or is put into exile", "scry or
//! surveil", "a player or planeswalker"), where a card came from, and events that say what the data asks as a condition
//! ("deals 4 or more damage", "the last time counter is removed from ~").

use serde_json::{Value, json};

use super::clx_groups::counter;
use super::clx_names::{this, you};
use super::clx_steps::{entry, list};
use super::clx_text::Place;
use super::clx_toward::Script;
use super::cly_events::{Seen, doers, flat, is_host, is_this, without};

/// Ordinals of the spells of a turn.
const ORDINALS: &[&str] = &["first", "second", "third", "fourth", "fifth"];

/// The selector without items equal to these.
fn less(sel: &[Value], out: &[Value]) -> Vec<Value> {
    sel.iter()
        .filter(|item| !out.contains(item))
        .cloned()
        .collect()
}

/// Whether two selectors ask the same, in any order.
fn same(one: &[Value], other: &[Value]) -> bool {
    one.len() == other.len() && one.iter().all(|item| other.contains(item))
}

/// The event inside a batch, and whether it is one.
fn unbatched(when: &Value) -> Option<(&str, &Value, bool)> {
    match entry(when)? {
        ("Batch", inner) => entry(inner).map(|(kind, body)| (kind, body, true)),
        (kind, body) => Some((kind, body, false)),
    }
}

/// Where a spell was cast from by the event, as the words after it with `HAND` for the hand of who casts it, and the
/// other qualities of the spell.
pub(super) fn cast_from(what: &[Value], who: &Value) -> Option<(Vec<Value>, &'static str)> {
    let zone = |item: &Value| -> Option<String> {
        if let Some(zone) = item.get("CastFrom") {
            return zone.as_str().map(str::to_owned);
        }
        let cast = item.get("WasCast")?;
        // The hand of whoever casts it, for any player, is the hand of this one.
        let own = |by: &Value| by == who || (*by == "EachPlayer" && cast["from"] == "Hand");
        if cast.get("by").is_some_and(|by| !own(by)) {
            return None;
        }
        cast.get("from")?.as_str().map(str::to_owned)
    };
    let asks = |item: &Value| item.get("CastFrom").is_some() || item.get("WasCast").is_some();
    let not = |item: &Value| item.get("Not").is_some_and(asks);
    let from: Vec<&Value> = what.iter().filter(|item| asks(item) || not(item)).collect();
    let mut rest: Vec<Value> = what
        .iter()
        .filter(|item| !asks(item) && !not(item))
        .cloned()
        .collect();
    let mine = json!({ "OwnedBy": "You" });
    let owned = *who == you() && rest.contains(&mine);
    let words = match from.as_slice() {
        [] => return Some((rest, "")),
        [one] if not(one) => {
            (zone(&one["Not"])? == "Hand").then_some("from anywhere other than HAND")?
        }
        [one] => match zone(one)?.as_str() {
            "Hand" => "from HAND",
            "Exile" => return Some((rest, "from exile")),
            // A spell from another player's graveyard would count otherwise.
            "Graveyard" if owned => "from your graveyard",
            _ => return None,
        },
        _ => return None,
    };
    if owned {
        rest.retain(|item| *item != mine);
    }
    Some((rest, words))
}

/// The spell with "it has one target, and that is a creature" as one quality.
pub(super) fn one_target(what: &[Value]) -> Vec<Value> {
    let target = what
        .iter()
        .find_map(|item| item.get("Targeting")?.as_array());
    let single = json!("SingleTarget");
    let (Some(target), true) = (target, what.contains(&single)) else {
        return what.to_vec();
    };
    let only = less(target, &[json!({ "In": "Battlefield" })]);
    let mut rest = less(what, &[single, json!({ "Targeting": target })]);
    rest.push(json!({ "R114TargetsOnlyOne": only }));
    rest
}

/// "~ or another Elf you control" as the qualities of the other: beside them both are yours, which goes without saying
/// of the card.
pub(super) fn this_or_another(sel: &[Value]) -> Option<Vec<Value>> {
    let at = sel.iter().position(|item| {
        let parts = item.get("AnyOf").and_then(Value::as_array);
        parts.is_some_and(|parts| parts.iter().any(|part| part == "This"))
    })?;
    let mut rest = sel.to_vec();
    let either = rest.remove(at);
    if rest
        .iter()
        .any(|item| *item != json!({ "ControlledBy": "You" }))
    {
        return None;
    }
    let others = less(list(&either, "AnyOf"), &[json!("This")]);
    let mut other = match others.as_slice() {
        [] => return None,
        [one] => flat(one),
        _ => vec![json!({ "AnyOf": others })],
    };
    other.retain(|item| item != "Other");
    for item in rest {
        if !other.contains(&item) {
            other.push(item);
        }
    }
    Some(other)
}

/// "1/1" of the power and the toughness asked, and the other qualities.
pub(super) fn sized(sel: &[Value]) -> Option<(String, Vec<Value>)> {
    let stat = |name: &str| {
        sel.iter().find_map(|item| {
            let compare = item.get("Compare")?;
            let same = compare["stat"] == name && compare["op"] == "Eq";
            same.then(|| Some((item.clone(), compare["to"].as_i64()?)))?
        })
    };
    let ((one, power), (two, toughness)) = (stat("Power")?, stat("Toughness")?);
    Some((format!("{power}/{toughness}"), less(sel, &[one, two])))
}

impl Script<'_> {
    /// Who or what is dealt damage: "a player", "you or a planeswalker you control", "a player or battle".
    pub(super) fn hurt_to(&self, to: &Value, place: &Place) -> Vec<Place> {
        let alone = std::slice::from_ref(to);
        let parts = to
            .get("Union")
            .and_then(Value::as_array)
            .map_or(alone, Vec::as_slice);
        let mut found = Vec::new();
        let one = |part: &Value, after: bool, on: &Place| -> Vec<Place> {
            if let Some(sel) = part.get("Each").and_then(Value::as_array) {
                let mut ends = self.a_group(sel, on);
                // The article of the player before it does for both: "a player or planeswalker".
                if after {
                    ends.extend(self.some(sel, false, false, on));
                }
                return ends;
            }
            if part == "Defending" {
                return self.lit(on, "defending player").into_iter().collect();
            }
            if part.is_null() {
                return Vec::new();
            }
            doers(part)
                .into_iter()
                .filter_map(|(who, _)| self.lit(on, who))
                .collect()
        };
        match parts {
            [part] => found.extend(one(part, false, place)),
            [a, b] => {
                for (a, b) in [(a, b), (b, a)] {
                    let article = a == "EachPlayer" || a == "Opponents";
                    for on in one(a, false, place) {
                        if let Some(on) = self.lit(&on, "or") {
                            found.extend(one(b, article, &on));
                        }
                    }
                }
            }
            _ => {}
        }
        found
    }

    /// Events the plainer writers of what a player does have no words for.
    #[allow(clippy::too_many_lines)]
    pub(super) fn more_done(&self, when: &Value, place: &Place) -> Vec<Place> {
        let mut found = Vec::new();
        let Some((kind, body, batch)) = unbatched(when) else {
            return found;
        };
        let what = list(body, "what");
        let known = |fields: &[&str]| Self::fields(body, fields).is_some();
        match kind {
            "SpellCast" if !batch && known(&["what"]) && what == [json!("This")] => {
                found.extend(self.lit(place, "you cast ~"));
            }
            "Discarded" if !batch && known(&["what"]) && what == [json!("This")] => {
                found.extend(self.lit(place, "you discard ~"));
            }
            "Discarded" if batch && known(&[]) => {
                found.extend(self.lit(place, "one or more players discard one or more cards"));
            }
            "DiceRolled" if known(&["who"]) && !batch => {
                for (who, third) in doers(&body["who"]) {
                    let verb = if third { "rolls" } else { "roll" };
                    found.extend(self.lit(place, &format!("{who} {verb} a die")));
                }
            }
            "RingTempts"
                if known(&["who", "bearer"])
                    && body["who"] == you()
                    && same(
                        list(body, "bearer"),
                        &[
                            json!({ "Type": "Creature" }),
                            json!({ "ControlledBy": "You" }),
                        ],
                    ) =>
            {
                found.extend(self.lit(place, "you choose a creature as your ring-bearer"));
            }
            "Did" if body["action"] == "Proliferated" && known(&["action", "who"]) && !batch => {
                for (who, third) in doers(&body["who"]) {
                    let verb = if third { "proliferates" } else { "proliferate" };
                    found.extend(self.lit(place, &format!("{who} {verb}")));
                }
            }
            "Did" if body["action"] == "TokenCreated" && known(&["action", "who", "what"]) => {
                let sel = less(what, &[json!({ "ControlledBy": "You" }), json!("Token")]);
                for (who, third) in doers(&body["who"]) {
                    let verb = if third { "creates" } else { "create" };
                    if let Some(on) = self.lit(place, &format!("{who} {verb}")) {
                        let mut sel = sel.clone();
                        sel.push(json!("Token"));
                        found.extend(self.group_of(&sel, batch, &on));
                    }
                }
            }
            "Did" if body["action"] == "Sacrificed" && batch && known(&["action", "what"]) => {
                if let Some(on) = self.lit(place, "one or more players sacrifice") {
                    found.extend(self.group_of(what, true, &on));
                }
            }
            "Sacrificed" if known(&["what", "by"]) => {
                let (rest, held) = without(what, "ControlledBy");
                let who = match (body.get("by"), held) {
                    (Some(by), None) => by.clone(),
                    (Some(by), Some(held)) if *by == held => held,
                    (None, Some(held)) => held,
                    _ => return found,
                };
                for (who, third) in doers(&who) {
                    let verb = if third { "sacrifices" } else { "sacrifice" };
                    if let Some(on) = self.lit(place, &format!("{who} {verb}")) {
                        found.extend(self.group_of(&rest, batch, &on));
                    }
                }
            }
            "GroupAttacksAt" if !batch && known(&["what", "at"]) => {
                if what == [json!({ "Type": "Creature" })] && body["at"] == "Opponents" {
                    found.extend(self.lit(place, "a player attacks one of your opponents"));
                }
            }
            "GroupAttacks" if !batch && known(&["what"]) => {
                let at = json!({ "AttackingPlayer": "Opponents" });
                if same(what, &[json!({ "Type": "Creature" }), at]) {
                    found.extend(self.lit(place, "a player attacks one or more of your opponents"));
                }
            }
            "DealsDamage" if batch && list(body, "source").is_empty() => {
                if !known(&["source", "to", "combat"]) {
                    return found;
                }
                let kind = match body.get("combat").map(Value::as_bool) {
                    None => "damage is dealt to",
                    Some(Some(true)) => "combat damage is dealt to",
                    Some(_) => "noncombat damage is dealt to",
                };
                if let Some(on) = self.lit(place, kind) {
                    found.extend(self.hurt_to(&body["to"], &on));
                }
            }
            "CountersRemoved" if !batch => found.extend(self.counter_gone(body, false, place)),
            "Caused" if !batch && known(&["inner", "by"]) && body["by"] == you() => {
                if let Some(gone) = body["inner"].get("CountersRemoved") {
                    found.extend(self.you_take(gone, false, place));
                }
            }
            _ => {}
        }
        found
    }

    /// "A Blood token", "one or more creatures".
    fn group_of(&self, sel: &[Value], many: bool, place: &Place) -> Vec<Place> {
        let seen = Seen {
            who: sel.to_vec(),
            many: many && !is_this(sel) && !is_host(sel),
            cards: false,
            source: false,
        };
        let ends = self.subject(&seen, place);
        ends.into_iter().map(|(on, _)| on).collect()
    }

    /// "A time counter is removed from ~", "the last ore counter is removed from ~".
    fn counter_gone(&self, body: &Value, last: bool, place: &Place) -> Vec<Place> {
        let mut found = Vec::new();
        if Self::fields(body, &["what", "counter"]).is_none() || !is_this(list(body, "what")) {
            return found;
        }
        let articles: &[&str] = if last { &["the last"] } else { &["a", "an"] };
        for article in articles {
            let words = format!(
                "{article} {} counter is removed from ~",
                counter(&body["counter"])
            );
            found.extend(self.lit(place, &words));
        }
        found
    }

    /// "You remove a time counter from ~", "you remove the last intervention counter from ~".
    fn you_take(&self, body: &Value, last: bool, place: &Place) -> Vec<Place> {
        let mut found = Vec::new();
        if Self::fields(body, &["what", "counter"]).is_none() || !is_this(list(body, "what")) {
            return found;
        }
        let articles: &[&str] = if last { &["the last"] } else { &["a", "an"] };
        for article in articles {
            let words = format!(
                "you remove {article} {} counter from ~",
                counter(&body["counter"])
            );
            found.extend(self.lit(place, &words));
        }
        found
    }

    /// Two events told as one.
    pub(super) fn told_as_one(&self, one: &Value, two: &Value, place: &Place) -> Vec<Place> {
        let mut found = Vec::new();
        for (one, two) in [(one, two), (two, one)] {
            let (Some((kind, a, batch)), Some((other, b, also))) = (unbatched(one), unbatched(two))
            else {
                return found;
            };
            if batch != also {
                continue;
            }
            match (kind, other) {
                ("DealsDamage", "DealsDamage") => {
                    let mut rest = (a.clone(), b.clone());
                    for body in [&mut rest.0, &mut rest.1] {
                        if let Some(fields) = body.as_object_mut() {
                            fields.remove("to");
                        }
                    }
                    if rest.0 == rest.1 && a.get("to").is_some() && b.get("to").is_some() {
                        let mut both = a.clone();
                        both["to"] = json!({ "Union": [a["to"], b["to"]] });
                        let event = json!({ "DealsDamage": both });
                        let event = if batch {
                            json!({ "Batch": event })
                        } else {
                            event
                        };
                        found.extend(self.happens(&event, place));
                    }
                    // The pair is one either way round.
                    return found;
                }
                ("ZoneChange", "ZoneChange") if !batch => {
                    found.extend(self.dies_or_exiled(a, b, place));
                }
                ("Did", "Sacrificed") if !batch => {
                    let tokens = [json!("Token"), json!({ "ControlledBy": "You" })];
                    let makes = a["action"] == "TokenCreated" && a["who"] == you();
                    if makes
                        && Self::fields(a, &["action", "who", "what"]).is_some()
                        && Self::fields(b, &["what"]).is_some()
                        && same(list(b, "what"), &tokens)
                        && less(list(a, "what"), &tokens).is_empty()
                    {
                        found.extend(self.lit(place, "you create or sacrifice a token"));
                    }
                }
                ("Did", "Surveilled")
                    if !batch
                        && *a == json!({ "action": "Scried", "who": "You" })
                        && *b == json!({ "who": "You" }) =>
                {
                    found.extend(self.lit(place, "you scry or surveil"));
                }
                ("Did", "SpellCast") if !batch && a["action"] == "PlayedLand" => {
                    found.extend(self.plays(a, b, place));
                }
                ("Blocks", "BecomesBlocked") if !batch => {
                    let creature = json!({ "Type": "Creature" });
                    let (blocked, by) = (list(a, "blocking"), list(b, "by"));
                    if blocked.is_empty()
                        || !same(blocked, by)
                        || !same(list(a, "what"), list(b, "what"))
                        || Self::fields(a, &["what", "blocking"]).is_none()
                        || Self::fields(b, &["what", "by", "once"]).is_none()
                    {
                        continue;
                    }
                    let mut blockers = less(by, std::slice::from_ref(&creature));
                    blockers.insert(0, creature);
                    let first_only = b.get("once") == Some(&json!(true));
                    for on in self.a_group(list(a, "what"), place) {
                        if let Some(on) = self.lit(&on, "blocks or becomes blocked by") {
                            found.extend(self.group_of(&blockers, first_only, &on));
                        }
                    }
                }
                _ => {}
            }
        }
        found
    }

    /// "Enchanted permanent dies or is put into exile".
    fn dies_or_exiled(&self, one: &Value, two: &Value, place: &Place) -> Vec<Place> {
        let mut found = Vec::new();
        let goes = |body: &Value, to: &str| {
            Self::fields(body, &["what", "from", "to"]).is_some()
                && body["from"] == "Battlefield"
                && body["to"] == to
        };
        let what = list(one, "what");
        if goes(one, "Graveyard")
            && goes(two, "Exile")
            && same(what, list(two, "what"))
            && what.iter().all(|item| item.get("OwnedBy").is_none())
        {
            for on in self.a_group(what, place) {
                found.extend(self.lit(&on, "dies or is put into exile"));
            }
        }
        found
    }

    /// "You play a card from exile", "you play a legendary land or cast a legendary spell".
    fn plays(&self, land: &Value, spell: &Value, place: &Place) -> Vec<Place> {
        let mut found = Vec::new();
        let held = json!({ "ControlledBy": "You" });
        let mine = |body: &Value, key: &str| match body.get(key) {
            Some(who) => *who == you(),
            None => list(body, "what").contains(&held),
        };
        if Self::fields(land, &["action", "who", "what"]).is_none()
            || Self::fields(spell, &["what", "by"]).is_none()
            || !mine(land, "who")
            || !mine(spell, "by")
        {
            return found;
        }
        let kind = json!({ "Type": "Land" });
        let of_land = less(list(land, "what"), &[held.clone(), kind.clone()]);
        let real = list(spell, "what").contains(&json!({ "Not": "Token" }));
        let of_spell = less(list(spell, "what"), &[held, json!({ "Not": "Token" })]);
        // The copy of a card is no card and is not played.
        let card = real || of_spell.iter().any(|item| item.get("ExiledWith").is_some());
        if of_land == [json!({ "ArrivedFrom": "Exile" })] {
            let from = cast_from(&of_spell, &you());
            if from.is_some_and(|(rest, from)| rest.is_empty() && from == "from exile") {
                if card {
                    found.extend(self.lit(place, "you play a card from exile"));
                }
                let words = "you play a land from exile or cast a spell from exile";
                found.extend(self.lit(place, words));
            }
            return found;
        }
        if of_land.is_empty() || !same(&of_land, &of_spell) {
            return found;
        }
        let Some(on) = self.lit(place, "you play") else {
            return found;
        };
        if card {
            let seen = Seen {
                who: of_land.clone(),
                many: false,
                cards: true,
                source: false,
            };
            found.extend(self.subject(&seen, &on).into_iter().map(|(on, _)| on));
        }
        let mut lands = of_land;
        lands.push(kind);
        let mut spells = of_spell;
        spells.push(json!("Spell"));
        for on in self.a_group(&lands, &on) {
            if let Some(on) = self.lit(&on, "or cast") {
                found.extend(self.a_group(&spells, &on));
            }
        }
        found
    }

    /// "Whenever a creature enters, if it entered from your graveyard or you cast it from your graveyard": the places
    /// after the last word before the comma.
    #[allow(clippy::too_many_lines)]
    pub(super) fn came_from(&self, when: &Value, place: &Place) -> Vec<Place> {
        let mut found = Vec::new();
        let pair = when.get("AnyOf").and_then(Value::as_array);
        let mut starts: Vec<(Value, Vec<&str>)> = Vec::new();
        let there = json!({ "ArrivedFrom": "Graveyard" });
        let mine = json!({ "OwnedBy": "You" });
        let is_cast = |item: &Value| {
            item.get("WasCast").is_some_and(|cast| {
                cast["from"] == "Graveyard"
                    && Self::fields(cast, &["from", "by"]).is_some()
                    && cast.get("by").is_none_or(|by| *by == you())
            })
        };
        if let Some([one, two]) = pair.map(Vec::as_slice) {
            for (one, two) in [(one, two), (two, one)] {
                let (Some(one), Some(two)) = (one.get("ZoneChange"), two.get("ZoneChange")) else {
                    continue;
                };
                let whole = one["from"] == "Graveyard"
                    && one["to"] == "Battlefield"
                    && two["to"] == "Battlefield"
                    && Self::fields(one, &["what", "from", "to"]).is_some()
                    && Self::fields(two, &["what", "to"]).is_some();
                let (first, second) = (list(one, "what"), list(two, "what"));
                let cast: Vec<&Value> = second.iter().filter(|item| is_cast(item)).collect();
                let [cast] = cast.as_slice() else { continue };
                let left = less(second, std::slice::from_ref(cast));
                // Who casts it controls it.
                let held = json!({ "ControlledBy": "You" });
                let by_you = cast["WasCast"].get("by").is_some() || left.contains(&held);
                if !whole || !by_you {
                    continue;
                }
                let left = if first.contains(&held) {
                    left
                } else {
                    less(&left, std::slice::from_ref(&held))
                };
                if !same(first, &left) {
                    continue;
                }
                let words = if first.contains(&mine) {
                    vec!["it entered from your graveyard or you cast it from your graveyard"]
                } else {
                    vec![
                        "it entered from a graveyard or you cast it from a graveyard",
                        "that creature entered from a graveyard or you cast it from a graveyard",
                    ]
                };
                let what = less(first, std::slice::from_ref(&mine));
                let event = json!({ "ZoneChange": { "what": what, "to": "Battlefield" } });
                starts.push((event, words));
            }
        }
        // "One or more other creatures you control enter, if they entered or were cast from a graveyard".
        if let Some((kind, body, batch)) = unbatched(when)
            && kind == "ZoneChange"
            && let Some(at) = list(body, "what").iter().position(|item| {
                let parts = item.get("AnyOf").and_then(Value::as_array);
                parts.is_some_and(|parts| {
                    parts.len() == 2 && parts.contains(&there) && parts.iter().any(is_cast)
                })
            })
        {
            let mut body = body.clone();
            let mut what = list(&body, "what").to_vec();
            what.remove(at);
            if !what.contains(&mine) {
                body["what"] = json!(what);
                let event = json!({ "ZoneChange": body });
                let words = if batch {
                    "they entered or were cast from a graveyard"
                } else {
                    "it entered or was cast from a graveyard"
                };
                let event = if batch {
                    json!({ "Batch": event })
                } else {
                    event
                };
                starts.push((event, vec![words]));
            }
        }
        // "Whenever a creature enters, if you cast it from your hand".
        if let Some(body) = when.get("ZoneChange")
            && body["to"] == "Battlefield"
            && Self::fields(body, &["what", "to"]).is_some()
            && let what = list(body, "what")
            && let Some(cast) = what.iter().find(|item| item.get("WasCast").is_some())
            && cast["WasCast"].get("by") == Some(&you())
        {
            let owned = what.contains(&mine);
            let ends = match cast["WasCast"].get("from").map(Value::as_str) {
                None if !owned => "you cast it",
                Some(Some("Hand")) if owned => "you cast it from your hand",
                Some(Some("Graveyard")) if owned => "you cast it from your graveyard",
                Some(Some("Exile")) if !owned => "you cast it from exile",
                _ => "?",
            };
            let rest = less(what, &[cast.clone(), mine.clone()]);
            // Who casts it controls it as it enters.
            let free = less(&rest, &[json!({ "ControlledBy": "You" })]);
            for what in [rest, free] {
                let event = json!({ "ZoneChange": { "what": what, "to": "Battlefield" } });
                starts.push((event, vec![ends]));
            }
        }
        for (event, ends) in starts {
            for on in self.event_told(&event, place) {
                if let Some(on) = self.lit(&on, ", if") {
                    found.extend(ends.iter().filter_map(|words| self.lit(&on, words)));
                }
            }
        }
        found
    }

    /// Events that say what the data asks as the ability triggers: the places after both.
    #[allow(clippy::too_many_lines)]
    pub(super) fn event_with(&self, when: &Value, asked: &Value, place: &Place) -> Vec<Place> {
        let mut found = Vec::new();
        let start = ["whenever", "when"]
            .iter()
            .find_map(|word| self.lit(place, word));
        let (Some(on), Some((kind, body, batch))) = (start, unbatched(when)) else {
            return found;
        };
        if *asked == json!("InCombat") {
            for on in self.event_told(when, place) {
                found.extend(self.lit(&on, "during combat"));
            }
        }
        let Some(compare) = asked.get("Compare") else {
            found.extend(self.casts_what_is(when, asked, &on));
            return found;
        };
        let (left, op, right) = (&compare["left"], &compare["op"], &compare["right"]);
        let what = list(body, "what");
        match kind {
            "Attacks" if !batch && is_this(what) && op == "Ge" => {
                let Some(with) = left.get("Count").and_then(Value::as_array) else {
                    return found;
                };
                let company = [json!("Attacking"), json!("Other")];
                if !company.iter().all(|item| with.contains(item)) {
                    return found;
                }
                let Some(on) = self.lit(&on, "~ and at least") else {
                    return found;
                };
                let rest = less(with, &company);
                for on in self.number(right, &on) {
                    if let Some(on) = self.lit(&on, "other") {
                        for (on, _) in self.group(&rest, *right != json!(1), &on) {
                            found.extend(self.lit(&on, "attack"));
                        }
                    }
                }
            }
            "GroupAttacks" if !batch && what == [json!("This")] => {
                let company = [
                    json!("Attacking"),
                    json!("Other"),
                    json!({ "ControlledBy": "You" }),
                ];
                if let Some(with) = left.get("Count").and_then(Value::as_array)
                    && company.iter().all(|item| with.contains(item))
                    && op == "Ge"
                    && *right == json!(1)
                    && let Some(on) = self.lit(&on, "you attack with ~ and another")
                {
                    let ends = self.group(&less(with, &company), false, &on);
                    found.extend(ends.into_iter().map(|(on, _)| on));
                }
            }
            "GroupAttacks" if !batch && op == "Ge" => {
                let creature = json!({ "Type": "Creature" });
                let held = json!({ "ControlledBy": "You" });
                let of = list(&left["Total"], "of");
                if Self::fields(body, &["what"]).is_some()
                    && less(what, std::slice::from_ref(&creature)) == [held.clone()]
                    && left["Total"]["stat"] == "Power"
                    && same(of, &[creature, held, json!("Attacking")])
                    && let Some(on) = self.lit(&on, "you attack with creatures with total power")
                {
                    for on in self.number(right, &on) {
                        found.extend(self.lit(&on, "or greater"));
                    }
                }
            }
            "DealsDamage" if *left == json!("Triggering") && op == "Ge" => {
                found.extend(self.so_much_damage(body, batch, right, &on));
            }
            "SpellCast" if !batch && op == "Eq" && Self::fields(body, &["what"]).is_some() => {
                let tally = &left["Tally"];
                let nth = right
                    .as_u64()
                    .and_then(|nth| usize::try_from(nth).ok()?.checked_sub(1));
                if tally["event"] == "SpellCast"
                    && tally["who"] == "EachPlayer"
                    && Self::fields(tally, &["event", "who", "filter"]).is_some()
                    && same(list(tally, "filter"), what)
                    && let Some(nth) = nth.and_then(|nth| ORDINALS.get(nth))
                    && let Some(on) = self.lit(&on, &format!("the {nth}"))
                {
                    let mut spells = what.to_vec();
                    spells.push(json!("Spell"));
                    for (on, _) in self.group(&spells, false, &on) {
                        found.extend(self.lit(&on, "of a turn is cast"));
                    }
                }
            }
            "CountersRemoved" | "Caused" if !batch => {
                let gone = if kind == "Caused" {
                    &body["inner"]["CountersRemoved"]
                } else {
                    body
                };
                let left_on = json!({ "Counters": { "on": "This", "counter": gone["counter"] } });
                if op == "Eq" && *right == json!(0) && *left == left_on {
                    if kind == "CountersRemoved" {
                        found.extend(self.counter_gone(gone, true, &on));
                    } else if body["by"] == you() && Self::fields(body, &["inner", "by"]).is_some()
                    {
                        found.extend(self.you_take(gone, true, &on));
                    }
                }
            }
            _ => {}
        }
        found.into_iter().map(|on| on.saying(this())).collect()
    }

    /// "~ deals 4 or more damage", "~ is dealt 3 or more damage", "an opponent is dealt 3 or more damage by a single source".
    fn so_much_damage(
        &self,
        body: &Value,
        batch: bool,
        least: &Value,
        place: &Place,
    ) -> Vec<Place> {
        let mut found = Vec::new();
        if Self::fields(body, &["source", "to", "combat"]).is_none() {
            return found;
        }
        let kind = match body.get("combat").map(Value::as_bool) {
            None => "damage",
            Some(Some(true)) => "combat damage",
            Some(_) => "noncombat damage",
        };
        let much = |on: Option<Place>| -> Vec<Place> {
            let ends = on.map_or_else(Vec::new, |on| self.number(least, &on));
            ends.iter()
                .filter_map(|on| self.lit(on, &format!("or more {kind}")))
                .collect()
        };
        let source = list(body, "source");
        if source.is_empty() {
            for on in self.hurt_to(&body["to"], place) {
                for on in much(self.lit(&on, "is dealt")) {
                    // What one source deals is an event of its own, what is dealt at once a batch.
                    if batch {
                        found.push(on);
                    } else {
                        found.extend(self.lit(&on, "by a single source"));
                    }
                }
            }
            if batch && body["to"] == "This" {
                found.extend(much(self.lit(place, "~ is dealt")));
            }
            return found;
        }
        for on in self.a_group(source, place) {
            for on in much(self.lit(&on, "deals")) {
                match body.get("to") {
                    None => found.push(on),
                    Some(to) => {
                        if let Some(on) = self.lit(&on, "to") {
                            found.extend(self.hurt_to(to, &on));
                        }
                    }
                }
            }
        }
        found
    }

    /// "A source you control other than ~", "a noncreature source you control", "a source of the chosen color".
    pub(super) fn a_source(&self, sel: &[Value], place: &Place) -> Vec<Place> {
        let mut found = Vec::new();
        for on in ["a", "an"].iter().filter_map(|word| self.lit(place, word)) {
            let mut starts = vec![(on.clone(), sel.to_vec())];
            for (at, item) in sel.iter().enumerate() {
                let mut rest = sel.to_vec();
                rest.remove(at);
                for on in self.adjective_alone(item, &on) {
                    starts.push((on, rest.clone()));
                }
            }
            for (on, rest) in starts {
                if let Some(on) = self.lit(&on, "source") {
                    found.extend(self.clauses(&rest, false, &on));
                }
            }
        }
        found
    }
}
