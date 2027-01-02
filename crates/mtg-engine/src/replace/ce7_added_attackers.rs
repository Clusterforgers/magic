//! The attacking tokens a replacement effect adds (Doubling Season) each attack what their controller chooses, as the
//! tokens the effect itself makes do (CR 508.4; the Blade of Selves ruling on added myriad tokens).
//!
//! What the choice is among comes from the effect that resolves: the player a myriad copy was made for and the
//! planeswalkers they control, the same where the effect names "that player or a planeswalker they control", anything its
//! controller could attack where it names nothing. A token made to attack one named player has no choice. Added tokens alike
//! are aimed by one question, how many attack whom, as those of the effect are.

use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;

use mtg_core::ids::{ObjectId, PlayerId};
use serde_json::Value;

use super::{Item, Pass};
use crate::choose::{
    AimedTokens, Choice, ChoiceOption, DivideOptions, OptionOptions, divide_check,
};
use crate::combat::{AttackTarget, defenders_for, defending_player};
use crate::decision::{Decision, DecisionKind};
use crate::error::EngineError;
use crate::events::Event;
use crate::state::GameState;
use crate::tokens::TokenCreated;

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

/// Added tokens alike with the same choice.
struct Alike {
    controller: PlayerId,
    /// What each may attack.
    targets: Vec<AttackTarget>,
    /// The first of them, for what they are.
    shown: TokenCreated,
    tokens: Vec<ObjectId>,
}

impl Alike {
    /// Whether `token`, with the choice among `targets`, is one of them.
    fn holds(&self, token: &TokenCreated, targets: &[AttackTarget]) -> bool {
        self.controller == token.controller
            && self.targets == targets
            && self.shown.back_up == token.back_up
            && (Arc::ptr_eq(&self.shown.definition, &token.definition)
                || self.shown.definition == token.definition)
    }

    /// The question how many of them attack whom.
    fn division(&self, state: &GameState, source: ObjectId) -> DivideOptions {
        let total = u32::try_from(self.tokens.len()).unwrap_or(u32::MAX);
        let shown = self.shown.shown();
        DivideOptions {
            up_to: false,
            source,
            total,
            among: self.targets.iter().map(|at| at.named(state)).collect(),
            text: format!(
                "Choose how many of the {total} added {} tokens attack each.",
                shown.name
            ),
            can_cancel: false,
            aimed: Some(AimedTokens {
                name: shown.name.clone(),
                power: shown.power.unwrap_or(0),
            }),
        }
    }

    /// The question what they attack: one for the only token, how many attack whom for several.
    fn question(&self, state: &GameState, source: ObjectId) -> Decision {
        let kind = if self.tokens.len() > 1 {
            DecisionKind::DivideAmount(self.division(state, source))
        } else {
            let options = self.targets.iter().map(|target| match target {
                AttackTarget::Player(seat) => ChoiceOption::Player(*seat),
                AttackTarget::Planeswalker(walker) => ChoiceOption::Label(
                    state
                        .object(*walker)
                        .map_or_else(String::new, |o| o.card().name.clone()),
                ),
            });
            DecisionKind::ChooseOption(OptionOptions {
                can_cancel: false,
                barred: Vec::new(),
                source,
                options: options.collect(),
                text: format!("Choose what the added {} token attacks.", self.shown.name),
            })
        };
        Decision {
            player: self.controller,
            kind,
        }
    }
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

/// The tokens an item makes: a run of them, or one that was taken out of its run to be read as it enters
/// (`r109_tokens_enter`).
fn tokens_mut(item: &mut Item) -> &mut [TokenCreated] {
    match item {
        Item::Tokens(run) => run,
        Item::One(Event::TokenCreated(token)) => std::slice::from_mut(token),
        Item::One(_) => &mut [],
    }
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
        let mut aims = BTreeMap::new();
        for group in self.ce7_alike(among) {
            let Some(chosen) = self.ce7_answer(resolving, &group)? else {
                return Ok(Some(group.question(self.state, resolving)));
            };
            aims.extend(group.tokens.into_iter().zip(chosen));
        }
        for slot in &mut self.slots {
            for token in tokens_mut(&mut slot.item) {
                if let Some(chosen) = aims.get(&token.object) {
                    token.attacking = Some(*chosen);
                }
            }
        }
        Ok(None)
    }

    /// The added tokens with more than one thing to attack, those alike together, in the order they are made.
    fn ce7_alike(&self, among: Among) -> Vec<Alike> {
        let added: BTreeSet<ObjectId> = self.ce7_added.iter().copied().collect();
        let mut tokens: Vec<&TokenCreated> = self
            .slots
            .iter()
            .flat_map(|slot| match &slot.item {
                Item::Tokens(run) => run.as_slice(),
                Item::One(Event::TokenCreated(token)) => std::slice::from_ref(token),
                Item::One(_) => &[],
            })
            .filter(|token| added.contains(&token.object))
            .collect();
        tokens.sort_by_key(|token| token.object);
        let mut choices: BTreeMap<(PlayerId, AttackTarget), Vec<AttackTarget>> = BTreeMap::new();
        let mut groups: Vec<Alike> = Vec::new();
        for token in tokens {
            let Some(held) = token.attacking else {
                continue;
            };
            let targets = choices
                .entry((token.controller, held))
                .or_insert_with(|| self.ce7_targets(among, token.controller, held));
            if targets.len() < 2 {
                continue;
            }
            match groups.iter_mut().find(|group| group.holds(token, targets)) {
                Some(group) => group.tokens.push(token.object),
                None => groups.push(Alike {
                    controller: token.controller,
                    targets: targets.clone(),
                    shown: token.clone(),
                    tokens: vec![token.object],
                }),
            }
        }
        groups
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

    /// What each token of `group` attacks by the next answer; none when it is not given yet.
    fn ce7_answer(
        &mut self,
        source: ObjectId,
        group: &Alike,
    ) -> Result<Option<Vec<AttackTarget>>, EngineError> {
        let division = group.division(self.state, source);
        match self.answer() {
            None => Ok(None),
            Some((who, Choice::Option(index)))
                if *who == group.controller
                    && group.tokens.len() == 1
                    && *index < group.targets.len() =>
            {
                Ok(Some(vec![group.targets[*index]]))
            }
            Some((who, Choice::Division(shares)))
                if *who == group.controller
                    && group.tokens.len() > 1
                    && divide_check(&division, shares).is_ok() =>
            {
                let each = shares.iter().zip(&group.targets);
                Ok(Some(
                    each.flat_map(|((_, share), at)| std::iter::repeat_n(*at, *share as usize))
                        .collect(),
                ))
            }
            Some(other) => Err(Self::invalid(format!(
                "{other:?} is no answer to what an added token attacks as it enters"
            ))),
        }
    }
}
