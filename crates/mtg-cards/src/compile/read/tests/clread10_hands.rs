//! Goal: a hand looked at and the cards chosen from it are written as printed for every number, kind and fate of the
//! cards, and a near miss (no look, the look at another hand, a choice of the hand's owner, a card drawn by another
//! player or in any case, a step more, fewer cards allowed or not) is never written so.
use super::*;

/// The wordings of a spell with these steps on a target player.
fn wordings(steps: &str) -> Vec<String> {
    let json = format!(r#"{{"Spell":{{"targets":[{{"what":"Player"}}],"effects":[{steps}]}}}}"#);
    written_variants(&serde_json::from_str(&json).expect("an ability"))
}

const LOOK: &str = r#"{"LookAtHand":{"of":{"Target":0}}}"#;
const NONLAND: &str = r#""filter":[{"Not":{"Type":"Land"}}],"#;

/// The step "discard" of the target with these fields.
fn discard(fields: &str) -> String {
    format!(r#"{{"Discard":{{"who":{{"Target":0}},{fields}"by":"You"}}}}"#)
}

/// A choice of cards from the target's hand, with this extra predicate and these bounds.
fn choose(kind: &str, min: u32, max: u32) -> String {
    format!(
        r#"{{"Choose":{{"from":{{"Each":[{kind}{{"In":"Hand"}},{{"OwnedBy":{{"Target":0}}}}]}},"count":{{"min":{min},"max":{max}}},"as":"picked"}}}}"#
    )
}

/// "If you do, they draw": a card for the name, by the player.
fn draws(bound: &str, who: &str) -> String {
    format!(
        r#"{{"If":{{"condition":{{"CountOf":{{"subject":{{"Bound":"{bound}"}},"selector":[],"op":"Ge","right":1}}}},"then":[{{"Draw":{{"who":{who}}}}}]}}}}"#
    )
}

#[rstest]
#[case::one("", "and choose a card from it. That player discards that card.")]
#[case::the_player("", "and choose a card from it. The player discards that card.")]
#[case::two(
    r#""count":2,"#,
    "and choose two cards from it. That player discards those cards."
)]
#[case::x(
    r#""count":"X","#,
    "and choose X cards from it. That player discards those cards."
)]
#[case::up_to_two(
    r#""count":2,"optional":true,"#,
    "and choose up to two cards from it. That player discards those cards."
)]
#[case::may(
    r#""optional":true,"#,
    ". You may choose a card from it. That player discards that card."
)]
#[case::a_kind(
    NONLAND,
    "and choose a nonland card from it. That player discards that card."
)]
fn a_card_chosen_from_a_hand_looked_at_is_discarded(#[case] fields: &str, #[case] rest: &str) {
    let gap = if rest.starts_with('.') { "" } else { " " };
    let text = format!("Look at target player's hand{gap}{rest}");
    let written = wordings(&format!("{LOOK},{}", discard(fields)));
    assert!(written.contains(&text), "{written:?}");
    // Without the look the hand is not looked at.
    let blind = wordings(&discard(fields));
    assert!(
        !blind.iter().any(|said| said.contains("Look at")),
        "{blind:?}"
    );
}

#[rstest]
#[case::one(
    1,
    r#"{"place":"Top"}"#,
    "Look at target player's hand and choose a card from it. Put that card on top of that player's library."
)]
#[case::two(
    2,
    r#"{"place":"Top","order":"Chosen"}"#,
    "Look at target player's hand and choose two cards from it. Put them on top of that player's library in any order."
)]
fn a_card_chosen_from_a_hand_looked_at_goes_on_top(
    #[case] count: u32,
    #[case] place: &str,
    #[case] text: &str,
) {
    let moved = |place: &str| {
        format!(r#"{{"Move":{{"what":{{"Bound":"picked"}},"to":{{"Library":{place}}}}}}}"#)
    };
    let of = |min: u32, place: &str| {
        wordings(&format!(
            "{LOOK},{},{}",
            choose("", min, count),
            moved(place)
        ))
    };
    assert!(of(count, place).iter().any(|said| said == text));
    for near in [of(0, place), of(count, r#"{"place":"Bottom"}"#)] {
        assert!(
            !near.iter().any(|said| said.contains("on top of")),
            "{near:?}"
        );
    }
}

/// "If you do, that player ... that card, then draws a card."
#[rstest]
#[case::exiled(
    r#"{"Exile":{"what":{"Bound":"picked"},"as":"gone"}}"#,
    "exiles that card, then draws a card."
)]
#[case::bottomed(
    r#"{"Reveal":{"what":{"Bound":"picked"}}},{"Move":{"what":{"Bound":"picked"},"to":{"Library":{"place":"Bottom"}},"as":"gone"}}"#,
    "reveals the chosen card, puts it on the bottom of their library, then draws a card."
)]
fn the_owner_draws_for_the_card_chosen(#[case] moved: &str, #[case] end: &str) {
    const THEY: &str = r#"{"Target":0}"#;
    let kind = r#"{"Not":{"Type":"Land"}},"#;
    let of = |min: u32, bound: &str, who: &str, more: &str| {
        wordings(&format!(
            "{LOOK},{},{moved},{}{more}",
            choose(kind, min, 1),
            draws(bound, who)
        ))
    };
    let text = format!(
        "Look at target player's hand. You may choose a nonland card from it. If you do, that player {end}"
    );
    assert!(of(0, "gone", THEY, "").contains(&text));
    for near in [
        of(1, "gone", THEY, ""),
        of(0, "picked", THEY, ""),
        of(0, "gone", r#""You""#, ""),
        of(0, "gone", THEY, r#",{"GainLife":{"amount":1}}"#),
    ] {
        assert!(!near.contains(&text), "{near:?}");
    }
}

#[rstest]
#[case::another_hand(
    r#"{"LookAtHand":{"of":"You"}}"#,
    r#"{"Discard":{"who":{"Target":0},"by":"You"}}"#
)]
#[case::their_own_choice(LOOK, r#"{"Discard":{"who":{"Target":0}}}"#)]
#[case::at_random(LOOK, r#"{"Discard":{"who":{"Target":0},"by":"You","random":true}}"#)]
fn a_near_miss_is_no_choice_from_the_hand(#[case] look: &str, #[case] rest: &str) {
    let written = wordings(&format!("{look},{rest}"));
    assert!(
        !written.iter().any(|said| said.contains("from it")),
        "{written:?}"
    );
}
