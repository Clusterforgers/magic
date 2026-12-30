//! A word chosen as a permanent enters ("As this enchantment enters, choose Khans or Dragons."): the controller picks one
//! of the words, the permanent keeps it while it stays, and `Condition::EnteredAs` reads it.

use mtg_cards::trigger::{EntersChoice, ReplaceBy};
use mtg_core::card::Subtype;
use mtg_core::ids::{ObjectId, PlayerId};

use super::{Asked, Pass};
use crate::choose::{Choice, ChoiceOption, OptionOptions};
use crate::decision::{Decision, DecisionKind};
use crate::error::EngineError;
use crate::object::Chosen;

impl Pass<'_> {
    /// What `controller` chooses as the card enters for a choice of a kind (`ReplaceBy::Choose`) or of words
    /// (`ReplaceBy::ChooseWord`); nothing for any other effect.
    pub(super) fn e15f_chosen(
        &mut self,
        source: ObjectId,
        controller: PlayerId,
        by: &ReplaceBy,
    ) -> Result<Asked<Option<Chosen>>, EngineError> {
        match by {
            ReplaceBy::Choose(kind) => self.chooses(source, controller, *kind),
            ReplaceBy::ChooseWord(words) => self.e15f_chooses_word(source, controller, words),
            ReplaceBy::OpponentChooses(kind) => {
                // The controller names the opponent who chooses (as a player does for "an opponent" in a multiplayer
                // game); that opponent then makes the choice.
                let opponent = match self.chooses(source, controller, EntersChoice::Opponent)? {
                    Asked::Ask(decision) => return Ok(Asked::Ask(decision)),
                    Asked::Got(Some(Chosen::Player(opponent))) => opponent,
                    Asked::Got(_) => return Ok(Asked::Got(None)),
                };
                self.chooses(source, opponent, *kind)
            }
            _ => Ok(Asked::Got(None)),
        }
    }

    /// The word `controller` chooses among `words` as the card enters; asked unless there is one word or none.
    pub(super) fn e15f_chooses_word(
        &mut self,
        source: ObjectId,
        controller: PlayerId,
        words: &[String],
    ) -> Result<Asked<Option<Chosen>>, EngineError> {
        let picked = match words {
            [] => None,
            [_] => Some(0),
            _ => match self.answer() {
                None => {
                    return Ok(Asked::Ask(Decision {
                        player: controller,
                        kind: DecisionKind::ChooseOption(OptionOptions {
                            can_cancel: false,
                            barred: Vec::new(),
                            source,
                            options: words.iter().cloned().map(ChoiceOption::Label).collect(),
                            text: format!("Choose {}.", crate::wording::listed_or(words)),
                        }),
                    }));
                }
                Some((who, Choice::Option(index)))
                    if *who == controller && *index < words.len() =>
                {
                    Some(*index)
                }
                Some(other) => {
                    return Err(Self::invalid(format!(
                        "{other:?} is no answer to the choice of a word of {controller:?}"
                    )));
                }
            },
        };
        Ok(Asked::Got(picked.and_then(|index| {
            words.get(index).map(|word| chosen_word(word, words))
        })))
    }
}

/// The word as what was chosen: a creature type when every word is one ("choose Elemental, Elf, ... or Treefolk"), so
/// "the chosen type" reads it.
fn chosen_word(word: &str, words: &[String]) -> Chosen {
    let kind = |word: &str| Subtype(word.into());
    let is_type = |kind: &Subtype| kind.is_known() && kind.is_creature_type();
    if words.iter().all(|word| is_type(&kind(word))) {
        Chosen::CreatureType(kind(word))
    } else {
        Chosen::Word(word.to_owned())
    }
}

#[cfg(test)]
mod tests {
    //! Goal: a word chosen as a permanent enters is a creature type exactly when every word offered is one.
    use super::*;
    use rstest::rstest;

    #[rstest]
    #[case::types(&["Elf", "Goblin", "Kithkin"], true)]
    #[case::sides(&["Khans", "Dragons"], false)]
    #[case::one_word_is_a_type(&["Mirran", "Phyrexian"], false)]
    #[case::directions(&["left", "right"], false)]
    fn a_word_is_a_type_when_all_are(#[case] words: &[&str], #[case] types: bool) {
        let words: Vec<String> = words.iter().map(|word| (*word).to_owned()).collect();
        for word in &words {
            let chosen = chosen_word(word, &words);
            assert_eq!(matches!(chosen, Chosen::CreatureType(_)), types, "{word}");
        }
    }
}
