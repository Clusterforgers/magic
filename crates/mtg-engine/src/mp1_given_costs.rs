//! The optional costs of keywords other objects give a spell ("Each instant and sorcery spell you cast has casualty 1",
//! "Creature spells you cast have offspring {2}"), and how often the cost of one keyword was paid.
//!
//! A cost the card prints is kept by its index among the printed costs. One it was given has no such place once the giver
//! is gone, so as the spell is cast its index becomes a number of its own that names the keyword ([`keep`]); the spell, its
//! copies and the permanent keep that number among the costs paid. The abilities of a keyword read the payments of its own
//! cost ([`paid_for`]): casualty is not paid by a bargain, nor replicate by a kicker (CR 702.153a, 702.33d).

use mtg_cards::CardDefinition;
use mtg_cards::ability::Ability;
use mtg_cards::cost::Cost;
use mtg_cards::keyword::Keyword;
use mtg_cards::value::{Amount, Cmp, Condition, PaidKeyword};
use mtg_core::ids::ObjectId;

use crate::announce::{Optional, optional_costs_of, printed_names};
use crate::choose::Choices;
use crate::state::GameState;

/// The first number that names a keyword whose given cost was paid; the seats a gift is promised to begin higher.
const GIVEN: usize = 1 << 12;

/// The name a keyword's cost is offered by.
const fn name(keyword: PaidKeyword) -> &'static str {
    match keyword {
        PaidKeyword::Replicate => "Replicate",
        PaidKeyword::Squad => "Squad",
        PaidKeyword::Casualty => "Casualty",
        PaidKeyword::Conspire => "Conspire",
        PaidKeyword::Offspring => "Offspring",
    }
}

/// The number a payment of the given cost of `keyword` is kept by.
const fn number(keyword: PaidKeyword) -> usize {
    GIVEN + keyword as usize
}

/// The keyword whose payments are counted apart that `keyword` is.
pub(crate) const fn counted(keyword: &Keyword) -> Option<PaidKeyword> {
    match keyword {
        Keyword::Replicate(_) => Some(PaidKeyword::Replicate),
        Keyword::Squad(_) => Some(PaidKeyword::Squad),
        Keyword::Casualty(_) => Some(PaidKeyword::Casualty),
        Keyword::Conspire => Some(PaidKeyword::Conspire),
        Keyword::Offspring(_) => Some(PaidKeyword::Offspring),
        _ => None,
    }
}

/// "If its cost was paid", for the abilities a keyword adds.
pub(crate) fn was_paid(keyword: PaidKeyword) -> Condition {
    Condition::Compare {
        left: Amount::KeywordPaid(keyword),
        op: Cmp::Ge,
        right: Amount::Fixed(1),
    }
}

/// `choices` as the cast spell `spell` keeps them: the index of each given cost paid is the number of its keyword.
pub(crate) fn keep(state: &GameState, spell: ObjectId, choices: &Choices) -> Choices {
    let mut kept = choices.clone();
    if kept.optional_costs.is_empty() {
        return kept;
    }
    let costs = optional_costs_of(state, spell);
    for paid in &mut kept.optional_costs {
        if let Some(Optional {
            given: Some(keyword),
            ..
        }) = costs.get(*paid)
        {
            *paid = number(*keyword);
        }
    }
    kept
}

/// How many of the costs `paid` names are the cost of `keyword`, printed on `card` or given to it.
pub(crate) fn paid_for(card: &CardDefinition, paid: &[usize], keyword: PaidKeyword) -> usize {
    if paid.is_empty() {
        return 0;
    }
    let printed = printed_names(card);
    paid.iter()
        .filter(|index| match printed.get(**index) {
            Some(printed) => *printed == name(keyword),
            None => **index == number(keyword),
        })
        .count()
}

/// The abilities the given costs `paid` names leave the permanent of `card` the spell became: the token of offspring, whose
/// keyword the giver gave to the spell and not to the permanent. A card that prints offspring has the trigger already, and
/// that one counts every payment ([`paid_for`]).
pub(crate) fn riders(card: &CardDefinition, paid: &[usize]) -> Vec<Ability> {
    let offspring = PaidKeyword::Offspring;
    if paid.contains(&number(offspring)) && !printed_names(card).contains(&name(offspring)) {
        let offspring = Keyword::Offspring(Cost::default());
        crate::keywords::rules(&offspring).adds_abilities(&offspring)
    } else {
        Vec::new()
    }
}

#[cfg(test)]
mod tests {
    //! Goal: a payment counts for the keyword whose cost it is and for no other, printed or given, however often it was paid, and only offspring given to a spell leaves the permanent an ability.
    use crate::fixtures::creature;
    use rstest::rstest;

    use super::*;

    #[rstest]
    #[case::none(&[], PaidKeyword::Casualty, 0)]
    #[case::the_printed_kicker_is_no_casualty(&[0], PaidKeyword::Casualty, 0)]
    #[case::printed_replicate(&[1, 1], PaidKeyword::Replicate, 2)]
    #[case::printed_and_given_replicate(&[1, GIVEN], PaidKeyword::Replicate, 2)]
    #[case::given_casualty(&[0, number(PaidKeyword::Casualty)], PaidKeyword::Casualty, 1)]
    #[case::given_casualty_is_no_conspire(&[number(PaidKeyword::Casualty)], PaidKeyword::Conspire, 0)]
    fn a_payment_counts_for_its_own_keyword(
        #[case] paid: &[usize],
        #[case] keyword: PaidKeyword,
        #[case] times: usize,
    ) {
        let mut spell = creature("Spell", 1, 1).as_ref().clone();
        for keyword in [
            Keyword::Kicker(Cost::default()),
            Keyword::Replicate(Cost::default()),
        ] {
            spell = spell.with_rules(Ability::Keyword(keyword));
        }
        assert_eq!(paid_for(&spell, paid, keyword), times);
    }

    #[rstest]
    #[case::offspring(PaidKeyword::Offspring, None, 1)]
    #[case::beside_a_kicker(PaidKeyword::Offspring, Some(Keyword::Kicker(Cost::default())), 1)]
    #[case::beside_printed_offspring(
        PaidKeyword::Offspring,
        Some(Keyword::Offspring(Cost::default())),
        0
    )]
    #[case::casualty(PaidKeyword::Casualty, None, 0)]
    #[case::replicate(PaidKeyword::Replicate, None, 0)]
    fn the_permanent_keeps_the_ability_of_given_offspring(
        #[case] keyword: PaidKeyword,
        #[case] printed: Option<Keyword>,
        #[case] abilities: usize,
    ) {
        let mut spell = creature("Spell", 1, 1).as_ref().clone();
        if let Some(printed) = printed {
            spell = spell.with_rules(Ability::Keyword(printed));
        }
        assert_eq!(riders(&spell, &[number(keyword)]).len(), abilities);
    }
}
