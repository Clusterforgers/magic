//! New targets for a copy of a spell or ability (CR 707.10c): the question and its answers, shared by `CopySpell` and
//! `CopyAbility`.

use std::slice::Iter;

use mtg_cards::ability::Ability;
use mtg_cards::refs::TargetSpec;
use mtg_cards::value::Amount;
use mtg_core::card::CardType;
use mtg_core::ids::{ObjectId, PlayerId};

use crate::abilities::Cause;
use crate::characteristics::{characteristics, controller_of};
use crate::choose::{
    Choice, Choices, Target, TargetOptions, YesNoOptions, announced_specs, ce6_kept_total,
    legal_from, set_rules, spec_bases,
};
use crate::decision::{Decision, DecisionKind};
use crate::object::ObjectRef;
use crate::resolve::{Cx, ResolveError, Scope};
use crate::state::GameState;
use crate::wording;
use crate::zones::Zone;

/// What the original spell or ability is, for the questions and the legal targets of its copy.
#[derive(Clone, Copy)]
pub(super) struct Original<'a> {
    /// The spell or ability object.
    pub(super) id: ObjectId,
    /// Its name, for the question.
    pub(super) name: &'a str,
    /// What it announced.
    pub(super) choices: &'a Choices,
    /// Its rules, which say what its targets are.
    pub(super) ability: &'a Ability,
    /// The object its targets are judged from: the spell, or the source of the ability.
    pub(super) origin: ObjectRef,
    /// What triggered it, for a triggered ability.
    pub(super) cause: Option<&'a Cause>,
}

/// How far the choice of new targets has come.
pub(super) enum Retargeted {
    /// The next question.
    Ask(Decision),
    /// What the copy announces: the targets of the original, or the new ones.
    Done(Choices),
}

/// The choices of a copy of `original` made by `player`, who controls the copy.
///
/// Nobody is asked when no target of the original could be another one. Otherwise the controller of the copy gets
/// `ChooseTargets` for each specification that has another choice, where choosing none keeps the target of the original,
/// legal or not (CR 707.10c). When one of them holds several targets, the controller is asked first whether to choose
/// new ones, and then for as many as the original had. The answers are read in order from `answers`, the rest of the
/// journal of the step. The flag says whether the controller chose new targets, which the copy event records for "whenever a player chooses targets" (CR 115.1).
pub(super) fn retarget(
    cx: &Cx<'_>,
    player: PlayerId,
    answers: &mut Iter<'_, (PlayerId, Choice)>,
    original: Original<'_>,
    may_choose: bool,
) -> Result<(Retargeted, bool), ResolveError> {
    let mut copy = original.choices.clone();
    copy.forget_cost_picks();
    let way = if may_choose {
        Way::ChooseCopy
    } else {
        Way::Keep
    };
    let given = answers.clone();
    let done = ask(cx, (player, player), answers, (original, 0), copy, way)?;
    let read = given.len() - answers.len();
    let chose = matches!(done, Retargeted::Done(_))
        && given.take(read).any(|(who, answer)| {
            *who == player
                && match answer {
                    Choice::YesNo(yes) => *yes,
                    Choice::Targets(targets) => !targets.is_empty(),
                    _ => false,
                }
        });
    Ok((done, chose))
}

/// How the targets of an object change.
#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum Way {
    /// The targets stay.
    Keep,
    /// The chooser may choose new targets, any legal ones (CR 115.7b).
    Choose,
    /// The controller of a copy may choose new targets for it (CR 707.10c).
    ChooseCopy,
    /// The only target becomes another legal target, if there is one (CR 115.7a).
    Another,
    /// As `Another`, and the new target must be a player ("The new target must be a player.").
    AnotherPlayer,
    /// As `Another`, and the new target must be a creature ("change that spell's target to another creature").
    AnotherCreature,
    /// The only target becomes a legal target picked at random, the current one included (CR 115.7d).
    Random,
    /// As `Random`, among the legal targets other than the chooser and the permanents they control.
    R113RandomNotYours,
}

impl Way {
    /// Whether the only target must become another one ("change the target").
    const fn to_another(self) -> bool {
        matches!(
            self,
            Way::Another | Way::AnotherPlayer | Way::AnotherCreature
        )
    }
}

/// Whether the target is a creature on the battlefield.
fn is_creature(state: &GameState, target: &Target) -> bool {
    let Target::Object(object) = target else {
        return false;
    };
    state
        .object(object.id)
        .is_some_and(|now| now.zone() == Zone::Battlefield)
        && characteristics(state, object.id).is_some_and(|c| c.types.contains(CardType::Creature))
}

/// The question whether to choose new targets: `Some` ends the change (the question, or the copy kept as it is), `None`
/// goes on to the new targets.
fn ask_to_change(
    player: PlayerId,
    answers: &mut Iter<'_, (PlayerId, Choice)>,
    original: Original<'_>,
    copy: &Choices,
    way: Way,
) -> Result<Option<Retargeted>, ResolveError> {
    match answers.next() {
        None => {
            let of = if way == Way::ChooseCopy {
                "the copy of "
            } else {
                ""
            };
            Ok(Some(Retargeted::Ask(Decision {
                player,
                kind: DecisionKind::YesNo(YesNoOptions::foreign(
                    original.id,
                    format!("Choose new targets for {of}{}?", original.name),
                )),
            })))
        }
        Some((who, Choice::YesNo(false))) if *who == player => {
            Ok(Some(Retargeted::Done(copy.clone())))
        }
        Some((who, Choice::YesNo(true))) if *who == player => Ok(None),
        Some(other) => Err(unexpected(other)),
    }
}

/// The target specifications of a spell or ability on the stack, each judged after the targets chosen before it (CR
/// 601.2c): "another target" and "target creature that player controls" read those.
struct Chain<'a> {
    state: &'a GameState,
    judged: PlayerId,
    original: Original<'a>,
    specs: Vec<&'a TargetSpec>,
    bases: Vec<usize>,
    /// Whether the targets are new ones of the original itself, which is no legal target for itself (CR 115.5); a copy of
    /// it may target it.
    itself: bool,
}

impl<'a> Chain<'a> {
    fn new(state: &'a GameState, judged: PlayerId, original: Original<'a>, way: Way) -> Chain<'a> {
        Chain {
            state,
            judged,
            original,
            specs: announced_specs(original.ability, &original.choices.modes),
            bases: spec_bases(original.ability, &original.choices.modes),
            itself: way != Way::ChooseCopy,
        }
    }

    /// The targets of `choices` the specification at `at` is judged after.
    fn earlier<'c>(&self, at: usize, choices: &'c Choices) -> &'c [Vec<Target>] {
        let end = at.min(choices.targets.len());
        &choices.targets[self.bases.get(at).copied().unwrap_or(0).min(end)..end]
    }

    /// The legal targets of the specification at `at` with the targets of `choices` before it.
    fn legal(&self, at: usize, choices: &Choices) -> Vec<Target> {
        let Some(spec) = self.specs.get(at) else {
            return Vec::new();
        };
        let mut legal = legal_from(
            self.state,
            spec,
            self.original.origin,
            &[],
            self.judged,
            self.original.cause,
            self.original.choices.x,
            self.original.choices.modes_chooser(),
            self.earlier(at, choices),
            crate::choose::r118_kind_of(Some(self.original.ability)),
        );
        if self.itself {
            legal.retain(
                |target| !matches!(target, Target::Object(object) if object.id == self.original.id),
            );
        }
        legal
    }

    /// What an amount of a specification is for the object, with the X it was announced with.
    fn amount(&self, amount: &Amount, choices: &Choices) -> Option<u32> {
        let mut scope = Scope::announcing(self.state, self.judged, self.original.origin);
        scope.choices = choices;
        scope.cause = self.original.cause;
        Some(u32::try_from(scope.amount(amount).ok()?).unwrap_or(0))
    }

    /// Whether the targets `changed` has at `at` keep to the total of the specification, for one that has one.
    fn within_total(&self, at: usize, changed: &Choices) -> bool {
        let set = &changed.targets[at];
        ce6_kept_total(
            self.state,
            self.specs[at],
            set.clone(),
            set.len(),
            |amount| self.amount(amount, changed),
        )
        .is_some()
    }

    /// Whether the targets before `at` are those the object was announced with.
    fn unmoved(&self, at: usize, choices: &Choices) -> bool {
        self.earlier(at, choices) == self.earlier(at, self.original.choices)
    }

    /// Whether the targets the object has at `at` may stay beside the targets of `choices` before them: they are as legal
    /// as they were (CR 115.7d: a target that is illegal anyway may stay).
    fn keeps_legal(&self, at: usize, choices: &Choices) -> bool {
        let Some(kept) = self.original.choices.targets.get(at) else {
            return true;
        };
        if kept.is_empty() || self.unmoved(at, choices) {
            return true;
        }
        let (now, before) = (
            self.legal(at, choices),
            self.legal(at, self.original.choices),
        );
        kept.iter()
            .all(|target| now.contains(target) || !before.contains(target))
    }

    /// Whether every later specification still has targets once `target` is the one at `at`.
    fn completes(&self, at: usize, target: Target, choices: &Choices) -> bool {
        let mut changed = choices.clone();
        changed.targets[at] = vec![target];
        (at + 1..self.specs.len()).all(|later| {
            self.keeps_legal(later, &changed)
                || self
                    .original
                    .choices
                    .targets
                    .get(later)
                    .is_none_or(|kept| self.legal(later, &changed).len() >= kept.len())
        })
    }
}

/// Whether the legal targets hold another choice than the ones `kept`: other targets, or the same ones with their
/// unequal shares of a divided amount changed round (CR 707.10c, 115.7d).
fn has_other(legal: &[Target], kept: &[Target], division: &[(Target, u32)]) -> bool {
    let mut shares = division
        .iter()
        .filter(|(target, _)| kept.contains(target))
        .map(|(_, share)| share);
    let unequal = shares
        .next()
        .is_some_and(|first| shares.any(|share| share != first));
    legal.len() > kept.len()
        || (legal.len() == kept.len()
            && (unequal || !kept.iter().all(|target| legal.contains(target))))
}

/// The targets of `original` that `way` lets change, each with its position, wording and legal new targets. The first
/// player is the one choosing and the second is the one the new targets must be legal for.
fn changeable_targets(
    cx: &Cx<'_>,
    (player, judged): (PlayerId, PlayerId),
    original: Original<'_>,
    way: Way,
) -> Vec<(usize, String, Vec<Target>)> {
    let random = matches!(way, Way::Random | Way::R113RandomNotYours);
    let state = cx.state();
    let chain = Chain::new(state, judged, original, way);
    let mut changeable: Vec<(usize, String, Vec<Target>)> = Vec::new();
    let sole = names_one(original.choices);
    for (at, spec) in chain.specs.iter().enumerate() {
        let Some(kept) = original.choices.targets.get(at).filter(|t| !t.is_empty()) else {
            continue;
        };
        let another = way.to_another();
        if way == Way::Keep || ((another || random) && !sole) {
            break;
        }
        let mut legal = chain.legal(at, original.choices);
        if another || random {
            if way == Way::R113RandomNotYours {
                legal.retain(|target| match target {
                    Target::Player(chosen) => *chosen != player,
                    Target::Object(object) => {
                        state
                            .object(object.id)
                            .is_none_or(|now| now.zone() != Zone::Battlefield)
                            || controller_of(state, object.id) != Some(player)
                    }
                });
            }
            if another {
                legal.retain(|target| {
                    !kept.contains(target)
                        && match way {
                            Way::AnotherPlayer => matches!(target, Target::Player(_)),
                            Way::AnotherCreature => is_creature(state, target),
                            _ => true,
                        }
                });
            }
            // What is named in several places becomes one new target that is legal in each of them (CR 115.7a).
            if let (true, Some((_, _, first))) = (another, changeable.first_mut()) {
                first.retain(|target| legal.contains(target));
            } else {
                changeable.push((at, wording::spec(spec), legal));
            }
            continue;
        }
        if has_other(&legal, kept, &original.choices.division) {
            changeable.push((at, wording::spec(spec), legal));
        }
    }
    changeable.retain(|(_, _, legal)| !legal.is_empty());
    changeable
}

/// Whether the targets are one object or player, named in one place or in several.
fn names_one(choices: &Choices) -> bool {
    let mut targets = choices.targets.iter().flatten();
    targets
        .next()
        .is_some_and(|first| targets.all(|other| other == first))
}

/// The questions of `way` for `original`, whose new choices start as `copy`. The first player answers them and the second
/// is the one the new targets must be legal for: the controller of the object.
pub(super) fn ask(
    cx: &Cx<'_>,
    (player, judged): (PlayerId, PlayerId),
    answers: &mut Iter<'_, (PlayerId, Choice)>,
    (original, picked): (Original<'_>, u64),
    mut copy: Choices,
    way: Way,
) -> Result<Retargeted, ResolveError> {
    let random = matches!(way, Way::Random | Way::R113RandomNotYours);
    let changeable = changeable_targets(cx, (player, judged), original, way);
    if changeable.is_empty() {
        return Ok(Retargeted::Done(copy));
    }
    if random {
        return Ok(Retargeted::Done(r5503_random(
            cx,
            (original, picked),
            copy,
            changeable,
        )));
    }
    // Where every choice is of one target, that choice itself offers to keep the target: nobody is asked first whether
    // to choose.
    let may = !way.to_another();
    let keeps = may
        && changeable
            .iter()
            .all(|(at, ..)| original.choices.targets[*at].len() == 1);
    if may
        && !keeps
        && let Some(done) = ask_to_change(player, answers, original, &copy, way)?
    {
        return Ok(done);
    }
    let chain = Chain::new(cx.state(), judged, original, way);
    for (at, spec) in chain.specs.iter().enumerate() {
        let Some(kept) = original.choices.targets.get(at).filter(|t| !t.is_empty()) else {
            continue;
        };
        // The targets chosen before this one count as they are now (CR 115.7e): one of them may have taken the target
        // this specification had, and may have left the one it takes.
        let settled = chain.keeps_legal(at, &copy);
        let mut legal = match changeable.iter().find(|(other, ..)| *other == at) {
            Some((_, _, first)) if !may || chain.unmoved(at, &copy) => first.clone(),
            _ if !may => continue,
            _ => chain.legal(at, &copy),
        };
        if settled && !has_other(&legal, kept, &original.choices.division) {
            continue;
        }
        if may && kept.len() == 1 {
            legal.retain(|target| chain.completes(at, *target, &copy));
        }
        let count = kept.len();
        let wanted = u32::try_from(count).unwrap_or(u32::MAX);
        let keeps = keeps && settled;
        let Some((within, total)) = ce6_kept_total(cx.state(), spec, legal, count, |amount| {
            chain.amount(amount, &copy)
        }) else {
            continue;
        };
        legal = within;
        let set = set_rules(cx.state(), spec, &legal);
        if !keeps && set.available < count {
            continue;
        }
        match answers.next() {
            None => {
                return Ok(Retargeted::Ask(Decision {
                    player,
                    kind: DecisionKind::ChooseTargets(TargetOptions {
                        source: original.id,
                        spec: at,
                        legal: set.legal,
                        min: if keeps { 0 } else { wanted },
                        max: wanted,
                        can_cancel: false,
                        wording: with_shares(wording::spec(spec), kept, &original.choices.division),
                        triggered: false,
                        apart: Box::new(set.apart),
                        together: set.together,
                        total,
                        paid: Box::default(),
                        mode: None,
                        divide: None,
                        keeps,
                        ce7_why: None,
                        barred: Box::default(),
                    }),
                }));
            }
            Some((who, Choice::Targets(targets)))
                if *who == player && keeps && targets.is_empty() => {}
            Some((who, Choice::Targets(targets)))
                if *who == player && fits(targets, &legal, count) =>
            {
                if may {
                    copy.targets[at].clone_from(targets);
                } else {
                    // The one target changes in every place that names it.
                    for place in copy.targets.iter_mut().filter(|place| !place.is_empty()) {
                        place.clone_from(targets);
                    }
                }
            }
            Some(other) => return Err(unexpected(other)),
        }
    }
    copy.division = divided_again(&original.choices.division, &original.choices.targets, &copy);
    Ok(Retargeted::Done(copy))
}

/// The choices with each changeable target replaced by one of its legal targets picked with the game's generator.
fn r5503_random(
    cx: &Cx<'_>,
    (original, picked): (Original<'_>, u64),
    mut copy: Choices,
    changeable: Vec<(usize, String, Vec<Target>)>,
) -> Choices {
    let state = cx.state();
    let mut rng = crate::rng::GameRng::substream(state.seed, state.rng_index + picked);
    for (at, _, legal) in changeable {
        if let Some(picked) = legal.get(rng.index(legal.len())) {
            copy.targets[at] = vec![*picked];
        }
    }
    copy.division = divided_again(&original.choices.division, &original.choices.targets, &copy);
    copy
}

/// Whether `targets` are `count` distinct targets among the legal ones.
fn fits(targets: &[Target], legal: &[Target], count: usize) -> bool {
    targets.len() == count
        && targets
            .iter()
            .enumerate()
            .all(|(at, target)| legal.contains(target) && !targets[..at].contains(target))
}

/// The words of a specification with the share of a division each new target takes: that of the target it replaces, in the
/// order they are named.
fn with_shares(words: String, kept: &[Target], division: &[(Target, u32)]) -> String {
    const PLACES: [&str; 6] = ["first", "second", "third", "fourth", "fifth", "sixth"];
    let shares: Option<Vec<u32>> = kept
        .iter()
        .map(|target| (division.iter().find(|(named, _)| named == target)).map(|(_, share)| *share))
        .collect();
    let Some(shares) = shares else {
        return words;
    };
    let told = match shares.as_slice() {
        [] => return words,
        [one] => format!("for a share of {one}"),
        [first, rest @ ..] if rest.iter().all(|share| share == first) => {
            format!("each for a share of {first}")
        }
        several => {
            let each = several
                .iter()
                .enumerate()
                .map(|(at, share)| match PLACES.get(at) {
                    Some(place) => format!("{share} for the {place}"),
                    None => format!("{share} for the next"),
                });
            format!(
                "shares in the order you choose: {}",
                each.collect::<Vec<_>>().join(", ")
            )
        }
    };
    format!("{words} ({told})")
}

/// The division of the original shared among the targets of the copy: each new target takes the share of the target it
/// replaces, which is the one in its place among all the targets.
fn divided_again(
    division: &[(Target, u32)],
    old: &[Vec<Target>],
    copy: &Choices,
) -> Vec<(Target, u32)> {
    let before: Vec<Target> = old.iter().flatten().copied().collect();
    let after: Vec<Target> = copy.targets.iter().flatten().copied().collect();
    division
        .iter()
        .map(|(target, share)| {
            let at = before.iter().position(|named| named == target);
            let renamed = at.and_then(|at| after.get(at)).copied();
            (renamed.unwrap_or(*target), *share)
        })
        .collect()
}

/// "Change the target to `onto`": the one target of `original` becomes `onto` in each place that names it and where `onto`
/// is a legal target; nothing changes for a spell that names several.
pub(super) fn every_to(
    cx: &Cx<'_>,
    judged: PlayerId,
    original: Original<'_>,
    onto: Target,
) -> Retargeted {
    let mut copy = original.choices.clone();
    if names_one(original.choices) {
        let chain = Chain::new(cx.state(), judged, original, Way::Another);
        for (at, place) in copy.targets.iter_mut().enumerate() {
            if !place.is_empty() && chain.legal(at, original.choices).contains(&onto) {
                *place = vec![onto];
            }
        }
        copy.division = divided_again(&original.choices.division, &original.choices.targets, &copy);
    }
    Retargeted::Done(copy)
}

/// "Change a target of it to `onto`" (CR 115.7c): one target of `original` becomes `onto` when `onto` is a legal target
/// in its place and not already a target of the same word "target". The chooser picks which target changes when more
/// than one could; nothing changes when none can.
pub(super) fn one_to(
    cx: &Cx<'_>,
    (player, judged): (PlayerId, PlayerId),
    answers: &mut Iter<'_, (PlayerId, Choice)>,
    original: Original<'_>,
    onto: Target,
) -> Result<Retargeted, ResolveError> {
    let state = cx.state();
    let chain = Chain::new(state, judged, original, Way::Another);
    let mut copy = original.choices.clone();
    let mut changeable: Vec<(usize, Target)> = Vec::new();
    for at in 0..chain.specs.len() {
        let Some(kept) = original.choices.targets.get(at).filter(|t| !t.is_empty()) else {
            continue;
        };
        if kept.contains(&onto) {
            continue;
        }
        let legal = chain.legal(at, original.choices);
        if legal.contains(&onto) {
            // The targets that stay must stay legal beside the new one (CR 115.7c).
            changeable.extend(kept.iter().map(|target| (at, *target)).filter(|(_, old)| {
                let mut changed = copy.clone();
                if let Some(slot) = changed.targets[at].iter_mut().find(|t| *t == old) {
                    *slot = onto;
                }
                set_rules(state, chain.specs[at], &changed.targets[at]).available
                    >= changed.targets[at].len()
                    && chain.within_total(at, &changed)
                    && (at + 1..chain.specs.len()).all(|later| chain.keeps_legal(later, &changed))
            }));
        }
    }
    let (at, old) = match changeable.as_slice() {
        [] => return Ok(Retargeted::Done(copy)),
        [one] => *one,
        _ => match answers.next() {
            None => {
                return Ok(Retargeted::Ask(Decision {
                    player,
                    kind: DecisionKind::ChooseTargets(TargetOptions {
                        source: original.id,
                        spec: 0,
                        legal: changeable.iter().map(|(_, target)| *target).collect(),
                        min: 1,
                        max: 1,
                        can_cancel: false,
                        wording: "the target to change".to_owned(),
                        triggered: false,
                        apart: Box::default(),
                        together: None,
                        total: None,
                        paid: Box::default(),
                        mode: None,
                        divide: None,
                        keeps: false,
                        ce7_why: None,
                        barred: Box::default(),
                    }),
                }));
            }
            Some(answer @ (who, Choice::Targets(targets))) if *who == player => {
                let picked = match targets.as_slice() {
                    [picked] => changeable.iter().find(|(_, target)| target == picked),
                    _ => None,
                };
                *picked.ok_or_else(|| unexpected(answer))?
            }
            Some(other) => return Err(unexpected(other)),
        },
    };
    if let Some(slot) = copy
        .targets
        .get_mut(at)
        .and_then(|targets| targets.iter_mut().find(|target| **target == old))
    {
        *slot = onto;
    }
    copy.division = divided_again(&original.choices.division, &original.choices.targets, &copy);
    Ok(Retargeted::Done(copy))
}

fn unexpected(answer: &(PlayerId, Choice)) -> ResolveError {
    ResolveError::Invalid(format!(
        "{answer:?} is no answer to the new targets of a copy"
    ))
}
