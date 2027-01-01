//! The optional costs paid in addition to the cost (CR 601.2b, 118.8, 702.27, 702.33, 702.42): kicker, multikicker,
//! buyback, entwine and "As an additional cost to cast this spell, you may ...".
//!
//! A cost that may be paid once is offered with the others in `ChooseCosts`; one that may be paid any number of times
//! (multikicker) is asked afterwards with `ChooseNumber`. What the player can pay for with the rest of the total
//! cost (the mana, the life and the objects the parts take) may be chosen; a cost they cannot pay is named beside it, barred,
//! with why. The costs chosen are kept in
//! `Choices.optional_costs`, a repeatable cost once for each payment, their mana joins the total cost, their parts are
//! picked and paid with the others (`parts.rs`), and the spell, the permanent it becomes and their abilities remember
//! them. A spell with entwine asks its costs before its modes, since paying entwine chooses them all, and so does one
//! whose modes widen with a condition ("if this spell was kicked, choose any number instead", `modes::counts_by_cost`).

use mtg_cards::CardDefinition;
use mtg_cards::ability::Ability;
use mtg_cards::cost::{Cost, CostItem};
use mtg_cards::keyword::Keyword;
use mtg_cards::refs::TargetSpec;
use mtg_cards::value::CastWay;
use mtg_core::mana::ManaCost;

use super::{Ctx, Next, What, Work, targets, total};
use crate::ability_reader;
use crate::choose::{
    BarredCost, Choices, CostsOptions, NumberOptions, OptionalCost, asks_too_many_modes,
    every_mode_is_legal, modal_of, unmet_in_turn,
};
use crate::decision::{DecisionKind, Why};
use crate::keywords::{self, OptionalKind, gift};
use crate::object::{GameObject, ObjectRef};
use crate::parts::Part;
use crate::price::Price;
use crate::state::GameState;

/// The most times a cost is offered to be paid: more mana than any game has.
const MOST_TIMES: usize = 100;

/// A cost the player may pay in addition.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Optional {
    /// The cost as the card prints it.
    pub(crate) label: String,
    /// The mana it adds to the total cost.
    pub(crate) mana: ManaCost,
    /// The other parts it pays: life and the objects the player picks.
    pub(crate) parts: Vec<Part>,
    /// Whether it may be paid any number of times, and not only once.
    pub(crate) repeatable: bool,
    /// What paying it does.
    pub(crate) kind: OptionalKind,
    /// Whether the engine pays it. A cost with a part it does not pay stays in the list, so the indices that name a cost
    /// are the same wherever they are read, and is never offered.
    pub(crate) offerable: bool,
    /// The `{X}` symbols of a kicker or replicate cost ("Kicker {X}"), whose X the spell announces once chosen (CR 601.2b).
    pub(crate) x: u32,
    /// The least X such a kicker allows ("X can't be 0").
    pub(crate) least_x: u32,
    /// The keyword that gives the cost when the card does not print it.
    pub(crate) given: Option<mtg_cards::value::PaidKeyword>,
}

impl Optional {
    /// A kicker-like cost of mana alone.
    #[cfg(test)]
    pub(crate) fn mana_only(label: &str, mana: &str, repeatable: bool) -> Self {
        Optional {
            label: label.to_owned(),
            mana: ManaCost::parse(mana).unwrap(),
            parts: Vec::new(),
            repeatable,
            kind: OptionalKind::Kicker,
            offerable: true,
            x: 0,
            least_x: 0,
            given: None,
        }
    }
}

/// One optional cost a card prints, before the engine reads what it pays.
struct Printed {
    kind: OptionalKind,
    name: &'static str,
    cost: Cost,
    repeatable: bool,
}

/// The optional costs a card prints, in the order it prints them: the keywords that give one and the abilities that say
/// "As an additional cost to cast this spell, you may ...".
fn printed(card: &CardDefinition) -> impl Iterator<Item = Printed> + '_ {
    ability_reader::printed_rules(card).flat_map(|rule| match &**rule {
        Ability::Keyword(keyword) => {
            let own = keywords::rules(keyword)
                .additional_cost(keyword)
                .map(|extra| Printed {
                    kind: extra.kind,
                    name: extra.name,
                    cost: extra.cost,
                    repeatable: extra.repeatable,
                });
            // A keyword the macro table expands (teamwork) can stand for an optional cost.
            let expanded = keywords::rules(keyword)
                .adds_abilities(keyword)
                .into_iter()
                .filter_map(|ability| additional(&ability));
            own.into_iter().chain(expanded).collect::<Vec<_>>()
        }
        other => additional(other).into_iter().collect(),
    })
}

/// The optional cost an "As an additional cost to cast this spell, you may ..." ability states.
fn additional(ability: &Ability) -> Option<Printed> {
    match ability {
        Ability::AdditionalCost {
            cost,
            required: false,
            repeatable,
        } => Some(Printed {
            kind: OptionalKind::Additional,
            name: "",
            cost: cost.clone(),
            repeatable: *repeatable,
        }),
        _ => None,
    }
}

/// The optional costs of `card` that `chosen` names by their index, as printed.
pub(super) fn costs_paid(card: &CardDefinition, chosen: &[usize]) -> Vec<Cost> {
    if chosen.is_empty() {
        return Vec::new();
    }
    printed(card)
        .enumerate()
        .filter(|(index, _)| chosen.contains(index))
        .map(|(_, printed)| printed.cost)
        .collect()
}

/// What `printed` costs: the mana, the parts and whether the engine pays them as a spell is announced.
fn read_cost(printed: Printed) -> Optional {
    let Printed {
        kind,
        name,
        cost,
        repeatable,
    } = printed;
    let none = |label: String| Optional {
        label,
        mana: ManaCost::ZERO,
        parts: Vec::new(),
        repeatable,
        kind,
        offerable: false,
        x: 0,
        least_x: 0,
        given: None,
    };
    // A promise costs nothing and is always offered; who gets the gift is chosen with it (`offered_once`).
    if kind == OptionalKind::Gift {
        return Optional {
            offerable: true,
            ..none(name.to_owned())
        };
    }
    // "You may waterbend {6}" is {6} the caster's artifacts and creatures may help pay (`help::offered`).
    let waterbends = cost
        .0
        .iter()
        .any(|item| matches!(item, CostItem::Waterbend(_)));
    let name = if waterbends { "Waterbend" } else { name };
    let Some(cost) = super::required::r109_waterbend_as_mana(&cost) else {
        return none(name.to_owned());
    };
    let Ok(price) = Price::announced(&cost) else {
        return none(name.to_owned());
    };
    let mana = price.mana.clone().unwrap_or_default();
    // A kicker and a replicate cost equal to a mana cost may hold `{X}`: the spell announces one X for all of them once
    // they are chosen (CR 107.3a).
    let x = if matches!(kind, OptionalKind::Kicker | OptionalKind::Repeated) {
        price.x
    } else {
        0
    };
    let mut words: Vec<String> = Vec::new();
    if price.mana.is_some() || x > 0 {
        words.push(format!(
            "{}{}",
            "{X}".repeat(x as usize),
            if price.mana.is_some() {
                mana.to_string()
            } else {
                String::new()
            }
        ));
    }
    words.extend(price.parts.iter().map(Part::text));
    let label = if name.is_empty() {
        words.join(", ")
    } else {
        format!("{name} {}", words.join(", "))
    };
    let mut counted = price.clone();
    counted.x -= x;
    // A pick by the X announced ("sacrifice a creature with power X", casualty X) is asked with the parts once the cost
    // is chosen, its X with it (`parts`).
    counted.parts.retain(|part| !part.r301_picks_by_x());
    let payable = payable(&counted) && (price.mana.is_some() || x > 0 || !price.parts.is_empty());
    Optional {
        label,
        mana,
        parts: price.parts,
        repeatable,
        kind,
        offerable: payable,
        least_x: if x > 0 { super::x::least_of(&cost) } else { 0 },
        x,
        given: None,
    }
}

/// Whether the engine pays the cost `price` reads as a spell is announced. A part that needs a source to lose, tap or
/// hold counters, or an X, is not paid for a spell; a repeated cost asks its picks again for each payment.
pub(super) fn payable(price: &Price) -> bool {
    !price.tap
        && !price.untap
        && !price.moves_source()
        && price.x == 0
        && price
            .parts
            .iter()
            .all(|part| !part.is_counted() && !matches!(part, Part::Counters { .. }))
}

/// The most `{X}` symbols a kicker of `card` holds: a card kicked for one announces X (CR 601.2b).
pub(super) fn kicker_x(card: &CardDefinition) -> u32 {
    printed(card)
        .map(read_cost)
        .map(|cost| cost.x)
        .max()
        .unwrap_or(0)
}

/// Whether an optional cost of `card` picks by the X announced ("you may sacrifice a creature with power X", casualty
/// X): the spell announces that X when the cost is chosen, and X is 0 when it is not.
pub(super) fn r116_picks_by_x(card: &CardDefinition) -> bool {
    printed(card)
        .map(read_cost)
        .any(|cost| cost.parts.iter().any(Part::r301_picks_by_x))
}

/// Whether an optional cost chosen in `choices` picks by the X announced (`r116_picks_by_x`).
pub(super) fn r116_chosen_picks_by_x(ctx: &Ctx<'_>, choices: &Choices) -> bool {
    choices
        .optional_costs
        .iter()
        .filter_map(|index| ctx.needs.optional.get(*index))
        .any(|cost| cost.parts.iter().any(Part::r301_picks_by_x))
}

/// The `{X}` symbols of the optional costs chosen in `choices`.
pub(super) fn chosen_x(ctx: &Ctx<'_>, choices: &Choices) -> u32 {
    choices
        .optional_costs
        .iter()
        .filter_map(|index| ctx.needs.optional.get(*index))
        .map(|cost| cost.x)
        .sum()
}

/// The least X the optional costs chosen in `choices` allow.
pub(super) fn chosen_least_x(ctx: &Ctx<'_>, choices: &Choices) -> u32 {
    choices
        .optional_costs
        .iter()
        .filter_map(|index| ctx.needs.optional.get(*index))
        .map(|cost| cost.least_x)
        .max()
        .unwrap_or(0)
}

/// The kind of value an optional "you may choose a creature type and ..." cost of `card` has its caster choose, when
/// that cost is among those `paid` names (CR 601.2b).
pub(super) fn r6012_chosen_kind(
    card: &CardDefinition,
    paid: &[usize],
) -> Option<mtg_cards::trigger::EntersChoice> {
    printed(card)
        .enumerate()
        .filter(|(index, _)| paid.contains(index))
        .find_map(|(_, printed)| {
            printed.cost.0.iter().find_map(|item| match item {
                mtg_cards::cost::CostItem::R110Choose(kind) => Some(*kind),
                _ => None,
            })
        })
}

/// The optional costs of a card, by index.
pub(crate) fn listed(card: &CardDefinition) -> Vec<Optional> {
    printed(card).map(read_cost).collect()
}

/// How many times the optional costs of `kind` were paid among those `paid` names, by index into the costs of `card`.
pub(crate) fn payments(card: &CardDefinition, paid: &[usize], kind: OptionalKind) -> usize {
    if paid.is_empty() {
        return 0;
    }
    let kinds: Vec<OptionalKind> = printed(card).map(|cost| cost.kind).collect();
    // A number from `gift::SEAT_BASE` up is a gift promised to a seat.
    // A number past the printed costs is a cost the spell was given, which no `kind` counts (`mp1_given_costs`).
    let kind_of = |index: usize| {
        if index >= gift::SEAT_BASE {
            Some(OptionalKind::Gift)
        } else {
            kinds.get(index).copied()
        }
    };
    paid.iter()
        .filter(|index| kind_of(**index) == Some(kind))
        .count()
}

/// Whether a spell or permanent of `card` that paid the costs `paid` is kicked for other objects: a kicker or multikicker of
/// its own was paid, or a sticker kicker (`choices`), and not replicate or squad (CR 702.33d).
pub(crate) fn kicked(card: &CardDefinition, paid: &[usize], choices: &Choices) -> bool {
    payments(card, paid, OptionalKind::Kicker) > 0 || !choices.r114_stickers().is_empty()
}

/// The names of the optional costs a card prints, by index; empty for one without a keyword.
pub(crate) fn printed_names(card: &CardDefinition) -> Vec<&'static str> {
    printed(card).map(|cost| cost.name).collect()
}

/// The optional costs open to the spell `spell` as it is cast ([`read`]).
pub(crate) fn optional_costs_of(
    state: &GameState,
    spell: mtg_core::ids::ObjectId,
) -> Vec<Optional> {
    read(state, &What::Spell(spell))
}

/// Whether the Kicker of `card` with this cost is among the optional costs `paid` names ("kicked with its {W} kicker").
pub(crate) fn kicked_with(card: &CardDefinition, paid: &[usize], cost: &Cost) -> bool {
    printed(card).enumerate().any(|(index, printed)| {
        printed.kind == OptionalKind::Kicker && printed.cost == *cost && paid.contains(&index)
    })
}

/// How many of the optional costs `paid` names are the "you may" additional cost of `card` with exactly this cost ("for
/// each additional {1}{R} you paid").
pub(crate) fn r117_paid_with(card: &CardDefinition, paid: &[usize], cost: &Cost) -> usize {
    let matching: Vec<usize> = printed(card)
        .enumerate()
        .filter(|(_, printed)| printed.kind == OptionalKind::Additional && printed.cost == *cost)
        .map(|(index, _)| index)
        .collect();
    paid.iter().filter(|index| matching.contains(index)).count()
}

/// The optional costs of a spell, in the order the card prints them, then the costs of the keywords static abilities give
/// it ("Each instant and sorcery spell you cast has replicate", CR 702.56b; casualty, conspire, offspring): one paid any
/// number of times only when the card does not print it.
pub(super) fn read(state: &GameState, what: &What) -> Vec<Optional> {
    let What::Spell(spell) = what else {
        return Vec::new();
    };
    let Some(object) = state.object(*spell) else {
        return Vec::new();
    };
    let mut costs = listed(object.card());
    let printed_keywords: Vec<&Keyword> = ability_reader::printed_rules(object.card())
        .filter_map(|rule| match &**rule {
            Ability::Keyword(keyword) => Some(keyword),
            _ => None,
        })
        .collect();
    let given = crate::spell_keywords::given_to_spell(state, object.controller(), *spell);
    for keyword in &given {
        if let Some(counted) = crate::mp1_given_costs::counted(keyword)
            && (!printed_keywords.contains(&keyword) || crate::spell_keywords::paid_apart(keyword))
            && let Some(extra) = keywords::rules(keyword).additional_cost(keyword)
        {
            costs.push(Optional {
                given: Some(counted),
                ..read_cost(Printed {
                    kind: extra.kind,
                    name: extra.name,
                    cost: extra.cost,
                    repeatable: extra.repeatable,
                })
            });
        }
    }
    // Each sticker kicker the caster's spells have is a cost of its own, paid at most once (the Wicker Picker rulings).
    let caster = object.controller();
    for kicker in crate::rules::r114_sticker_kickers(state, caster) {
        let scope = crate::resolve::Scope {
            casting: Some((*spell, caster)),
            ..crate::resolve::Scope::announcing(state, caster, kicker.source)
        };
        if scope
            .selects(&kicker.spells, object.reference())
            .unwrap_or(false)
        {
            costs.push(read_cost(Printed {
                kind: OptionalKind::R114StickerKicker,
                name: "Sticker kicker",
                cost: kicker.cost,
                repeatable: false,
            }));
        }
    }
    costs.extend(super::r6012f_any_amount::r6012f_offered(
        state, *spell, caster,
    ));
    costs
}

pub(super) fn run(ctx: &Ctx<'_>, work: &mut Work<'_>) -> Option<Next> {
    if work.done.optional {
        return None;
    }
    // An ability is not cast: it remembers what was paid for its source.
    if let What::Ability(_) | What::Trigger(_) = ctx.what {
        work.choices.optional_costs = paid_for(ctx);
        work.choices.way = cast_for(ctx);
        work.done.optional = true;
        return None;
    }
    if work.done.repeated.is_none() {
        let (offered, barred) = offers(ctx, work.choices);
        if offered.is_empty() && barred.is_empty() {
            work.done.repeated = Some(0);
        } else {
            let with = |costs: &[usize]| {
                let mut trial = work.choices.clone();
                trial.optional_costs.extend_from_slice(costs);
                trial
            };
            let totals = total::with_each(ctx, &offered, &barred, with);
            let x_left = total::x_left(ctx, &offered, with);
            return Some(
                ctx.ask(DecisionKind::ChooseCosts(CostsOptions {
                    source: ctx.source,
                    without: (!offered.is_empty())
                        .then(|| {
                            short_without(ctx, work)
                                .or_else(|| untargeted_without(ctx, work.choices, &offered))
                                .or_else(|| untimely_without(ctx, work.choices, &offered))
                        })
                        .flatten(),
                    optional: offered,
                    barred,
                    can_cancel: ctx.can_cancel(),
                    totals,
                    x_left,
                })),
            );
        }
    }
    let mut settled = work.done.repeated.unwrap_or(0);
    loop {
        work.done.repeated = Some(settled);
        let Some(index) = ctx.needs.repeatable().nth(settled) else {
            work.done.optional = true;
            return None;
        };
        let Some((fewest, most)) = times_paid(ctx, work.choices, index) else {
            settled += 1;
            continue;
        };
        let min = if paid_without(ctx, work) { 0 } else { fewest };
        let number = |times: usize| u32::try_from(times).unwrap_or(u32::MAX);
        let label = ctx.needs.optional.get(index).map_or("", |cost| &cost.label);
        return Some(ctx.ask(DecisionKind::ChooseNumber(NumberOptions {
            source: ctx.source,
            min: number(min),
            max: Some(number(most)),
            except: (min.max(1)..fewest).map(number).collect(),
            text: times_asked(ctx, work.choices, index, (most, label)),
            can_cancel: ctx.can_cancel(),
            cost: None,
            per_x: 0,
            x_left: x_left_by_times(ctx, work.choices, index, min..=most).into(),
            secret: false,
        })));
    }
}

/// The question for how many times the cost `index` is paid, which says so when only the targets keep it from more than
/// `most`.
fn times_asked(
    ctx: &Ctx<'_>,
    choices: &Choices,
    index: usize,
    (most, label): (usize, &str),
) -> String {
    let more = vec![index; most + 1];
    let short = most < MOST_TIMES
        && affordable(ctx, choices, &more)
        && takes_a_target(ctx, choices, &more).is_some();
    let why = if short {
        " There are no targets for more."
    } else {
        ""
    };
    format!("Choose how many times to pay {label}.{why}")
}

/// Whether the spell has entwine, which is paid before its modes are chosen.
pub(super) fn entwines(ctx: &Ctx<'_>) -> bool {
    ctx.needs
        .optional
        .iter()
        .any(|cost| cost.offerable && cost.kind == OptionalKind::Entwine)
}

/// Whether the player paid entwine, so every mode is chosen.
pub(super) fn entwined(ctx: &Ctx<'_>, choices: &Choices) -> bool {
    choices.optional_costs.iter().any(|index| {
        ctx.needs
            .optional
            .get(*index)
            .is_some_and(|cost| cost.kind == OptionalKind::Entwine)
    })
}

/// `mana` with the mana of the optional costs chosen added, a cost once for each time it was paid.
pub(super) fn add(ctx: &Ctx<'_>, choices: &Choices, mana: Option<ManaCost>) -> Option<ManaCost> {
    // A buyback cost is paid with the changes of buyback costs in play applied (Memory Crystal).
    let paid: Vec<ManaCost> = choices
        .optional_costs
        .iter()
        .filter_map(|index| ctx.needs.optional.get(*index))
        .map(|cost| {
            if cost.kind == OptionalKind::Buyback {
                crate::activation_kind::r5506_buyback_modified(
                    ctx.state,
                    ctx.source,
                    cost.mana.clone(),
                )
            } else {
                cost.mana.clone()
            }
        })
        .collect();
    if paid.is_empty() {
        return mana;
    }
    let symbols = mana
        .iter()
        .chain(paid.iter())
        .flat_map(|cost| cost.symbols().iter().copied());
    Some(ManaCost::from_symbols(symbols))
}

/// Whether the spell can be paid for, in some way it can be cast, with no more optional costs than are chosen.
fn paid_without(ctx: &Ctx<'_>, work: &Work<'_>) -> bool {
    let choices = &*work.choices;
    if work.done.alternative {
        affordable(ctx, choices, &[])
    } else {
        super::alternative::in_some_way(ctx, choices, |trial| affordable(ctx, trial, &[]))
    }
}

/// Why the spell cannot be cast with none of its optional costs paid, when one of them makes it cheaper and only then can
/// it be paid for (`mp6_paid_less`).
fn short_without(ctx: &Ctx<'_>, work: &Work<'_>) -> Option<Why> {
    let choices = &*work.choices;
    let repeats = |index| times_paid(ctx, choices, index).is_some();
    (!paid_without(ctx, work) && !ctx.needs.repeatable().any(repeats))
        .then(|| super::barred::unpaid(ctx, choices).why)
}

/// The target the spell lacks with none of its optional costs paid, when one of those `offered` gives every target a legal
/// choice ("if this spell was kicked, destroy target permanent instead", CR 601.2c).
fn untargeted_without(ctx: &Ctx<'_>, choices: &Choices, offered: &[OptionalCost]) -> Option<Why> {
    let short = target_short(ctx, choices)?;
    offered
        .iter()
        .any(|cost| {
            let mut trial = choices.clone();
            trial.optional_costs.push(cost.index);
            target_short(ctx, &trial).is_none()
        })
        .then_some(short)
}

/// That the spell cannot be cast at this time with none of its optional costs paid, when one of those `offered` lets it be
/// ("you may cast this spell as though it had flash if its additional cost was paid", CR 601.3e).
fn untimely_without(ctx: &Ctx<'_>, choices: &Choices, offered: &[OptionalCost]) -> Option<Why> {
    use super::r401_flash::holds_with;
    if holds_with(ctx, choices) {
        return None;
    }
    let opens = |cost: &OptionalCost| {
        let mut trial = choices.clone();
        trial.optional_costs.push(cost.index);
        holds_with(ctx, &trial)
    };
    offered.iter().any(opens).then_some(Why::SorcerySpeed)
}

/// The costs that may be paid once and that the player can pay for with the rest of the total cost, by index, and the
/// costs they cannot pay now, each with why; one that may be paid any number of times is barred when not even once.
fn offers(ctx: &Ctx<'_>, choices: &Choices) -> (Vec<OptionalCost>, Vec<BarredCost>) {
    let mut offered = Vec::new();
    let mut barred = Vec::new();
    for (index, cost) in ctx.needs.optional.iter().enumerate() {
        if !cost.offerable {
            continue;
        }
        if cost.kind == OptionalKind::Gift {
            gifts(ctx, choices, cost, (&mut offered, &mut barred));
            continue;
        }
        let modes_short = if cost.kind == OptionalKind::Entwine {
            mode_short(ctx)
        } else {
            None
        };
        let bar = match modes_short {
            Some(why) => why.into(),
            None if cost.repeatable && times_paid(ctx, choices, index).is_some() => continue,
            None if affordable(ctx, choices, &[index]) => {
                if let Some(why) = takes_a_target(ctx, choices, &[index]) {
                    barred.push(BarredCost {
                        index,
                        label: cost.label.clone(),
                        why,
                        short: None,
                    });
                    continue;
                }
                if !cost.repeatable {
                    offered.push(OptionalCost {
                        index,
                        label: cost.label.clone(),
                    });
                }
                continue;
            }
            None => {
                let mut trial = choices.clone();
                trial.optional_costs.push(index);
                super::barred::unpaid(ctx, &trial)
            }
        };
        barred.push(BarredCost {
            index,
            label: cost.label.clone(),
            why: bar.why,
            short: bar.short,
        });
    }
    (offered, barred)
}

/// The promise of a gift to each opponent still in the game, as the spell could still be cast with it: the targets the
/// spell needs with the gift promised must exist. It is offered as `gift::promise(opponent)`; one promise at most is
/// chosen (`choose::costs`).
fn gifts(
    ctx: &Ctx<'_>,
    choices: &Choices,
    cost: &Optional,
    (offered, barred): (&mut Vec<OptionalCost>, &mut Vec<BarredCost>),
) {
    if choices
        .optional_costs
        .iter()
        .any(|paid| *paid >= gift::SEAT_BASE)
    {
        return;
    }
    let opponents = ctx
        .state
        .turn_order_from(ctx.player)
        .into_iter()
        .filter(|opponent| ctx.state.is_opponent(ctx.player, *opponent));
    for opponent in opponents {
        let index = gift::promise(opponent);
        let label = format!("{} to player {}", cost.label, opponent.index() + 1);
        let mut trial = choices.clone();
        trial.optional_costs.push(index);
        match target_short(ctx, &trial) {
            None => offered.push(OptionalCost { index, label }),
            Some(why) => barred.push(BarredCost {
                index,
                label,
                why,
                short: None,
            }),
        }
    }
}

/// The first target specification of the spell that has no legal choice with the costs `choices` pays.
fn target_short(ctx: &Ctx<'_>, choices: &Choices) -> Option<Why> {
    targets::short(ctx, choices).as_ref().map(why_target)
}

/// The target `spec` asks for, in words.
fn why_target(spec: &TargetSpec) -> Why {
    let (needs, zone) = crate::wording::target_need(spec);
    Why::Target { needs, zone }
}

/// The target a mode of the spell lacks, so that not every mode can be chosen, which entwine asks for.
fn mode_short(ctx: &Ctx<'_>) -> Option<Why> {
    let Some(modal) = ctx.ability.and_then(modal_of) else {
        return Some(Why::OwnCondition);
    };
    if every_mode_is_legal(ctx.state, ctx.source, ctx.player, &modal, ctx.cause()) {
        return None;
    }
    let short = modal.modes.iter().find_map(|mode| {
        unmet_in_turn(
            ctx.state,
            ctx.source,
            ctx.player,
            &mode.targets,
            ctx.cause(),
            None,
            ctx.r118_by(),
        )
        .and_then(|at| mode.targets.get(at))
    });
    Some(short.map_or(Why::OwnCondition, why_target))
}

/// The target the spell lacks once `more` optional costs are paid, when it lacks none without them ("if this spell was
/// kicked, it deals damage to target creature", CR 601.2b, 601.2c).
fn takes_a_target(ctx: &Ctx<'_>, choices: &Choices, more: &[usize]) -> Option<Why> {
    let mut trial = choices.clone();
    trial.optional_costs.extend_from_slice(more);
    target_short(ctx, &trial)
        .filter(|_| target_short(ctx, choices).is_none())
        .or_else(|| takes_a_mode(ctx, choices, &trial))
}

/// The target of a mode the spell lacks once the costs of `trial` are paid, when those of `choices` ask for no more modes
/// than are legal ("if this spell's additional cost was paid, choose both instead", CR 601.2b, 700.2a).
fn takes_a_mode(ctx: &Ctx<'_>, choices: &Choices, trial: &Choices) -> Option<Why> {
    let modal = ctx.ability.and_then(modal_of)?;
    let too_many =
        |announced| asks_too_many_modes(ctx.state, ctx.source, ctx.player, &modal, announced);
    (ctx.cause().is_none() && too_many(trial) && !too_many(choices))
        .then(|| mode_short(ctx))
        .flatten()
}

/// The fewest and the most times the player can pay the repeatable cost `index` on top of what is chosen, with a target for
/// each time that asks for one more; `None` when they cannot pay it at all. The fewest are more than one where each payment
/// takes mana off the total and one alone takes too little ("This spell costs {1} less to cast for each creature tapped this
/// way", CR 601.2b, 601.2f).
fn times_paid(ctx: &Ctx<'_>, choices: &Choices, index: usize) -> Option<(usize, usize)> {
    let pays = |times: &usize| {
        let more = vec![index; *times];
        affordable(ctx, choices, &more) && takes_a_target(ctx, choices, &more).is_none()
    };
    let fewest = if pays(&1) {
        1
    } else {
        super::mp6_paid_less::times_claimed(ctx, index).find(pays)?
    };
    let most = (fewest..=MOST_TIMES).take_while(pays).last()?;
    Some((fewest, most))
}

/// The most X can be with each number of `times` that the cost `index` is paid; empty when no X of the mana cost follows.
fn x_left_by_times(
    ctx: &Ctx<'_>,
    choices: &Choices,
    index: usize,
    times: std::ops::RangeInclusive<usize>,
) -> Vec<u32> {
    times
        .map_while(|times| {
            let mut trial = choices.clone();
            trial.optional_costs.extend(vec![index; times]);
            super::x::left_after(ctx, &trial)
        })
        .collect()
}

/// Whether the total cost with `more` optional costs paid on top of `choices` can be paid.
fn affordable(ctx: &Ctx<'_>, choices: &Choices, more: &[usize]) -> bool {
    let mut trial = choices.clone();
    trial.optional_costs.extend_from_slice(more);
    total::of(ctx, &trial).is_some_and(|total| total::affordable(ctx, &total))
}

/// The source of an ability being announced.
fn source_of(ctx: &Ctx<'_>) -> Option<ObjectRef> {
    match ctx.what {
        What::Trigger(waiting) => Some(waiting.trigger.source),
        What::Ability(ability) => ctx.state.object(ability.object).map(GameObject::reference),
        What::Spell(_) | What::Attack(..) | What::Block(_) => None,
    }
}

/// The optional costs paid for the source of an ability, which the permanent remembers from its spell. A triggered
/// ability remembers them from the snapshot taken as it triggered, so it still reads them after its source has left.
fn paid_for(ctx: &Ctx<'_>) -> Vec<usize> {
    if let What::Trigger(waiting) = ctx.what
        && !waiting.trigger.snapshot.paid.is_empty()
    {
        return waiting.trigger.snapshot.paid.clone();
    }
    source_of(ctx).map_or_else(Vec::new, |source| paid_by(ctx.state, source))
}

/// The alternative cost the source of an ability was cast for, which the permanent remembers from its spell.
fn cast_for(ctx: &Ctx<'_>) -> Option<CastWay> {
    let source = source_of(ctx)?;
    ctx.state
        .object(source.id)
        .filter(|object| object.counter() == source.counter)
        .and_then(GameObject::cast_way)
}

/// The optional costs paid as `source` was cast, while it is the object that was named.
fn paid_by(state: &GameState, source: ObjectRef) -> Vec<usize> {
    state
        .object(source.id)
        .filter(|object| object.counter() == source.counter)
        .map_or_default(|object| object.paid_costs().to_vec())
}

/// The parts the paid optional costs of a spell pay, in the order of the costs.
pub(super) fn parts_paid(optional: &[Optional], choices: &Choices) -> Vec<Part> {
    choices
        .optional_costs
        .iter()
        .filter_map(|index| optional.get(*index))
        .flat_map(|cost| cost.parts.iter().cloned())
        .collect()
}
