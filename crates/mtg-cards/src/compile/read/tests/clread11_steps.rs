//! Goal: a source chosen for a shield that lasts the turn, part of a hand revealed for a discard, a behold cost and a
//! nonland card sought are written as printed, so are an exchange of the source, Equipment attached to up to one target,
//! an upkeep of the source's own mana cost, creatures untapped for a payment each and a creature kept from blocking by
//! numbers, and a near miss of each (another duration, a shield on another source, a whole hand, a player who chooses
//! their own discard, an optional cost said as a required one, one more or one less) is never written so.
use super::*;

/// The wordings of the ability of the JSON.
fn wordings(json: &str) -> Vec<String> {
    written_variants(&serde_json::from_str(json).expect("an ability"))
}

/// A spell that chooses a source among those of the extra kind and makes the shield.
fn shield(kind: &str, targets: &str, when: &str, by: &str, duration: &str) -> String {
    format!(
        r#"{{"Spell":{{{targets}"effects":[{{"Choose":{{"from":{{"Each":[{{"AnyOf":[{{"In":"Battlefield"}},{{"In":"Stack"}},{{"In":"Command"}}]}}{kind}]}},"as":"source"}}}},{{"Shield":{{"when":{{"Damage":{{{when}}}}},"by":{by},"duration":"{duration}"}}}}]}}}}"#
    )
}

const CHOSEN: &str = r#""source":[{"Is":{"Bound":"source"}}]"#;
const TO_YOU: &str = r#""to":"You","source":[{"Is":{"Bound":"source"}}]"#;
const TO_TARGET: &str = r#""to":{"Target":0},"source":[{"Is":{"Bound":"source"}}]"#;
const CREATURE: &str = r#""targets":[{"what":{"Object":[{"Type":"Creature"}]}}],"#;
const PREVENT: &str = r#""Prevent""#;

#[rstest]
#[case::any_damage(
    "",
    "",
    CHOSEN,
    PREVENT,
    "Prevent all damage a source of your choice would deal this turn."
)]
#[case::one_color(
    r#",{"Color":"Red"}"#,
    "",
    CHOSEN,
    PREVENT,
    "Prevent all damage a red source of your choice would deal this turn."
)]
#[case::to_you(
    "",
    "",
    TO_YOU,
    PREVENT,
    "Prevent all damage a source of your choice would deal to you this turn."
)]
#[case::in_the_other_voice(
    "",
    "",
    TO_YOU,
    PREVENT,
    "Prevent all damage that would be dealt to you this turn by a source of your choice."
)]
#[case::the_next_sent_here(
    "",
    "",
    CHOSEN,
    r#"{"Redirect":{"to":"This","next":true}}"#,
    "The next time a source of your choice would deal damage this turn, that damage is dealt to ~ instead."
)]
#[case::the_next_sent_to_you(
    "",
    CREATURE,
    TO_TARGET,
    r#"{"Redirect":{"to":"You","next":true}}"#,
    "The next time a source of your choice would deal damage to target creature this turn, that source deals that damage to you instead."
)]
#[case::all_sent_here(
    "",
    CREATURE,
    TO_TARGET,
    r#"{"Redirect":{"to":"This"}}"#,
    "All damage that would be dealt to target creature this turn by a source of your choice is dealt to ~ instead."
)]
fn a_chosen_source_is_shielded_against(
    #[case] kind: &str,
    #[case] targets: &str,
    #[case] when: &str,
    #[case] by: &str,
    #[case] text: &str,
) {
    let written = wordings(&shield(kind, targets, when, by, "UntilEndOfTurn"));
    assert!(written.iter().any(|said| said == text), "{written:?}");
    // The same shield for good is not one for the turn, and that on every source chooses none.
    let lasting = wordings(&shield(kind, targets, when, by, "Forever"));
    assert!(!lasting.iter().any(|said| said == text), "{lasting:?}");
    let every = wordings(&shield(
        kind,
        targets,
        &when.replace(r#"{"Is":{"Bound":"source"}}"#, r#"{"Color":"Red"}"#),
        by,
        "UntilEndOfTurn",
    ));
    assert!(!every.iter().any(|said| said == text), "{every:?}");
}

#[rstest]
#[case::one_event(r#""PreventNext""#)]
#[case::some_of_it(r#"{"PreventUpTo":3}"#)]
fn a_smaller_shield_does_not_prevent_all(#[case] by: &str) {
    let written = wordings(&shield("", "", TO_YOU, by, "UntilEndOfTurn"));
    assert!(
        written
            .iter()
            .all(|text| !text.contains("revent all damage")),
        "{written:?}"
    );
}

/// A spell that has a target player show this many cards of their hand and discard one.
fn shown(count: &str, by: &str, shown: &str) -> String {
    format!(
        r#"{{"Spell":{{"targets":[{{"what":"Player"}}],"effects":[{{"Choose":{{"who":{{"Target":0}},"from":{{"Each":[{{"In":"Hand"}},{{"OwnedBy":{{"Target":0}}}}]}},"count":{count},"as":"shown"}}}},{{"Reveal":{{"what":{shown}}}}},{{"Discard":{{"who":{{"Target":0}},"filter":[{{"Is":{{"Bound":"shown"}}}}]{by}}}}}]}}}}"#
    )
}

const THREE: &str = r#"{"min":3,"max":3}"#;
const SWAMPS: &str = r#"{"min":{"Count":[{"Subtype":"Swamp"},{"ControlledBy":"You"}]},"max":{"Count":[{"Subtype":"Swamp"},{"ControlledBy":"You"}]}}"#;
const YOU_CHOOSE: &str = r#","by":"You""#;
const SHOWN: &str = r#"{"Bound":"shown"}"#;

#[rstest]
#[case::three(
    THREE,
    "Target player reveals three cards from their hand and you choose one of them. That player discards that card."
)]
#[case::counted(
    SWAMPS,
    "Target player reveals a number of cards from their hand equal to the number of Swamps you control. You choose one of them. That player discards that card."
)]
fn part_of_a_hand_is_revealed_for_a_discard(#[case] count: &str, #[case] text: &str) {
    let written = wordings(&shown(count, YOU_CHOOSE, SHOWN));
    assert!(written.iter().any(|said| said == text), "{written:?}");
}

#[rstest]
#[case::up_to_three(r#"{"min":0,"max":3}"#, YOU_CHOOSE, SHOWN)]
#[case::one_card(r#"{"min":1,"max":1}"#, YOU_CHOOSE, SHOWN)]
#[case::they_choose(THREE, "", SHOWN)]
#[case::the_whole_hand(
    THREE,
    YOU_CHOOSE,
    r#"{"Each":[{"In":"Hand"},{"OwnedBy":{"Target":0}}]}"#
)]
fn another_reveal_is_not_said_so(#[case] count: &str, #[case] by: &str, #[case] seen: &str) {
    let written = wordings(&shown(count, by, seen));
    assert!(
        written
            .iter()
            .all(|text| !text.contains("you choose one of them")),
        "{written:?}"
    );
}

const ELF: &str = r#"{"Behold":{"filter":[{"Subtype":"Elf"}]}}"#;
const EXILED: &str = r#"{"Behold":{"filter":[{"Subtype":"Elf"}],"exile":true}}"#;

#[rstest]
#[case::or_mana(
    r#"{"OneOf":[[{"Behold":{"filter":[{"Subtype":"Elf"}]}}],"{2}"]}"#,
    true,
    "behold an Elf or pay {2}"
)]
#[case::and_exiled(EXILED, true, "behold an Elf and exile it")]
#[case::optional(ELF, false, "you may behold an Elf")]
#[case::three(
    r#"{"Behold":{"filter":[{"Subtype":"Elf"}],"count":3}}"#,
    true,
    "behold three Elves"
)]
fn a_permanent_or_card_is_beheld(#[case] part: &str, #[case] required: bool, #[case] text: &str) {
    let cost = |required: bool| {
        wordings(&format!(
            r#"{{"AdditionalCost":{{"cost":[{part}],"required":{required}}}}}"#
        ))
    };
    let said = |written: &[String]| {
        written
            .iter()
            .any(|said| said.trim_end_matches('.').ends_with(&format!(", {text}")))
    };
    assert!(said(&cost(required)), "{:?}", cost(required));
    assert!(!said(&cost(!required)), "{:?}", cost(!required));
}

#[rstest]
#[case::nonland(r#"{"Not":{"Type":"Land"}}"#, "Seek a nonland card.", true)]
#[case::land(r#"{"Type":"Land"}"#, "Seek a nonland card.", false)]
#[case::nonblack(r#"{"Not":{"Color":"Black"}}"#, "Seek a nonland card.", false)]
fn a_card_that_is_not_a_land_is_sought(
    #[case] filter: &str,
    #[case] text: &str,
    #[case] said: bool,
) {
    let written = wordings(&format!(
        r#"{{"Spell":{{"effects":[{{"Seek":{{"filter":[{filter}]}}}}]}}}}"#
    ));
    assert_eq!(written.iter().any(|w| w == text), said, "{written:?}");
}

/// An upkeep trigger of each player with a choice among tapped creatures and a payment for each.
fn paid_for(count: &str, times: &str, untapped: &str) -> String {
    format!(
        r#"{{"Triggered":{{"when":{{"StepBegins":{{"step":"Upkeep"}}}},"effects":[{{"Choose":{{"who":"Triggering","from":{{"Each":["Tapped",{{"Color":"Blue"}},{{"Type":"Creature"}},{{"ControlledBy":"Triggering"}}]}},"count":{count},"as":"chosen"}}}},{{"Pay":{{"who":"Triggering","cost":"{{4}}"{times},"paid":[{{"Untap":{{"what":{untapped}}}}}]}}}}]}}}}"#
    )
}

const EACH: &str = r#","times":{"CountOf":{"of":{"Bound":"chosen"},"filter":[]}}"#;
const CHOSEN_ONES: &str = r#"{"Bound":"chosen"}"#;
const THEIRS: &str = r#"{"Each":["Tapped",{"ControlledBy":"Triggering"}]}"#;

#[rstest]
#[case::as_printed(r#"{"min":0,"max":null}"#, EACH, CHOSEN_ONES, true)]
#[case::at_least_one(r#"{"min":1,"max":null}"#, EACH, CHOSEN_ONES, false)]
#[case::one_payment(r#"{"min":0,"max":null}"#, "", CHOSEN_ONES, false)]
#[case::all_untapped(r#"{"min":0,"max":null}"#, EACH, THEIRS, false)]
fn creatures_are_untapped_for_a_payment_each(
    #[case] count: &str,
    #[case] times: &str,
    #[case] untapped: &str,
    #[case] said: bool,
) {
    let written = wordings(&paid_for(count, times, untapped));
    let text = "At the beginning of each player's upkeep, that player may choose any number of tapped blue creatures they control and pay {4} for each creature chosen this way. If the player does, untap those creatures.";
    assert_eq!(written.iter().any(|w| w == text), said, "{written:?}");
}

#[rstest]
#[case::for_good(r#"["This",{"Target":0}]"#, "Forever", true)]
#[case::for_the_turn(r#"["This",{"Target":0}]"#, "UntilEndOfTurn", false)]
#[case::of_another(r#"["Attached",{"Target":0}]"#, "Forever", false)]
fn the_source_is_exchanged_for_a_target(
    #[case] what: &str,
    #[case] duration: &str,
    #[case] said: bool,
) {
    let written = wordings(&format!(
        r#"{{"Activated":{{"cost":"{{5}}","targets":[{{"what":{{"Object":[{{"Not":{{"Type":"Land"}}}}]}}}}],"effects":[{{"ExchangeControl":{{"what":{what},"duration":"{duration}"}}}}]}}}}"#
    ));
    let text = "{5}: Exchange control of ~ and target nonland permanent.";
    assert_eq!(written.iter().any(|w| w == text), said, "{written:?}");
}

#[rstest]
#[case::up_to_one(r#","bounds":{"min":0,"max":1}"#, true)]
#[case::one("", false)]
#[case::up_to_two(r#","bounds":{"min":0,"max":2}"#, false)]
fn equipment_is_attached_to_up_to_one_target(#[case] bounds: &str, #[case] said: bool) {
    let written = wordings(&format!(
        r#"{{"Triggered":{{"when":{{"ZoneChange":{{"what":["This"],"to":"Battlefield"}}}},"targets":[{{"what":{{"Object":[{{"Subtype":"Equipment"}},{{"ControlledBy":"You"}}]}}}},{{"what":{{"Object":[{{"Type":"Creature"}},{{"ControlledBy":"You"}}]}}{bounds}}}],"effects":[{{"Attach":{{"what":{{"Target":0}},"to":{{"Target":1}}}}}}]}}}}"#
    ));
    let text = "When ~ enters, attach target Equipment you control to up to one target creature you control.";
    assert_eq!(written.iter().any(|w| w == text), said, "{written:?}");
}

#[rstest]
#[case::its_own_cost(r#"[{"ManaCostOf":"This"}]"#, r#"["This"]"#, true)]
#[case::a_cost_only_keywords_have(r#"["OwnManaCost"]"#, r#"["This"]"#, false)]
#[case::another_cost(r#""{1}""#, r#"["This"]"#, false)]
#[case::another_sacrifice(r#"[{"ManaCostOf":"This"}]"#, r#"[{"Type":"Creature"}]"#, false)]
fn the_source_is_kept_for_its_mana_cost(
    #[case] cost: &str,
    #[case] filter: &str,
    #[case] said: bool,
) {
    let written = wordings(&format!(
        r#"{{"Triggered":{{"when":{{"StepBegins":{{"step":"Upkeep","whose":"You"}}}},"effects":[{{"Pay":{{"cost":{cost},"unpaid":[{{"Sacrifice":{{"filter":{filter}}}}}]}}}}]}}}}"#
    ));
    let text = "At the beginning of your upkeep, sacrifice ~ unless you pay its mana cost.";
    assert_eq!(written.iter().any(|w| w == text), said, "{written:?}");
}

#[rstest]
#[case::as_many("CantBlock", "Ge", "ActivePlayer", true)]
#[case::more_than_you("CantBlock", "Gt", "ActivePlayer", false)]
#[case::any_opponent("CantBlock", "Ge", "Opponents", false)]
#[case::an_attack("CantAttack", "Ge", "ActivePlayer", false)]
fn numbers_keep_a_creature_from_blocking(
    #[case] rule: &str,
    #[case] op: &str,
    #[case] who: &str,
    #[case] said: bool,
) {
    let written = wordings(&format!(
        r#"{{"Static":{{"affected":"This","mods":["{rule}"],"condition":{{"All":[{{"Compare":{{"left":{{"Count":[{{"Type":"Land"}},{{"ControlledBy":"{who}"}}]}},"op":"{op}","right":{{"Count":[{{"Type":"Land"}},{{"ControlledBy":"You"}}]}}}}}},{{"Not":"YourTurn"}}]}}}}}}"#
    ));
    let text = "~ can't block unless you control more lands than attacking player.";
    assert_eq!(written.iter().any(|w| w == text), said, "{written:?}");
}
