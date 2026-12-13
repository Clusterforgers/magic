//! Goal: the modifiers of activated abilities (gn1l) read and write back as the cards print them: a reduction of {1}
//! times "N if a fact holds, else 0" as "costs {N} less to activate if", "Any player may activate this ability but only
//! during their draw step", and a trigger at each player's step naming the active player as "that player"; another amount,
//! fact or verb never reads back as the clause.
use rstest::rstest;

use super::*;

fn reads(json: &str, clause: &str) -> bool {
    let written = written_variants(&ability(json));
    written.iter().any(|wording| same_text(wording, clause))
}

const CROCODILE: &str = r#"{"Activated":{"cost":[{"Mana":"{3}{U}"},{"Changed":{"change":"Reduce","mana":"{1}","per":{"When":{"condition":{"Compare":{"left":{"Distinct":{"of":[{"OwnedBy":"You"},{"In":"Graveyard"}],"stat":"ManaValue"}},"op":"Ge","right":5}},"then":3,"otherwise":0}}}}],"effects":[{"Continuous":{"affected":"This","mods":["CantBeBlocked"],"duration":"UntilEndOfTurn"}}]}}"#;
const TORPEDO: &str = r#"{"Activated":{"cost":[{"Mana":"{6}"},"Tap","SacrificeSelf",{"Changed":{"change":"Reduce","mana":"{1}","per":{"When":{"condition":{"Compare":{"left":{"Tally":{"event":"Attacked","who":"EachPlayer","filter":[{"Subtype":"Spacecraft"},{"ControlledBy":"You"}]}},"op":"Ge","right":1}},"then":3,"otherwise":0}}}}],"targets":[{"what":{"Object":[{"Not":{"Type":"Land"}}]}}],"effects":[{"Destroy":{"what":{"Target":0}}}]}}"#;
const WELL: &str = r#"{"Activated":{"cost":"{2}","condition":{"All":["YourTurn",{"Step":"Draw"}]},"by":"Anyone","effects":[{"Draw":{}}]}}"#;
const CACHE_COUNTERS: &str = r#"{"Triggered":{"when":{"StepBegins":{"step":"End"}},"effects":[{"PutCounters":{"on":"This","counter":"charge","count":{"Count":[{"Type":"Land"},"Untapped",{"ControlledBy":"ActivePlayer"}]}}}]}}"#;
const CACHE_MANA: &str = r#"{"Activated":{"cost":[{"RemoveCounters":{"counter":"charge"}}],"condition":{"All":["YourTurn",{"Not":{"Step":"End"}},{"Not":{"Step":"Cleanup"}}]},"by":"Anyone","effects":[{"AddMana":{"mana":{"Fixed":["Colorless"]}}}]}}"#;

#[rstest]
#[case::sewer_crocodile(
    CROCODILE,
    "{3}{U}: This creature can't be blocked this turn. This ability costs {3} less to activate if there are five or more mana values among cards in your graveyard.",
    true
)]
#[case::thaumaton_torpedo(
    TORPEDO,
    "{6}, {T}, Sacrifice this artifact: Destroy target nonland permanent. This ability costs {3} less to activate if you attacked with a Spacecraft this turn.",
    true
)]
#[case::well_of_knowledge(
    WELL,
    "{2}: Draw a card. Any player may activate this ability but only during their draw step.",
    true
)]
#[case::mana_cache_counters(
    CACHE_COUNTERS,
    "At the beginning of each player's end step, put a charge counter on this enchantment for each untapped land that player controls.",
    true
)]
#[case::mana_cache(
    CACHE_MANA,
    "Remove a charge counter from this enchantment: Add {C}. Any player may activate this ability but only during their turn before the end step.",
    true
)]
#[case::mana_cache_counters_triggering(&CACHE_COUNTERS.replace("ActivePlayer", "Triggering"), "At the beginning of each player's end step, put a charge counter on this enchantment for each untapped land that player controls.", true)]
#[case::another_amount(
    CROCODILE,
    "{3}{U}: This creature can't be blocked this turn. This ability costs {2} less to activate if there are five or more mana values among cards in your graveyard.",
    false
)]
#[case::another_count(
    CROCODILE,
    "{3}{U}: This creature can't be blocked this turn. This ability costs {3} less to activate if there are four or more mana values among cards in your graveyard.",
    false
)]
#[case::more_for_less(
    TORPEDO,
    "{6}, {T}, Sacrifice this artifact: Destroy target nonland permanent. This ability costs {3} more to activate if you attacked with a Spacecraft this turn.",
    false
)]
fn activated_modifiers_write_as_printed(
    #[case] json: &str,
    #[case] clause: &str,
    #[case] expected: bool,
) {
    assert_eq!(
        reads(json, clause),
        expected,
        "{clause}: {:?}",
        written_variants(&ability(json)).first()
    );
}

#[rstest]
#[case::mana_values(
    "{3}{U}: This creature can't be blocked this turn. This ability costs {3} less to activate if there are five or more mana values among cards in your graveyard."
)]
#[case::attacked_with(
    "{6}, {T}, Sacrifice this artifact: Destroy target nonland permanent. This ability costs {3} less to activate if you attacked with a Spacecraft this turn."
)]
#[case::well_of_knowledge_alone("{2}: Draw a card. Activate only during your draw step.")]
#[case::before_the_end_step(
    "{T}: Draw a card. Activate only during your turn before the end step."
)]
fn reductions_read_and_write_back(#[case] text: &str) {
    golden(text, ClauseKind::Activated, false);
}

#[rstest]
#[case::one_mana_value(
    "{3}{U}: Draw a card. This ability costs {3} less to activate if there are one or more mana values among cards in your graveyard."
)]
#[case::attacked_with_a_type(
    "{6}: Draw a card. This ability costs {3} less to activate if you attacked with a creature this turn."
)]
fn a_near_miss_stays_unread(#[case] text: &str) {
    assert_eq!(clause(text, ClauseKind::Activated, false), None, "{text}");
}
