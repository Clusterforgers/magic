//! Goal: a zone-change pattern that names one or two zones it must not come from ("is put into a graveyard from anywhere other than the battlefield", "enters from anywhere other than a graveyard or exile", "from anywhere other than your hand") triggers for every object that moves to the named zone from any other zone, and not for one that leaves an excluded zone (the hand of the player named, when an owner is named), one that goes elsewhere, one the selector does not pick or a token that is created and so comes from no zone.
#![allow(clippy::unwrap_used, clippy::expect_used)]

use std::sync::Arc;

use mtg_cards::CardDefinition;
use mtg_cards::ability::Ability;
use mtg_cards::effect::Effect;
use mtg_cards::refs::{Ref, ZoneKind};
use mtg_cards::value::Amount;
use mtg_core::card::CardType;
use rstest::rstest;

use super::detect_events::{FOE, ME, board, fired, fold, id, pattern};
use crate::events::{Event, ZoneCause};
use crate::fixtures::state;
use crate::tokens::TokenCreated;
use crate::zones::Zone;

/// The pattern for a Watcher: an object matching `what` enters `to` from anywhere but `except`.
fn pattern_of(what: &str, except: &str, to: &str) -> String {
    let to = if to.is_empty() {
        String::new()
    } else {
        format!(r#","to":"{to}""#)
    };
    format!(r#"{{"ZoneChangeExcept":{{"what":{what},"except":"{except}"{to}}}}}"#)
}

/// Where each named object is at the start: the Spell in seat 0's hand, the Bear and the Cloak on the battlefield.
fn moves(name: &str, from: Zone, to: Zone) -> (&'static str, Zone, Zone) {
    let name = match name {
        "Spell" => "Spell",
        "Bear" => "Bear",
        _ => "Cloak",
    };
    (name, from, to)
}

#[rstest]
#[case::from_the_hand_to_a_graveyard(
    r"[]",
    "Battlefield",
    "Graveyard",
    moves("Spell", Zone::Hand(ME), Zone::Graveyard(ME)),
    1
)]
#[case::not_from_the_battlefield(
    r"[]",
    "Battlefield",
    "Graveyard",
    moves("Bear", Zone::Battlefield, Zone::Graveyard(ME)),
    0
)]
#[case::not_to_another_zone(
    r"[]",
    "Battlefield",
    "Graveyard",
    moves("Spell", Zone::Hand(ME), Zone::Exile),
    0
)]
#[case::from_the_battlefield_when_it_is_another_zone_excluded(
    r"[]",
    "Hand",
    "Graveyard",
    moves("Bear", Zone::Battlefield, Zone::Graveyard(ME)),
    1
)]
#[case::not_from_the_hand_when_the_hand_is_excluded(
    r"[]",
    "Hand",
    "Graveyard",
    moves("Spell", Zone::Hand(ME), Zone::Graveyard(ME)),
    0
)]
#[case::any_destination(
    r"[]",
    "Battlefield",
    "",
    moves("Spell", Zone::Hand(ME), Zone::Exile),
    1
)]
#[case::any_destination_not_from_the_excluded_zone(
    r"[]",
    "Battlefield",
    "",
    moves("Bear", Zone::Battlefield, Zone::Hand(ME)),
    0
)]
#[case::the_selector_picks(
    r#"[{"Type":"Creature"}]"#,
    "Battlefield",
    "Exile",
    moves("Spell", Zone::Hand(ME), Zone::Exile),
    0
)]
#[case::the_selector_picks_a_creature(
    r#"[{"Type":"Creature"}]"#,
    "Hand",
    "Exile",
    moves("Bear", Zone::Battlefield, Zone::Exile),
    1
)]
fn an_object_moving_to_a_zone_from_anywhere_but_one_triggers(
    #[case] what: &str,
    #[case] except: &str,
    #[case] to: &str,
    #[case] moved: (&str, Zone, Zone),
    #[case] expected: usize,
) {
    let pre = board(&pattern_of(what, except, to));
    let (name, from, to) = moved;
    let event = Event::ZoneChanged {
        object: id(&pre, name),
        from,
        to,
        cause: ZoneCause::Moved,
    };
    assert_eq!(fired(&pre, &[event]), expected);
}

/// The pattern of "enters from anywhere other than a graveyard or exile" for creatures.
const ELSEWHERE: &str = r#"{"ZoneChangeExcept":{"what":[{"Type":"Creature"}],"except":"Graveyard","nor":"Exile","to":"Battlefield"}}"#;

#[rstest]
#[case::from_a_hand(Zone::Hand(ME), Zone::Battlefield, 1)]
#[case::from_a_library(Zone::Library(ME), Zone::Battlefield, 1)]
#[case::not_from_a_graveyard(Zone::Graveyard(ME), Zone::Battlefield, 0)]
#[case::not_from_exile(Zone::Exile, Zone::Battlefield, 0)]
#[case::not_to_another_zone(Zone::Hand(ME), Zone::Exile, 0)]
fn a_creature_entering_from_anywhere_but_two_zones_triggers(
    #[case] from: Zone,
    #[case] to: Zone,
    #[case] expected: usize,
) {
    // The Bear first goes to the zone it then leaves.
    let board = board(ELSEWHERE);
    let away = Event::ZoneChanged {
        object: id(&board, "Bear"),
        from: Zone::Battlefield,
        to: from,
        cause: ZoneCause::Moved,
    };
    let pre = fold(&board, &[away]);
    let event = Event::ZoneChanged {
        object: id(&pre, "Bear"),
        from,
        to,
        cause: ZoneCause::Moved,
    };
    assert_eq!(fired(&pre, &[event]), expected);
}

/// How the Goblin comes onto the battlefield.
#[derive(Debug, Clone, Copy)]
enum Entry {
    /// A card moves to the battlefield from this zone.
    From(Zone),
    /// An effect creates a token with the Goblin's characteristics and abilities.
    TokenMade,
    /// An effect creates a token that is a copy of the Goblin.
    TokenCopy,
}

/// The ability of "Name Sticker" Goblin, and the plain "When ~ enters" of the same Goblin as a control.
const GOBLIN_WHEN: &str = r#"{"ZoneChangeExcept":{"what":["This"],"except":"Graveyard","nor":"Exile","to":"Battlefield"}}"#;
const PLAIN_ENTERS: &str = r#"{"ZoneChange":{"what":["This"],"to":"Battlefield"}}"#;

/// How many abilities the Goblin with `when` triggers by coming onto the battlefield as `entry`.
fn goblin_enters(when: &str, entry: Entry) -> usize {
    let goblin = Arc::new(
        CardDefinition::new("Goblin")
            .with_type(CardType::Creature)
            .with_power_toughness(2, 2)
            .with_rules(Ability::Triggered {
                when: pattern(when),
                intervening_if: None,
                limit: None,
                from: ZoneKind::Battlefield,
                targets: Vec::new(),
                effects: vec![Effect::GainLife {
                    who: Ref::You,
                    amount: Amount::Fixed(1),
                }],
            }),
    );
    let table = state(
        vec![Vec::new(), Vec::new()],
        vec![vec![goblin.clone()], Vec::new()],
    );
    match entry {
        Entry::From(from) => {
            let away = Event::ZoneChanged {
                object: id(&table, "Goblin"),
                from: Zone::Battlefield,
                to: from,
                cause: ZoneCause::Moved,
            };
            let pre = fold(&table, &[away]);
            let back = Event::ZoneChanged {
                object: id(&pre, "Goblin"),
                from,
                to: Zone::Battlefield,
                cause: ZoneCause::Moved,
            };
            fired(&pre, &[back])
        }
        Entry::TokenMade | Entry::TokenCopy => {
            let copy_of = matches!(entry, Entry::TokenCopy)
                .then(|| table.object(id(&table, "Goblin")).unwrap().reference());
            let made = Event::TokenCreated(TokenCreated {
                object: table.next_object(),
                copy_of,
                back_up: false,
                controller: ME,
                name: "Goblin".into(),
                tapped: false,
                attacking: None,
                blocking: None,
                definition: goblin,
            });
            fired(&table, &[made])
        }
    }
}

// A token is created, not moved: the glossary says a nontoken permanent enters "when it's moved onto the battlefield from
// another zone" and "a token enters the battlefield as it's created" (CR, Enters the Battlefield; 111.1, 701.7a). It
// comes from no zone, so "enters from anywhere other than a graveyard or exile" names an origin it does not have. No
// Gatherer or Scryfall ruling and no release note (Unfinity, Warhammer 40,000 Commander) says otherwise for "Name
// Sticker" Goblin or The Lost and the Damned.
#[rstest]
#[case::from_a_hand(Entry::From(Zone::Hand(ME)), 1)]
#[case::from_an_opponents_hand(Entry::From(Zone::Hand(FOE)), 1)]
#[case::from_a_library(Entry::From(Zone::Library(ME)), 1)]
#[case::from_the_stack_a_permanent_spell_or_its_copy(Entry::From(Zone::Stack), 1)]
#[case::not_from_a_graveyard(Entry::From(Zone::Graveyard(ME)), 0)]
#[case::not_from_an_opponents_graveyard(Entry::From(Zone::Graveyard(FOE)), 0)]
#[case::not_from_exile(Entry::From(Zone::Exile), 0)]
#[case::a_token_made_comes_from_no_zone(Entry::TokenMade, 0)]
#[case::a_token_copy_comes_from_no_zone(Entry::TokenCopy, 0)]
fn the_goblin_triggers_only_for_a_card_that_comes_from_a_zone_but_a_graveyard_or_exile(
    #[case] entry: Entry,
    #[case] expected: usize,
) {
    assert_eq!(goblin_enters(GOBLIN_WHEN, entry), expected);
}

#[rstest]
#[case::from_a_hand(Entry::From(Zone::Hand(ME)))]
#[case::from_a_graveyard(Entry::From(Zone::Graveyard(ME)))]
#[case::from_exile(Entry::From(Zone::Exile))]
#[case::a_token_made(Entry::TokenMade)]
#[case::a_token_copy(Entry::TokenCopy)]
fn a_plain_enters_ability_sees_every_entry_a_token_included(#[case] entry: Entry) {
    assert_eq!(goblin_enters(PLAIN_ENTERS, entry), 1);
}

/// The pattern of "a land enters from anywhere other than your hand" (The Lost and the Damned) with the hand's owner named.
const NOT_YOUR_HAND: &str = r#"{"ZoneChangeExcept":{"what":[{"Type":"Land"}],"except":"Hand","owner":"You","to":"Battlefield"}}"#;

// The hand spared is the watcher's own: a land from an opponent's hand comes from anywhere but your hand, a card of
// another owner in your hand comes from your hand.
#[rstest]
#[case::from_your_hand("Forest", Zone::Hand(ME), 0)]
#[case::from_an_opponents_hand("Forest", Zone::Hand(FOE), 1)]
#[case::an_opponents_land_from_your_hand("Their Forest", Zone::Hand(ME), 0)]
#[case::an_opponents_land_from_their_hand("Their Forest", Zone::Hand(FOE), 1)]
#[case::from_your_library("Forest", Zone::Library(ME), 1)]
#[case::from_your_graveyard("Forest", Zone::Graveyard(ME), 1)]
#[case::from_exile("Forest", Zone::Exile, 1)]
fn a_land_enters_from_anywhere_but_your_hand(
    #[case] land: &str,
    #[case] from: Zone,
    #[case] expected: usize,
) {
    let board = board(NOT_YOUR_HAND);
    let away = Event::ZoneChanged {
        object: id(&board, land),
        from: Zone::Battlefield,
        to: from,
        cause: ZoneCause::Moved,
    };
    let pre = fold(&board, &[away]);
    let back = Event::ZoneChanged {
        object: id(&pre, land),
        from,
        to: Zone::Battlefield,
        cause: ZoneCause::Moved,
    };
    assert_eq!(fired(&pre, &[back]), expected);
}

const GOBLIN_NOT_YOUR_HAND: &str =
    r#"{"ZoneChangeExcept":{"what":["This"],"except":"Hand","owner":"You","to":"Battlefield"}}"#;

#[rstest]
#[case::from_your_hand(Entry::From(Zone::Hand(ME)), 0)]
#[case::from_an_opponents_hand(Entry::From(Zone::Hand(FOE)), 1)]
#[case::from_your_graveyard(Entry::From(Zone::Graveyard(ME)), 1)]
#[case::a_token_made_comes_from_no_zone(Entry::TokenMade, 0)]
#[case::a_token_copy_comes_from_no_zone(Entry::TokenCopy, 0)]
fn a_token_made_enters_from_no_hand_and_so_not_from_anywhere_but_yours(
    #[case] entry: Entry,
    #[case] expected: usize,
) {
    assert_eq!(goblin_enters(GOBLIN_NOT_YOUR_HAND, entry), expected);
}

// A pattern that names no owner spares every hand.
#[rstest]
#[case::your_hand(Zone::Hand(ME), 0)]
#[case::an_opponents_hand(Zone::Hand(FOE), 0)]
#[case::your_library(Zone::Library(ME), 1)]
fn a_hand_without_an_owner_is_every_hand(#[case] from: Zone, #[case] expected: usize) {
    let any_hand = NOT_YOUR_HAND.replace(r#""owner":"You","#, "");
    let board = board(&any_hand);
    let away = Event::ZoneChanged {
        object: id(&board, "Forest"),
        from: Zone::Battlefield,
        to: from,
        cause: ZoneCause::Moved,
    };
    let pre = fold(&board, &[away]);
    let back = Event::ZoneChanged {
        object: id(&pre, "Forest"),
        from,
        to: Zone::Battlefield,
        cause: ZoneCause::Moved,
    };
    assert_eq!(fired(&pre, &[back]), expected);
}
