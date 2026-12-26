//! czg: "other" on an Aura that enchants a creature ("other creatures you control get -1/-1"): the Aura is no creature, so
//! the word tells the others from the enchanted creature, which its first sentence is about.

use serde_json::{Value, json};

use crate::ability::Ability;

/// The static ability of an Aura with the enchanted creature left out of each group of other creatures. An ability it
/// gives to something is about the bearer and stays as it is.
pub(super) fn beside_the_host(ability: Ability) -> Ability {
    if !matches!(ability, Ability::Static { .. }) {
        return ability;
    }
    let Ok(mut value) = serde_json::to_value(&ability) else {
        return ability;
    };
    if !others(&mut value) {
        return ability;
    }
    serde_json::from_value(value).unwrap_or(ability)
}

/// Rewrites the groups in the value; whether there was one.
fn others(value: &mut Value) -> bool {
    match value {
        Value::Array(items) => {
            let creatures = items.contains(&json!({ "Type": "Creature" }));
            let mut found = false;
            for item in items {
                if creatures && *item == json!("Other") {
                    *item = json!({ "Not": { "Is": "Attached" } });
                    found = true;
                } else {
                    found |= others(item);
                }
            }
            found
        }
        Value::Object(map) => {
            let inner = map.iter_mut().filter(|(key, _)| *key != "GrantAbility");
            inner.fold(false, |found, (_, item)| others(item) || found)
        }
        _ => false,
    }
}

#[cfg(test)]
mod tests {
    //! Goal: a group of other creatures an Aura speaks of leaves out the enchanted creature; other Auras, counters of
    //! another kind, a quoted ability and an ability that is no static one stay as they are.
    use rstest::rstest;

    use super::{Ability, beside_the_host};

    #[rstest]
    #[case::others_you_control(
        r#"{"Static":{"affected":{"Each":[{"Type":"Creature"},{"ControlledBy":"You"},"Other"]},"mods":[{"ModifyPT":{"power":-1,"toughness":-1}}]}}"#,
        r#"{"Static":{"affected":{"Each":[{"Type":"Creature"},{"ControlledBy":"You"},{"Not":{"Is":"Attached"}}]},"mods":[{"ModifyPT":{"power":-1,"toughness":-1}}]}}"#
    )]
    #[case::counted(
        r#"{"Static":{"affected":"Attached","mods":[{"ModifyPT":{"power":{"Count":["Other",{"Type":"Creature"}]},"toughness":0}}]}}"#,
        r#"{"Static":{"affected":"Attached","mods":[{"ModifyPT":{"power":{"Count":[{"Not":{"Is":"Attached"}},{"Type":"Creature"}]},"toughness":0}}]}}"#
    )]
    #[case::other_auras(
        r#"{"Static":{"affected":{"Each":[{"Subtype":"Aura"},"Other"]},"mods":[{"AddKeyword":"Hexproof"}]}}"#,
        r#"{"Static":{"affected":{"Each":[{"Subtype":"Aura"},"Other"]},"mods":[{"AddKeyword":"Hexproof"}]}}"#
    )]
    #[case::of_the_bearer(
        r#"{"Static":{"affected":"Attached","mods":[{"GrantAbility":{"Static":{"affected":{"Each":[{"Type":"Creature"},"Other"]},"mods":[{"AddKeyword":"Haste"}]}}}]}}"#,
        r#"{"Static":{"affected":"Attached","mods":[{"GrantAbility":{"Static":{"affected":{"Each":[{"Type":"Creature"},"Other"]},"mods":[{"AddKeyword":"Haste"}]}}}]}}"#
    )]
    #[case::a_cost(
        r#"{"Activated":{"cost":[{"Sacrifice":{"filter":[{"Type":"Creature"},"Other"]}}],"effects":[{"Draw":{}}]}}"#,
        r#"{"Activated":{"cost":[{"Sacrifice":{"filter":[{"Type":"Creature"},"Other"]}}],"effects":[{"Draw":{}}]}}"#
    )]
    fn other_creatures_are_other_than_the_enchanted_one(#[case] read: &str, #[case] meant: &str) {
        let read: Ability = serde_json::from_str(read).unwrap();
        let meant: Ability = serde_json::from_str(meant).unwrap();
        assert_eq!(beside_the_host(read), meant);
    }
}
