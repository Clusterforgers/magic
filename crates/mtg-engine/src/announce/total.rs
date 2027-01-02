//! The total cost (CR 601.2f): the cost printed, replaced by an alternative cost, with the optional costs and X added
//! and the cost modifiers applied, in that order.
//!
//! The mana of the total is what the payment step asks for, from the sources that may pay it.

use mtg_cards::ability::Ability;
use mtg_cards::modify::SpendAs;
use mtg_core::ids::ObjectId;
use mtg_core::mana::ManaCost;

use super::payment::spend;
use super::{Ctx, Next, What, Work, alternative, c9_emerge_reduce, modifiers, optional, price, x};
use crate::any_mana::AnyMana;
use crate::choose::{
    BarredCost, Choices, CostsOptions, CostsTotal, CostsX, CountersOn, OptionalCost,
};
use crate::clphyr_life;
use crate::help::{self, Offered};
use crate::mana::{ManaOption, can_afford_with, reserve_energy};
use crate::mana_ability::keep_counters;
use crate::mana_takes::{r5506_leave_to_parts, split_by_leaving};
use crate::parts::Part;
use crate::price::Price;
use crate::priority::mana_options;
use crate::spend::Spend;

/// What a spell or ability costs to put on the stack.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Total {
    /// The mana to pay; `None` for a cost without any.
    pub(crate) mana: Option<ManaCost>,
    /// The mana abilities that may pay it.
    pub(crate) sources: Vec<ManaOption>,
    /// The life other parts of the cost pay, which the mana cannot use.
    pub(crate) life: u32,
    /// The creatures and graveyard cards that may pay part of the mana (convoke, delve), fixed after the total is.
    pub(crate) help: Offered,
    /// What the mana is spent on, which a restriction of the mana reads.
    pub(crate) spend: Spend,
}

/// Works out the total cost, with the life the cost modifiers add kept for the payment of the other parts; a player
/// whose life total is less than that life cannot pay it (CR 119.4) and the cast is taken back.
pub(super) fn run(ctx: &Ctx<'_>, work: &mut Work<'_>) -> Option<Next> {
    // The parts of a spell's cost that take an X counted from its targets are picked once the targets are chosen.
    if matches!(ctx.what, What::Spell(_))
        && super::r5523_x_cap::r116_x_of_targets(ctx).is_some()
        && let Some(next) = super::parts::run(ctx, work)
    {
        return Some(next);
    }
    let life = modifiers::life(ctx, work.choices);
    let short = ctx
        .state
        .player(ctx.player)
        .is_none_or(|seat| i64::from(seat.life()) < i64::from(life))
        || crate::rules::cant_lose_life(ctx.state, ctx.player);
    if life > 0 && short {
        return Some(Next::Drop);
    }
    work.done.modifier_life = life;
    // "X is twice the mana value of that spell": the X counted from the targets just chosen (CR 601.2f).
    if work.choices.x.is_none()
        && let Some(x) = super::r5523_x_cap::r116_x_with_targets(ctx, work.choices)
    {
        work.choices.x = Some(x);
    }
    if let Some(ask) = super::ce9_half_choice::run(ctx, work) {
        return Some(ask);
    }
    match of(ctx, work.choices) {
        Some(mut total) => {
            total.life = total.life.saturating_add(life);
            work.total = Some(total);
            None
        }
        None => Some(Next::Drop),
    }
}

/// `mana` of a spell cast by offering, reduced by the mana cost of the permanent sacrificed for it (CR 702.48b).
fn r301_offering_reduce(
    ctx: &Ctx<'_>,
    choices: &Choices,
    mana: Option<ManaCost>,
) -> Option<ManaCost> {
    let (What::Spell(spell), Some(mtg_cards::value::CastWay::Offering)) = (ctx.what, choices.way)
    else {
        return mana;
    };
    mana.map(|cost| {
        crate::r301_offering::r301_offering_cost(
            ctx.state,
            ctx.player,
            *spell,
            &ctx.needs.cost_parts(choices),
            choices.cost_picks().first().map(Vec::as_slice),
            &cost,
        )
    })
}

/// The total cost of the spell or ability with `choices` announced, or `None` when it cannot be worked out: the object
/// is gone or its cost has a part the engine does not pay.
pub(super) fn of(ctx: &Ctx<'_>, choices: &Choices) -> Option<Total> {
    let printed = printed(ctx, choices)?;
    let mana = alternative::replace(ctx, choices, printed.mana);
    let mana = optional::add(ctx, choices, mana);
    let mana = super::splice::add(ctx, choices, mana);
    let mana = price::add(ctx, choices, mana);
    let mana = match ctx.what {
        What::Ability(_) => mana,
        _ => x::add(ctx, choices, mana),
    };
    let changed = |mana: Option<ManaCost>| {
        let mana = modifiers::apply(ctx, choices, mana);
        let mana = c9_emerge_reduce::c9_emerge_reduce(ctx, choices, mana);
        let mana = r301_offering_reduce(ctx, choices, mana);
        modifiers::raised_to_least(ctx, choices, mana)
    };
    let more = clphyr_of_a_spell(ctx, mana.as_ref(), changed).unwrap_or(printed.more);
    let mana = changed(mana);
    // "Spend only mana of the chosen color to activate this ability" colors the total.
    let mana = match (ctx.what, ctx.ability, mana) {
        (What::Ability(address), Some(Ability::Activated { cost, .. }), Some(mana)) => Some(
            crate::price::chosen_color_only(ctx.state, address.object, cost, mana)?,
        ),
        (_, _, mana) => mana,
    };
    let spell = match ctx.what {
        What::Spell(spell) => Some(*spell),
        _ => None,
    };
    let source = match ctx.what {
        What::Ability(address) => Some(*address),
        _ => None,
    };
    let spend_as = match spell {
        // What pays for a spell is read once what helps pay for it is known.
        Some(_) => SpendAs::Normal,
        None => crate::rules::ep24_spend_as(ctx.state, ctx.player, None, source),
    };
    let mana = match spend_as {
        SpendAs::AnyType => mana.map(|mana| mana.paid_by_any_mana()),
        SpendAs::AnyColor => mana.map(|mana| mana.paid_by_any_color()),
        SpendAs::Normal | SpendAs::ColorlessAsAnyColor | SpendAs::SnowAsAnyColor => mana,
    };
    let mana = mana.map(|mana| crate::rules::ep24_life_for_mana(ctx.state, ctx.player, mana));
    // A way of casting already carries the symbol paid with life (`ways.rs`); the printed cost does not.
    let mana = if ctx.needs.ways.iter().any(|way| way.is(choices)) {
        mana
    } else {
        mana.map(|mana| crate::rules::r284_life_for_one(ctx.state, ctx.player, spell, mana))
    };
    let help = match ctx.what {
        What::Spell(spell) => {
            help::offered(ctx.state, ctx.player, *spell, &printed.taken, Some(choices))
                .leaving_first(&printed.leaving)
        }
        What::Ability(_) if printed.waterbend => help::waterbend(
            ctx.state,
            ctx.player,
            &printed.taken,
            printed.helpers,
            printed.helped_most,
        ),
        _ => Offered::default(),
    };
    let any = spell.map(|spell| {
        let granted = ctx.granted.as_ref().map(|granted| granted.spend_as);
        AnyMana::of(
            ctx.state,
            ctx.player,
            spell,
            granted.unwrap_or_default(),
            !help.is_empty(),
        )
    });
    let mana = match any {
        Some(any) => mana.map(|mana| any.cost(&mana).into_owned()),
        None => mana,
    };
    let clphyr_more = match &mana {
        Some(mana) => clphyr_life::asked_as(more, mana),
        None => Vec::new(),
    };
    Some(Total {
        mana,
        sources: printed.sources,
        life: printed.life,
        help,
        spend: Spend {
            r112_x_one_each: match ctx.what {
                What::Spell(spell) if r112_x_one_each(ctx.state, *spell) => choices.x.unwrap_or(0),
                _ => 0,
            },
            clphyr_more,
            ..crate::r281_kicked_spend::r281_kicked(
                ctx.state,
                ctx.what,
                choices,
                match any {
                    Some(any) => {
                        any.spend(spend(ctx, choices.way).clp_at_x(ctx.state, ctx.what, choices.x))
                    }
                    None => spend(ctx, choices.way).clp_at_x(ctx.state, ctx.what, choices.x),
                },
            )
        },
    })
}

/// What the cost of a spell, which `changed` makes the total of, takes more where life pays a symbol; `None` for an
/// ability, and where nothing changes a cost.
fn clphyr_of_a_spell(
    ctx: &Ctx<'_>,
    before: Option<&ManaCost>,
    changed: impl Fn(Option<ManaCost>) -> Option<ManaCost>,
) -> Option<Vec<u32>> {
    let (What::Spell(spell), Some(cost)) = (ctx.what, before) else {
        return None;
    };
    if !ctx.state.possible.costs {
        return None;
    }
    let own = clphyr_life::own(ctx.state, ctx.player, *spell, cost);
    Some(clphyr_life::more(cost, own, |cost| {
        changed(Some(cost)).unwrap_or(ManaCost::ZERO)
    }))
}

/// Whether the card `spell` pays its X one mana of each of that many colors (`CostItem::R112XOneEachColor`).
fn r112_x_one_each(state: &crate::state::GameState, spell: mtg_core::ids::ObjectId) -> bool {
    state.object(spell).is_some_and(|card| {
        crate::ability_reader::printed_rules(card.card()).any(|rule| {
            matches!(&**rule, Ability::AdditionalCost { cost, required: true, .. }
                if cost.0.contains(&mtg_cards::cost::CostItem::R112XOneEachColor))
        })
    })
}

/// The cost as the card prints it, what its other parts take and the sources that may pay its mana.
struct Printed {
    /// The mana of the cost.
    mana: Option<ManaCost>,
    /// The mana abilities that may pay it.
    sources: Vec<ManaOption>,
    /// The life the other parts pay.
    life: u32,
    /// The mana it takes more for symbols paid with life (`clphyr_life`).
    more: Vec<u32>,
    /// The objects the other parts tap or exile from a graveyard: no source of mana and no helper.
    taken: Vec<ObjectId>,
    /// The permanents the other parts of a spell's cost sacrifice, return or exile, which may help pay first.
    leaving: Vec<ObjectId>,
    /// The cost holds a waterbend part: artifacts and creatures may tap to pay for it.
    waterbend: bool,
    /// How much of the mana they may pay.
    helped_most: Option<u32>,
    /// Who may tap for it: creatures alone for `CostItem::CreaturesHelpPay`.
    helpers: crate::help::Helpers,
}

impl Printed {
    fn new(mana: Option<ManaCost>, sources: Vec<ManaOption>, life: u32) -> Self {
        Printed {
            mana,
            sources,
            life,
            more: Vec::new(),
            taken: Vec::new(),
            leaving: Vec::new(),
            waterbend: false,
            helped_most: None,
            helpers: crate::help::Helpers::Waterbend,
        }
    }
}

/// The objects an activation targets once its targets are announced (CR 601.2c comes before the total cost, 601.2f); `None`
/// before.
fn announced<'a>(
    choices: &Choices,
    targeted: &'a [crate::object::ObjectRef],
) -> Option<&'a [crate::object::ObjectRef]> {
    (!choices.targets.is_empty()).then_some(targeted)
}

/// The cost of the activation with the picks of its parts made (`free_activation::r114_cost_with_picks`).
fn r114_cost<'a>(
    ctx: &Ctx<'_>,
    choices: &Choices,
    ability: (crate::abilities::AbilityRef, &Ability),
    cost: &'a mtg_cards::cost::Cost,
) -> std::borrow::Cow<'a, mtg_cards::cost::Cost> {
    crate::free_activation::r114_cost_with_picks(
        ctx.state,
        ctx.player,
        ability,
        cost,
        choices.cost_picks(),
    )
}

/// The cost as the card prints it and the sources that may pay its mana: the mana cost of a spell, the cost of an
/// activated ability (never paid from its own source when that is tapped or lost for it), nothing for a loyalty cost
/// (counters, paid with the events) or a triggered ability.
fn printed(ctx: &Ctx<'_>, choices: &Choices) -> Option<Printed> {
    match ctx.what {
        What::Spell(spell) => {
            let mana_cost = ctx.state.object(*spell)?.card().mana_cost.clone();
            let cost =
                crate::r112_next_spend::r112_printed(ctx.state, ctx.player, *spell, mana_cost);
            let all = mana_options(ctx.state, ctx.player);
            let mut sources = crate::mana_takes::for_card(ctx.state, &all, *spell).into_owned();
            // The parts of the way it is cast and of its optional costs: the life they pay is not there for Phyrexian
            // mana, and what they sacrifice, tap, return or exile is not there to tap for mana or to help pay (convoke,
            // improvise, delve). Before the picks are made the player is assumed to give what leaves the most mana.
            let price = Price::casting(ctx.needs.cost_parts(choices))
                .r301_at_keeping_x_picks(choices.x.unwrap_or(0));
            if price.parts.is_empty() {
                return Some(Printed::new(cost, sources, 0));
            }
            let (leaving, taken) = if choices.cost_picks().is_empty() {
                let helpers =
                    help::offered(ctx.state, ctx.player, *spell, &[], Some(choices)).objects();
                let parts = price.r5506_claimed_parts(ctx.state, ctx.player, *spell, &helpers)?;
                r5506_leave_to_parts(&mut sources, price.parts.iter(), &parts);
                split_by_leaving(price.parts.iter(), &parts)
            } else {
                r5506_leave_to_parts(&mut sources, picks_of(&price), choices.cost_picks());
                split_by_leaving(picks_of(&price), choices.cost_picks())
            };
            reserve_energy(&mut sources, price.energy());
            keep_counters(
                ctx.state,
                ctx.player,
                &mut sources,
                &reserved(&price, *spell, choices),
            );
            Some(Printed {
                taken,
                leaving,
                ..Printed::new(cost, sources, price.life())
            })
        }
        What::Ability(ability) => match ctx.ability? {
            rules @ Ability::Activated { cost, .. } => {
                let x = choices.x.unwrap_or(0);
                let cost = r114_cost(ctx, choices, (*ability, rules), cost);
                let price = Price::announced_in(
                    &cost,
                    ctx.state,
                    ctx.player,
                    ability.object,
                    ability.source.granter(),
                )
                .ok()?
                .at(x);
                // The X is a part of the cost before anything changes it (CR 601.2f).
                let price = Price {
                    mana: x::add(ctx, choices, price.mana.clone()),
                    ..price
                };
                let mut sources = price.sources(ctx.state, ctx.player, ability.object);
                r5506_leave_to_parts(&mut sources, picks_of(&price), choices.cost_picks());
                keep_counters(
                    ctx.state,
                    ctx.player,
                    &mut sources,
                    &reserved(&price, ability.object, choices),
                );
                let picked = split_by_leaving(picks_of(&price), choices.cost_picks()).1;
                let life = price.life();
                let of_ability = (ability.object, *ability, rules);
                let announced = (!choices.targets.is_empty()).then_some(choices);
                let changed = |price: &Price| {
                    let (state, player) = (ctx.state, ctx.player);
                    crate::c11a_less::c11a_mana(state, player, of_ability, price, announced)
                };
                let mut printed = Printed::new(changed(&price), sources, life);
                printed.more = price.clphyr_more(ctx.state, changed);
                if price.has_waterbend() {
                    printed.waterbend = true;
                    printed.helped_most = price.helped_most(Some(x));
                    printed.helpers = price.helpers;
                    printed.taken = picked;
                    if price.tap || price.moves_source() {
                        printed.taken.push(ability.object);
                    }
                }
                Some(printed)
            }
            // A loyalty cost is counters; only what a cost modifier adds is mana.
            rules @ Ability::Loyalty { .. } => {
                let targeted = choices.targeted_objects();
                let Some((mana, price)) = crate::c11a_less::loyalty_mana(
                    ctx.state,
                    ctx.player,
                    (ability.object, *ability, rules),
                    announced(choices, &targeted),
                ) else {
                    return Some(Printed::new(None, Vec::new(), 0));
                };
                let sources = price.sources(ctx.state, ctx.player, ability.object);
                Some(Printed::new(Some(mana), sources, 0))
            }
            _ => Some(Printed::new(None, Vec::new(), 0)),
        },
        What::Trigger(_) | What::Attack(..) | What::Block(_) => {
            Some(Printed::new(None, Vec::new(), 0))
        }
    }
}

/// The mana of the total with `choices` announced; none while the X of the cost is open or no total can be worked out.
pub(super) fn mana_of(ctx: &Ctx<'_>, choices: &Choices) -> Option<ManaCost> {
    if ctx.needs.x.is_some() && choices.x.is_none() {
        return None;
    }
    of(ctx, choices)?.mana
}

/// The whole mana cost with each set of the costs `offered`, as `with` announces a set: every set of a few costs; none,
/// each alone and each two of many; then each of the `barred` ones alone. A total that cannot be worked out is left
/// out, and a set of several says whether it cannot all be paid now. While the X of the cost is open only the sets that
/// cannot be paid even with an X of 0 are told, with that mana.
pub(super) fn with_each(
    ctx: &Ctx<'_>,
    offered: &[OptionalCost],
    barred: &[BarredCost],
    with: impl Fn(&[usize]) -> Choices,
) -> Vec<CostsTotal> {
    sets_of(offered)
        .into_iter()
        .chain(barred.iter().map(|cost| vec![cost.index]))
        .filter_map(|costs| {
            let mut choices = with(&costs);
            let open = ctx.needs.x.is_some() && choices.x.is_none();
            if open {
                choices.x = Some(0);
            }
            let mana = mana_of(ctx, &choices)?;
            let unpaid =
                costs.len() > 1 && !of(ctx, &choices).is_some_and(|total| affordable(ctx, &total));
            (unpaid || !open).then_some(CostsTotal {
                costs,
                mana,
                unpaid,
            })
        })
        .collect()
}

/// The most X can still be with each set of the costs `offered` that can be paid, as `with` announces a set, while an X of the mana cost follows.
pub(super) fn x_left(
    ctx: &Ctx<'_>,
    offered: &[OptionalCost],
    with: impl Fn(&[usize]) -> Choices,
) -> Box<[CostsX]> {
    sets_of(offered)
        .into_iter()
        .filter_map(|costs| {
            let x = super::x::left_after(ctx, &with(&costs))?;
            Some(CostsX { costs, x })
        })
        .collect()
}

/// The sets of `offered` whose total is told: every set of at most [`CostsOptions::SETS`] costs, else none, each alone
/// and each two, the pairs of the first [`CostsOptions::PAIRED`] only.
fn sets_of(offered: &[OptionalCost]) -> Vec<Vec<usize>> {
    let index: Vec<usize> = offered.iter().map(|cost| cost.index).collect();
    if index.len() <= CostsOptions::SETS {
        return (0..1usize << index.len())
            .map(|set| {
                let taken = index.iter().enumerate();
                taken
                    .filter(|(at, _)| set & (1 << at) != 0)
                    .map(|(_, cost)| *cost)
                    .collect()
            })
            .collect();
    }
    let paired = index.get(..CostsOptions::PAIRED).unwrap_or(&index);
    let pairs = paired.iter().enumerate().flat_map(|(at, one)| {
        paired
            .iter()
            .skip(at + 1)
            .map(move |other| vec![*one, *other])
    });
    std::iter::once(Vec::new())
        .chain(index.iter().map(|cost| vec![*cost]))
        .chain(pairs)
        .collect()
}

/// Whether the player can pay the mana of `total` with the mana floating and the permanents they control, and with what
/// the best helper could pay of a spell with assist.
pub(super) fn affordable(ctx: &Ctx<'_>, total: &Total) -> bool {
    affordable_with(ctx, total, true)
}

/// [`affordable`] with nobody's help.
pub(super) fn affordable_alone(ctx: &Ctx<'_>, total: &Total) -> bool {
    affordable_with(ctx, total, false)
}

fn affordable_with(ctx: &Ctx<'_>, total: &Total, assisted: bool) -> bool {
    let Some(seat) = ctx.state.player(ctx.player) else {
        return false;
    };
    let life = crate::r4707_pay_costs::r4707_phyrexian_life(
        ctx.state,
        ctx.player,
        seat.life()
            .saturating_sub(i32::try_from(total.life).unwrap_or(i32::MAX)),
    );
    // A rule of the card may limit the mana of the way it is cast ("to cast it this way").
    let (pool, sources) = match ctx.what {
        What::Spell(spell) => (
            crate::r4705_spend_from::r4705_pool(
                ctx.state,
                *spell,
                total.spend.r112_way,
                seat.mana(),
            )
            .unwrap_or_else(|| seat.mana().clone()),
            crate::mana_takes::r112_for_card_way(
                ctx.state,
                &total.sources,
                *spell,
                total.spend.r112_way,
            )
            .into_owned(),
        ),
        _ => (seat.mana().clone(), total.sources.clone()),
    };
    let mut spend = std::borrow::Cow::Borrowed(&total.spend);
    if total.life > 0 {
        spend.to_mut().ce8_reserved = total.life;
    }
    let with = |cost: &ManaCost, sources: &[ManaOption]| {
        can_afford_with(cost, &pool, sources, total.help.help(), life, &spend)
    };
    let alone = |cost: &ManaCost| with(cost, &sources);
    // A mana ability the payment offers to activate (Vexing Puzzlebox) counts once the sources alone fall short.
    let announced = |cost: &ManaCost| {
        let abilities = super::payment::announced_while_paying(ctx);
        !abilities.is_empty() && {
            let spare = super::payment::spare_of(ctx);
            let more =
                crate::r281_mana_at_priority::r281_mana(ctx.state, ctx.player, &abilities, spare);
            with(cost, &[sources.as_slice(), &more].concat())
        }
    };
    total.mana.as_ref().is_none_or(|cost| {
        alone(cost)
            || announced(cost)
            || match ctx.what {
                What::Spell(spell) if assisted => {
                    super::assist::helped(ctx.state, ctx.player, *spell, cost)
                        .is_some_and(|less| alone(&less))
                }
                _ => false,
            }
    })
}

/// The counters the cost removes: those its text takes off `source` and those chosen among several permanents.
fn reserved(price: &Price, source: ObjectId, choices: &Choices) -> Vec<CountersOn> {
    let own = price.parts.iter().filter_map(|part| match part {
        Part::Counters { counter, count } => Some(CountersOn {
            on: source,
            counter: counter.clone(),
            count: *count,
        }),
        _ => None,
    });
    own.chain(choices.cost_counters().iter().flatten().cloned())
        .collect()
}

/// The parts of `price` that pick objects, in the order the picks are kept.
fn picks_of(price: &Price) -> impl Iterator<Item = &Part> {
    price
        .parts
        .iter()
        .filter(|part| matches!(part, Part::Pick(_)))
}
