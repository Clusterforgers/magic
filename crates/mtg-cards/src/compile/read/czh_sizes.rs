//! czh: "with base power and toughness 1/1": two qualities of a group said as one.

use serde_json::Value;

/// The number a quality compares this characteristic with, for exactly that number.
fn exactly(item: &Value, stat: &str) -> Option<i64> {
    let compare = item.get("Compare")?;
    (compare["stat"] == stat && compare["op"] == "Eq")
        .then(|| compare["to"].as_i64())
        .flatten()
}

/// The words of a base power and a base toughness among the qualities, and the qualities without them.
pub(super) fn base_size(items: &[Value]) -> Option<(String, Vec<Value>)> {
    let at = |stat: &str| {
        let mut all = items
            .iter()
            .enumerate()
            .filter_map(|(at, item)| Some((at, exactly(item, stat)?)));
        all.next().filter(|_| all.next().is_none())
    };
    let ((p, power), (t, toughness)) = (at("BasePower")?, at("BaseToughness")?);
    let rest = items.iter().enumerate();
    let rest = rest.filter(|(index, _)| *index != p && *index != t);
    Some((
        format!("with base power and toughness {power}/{toughness}"),
        rest.map(|(_, item)| item.clone()).collect(),
    ))
}
