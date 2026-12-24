//! Goal: a base size a step sets is read with "become" as with "has": numbers, the size of another object, a count and a
//! sum; what is dealt damage is "it" in the steps; another size, object, half of the size or duration, and a change left unsaid, is refused.
use rstest::rstest;

use super::*;
use crate::ability::Ability;

/// The ability of a JSON text.
fn ability(json: &str) -> Ability {
    serde_json::from_str(json).unwrap_or_else(|error| panic!("{error}: {json}"))
}

/// Whether a writer of whole abilities or the walk along the clause says it.
fn says(json: &str, clause: &str) -> bool {
    let ability = ability(json);
    clx_says(&ability, clause)
        || written_variants(&ability)
            .iter()
            .any(|wording| same_text(wording, clause))
}

#[rstest]
#[case::numbers(
    r#"{"Triggered":{"when":{"ZoneChange":{"what":[{"Type":"Land"},{"ControlledBy":"You"}],"to":"Battlefield"}},"effects":[{"May":{"effects":[{"Continuous":{"affected":"This","mods":[{"SetPT":{"power":4,"toughness":2}}],"duration":"UntilEndOfTurn"}}]}}]}}"#,
    "Whenever a land you control enters, you may have this creature's base power and toughness become 4/2 until end of turn.",
    &[("4/2", "2/4"), ("base power and toughness", "base power"), ("base ", ""), (" until end of turn", ""), ("until end of turn", "until your next turn"), ("you may have this creature's", "this creature's"), ("this creature's base", "that land's base")],
    &[(r#""power":4"#, r#""power":3"#), ("UntilEndOfTurn", "Forever"), (r#""affected":"This""#, r#""affected":"Triggering""#), (r#"{"SetPT":{"power":4,"toughness":2}}"#, r#"{"ModifyPT":{"power":4,"toughness":2}}"#)],
)]
#[case::the_size_of_the_object_of_the_event(
    r#"{"Triggered":{"when":{"ZoneChange":{"what":[{"Type":"Creature"},"Other","Colorless",{"ControlledBy":"You"}],"to":"Battlefield"}},"effects":[{"May":{"effects":[{"Continuous":{"affected":"This","mods":[{"SetPT":{"power":{"Stat":{"of":"Triggering","stat":"Power"}},"toughness":{"Stat":{"of":"Triggering","stat":"Toughness"}}}}],"duration":"UntilEndOfTurn"}}]}}]}}"#,
    "Whenever another colorless creature you control enters, you may have this creature's base power and toughness become equal to that creature's power and toughness until end of turn.",
    &[("that creature's power and toughness", "that creature's power"), ("this creature's base power and toughness", "that creature's base power and toughness"), ("become equal to that creature's", "become equal to ~'s"), ("base power and toughness", "base toughness")],
    &[(r#""stat":"Toughness""#, r#""stat":"Power""#), (r#"{"of":"Triggering","stat":"Power"}"#, r#"{"of":"This","stat":"Power"}"#), ("UntilEndOfTurn", "UntilYourNextTurn")],
)]
#[case::the_size_of_the_card_for_a_target(
    r#"{"Triggered":{"when":{"Attacks":{"what":["This"]}},"targets":[{"what":{"Object":[{"Type":"Creature"},"Other",{"ControlledBy":"You"}]},"bounds":{"min":0,"max":1}}],"effects":[{"Continuous":{"affected":{"Target":0},"mods":[{"SetPT":{"power":{"Stat":{"of":"This","stat":"Power"}},"toughness":{"Stat":{"of":"This","stat":"Toughness"}}}}],"duration":"UntilEndOfTurn"}}]}}"#,
    "Whenever ~ attacks, choose up to one other target creature you control. Its base power and toughness become equal to ~'s power and toughness until end of turn.",
    &[("up to one other", "another"), ("Its base", "~'s base"), ("equal to ~'s", "equal to its")],
    &[(r#""affected":{"Target":0}"#, r#""affected":"This""#), (r#""min":0,"#, "")],
)]
#[case::one_half_equal_to_a_count_with_the_time_first(
    r#"{"Activated":{"cost":"{3}","effects":[{"Continuous":{"affected":"This","mods":[{"SetPower":{"Count":[{"Subtype":"Town"},{"ControlledBy":"You"}]}}],"duration":"UntilEndOfTurn"}}]}}"#,
    "{3}: Until end of turn, this creature's base power becomes equal to the number of Towns you control.",
    &[("base power", "base toughness"), ("base power", "base power and toughness"), ("becomes equal to", "becomes"), ("Towns you control", "Towns"), ("Until end of turn, this", "This")],
    &[("SetPower", "SetToughness"), (r#",{"ControlledBy":"You"}"#, ""), ("UntilEndOfTurn", "Forever")],
)]
#[case::one_half_of_a_target_for_good(
    r#"{"Activated":{"cost":"{1}{U}","targets":[{"what":{"Object":[{"Type":"Creature"}]}}],"effects":[{"Continuous":{"affected":"This","mods":[{"SetPower":{"Stat":{"of":{"Target":0},"stat":"Power"}}}],"duration":"Forever"}}]}}"#,
    "{1}{U}: This creature's base power becomes equal to target creature's power.",
    &[("creature's power.", "creature's toughness."), ("power.", "power until end of turn."), ("target creature's", "target creature you control's")],
    &[("Forever", "UntilEndOfTurn"), (r#""stat":"Power""#, r#""stat":"Toughness""#)],
)]
#[case::a_sum_for_good(
    r#"{"Triggered":{"when":{"StepBegins":{"step":"Upkeep","whose":"You"}},"effects":[{"Continuous":{"affected":"This","mods":[{"SetToughness":{"Sum":[{"Count":[{"Type":"Creature"},{"OwnedBy":"You"},{"In":"Graveyard"}]},1]}}],"duration":"Forever"}}]}}"#,
    "At the beginning of your upkeep, this creature's base toughness becomes equal to 1 plus the number of creature cards in your graveyard.",
    &[("1 plus ", ""), ("1 plus", "2 plus"), ("creature cards", "cards"), ("base toughness", "base power")],
    &[(",1]", ",2]"), ("SetToughness", "SetPower")],
)]
#[case::a_sum_without_equal_to(
    r#"{"Activated":{"cost":"{1}","condition":{"Matches":{"subject":"This","selector":["AttackedThisTurn"]}},"limit":"OncePerTurn","effects":[{"May":{"effects":[{"Continuous":{"affected":"This","mods":[{"SetPower":{"Sum":[{"Greatest":{"of":[{"Type":"Creature"},"Other",{"ControlledBy":"You"}],"stat":"Power"}},1]}}],"duration":"UntilEndOfTurn"}}]}}]}}"#,
    "Boast — {1}: You may have ~'s base power become 1 plus the greatest power among other creatures you control until end of turn.",
    &[("1 plus ", ""), ("greatest power", "greatest toughness"), ("other creatures", "creatures"), ("You may have ~'s base power become", "~'s base power becomes")],
    &[(r#""Other","#, ""), (r#""limit":"OncePerTurn","#, "")],
)]
#[case::damage_to_one_of_a_group_and_what_it_does(
    r#"{"Triggered":{"when":{"Batch":{"DealsDamage":{"source":[],"to":{"Each":[{"Subtype":"Dragon"},{"ControlledBy":"You"}]}}}},"targets":[{"what":{"Either":["Player",{"Object":[{"AnyOf":[{"Type":"Creature"},{"Type":"Planeswalker"},{"Type":"Battle"}]},{"Not":{"Subtype":"Dragon"}}]}]}}],"effects":[{"DealDamage":{"source":"Triggering","to":{"Target":0},"amount":"Triggering"}}]}}"#,
    "Whenever a Dragon you control is dealt damage, it deals that much damage to any target that isn't a Dragon.",
    &[("it deals", "~ deals"), ("that much", "1"), ("you control is", "is"), (" that isn't a Dragon", ""), ("is dealt damage", "deals damage")],
    &[(r#""source":"Triggering""#, r#""source":"This""#), (r#""source":"Triggering","#, "")],
)]
fn clread12_a_base_size_becomes_what_is_said(
    #[case] json: &str,
    #[case] clause: &str,
    #[case] other_words: &[(&str, &str)],
    #[case] other_rules: &[(&str, &str)],
) {
    assert!(says(json, clause), "{clause}");
    for (said, other) in other_words {
        let changed = clause.replacen(said, other, 1);
        assert_ne!(changed, clause, "{said}");
        assert!(!says(json, &changed), "{changed}");
    }
    for (rule, other) in other_rules {
        let changed = json.replacen(rule, other, 1);
        assert_ne!(changed, json, "{rule}");
        assert!(!says(&changed, clause), "{changed}");
    }
}
