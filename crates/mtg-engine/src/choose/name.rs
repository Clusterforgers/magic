//! `ChooseName`: a player names a card (CR 201.3). Any card may be named, so the decision carries no list: the client
//! searches the whole catalog itself and the answer is the name as text. A name is always given: for a seat that does not
//! answer it is `NameKinds::absent`.

use mtg_cards::CardDefinition;
use mtg_cards::refs::{Pred, Selector};
use mtg_core::card::{CardType, Supertype};
use mtg_core::ids::{ObjectId, PlayerId};
use serde::{Deserialize, Serialize};

use super::Choice;
use crate::answers::Outcome;
use crate::error::{EngineError, IllegalAnswer};
use crate::events::Event;
use crate::object::GameObject;
use crate::state::GameState;

/// The longest card name an answer may hold (the longest printed name has well under half of it).
pub const MAX_NAME_LEN: usize = 160;

/// What the player names.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
pub struct NameOptions {
    /// The object whose effect asks.
    pub source: ObjectId,
    /// What is named, in the words of the card ("Choose a card name."); empty when the engine gave none.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    #[cfg_attr(feature = "ts", ts(as = "Option<String>", optional))]
    pub text: String,
    /// What the card named must be and must not be; the client offers only such cards. Left out when any card will do.
    #[serde(default, skip_serializing_if = "NameKinds::is_any")]
    #[cfg_attr(feature = "ts", ts(as = "Option<NameKinds>", optional))]
    pub kinds: NameKinds,
    /// The names of the cards the chooser looked at just before naming ("look at an opponent's hand, then choose any
    /// card name"), in the order they were looked at; the look is logged as the permanent enters.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    #[cfg_attr(feature = "ts", ts(as = "Option<Vec<String>>", optional))]
    pub looked: Vec<String>,
}

/// What the card named must be and must not be ("a nonbasic land card name", "a noncreature, nonland card name", CR
/// 201.4a); any card will do when nothing is set.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
pub struct NameKinds {
    /// The card types it must have.
    #[serde(default)]
    pub is: Vec<CardType>,
    /// The card types it must not have.
    #[serde(default)]
    pub isnt: Vec<CardType>,
    /// Whether it must not be basic.
    #[serde(default)]
    pub nonbasic: bool,
}

/// The parts of a card with a name each: its faces or halves, else the card.
fn parts(card: &CardDefinition) -> impl Iterator<Item = &CardDefinition> {
    let whole = card.faces.is_empty().then_some(card);
    whole.into_iter().chain(&card.faces)
}

impl NameKinds {
    /// The kinds a selector of cards tells of.
    pub fn of(filter: &Selector) -> Self {
        let mut kinds = Self::default();
        for pred in &filter.0 {
            match pred {
                Pred::Type(kind) => kinds.is.push(*kind),
                Pred::Not(inner) => match &**inner {
                    Pred::Type(kind) => kinds.isnt.push(*kind),
                    Pred::Supertype(Supertype::Basic) => kinds.nonbasic = true,
                    _ => {}
                },
                _ => {}
            }
        }
        kinds
    }

    /// Whether any card may be named.
    pub fn is_any(&self) -> bool {
        *self == Self::default()
    }

    /// Whether a card with this definition may be named.
    pub fn fit(&self, card: &CardDefinition) -> bool {
        self.is.iter().all(|kind| card.types.contains(kind))
            && !self.isnt.iter().any(|kind| card.types.contains(kind))
            && !(self.nonbasic && card.supertypes.contains(&Supertype::Basic))
    }

    /// The names `card` may be called by here: each half of a split card, the back face, the Adventure or the flipped half
    /// is judged by its own characteristics (CR 201.4b to 201.4f).
    pub fn names(&self, card: &CardDefinition) -> Vec<String> {
        parts(card)
            .filter(|part| self.fit(part))
            .map(|part| part.name.clone())
            .collect()
    }

    /// Whether a card of the game bears the name `name` and may not be named. A name no card of the game bears is taken as
    /// given: the engine knows no other card.
    pub(crate) fn exclude(&self, state: &GameState, name: &str) -> bool {
        !self.is_any()
            && state
                .objects()
                .map(GameObject::whole_card)
                .flat_map(parts)
                .any(|part| part.name == name && !self.fit(part))
    }

    /// The name a seat that does not answer gives: a plain card nobody plays, of the kinds asked for.
    pub fn absent(&self) -> NameChoice {
        const PLAIN: [(&str, &[CardType]); 9] = [
            ("Storm Crow", &[CardType::Creature]),
            ("Jayemdae Tome", &[CardType::Artifact]),
            ("Lifeforce", &[CardType::Enchantment]),
            ("Healing Salve", &[CardType::Instant]),
            ("Stone Rain", &[CardType::Sorcery]),
            ("Remote Farm", &[CardType::Land]),
            ("Jace Beleren", &[CardType::Planeswalker]),
            ("Obsianus Golem", &[CardType::Artifact, CardType::Creature]),
            ("Ancient Den", &[CardType::Artifact, CardType::Land]),
        ];
        let fits = |types: &[CardType]| {
            self.is.iter().all(|kind| types.contains(kind))
                && !self.isnt.iter().any(|kind| types.contains(kind))
        };
        let name = PLAIN
            .iter()
            .find(|(_, types)| fits(types))
            .map_or("Storm Crow", |(name, _)| *name);
        NameChoice(name.to_owned())
    }

    /// The question for such a name: "Choose a nonbasic land card name."
    pub fn question(&self) -> String {
        if self.nonbasic && self.is.is_empty() {
            return "Choose a card name other than a basic land card name.".to_owned();
        }
        let word = |kind: &CardType| format!("{kind:?}").to_lowercase();
        let mut words: Vec<String> = self
            .isnt
            .iter()
            .map(|kind| format!("non{}", word(kind)))
            .collect();
        words.sort();
        let mut kind = words.join(", ");
        for next in self
            .nonbasic
            .then(|| "nonbasic".to_owned())
            .into_iter()
            .chain(self.is.iter().map(word))
            .chain(["card".to_owned()])
        {
            if !kind.is_empty() {
                kind.push(' ');
            }
            kind.push_str(&next);
        }
        let article = if kind.starts_with(['a', 'e', 'i']) {
            "an"
        } else {
            "a"
        };
        format!("Choose {article} {kind} name.")
    }
}

/// The answer to a name decision: the card name.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
pub struct NameChoice(pub String);

/// Whether the text can be a name: a single line of one to [`MAX_NAME_LEN`] characters.
pub fn is_name(text: &str) -> bool {
    !text.trim().is_empty()
        && text.chars().count() <= MAX_NAME_LEN
        && !text.chars().any(char::is_control)
}

/// Checks the answer; it is logged for the step that asked.
pub(crate) fn answer(player: PlayerId, choice: &NameChoice) -> Result<Outcome, EngineError> {
    let name = choice.0.trim().to_owned();
    if !is_name(&name) {
        return Err(IllegalAnswer::NotOffered("name").into());
    }
    Ok(Outcome::Events(vec![Event::ChoiceMade {
        player,
        choice: Choice::Name(name),
    }]))
}

#[cfg(test)]
mod tests {
    //! Goal: what a selector says of the card named is kept (types it must and must not have, no basic one), asked in those words and judged on a card; and a name is accepted when it is one line within the length limit, is trimmed, and is logged as the chooser's answer; an empty name, a control character or a name over the limit is refused; the name of a seat that does not answer is of the kinds asked for.
    use rstest::rstest;

    use mtg_cards::load::parse_json;

    use super::*;

    /// A card of this type line.
    fn of_types(types: &[CardType], basic: bool) -> CardDefinition {
        let card = types
            .iter()
            .fold(CardDefinition::new("Card"), |card, kind| {
                card.with_type(*kind)
            });
        if basic {
            card.with_supertype(Supertype::Basic)
        } else {
            card
        }
    }

    #[rstest]
    #[case::any("[]", "Choose a card name.", &[], &["land", "basic", "creature", "artifact", "golem"])]
    #[case::nonland(r#"[{"Not":{"Type":"Land"}}]"#, "Choose a nonland card name.", &["land", "basic"], &["creature", "artifact", "golem"])]
    #[case::creature(r#"[{"Type":"Creature"}]"#, "Choose a creature card name.", &["land", "basic", "artifact"], &["creature", "golem"])]
    #[case::artifact(r#"[{"Type":"Artifact"}]"#, "Choose an artifact card name.", &["land", "basic", "creature"], &["artifact", "golem"])]
    #[case::land(r#"[{"Type":"Land"}]"#, "Choose a land card name.", &["creature", "artifact", "golem"], &["land", "basic"])]
    #[case::two_out(r#"[{"Not":{"Type":"Land"}},{"Not":{"Type":"Creature"}}]"#, "Choose a noncreature, nonland card name.", &["land", "basic", "creature", "golem"], &["artifact"])]
    #[case::not_basic(r#"[{"Not":{"Supertype":"Basic"}}]"#, "Choose a card name other than a basic land card name.", &["basic"], &["land", "creature", "artifact", "golem"])]
    #[case::nonbasic_land(r#"[{"Type":"Land"},{"Not":{"Supertype":"Basic"}}]"#, "Choose a nonbasic land card name.", &["basic", "creature", "artifact", "golem"], &["land"])]
    fn the_kinds_of_a_name_are_asked_for_and_judged(
        #[case] filter: &str,
        #[case] question: &str,
        #[case] out: &[&str],
        #[case] fit: &[&str],
    ) {
        let kinds = NameKinds::of(&parse_json("filter", filter).unwrap());
        assert_eq!(kinds.question(), question);
        let absent = match kinds.absent().0.as_str() {
            "Storm Crow" => "creature",
            "Jayemdae Tome" => "artifact",
            "Remote Farm" => "land",
            other => panic!("{other}"),
        };
        assert!(fit.contains(&absent), "{absent}");
        let card = |word: &str| match word {
            "land" => of_types(&[CardType::Land], false),
            "basic" => of_types(&[CardType::Land], true),
            "creature" => of_types(&[CardType::Creature], false),
            "artifact" => of_types(&[CardType::Artifact], false),
            _ => of_types(&[CardType::Artifact, CardType::Creature], false),
        };
        for word in out {
            assert!(!kinds.fit(&card(word)), "{word}");
        }
        for word in fit {
            assert!(kinds.fit(&card(word)), "{word}");
        }
    }

    #[rstest]
    #[case::a_name("Llanowar Elves", Some("Llanowar Elves"))]
    #[case::trimmed("  Sol Ring ", Some("Sol Ring"))]
    #[case::nothing("", None)]
    #[case::only_spaces("  ", None)]
    #[case::a_split_card("Fire // Ice", Some("Fire // Ice"))]
    #[case::a_new_line("Sol\nRing", None)]
    #[case::too_long(&"x".repeat(MAX_NAME_LEN + 1), None)]
    fn a_name_is_one_short_line(#[case] text: &str, #[case] kept: Option<&str>) {
        let done = answer(PlayerId(0), &NameChoice(text.to_owned()));
        match (done, kept) {
            (Ok(Outcome::Events(events)), Some(name)) => assert_eq!(
                events,
                [Event::ChoiceMade {
                    player: PlayerId(0),
                    choice: Choice::Name(name.to_owned()),
                }]
            ),
            (Err(_), None) => {}
            (other, _) => panic!("{other:?}"),
        }
    }
}
