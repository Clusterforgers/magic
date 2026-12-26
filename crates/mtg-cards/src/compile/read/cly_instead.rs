//! cly: steps that a condition trades for others, said by "instead": "Return target creature card from your graveyard to
//! your hand. If this spell was kicked, instead return that card to the battlefield". The data has them as the two cases
//! of a condition, as two conditions of which just one holds, or as a number with two values.

use serde_json::{Value, json};

use super::clx_steps::list;
use super::clx_text::Place;
use super::clx_toward::Script;

/// The most steps one "instead" trades.
const TRADED: usize = 4;

/// Steps done in one case and those done instead in the other.
struct Trade {
    /// When the others are done.
    condition: Value,
    /// The steps said first.
    base: Vec<Value>,
    /// The steps said with "instead".
    other: Vec<Value>,
    /// How many steps of the data these are.
    count: usize,
}

/// The value with each number of two values as it is when the condition holds or not; `None` when two conditions differ.
fn case(value: &Value, holds: bool, condition: &mut Option<Value>) -> Option<Value> {
    if let Some(when) = value.get("When") {
        let own = plain_condition(when.get("condition")?);
        if condition.get_or_insert_with(|| own.clone()) != &own {
            return None;
        }
        return case(
            when.get(if holds { "then" } else { "otherwise" })?,
            holds,
            condition,
        );
    }
    // "Two if it is another Hero": one, and one more for the object that is.
    if let Some([part, add]) = value
        .get("Sum")
        .and_then(Value::as_array)
        .map(Vec::as_slice)
        && let (Some(count), Some(add)) = (part.get("CountOf"), add.as_i64())
        && let Some(fields) = count.as_object()
        && fields.len() == 2
        && let (Some(of), Some(filter)) = (fields.get("of"), fields.get("filter"))
        && of.get("Each").is_none()
    {
        let own = json!({ "Matches": { "subject": of, "selector": filter } });
        if condition.get_or_insert_with(|| own.clone()) != &own {
            return None;
        }
        return Some(json!(add + i64::from(holds)));
    }
    Some(match value {
        Value::Object(map) => {
            let mut out = serde_json::Map::new();
            for (key, child) in map {
                out.insert(key.clone(), case(child, holds, condition)?);
            }
            super::czd_instead::times(Value::Object(out))
        }
        Value::Array(items) => Value::Array(
            items
                .iter()
                .map(|item| case(item, holds, condition))
                .collect::<Option<_>>()?,
        ),
        other => other.clone(),
    })
}

/// The condition a number of 1 or 0 asks for.
fn plain_condition(condition: &Value) -> Value {
    let inner = || {
        let compare = condition.get("Compare")?;
        let when = compare.get("left")?.get("When")?;
        let fits = compare["op"] == "Ge"
            && compare["right"] == json!(1)
            && when["then"] == json!(1)
            && when["otherwise"] == json!(0);
        fits.then(|| when["condition"].clone())
    };
    inner().unwrap_or_else(|| condition.clone())
}

/// Whether just one of the two conditions holds.
fn opposite(one: &Value, other: &Value) -> bool {
    if one.get("Not") == Some(other) || other.get("Not") == Some(one) {
        return true;
    }
    let parts = |value: &Value| -> Option<(Value, String, i64)> {
        let (kind, mut fields) = match (value.get("Compare"), value.get("CountOf")) {
            (Some(fields), _) => ("Compare", fields.clone()),
            (_, Some(fields)) => ("CountOf", fields.clone()),
            _ => return None,
        };
        let op = fields["op"].as_str()?.to_owned();
        let right = fields["right"].as_i64()?;
        // What is counted is none or more; a kick is paid once unless the card says more.
        let least = kind == "CountOf" || fields["left"] == "Kicks" || counts(&fields["left"]);
        let map = fields.as_object_mut()?;
        map.remove("op");
        map.remove("right");
        let (op, right) = match (op.as_str(), right) {
            ("Gt", right) => ("Ge", right + 1),
            ("Le", right) => ("Lt", right + 1),
            ("Eq", 0) if least => ("Lt", 1),
            ("Eq", 1) if fields["left"] == "Kicks" || single(&fields) => ("Ge", 1),
            (op, right) => (op, right),
        };
        Some((json!({ kind: fields }), op.to_owned(), right))
    };
    match (parts(one), parts(other)) {
        (Some((a, op, n)), Some((b, not, m))) => {
            a == b && n == m && matches!((op.as_str(), not.as_str()), ("Ge", "Lt") | ("Lt", "Ge"))
        }
        _ => false,
    }
}

/// Whether the amount is never less than nothing.
fn counts(amount: &Value) -> bool {
    ["Count", "ManaSpent", "Tallied", "Tally", "Counters"]
        .iter()
        .any(|kind| amount.get(kind).is_some())
}

/// Whether the objects counted are one object.
fn single(count: &Value) -> bool {
    count
        .get("subject")
        .is_some_and(|subject| subject == "This" || subject.get("Target").is_some())
}

/// Whether a condition asks about what no step changes: how the spell was cast.
fn settled_before(condition: &Value) -> bool {
    let text = condition.to_string();
    [
        "\"Kicks\"",
        "\"Kicked\"",
        "\"CastWith\"",
        "\"WasCast\"",
        "\"ManaSpent\"",
        "\"AdditionalCostPaid\"",
    ]
    .iter()
    .any(|fact| text.contains(fact))
        && !text.contains("\"Count\"")
}

/// Whether the steps leave what a condition on the game asks about as it was.
fn quiet(steps: &[Value]) -> bool {
    steps.iter().all(|step| {
        ["GainLife", "Draw", "Scry", "Surveil"]
            .iter()
            .any(|kind| step.get(kind).is_some())
    })
}

impl Trade {
    /// The ways the first steps can be read as steps and those done instead.
    fn of(effects: &[Value]) -> Vec<Trade> {
        let mut found = Vec::new();
        if let Some(first) = effects.first().and_then(|step| step.get("If")) {
            if !list(first, "otherwise").is_empty() {
                found.push(Trade {
                    condition: first["condition"].clone(),
                    base: list(first, "otherwise").to_vec(),
                    other: list(first, "then").to_vec(),
                    count: 1,
                });
                // "Each player draws a card. If you have the city's blessing, instead ...": the case said first is
                // the one where it does not hold.
                if let Some(holds) = first["condition"].get("Not") {
                    found.push(Trade {
                        condition: holds.clone(),
                        base: list(first, "then").to_vec(),
                        other: list(first, "otherwise").to_vec(),
                        count: 1,
                    });
                }
            } else if let Some(second) = effects.get(1).and_then(|step| step.get("If"))
                && list(second, "otherwise").is_empty()
                && opposite(&first["condition"], &second["condition"])
                && (settled_before(&first["condition"]) || quiet(list(first, "then")))
            {
                found.push(Trade {
                    condition: second["condition"].clone(),
                    base: list(first, "then").to_vec(),
                    other: list(second, "then").to_vec(),
                    count: 2,
                });
            }
        }
        for count in 1..=TRADED.min(effects.len()) {
            let steps = json!(effects[..count]);
            let mut condition = None;
            let (Some(base), Some(other)) = (
                case(&steps, false, &mut condition),
                case(&steps, true, &mut condition),
            ) else {
                break;
            };
            if let (Some(condition), Value::Array(base), Value::Array(other)) =
                (condition, base, other)
                && base != other
            {
                // A condition the first of the steps can change is asked before them, as the words say.
                found.push(Trade {
                    condition,
                    base,
                    other,
                    count,
                });
            }
        }
        found.into_iter().filter_map(Trade::or_not).collect()
    }

    /// The trade as "you may ... instead" says it: who does not take the other steps does the first ones, so the data must
    /// hold both ways. A plain "you may", which leaves both out, is another rule and no trade.
    fn or_not(mut self) -> Option<Trade> {
        let [only] = self.other.as_slice() else {
            return Some(self);
        };
        if only.get("May").is_some() {
            return None;
        }
        let ways = only.get("Either");
        if let Some(ways) = ways.filter(|ways| ways.as_object().is_some_and(|all| all.len() == 2)) {
            let (first, second) = (list(ways, "first"), list(ways, "second"));
            let taken = if first == self.base {
                second
            } else if second == self.base {
                first
            } else {
                return Some(self);
            };
            self.other = vec![json!({ "May": { "effects": taken } })];
        }
        Some(self)
    }
}

impl Script<'_> {
    /// Steps, then ". If ..., instead" and the others, with how many steps of the data that says.
    pub(super) fn instead(&self, effects: &[Value], place: &Place) -> Vec<(usize, Place)> {
        let mut found = Vec::new();
        if !place.owed.is_empty() || !self.words[place.at..].iter().any(|word| word == "instead") {
            return found;
        }
        for trade in Trade::of(effects) {
            let mut start = place.clone();
            start.fresh = true;
            for on in self.steps(&trade.base, &start) {
                for on in self.settled(&on) {
                    if let Some(on) = self.lit(&on, ".") {
                        let mut on = Self::undone(place, on);
                        on.doer = None;
                        on.have = false;
                        on.did.clear();
                        found.extend(
                            self.traded(&trade, &on)
                                .into_iter()
                                .map(|on| (trade.count, on)),
                        );
                    }
                }
            }
        }
        found
    }

    /// The places after the other steps, with "instead" somewhere in their first sentence.
    fn traded(&self, trade: &Trade, place: &Place) -> Vec<Place> {
        let mut found = Vec::new();
        let end = self.words[place.at..]
            .iter()
            .position(|word| word == ".")
            .map_or(self.words.len(), |more| place.at + more);
        let Some(at) = (place.at..end).find(|&at| {
            self.words[at] == "instead" && self.words.get(at + 1).is_none_or(|next| next != "of")
        }) else {
            return found;
        };
        let mut words = self.words.to_vec();
        words.remove(at);
        // "Instead only you draw a card": whom the other case leaves out is said by whom it names.
        let only = words.get(at).is_some_and(|word| word == "only");
        if only {
            words.remove(at);
        }
        let script = self.with_words(&words);
        let mut ends = Vec::new();
        // "If it was kicked, return that card to the battlefield".
        // An ability word may stand before it: "Raid \u{2014} If you attacked this turn, ...".
        let starts = [Some(place.clone()), script.past_label(place)];
        for start in starts.iter().flatten() {
            if let Some(on) = script.lit(start, "if") {
                for on in script.condition(&trade.condition, &on) {
                    if let Some(mut on) = script.lit(&on, ",") {
                        on.doer = None;
                        ends.extend(script.more_damage(&trade.base, &trade.other, &on));
                        ends.extend(script.again_of_those(&trade.base, &trade.other, &on));
                        ends.extend(script.inside(&trade.other, &on));
                    }
                }
            }
            // "Draw two cards instead if it was kicked".
            // "It deals 5 damage instead if that target is white".
            let mut told = script.inside(&trade.other, start);
            told.extend(script.more_damage(&trade.base, &trade.other, start));
            told.extend(script.again_of_those(&trade.base, &trade.other, start));
            for on in told {
                if let Some(on) = script.lit(&on, "if") {
                    ends.extend(script.condition(&trade.condition, &on));
                }
            }
        }
        for mut on in ends {
            if on.at >= at {
                on.at += 1 + usize::from(only);
                on.closed = true;
                found.push(on);
            }
        }
        Self::few(&mut found);
        found
    }

    /// The place with what the first steps did taken back, for they are not done: what they chose as targets is known.
    fn undone(before: &Place, mut place: Place) -> Place {
        let mut said = before.said.clone();
        for mut new in std::mem::take(&mut place.said) {
            let targets: Vec<Value> = new
                .now
                .drain(..)
                .chain(new.was.drain(..))
                .filter(|name| name.get("Target").is_some())
                .collect();
            if !targets.is_empty() && !targets.iter().any(|name| before.find(name, true).is_some())
            {
                new.now = targets;
                said.push(new);
            }
        }
        place.said = said;
        place.zones.clone_from(&before.zones);
        place
    }
}
