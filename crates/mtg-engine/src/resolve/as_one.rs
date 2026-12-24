//! Questions of a resolution that belong together: the types of several mana added at once, and the same yes or no or
//! the same small choice about each of several cards. The table asks them as one question (`AsOne`) and gives one answer
//! (`Answer::AsOne`), which the engine takes as the answers to the single questions one after the other, so the log and
//! the states are those of a player who answered each.
//!
//! Nothing may be learnt between the single questions: every card asked about is one the player sees, and what follows
//! an answer moves, marks or ends that card alone, with no draw, no look, no roll and no further choice.

use mtg_cards::cost::{Cost, CostItem};
use mtg_cards::effect::{Destination, Effect};
use mtg_cards::refs::{Pred, Ref};
use mtg_cards::value::Amount;
use mtg_core::ids::{ObjectId, PlayerId};
use serde::{Deserialize, Serialize};

use super::{Progress, Resolving, prim, rules_of, run_step, scope_of, tree};
use crate::choose::{Choice, Target};
use crate::decision::{Answer, Decision, DecisionKind};
use crate::error::{EngineError, IllegalAnswer};
use crate::object::ObjectRef;
use crate::state::GameState;
use crate::zones::Zone;

/// The most questions asked as one; what is left over is asked again.
const MOST: u32 = 99;

/// The questions that are asked with the pending one, each answered like it.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
pub struct AsOne {
    /// How many answers the one answer holds, the pending question's first.
    pub times: u32,
    /// The card each answer is about, in the order they are carried out; empty for the types of several mana.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    #[cfg_attr(feature = "ts", ts(as = "Option<Vec<ObjectId>>", optional))]
    pub cards: Vec<ObjectId>,
    /// The most times the answer may be yes, when the player cannot pay for more.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub most_yes: Option<u32>,
}

impl AsOne {
    /// Checks that `answers` holds one answer `asked` allows for each question and no more yeses than can be paid for.
    pub(crate) fn check(
        &self,
        asked: &DecisionKind,
        answers: &[Answer],
    ) -> Result<(), IllegalAnswer> {
        let expected = usize::try_from(self.times).unwrap_or(usize::MAX);
        if answers.len() != expected {
            return Err(IllegalAnswer::WrongCount {
                expected,
                got: answers.len(),
            });
        }
        for answer in answers {
            match (asked, answer) {
                (DecisionKind::YesNo(options), Answer::YesNo(choice)) if options.only_no => {
                    if choice.0 {
                        return Err(IllegalAnswer::NotOffered("yes"));
                    }
                }
                (DecisionKind::YesNo(_), Answer::YesNo(_)) => {}
                (DecisionKind::ChooseOption(options), Answer::ChooseOption(choice)) => {
                    if choice.0 >= options.options.len() {
                        return Err(IllegalAnswer::NotOffered("option"));
                    }
                }
                (asked, answer) => {
                    return Err(IllegalAnswer::WrongKind {
                        expected: asked.name(),
                        got: answer.name(),
                    });
                }
            }
        }
        let yes = answers
            .iter()
            .filter(|answer| matches!(answer, Answer::YesNo(choice) if choice.0))
            .count();
        match self.most_yes {
            Some(most) if yes > usize::try_from(most).unwrap_or(usize::MAX) => {
                Err(IllegalAnswer::Unaffordable("every yes"))
            }
            _ => Ok(()),
        }
    }
}

/// The questions that belong to `decision`, the pending one of a resolution; `None` when it stands alone.
pub fn as_one(state: &GameState, decision: &Decision) -> Option<AsOne> {
    if !matches!(
        decision.kind,
        DecisionKind::YesNo(_) | DecisionKind::ChooseOption(_)
    ) {
        return None;
    }
    let resolving = state.resolving()?;
    let effect = standing_at(state, resolving)?;
    let now = question(state, resolving)?;
    if now.kind != decision.kind {
        return None;
    }
    if matches!(effect, Effect::AddMana { .. }) {
        return mana(state, resolving, &now);
    }
    each_card(state, resolving, &effect, &now)
}

/// The card the pending question is about, when a repeat asks it about each of several.
pub(crate) fn card_now(state: &GameState) -> Option<ObjectId> {
    let resolving = state.resolving()?;
    let bind = repeat_bind(state, resolving)?;
    bound(resolving, &bind)?
        .first()
        .and_then(|target| target.object().map(|object| object.id))
}

/// The effect the resolution stands at.
fn standing_at(state: &GameState, resolving: &Resolving) -> Option<Effect> {
    let object = state.object(resolving.object)?;
    let rules = rules_of(state, object)?;
    tree::effect_at(
        rules.effects(),
        &object.choices().modes,
        &resolving.position,
    )
    .cloned()
}

/// What the step at which `resolving` stands asks.
fn question(state: &GameState, resolving: &Resolving) -> Option<Decision> {
    if !resolving.r115_continued.is_empty() {
        return None;
    }
    let object = state.object(resolving.object)?;
    let rules = rules_of(state, object)?;
    match run_step(state, resolving, object, &rules, prim::run) {
        Ok(Progress::Ask(decision)) => Some(decision),
        _ => None,
    }
}

/// Mana whose types are picked one by one: the step asks the same question again after each answer.
fn mana(state: &GameState, resolving: &Resolving, now: &Decision) -> Option<AsOne> {
    let mut ahead = resolving.clone();
    let mut times = 1;
    while times < MOST {
        ahead.journal.push((now.player, Choice::Option(0)));
        if question(state, &ahead).as_ref() != Some(now) {
            break;
        }
        times += 1;
    }
    (times > 1).then_some(AsOne {
        times,
        ..AsOne::default()
    })
}

/// The name the repeat around the step binds its item to, when the step is all the repeat does for each.
fn repeat_bind(state: &GameState, resolving: &Resolving) -> Option<String> {
    let object = state.object(resolving.object)?;
    let rules = rules_of(state, object)?;
    let (0, path) = resolving.position.split_last()? else {
        return None;
    };
    let (0, path) = path.split_last()? else {
        return None;
    };
    match tree::effect_at(rules.effects(), &object.choices().modes, path)? {
        Effect::RepeatEach { bind, effects, .. } if effects.len() == 1 => Some(bind.clone()),
        _ => None,
    }
}

/// What `name` is bound to.
fn bound<'a>(resolving: &'a Resolving, name: &str) -> Option<&'a Vec<Target>> {
    resolving.bindings.get(name)
}

/// The same question about each card a repeat has left, for as long as one player is asked.
fn each_card(
    state: &GameState,
    resolving: &Resolving,
    effect: &Effect,
    now: &Decision,
) -> Option<AsOne> {
    if !resolving.journal.is_empty()
        || matches!(&now.kind, DecisionKind::YesNo(options) if options.only_no)
    {
        return None;
    }
    let bind = repeat_bind(state, resolving)?;
    if !asks_and_ends(effect, &bind) || asks_again(state, resolving, now) {
        return None;
    }
    let first = seen_card(state, now.player, bound(resolving, &bind)?.first()?)?;
    let left = bound(resolving, &prim::left_name(&bind))?;
    let price = life_asked(state, resolving, effect);
    let mut cards = vec![first];
    for item in left {
        let mut ahead = resolving.clone();
        ahead.bindings.insert(bind.clone(), vec![*item]);
        let same = question(state, &ahead)
            .is_some_and(|next| next.player == now.player && alike(&next.kind, &now.kind))
            && life_asked(state, &ahead, effect) == price;
        let Some(card) = seen_card(state, now.player, item).filter(|_| same) else {
            break;
        };
        cards.push(card);
        if cards.len() >= usize::try_from(MOST).unwrap_or(usize::MAX) {
            break;
        }
    }
    let times = u32::try_from(cards.len()).ok()?;
    if times < 2 {
        return None;
    }
    let most_yes = match price {
        Some(price) if price > 0 => {
            let life = u32::try_from(state.player(now.player)?.life()).unwrap_or(0);
            Some(life / price).filter(|most| *most < times)
        }
        _ => None,
    };
    Some(AsOne {
        times,
        cards,
        most_yes,
    })
}

/// Whether an answer to `now` leads to another question of the same step: a second player asked about the same card.
fn asks_again(state: &GameState, resolving: &Resolving, now: &Decision) -> bool {
    let answers = match now.kind {
        DecisionKind::YesNo(_) => vec![Choice::YesNo(false), Choice::YesNo(true)],
        _ => vec![Choice::Option(0)],
    };
    answers.into_iter().any(|answer| {
        let mut ahead = resolving.clone();
        ahead.journal.push((now.player, answer));
        question(state, &ahead).is_some()
    })
}

/// Whether two questions of one effect are the same but for the card their words name.
pub(crate) fn alike(one: &DecisionKind, other: &DecisionKind) -> bool {
    match (one, other) {
        (DecisionKind::YesNo(one), DecisionKind::YesNo(other)) => {
            one.source == other.source && one.only_no == other.only_no
        }
        (DecisionKind::ChooseOption(one), DecisionKind::ChooseOption(other)) => {
            one.source == other.source && one.options == other.options
        }
        _ => false,
    }
}

/// The card `item` names, while `player` sees which card it is.
fn seen_card(state: &GameState, player: PlayerId, item: &Target) -> Option<ObjectId> {
    let ObjectRef { id, counter } = item.object()?;
    let object = state
        .object(id)
        .filter(|found| found.counter() == counter)?;
    let seen = match object.zone() {
        Zone::Hand(owner) => owner == player || state.is_shown_to(player, id),
        Zone::Library(_) => state.is_shown_to(player, id),
        _ => state.may_look_at(player, id),
    };
    seen.then_some(id)
}

/// The life a yes costs; `None` for a question without a price.
fn life_asked(state: &GameState, resolving: &Resolving, effect: &Effect) -> Option<u32> {
    let Effect::Pay { cost, .. } = effect else {
        return None;
    };
    let amount = only_life(cost)?;
    let object = state.object(resolving.object)?;
    let rules = rules_of(state, object)?;
    let life = scope_of(state, object, resolving, &rules)
        .amount(amount)
        .ok()?;
    u32::try_from(life).ok()
}

/// The amount of a cost that is life and nothing else.
fn only_life(cost: &Cost) -> Option<&Amount> {
    match cost.0.as_slice() {
        [CostItem::PayLife(amount)] => Some(amount),
        _ => None,
    }
}

/// Whether `effect` asks one question about the card bound to `bind` and what follows ends with that card (`ends`). A
/// price other than life asks again (which mana, which card), so it stands alone.
fn asks_and_ends(effect: &Effect, bind: &str) -> bool {
    let all = |list: &[Effect]| list.iter().all(|effect| ends(effect, bind));
    match effect {
        Effect::May { effects, .. } => all(effects),
        Effect::Pay {
            cost,
            times,
            paid,
            unpaid,
            ..
        } => only_life(cost).is_some() && *times == Amount::Fixed(1) && all(paid) && all(unpaid),
        Effect::OneOf { options, .. } => options.iter().all(|list| all(list)),
        _ => false,
    }
}

/// Whether `effect` does one thing to the card bound to `bind`, shows nothing and asks nothing.
fn ends(effect: &Effect, bind: &str) -> bool {
    let card = |what: &Ref| matches!(what, Ref::Bound(name) if name == bind);
    let only = |filter: &[Pred]| matches!(filter, [Pred::Is(what)] if card(what));
    match effect {
        Effect::Move { what, to, .. } => {
            card(what)
                && matches!(
                    to,
                    Destination::Hand | Destination::Graveyard | Destination::Library { .. }
                )
        }
        Effect::Destroy { what, .. }
        | Effect::Exile { what, .. }
        | Effect::Tap { what, .. }
        | Effect::Untap { what, .. } => card(what),
        Effect::Attach { what, to, .. } => card(what) && *to == Ref::This,
        Effect::PutCounters { on, .. } => card(on),
        Effect::Sacrifice { filter, count, .. }
        | Effect::Discard {
            filter: Some(filter),
            count,
            random: false,
            optional: false,
            ..
        } => only(&filter.0) && *count == Amount::Fixed(1),
        _ => false,
    }
}

impl crate::engine::Engine {
    /// The questions that belong to the pending one and may be answered with it (`Answer::AsOne`).
    pub fn as_one(&self) -> Option<AsOne> {
        as_one(self.state(), self.decision_owned()?)
    }

    /// Takes one answer to several questions: each is given in its turn. When the next question is not the one expected
    /// (a replacement effect asks something, a card is gone), the answers left are dropped and the question stands.
    pub(crate) fn apply_as_one(
        &mut self,
        answers: Vec<Answer>,
    ) -> Result<Vec<crate::events::Event>, EngineError> {
        let asked = self
            .decision_owned()
            .cloned()
            .ok_or(EngineError::NoDecision)?;
        let run = self
            .as_one()
            .ok_or(IllegalAnswer::NotOffered("one answer to several questions"))?;
        run.check(&asked.kind, &answers)?;
        let mut events = Vec::new();
        for (at, answer) in answers.into_iter().enumerate() {
            let expected = at == 0
                || self.decision_owned().is_some_and(|next| {
                    next.player == asked.player
                        && alike(&next.kind, &asked.kind)
                        && (run.cards.is_empty()
                            || card_now(self.state()) == run.cards.get(at).copied())
                });
            if !expected {
                break;
            }
            match self.apply(answer) {
                Ok(more) => events.extend(more),
                Err(error) if at == 0 => return Err(error),
                Err(_) => break,
            }
        }
        Ok(events)
    }
}
