//! The name of a token whose maker gives it none: its subtypes and the word "Token" (CR 111.4). The definition keeps the
//! short name for the table; what compares names in the game reads [`CardDefinition::rules_name`], so a Leviathan token
//! does not share the name of the card Leviathan.

use std::borrow::Cow;

use mtg_core::card::CardType;

use crate::definition::CardDefinition;

impl CardDefinition {
    /// The name as the rules compare it: with the word "Token" for one named by its subtypes. A copy of such a token has
    /// that name too, and a token that is a copy of a card, which has a mana cost or is a land, has the card's.
    pub fn rules_name(&self) -> Cow<'_, str> {
        let printed = self.mana_cost.is_some() || self.types.contains(&CardType::Land);
        let mut rest = self.name.as_str();
        let by_subtypes = !printed
            && !self.subtypes.is_empty()
            && self.subtypes.iter().all(|subtype| {
                match rest.trim_start().strip_prefix(subtype.0.as_str()) {
                    Some(after) => {
                        rest = after;
                        true
                    }
                    None => false,
                }
            })
            && rest.is_empty();
        if by_subtypes {
            Cow::Owned(format!("{} Token", self.name))
        } else {
            Cow::Borrowed(&self.name)
        }
    }
}

#[cfg(test)]
mod tests {
    //! Goal: the word "Token" is in the name of what is named by its subtypes and in no other name.
    use mtg_core::card::Subtype;
    use mtg_core::mana::ManaCost;
    use rstest::rstest;

    use super::*;

    #[rstest]
    #[case::one_subtype("Zombie", &["Zombie"], CardType::Creature, None, "Zombie Token")]
    #[case::two("Dinosaur Egg", &["Dinosaur", "Egg"], CardType::Creature, None, "Dinosaur Egg Token")]
    #[case::treasure("Treasure", &["Treasure"], CardType::Artifact, None, "Treasure Token")]
    #[case::a_name_of_its_own("Marit Lage", &["Avatar"], CardType::Creature, None, "Marit Lage")]
    #[case::part_of_the_types("Goblin", &["Goblin", "Warrior"], CardType::Creature, None, "Goblin")]
    #[case::a_card("Leviathan", &["Leviathan"], CardType::Creature, Some("{5}{U}"), "Leviathan")]
    #[case::a_land("Forest", &["Forest"], CardType::Land, None, "Forest")]
    #[case::no_subtype("Blank", &[], CardType::Artifact, None, "Blank")]
    fn a_token_is_named_by_its_subtypes(
        #[case] name: &str,
        #[case] subtypes: &[&str],
        #[case] kind: CardType,
        #[case] cost: Option<&str>,
        #[case] expected: &str,
    ) {
        let mut card = CardDefinition::new(name).with_type(kind);
        card.subtypes = subtypes.iter().map(|s| Subtype((*s).to_owned())).collect();
        card.mana_cost = cost.and_then(|cost| ManaCost::parse(cost).ok());
        assert_eq!(card.rules_name(), expected);
    }
}
