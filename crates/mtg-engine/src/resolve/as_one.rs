//! Questions of a resolution that belong together: the types of several mana added at once, and the same yes or no or
//! the same small choice about each of several cards. The table asks them as one question (`AsOne`) and gives one answer
//! (`Answer::AsOne`), which the engine takes as the answers to the single questions one after the other, so the log and
//! the states are those of a player who answered each.
//!
//! Nothing may be learnt between the single questions: every card asked about is one the player sees, and what follows
//! an answer moves, marks or ends that card alone, with no draw, no look, no roll and no further choice.
//!
//! A question whose answer leads straight to one more (`Then`) is asked with it: how much to pay with whether to pay, which
//! cards with whether to do it ("you may sacrifice a creature"),
//! where the cards of a search go with the search, the targets with the X that counts them, the cards of a cost with how
//! often it is paid or the X that counts them, the targets of one specification with those of the next. The engine still takes the answers in the order of the rules: X is announced before its targets
//! (CR 601.2b, 601.2c), and a cost paid three times picks its card three times.

use std::collections::VecDeque;

use mtg_cards::cost::{Cost, CostItem};
use mtg_cards::effect::{Destination, Effect};
use mtg_cards::refs::{Pred, Ref};
use mtg_cards::value::Amount;
use mtg_core::ids::{ObjectId, PlayerId};
use serde::{Deserialize, Serialize};

use super::{Progress, Resolving, prim, rules_of, run_step, scope_of, tree};
use crate::choose::{
    CardsChoice, CardsOptions, Choice, ChoiceTargets, LaterTargets, NumberChoice, NumberOptions,
    Target, TargetChoice, TargetOptions, YesNoChoice,
};
use crate::decision::{Answer, Decision, DecisionKind};
use crate::error::{EngineError, IllegalAnswer};
use crate::events::Event;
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
    /// The question the answer leads to, which a second answer may answer with it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub then: Option<Box<Then>>,
}

/// The question an answer leads to at once, with nothing learnt in between.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
pub enum Then {
    /// How much to pay, once the player says yes ("you may pay {X}").
    Number(NumberOptions),
    /// The targets X counts, once X is announced: from the least X to the greatest, each as many targets as X.
    Targets(TargetOptions),
    /// The cards that pay a cost any number of times, once the number is announced: one each time; or the cards a yes
    /// leads to ("you may sacrifice a creature").
    Cards(CardsOptions),
    /// The targets of the specifications after the one asked for, each chosen whatever the others are.
    Others(Vec<LaterTargets>),
    /// The targets each choice leads to, for the choices that have targets: a mode or a way to cast.
    Choices(Vec<ChoiceTargets>),
    /// The target that follows the card a cost takes; a card that is also a target pays before it is aimed at.
    Target(TargetOptions),
    /// Which of the cards a search finds go to the first of two places: this many, once more than that are found.
    Split(u32),
}

impl Then {
    /// Whether `kind` is the question this one stands for.
    const fn is(&self, kind: &DecisionKind) -> bool {
        matches!(
            (self, kind),
            (Then::Number(_), DecisionKind::ChooseNumber(_))
                | (
                    Then::Targets(_) | Then::Others(_) | Then::Choices(_) | Then::Target(_),
                    DecisionKind::ChooseTargets(_)
                )
                | (
                    Then::Cards(_) | Then::Split(_),
                    DecisionKind::ChooseCards(_)
                )
        )
    }

    /// Checks that `second` answers this question after `first`.
    fn check(&self, first: &Answer, second: &Answer) -> Result<(), IllegalAnswer> {
        match (self, first, second) {
            (
                Then::Number(options),
                Answer::YesNo(yes),
                Answer::ChooseNumber(NumberChoice::Number(number)),
            ) if yes.0 => {
                if *number < options.min
                    || options.max.is_some_and(|max| *number > max)
                    || options.except.contains(number)
                {
                    return Err(IllegalAnswer::NotOffered("number"));
                }
                Ok(())
            }
            (
                Then::Targets(options),
                Answer::ChooseNumber(NumberChoice::Number(x)),
                Answer::ChooseTargets(TargetChoice::Targets(targets)),
            ) => {
                let expected = usize::try_from(*x).unwrap_or(usize::MAX);
                if targets.len() != expected {
                    return Err(IllegalAnswer::WrongCount {
                        expected,
                        got: targets.len(),
                    });
                }
                let twice = targets
                    .iter()
                    .enumerate()
                    .any(|(at, target)| targets[..at].contains(target));
                if twice || targets.iter().any(|target| !options.legal.contains(target)) {
                    return Err(IllegalAnswer::NotOffered("target"));
                }
                Ok(())
            }
            (
                Then::Cards(options),
                Answer::ChooseNumber(NumberChoice::Number(times)),
                Answer::ChooseCards(cards),
            ) => {
                let expected = usize::try_from(*times).unwrap_or(usize::MAX);
                let cards = &cards.0;
                if cards.len() != expected {
                    return Err(IllegalAnswer::WrongCount {
                        expected,
                        got: cards.len(),
                    });
                }
                let twice = (cards.iter().enumerate()).any(|(at, card)| cards[..at].contains(card));
                if twice || cards.iter().any(|card| !options.from.contains(card)) {
                    return Err(IllegalAnswer::NotOffered("card"));
                }
                Ok(())
            }
            (Then::Cards(options), Answer::YesNo(yes), Answer::ChooseCards(cards)) if yes.0 => {
                let cards = &cards.0;
                let count = u32::try_from(cards.len()).unwrap_or(u32::MAX);
                if count < options.min || count > options.max {
                    return Err(IllegalAnswer::WrongCount {
                        expected: usize::try_from(options.min).unwrap_or(usize::MAX),
                        got: cards.len(),
                    });
                }
                let twice = (cards.iter().enumerate()).any(|(at, card)| cards[..at].contains(card));
                if twice || cards.iter().any(|card| !options.from.contains(card)) {
                    return Err(IllegalAnswer::NotOffered("card"));
                }
                Ok(())
            }
            (
                Then::Target(options),
                Answer::ChooseCards(card),
                Answer::ChooseTargets(TargetChoice::Targets(targets)),
                // No card takes the cast back, and nothing is aimed then.
            ) if card.0.len() == 1 => check_targets(options, targets, |_| false),
            (Then::Choices(all), choice, Answer::ChooseTargets(TargetChoice::Targets(targets))) => {
                let options = all
                    .iter()
                    .find(|one| one.choice == *choice)
                    .map(|one| &one.options)
                    .ok_or(IllegalAnswer::NotOffered("a second answer"))?;
                check_targets(options, targets, |_| false)
            }
            (Then::Split(count), Answer::ChooseCards(found), Answer::ChooseCards(kept)) => {
                let expected = usize::try_from(*count).unwrap_or(usize::MAX);
                if kept.0.len() != expected || found.0.len() <= expected {
                    return Err(IllegalAnswer::WrongCount {
                        expected,
                        got: kept.0.len(),
                    });
                }
                if kept.0.iter().any(|card| !found.0.contains(card)) {
                    return Err(IllegalAnswer::NotOffered("card"));
                }
                Ok(())
            }
            _ => Err(IllegalAnswer::NotOffered("a second answer")),
        }
    }
}

/// Checks the targets `answers` name, the first those asked for now, against what the questions after it offer.
fn check_others(later: &[LaterTargets], answers: &[Answer]) -> Result<(), IllegalAnswer> {
    let named = |answer: &Answer| match answer {
        Answer::ChooseTargets(TargetChoice::Targets(targets)) => Ok(targets.clone()),
        _ => Err(IllegalAnswer::NotOffered("a second answer")),
    };
    let chosen: Vec<Vec<Target>> = answers.iter().map(named).collect::<Result<_, _>>()?;
    for (LaterTargets { options, apart }, targets) in later.iter().zip(&chosen[1..]) {
        check_targets(options, targets, |target| {
            (apart.iter())
                .filter_map(|at| chosen.get(usize::try_from(*at).ok()?))
                .any(|earlier| earlier.contains(target))
        })?;
    }
    Ok(())
}

/// Checks that `targets` are as many as `options` asks for, each offered and none `taken`.
fn check_targets(
    options: &TargetOptions,
    targets: &[Target],
    taken: impl Fn(&Target) -> bool,
) -> Result<(), IllegalAnswer> {
    let count = u32::try_from(targets.len()).unwrap_or(u32::MAX);
    if count < options.min || count > options.max {
        return Err(IllegalAnswer::WrongCount {
            expected: usize::try_from(options.min).unwrap_or(usize::MAX),
            got: targets.len(),
        });
    }
    if targets
        .iter()
        .any(|target| !options.legal.contains(target) || taken(target))
    {
        return Err(IllegalAnswer::NotOffered("target"));
    }
    Ok(())
}

impl AsOne {
    /// A question that stands with the one it leads to.
    pub(crate) fn then(then: Then) -> AsOne {
        AsOne {
            times: 1,
            then: Some(Box::new(then)),
            ..AsOne::default()
        }
    }

    /// Checks that `answers` holds one answer `asked` allows for each question and no more yeses than can be paid for.
    pub(crate) fn check(
        &self,
        asked: &DecisionKind,
        answers: &[Answer],
    ) -> Result<(), IllegalAnswer> {
        if let Some(then) = &self.then {
            // The first answer alone leaves the second question to be asked.
            return match answers {
                [_] => Ok(()),
                _ if let Then::Others(later) = &**then => {
                    if answers.len() != later.len() + 1 {
                        return Err(IllegalAnswer::WrongCount {
                            expected: later.len() + 1,
                            got: answers.len(),
                        });
                    }
                    check_others(later, answers)
                }
                [first, second] => then.check(first, second),
                _ => Err(IllegalAnswer::WrongCount {
                    expected: 2,
                    got: answers.len(),
                }),
            };
        }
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
        DecisionKind::YesNo(_) | DecisionKind::ChooseOption(_) | DecisionKind::ChooseCards(_)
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
    if matches!(effect, Effect::Search { .. }) {
        return places(state, resolving, &effect, &now);
    }
    each_card(state, resolving, &effect, &now).or_else(|| amount(state, resolving, &now))
}

/// How much to pay, asked with whether to pay: a yes to the pending question asks for a number and nothing else.
fn amount(state: &GameState, resolving: &Resolving, now: &Decision) -> Option<AsOne> {
    if !matches!(&now.kind, DecisionKind::YesNo(options) if !options.only_no) {
        return None;
    }
    let mut ahead = resolving.clone();
    ahead.journal.push((now.player, Choice::YesNo(true)));
    match question(state, &ahead)? {
        // With one number to say there is nothing to ask beside yes and no.
        Decision {
            player,
            kind: DecisionKind::ChooseNumber(options),
        } if player == now.player && options.max.is_none_or(|max| max > options.min) => {
            Some(AsOne::then(Then::Number(options)))
        }
        _ => None,
    }
}

/// The place of each card a search finds, asked with the search: the next step has the searcher choose, among the cards
/// found and no others, which go to the first of two places.
fn places(
    state: &GameState,
    resolving: &Resolving,
    effect: &Effect,
    now: &Decision,
) -> Option<AsOne> {
    let (Effect::Search { bind, .. }, DecisionKind::ChooseCards(options)) = (effect, &now.kind)
    else {
        return None;
    };
    let object = state.object(resolving.object)?;
    let rules = rules_of(state, object)?;
    let mut next = resolving.position.clone();
    *next.last_mut()? += 1;
    let Effect::Choose {
        who: Ref::You,
        from: Ref::Bound(from),
        count,
        rest_as: Some(_),
        differ: None,
        ..
    } = tree::effect_at(rules.effects(), &object.choices().modes, &next)?
    else {
        return None;
    };
    let Amount::Fixed(first) = count.min else {
        return None;
    };
    let first = u32::try_from(first).ok().filter(|first| *first > 0)?;
    (from == bind
        && count.max == Some(Amount::Fixed(i32::try_from(first).ok()?))
        && now.player == object.controller()
        && options.max > first)
        .then(|| AsOne::then(Then::Split(first)))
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
        then: None,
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
        as_one(self.state(), self.decision_owned()?).or_else(|| {
            let targets = self.targets_of_x().map(Then::Targets);
            let then = targets
                .or_else(|| self.cards_of_times().map(Then::Cards))
                .or_else(|| self.targets_after().map(Then::Others))
                .or_else(|| self.targets_of_choices().map(Then::Choices))
                .or_else(|| self.target_after_card().map(Then::Target))
                .or_else(|| self.cards_of_yes().map(Then::Cards))?;
            Some(AsOne::then(then))
        })
    }

    /// The cards a yes to the pending question of a resolution has the same player choose among, with nothing logged
    /// between but the yes: each is a card the player sees, and none lies in a library, which a yes would have to open.
    fn cards_of_yes(&self) -> Option<CardsOptions> {
        let asked = self.decision_owned()?;
        let plain = matches!(&asked.kind, DecisionKind::YesNo(options)
            if !options.only_no && !options.commander_return && options.either.is_none());
        if !plain || self.state().resolving().is_none() {
            return None;
        }
        let mut ahead = self.clone();
        let events = ahead.apply(Answer::YesNo(YesNoChoice(true))).ok()?;
        let quiet = events.iter().all(|event| match event {
            Event::ChoiceMade { .. } | Event::OptionTaken { .. } => true,
            // The step that asked is done; it moved nothing.
            Event::StepDone { snapshots, .. } => snapshots.is_empty(),
            _ => false,
        });
        let next = ahead.decision_owned().filter(|_| quiet)?;
        let DecisionKind::ChooseCards(options) = &next.kind else {
            return None;
        };
        let seen = options.from.iter().all(|id| {
            self.state().object(*id).is_some_and(|object| {
                let target = Target::Object(ObjectRef {
                    id: *id,
                    counter: object.counter(),
                });
                !matches!(object.zone(), Zone::Library(_))
                    && seen_card(self.state(), asked.player, &target).is_some()
            })
        });
        (next.player == asked.player && seen && options.max > 0 && !options.from.is_empty())
            .then(|| options.clone())
    }

    /// Takes one answer to several questions: each is given in its turn. When the next question is not the one expected
    /// (a replacement effect asks something, a card is gone), the answers left are dropped and the question stands.
    pub(crate) fn apply_as_one(&mut self, answers: Vec<Answer>) -> Result<Vec<Event>, EngineError> {
        let asked = self
            .decision_owned()
            .cloned()
            .ok_or(EngineError::NoDecision)?;
        let run = self
            .as_one()
            .ok_or(IllegalAnswer::NotOffered("one answer to several questions"))?;
        run.check(&asked.kind, &answers)?;
        let before = self.announcement_now();
        let mut events = Vec::new();
        let mut left: VecDeque<Answer> = answers.into();
        let mut at = 0;
        while let Some(answer) = left.pop_front() {
            let next = self.decision_owned();
            let expected = at == 0
                || next.is_some_and(|next| {
                    if let Some(then) = &run.then {
                        return next.player == asked.player && then.is(&next.kind);
                    }
                    next.player == asked.player
                        && alike(&next.kind, &asked.kind)
                        && (run.cards.is_empty()
                            || card_now(self.state()) == run.cards.get(at).copied())
                });
            if !expected {
                break;
            }
            let answer = match (run.then.as_deref(), next.map(|next| &next.kind), answer) {
                // A cost paid several times takes its cards one payment after another, one counted by X all at once.
                (
                    Some(Then::Cards(_)),
                    Some(DecisionKind::ChooseCards(options)),
                    Answer::ChooseCards(mut cards),
                ) => {
                    let taken = usize::try_from(options.max).unwrap_or(usize::MAX);
                    if taken > 0 && cards.0.len() > taken {
                        let rest = cards.0.split_off(taken);
                        left.push_front(Answer::ChooseCards(CardsChoice(rest)));
                    }
                    Answer::ChooseCards(cards)
                }
                // A specification that the earlier targets leave nothing for is not asked.
                (Some(Then::Others(later)), Some(DecisionKind::ChooseTargets(options)), answer)
                    if at > 0
                        && (later.get(at - 1))
                            .is_none_or(|one| one.options.spec != options.spec) =>
                {
                    at += 1;
                    if matches!(&answer, Answer::ChooseTargets(TargetChoice::Targets(none)) if none.is_empty())
                    {
                        continue;
                    }
                    self.announce_from(before);
                    return Err(IllegalAnswer::NotOffered("target").into());
                }
                (_, _, answer) => answer,
            };
            match self.apply(answer) {
                Ok(more) => events.extend(more),
                Err(error) if at == 0 => return Err(error),
                // Nothing of an announcement is logged before it is paid for, so a refused answer takes all of them back.
                Err(error) if events.is_empty() && self.announce_from(before.clone()) => {
                    return Err(error);
                }
                Err(_) => break,
            }
            at += 1;
        }
        Ok(events)
    }
}
