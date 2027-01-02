//! The modes of a modal spell or ability (CR 601.2b, 700.2).
//!
//! A mode is offered only when each of its target specifications has enough legal targets, beside those of the others it
//! must be chosen with and at some X the player can pay for when they read X; with fewer legal modes than
//! the fewest to choose, the announcement is rewound. A spell with entwine asks its optional costs first, and when the
//! entwine cost is paid every mode is chosen without a question (CR 702.42); one whose modes widen with a condition
//! (`all_if` or a number of modes, "if this spell's additional cost was paid, choose both instead") also asks them first,
//! so the condition reads them.
//! An ability that picks its modes at random chooses among the modes that could be chosen with the next substream of
//! the game's random source, and no player is asked; one that chooses a mode not yet chosen this turn, or ever, leaves
//! out the modes its tally holds. When several opponents could choose the modes, the controller picks which of them does
//! (CR 700.2e).

use super::{Ctx, Next, What, Work, alternative, optional, price, total, x};
use mtg_cards::value::{Amount, Condition};
use mtg_core::ids::PlayerId;

use crate::choose::{
    BarredMode, ChoiceOption, Choices, Modal, ModeBar, ModeOptions, ModesTotal, OptionOptions,
    announced_mode_options, any_reads_x, modal_of,
};
use crate::decision::{Decision, DecisionKind};
use crate::object::{GameObject, ObjectRef};
use crate::resolve::Scope;
use crate::rng::GameRng;

/// Whether how many modes are chosen hangs on an optional cost or on another fact of the cast ("choose one; if this
/// spell's additional cost was paid, choose both instead").
fn counts_by_cost(modal: &Modal<'_>) -> bool {
    let by_cost = |amount: &Amount| {
        matches!(amount, Amount::When { condition, .. }
            if matches!(**condition, Condition::Kicked | Condition::KickedWith(_) | Condition::AdditionalCostPaid))
    };
    modal.all_if.is_some()
        || by_cost(&modal.choose.min)
        || modal.choose.max.as_ref().is_some_and(by_cost)
}

/// Whether how many modes are chosen is the X of the cost ("Choose X. You may choose the same mode more than once.").
fn counts_by_x(modal: &Modal<'_>) -> bool {
    matches!(modal.choose.min, Amount::X) || matches!(modal.choose.max, Some(Amount::X))
}

/// Whether X is still to be asked before the modes it counts are chosen.
pub(super) fn asks_x_first(ctx: &Ctx<'_>, x_settled: bool) -> bool {
    ctx.needs.x.is_some()
        && !x_settled
        && (ctx.ability.and_then(modal_of)).is_some_and(|modal| counts_by_x(&modal))
}

pub(super) fn run(ctx: &Ctx<'_>, work: &mut Work<'_>) -> Option<Next> {
    if work.done.modes {
        return unchosen(ctx, work).then_some(Next::Drop);
    }
    if let Some(mut modal) = ctx.ability.and_then(modal_of) {
        // The optional costs are announced with the modes (CR 601.2b): asked first when the modes read them (entwine,
        // "if this spell was kicked, choose any number instead").
        let entwines = optional::entwines(ctx);
        if (entwines || counts_by_cost(&modal))
            && let Some(ask) = optional::run(ctx, work)
        {
            return Some(ask);
        }
        if entwines && optional::entwined(ctx, work.choices) {
            work.choices.modes = (0..modal.modes.len()).collect();
            work.done.modes = true;
            return None;
        }
        // "Choose X" counts the X that is announced with the modes, so it is asked first (CR 601.2b).
        if asks_x_first(ctx, work.done.x)
            && let Some(ask) = super::x::run(ctx, work)
        {
            return Some(ask);
        }
        // A trigger that reads the X of the spell its permanent came from knows it before its modes: "choose up to X"
        // (CR 107.3m) reads it.
        if ctx.needs.x.is_none() && work.choices.x.is_none() {
            work.choices.x = ctx.triggered.and_then(super::x::remembered);
        }
        modal.used = chosen_before(ctx, modal.once == crate::choose::C11dOnce::Ever);
        let Some(mut options) = announced_mode_options(
            ctx.state,
            ctx.source,
            ctx.player,
            &modal,
            ctx.can_cancel() && decider(ctx, work, &modal) == ctx.player,
            ctx.cause(),
            Some(&*work.choices),
        ) else {
            return Some(Next::Drop);
        };
        if !with_targets(ctx, work.choices, &modal, &mut options) {
            return Some(Next::Drop);
        }
        if !price::restrict(ctx, work.choices, &mut options) {
            return Some(Next::Drop);
        }
        if modal.at_random {
            return pick(ctx, work, &modal, &options);
        }
        if options.max > 0
            && let Some(ask) = clread21_pick_decider(ctx, work, &modal)
        {
            return Some(ask);
        }
        let decider = decider(ctx, work, &modal);
        work.choices.modes_by = (decider != ctx.player)
            .then(|| u8::try_from(decider.index()).ok())
            .flatten();
        options.totals = totals(ctx, work.choices, &options);
        // Nothing to choose between when no mode may be chosen.
        if options.max > 0 {
            return Some(Next::Ask(Decision {
                player: decider,
                kind: DecisionKind::ChooseMode(options),
            }));
        }
    }
    work.done.modes = true;
    unchosen(ctx, work).then_some(Next::Drop)
}

/// The most modes of which every set is tried for its targets.
const TRIED: usize = 8;

/// Whether the targets of one mode depend on what is chosen with it: the X, or the players the others target.
fn hang_together(ctx: &Ctx<'_>, modal: &Modal<'_>) -> bool {
    let read = |modes: &[mtg_cards::effect::Mode]| {
        (modes.iter()).any(|mode| any_reads_x(ctx.state, ctx.source, &mode.targets))
    };
    modal.different_players || (ctx.needs.x.is_some() && read(modal.modes))
}

/// `choices` with the modes `set`, each as often as it is in it.
fn choosing(choices: &Choices, set: &[usize]) -> Choices {
    let mut trial = choices.clone();
    trial.modes = set.to_vec();
    trial.modes.sort_unstable();
    trial
}

/// Whether the modes `set` have their targets together, at one X the player can pay for with them (CR 601.2b, 601.2c,
/// 700.2a).
fn met(ctx: &Ctx<'_>, choices: &Choices, set: &[usize]) -> bool {
    alternative::in_some_way(ctx, &choosing(choices, set), |trial| {
        x::leaves_targets(ctx, trial)
    })
}

/// Whether the modes answered have their targets together.
pub(super) fn have_targets(ctx: &Ctx<'_>, choices: &Choices, modes: &[usize]) -> bool {
    ctx.ability
        .and_then(modal_of)
        .is_none_or(|modal| !hang_together(ctx, &modal) || met(ctx, choices, modes))
}

/// Every set of `count` of `modes`.
fn sets(modes: &[usize], count: usize) -> Vec<Vec<usize>> {
    (0..1usize << modes.len())
        .filter(|set| usize::try_from(set.count_ones()).is_ok_and(|size| size == count))
        .map(|set| {
            let taken = modes.iter().enumerate();
            taken
                .filter(|(at, _)| set & (1 << at) != 0)
                .map(|(_, mode)| *mode)
                .collect()
        })
        .collect()
}

/// Bars the modes that are in no choice of the fewest whose targets can be met, and lowers the most to choose to what can
/// be met together. Returns whether enough are left.
fn with_targets(
    ctx: &Ctx<'_>,
    choices: &Choices,
    modal: &Modal<'_>,
    options: &mut ModeOptions,
) -> bool {
    if !hang_together(ctx, modal) || options.modes.len() > TRIED {
        return true;
    }
    let every: Vec<usize> = options.modes.iter().map(|mode| mode.index).collect();
    let counted = modal.pawprints.is_empty();
    let fewest = if counted {
        let least = if options.none_or_most {
            options.max
        } else {
            options.min
        };
        usize::try_from(least.max(1)).unwrap_or(usize::MAX)
    } else {
        1
    };
    let fits = |set: &Vec<usize>| met(ctx, choices, set);
    let left: Vec<usize> = if options.repeat || !counted {
        let same = |mode: &usize| fits(&vec![*mode; if options.repeat { fewest } else { 1 }]);
        every.iter().copied().filter(same).collect()
    } else {
        let good: Vec<Vec<usize>> = sets(&every, fewest).into_iter().filter(fits).collect();
        let most = usize::try_from(options.max).unwrap_or(usize::MAX);
        let together = (fewest + 1..=most.min(every.len()))
            .rev()
            .find(|count| sets(&every, *count).iter().any(fits))
            .unwrap_or(fewest);
        options.max = (options.max).min(u32::try_from(together).unwrap_or(u32::MAX));
        (every.iter().copied())
            .filter(|mode| good.iter().any(|set| set.contains(mode)))
            .collect()
    };
    let (kept, gone) = std::mem::take(&mut options.modes)
        .into_iter()
        .partition(|mode| left.contains(&mode.index));
    options.modes = kept;
    let gone: Vec<crate::choose::ModeOption> = gone;
    options.barred.extend(gone.into_iter().map(|mode| {
        let by_x = ctx.needs.x.is_some()
            && modal
                .modes
                .get(mode.index)
                .is_some_and(|mode| any_reads_x(ctx.state, ctx.source, &mode.targets));
        BarredMode {
            why: if by_x {
                ModeBar::XTarget {
                    most: most_x(ctx, &choosing(choices, &[mode.index])),
                }
            } else {
                ModeBar::NoTarget
            },
            index: mode.index,
            label: mode.label,
        }
    }));
    options.barred.sort_by_key(|mode| mode.index);
    let available = u32::try_from(options.modes.len()).unwrap_or(u32::MAX);
    if options.none_or_most && options.max > available {
        options.max = 0;
    } else if !options.repeat {
        options.max = options.max.min(available);
    }
    options.min <= options.max && (options.min == 0 || available > 0)
}

/// The most X the player can pay for in some way with what `choices` hold.
fn most_x(ctx: &Ctx<'_>, choices: &Choices) -> u32 {
    let most = std::cell::Cell::new(0);
    alternative::in_some_way(ctx, choices, |trial| {
        most.set(most.get().max(x::largest(ctx, trial).unwrap_or(0)));
        false
    });
    most.get()
}

/// Whether a triggered ability has no mode chosen, which takes it off the stack (CR 603.3c).
fn unchosen(ctx: &Ctx<'_>, work: &Work<'_>) -> bool {
    ctx.triggered.is_some()
        && work.choices.modes.is_empty()
        && !work.choices.random_modes
        && ctx.ability.and_then(modal_of).is_some()
}

/// The whole mana cost with each set of the modes offered, when choosing one costs something.
fn totals(ctx: &Ctx<'_>, choices: &Choices, options: &ModeOptions) -> Vec<ModesTotal> {
    if ctx.needs.modes.is_none() || options.repeat || options.modes.len() > ModeOptions::SETS {
        return Vec::new();
    }
    let most = usize::try_from(options.max).unwrap_or(usize::MAX);
    (0..1usize << options.modes.len())
        .filter(|set| usize::try_from(set.count_ones()).is_ok_and(|size| size <= most))
        .filter_map(|set| {
            let taken = options.modes.iter().enumerate();
            let modes: Vec<usize> = taken
                .filter(|(at, _)| set & (1 << at) != 0)
                .map(|(_, mode)| mode.index)
                .collect();
            let trial = Choices {
                modes: modes.clone(),
                ..choices.clone()
            };
            let mana = total::mana_of(ctx, &trial)?;
            Some(ModesTotal { modes, mana })
        })
        .collect()
}

/// Who chooses the modes: the player the controller picked among those `who` names, else the first of them in turn order,
/// and the controller when that is no one in the game (the table never waits on a seat that has left).
fn decider(ctx: &Ctx<'_>, work: &Work<'_>, modal: &Modal<'_>) -> PlayerId {
    clread21_deciders(ctx, modal)
        .get(work.done.clread21_mode_decider.unwrap_or(0))
        .copied()
        .unwrap_or(ctx.player)
}

/// The players who could choose the modes, in turn order from the controller.
fn clread21_deciders(ctx: &Ctx<'_>, modal: &Modal<'_>) -> Vec<PlayerId> {
    if modal.who.is_you() {
        return vec![ctx.player];
    }
    let origin = ctx.state.object(ctx.source).map_or(
        ObjectRef {
            id: ctx.source,
            counter: 0,
        },
        GameObject::reference,
    );
    let named = Scope::announcing(ctx.state, ctx.player, origin)
        .players(modal.who)
        .unwrap_or_default();
    let mut seats = ctx.state.turn_order_from(ctx.player);
    seats.retain(|seat| named.contains(seat));
    seats
}

/// The question which of several players chooses the modes, put to the controller (CR 700.2e); none once it is answered
/// or when only one could.
fn clread21_pick_decider(ctx: &Ctx<'_>, work: &Work<'_>, modal: &Modal<'_>) -> Option<Next> {
    if work.done.clread21_mode_decider.is_some() {
        return None;
    }
    let seats = clread21_deciders(ctx, modal);
    (seats.len() > 1).then(|| {
        ctx.ask(DecisionKind::ChooseOption(OptionOptions {
            barred: Vec::new(),
            source: ctx.source,
            options: seats.into_iter().map(ChoiceOption::Player).collect(),
            text: "Choose the player who chooses the mode.".to_owned(),
            can_cancel: ctx.can_cancel(),
        }))
    })
}

/// The modes this ability chose earlier in the turn, or in any turn for one that chooses a mode not yet chosen; none
/// for a spell.
fn chosen_before(ctx: &Ctx<'_>, ever: bool) -> Vec<usize> {
    let key = match ctx.what {
        What::Trigger(waiting) => {
            let t = &waiting.trigger;
            Some((t.source, t.origin, t.ability))
        }
        What::Ability(address) => ctx
            .state
            .object(address.object)
            .map(|source| (source.reference(), address.source, address.ability)),
        What::Spell(_) | What::Attack(..) | What::Block(_) => None,
    };
    let Some((source, origin, ability)) = key else {
        return Vec::new();
    };
    let tally = if ever {
        &ctx.state.modes_ever
    } else {
        &ctx.state.tallies.modes
    };
    tally
        .iter()
        .filter(|(from, via, at, _)| (*from, *via, *at) == (source, origin, ability))
        .map(|(_, _, _, mode)| *mode)
        .collect()
}

/// The modes drawn at random among those offered: as many as the ability chooses, or all of them when fewer can be
/// chosen. The choices say so, and the event that puts the ability on the stack spends the substream.
fn pick(
    ctx: &Ctx<'_>,
    work: &mut Work<'_>,
    modal: &Modal<'_>,
    options: &crate::choose::ModeOptions,
) -> Option<Next> {
    let mut left: Vec<usize> = options.modes.iter().map(|mode| mode.index).collect();
    let wanted = usize::try_from(modal.choose.fixed_min().unwrap_or(1)).unwrap_or(usize::MAX);
    GameRng::substream(ctx.state.seed, ctx.state.rng_index).shuffle(&mut left);
    left.truncate(wanted);
    left.sort_unstable();
    work.choices.modes = left;
    work.choices.random_modes = true;
    work.done.modes = true;
    None
}
