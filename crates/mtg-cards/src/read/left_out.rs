//! What the words of an ability leave out: each part of the rules is taken away once, and where the steps stay as they
//! were the part gets a step of its own. A reader can judge only what the sheet shows, so it shows everything.

use serde_json::{Map, Value};

use super::phrase::Ctx;
use super::{Step, generic, steps};
use crate::ability::Ability;

/// Names a step gives what it finds: another step shows them where it uses them.
const NAMES: [&str; 6] = ["as", "bind", "rest_as", "rest", "exiled_as", "revealed_as"];

/// Every way to take one field or one list entry from the rules, with the words of what goes; `goes` says of each whether
/// the parts inside it are still to be tried.
fn walk(
    value: &Value,
    holder: &str,
    whole: &dyn Fn(Value) -> Value,
    goes: &mut dyn FnMut(String, Value) -> bool,
) {
    match value {
        Value::Object(fields) => {
            for (key, inner) in fields {
                let variant = key.starts_with(|letter: char| letter.is_ascii_uppercase());
                if !variant && !NAMES.contains(&key.as_str()) {
                    let mut without = fields.clone();
                    without.remove(key);
                    let part = Map::from_iter([(key.clone(), inner.clone())]);
                    let part = generic::fields_text(&Ctx::none(), &part);
                    if !goes(
                        format!("{}: {part}", generic::words(holder)),
                        whole(Value::Object(without)),
                    ) {
                        continue;
                    }
                }
                let with = |inner: Value| {
                    let mut with = fields.clone();
                    with.insert(key.clone(), inner);
                    whole(Value::Object(with))
                };
                walk(inner, if variant { key } else { holder }, &with, goes);
            }
        }
        Value::Array(items) => {
            for (at, item) in items.iter().enumerate() {
                let mut without = items.clone();
                without.remove(at);
                let part = generic::text(&Ctx::none(), item);
                if !goes(
                    format!("{}: {part}", generic::words(holder)),
                    whole(Value::Array(without)),
                ) {
                    continue;
                }
                let with = |inner: Value| {
                    let mut with = items.clone();
                    if let Some(place) = with.get_mut(at) {
                        *place = inner;
                    }
                    whole(Value::Array(with))
                };
                walk(item, holder, &with, goes);
            }
        }
        _ => {}
    }
}

/// The parts of `ability` that `shown`, its worded steps, says nothing of: "also: add mana: only ...".
pub(super) fn left_out(ability: &Ability, shown: &[Step]) -> Vec<Step> {
    let Ok(rules) = serde_json::to_value(ability) else {
        return Vec::new();
    };
    let mut out: Vec<Step> = Vec::new();
    walk(&rules, "ability", &|whole| whole, &mut |words, other| {
        // A part the rules cannot do without is seen by what it makes of them.
        let Ok(other) = serde_json::from_value::<Ability>(other) else {
            return true;
        };
        if other == *ability || steps::worded(&other) != shown {
            return true;
        }
        let step = Step::new(0, format!("also: {words}"));
        if !out.contains(&step) {
            out.push(step);
        }
        false
    });
    out
}

#[cfg(test)]
mod tests {
    //! Goal: whatever part of an ability the worded steps say nothing of stands in a step of its own, and a part they do
    //! say stands in none.
    use super::*;
    use rstest::rstest;

    /// The parts of `json` named in a step of their own.
    fn unsaid(json: &str) -> Vec<String> {
        let ability: Ability = serde_json::from_str(json).unwrap();
        steps::ability(&ability)
            .into_iter()
            .filter_map(|step| Some(step.text.strip_prefix("also: ")?.to_owned()))
            .collect()
    }

    #[rstest]
    #[case::a_token(r#"{"Spell":{"effects":[{"CreateToken":{"token":{"Custom":{"name":"Elf","colors":["Green"],"types":["Creature"],"subtypes":["Elf","Warrior"],"power":1,"toughness":1}}}}]}}"#)]
    #[case::mana_for_creatures(r#"{"Activated":{"cost":["Tap"],"effects":[{"AddMana":{"mana":{"Fixed":["Green"]},"only":[{"Spell":{"types":["Creature"]}}],"lasts":"Turn"}}]}}"#)]
    #[case::damage_that_cannot_be_prevented(r#"{"Spell":{"targets":[{"what":"AnyTarget"}],"effects":[{"DealDamage":{"to":{"Target":0},"amount":3,"unpreventable":true}}]}}"#)]
    #[case::who_may_activate(
        r#"{"Activated":{"cost":"{1}","by":"Anyone","effects":[{"Draw":{}}]}}"#
    )]
    #[case::modes_with_costs(r#"{"Spell":{"effects":[{"Modal":{"choose":{"min":1,"max":2},"mode_costs":["{1}","{2}"],"modes":[{"effects":[{"Draw":{}}]},{"effects":[{"Scry":{"count":1}}]}]}}]}}"#)]
    fn the_words_say_every_part(#[case] json: &str) {
        assert_eq!(unsaid(json), Vec::<String>::new());
    }

    #[rstest]
    #[case::the_least_of_a_reduction(
        r#"{"CostModifier":{"applies_to":[{"Type":"Creature"}],"change":"Reduce","mana":"{2}","least":1}}"#,
        "cost modifier: least 1"
    )]
    fn a_part_without_words_has_a_step(#[case] json: &str, #[case] part: &str) {
        assert_eq!(unsaid(json), [part]);
    }
}
