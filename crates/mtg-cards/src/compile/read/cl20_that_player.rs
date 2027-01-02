//! "That player" and "they" of a trigger about what a player controls, casts or attacks with: the player of the event
//! (`TriggeringPlayer`), where "its controller" is whoever controls the object as the ability resolves
//! (`ControllerOf` of `Triggering`, CR 608.2h). The writers write one of them; here the other is told apart.

use serde_json::{Value, json};

use crate::ability::Ability;

/// The events about an object that a player does or that happen to what a player controls.
const EVENTS: [&str; 7] = [
    "SpellCast",
    "GroupAttacks",
    "GroupAttacksAt",
    "Clread17GroupAttacksWalker",
    "Unblocked",
    "TappedForMana",
    "ZoneChange",
];

/// The rules of a triggered ability as JSON when its event is one of those: an object that left the battlefield is read as
/// it last was, whichever of the two is asked for.
fn rules(ability: &Ability) -> Option<Value> {
    if !matches!(ability, Ability::Triggered { .. }) {
        return None;
    }
    let rules = serde_json::to_value(ability).ok()?;
    let mut when = rules.pointer("/Triggered/when")?;
    while let Some(inner) = when.get("Batch").or_else(|| when.pointer("/Nth/event")) {
        when = inner;
    }
    let told = EVENTS.iter().any(|event| when.get(*event).is_some())
        && when.pointer("/ZoneChange/from").is_none();
    told.then_some(rules)
}

/// `value` with `one` in the place of `other` wherever it stands.
fn exchanged(value: &Value, other: &Value, one: &Value) -> Value {
    if value == other {
        return one.clone();
    }
    match value {
        Value::Object(fields) => (fields.iter())
            .map(|(key, inner)| (key.clone(), exchanged(inner, other, one)))
            .collect::<serde_json::Map<_, _>>()
            .into(),
        Value::Array(items) => (items.iter())
            .map(|item| exchanged(item, other, one))
            .collect(),
        _ => value.clone(),
    }
}

/// The ability with `one` in the place of `other`, if it has it.
fn with(ability: &Ability, other: &Value, one: &Value) -> Option<Ability> {
    let rules = rules(ability)?;
    let changed = exchanged(&rules, other, one);
    (changed != rules)
        .then(|| serde_json::from_value(changed).ok())
        .flatten()
}

fn event_player() -> Value {
    json!("TriggeringPlayer")
}

fn controller() -> Value {
    json!({ "ControllerOf": "Triggering" })
}

/// Whether a wording names the player of its event again and no controller of the object.
fn names_the_player(text: &str) -> bool {
    let Some((event, acts)) = text.split_once(", ") else {
        return false;
    };
    let words = |text: &str, any: &[&str]| {
        text.split(|letter: char| !letter.is_alphanumeric())
            .any(|word| any.contains(&word))
    };
    words(event, &["player", "opponent", "opponents", "players"])
        && !acts.contains("controller")
        && (acts.contains("that player") || words(acts, &["they"]))
}

/// Adds the wordings of an ability about the player of its event that are written from who controls the object.
pub(super) fn add(ability: &Ability, write: fn(&Ability) -> Vec<String>, texts: &mut Vec<String>) {
    if let Some(as_controller) = with(ability, &event_player(), &controller()) {
        let more = write(&as_controller);
        texts.extend(more.into_iter().filter(|text| names_the_player(text)));
    }
}

/// Whether the text has the source deal damage by its own size ("~ deals damage equal to its power") and the rules take
/// the size of the object of the event.
fn another_size(ability: &Ability, text: &str) -> bool {
    ["power", "toughness"].iter().any(|stat| {
        text.contains(&format!("~ deals damage equal to its {stat}"))
            && serde_json::to_value(ability).is_ok_and(|rules| by_the_event(&rules))
    })
}

/// Whether damage of an amount that is a number of the object of the event is dealt somewhere in the rules.
fn by_the_event(rules: &Value) -> bool {
    let here = rules
        .pointer("/DealDamage/amount/Stat/of")
        .is_some_and(|of| of == "Triggering");
    here || match rules {
        Value::Object(fields) => fields.values().any(by_the_event),
        Value::Array(items) => items.iter().any(by_the_event),
        _ => false,
    }
}

/// Drops the wordings that name the player of the event from an ability that asks who controls the object now, and those
/// that name the source's own size where the rules take another's.
pub(super) fn keep(ability: &Ability, texts: &mut Vec<String>) {
    texts.retain(|text| !another_size(ability, text));
    if with(ability, &controller(), &event_player()).is_some() {
        texts.retain(|text| !names_the_player(text));
    }
}

/// Whether the text names the player of the event and the ability asks who controls the object now, or the text names the
/// source's own size and the ability takes that of the object of the event.
pub(super) fn other_player(ability: &Ability, text: &str) -> bool {
    another_size(ability, text)
        || names_the_player(text) && with(ability, &controller(), &event_player()).is_some()
}

/// The ability as the writers write it, for a text that names the player of its event.
pub(super) fn as_controller(ability: &Ability, text: &str) -> Option<Ability> {
    names_the_player(text)
        .then(|| with(ability, &event_player(), &controller()))
        .flatten()
}

/// The ability read from `text`, about the player of its event where the words name that player.
pub(super) fn read(text: &str, ability: Ability) -> Ability {
    if !names_the_player(text) {
        return ability;
    }
    with(&ability, &controller(), &event_player()).unwrap_or(ability)
}

#[cfg(test)]
mod tests {
    //! Goal: "that player" is the player of the event and "its controller" who controls the object, both when a text is read
    //! and when rules are written, for every event about an object of a player's.
    #![allow(clippy::unwrap_used, clippy::expect_used)]
    use rstest::rstest;

    use super::*;
    use crate::compile::{clx_walk, written_variants};

    const PLAYER: &str = r#""TriggeringPlayer""#;
    const CONTROLLER: &str = r#"{"ControllerOf":"Triggering"}"#;

    #[rstest]
    #[case::enters(
        r#"{"ZoneChange":{"what":[{"Type":"Land"},{"ControlledBy":"Opponents"}],"to":"Battlefield"}}"#,
        r#"{"LoseLife":{"who":$,"amount":1}}"#,
        PLAYER,
        "Whenever a land an opponent controls enters, that player loses 1 life."
    )]
    #[case::a_land_enters(
        r#"{"ZoneChange":{"what":[{"Type":"Land"}],"to":"Battlefield"}}"#,
        r#"{"DealDamage":{"to":$,"amount":2}}"#,
        CONTROLLER,
        "Whenever a land enters, ~ deals 2 damage to that land's controller."
    )]
    #[case::casts(
        r#"{"SpellCast":{"by":"Opponents"}}"#,
        r#"{"LoseLife":{"who":$,"amount":1}}"#,
        PLAYER,
        "Whenever an opponent casts a spell, that player loses 1 life."
    )]
    fn the_words_and_the_rules_name_the_same_player(
        #[case] when: &str,
        #[case] act: &str,
        #[case] who: &str,
        #[case] text: &str,
    ) {
        let made = |who: &str| -> Ability {
            let act = act.replace('$', who);
            serde_json::from_str(&format!(
                r#"{{"Triggered":{{"when":{when},"effects":[{act}]}}}}"#
            ))
            .unwrap()
        };
        let other = if who == PLAYER { CONTROLLER } else { PLAYER };
        assert!(
            written_variants(&made(who)).iter().any(|one| one == text),
            "{:?}",
            written_variants(&made(who))
        );
        assert!(!written_variants(&made(other)).iter().any(|one| one == text));
        assert_eq!(read(text, made(CONTROLLER)), made(who));
        // The walk says "each of that player's opponents" and the like, which no writer does.
        assert!(clx_walk(&made(who), text).0);
        assert!(!clx_walk(&made(other), text).0);
    }

    /// "~ deals damage equal to its power" is the size of the source, never that of what the event names.
    #[rstest]
    fn the_source_deals_damage_by_its_own_size(
        #[values("Power", "Toughness")] stat: &str,
        #[values(
            r#"{"SpellCast":{"by":"Opponents"}}"#,
            r#"{"ZoneChange":{"what":[{"Type":"Creature"},{"ControlledBy":"Opponents"}],"to":"Battlefield"}}"#
        )]
        when: &str,
    ) {
        let made = |of: &str| -> Ability {
            serde_json::from_str(&format!(
                r#"{{"Triggered":{{"when":{when},"effects":[{{"DealDamage":{{"source":"This","to":"TriggeringPlayer","amount":{{"Stat":{{"of":"{of}","stat":"{stat}"}}}}}}}}]}}}}"#
            ))
            .unwrap()
        };
        let own = format!("~ deals damage equal to its {}", stat.to_lowercase());
        let says = |of: &str| {
            let texts = written_variants(&made(of));
            texts.iter().any(|text| text.contains(&own))
        };
        assert!(says("This"));
        assert!(!says("Triggering"));
    }
}
