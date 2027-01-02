//! Mana abilities (CR 605): the mana a player may make now, and the events of making it.
//!
//! A mana ability uses no stack. A plain `{T}: Add {X}` is a printed ability of the card (`AbilityDef::Mana`); any
//! other is in the rules of the card and read by `mana_shape`: its cost is `{T}`, sacrificing its source and fixed
//! amounts of life, energy and counters of the source; it may hold an activation condition; it adds mana (some number
//! of times, counted when it is offered) and runs effects that ask nothing. Every way to use one is a [`ManaOption`],
//! offered at priority and to pay for a spell or an ability.

mod alike;

use std::borrow::Cow;
use std::collections::BTreeSet;
use std::sync::Arc;

use mtg_cards::AbilityDef;
use mtg_cards::ability::Ability;
use mtg_cards::assemble::{ManaProduced, mana_shape};
use mtg_cards::cost::CostItem;
use mtg_cards::effect::Effect;
use mtg_cards::modify::Modification;
use mtg_cards::spend::SpendOn;
use mtg_cards::value::CounterKind;
use mtg_core::card::CardType;
use mtg_core::color::Color;
use mtg_core::ids::{ObjectId, PlayerId};
use mtg_core::mana::ManaType;

use crate::abilities::AbilityRef;
use crate::ability_reader::{abilities_of, each_ability_of};
use crate::characteristics::{Characteristics, characteristics, controller_of_object};
use crate::choose::CountersOn;
use crate::error::EngineError;
use crate::events::{Event, ZoneCause};
use crate::keywords;
use crate::mana::{ManaOption, ManaSource, Take};
use crate::mana_bonus;
use crate::mana_kinds::{
    COLORS, colors_among, combinations_of, devotion_lists, identity_types, mana_of,
    producible_types,
};
use crate::object::{Chosen, GameObject, PermanentState};
use crate::parts::{Kind, Part, Payer, Pick, energy};
use crate::resolve::{Scope, run_inline};
use crate::state::GameState;
use crate::zones::Zone;

/// The most ways one ability makes its mana: one for each type, one for each list of a choice among lists and one for
/// each combination of mana (`mana_shape` refuses an ability with more).
const VARIANTS: usize = mtg_cards::assemble::MANA_COMBINATIONS;

/// A mana ability from the rules of a permanent, with the option that stands for each way to use it.
struct RuleMana {
    /// The ability.
    body: Arc<Ability>,
    /// Using it taps the source.
    tap: bool,
    /// Its address among the abilities of the object, which records a use once each turn.
    address: AbilityRef,
    /// Its uses are limited (once each turn, a number of times each turn, once each game), so each one is logged.
    once: bool,
    /// One option for each type of mana it can make: one for a fixed type, one for each colour for "any color".
    options: Vec<ManaOption>,
}

/// The parts of the cost of `ability` besides `{T}` and the sacrifice, as the engine pays them.
fn parts_of(pays: &[&mtg_cards::cost::CostItem]) -> Vec<Part> {
    pays.iter()
        .filter_map(|item| Part::read(item).ok().flatten())
        .collect()
}

/// The parts of a cost that take other permanents of the payer, each with the permanents it may take now: the ones that
/// cannot attack come first when tapping, the order of the battlefield otherwise. The flag says the count is the X of the
/// mana added (left at 0 here).
fn takes_of(
    state: &GameState,
    player: PlayerId,
    source: ObjectId,
    barred: &[ObjectId],
    picks: &[&mtg_cards::cost::CostItem],
) -> Vec<(Take, bool)> {
    let owner = Payer {
        state,
        player,
        source,
        barred,
        granter: None,
        pays: crate::r4707_pay_costs::PaysFor::ManaAbility,
    };
    picks
        .iter()
        .filter_map(|item| {
            let part = Part::read(item).ok().flatten()?;
            if matches!(item, mtg_cards::cost::CostItem::Forage) {
                // Forage takes one Food or three graveyard cards, never a mix (CR 701.61a).
                let (sacrifice, count, from) =
                    crate::parts::forage::dk27_planned(&owner).unwrap_or((true, 1, Vec::new()));
                let take = Take {
                    sacrifice,
                    exile: !sacrifice,
                    r120_untap: false,
                    count: u32::try_from(count).unwrap_or(u32::MAX),
                    from,
                };
                return Some((take, false));
            }
            let counted = part.is_counted();
            let pick = match part {
                Part::Pick(pick) => pick,
                Part::X(inner) => match *inner {
                    Part::Pick(pick) => pick,
                    _ => return None,
                },
                _ => return None,
            };
            {
                let sacrifice = pick.kind == Kind::Sacrifice;
                let exile = pick.kind == Kind::ExileHand;
                let r120_untap = pick.kind == Kind::Untap;
                let mut from = pick.candidates(&owner);
                if sacrifice || exile {
                    // The cheapest goes first, a land after the spells; the order of the zone settles a tie.
                    from.sort_by_key(|id| {
                        state.object(*id).map_or((false, 0), |object| {
                            (
                                exile && object.card().types.contains(&CardType::Land),
                                object.card().mana_value(),
                            )
                        })
                    });
                } else {
                    from.sort_by_key(|id| !keywords::sick_for_abilities(state, *id));
                }
                let take = Take {
                    sacrifice,
                    exile,
                    r120_untap,
                    count: u32::try_from(pick.count).unwrap_or(u32::MAX),
                    from,
                };
                Some((take, counted))
            }
        })
        .collect()
}

/// Takes out of `sources` the mana abilities that remove counters the cost being paid needs: with what the cost removes
/// (`reserved`) gone, too few would be left to use them (CR 118.3).
pub(crate) fn keep_counters(
    state: &GameState,
    player: PlayerId,
    sources: &mut Vec<ManaOption>,
    reserved: &[CountersOn],
) {
    if reserved.is_empty() {
        return;
    }
    sources.retain(|option| {
        let id = option.source.object;
        let kept = |counter: &CounterKind| {
            reserved
                .iter()
                .filter(|line| line.on == id && line.counter == *counter)
                .fold(0u32, |sum, line| sum.saturating_add(line.count))
        };
        if !reserved.iter().any(|line| line.on == id) {
            return true;
        }
        let Some(rule) = rule_of(state, player, option) else {
            return true;
        };
        let x = u32::try_from(option.made().len()).unwrap_or(u32::MAX);
        mana_shape(&rule.body).is_none_or(|shape| {
            parts_of(&shape.pays).iter().all(|part| match part.at(x) {
                Part::Counters { counter, count } => {
                    let held = state
                        .object(id)
                        .and_then(GameObject::permanent)
                        .map_or(0, |permanent| permanent.counters_of(&counter));
                    kept(&counter).saturating_add(count) <= held
                }
                _ => true,
            })
        })
    });
}

/// The mana ability `option` stands for.
fn rule_of(state: &GameState, player: PlayerId, option: &ManaOption) -> Option<RuleMana> {
    let id = option.source.object;
    let printed =
        crate::characteristics::borrowed(state, id).map_or(0, |chars| chars.abilities.len());
    // The variants a triggered mana ability's pick makes of an option are numbered past the ability's own sources.
    let base = option.source.ability % mana_bonus::STRIDE;
    rule_mana(state, player, id, printed, true, true)
        .into_iter()
        .find(|mana| {
            mana.options
                .iter()
                .any(|o| o.source.object == id && o.source.ability == base)
        })
}

/// The picks behind `option.takes`, in its order: the parts of its ability's cost that take other permanents or cards, then
/// those the rules in play add.
pub(crate) fn picks_of(state: &GameState, player: PlayerId, option: &ManaOption) -> Vec<Pick> {
    let id = option.source.object;
    let rule = rule_of(state, player, option);
    let shape = rule.as_ref().and_then(|mana| mana_shape(&mana.body));
    let taxed = crate::r110_sacrifice_tax::r111_mana_tax(
        state,
        id,
        shape.as_ref().map(|shape| &shape.mana),
    );
    shape
        .iter()
        .flat_map(|shape| shape.picks.iter().copied())
        .chain(&taxed)
        .filter_map(|item| Part::read(item).ok().flatten())
        .filter_map(|part| match part {
            Part::Pick(pick) => Some(pick),
            Part::X(inner) => match *inner {
                Part::Pick(pick) => Some(pick),
                _ => None,
            },
            _ => None,
        })
        .collect()
}

/// `takes` with the count of each counted one set to `x`, the X of the mana the way adds.
fn counted_to(takes: &[Take], counted: &[bool], x: usize) -> Vec<Take> {
    takes
        .iter()
        .zip(counted)
        .map(|(take, counted)| Take {
            count: if *counted {
                u32::try_from(x).unwrap_or(u32::MAX)
            } else {
                take.count
            },
            ..take.clone()
        })
        .collect()
}

/// The life and the energy the parts of a cost pay.
fn paid_by(parts: &[Part]) -> (u32, u32) {
    parts
        .iter()
        .fold((0, 0), |(life, energy), part| match part {
            Part::Life(amount) => (life + amount, energy),
            Part::Energy(amount) => (life, energy + amount),
            _ => (life, energy),
        })
}

/// The mana of one addition split into the type the option names, how many of it and the rest.
pub(crate) fn split(made: &[ManaType]) -> Option<(ManaType, u32, Vec<ManaType>)> {
    let (&first, _) = made.split_first()?;
    let run = made.iter().take_while(|mana| **mana == first).count();
    Some((
        first,
        u32::try_from(run).unwrap_or(u32::MAX),
        made[run..].to_vec(),
    ))
}

/// Whether `among` names the permanent the cost takes (`Is(Paid)`): "any type that land could produce".
pub(crate) fn r120_names_paid(among: &mtg_cards::refs::Selector) -> bool {
    among
        .0
        .iter()
        .any(|pred| matches!(pred, mtg_cards::refs::Pred::Is(mtg_cards::refs::Ref::Paid)))
}

/// Each way the mana of a cost-taken permanent is made: for each candidate of the first take of one permanent, each
/// type it could produce (CR 106.7), with the take's place.
fn r120_paid_ways(
    state: &GameState,
    takes: &[Take],
    colorless: bool,
) -> Vec<(usize, ObjectId, ManaType)> {
    let Some((at, take)) = takes.iter().enumerate().find(|(_, take)| take.count == 1) else {
        return Vec::new();
    };
    take.from
        .iter()
        .flat_map(|land| {
            crate::mana_kinds::could_produce(state, *land)
                .into_iter()
                .filter(move |mana| colorless || *mana != ManaType::Colorless)
                .collect::<std::collections::BTreeSet<_>>()
                .into_iter()
                .map(move |mana| (at, *land, mana))
        })
        .collect()
}

/// `takes` with the take at the pinned place taking only the pinned permanent.
fn r120_pin(mut takes: Vec<Take>, pinned: Option<(usize, ObjectId)>) -> Vec<Take> {
    if let Some((at, land)) = pinned
        && let Some(take) = takes.get_mut(at)
    {
        take.from = vec![land];
    }
    takes
}

/// The mana abilities among the abilities of `id` that the engine activates at priority (`mana_shape`), for an object
/// with `printed` plain mana abilities. The number of mana is counted now, so Gaea's Cradle offers as many as there are
/// creatures; an ability whose condition does not hold or whose cost cannot be paid is not offered, nor one with {T} in
/// its cost unless the source `may_tap`.
///
/// The source of the `variant`th option of the ability at position `place` among those the reader lists is numbered
/// `printed + place * 6 + variant`: the printed abilities come first and each ability has a slot for every type, so
/// every type is a distinct source of one permanent and a client taps for the type it wants.
// One pass over the shape of each ability: its condition, limit, cost, the mana it adds and what it does besides.
#[allow(clippy::too_many_lines)]
fn rule_mana(
    state: &GameState,
    player: PlayerId,
    id: ObjectId,
    printed: usize,
    here: bool,
    may_tap: bool,
) -> Vec<RuleMana> {
    let Some(object) = state.object(id) else {
        return Vec::new();
    };
    let scope = Scope::announcing(state, player, object.reference());
    let mut found = Vec::new();
    'abilities: for (place, (address, rules)) in abilities_of(state, id).into_iter().enumerate() {
        let Some(shape) = mana_shape(&rules) else {
            continue;
        };
        if shape.tap && !may_tap {
            continue;
        }
        // A payment uses only the abilities that work where the card is; a view previews a hand card's ways too.
        if here && shape.from != crate::resolve::zone_kind(object.zone()) {
            continue;
        }
        // The mana is counted after what the ability does first (a counter put on the source).
        let ahead = c8_time_ahead(state, player, object, shape.before);
        let ahead_scope = ahead
            .as_ref()
            .map(|after| Scope::announcing(after, player, object.reference()));
        let counting = ahead_scope.as_ref().unwrap_or(&scope);
        if let Some(condition) = shape.condition
            && !scope.holds(condition).unwrap_or(false)
        {
            continue;
        }
        if let Some(limit) = shape.limit
            && state.limit_spent(limit, object.reference(), address.source, address.ability)
        {
            continue;
        }
        let pays = parts_of(&shape.pays);
        let owner = Payer {
            state,
            player,
            source: id,
            barred: &[],
            granter: None,
            pays: crate::r4707_pay_costs::PaysFor::ManaAbility,
        };
        if pays.iter().any(|part| part.payable(&owner, &[]).is_none()) {
            continue;
        }
        // A ban on sacrificing for costs reads the source a mana ability sacrifices (Treasure under Yasharn).
        if shape.sacrifice
            && crate::r4707_pay_costs::r4707_sacrifice_barred(
                state,
                player,
                id,
                crate::r4707_pay_costs::PaysFor::ManaAbility,
            )
        {
            continue;
        }
        // What the cost takes: the source is not offered to itself when the cost taps or loses it.
        let barred = if shape.tap || shape.sacrifice || shape.exile {
            vec![id]
        } else {
            Vec::new()
        };
        // The sacrifices the rules in play add to the cost come after the printed parts (`r110_sacrifice_tax`).
        let taxed = crate::r110_sacrifice_tax::r111_mana_tax(state, id, Some(&shape.mana));
        let picks: Vec<&mtg_cards::cost::CostItem> =
            shape.picks.iter().copied().chain(&taxed).collect();
        let (takes, counted_takes): (Vec<Take>, Vec<bool>) =
            takes_of(state, player, id, &barred, &picks)
                .into_iter()
                .unzip();
        if takes
            .iter()
            .any(|take| take.from.len() < take.count as usize)
        {
            continue;
        }
        let (life, energy) = paid_by(&pays);
        // A cost that removes X counters pays any number up to what the source holds; each is a way of its own.
        let x_most = pays
            .iter()
            .filter_map(|part| part.most(&owner))
            .chain(
                takes
                    .iter()
                    .zip(&counted_takes)
                    .filter(|(_, counted)| **counted)
                    .map(|(take, _)| u32::try_from(take.from.len()).unwrap_or(u32::MAX)),
            )
            .min();
        // "Add {C} for each storage counter removed this way": the mana is added once for each X the cost can pay.
        let x_times = *shape.times == mtg_cards::value::Amount::X;
        let times = if x_times {
            1
        } else {
            counting
                .amount(shape.times)
                .ok()
                .and_then(|times| u32::try_from(times).ok())
                .unwrap_or(0)
        };
        // "Add {G}. If you control four or more creatures, add {G}{G} instead.": the branch that holds now.
        let mut produces = shape.produces;
        while let ManaProduced::Instead {
            base,
            when,
            instead,
        } = produces
        {
            let branch = if scope.holds(when).unwrap_or(false) {
                instead
            } else {
                base
            };
            let Some(next) = ManaProduced::of(branch) else {
                continue 'abilities;
            };
            produces = next;
        }
        // The permanent a way's mana is read from, when the cost takes it ("any type that land could produce"): the take
        // at that place takes only it.
        let mut pinned: Vec<Option<(usize, ObjectId)>> = Vec::new();
        // Each way to add the mana, as the types one addition makes.
        let additions: Vec<Vec<ManaType>> = match produces {
            // "X plus one" adds its one even for X = 0.
            ManaProduced::Fixed { mana, count } if x_times => x_most.map_or(Vec::new(), |most| {
                let extra = shape.extra as usize;
                (usize::from(extra == 0)..=usize::try_from(most).unwrap_or(0).min(VARIANTS))
                    .map(|x| vec![mana; (x + extra) * count as usize])
                    .collect()
            }),
            ManaProduced::Fixed { mana, count } => vec![vec![mana; count as usize]],
            ManaProduced::Mixed(list) => vec![list.to_vec()],
            ManaProduced::AnyColor(count) => {
                // "Remove X +1/+1 counters from this creature: Add X mana of any one color.": every X the cost can
                // pay now, fewest mana first, in each color.
                let counts: Vec<usize> = match x_most {
                    Some(most) => (1..=usize::try_from(most).unwrap_or(0).min(VARIANTS)).collect(),
                    None => vec![
                        counting
                            .amount(count)
                            .ok()
                            .and_then(|count| usize::try_from(count).ok())
                            .unwrap_or(0),
                    ],
                };
                counts
                    .into_iter()
                    .flat_map(|count| COLORS.iter().map(move |c| vec![*c; count]))
                    .collect()
            }
            // No color was chosen without a draft: no way to add mana.
            ManaProduced::Instead { .. } | ManaProduced::DraftedColors => Vec::new(),
            ManaProduced::Circled => crate::circled::circled(state, id)
                .into_iter()
                .map(|color| vec![crate::mana_kinds::mana_of(color)])
                .collect(),
            ManaProduced::OneOf(types) => types.iter().map(|t| vec![*t]).collect(),
            ManaProduced::AnyCombination { count, among } => {
                let counts: Vec<u32> = match x_most {
                    // Every X the cost can pay now, none for X = 0.
                    Some(most) => {
                        (1..=most.min(u32::try_from(VARIANTS).unwrap_or(u32::MAX))).collect()
                    }
                    None => vec![
                        counting
                            .amount(count)
                            .ok()
                            .and_then(|count| u32::try_from(count).ok())
                            .unwrap_or(0),
                    ],
                };
                combinations_of(among, counts, VARIANTS)
            }
            ManaProduced::OneOfLists(lists) => lists.to_vec(),
            ManaProduced::ChosenColor(count) => {
                match object.permanent().and_then(PermanentState::chosen) {
                    Some(Chosen::Color(color)) => vec![vec![mana_of(*color); count as usize]],
                    _ => Vec::new(),
                }
            }
            ManaProduced::OrChosenColor(printed) => {
                let mut types = vec![printed];
                if let Some(Chosen::Color(color)) =
                    object.permanent().and_then(PermanentState::chosen)
                    && mana_of(*color) != printed
                {
                    types.push(mana_of(*color));
                }
                types.into_iter().map(|t| vec![t]).collect()
            }
            // "Add one mana of any color among legendary permanents you control": one way for each colour.
            ManaProduced::AnyColorAmong(among) => colors_among(counting, among)
                .into_iter()
                .map(|mana| vec![mana])
                .collect(),
            // "For each color among permanents you control, add one mana of that color": one way, all the colours.
            ManaProduced::EachColorAmong(among) => {
                let colors = colors_among(counting, among);
                if colors.is_empty() {
                    Vec::new()
                } else {
                    vec![colors]
                }
            }
            ManaProduced::Devotion => devotion_lists(counting),
            ManaProduced::CommanderIdentity(count) => identity_types(state, player)
                .into_iter()
                .map(|t| vec![t; count as usize])
                .collect(),
            ManaProduced::ProducedBy {
                among,
                count,
                colorless,
            } if r120_names_paid(among) => {
                let ways = r120_paid_ways(state, &takes, colorless);
                pinned = ways
                    .iter()
                    .map(|(at, land, _)| Some((*at, *land)))
                    .collect();
                ways.into_iter()
                    .map(|(_, _, mana)| vec![mana; count as usize])
                    .collect()
            }
            ManaProduced::ProducedBy {
                among,
                count,
                colorless,
            } => producible_types(state, player, (id, Some(place)), among, colorless)
                .into_iter()
                .map(|t| vec![t; count as usize])
                .collect(),
        };
        let (tap, sacrifice, extra) = (
            shape.tap,
            shape.sacrifice,
            !shape.then.is_empty()
                || !shape.before.is_empty()
                || !pays.is_empty()
                || shape.limit.is_some()
                || !takes.is_empty(),
        );
        let only_hurts = crate::ce8_dealt::only_hurt(shape.then)
            && shape.before.is_empty()
            && pays.is_empty()
            && shape.limit.is_none()
            && takes.is_empty();
        // "of the chosen type" is the type the source chose; without one the mana could pay for nothing.
        let chosen = match object.permanent().and_then(PermanentState::chosen) {
            Some(Chosen::CreatureType(subtype)) => Some(subtype),
            _ => None,
        };
        let chosen_color = match object.permanent().and_then(PermanentState::chosen) {
            Some(Chosen::Color(color)) => Some(*color),
            _ => None,
        };
        let Some(only) = mtg_cards::spend::resolve_uses(shape.only, chosen)
            .and_then(|only| mtg_cards::spend::resolve_color(&only, chosen_color))
            .and_then(|only| crate::spend::r114_fix_exiled(state, Some(id), only))
        else {
            continue;
        };
        // The mana may be spent on anything; a rider remembers the permanent that makes the mana.
        let mut only = only;
        only.extend(
            shape
                .when_spent
                .and_then(|rider| rider.entry(chosen, Some(id))),
        );
        only.extend(crate::spend::snow_rider(state, id));
        let once = shape.limit.is_some();
        let cost = crate::activation_kind::mana_modified(state, id, shape.mana.clone());
        // "You may spend mana as though it were mana of any color" is for the cost of a mana ability too (CR 609.4b).
        let cost = crate::priority::rul5_spent_as(
            state,
            player,
            crate::rules::ep24_spend_as(state, player, None, Some(address)),
            cost,
        );
        // Every use takes others or pays from what is left, so what limits the uses is what the cost takes and pays.
        let lasts = pays
            .iter()
            .map(|part| part.uses(&owner))
            .collect::<Option<Vec<u32>>>()
            .filter(|uses| uses.len() == shape.pays.len())
            .map(|uses| uses.into_iter().min());
        let repeat = !tap
            && !sacrifice
            && !shape.exile
            && !once
            && lasts.is_some_and(|most| most.is_some() || !takes.is_empty())
            && cost.symbols().is_empty()
            && shape.condition.is_none()
            && shape.times.is_one();
        let mut options = Vec::with_capacity(additions.len().min(VARIANTS));
        options.extend(additions.into_iter().take(VARIANTS).enumerate().filter_map(
            |(variant, addition)| {
                let made: Vec<ManaType> = if times == 1 {
                    addition
                } else {
                    (0..times).flat_map(|_| addition.clone()).collect()
                };
                let ce8_dealt = crate::ce8_dealt::taken_from(
                    &of_that_color(shape.then, &made),
                    &[mtg_cards::refs::Ref::You],
                );
                let (produces, count, also) = split(&made)?;
                Some(ManaOption {
                    source: ManaSource {
                        object: id,
                        ability: printed + place * VARIANTS + variant,
                    },
                    produces,
                    count,
                    sacrifice,
                    exile: shape.exile,
                    extra,
                    tapless: !tap,
                    only: only.clone(),
                    also,
                    r120_restricted: Vec::new(),
                    r120_folded: false,
                    cl20_from: Vec::new(),
                    life,
                    energy,
                    energy_held: if energy > 0 {
                        energy::held(state, player)
                    } else {
                        0
                    },
                    cost: cost.clone(),
                    takes: r120_pin(
                        counted_to(&takes, &counted_takes, made.len()),
                        pinned.get(variant).copied().flatten(),
                    ),
                    repeat,
                    lasts: lasts.flatten().unwrap_or(u32::MAX),
                    priority_only: shape.priority_only,
                    nonland: false,
                    other_use: false,
                    ce8_dealt,
                    only_hurts,
                })
            },
        ));
        found.push(RuleMana {
            body: rules,
            tap,
            address,
            once,
            options,
        });
    }
    found
}

/// The mana abilities in the rules of `id` for a view, in any zone (a hand card previews its ways), by address, each with an option for every
/// way to use it as the payment offers it: the mana counted now, the chosen colour, the mana it costs.
pub fn mana_ways(state: &GameState, id: ObjectId) -> Vec<(AbilityRef, Vec<ManaOption>)> {
    let (Some(object), Some(chars)) = (
        state.object(id),
        crate::characteristics::borrowed(state, id),
    ) else {
        return Vec::new();
    };
    let player = controller_of_object(state, object);
    if mana_forbidden(state, player, id, false) {
        return Vec::new();
    }
    rule_mana(state, player, id, chars.abilities.len(), false, true)
        .into_iter()
        .map(|mana| (mana.address, mana.options))
        .collect()
}

/// Whether a rule keeps `player` from using the mana abilities of `id` (CR 605), those with {T} in their costs when `taps`.
fn mana_forbidden(state: &GameState, player: PlayerId, id: ObjectId, taps: bool) -> bool {
    crate::prohibit::forbidden(
        state,
        crate::prohibit::Doing::Activate {
            player,
            source: id,
            kind: Some(mtg_cards::ability::ActivationKind::Mana),
            taps,
        },
    )
}

/// The mana abilities `player` can activate now: the printed ones of an untapped permanent they control and the
/// ones in its rules whose cost can be paid. A creature that came under their control this turn cannot tap (CR 302.6).
pub(crate) fn options(state: &GameState, player: PlayerId) -> Vec<ManaOption> {
    crate::faces::remembered(state, crate::faces::mana_table, player, || {
        options_now(state, player)
    })
}

/// [`options`], worked out afresh.
fn options_now(state: &GameState, player: PlayerId) -> Vec<ManaOption> {
    let mut found = own_options(state, player);
    found.extend(hand_options(state, player));
    found.extend(r6051_emblem_options(state, player));
    if state.only_land_mana(player) {
        found.retain(|option| own_land(state, player, option.source.object));
    }
    // The replacement comes first: the mana a triggered mana ability adds is not mana the permanent produced (CR 605.1b).
    let found = crate::mana_replace::fold(state, player, found);
    mana_bonus::fold(state, player, found)
}

/// Whether `id` is a land `player` controls.
fn own_land(state: &GameState, player: PlayerId, id: ObjectId) -> bool {
    state.object(id).is_some_and(|object| {
        object.zone() == Zone::Battlefield
            && controller_of_object(state, object) == player
            && characteristics(state, id).is_some_and(|chars| chars.types.contains(CardType::Land))
    })
}

/// The mana abilities of the permanents `player` can activate now, each with the mana it makes of its own: what other
/// permanents add or replace comes after. What sources alike make (a hoard of Treasures) is worked out once.
pub(crate) fn own_options(state: &GameState, player: PlayerId) -> Vec<ManaOption> {
    let mut found: Vec<ManaOption> = Vec::new();
    let mut seen: Vec<alike::Source> = Vec::new();
    for &id in state.acting_permanents() {
        let Some((object, borrowed)) = usable(state, player, id) else {
            continue;
        };
        let Some(source) = Tappable::new(state, player, object, borrowed) else {
            continue;
        };
        let first = found.len();
        if let Some(options) = alike::known(state, player, &mut seen, &source) {
            found.extend_from_within(options);
            for option in &mut found[first..] {
                option.source.object = id;
            }
            debug_assert!(
                source.alone(state, player) == found[first..],
                "{id:?} does not make the mana of a source like it"
            );
            continue;
        }
        if source.options(state, player, &mut found) {
            seen.push(alike::Source::new(&source, first..found.len()));
        }
    }
    found
}

/// The permanent `id`, when nothing keeps `player` from its mana abilities but that it may have to be a land, with what
/// the mana of one another player controls may be spent on. Most permanents of a table end here.
fn usable(
    state: &GameState,
    player: PlayerId,
    id: ObjectId,
) -> Option<(&GameObject, Option<Vec<SpendOn>>)> {
    let object = state.object(id)?;
    object.permanent()?;
    // "You may tap lands you don't control for mana" (CR 605.1a): only a land, and only its abilities with {T}.
    let borrowed = if controller_of_object(state, object) == player {
        None
    } else {
        Some(crate::rules::r605_tap_others(state, player)?)
    };
    (!mana_forbidden(state, player, id, false)).then_some((object, borrowed))
}

/// A permanent whose mana abilities a player may use.
struct Tappable<'a> {
    object: &'a GameObject,
    chars: Cow<'a, Characteristics>,
    /// What the mana may be spent on, for a land another player controls; none for a permanent of the player's own.
    borrowed: Option<Vec<SpendOn>>,
    /// Whether it can use the abilities with {T} in their costs.
    can_tap: bool,
}

impl<'a> Tappable<'a> {
    /// The permanent `id`, when `player` may use its mana abilities.
    fn of(state: &'a GameState, player: PlayerId, id: ObjectId) -> Option<Self> {
        let (object, borrowed) = usable(state, player, id)?;
        Tappable::new(state, player, object, borrowed)
    }

    /// The permanent `object`, which is [`usable`] as `borrowed` says; none when it had to be a land and is not.
    fn new(
        state: &'a GameState,
        player: PlayerId,
        object: &'a GameObject,
        borrowed: Option<Vec<SpendOn>>,
    ) -> Option<Self> {
        let id = object.id();
        let chars = crate::characteristics::borrowed(state, id)?;
        if borrowed.is_some() && !chars.types.contains(CardType::Land) {
            return None;
        }
        let sick = chars.is_creature() && keywords::sick_for_abilities(state, id);
        let tapped = object.permanent().is_none_or(PermanentState::tapped);
        let can_tap = !tapped && !sick && !mana_forbidden(state, player, id, true);
        Some(Tappable {
            object,
            chars,
            borrowed,
            can_tap,
        })
    }

    /// The ways to use its mana abilities now, with no other source asked.
    fn alone(&self, state: &GameState, player: PlayerId) -> Vec<ManaOption> {
        let mut found = Vec::new();
        self.options(state, player, &mut found);
        found
    }

    /// Adds the ways to use its mana abilities now to `found`; whether one came of its rules, which cost the most to read.
    fn options(&self, state: &GameState, player: PlayerId, found: &mut Vec<ManaOption>) -> bool {
        let (id, chars, can_tap) = (self.object.id(), &self.chars, self.can_tap);
        let first = found.len();
        // Only a permanent with a mana ability reads the tax; a walk of the battlefield for every permanent is quadratic.
        if can_tap && !chars.abilities.is_empty() {
            let tax =
                crate::activation_kind::mana_modified(state, id, mtg_core::mana::ManaCost::ZERO);
            let life = crate::activation_kind::r5514_mana_life(state, id);
            // A printed mana ability's cost holds no mana symbol; a tax that counts none takes nothing.
            let taxed = crate::r110_sacrifice_tax::r111_mana_tax(state, id, None);
            for (ability, def) in chars.abilities.iter().enumerate() {
                let AbilityDef::Mana(mana) = def;
                let mut option = ManaOption::new(
                    ManaSource {
                        object: id,
                        ability,
                    },
                    mana.produces,
                );
                option.only.extend(crate::spend::snow_rider(state, id));
                if !taxed.is_empty() {
                    option.takes =
                        takes_of(state, player, id, &[id], &taxed.iter().collect::<Vec<_>>())
                            .into_iter()
                            .map(|(take, _)| take)
                            .collect();
                    if option
                        .takes
                        .iter()
                        .any(|take| take.from.len() < take.count as usize)
                    {
                        continue;
                    }
                }
                option.cost = tax.clone();
                option.life = option.life.saturating_add(life);
                found.push(option);
            }
        }
        let printed = found.len();
        for mana in rule_mana(state, player, id, chars.abilities.len(), true, can_tap) {
            if (!mana.tap && self.borrowed.is_none()) || (mana.tap && can_tap) {
                found.extend(mana.options);
            }
        }
        for option in &mut found[first..] {
            option.only.extend(self.borrowed.iter().flatten().cloned());
        }
        // An automatic payment taps lands before an artifact or a creature that is no land.
        if !chars.types.contains(CardType::Land) {
            for option in &mut found[first..] {
                option.nonland = true;
            }
        }
        if self.borrowed.is_none()
            && found.len() > first
            && (chars.is_creature() || has_other_use(state, self.object))
        {
            for option in &mut found[first..] {
                option.other_use = true;
            }
        }
        found.len() > printed
    }
}

/// Whether `object` has an activated ability beside its mana abilities that a tap for mana takes away: one with {T} in its
/// cost, or one that keeps its source (a land that becomes a creature). An ability that only sacrifices the source works
/// from a tapped one too.
fn has_other_use(state: &GameState, object: &GameObject) -> bool {
    let mut has = false;
    each_ability_of(state, object, |_, rules| {
        has |= matches!(&**rules, Ability::Activated { cost, from, .. }
            if from.is_battlefield()
                && !rules.is_mana_ability()
                && (cost.0.contains(&CostItem::Tap) || !cost.0.contains(&CostItem::SacrificeSelf)));
    });
    has
}

/// The mana abilities of the cards in `player`'s hand that exile themselves for mana (a Spirit Guide): sources of a
/// payment and of priority like a permanent's, which no tap, untap or summoning sickness limits.
fn hand_options(state: &GameState, player: PlayerId) -> Vec<ManaOption> {
    let mut found = Vec::new();
    for &id in state.zone(Zone::Hand(player)) {
        // Most cards have no ability that works from the hand; only those are read.
        let works = state
            .object(id)
            .is_some_and(|object| crate::ability_reader::definition_works_elsewhere(object.card()));
        if !works || mana_forbidden(state, player, id, false) {
            continue;
        }
        let printed =
            crate::characteristics::borrowed(state, id).map_or(0, |chars| chars.abilities.len());
        for mana in rule_mana(state, player, id, printed, true, true) {
            found.extend(mana.options);
        }
    }
    found
}

/// The mana abilities of the emblems in `player`'s command zone ("any time you could activate a mana ability, you may
/// pay 1 life. If you do, add {C}."): sources of a payment and of priority, which no tap limits.
pub(crate) fn r6051_emblem_options(state: &GameState, player: PlayerId) -> Vec<ManaOption> {
    let mut found = Vec::new();
    for &id in state.zone(Zone::Command(player)) {
        let emblem = state
            .object(id)
            .is_some_and(|object| object.kind() == crate::object::ObjectKind::Emblem);
        if !emblem || mana_forbidden(state, player, id, false) {
            continue;
        }
        for mana in rule_mana(state, player, id, 0, true, true) {
            found.extend(mana.options);
        }
    }
    found
}

/// The state after the effects a mana ability runs before its mana (CR 605.3b: in the order written), or `None` when
/// it runs none or they cannot run now.
fn c8_time_ahead(
    state: &GameState,
    player: PlayerId,
    object: &crate::object::GameObject,
    before: &[mtg_cards::effect::Effect],
) -> Option<GameState> {
    if before.is_empty() {
        return None;
    }
    let mut after = state.clone();
    for event in run_inline(state, player, object, before, None).ok()? {
        crate::fold::apply_event(&mut after, &event).ok()?;
    }
    Some(after)
}

/// The state after `events`, or `None` when one of them cannot be applied.
fn r6e_after(state: &GameState, events: &[Event]) -> Option<GameState> {
    let mut after = state.clone();
    for event in events {
        crate::fold::apply_event(&mut after, event).ok()?;
    }
    Some(after)
}

/// The events of `player` activating the mana ability `option` stands for: the activation logged for the abilities that
/// trigger on it (CR 605.3b), after [`activation`].
pub(crate) fn logged_activation(
    state: &GameState,
    player: PlayerId,
    option: &ManaOption,
    taken: &[Vec<ObjectId>],
) -> Result<Vec<Event>, EngineError> {
    let source = state
        .object(option.source.object)
        .ok_or_else(|| EngineError::InvalidEvent("a mana ability of nothing".into()))?
        .reference();
    let mut events = activation(state, player, option, taken)?;
    let tapped = events
        .iter()
        .any(|event| matches!(event, Event::PermanentTapped { object } if *object == source.id));
    let made = events
        .iter()
        .filter(|event| matches!(event, Event::ManaAdded { source: Some(from), .. } if *from == source.id))
        .count();
    if tapped {
        events.extend(mana_bonus::mp3_more(state, player, source, &option.made())?);
    }
    events.push(Event::ManaAbilityActivated {
        player,
        source,
        tapped,
        r113_spent_from: Vec::new(),
        r114_made: u32::try_from(made).unwrap_or(u32::MAX),
    });
    Ok(events)
}

/// The events of `player` using the mana ability `option` stands for: the payment of its cost (life, energy, counters,
/// the tap and the sacrifice), the mana added to their pool, and what it does besides (a painland's damage), all at once (CR 605.3b).
#[allow(clippy::too_many_lines)] // one step for every part of the cost
pub(crate) fn activation(
    state: &GameState,
    player: PlayerId,
    option: &ManaOption,
    taken: &[Vec<ObjectId>],
) -> Result<Vec<Event>, EngineError> {
    let id = option.source.object;
    let object = state
        .object(id)
        .ok_or_else(|| EngineError::InvalidEvent("a mana ability of nothing".into()))?;
    let base = option.source.ability % mana_bonus::STRIDE;
    let rule = rule_of(state, player, option);
    let shape = rule.as_ref().and_then(|mana| mana_shape(&mana.body));
    // The X a cost counts is the mana the way adds, without what a triggered mana ability adds to it.
    let x = rule
        .iter()
        .flat_map(|mana| &mana.options)
        .find(|o| o.source.object == id && o.source.ability == base)
        .map_or(0, |o| u32::try_from(o.made().len()).unwrap_or(0))
        .saturating_sub(shape.as_ref().map_or(0, |shape| shape.extra));
    let mut events = Vec::new();
    let untapped = shape.as_ref().is_some_and(|shape| !shape.tap);
    if let Some(rule) = rule.as_ref().filter(|rule| rule.once || untapped) {
        // A use is logged for the limit, and an activation without {T} for the abilities that wait for one; no ability
        // goes on the stack.
        events.push(Event::AbilityActivated {
            player,
            source: object.reference(),
            ability: rule.address.ability,
            origin: rule.address.source,
        });
    }
    if let Some(shape) = &shape {
        for part in parts_of(&shape.pays) {
            events.extend(part.at(x).events(state, player, id, &[]));
        }
        let picks = shape
            .picks
            .iter()
            .filter_map(|item| Part::read(item).ok().flatten());
        for (part, objects) in picks.zip(taken) {
            events.extend(part.at(x).events(state, player, id, objects));
        }
    }
    // The sacrifices the rules in play add are taken after the printed parts (`rule_mana`, `options`).
    let mana = shape.as_ref().map(|shape| &shape.mana);
    let printed_picks = shape.as_ref().map_or(0, |shape| {
        takes_of(state, player, id, &[], &shape.picks).len()
    });
    let taxed = crate::r110_sacrifice_tax::r111_mana_tax(state, id, mana);
    let parts = taxed
        .iter()
        .filter_map(|item| Part::read(item).ok().flatten());
    for (part, objects) in parts.zip(taken.iter().skip(printed_picks)) {
        events.extend(part.events(state, player, id, objects));
    }
    // The life cost modifiers add to every mana ability of the source ("cost an additional 1 life to activate").
    let added = crate::activation_kind::r5514_mana_life(state, id);
    if added > 0 {
        events.push(Event::LifePaid {
            player,
            amount: added,
            beyond: 0,
        });
    }
    if shape.as_ref().is_none_or(|shape| shape.tap) {
        events.push(Event::PermanentTapped { object: id });
    }
    if shape.as_ref().is_some_and(|shape| shape.sacrifice) {
        events.push(Event::ZoneChanged {
            object: id,
            from: Zone::Battlefield,
            to: Zone::Graveyard(object.owner()),
            cause: ZoneCause::Sacrificed,
        });
    }
    if shape.as_ref().is_some_and(|shape| shape.exile) {
        events.push(Event::ZoneChanged {
            object: id,
            from: object.zone(),
            to: Zone::Exile,
            cause: ZoneCause::Exiled,
        });
    }
    let own = rule.as_ref().map(|rule| {
        (
            object.reference(),
            rule.address.source,
            rule.address.ability,
        )
    });
    if let Some(shape) = &shape {
        events.extend(run_inline(state, player, object, shape.before, own)?);
    }
    events.extend(r120_added(player, id, option));
    if let Some(shape) = shape {
        // What it does besides reads the state after the cost is paid (CR 602.2): a depletion land is sacrificed once
        // its last counter is removed. The sacrificed source is read where it was, as before.
        let paid = (!shape.sacrifice && !shape.exile && !shape.then.is_empty())
            .then(|| r6e_after(state, &events))
            .flatten();
        let now = paid.as_ref().unwrap_or(state);
        let object = now.object(id).unwrap_or(object);
        let then = of_that_color(shape.then, &option.r120_own_made());
        events.extend(run_inline(now, player, object, &then, own)?);
    }
    Ok(events)
}

/// The effects after the mana with the color of the mana `made` written in for the name `mana`
/// (`Modification::SetColorsChosen`); colorless mana makes the object colorless.
fn of_that_color<'a>(then: &'a [Effect], made: &[ManaType]) -> Cow<'a, [Effect]> {
    let named = |wanted: &Modification| matches!(wanted, Modification::SetColorsChosen(name) if name == "mana");
    let says = |effect: &Effect| matches!(effect, Effect::Continuous { mods, .. } if mods.iter().any(named));
    if !then.iter().any(says) {
        return Cow::Borrowed(then);
    }
    let colors: BTreeSet<Color> = made.iter().filter_map(|mana| mana.color()).collect();
    let mut then = then.to_vec();
    for effect in &mut then {
        if let Effect::Continuous { mods, .. } = effect {
            for wanted in mods.iter_mut().filter(|wanted| named(wanted)) {
                *wanted = Modification::SetColors(colors.iter().copied().collect());
            }
        }
    }
    Cow::Owned(then)
}

/// The mana `option` adds for `player` from `id`: its own under its restriction, then each restricted extra a triggered
/// mana ability adds to the tap under its own. A payment's copy holds the extra in `also` too (`mana::usable`); it is
/// added once.
fn r120_added(player: PlayerId, id: ObjectId, option: &ManaOption) -> Vec<Event> {
    let added_by =
        |id: ObjectId, mana: ManaType, only: &[mtg_cards::spend::SpendOn]| Event::ManaAdded {
            player,
            mana,
            source: Some(id),
            only: only.to_vec(),
            lasts: mtg_cards::spend::ManaLasts::Step,
        };
    let added = |mana, only: &[mtg_cards::spend::SpendOn]| added_by(id, mana, only);
    let mut own = option.r120_own_made();
    let mut bonus = Vec::new();
    for (from, mana) in option.cl20_from.iter().rev() {
        if let Some(at) = own.iter().rposition(|held| held == mana) {
            own.remove(at);
            bonus.push(added_by(*from, *mana, &option.only));
        }
    }
    let mut events: Vec<Event> = own
        .into_iter()
        .map(|mana| added(mana, &option.only))
        .collect();
    events.extend(bonus.into_iter().rev());
    for part in &option.r120_restricted {
        events.extend(part.mana.iter().map(|mana| added(*mana, &part.only)));
    }
    events
}

/// Gives each continuous effect and delayed trigger that one payment's events create an id and a timestamp of its own, in
/// order: every mana ability of the payment is worked out from the same state, so two sources that each set up an effect
/// ("this land doesn't untap during your next untap step") would otherwise name the same one.
pub(crate) fn r5g_distinct(state: &GameState, events: &mut [Event]) {
    let (mut effect, mut stamp, mut delayed) =
        (state.next_effect, state.next_timestamp, state.next_delayed);
    for event in events {
        match event {
            Event::EffectCreated { effect: made } => {
                made.id = mtg_core::ids::EffectId(effect);
                made.timestamp = stamp;
                effect += 1;
                stamp += 1;
            }
            Event::DelayedTriggerCreated(created) => {
                created.id = crate::triggers::DelayedId(delayed);
                delayed += 1;
            }
            _ => {}
        }
    }
}

#[cfg(test)]
mod c8_time_counted;
#[cfg(test)]
mod combos;
#[cfg(test)]
mod counted;
#[cfg(test)]
mod life_price;
#[cfg(test)]
mod r6e;
#[cfg(test)]
mod replaced;
#[cfg(test)]
mod walks;

#[cfg(test)]
mod tests {
    //! Goal: a mana ability in the rules of a permanent is offered as one source for each type of mana it can add, only while its cost can be paid, with the number of mana counted now; using it taps, sacrifices, adds that many mana and runs what else it does (a painland's damage) in one batch without the stack, an ability that draws as well is none (CR 605.1a), and the plain tap-for-mana of a land is unchanged.
    use std::sync::Arc;

    use mtg_cards::CardDefinition;
    use mtg_core::card::CardType;
    use mtg_core::color::Color;
    use mtg_core::mana::ManaCost;
    use rstest::rstest;

    use super::*;
    use crate::answers::Outcome;
    use crate::combat::DamageTarget;
    use crate::decision::PriorityAction;
    use crate::fixtures::{creature, state};
    use crate::fold::apply_event;
    use crate::priority::{answer, priority_options};

    const ME: PlayerId = PlayerId(0);

    fn ability(json: &str) -> Ability {
        serde_json::from_str(json).unwrap()
    }

    const TREASURE: &str = r#"{"Activated":{"cost":["Tap","SacrificeSelf"],"effects":[{"AddMana":{"mana":{"AnyColor":1}}}]}}"#;
    const PETAL: &str = r#"{"Activated":{"cost":["SacrificeSelf"],"effects":[{"AddMana":{"mana":{"Fixed":["Red"]}}}]}}"#;
    const BATTERY: &str = r#"{"Activated":{"cost":["Tap"],"effects":[{"AddMana":{"mana":{"Fixed":["Colorless"]}}}]}}"#;
    const SOL_RING: &str = r#"{"Activated":{"cost":["Tap"],"effects":[{"AddMana":{"mana":{"Fixed":["Colorless","Colorless"]}}}]}}"#;
    const CRADLE: &str = r#"{"Activated":{"cost":["Tap"],"effects":[{"AddMana":{"mana":{"Fixed":["Green"]},"times":{"Count":[{"Type":"Creature"},{"ControlledBy":"You"}]}}}]}}"#;
    const PAINLAND: &str = r#"{"Activated":{"cost":["Tap"],"effects":[{"AddMana":{"mana":{"OneOf":["White","Blue"]}}},{"DealDamage":{"to":"You","amount":1}}]}}"#;
    const EGG: &str = r#"{"Activated":{"cost":["SacrificeSelf"],"effects":[{"AddMana":{"mana":{"AnyColor":1}}},{"Draw":{}}]}}"#;

    fn artifact(name: &str, json: &str) -> Arc<CardDefinition> {
        Arc::new(
            CardDefinition::new(name)
                .with_type(CardType::Artifact)
                .with_rules(ability(json)),
        )
    }

    fn spark() -> Arc<CardDefinition> {
        Arc::new(
            CardDefinition::new("Spark")
                .with_type(CardType::Instant)
                .with_mana_cost(ManaCost::parse("{R}").unwrap()),
        )
    }

    fn game(permanent: Arc<CardDefinition>) -> GameState {
        state(vec![vec![spark()], vec![]], vec![vec![permanent], vec![]])
    }

    fn produced(options: &[ManaOption]) -> Vec<(ManaType, u32)> {
        options.iter().map(|o| (o.produces, o.count)).collect()
    }

    #[test]
    fn a_treasure_is_one_source_for_each_color() {
        let game = game(artifact("Treasure", TREASURE));
        let found = options(&game, ME);
        assert_eq!(
            produced(&found),
            COLORS.iter().map(|c| (*c, 1)).collect::<Vec<_>>()
        );
        assert!(found.iter().all(|o| o.sacrifice));
        let id = game.zone(Zone::Battlefield)[0];
        assert!(found.iter().all(|o| o.source.object == id));
        let mut keys: Vec<usize> = found.iter().map(|o| o.source.ability).collect();
        keys.dedup();
        assert_eq!(keys.len(), 5, "every colour has its own source");
        assert!(
            options(&game, PlayerId(1)).is_empty(),
            "only its controller's"
        );
    }

    #[rstest]
    #[case::treasure_that_is_tapped(TREASURE, true, 0)]
    #[case::treasure_that_is_ready(TREASURE, false, 5)]
    #[case::a_tap_without_a_sacrifice_that_is_tapped(BATTERY, true, 0)]
    #[case::a_sacrifice_needs_no_untapped_source(PETAL, true, 1)]
    #[case::two_mana_from_a_tap(SOL_RING, false, 1)]
    #[case::a_choice_of_two(PAINLAND, false, 2)]
    #[case::a_choice_of_two_when_tapped(PAINLAND, true, 0)]
    fn the_cost_of_the_ability_decides_whether_it_is_offered(
        #[case] json: &str,
        #[case] tapped: bool,
        #[case] offered: usize,
    ) {
        let mut game = game(artifact("Gem", json));
        let id = game.zone(Zone::Battlefield)[0];
        if tapped {
            apply_event(&mut game, &Event::PermanentTapped { object: id }).unwrap();
        }
        assert_eq!(options(&game, ME).len(), offered);
    }

    #[rstest]
    #[case::a_tap_cost_waits_for_the_next_turn(TREASURE, 0)]
    #[case::a_sacrifice_alone_does_not(PETAL, 1)]
    fn a_creature_that_just_entered_is_held_back_by_summoning_sickness_only_for_a_tap_cost(
        #[case] json: &str,
        #[case] offered: usize,
    ) {
        let mut game = game(spark());
        let gem = Arc::new(
            CardDefinition::new("Gem Elf")
                .with_type(CardType::Creature)
                .with_power_toughness(1, 1)
                .with_rules(ability(json)),
        );
        let entered = crate::tokens::TokenCreated {
            object: game.next_object(),
            copy_of: None,
            back_up: false,
            controller: ME,
            name: "Gem Elf".into(),
            tapped: false,
            attacking: None,
            blocking: None,
            definition: gem,
        };
        apply_event(&mut game, &Event::TokenCreated(entered)).unwrap();
        assert_eq!(options(&game, ME).len(), offered);
    }

    fn activate(game: &GameState, colour: usize) -> Vec<Event> {
        let offered = priority_options(game, ME);
        let source = offered.mana_abilities[colour].source;
        let Outcome::Events(events) =
            answer(game, ME, &offered, PriorityAction::ActivateMana(source)).unwrap()
        else {
            panic!("a mana ability is not a cast");
        };
        // The activation is logged last (CR 605.3b); the rest is what it does.
        let (first, rest) = events.split_last().unwrap();
        let used = source.object;
        assert!(
            matches!(first, Event::ManaAbilityActivated { player, source, .. } if *player == ME && source.id == used),
            "{first:?}"
        );
        rest.to_vec()
    }

    fn added(events: &[Event]) -> Vec<ManaType> {
        events
            .iter()
            .filter_map(|e| match e {
                Event::ManaAdded { mana, .. } => Some(*mana),
                _ => None,
            })
            .collect()
    }

    #[rstest]
    #[case::white(0, ManaType::White)]
    #[case::red(3, ManaType::Red)]
    #[case::green(4, ManaType::Green)]
    fn a_treasure_taps_sacrifices_and_adds_the_color_chosen_in_one_batch(
        #[case] colour: usize,
        #[case] mana: ManaType,
    ) {
        let game = game(artifact("Treasure", TREASURE));
        let id = game.zone(Zone::Battlefield)[0];
        assert_eq!(
            activate(&game, colour),
            [
                Event::PermanentTapped { object: id },
                Event::ZoneChanged {
                    object: id,
                    from: Zone::Battlefield,
                    to: Zone::Graveyard(ME),
                    cause: ZoneCause::Sacrificed,
                },
                Event::ManaAdded {
                    player: ME,
                    mana,
                    source: Some(id),
                    only: Vec::new(),
                    lasts: mtg_cards::spend::ManaLasts::Step,
                },
            ]
        );
    }

    #[test]
    fn an_ability_without_a_tap_cost_does_not_tap() {
        let game = game(artifact("Petal", PETAL));
        let id = game.zone(Zone::Battlefield)[0];
        let events = activate(&game, 0);
        // An activation without {T} is logged first, for the abilities that wait for one.
        assert!(
            matches!(events[0], Event::AbilityActivated { .. }),
            "{events:?}"
        );
        let events = events[1..].to_vec();
        assert_eq!(events.len(), 2);
        assert!(matches!(
            events[0],
            Event::ZoneChanged { object, cause: ZoneCause::Sacrificed, .. } if object == id
        ));
        assert_eq!(added(&events), [ManaType::Red]);
    }

    #[test]
    fn a_land_still_taps_for_its_mana_and_is_not_sacrificed() {
        let game = state(
            vec![vec![], vec![]],
            vec![
                vec![Arc::new(CardDefinition::basic_land(Some(Color::Green)))],
                vec![],
            ],
        );
        let id = game.zone(Zone::Battlefield)[0];
        assert_eq!(
            activate(&game, 0),
            [
                Event::PermanentTapped { object: id },
                Event::ManaAdded {
                    player: ME,
                    mana: ManaType::Green,
                    source: Some(id),
                    only: Vec::new(),
                    lasts: mtg_cards::spend::ManaLasts::Step,
                },
            ]
        );
    }

    #[test]
    fn a_source_that_is_not_offered_is_refused() {
        let game = game(artifact("Treasure", TREASURE));
        let offered = priority_options(&game, ME);
        let id = game.zone(Zone::Battlefield)[0];
        let unknown = ManaSource {
            object: id,
            ability: 99,
        };
        let error = answer(&game, ME, &offered, PriorityAction::ActivateMana(unknown));
        assert!(error.is_err());
    }

    #[test]
    fn a_sol_ring_adds_two_colorless_mana_for_one_tap() {
        let game = game(artifact("Sol Ring", SOL_RING));
        let id = game.zone(Zone::Battlefield)[0];
        let found = options(&game, ME);
        assert_eq!(produced(&found), [(ManaType::Colorless, 2)]);
        let events = activate(&game, 0);
        assert_eq!(events[0], Event::PermanentTapped { object: id });
        assert_eq!(added(&events), [ManaType::Colorless; 2]);
    }

    #[rstest]
    #[case::no_creature(0)]
    #[case::one(1)]
    #[case::four(4)]
    fn a_cradle_adds_a_mana_for_each_creature_its_controller_has(#[case] creatures: usize) {
        let mut battlefield = vec![artifact("Cradle", CRADLE)];
        battlefield.extend((0..creatures).map(|n| creature(&format!("Elf {n}"), 1, 1)));
        let game = state(
            vec![vec![], vec![]],
            vec![battlefield, vec![creature("Foe", 2, 2)]],
        );
        let found = options(&game, ME);
        if creatures == 0 {
            assert!(found.is_empty(), "a source of nothing is not offered");
            return;
        }
        assert_eq!(
            produced(&found),
            [(ManaType::Green, u32::try_from(creatures).unwrap())]
        );
        assert_eq!(added(&activate(&game, 0)), vec![ManaType::Green; creatures]);
    }

    #[test]
    fn a_painland_adds_a_color_of_two_and_deals_one_damage_to_its_controller() {
        let game = game(artifact("Painland", PAINLAND));
        let id = game.zone(Zone::Battlefield)[0];
        let found = options(&game, ME);
        assert_eq!(
            produced(&found),
            [(ManaType::White, 1), (ManaType::Blue, 1)]
        );
        let events = activate(&game, 1);
        assert_eq!(events[0], Event::PermanentTapped { object: id });
        assert_eq!(added(&events), [ManaType::Blue]);
        assert!(
            events.iter().any(|e| matches!(
                e,
                Event::DamageDealt { source, target: DamageTarget::Player(player), amount: 1, .. }
                    if *source == id && *player == ME
            )),
            "{events:?}"
        );
    }

    #[test]
    fn an_egg_draws_a_card_and_is_no_source_of_mana_for_a_cost() {
        let game = game(artifact("Egg", EGG));
        assert!(
            options(&game, ME).is_empty(),
            "a draw is no part of a mana ability"
        );
    }

    #[test]
    fn the_color_chosen_as_a_permanent_entered_is_the_mana_it_adds() {
        let json =
            r#"{"Activated":{"cost":["Tap"],"effects":[{"AddMana":{"mana":{"ChosenColor":2}}}]}}"#;
        let mut game = game(artifact("Pillar", json));
        let id = game.zone(Zone::Battlefield)[0];
        assert!(options(&game, ME).is_empty(), "no colour was chosen");
        let entered = Event::Entered {
            object: id,
            tapped: false,
            controller: ME,
            chosen: Some(Chosen::Color(Color::Blue)),
        };
        apply_event(&mut game, &entered).unwrap();
        assert_eq!(produced(&options(&game, ME)), [(ManaType::Blue, 2)]);
    }

    const BLOOM: &str = r#"{"Activated":{"cost":[{"ExileFromHand":{"filter":[]}}],"effects":[{"AddMana":{"mana":{"OneOfLists":[["Black","Black"],["Green","Green"]]}}}]}}"#;

    fn land() -> Arc<CardDefinition> {
        Arc::new(CardDefinition::new("Swamp").with_type(CardType::Land))
    }

    /// A game where the bloom is in play and `hand` is in seat 0's hand.
    fn bloom_game(hand: Vec<Arc<CardDefinition>>) -> GameState {
        state(
            vec![hand, vec![]],
            vec![vec![artifact("Bloom", BLOOM)], vec![]],
        )
    }

    #[rstest]
    #[case::no_card_to_exile(0, 0)]
    #[case::one_card(1, 2)]
    #[case::two_cards(2, 2)]
    fn a_source_that_exiles_a_card_is_offered_for_each_list_only_with_a_card_in_the_hand(
        #[case] cards: usize,
        #[case] offered: usize,
    ) {
        let found = options(&bloom_game((0..cards).map(|_| spark()).collect()), ME);
        assert_eq!(found.len(), offered);
        for option in &found {
            let [take] = option.takes.as_slice() else {
                panic!("one part exiles a card: {:?}", option.takes);
            };
            assert!(take.exile && !take.sacrifice);
            assert_eq!((take.count as usize, take.from.len()), (1, cards));
            assert_eq!(option.count, 2, "one list of two mana for one activation");
            assert!(option.extra && option.tapless);
        }
        assert_eq!(
            found.iter().map(|o| o.produces).collect::<Vec<_>>(),
            [ManaType::Black, ManaType::Green][..offered]
        );
    }

    #[test]
    fn the_cheapest_spell_is_offered_first_and_a_land_last() {
        let costly = Arc::new(
            CardDefinition::new("Costly")
                .with_type(CardType::Sorcery)
                .with_mana_cost(ManaCost::parse("{4}{R}").unwrap()),
        );
        let game = bloom_game(vec![land(), costly, spark()]);
        let hand = game.zone(Zone::Hand(ME)).to_vec();
        let found = options(&game, ME);
        assert_eq!(found[0].takes[0].from, [hand[2], hand[1], hand[0]]);
    }

    #[rstest]
    #[case::a_card_beside_the_spell(2, true)]
    #[case::the_spell_alone(1, false)]
    fn a_payment_for_a_spell_never_exiles_that_spell(
        #[case] cards: usize,
        #[case] affordable: bool,
    ) {
        let game = bloom_game((0..cards).map(|_| spark()).collect());
        let spell = game.zone(Zone::Hand(ME))[0];
        let all = options(&game, ME);
        let sources = crate::mana_takes::for_card(&game, &all, spell);
        assert!(sources.iter().all(|o| !o.takes[0].from.contains(&spell)));
        let cost = ManaCost::parse("{B}{B}").unwrap();
        let pool = crate::mana::ManaPool::default();
        let seen = |sources: &[ManaOption]| {
            crate::mana::can_afford(&cost, &pool, sources, 20, &crate::spend::Spend::other())
        };
        assert_eq!(seen(&sources), affordable);
        // A payment that is not for a card in the hand may exile any card in it.
        assert!(seen(&all));
    }

    #[test]
    fn the_sources_of_a_card_that_is_not_in_a_hand_are_unchanged() {
        let game = bloom_game(vec![spark()]);
        let all = options(&game, ME);
        let bloom = game.zone(Zone::Battlefield)[0];
        assert!(matches!(
            crate::mana_takes::for_card(&game, &all, bloom),
            std::borrow::Cow::Borrowed(_)
        ));
    }

    #[test]
    fn a_treasure_and_a_sol_ring_pay_for_a_spell_the_lands_cannot() {
        let game = state(
            vec![vec![spark()], vec![]],
            vec![vec![artifact("Treasure", TREASURE)], vec![]],
        );
        let offered = priority_options(&game, ME);
        assert_eq!(offered.castable.len(), 1, "a Treasure can pay {{R}}");
        assert!(offered.can_act);
    }
}
