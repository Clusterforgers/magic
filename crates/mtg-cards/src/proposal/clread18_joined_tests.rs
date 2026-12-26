//! Goal: a clause that joins static abilities comes apart into the sentences it means, and one whose condition, number or
//! owner could belong to one part or to all does not.
use rstest::rstest;

use super::*;

#[rstest]
#[case::one_subject(
    "Enchanted land has indestructible and can't be enchanted by other Auras.",
    &["Enchanted land has indestructible.", "Enchanted land can't be enchanted by other Auras."],
)]
#[case::a_condition_ahead(
    "As long as there are seven or more cards in your graveyard, ~ gets +3/+0 and attacks each combat if able.",
    &["As long as there are seven or more cards in your graveyard, ~ gets +3/+0.", "As long as there are seven or more cards in your graveyard, ~ attacks each combat if able."],
)]
#[case::a_pronoun(
    "Enchanted permanent doesn't untap during its controller's untap step and its activated abilities can't be activated.",
    &["Enchanted permanent doesn't untap during its controller's untap step.", "Enchanted permanent's activated abilities can't be activated."],
)]
#[case::two_sentences_of_one_time(
    "During your turn, creatures you control have first strike and equip abilities you activate cost {1} less to activate.",
    &["During your turn, creatures you control have first strike.", "During your turn, equip abilities you activate cost {1} less to activate."],
)]
#[case::two_subjects(
    "During your turn, you and ~ have hexproof.",
    &["During your turn, you have hexproof.", "During your turn, ~ has hexproof."],
)]
#[case::two_groups(
    "Goblins you control and Elementals you control have menace.",
    &["Goblins you control have menace.", "Elementals you control have menace."],
)]
#[case::neither_is_allowed(
    "During your turn, your opponents can't cast spells or activate abilities of artifacts, creatures, or enchantments.",
    &["During your turn, your opponents can't cast spells.", "During your turn, your opponents can't activate abilities of artifacts, creatures, or enchantments."],
)]
#[case::a_condition_each(
    "~ costs {1} less to cast if you control an artifact and {1} less to cast if you control an enchantment.",
    &["~ costs {1} less to cast if you control an artifact.", "~ costs {1} less to cast if you control an enchantment."],
)]
#[case::a_list_of_conditions(
    "~ has trample as long as you control a Beast, gets +1/+1 as long as you control a Goblin, and flying as long as you control a Wizard.",
    &["~ has trample as long as you control a Beast.", "~ gets +1/+1 as long as you control a Goblin.", "~ has flying as long as you control a Wizard."],
)]
#[case::sentences_of_one_subject(
    "Equipped creature gets +1/+1. As long as it's legendary, it gets an additional +2/+2. As long as it's red, it has trample.",
    &["Equipped creature gets +1/+1.", "As long as equipped creature is legendary, it gets an additional +2/+2.", "As long as equipped creature is red, it has trample."],
)]
#[case::also(
    "Creatures you control of the chosen type get +1/+1. As long as you have the city's blessing, they also have vigilance.",
    &["Creatures you control of the chosen type get +1/+1.", "As long as you have the city's blessing, creatures you control of the chosen type also have vigilance."],
)]
#[case::two_permissions(
    "You may look at the top card of your library any time, and you may play lands from the top of your library.",
    &["You may look at the top card of your library any time.", "You may play lands from the top of your library."],
)]
#[case::spared(
    "Prevent all noncombat damage that would be dealt to you and other permanents you control.",
    &["Prevent all noncombat damage that would be dealt to you.", "Prevent all noncombat damage that would be dealt to other permanents you control."],
)]
fn clread18_a_joined_clause_comes_apart(#[case] clause: &str, #[case] parts: &[&str]) {
    let found = joined_parts(clause);
    assert!(
        found.iter().any(|found| found == parts),
        "{clause} came apart as {found:?}"
    );
}

#[rstest]
#[case::one_thing("Enchanted land has indestructible.")]
#[case::a_condition_after("~ gets +1/+1 and has flying as long as you control a Wizard.")]
#[case::a_price_after("~ can't attack and can't block unless you control a Wizard.")]
#[case::a_number_after(
    "~ has trample and gets +X/+0, where X is the number of Skeletons you control."
)]
#[case::whose_the_first_are("Goblins and Elves you control have menace.")]
#[case::the_other_case(
    "Equipped creature has deathtouch during your turn. Otherwise, it has reach."
)]
#[case::one_verb_two_objects("Equipped creature has first strike and vigilance.")]
#[case::shared_condition_in_a_list(
    "~ has flying, haste, and trample as long as you control a Wizard."
)]
#[case::quoted(r#"Enchanted creature has "This creature gets +1/+1 and has flying.""#)]
#[case::neither_with_a_price("Creatures can't attack or block unless their controller pays {2}.")]
fn clread18_a_clause_that_could_mean_two_things_stays_whole(#[case] clause: &str) {
    assert_eq!(joined_parts(clause), Vec::<Vec<String>>::new());
}

#[test]
fn clread18_a_part_is_said_with_as_long_as_and_without_additional() {
    let part = "~ gets an additional +1/+1 if you control a Wizard.";
    assert!(said_alike(part).contains(&"~ gets +1/+1 as long as you control a Wizard.".to_owned()));
    let able = "~ attacks each combat if able.";
    assert_eq!(said_alike(able), [able]);
}
