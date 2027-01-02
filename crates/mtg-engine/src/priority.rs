//! Priority: who may act, what they may do, and when a round of passes is complete.

use mtg_cards::modify::SpendAs;
use std::borrow::Cow;
use std::collections::BTreeSet;
use std::sync::Arc;

use mtg_cards::ability::{Ability, Activators, LoyaltyCost, Timing};
use mtg_cards::value::CounterKind;
use mtg_core::card::CardType;
use mtg_core::ids::{ObjectId, PlayerId};
use mtg_core::mana::ManaCost;

use crate::abilities::AbilityRef;
use crate::ability_reader::{abilities_of, provided_here, rul5_kept_here};
use crate::announce::some_x_has_targets;
use crate::answers::Outcome;
use crate::characteristics::{characteristics, controller_of, controller_of_object};
use crate::choose::announceable;
use crate::decision::{
    FaceOption, InactiveAbility, PriorityAction, PriorityOptions, Refusal, Unplayable, Why,
};
use crate::error::{EngineError, IllegalAnswer};
use crate::events::Event;
use crate::faces;
use crate::free_activation;
use crate::keywords;
use crate::loyalty;
use crate::mana::{ManaOption, ManaPool, can_afford, can_afford_with};
use crate::mana_ability;
use crate::mana_takes::r5506_leave_to_parts;
use crate::manual;
use crate::object::GameObject;
use crate::player::Player;
use crate::prepared;
use crate::price::{Leaves, Price};
use crate::resolve::{Scope, zone_kind};
use crate::spend::Spend;
use crate::state::GameState;
use crate::unplayable;
use crate::ways;
use crate::zones::Zone;

/// Who holds priority and who has passed since the last action.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct PriorityState {
    pub(crate) holder: PlayerId,
    pub(crate) passed: BTreeSet<PlayerId>,
}

impl PriorityState {
    /// The player who may act now.
    pub const fn holder(&self) -> PlayerId {
        self.holder
    }

    /// Players who passed in succession.
    pub const fn passed(&self) -> &BTreeSet<PlayerId> {
        &self.passed
    }
}

/// True once every living player has passed in succession.
pub(crate) fn all_passed(state: &GameState) -> bool {
    state
        .priority()
        .is_some_and(|p| state.alive_players().all(|a| p.passed.contains(&a)))
}

/// The mana abilities `player` can activate right now to pay for something (`mana_ability.rs`): without those that may be
/// activated only as an instant.
pub(crate) fn mana_options(state: &GameState, player: PlayerId) -> Vec<ManaOption> {
    let mut found = mana_ability::options(state, player);
    found.retain(|option| !option.priority_only);
    found
}

/// The mana abilities `player` can activate while holding priority: every one, those activated only as an instant too.
fn priority_mana(state: &GameState, player: PlayerId) -> Vec<ManaOption> {
    mana_ability::options(state, player)
}

/// The mana abilities of [`mana_options`] among those of [`priority_mana`]: all of them, but for a few cards.
fn to_pay(at_priority: &[ManaOption]) -> Cow<'_, [ManaOption]> {
    if at_priority.iter().any(|option| option.priority_only) {
        at_priority
            .iter()
            .filter(|option| !option.priority_only)
            .cloned()
            .collect()
    } else {
        Cow::Borrowed(at_priority)
    }
}

/// Whether `player` may now activate the ability `rules` at `address`, which is activated only as a sorcery: they could
/// cast a sorcery, or a permanent of theirs lets them activate its kind at instant speed (Leonin Shikari).
pub fn sorcery_activation_open(
    state: &GameState,
    player: PlayerId,
    address: crate::abilities::AbilityRef,
    rules: &mtg_cards::ability::Ability,
) -> bool {
    crate::free_activation::timing_open(state, player, (address, rules))
}

/// Whether `player` could cast a sorcery now: their own turn, a main step and an empty stack (CR 307.1).
pub(crate) fn sorcery_timing(state: &GameState, player: PlayerId) -> bool {
    state.is_active(player) && state.turn().step().is_main() && state.stack().is_empty()
}

/// The answer that plots `object`, when it is offered.
/// Unlocking a door and ending an effect by paying are legal when the offer lists them.
fn e15g_special_answer(
    options: &PriorityOptions,
    action: &PriorityAction,
) -> Result<Outcome, EngineError> {
    match *action {
        PriorityAction::UnlockDoor(object, door) => {
            if !options
                .unlockable
                .iter()
                .any(|option| option.card == object && option.face == door)
            {
                return Err(IllegalAnswer::NotOffered("unlock").into());
            }
            Ok(Outcome::BeginUnlock(object, door))
        }
        PriorityAction::EndEffect(effect) => {
            let offered = options
                .endable
                .iter()
                .find(|option| option.effect == effect)
                .ok_or(IllegalAnswer::NotOffered("end effect"))?;
            Ok(Outcome::BeginEndEffect(offered.object, effect))
        }
        PriorityAction::IgnoreEffect(object) => {
            if !options
                .ignorable
                .iter()
                .any(|option| option.object == object)
            {
                return Err(IllegalAnswer::NotOffered("ignore effect").into());
            }
            Ok(Outcome::BeginIgnore(object))
        }
        PriorityAction::R114PayToDo(effect) => {
            let offered = options
                .r114_payable
                .iter()
                .find(|option| option.effect == effect)
                .ok_or(IllegalAnswer::NotOffered("pay to do"))?;
            Ok(Outcome::R114BeginPayToDo(offered.object, effect))
        }
        _ => Err(IllegalAnswer::NotOffered("special action").into()),
    }
}

/// The refusal of a play of `card` the offer does not list: with the reason the offer gives for it, else `NotOffered`.
fn refused_card(options: &PriorityOptions, card: ObjectId, what: &'static str) -> EngineError {
    options
        .unplayable
        .iter()
        .find(|entry| entry.card == card)
        .map_or(IllegalAnswer::NotOffered(what), |entry| {
            IllegalAnswer::Refused(Box::new(Refusal {
                object: card,
                ability: None,
                reason: entry.reason,
                why: entry.why.clone(),
            }))
        })
        .into()
}

/// The refusal of an activation the offer does not list: with the reason the offer gives for it, else `NotOffered`.
fn refused_ability(options: &PriorityOptions, ability: AbilityRef) -> EngineError {
    options
        .inactive
        .iter()
        .find(|inactive| inactive.ability == ability)
        .map_or(IllegalAnswer::NotOffered("ability"), |inactive| {
            IllegalAnswer::Refused(Box::new(Refusal {
                object: ability.object,
                ability: Some(ability),
                reason: inactive.reason,
                why: inactive.why.clone(),
            }))
        })
        .into()
}

/// The cards of `hand` with "You may discard this card any time you could cast an instant." (CR 116.2).
fn r120_discardable_of(state: &GameState, hand: &[ObjectId]) -> Vec<ObjectId> {
    hand.iter()
        .copied()
        .filter(|id| {
            crate::ability_reader::abilities_of(state, *id)
                .iter()
                .any(|(_, ability)| {
                    matches!(**ability, mtg_cards::ability::Ability::R120DiscardAnyTime)
                })
        })
        .collect()
}

fn plot_answer(options: &PriorityOptions, object: ObjectId) -> Result<Outcome, EngineError> {
    if options.plottable.contains(&object) {
        Ok(Outcome::BeginPlot(object))
    } else {
        Err(IllegalAnswer::NotOffered("plot").into())
    }
}

/// Whether `player` has a land play left this turn (CR 305.2): the turn's plays so far are fewer than the ruleset and
/// the rules in play allow.
pub(crate) fn land_play_left(state: &GameState, player: PlayerId) -> bool {
    // Each player of a team that shares the turn has their own land plays (CR 305.2).
    let plays_made = if state.shares_turns() {
        state.tallied(player, crate::state::Tally::LandsPlayed)
    } else {
        state.turn().lands_played()
    };
    !crate::prohibit::forbidden(state, crate::prohibit::Doing::PlayLand { player })
        && plays_made
            < state
                .ruleset()
                .land_plays_per_turn()
                .saturating_add(crate::rules::extra_land_plays(state, player))
}

/// Whether an effect that has `player` play a land as it resolves can do so (CR 305.3): it is their turn and they have a
/// land play left. When a land may be played otherwise, a main phase with the stack empty, does not bind it.
pub(crate) fn may_play_land_while_resolving(state: &GameState, player: PlayerId) -> bool {
    state.is_active(player) && land_play_left(state, player)
}

/// Whether no rule forbids `player` to play the land card `card` where it is ("You can't play lands from your hand.").
pub(crate) fn land_card_open(state: &GameState, player: PlayerId, card: ObjectId) -> bool {
    !crate::prohibit::forbidden(state, crate::prohibit::Doing::PlayLandCard { player, card })
}

fn hand_land(state: &GameState, id: ObjectId) -> bool {
    state
        .object(id)
        .is_some_and(|o| o.base_types().contains(CardType::Land))
}

/// Whether the cost can take the source from where it is, as it leaves, and no rule forbids it.
fn leaves_from_here(
    state: &GameState,
    player: PlayerId,
    object: &GameObject,
    leaves: Leaves,
) -> bool {
    match leaves {
        Leaves::Stays => true,
        Leaves::Exiled => crate::prohibit::may_exile(state, object.id()),
        Leaves::Sacrificed => {
            object.zone() == Zone::Battlefield
                && crate::prohibit::may_sacrifice(state, player, object.id())
                && !crate::r4707_pay_costs::r4707_sacrifice_barred(
                    state,
                    player,
                    object.id(),
                    crate::r4707_pay_costs::PaysFor::Cost,
                )
        }
        Leaves::Discarded => {
            matches!(object.zone(), Zone::Hand(_))
                && crate::prohibit::may_discard(state, player, object.id())
        }
    }
}

/// Whether the ability `rules`, which `address` names among the abilities of the permanent `object`, could be
/// activated by `player` now ([`activation`]).
fn can_activate(
    state: &GameState,
    player: PlayerId,
    object: &GameObject,
    address: AbilityRef,
    rules: &Ability,
) -> bool {
    matches!(
        activation(state, player, object, address, rules),
        Activation::Ready
    )
}

/// Whether an ability can be activated now, and why not.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum Activation {
    /// It can be activated now.
    Ready,
    /// It cannot now, for this reason.
    Hindered(Unplayable, Option<Why>),
    /// It is never offered here: a mana ability, an ability that works from another zone, a cost the engine does not
    /// pay, or a cost a player who does not control the source cannot pay.
    Never,
}

/// The [`Activation`] of the ability `rules`, which `address` names among the abilities of the permanent `object`, for
/// `player` now: the first check that fails gives the reason.
///
/// The engine pays `{T}`, mana, the loss of the source and the parts of `Price::parts` for an ability and nothing else;
/// `Caps` keeps abilities with other costs out of the game. The mana must be affordable with the floating mana and the other
/// permanents the player taps.
#[allow(clippy::too_many_lines)]
pub(crate) fn activation(
    state: &GameState,
    player: PlayerId,
    object: &GameObject,
    address: AbilityRef,
    rules: &Ability,
) -> Activation {
    use Activation::{Hindered, Never, Ready};
    // Only an activated or loyalty ability is activated: a trigger or a keyword is never asked what forbids it.
    if !matches!(rules, Ability::Activated { .. } | Ability::Loyalty { .. }) {
        return Never;
    }
    // A cost with alternatives can be paid when one of its variants can (`r115_cost_choice`, CR 602.2b).
    if let Some(variants) = crate::r115_cost_choice::r115_ability_variants(rules) {
        let mut first = Never;
        for variant in &variants {
            match activation(state, player, object, address, variant) {
                Ready => return Ready,
                hindered @ Hindered(..) if first == Never => first = hindered,
                _ => {}
            }
        }
        return first;
    }
    if let Some(source) = crate::prohibit::forbidder(
        state,
        crate::prohibit::Doing::Activate {
            player,
            source: object.id(),
            kind: crate::activation_kind::specific(state, address, rules),
            taps: matches!(rules, Ability::Activated { cost, .. }
                if cost.0.contains(&mtg_cards::cost::CostItem::Tap)),
        },
    ) {
        return Hindered(
            Unplayable::Restricted,
            Some(crate::why::forbidden_by(state, source)),
        );
    }
    let targets = || {
        Hindered(
            Unplayable::Targets,
            crate::why::target(state, player, object.id(), rules),
        )
    };
    // A loyalty ability costs counters, not a cost the price below knows (CR 606).
    if let Ability::Loyalty {
        cost, condition, ..
    } = rules
    {
        // "Activate only if ..." is judged as the loyalty ability is activated (CR 602.5b, 606.3).
        if let Some(condition) = condition
            && object.zone() == Zone::Battlefield
            && !Scope::announcing(state, player, object.reference())
                .holds(condition)
                .unwrap_or(false)
        {
            return Hindered(Unplayable::Restricted, Some(Why::OwnCondition));
        }
        // A `-X` removes X counters, at most those the planeswalker holds (CR 606.6).
        let counters = object
            .permanent()
            .map_or(0, |permanent| permanent.counters_of(&CounterKind::Loyalty));
        let printed = address.source.is_printed().then_some(address.ability);
        if !loyalty::r6603_can_activate(state, player, object, *cost, printed) {
            return if object.zone() != Zone::Battlefield {
                Never
            } else if !sorcery_timing(state, player) {
                Hindered(Unplayable::Timing, Some(Why::SorcerySpeed))
            } else if state.r6603_loyalty_spent_by(object.reference(), printed) {
                Hindered(Unplayable::Restricted, Some(Why::LimitSpent))
            } else {
                Hindered(Unplayable::Cost, Some(Why::OtherCost))
            };
        }
        if let Some(why) = loyalty_mana_short(state, player, object, address, rules) {
            return Hindered(Unplayable::Mana, Some(why));
        }
        if !announceable(state, player, object.id(), rules) {
            return targets();
        }
        let affords = |x: u32| {
            x == 0
                || (*cost == LoyaltyCost::MinusX
                    && x <= counters
                        .saturating_add(crate::rules::loyalty_costs_more(state, player)))
        };
        return if some_x_has_targets(state, player, object.id(), rules, affords) {
            Ready
        } else {
            x_targets(rules, 0, affords)
        };
    }
    let Ability::Activated {
        cost,
        timing,
        condition,
        limit,
        from,
        ..
    } = rules
    else {
        return Never;
    };
    // An ability is activated from the zone it works from, and a cost that moves its source needs it in the right one.
    if *from != zone_kind(object.zone()) {
        return Never;
    }
    if let Some(limit) = limit
        && crate::rules::r6007_limit_holds(state, player, *limit)
        && match crate::r4701_boast::r4701_boast_most(state, object.id(), rules) {
            Some(most) => {
                state.r4701_boast_spent(most, object.reference(), address.source, address.ability)
            }
            None => state.limit_spent(*limit, object.reference(), address.source, address.ability),
        }
    {
        return Hindered(Unplayable::Restricted, Some(Why::LimitSpent));
    }
    let cost = crate::free_activation::cost(state, player, (address, rules), cost);
    let Ok(price) =
        Price::announced_in(&cost, state, player, object.id(), address.source.granter())
    else {
        // A cost that counts the colors of the commanders of a player with none can't be paid (CR 903.4f).
        return if crate::price::r9034f_unpayable(&cost, state, player, object.id()) {
            Hindered(Unplayable::Cost, Some(Why::OtherCost))
        } else {
            Never
        };
    };
    // A player who does not control the permanent can neither tap it nor give it up as a cost (CR 602.2).
    let foreign = controller_of_object(state, object) != player;
    if (rules.is_mana_ability() && !crate::r281_mana_at_priority::mana_announced(rules))
        || (foreign && (price.tap || price.untap || price.leaves != Leaves::Stays))
    {
        return Never;
    }
    let other_cost = Hindered(Unplayable::Cost, Some(Why::OtherCost));
    if !leaves_from_here(state, player, object, price.leaves) {
        return other_cost;
    }
    // Life, counters and the objects the other parts take must be there to pay (CR 118.3).
    let Some(claimed_by) = price.r5506_claimed_parts(state, player, object.id(), &[]) else {
        return other_cost;
    };
    let claimed: Vec<ObjectId> = claimed_by.iter().flatten().copied().collect();
    if *timing == Timing::Sorcery && !free_activation::timing_open(state, player, (address, rules))
    {
        return Hindered(Unplayable::Timing, Some(Why::SorcerySpeed));
    }
    // "Activate only if ..." is judged as the ability is activated (CR 602.5b).
    if let Some(condition) = condition
        && !Scope::announcing(state, player, object.reference())
            .holds(condition)
            .unwrap_or(false)
    {
        return Hindered(
            Unplayable::Restricted,
            Some(crate::why::condition(object, condition)),
        );
    }
    if let Some(why) = source_turns(state, object, &price) {
        return Hindered(Unplayable::Cost, Some(why));
    }
    if let Some(mana) =
        crate::c11a_less::c11a_mana(state, player, (object.id(), address, rules), &price, None)
    {
        let Some(seat) = state.player(player) else {
            return Never;
        };
        let mut sources = price.sources(state, player, object.id());
        let Some(mana) = crate::price::chosen_color_only(state, object.id(), &cost, mana) else {
            return Hindered(
                Unplayable::Mana,
                Some(crate::why::chosen_color(
                    state,
                    object.id(),
                    None,
                    seat.mana(),
                    &sources,
                )),
            );
        };
        // Mana spent as though of any color or type pays the total (`announce/total.rs`).
        let spend_as = crate::rules::ep24_spend_as(state, player, None, Some(address));
        let chosen_only = spend_as == SpendAs::Normal
            && cost.0.contains(&mtg_cards::cost::CostItem::ChosenColorOnly);
        let mana = &rul5_spent_as(state, player, spend_as, mana);
        // What the other parts of the cost tap is not there to make mana or to be taken by a mana ability's cost (a
        // Cadaverous Bloom), and the life they pay is not there to spend.
        r5506_leave_to_parts(&mut sources, price.parts.iter(), &claimed_by);
        let life = crate::r4707_pay_costs::r4707_phyrexian_life(
            state,
            player,
            seat.life()
                .saturating_sub(i32::try_from(price.life()).unwrap_or(i32::MAX)),
        );
        let spend =
            Spend::for_ability(state, object.id(), price.x > 0).of_ability(state, address, rules);
        let spend = spend.taking_more(
            &life_more(state, player, (object, address, rules), &price),
            mana,
        );
        let helpers = waterbend_help(state, player, object.id(), &price, &claimed);
        if !can_afford_with(mana, seat.mana(), &sources, helpers.help(), life, &spend) {
            let why = if chosen_only {
                crate::why::chosen_color(
                    state,
                    object.id(),
                    Some(mana.clone()),
                    seat.mana(),
                    &sources,
                )
            } else {
                crate::why::mana(mana.clone(), seat.mana(), &sources, 0, &spend)
            };
            return Hindered(Unplayable::Mana, Some(why));
        }
    }
    let picks_by_x = price
        .parts
        .iter()
        .any(|part| part.r301_picks_by_x() || part.r6702_totals_x());
    let affords = |x: u32| {
        (x == 0 && !picks_by_x)
            || ((price.x > 0 || price.counted())
                && price.at(x).claimed(state, player, object.id()).is_some()
                && can_pay_x(
                    state,
                    player,
                    (object, address, rules),
                    &price,
                    &claimed_by,
                    x,
                ))
    };
    // "X can't be 0": the least X must be paid for.
    let least = crate::announce::least_of(&cost)
        .max(crate::announce::least_count(state, player, object, &cost));
    // An X the text defines is no choice: what it comes to now is what is paid (CR 107.3c).
    let fixed = crate::announce::fixed_of(state, player, object, &cost).unwrap_or(0);
    if fixed != 0 && !affords(fixed) {
        return x_short(
            state,
            player,
            (object, address, rules),
            &price,
            fixed,
            Short::Fixed,
        );
    }
    if least != 0 && !affords(least) {
        return x_short(
            state,
            player,
            (object, address, rules),
            &price,
            least,
            Short::Least,
        );
    }
    if !announceable(state, player, object.id(), rules) {
        return targets();
    }
    // An X its target defines ("X is twice the mana value of that spell") must be payable for one of them.
    if let Some(xs) = crate::announce::xs_of_targets(state, player, object, rules)
        && let Some(&least) = xs.first()
        && !xs.iter().any(|x| affords(*x))
    {
        return x_short(
            state,
            player,
            (object, address, rules),
            &price,
            least,
            Short::Fixed,
        );
    }
    if picks_by_x {
        // What the cost takes may fit X = 3 and not X = 2, so every X is tried.
        return if crate::announce::cle_some_picked_x(state, player, object.id(), rules, affords) {
            Ready
        } else {
            Hindered(Unplayable::Targets, None)
        };
    }
    if some_x_has_targets(state, player, object.id(), rules, affords) {
        Ready
    } else {
        x_targets(rules, least, affords)
    }
}

/// Why an X that cannot be paid is the one to pay.
#[derive(Clone, Copy)]
enum Short {
    /// It is the least the player may choose.
    Least,
    /// The text defines it.
    Fixed,
}

/// The refusal of an ability whose cost cannot be paid at the X `least`, the smallest that is allowed: its mana when that
/// is short, else the counters or objects the other parts take at that X.
fn x_short(
    state: &GameState,
    player: PlayerId,
    (object, address, rules): (&GameObject, AbilityRef, &Ability),
    price: &Price,
    least: u32,
    short: Short,
) -> Activation {
    let at = price.at(least);
    let claimed = at.r5506_claimed_parts(state, player, object.id(), &[]);
    let Some(claimed) = claimed else {
        let why = match short {
            Short::Least => crate::why::least_x(least, None),
            Short::Fixed => Why::OtherCost,
        };
        return Activation::Hindered(Unplayable::Cost, Some(why));
    };
    let Some(seat) = state.player(player) else {
        return Activation::Never;
    };
    let mana = rul5_mana_at(state, player, (object, address, rules), price, least);
    let mut sources = at.sources(state, player, object.id());
    r5506_leave_to_parts(&mut sources, at.parts.iter(), &claimed);
    let spend = &Spend::for_ability(state, object.id(), at.x > 0).of_ability(state, address, rules);
    let why = match short {
        Short::Least => crate::why::least_x(least, Some((mana, seat.mana(), &sources, spend))),
        Short::Fixed => crate::why::mana(mana, seat.mana(), &sources, 0, spend),
    };
    Activation::Hindered(Unplayable::Mana, Some(why))
}

/// The refusal of an ability whose targets read X when no X from `least` that `affords` pays for leaves a target.
fn x_targets(rules: &Ability, least: u32, affords: impl Fn(u32) -> bool) -> Activation {
    let most = crate::announce::most_afforded(affords);
    Activation::Hindered(
        Unplayable::Targets,
        crate::why::x_target(rules, least, most),
    )
}

/// Why the source cannot be tapped (`{T}`) or untapped (`{Q}`) as the price asks, `None` when it can: it must be a
/// permanent in the other state, and a creature free of summoning sickness (CR 302.6); a price with neither asks
/// nothing of it.
fn source_turns(state: &GameState, object: &GameObject, price: &Price) -> Option<Why> {
    if !price.tap && !price.untap {
        return None;
    }
    let Some(permanent) = object.permanent() else {
        return Some(Why::OtherCost);
    };
    let sick = keywords::sick_for_abilities(state, object.id())
        && characteristics(state, object.id()).is_some_and(|c| c.is_creature());
    let ready = if price.untap {
        // A permanent that can't become untapped can't pay {Q}.
        permanent.tapped()
            && !price.tap
            && !crate::prohibit::forbidden(
                state,
                crate::prohibit::Doing::Untap {
                    object: object.id(),
                },
            )
    } else {
        !permanent.tapped()
    };
    if !ready {
        Some(Why::Tapped)
    } else if sick {
        Some(Why::SummoningSick)
    } else {
        None
    }
}

/// What may help pay the waterbend part of the price of an ability of `source`: the artifacts and creatures the cost does not
/// take, nothing for a price without one.
pub(crate) fn waterbend_help(
    state: &GameState,
    player: PlayerId,
    source: ObjectId,
    price: &Price,
    claimed: &[ObjectId],
) -> crate::help::Offered {
    if !price.has_waterbend() {
        return crate::help::Offered::default();
    }
    let mut barred = claimed.to_vec();
    if price.tap || price.moves_source() {
        barred.push(source);
    }
    crate::help::waterbend(
        state,
        player,
        &barred,
        price.helpers,
        price.helped_most(None),
    )
}

/// The mana that cost modifiers add to a loyalty ability (CR 606.4, 601.2f) against the mana at hand, when `player`
/// cannot pay it; `None` when they can or none is added.
fn loyalty_mana_short(
    state: &GameState,
    player: PlayerId,
    object: &GameObject,
    address: AbilityRef,
    rules: &Ability,
) -> Option<Why> {
    let (mana, price) =
        crate::c11a_less::loyalty_mana(state, player, (object.id(), address, rules), None)?;
    let mana = crate::rules::ep24_life_for_mana(state, player, mana);
    let sources = price.sources(state, player, object.id());
    let seat = state.player(player)?;
    let spend = Spend::for_ability(state, object.id(), false);
    let spend_as = crate::rules::ep24_spend_as(state, player, None, Some(address));
    let mana = rul5_spent_as(state, player, spend_as, mana);
    let life = crate::r4707_pay_costs::r4707_phyrexian_life(state, player, seat.life());
    (!can_afford(&mana, seat.mana(), &sources, life, &spend))
        .then(|| crate::why::mana(mana, seat.mana(), &sources, 0, &spend))
}

/// The mana of the total cost of the ability with `x` announced: the X first, then what cost modifiers change (CR 601.2f).
fn rul5_mana_at(
    state: &GameState,
    player: PlayerId,
    (object, address, rules): (&GameObject, AbilityRef, &Ability),
    price: &Price,
    x: u32,
) -> ManaCost {
    let price = price_at(price, x);
    let source = (object.id(), address, rules);
    let mana = crate::c11a_less::c11a_mana(state, player, source, &price, None);
    let spend_as = crate::rules::ep24_spend_as(state, player, None, Some(address));
    rul5_spent_as(state, player, spend_as, mana.unwrap_or(ManaCost::ZERO))
}

/// `price` with the X `x` in its mana.
fn price_at(price: &Price, x: u32) -> Price {
    let mana = price.mana.clone().unwrap_or(ManaCost::ZERO);
    Price {
        mana: Some(crate::price::with_x(
            mana,
            x.saturating_mul(price.x),
            price.x_color,
        )),
        ..price.at(x)
    }
}

/// The mana the activation of an ability for `price` takes more for symbols paid with life (`clphyr_life`).
fn life_more(
    state: &GameState,
    player: PlayerId,
    (object, address, rules): (&GameObject, AbilityRef, &Ability),
    price: &Price,
) -> Vec<u32> {
    let source = (object.id(), address, rules);
    price.clphyr_more(state, |price| {
        crate::c11a_less::c11a_mana(state, player, source, price, None)
    })
}

/// `mana` of an ability as `player` may pay it: with mana spent as though of another kind, or with life for a color
/// (`announce/total.rs` does the same).
pub(crate) fn rul5_spent_as(
    state: &GameState,
    player: PlayerId,
    spend_as: SpendAs,
    mana: ManaCost,
) -> ManaCost {
    let mana = match spend_as {
        SpendAs::AnyType => mana.paid_by_any_mana(),
        SpendAs::AnyColor => mana.paid_by_any_color(),
        SpendAs::Normal | SpendAs::ColorlessAsAnyColor | SpendAs::SnowAsAnyColor => mana,
    };
    crate::rules::ep24_life_for_mana(state, player, mana)
}

/// Whether `player` can pay the mana of `price` with `x` more generic mana for each `{X}`, as `can_activate` judges the
/// mana: from what floats and the permanents they can tap other than those the other parts of the cost take.
fn can_pay_x(
    state: &GameState,
    player: PlayerId,
    (object, address, rules): (&GameObject, AbilityRef, &Ability),
    price: &Price,
    claimed: &[Vec<ObjectId>],
    x: u32,
) -> bool {
    let Some(seat) = state.player(player) else {
        return false;
    };
    let mana = rul5_mana_at(state, player, (object, address, rules), price, x);
    let mut sources = price.at(x).sources(state, player, object.id());
    r5506_leave_to_parts(&mut sources, price.parts.iter(), claimed);
    let life = crate::r4707_pay_costs::r4707_phyrexian_life(
        state,
        player,
        seat.life()
            .saturating_sub(i32::try_from(price.life()).unwrap_or(i32::MAX)),
    );
    let more = life_more(state, player, (object, address, rules), &price_at(price, x));
    let spend = Spend::for_ability(state, object.id(), price.x > 0);
    let spend = spend.taking_more(&more, &mana);
    let helpers = waterbend_help(state, player, object.id(), price, &claimed.concat());
    can_afford_with(&mana, seat.mana(), &sources, helpers.help(), life, &spend)
}

/// The cards outside the battlefield whose abilities `player` may use: the owner of a card in a hand, a graveyard or the
/// command zone, or in exile, activates its abilities (CR 602.2).
fn own_cards_elsewhere(state: &GameState, player: PlayerId) -> impl Iterator<Item = &GameObject> {
    [
        Zone::Hand(player),
        Zone::Graveyard(player),
        Zone::Command(player),
        Zone::Exile,
    ]
    .into_iter()
    .flat_map(|zone| state.zone(zone).iter())
    .filter_map(|id| state.object(*id))
    .filter(move |object| object.owner() == player)
}

/// The activated abilities of the spells on the stack that work there and that `player` may activate now ("Any player
/// may activate this ability but only if ~ is on the stack", CR 113.6, 602.1).
fn stack_abilities(
    state: &GameState,
    player: PlayerId,
    wanted: impl Fn(&Ability) -> bool,
) -> Vec<AbilityRef> {
    let mut found = Vec::new();
    for &id in state.zone(Zone::Stack) {
        let Some(object) = state
            .object(id)
            .filter(|o| o.kind() != crate::object::ObjectKind::Ability)
        else {
            continue;
        };
        let controller = controller_of_object(state, object);
        for (address, rules) in rul5_kept_here(state, object) {
            let allowed = match &**rules {
                Ability::Activated { by, .. } => match by {
                    Activators::Controller => controller == player,
                    Activators::Anyone => true,
                    Activators::Opponents => state.is_opponent(controller, player),
                    Activators::Owner => object.owner() == player,
                    Activators::R113AttachedController | Activators::R6022Granter => false,
                },
                _ => false,
            };
            if allowed && wanted(rules) && can_activate(state, player, object, address, rules) {
                found.push(address);
            }
        }
    }
    found
}

/// Activated abilities of `player`'s permanents, and of the cards they own in a hand, a graveyard, exile or the command
/// zone, that are not mana abilities and could be used now.
#[cfg(test)]
pub(crate) fn other_abilities(state: &GameState, player: PlayerId) -> Vec<AbilityRef> {
    abilities_now(state, player).0
}

/// [`other_abilities`], and the activated abilities of the permanents `player` controls that cannot be activated now,
/// each with why (`PriorityOptions.inactive`).
pub(crate) fn abilities_now(
    state: &GameState,
    player: PlayerId,
) -> (Vec<AbilityRef>, Vec<InactiveAbility>) {
    abilities_where(state, player, |_| true)
}

/// Whether `player` is among those who may activate the ability `rules` of the permanent `object`, which `controller`
/// controls (CR 602.2).
fn may_use(
    state: &GameState,
    player: PlayerId,
    (object, controller): (&GameObject, PlayerId),
    address: AbilityRef,
    rules: &Ability,
) -> bool {
    let by = match rules {
        Ability::Activated { by, .. } => *by,
        _ => Activators::Controller,
    };
    match by {
        Activators::Controller => controller == player,
        Activators::Anyone => true,
        Activators::Opponents => state.is_opponent(controller, player),
        Activators::Owner => object.owner() == player,
        Activators::R113AttachedController => state
            .host_of(object.id())
            .is_some_and(|host| controller_of(state, host) == Some(player)),
        Activators::R6022Granter => {
            crate::abilities::effect_controller(state, address.source) == Some(player)
        }
    }
}

/// The activated and loyalty abilities of the battlefield that `player` may use and cannot activate now, each with the
/// offer's reason, `None` for one it does not name (`Engine::left_out`).
pub(crate) fn abilities_left_out(
    state: &GameState,
    player: PlayerId,
) -> Vec<(AbilityRef, Option<Unplayable>)> {
    let mut found = Vec::new();
    for &id in state.zone(Zone::Battlefield) {
        let Some(object) = state.object(id) else {
            continue;
        };
        let controller = controller_of_object(state, object);
        for (address, rules) in abilities_of(state, id) {
            let here = match &*rules {
                Ability::Activated { from, .. } => *from == zone_kind(object.zone()),
                Ability::Loyalty { .. } => true,
                _ => false,
            };
            if !here
                || rules.is_mana_ability()
                || !may_use(state, player, (object, controller), address, &rules)
            {
                continue;
            }
            match activation(state, player, object, address, &rules) {
                Activation::Ready => {}
                Activation::Hindered(reason, _) => found.push((address, Some(reason))),
                Activation::Never => found.push((address, None)),
            }
        }
    }
    found
}

/// [`abilities_now`] of the abilities `wanted` lets through: what an ability says is read before whether it can be activated
/// is judged, which costs a hundred times as much.
pub(crate) fn abilities_where(
    state: &GameState,
    player: PlayerId,
    wanted: impl Fn(&Ability) -> bool,
) -> (Vec<AbilityRef>, Vec<InactiveAbility>) {
    let mut found = Vec::new();
    let mut inactive = Vec::new();
    mtg_core::halt::spend_on(state.zone(Zone::Battlefield).len());
    for &id in state.acting_permanents() {
        let Some(object) = state.object(id) else {
            continue;
        };
        let controller = controller_of_object(state, object);
        if controller != player && !state.possible.others_activate {
            continue;
        }
        for (address, rules) in abilities_of(state, id) {
            if !wanted(&rules) {
                continue;
            }
            let allowed = may_use(state, player, (object, controller), address, &rules);
            if !allowed {
                continue;
            }
            mtg_core::halt::check();
            match activation(state, player, object, address, &rules) {
                Activation::Ready => found.push(address),
                Activation::Hindered(reason, why) if controller == player => {
                    inactive.push(InactiveAbility {
                        ability: address,
                        reason,
                        why,
                    });
                }
                Activation::Hindered(..) | Activation::Never => {}
            }
        }
    }
    if state.possible.elsewhere {
        for object in own_cards_elsewhere(state, player) {
            let printed =
                rul5_kept_here(state, object).map(|(address, rules)| (address, Arc::clone(rules)));
            for (address, rules) in printed.chain(provided_here(state, object)) {
                if !wanted(&rules) {
                    continue;
                }
                match activation(state, player, object, address, &rules) {
                    Activation::Ready => found.push(address),
                    Activation::Hindered(reason, why) => {
                        inactive.push(InactiveAbility {
                            ability: address,
                            reason,
                            why,
                        });
                    }
                    Activation::Never => {}
                }
            }
        }
        found.extend(stack_abilities(state, player, wanted));
    }
    (found, inactive)
}

/// Whether `player` can do anything worth stopping for: play a land, cast a spell or use an ability that is not a mana ability.
///
/// `castable` already holds only the spells the floating mana and the untapped sources can pay for. Mana
/// abilities alone never count: tapping a land with nothing to spend the mana on is not an action.
pub(crate) fn can_act(
    playable_lands: &[ObjectId],
    castable: &[ObjectId],
    abilities: &[AbilityRef],
    special_actions: &[ObjectId],
) -> bool {
    !playable_lands.is_empty()
        || !castable.is_empty()
        || !abilities.is_empty()
        || !special_actions.is_empty()
}

/// The faces of the cards with several faces that can be cast now (`castable`) or played as a land, each with its cost.
fn face_options(
    state: &GameState,
    player: PlayerId,
    castable: &[ObjectId],
    may_play_land: bool,
    pool: &ManaPool,
    sources: &[ManaOption],
    life: i32,
) -> Vec<FaceOption> {
    let mut found = Vec::new();
    let hand = state.zone(Zone::Hand(player));
    for &card in hand.iter().chain(castable) {
        if !faces::is_multi_face(state, card) || found.iter().any(|o: &FaceOption| o.card == card) {
            continue;
        }
        let listed = |face: Option<u8>, land: bool| {
            let (name, cost) = faces::describe(state, card, face);
            FaceOption {
                card,
                face: face.unwrap_or(0),
                name,
                cost: if land { None } else { cost },
                land,
                prepared: false,
            }
        };
        if may_play_land && hand.contains(&card) && land_card_open(state, player, card) {
            found.extend(
                faces::land_faces(state, card)
                    .into_iter()
                    .map(|face| listed(face, true)),
            );
        }
        if castable.contains(&card) {
            found.extend(
                faces::castable_faces(state, player, card, pool, sources, life)
                    .into_iter()
                    .map(|face| listed(face, false)),
            );
        }
    }
    // A permission to play a card lets its land face be played from where it lies (CR 712.8a).
    if may_play_land {
        let open = ways::land_faces_elsewhere(state, player)
            .into_iter()
            .filter(|(card, _)| land_card_open(state, player, *card));
        found.extend(open.map(|(card, face)| {
            let (name, _) = faces::describe(state, card, face);
            FaceOption {
                card,
                face: face.unwrap_or(0),
                name,
                cost: None,
                land: true,
                prepared: false,
            }
        }));
    }
    found
}

/// The abilities offered and explained while split second forbids every activation but mana abilities (`silenced`):
/// only mana abilities are offered (CR 702.61a), and each other one that could be activated says so.
fn silence(
    state: &GameState,
    silenced: bool,
    (abilities, inactive): (Vec<AbilityRef>, Vec<InactiveAbility>),
) -> (Vec<AbilityRef>, Vec<InactiveAbility>) {
    match crate::why::split_second(state).filter(|_| silenced) {
        Some(why) => {
            let (mana, others): (Vec<AbilityRef>, Vec<AbilityRef>) =
                abilities.into_iter().partition(|ability| {
                    crate::ability_reader::ability(state, *ability)
                        .is_some_and(|rules| rules.is_mana_ability())
                });
            (
                mana,
                others
                    .into_iter()
                    .map(|ability| InactiveAbility {
                        ability,
                        reason: Unplayable::Restricted,
                        why: Some(why.clone()),
                    })
                    .chain(inactive)
                    .collect(),
            )
        }
        None => (abilities, inactive),
    }
}

/// How much of a priority decision is worked out.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Worked {
    /// Everything.
    All,
    /// Everything a player may do, without why the other cards cannot be played.
    Plays,
    /// A pass alone.
    Pass,
}

thread_local! {
    /// What this thread works out of the priority decisions it makes.
    static WORKED: std::cell::Cell<Worked> = const { std::cell::Cell::new(Worked::All) };
}

/// Runs `run` with the priority decisions made meanwhile worked out as far as `worked`.
fn working_out<T>(worked: Worked, run: impl FnOnce() -> T) -> T {
    /// Puts back what was worked out before, also when `run` is halted or panics.
    struct Restore(Worked);
    impl Drop for Restore {
        fn drop(&mut self) {
            WORKED.with(|now| now.set(self.0));
        }
    }
    let _restore = Restore(WORKED.with(|now| now.replace(worked)));
    run()
}

/// Runs `run` as a playout does: the priority decisions made meanwhile leave out why a card cannot be played, which only a
/// person reads.
pub(crate) fn as_playout<T>(run: impl FnOnce() -> T) -> T {
    working_out(Worked::Plays, run)
}

/// Whether a person may read what this thread works out now, so decisions say their reasons and what an effect does.
pub(crate) fn is_read() -> bool {
    WORKED.with(std::cell::Cell::get) == Worked::All
}

/// Runs `run` as a loop shortcut does: the priority decisions made meanwhile offer a pass alone, which every
/// priority decision allows, since walking the battlefield for every other option at each of them makes a loop that
/// adds a permanent each cycle cost the square of its iterations.
pub(crate) fn as_shortcut<T>(run: impl FnOnce() -> T) -> T {
    working_out(Worked::Pass, run)
}

/// The options of a priority decision as a loop shortcut makes it, or a playout that reads none: a pass, and nothing worked
/// out.
fn shortcut_options() -> PriorityOptions {
    PriorityOptions {
        playable_lands: Vec::new(),
        castable: Vec::new(),
        mana_abilities: Vec::new(),
        abilities: Vec::new(),
        suspendable: Vec::new(),
        foretellable: Vec::new(),
        plottable: Vec::new(),
        r120_discardable: Vec::new(),
        turnable: Vec::new(),
        unlockable: Vec::new(),
        endable: Vec::new(),
        r114_payable: Vec::new(),
        companion: false,
        faces: Vec::new(),
        unplayable: Vec::new(),
        inactive: Vec::new(),
        undo_mana: Vec::new(),
        ignorable: Vec::new(),
        can_act: true,
        can_pass: true,
    }
}

/// The options of the priority decision `player` holds: a pass alone while a loop shortcut runs
/// ([`as_shortcut`]), else everything.
pub(crate) fn priority_decision_options(state: &GameState, player: PlayerId) -> PriorityOptions {
    if WORKED.with(std::cell::Cell::get) == Worked::Pass {
        shortcut_options()
    } else {
        priority_options(state, player)
    }
}

/// The special actions paid for at priority: the doors `player` may unlock, the effects they may end, the sources they
/// may ignore and the rules they may pay to do (CR 116.2), and whether any is offered.
type PaidSpecials = (
    Vec<crate::decision::FaceOption>,
    Vec<crate::decision::PaidEnd>,
    Vec<crate::decision::PaidIgnore>,
    Vec<crate::decision::R114PaidDo>,
    bool,
);

/// The [`PaidSpecials`] of `player` with the mana they could make.
fn paid_specials(
    state: &GameState,
    player: PlayerId,
    (pool, all_mana, life): (&ManaPool, &[ManaOption], i32),
) -> PaidSpecials {
    let unlockable = crate::dk1c5_rooms::dk1c5_unlockable(state, player, pool, all_mana, life);
    let endable = crate::e15g_paid::endable(state, player, pool, all_mana, life);
    let ignorable = crate::r6703_ignore::ignorable(state, player, pool, all_mana, life);
    let payable = crate::r114_pay_to_do::payable(state, player, pool, all_mana, life);
    let open = !(unlockable.is_empty()
        && endable.is_empty()
        && ignorable.is_empty()
        && payable.is_empty());
    (unlockable, endable, ignorable, payable, open)
}

/// Everything `player` may do while holding priority.
#[allow(clippy::too_many_lines)]
pub(crate) fn priority_options(state: &GameState, player: PlayerId) -> PriorityOptions {
    let _views = crate::faces::FaceViews::open(state);
    let hand = state.zone(Zone::Hand(player));
    let at_priority = priority_mana(state, player);
    let all_mana = to_pay(&at_priority);
    let pool = state.player(player).map_or_default(|p| p.mana().clone());
    let life = state.player(player).map_or(0, Player::life);
    let may_play_land = sorcery_timing(state, player) && land_play_left(state, player);
    let playable_lands: Vec<ObjectId> = if may_play_land {
        hand.iter()
            .copied()
            .filter(|id| hand_land(state, *id))
            .chain(ways::lands_elsewhere(state, player))
            .filter(|id| land_card_open(state, player, *id))
            .collect()
    } else {
        Vec::new()
    };
    // CR 601.2c: a spell that needs a target is cast only when it has a legal one; CR 700.2a: a modal spell only when
    // enough of its modes can be chosen. A card is offered when some way to cast it can be used now (`ways`).
    // Split second: no spell is cast and no ability that is not a mana ability is activated (CR 702.61a). Special
    // actions and mana abilities stay.
    let silenced = keywords::split_second_on_stack(state);
    let restricted = silenced || crate::w17b_statics::w17b_cant_cast(state, player);
    let (abilities, inactive) = silence(state, silenced, abilities_now(state, player));
    // A spell is offered when a mana ability activated while paying (Vexing Puzzlebox) would make it affordable; the
    // hand keeps the spell's own card from a discard cost.
    let cast_mana =
        crate::r281_mana_at_priority::r281_cast_mana(state, player, &abilities, &all_mana);
    let judged = unplayable::judge(state, player, &pool, &cast_mana, life, restricted);
    let castable =
        unplayable::castable(state, player, &judged, restricted, &pool, &cast_mana, life);
    // A special action: no stack, so no target or modes are needed (CR 116.2f).
    let suspendable: Vec<ObjectId> = hand
        .iter()
        .copied()
        // Only a card its owner could begin to cast is suspended (CR 702.62a).
        .filter(|id| !restricted && ways::can_suspend(state, player, *id, &pool, &all_mana, life))
        .collect();
    let foretellable: Vec<ObjectId> = hand
        .iter()
        .copied()
        .filter(|id| ways::can_foretell(state, player, *id, &pool, &all_mana, life))
        .collect();
    let plottable = ways::plottable(state, player, hand, &pool, &all_mana, life);
    let r120_discardable = r120_discardable_of(state, hand);
    let companion = crate::companions::can_bring(state, player, &pool, &all_mana, life);
    let turnable: Vec<ObjectId> = state
        .zone(Zone::Battlefield)
        .iter()
        .copied()
        .filter(|id| ways::can_turn_up(state, player, *id, &pool, &all_mana, life))
        .collect();
    let (unlockable, endable, ignorable, r114_payable, paid_open) =
        paid_specials(state, player, (&pool, &all_mana, life));
    let mut faces = face_options(
        state,
        player,
        &castable,
        may_play_land,
        &pool,
        &cast_mana,
        life,
    );
    if !silenced {
        faces.extend(prepared::options(state, player, &pool, &cast_mana, life));
    }
    let offered = unplayable::Offered {
        lands: &playable_lands,
        castable: &castable,
    };
    let at_hand = (&pool, &*all_mana, life);
    let unplayable = if is_read() {
        unplayable::unplayable(state, player, &judged, &offered, at_hand, restricted)
    } else {
        Vec::new()
    };
    drop(cast_mana);
    drop(all_mana);
    let mana_abilities = crate::costly_mana::at_priority(state, at_priority, &pool, life);
    PriorityOptions {
        can_act: can_act(
            &playable_lands,
            &castable,
            &abilities
                .iter()
                .copied()
                .filter(|ability| !crate::r281_mana_at_priority::payment_mana(state, *ability))
                .collect::<Vec<_>>(),
            &[
                suspendable.as_slice(),
                foretellable.as_slice(),
                plottable.as_slice(),
                r120_discardable.as_slice(),
                turnable.as_slice(),
            ]
            .concat(),
        ) || !faces.is_empty()
            || paid_open
            || companion,
        playable_lands,
        castable,
        mana_abilities,
        abilities,
        suspendable,
        foretellable,
        plottable,
        r120_discardable,
        turnable,
        unlockable,
        endable,
        ignorable,
        r114_payable,
        companion,
        faces,
        unplayable,
        inactive,
        undo_mana: Vec::new(),
        can_pass: true,
    }
}

/// The play of the land as this face, or the question which of several permissions it uses up.
fn play_land(state: &GameState, player: PlayerId, land: ObjectId, face: Option<u8>) -> Outcome {
    if crate::announce::clplot_land::asks(state, player, land, face) {
        return Outcome::BeginLand(land, face);
    }
    Outcome::Events(crate::stack::land_played(state, player, land, (face, None)))
}

/// Validates a priority action and turns it into events (or a cast in progress).
#[allow(clippy::too_many_lines)]
pub(crate) fn answer(
    state: &GameState,
    player: PlayerId,
    options: &PriorityOptions,
    action: PriorityAction,
) -> Result<Outcome, EngineError> {
    match action {
        PriorityAction::Pass => Ok(Outcome::Events(vec![Event::PriorityPassed { player }])),
        PriorityAction::PlayLand(object) => {
            if !options.playable_lands.contains(&object) {
                return Err(refused_card(options, object, "land"));
            }
            Ok(play_land(state, player, object, None))
        }
        PriorityAction::PlayLandFace(object, face) => {
            let offered = options
                .faces
                .iter()
                .any(|option| option.land && option.card == object && option.face == face);
            if !offered {
                return Err(IllegalAnswer::NotOffered("land").into());
            }
            // The front face of an adventure or modal double-faced card is the card itself.
            Ok(play_land(
                state,
                player,
                object,
                (face != 0).then_some(face),
            ))
        }
        PriorityAction::CastSpell(object) => {
            if !options.castable.contains(&object) {
                return Err(refused_card(options, object, "spell"));
            }
            Ok(Outcome::BeginCast(object))
        }
        PriorityAction::Activate(ability) => {
            if !options.abilities.contains(&ability) {
                return Err(refused_ability(options, ability));
            }
            Ok(Outcome::BeginActivation(ability))
        }
        PriorityAction::Suspend(object) => {
            if !options.suspendable.contains(&object) {
                return Err(IllegalAnswer::NotOffered("suspend").into());
            }
            Ok(Outcome::BeginSuspend(object))
        }
        PriorityAction::Foretell(object) => {
            if !options.foretellable.contains(&object) {
                return Err(IllegalAnswer::NotOffered("foretell").into());
            }
            Ok(Outcome::BeginForetell(object))
        }
        PriorityAction::Plot(object) => plot_answer(options, object),
        PriorityAction::R120Discard(object) => {
            if !options.r120_discardable.contains(&object) {
                return Err(IllegalAnswer::NotOffered("discard").into());
            }
            Ok(Outcome::Events(vec![Event::CardDiscarded {
                player,
                object,
            }]))
        }
        PriorityAction::BringCompanion => {
            let outside = crate::companions::outside(state, player)
                .filter(|_| options.companion)
                .ok_or(IllegalAnswer::NotOffered("companion"))?;
            Ok(Outcome::BeginCompanion(outside))
        }
        PriorityAction::TurnFaceUp(object) => {
            if !options.turnable.contains(&object) {
                return Err(IllegalAnswer::NotOffered("turn face up").into());
            }
            Ok(Outcome::BeginTurnUp(object))
        }
        special @ (PriorityAction::UnlockDoor(..)
        | PriorityAction::EndEffect(_)
        | PriorityAction::IgnoreEffect(_)
        | PriorityAction::R114PayToDo(_)) => e15g_special_answer(options, &special),
        PriorityAction::CastPrepared(object) => {
            let offered = options
                .faces
                .iter()
                .any(|option| option.card == object && option.prepared);
            if !offered {
                return Err(IllegalAnswer::NotOffered("prepared spell").into());
            }
            Ok(Outcome::BeginPrepared(object))
        }
        PriorityAction::UndoMana(_) => Err(IllegalAnswer::NotOffered("mana to undo").into()),
        PriorityAction::Manual(action) => manual::events(state, player, &action)
            .map(Outcome::Events)
            .map_err(|refusal| IllegalAnswer::Manual(refusal).into()),
        PriorityAction::ActivateMana(source) => {
            let option = options
                .mana_abilities
                .iter()
                .find(|o| o.source == source)
                .ok_or(IllegalAnswer::NotOffered("mana ability"))?;
            if !option.is_costly() {
                return Ok(Outcome::Events(mana_ability::logged_activation(
                    state,
                    player,
                    option,
                    &[],
                )?));
            }
            let all = mana_options(state, player);
            let mut events = crate::costly_mana::cost_events(state, player, option, &all)?;
            events.extend(mana_ability::logged_activation(state, player, option, &[])?);
            crate::cast::record_sources(state, &mut events);
            mana_ability::r5g_distinct(state, &mut events);
            Ok(Outcome::Events(events))
        }
    }
}

#[cfg(test)]
mod tests {
    //! Goal: an activated ability is offered when its whole price can be paid now: a `{T}` needs an untapped source, mana needs floating mana or untapped mana sources (the source of an ability that taps it is none of them), an `{X}` is offered when X = 0 can be paid, and a part the engine does not pay is never offered.
    use std::sync::Arc;

    use crate::turn::Step;
    use mtg_cards::AbilityDef;
    use mtg_cards::CardDefinition;
    use mtg_cards::definition::ManaAbility;
    use mtg_core::card::CardType;
    use mtg_core::color::Color;
    use mtg_core::mana::ManaType;
    use rstest::rstest;

    use super::*;
    use crate::fixtures::state;
    use crate::fold::apply_event;

    fn gadget(cost: &str, makes_mana: bool) -> Arc<CardDefinition> {
        let rules = format!(r#"{{"Activated":{{"cost":{cost},"effects":[{{"Draw":{{}}}}]}}}}"#);
        let card = CardDefinition::new("Gadget")
            .with_type(CardType::Artifact)
            .with_rules(serde_json::from_str(&rules).unwrap());
        Arc::new(if makes_mana {
            card.with_ability(AbilityDef::Mana(ManaAbility {
                produces: ManaType::Colorless,
            }))
        } else {
            card
        })
    }

    fn forest() -> Arc<CardDefinition> {
        Arc::new(CardDefinition::basic_land(Some(Color::Green)))
    }

    fn offered(game: &GameState) -> bool {
        !other_abilities(game, PlayerId(0)).is_empty()
    }

    #[rstest]
    #[case::main_phase(Step::Main1, PlayerId(0), 0, true, true)]
    #[case::another_step(Step::DeclareAttackers, PlayerId(0), 0, false, true)]
    #[case::the_land_play_is_used(Step::Main1, PlayerId(0), 1, false, false)]
    #[case::the_turn_of_another(Step::Main1, PlayerId(1), 0, false, false)]
    fn a_land_played_by_a_resolving_effect_needs_the_turn_and_a_land_play_alone(
        #[case] step: Step,
        #[case] player: PlayerId,
        #[case] played: u32,
        #[case] with_priority: bool,
        #[case] resolving: bool,
    ) {
        let mut game = state(vec![vec![forest()]; 2], vec![vec![forest()]; 2]);
        apply_event(
            &mut game,
            &Event::TurnBegan {
                number: 1,
                active: PlayerId(0),
                extra: false,
            },
        )
        .unwrap();
        apply_event(&mut game, &Event::StepBegan { step }).unwrap();
        for object in 0..played {
            let object = ObjectId(u64::from(object));
            apply_event(
                &mut game,
                &Event::LandPlayed {
                    player,
                    object,
                    face: None,
                    through: None,
                },
            )
            .unwrap();
        }
        let timely = sorcery_timing(&game, player) && land_play_left(&game, player);
        assert_eq!(timely, with_priority);
        assert_eq!(may_play_land_while_resolving(&game, player), resolving);
    }

    #[rstest]
    #[case::free("[]", 0, true)]
    #[case::a_tap("[\"Tap\"]", 0, true)]
    #[case::mana_without_a_land("\"{1}\"", 0, false)]
    #[case::mana_with_a_land("\"{1}\"", 1, true)]
    #[case::two_mana_with_one_land("\"{2}\"", 1, false)]
    #[case::two_mana_with_two_lands("\"{2}\"", 2, true)]
    #[case::a_colour_the_lands_do_not_make("\"{R}\"", 3, false)]
    #[case::mana_and_a_tap("[{\"Mana\":\"{1}\"},\"Tap\"]", 1, true)]
    #[case::mana_and_a_tap_without_a_land("[{\"Mana\":\"{1}\"},\"Tap\"]", 0, false)]
    #[case::x("[{\"Mana\":\"{X}\"}]", 3, true)]
    #[case::x_of_nothing("[{\"Mana\":\"{X}\"}]", 0, true)]
    #[case::x_with_a_colour_that_cannot_be_paid("[{\"Mana\":\"{X}{R}\"}]", 3, false)]
    #[case::x_and_a_tap_without_a_source("[{\"Mana\":\"{X}\"},\"Tap\"]", 0, true)]
    #[case::life_as_well("[{\"Mana\":\"{1}\"},{\"PayLife\":1}]", 3, true)]
    #[case::more_life_than_the_player_has("[{\"Mana\":\"{1}\"},{\"PayLife\":21}]", 3, false)]
    fn an_ability_is_offered_when_its_price_can_be_paid(
        #[case] cost: &str,
        #[case] lands: usize,
        #[case] expected: bool,
    ) {
        let mut cards = vec![gadget(cost, false)];
        cards.extend(vec![forest(); lands]);
        let game = state(vec![vec![], vec![]], vec![cards, vec![]]);
        assert_eq!(offered(&game), expected);
    }

    #[rstest]
    #[case::taps_itself_for_its_own_ability("\"{1}\"", true)]
    #[case::cannot_tap_twice("[{\"Mana\":\"{1}\"},\"Tap\"]", false)]
    fn the_source_pays_for_its_ability_only_when_it_is_not_tapped_for_the_cost(
        #[case] cost: &str,
        #[case] expected: bool,
    ) {
        let game = state(vec![vec![], vec![]], vec![vec![gadget(cost, true)], vec![]]);
        assert_eq!(offered(&game), expected);
    }

    #[test]
    fn floating_mana_pays_and_a_tapped_source_cannot_tap() {
        let mut game = state(
            vec![vec![], vec![]],
            vec![vec![gadget("[{\"Mana\":\"{1}\"},\"Tap\"]", false)], vec![]],
        );
        assert!(!offered(&game));
        apply_event(
            &mut game,
            &Event::ManaAdded {
                player: PlayerId(0),
                mana: ManaType::Red,
                source: None,
                only: Vec::new(),
                lasts: mtg_cards::spend::ManaLasts::Step,
            },
        )
        .unwrap();
        assert!(offered(&game));
        let gadget = game.zone(Zone::Battlefield)[0];
        apply_event(&mut game, &Event::PermanentTapped { object: gadget }).unwrap();
        assert!(!offered(&game));
    }

    #[test]
    fn the_other_seat_is_not_offered_the_ability() {
        let game = state(
            vec![vec![], vec![]],
            vec![vec![gadget("[]", false)], vec![forest()]],
        );
        assert_eq!(
            other_abilities(&game, PlayerId(1)),
            Vec::<AbilityRef>::new()
        );
    }
}
