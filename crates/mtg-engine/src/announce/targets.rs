//! The targets of each target specification (CR 601.2c, 115).
//!
//! A specification that allows no targets, or has none to offer and needs none, is passed over; one that cannot be met
//! rewinds the announcement. A target after which a later one has no legal choice stands barred beside the others.

use mtg_cards::refs::{TargetSpec, Targetable};
use mtg_cards::value::CastWay;
use mtg_core::ids::PlayerId;

use super::{Ctx, Done, Next, What, Work, r5509_flagbearer, r5523_x_cap, total};
use crate::attach;
use crate::choose::{
    BarredTarget, Ce7Fewer, ChoiceOption, Choices, OptionOptions, Target, TargetOptions,
    announced_specs, asks, controls, earlier_read, is_apart, legal_for, of_the_chooser,
    one_more_words, options_for, reads_x, spec_bases, targets_met, wanted_words, without_earlier,
};
use crate::decision::{Decision, DecisionKind};
use crate::object::{GameObject, ObjectRef};
use crate::resolve::Scope;
use crate::rng::GameRng;

/// The target specifications announced, in the order they are asked: an Aura spell's one, from its enchant ability
/// (CR 303.4a), otherwise those of the rules or, for a modal ability, of the modes chosen.
pub(super) fn specs(ctx: &Ctx<'_>, choices: &Choices) -> Vec<TargetSpec> {
    // An overloaded spell has no targets: each object that could be one is affected (CR 702.96). A spell cast face down
    // is a 2/2 creature spell with no abilities and no subtypes, an Aura's enchant included (CR 708.2a, 702.37c).
    if choices.way == Some(CastWay::Overload)
        || (choices.way.is_some_and(CastWay::casts_face_down) && matches!(ctx.what, What::Spell(_)))
    {
        return Vec::new();
    }
    // A creature card cast for its bestow cost is an Aura spell with enchant creature (CR 702.103b).
    if choices.way == Some(CastWay::Bestow) && matches!(ctx.what, What::Spell(_)) {
        return vec![attach::bestow_target()];
    }
    // A creature card cast for its mutate cost targets a non-Human creature with the same owner (CR 702.140a).
    if choices.way == Some(CastWay::Mutate) && matches!(ctx.what, What::Spell(_)) {
        return vec![crate::merged::target_spec()];
    }
    let modes = &choices.modes;
    if let What::Spell(spell) = ctx.what
        && let Some(spec) = attach::cast_target(ctx.state, *spell)
    {
        return vec![spec];
    }
    // A spell cast for its cleave cost announces the targets of its text without the bracketed words (CR 702.148).
    if let What::Spell(spell) = ctx.what
        && let Some(cleaved) = crate::keywords::cleave::cleaved(ctx.state, *spell, choices.way)
    {
        return announced_specs(&cleaved, modes)
            .into_iter()
            .cloned()
            .collect();
    }
    ctx.ability.map_or_else(Vec::new, |ability| {
        announced_specs(ability, modes)
            .into_iter()
            .cloned()
            .collect()
    })
}

/// Whether every target specification announced has its targets chosen.
pub(super) fn r117_all_chosen(ctx: &Ctx<'_>, choices: &Choices) -> bool {
    choices.targets.len() >= specs(ctx, choices).len()
}

/// Leaves out of `options`, the targets offered for the next of a spell's `specs` target specifications, those with
/// which its cost can no longer be paid: a reduction that reads the targets ("spells that target a creature cost {2}
/// less") is counted on before the targets are chosen, so only the targets that bring it are offered. Nothing is left
/// out while the cost can be paid whatever is chosen. An activation cost may read them too ("this ability costs {X} less
/// to activate, where X is the power of the creature it targets"), and so may the X of either ("collect evidence X, where
/// X is the total mana value of the permanents this spell targets").
fn payable_targets(ctx: &Ctx<'_>, choices: &Choices, specs: usize, options: &mut TargetOptions) {
    let x_of_targets = r5523_x_cap::r116_x_of_targets(ctx).is_some();
    let reads = match ctx.what {
        What::Spell(_) => ctx.state.possible.costs,
        What::Ability(_) => r5523_x_cap::cost_changes_by_target(ctx),
        _ => false,
    };
    if !reads && !x_of_targets {
        return;
    }
    let payable = |targets: Vec<Vec<Target>>| {
        let mut trial = Choices {
            targets,
            ..choices.clone()
        };
        if x_of_targets {
            trial.x = r5523_x_cap::r116_x_with_targets(ctx, &trial);
            let most = super::parts::most(ctx, &trial);
            if trial.x.zip(most).is_some_and(|(x, most)| x > most) {
                return false;
            }
        }
        total::of(ctx, &trial).is_some_and(|total| total::affordable(ctx, &total))
    };
    let mut none = choices.targets.clone();
    none.resize(specs, Vec::new());
    // What a target adds to a spell's cost is weighed by `ce8_taxed_targets`; the text of an ability may add as well.
    let by_target = x_of_targets || matches!(ctx.what, What::Ability(_));
    if !by_target && payable(none) {
        return;
    }
    let before = options.legal.len();
    options.retain(|target| {
        let mut chosen = choices.targets.clone();
        chosen.push(vec![*target]);
        // An X that reads every target needs the later ones there, with nothing chosen yet. For a cost they stay open:
        // it counts on what they may still take off.
        if x_of_targets {
            chosen.resize(specs, Vec::new());
        }
        payable(chosen)
    });
    if !options.legal.is_empty() && options.legal.len() < before {
        options.ce7_why = Some(Box::new(Ce7Fewer::Ce8Taxed));
    }
}

/// Leaves out of `options` the players the earlier specifications took when the ability's modes must each target a
/// different player ("Each mode must target a different player."). Each mode of such an ability has one target.
fn e14c_other_players(ctx: &Ctx<'_>, earlier: &[Vec<Target>], options: &mut TargetOptions) {
    if different_players(ctx) {
        options.retain(|target| {
            target.player().is_none() || !earlier.iter().flatten().any(|taken| taken == target)
        });
    }
}

/// Whether each mode of the ability must target a player of its own.
pub(super) fn different_players(ctx: &Ctx<'_>) -> bool {
    ctx.ability
        .and_then(crate::choose::modal_of)
        .is_some_and(|modal| modal.different_players)
}

/// For each of the `count` specifications, how many come before the first of its mode; all 0 for specifications that
/// do not come from the ability's modes.
pub(super) fn bases(ctx: &Ctx<'_>, choices: &Choices, count: usize) -> Vec<usize> {
    let from_modes = ctx
        .ability
        .map(|ability| spec_bases(ability, &choices.modes))
        .filter(|bases| bases.len() == count);
    from_modes.unwrap_or_else(|| vec![0; count])
}

/// The mode on the card the specification `index` (of `count`) is of, with its index among that mode's; `None` when
/// the specifications do not come from the ability's modes.
fn mode_place(ctx: &Ctx<'_>, choices: &Choices, count: usize, index: usize) -> Option<(u8, u8)> {
    let modal = ctx.ability.and_then(crate::choose::modal_of)?;
    let mut before = 0;
    let mut place = None;
    for &mode in &choices.modes {
        let here = modal.modes.get(mode)?.targets.len();
        if place.is_none() && index < before + here {
            place = Some((u8::try_from(mode).ok()?, u8::try_from(index - before).ok()?));
        }
        before += here;
    }
    place.filter(|_| before == count)
}

/// The specifications announced, with how many come before the first of the mode of each.
struct Asked {
    specs: Vec<TargetSpec>,
    bases: Vec<usize>,
}

impl Asked {
    fn of(ctx: &Ctx<'_>, choices: &Choices) -> Asked {
        let specs = specs(ctx, choices);
        let bases = bases(ctx, choices, specs.len());
        Asked { specs, bases }
    }

    /// The first specification of the mode the one at `index` is of.
    fn base(&self, index: usize) -> usize {
        self.bases.get(index).copied().unwrap_or(0).min(index)
    }

    /// The last specification whose legal targets depend on those chosen before it; none when each stands alone.
    fn last_linked(&self, ctx: &Ctx<'_>) -> Option<usize> {
        let apart = different_players(ctx);
        (1..self.specs.len()).rfind(|index| apart || !earlier_read(&self.specs[*index]).is_empty())
    }

    /// Whether a later specification reads which target the one at `index` takes.
    fn is_read(&self, ctx: &Ctx<'_>, index: usize) -> bool {
        different_players(ctx)
            || (index + 1..self.specs.len()).any(|later| {
                let base = self.base(later);
                earlier_read(&self.specs[later])
                    .iter()
                    .any(|read| base + read == index)
            })
    }
}

/// The question for the targets of the specification `index`, the ones before it chosen in `choices`: every legal one
/// that can be paid for, whatever comes after it; `None` when too few are left.
fn offered(
    ctx: &Ctx<'_>,
    choices: &Choices,
    done: &mut Done,
    asked: &Asked,
    index: usize,
) -> Option<TargetOptions> {
    let (specs, spec) = (&asked.specs, &asked.specs[index]);
    let earlier = &choices.targets[asked.base(index)..index];
    let mut options = options_for(
        ctx.state,
        ctx.source,
        ctx.player,
        index,
        spec,
        ctx.can_cancel(),
        ctx.cause(),
        choices.x,
        choices.modes_chooser(),
        &choices.optional_costs,
        choices.way,
        Some(earlier),
        ctx.r118_by(),
    )?;
    // "Another target" cannot name what an earlier specification took: the minimum may no longer be met.
    let mut others = options.legal.clone();
    without_earlier(spec, earlier, &mut others);
    options.retain(|target| others.contains(target));
    if opponent_owns_choice(spec) {
        let by = chooser(ctx, specs, index, done, choices);
        options.retain(|target| controls(ctx.state, *target) == Some(by));
    }
    e14c_other_players(ctx, &choices.targets[..index], &mut options);
    payable_targets(ctx, choices, specs.len(), &mut options);
    super::ce7_payable::flash_targets(ctx, choices, &mut options);
    if !matches!(spec.what, Targetable::AtRandom(_))
        && chooser(ctx, specs, index, done, choices) == ctx.player
    {
        super::ce7_payable::ce8_taxed_targets(ctx, choices, &mut options);
        r5509_flagbearer::r5509_narrow(ctx, choices, done, specs, index, &mut options);
    }
    let left = u32::try_from(options.legal.len()).unwrap_or(u32::MAX);
    if left < options.min {
        return None;
    }
    options.max = options.max.min(left);
    // Every target of a divided amount gets at least one of it (CR 601.2d).
    if let Some(shared) = super::division::amount(ctx, choices, spec) {
        options.max = options.max.min(shared).max(options.min);
    }
    super::ce7_payable::cap_targets(ctx, choices, &mut options);
    Some(options)
}

/// The most questions one look ahead puts to the later specifications before it takes them for met, and the most of all
/// the looks of one question together.
const LOOKS: usize = 64;
const ALL_LOOKS: usize = 1024;

/// Whether the specifications from the next one to `last` can each be met after the targets in `choices`, by some choice
/// of the ones between; else the first that no choice reaches past (CR 601.2c). Which of many sets of targets leaves
/// enough is not looked for, and neither is what another player or chance would choose.
fn dead_end(
    ctx: &Ctx<'_>,
    choices: &Choices,
    done: &Done,
    asked: &Asked,
    last: usize,
    looks: &mut usize,
) -> Option<usize> {
    let index = choices.targets.len();
    if index > last || *looks == 0 {
        return None;
    }
    *looks -= 1;
    let spec = &asked.specs[index];
    if matches!(
        spec.what,
        Targetable::AtRandom(_) | Targetable::R112OpponentChooses(_) | Targetable::ChosenBy { .. }
    ) {
        return None;
    }
    let mut done = done.clone();
    let Some(options) = offered(ctx, choices, &mut done, asked, index) else {
        return Some(index);
    };
    let split = done.r5509_split != r5509_flagbearer::R5509Split::None;
    if options.min > 1 || split {
        return None;
    }
    // The least that can be chosen leaves the most to the later ones.
    let none = (options.min == 0 || !asks(&options)).then(Vec::new);
    // Which one is chosen matters only where a later specification reads it.
    let some = if asked.is_read(ctx, index) {
        options.legal.len()
    } else {
        1
    };
    let ones = options.legal.iter().take(some).map(|target| vec![*target]);
    let mut furthest = index;
    for targets in none.into_iter().chain(ones) {
        let mut trial = choices.clone();
        trial.targets.push(targets);
        furthest = furthest.max(dead_end(ctx, &trial, &done, asked, last, looks)?);
    }
    Some(furthest)
}

/// Leaves out of `options`, the question for `spec`, each target that no set of as many as must be chosen can hold ("two
/// target creatures controlled by the same player", CR 601.2c), and names what it lacks beside them.
fn without_loners(spec: &TargetSpec, options: &mut TargetOptions) {
    let joins: Vec<bool> = (0..options.legal.len())
        .map(|at| options.joins_a_set(at))
        .collect();
    let mut at = joins.iter();
    let mut loners = Vec::new();
    options.retain(|target| {
        let joined = at.next().copied().unwrap_or(true);
        if !joined {
            loners.push(BarredTarget {
                target: *target,
                wants: one_more_words(spec),
            });
        }
        joined
    });
    options.barred.extend(loners);
}

/// Leaves out of `options`, the question for the next of the specifications `asked`, each target after which a later one
/// has no legal choice, and names it beside them: a player is not led into a cast that ends for want of a target.
fn without_dead_ends(
    ctx: &Ctx<'_>,
    choices: &Choices,
    done: &Done,
    asked: &Asked,
    options: &mut TargetOptions,
) {
    let index = choices.targets.len();
    without_loners(&asked.specs[index], options);
    let Some(last) = asked.last_linked(ctx).filter(|last| *last > index) else {
        return;
    };
    // One target of several may be made good by the others: the whole answer is judged (`Pending::check_targets`).
    if options.max > 1 || !asked.is_read(ctx, index) {
        return;
    }
    let mut left = ALL_LOOKS;
    let mut barred = Vec::new();
    options.retain(|target| {
        let mut trial = choices.clone();
        trial.targets.push(vec![*target]);
        let mut looks = LOOKS.min(left);
        let given = looks;
        let ends = dead_end(ctx, &trial, done, asked, last, &mut looks);
        left -= given - looks;
        if let Some(at) = ends {
            barred.push(BarredTarget {
                target: *target,
                wants: wanted_words(&asked.specs[at]),
            });
        }
        ends.is_none()
    });
    options.barred.extend(barred);
    let most = u32::try_from(options.legal.len()).unwrap_or(u32::MAX);
    options.max = options.max.min(most);
    // "Up to one" is no choice of none where a later target is about it.
    if options.min == 0 && most > 0 && !leaves_the_rest(ctx, choices, done, &[]) {
        options.min = 1;
    }
}

/// The first specification of `choices`, none of them chosen yet, that cannot be met: alone, after every choice of those
/// before it, or because "another target" asks for more of one kind than there are.
pub(super) fn short(ctx: &Ctx<'_>, choices: &Choices) -> Option<TargetSpec> {
    let mut asked = Asked::of(ctx, choices);
    let lists: Vec<Option<TargetOptions>> = (0..asked.specs.len())
        .map(|index| {
            options_for(
                ctx.state,
                ctx.source,
                ctx.player,
                index,
                &asked.specs[index],
                false,
                ctx.cause(),
                choices.x,
                choices.modes_chooser(),
                &choices.optional_costs,
                choices.way,
                None,
                ctx.r118_by(),
            )
        })
        .collect();
    let at = (lists.iter().position(Option::is_none))
        .or_else(|| too_few(&asked, &lists))
        .or_else(|| {
            let last = asked.last_linked(ctx)?;
            if choices.x.is_none() && asked.specs.iter().any(reads_x) {
                return None;
            }
            let none = Choices {
                targets: Vec::new(),
                ..choices.clone()
            };
            let mut looks = LOOKS;
            dead_end(ctx, &none, &Done::default(), &asked, last, &mut looks)
        })?;
    Some(asked.specs.swap_remove(at))
}

/// The first specification that must take another target than all of those before it in its mode, and for which too few
/// are left once each of them has its fewest: a set of targets apart is no larger than what all of them may name.
fn too_few(asked: &Asked, lists: &[Option<TargetOptions>]) -> Option<usize> {
    (1..lists.len()).find(|index| {
        let base = asked.base(*index);
        if base == *index {
            return false;
        }
        let apart = |later: usize| {
            let read = earlier_read(&asked.specs[later]);
            (0..later - base)
                .all(|earlier| read.contains(&earlier) && is_apart(&asked.specs[later], earlier))
        };
        if !(base + 1..=*index).all(apart) {
            return false;
        }
        let own = || lists[base..=*index].iter().flatten();
        let mut named: Vec<Target> = Vec::new();
        for target in own().flat_map(|options| &options.legal) {
            if !named.contains(target) {
                named.push(*target);
            }
        }
        let wanted: usize = own()
            .map(|options| usize::try_from(options.min).unwrap_or(usize::MAX))
            .fold(0, usize::saturating_add);
        wanted > named.len()
    })
}

/// Whether the later targets can be chosen after `targets`, the answer to the question for the next specification.
pub(super) fn leaves_the_rest(
    ctx: &Ctx<'_>,
    choices: &Choices,
    done: &Done,
    targets: &[Target],
) -> bool {
    let asked = Asked::of(ctx, choices);
    let index = choices.targets.len();
    let Some(last) = asked.last_linked(ctx).filter(|last| *last > index) else {
        return true;
    };
    if done.r5509_split != r5509_flagbearer::R5509Split::None {
        return true;
    }
    let mut trial = choices.clone();
    trial.targets.push(targets.to_vec());
    dead_end(ctx, &trial, done, &asked, last, &mut LOOKS.clone()).is_none()
}

/// Whether every specification of `choices`, none of them chosen yet, can be met when the X announced is `x` (CR 601.2c):
/// those of each mode after one another, and one mode after another where each targets a player of its own.
pub(super) fn met(ctx: &Ctx<'_>, choices: &Choices, x: Option<u32>) -> bool {
    let asked = Asked::of(ctx, choices);
    let mut from = 0;
    while from < asked.specs.len() {
        let base = asked.base(from);
        let mode = (asked.bases[from..].iter())
            .take_while(|other| **other == base)
            .count();
        let specs = &asked.specs[from..from + mode];
        if !targets_met(
            ctx.state,
            ctx.source,
            ctx.player,
            specs,
            ctx.cause(),
            x,
            ctx.r118_by(),
        ) {
            return false;
        }
        from += mode;
    }
    let Some(last) = from.checked_sub(1).filter(|_| different_players(ctx)) else {
        return true;
    };
    let trial = Choices {
        x: x.or(choices.x),
        ..choices.clone()
    };
    dead_end(
        ctx,
        &trial,
        &Done::default(),
        &asked,
        last,
        &mut LOOKS.clone(),
    )
    .is_none()
}

pub(super) fn run(ctx: &Ctx<'_>, work: &mut Work<'_>) -> Option<Next> {
    let asked = Asked::of(ctx, work.choices);
    let specs = &asked.specs;
    while work.choices.targets.len() < specs.len() {
        let index = work.choices.targets.len();
        if let Some(next) = r112_pick_chooser(ctx, work, specs, index) {
            return Some(next);
        }
        let Some(mut options) = offered(ctx, work.choices, work.done, &asked, index) else {
            return Some(Next::Drop);
        };
        if let Targetable::AtRandom(_) = &specs[index].what {
            pick(ctx, work, options.legal, options.max);
            continue;
        }
        if work.done.r5509_split == r5509_flagbearer::R5509Split::None {
            without_dead_ends(ctx, work.choices, work.done, &asked, &mut options);
            if options.legal.len() < usize::try_from(options.min).unwrap_or(usize::MAX) {
                return Some(Next::Drop);
            }
        }
        if !asks(&options) {
            let pick = r5509_flagbearer::r5509_finish(work.done);
            work.choices.targets.push(pick.unwrap_or_default());
            continue;
        }
        options.triggered = ctx.triggered.is_some();
        options.mode = mode_place(ctx, work.choices, specs.len(), index);
        let moved = super::parts::r6012h_moved(ctx, work.choices);
        options.paid = Box::new(
            options
                .legal
                .iter()
                .filter_map(|target| target.object().map(|object| object.id))
                .filter(|id| moved.contains(id))
                .collect(),
        );
        let chooser = chooser(ctx, specs, index, work.done, work.choices);
        if chooser != ctx.player {
            // Another player chooses: backing out of the controller's spell or ability is not theirs to do.
            options.can_cancel = false;
            return Some(Next::Ask(Decision {
                player: chooser,
                kind: DecisionKind::ChooseTargets(options),
            }));
        }
        // A Flagbearer picked first is a question of its own, so the shares wait for all the targets.
        if work.done.r5509_split == r5509_flagbearer::R5509Split::None {
            options.divide = super::division::offered(ctx, work.choices, &specs[index], &options);
        }
        return Some(ctx.ask(DecisionKind::ChooseTargets(options)));
    }
    None
}

/// "Chosen at random": the game draws `count` of the `legal` targets with the next substream of its random source, after
/// those the modes drawn and the earlier random specifications spent. The choices count it, and the event that puts the
/// spell or ability on the stack spends the substream; nothing is drawn when there is nothing to choose from.
fn pick(ctx: &Ctx<'_>, work: &mut Work<'_>, mut legal: Vec<crate::choose::Target>, count: u32) {
    let count = usize::try_from(count).unwrap_or(usize::MAX);
    if count == 0 || legal.is_empty() {
        work.choices.targets.push(Vec::new());
        return;
    }
    let spent = u64::from(work.choices.random_modes) + u64::from(work.choices.random_targets);
    GameRng::substream(ctx.state.seed, ctx.state.rng_index + spent).shuffle(&mut legal);
    legal.truncate(count);
    work.choices.targets.push(legal);
    work.choices.random_targets = work.choices.random_targets.saturating_add(1);
}

/// Who chooses the targets of `spec`: for "target creature of their choice" the first player it names, in turn order
/// from the controller, who is still in the game; else the controller (CR 601.2c).
/// The targets already in `choices` may name that player ("that opponent chooses").
fn chooser(
    ctx: &Ctx<'_>,
    specs: &[TargetSpec],
    index: usize,
    done: &super::Done,
    choices: &Choices,
) -> PlayerId {
    if matches!(specs[index].what, Targetable::R112OpponentChooses(_)) {
        return done
            .r112_choosers
            .get(r112_rank(specs, index))
            .copied()
            .unwrap_or(ctx.player);
    }
    let Targetable::ChosenBy { who, .. } = &specs[index].what else {
        return ctx.player;
    };
    let origin = ctx.state.object(ctx.source).map_or(
        ObjectRef {
            id: ctx.source,
            counter: 0,
        },
        GameObject::reference,
    );
    let mut scope = match ctx.cause() {
        Some(cause) => Scope::triggered(ctx.state, ctx.player, origin, cause),
        None => Scope::announcing(ctx.state, ctx.player, origin),
    };
    scope.choices = choices;
    let named = scope.players(who).unwrap_or_default();
    ctx.state
        .turn_order_from(ctx.player)
        .into_iter()
        .find(|seat| named.contains(seat))
        .unwrap_or(ctx.player)
}

/// How many specifications "of an opponent's choice" come before the one at `index`.
fn r112_rank(specs: &[TargetSpec], index: usize) -> usize {
    specs[..index]
        .iter()
        .filter(|spec| matches!(spec.what, Targetable::R112OpponentChooses(_)))
        .count()
}

/// Whether `spec` asks for targets the opponent who chooses them controls.
fn opponent_owns_choice(spec: &TargetSpec) -> bool {
    matches!(&spec.what, Targetable::R112OpponentChooses(what) if of_the_chooser(what))
}

/// For a specification "of an opponent's choice", the opponent who chooses its targets, picked by the controller as the
/// spell or ability is announced (the Volcanic Offering rulings): settled alone when one opponent is in the game, else
/// asked with `ChooseOption`. Nobody is asked when the specification has its chooser or is of another kind; with no
/// opponent left the controller chooses.
fn r112_pick_chooser(
    ctx: &Ctx<'_>,
    work: &mut Work<'_>,
    specs: &[TargetSpec],
    index: usize,
) -> Option<Next> {
    if !matches!(specs[index].what, Targetable::R112OpponentChooses(_))
        || work.done.r112_choosers.len() > r112_rank(specs, index)
    {
        return None;
    }
    let mut opponents: Vec<PlayerId> = ctx
        .state
        .turn_order_from(ctx.player)
        .into_iter()
        .filter(|seat| ctx.state.is_alive(*seat) && ctx.state.is_opponent(ctx.player, *seat))
        .collect();
    if opponent_owns_choice(&specs[index]) {
        // An opponent with nothing to choose leaves the spell or ability without a target.
        let legal = legal_for(
            ctx.state,
            &specs[index],
            ctx.source,
            ctx.player,
            ctx.cause(),
            work.choices.x,
            work.choices.modes_chooser(),
            &work.choices.targets,
            None,
        );
        opponents.retain(|seat| {
            legal
                .iter()
                .any(|target| controls(ctx.state, *target) == Some(*seat))
        });
    }
    if let Some(pick) = work.done.r112_picked.take() {
        work.done
            .r112_choosers
            .push(opponents.get(pick).copied().unwrap_or(ctx.player));
        return None;
    }
    if opponents.len() < 2 {
        work.done
            .r112_choosers
            .push(opponents.first().copied().unwrap_or(ctx.player));
        return None;
    }
    Some(ctx.ask(DecisionKind::ChooseOption(OptionOptions {
        barred: Vec::new(),
        source: ctx.source,
        options: opponents.into_iter().map(ChoiceOption::Player).collect(),
        text: "Choose the opponent who chooses this target.".to_owned(),
        can_cancel: ctx.can_cancel(),
    })))
}
