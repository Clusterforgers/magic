//! The counters a permanent that enters as a copy has by the kind of permanent it copies: loyalty (CR 306.5b), defense
//! (CR 310.4b) and the first lore counter of a Saga (CR 715.3a). They are read from the copied values, which it has from the
//! start (CR 614.12a, 707.5), and come with its entering like those of the card itself.

use mtg_cards::CardDefinition;
use mtg_cards::value::CounterKind;
use mtg_core::card::CardType;
use mtg_core::ids::ObjectId;

use super::{Item, Origin, Pass, Slot};
use crate::choose::Target;
use crate::counters::CountersChanged;
use crate::events::Event;

/// The kinds and numbers of counters a permanent of `definition` enters with.
fn of_kind(definition: &CardDefinition) -> Vec<(CounterKind, u32)> {
    let mut counters = Vec::new();
    if definition.types.contains(&CardType::Planeswalker) {
        counters.extend(
            definition
                .loyalty
                .map(|count| (CounterKind::Loyalty, count)),
        );
    }
    if definition.types.contains(&CardType::Battle) {
        counters.extend(
            definition
                .defense
                .map(|count| (CounterKind::defense(), count)),
        );
    }
    if crate::saga::r121_token_entering(ObjectId(0), definition).is_some() {
        counters.push((CounterKind::lore(), 1));
    }
    counters.retain(|(_, count)| *count > 0);
    counters
}

impl Pass<'_> {
    /// Adds the counters `object`, which enters at `at` as a copy of `definition`, has by its kind, after the copy.
    pub(super) fn begin_copied_counters(
        &mut self,
        at: usize,
        object: ObjectId,
        definition: &CardDefinition,
        applied: &[Origin],
    ) {
        let Some(permanent) = self.r614_becomes(at, object) else {
            return;
        };
        let place = (at + 2).min(self.slots.len());
        for (counter, count) in of_kind(definition) {
            let Ok(delta) = i32::try_from(count) else {
                continue;
            };
            self.slots.insert(
                place,
                Slot {
                    item: Item::One(Event::CountersChanged(CountersChanged {
                        on: Target::Object(permanent),
                        counter,
                        delta,
                    })),
                    applied: applied.to_vec(),
                    frozen: false,
                },
            );
        }
    }
}

#[cfg(test)]
mod tests {
    //! Goal: a permanent that enters as a copy has the loyalty, defense or first lore counter of what it copies, and no other kind of permanent has any.
    use mtg_core::card::Subtype;
    use rstest::rstest;

    use super::*;

    #[rstest]
    #[case::a_planeswalker(CardType::Planeswalker, None, vec![(CounterKind::Loyalty, 3)])]
    #[case::a_battle(CardType::Battle, None, vec![(CounterKind::defense(), 5)])]
    #[case::a_saga(CardType::Enchantment, Some("Saga"), vec![(CounterKind::lore(), 1)])]
    #[case::another_enchantment(CardType::Enchantment, Some("Shrine"), vec![])]
    #[case::a_creature(CardType::Creature, None, vec![])]
    fn the_kind_of_permanent_gives_its_counters(
        #[case] kind: CardType,
        #[case] subtype: Option<&str>,
        #[case] counters: Vec<(CounterKind, u32)>,
    ) {
        let mut definition = CardDefinition::new("Copied").with_type(kind);
        definition.loyalty = Some(3);
        definition.defense = Some(5);
        definition
            .subtypes
            .extend(subtype.map(|name| Subtype(name.to_owned())));
        assert_eq!(of_kind(&definition), counters);
    }
}
