//! Goal: a trigger on an event of the card itself that can't happen on the battlefield is drafted to work from the zone it triggers in (CR 113.6j), where Forge names no zone: its own discard an opponent causes and its mill in the graveyard, its return from the graveyard in the hand, its cast with a quality on the stack; a trigger of the battlefield ("dies", another card's discard) keeps none.
#![allow(clippy::unwrap_used)]

use rstest::rstest;

use super::{abilities, gaps};

const TOKENS: &str =
    "SVar:Trig:DB$ Token | TokenAmount$ 4 | TokenScript$ c_1_1_a_gnome | TokenOwner$ You";
const LIFE: &str = "SVar:Trig:DB$ GainLife | Defined$ You | LifeAmount$ 2";

/// The zone the translation of a card with the given type and lines names for its trigger, and its gaps.
fn zone(types: &str, lines: &str) -> (Option<String>, Vec<String>) {
    let text = format!("Name:Subject\nTypes:{types}\n{lines}\n");
    let json = serde_json::to_value(abilities(&text)).unwrap();
    let found = json
        .as_array()
        .into_iter()
        .flatten()
        .find_map(|ability| ability.get("Triggered"))
        .and_then(|trigger| trigger.get("from"))
        .and_then(|from| from.as_str().map(str::to_owned));
    (found, gaps(&text))
}

#[rstest]
#[case::discarded_by_an_opponent(
    "Artifact",
    &format!("T:Mode$ Discarded | ValidCard$ Card.Self | ValidCause$ SpellAbility.OppCtrl | Execute$ Trig\n{TOKENS}"),
    Some("Graveyard")
)]
#[case::discarded(
    "Artifact",
    &format!("T:Mode$ Discarded | ValidCard$ Card.Self | Execute$ Trig\n{TOKENS}"),
    Some("Graveyard")
)]
#[case::milled(
    "Creature Lizard",
    &format!("T:Mode$ ChangesZone | Origin$ Library | Destination$ Graveyard | ValidCard$ Card.Self | Execute$ Trig\n{LIFE}"),
    Some("Graveyard")
)]
#[case::returned_to_hand(
    "Creature Lizard",
    &format!("T:Mode$ ChangesZone | Origin$ Graveyard | Destination$ Hand | ValidCard$ Card.Self | Execute$ Trig\n{LIFE}"),
    Some("Hand")
)]
#[case::into_a_graveyard_from_anywhere(
    "Creature Elemental",
    &format!("T:Mode$ ChangesZone | Origin$ Any | Destination$ Graveyard | ValidCard$ Card.Self | Execute$ Trig\n{LIFE}"),
    Some("Graveyard")
)]
#[case::kicked_cast(
    "Creature Eldrazi",
    &format!("K:Kicker:1 C\nT:Mode$ SpellCast | ValidCard$ Card.Self+kicked | Execute$ Trig\n{LIFE}"),
    Some("Stack")
)]
#[case::dies(
    "Creature Lizard",
    &format!("T:Mode$ ChangesZone | Origin$ Battlefield | Destination$ Graveyard | ValidCard$ Card.Self | Execute$ Trig\n{LIFE}"),
    None
)]
#[case::another_cards_discard(
    "Enchantment",
    &format!("T:Mode$ Discarded | ValidCard$ Card.YouOwn | ValidCause$ SpellAbility.OppCtrl | TriggerZones$ Battlefield | Execute$ Trig\n{LIFE}"),
    None
)]
fn an_own_event_off_the_battlefield_works_where_it_triggers(
    #[case] types: &str,
    #[case] lines: &str,
    #[case] expected: Option<&str>,
) {
    let (found, gapped) = zone(types, lines);
    assert!(gapped.is_empty(), "{gapped:?}");
    assert_eq!(found.as_deref(), expected);
}
