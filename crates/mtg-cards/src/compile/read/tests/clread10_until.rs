//! Goal: cards exiled until one is found that may be cast are written as printed for each library, head, limit on the mana
//! value and fate of the cards, and a near miss (another fate, another limit, a cost paid, a player who has to, the wrong
//! card cast) is never written so.
use super::*;

const FOUND: &str =
    r#"{"ExileUntil":{"filter":[{"Not":{"Type":"Land"}}],"as":"found","exiled_as":"exiled"}}"#;
const EXILE: &str = "xile cards from the top of your library until you exile a nonland card. You may cast that card without paying its mana cost";

fn written(json: &str) -> Vec<String> {
    written_variants(&serde_json::from_str(json).expect("an ability"))
}

/// A spell that exiles until a nonland card and offers it with these fields, then does these steps.
fn spell(cast: &str, rest: &str) -> Vec<String> {
    written(&format!(
        r#"{{"Spell":{{"effects":[{FOUND},{{"CastFromZone":{{"what":{{"Bound":"found"}}{cast}}}}}{rest}]}}}}"#
    ))
}

const TO_HAND: &str = r#","otherwise":[{"Move":{"what":{"Bound":"found"},"to":"Hand"}}]"#;

/// "a spell with mana value ... N" as the field of the cast.
fn limit(op: &str, to: &str) -> String {
    format!(r#","spell":[{{"Compare":{{"stat":"ManaValue","op":"{op}","to":{to}}}}}]"#)
}

#[rstest]
#[case::any("", "", ".")]
#[case::to_hand("", TO_HAND, ". Otherwise, put it into your hand.")]
#[case::if_not_cast(
    "",
    TO_HAND,
    ". If you don't cast that card this way, put it into your hand."
)]
#[case::eight_or_less(&limit("Le", "8"), "", " if that spell's mana value is 8 or less.")]
#[case::mountains(
    &limit("Lt", r#"{"Count":[{"Subtype":"Mountain"},{"ControlledBy":"You"}]}"#),
    TO_HAND,
    " if the spell's mana value is less than the number of Mountains you control. If you don't, put that card into your hand."
)]
fn the_card_found_may_be_cast(#[case] limit: &str, #[case] fate: &str, #[case] end: &str) {
    let said = spell(&format!(r#","free":true{limit}{fate}"#), "");
    let text = format!("E{EXILE}{end}");
    assert!(said.contains(&text), "{said:?}");
}

#[rstest]
#[case::bound(r#"{"Bound":"exiled"}"#, "Random", true)]
#[case::still_exiled(
    r#"{"Each":[{"Is":{"Bound":"exiled"}},{"In":"Exile"}]}"#,
    "Random",
    true
)]
#[case::the_card_found(r#"{"Bound":"found"}"#, "Random", false)]
#[case::in_any_order(r#"{"Bound":"exiled"}"#, "Chosen", false)]
fn the_rest_goes_to_the_bottom(#[case] what: &str, #[case] order: &str, #[case] is_said: bool) {
    let moved = format!(
        r#",{{"Move":{{"what":{what},"to":{{"Library":{{"place":"Bottom","order":"{order}"}}}}}}}}"#
    );
    let said = spell(r#","free":true"#, &moved);
    for end in [
        "Put the exiled cards not cast this way",
        "Then put the exiled cards that weren't cast this way",
    ] {
        let text = format!("E{EXILE}. {end} on the bottom of your library in a random order.");
        assert_eq!(said.contains(&text), is_said, "{said:?}");
    }
}

/// The head and the end of the ability stay with the sentences.
#[rstest]
#[case::trigger(
    r#""Triggered":{"when":{"DealsDamage":{"source":["This"],"to":"EachPlayer","combat":true}},"#,
    r#""who":"Triggering","#,
    "Whenever ~ deals combat damage to a player, that player exiles cards from the top of their library until they exile a nonland card. You may cast that card without paying its mana cost."
)]
#[case::activated(
    r#""Activated":{"cost":["Tap"],"timing":"Sorcery","#,
    "",
    "{T}: Exile cards from the top of your library until you exile a nonland card. You may cast that card without paying its mana cost. Activate only as a sorcery."
)]
fn an_ability_keeps_its_head_and_its_end(
    #[case] head: &str,
    #[case] who: &str,
    #[case] text: &str,
) {
    let until = FOUND.replacen(r#"{"filter""#, &format!(r#"{{{who}"filter""#), 1);
    let said = written(&format!(
        r#"{{{head}"effects":[{until},{{"CastFromZone":{{"what":{{"Bound":"found"}},"free":true}}}}]}}}}"#
    ));
    assert!(said.iter().any(|one| one == text), "{said:?}");
}

#[rstest]
#[case::its_cost_is_paid("")]
#[case::it_must_be_cast(r#","free":true,"must":true"#)]
#[case::it_is_played(r#","free":true,"play":true"#)]
#[case::another_fate(
    r#","free":true,"otherwise":[{"Move":{"what":{"Bound":"found"},"to":"Graveyard"}}]"#
)]
#[case::another_test(r#","free":true,"spell":[{"Compare":{"stat":"ManaValue","op":"Ge","to":4}}]"#)]
fn a_near_miss_is_not_written_so(#[case] cast: &str) {
    let said = spell(cast, "");
    assert!(!said.iter().any(|text| text.contains(EXILE)), "{said:?}");
}
