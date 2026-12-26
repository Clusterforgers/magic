//! czh: the marks of modes that each add a cost, for the walk (`clx_steps`): "Spree" and "+ {1} —" before each mode, or
//! "Tiered" and "• Name — {1} —".

use serde_json::{Value, json};

use super::clx_text::words_of;

/// The header of modes that each add a cost and the words before each of them; `None` for modes without costs of their
/// own, and for a choice no card prints: a spree of fewer than all modes, a tier without a name.
pub(super) fn priced_marks(body: &Value) -> Option<(&'static str, Vec<String>)> {
    let modes = body.get("modes")?.as_array()?;
    let costs = body.get("mode_costs")?.as_array()?;
    if costs.len() != modes.len() || modes.len() < 2 {
        return None;
    }
    let costs: Vec<String> = costs
        .iter()
        .map(|cost| Some(words_of(cost.as_str()?).join(" ")))
        .collect::<Option<_>>()?;
    let choose = body.get("choose");
    if choose.is_none_or(|choose| *choose == json!({ "min": 1, "max": 1 })) {
        let marks = modes.iter().zip(&costs).map(|(mode, cost)| {
            let name = words_of(mode.get("label")?.as_str()?).join(" ");
            Some(format!("• {name} — {cost} —"))
        });
        return Some(("tiered", marks.collect::<Option<_>>()?));
    }
    (choose == Some(&json!({ "min": 1, "max": modes.len() }))).then(|| {
        let marks = costs.iter().map(|cost| format!("+ {cost} —")).collect();
        ("spree", marks)
    })
}
