//! Where an Aura goes when no target says so, and questions narrowed to the answers that aim at the right side.

use mtg_cards::ability::Ability;
use mtg_cards::effect::Effect;
use mtg_cards::refs::Ref;
use mtg_core::ids::{ObjectId, PlayerId};
use mtg_engine::choose::{
    CardsChoice, CardsOptions, ChoiceOption, OptionChoice, TargetChoice, YesNoChoice,
};
use mtg_engine::decision::{Answer, DecisionKind, PriorityAction};
use mtg_engine::zones::Zone;
use mtg_engine::{Decision, Engine};

use super::super::eval::permanent_value;
use super::super::seen::Seen;
use super::super::targets::{rank_targets, target_answer};
use super::{Aim, attaches, misaimed, of_attached, of_options, own};

/// The question an Aura that enters without being cast asks (CR 303.4f), in the engine's words.
const ENCHANTS: &str = "Choose what the Aura enchants.";

/// A question with its wrong-side answers taken out.
#[derive(Debug, Clone, PartialEq)]
pub enum Narrowed {
    /// The question that is left.
    Decision(Decision),
    /// The one answer that is left.
    Answer(Answer),
}

/// `decision` without the answers that aim at the wrong side: plays that could only aim there, targets, hosts of an Aura;
/// `None` when nothing is taken out.
pub fn narrowed(engine: &Engine, decision: &Decision) -> Option<Narrowed> {
    let seen = Seen::new(engine.state(), decision.player);
    let mut left = decision.clone();
    match &mut left.kind {
        DecisionKind::Priority(options) => {
            options
                .castable
                .retain(|id| !misaimed(&seen, &PriorityAction::CastSpell(*id)));
            options
                .abilities
                .retain(|ability| !misaimed(&seen, &PriorityAction::Activate(*ability)));
        }
        DecisionKind::ChooseTargets(options) => {
            let wants_own = of_options(&seen, options).wants_own()?;
            let right = |target: &mtg_engine::choose::Target| own(&seen, *target) == wants_own;
            let found = options.legal.iter().filter(|target| right(target)).count();
            if found == 0 && options.min == 0 {
                return Some(Narrowed::Answer(Answer::ChooseTargets(
                    TargetChoice::Targets(Vec::new()),
                )));
            }
            // Too few on the right side, or a choice bound to one player's things: the ranking takes the least wrong.
            if found < options.min.max(1) as usize || !options.apart.is_empty() {
                let ranked = rank_targets(&seen, options);
                let least = options.min.max(1) as usize;
                let picked = ranked.into_iter().take(least).collect();
                return Some(Narrowed::Answer(target_answer(options, picked)));
            }
            options.legal.retain(right);
        }
        _ => return placed(engine, decision),
    }
    (left != *decision).then_some(Narrowed::Decision(left))
}

/// The answer to `decision` when it asks where an Aura goes that has no target: what it enchants as it enters without
/// being cast, or whether it moves; `None` for any other question and when either side may be right.
pub fn placed(engine: &Engine, decision: &Decision) -> Option<Narrowed> {
    let seen = Seen::new(engine.state(), decision.player);
    let answer = match &decision.kind {
        DecisionKind::ChooseCards(options) => {
            let hosts = entering_hosts(&seen, options)?;
            Answer::ChooseCards(CardsChoice(
                hosts
                    .into_iter()
                    .take(options.min.max(1) as usize)
                    .collect(),
            ))
        }
        DecisionKind::ChooseOption(options) => {
            let wants_own = of_entering(&seen, &options.text, options.source)?.wants_own()?;
            let worth = |player: PlayerId| {
                let right = seen.is_teammate(player) == wants_own;
                let liked = if wants_own {
                    f64::from(u8::from(player == seen.seat()))
                } else {
                    -f64::from(seen.life(player))
                };
                (right, liked)
            };
            let (at, _) = options
                .options
                .iter()
                .enumerate()
                .filter_map(|(at, option)| match option {
                    ChoiceOption::Player(player) => Some((at, worth(*player))),
                    _ => None,
                })
                .max_by(|(_, a), (_, b)| a.0.cmp(&b.0).then(a.1.total_cmp(&b.1)))?;
            Answer::ChooseOption(OptionChoice(at))
        }
        DecisionKind::YesNo(options) if !options.only_no && moves(&seen, options.source) => {
            stays(engine, decision, options.source)?
        }
        _ => return None,
    };
    Some(Narrowed::Answer(answer))
}

/// The Aura an ability with the source `id` belongs to: `id` itself or what the ability on the stack came from.
fn aura(seen: &Seen<'_>, id: ObjectId) -> Option<ObjectId> {
    let object = seen.state().object(id)?;
    let of = object.ability().map_or(id, |ability| ability.source().id);
    seen.state()
        .object(of)
        .is_some_and(|object| attaches(object.card()))
        .then_some(of)
}

/// Whether the source `id` of a question is an Aura that may attach itself to something it has not chosen.
fn moves(seen: &Seen<'_>, id: ObjectId) -> bool {
    fn attaches_itself(effects: &[Effect]) -> bool {
        effects.iter().any(|effect| match effect {
            Effect::Attach {
                what: Ref::This, ..
            } => true,
            Effect::May { effects, .. } => attaches_itself(effects),
            Effect::Pay { paid, .. } => attaches_itself(paid),
            _ => false,
        })
    }
    aura(seen, id)
        .and_then(|aura| seen.state().object(aura))
        .is_some_and(|object| {
            object.card().rules.iter().any(|rule| {
                matches!(rule.as_ref(), Ability::Triggered { effects, .. } if attaches_itself(effects))
            })
        })
}

/// "No" to a move of the Aura behind `source` that puts it on the wrong side; `None` when the move is right, moves
/// nothing or either side may be right.
fn stays(engine: &Engine, decision: &Decision, source: ObjectId) -> Option<Answer> {
    let seen = Seen::new(engine.state(), decision.player);
    let aura = aura(&seen, source)?;
    let wants_own = of_attached(seen.state().object(aura)?.card()).wants_own()?;
    let host = |engine: &Engine| {
        engine
            .state()
            .object(aura)
            .and_then(|object| {
                object
                    .permanent()
                    .and_then(mtg_engine::object::PermanentState::attached_to)
            })
            .map(|host| host.id)
    };
    let mut moved = engine.clone();
    crate::bot::apply_answer(&mut moved, decision, Answer::YesNo(YesNoChoice(true))).ok()?;
    let to = host(&moved)?;
    if Some(to) == host(engine) {
        return None;
    }
    let after = Seen::new(moved.state(), decision.player);
    let right = after
        .controller(to)
        .is_some_and(|player| after.is_teammate(player) == wants_own);
    (!right).then_some(Answer::YesNo(YesNoChoice(false)))
}

/// What the Aura that asks `text` where it goes as it enters does to its host; `None` for any other question. The
/// question does not name the Aura: it is the source, a card the source's effect names or, failing those, one of the
/// Auras lying where one could come from, which must agree.
fn of_entering(seen: &Seen<'_>, text: &str, source: ObjectId) -> Option<Aim> {
    if text != ENCHANTS {
        return None;
    }
    let state = seen.state();
    let read = |id: ObjectId| {
        state
            .object(id)
            .map(mtg_engine::object::GameObject::card)
            .filter(|card| attaches(card))
            .map(of_attached)
    };
    if let Some(aim) = read(source) {
        return Some(aim);
    }
    let named = state.object(source).into_iter().flat_map(|object| {
        object
            .choices()
            .targets
            .iter()
            .flatten()
            .filter_map(|target| target.object())
            .map(|object| object.id)
    });
    let mut aims: Vec<Aim> = named.filter_map(read).collect();
    if aims.is_empty() {
        let seat = seen.seat();
        let lying = [Zone::Hand(seat), Zone::Graveyard(seat), Zone::Exile];
        aims = lying
            .iter()
            .flat_map(|zone| state.zone(*zone))
            .filter(|id| seen.visible(**id))
            .filter_map(|id| read(*id))
            .collect();
    }
    let first = *aims.first()?;
    aims.iter().all(|aim| *aim == first).then_some(first)
}

/// The hosts of `options` on the side the entering Aura belongs on ([`of_entering`]), the most valuable first, then the
/// others, the least valuable first; `None` when the question is another one or either side may be right.
fn entering_hosts(seen: &Seen<'_>, options: &CardsOptions) -> Option<Vec<ObjectId>> {
    let wants_own = of_entering(seen, &options.text, options.source)?.wants_own()?;
    let mut hosts: Vec<(bool, f64, ObjectId)> = options
        .from
        .iter()
        .map(|id| {
            let right = seen
                .controller(*id)
                .is_some_and(|player| seen.is_teammate(player) == wants_own);
            let worth = seen.body(*id).map_or(0.0, |body| permanent_value(&body));
            (right, if right { worth } else { -worth }, *id)
        })
        .collect();
    hosts.sort_by(|a, b| b.0.cmp(&a.0).then(b.1.total_cmp(&a.1)));
    Some(hosts.into_iter().map(|(_, _, id)| id).collect())
}
