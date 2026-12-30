//! "Other" in a rule is every object but the source of the ability. In a spell it is another than what the sentence named
//! before, for the spell is no permanent: "Zombies you control get +2/+1. Other creatures ..." are the creatures that are
//! no Zombies, and "for each other attacking creature" on a group of attackers is one less than their number. "Whenever a
//! creature enters, destroy all other creatures that share a color with it" spares the creature that entered.

use serde_json::{Value, json};

use crate::ability::Ability;

/// `ability` with each "other" of a group of permanents as the object or the kind its text leaves out, when it has one.
pub(super) fn others(ability: &Ability) -> Option<Ability> {
    let spares = match ability {
        Ability::Spell { .. } => in_spell,
        Ability::Triggered { .. } => as_it_enters,
        _ => return None,
    };
    let mut rules = serde_json::to_value(ability).ok()?;
    let changed = spares(rules.as_object_mut()?.values_mut().next()?);
    changed.then(|| serde_json::from_value(rules).ok())?
}

/// The effects of the spell `body`: a group after a group of one subtype, and a count of the others of its own group.
fn in_spell(body: &mut Value) -> bool {
    let mut named: Option<Value> = None;
    let mut changed = false;
    for effect in listed(body, "/effects") {
        let Some(continuous) = effect.get_mut("Continuous") else {
            continue;
        };
        let affected = continuous.pointer_mut("/affected/Each");
        if let Some(group) = affected.and_then(Value::as_array_mut) {
            let subtype = group
                .iter()
                .find(|pred| pred.get("Subtype").is_some())
                .cloned();
            if let Some(kind) = &named {
                changed |= swap_other(group, &json!({ "Not": kind }));
            }
            named = subtype.or(named);
            let attackers = group.iter().any(|pred| pred == "Attacking");
            for changes in listed(continuous, "/mods") {
                let Some(size) = changes.get_mut("ModifyPT") else {
                    continue;
                };
                for stat in ["power", "toughness"] {
                    if attackers
                        && let Some(value) = size.get_mut(stat)
                        && let Some(count) = one_less(value)
                    {
                        *value = count;
                        changed = true;
                    }
                }
            }
        }
    }
    changed
}

/// "Each other attacking creature" counted for an attacking creature: all of them but one.
fn one_less(count: &Value) -> Option<Value> {
    let mut counted = count.get("Count")?.as_array()?.clone();
    let all = counted.len();
    counted.retain(|pred| pred != "Other");
    let attackers = counted.iter().any(|pred| pred == "Attacking");
    (attackers && counted.len() < all).then(|| json!({ "Sum": [{ "Count": counted }, -1] }))
}

/// The groups of the trigger `body` that share a color with the object that enters: that object is not among them, unless
/// the trigger watches the source alone.
fn as_it_enters(body: &mut Value) -> bool {
    let enters = &body["when"]["ZoneChange"];
    if enters["to"] != "Battlefield" || !enters["what"].is_array() {
        return false;
    }
    let mut changed = false;
    for effect in listed(body, "/effects") {
        let group = effect.pointer_mut("/Destroy/what/Each");
        let Some(group) = group.and_then(Value::as_array_mut) else {
            continue;
        };
        if group.contains(&json!({ "SharesColor": "Triggering" })) {
            changed |= swap_other(group, &json!({ "Not": { "Is": "Triggering" } }));
        }
    }
    changed
}

/// The other printed wording of `texts`: after "Zombies you control get ...", "non-Zombie creatures you control" are printed
/// "other creatures you control".
pub(super) fn variants(texts: &[String]) -> Vec<String> {
    let other = |text: &String| {
        let (first, rest) = text.split_once(". Non-")?;
        let (kind, rest) = rest.split_once(" creatures you control ")?;
        (first.starts_with(kind) && first.contains("s you control "))
            .then(|| format!("{first}. Other creatures you control {rest}"))
    };
    texts.iter().filter_map(other).collect()
}

/// The items of the list `path` points at in `body`, none when it holds no list there.
fn listed<'a>(body: &'a mut Value, path: &str) -> impl Iterator<Item = &'a mut Value> {
    let list = body.pointer_mut(path).and_then(Value::as_array_mut);
    list.into_iter().flatten()
}

/// Puts `spared` in the place of "other" in `group`.
fn swap_other(group: &mut [Value], spared: &Value) -> bool {
    let other = group.iter_mut().find(|pred| **pred == "Other");
    other.map(|pred| *pred = spared.clone()).is_some()
}

#[cfg(test)]
mod tests {
    //! Goal: "other" in a spell or in a trigger on another permanent names what the text left out, and the "other" of a permanent's own ability stays.

    use rstest::rstest;

    use super::*;

    #[rstest]
    #[case::the_rest_of_a_kind(
        r#"{"Spell":{"effects":[{"Continuous":{"affected":{"Each":[{"Subtype":"Zombie"}]},"mods":[{"ModifyPT":{"power":2,"toughness":1}}],"duration":"UntilEndOfTurn"}},{"Continuous":{"affected":{"Each":[{"Type":"Creature"},"Other"]},"mods":[{"ModifyPT":{"power":1,"toughness":1}}],"duration":"UntilEndOfTurn"}}]}}"#,
        Some(r#"[{"Type":"Creature"},{"Not":{"Subtype":"Zombie"}}]"#)
    )]
    #[case::the_other_attackers(
        r#"{"Spell":{"effects":[{"Continuous":{"affected":{"Each":[{"Type":"Creature"},"Attacking"]},"mods":[{"ModifyPT":{"power":{"Count":[{"Type":"Creature"},"Attacking","Other"]},"toughness":0}}],"duration":"UntilEndOfTurn"}}]}}"#,
        Some(r#"{"Sum":[{"Count":[{"Type":"Creature"},"Attacking"]},-1]}"#)
    )]
    #[case::what_entered(
        r#"{"Triggered":{"when":{"ZoneChange":{"what":[{"Type":"Creature"}],"to":"Battlefield"}},"effects":[{"Destroy":{"what":{"Each":["Other",{"SharesColor":"Triggering"}]}}}]}}"#,
        Some(r#"[{"Not":{"Is":"Triggering"}},{"SharesColor":"Triggering"}]"#)
    )]
    #[case::its_own_others(
        r#"{"Triggered":{"when":{"ZoneChange":{"what":[{"Type":"Creature"}],"to":"Battlefield"}},"effects":[{"Destroy":{"what":{"Each":["Other",{"Type":"Creature"}]}}}]}}"#,
        None
    )]
    #[case::no_kind_before(
        r#"{"Spell":{"effects":[{"Continuous":{"affected":{"Each":[{"Type":"Creature"},"Other"]},"mods":[{"ModifyPT":{"power":1,"toughness":1}}],"duration":"UntilEndOfTurn"}}]}}"#,
        None
    )]
    #[case::effects_of_a_word(
        r#"{"Triggered":{"when":{"ZoneChange":{"what":["This"],"to":"Battlefield"}},"effects":["EndTurn",{"Destroy":{"what":"This"}}]}}"#,
        None
    )]
    #[case::a_spell_on_one(
        r#"{"Spell":{"effects":["EndTurn",{"Continuous":{"affected":"This","mods":[{"AddKeyword":"Haste"}],"duration":"UntilEndOfTurn"}}]}}"#,
        None
    )]
    fn other_is_what_the_text_left_out(#[case] read: &str, #[case] holds: Option<&str>) {
        let ability: Ability = serde_json::from_str(read).unwrap();
        let made = others(&ability).map(|made| serde_json::to_string(&made).unwrap());
        assert_eq!(made.is_some(), holds.is_some(), "{made:?}");
        if let (Some(made), Some(holds)) = (made, holds) {
            assert!(made.contains(holds), "{made}");
            assert!(!made.contains("\"Other\""), "{made}");
        }
    }
    #[rstest]
    #[case::the_kind_before(
        "Zombies you control get +2/+1. Non-Zombie creatures you control get +1/+1.",
        Some("Zombies you control get +2/+1. Other creatures you control get +1/+1.")
    )]
    #[case::another_kind(
        "Elves you control get +2/+1. Non-Zombie creatures you control get +1/+1.",
        None
    )]
    #[case::nothing_before("Non-Zombie creatures you control get +1/+1.", None)]
    fn the_rest_of_a_kind_is_also_printed_as_the_others(
        #[case] text: &str,
        #[case] printed: Option<&str>,
    ) {
        let made = variants(&[text.to_owned()]);
        assert_eq!(made.first().map(String::as_str), printed);
    }
}
