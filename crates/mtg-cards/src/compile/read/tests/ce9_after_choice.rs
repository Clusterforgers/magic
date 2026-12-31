//! Goal: a step the text sets after "you may" as a sentence of its own is written only for rules that do it either way, also when it is about the target of the choice, and "If you do, A. B" is written for rules that do B outside the payment unless B goes on about what A made or acted on; the wording that joins the steps is written for the rules that do both alone.
use super::*;

/// Whether some wording the checker accepts for the rules is the clause.
fn written(json: &str, clause: &str) -> bool {
    written_variants(&ability(json))
        .iter()
        .any(|wording| same_written_text(wording, clause))
}

const UNTAP: &str = r#"{"Untap":{"what":{"Target":0}}}"#;
const HASTE: &str = r#"{"Continuous":{"affected":{"Target":0},"mods":[{"AddKeyword":"Haste"}],"duration":"UntilEndOfTurn"}}"#;
const DESTROY: &str = r#"{"Destroy":{"what":{"Target":0}}}"#;
const TAP: &str = r#"{"Tap":{"what":{"Target":0}}}"#;
const LIFE: &str = r#"{"GainLife":{"amount":1}}"#;

/// An enters trigger with a target creature and the steps `effects`.
fn enters(effects: &str) -> String {
    format!(
        r#"{{"Triggered":{{"when":{{"ZoneChange":{{"what":["This"],"to":"Battlefield"}}}},"targets":[{{"what":{{"Object":[{{"Type":"Creature"}}]}}}}],"effects":[{effects}]}}}}"#
    )
}

fn may(effects: &str) -> String {
    format!(r#"{{"May":{{"effects":[{effects}]}}}}"#)
}

fn pay(effects: &str) -> String {
    format!(r#"{{"Pay":{{"cost":"{{R}}","paid":[{effects}]}}}}"#)
}

#[rstest]
#[case::about_the_target_of_the_choice(
    may(UNTAP), may(&format!("{UNTAP},{HASTE}")), HASTE,
    "When ~ enters, you may untap target creature. That creature gains haste until end of turn."
)]
#[case::about_the_player(
    may(TAP), may(&format!("{TAP},{LIFE}")), LIFE,
    "When ~ enters, you may tap target creature. You gain 1 life."
)]
#[case::after_a_payment(
    pay(DESTROY), pay(&format!("{DESTROY},{LIFE}")), LIFE,
    "When ~ enters, you may pay {R}. If you do, destroy target creature. You gain 1 life."
)]
fn a_sentence_after_the_choice_is_done_either_way(
    #[case] choice: String,
    #[case] both: String,
    #[case] after: &str,
    #[case] clause: &str,
) {
    assert!(
        written(&enters(&format!("{choice},{after}")), clause),
        "{clause}"
    );
    assert!(!written(&enters(&both), clause), "{clause}");
}

#[rstest]
#[case::a_choice(
    may(&format!("{TAP},{LIFE}")), format!("{},{LIFE}", may(TAP)),
    "When ~ enters, you may tap target creature and gain 1 life."
)]
#[case::a_payment(
    pay(&format!("{DESTROY},{LIFE}")), format!("{},{LIFE}", pay(DESTROY)),
    "When ~ enters, you may pay {R}. If you do, destroy target creature and you gain 1 life."
)]
fn a_step_joined_to_the_choice_is_part_of_it(
    #[case] both: String,
    #[case] apart: String,
    #[case] clause: &str,
) {
    assert!(written(&enters(&both), clause), "{clause}");
    assert!(!written(&enters(&apart), clause), "{clause}");
}

#[test]
fn what_follows_if_you_pay_is_joined_as_after_if_you_do() {
    const UNTAP_ALL: &str =
        r#"{"Untap":{"what":{"Each":[{"Type":"Creature"},{"ControlledBy":"You"}]}}}"#;
    const PHASE: &str = r#"{"AddPhase":{"phases":["Combat"]}}"#;
    let rules = |paid: &str, after: &str| {
        format!(
            r#"{{"Triggered":{{"when":{{"Attacks":{{"what":["This"]}}}},"effects":[{{"PutCounters":{{"on":"You","counter":{{"Other":"energy"}},"count":2}}}},{{"Pay":{{"cost":[{{"PayEnergy":8}}],"paid":[{paid}]}}}}{after}]}}}}"#
        )
    };
    let clause = "Whenever ~ attacks, you get {E}{E}, then you may pay eight {E}. If you pay, untap all creatures you control, and after this phase, there is an additional combat phase.";
    assert!(written(&rules(&format!("{UNTAP_ALL},{PHASE}"), ""), clause));
    assert!(!written(&rules(UNTAP_ALL, &format!(",{PHASE}")), clause));
}

#[test]
fn a_sentence_about_the_card_the_choice_returned_goes_with_it() {
    let both = |change: &str| {
        let effects = may(&format!(
            r#"{{"Move":{{"what":{{"Target":0}},"to":{{"Battlefield":{{}}}}}}}},{change}"#
        ));
        format!(
            r#"{{"Triggered":{{"when":{{"ZoneChange":{{"what":["This"],"to":"Battlefield"}}}},"targets":[{{"what":{{"Object":[{{"Type":"Creature"}},{{"In":"Graveyard"}},{{"OwnedBy":"You"}}]}}}}],"effects":[{effects}]}}}}"#
        )
    };
    let returned = "When ~ enters, you may return target creature card from your graveyard to the battlefield.";
    assert!(written(
        &both(HASTE),
        &format!("{returned} It gains haste until end of turn.")
    ));
    assert!(!written(
        &both(LIFE),
        &format!("{returned} You gain 1 life.")
    ));
}

#[test]
fn a_sentence_about_what_the_payment_untapped_goes_with_it() {
    let both = enters(&pay(&format!("{UNTAP},{HASTE}")));
    assert!(written(
        &both,
        "When ~ enters, you may pay {R}. If you do, untap target creature. That creature gains haste until end of turn."
    ));
}
