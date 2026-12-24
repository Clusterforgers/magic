//! A loss of life made a multiple of itself (`ReplaceBy::LossTimes`, CR 614.1): "If an opponent would lose life during
//! your turn, they lose twice that much life instead." A loss by an effect is a `LifeLost` of the larger amount; damage
//! to a player is dealt as it was and only the life it takes grows (`DamageForm::LossTimes`), so lifelink and damage
//! triggers read the damage dealt.

use super::{Item, Origin, Pass, Slot};
use crate::combat::DamageForm;
use crate::events::Event;

impl Pass<'_> {
    /// The event at `at` with the life it takes `times` as much.
    pub(super) fn r4703_loss_times(&mut self, at: usize, times: u32, applied: &[Origin]) {
        // What is paid stays the price; the life lost beyond it is a loss of its own.
        if let Item::One(Event::LifePaid { player, amount }) = self.slots[at].item {
            self.slots[at].applied = applied.to_vec();
            let beyond = amount.saturating_mul(times.saturating_sub(1));
            if beyond > 0 {
                self.slots.insert(
                    at + 1,
                    Slot {
                        item: Item::One(Event::LifeLost {
                            player,
                            amount: beyond,
                        }),
                        applied: applied.to_vec(),
                        frozen: true,
                    },
                );
            }
            return;
        }
        let item = match self.slots[at].item.clone() {
            Item::One(Event::LifeLost { player, amount }) => Item::One(Event::LifeLost {
                player,
                amount: amount.saturating_mul(times),
            }),
            Item::One(Event::DamageDealt {
                source,
                target,
                amount,
                deathtouch,
                form,
                toxic,
                unpreventable,
            }) => {
                let form = match form {
                    DamageForm::LossTimes(already) => {
                        DamageForm::LossTimes(already.saturating_mul(times))
                    }
                    _ => DamageForm::LossTimes(times),
                };
                Item::One(Event::DamageDealt {
                    source,
                    target,
                    amount,
                    deathtouch,
                    form,
                    toxic,
                    unpreventable,
                })
            }
            other => other,
        };
        self.slots[at] = Slot {
            item,
            applied: applied.to_vec(),
            frozen: false,
        };
    }
}

#[cfg(test)]
mod tests {
    //! Goal: a loss of life made a multiple covers life paid (CR 119.4): the price stays what it is, the rest is lost
    //! beside it, and the payment of a player the effect does not name is untouched.
    use std::sync::Arc;

    use mtg_cards::CardDefinition;
    use mtg_cards::ability::Ability;
    use mtg_core::card::CardType;
    use mtg_core::ids::PlayerId;
    use rstest::rstest;

    use super::super::{Processed, process};
    use super::*;
    use crate::fixtures::state;

    #[rstest]
    #[case::twice(1, 2, 3, vec![3])]
    #[case::three_times(1, 3, 2, vec![4])]
    #[case::the_price_alone(1, 1, 2, vec![])]
    #[case::another_player(0, 2, 3, vec![])]
    fn life_paid_is_lost_as_a_multiple(
        #[case] seat: u64,
        #[case] times: u32,
        #[case] paid: u32,
        #[case] beside: Vec<u32>,
    ) {
        let rule: Ability = serde_json::from_str(&format!(
            r#"{{"Replacement":{{"when":{{"LifeLoss":{{"who":"Opponents"}}}},"by":{{"LossTimes":{times}}}}}}}"#
        ))
        .unwrap();
        let source = CardDefinition::new("Source")
            .with_type(CardType::Enchantment)
            .with_rules(rule);
        let game = state(vec![vec![], vec![]], vec![vec![Arc::new(source)], vec![]]);
        let player = PlayerId(seat);
        let payment = Event::LifePaid {
            player,
            amount: paid,
        };
        let Processed::Events(events) = process(&game, vec![payment.clone()], &[]).unwrap() else {
            panic!("nothing is asked");
        };
        let lost = beside
            .into_iter()
            .map(|amount| Event::LifeLost { player, amount });
        assert_eq!(
            events,
            std::iter::once(payment).chain(lost).collect::<Vec<_>>()
        );
    }
}
