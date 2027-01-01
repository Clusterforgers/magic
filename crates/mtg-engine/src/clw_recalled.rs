//! What a stored log leaves out of a copied card, taken from the cards of the game's setup.
//!
//! A definition is written without what only the table shows: its printed lines, the printed card it is and what the
//! deck rules read. Every card a log copies is one of the setup, or a token made in the log, so the definition in an
//! event finds them again by the name of each of its faces, or by the object it copies when the copy has another name.

use std::collections::BTreeMap;
use std::sync::Arc;

use mtg_cards::CardDefinition;

use crate::events::Event;
use crate::setup::GameSetup;

/// The cards a game can copy, by name and how many faces the definition has: a face and the whole card may share a name.
#[derive(Default)]
struct Known<'a>(BTreeMap<(&'a str, usize), &'a CardDefinition>);

impl<'a> Known<'a> {
    fn of(setup: &'a GameSetup) -> Known<'a> {
        let mut known = Known::default();
        let decks = setup.players.iter().flat_map(|seat| {
            seat.library
                .iter()
                .chain(&seat.hand)
                .chain(seat.battlefield.iter().map(|preset| &preset.card))
                .chain(&seat.graveyard)
                .chain(&seat.commanders)
                .chain(&seat.companion)
        });
        for card in decks.chain(setup.conjurable.values()) {
            for side in std::iter::once(&**card).chain(&card.faces) {
                known
                    .0
                    .entry((side.name.as_str(), side.faces.len()))
                    .or_insert(side);
            }
        }
        known
    }

    /// The card or face `copy` was made from: the one of its name, or for a copy that took another name the only one
    /// whose cost, types and rules it all has.
    fn origin(&self, copy: &CardDefinition) -> Option<&'a CardDefinition> {
        if let Some(named) = self.0.get(&(copy.name.as_str(), copy.faces.len())) {
            return Some(named);
        }
        let mut alike = self.0.values().filter(|card| {
            card.faces.len() == copy.faces.len()
                && card.mana_cost == copy.mana_cost
                && card.types.is_subset(&copy.types)
                && crate::ability_reader::clw_has_all_of(copy, card)
        });
        alike.next().filter(|_| alike.next().is_none()).copied()
    }

    /// Gives `card` and each of its faces what the log left out.
    fn recall(&self, card: &mut Arc<CardDefinition>) {
        if card.identity.is_some() {
            return;
        }
        let Some(whole) = self.origin(card) else {
            return;
        };
        let full = Arc::make_mut(card);
        recall_side(full, whole);
        for (face, side) in full.faces.iter_mut().zip(&whole.faces) {
            recall_side(face, side);
        }
    }

    /// Whether a token no object was copied for is a card the setup names: made from the card itself, not described.
    fn is_card(&self, token: &CardDefinition) -> bool {
        self.0
            .get(&(token.name.as_str(), token.faces.len()))
            .is_some_and(|card| {
                let mut bare = token.clone();
                bare.identity.clone_from(&card.identity);
                bare.pairing.clone_from(&card.pairing);
                bare.activated = card.activated;
                bare.meld.clone_from(&card.meld);
                bare.faces.clone_from(&card.faces);
                bare == **card
            })
    }
}

/// Copies to `side` the fields of `known` that are never serialized.
fn recall_side(side: &mut CardDefinition, known: &CardDefinition) {
    side.unverified = known.unverified;
    side.pairing.clone_from(&known.pairing);
    side.activated = known.activated;
    side.identity.clone_from(&known.identity);
    side.meld.clone_from(&known.meld);
    side.printed = known.printed.clone();
}

/// Gives the cards `events` copy what a stored log leaves out (`CardDefinition::printed`, `identity` and their
/// neighbours), so that a game read back is the game that was played, to the players as well as to the rules.
pub fn recall(setup: &GameSetup, events: &mut [Event]) {
    let mut known: Option<Known<'_>> = None;
    for event in events {
        let described = matches!(event, Event::TokenCreated(token) if token.copy_of.is_none());
        let Some(card) = carried(event).filter(|card| card.identity.is_none()) else {
            continue;
        };
        let known = known.get_or_insert_with(|| Known::of(setup));
        if !described || known.is_card(card) {
            known.recall(card);
        }
    }
}

/// The definition `event` carries that was copied from a card or is one.
fn carried(event: &mut Event) -> Option<&mut Arc<CardDefinition>> {
    Some(match event {
        Event::TokenCreated(token) => &mut token.definition,
        Event::BecameCopy(copy) => &mut copy.definition,
        Event::SpellCopied(copy) => &mut copy.definition,
        Event::CardCopied(copy) => &mut copy.definition,
        Event::CardConjured(card) => &mut card.definition,
        Event::Melded(melded) => &mut melded.definition,
        Event::DelayedTriggerCreated(made) => &mut made.kept.as_mut()?.definition,
        _ => return None,
    })
}

#[cfg(test)]
mod tests {
    //! Goal: every event that carries a copied card gives it back what the log left out, whatever exceptions the copy
    //! has, and a token that only shares a card's name stays a token.

    use super::*;
    use crate::copies::{CardCopy, SpellCopy};
    use crate::object::ObjectRef;
    use crate::tokens::TokenCreated;
    use mtg_cards::CardIdentity;
    use mtg_core::ids::{ObjectId, PlayerId};
    use rstest::rstest;

    fn card(name: &str, power: i32) -> CardDefinition {
        let mut card = CardDefinition::new(name);
        card.types.insert(mtg_core::card::CardType::Creature);
        (card.power, card.toughness) = (Some(power), Some(power));
        card.identity = Some(CardIdentity {
            oracle_id: format!("oracle of {name}"),
            printing_id: None,
        });
        card.activated = true;
        card
    }

    fn two_faced() -> CardDefinition {
        let mut whole = card("Day // Night", 1);
        whole.faces = vec![card("Day", 1), card("Night", 2)];
        whole
    }

    fn setup() -> GameSetup {
        let deck = [card("Bear", 2), two_faced()].map(Arc::new).to_vec();
        GameSetup::new(Arc::new(crate::format::Normal), 1, vec![deck])
    }

    /// The events a copy of `definition` can come in, as a log gives them back.
    fn read_back(kind: usize, definition: CardDefinition) -> Event {
        let definition = Arc::new(definition);
        let (object, controller) = (ObjectId(900), PlayerId::from_index(0));
        let of = ObjectRef {
            id: ObjectId(1),
            counter: 0,
        };
        let event = match kind {
            0 => serde_json::json!({"TokenCreated": TokenCreated {
                object, controller, name: definition.name.clone(), tapped: false, attacking: None, blocking: None,
                back_up: false, definition, copy_of: Some(of),
            }}),
            1 => serde_json::json!({"SpellCopied": SpellCopy {
                object, of, controller, definition, choices: crate::choose::Choices::default(),
                chose_targets: false, left: false,
            }}),
            _ => {
                serde_json::json!({"CardCopied": CardCopy { object, of, owner: controller, definition, outside: false }})
            }
        };
        serde_json::from_value(event).unwrap()
    }

    #[rstest]
    fn a_copied_card_is_known_again(
        #[values(0, 1, 2)] kind: usize,
        #[values(false, true)] changed: bool,
    ) {
        for (played, face) in [
            (card("Bear", 2), None),
            (two_faced(), Some(1)),
            (card("Night", 2), None),
        ] {
            let mut played = played;
            if changed {
                // "Except it's 7/7 and legendary".
                (played.power, played.toughness) = (Some(7), Some(7));
                played
                    .supertypes
                    .insert(mtg_core::card::Supertype::Legendary);
            }
            let mut events = [read_back(kind, played.clone())];
            assert_eq!(
                carried(&mut events[0]).unwrap().identity,
                None,
                "the log leaves it out"
            );
            recall(&setup(), &mut events);
            let back = carried(&mut events[0]).unwrap();
            assert_eq!(**back, played);
            if let Some(face) = face {
                assert_eq!(back.faces[face].identity, played.faces[face].identity);
            }
        }
    }

    #[test]
    fn a_copy_of_another_name_is_known_by_what_it_has() {
        let mut renamed = two_faced();
        renamed.name = "Sakashima".to_owned();
        let mut events = [read_back(1, renamed.clone())];
        recall(&setup(), &mut events);
        assert_eq!(**carried(&mut events[0]).unwrap(), renamed);
    }

    #[rstest]
    #[case::described("Bear", 1, false)]
    #[case::the_card_itself("Bear", 2, true)]
    #[case::unknown("Goblin", 1, false)]
    fn a_token_is_a_card_only_when_made_from_one(
        #[case] name: &str,
        #[case] power: i32,
        #[case] known: bool,
    ) {
        let Event::TokenCreated(mut token) = read_back(0, card(name, power)) else {
            panic!("a token");
        };
        token.copy_of = None;
        let mut events = [Event::TokenCreated(token)];
        recall(&setup(), &mut events);
        assert_eq!(carried(&mut events[0]).unwrap().identity.is_some(), known);
    }
}
