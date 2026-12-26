//! czb: activated abilities whose cost or limit the other writers have no words for: each cost said by itself in the
//! printed order ("{1}, sacrifice another creature"), a number the player picks as they pay ("exile one or more creature
//! cards from your graveyard"), and the limits after the steps ("activate only during your turn and only if ...").

use serde_json::{Value, json};

use super::clx_groups::{counter, owner_in};
use super::clx_names::{this, you};
use super::clx_steps::{entry, list};
use super::clx_text::Place;
use super::clx_toward::Script;

/// What stands among the bound amounts for a number picked while paying: the nouns and the verb it was paid with.
const PAID: &str = "?paid";

/// What stands among the bound amounts for the verb of what was given up as a cost.
const GAVE: &str = "?gave";

/// One limit on when an ability may be activated.
#[derive(Clone, PartialEq)]
enum Limit {
    /// Words that say it whole, in any of these ways.
    Said(&'static [&'static str]),
    /// "If ...".
    If(Value),
}

/// The words for the time a condition asks for.
fn time_words(when: &Value) -> Option<&'static [&'static str]> {
    let step = when.get("Step").and_then(Value::as_str);
    Some(match (when.as_str(), step) {
        (Some("YourTurn"), _) => &["during your turn"],
        (Some("InCombat"), _) => &["during combat"],
        (_, Some("Upkeep")) => &["during an upkeep step"],
        (_, Some("DeclareAttackers")) => &["during the declare attackers step"],
        (_, Some("DeclareBlockers")) => &["during the declare blockers step"],
        _ => return None,
    })
}

/// The limits of an ability, one for each thing it asks.
fn limits(body: &Value) -> Option<Vec<Limit>> {
    let mut found = Vec::new();
    match body.get("timing").and_then(Value::as_str) {
        None if body.get("timing").is_none() => {}
        Some("Sorcery") => found.push(Limit::Said(&["as a sorcery"])),
        _ => return None,
    }
    if let Some(when) = body.get("condition") {
        let mut asked = match when.get("All").and_then(Value::as_array) {
            Some(all) => all.clone(),
            None => vec![when.clone()],
        };
        let pairs: [([Value; 2], &'static [&'static str]); 2] = [
            (
                [json!("YourTurn"), json!({ "Step": "Upkeep" })],
                &["during your upkeep"],
            ),
            (
                [json!("InCombat"), json!({ "Not": { "Step": "EndCombat" } })],
                &["before the end of combat step"],
            ),
        ];
        for (pair, words) in pairs {
            if pair.iter().all(|one| asked.contains(one)) {
                asked.retain(|one| !pair.contains(one));
                found.push(Limit::Said(words));
            }
        }
        for one in asked {
            found.push(match time_words(&one) {
                Some(words) => Limit::Said(words),
                None if one == json!({ "Not": { "Among": "ActivePlayer" } }) => {
                    Limit::Said(&["if it's not your turn"])
                }
                None => Limit::If(one),
            });
        }
    }
    match body.get("limit").and_then(Value::as_str) {
        None if body.get("limit").is_none() => {}
        Some("OncePerTurn") => found.push(Limit::Said(&["once each turn"])),
        _ => return None,
    }
    Some(found)
}

/// The costs of an ability one by one: a cost of mana alone is written as its text.
pub(super) fn costs(cost: &Value) -> Vec<Value> {
    match cost {
        Value::String(_) => vec![json!({ "Mana": cost })],
        Value::Array(all) => all.clone(),
        _ => Vec::new(),
    }
}

/// The places alone, without the nouns said there.
fn ends(all: Vec<(Place, Vec<String>)>) -> Vec<Place> {
    all.into_iter().map(|(on, _)| on).collect()
}

impl Script<'_> {
    /// An activated ability said cost by cost and limit by limit.
    pub(super) fn activated(&self, body: &Value, place: &Place) -> Vec<Place> {
        let known = [
            "cost",
            "targets",
            "effects",
            "timing",
            "condition",
            "limit",
            "by",
            "from",
        ];
        let others = body.get("by") == Some(&json!("Opponents"));
        let fits = Self::fields(body, &known).is_some()
            && (body.get("by").is_none() || others)
            && body.get("from").is_none_or(|from| *from == "Graveyard");
        let (true, Some(limits)) = (fits, limits(body)) else {
            return Vec::new();
        };
        let mut found = Vec::new();
        for mut on in self.costs_paid(&costs(&body["cost"]), place) {
            let Some(next) = self.lit(&on, ":") else {
                continue;
            };
            on = Place {
                fresh: true,
                doer: None,
                ..next
            };
            on.said.clear();
            on = on.saying(this());
            if body.get("from").is_some() {
                on = on.owned(&json!("This"), Some(&you()));
                on.zones.push((json!("This"), "Graveyard".to_owned()));
            }
            for on in self.body(body, &on) {
                if others {
                    if let Some(on) =
                        self.lit(&on, ". only your opponents may activate this ability")
                    {
                        found.extend(self.limited(&limits, true, &on));
                    }
                } else {
                    found.extend(self.limited(&limits, false, &on));
                }
            }
        }
        found
    }

    /// The places after all the costs, in any order the clause has them.
    pub(super) fn costs_paid(&self, costs: &[Value], place: &Place) -> Vec<Place> {
        // "Sacrifice one or more artifacts": the least number is said with the number.
        let least = costs.iter().any(|cost| *cost == json!({ "XAtLeast": 1 }));
        let costs: Vec<&Value> = costs
            .iter()
            .filter(|cost| cost.get("XAtLeast").is_none() || **cost != json!({ "XAtLeast": 1 }))
            .collect();
        if costs.is_empty() || costs.len() > 5 {
            return Vec::new();
        }
        let mut ways = vec![(0_u32, place.clone())];
        let mut found = Vec::new();
        let all = (1_u32 << costs.len()) - 1;
        while let Some((done, on)) = ways.pop() {
            if done == all {
                found.push(on);
                continue;
            }
            // "Remove ten counters from among permanents you control and sacrifice ~": the last cost follows an "and".
            let final_one = (done ^ all).is_power_of_two();
            let after = if done == 0 {
                vec![on]
            } else {
                let and = final_one.then(|| self.lit(&on, "and")).flatten();
                self.lit(&on, ",").into_iter().chain(and).collect()
            };
            for on in after {
                for (at, cost) in costs.iter().enumerate() {
                    if done & (1 << at) != 0 {
                        continue;
                    }
                    for next in self.one_cost(cost, least, &on) {
                        ways.push((done | 1 << at, next));
                    }
                    // "Sacrifice ~ and a creature you control".
                    let own = [
                        ("SacrificeSelf", "Sacrifice", "sacrifice ~ and"),
                        ("ExileSelf", "ExilePermanents", "exile ~ and"),
                    ];
                    for (this, other, words) in own {
                        if **cost != json!(this) {
                            continue;
                        }
                        let Some(on) = self.lit(&on, words) else {
                            continue;
                        };
                        for (second, cost) in costs.iter().enumerate() {
                            if done & (1 << second) == 0
                                && let Some(body) = cost.get(other)
                            {
                                for next in self.given_up(other, body, least, &on) {
                                    ways.push((done | 1 << at | 1 << second, next));
                                }
                            }
                        }
                    }
                }
            }
        }
        found
    }

    /// One cost, in the words of the other writers or in those here.
    pub(super) fn one_cost(&self, cost: &Value, least: bool, place: &Place) -> Vec<Place> {
        let picks = entry(cost).is_some_and(|(_, body)| body.get("count") == Some(&json!("X")));
        let mut found = self.worded("cost", cost, place);
        if !picks && found.is_empty() {
            let alone =
                json!({ "Activated": { "cost": [cost], "effects": [{ "Proliferate": {} }] } });
            let stood = Self::stood_whole(&alone);
            for (mut head, tail) in self.frames(&stood) {
                if head.last().is_some_and(|word| word == ":") {
                    head.pop();
                    if tail.is_empty() {
                        found.extend(self.follow(&head, &stood, place, false));
                    }
                }
            }
        }
        let Some((kind, body)) = entry(cost).filter(|_| found.is_empty()) else {
            return found;
        };
        let verb = match kind {
            "Sacrifice" => "sacrifice",
            "Discard" => "discard",
            "TapPermanents" => "tap",
            "ExileFromGraveyard" | "ExilePermanents" => "exile",
            "RemoveCounters" | "RemoveCountersAmong" => "remove",
            "PayEnergy" => "pay",
            _ => return found,
        };
        let Some(on) = self.lit(place, verb) else {
            return found;
        };
        match kind {
            "PayEnergy" => {
                for on in self.number(body, &on) {
                    found.extend(self.lit(&on, "{e}"));
                }
            }
            "RemoveCounters" | "RemoveCountersAmong" => {
                found.extend(self.counters_paid(kind, body, least, &on));
            }
            _ => {
                found.extend(self.given_up(kind, body, least, &on));
                if matches!(kind, "TapPermanents" | "Sacrifice") {
                    found.extend(self.host_paid(body, &on));
                }
            }
        }
        found
    }

    /// How many are paid, with the place after the number: a word for one, a number, or what the player picks.
    fn how_many_paid(
        &self,
        count: Option<&Value>,
        least: bool,
        place: &Place,
    ) -> Vec<(Place, bool)> {
        match count {
            Some(count) if count == "X" => {
                let words = if least {
                    "one or more"
                } else {
                    "any number of"
                };
                let mut found: Vec<(Place, bool)> = self
                    .lit(place, words)
                    .map(|on| (on, true))
                    .into_iter()
                    .collect();
                if !least && let Some(on) = self.lit(place, "x") {
                    found.push((on, false));
                }
                found
            }
            Some(count) => {
                let after = self.number(count, place).into_iter();
                after.map(|on| (on, false)).collect()
            }
            None => vec![(place.clone(), false)],
        }
    }

    /// The things given up for a cost: "another creature", "two other cards from your graveyard", "one or more artifacts".
    fn given_up(&self, kind: &str, body: &Value, least: bool, place: &Place) -> Vec<Place> {
        if Self::fields(body, &["filter", "count"]).is_none() {
            return Vec::new();
        }
        let mut sel = list(body, "filter").to_vec();
        let mine = json!({ "ControlledBy": "You" });
        let done = match kind {
            "Sacrifice" => {
                sel.retain(|item| *item != mine);
                "sacrificed"
            }
            "Discard" => {
                sel.push(json!({ "In": "Pile" }));
                "discarded"
            }
            "TapPermanents" => "tapped",
            "ExileFromGraveyard" => {
                sel.retain(|item| *item != json!({ "OwnedBy": "You" }));
                sel.extend([json!({ "OwnedBy": "You" }), json!({ "In": "Graveyard" })]);
                "exiled"
            }
            "ExilePermanents" => "exiled",
            _ => return Vec::new(),
        };
        let mut wide = sel.clone();
        if matches!(kind, "TapPermanents" | "ExilePermanents" | "Sacrifice")
            && !wide.contains(&mine)
        {
            wide.push(mine);
        }
        if kind == "TapPermanents" && !wide.contains(&json!("Untapped")) {
            wide.push(json!("Untapped"));
        }
        // What is sacrificed is the player's own, said or not; what is tapped or exiled is said to be.
        let groups: Vec<&Vec<Value>> = match kind {
            "Sacrifice" => vec![&sel, &wide],
            "TapPermanents" | "ExilePermanents" => vec![&wide],
            _ => vec![&sel],
        };
        let mut found = Vec::new();
        for (on, picks) in self.how_many_paid(body.get("count"), least, place) {
            for sel in &groups {
                let all = if body.get("count").is_some() {
                    self.group(sel, true, &on)
                } else {
                    let mut all = self.one_of(sel, false, &on);
                    all.extend(self.either_card(sel, &on));
                    all
                };
                for (mut on, nouns) in all {
                    on.lets.push((GAVE.to_owned(), json!(done)));
                    if picks {
                        on.lets.push((PAID.to_owned(), json!([done, nouns])));
                    }
                    if !found.iter().any(|known: &Place| known.at == on.at) {
                        found.push(on);
                    }
                }
            }
        }
        found
    }

    /// "A land card or Shrine card", "a Mountain card or a red card".
    fn either_card(&self, sel: &[Value], place: &Place) -> Vec<(Place, Vec<String>)> {
        let [either, pile] = sel else {
            return Vec::new();
        };
        let [one, other] = list(either, "AnyOf") else {
            return Vec::new();
        };
        let mut found = Vec::new();
        for (on, _) in self.one_of(&[one.clone(), pile.clone()], false, place) {
            if let Some(on) = self.lit(&on, "or") {
                let rest = [other.clone(), pile.clone()];
                let mut ends = self.one_of(&rest, false, &on);
                ends.extend(self.group(&rest, false, &on));
                found.extend(
                    ends.into_iter()
                        .map(|(on, _)| (on, vec!["card".to_owned()])),
                );
            }
        }
        found
    }

    /// "Fifty charge counters from ~", "a time counter from a permanent you control", "one or more +1/+1 counters from
    /// among creatures you control".
    fn counters_paid(&self, kind: &str, body: &Value, least: bool, place: &Place) -> Vec<Place> {
        let among = kind == "RemoveCountersAmong";
        let mut found = Vec::new();
        if Self::fields(body, &["counter", "count", "from"]).is_none() {
            return found;
        }
        let named = body
            .get("counter")
            .map_or_else(String::new, |kind| format!("{} ", counter(kind)));
        let mut sel = list(body, "from").to_vec();
        let whole = body.get("from").is_some_and(Value::is_array);
        if whole && owner_in(&sel).is_none() {
            sel.push(json!({ "ControlledBy": "You" }));
        }
        for (on, picks) in self.how_many_paid(body.get("count"), least, place) {
            let many = body.get("count").is_some_and(|count| *count != json!(1));
            let words: Vec<String> = if many {
                vec![format!("{named}counters from")]
            } else {
                ["a", "an"]
                    .map(|a| format!("{a} {named}counter from"))
                    .to_vec()
            };
            for on in words.iter().filter_map(|words| self.lit(&on, words)) {
                let ends: Vec<Place> = if !whole {
                    self.lit(&on, "~").into_iter().collect()
                } else if many && among {
                    let on = self.lit(&on, "among");
                    on.map_or_else(Vec::new, |on| ends(self.group(&sel, true, &on)))
                } else {
                    ends(self.one_of(&sel, false, &on))
                };
                for mut on in ends {
                    if picks {
                        on.lets.push((
                            PAID.to_owned(),
                            json!(["removed", [format!("{named}counter")]]),
                        ));
                    }
                    found.push(on);
                }
            }
        }
        found
    }

    /// Whether "X" is a number the player picked with other words while paying.
    pub(super) fn picked_x(place: &Place) -> Option<&Value> {
        let paid = place.lets.iter().rev().find(|(name, _)| name == PAID);
        paid.map(|(_, paid)| paid)
    }

    /// "The number of creatures sacrificed this way", of what was given up as the cost was paid.
    pub(super) fn number_paid(&self, place: &Place) -> Vec<Place> {
        let on = self.lit(place, "the number of");
        on.map_or_else(Vec::new, |on| self.things_paid(true, &on))
    }

    /// "Creature sacrificed this way", "counters removed this way".
    pub(super) fn things_paid(&self, many: bool, place: &Place) -> Vec<Place> {
        let Some(paid) = Self::picked_x(place) else {
            return Vec::new();
        };
        let done = paid[0].as_str().unwrap_or_default();
        let end = if many { "s" } else { "" };
        let mut nouns: Vec<&str> = Vec::new();
        nouns.extend(
            paid[1]
                .as_array()
                .into_iter()
                .flatten()
                .filter_map(Value::as_str),
        );
        nouns.push("card");
        nouns
            .iter()
            .filter(|noun| **noun != "card" || matches!(done, "exiled" | "discarded"))
            .filter_map(|noun| self.lit(place, &format!("{noun}{end} {done} this way")))
            .take(1)
            .collect()
    }

    /// "Creature sacrificed this way" of a count among what was paid.
    pub(super) fn among_paid(&self, amount: &Value, many: bool, place: &Place) -> Vec<Place> {
        let counted = &amount["CountOf"];
        let gave = place.lets.iter().rev().find(|(name, _)| name == GAVE);
        let fits = counted["of"] == "Paid" && Self::fields(counted, &["of", "filter"]).is_some();
        let Some((_, done)) = gave.filter(|_| fits) else {
            return Vec::new();
        };
        let mut sel = list(counted, "filter").to_vec();
        if sel.is_empty() {
            return Vec::new();
        }
        sel.push(json!({ "In": "Table" }));
        let words = format!("{} this way", done.as_str().unwrap_or_default());
        let after = self.group(&sel, many, place).into_iter();
        after.filter_map(|(on, _)| self.lit(&on, &words)).collect()
    }

    /// The limits after the steps: "activate only as a sorcery", "... during your turn and only if ...".
    fn limited(&self, limits: &[Limit], begun: bool, place: &Place) -> Vec<Place> {
        if limits.is_empty() {
            return vec![place.clone()];
        }
        let mut ways = vec![(limits.to_vec(), begun, place.clone())];
        let mut found = Vec::new();
        while let Some((left, begun, on)) = ways.pop() {
            if left.is_empty() {
                found.push(on);
                continue;
            }
            let joints: &[&str] = if begun {
                &["and only", ", only", ", and only"]
            } else if on.at > 0 && self.words.get(on.at - 1).is_some_and(|word| word == "\"") {
                // The stop of the sentence stands inside the quote it ends with.
                &["activate only"]
            } else {
                &[". activate only"]
            };
            for on in joints.iter().filter_map(|words| self.lit(&on, words)) {
                for (at, limit) in left.iter().enumerate() {
                    let ends: Vec<Place> = match limit {
                        Limit::Said(words) => words
                            .iter()
                            .filter_map(|words| self.lit(&on, words))
                            .collect(),
                        Limit::If(when) => self
                            .lit(&on, "if")
                            .map_or_else(Vec::new, |on| self.condition(when, &on)),
                    };
                    let mut rest = left.clone();
                    rest.remove(at);
                    ways.extend(ends.into_iter().map(|on| (rest.clone(), true, on)));
                }
            }
        }
        found
    }
}
