//! Two bans one sentence prints (checker only): no spell is cast and no ability of a kind is activated by the same
//! players for as long as the same condition holds, "During your turn, your opponents can't cast spells or activate
//! abilities of artifacts, creatures, or enchantments." and "During combat, players can't cast spells or activate
//! abilities that aren't mana abilities.", with the kind of spell where the ban has one ("instant spells"). The sources are listed in the order they are kept in.

use serde_json::{Value, json};

use crate::ability::Ability;

/// The banned action with whom it is banned for and when, for a prohibition with nothing more to it.
fn ban(ability: &Ability) -> Option<(Value, Value, Value)> {
    let mut value = serde_json::to_value(ability).ok()?;
    let held = value.get_mut("Rule")?.as_object_mut()?;
    let condition = held.remove("condition").unwrap_or(Value::Null);
    let mut rule = held.remove("rule")?;
    let cant = rule.get_mut("Cant")?.as_object_mut()?;
    let (who, action) = (cant.remove("who")?, cant.remove("action")?);
    let alone = held.is_empty() && cant.is_empty();
    alone.then_some((action, who, condition))
}

/// The abilities of the ban: of every source without the mana abilities, or of permanents of some types.
fn abilities(action: &Value) -> Option<String> {
    let ban = action.get("ActivateKind")?.as_object()?;
    let kind = ban.get("kind")?.as_str()?;
    let Some(sources) = ban.get("sources") else {
        return match kind {
            "Any" => Some("abilities that aren't mana abilities".to_owned()),
            "Every" => Some("abilities".to_owned()),
            _ => None,
        };
    };
    let [only] = sources.as_array()?.as_slice() else {
        return None;
    };
    let types = only
        .get("AnyOf")?
        .as_array()?
        .iter()
        .map(|one| match one.get("Type")?.as_str()? {
            "Artifact" => Some("artifacts"),
            "Creature" => Some("creatures"),
            "Enchantment" => Some("enchantments"),
            "Land" => Some("lands"),
            "Planeswalker" => Some("planeswalkers"),
            _ => None,
        })
        .collect::<Option<Vec<_>>>()?;
    let (last, first) = types.split_last()?;
    if kind != "Every" || first.len() < 2 {
        return None;
    }
    Some(format!("abilities of {}, or {last}", first.join(", ")))
}

/// The spells of the ban: all of them, or those of one card type.
fn spells(action: &Value) -> Option<&'static str> {
    if *action == json!({ "Cast": {} }) {
        return Some("spells");
    }
    [
        ("Artifact", "artifact spells"),
        ("Creature", "creature spells"),
        ("Enchantment", "enchantment spells"),
        ("Instant", "instant spells"),
        ("Planeswalker", "planeswalker spells"),
        ("Sorcery", "sorcery spells"),
    ]
    .into_iter()
    .find(|(kind, _)| *action == json!({ "Cast": { "filter": [{ "Type": kind }] } }))
    .map(|(_, words)| words)
}

/// The wording of a ban on spells and the ban on abilities after it; none for any other two abilities.
pub(super) fn clread17_pair_texts(first: &Ability, second: &Ability) -> Vec<String> {
    let said = || {
        let (cast, who, condition) = ban(first)?;
        let (activate, same_who, same_condition) = ban(second)?;
        if who != same_who || condition != same_condition {
            return None;
        }
        let who = match who.as_str()? {
            "Opponents" => "your opponents",
            "EachPlayer" => "players",
            _ => return None,
        };
        let when = match condition.as_str()? {
            "YourTurn" => "your turn",
            "InCombat" => "combat",
            _ => return None,
        };
        let (spells, abilities) = (spells(&cast)?, abilities(&activate)?);
        Some(format!(
            "During {when}, {who} can't cast {spells} or activate {abilities}."
        ))
    };
    said().into_iter().collect()
}
