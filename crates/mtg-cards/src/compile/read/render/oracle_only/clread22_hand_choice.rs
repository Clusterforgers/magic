//! A card you may choose from a revealed hand, with what follows either way (checker only): "Target opponent reveals
//! their hand. You may choose a nonland card from it. If you do, that player discards that card, then draws a card.",
//! "... If you don't, that player discards two cards." The steps are written as a plain discard of such a card with the
//! other steps after it, whose first sentence makes way for the choice.

use crate::seek::Seek as _;
use serde_json::{Value, json};

use super::w4d_parts::wordings;
use crate::ability::Ability;

/// The choice read from the steps.
struct Choice {
    /// Whose hand it is.
    who: Value,
    /// The kinds of card that may be chosen.
    filter: Vec<Value>,
    /// Whether that player then draws a card.
    draws: bool,
    /// The steps when no card was chosen.
    otherwise: Vec<Value>,
}

/// Adds the wordings of an ability whose steps are the reveal, the choice and what follows it, and nothing else.
pub(super) fn add(ability: &Ability, texts: &mut Vec<String>) {
    if let Ok(value) = serde_json::to_value(ability) {
        texts.extend(worded(&value).unwrap_or_default());
    }
}

/// The wordings of the plain discard with the sentences of the choice in its place.
fn worded(value: &Value) -> Option<Vec<String>> {
    let (body, rules) = value.as_object()?.iter().next()?;
    let choice = read(rules.get("effects")?.as_array()?)?;
    let mut steps = vec![json!({ "Discard": { "who": choice.who, "filter": choice.filter } })];
    steps.extend(choice.otherwise.iter().cloned());
    let mut plain = value.clone();
    plain[body]["effects"] = Value::Array(steps);
    let said = wordings(&plain);
    Some(
        said.iter()
            .filter_map(|text| sentences(text, &choice))
            .collect(),
    )
}

/// The three steps: the hand is revealed, up to one card is chosen from it, and what follows by whether one was.
fn read(steps: &[Value]) -> Option<Choice> {
    let [reveal, choose, follows] = steps else {
        return None;
    };
    let hand = reveal.pointer("/Reveal/what/Each")?.as_array()?;
    let who = hand.iter().find_map(|pred| pred.get("OwnedBy"))?.clone();
    let of_hand = [json!({ "In": "Hand" }), json!({ "OwnedBy": who })];
    (hand.len() == 2
        && of_hand.iter().all(|pred| hand.contains(pred))
        && *reveal == json!({ "Reveal": { "what": { "Each": hand } } }))
    .then_some(())?;

    let from = choose.pointer("/Choose/from/Each")?.as_array()?;
    let bind = choose.pointer("/Choose/as")?;
    let whole = json!({ "Choose": {
        "from": { "Each": from }, "count": { "min": 0, "max": 1 }, "as": bind
    } });
    (*choose == whole && of_hand.iter().all(|pred| from.contains(pred))).then_some(())?;
    let filter: Vec<Value> = from
        .iter()
        .filter(|pred| !of_hand.contains(pred))
        .cloned()
        .collect();
    // Without a kind the choice is of any card, which no such card says.
    (!filter.is_empty()).then_some(())?;

    let held = follows.get("If")?.as_object()?;
    held.keys()
        .all(|key| ["condition", "then", "otherwise"].contains(&key.as_str()))
        .then_some(())?;
    let chosen = [("Ge", 1), ("Gt", 0), ("Eq", 1)]
        .into_iter()
        .any(|(op, right)| {
            held.get("condition")
                == Some(&json!({ "CountOf": {
                "subject": { "Bound": bind }, "selector": [], "op": op, "right": right
            } }))
        });
    chosen.then_some(())?;
    let (discard, after) = held.get("then")?.as_array()?.split_first()?;
    let mut plain = json!({ "who": who, "filter": [{ "Is": { "Bound": bind } }] });
    if discard.pointer("/Discard/by").is_some() {
        plain["by"] = json!("You");
    }
    (*discard == json!({ "Discard": plain })).then_some(())?;
    let draws = match after {
        [] => false,
        [draw] if *draw == json!({ "Draw": { "who": who } }) => true,
        _ => return None,
    };
    let otherwise = match held.get("otherwise") {
        None => Vec::new(),
        Some(steps) => steps.as_array()?.clone(),
    };
    Some(Choice {
        who,
        filter,
        draws,
        otherwise,
    })
}

/// "target opponent discards a nonland card. That player discards two cards." as the reveal, the choice and both ways.
fn sentences(text: &str, choice: &Choice) -> Option<String> {
    let (before, after) = text.cut_once(" discards ")?;
    // The one the hand belongs to is named by the plain discard, in its first sentence.
    (before.ends_with("arget opponent") || before.ends_with("arget player")).then_some(())?;
    let (what, rest) = after.split_once('.')?;
    (what.starts_with("a ") && what.ends_with(" card")).then_some(())?;
    let draws = if choice.draws {
        ", then draws a card"
    } else {
        ""
    };
    let mut said = format!(
        "{before} reveals their hand. You may choose {what} from it. If you do, that player discards that card{draws}."
    );
    let rest = rest.trim_start();
    if choice.otherwise.is_empty() {
        rest.is_empty().then_some(())?;
        return Some(said);
    }
    // One sentence holds the other steps: a second would happen either way.
    (rest.matches('.').count() == 1 && rest.ends_with('.')).then_some(())?;
    let mut letters = rest.chars();
    let first = letters.next()?.to_ascii_lowercase();
    said.push_str(" If you don't, ");
    said.push(first);
    said.push_str(letters.as_str());
    Some(said)
}
