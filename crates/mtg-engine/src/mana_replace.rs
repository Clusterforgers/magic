//! Replacements of the mana a permanent adds as it is tapped for mana (CR 106.6, 614.1): "If a land is tapped for mana, it
//! produces {B} instead of any other type and amount", "If you tap a permanent for mana, it produces twice as much of that
//! mana instead".
//!
//! The replacement changes the options a payment plans with, so the planner and the activation agree on what a tap makes.
//! The player whose tap it is chooses the order of the replacements that apply to it (CR 616.1): each order that makes
//! different mana is a source of its own. An ability that does not tap its source is no tap for mana and stays as it is.

use mtg_cards::modify::ManaChange;
use mtg_core::ids::{ObjectId, PlayerId};
use mtg_core::mana::ManaType;

use crate::mana::ManaOption;
use crate::mana_tally::Traced;
use crate::object::GameObject;
use crate::resolve::Scope;
use crate::rules::ManaRule;
use crate::state::GameState;

/// The most mana one tap adds after its replacements: a multiplier chain cannot run away.
const MOST: usize = 64;

/// The distance between the source numbers of the variants the orders of the replacements make of one option; a
/// multiple of `mana_bonus::STRIDE`, so the activation still finds the ability it stands for.
const ORDER_STRIDE: usize = 1 << 28;

/// The most replacements whose orders are tried; more apply in the order of the rules.
const MOST_ORDERED: usize = 4;

/// `options` with the replacements in force applied, equal options kept once (a variant of an ability is a source of
/// its own and stays); the order of the rules first.
pub(crate) fn fold(
    state: &GameState,
    player: PlayerId,
    options: Vec<ManaOption>,
) -> Vec<ManaOption> {
    if state.rules().mana.is_empty() {
        return options;
    }
    let traced = fold_traced(
        state,
        player,
        options.into_iter().map(Traced::new).collect(),
    );
    traced.into_iter().map(|one| one.option).collect()
}

/// [`fold`] with each replacement noted on the option it changed.
pub(crate) fn fold_traced(
    state: &GameState,
    player: PlayerId,
    options: Vec<Traced>,
) -> Vec<Traced> {
    let rules = &state.rules().mana;
    if rules.is_empty() {
        return options;
    }
    let mut found: Vec<Traced> = Vec::with_capacity(options.len());
    for option in options {
        for made in orders(state, player, rules, option) {
            if !found.iter().any(|kept| kept.option == made.option) {
                found.push(made);
            }
        }
    }
    found
}

/// The replacements that apply as `player` taps the permanent `tapped` for mana, in the order of the rules.
fn applying<'a>(
    state: &GameState,
    player: PlayerId,
    rules: &'a [ManaRule],
    tapped: &GameObject,
) -> Vec<&'a ManaRule> {
    rules
        .iter()
        .filter(|rule| rule.who.contains(&player))
        .filter(|rule| {
            // A rule until end of turn outlasts its source, and its controller's stay in the game (CR 611.2a, 800.4a).
            Scope::announcing(state, rule.controller, rule.source)
                .selects(&rule.what, tapped.reference())
                .unwrap_or(false)
        })
        .collect()
}

/// The types of mana a tap of the permanent `id` by `player` for one mana of each of `types` (several mana of it where
/// `several` says so) could add once the replacements in force have changed them, in any order the player could choose
/// (CR 106.7).
pub(crate) fn types_after(
    state: &GameState,
    (player, id): (PlayerId, ObjectId),
    types: Vec<ManaType>,
    several: bool,
) -> Vec<ManaType> {
    let rules = &state.rules().mana;
    if rules.is_empty() || types.is_empty() {
        return types;
    }
    let Some(tapped) = state.object(id) else {
        return types;
    };
    let changes: Vec<ManaChange> = applying(state, player, rules, tapped)
        .iter()
        .map(|rule| rule.change)
        .collect();
    let ordered = changes.len().min(MOST_ORDERED);
    let mut found = Vec::new();
    for changes in r5511_chosen(&changes) {
        for order in permutations(ordered) {
            for kind in &types {
                let mut made = (*kind, several);
                in_turn(
                    &changes,
                    order.iter().copied().chain(ordered..changes.len()),
                    |at| {
                        let waits = waits(changes[at], made.1);
                        made = type_after(made, changes[at]);
                        !waits
                    },
                );
                if !found.contains(&made.0) {
                    found.push(made.0);
                }
            }
        }
    }
    found
}

/// Whether the replacement `how` has nothing to replace yet: one of several mana where there is `several` of none.
fn waits(how: ManaChange, several: bool) -> bool {
    matches!(how, ManaChange::SeveralToOne(_)) && !several
}

/// Applies `changes` in `order`, each once: `apply` says whether the one at a place had something to replace, and one that
/// had nothing is tried again after the others, since they may have made what it replaces (CR 616.1f).
fn in_turn(
    changes: &[ManaChange],
    order: impl Iterator<Item = usize>,
    mut apply: impl FnMut(usize) -> bool,
) {
    let late: Vec<usize> = order
        .filter(|at| *at < changes.len() && !apply(*at))
        .collect();
    for at in late {
        apply(at);
    }
}

/// The type one or several mana of `kind` have after one replacement, and whether they are several still.
fn type_after((kind, several): (ManaType, bool), how: ManaChange) -> (ManaType, bool) {
    match how {
        ManaChange::OnlyType(to) => (to, several),
        ManaChange::One(to) => (to, false),
        ManaChange::SeveralToOne(to) if several => (to, false),
        ManaChange::Convert { from, to } if from == kind => (to, several),
        ManaChange::Times(times) => (kind, several || times > 1),
        ManaChange::Convert { .. }
        | ManaChange::SeveralToOne(_)
        | ManaChange::OnlyChosenColor
        | ManaChange::OneChosenColor => (kind, several),
    }
}

/// The options one option becomes, one for each order of the replacements that makes different mana.
fn orders(state: &GameState, player: PlayerId, rules: &[ManaRule], traced: Traced) -> Vec<Traced> {
    if traced.option.tapless {
        return vec![traced];
    }
    let Some(tapped) = state.object(traced.option.source.object) else {
        return vec![traced];
    };
    let applying = applying(state, player, rules, tapped);
    let changes: Vec<ManaChange> = applying.iter().map(|rule| rule.change).collect();
    let ordered = changes.len().min(MOST_ORDERED);
    let mut found: Vec<Traced> = Vec::new();
    for changes in r5511_chosen(&changes) {
        for order in permutations(ordered) {
            let mut next = traced.clone();
            // Replacements past the limit apply last, in the order of the rules.
            let order = order.into_iter().chain(ordered..changes.len());
            in_turn(&changes, order, |at| {
                let waits = waits(changes[at], made(&next.option) > 1);
                let before = next.option.amount();
                change(&mut next.option, changes[at]);
                next.changed(applying[at].source.id, before);
                !waits
            });
            let same = |kept: &Traced| {
                let (kept, next) = (&kept.option, &next.option);
                (kept.produces, kept.count, &kept.also) == (next.produces, next.count, &next.also)
            };
            if !found.iter().any(same) {
                next.option.source.ability += found.len() * ORDER_STRIDE;
                found.push(next);
            }
        }
    }
    found
}

/// The changes with each color the tapping player may choose put in place of a choice of color, one list per way to
/// choose (CR 106.6): each way is a source of its own, as an order is.
fn r5511_chosen(changes: &[ManaChange]) -> Vec<Vec<ManaChange>> {
    const COLORS: [ManaType; 5] = [
        ManaType::White,
        ManaType::Blue,
        ManaType::Black,
        ManaType::Red,
        ManaType::Green,
    ];
    let mut all: Vec<Vec<ManaChange>> = vec![Vec::new()];
    for change in changes {
        let ways: Vec<ManaChange> = match change {
            ManaChange::OnlyChosenColor => COLORS.map(ManaChange::OnlyType).to_vec(),
            ManaChange::OneChosenColor => COLORS.map(ManaChange::One).to_vec(),
            other => vec![*other],
        };
        all = all
            .into_iter()
            .flat_map(|done| {
                ways.iter().map(move |way| {
                    let mut next = done.clone();
                    next.push(*way);
                    next
                })
            })
            .collect();
    }
    all
}

/// Every order of `0..n`, the rule order first.
fn permutations(n: usize) -> Vec<Vec<usize>> {
    if n == 0 {
        return vec![Vec::new()];
    }
    let mut all = Vec::new();
    for first in 0..n {
        for mut tail in permutations(n - 1) {
            for at in &mut tail {
                if *at >= first {
                    *at += 1;
                }
            }
            tail.insert(0, first);
            all.push(tail);
        }
    }
    all
}

/// How many mana an option adds.
fn made(option: &ManaOption) -> usize {
    usize::try_from(option.count).unwrap_or(MOST) + option.also.len()
}

/// The option after one replacement.
fn change(option: &mut ManaOption, how: ManaChange) {
    match how {
        ManaChange::OnlyType(kind) => {
            option.produces = kind;
            option.also.iter_mut().for_each(|mana| *mana = kind);
        }
        ManaChange::SeveralToOne(kind) => {
            if made(option) > 1 {
                change(option, ManaChange::One(kind));
            }
        }
        ManaChange::One(kind) => {
            option.produces = kind;
            option.count = 1;
            option.also.clear();
        }
        ManaChange::Times(times) => {
            let times = usize::try_from(times).unwrap_or(1).max(1);
            let count = usize::try_from(option.count).unwrap_or(MOST);
            option.count = u32::try_from((count * times).min(MOST)).unwrap_or(1);
            let also: Vec<ManaType> = option.also.repeat(times);
            option.also = also.into_iter().take(MOST).collect();
        }
        // A choice of color is made before the change applies (`r5511_chosen`).
        ManaChange::OnlyChosenColor | ManaChange::OneChosenColor => {}
        ManaChange::Convert { from, to } => {
            if option.produces == from {
                option.produces = to;
            }
            option
                .also
                .iter_mut()
                .filter(|mana| **mana == from)
                .for_each(|mana| *mana = to);
        }
    }
}

#[cfg(test)]
mod tests;
