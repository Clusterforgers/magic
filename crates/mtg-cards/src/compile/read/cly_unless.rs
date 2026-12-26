//! cly: a step a player can pay to avoid: "~ deals 3 damage to you unless you sacrifice a creature other than ~",
//! "that player loses 3 life unless they discard a card or sacrifice a creature", "counter that spell unless that
//! player pays {x}, where x is ...", "unless you pay {b}, tap ~".

use crate::seek::Seek as _;
use serde_json::{Value, json};

use super::clx_groups::counter;
use super::clx_names::{plain, someone, you};
use super::clx_steps::{entry, list, who};
use super::clx_text::{Doer, Place};
use super::clx_toward::Script;

/// The most costs one of which avoids the step.
const COSTS: usize = 3;

/// A cost with how many times it is paid.
struct Price<'v> {
    cost: &'v Value,
    times: Option<&'v Value>,
}

/// Whoever cast the spell named by its controller: "Triggering" is both the spell and that player.
fn by_caster(value: &mut Value, caster: &Value) {
    match value {
        Value::Object(fields) => {
            for (key, value) in fields {
                if key == "who" && value == "Triggering" {
                    value.clone_from(caster);
                } else {
                    by_caster(value, caster);
                }
            }
        }
        Value::Array(items) => items.iter_mut().for_each(|item| by_caster(item, caster)),
        _ => {}
    }
}

impl Script<'_> {
    /// A `Pay` with nothing for the one who paid, and those inside it for the same player: each cost avoids the step.
    pub(super) fn unless(&self, body: &Value, place: &Place) -> Vec<Place> {
        let found = Vec::new();
        let caster = json!({ "ControllerOf": "Triggering" });
        let mut body = body.clone();
        if place.find(&caster, false).is_some() {
            by_caster(&mut body, &caster);
        }
        let body = &body;
        let payer = who(body, "who");
        let mut prices = Vec::new();
        let mut inner = body;
        let steps = loop {
            if Self::fields(inner, &["who", "cost", "times", "unpaid"]).is_none()
                || prices.len() == COSTS
            {
                return found;
            }
            prices.push(Price {
                cost: &inner["cost"],
                times: inner.get("times"),
            });
            let steps = list(inner, "unpaid");
            match steps {
                [] => return found,
                [one] => match entry(one) {
                    Some(("Pay", next)) if who(next, "who") == payer => inner = next,
                    _ => break steps,
                },
                _ => break steps,
            }
        };
        self.avoided(&payer, &prices, steps, place)
    }

    /// "That player may pay {4}. If they do, ...", "any player may pay 5 life. If no one does, ...".
    #[expect(clippy::too_many_lines, reason = "one case after the other")]
    pub(super) fn offered(&self, body: &Value, place: &Place) -> Vec<Place> {
        let mut found = Vec::new();
        if Self::fields(body, &["who", "cost", "times", "paid", "unpaid"]).is_none() {
            return found;
        }
        let payer = who(body, "who");
        let price = Price {
            cost: &body["cost"],
            times: body.get("times"),
        };
        let (paid, unpaid) = (list(body, "paid"), list(body, "unpaid"));
        let mut starts = Vec::new();
        let anyone: &[&str] = match payer.as_str() {
            Some("EachPlayer") => &["any player may"],
            Some("Opponents") => &["any opponent may", "an opponent may"],
            _ => &[],
        };
        for on in anyone.iter().filter_map(|words| self.lit(place, words)) {
            let mut on = on.saying(someone(&payer, "player", false));
            on.doer = Some(Doer {
                who: payer.clone(),
                bare: true,
            });
            starts.push(on);
        }
        if anyone.is_empty() {
            starts = self.may(&payer, place);
        }
        let (does, doesnt): (&[&str], &[&str]) = if !anyone.is_empty() {
            (
                &[
                    "if a player does ,",
                    "if they do ,",
                    "if an opponent does ,",
                ],
                &["if no one does ,", "if no player does ,", "otherwise ,"],
            )
        } else if payer == you() {
            (&["if you do ,"], &["if you don't ,", "otherwise ,"])
        } else {
            (
                &[
                    "if they do ,",
                    "if that player does ,",
                    "if the player does ,",
                ],
                &[
                    "if they don't ,",
                    "if that player doesn't ,",
                    "if the player doesn't ,",
                    "otherwise ,",
                ],
            )
        };
        // "If any player pays {2}, discard three cards".
        if unpaid.is_empty() && !anyone.is_empty() {
            for on in self
                .lit(place, "if")
                .iter()
                .flat_map(|on| self.price(&payer, &price, on))
            {
                if let Some(mut on) = self.lit(&on, ",") {
                    on.doer = None;
                    found.extend(self.inside(paid, &on));
                }
            }
        }
        let after = |on: &Place, heads: &[&str], steps: &[Value]| -> Vec<Place> {
            let mut found = Vec::new();
            for mut on in heads
                .iter()
                .filter_map(|words| self.lit(on, &format!(". {words}")))
            {
                on.doer = None;
                on.have = false;
                found.extend(self.inside(steps, &on));
            }
            found
        };
        for on in starts.iter().flat_map(|on| self.price(&payer, &price, on)) {
            for on in self.settled(&on) {
                let first = match paid {
                    [] => vec![on],
                    [one] if one.get("Reflexive").is_some() => {
                        let when = self.lit(&on, ". when you do ,").filter(|_| payer == you());
                        when.map_or_else(Vec::new, |mut on| {
                            on.doer = None;
                            self.reflexive(&one["Reflexive"], &on)
                        })
                    }
                    _ => after(&on, does, paid),
                };
                for on in first {
                    if unpaid.is_empty() {
                        found.push(on);
                    } else {
                        found.extend(after(&on, doesnt, unpaid));
                    }
                }
            }
        }
        for on in &mut found {
            on.closed = true;
            on.doer = None;
        }
        found
    }

    /// A choice of costs each of which avoids the same step: "unless they sacrifice a creature or discard a card".
    pub(super) fn unless_either(&self, body: &Value, place: &Place) -> Vec<Place> {
        let mut prices = Vec::new();
        let mut same: Option<(Value, &[Value])> = None;
        let options = list(body, "options");
        let known = Self::fields(body, &["who", "options"]).is_some();
        if !known || !(2..=COSTS).contains(&options.len()) {
            return Vec::new();
        }
        for option in options {
            let Some([one]) = option.as_array().map(Vec::as_slice) else {
                return Vec::new();
            };
            let Some(("Pay", pay)) = entry(one) else {
                return Vec::new();
            };
            let steps = list(pay, "unpaid");
            let payer = who(pay, "who");
            let fits = Self::fields(pay, &["who", "cost", "unpaid"]).is_some()
                && !steps.is_empty()
                && who(body, "who") == payer
                && same
                    .as_ref()
                    .is_none_or(|(known, others)| *known == payer && *others == steps);
            if !fits {
                return Vec::new();
            }
            prices.push(Price {
                cost: &pay["cost"],
                times: None,
            });
            same = Some((payer, steps));
        }
        same.map_or_else(Vec::new, |(payer, steps)| {
            self.avoided(&payer, &prices, steps, place)
        })
    }

    /// The steps and "unless" with what the player does, in either order.
    fn avoided(
        &self,
        payer: &Value,
        prices: &[Price<'_>],
        steps: &[Value],
        place: &Place,
    ) -> Vec<Place> {
        let mut found = Vec::new();
        for on in self.inside(steps, place) {
            for on in self.settled(&on) {
                if let Some(mut on) = self.lit(&on, "unless") {
                    on.doer = None;
                    on.closed = false;
                    found.extend(self.prices(payer, prices, &on));
                }
            }
        }
        if let Some(on) = self.lit(place, "unless") {
            for on in self.prices(payer, prices, &on) {
                if let Some(mut on) = self.lit(&on, ",") {
                    on.doer = None;
                    found.extend(self.inside(steps, &on));
                }
            }
        }
        for on in &mut found {
            on.closed = true;
            on.doer = None;
        }
        found
    }

    /// "You pay {2}", "they discard a card or sacrifice a creature": the costs in any order, one of them enough.
    fn prices(&self, payer: &Value, prices: &[Price<'_>], place: &Place) -> Vec<Place> {
        let mut found = Vec::new();
        for (at, price) in prices.iter().enumerate() {
            for on in self.price(payer, price, place) {
                if prices.len() == 1 {
                    found.push(on);
                    continue;
                }
                let rest: Vec<Price<'_>> = prices
                    .iter()
                    .enumerate()
                    .filter(|(other, _)| *other != at)
                    .map(|(_, price)| Price { ..*price })
                    .collect();
                let joint = if rest.len() == 1 { "or" } else { "," };
                if let Some(on) = self.lit(&on, joint) {
                    found.extend(self.prices(payer, &rest, &on));
                }
            }
        }
        found
    }

    /// The payer before the verb: "any player", "that player", "they".
    fn pays(&self, payer: &Value, verb: &str, place: &Place) -> Vec<Place> {
        let mut found = self.doing(payer, verb, place);
        let third = if verb == "have" {
            "has".to_owned()
        } else {
            format!("{verb}s")
        };
        if place.doer.as_ref().is_some_and(|doer| doer.who == *payer) {
            return found;
        }
        let anyone: &[&str] = match payer.as_str() {
            Some("EachPlayer") => &["any player", "a player"],
            Some("Opponents") => &["any opponent", "an opponent"],
            _ => &[],
        };
        // "Each opponent sacrifices ..." would be all of them, where one is enough here.
        if !anyone.is_empty() {
            found.clear();
        }
        for words in anyone {
            if let Some(on) = self.lit(place, &format!("{words} {third}")) {
                found.push(on.saying(someone(payer, "player", false)));
            }
        }
        // "Counter target spell an opponent controls unless they pay {1}".
        if let Some(of) = payer.get("ControllerOf")
            && place.at >= 4
            && self.words[place.at - 4..place.at] == ["an", "opponent", "controls", "unless"]
            && place.find(plain(of), false) == place.said.len().checked_sub(1)
        {
            found.extend(self.lit(place, &format!("they {verb}")));
        }
        found
    }

    /// Who pays and what.
    fn price(&self, payer: &Value, price: &Price<'_>, place: &Place) -> Vec<Place> {
        let mut found = Vec::new();
        let parts = match price.cost {
            Value::String(_) => std::slice::from_ref(price.cost),
            _ => price.cost.as_array().map_or(&[][..], Vec::as_slice),
        };
        let mana = |part: &Value| -> Option<String> {
            let mana = part
                .as_str()
                .filter(|_| price.cost.is_string())
                .or_else(|| part.get("Mana")?.as_str())?;
            Some(mana.to_lowercase().swap_all("}{", "} {"))
        };
        if let Some(times) = price.times {
            let [part] = parts else {
                return found;
            };
            if let Some(mana) = mana(part) {
                for on in self.pays(payer, "pay", place) {
                    found.extend(self.mana_times(&mana, times, &on));
                }
            } else if *part == json!({ "PayLife": 1 }) {
                for on in self.pays(payer, "pay", place) {
                    if let Some(on) = self.lit(&on, "life equal to") {
                        found.extend(self.amount(times, &on));
                    }
                }
            }
            return found;
        }
        // "Pay {1} and 1 life", "pay {3} and sacrifice it": one verb where both are paid.
        if let [first, second] = parts
            && let (Some(mana), Some(life)) = (mana(first), second.get("PayLife"))
        {
            for on in self.pays(payer, "pay", place) {
                if let Some(on) = self.lit(&on, &format!("{mana} and")) {
                    for on in self.number(life, &on) {
                        found.extend(self.lit(&on, "life"));
                    }
                }
            }
        }
        let mut ends = vec![place.clone()];
        for (at, part) in parts.iter().enumerate() {
            let mut next = Vec::new();
            for on in &ends {
                let on = match at {
                    0 => Some(on.clone()),
                    _ => self.lit(on, "and"),
                };
                let Some(on) = on else {
                    continue;
                };
                match mana(part) {
                    Some(mana) => {
                        for on in self.pays(payer, "pay", &on) {
                            next.extend(self.lit(&on, &mana));
                        }
                    }
                    None => next.extend(self.part(payer, part, &on)),
                }
            }
            ends = next;
        }
        if !parts.is_empty() {
            found.extend(ends);
        }
        found
    }

    /// One part of a cost that is no mana.
    #[expect(clippy::too_many_lines, reason = "one case after the other")]
    fn part(&self, payer: &Value, part: &Value, place: &Place) -> Vec<Place> {
        let mut found = Vec::new();
        let mine = *payer == you();
        let this = json!({ "filter": [{ "Is": "This" }] });
        let (kind, body) = match part.as_str() {
            Some("SacrificeSelf") => ("Sacrifice", &this),
            Some("ExileSelf") => ("Exile", &this),
            Some(_) => return found,
            None => match entry(part) {
                Some(part) => part,
                None => return found,
            },
        };
        match kind {
            "PayLife" => {
                for on in self.pays(payer, "pay", place) {
                    for on in self.number(body, &on) {
                        found.extend(self.lit(&on, "life"));
                    }
                    if body.is_object()
                        && let Some(on) = self.lit(&on, "life equal to")
                    {
                        found.extend(self.amount(body, &on));
                    }
                }
            }
            "DamageToYou" => {
                for on in self.pays(payer, "have", place) {
                    if let Some(on) = self.lit(&on, "~ deal") {
                        for on in self.number(body, &on) {
                            let whom = if mine { "you" } else { "them" };
                            found.extend(self.lit(&on, &format!("damage to {whom}")));
                        }
                    }
                }
            }
            "Waterbend" => {
                for on in self.pays(payer, "waterbend", place) {
                    found.extend(self.lit(&on, &format!("{{{body}}}")));
                }
            }
            "CollectEvidence" => {
                for on in self.pays(payer, "collect", place) {
                    found.extend(self.lit(&on, &format!("evidence {body}")));
                }
            }
            "Draw" if body.is_object() => {
                for on in self.pays(payer, "draw", place) {
                    if let Some(on) = self.lit(&on, "x cards , where x is") {
                        found.extend(self.amount(body, &on));
                    }
                }
            }
            "RemoveCounters" => {
                if Self::fields(body, &["counter", "count"]).is_some() {
                    let kind = counter(&body["counter"]);
                    let count = body.get("count").cloned().unwrap_or(json!(1));
                    for on in self.pays(payer, "remove", place) {
                        let mut ends = Vec::new();
                        if count == json!(1) {
                            for article in ["a", "an"] {
                                let words = format!("{article} {kind} counter from");
                                ends.extend(self.lit(&on, &words));
                            }
                        } else {
                            for on in self.number(&count, &on) {
                                ends.extend(self.lit(&on, &format!("{kind} counters from")));
                            }
                        }
                        for on in ends {
                            found.extend(Self::places(self.object(&json!("This"), &on)));
                        }
                    }
                }
            }
            "ExileFromGraveyard" => {
                if Self::fields(body, &["filter", "count"]).is_none() {
                    return found;
                }
                let whose = if mine { "your" } else { "their" };
                let count = body.get("count").cloned().unwrap_or(json!(1));
                let mut card = list(body, "filter").to_vec();
                if !mine && card.iter().any(|item| item == "Other") {
                    return found;
                }
                card.push(json!({ "In": "Pile" }));
                for on in self.pays(payer, "exile", place) {
                    let ends: Vec<Place> = if count == json!(1) {
                        let one = self.one_of(&card, false, &on);
                        one.into_iter().map(|(on, _)| on).collect()
                    } else {
                        let on = self.number(&count, &on);
                        let group = on.iter().flat_map(|on| self.group(&card, true, on));
                        group.map(|(on, _)| on).collect()
                    };
                    for on in ends {
                        found.extend(self.lit(&on, &format!("from {whose} graveyard")));
                    }
                }
            }
            "Exile" | "Sacrifice"
                if let [one] = list(body, "filter")
                    && let Some(what) = one.get("Is") =>
            {
                let once = body.get("count").is_none_or(|count| *count == json!(1));
                if Self::fields(body, &["filter", "count"]).is_none() || !once {
                    return found;
                }
                for on in self.pays(payer, &kind.to_lowercase(), place) {
                    let single = self.object(what, &on).into_iter();
                    found.extend(single.filter(|(_, many)| !many).map(|(on, _)| on));
                }
            }
            "Sacrifice" | "Discard" => found.extend(self.gives(payer, kind, body, place)),
            _ => {}
        }
        found
    }

    /// "Pay {x}, where x is the number of ...", "pay {2} for each wizard on the battlefield".
    fn mana_times(&self, mana: &str, times: &Value, place: &Place) -> Vec<Place> {
        let mut found = Vec::new();
        if mana == "{1}" {
            if let Some(on) = self.lit(place, "{x}") {
                if *times == json!("X") {
                    found.push(on.clone());
                }
                if let Some(on) = self.lit(&on, ", where x is") {
                    found.extend(self.amount(times, &on));
                }
            }
            if *times == json!({ "Times": { "by": 2, "of": "X" } }) {
                found.extend(self.lit(place, "twice {x}"));
            }
        }
        let (by, of) = match times.get("Times") {
            Some(product) if mana == "{1}" => {
                let Some(by) = product["by"].as_u64() else {
                    return found;
                };
                (format!("{{{by}}}"), &product["of"])
            }
            Some(_) => return found,
            None => (mana.to_owned(), times),
        };
        let Some(on) = self.lit(place, &format!("{by} for each")) else {
            return found;
        };
        if let Some(sel) = of.get("Count").and_then(Value::as_array) {
            let marked = sel.iter().any(|item| item.get("In").is_some());
            for on in self.group(sel, false, &on).into_iter().map(|(on, _)| on) {
                found.extend(
                    (!marked)
                        .then(|| self.lit(&on, "on the battlefield"))
                        .flatten(),
                );
                found.push(on);
            }
        }
        found.extend(self.things(of, false, &on));
        if let Some(counters) = of.get("Counters") {
            let kind = counter(&counters["counter"]);
            if let Some(on) = self.lit(&on, &format!("{kind} counter on")) {
                found.extend(Self::places(self.object(&counters["on"], &on)));
            }
        }
        found
    }

    /// "Sacrifice a nonland permanent of their choice", "discard two cards".
    fn gives(&self, payer: &Value, kind: &str, body: &Value, place: &Place) -> Vec<Place> {
        let mut found = Vec::new();
        if Self::fields(body, &["filter", "count"]).is_none() {
            return found;
        }
        let mine = *payer == you();
        let filter = list(body, "filter");
        // "Other" is other than ~, which only its controller could give.
        let other = filter.iter().any(|item| item == "Other");
        if other && !mine {
            return found;
        }
        let verb = if kind == "Sacrifice" {
            "sacrifice"
        } else {
            "discard"
        };
        let count = body.get("count").cloned().unwrap_or(json!(1));
        for on in self.pays(payer, verb, place) {
            let mut ends = Vec::new();
            if kind == "Discard" {
                let hand = json!({ "Count": [{ "In": "Hand" }, { "OwnedBy": payer }] });
                if filter.is_empty() && count == hand {
                    let whose = if mine { "your hand" } else { "their hand" };
                    ends.extend(self.lit(&on, whose));
                } else if filter.is_empty() && count == json!(1) {
                    ends.extend(self.lit(&on, "a card"));
                } else if filter.is_empty() {
                    for on in self.number(&count, &on) {
                        ends.extend(self.lit(&on, "cards"));
                    }
                } else if count == json!(1) {
                    let mut card = filter.to_vec();
                    card.push(json!({ "In": "Pile" }));
                    ends.extend(self.one_of(&card, false, &on).into_iter().map(|(on, _)| on));
                }
            } else if filter.is_empty() {
                if count == json!(1) {
                    ends.extend(self.lit(&on, "a permanent"));
                }
            } else if count == json!(1) {
                ends.extend(
                    self.one_of(filter, false, &on)
                        .into_iter()
                        .map(|(on, _)| on),
                );
            } else {
                for on in self.number(&count, &on) {
                    ends.extend(self.group(filter, true, &on).into_iter().map(|(on, _)| on));
                }
            }
            let choice = if mine {
                "of your choice"
            } else {
                "of their choice"
            };
            for on in ends {
                if kind == "Sacrifice" {
                    found.extend(self.lit(&on, choice));
                }
                found.push(on);
            }
        }
        found
    }
}
