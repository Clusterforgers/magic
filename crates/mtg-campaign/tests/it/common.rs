//! Helpers the campaign's tests share: a fight's boss deck as a game plays it.

use std::sync::Arc;

use mtg_campaign::FightPlan;
use mtg_cards::CardDefinition;
use mtg_testkit::corpus;

/// The boss's deck of `plan` as [`FightPlan::boss_deck`] names it (its precon, then its satchel), each card as a
/// game plays it: from the test corpus, else its draft.
pub fn boss_deck(plan: &FightPlan) -> Vec<Arc<CardDefinition>> {
    plan.boss_deck()
        .iter()
        .flat_map(|(name, copies)| {
            let card = corpus::played_card(name).expect("a card or a draft");
            (0..*copies).map(move |_| Arc::clone(&card))
        })
        .collect()
}
