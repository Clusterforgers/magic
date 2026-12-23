//! What dealt damage to a player and the types a card also has: "Whenever a Sliver deals combat damage to a player, its
//! controller may draw a card." and "~ is also a Cleric, Rogue, Warrior, and Wizard."

use std::collections::BTreeSet;

use mtg_core::card::Subtype;
use serde_json::Value;

use crate::ability::Ability;
use crate::binds::{Objects, binds};
use crate::modify::Modification;
use crate::refs::Ref;
use crate::trigger::TriggerPattern;

/// The land types that are not basic (CR 205.3i).
const NONBASIC_LAND_TYPES: [&str; 12] = [
    "Cave",
    "Desert",
    "Gate",
    "Lair",
    "Locus",
    "Mine",
    "Planet",
    "Power-Plant",
    "Sphere",
    "Tower",
    "Town",
    "Urza's",
];

/// Adds the wordings of a trigger on damage to a player whose steps name the creature that dealt it, and of the types a
/// card has in every zone.
pub(super) fn gf1_wordings(
    ability: &Ability,
    write: fn(&Ability) -> Vec<String>,
    texts: &mut Vec<String>,
) {
    spell_named(ability, texts);
    let more = dealt(ability, write).or_else(|| also(ability).map(|text| vec![text]));
    for text in more.unwrap_or_default() {
        if !texts.contains(&text) {
            texts.push(text);
        }
    }
}

/// "with the same name as that spell" for a trigger on a cast, where the words of the name know no event.
fn spell_named(ability: &Ability, texts: &mut Vec<String>) {
    const NAME: &str = "with the same name as that ";
    if matches!(
        ability,
        Ability::Triggered {
            when: TriggerPattern::SpellCast { .. },
            ..
        }
    ) && serde_json::to_string(ability)
        .is_ok_and(|rules| rules.contains(r#"{"SharesName":"Triggering"}"#))
    {
        let named: Vec<String> = (texts.iter())
            .filter(|text| text.contains(NAME))
            .map(|text| text.replace(&format!("{NAME}creature"), &format!("{NAME}spell")))
            .filter(|text| !texts.contains(text))
            .collect();
        texts.extend(named);
    }
}

/// The steps as they are worded where "that creature" is what the event is about; none that names a player, whom the
/// event is about here.
fn dealt(ability: &Ability, write: fn(&Ability) -> Vec<String>) -> Option<Vec<String>> {
    let Ability::Triggered { when, .. } = ability else {
        return None;
    };
    let events = binds(when);
    if events.is_empty()
        || !(events.iter())
            .all(|event| event.player && event.objects == Objects::Nothing && event.dealer)
    {
        return None;
    }
    let rules = serde_json::to_string(ability).ok()?;
    // One trigger for several creatures says "each of those creatures".
    let batch = rules.contains("\"Batch\"");
    if batch || !rules.contains("\"Dealer\"") || rules.contains("\"Triggering") {
        return None;
    }
    let mut value: Value = serde_json::from_str(&rules).ok()?;
    about_it(&mut value);
    let about: Ability = serde_json::from_value(value).ok()?;
    let mut texts = write(&about);
    texts.retain(|text| {
        // What is no creature or permanent by the event's words is "that source".
        if text.contains(" source ") || text.contains(" an opponent controls deals ") {
            return false;
        }
        let steps = text.split_once(", ").map_or("", |(_, steps)| steps);
        let mut words = steps.split(|c: char| !c.is_alphabetic());
        !words.any(|word| matches!(word, "player" | "opponent"))
    });
    Some(texts)
}

/// Writes `Dealer` as `Triggering`.
fn about_it(rules: &mut Value) {
    match rules {
        Value::String(text) if text == "Dealer" => "Triggering".clone_into(text),
        Value::Array(all) => all.iter_mut().for_each(about_it),
        Value::Object(fields) => fields.values_mut().for_each(about_it),
        _ => {}
    }
}

/// "~ is also a Cleric, Rogue, Warrior, and Wizard." for the subtypes a card gives itself in every zone (CR 604.3).
fn also(ability: &Ability) -> Option<String> {
    let Ability::Static {
        affected: Ref::This,
        mods,
        defining: true,
        condition: None,
        ..
    } = ability
    else {
        return None;
    };
    let kinds: Option<Vec<&Subtype>> = (mods.iter())
        .map(|change| match change {
            Modification::AddSubtype(kind) => Some(kind),
            _ => None,
        })
        .collect();
    let kinds: Vec<String> = kinds?.iter().map(|kind| kind.0.clone()).collect();
    let every: BTreeSet<&str> = kinds.iter().map(String::as_str).collect();
    if every == BTreeSet::from(NONBASIC_LAND_TYPES) {
        return Some("~ is every nonbasic land type.".to_owned());
    }
    let first = kinds.first()?.chars().next()?;
    let article = if "AEIOU".contains(first) { "an" } else { "a" };
    Some(format!("~ is also {article} {}.", listed(&kinds)))
}

/// "Cleric", "Cleric and Rogue" or "Cleric, Rogue, and Wizard".
fn listed(kinds: &[String]) -> String {
    match kinds {
        [one, other] => format!("{one} and {other}"),
        [rest @ .., last] if !rest.is_empty() => format!("{}, and {last}", rest.join(", ")),
        all => all.concat(),
    }
}

#[cfg(test)]
mod tests {
    //! Goal: "its controller" and "it" of a trigger on combat damage to a player are written for the creature that dealt it and for nobody else, and "is also a" for types a card has in every zone alone.
    #![allow(clippy::unwrap_used)]

    use rstest::rstest;

    use crate::ability::Ability;
    use crate::compile::read::render::written_variants;

    fn written(rule: &str) -> Vec<String> {
        written_variants(&serde_json::from_str::<Ability>(rule).unwrap())
    }

    #[rstest]
    #[case::draws(r#"{"May":{"who":{"ControllerOf":"Dealer"},"effects":[{"Draw":{"who":{"ControllerOf":"Dealer"}}}]}}"#, "its controller may draw a card.")]
    #[case::returned(
        r#"{"Move":{"what":"Dealer","to":"Hand"}}"#,
        "return it to its owner's hand."
    )]
    fn the_creature_that_dealt_the_damage(#[case] step: &str, #[case] words: &str) {
        let rule = |step: &str| {
            format!(
                r#"{{"Triggered":{{"when":{{"DealsDamage":{{"source":[{{"Type":"Creature"}}],"to":"EachPlayer","combat":true}}}},"effects":[{step}]}}}}"#
            )
        };
        let text = format!("Whenever a creature deals combat damage to a player, {words}");
        let texts = written(&rule(step));
        assert!(texts.contains(&text), "{texts:?}");
        assert!(
            texts.iter().all(|text| !text.contains(", that player")),
            "{texts:?}"
        );
    }

    #[rstest]
    #[case::a_source(r#"[{"ControlledBy":"Opponents"}]"#, r#""You""#)]
    #[case::any_source("[]", r#""You""#)]
    fn a_source_is_no_creature(#[case] source: &str, #[case] to: &str) {
        let rule = format!(
            r#"{{"Triggered":{{"when":{{"DealsDamage":{{"source":{source},"to":{to}}}}},"effects":[{{"Sacrifice":{{"who":{{"ControllerOf":"Dealer"}},"filter":[]}}}}]}}}}"#
        );
        let texts = written(&rule);
        assert!(
            texts
                .iter()
                .all(|text| !text.contains("source") || !text.contains("its controller")),
            "{texts:?}"
        );
    }

    #[rstest]
    #[case::a_spell(r#"{"SpellCast":{"by":"You"}}"#, true)]
    #[case::a_creature(
        r#"{"ZoneChange":{"what":[{"Type":"Creature"}],"to":"Battlefield"}}"#,
        false
    )]
    fn a_spell_shares_its_name_where_one_is_cast(#[case] when: &str, #[case] spell: bool) {
        let rule = format!(
            r#"{{"Triggered":{{"when":{when},"targets":[{{"what":{{"Object":[{{"In":"Graveyard"}},{{"OwnedBy":"You"}},{{"SharesName":"Triggering"}}]}}}}],"effects":[{{"Move":{{"what":{{"Target":0}},"to":"Hand"}}}}]}}}}"#
        );
        let texts = written(&rule);
        let said = |text: &String| text.contains("with the same name as that spell");
        assert_eq!(texts.iter().any(said), spell, "{texts:?}");
    }

    #[test]
    fn every_nonbasic_land_type() {
        let rule = |kinds: &[&str]| {
            let mods: Vec<String> = (kinds.iter())
                .map(|kind| format!(r#"{{"AddSubtype":"{kind}"}}"#))
                .collect();
            let mods = mods.join(",");
            format!(r#"{{"Static":{{"affected":"This","mods":[{mods}],"defining":true}}}}"#)
        };
        let text = "~ is every nonbasic land type.".to_owned();
        let all = super::NONBASIC_LAND_TYPES;
        assert!(written(&rule(&all)).contains(&text));
        assert!(!written(&rule(&all[1..])).contains(&text));
    }

    #[rstest]
    #[case::defining(r#","defining":true"#, true)]
    #[case::on_the_battlefield_only("", false)]
    fn the_types_a_card_also_has(#[case] defining: &str, #[case] said: bool) {
        let rule = format!(
            r#"{{"Static":{{"affected":"This","mods":[{{"AddSubtype":"Cleric"}},{{"AddSubtype":"Rogue"}},{{"AddSubtype":"Wizard"}}]{defining}}}}}"#
        );
        let text = "~ is also a Cleric, Rogue, and Wizard.".to_owned();
        assert_eq!(written(&rule).contains(&text), said);
    }
}
