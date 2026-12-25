//! Goal: cards revealed or exiled from the top of a library until one is right are written in the place of a plain step,
//! for you, a target player, the controller of a target and each opponent, whether the cards go to the graveyard, the
//! hand, the battlefield, the bottom or are shuffled in, or may be cast; a near miss (another player who shuffles or
//! casts, another place, another control, a later step that names the card or could mean it) is never written so.
use super::*;

/// The wordings of a spell with the targets and the steps.
fn spell(targets: &str, steps: &str) -> Vec<String> {
    let json = format!(r#"{{"Spell":{{"targets":[{targets}],"effects":[{steps}]}}}}"#);
    written_variants(&serde_json::from_str(&json).expect("a spell"))
}

/// The step that reveals until as many cards of the kind are found.
fn until(who: &str, filter: &str, count: &str) -> String {
    format!(
        r#"{{"RevealUntil":{{"who":{who},"filter":[{filter}],"count":{count},"as":"one","revealed_as":"all"}}}}"#
    )
}

fn moved(name: &str, to: &str) -> String {
    format!(r#"{{"Move":{{"what":{{"Bound":"{name}"}},"to":{to}}}}}"#)
}

fn shuffled(who: &str) -> String {
    format!(r#"{{"Shuffle":{{"who":{who}}}}}"#)
}

const PLAYER: &str = r#"{"what":"Player"}"#;
const CREATURE: &str = r#"{"what":{"Object":[{"Type":"Creature"}]}}"#;
const T: &str = r#"{"Target":0}"#;
const YOU: &str = r#""You""#;
const ITS: &str = r#"{"ControllerOf":{"Target":0}}"#;
const LAND: &str = r#"{"Type":"Land"}"#;
const NONLAND: &str = r#"{"Not":{"Type":"Land"}}"#;
const BEAST: &str = r#"{"Type":"Creature"}"#;
const EXILE: &str = r#"{"Exile":{"what":{"Target":0}}}"#;
const FIELD: &str = r#"{"Battlefield":{}}"#;
const ANY: &str = r#"{"Library":{"place":"Bottom","order":"Chosen"}}"#;
const RANDOM: &str = r#"{"Library":{"place":"Bottom","order":"Random"}}"#;
const GRAVE: &str = r#""Graveyard""#;
const HAND: &str = r#""Hand""#;

#[rstest]
#[case::to_the_graveyard(PLAYER, vec![until(T, LAND, "1"), moved("all", GRAVE)], "Target player reveals cards from the top of their library until they reveal a land card, then puts those cards into their graveyard.")]
#[case::several_in_the_passive(PLAYER, vec![until(T, LAND, "4"), moved("all", GRAVE)], "Target player reveals cards from the top of their library until four land cards are revealed. That player puts all cards revealed this way into their graveyard.")]
#[case::each_opponent("", vec![until(r#""Opponents""#, LAND, "1"), moved("all", GRAVE)], "Each opponent reveals cards from the top of their library until they reveal a land card, then puts those cards into their graveyard.")]
#[case::its_controller_shuffles(CREATURE, vec![EXILE.to_owned(), until(ITS, BEAST, "1"), moved("one", FIELD), moved("all", ANY), shuffled(ITS)], "Exile target creature. Its controller reveals cards from the top of their library until they reveal a creature card. That player puts that card onto the battlefield, then shuffles the rest into their library.")]
#[case::no_step_for_the_bottom(CREATURE, vec![EXILE.to_owned(), until(ITS, BEAST, "1"), moved("one", FIELD), shuffled(ITS)], "Exile target creature. Its controller reveals cards from the top of their library until they reveal a creature card, puts that card onto the battlefield, then shuffles.")]
#[case::yours_to_the_bottom("", vec![until(YOU, NONLAND, "3"), moved("one", HAND), moved("all", ANY)], "Reveal cards from the top of your library until you reveal three nonland cards. Put the nonland cards revealed this way into your hand, then put the rest of the revealed cards on the bottom of your library in any order.")]
#[case::at_random(PLAYER, vec![until(T, BEAST, "1"), moved("one", HAND), moved("all", RANDOM)], "Target player reveals cards from the top of their library until they reveal a creature card. That player puts that card into their hand and the rest on the bottom of their library in a random order.")]
#[case::you_may_put("", vec![until(YOU, BEAST, "1"), format!(r#"{{"May":{{"effects":[{}]}}}}"#, moved("one", FIELD)), moved("all", ANY), shuffled(YOU)], "Reveal cards from the top of your library until you reveal a creature card. You may put that card onto the battlefield. Then shuffle.")]
#[case::exiled_and_cast(PLAYER, vec![format!(r#"{{"ExileUntil":{{"who":{T},"filter":[{NONLAND}],"as":"one","exiled_as":"all"}}}}"#), r#"{"CastFromZone":{"what":{"Bound":"one"},"free":true}}"#.to_owned()], "Target player exiles cards from the top of their library until they exile a nonland card. You may cast that card without paying its mana cost.")]
#[case::cast_this_turn("", vec![until(YOU, NONLAND, "1"), r#"{"Exile":{"what":{"Bound":"one"},"as":"held"}}"#.to_owned(), r#"{"Exile":{"what":{"Bound":"all"}}}"#.to_owned(), r#"{"Rule":{"rule":{"MayCast":{"from":"Exile","only":{"Bound":"held"}}},"duration":"UntilEndOfTurn"}}"#.to_owned()], "Exile cards from the top of your library until you exile a nonland card. You may cast that card this turn.")]
fn the_passage_is_written_as_printed(
    #[case] targets: &str,
    #[case] steps: Vec<String>,
    #[case] printed: &str,
) {
    let found = spell(targets, &steps.join(","));
    assert!(found.contains(&printed.to_owned()), "{found:#?}");
}

#[rstest]
#[case::another_shuffles(CREATURE, vec![until(ITS, BEAST, "1"), moved("one", FIELD), moved("all", ANY), shuffled(YOU)], "then shuffles the rest")]
#[case::under_your_control(PLAYER, vec![until(T, BEAST, "1"), moved("one", r#"{"Battlefield":{"under":"You"}}"#), moved("all", GRAVE)], "puts that card onto the battlefield")]
#[case::tapped(PLAYER, vec![until(T, BEAST, "1"), moved("one", r#"{"Battlefield":{"tapped":true}}"#), moved("all", GRAVE)], "puts that card onto the battlefield")]
#[case::only_the_card_found(PLAYER, vec![until(T, LAND, "1"), moved("one", GRAVE)], "puts those cards into their graveyard")]
#[case::the_order_is_said(PLAYER, vec![until(T, BEAST, "1"), moved("one", HAND), moved("all", RANDOM)], "in any order")]
#[case::a_later_step_names_it(PLAYER, vec![until(T, BEAST, "1"), moved("one", HAND), moved("all", GRAVE), moved("one", FIELD)], "reveals cards from the top")]
#[case::another_may_cast(PLAYER, vec![format!(r#"{{"ExileUntil":{{"who":{T},"filter":[{NONLAND}],"as":"one","exiled_as":"all"}}}}"#), format!(r#"{{"CastFromZone":{{"who":{T},"what":{{"Bound":"one"}},"free":true}}}}"#)], "You may cast that card")]
#[case::not_for_nothing(PLAYER, vec![format!(r#"{{"ExileUntil":{{"who":{T},"filter":[{NONLAND}],"as":"one","exiled_as":"all"}}}}"#), r#"{"CastFromZone":{"what":{"Bound":"one"}}}"#.to_owned()], "without paying")]
#[case::another_creature_is_it(CREATURE, vec![until(ITS, BEAST, "1"), moved("one", FIELD), shuffled(ITS), r#"{"PutCounters":{"on":{"Target":0},"counter":"+1/+1"}}"#.to_owned()], "that card onto the battlefield, then shuffles. Put a +1/+1 counter on it")]
fn a_near_miss_is_never_written_so(
    #[case] targets: &str,
    #[case] steps: Vec<String>,
    #[case] never: &str,
) {
    let found = spell(targets, &steps.join(","));
    assert!(!found.iter().any(|text| text.contains(never)), "{found:#?}");
}
