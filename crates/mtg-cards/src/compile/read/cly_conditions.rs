//! cly: more conditions in the words of a clause. What was counted this turn ("you've cast two or more spells this turn",
//! "an opponent lost life this turn"), how many cards or counters lie somewhere ("there are seven or more cards in your
//! graveyard", "it has a charge counter on it"), who has more ("an opponent controls more creatures than you"), what one
//! object is or has ("that creature has flying"), how the spell was cast, and two conditions of one subject.

use serde_json::{Value, json};

use super::clx_groups::{counter, stat_word};
use super::clx_names::{plain, you};
use super::clx_text::Place;
use super::clx_toward::Script;

/// What a player did this turn: the tally, the verb after "didn't", in the past and after "has", its object for one and for
/// several, and what follows.
const DONE: [(&str, [&str; 6]); 15] = [
    ("LifeLost", ["lose", "lost", "lost", "life", "", ""]),
    (
        "LifeLostMost",
        ["lose", "lost", "lost", "life", "?life", ""],
    ),
    ("LifeGained", ["gain", "gained", "gained", "life", "", ""]),
    (
        "LifeGainedTotal",
        ["gain", "gained", "gained", "life", "?life", ""],
    ),
    (
        "Discarded",
        ["discard", "discarded", "discarded", "a card", "cards", ""],
    ),
    ("Drawn", ["draw", "drew", "drawn", "a card", "cards", ""]),
    (
        "Attackers",
        [
            "attack with",
            "attacked with",
            "attacked with",
            "a creature",
            "creatures",
            "",
        ],
    ),
    (
        "SpellsCast",
        ["cast", "cast", "cast", "a spell", "spells", ""],
    ),
    (
        "NoncreatureSpellsCast",
        [
            "cast",
            "cast",
            "cast",
            "a noncreature spell",
            "noncreature spells",
            "",
        ],
    ),
    (
        "CreatureSpellsCast",
        [
            "cast",
            "cast",
            "cast",
            "a creature spell",
            "creature spells",
            "",
        ],
    ),
    (
        "LandsPlayed",
        ["play", "played", "played", "a land", "lands", ""],
    ),
    (
        "Sacrificed",
        [
            "sacrifice",
            "sacrificed",
            "sacrificed",
            "a permanent",
            "permanents",
            "",
        ],
    ),
    (
        "Crimes",
        ["commit", "committed", "committed", "a crime", "crimes", ""],
    ),
    ("Scried", ["scry", "scried", "scried", "", "", ""]),
    (
        "Surveilled",
        ["surveil", "surveilled", "surveilled", "", "", ""],
    ),
];

/// What happened to objects this turn: the tally, one of the objects, several, and what they did.
const HAPPENED: [(&str, &str, &str, &str); 6] = [
    ("CreaturesDied", "a creature", "creatures", "died"),
    ("CreaturesDiedUnder", "a creature", "creatures", "died"),
    ("CreaturesAttacked", "a creature", "creatures", "attacked"),
    (
        "CreaturesLeftUnder",
        "a creature",
        "creatures",
        "left the battlefield",
    ),
    (
        "PermanentsLeftUnder",
        "a permanent",
        "permanents",
        "left the battlefield",
    ),
    (
        "NonlandPermanentsLeft",
        "a nonland permanent",
        "nonland permanents",
        "left the battlefield",
    ),
];

/// The part of a count that is one at most: "one, when there are more".
fn one_at_most(value: &Value) -> Option<&Value> {
    let when = value.get("When")?;
    let more = when.get("condition")?.get("Compare")?;
    let counted = when.get("otherwise")?;
    (when.get("then")? == &json!(1)
        && more.get("left")? == counted
        && more.get("op")? == "Gt"
        && more.get("right")? == &json!(1))
        .then_some(counted)
}

/// The condition that at least one is counted.
fn some(value: &Value) -> Value {
    json!({ "Compare": { "left": value, "op": "Ge", "right": 1 } })
}

/// Whether the zones are all there are: the object wherever it is by now.
fn anywhere(item: &Value) -> bool {
    item.get("AnyOf")
        .and_then(Value::as_array)
        .is_some_and(|all| all.len() == 6 && all.iter().all(|zone| zone.get("In").is_some()))
}

/// The same condition in another shape, which the words are nearer to.
fn alike(condition: &Value) -> Option<Value> {
    let compare = condition.get("Compare")?;
    let (left, op, right) = (
        compare.get("left")?,
        compare.get("op")?.as_str()?,
        compare.get("right")?.as_i64()?,
    );
    let yes = matches!((op, right), ("Ge" | "Eq", 1) | ("Gt", 0));
    let no = matches!((op, right), ("Eq" | "Le", 0) | ("Lt", 1));
    // A fact counted as one or none.
    if let Some(when) = left.get("When")
        && when.get("then") == Some(&json!(1))
        && when.get("otherwise") == Some(&json!(0))
        && (yes || no)
    {
        let fact = when.get("condition")?.clone();
        return Some(if yes { fact } else { json!({ "Not": fact }) });
    }
    if let Some(parts) = left.get("Sum").and_then(Value::as_array) {
        // Each of them counted once and all of them there.
        let both: Option<Vec<Value>> = parts
            .iter()
            .map(|part| one_at_most(part).map(some))
            .collect();
        if matches!(op, "Ge" | "Eq")
            && let Some(both) = both
            && usize::try_from(right) == Ok(both.len())
        {
            return Some(json!({ "All": both }));
        }
        if (op, right) == ("Ge", 1) || (op, right) == ("Gt", 0) {
            return Some(json!({ "Any": parts.iter().map(some).collect::<Vec<_>>() }));
        }
        return None;
    }
    if let Some(parts) = left.get("Product").and_then(Value::as_array) {
        let all_there = (op, right) == ("Ge", 1) || (op, right) == ("Gt", 0);
        return all_there.then(|| json!({ "All": parts.iter().map(some).collect::<Vec<_>>() }));
    }
    if let Some(count) = left.get("CountOf") {
        return Some(json!({ "CountOf": {
            "subject": count.get("of")?, "selector": count.get("filter")?, "op": op, "right": right,
        } }));
    }
    let sel = left.get("Count")?.as_array()?;
    if !yes && !no {
        return None;
    }
    // One object counted by its name: it is or has what the rest asks.
    let at = sel
        .iter()
        .position(|item| item == "This" || item.get("Is").is_some())?;
    let subject = sel[at].get("Is").cloned().unwrap_or(json!("This"));
    let rest: Vec<Value> = sel
        .iter()
        .enumerate()
        .filter(|(index, item)| *index != at && !anywhere(item))
        .map(|(_, item)| item.clone())
        .collect();
    if rest.is_empty() {
        return None;
    }
    if let [one] = rest.as_slice()
        && let Some(held) = one.get("CounterCount")
        && yes
    {
        return Some(json!({ "Compare": {
            "left": { "Counters": { "on": subject, "counter": held.get("kind")? } },
            "op": held.get("op")?,
            "right": held.get("to")?,
        } }));
    }
    Some(if op == "Ge" || op == "Eq" || op == "Gt" {
        json!({ "CountOf": { "subject": subject, "selector": rest, "op": "Ge", "right": 1 } })
    } else {
        json!({ "CountOf": { "subject": subject, "selector": rest, "op": "Eq", "right": 0 } })
    })
}

/// The selector without the item with this key, and what the key says.
fn without(sel: &[Value], key: &str) -> Option<(Value, Vec<Value>)> {
    let at = sel.iter().position(|item| item.get(key).is_some())?;
    let mut rest = sel.to_vec();
    let out = rest.remove(at);
    Some((out.get(key)?.clone(), rest))
}

/// The selector with its zone said by the words around it.
fn unzoned(sel: &[Value]) -> Vec<Value> {
    sel.iter()
        .map(|item| {
            if item.get("In").is_some() {
                json!({ "In": "Pile" })
            } else {
                item.clone()
            }
        })
        .collect()
}

impl Script<'_> {
    /// The places after a condition the plainer writers do not word.
    pub(super) fn told_condition(&self, condition: &Value, place: &Place) -> Vec<Place> {
        let mut found = Vec::new();
        if let Some(other) = alike(condition) {
            found.extend(self.condition(&other, place));
        }
        found.extend(self.how_cast(condition, place));
        found.extend(self.turn_of(condition, place));
        found.extend(self.more_conditions(condition, place));
        for (key, joint) in [("All", "and"), ("Any", "or")] {
            if let Some(parts) = condition.get(key).and_then(Value::as_array)
                && let [a, b] = parts.as_slice()
            {
                for (a, b) in [(a, b), (b, a)] {
                    found.extend(self.two_of_one(a, b, joint, place));
                }
            }
        }
        let Some(compare) = condition.get("Compare") else {
            return found;
        };
        let (Some(left), Some(op), Some(right)) = (
            compare.get("left"),
            compare.get("op").and_then(Value::as_str),
            compare.get("right"),
        ) else {
            return found;
        };
        found.extend(self.more_than(left, op, right, place));
        let Some(number) = right.as_i64() else {
            return found;
        };
        // "More than zero" is "one or more".
        let (op, number) = match op {
            "Gt" => ("Ge", number + 1),
            "Lt" => ("Le", number - 1),
            op => (op, number),
        };
        found.extend(self.done_this_turn(left, op, number, place));
        found.extend(self.tallied(left, op, number, place));
        found.extend(self.cle3_counted(left, op, number, place));
        found.extend(self.lie_there(left, op, number, place));
        found.extend(self.one_player_has(left, op, number, place));
        found.extend(self.counters_on(left, op, number, place));
        found.extend(self.of_a_player(left, op, number, place));
        found
    }

    /// The places after a number of things as the comparison asks, with whether several follow.
    fn so_many(&self, op: &str, number: i64, place: &Place) -> Vec<(Place, bool)> {
        let mut found: Vec<(Place, bool)> = Vec::new();
        let value = json!(number);
        let mut push = |on: Option<Place>, many: bool| found.extend(on.map(|on| (on, many)));
        match (op, number) {
            ("Ge", 1..) => {
                for on in self.number(&value, place) {
                    push(self.lit(&on, "or more"), true);
                }
                if let Some(on) = self.lit(place, "at least") {
                    for on in self.number(&value, &on) {
                        push(Some(on), number > 1);
                    }
                }
                if number > 1
                    && let Some(on) = self.lit(place, "more than")
                {
                    for on in self.number(&json!(number - 1), &on) {
                        push(Some(on), number > 2);
                    }
                }
            }
            ("Le" | "Eq", 0) => push(self.lit(place, "no"), true),
            ("Le", 1..) => {
                for on in self.number(&value, place) {
                    push(self.lit(&on, "or fewer"), true);
                }
                if let Some(on) = self.lit(place, "fewer than") {
                    for on in self.number(&json!(number + 1), &on) {
                        push(Some(on), true);
                    }
                }
            }
            ("Eq", 1..) => {
                let on = self.lit(place, "exactly").unwrap_or_else(|| place.clone());
                for on in self.number(&value, &on) {
                    push(Some(on), number > 1);
                }
            }
            _ => {}
        }
        found
    }

    /// So many of a group: "two or more creatures", "a creature", "no creatures"; with whether they are several.
    pub(super) fn so_many_of(
        &self,
        op: &str,
        number: i64,
        sel: &[Value],
        place: &Place,
    ) -> Vec<(Place, bool)> {
        let mut found = Vec::new();
        for (on, many) in self.so_many(op, number, place) {
            found.extend(
                self.group(sel, many, &on)
                    .into_iter()
                    .map(|(on, _)| (on, many)),
            );
        }
        if (op, number) == ("Ge", 1) {
            found.extend(
                self.one_of(sel, false, place)
                    .into_iter()
                    .map(|(on, _)| (on, false)),
            );
        }
        found
    }

    /// Who of the players: "you", "an opponent" for one or more of what the opponents did together, a player named; with
    /// whether the verb has no "s".
    fn some_player(&self, who: &Value, any: bool, place: &Place) -> Vec<(Place, bool)> {
        let words = match who.as_str() {
            Some("Opponents") if any => "an opponent",
            Some("EachPlayer") if any => "a player",
            Some("Opponents" | "EachPlayer") => return Vec::new(),
            _ => return self.player(who, place),
        };
        self.lit(place, words)
            .map(|on| {
                (
                    on.saying(super::clx_names::someone(&json!("One"), words, false)),
                    false,
                )
            })
            .into_iter()
            .collect()
    }

    /// "You've cast a spell this turn", "an opponent lost life this turn", "you didn't attack with a creature this turn".
    fn done_this_turn(&self, left: &Value, op: &str, number: i64, place: &Place) -> Vec<Place> {
        let mut found = Vec::new();
        let Some(fields) = left
            .get("Tallied")
            .and_then(|tally| Self::fields(tally, &["who", "what"]))
        else {
            return found;
        };
        let (Some(who), Some(what)) = (
            fields.get("who"),
            fields.get("what").and_then(Value::as_str),
        ) else {
            return found;
        };
        if what == "DungeonsCompleted" && *who == you() && (op, number) == ("Ge", 1) {
            found.extend(self.lit(place, "you've completed a dungeon"));
            found.extend(self.lit(place, "you completed a dungeon"));
        }
        found.extend(self.happened(who, what, op, number, place));
        let Some((_, [base, past, perfect, one, many, _])) =
            DONE.iter().find(|(known, _)| *known == what)
        else {
            return found;
        };
        // The players' losses are added up: more than one says nothing of one of them, but for the most of one.
        let any = (op, number) == ("Ge", 1) || (op == "Ge" && what == "LifeLostMost");
        let mut verbs: Vec<(Place, bool)> = Vec::new();
        let none = matches!(op, "Le" | "Eq") && number == 0;
        for (on, _) in self.some_player(who, any, place) {
            if none {
                verbs.extend(
                    self.lit(&on, &format!("didn't {base}"))
                        .map(|on| (on, true)),
                );
            } else {
                verbs.extend(self.lit(&on, past).map(|on| (on, false)));
                verbs.extend(
                    self.lit(&on, &format!("has {perfect}"))
                        .map(|on| (on, false)),
                );
            }
        }
        if *who == you() {
            let words = if none { "you haven't" } else { "you've" };
            verbs.extend(
                self.lit(place, &format!("{words} {perfect}"))
                    .map(|on| (on, none)),
            );
        }
        let mut ends = Vec::new();
        for (on, none) in verbs {
            if none || (op, number) == ("Ge", 1) {
                ends.extend(self.lit(&on, one));
            }
            if none && !many.is_empty() && !many.starts_with('?') {
                ends.extend(self.lit(&on, &format!("any {many}")));
            }
            if none || many.is_empty() {
                continue;
            }
            if let Some(mass) = many.strip_prefix('?') {
                if op == "Ge" && number > 1 {
                    for on in self.number(&json!(number), &on) {
                        ends.extend(self.lit(&on, &format!("or more {mass}")));
                    }
                }
                continue;
            }
            for (on, several) in self.so_many(op, number, &on) {
                let one = one.trim_start_matches("a ");
                ends.extend(self.lit(&on, if several { many } else { one }));
            }
        }
        // "You attacked this turn".
        if what == "Attackers" && (none || (op, number) == ("Ge", 1)) {
            for (on, _) in self.some_player(who, any, place) {
                ends.extend(self.lit(&on, if none { "didn't attack" } else { "attacked" }));
            }
            if *who == you() && !none {
                ends.extend(self.lit(place, "you've attacked"));
            }
        }
        found.extend(ends.iter().filter_map(|on| self.lit(on, "this turn")));
        found
    }

    /// "A creature died this turn", "no permanents left the battlefield this turn".
    fn happened(
        &self,
        who: &Value,
        what: &str,
        op: &str,
        number: i64,
        place: &Place,
    ) -> Vec<Place> {
        let mut found = Vec::new();
        let Some((_, one, many, did)) = HAPPENED.iter().find(|(known, ..)| *known == what) else {
            return found;
        };
        let under = what.contains("Under") || what == "NonlandPermanentsLeft";
        let yours = *who == you() && under;
        if who != "EachPlayer" && !yours {
            return found;
        }
        let mut ends: Vec<Place> = Vec::new();
        for (on, several) in self.so_many(op, number, place) {
            ends.extend(self.lit(&on, if several { many } else { &one[2..] }));
        }
        if (op, number) == ("Ge", 1) {
            ends.extend(self.lit(place, one));
        }
        for on in ends {
            if yours {
                found.extend(self.lit(&on, &format!("{did} under your control this turn")));
                found.extend(self.lit(&on, &format!("you controlled {did} this turn")));
            } else {
                found.extend(self.lit(&on, &format!("{did} this turn")));
            }
        }
        found
    }

    /// What a player did or what happened this turn, told of a group: "you've cast a blue spell this turn", "another
    /// creature died under your control this turn".
    fn tallied(&self, left: &Value, op: &str, number: i64, place: &Place) -> Vec<Place> {
        let mut found = Vec::new();
        let Some(fields) = left
            .get("Tally")
            .and_then(|tally| Self::fields(tally, &["event", "who", "filter"]))
        else {
            return found;
        };
        let (Some(event), Some(mut who), Some(filter)) = (
            fields.get("event").and_then(Value::as_str),
            fields.get("who"),
            fields.get("filter").and_then(Value::as_array),
        ) else {
            return found;
        };
        let mut filter = filter.clone();
        let whose = without(&filter, "ControlledBy");
        if who == "EachPlayer"
            && let Some((owner, rest)) = &whose
        {
            who = owner;
            filter.clone_from(rest);
        } else if whose.is_some() {
            return found;
        }
        let any = (op, number) == ("Ge", 1);
        let tail = match who.as_str() {
            Some("You") => " under your control",
            Some("Opponents") if any => " under an opponent 's control",
            Some("EachPlayer") => "",
            _ if event == "SpellCast" => "",
            _ => return found,
        };
        match event {
            "SpellCast" => {
                filter.push(json!("Spell"));
                let mut starts = Vec::new();
                for (on, _) in self.some_player(who, any, place) {
                    starts.extend(self.lit(&on, "cast"));
                    starts.extend(self.lit(&on, "has cast"));
                }
                if *who == you() {
                    starts.extend(self.lit(place, "you've cast"));
                }
                for on in starts {
                    for (on, _) in self.so_many_of(op, number, &filter, &on) {
                        found.extend(self.lit(&on, "this turn"));
                    }
                }
            }
            "Died" | "Entered" => {
                let did = if event == "Died" {
                    let creature = filter.iter().any(|item| item["Type"] == "Creature")
                        || filter.iter().any(|item| item.get("Subtype").is_some());
                    if !creature {
                        return found;
                    }
                    &["died"][..]
                } else {
                    &["entered the battlefield", "entered"][..]
                };
                for (on, _) in self.so_many_of(op, number, &filter, place) {
                    for did in did {
                        found.extend(self.lit(&on, &format!("{did}{tail} this turn")));
                    }
                }
            }
            _ => {}
        }
        found
    }

    /// "There are seven or more cards in your graveyard", "you have no cards in hand", "three or more cards have been
    /// exiled with ~", "a Rat is attacking", "another creature is on the battlefield".
    fn lie_there(&self, left: &Value, op: &str, number: i64, place: &Place) -> Vec<Place> {
        let mut found = Vec::new();
        let Some(sel) = left.get("Count").and_then(Value::as_array) else {
            return found;
        };
        let zone = without(sel, "In");
        let controlled = without(sel, "ControlledBy").is_some();
        if zone.is_some() || !controlled {
            for there in ["there are", "there is", "there's"] {
                if let Some(on) = self.lit(place, there) {
                    for (on, several) in self.so_many_of(op, number, sel, &on) {
                        if several != (there == "there are") {
                            continue;
                        }
                        if zone.is_some() {
                            found.push(on);
                        } else {
                            found.extend(self.lit(&on, "on the battlefield"));
                        }
                    }
                }
            }
        }
        let is = |several: bool| if several { "are" } else { "is" };
        if let Some((zone, rest)) = &zone {
            // "You have a card in hand": whose hand it is the verb says.
            if zone == "Hand"
                && let Some((who, _)) = without(rest, "OwnedBy")
                && !["Opponents", "EachPlayer"].iter().any(|all| who == *all)
            {
                for on in self.has(&who, place) {
                    found.extend(self.in_hand(op, number, sel, &on));
                }
            }
            if let Some((with, rest)) = without(rest, "ExiledWith")
                && zone == "Exile"
            {
                let mut cards = rest;
                cards.push(json!({ "In": "Pile" }));
                for (on, several) in self.so_many_of(op, number, &cards, place) {
                    for verb in [is(several), "have been", "has been"] {
                        if (verb == "have been" && !several) || (verb == "has been" && several) {
                            continue;
                        }
                        if let Some(on) = self.lit(&on, &format!("{verb} exiled with")) {
                            found.extend(Self::places(self.object(&with, &on)));
                        }
                    }
                }
            }
        } else if !controlled {
            for (on, several) in self.so_many_of(op, number, sel, place) {
                found.extend(self.lit(&on, &format!("{} on the battlefield", is(several))));
            }
        }
        for (item, word) in [("Attacking", "attacking"), ("Blocking", "blocking")] {
            if let Some(at) = sel.iter().position(|one| one == item) {
                let mut rest = sel.clone();
                rest.remove(at);
                for (on, several) in self.so_many_of(op, number, &rest, place) {
                    found.extend(self.lit(&on, &format!("{} {word}", is(several))));
                }
            }
        }
        found
    }

    /// So many cards "in hand".
    fn in_hand(&self, op: &str, number: i64, sel: &[Value], place: &Place) -> Vec<Place> {
        let mut cards = unzoned(sel);
        cards.retain(|item| item.get("OwnedBy").is_none());
        self.so_many_of(op, number, &cards, place)
            .into_iter()
            .filter_map(|(on, _)| self.lit(&on, "in hand"))
            .collect()
    }

    /// The places after a player and "have" or "has".
    fn has(&self, who: &Value, place: &Place) -> Vec<Place> {
        self.player(who, place)
            .into_iter()
            .filter_map(|(on, bare)| self.lit(&on, if bare { "have" } else { "has" }))
            .collect()
    }

    /// What one of several players has: "an opponent has eight or more cards in their graveyard", "a graveyard has twenty
    /// or more cards in it".
    fn one_player_has(&self, left: &Value, op: &str, number: i64, place: &Place) -> Vec<Place> {
        let mut found = Vec::new();
        let Some(fields) = left
            .get("Largest")
            .and_then(|most| Self::fields(most, &["who", "of"]))
        else {
            return found;
        };
        let (Some(who), Some(of)) = (
            fields.get("who").and_then(Value::as_str),
            fields.get("of").and_then(Value::as_array),
        ) else {
            return found;
        };
        let someone = match who {
            "Opponents" => "an opponent",
            "EachPlayer" => "a player",
            _ => return found,
        };
        if op != "Ge" {
            return found;
        }
        let zone = without(of, "In").map(|(zone, _)| zone);
        let mut cards = unzoned(of);
        cards.retain(|item| {
            item.get("OwnedBy") != Some(&you()) && item.get("ControlledBy") != Some(&you())
        });
        match zone.as_ref().and_then(Value::as_str) {
            None => {
                if let Some(on) = self.lit(place, &format!("{someone} controls")) {
                    found.extend(Self::places(self.so_many_of(op, number, &cards, &on)));
                }
            }
            Some("Hand") => {
                if let Some(on) = self.lit(place, &format!("{someone} has")) {
                    found.extend(self.in_hand(op, number, of, &on));
                }
            }
            Some(zone @ ("Graveyard" | "Library")) => {
                let zone = zone.to_lowercase();
                if let Some(on) = self.lit(place, &format!("{someone} has")) {
                    for (on, _) in self.so_many_of(op, number, &cards, &on) {
                        found.extend(self.lit(&on, &format!("in their {zone}")));
                    }
                }
                if who == "EachPlayer"
                    && let Some(on) = self.lit(place, &format!("a {zone} has"))
                {
                    for (on, _) in self.so_many_of(op, number, &cards, &on) {
                        found.extend(self.lit(&on, "in it"));
                    }
                }
            }
            _ => {}
        }
        found
    }

    /// "There are two or more oil counters on ~", "it had a +1/+1 counter on it".
    fn counters_on(&self, left: &Value, op: &str, number: i64, place: &Place) -> Vec<Place> {
        let mut found = Vec::new();
        let (of, kind) = if let Some(held) = left.get("Counters") {
            let Some(fields) = Self::fields(held, &["on", "counter"]) else {
                return found;
            };
            let (Some(of), Some(kind)) = (fields.get("on"), fields.get("counter")) else {
                return found;
            };
            (of, format!("{} ", counter(kind)))
        } else if let Some(of) = left.get("AnyCounters") {
            (of, String::new())
        } else {
            return found;
        };
        let held = |on: &Place| -> Vec<(Place, bool)> {
            let mut ends = Vec::new();
            for (on, several) in self.so_many(op, number, on) {
                let word = if several { "counters" } else { "counter" };
                ends.extend(
                    self.lit(&on, &format!("{kind}{word}"))
                        .map(|on| (on, several)),
                );
            }
            if (op, number) == ("Ge", 1) {
                for article in ["a", "an"] {
                    ends.extend(
                        self.lit(on, &format!("{article} {kind}counter"))
                            .map(|on| (on, false)),
                    );
                }
            }
            ends
        };
        if super::clx_names::names_player(of)
            || place
                .find(plain(of), true)
                .is_some_and(|at| place.said[at].player)
        {
            for on in self.has(of, place) {
                found.extend(Self::places(held(&on)));
            }
            return found;
        }
        for (on, many) in self.object(of, place) {
            if many {
                continue;
            }
            for verb in ["has", "had"] {
                if let Some(on) = self.lit(&on, verb) {
                    found.extend(held(&on).iter().filter_map(|(on, _)| self.lit(on, "on it")));
                }
            }
        }
        for (there, several) in [
            ("there are", true),
            ("there is", false),
            ("there were", true),
        ] {
            if let Some(on) = self.lit(place, there) {
                for (on, all) in held(&on) {
                    if all == several
                        && let Some(on) = self.lit(&on, "on")
                    {
                        let named = self.object(of, &on).into_iter().filter(|(_, many)| !many);
                        found.extend(named.map(|(on, _)| on));
                    }
                }
            }
        }
        found
    }

    /// What a player has: life, a full party, permanents with different names.
    fn of_a_player(&self, left: &Value, op: &str, number: i64, place: &Place) -> Vec<Place> {
        let mut found = Vec::new();
        if left.get("Party") == Some(&you()) && matches!(op, "Ge" | "Eq") && number == 4 {
            found.extend(self.lit(place, "you have a full party"));
        }
        if left == "Promised" {
            match (op, number) {
                ("Ge" | "Eq", 1) => found.extend(self.lit(place, "the gift was promised")),
                ("Le" | "Eq", 0) => found.extend(self.lit(place, "the gift wasn't promised")),
                _ => {}
            }
        }
        if let Some(who) = left.get("Life") {
            for on in self.has(who, place) {
                let exact = self.lit(&on, "exactly");
                let on = if op == "Eq" { exact.unwrap_or(on) } else { on };
                for on in self.number(&json!(number), &on) {
                    let words = match op {
                        "Ge" => "or more life",
                        "Le" => "or less life",
                        _ => "life",
                    };
                    found.extend(self.lit(&on, words));
                }
            }
        }
        if let Some(stat) = left.get("Stat")
            && let Some(fields) = Self::fields(stat, &["of", "stat"])
            && fields.get("stat") == Some(&json!("ManaSpent"))
            && let Some(of) = fields.get("of")
        {
            for (on, _) in self.so_many(op, number, place) {
                if let Some(on) = self.lit(&on, "mana was spent to cast") {
                    found.extend(Self::places(self.object(of, &on)));
                }
            }
        }
        for (key, words) in [
            ("Distinct", "with different names"),
            ("MostCommon", "with the same name"),
        ] {
            if let Some(fields) = left
                .get(key)
                .and_then(|most| Self::fields(most, &["of", "stat"]))
                && fields.get("stat") == Some(&json!("Name"))
                && number > 1
                && let Some(sel) = fields.get("of").and_then(Value::as_array)
                && let Some((who, rest)) = without(sel, "ControlledBy")
            {
                for (on, bare) in self.player(&who, place) {
                    if let Some(on) = self.lit(&on, if bare { "control" } else { "controls" }) {
                        for (on, _) in self.so_many_of(op, number, &rest, &on) {
                            found.extend(self.lit(&on, words));
                        }
                    }
                }
            }
        }
        for (key, did) in [
            ("Destroyed", "destroyed"),
            ("CleDied", "died"),
            ("Exiled", "exiled"),
        ] {
            if let Some(sel) = left.get(key).and_then(Value::as_array)
                && !sel.is_empty()
            {
                for (on, several) in self.so_many_of(op, number, sel, place) {
                    let verbs = match (key, several) {
                        ("CleDied", false) => &["died", "dies"][..],
                        ("CleDied", true) => &["died"][..],
                        (_, true) => &["were ?", "are ?"][..],
                        (_, false) => &["was ?", "is ?"][..],
                    };
                    for verb in verbs {
                        found
                            .extend(self.lit(&on, &format!("{} this way", verb.replace('?', did))));
                    }
                }
            }
        }
        found
    }

    /// Who has more: "an opponent controls more creatures than you", "that player has more cards in hand than you".
    fn more_than(&self, left: &Value, op: &str, right: &Value, place: &Place) -> Vec<Place> {
        let mut found = Vec::new();
        if op != "Gt" {
            return found;
        }
        if let (Some(who), Some(other)) = (left.get("Life"), right.get("Life")) {
            for on in self.has(who, place) {
                if let Some(on) = self.lit(&on, "more life than") {
                    found.extend(Self::places(self.player(other, &on)));
                }
            }
        }
        // What is counted for one player, and the start "an opponent controls" or "you have".
        let split = |sel: &[Value]| -> Option<(Value, Vec<Value>, bool)> {
            if let Some((who, rest)) = without(sel, "ControlledBy") {
                return Some((who, rest, false));
            }
            let (who, rest) = without(sel, "OwnedBy")?;
            let hand = rest.iter().any(|item| item == &json!({ "In": "Hand" }));
            hand.then(|| (who, unzoned(&rest), true))
        };
        let most = |amount: &Value| -> Option<(Value, Vec<Value>, bool)> {
            let fields = Self::fields(amount.get("Largest")?, &["who", "of"])?;
            let mut of = fields.get("of")?.as_array()?.clone();
            of.retain(|item| {
                item.get("ControlledBy") != Some(&you()) && item.get("OwnedBy") != Some(&you())
            });
            let hand = of.iter().any(|item| item == &json!({ "In": "Hand" }));
            if !hand && of.iter().any(|item| item.get("In").is_some()) {
                return None;
            }
            Some((fields.get("who")?.clone(), unzoned(&of), hand))
        };
        let plain_count = |amount: &Value| {
            amount
                .get("Count")
                .and_then(Value::as_array)
                .and_then(|sel| split(sel))
        };
        let first = most(left).or_else(|| plain_count(left));
        let second = most(right).or_else(|| plain_count(right));
        let (Some((who, what, hand)), Some((other, same, too))) = (first, second) else {
            return found;
        };
        let several = |who: &Value| {
            ["Opponents", "EachPlayer", "OtherPlayers"]
                .iter()
                .any(|all| who == *all)
        };
        // What several players have together is no more than what one has.
        if what != same
            || hand != too
            || (several(&who) && left.get("Largest").is_none())
            || (several(&other) && (right.get("Largest").is_none() || other == "EachPlayer"))
        {
            return found;
        }
        let verb = if hand {
            ["have", "has"]
        } else {
            ["control", "controls"]
        };
        for (on, bare) in self.some_player(&who, true, place) {
            let Some(on) = self.lit(&on, &format!("{} more", verb[usize::from(!bare)])) else {
                continue;
            };
            for (on, _) in self.group(&what, true, &on) {
                let on = if hand {
                    self.lit(&on, "in hand")
                } else {
                    Some(on)
                };
                let Some(on) = on.and_then(|on| self.lit(&on, "than")) else {
                    continue;
                };
                found.extend(Self::places(self.player(&other, &on)));
            }
        }
        found
    }

    /// How the spell was cast: "~ 's sneak cost was paid", "evidence was collected", "~ was bargained".
    fn how_cast(&self, condition: &Value, place: &Place) -> Vec<Place> {
        let (fact, yes) = match condition.get("Not") {
            Some(fact) => (fact, false),
            None => (condition, true),
        };
        let was = if yes { "was" } else { "wasn't" };
        let mut found = Vec::new();
        if fact == "AdditionalCostPaid" {
            for words in [
                format!("evidence {was} collected"),
                format!("~ {was} bargained"),
                format!("~ 's additional cost {was} paid"),
                format!("~ {was} cast using teamwork"),
                format!("the gift {was} promised"),
            ] {
                found.extend(self.lit(place, &words));
            }
            // What the cost beholds the clause of the cost says.
            for article in ["a", "an"] {
                if let Some(on) = self.lit(place, article) {
                    found.extend(self.lit(&on.on(1), &format!("{was} beheld")));
                }
            }
        }
        if fact == "Kicked" {
            found.extend(self.lit(place, &format!("~ {was} kicked")));
        }
        let way = fact.get("CastWith").or_else(|| {
            let count = fact.get("CountOf")?;
            let [quality] = count.get("selector")?.as_array()?.as_slice() else {
                return None;
            };
            (count.get("subject")? == "This"
                && count.get("op")? == "Ge"
                && count.get("right")? == &json!(1))
                .then(|| quality.get("CastWith"))?
        });
        // "The {1}{B} cost was paid": the one cost the spell may be cast for instead; its own line says the amount.
        if way == Some(&json!("Alternative")) {
            let named = self.lit(place, "the").and_then(|on| {
                let mana = |on: &Place| self.words.get(on.at).is_some_and(|w| w.starts_with('{'));
                let mut end = on.clone();
                while mana(&end) {
                    end = end.on(1);
                }
                (end.at > on.at).then_some(end)
            });
            let that = self.lit(place, "that");
            for on in [named, that].into_iter().flatten() {
                found.extend(self.lit(&on, &format!("cost {was} paid")));
            }
        }
        if let Some(way) = way
            .and_then(Value::as_str)
            .filter(|way| *way != "Alternative")
        {
            found.extend(self.lit(
                place,
                &format!("~ 's {} cost {was} paid", way.to_lowercase()),
            ));
        }
        found
    }

    /// "It's your turn", "it isn't that player's turn", "it's your main phase".
    fn turn_of(&self, condition: &Value, place: &Place) -> Vec<Place> {
        let mut found = Vec::new();
        let (fact, mut yes) = match condition.get("Not") {
            Some(fact) => (fact, false),
            None => (condition, true),
        };
        let mut who = you();
        let mut fact = fact;
        // "Of the players named, those whose turn it is": one of them.
        if let Some(compare) = fact.get("Compare")
            && let Some(among) = compare
                .get("left")
                .and_then(|left| left.get("Players"))
                .and_then(|players| players.get("PlayersWhere"))
            && let (Some(one), Some(test)) = (among.get("who"), among.get("test"))
            && !["EachPlayer", "Opponents", "OtherPlayers"]
                .iter()
                .any(|all| one == *all)
        {
            match (compare["op"].as_str(), compare["right"].as_i64()) {
                (Some("Ge" | "Eq"), Some(1)) | (Some("Gt"), Some(0)) => {}
                (Some("Eq"), Some(0)) | (Some("Lt"), Some(1)) => yes = !yes,
                _ => return found,
            }
            who = one.clone();
            fact = test;
            if let Some(not) = test.get("Not") {
                yes = !yes;
                fact = not;
            }
        }
        let cast = json!({ "CountOf": {
            "subject": "This", "selector": [{ "WasCast": { "by": "You" } }], "op": "Ge", "right": 1
        } });
        let main =
            json!({ "All": ["YourTurn", { "Any": [{ "Step": "Main1" }, { "Step": "Main2" }] }] });
        let cast_in_main = json!({
            "All": [cast, { "Any": [{ "Step": "Main1" }, { "Step": "Main2" }] }, "YourTurn"]
        });
        // A spell cast in a main phase resolves in it.
        if *fact == cast_in_main && yes && who == you() {
            found.extend(self.lit(place, "you cast ~ during your main phase"));
        }
        let noun = if fact == "YourTurn" {
            "turn"
        } else if *fact == main && who == you() {
            "main phase"
        } else {
            return found;
        };
        let starts = if yes {
            &["it's"][..]
        } else {
            &["it isn't", "it's not"][..]
        };
        for on in starts.iter().filter_map(|words| self.lit(place, words)) {
            for on in self.owner(&who, &on) {
                found.extend(self.lit(&on, noun));
            }
        }
        found
    }

    /// What one object has: "it has flying", "that creature has mana value 3 or less", "its power is 4 or greater".
    pub(super) fn has_it(
        &self,
        subject: &Value,
        sel: &[Value],
        yes: bool,
        place: &Place,
    ) -> Vec<Place> {
        let mut found = Vec::new();
        let nouns = place
            .find(plain(subject), true)
            .map_or_default(|at| place.said[at].nouns.clone());
        let asked: Vec<&Value> = sel
            .iter()
            .filter(|item| {
                let kind = item.get("Type").and_then(Value::as_str);
                !kind.is_some_and(|kind| nouns.contains(&kind.to_lowercase()))
            })
            .collect();
        let [one] = asked.as_slice() else {
            return found;
        };
        let mut starts = Vec::new();
        for (on, many) in self.object(subject, place) {
            if !many {
                starts.extend(self.lit(&on, if yes { "has" } else { "doesn't have" }));
                starts.extend(self.lit(&on, if yes { "had" } else { "didn't have" }));
            }
        }
        if let Some(keyword) = one.get("HasKeyword") {
            for word in self.keyword(keyword) {
                found.extend(starts.iter().filter_map(|on| self.lit(on, &word)));
            }
        }
        if let Some(name) = one.get("HasKeywordNamed").and_then(Value::as_str) {
            found.extend(
                starts
                    .iter()
                    .filter_map(|on| self.lit(on, &name.to_lowercase())),
            );
        }
        if let Some(kind) = one.get("HasCounter") {
            for article in ["a", "an"] {
                let words = format!("{article} {} counter on it", counter(kind));
                found.extend(starts.iter().filter_map(|on| self.lit(on, &words)));
            }
        }
        if *one == "HasAnyCounter" {
            for words in [
                "a counter on it",
                "counters on it",
                "one or more counters on it",
            ] {
                found.extend(starts.iter().filter_map(|on| self.lit(on, words)));
            }
        }
        if let Some(compare) = one.get("Compare").filter(|_| yes)
            && let Some(stat) = compare.get("stat").and_then(stat_word)
        {
            for on in starts.iter().filter_map(|on| self.lit(on, stat)) {
                found.extend(self.compares(compare, &on));
            }
            for on in self.owner(subject, place) {
                for verb in ["is", "was"] {
                    if let Some(on) = self.lit(&on, &format!("{stat} {verb}")) {
                        found.extend(self.compares(compare, &on));
                    }
                }
            }
        }
        found
    }

    /// Two conditions of one subject, named once: "you control a Forest and a Plains", "you gained or lost life this turn".
    fn two_of_one(&self, a: &Value, b: &Value, joint: &str, place: &Place) -> Vec<Place> {
        let mut found = Vec::new();
        for joint in [joint.to_owned(), format!("{joint} if")] {
            for on in self.condition(a, place) {
                if let Some(on) = self.lit(&on, &joint) {
                    found.extend(self.condition(b, &on));
                }
            }
        }
        let end = self.words[place.at..]
            .iter()
            .position(|word| word == "," || word == ".")
            .map_or(self.words.len(), |more| place.at + more);
        let Some(at) = (place.at + 1..end).find(|&at| self.words[at] == joint) else {
            return found;
        };
        // The second with the words of the first before it: "you control a Forest and [you control] a Plains".
        for shared in 1..=2 {
            if place.at + shared >= at {
                break;
            }
            let head = &self.words[place.at..place.at + shared];
            let mut words = self.words[..=at].to_vec();
            words.extend_from_slice(head);
            words.extend_from_slice(&self.words[at + 1..]);
            let script = self.with_words(&words);
            for on in self.condition(a, place) {
                if on.at != at {
                    continue;
                }
                if let Some(on) = script.lit(&on, joint) {
                    for mut on in script.condition(b, &on) {
                        if on.at > at + shared {
                            on.at -= shared;
                            found.push(on);
                        }
                    }
                }
            }
            // The object of both once at the end: "gained or lost life this turn".
            let mut first = self.words[..at].to_vec();
            first.extend(
                self.words
                    .iter()
                    .skip(at + 2)
                    .take(end.saturating_sub(at + 2))
                    .cloned(),
            );
            let reach = first.len();
            let whole = |on: &Place| on.at == reach;
            if self
                .with_words(&first)
                .condition(a, place)
                .iter()
                .any(whole)
            {
                let mut second = self.words[..place.at + shared].to_vec();
                second.extend_from_slice(&self.words[at + 1..]);
                let less = self.words.len() - second.len();
                for mut on in self.with_words(&second).condition(b, place) {
                    if on.at + less == end {
                        on.at = end;
                        found.push(on);
                    }
                }
            }
        }
        found
    }
}
