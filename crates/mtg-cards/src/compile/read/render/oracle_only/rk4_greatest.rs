//! rk4: a player who gives up the greatest of what they have (checker only): "Each opponent sacrifices a creature with
//! the greatest power among creatures they control.", "Target opponent exiles a creature or planeswalker they control
//! with the greatest mana value among creatures and planeswalkers they control.", "target opponent discards a nonland
//! card with the greatest mana value among cards in their hand". The ability is written with any such object given up,
//! and the words of the greatest stand after the object's.

use serde_json::{Value, json};

use super::super::written_variants;
use crate::ability::Ability;

/// The objects given up and the group they are the greatest of.
const NOUNS: [(&str, &str); 4] = [
    ("a creature or planeswalker", "creatures and planeswalkers"),
    ("a creature", "creatures"),
    ("a nonland card", "cards"),
    ("a card", "cards"),
];

/// How the step gives the object up.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Way {
    /// A sacrifice.
    Sacrifice,
    /// A discard.
    Discard,
    /// A permanent its controller chooses and exiles, written as a sacrifice.
    Exile,
}

/// The number of keys of a JSON object.
fn keys(value: &Value) -> usize {
    value.as_object().map_or(0, serde_json::Map::len)
}

/// The stat a predicate asks to be the greatest of a group, and the group.
fn greatest(pred: &Value) -> Option<(&str, &Vec<Value>)> {
    if let Some(among) = pred.get("GreatestAmong") {
        return Some((
            among.get("stat")?.as_str()?,
            among.get("group")?.as_array()?,
        ));
    }
    let compare = pred.get("Compare")?;
    let of = compare.pointer("/to/Greatest")?;
    let stat = compare.get("stat")?;
    // No object of the group is greater than the greatest, so "at least" is "equal".
    ["Eq", "Ge"]
        .contains(&compare.get("op")?.as_str()?)
        .then_some(())?;
    (of.get("stat")? == stat && keys(of) == 2).then_some(())?;
    Some((stat.as_str()?, of.get("of")?.as_array()?))
}

/// The filter without the greatest, and the stat, when the group is what `whole` says of the filter.
fn without(
    filter: &[Value],
    whole: impl Fn(&[Value]) -> Vec<Value>,
) -> Option<(Vec<Value>, String)> {
    let at = filter.iter().position(|pred| greatest(pred).is_some())?;
    let (stat, group) = greatest(&filter[at])?;
    let mut rest = filter.to_vec();
    rest.remove(at);
    let whole = whole(&rest);
    (group.len() == whole.len() && whole.iter().all(|pred| group.contains(pred)))
        .then(|| (rest, stat.to_owned()))
}

/// The choice of the greatest of what `who` controls: the filter without their control, and the stat.
fn chosen(choose: &Value, who: &Value) -> Option<(Vec<Value>, String)> {
    (choose.get("who") == Some(who) && keys(choose) == 3).then_some(())?;
    let mine = json!({ "ControlledBy": who });
    let list = choose.pointer("/from/Each")?.as_array()?;
    let (mut rest, stat) = without(list, <[Value]>::to_vec)?;
    let at = rest.iter().position(|pred| *pred == mine)?;
    rest.remove(at);
    Some((rest, stat))
}

/// A player who gives up the greatest of what they have, as the step that gives up any.
fn given_up(steps: &[Value]) -> Option<(Value, usize, Way, String)> {
    let first = steps.first()?;
    if let Some(sacrifice) = first.get("Sacrifice") {
        let who = sacrifice.get("who")?;
        let filter = sacrifice.get("filter")?.as_array()?;
        let (rest, stat) = without(filter, |rest| {
            let mut all = rest.to_vec();
            all.push(json!({ "ControlledBy": who }));
            all
        })?;
        let mut step = first.clone();
        step["Sacrifice"]["filter"] = json!(rest);
        // One player: several would each need a group of their own.
        return (keys(who) == 1).then_some((step, 1, Way::Sacrifice, stat));
    }
    if let Some(discard) = first.get("Discard") {
        let who = discard.get("who")?;
        let filter = discard.get("filter")?.as_array()?;
        let hand = vec![json!({ "OwnedBy": who }), json!({ "In": "Hand" })];
        let (rest, stat) = without(filter, |_| hand.clone())?;
        let mut step = first.clone();
        if rest.is_empty() {
            step["Discard"].as_object_mut()?.remove("filter");
        } else {
            step["Discard"]["filter"] = json!(rest);
        }
        return (keys(who) == 1).then_some((step, 1, Way::Discard, stat));
    }
    let second = steps.get(1)?;
    if let Some(choose) = first.get("Choose") {
        let who = choose.get("who")?;
        let (rest, stat) = chosen(choose, who)?;
        let exile = json!({ "Exile": { "what": { "Bound": choose.get("as")? } } });
        let step = json!({ "Sacrifice": { "who": who, "filter": rest } });
        return (*second == exile).then_some((step, 2, Way::Exile, stat));
    }
    // Each player chooses, then all are sacrificed at once.
    let each = first.get("RepeatEach")?;
    let who = json!({ "Bound": each.get("as")? });
    let inner = each.get("effects")?.as_array()?;
    let (choose, more) = inner.split_first()?;
    let choose = choose.get("Choose")?;
    let (rest, stat) = chosen(choose, &who)?;
    let one = json!({ "Bound": choose.get("as")? });
    let picks = more.first()?.pointer("/Bind/as")?;
    let bind = json!({ "Bind": { "what": one, "as": picks, "adds": true } });
    let show = json!({ "Reveal": { "what": one } });
    (more[0] == bind && (more.len() == 1 || more[1..] == [show])).then_some(())?;
    let all = json!([{ "Is": { "Bound": picks } }]);
    let whole =
        json!({ "Sacrifice": { "who": "EachPlayer", "filter": all, "count": { "Count": all } } });
    let step = json!({ "Sacrifice": { "who": each.get("over")?, "filter": rest } });
    (*second == whole).then_some((step, 2, Way::Sacrifice, stat))
}

/// The text of the ability with any object given up, said of the greatest.
fn said(text: &str, way: Way, stat: &str) -> Vec<String> {
    let verb = if way == Way::Discard {
        " discards "
    } else {
        " sacrifices "
    };
    let mut parts = text.split(verb);
    let (Some(before), Some(after), None) = (parts.next(), parts.next(), parts.next()) else {
        return Vec::new();
    };
    let Some((noun, group)) = NOUNS.iter().find(|(noun, _)| after.starts_with(noun)) else {
        return Vec::new();
    };
    let rest = &after[noun.len()..];
    let rest = rest.strip_prefix(" of their choice").unwrap_or(rest);
    // Nothing else is said of the object.
    if !rest.starts_with(['.', ',']) {
        return Vec::new();
    }
    let owners: &[&str] = if way == Way::Discard {
        &["in their hand", "in that player's hand"]
    } else {
        &["they control", "that player controls"]
    };
    owners
        .iter()
        .map(|owner| match way {
            Way::Exile => format!(
                "{before} exiles {noun} {owner} with the greatest {stat} among {group} {owner}{rest}"
            ),
            _ => format!("{before}{verb}{noun} with the greatest {stat} among {group} {owner}{rest}"),
        })
        .collect()
}

/// Adds the wordings of an ability in which a player gives up the greatest of what they have.
pub(super) fn add(ability: &Ability, texts: &mut Vec<String>) {
    let Ok(mut value) = serde_json::to_value(ability) else {
        return;
    };
    let Some(steps) = value
        .as_object_mut()
        .and_then(|kinds| kinds.values_mut().next())
        .and_then(|body| body.get_mut("effects"))
        .and_then(Value::as_array_mut)
    else {
        return;
    };
    let Some((at, (step, length, way, stat))) =
        (0..steps.len()).find_map(|at| given_up(&steps[at..]).map(|found| (at, found)))
    else {
        return;
    };
    let stat = match stat.as_str() {
        "Power" => "power",
        "Toughness" => "toughness",
        "ManaValue" => "mana value",
        _ => return,
    };
    steps.splice(at..at + length, [step]);
    let Ok(twin) = serde_json::from_value::<Ability>(value) else {
        return;
    };
    for text in written_variants(&twin) {
        for text in said(&text, way, stat) {
            if !texts.contains(&text) {
                texts.push(text);
            }
        }
    }
}
