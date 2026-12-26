//! Rulebreaker (CR 903.5e): what a deck may hold beyond the rules of the format because of its commander, read from the
//! sentence after the ability word. The deck check and the format of the engine judge a deck with the same function.

use mtg_core::color::{Color, ColorSet};

use crate::ability::Ability;
use crate::definition::CardDefinition;
use crate::keyword::Keyword;
use crate::modify::GameRule;

/// The cards a sentence names: every word of the type line, and a mana value from which on.
#[derive(Debug, Clone, PartialEq, Eq)]
struct Kind {
    words: Vec<String>,
    least_value: u32,
}

impl Kind {
    fn new(words: &str, least_value: u32) -> Self {
        let capital = |word: &str| {
            let mut letters = word.chars();
            letters.next().map_or_else(String::new, |first| {
                first.to_uppercase().chain(letters).collect()
            })
        };
        Kind {
            words: words.split_whitespace().map(capital).collect(),
            least_value,
        }
    }

    /// Whether the card is of the kind; one of every creature type has each word that is no card type.
    fn has(&self, card: &DeckCard) -> bool {
        const TYPES: [&str; 7] = [
            "Artifact",
            "Aura",
            "Basic",
            "Creature",
            "Equipment",
            "Instant",
            "Land",
        ];
        card.mana_value >= self.least_value
            && self.words.iter().all(|word| {
                card.words.contains(word)
                    || (card.every_creature_type && !TYPES.contains(&word.as_str()))
            })
    }
}

/// What the commander lets a deck hold.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Rulebreaker {
    /// Cards of any color identity.
    any_identity: Vec<Kind>,
    /// Cards whose color identity can have one more color, the same for all of them.
    one_more_color: Vec<Kind>,
    /// "A deck with this commander has no maximum deck size."
    pub no_maximum: bool,
}

/// A card of a deck as the rules of a deck see it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DeckCard {
    /// The words of its type line, the front face's.
    pub words: Vec<String>,
    /// Whether it is every creature type (changeling), which holds in a deck too (CR 604.3).
    pub every_creature_type: bool,
    /// Its mana value.
    pub mana_value: u32,
    /// Its color identity.
    pub identity: ColorSet,
}

impl DeckCard {
    /// The card as the engine has it.
    pub fn of(card: &CardDefinition) -> Self {
        let words = card
            .supertypes
            .iter()
            .map(|word| format!("{word:?}"))
            .chain(card.types.iter().map(|word| format!("{word:?}")))
            .chain(card.subtypes.iter().map(|word| word.0.clone()))
            .collect();
        DeckCard {
            words,
            every_creature_type: card
                .rules
                .iter()
                .any(|rule| matches!(&**rule, Ability::Keyword(Keyword::Changeling))),
            mana_value: card.mana_value(),
            identity: card.color_identity(),
        }
    }
}

/// Reads the sentence after "Rulebreaker —", with or without its period; none for a wording not known here.
pub fn read_rulebreaker(sentence: &str) -> Option<Rulebreaker> {
    let text = sentence.trim().trim_end_matches('.');
    if text == "A deck with this commander has no maximum deck size" {
        return Some(Rulebreaker {
            no_maximum: true,
            ..Rulebreaker::default()
        });
    }
    let mut read = Rulebreaker::default();
    if let Some((_, rest)) = text.split_once(" is your commander, the color identity of ") {
        let kinds = rest
            .strip_suffix(", and your deck can have any basic land cards")?
            .strip_suffix(
                " cards in your deck can include one color of your choice not in your commander's color identity",
            )?;
        read.one_more_color = kinds
            .split(" and ")
            .map(|kind| Kind::new(kind, 0))
            .collect();
        read.any_identity.push(Kind::new("basic land", 0));
        return Some(read);
    }
    let held = text.strip_prefix("A deck with this commander can have ")?;
    if let Some(kind) = held
        .strip_prefix("any ")
        .and_then(|rest| rest.strip_suffix(" cards"))
        .filter(|kind| matches!(*kind, "land" | "basic land"))
    {
        read.any_identity.push(Kind::new(kind, 0));
        return Some(read);
    }
    let held = held.strip_suffix(" of any color identity and any basic land cards")?;
    let (kinds, least) = match held.split_once(" cards with mana value ") {
        Some((kinds, value)) => (kinds, value.strip_suffix(" or greater")?.parse().ok()?),
        None => (held.strip_suffix(" cards")?, 0),
    };
    read.any_identity = kinds
        .split(" and ")
        .map(|kind| Kind::new(kind, least))
        .collect();
    read.any_identity.push(Kind::new("basic land", 0));
    Some(read)
}

/// The Rulebreaker sentences among the rules of a card.
pub fn rulebreakers(card: &CardDefinition) -> impl Iterator<Item = Rulebreaker> + '_ {
    card.rules.iter().filter_map(|rule| match &**rule {
        Ability::Rule {
            rule: GameRule::R116Rulebreaker(sentence),
            ..
        } => read_rulebreaker(sentence),
        _ => None,
    })
}

/// The Rulebreaker sentence of a printed rules text.
pub fn printed_rulebreaker(text: &str) -> Option<Rulebreaker> {
    text.lines()
        .find_map(|line| line.strip_prefix("Rulebreaker \u{2014} "))
        .and_then(read_rulebreaker)
}

/// The places among `cards` of those outside `identity` that no commander's sentence lets the deck hold. The color a
/// sentence leaves to the player is the one with which the fewest cards are outside.
pub fn outside_identity(
    rules: &[Rulebreaker],
    cards: &[DeckCard],
    identity: ColorSet,
) -> Vec<usize> {
    let any = |card: &DeckCard| {
        rules
            .iter()
            .flat_map(|rule| &rule.any_identity)
            .any(|kind| kind.has(card))
    };
    let outside: Vec<usize> = (0..cards.len())
        .filter(|at| !cards[*at].identity.is_subset_of(identity) && !any(&cards[*at]))
        .collect();
    rules
        .iter()
        .filter(|rule| !rule.one_more_color.is_empty())
        .fold(outside, |outside, rule| {
            let left = |color: Color| -> Vec<usize> {
                let wider = identity.with(color);
                outside
                    .iter()
                    .copied()
                    .filter(|at| {
                        let card = &cards[*at];
                        !(card.identity.is_subset_of(wider)
                            && rule.one_more_color.iter().any(|kind| kind.has(card)))
                    })
                    .collect()
            };
            [
                Color::White,
                Color::Blue,
                Color::Black,
                Color::Red,
                Color::Green,
            ]
            .into_iter()
            .map(left)
            .min_by_key(Vec::len)
            .unwrap_or_default()
        })
}
