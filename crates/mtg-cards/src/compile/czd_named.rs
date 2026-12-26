//! czd: a card named inside the ability it gives to another ("equipped creature has \"{T}, Sacrifice Blazing Torch: ...\""):
//! the name is the card that gives the ability, "this creature" the one that has it, and the readers know the second alone.

use serde_json::{Value, json};

use crate::ability::Ability;

/// Whether the ability gives another object a quoted ability that names the card, and the reading does not say so.
pub(super) fn mistaken(text: &str, ability: &Ability) -> bool {
    if !matches!(ability, Ability::Static { .. }) || !named_in_quotes(text) {
        return false;
    }
    serde_json::to_string(ability).is_ok_and(|rules| {
        rules.contains(r#""GrantAbility""#)
            && !rules.contains(r#""Granter""#)
            && !rules.contains(r#""affected":"This""#)
    })
}

/// The mistaken reading with the giver in the places its name stands, for the two things said of it: it is sacrificed
/// ("Sacrifice ~") and it deals damage ("~ deals"). `None` when the quotes name it in another way, or say either thing of
/// the bearer too, as the rules do not tell the two apart.
pub(super) fn said_of_the_giver(text: &str, ability: &Ability) -> Option<Ability> {
    let quotes: String = quotes_of(text).collect::<Vec<_>>().join(" ").to_lowercase();
    let sacrificed = quotes.matches("sacrifice ~").count();
    let deals = quotes.matches("~ deals").count();
    // The name in "sacrifice ~: ~ deals" stands twice, once for each.
    if sacrificed + deals != quotes.matches('~').count()
        || quotes.contains("sacrifice this")
        || quotes.contains("sacrifice it")
        || (deals > 0 && (quotes.contains("this creature deals") || quotes.contains("it deals")))
    {
        return None;
    }
    let mut value = serde_json::to_value(ability).ok()?;
    let mut found = Found::default();
    in_granted(&mut value, &mut |granted| found.name(granted, deals > 0));
    (found.sacrificed == sacrificed && found.dealt == deals)
        .then(|| serde_json::from_value(value).ok())?
}

/// How often the giver was put into a granted ability.
#[derive(Default)]
struct Found {
    sacrificed: usize,
    dealt: usize,
}

impl Found {
    /// Puts the giver where the rules sacrifice the bearer and, with `deals`, where they let it deal damage.
    fn name(&mut self, value: &mut Value, deals: bool) {
        let itself = json!({ "Sacrifice": { "filter": ["This"] } });
        if *value == json!("SacrificeSelf") || *value == itself {
            *value = json!({ "Sacrifice": { "filter": [{ "Is": "Granter" }] } });
            self.sacrificed += 1;
            return;
        }
        match value {
            Value::Object(map) => {
                if let Some(Value::Object(damage)) = map.get_mut("DealDamage")
                    && deals
                    && !damage.contains_key("source")
                {
                    damage.insert("source".to_owned(), json!("Granter"));
                    self.dealt += 1;
                }
                for inner in map.values_mut() {
                    self.name(inner, deals);
                }
            }
            Value::Array(items) => {
                for inner in items {
                    self.name(inner, deals);
                }
            }
            _ => {}
        }
    }
}

/// Calls `change` with every granted ability in the rules.
fn in_granted(value: &mut Value, change: &mut impl FnMut(&mut Value)) {
    match value {
        Value::Object(map) => {
            for (key, inner) in map.iter_mut() {
                if key == "GrantAbility" {
                    change(inner);
                } else {
                    in_granted(inner, change);
                }
            }
        }
        Value::Array(items) => {
            for inner in items {
                in_granted(inner, change);
            }
        }
        _ => {}
    }
}

/// What stands inside the pairs of quotes.
fn quotes_of(text: &str) -> impl Iterator<Item = &str> {
    text.split(['"', '\u{201c}', '\u{201d}']).skip(1).step_by(2)
}

/// Whether the card's name stands inside a pair of quotes, other than as the name of a card or in "unattach ~", which
/// the attached card alone can be told to do.
fn named_in_quotes(text: &str) -> bool {
    quotes_of(text).any(|quote| {
        quote.match_indices('~').any(|(at, _)| {
            let before = quote[..at].trim_end().to_lowercase();
            !before.ends_with("named") && !before.ends_with("unattach")
        })
    })
}

#[cfg(test)]
mod tests {
    //! Goal: a granted ability that names its granter is never read as one about the creature that has it, while "this
    //! creature", a card's own ability and a card merely named stay read.

    use rstest::rstest;

    use super::*;
    use crate::compile::ClauseKind;

    #[rstest]
    #[case::granter(
        "Equipped creature has \"{T}, Sacrifice ~: ~ deals 2 damage to any target.\"",
        true
    )]
    #[case::counter_on_the_granter(
        "Equipped creature has \"{T}: Put a charge counter on ~.\"",
        true
    )]
    #[case::bearer(
        "Equipped creature has \"{T}, Sacrifice this creature: Draw a card.\"",
        false
    )]
    #[case::outside(
        "As long as ~ is tapped, equipped creature has \"{T}: Draw a card.\"",
        false
    )]
    #[case::unattached(
        "Equipped creature has \"{T}, Unattach ~: Tap target creature.\"",
        false
    )]
    #[case::a_name_searched_for(
        "Creatures you control have \"{T}: Return a card named ~ to your hand.\"",
        false
    )]
    fn the_name_in_quotes_is_the_granter(#[case] text: &str, #[case] expected: bool) {
        assert_eq!(named_in_quotes(text), expected);
    }

    #[rstest]
    #[case::attached("\"Attached\"", "", true)]
    #[case::itself("\"This\"", "", false)]
    #[case::said("\"Attached\"", r#","source":"Granter""#, false)]
    fn only_another_object_is_mistaken(
        #[case] affected: &str,
        #[case] source: &str,
        #[case] expected: bool,
    ) {
        let ability: Ability = serde_json::from_str(&format!(
            r#"{{"Static":{{"affected":{affected},"mods":[{{"GrantAbility":{{"Activated":{{"cost":["Tap"],"targets":[{{"what":"AnyTarget"}}],"effects":[{{"DealDamage":{{"to":{{"Target":0}},"amount":2{source}}}}}]}}}}}}]}}}}"#
        ))
        .unwrap();
        let text = "Equipped creature has \"{T}: ~ deals 2 damage to any target.\"";
        assert_eq!(mistaken(text, &ability), expected);
    }

    const GIVER: &str = r#"{"Sacrifice":{"filter":[{"Is":"Granter"}]}}"#;

    /// The rules of a clause of an Equipment as the compiler reads it, `None` when it leaves it to the table.
    fn read(granted: &str) -> Option<String> {
        let text = format!("Equipped creature gets +1/+0 and has \"{granted}\"");
        let own = &crate::compile::read::Own::default();
        let ability = crate::compile::read::clause_with(&text, ClauseKind::Static, false, own)?;
        let ability = if mistaken(&text, &ability) {
            said_of_the_giver(&text, &ability)?
        } else {
            ability
        };
        Some(serde_json::to_string(&ability).unwrap())
    }

    #[rstest]
    #[case::cost("{3}, {T}, Sacrifice ~: Destroy target artifact or enchantment.", 1, 0)]
    #[case::cost_and_source("{1}, {T}, Sacrifice ~: ~ deals 3 damage to any target.", 1, 1)]
    #[case::source_alone("{1}, {T}: ~ deals 3 damage to any target.", 0, 1)]
    #[case::when_you_do(
        "Whenever this creature attacks, you may sacrifice ~. When you do, this creature deals 1 damage to any target.",
        1,
        0
    )]
    #[case::if_you_do(
        "Whenever this creature deals combat damage to a player, you may sacrifice ~. If you do, create a token that's a copy of this creature.",
        1,
        0
    )]
    fn the_giver_is_sacrificed_and_deals(
        #[case] granted: &str,
        #[case] sacrificed: usize,
        #[case] dealt: usize,
    ) {
        let rules = read(granted).unwrap();
        assert_eq!(rules.matches(GIVER).count(), sacrificed, "{rules}");
        assert_eq!(
            rules.matches(r#""source":"Granter""#).count(),
            dealt,
            "{rules}"
        );
        assert!(!rules.contains("SacrificeSelf"), "{rules}");
    }

    #[rstest]
    #[case::both_deal(
        "{T}, Sacrifice ~: ~ deals 2 damage to any target. This creature deals 1 damage to you."
    )]
    #[case::both_go("{T}, Sacrifice ~, Sacrifice this creature: Draw a card.")]
    #[case::said_otherwise("{T}: Put a charge counter on ~.")]
    fn what_the_rules_cannot_tell_apart_stays_unread(#[case] granted: &str) {
        assert_eq!(read(granted), None);
    }

    #[rstest]
    #[case::the_bearer("{T}, Sacrifice this creature: Draw a card.", "SacrificeSelf")]
    fn the_bearer_stays_the_bearer(#[case] granted: &str, #[case] held: &str) {
        let rules = read(granted).unwrap();
        assert!(
            rules.contains(held) && !rules.contains("Granter"),
            "{rules}"
        );
    }
}
