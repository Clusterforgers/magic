//! czd: what a step done instead says again in few words: "If ..., instead create X of those tokens" and "that player
//! sacrifices two of those creatures of their choice instead" name what the step before made or took, and "twice X" is
//! the number before it doubled.

use serde_json::{Value, json};

use super::clx_names::plain;
use super::clx_text::Place;
use super::clx_toward::Script;

/// A product with one or two as "X" and "twice X" say it: the amount alone, and the amount taken twice.
pub(super) fn times(value: Value) -> Value {
    let parts = value.get("Product").and_then(Value::as_array);
    let Some([amount, by]) = parts.map(Vec::as_slice) else {
        return value;
    };
    match by.as_i64() {
        Some(1) => amount.clone(),
        Some(2) => json!({ "Times": { "by": 2, "of": amount } }),
        _ => value,
    }
}

/// How many steps after the first only keep in mind the tokens it made, for "exile all tokens created with it" later.
pub(super) fn tokens_kept(effects: &[Value]) -> usize {
    let [made, kept, ..] = effects else {
        return 0;
    };
    let name = made.get("CreateToken").and_then(|made| made.get("as"));
    usize::from(name.is_some_and(|name| {
        kept == &json!({ "Remember": { "what": { "Bound": name }, "slot": "tokens" } })
    }))
}

/// The fields of the one step of a kind a case does.
fn only<'v>(steps: &'v [Value], kind: &str) -> Option<&'v Value> {
    match steps {
        [step] => step.get(kind),
        _ => None,
    }
}

impl Script<'_> {
    /// The places after the other case's one step, which does as the first case's does to another number.
    pub(super) fn again_of_those(
        &self,
        base: &[Value],
        other: &[Value],
        place: &Place,
    ) -> Vec<Place> {
        let mut found = Vec::new();
        if let (Some(one), Some(two)) = (only(base, "CreateToken"), only(other, "CreateToken")) {
            found.extend(self.more_of_those_tokens(one, two, place));
        }
        if let (Some(one), Some(two)) = (only(base, "Sacrifice"), only(other, "Sacrifice")) {
            found.extend(self.more_of_those_taken(one, two, place));
        }
        found
    }

    /// "Create X of those tokens", "create two of those tokens that are tapped and attacking".
    fn more_of_those_tokens(&self, one: &Value, two: &Value, place: &Place) -> Vec<Place> {
        let known = ["token", "count", "tapped", "attacking"];
        if one["token"] != two["token"]
            || Self::fields(one, &known).is_none()
            || Self::fields(two, &known).is_none()
        {
            return Vec::new();
        }
        let yes = |step: &Value, key: &str| step.get(key) == Some(&json!(true));
        let enters = if yes(one, "attacking") == yes(two, "attacking") {
            (yes(one, "tapped") == yes(two, "tapped")).then_some("")
        } else {
            (yes(two, "tapped") && yes(two, "attacking")).then_some("that are tapped and attacking")
        };
        let (Some(enters), Some(on)) = (enters, self.lit(place, "create")) else {
            return Vec::new();
        };
        let count = two.get("count").cloned().unwrap_or(json!(1));
        let mut found = Vec::new();
        for on in self.number(&count, &on) {
            if let Some(on) = self.lit(&on, "of those tokens") {
                found.extend(if enters.is_empty() {
                    Some(on)
                } else {
                    self.lit(&on, enters)
                });
            }
        }
        found.iter().flat_map(|on| self.settled(on)).collect()
    }

    /// "That player sacrifices two of those creatures of their choice".
    fn more_of_those_taken(&self, one: &Value, two: &Value, place: &Place) -> Vec<Place> {
        let known = ["who", "filter", "count"];
        let creatures = two["filter"]
            .as_array()
            .is_some_and(|items| items.contains(&json!({ "Type": "Creature" })));
        if !creatures
            || one["filter"] != two["filter"]
            || one.get("who") != two.get("who")
            || Self::fields(one, &known).is_none()
            || Self::fields(two, &known).is_none()
        {
            return Vec::new();
        }
        let Some(who) = two.get("who") else {
            return Vec::new();
        };
        let mut found = Vec::new();
        for on in self.doing(plain(who), "sacrifice", place) {
            for on in self.number(&two["count"], &on) {
                found.extend(
                    self.lit(&on, "of those creatures of their choice")
                        .filter(|on| on.x.is_none()),
                );
            }
        }
        found
    }
}
