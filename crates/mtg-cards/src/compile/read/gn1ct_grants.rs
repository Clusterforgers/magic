//! gn1ct: an ability given in quotes is worded as every wording the checker has for it, not only the readers' first:
//! the ability is written with a stand-in of the same kind in its place, and each wording of the given ability takes
//! the stand-in's words ("Enchanted creature has \"{2}{U}: Target creature becomes the color of your choice until end
//! of turn.\""). Two changes a resolution makes to one subject for one duration are one change: "Until end of turn,
//! target creature gets +2/+0 and gains \"When this creature dies, ...\"" for two `Continuous` effects in a row.

use serde_json::{Value, json};

use crate::ability::Ability;

/// The amount of life a stand-in gains: no printed ability gains this much, so its words name it alone.
const STAND_IN_LIFE: i64 = 9001;

/// The most wordings one given ability adds for each wording around it.
const MOST_INNER: usize = 48;

/// The most wordings the stand-ins add in all.
const MOST_WORDINGS: usize = 4096;

/// The variant name of an externally tagged value.
fn variant(value: &Value) -> Option<&str> {
    match value {
        Value::String(name) => Some(name),
        Value::Object(map) if map.len() == 1 => map.keys().next().map(String::as_str),
        _ => None,
    }
}

/// The stand-in for the `index`-th given ability of a kind: an ability of that kind the writers word one way.
fn stand_in(kind: &str, index: usize) -> Option<Value> {
    let life = STAND_IN_LIFE + i64::try_from(index).ok()?;
    let gain = json!([{ "GainLife": { "amount": life } }]);
    Some(match kind {
        "Activated" => json!({ "Activated": { "cost": ["Tap"], "effects": gain } }),
        "Triggered" => json!({ "Triggered": {
            "when": { "ZoneChange": { "what": ["This"], "to": "Battlefield" } },
            "effects": gain
        } }),
        _ => return None,
    })
}

/// Whether the ability is a stand-in.
fn is_stand_in(value: &Value) -> bool {
    let life = |effects: &Value| {
        effects
            .pointer("/0/GainLife/amount")
            .and_then(Value::as_i64)
            .is_some_and(|amount| amount >= STAND_IN_LIFE)
    };
    value
        .pointer("/Activated/effects")
        .or_else(|| value.pointer("/Triggered/effects"))
        .is_some_and(life)
}

/// Swaps each given ability of an activated or triggered kind for a stand-in, outside other given abilities; the
/// abilities swapped out, in the order of their stand-ins.
fn swap(value: &mut Value, out: &mut Vec<Value>) {
    match value {
        Value::Object(map) => {
            if let Some(given) = map.get_mut("GrantAbility") {
                if is_stand_in(given) {
                    return;
                }
                if let Some(kind) = variant(given).map(str::to_owned)
                    && let Some(twin) = stand_in(&kind, out.len())
                {
                    out.push(std::mem::replace(given, twin));
                }
                return;
            }
            for inner in map.values_mut() {
                swap(inner, out);
            }
        }
        Value::Array(list) => list.iter_mut().for_each(|inner| swap(inner, out)),
        _ => {}
    }
}

/// A wording without its closing period.
fn core(text: &str) -> &str {
    text.strip_suffix('.').unwrap_or(text)
}

/// Adds the wordings of an ability that gives abilities in quotes: its wordings with stand-ins in their places, each
/// stand-in's words taken by each wording of the ability it stands for.
pub(super) fn gn1ct_grant_wordings(
    ability: &Ability,
    written: impl Fn(&Ability) -> Vec<String>,
    texts: &mut Vec<String>,
) {
    let Ok(mut value) = serde_json::to_value(ability) else {
        return;
    };
    let mut given = Vec::new();
    swap(&mut value, &mut given);
    if given.is_empty() {
        return;
    }
    let Ok(twin) = serde_json::from_value::<Ability>(value) else {
        return;
    };
    let mut found: Vec<String> = written(&twin);
    for (index, inner) in given.iter().enumerate() {
        let Some(stand) = stand_in(variant(inner).unwrap_or_default(), index)
            .and_then(|stand| serde_json::from_value::<Ability>(stand).ok())
        else {
            return;
        };
        let Some(words) = super::render::ability(&stand) else {
            return;
        };
        let Ok(inner) = serde_json::from_value::<Ability>(inner.clone()) else {
            return;
        };
        let wordings: Vec<String> = written(&inner).into_iter().take(MOST_INNER).collect();
        let words = core(&words);
        found = found
            .iter()
            .filter(|text| text.contains(words))
            .flat_map(|text| {
                wordings
                    .iter()
                    .map(move |wording| text.replace(words, core(wording)))
            })
            .take(MOST_WORDINGS)
            .collect();
        if found.is_empty() {
            return;
        }
    }
    for text in found {
        if !texts.contains(&text) {
            texts.push(text);
        }
    }
}

/// Two `Continuous` effects in a row on one subject for one duration, as one effect with the changes of both; `None`
/// when no two effects are so.
fn joined(effects: &[Value]) -> Option<Vec<Value>> {
    let at = effects.windows(2).position(|pair| {
        let (Some(first), Some(second)) = (pair[0].get("Continuous"), pair[1].get("Continuous"))
        else {
            return false;
        };
        first.get("affected") == second.get("affected")
            && first.get("duration") == second.get("duration")
    })?;
    let mut list = effects.to_vec();
    let second = list.remove(at + 1);
    let more = second.pointer("/Continuous/mods")?.as_array()?.clone();
    list[at]
        .pointer_mut("/Continuous/mods")?
        .as_array_mut()?
        .extend(more);
    Some(list)
}

/// Adds the wordings of an ability whose two `Continuous` effects in a row change one subject for one duration: the
/// wordings of the ability with them joined into one.
pub(super) fn gn1ct_joined_wordings(
    ability: &Ability,
    written: impl Fn(&Ability) -> Vec<String>,
    texts: &mut Vec<String>,
) {
    let Ok(mut value) = serde_json::to_value(ability) else {
        return;
    };
    let Some(head) = variant(&value).map(str::to_owned) else {
        return;
    };
    let Some(effects) = value
        .pointer_mut(&format!("/{head}/effects"))
        .and_then(Value::as_array_mut)
    else {
        return;
    };
    let Some(list) = joined(effects) else {
        return;
    };
    *effects = list;
    let Ok(twin) = serde_json::from_value::<Ability>(value) else {
        return;
    };
    for text in written(&twin) {
        if !texts.contains(&text) {
            texts.push(text);
        }
    }
}

/// What a card returning itself after it died is written as, and what the words of a card it gives say instead.
const FROM_GRAVEYARD: &str = "return ~ from your graveyard to the battlefield";

/// Adds the wordings of a dies trigger that returns the card: "return it to the battlefield tapped under its owner's
/// control with a +1/+1 counter on it" beside "return ~ from your graveyard to the battlefield tapped ...", the words
/// of an ability given to a creature whose card may have another owner.
pub(super) fn gn1ct_dies_return_wordings(ability: &Ability, texts: &mut Vec<String>) {
    let Ok(value) = serde_json::to_value(ability) else {
        return;
    };
    let dies =
        json!({ "ZoneChange": { "what": ["This"], "from": "Battlefield", "to": "Graveyard" } });
    if value.pointer("/Triggered/when") != Some(&dies) {
        return;
    }
    let more: Vec<String> = texts
        .iter()
        .filter_map(|text| {
            let (head, tail) = text.split_once(FROM_GRAVEYARD)?;
            let (tapped, rest) = match tail.strip_prefix(" tapped") {
                Some(rest) => (" tapped", rest),
                None => ("", tail),
            };
            Some(format!(
                "{head}return it to the battlefield{tapped} under its owner's control{rest}"
            ))
        })
        .collect();
    for text in more {
        if !texts.contains(&text) {
            texts.push(text);
        }
    }
}

/// Whether the trigger is the card itself leaving the battlefield for a graveyard ("When ~ dies"): an ability that
/// works from the battlefield even when it returns the card (CR 603.10a).
pub(super) fn gn1ct_leaves_itself(when: &crate::trigger::TriggerPattern) -> bool {
    matches!(
        when,
        crate::trigger::TriggerPattern::ZoneChange {
            what,
            from: Some(crate::refs::ZoneKind::Battlefield),
            to: Some(crate::refs::ZoneKind::Graveyard),
        } if what.0 == [crate::refs::Pred::This]
    )
}

/// Whether the second change is the first one's for the other creatures with the target's name.
fn same_named(first: &Value, second: &Value) -> bool {
    let named = json!({ "Each": [
        { "SharesName": { "Target": 0 } },
        { "Not": { "Is": { "Target": 0 } } },
        { "Type": "Creature" }
    ] });
    first.get("affected") == Some(&json!({ "Target": 0 }))
        && second.get("affected") == Some(&named)
        && first.get("mods") == second.get("mods")
        && first.get("duration") == second.get("duration")
}

/// Adds the wordings of an ability that changes its target and the other creatures with its name alike: "Target
/// creature and all other creatures with the same name as that creature get +2/+2 until end of turn."
pub(super) fn gn1ct_same_name_wordings(
    ability: &Ability,
    written: impl Fn(&Ability) -> Vec<String>,
    texts: &mut Vec<String>,
) {
    let Ok(mut value) = serde_json::to_value(ability) else {
        return;
    };
    let Some(head) = variant(&value).map(str::to_owned) else {
        return;
    };
    let Some(effects) = value
        .pointer_mut(&format!("/{head}/effects"))
        .and_then(Value::as_array_mut)
    else {
        return;
    };
    let Some(at) = effects.windows(2).position(|pair| {
        matches!(
            (pair[0].get("Continuous"), pair[1].get("Continuous")),
            (Some(first), Some(second)) if same_named(first, second)
        )
    }) else {
        return;
    };
    effects.remove(at + 1);
    let Ok(twin) = serde_json::from_value::<Ability>(value) else {
        return;
    };
    let group = "and all other creatures with the same name as that creature";
    let mut more = Vec::new();
    for text in written(&twin) {
        for (one, many) in [("gets", "get"), ("gains", "gain"), ("has", "have")] {
            for target in ["target creature", "Target creature"] {
                let from = format!("{target} {one} ");
                if text.matches(&from).count() == 1 {
                    more.push(text.replace(&from, &format!("{target} {group} {many} ")));
                }
            }
        }
    }
    for text in more {
        if !texts.contains(&text) {
            texts.push(text);
        }
    }
}

/// Adds the wordings of a static ability that makes a group Equipment with an equip cost and an ability for the
/// creature they equip: "Clues you control are Equipment in addition to their other types and have "Equipped creature
/// gets +2/+0" and equip {2}.", "Each noncreature Food you control is an Equipment with equip {1} and "Equipped
/// creature gets +1/+1."".
pub(super) fn gn1ct_equipment_wordings(ability: &Ability, texts: &mut Vec<String>) {
    use super::render::capitalize;
    use super::selectors::{Form, phrase_text};
    use crate::keyword::Keyword;
    use crate::modify::Modification;
    let Ability::Static {
        affected: crate::refs::Ref::Each(group),
        mods,
        condition: None,
        defining: false,
        ..
    } = ability
    else {
        return;
    };
    let (mut equip, mut given, mut typed) = (None, None, false);
    for change in mods {
        match change {
            Modification::AddKeyword(keyword @ Keyword::Equip(_)) if equip.is_none() => {
                equip = Some(keyword.clone());
            }
            Modification::AddSubtype(kind) if kind.0 == "Equipment" => typed = true,
            Modification::GrantAbility(inner) if given.is_none() => given = Some(inner),
            _ => return,
        }
    }
    let (Some(Keyword::Equip(crate::cost::Cost(items))), Some(given), true) = (equip, given, typed)
    else {
        return;
    };
    let [crate::cost::CostItem::Mana(mana)] = items.as_slice() else {
        return;
    };
    let equip = format!("equip {mana}");
    let quoted: Vec<String> = super::render::variants(given)
        .iter()
        .map(|text| text.trim_end_matches('.').to_owned())
        .collect();
    let mut more = Vec::new();
    for inner in &quoted {
        if let Some(all) = phrase_text(group, Form::All) {
            more.push(format!(
                "{} are Equipment in addition to their other types and have \"{inner}\" and {equip}.",
                capitalize(&all)
            ));
        }
        if let Some(each) = phrase_text(group, Form::Each) {
            more.push(format!(
                "Each {each} is an Equipment with {equip} and \"{inner}.\""
            ));
        }
    }
    for text in more {
        if !texts.contains(&text) {
            texts.push(text);
        }
    }
}

/// Adds "Commander creatures you own have ..." beside "Your commander creatures have ...", as cards print the group.
pub(super) fn gn1ct_commander_wordings(texts: &mut Vec<String>) {
    let more: Vec<String> = texts
        .iter()
        .filter_map(|text| {
            text.strip_prefix("Your commander creatures ")
                .map(|rest| format!("Commander creatures you own {rest}"))
        })
        .collect();
    for text in more {
        if !texts.contains(&text) {
            texts.push(text);
        }
    }
}
