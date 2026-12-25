//! ef1: the other forms of a value the translators give, written as the form the compiler reads (checker only). Each
//! rewrite keeps the meaning exactly: "not (not A or not B)" is "A and B" (De Morgan), a quality of both a card type
//! and a keyword among other kinds is the side `R117AllOf` the reader gives "creature with flying" ("Destroy target
//! artifact, enchantment, or creature with flying."), "not not A" is A, and the sacrifice of as many of ~ as there are of
//! ~ is the sacrifice of ~, "is ~" is ~ ("Sacrifice this creature at the beginning of the next end step.") and the
//! deaths of creatures this turn counted from the log are the count the game keeps ("for each creature that died this
//! turn").

use crate::compile::read::ability_json::{ability_of, value_of};
use crate::compile::read::distinct::Distinct as _;
use crate::seek::Seek as _;
use serde_json::{Map, Value, json};

use crate::ability::Ability;

/// The most rewrites of one ability; a translation with more is left alone.
const MOST: usize = 24;

/// Adds the wordings of the ability with its values in the compiler's forms, when any value has another form.
pub(super) fn add(
    ability: &Ability,
    written: fn(&Ability) -> Vec<String>,
    texts: &mut Vec<String>,
) {
    let Some(mut value) = value_of(ability) else {
        return;
    };
    let mut done = 0;
    rewrite(&mut value, &mut done);
    if done == 0 || done > MOST {
        return;
    }
    let Ok(plain) = ability_of(&value) else {
        return;
    };
    if plain == *ability {
        return;
    }
    for text in written(&plain) {
        texts.add_new([articled(&text), Some(text)].into_iter().flatten());
    }
}

/// The wording with an article before the second card of an either-or: the cards print "a basic land card or Planet
/// card" and "a basic land card or a Desert card" alike.
fn articled(text: &str) -> Option<String> {
    let (head, tail) = text.cut_once(" card or ")?;
    if tail.starts_with("a ") || tail.starts_with("an ") {
        return None;
    }
    let article = super::super::super::triggers::article(tail);
    Some(format!("{head} card or {article} {tail}"))
}

/// Rewrites every value below `value` into the compiler's form, counting the rewrites.
fn rewrite(value: &mut Value, done: &mut usize) {
    match value {
        Value::Array(items) => {
            for item in items.iter_mut() {
                rewrite(item, done);
            }
            spliced(items, done);
        }
        Value::Object(map) => {
            let itself = sacrifices_itself(map);
            for (key, inner) in map.iter_mut() {
                // The sides of "or" are no list of qualities that all hold: a side of several is `R117AllOf`.
                if key == "AnyOf"
                    && let Value::Array(sides) = inner
                {
                    for side in sides.iter_mut() {
                        if let Some(both) = conjunction(side) {
                            *side = json!({ "R117AllOf": both });
                            *done += 1;
                        }
                        rewrite(side, done);
                    }
                } else {
                    rewrite(inner, done);
                }
            }
            if map.len() == 1 && map.get("Is") == Some(&json!("This")) {
                *value = json!("This");
                *done += 1;
                return;
            }
            if let Some(inner) = double_negation(map) {
                *value = inner;
                *done += 1;
                return;
            }
            if let Some(tallied) = died_tally(map) {
                *value = tallied;
                *done += 1;
                return;
            }
            if itself {
                sacrifice_itself(map, done);
            }
        }
        _ => {}
    }
}

/// The creatures (or nontoken creatures) of every player that died this turn, counted from the log of deaths, as the
/// count the game keeps of them: the same deaths, each a creature as it last existed on the battlefield.
fn died_tally(map: &Map<String, Value>) -> Option<Value> {
    let tally = map.get("Tally").filter(|_| map.len() == 1)?;
    (tally.get("event") == Some(&json!("Died")) && tally.get("who") == Some(&json!("EachPlayer")))
        .then_some(())?;
    let filter = tally.get("filter")?;
    let creature = json!({ "Type": "Creature" });
    let what = if *filter == json!([creature]) {
        "CreaturesDied"
    } else if *filter == json!([creature, { "Not": "Token" }])
        || *filter == json!([{ "Not": "Token" }, creature])
    {
        "NontokenCreaturesDied"
    } else {
        return None;
    };
    Some(json!({ "Tallied": { "who": "EachPlayer", "what": what } }))
}

/// The qualities of "not (not A or not B ...)", each without its "not"; `None` for any other value.
fn conjunction(value: &Value) -> Option<Vec<Value>> {
    let sides = value.get("Not")?.get("AnyOf")?.as_array()?;
    (sides.len() >= 2).then_some(())?;
    sides
        .iter()
        .map(|side| side.get("Not").cloned())
        .collect::<Option<Vec<_>>>()
}

/// A list of qualities that all hold (a selector) with each "not (not A or not B)" among them spelled out as A and B.
/// Lists of other values have no such member, since only a quality has that form.
fn spliced(items: &mut Vec<Value>, done: &mut usize) {
    if !items.iter().any(|item| conjunction(item).is_some()) {
        return;
    }
    let mut out = Vec::with_capacity(items.len() + 2);
    for item in items.drain(..) {
        match conjunction(&item) {
            Some(both) => {
                out.extend(both);
                *done += 1;
            }
            None => out.push(item),
        }
    }
    *items = out;
}

/// The value of "not not A": A.
fn double_negation(map: &Map<String, Value>) -> Option<Value> {
    if map.len() != 1 {
        return None;
    }
    map.get("Not")?.get("Not").cloned()
}

/// Whether the value is the translators' sacrifice of as many objects that are ~ as there are ("is ~" for ~). The
/// stand-ins of other writers say ~ for a group of targets with a count the same way ("Sacrifice them"), and stay so.
fn sacrifices_itself(map: &Map<String, Value>) -> bool {
    let is_this = json!([{ "Is": "This" }]);
    map.get("Sacrifice").is_some_and(|sacrifice| {
        sacrifice.get("filter") == Some(&is_this)
            && sacrifice.get("count") == Some(&json!({ "Count": is_this }))
    })
}

/// The sacrifice of as many objects that are ~ as there are: the sacrifice of ~, which does nothing once ~ is gone.
fn sacrifice_itself(map: &mut Map<String, Value>, done: &mut usize) {
    let Some(Value::Object(sacrifice)) = map.get_mut("Sacrifice") else {
        return;
    };
    // The parts below are rewritten first: "is ~" is ~ by now.
    let itself = json!(["This"]);
    if sacrifice.get("filter") != Some(&itself)
        || sacrifice.get("count") != Some(&json!({ "Count": itself }))
    {
        return;
    }
    sacrifice.insert("filter".to_owned(), json!(["This"]));
    sacrifice.remove("count");
    *done += 1;
}
