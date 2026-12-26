//! clread8: more idioms that several cards share, worded as they are printed (checker only). A creature that only meets
//! its own kind ("can't block or be blocked by non-Spirit creatures"), a spell or ability countered the first time each
//! turn ("for the first time each turn, counter that spell or ability"), what the excess of a damage step is worth ("equal
//! to the amount of excess damage dealt to that creature this way"), cards drawn up to a number just compared ("draw
//! cards equal to the difference"), an attack on the player no opponent has more life than, and objects "of the color of
//! your choice". Each is written with a stand-in another writer knows, which then makes way for the idiom.

use crate::seek::Seek as _;
use serde_json::{Value, json};

use super::clread5_idioms::{first_step, times};
use super::twin_json::inner_mut;
use super::w4d_parts::wordings;
use crate::ability::Ability;
use crate::compile::read::amounts::count_word;

/// A number no card of these idioms prints.
const STAND_IN: u64 = 7;
/// The stand-in as a word.
const STAND_IN_WORD: &str = "seven";

/// Adds the wordings of an ability in one of the shapes.
pub(super) fn add(ability: &Ability, texts: &mut Vec<String>) {
    if ability.effects().is_empty() && !matches!(ability, Ability::Static { .. }) {
        return;
    }
    let Ok(value) = serde_json::to_value(ability) else {
        return;
    };
    let mut found = its_own_kind(&value);
    found.extend(first_time_countered(&value));
    found.extend(worth_the_excess(&value));
    found.extend(up_to_the_difference(&value));
    found.extend(no_more_life(&value));
    found.extend(color_of_your_choice(&value));
    for text in found {
        if !texts.contains(&text) {
            texts.push(text);
        }
    }
}

/// The wordings of `plain` that say `said` once, with `meant` in its place.
fn said_as(plain: &Value, said: &str, meant: &str) -> Vec<String> {
    wordings(plain)
        .iter()
        .filter(|text| text.matches(said).count() == 1)
        .map(|text| text.replacen(said, meant, 1))
        .collect()
}

/// "~ can't block or be blocked by non-Spirit creatures.", for the card and for a token.
fn its_own_kind(value: &Value) -> Vec<String> {
    if times(value, "CanBlockOnly") != 1 || times(value, "CantBeBlockedBy") != 1 {
        return Vec::new();
    }
    let mut plain = value.clone();
    let mut kind = None;
    first_step(&mut plain, "Static", &mut |rule| {
        let Some([blocks, blocked]) = rule
            .get("mods")
            .and_then(Value::as_array)
            .map(Vec::as_slice)
        else {
            return false;
        };
        let Some(own) = blocks.pointer("/CanBlockOnly/1/Subtype").cloned() else {
            return false;
        };
        let creature = json!({"Type": "Creature"});
        let only = json!({"CanBlockOnly": [creature, {"Subtype": own}]});
        let others = json!({"CantBeBlockedBy": [creature, {"Not": {"Subtype": own}}]});
        if rule.get("affected") != Some(&json!("This")) || *blocks != only || *blocked != others {
            return false;
        }
        kind = own.as_str().map(str::to_owned);
        rule["mods"] = json!(["CantBlock"]);
        kind.is_some()
    });
    kind.map_or_else(Vec::new, |kind| {
        said_as(
            &plain,
            "can't block.",
            &format!("can't block or be blocked by non-{kind} creatures."),
        )
    })
}

/// "Whenever ~ becomes the target of a spell or ability for the first time each turn, counter that spell or ability."
fn first_time_countered(value: &Value) -> Vec<String> {
    if times(value, "Nth") != 1 || times(value, "Counter") != 1 {
        return Vec::new();
    }
    let mut plain = value.clone();
    let changed = first_step(&mut plain, "Triggered", &mut |trigger| {
        let Some(nth) = trigger.pointer("/when/Nth") else {
            return false;
        };
        let target = json!({"BecomesTarget": {"what": ["This"]}});
        let first = json!({"event": target, "nth": 1});
        // Both names are the spell or ability that targets it.
        let counters = ["Dealer", "Triggering"]
            .iter()
            .any(|spell| trigger.get("effects") == Some(&json!([{"Counter": {"what": spell}}])));
        if *nth != first || !counters {
            return false;
        }
        trigger["effects"] = json!([{"Counter": {"what": "Triggering"}}]);
        trigger["when"] = target;
        true
    });
    if !changed {
        return Vec::new();
    }
    said_as(
        &plain,
        "becomes the target of a spell or ability, counter that spell.",
        "becomes the target of a spell or ability for the first time each turn, counter that spell or ability.",
    )
}

/// The value with every `from` in it made `to`, and how many there were.
fn swapped(value: &mut Value, from: &Value, to: &Value) -> usize {
    if value == from {
        *value = to.clone();
        return 1;
    }
    match value {
        Value::Array(all) => all.iter_mut().map(|each| swapped(each, from, to)).sum(),
        Value::Object(map) => map.values_mut().map(|each| swapped(each, from, to)).sum(),
        _ => 0,
    }
}

/// What a spell makes of the excess of its damage: "Create a number of Blood tokens equal to the amount of excess damage
/// dealt to that creature this way.", "You gain life equal to the excess damage dealt this way."
fn worth_the_excess(value: &Value) -> Vec<String> {
    if times(value, "DealDamage") != 1 {
        return Vec::new();
    }
    let mut plain = value.clone();
    let mut meant = None;
    first_step(&mut plain, "DealDamage", &mut |damage| {
        let Some(name) = damage.pointer("/excess/as").cloned() else {
            return false;
        };
        let to = damage.pointer("/to/Target").and_then(Value::as_u64);
        let whole = damage.pointer("/excess").and_then(Value::as_object);
        if whole.is_none_or(|excess| excess.len() != 1) || to.is_none() {
            return false;
        }
        if let Some(damage) = damage.as_object_mut() {
            damage.remove("excess");
        }
        meant = to.map(|to| (json!({"Bound": name}), to));
        true
    });
    let Some((bound, to)) = meant else {
        return Vec::new();
    };
    if swapped(&mut plain, &bound, &json!(STAND_IN)) != 1 {
        return Vec::new();
    }
    // The noun is the one the target was asked for by.
    let creature = value
        .pointer(&format!("/Spell/targets/{to}/what/Object"))
        .and_then(Value::as_array)
        .is_some_and(|what| what.contains(&json!({"Type": "Creature"})));
    let mut ways = vec!["excess damage dealt this way"];
    if creature {
        ways.push("excess damage dealt to that creature this way");
    }
    let mut found = Vec::new();
    for text in wordings(&plain) {
        for way in &ways {
            found.extend(a_number_of(&text, way));
            found.extend(so_much_life(&text, way));
        }
    }
    found
}

/// "Create seven Blood tokens." as "Create a number of Blood tokens equal to the amount of `way`."
fn a_number_of(text: &str, way: &str) -> Option<String> {
    let said = format!("reate {STAND_IN_WORD} ");
    let (head, rest) = text.cut_once(&said)?;
    let (made, rest) = rest.cut_once(" tokens")?;
    let one = !rest.contains(&said) && !made.contains(['.', '"']) && rest.starts_with('.');
    one.then(|| format!("{head}reate a number of {made} tokens equal to the amount of {way}{rest}"))
}

/// "You gain 7 life." as "You gain life equal to the `way`."
fn so_much_life(text: &str, way: &str) -> Option<String> {
    let said = format!("gain {STAND_IN} life.");
    (text.matches(&said).count() == 1)
        .then(|| text.swap_once(&said, &format!("gain life equal to the {way}.")))
}

/// What is more and what is less in a condition that compares two numbers.
fn more_and_less(condition: &Value) -> Option<(Value, Value)> {
    let compare = condition.get("Compare")?;
    let (left, right) = (compare.get("left")?, compare.get("right")?);
    match compare.get("op")?.as_str()? {
        "Gt" => Some((left.clone(), right.clone())),
        "Lt" => Some((right.clone(), left.clone())),
        "Ge" if *right == json!(1) => {
            let [more, less] = left.get("Sum")?.as_array()?.as_slice() else {
                return None;
            };
            let less = less.get("Times")?;
            (less.get("by") == Some(&json!(-1)))
                .then(|| less.get("of").cloned())?
                .map(|less| (more.clone(), less))
        }
        _ => None,
    }
}

/// Whether the number is the cards in the hand of the player `who`.
fn hand_of(number: &Value, who: &Value) -> bool {
    let (held, owned) = (json!({"In": "Hand"}), json!({"OwnedBy": who}));
    *number == json!({"Count": [held, owned]}) || *number == json!({"Count": [owned, held]})
}

/// "If that player has more cards in hand than you, draw cards equal to the difference.", of a target or of an opponent
/// chosen first, and "Then if you have fewer than three cards in hand, draw cards equal to the difference."
fn up_to_the_difference(value: &Value) -> Vec<String> {
    if times(value, "If") != 1 {
        return Vec::new();
    }
    let mut plain = value.clone();
    let Some(inner) = inner_mut(&mut plain).and_then(Value::as_object_mut) else {
        return Vec::new();
    };
    let targets = inner.get("targets").cloned();
    let Some(steps) = inner.get_mut("effects").and_then(Value::as_array_mut) else {
        return Vec::new();
    };
    let Some(asked) = steps.pop().and_then(|step| step.get("If").cloned()) else {
        return Vec::new();
    };
    let Some((more, less)) = asked.get("condition").and_then(more_and_less) else {
        return Vec::new();
    };
    let lacking = json!({"Sum": [more, {"Times": {"by": -1, "of": less}}]});
    if asked.get("otherwise").is_some()
        || asked.get("then") != Some(&json!([{"Draw": {"count": lacking}}]))
    {
        return Vec::new();
    }
    let you = json!("You");
    let one = more.as_u64().and_then(|size| u32::try_from(size).ok());
    if let Some(word) = one.and_then(count_word).filter(|_| hand_of(&less, &you)) {
        if steps.is_empty() {
            return Vec::new();
        }
        steps.push(json!({"Draw": {"count": STAND_IN}}));
        return said_as(
            &plain,
            &format!(". Then draw {STAND_IN_WORD} cards."),
            &format!(
                ". Then if you have fewer than {word} cards in hand, draw cards equal to the difference."
            ),
        );
    }
    if !hand_of(&less, &you) {
        return Vec::new();
    }
    let target = json!({"Target": 0});
    let named = match steps.as_slice() {
        [] if targets == Some(json!([{"what": "Opponent"}])) && hand_of(&more, &target) => {
            "if target opponent has"
        }
        [chosen] if targets.is_none() => {
            let name = chosen.pointer("/Choose/as").cloned().unwrap_or_default();
            if *chosen != json!({"Choose": {"from": "Opponents", "as": name}})
                || !hand_of(&more, &json!({"Bound": name}))
            {
                return Vec::new();
            }
            "choose an opponent. If that player has"
        }
        _ => return Vec::new(),
    };
    *steps = vec![json!({"Draw": {"count": STAND_IN}})];
    inner.remove("targets");
    let sentence =
        format!("{named} more cards in hand than you, draw cards equal to the difference.");
    let said = format!("raw {STAND_IN_WORD} cards.");
    wordings(&plain)
        .iter()
        .filter_map(|text| {
            let head = text.strip_suffix(&said)?;
            if let Some(head) = head.strip_suffix('d') {
                return Some(format!("{head}{sentence}"));
            }
            let head = head.strip_suffix('D')?;
            let (first, rest) = sentence.split_at(1);
            Some(format!("{head}{}{rest}", first.to_uppercase()))
        })
        .collect()
}

/// "Whenever this creature attacks a player, if no opponent has more life than that player, ...".
fn no_more_life(value: &Value) -> Vec<String> {
    if times(value, "AttacksPlayer") != 1 || times(value, "HighestLife") != 1 {
        return Vec::new();
    }
    let attacked = json!({"Life": "Against"});
    let highest = json!({"HighestLife": "Opponents"});
    let ways = [
        json!({"Compare": {"left": attacked, "op": "Ge", "right": highest}}),
        json!({"Compare": {"left": highest, "op": "Le", "right": attacked}}),
    ];
    let mut plain = value.clone();
    let changed = first_step(&mut plain, "Triggered", &mut |trigger| {
        let attack = json!({"AttacksPlayer": {"what": ["This"], "at": "EachPlayer"}});
        if trigger.get("when") != Some(&attack)
            || !trigger.get("if").is_some_and(|asked| ways.contains(asked))
        {
            return false;
        }
        trigger["when"] = json!({"Attacks": {"what": ["This"]}});
        if let Some(trigger) = trigger.as_object_mut() {
            trigger.remove("if");
        }
        true
    });
    if !changed {
        return Vec::new();
    }
    let mut found = said_as(
        &plain,
        "henever ~ attacks, ",
        "henever ~ attacks a player, if no opponent has more life than that player, ",
    );
    // The player who creates goes without saying, and the creature is "it" once it was named.
    let same: Vec<String> = found
        .iter()
        .flat_map(|text| {
            [("you create ", "create "), (". ~ gains ", ". It gains ")]
                .into_iter()
                .filter(|(said, _)| text.contains(said))
                .map(|(said, meant)| text.replacen(said, meant, 1))
        })
        .collect();
    found.extend(same);
    found
}

/// "Destroy all enchantments of the color of your choice.": the color is chosen first and asked for once.
fn color_of_your_choice(value: &Value) -> Vec<String> {
    if times(value, "ChooseValue") != 1 || times(value, "ChosenAs") != 1 {
        return Vec::new();
    }
    let mut plain = value.clone();
    let steps = plain
        .as_object_mut()
        .and_then(|map| map.values_mut().next())
        .and_then(|inner| inner.get_mut("effects"))
        .and_then(Value::as_array_mut);
    let Some(steps) = steps.filter(|steps| steps.len() == 2) else {
        return Vec::new();
    };
    let chosen = steps.remove(0);
    let Some(name) = chosen.pointer("/ChooseValue/as").cloned() else {
        return Vec::new();
    };
    if chosen != json!({"ChooseValue": {"kind": "Color", "as": name}})
        || swapped(
            &mut plain,
            &json!({"ChosenAs": name}),
            &json!({"Color": "Green"}),
        ) != 1
    {
        return Vec::new();
    }
    wordings(&plain)
        .iter()
        .filter_map(|text| {
            let (head, rest) = text.cut_once("green ")?;
            let end = rest.find(|c: char| !c.is_alphabetic())?;
            let (noun, tail) = rest.split_at(end);
            let whole = !text.contains("nongreen")
                && !tail.contains("green")
                && noun.ends_with('s')
                && !["and ", "or ", "with ", "you "]
                    .iter()
                    .any(|more| tail.trim_start().starts_with(more));
            whole.then(|| format!("{head}{noun} of the color of your choice{tail}"))
        })
        .collect()
}
