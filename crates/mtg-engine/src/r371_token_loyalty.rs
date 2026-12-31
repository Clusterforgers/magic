//! A token planeswalker enters with loyalty counters equal to its loyalty (CR 306.5b), with the starting loyalty an
//! exception of the copy may set (CR 707.9b), and a token battle with defense counters equal to its defense (CR 310.4b).

use mtg_cards::CardDefinition;
use mtg_cards::value::CounterKind;
use mtg_core::card::CardType;
use mtg_core::ids::ObjectId;

use crate::choose::Target;
use crate::counters::CountersChanged;
use crate::events::Event;
use crate::object::ObjectRef;

/// The loyalty or defense counters the token `id` of `definition` enters with, proposed with the event that creates it;
/// `None` for a token of another kind and one without that number.
pub(crate) fn entering(id: ObjectId, definition: &CardDefinition) -> Option<Event> {
    let (counter, count) = if definition.types.contains(&CardType::Planeswalker) {
        (CounterKind::Loyalty, definition.loyalty)
    } else if definition.types.contains(&CardType::Battle) {
        (CounterKind::defense(), definition.defense)
    } else {
        return None;
    };
    let count = count.filter(|count| *count > 0)?;
    Some(Event::CountersChanged(CountersChanged {
        on: Target::Object(ObjectRef { id, counter: 0 }),
        counter,
        delta: i32::try_from(count).ok()?,
    }))
}

#[cfg(test)]
mod tests {
    //! Goal: a token planeswalker enters with its loyalty and a token battle with its defense as counters, and no other token gets any.
    use super::*;
    use rstest::rstest;

    #[rstest]
    #[case::a_planeswalker(CardType::Planeswalker, Some(3), Some(3))]
    #[case::no_loyalty(CardType::Planeswalker, None, None)]
    #[case::zero_loyalty(CardType::Planeswalker, Some(0), None)]
    #[case::a_battle(CardType::Battle, Some(5), Some(5))]
    #[case::no_defense(CardType::Battle, None, None)]
    #[case::a_creature(CardType::Creature, Some(3), None)]
    fn a_token_enters_with_its_loyalty_or_its_defense(
        #[case] kind: CardType,
        #[case] number: Option<u32>,
        #[case] counters: Option<i32>,
    ) {
        let mut definition = CardDefinition::new("Walker").with_type(kind);
        definition.loyalty = number;
        definition.defense = number;
        let kind = if kind == CardType::Battle {
            CounterKind::defense()
        } else {
            CounterKind::Loyalty
        };
        let found = entering(ObjectId(7), &definition).map(|event| match event {
            Event::CountersChanged(changed) if changed.counter == kind => changed.delta,
            _ => 0,
        });
        assert_eq!(found, counters);
    }
}
