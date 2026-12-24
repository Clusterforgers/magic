//! clread9: "Choose a nonland card name. Search target player's graveyard, hand, and library for any number of cards with
//! that name and exile them. Then that player shuffles.", also with a card drawn or a token made "for each card exiled
//! from their hand this way" (checker only). The three zones are one search, so the cards are exiled at once.

use serde_json::{Value, json};

use super::w4d_parts::wordings;

/// The wordings of a spell that exiles every card of a chosen name a player has.
pub(super) fn worded(value: &Value) -> Vec<String> {
    let Some(spell) = value.get("Spell").and_then(Value::as_object) else {
        return Vec::new();
    };
    let whose = match spell.get("targets") {
        Some(one) if *one == json!([{"what": "Player"}]) => "target player's",
        Some(one) if *one == json!([{"what": "Opponent"}]) => "target opponent's",
        _ => return Vec::new(),
    };
    let steps = spell.get("effects").and_then(Value::as_array);
    let Some([choose, search, exile, shuffle, rest @ ..]) = steps.map(Vec::as_slice) else {
        return Vec::new();
    };
    let fits = spell.len() == 2 && searched(choose, search) && exiled(search, exile);
    let that_player = json!({"Target": 0});
    if !fits || *shuffle != json!({"Shuffle": {"who": that_player}}) {
        return Vec::new();
    }
    let Some(kind) = choose
        .pointer("/ChooseValue/kind/CardName")
        .and_then(kind_of_name)
    else {
        return Vec::new();
    };
    let ends = match rest {
        [] => vec!["Then that player shuffles.".to_owned()],
        [then] => for_each_from_hand(then, exile),
        _ => return Vec::new(),
    };
    let mut texts = Vec::new();
    for end in ends {
        for name in ["that name", "the chosen name"] {
            texts.push(format!(
                "Choose {kind}. Search {whose} graveyard, hand, and library for any number of cards with {name} and exile them. {end}"
            ));
        }
    }
    texts
}

/// Whether the search goes through the target's three zones for any number of cards of the name just chosen.
fn searched(choose: &Value, search: &Value) -> bool {
    let (Some(name), Some(found)) = (
        choose.pointer("/ChooseValue/as"),
        search.pointer("/Search/as"),
    ) else {
        return false;
    };
    let plain = choose.pointer("/ChooseValue").and_then(Value::as_object);
    plain.is_some_and(|step| step.len() == 2)
        && *search
            == json!({"Search": {
                "of": {"Target": 0},
                "zone": "Graveyard",
                "also": ["Hand", "Library"],
                "filter": [{"ChosenAs": name}],
                "count": {"min": 0, "max": null},
                "as": found,
            }})
}

/// Whether the step exiles what the search found, under a name or none.
fn exiled(search: &Value, exile: &Value) -> bool {
    let found = search.pointer("/Search/as");
    let step = exile.get("Exile").and_then(Value::as_object);
    step.is_some_and(|step| {
        found.is_some_and(|found| step.get("what") == Some(&json!({"Bound": found})))
            && step.keys().all(|key| key == "what" || key == "as")
    })
}

/// "a nonland card name", "a card name other than a basic land card name".
fn kind_of_name(filter: &Value) -> Option<String> {
    let all = filter.as_array()?;
    if *filter == json!([{"Not": {"Supertype": "Basic"}}]) {
        return Some("a card name other than a basic land card name".to_owned());
    }
    let mut words = all
        .iter()
        .map(|pred| {
            if let Some(kind) = pred.get("Type").and_then(Value::as_str) {
                return Some(kind.to_lowercase());
            }
            let kind = pred.get("Not")?.get("Type")?.as_str()?;
            Some(format!("non{}", kind.to_lowercase()))
        })
        .collect::<Option<Vec<String>>>()?;
    words.sort_unstable();
    let kind = match words.as_slice() {
        [] => return Some("a card name".to_owned()),
        [one] => one.clone(),
        [one, two] if one.starts_with("non") && two.starts_with("non") => format!("{one}, {two}"),
        _ => return None,
    };
    let article = if kind.starts_with(['a', 'e', 'i']) {
        "an"
    } else {
        "a"
    };
    Some(format!("{article} {kind} card name"))
}

/// "That player shuffles, then draws a card for each card exiled from their hand this way.": the last step of the target,
/// written for one and counted in its own words.
fn for_each_from_hand(then: &Value, exile: &Value) -> Vec<String> {
    let Some(kept) = exile.pointer("/Exile/as") else {
        return Vec::new();
    };
    let from_hand =
        json!({"Count": [{"Is": {"Bound": kept}}, {"In": "Exile"}, {"ArrivedFrom": "Hand"}]});
    let mut then = then.clone();
    let Some(step) = then
        .as_object_mut()
        .and_then(|step| step.values_mut().next())
        .and_then(Value::as_object_mut)
    else {
        return Vec::new();
    };
    if step.remove("count") != Some(from_hand) || step.remove("who") != Some(json!({"Target": 0})) {
        return Vec::new();
    }
    wordings(&json!({"Spell": {"effects": [then]}}))
        .iter()
        .filter_map(|text| {
            let text = text.strip_suffix('.')?;
            let (verb, rest) = text.split_once(' ')?;
            let verb = match verb {
                "Draw" => "draws",
                "Create" => "creates",
                _ => return None,
            };
            Some(format!(
                "That player shuffles, then {verb} {rest} for each card exiled from their hand this way."
            ))
        })
        .collect()
}
