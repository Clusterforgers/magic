//! Equal triggers that wait together are answered once: the abilities behind the one that asks that come from equal
//! cards and run the same rules, and whether a later question of one of them is still the question that was answered.
//!
//! The engine asks every trigger for itself and each resolves alone, with priority between them. The table keeps the
//! one answer ([`SameQuestion`]) and gives it to the others in their turn; a trigger that asks something else than the first
//! did (other words, a target that is gone, a cost that cannot be paid) is asked anew. A group is read from the stack
//! and the queue of triggers alone, which every player sees.

use mtg_cards::ability::Ability;
use mtg_cards::cost::CostItem;
use mtg_cards::effect::{Effect, branches};
use mtg_core::ids::{ObjectId, PlayerId};

use super::Triggered;
use super::queue::PendingTrigger;
use crate::announce::What;
use crate::choose::{TargetChoice, TargetOptions};
use crate::decision::{Answer, Decision, DecisionKind};
use crate::engine::Engine;
use crate::object::GameObject;
use crate::state::GameState;
use crate::zones::Zone;

/// A question that equal triggers ask one after the other, with those that wait behind the one asking.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SameQuestion {
    player: PlayerId,
    asked: DecisionKind,
    /// Whether the player asked had a card left to draw.
    may_draw: bool,
    waiting: Waiting,
}

/// The triggers behind the one that asks.
#[derive(Debug, Clone, PartialEq, Eq)]
enum Waiting {
    /// They go on the stack after it, of the round of the queue they triggered in.
    Queue(u32, Vec<Triggered>),
    /// They lie under it on the stack.
    Stack(Vec<ObjectId>),
}

impl SameQuestion {
    /// How many triggers one answer stands for, the one that asks among them.
    pub fn times(&self) -> u32 {
        let behind = match &self.waiting {
            Waiting::Queue(_, triggers) => triggers.len(),
            Waiting::Stack(objects) => objects.len(),
        };
        u32::try_from(behind).unwrap_or(u32::MAX).saturating_add(1)
    }

    /// Whether the pending decision of `engine` is this question asked by one of the triggers that waited, and `answer`,
    /// which the first was given, still answers it.
    pub fn takes(&self, engine: &Engine, answer: &Answer) -> bool {
        let Some(decision) = engine.decision() else {
            return false;
        };
        self.asks_now(engine)
            && decision.player == self.player
            && (!self.may_draw || has_library(engine.state(), self.player))
            && same_kind(&self.asked, &decision.kind)
            && still_legal(&decision.kind, answer)
    }

    /// Whether the pending decision of `engine` is the payment that a yes to this question led one of the triggers that
    /// waited to.
    pub fn pays(&self, engine: &Engine, answer: &Answer) -> bool {
        matches!(answer, Answer::YesNo(yes) if yes.0)
            && self.asks_now(engine)
            && engine.decision().is_some_and(|decision| {
                decision.player == self.player && matches!(decision.kind, DecisionKind::PayMana(_))
            })
    }

    /// Whether one of the triggers that waited is the next to resolve.
    pub fn waits_on_top(&self, state: &GameState) -> bool {
        match &self.waiting {
            Waiting::Queue(..) => false,
            Waiting::Stack(objects) => state
                .zones
                .get(Zone::Stack)
                .last()
                .is_some_and(|top| objects.contains(top)),
        }
    }

    /// Whether any of the triggers that waited still waits or asks.
    pub fn stands(&self, engine: &Engine) -> bool {
        let state = engine.state();
        match &self.waiting {
            Waiting::Queue(round, triggers) => state
                .pending_triggers
                .iter()
                .any(|entry| entry.round == *round && triggers.contains(&entry.trigger)),
            Waiting::Stack(objects) => {
                let stack = state.zones.get(Zone::Stack);
                objects.iter().any(|object| stack.contains(object))
            }
        }
    }

    /// Whether one of the triggers that waited asks the pending decision.
    fn asks_now(&self, engine: &Engine) -> bool {
        match &self.waiting {
            Waiting::Queue(round, triggers) => engine
                .announced_trigger()
                .is_some_and(|entry| entry.round == *round && triggers.contains(&entry.trigger)),
            Waiting::Stack(objects) => {
                engine.announced_now().is_none()
                    && engine
                        .state()
                        .resolving()
                        .is_some_and(|resolving| objects.contains(&resolving.object()))
            }
        }
    }
}

impl Engine {
    /// The trigger the pending decision puts on the stack.
    fn announced_trigger(&self) -> Option<&PendingTrigger> {
        match &self.pending_announcement()?.what {
            What::Trigger(entry) => Some(entry),
            _ => None,
        }
    }

    /// The pending decision as a question that several equal triggers ask; `None` for one that stands alone, for one a
    /// hidden card may decide and for a yes that is paid with something else than mana, which each trigger asks for.
    pub fn same_question(&self) -> Option<SameQuestion> {
        let state = self.state();
        let decision = self.decision()?;
        if !asked_alike(decision) || self.decision_owned()?.player != decision.player {
            return None;
        }
        let waiting = if let Some(first) = self.announced_trigger() {
            let behind: Vec<Triggered> = state
                .pending_triggers
                .iter()
                .filter(|entry| {
                    entry.round == first.round
                        && entry.trigger.controller == first.trigger.controller
                })
                .skip_while(|entry| entry.trigger != first.trigger)
                .skip(1)
                .take_while(|entry| equal_waiting(state, first, entry))
                .map(|entry| entry.trigger.clone())
                .collect();
            Waiting::Queue(first.round, behind)
        } else {
            if self.pending_announcement().is_some() {
                return None;
            }
            let first = state.object(state.resolving()?.object())?;
            if costs_more_than_mana(first.ability()?.rules()) {
                return None;
            }
            let stack = state.zones.get(Zone::Stack);
            let behind: Vec<ObjectId> = stack
                .iter()
                .rev()
                .filter(|id| **id != first.id())
                .map_while(|id| state.object(*id))
                .take_while(|other| equal_on_stack(state, first, other))
                .map(GameObject::id)
                .collect();
            Waiting::Stack(behind)
        };
        let same = SameQuestion {
            player: decision.player,
            asked: decision.kind.clone(),
            may_draw: has_library(state, decision.player),
            waiting,
        };
        (same.times() > 1).then_some(same)
    }

    /// The triggers on top of the stack that are equal and aim at nothing, the next to resolve first: whoever lets one of
    /// them resolve is asked the same about the next.
    pub fn equal_on_top(&self) -> Vec<ObjectId> {
        let state = self.state();
        let waiting = state.zones.get(Zone::Stack).iter().rev();
        let mut waiting = waiting.map_while(|id| state.object(*id));
        let Some(first) = waiting.next() else {
            return Vec::new();
        };
        let aims = |object: &GameObject| !object.choices().targets.is_empty();
        if first
            .ability()
            .is_none_or(|ability| ability.cause.is_none())
            || aims(first)
        {
            return Vec::new();
        }
        let behind = waiting.take_while(|next| !aims(next) && equal_on_stack(state, first, next));
        std::iter::once(first)
            .chain(behind)
            .map(GameObject::id)
            .collect()
    }
}

/// Whether `player` has a card left to draw.
fn has_library(state: &GameState, player: PlayerId) -> bool {
    !state.zones.get(Zone::Library(player)).is_empty()
}

/// Whether `decision` is one that equal triggers ask in the same words, and that no hidden card decides.
fn asked_alike(decision: &Decision) -> bool {
    match &decision.kind {
        DecisionKind::YesNo(options) => {
            !options.unseen && !options.foreign && !options.commander_return && !options.only_no
        }
        DecisionKind::ChooseOption(options) => !options.can_cancel,
        DecisionKind::ChooseMode(options) => !options.can_cancel,
        DecisionKind::ChooseTargets(options) => plain_targets(options),
        _ => false,
    }
}

/// Whether the targets are those of a trigger, with no amount to share and nothing that ties one to another.
fn plain_targets(options: &TargetOptions) -> bool {
    options.triggered
        && options.divide.is_none()
        && options.together.is_none()
        && options.total.is_none()
        && options.apart.is_empty()
        && !options.keeps
}

/// Whether two questions are the same but for the card that asks. Of the targets only what is asked for is compared:
/// `still_legal` looks at those that were chosen.
fn same_kind(one: &DecisionKind, other: &DecisionKind) -> bool {
    match (one, other) {
        (DecisionKind::YesNo(one), DecisionKind::YesNo(other)) => {
            let mut other = other.clone();
            other.source = one.source;
            *one == other
        }
        (DecisionKind::ChooseOption(one), DecisionKind::ChooseOption(other)) => {
            one.options == other.options && one.text == other.text
        }
        (DecisionKind::ChooseMode(one), DecisionKind::ChooseMode(other)) => {
            let mut other = other.clone();
            other.source = one.source;
            *one == other
        }
        (DecisionKind::ChooseTargets(one), DecisionKind::ChooseTargets(other)) => {
            plain_targets(other)
                && one.spec == other.spec
                && one.mode == other.mode
                && one.wording == other.wording
        }
        _ => false,
    }
}

/// Whether every target of `answer` may still be chosen, as many as are asked for; any other answer to the same
/// question is as legal as it was.
fn still_legal(asked: &DecisionKind, answer: &Answer) -> bool {
    match (asked, answer) {
        (
            DecisionKind::ChooseTargets(options),
            Answer::ChooseTargets(TargetChoice::Targets(targets)),
        ) => {
            let count = u32::try_from(targets.len()).unwrap_or(u32::MAX);
            (options.min..=options.max).contains(&count)
                && targets.iter().all(|target| options.legal.contains(target))
        }
        (DecisionKind::ChooseTargets(_), _) => false,
        _ => true,
    }
}

/// The name of the card with the ability, while that card lies face up.
fn open_name(state: &GameState, source: ObjectId) -> Option<&str> {
    let object = state.source_object(source)?;
    object
        .face_down()
        .is_none()
        .then(|| object.card().name.as_str())
}

/// Whether two triggers in the queue come from equal cards and run the same rules.
fn equal_waiting(state: &GameState, one: &PendingTrigger, other: &PendingTrigger) -> bool {
    let (a, b) = (&one.trigger, &other.trigger);
    let name = open_name(state, a.source.id);
    a.delayed.is_none()
        && b.delayed.is_none()
        && name.is_some()
        && name == open_name(state, b.source.id)
        && same_rules(one.rules(), other.rules())
}

/// Whether two objects on the stack are triggers of one player from equal cards with the same rules.
fn equal_on_stack(state: &GameState, one: &GameObject, other: &GameObject) -> bool {
    let (Some(a), Some(b)) = (one.ability(), other.ability()) else {
        return false;
    };
    let name = open_name(state, a.source.id);
    a.cause.is_some()
        && b.cause.is_some()
        && a.delayed.is_none()
        && b.delayed.is_none()
        && one.controller() == other.controller()
        && one.choices().modes == other.choices().modes
        && name.is_some()
        && name == open_name(state, b.source.id)
        && same_rules(a.rules(), b.rules())
}

/// Whether two abilities are one: the same place in memory, as triggers of one card mostly are, or equal word for word.
fn same_rules(one: &Ability, other: &Ability) -> bool {
    std::ptr::eq(one, other) || one == other
}

/// Whether a yes to one of the trigger's questions is paid with something else than mana: life, a sacrifice, a card. One
/// press never pays that several times.
fn costs_more_than_mana(rules: &Ability) -> bool {
    fn costs(effect: &Effect, may: bool) -> bool {
        let here = match effect {
            Effect::Pay { cost, .. } => {
                !cost.0.iter().all(|item| matches!(item, CostItem::Mana(_)))
            }
            Effect::LoseLife { who, .. } => may && who.is_you(),
            Effect::Sacrifice { .. } | Effect::Discard { .. } => may,
            _ => false,
        };
        let may = may || matches!(effect, Effect::May { .. });
        here || branches(effect)
            .into_iter()
            .flatten()
            .any(|inside| costs(inside, may))
    }
    rules.effects().iter().any(|effect| costs(effect, false))
}
