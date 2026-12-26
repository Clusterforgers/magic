//! Several choices made as a permanent enters (CR 614.12): "choose two colors" (`EntersChoice::Colors`), different
//! colours asked one after another, and "choose a color and a creature type" (`EntersChoice::ColorAndCreatureType`), a
//! colour then a creature type; the permanent remembers them together.

use mtg_cards::trigger::EntersChoice;
use mtg_core::card::Subtype;
use mtg_core::color::Color;
use mtg_core::ids::{ObjectId, PlayerId};

use super::{Asked, Pass};
use crate::choose::{Choice, ChoiceOption, OptionOptions};
use crate::decision::{Decision, DecisionKind};
use crate::error::EngineError;
use crate::object::Chosen;

/// The abilities `EntersChoice::R6001Abilities` chooses among, as the card words them.
pub(crate) const R6001_ABILITIES: [&str; 3] = ["first strike", "vigilance", "lifelink"];

/// Whether the kind is a choice of several values that `r4700_chooses` asks.
pub(super) const fn r4700_several(kind: EntersChoice) -> bool {
    matches!(
        kind,
        EntersChoice::Colors(_)
            | EntersChoice::ColorAndCreatureType
            | EntersChoice::Players(_)
            | EntersChoice::R6001Abilities(_)
            | EntersChoice::R111OpponentAndName
            | EntersChoice::R111NamesWithOpponent
            | EntersChoice::R115ColorAndOpponent
            | EntersChoice::R121CreatureNameAndType
    )
}

impl Pass<'_> {
    /// What `controller` chooses for a choice of several values as the card enters; nothing for any other kind.
    pub(super) fn r4700_chooses(
        &mut self,
        source: ObjectId,
        controller: PlayerId,
        kind: EntersChoice,
    ) -> Result<Asked<Option<Chosen>>, EngineError> {
        match kind {
            EntersChoice::Colors(count) => {
                let mut chosen: Vec<Color> = Vec::new();
                for _ in 0..count {
                    let left: Vec<Color> = Color::ALL
                        .iter()
                        .copied()
                        .filter(|color| !chosen.contains(color))
                        .collect();
                    let options = left.iter().copied().map(ChoiceOption::Color).collect();
                    let text = if chosen.is_empty() {
                        "Choose a color.".to_owned()
                    } else {
                        "Choose another color.".to_owned()
                    };
                    match self.r4700_pick(source, controller, options, text)? {
                        Asked::Ask(decision) => return Ok(Asked::Ask(decision)),
                        Asked::Got(Some(at)) => chosen.extend(left.get(at).copied()),
                        Asked::Got(None) => break,
                    }
                }
                Ok(Asked::Got(Some(Chosen::Colors(chosen))))
            }
            EntersChoice::ColorAndCreatureType => {
                let colors = Color::ALL
                    .iter()
                    .copied()
                    .map(ChoiceOption::Color)
                    .collect();
                let color = match self.r4700_pick(
                    source,
                    controller,
                    colors,
                    "Choose a color.".to_owned(),
                )? {
                    Asked::Ask(decision) => return Ok(Asked::Ask(decision)),
                    Asked::Got(at) => at.and_then(|at| Color::ALL.get(at).copied()),
                };
                let types = crate::choose::values::creature_types();
                let picked = match self.r4700_pick(
                    source,
                    controller,
                    types.clone(),
                    "Choose a creature type.".to_owned(),
                )? {
                    Asked::Ask(decision) => return Ok(Asked::Ask(decision)),
                    Asked::Got(at) => at.and_then(|at| types.get(at).cloned()),
                };
                let subtype = match picked {
                    Some(ChoiceOption::Label(name)) => Some(Subtype(name)),
                    _ => None,
                };
                Ok(Asked::Got(color.zip(subtype).map(|(color, subtype)| {
                    Chosen::ColorAndType(color, subtype)
                })))
            }
            EntersChoice::Players(count) => {
                let mut chosen: Vec<PlayerId> = Vec::new();
                for _ in 0..count {
                    let left: Vec<PlayerId> = self
                        .state
                        .turn_order_from(controller)
                        .into_iter()
                        .filter(|player| !chosen.contains(player))
                        .collect();
                    let options = left.iter().copied().map(ChoiceOption::Player).collect();
                    let text = if chosen.is_empty() {
                        "Choose a player.".to_owned()
                    } else {
                        "Choose another player.".to_owned()
                    };
                    match self.r4700_pick(source, controller, options, text)? {
                        Asked::Ask(decision) => return Ok(Asked::Ask(decision)),
                        Asked::Got(Some(at)) => chosen.extend(left.get(at).copied()),
                        Asked::Got(None) => break,
                    }
                }
                Ok(Asked::Got(Some(Chosen::Players(chosen))))
            }
            EntersChoice::R121CreatureNameAndType => self.r121_name_and_type(source, controller),
            EntersChoice::R115ColorAndOpponent => self.r115_color_and_opponent(source, controller),
            EntersChoice::R6001Abilities(count) => self.r6001_abilities(source, controller, count),
            EntersChoice::R111OpponentAndName | EntersChoice::R111NamesWithOpponent => {
                self.r111_chooses(source, controller, kind)
            }
            _ => Ok(Asked::Got(None)),
        }
    }

    /// A creature card name, then a creature type ("choose a creature card name and a creature type"), remembered
    /// together; nothing when either is left unchosen.
    fn r121_name_and_type(
        &mut self,
        source: ObjectId,
        controller: PlayerId,
    ) -> Result<Asked<Option<Chosen>>, EngineError> {
        let kind = EntersChoice::R121CreatureNameAndType;
        let name = match self.r4702_chooses_name(source, controller, kind, Vec::new())? {
            Asked::Ask(decision) => return Ok(Asked::Ask(decision)),
            Asked::Got(Some(Chosen::Name(name))) => Some(name),
            Asked::Got(_) => None,
        };
        let types = crate::choose::values::creature_types();
        let picked = match self.r4700_pick(
            source,
            controller,
            types.clone(),
            "Choose a creature type.".to_owned(),
        )? {
            Asked::Ask(decision) => return Ok(Asked::Ask(decision)),
            Asked::Got(at) => at.and_then(|at| types.get(at).cloned()),
        };
        let subtype = match picked {
            Some(ChoiceOption::Label(name)) => Some(Subtype(name)),
            _ => None,
        };
        Ok(Asked::Got(name.zip(subtype).map(|(name, subtype)| {
            Chosen::R121NameAndType(name, subtype)
        })))
    }

    /// A colour, then an opponent of `controller` ("choose a color and an opponent"), remembered together.
    fn r115_color_and_opponent(
        &mut self,
        source: ObjectId,
        controller: PlayerId,
    ) -> Result<Asked<Option<Chosen>>, EngineError> {
        let colors = Color::ALL
            .iter()
            .copied()
            .map(ChoiceOption::Color)
            .collect();
        let color =
            match self.r4700_pick(source, controller, colors, "Choose a color.".to_owned())? {
                Asked::Ask(decision) => return Ok(Asked::Ask(decision)),
                Asked::Got(at) => at.and_then(|at| Color::ALL.get(at).copied()),
            };
        let opponents: Vec<PlayerId> = self
            .state
            .turn_order_from(controller)
            .into_iter()
            .filter(|player| self.state.is_opponent(controller, *player))
            .collect();
        let options = opponents
            .iter()
            .copied()
            .map(ChoiceOption::Player)
            .collect();
        let opponent = match self.r4700_pick(
            source,
            controller,
            options,
            "Choose an opponent.".to_owned(),
        )? {
            Asked::Ask(decision) => return Ok(Asked::Ask(decision)),
            Asked::Got(at) => at.and_then(|at| opponents.get(at).copied()),
        };
        Ok(Asked::Got(color.zip(opponent).map(|(color, player)| {
            Chosen::R115ColorAndPlayer(color, player)
        })))
    }

    /// The different abilities from among first strike, vigilance, and lifelink `controller` chooses, `count` of them.
    fn r6001_abilities(
        &mut self,
        source: ObjectId,
        controller: PlayerId,
        count: u32,
    ) -> Result<Asked<Option<Chosen>>, EngineError> {
        let mut chosen: Vec<String> = Vec::new();
        for _ in 0..count {
            let left: Vec<&str> = R6001_ABILITIES
                .iter()
                .copied()
                .filter(|word| !chosen.iter().any(|taken| taken == word))
                .collect();
            let options = left
                .iter()
                .map(|word| ChoiceOption::Label((*word).to_owned()))
                .collect();
            let text = if chosen.is_empty() {
                "Choose an ability.".to_owned()
            } else {
                "Choose another ability.".to_owned()
            };
            match self.r4700_pick(source, controller, options, text)? {
                Asked::Ask(decision) => return Ok(Asked::Ask(decision)),
                Asked::Got(Some(at)) => {
                    chosen.extend(left.get(at).map(|word| (*word).to_owned()));
                }
                Asked::Got(None) => break,
            }
        }
        Ok(Asked::Got(Some(Chosen::Words(chosen))))
    }

    /// The index of the option `controller` picks: asked unless there is one option or none.
    fn r4700_pick(
        &mut self,
        source: ObjectId,
        controller: PlayerId,
        options: Vec<ChoiceOption>,
        text: String,
    ) -> Result<Asked<Option<usize>>, EngineError> {
        Ok(Asked::Got(match options.len() {
            0 => None,
            1 => Some(0),
            len => match self.answer() {
                None => {
                    return Ok(Asked::Ask(Decision {
                        player: controller,
                        kind: DecisionKind::ChooseOption(OptionOptions {
                            can_cancel: false,
                            barred: Vec::new(),
                            source,
                            options,
                            text,
                        }),
                    }));
                }
                Some((who, Choice::Option(index))) if *who == controller && *index < len => {
                    Some(*index)
                }
                Some(other) => {
                    return Err(Self::invalid(format!(
                        "{other:?} is no answer to the choice of {controller:?}"
                    )));
                }
            },
        }))
    }
}
