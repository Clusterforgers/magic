//! clread17: permanents that are creatures as big as their mana value for as long as a static ability lasts (checker
//! only): "Each noncreature artifact is an artifact creature with power and toughness each equal to its mana value." and
//! "... is a creature in addition to its other types and has base power and base toughness each equal to its mana
//! value." The group and the condition are said by the writers that know a creature of one fixed size, which stands in.

use serde_json::json;

use super::w4b_stand::{stand, swapped};
use crate::ability::Ability;

/// The words of the creature of a fixed size that stands in.
const FIXED: &str =
    "is a creature with base power and toughness 97/97 in addition to its other types";

/// Adds the wordings of a static ability in one of the shapes.
pub(super) fn add(ability: &Ability, texts: &mut Vec<String>) {
    if !matches!(ability, Ability::Static { .. }) {
        return;
    }
    let mut artifacts = false;
    let size = json!({"Stat": {"of": "Affected", "stat": "ManaValue"}});
    let fixed = stand(ability, |value| {
        let inner = value.get_mut("Static")?;
        let group = inner.pointer("/affected/Each")?.as_array()?;
        artifacts = group.contains(&json!({"Type": "Artifact"}));
        let mods = inner.get_mut("mods")?.as_array_mut()?;
        if mods.len() != 2 || !mods.contains(&json!({"AddType": "Creature"})) {
            return None;
        }
        let set = mods.iter_mut().find_map(|change| change.get_mut("SetPT"))?;
        if *set != json!({"power": size, "toughness": size}) {
            return None;
        }
        *set = json!({"power": 97, "toughness": 97});
        Some(())
    });
    let Some(fixed) = fixed else {
        return;
    };
    let mut swaps = vec![(
        FIXED,
        "is a creature in addition to its other types and has base power and base toughness each equal to its mana value",
    )];
    if artifacts {
        swaps.push((
            FIXED,
            "is an artifact creature with power and toughness each equal to its mana value",
        ));
    }
    for swap in swaps {
        for text in swapped(&fixed, &[swap]) {
            if !texts.contains(&text) {
                texts.push(text);
            }
        }
    }
}
