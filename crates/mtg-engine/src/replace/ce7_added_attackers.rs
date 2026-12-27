//! The attacking tokens a replacement effect adds (Doubling Season) each attack what their controller chooses, as the
//! tokens the effect itself makes do (CR 508.4; the Blade of Selves ruling on added myriad tokens).
//!
//! What the choice is among comes from the effect that resolves: the player a myriad copy was made for and the
//! planeswalkers they control, the same where the effect names "that player or a planeswalker they control", anything its
//! controller could attack where it names nothing. A token made to attack one named player has no choice.

use mtg_core::ids::{ObjectId, PlayerId};
use serde_json::Value;

use super::{Item, Pass};
use crate::choose::{Choice, ChoiceOption, OptionOptions};
use crate::combat::{AttackTarget, defenders_for, defending_player};
use crate::decision::{Decision, DecisionKind};
use crate::error::EngineError;
use crate::tokens::{AIM_EACH as EACH, TokenCreated};

/// What an added token may attack.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Among {
    /// What the token it was added to attacks.
    Same,
    /// The player that token attacks and the planeswalkers they control.
    OnePlayer,
    /// Whatever its controller could attack.
    Any,
}

/// What the attacking tokens of an effect are chosen among, read off the written form of the rules that resolve.
fn among(rules: &Value) -> Among {
    match rules {
        Value::Array(items) => items.iter().map(among).find(|found| *found != Among::Same),
        Value::Object(map) => {
            if map.contains_key("MyriadCopies") {
                Some(Among::OnePlayer)
            } else if map.get("attacking") == Some(&Value::Bool(true)) {
                match map.get("against") {
                    None => Some(Among::Any),
                    Some(against) if against.get("Union").is_some() => Some(Among::OnePlayer),
                    Some(_) => None,
                }
            } else {
                map.values().map(among).find(|found| *found != Among::Same)
            }
        }
        _ => None,
    }
    .unwrap_or(Among::Same)
}

impl Pass<'_> {
    /// Asks what the added tokens attack and has them attack that.
    pub(super) fn ce7_aim_added(&mut self) -> Result<Option<Decision>, EngineError> {
        if self.ce7_added.is_empty() {
            return Ok(None);
        }
        let Some(resolving) = self
            .state
            .resolving()
            .map(crate::resolve::Resolving::object)
        else {
            return Ok(None);
        };
        let rules = self.state.object(resolving).map(|object| {
            object.ability().map_or_else(
                || {
                    let printed = crate::ability_reader::printed_rules(object.card());
                    serde_json::to_value(printed.collect::<Vec<_>>())
                },
                |held| serde_json::to_value(held.rules()),
            )
        });
        let among = match rules {
            Some(Ok(rules)) => among(&rules),
            _ => Among::Same,
        };
        if among == Among::Same {
            return Ok(None);
        }
        // Tokens of one player with the same choice are aimed by one answer, or one after the other when that is asked.
        let mut groups: Vec<(PlayerId, Vec<AttackTarget>, Vec<ObjectId>)> = Vec::new();
        for object in self.ce7_added.clone() {
            let Some(token) = self.ce7_token(object).cloned() else {
                continue;
            };
            let Some(held) = token.attacking else {
                continue;
            };
            let targets = self.ce7_targets(among, token.controller, held);
            if targets.len() < 2 {
                continue;
            }
            match groups
                .iter_mut()
                .find(|(who, same, _)| *who == token.controller && *same == targets)
            {
                Some((_, _, tokens)) => tokens.push(object),
                None => groups.push((token.controller, targets, vec![object])),
            }
        }
        for (player, targets, tokens) in groups {
            if tokens.len() > 1 {
                match self.ce7_answer(player, targets.len() + 1)? {
                    None => {
                        return Ok(Some(self.ce7_question(resolving, &tokens, &targets)));
                    }
                    Some(index) => {
                        if let Some(chosen) = targets.get(index) {
                            for object in tokens {
                                self.ce7_aim(object, *chosen);
                            }
                            continue;
                        }
                    }
                }
            }
            for object in tokens {
                match self.ce7_answer(player, targets.len())? {
                    None => {
                        return Ok(Some(self.ce7_question(resolving, &[object], &targets)));
                    }
                    Some(index) => {
                        if let Some(chosen) = targets.get(index) {
                            self.ce7_aim(object, *chosen);
                        }
                    }
                }
            }
        }
        Ok(None)
    }

    /// What a token of `controller` that would attack `held` may attack instead.
    fn ce7_targets(
        &self,
        among: Among,
        controller: PlayerId,
        held: AttackTarget,
    ) -> Vec<AttackTarget> {
        let player = defending_player(self.state, held);
        defenders_for(self.state, controller)
            .into_iter()
            .filter(|target| {
                among == Among::Any
                    || (defending_player(self.state, *target) == player
                        && !matches!(target, AttackTarget::Planeswalker(walker)
                            if crate::battle::is_battle(self.state, *walker)))
            })
            .collect()
    }

    /// The next answer, an option below `most` by `player`; none when it is not given yet.
    fn ce7_answer(&mut self, player: PlayerId, most: usize) -> Result<Option<usize>, EngineError> {
        match self.answer() {
            None => Ok(None),
            Some((who, Choice::Option(index))) if *who == player && *index < most => {
                Ok(Some(*index))
            }
            Some(other) => Err(Self::invalid(format!(
                "{other:?} is no answer to what an added token attacks as it enters"
            ))),
        }
    }

    /// Has the token attack `chosen`.
    fn ce7_aim(&mut self, object: ObjectId, chosen: AttackTarget) {
        if let Some(token) = self.ce7_token(object) {
            token.attacking = Some(chosen);
        }
    }

    /// The token `object` of the batch.
    fn ce7_token(&mut self, object: ObjectId) -> Option<&mut TokenCreated> {
        self.slots.iter_mut().find_map(|slot| match &mut slot.item {
            Item::Tokens(run) => run.iter_mut().find(|token| token.object == object),
            Item::One(_) => None,
        })
    }

    /// Asks what the tokens attack; several may each be asked for.
    fn ce7_question(
        &mut self,
        source: ObjectId,
        tokens: &[ObjectId],
        targets: &[AttackTarget],
    ) -> Decision {
        let active = self.state.turn().active();
        let (player, name) = tokens
            .first()
            .and_then(|first| self.ce7_token(*first))
            .map_or_else(
                || (active, String::new()),
                |token| (token.controller, token.name.clone()),
            );
        let mut options: Vec<ChoiceOption> = targets
            .iter()
            .map(|target| match target {
                AttackTarget::Player(seat) => ChoiceOption::Player(*seat),
                AttackTarget::Planeswalker(walker) => ChoiceOption::Label(
                    self.state
                        .object(*walker)
                        .map_or_else(String::new, |o| o.card().name.clone()),
                ),
            })
            .collect();
        let text = if tokens.len() > 1 {
            options.push(ChoiceOption::Label(EACH.to_owned()));
            format!(
                "Choose what the {} added {name} tokens attack.",
                tokens.len()
            )
        } else {
            format!("Choose what the added {name} token attacks.")
        };
        Decision {
            player,
            kind: DecisionKind::ChooseOption(OptionOptions {
                can_cancel: false,
                barred: Vec::new(),
                source,
                options,
                text,
            }),
        }
    }
}
