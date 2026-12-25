//! czd: a card named inside the ability it gives to another ("equipped creature has \"{T}, Sacrifice Blazing Torch: ...\""):
//! the name is the card that gives the ability, "this creature" the one that has it, and the readers know the second alone.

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

/// Whether the card's name stands inside a pair of quotes, other than as the name of a card or in "unattach ~", which
/// the attached card alone can be told to do.
fn named_in_quotes(text: &str) -> bool {
    text.split(['"', '\u{201c}', '\u{201d}'])
        .skip(1)
        .step_by(2)
        .any(|quote| {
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
}
