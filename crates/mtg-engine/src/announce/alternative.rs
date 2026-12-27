//! The way a spell is cast (CR 601.2b, 118.9): for its mana cost, or for an alternative cost (flashback, evoke, overload,
//! madness, casting without paying its mana cost).
//!
//! `ways::of` lists the ways the card has where it is, with the cost each one pays in place of the mana cost. A card
//! with two or more is asked about with `ChooseOption`: the ways that can be used now (the targets can be announced and the
//! cost paid) are its options, the others stand beside them barred, each with why. With one way there is nothing to ask. The way chosen is kept in `Choices.way`, its cost replaces the mana cost in the total
//! cost, and the spell and the permanent it becomes remember it.

use mtg_core::mana::ManaCost;

use super::barred::Bar;
use super::{Ctx, Granted, Needs, Next, What, Work, total};
use crate::choose::{BarredOption, ChoiceOption, Choices, OptionOptions};
use crate::decision::{DecisionKind, Why};
use crate::state::GameState;
use crate::ways::{self, Way};

/// The ways the card a spell is cast from has, in the order of the rules.
pub(super) fn read(
    state: &GameState,
    player: mtg_core::ids::PlayerId,
    what: &What,
    granted: Option<Granted>,
) -> Vec<Way> {
    match (what, granted) {
        (What::Spell(spell), Some(granted)) => ways::granted_ways(state, player, *spell, &granted),
        (What::Spell(spell), None) => ways::of(state, player, *spell),
        (What::Ability(_) | What::Trigger(_) | What::Attack(..) | What::Block(_), _) => Vec::new(),
    }
}

pub(super) fn run(ctx: &Ctx<'_>, work: &mut Work<'_>) -> Option<Next> {
    if work.done.alternative {
        return None;
    }
    // A spell the rules give no way to cast is paid for with its mana cost.
    if ctx.needs.ways.is_empty() {
        // A resolution that lets the card be cast names how, and a card it cannot be cast in any way is not cast.
        if ctx.granted.is_some() {
            return Some(Next::Drop);
        }
        work.done.alternative = true;
        return None;
    }
    let offered = usable(ctx, work.choices);
    let picked = match (offered.as_slice(), work.done.way_picked) {
        ([], _) => return Some(Next::Drop),
        (_, Some(pick)) if pick < offered.len() => offered[pick],
        (_, _) => {
            let barred = barred(ctx, work.choices, &offered);
            if offered.len() == 1 && barred.is_empty() {
                offered[0]
            } else {
                let options = offered
                    .iter()
                    .map(|index| {
                        ChoiceOption::Label(whole_label(ctx, work.choices, &ctx.needs.ways[*index]))
                    })
                    .collect();
                return Some(ctx.ask(DecisionKind::ChooseOption(OptionOptions {
                    barred,
                    source: ctx.source,
                    options,
                    text: "Choose how to cast it.".to_owned(),
                    can_cancel: ctx.can_cancel(),
                })));
            }
        }
    };
    work.choices.way = ctx.needs.ways[picked].alternative;
    work.choices.choose_cost(ctx.needs.ways[picked].variant);
    work.done.alternative = true;
    None
}

/// The ways the card has where it is that are not among `usable` (by index in `needs.ways`), each with its place among
/// all of them and why it cannot be used now.
pub(super) fn barred(ctx: &Ctx<'_>, choices: &Choices, usable: &[usize]) -> Vec<BarredOption> {
    let every: Vec<(Way, Option<Why>)> = if ctx.granted.is_some() {
        ctx.needs
            .ways
            .iter()
            .map(|way| (way.clone(), None))
            .collect()
    } else {
        ways::every(ctx.state, ctx.player, ctx.source, &ctx.needs.ways)
    };
    if every.len() < 2 {
        return Vec::new();
    }
    every
        .into_iter()
        .enumerate()
        .filter(|(_, (way, closed))| {
            closed.is_some() || !usable.iter().any(|index| ctx.needs.ways[*index] == *way)
        })
        .map(|(at, (way, closed))| {
            // A way that is closed is not among those of the card, so its total is worked out as the only one.
            let needs = Needs {
                ways: vec![way.clone()],
                ..ctx.needs.clone()
            };
            let ctx = &Ctx {
                needs: &needs,
                granted: ctx.granted.clone(),
                ..*ctx
            };
            let bar = closed.map_or_else(|| why_not(ctx, choices, &way), Bar::from);
            BarredOption {
                at,
                option: ChoiceOption::Label(whole_label(ctx, choices, &way)),
                why: bar.why,
                short: bar.short,
            }
        })
        .collect()
}

/// `choices` with the spell cast in `way`.
fn taking(choices: &Choices, way: &Way) -> Choices {
    let mut trial = choices.clone();
    trial.way = way.alternative;
    trial.choose_cost(way.variant);
    trial
}

/// Why `way`, one the card has, cannot be used now: the time, a target or host, else its cost.
fn why_not(ctx: &Ctx<'_>, choices: &Choices, way: &Way) -> Bar {
    let (state, player, spell) = (ctx.state, ctx.player, ctx.source);
    if !(way.instant || ctx.granted.is_some() || crate::priority::sorcery_timing(state, player)) {
        return Why::SorcerySpeed.into();
    }
    if !ways::announceable_in(state, player, spell, way.alternative) {
        return crate::why::host(state, player, spell, way.alternative)
            .or_else(|| crate::why::target(state, player, spell, ctx.ability?))
            .unwrap_or(Why::OwnCondition)
            .into();
    }
    super::barred::unpaid(ctx, &taking(choices, way))
}

/// What keeps the ways open now from being paid that `reads` accepts, the one short of the least mana first; of every
/// way when none is open (a spell without a target is short of mana all the same).
fn nearest(ctx: &Ctx<'_>, reads: impl Fn(&Why) -> bool) -> Option<Bar> {
    let choices = Choices::default();
    let least = |trials: Vec<Choices>| {
        trials
            .iter()
            .map(|trial| super::barred::unpaid(ctx, trial))
            .filter(|bar| reads(&bar.why))
            .min_by_key(|bar| bar.short.as_ref().map_or(u32::MAX, ManaCost::mana_value))
    };
    least(open_ways(ctx, &choices).map(|(_, trial)| trial).collect()).or_else(|| {
        let ways = ctx.needs.ways.iter();
        least(ways.map(|way| taking(&choices, way)).collect())
    })
}

/// The way open now that is short of the least mana.
pub(super) fn nearest_mana(ctx: &Ctx<'_>) -> Option<Bar> {
    nearest(ctx, |why| matches!(why, Why::Mana { .. }))
}

/// The first way open now that lacks a part of its cost.
pub(super) fn nearest_part(ctx: &Ctx<'_>) -> Option<Bar> {
    nearest(ctx, |why| matches!(why, Why::Part { .. }))
}

/// The label of a way with the whole mana cost of the spell cast that way, taxes and reductions included, in place of the
/// cost the way prints; the printed one while an X is open.
fn whole_label(ctx: &Ctx<'_>, choices: &Choices, way: &Way) -> String {
    let trial = taking(choices, way);
    let printed = way.cost(printed_mana(ctx).as_ref());
    match total::mana_of(ctx, &trial) {
        Some(total) => with_total(&way.label, printed.as_ref(), &total),
        None => way.label.clone(),
    }
}

/// The mana cost of the card being cast.
fn printed_mana(ctx: &Ctx<'_>) -> Option<ManaCost> {
    ctx.state.object(ctx.source)?.card().mana_cost.clone()
}

/// `label` with `total` in place of the `printed` cost in it; one that names no cost says the total after its words.
fn with_total(label: &str, printed: Option<&ManaCost>, total: &ManaCost) -> String {
    let said = printed
        .map(ToString::to_string)
        .filter(|cost| !cost.is_empty() && label.matches(cost.as_str()).count() == 1);
    match said {
        Some(cost) => label.replacen(&cost, &total.to_string(), 1),
        None if !label.contains('{') && !total.symbols().is_empty() => {
            format!("{label}, {total} in all")
        }
        None => label.to_owned(),
    }
}

/// The ways, by index, that can be used now: the way is open at this time, the targets can be announced and the cost of the
/// way can be paid.
fn usable(ctx: &Ctx<'_>, choices: &Choices) -> Vec<usize> {
    open_ways(ctx, choices)
        .filter(|(_, trial)| super::mp6_paid_less::mp6_affordable(ctx, trial))
        .map(|(index, _)| index)
        .collect()
}

/// The ways, by index, that are open at this time and whose targets can be announced, each with `choices` as they are once
/// it is chosen.
fn open_ways<'a>(
    ctx: &'a Ctx<'_>,
    choices: &'a Choices,
) -> impl Iterator<Item = (usize, Choices)> + 'a {
    // A cast a resolution grants ignores the timing (CR 608.2g).
    let timing = ctx.granted.is_some() || crate::priority::sorcery_timing(ctx.state, ctx.player);
    ctx.needs
        .ways
        .iter()
        .enumerate()
        .filter(move |(_, way)| way.instant || timing)
        .filter(|(_, way)| {
            ways::targets_open(ctx.state, ctx.player, ctx.source, way.alternative, |_| true)
        })
        .map(|(index, way)| (index, taking(choices, way)))
}

/// Whether `pays` holds of `choices` in some way the spell can still be cast, before the way is chosen: what is asked first
/// may be paid for only with one of them (CR 601.2b, 601.2h).
pub(super) fn in_some_way(
    ctx: &Ctx<'_>,
    choices: &Choices,
    pays: impl Fn(&Choices) -> bool,
) -> bool {
    if ctx.needs.ways.is_empty() {
        return pays(choices);
    }
    open_ways(ctx, choices).any(|(_, trial)| pays(&trial))
}

/// The mana cost the way chosen puts in place of `mana`, if the spell is cast for an alternative cost.
pub(super) fn replace(
    ctx: &Ctx<'_>,
    choices: &Choices,
    mana: Option<ManaCost>,
) -> Option<ManaCost> {
    match ctx.needs.ways.iter().find(|way| way.is(choices)) {
        Some(way) => way.cost(mana.as_ref()),
        None => mana,
    }
}
