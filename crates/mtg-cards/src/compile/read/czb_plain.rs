//! czb: rules said in the corpus' plain form before the walk reads them a second time, playing the same: "not not A" as A,
//! "not (not A or not B)" as A and B, alternatives that share a quality as that quality and the rest, every pair of two
//! lists as the two lists, named objects counted in every zone as a count of them, and a number of counters in a
//! quality as a comparison.

use serde_json::{Value, json};

/// The zones a selector names one by one when an object may lie anywhere.
const ZONES: [&str; 6] = [
    "Battlefield",
    "Hand",
    "Library",
    "Graveyard",
    "Exile",
    "Stack",
];

/// The rules in the plain form; `None` when they are in it already.
pub(super) fn plain_form(value: &Value) -> Option<Value> {
    let mut plain = value.clone();
    // A form can stand in a form: three rounds reach every shape a translator writes.
    for _ in 0..3 {
        if !changed(&mut plain) {
            break;
        }
    }
    (plain != *value).then_some(plain)
}

/// Puts every part in the plain form, the inner ones first; whether one was not.
fn changed(value: &mut Value) -> bool {
    let mut any = false;
    match value {
        Value::Array(items) => {
            for item in items.iter_mut() {
                any |= changed(item);
            }
        }
        Value::Object(map) => {
            for (key, child) in map.iter_mut() {
                any |= changed(child);
                if let (true, Value::Array(items)) = (holds_all(key), child) {
                    any |= spliced(items);
                }
            }
        }
        _ => {}
    }
    if let Some(plain) = one(value) {
        *value = plain;
        any = true;
    }
    any
}

/// Whether the list under the key is of qualities an object has together.
fn holds_all(key: &str) -> bool {
    matches!(
        key,
        "Each"
            | "Object"
            | "what"
            | "filter"
            | "selector"
            | "of"
            | "Count"
            | "spell"
            | "sources"
            | "source"
    )
}

/// The value of an object of one field.
fn alone<'v>(value: &'v Value, key: &str) -> Option<&'v Value> {
    let map = value.as_object()?;
    (map.len() == 1).then(|| map.get(key))?
}

/// The plain form of one value.
fn one(value: &Value) -> Option<Value> {
    if let Some(inner) = alone(value, "Not").and_then(|inner| alone(inner, "Not")) {
        return Some(inner.clone());
    }
    if let Some(of) = alone(value, "Count").and_then(Value::as_array)
        && let Some((named, rest)) = anywhere(of)
    {
        return Some(json!({ "CountOf": { "of": named, "filter": rest } }));
    }
    let matches = alone(value, "Matches")?.as_object()?;
    let [quality] = matches.get("selector")?.as_array()?.as_slice() else {
        return None;
    };
    let count = alone(quality, "CounterCount")?.as_object()?;
    if matches.len() != 2 || count.len() != 3 {
        return None;
    }
    Some(json!({ "Compare": {
        "left": { "Counters": { "on": matches.get("subject")?, "counter": count.get("kind")? } },
        "op": count.get("op")?,
        "right": count.get("to")?,
    } }))
}

/// Whether the quality lets the object lie in every zone.
fn every_zone(item: &Value) -> bool {
    let Some(zones) = alone(item, "AnyOf").and_then(Value::as_array) else {
        return false;
    };
    let named: Vec<&str> = zones
        .iter()
        .filter_map(|zone| alone(zone, "In")?.as_str())
        .collect();
    named.len() == zones.len() && ZONES.iter().all(|zone| named.contains(zone))
}

/// The objects a selector names wherever they lie, and the other qualities.
fn anywhere(of: &[Value]) -> Option<(Value, Vec<Value>)> {
    let named = of.iter().find_map(|item| alone(item, "Is"))?;
    if !of.iter().any(every_zone) {
        return None;
    }
    let rest = of
        .iter()
        .filter(|item| !every_zone(item) && alone(item, "Is") != Some(named));
    Some((named.clone(), rest.cloned().collect()))
}

/// The qualities an alternative holds together.
fn parts(item: &Value) -> Vec<Value> {
    let nots = alone(item, "Not").and_then(|inner| alone(inner, "AnyOf")?.as_array());
    nots.and_then(|nots| nots.iter().map(|not| alone(not, "Not").cloned()).collect())
        .unwrap_or_else(|| vec![item.clone()])
}

/// The one quality that holds the given ones together.
fn together(items: &[Value]) -> Value {
    if let [one] = items {
        return one.clone();
    }
    let nots: Vec<Value> = items.iter().map(|item| json!({ "Not": item })).collect();
    json!({ "Not": { "AnyOf": nots } })
}

/// Puts a list of qualities held together in the plain form; whether it was not.
fn spliced(items: &mut Vec<Value>) -> bool {
    for at in 0..items.len() {
        let held = parts(&items[at]);
        if held.len() > 1 {
            items.splice(at..=at, held);
            return true;
        }
        let Some(groups) = alone(&items[at], "AnyOf").and_then(Value::as_array) else {
            continue;
        };
        if let [group] = groups.as_slice() {
            let group = parts(group);
            items.splice(at..=at, group);
            return true;
        }
        let groups: Vec<Vec<Value>> = groups.iter().map(parts).collect();
        if let Some(plain) = shared(&groups).or_else(|| crossed(&groups)) {
            items.splice(at..=at, plain);
            return true;
        }
    }
    false
}

/// "Red instants or red sorceries" as red and an instant or a sorcery.
fn shared(groups: &[Vec<Value>]) -> Option<Vec<Value>> {
    let first = groups.first()?;
    let all = |item: &&Value| groups.iter().all(|group| group.contains(item));
    let mut plain: Vec<Value> = first.iter().filter(all).cloned().collect();
    if plain.is_empty() {
        return None;
    }
    let rests: Vec<Vec<Value>> = groups
        .iter()
        .map(|group| {
            let rest = group.iter().filter(|item| !plain.contains(item));
            rest.cloned().collect()
        })
        .collect();
    // An alternative of nothing more is all of them.
    if rests.iter().all(|rest| !rest.is_empty()) {
        let rests: Vec<Value> = rests.iter().map(|rest| together(rest)).collect();
        plain.push(json!({ "AnyOf": rests }));
    }
    Some(plain)
}

/// Every pair of one of these and one of those as the two lists.
fn crossed(groups: &[Vec<Value>]) -> Option<Vec<Value>> {
    let pairs: Vec<[&Value; 2]> = groups
        .iter()
        .map(|group| match group.as_slice() {
            [left, right] => Some([left, right]),
            _ => None,
        })
        .collect::<Option<_>>()?;
    let [left, right] = *pairs.first()?;
    let beside = |with: &Value| -> Vec<Value> {
        let other = pairs.iter().filter_map(|[a, b]| {
            if *a == with {
                Some((*b).clone())
            } else {
                (*b == with).then(|| (*a).clone())
            }
        });
        other.collect()
    };
    let (one, other) = (beside(right), beside(left));
    let has = |a: &Value, b: &Value| {
        let mut both = pairs.iter();
        both.any(|[x, y]| (*x == a && *y == b) || (*x == b && *y == a))
    };
    let every = one.iter().all(|a| other.iter().all(|b| has(a, b)));
    let sizes = one.len() > 1 && other.len() > 1 && one.len() * other.len() == pairs.len();
    (every && sizes).then(|| vec![json!({ "AnyOf": one }), json!({ "AnyOf": other })])
}

#[cfg(test)]
mod tests {
    //! Goal: the plain form says the same as the rules it comes from, and leaves rules that are plain alone.
    use std::collections::HashSet;

    use proptest::prelude::*;
    use rstest::rstest;
    use serde_json::{Value, json};

    use super::plain_form;

    /// Whether an object with the qualities has the selector's.
    fn has(item: &Value, qualities: &HashSet<String>) -> bool {
        if let Some(not) = item.get("Not") {
            return !has(not, qualities);
        }
        if let Some(any) = item.get("AnyOf").and_then(Value::as_array) {
            return any.iter().any(|item| has(item, qualities));
        }
        qualities.contains(item.as_str().unwrap_or_default())
    }

    /// Any nesting of "not" and "or" over four qualities.
    fn quality() -> impl Strategy<Value = Value> {
        let atom = prop::sample::select(vec!["A", "B", "C", "D"]).prop_map(|name| json!(name));
        atom.prop_recursive(4, 24, 3, |inner| {
            prop_oneof![
                inner.clone().prop_map(|item| json!({ "Not": item })),
                prop::collection::vec(inner, 1..4).prop_map(|items| json!({ "AnyOf": items })),
            ]
        })
    }

    proptest! {
        #[test]
        fn the_same_objects_have_the_plain_qualities(items in prop::collection::vec(quality(), 1..4)) {
            let whole = json!({ "Each": items });
            let plain = plain_form(&whole).unwrap_or_else(|| whole.clone());
            for mask in 0..16_u8 {
                let names = ["A", "B", "C", "D"].iter().enumerate();
                let held: HashSet<String> = names
                    .filter(|(at, _)| mask & (1 << at) != 0)
                    .map(|(_, name)| (*name).to_owned())
                    .collect();
                let all = |value: &Value| {
                    value["Each"].as_array().is_some_and(|items| items.iter().all(|item| has(item, &held)))
                };
                prop_assert_eq!(all(&whole), all(&plain), "{} as {}", whole, plain);
            }
        }
    }

    fn both(a: &str, b: &str) -> Value {
        json!({ "Not": { "AnyOf": [{ "Not": a }, { "Not": b }] } })
    }

    #[rstest]
    #[case::a_shared_quality(json!([{ "AnyOf": [both("I", "R"), both("S", "R")] }]), json!(["R", { "AnyOf": ["I", "S"] }]))]
    #[case::every_pair(
        json!([{ "AnyOf": [both("I", "1"), both("I", "2"), both("S", "1"), both("S", "2")] }]),
        json!([{ "AnyOf": ["I", "S"] }, { "AnyOf": ["1", "2"] }])
    )]
    #[case::all_of_them(json!([both("I", "R"), "X"]), json!(["I", "R", "X"]))]
    fn qualities_have_one_form(#[case] odd: Value, #[case] plain: Value) {
        assert_eq!(
            plain_form(&json!({ "Each": odd })),
            Some(json!({ "Each": plain }))
        );
    }

    #[rstest]
    #[case::a_pair_is_missing(json!({ "Each": [{ "AnyOf": [both("I", "1"), both("I", "2"), both("S", "1"), both("T", "2")] }] }))]
    #[case::alternatives(json!({ "Each": [{ "AnyOf": ["I", "S"] }] }))]
    #[case::one_zone(json!({ "Count": [{ "Is": { "Bound": "a" } }, { "In": "Exile" }] }))]
    #[case::no_named_objects(json!({ "Count": [{ "Type": "Creature" }] }))]
    #[case::a_quality_beside_the_counters(json!({ "Matches": { "subject": "This", "selector": [
        { "Type": "Creature" }, { "CounterCount": { "kind": "charge", "op": "Ge", "to": 7 } }
    ] } }))]
    fn plain_rules_stay(#[case] rules: Value) {
        assert_eq!(plain_form(&rules), None);
    }

    #[test]
    fn named_objects_in_every_zone_are_counted_as_themselves() {
        let zones: Vec<Value> = super::ZONES
            .iter()
            .map(|zone| json!({ "In": zone }))
            .collect();
        let odd = json!({ "Count": [{ "Is": { "Bound": "a" } }, { "AnyOf": zones }, "Token"] });
        let plain = json!({ "CountOf": { "of": { "Bound": "a" }, "filter": ["Token"] } });
        assert_eq!(plain_form(&odd), Some(plain));
        let five = json!({ "Count": [{ "Is": { "Bound": "a" } }, { "AnyOf": &zones[..5] }] });
        assert_eq!(plain_form(&five), None);
    }
}
