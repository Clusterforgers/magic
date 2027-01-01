//! `Effect::Pay`: a player may pay a cost, and what follows depends on whether they do ("unless that player pays {1}",
//! "you may pay 2 life. If you do").

use std::iter::Peekable;

use mtg_cards::cost::{Cost, CostItem};
use mtg_cards::effect::Effect;
use mtg_cards::refs::Ref;
use mtg_cards::value::Amount;
use mtg_core::ids::{ObjectId, PlayerId};
use mtg_core::mana::ManaCost;

use super::{w6c_pay_x, wrong_effect};
use crate::cast::payment_decision;
use crate::choose::{CardsOptions, Choice, CountersOn, CountersOptions, Target, YesNoOptions};
use crate::decision::{Decision, DecisionKind};
use crate::events::{Event, ZoneCause};
use crate::mana::{can_afford_with, reserve_energy};
use crate::object::ObjectRef;
use crate::parts::{Chosen, Kind, Part, Payer};
use crate::price::{Leaves, Price};
use crate::priority::{mana_options, waterbend_help};
use crate::resolve::{Cx, Next, ResolveError, Run};
use crate::spend::Spend;
use crate::state::GameState;
use crate::wording;
use crate::zones::Zone;

/// The players in the order they are asked. The player whose answer opens the journal is asked first even when the
/// effect no longer names them, because paying can change whom it names ("unless its controller pays" after the payment
/// sacrificed that permanent); every other answer must belong to a named player.
pub(super) fn asked_order(
    mut named: Vec<PlayerId>,
    journal: &[(PlayerId, Choice)],
) -> Vec<PlayerId> {
    if let Some((first, _)) = journal.first()
        && !named.contains(first)
    {
        named.insert(0, *first);
    }
    named
}

/// The players the effect names who are in the game are asked in turn order whether they will pay ("Pay {2}?", "Pay 2
/// life?", "Discard a card?"), until one does. A player who cannot pay, with the floating mana and the permanents they
/// may tap, the life, the counters, the energy and the objects the cost takes, is asked the same question at the same
/// time and can only say no (`YesNoOptions::only_no`), so neither the table nor the clock shows whether they could pay.
/// A yes leads to a `ChooseCards` for each part that picks among more objects than it takes, in the order the cost
/// prints them, and then the payment decision (`PayMana`, which cannot be backed out of) when the cost has mana; the
/// `paid` effects follow once everything is paid, with the events of the parts, and when nobody pays, the `unpaid`
/// effects follow.
///
/// A step with k questions runs k + 1 times. The journal holds, for each player asked, a no or a yes, then the picks
/// of a player who said yes and, for a cost with mana, a second yes that the payment's answer logs along with its
/// events (`cast::pay_answer`). The entries of a player who has left the game since are not read, and a player who left
/// before paying has not paid.
#[allow(clippy::too_many_lines)]
pub(super) fn run(cx: &Cx<'_>, effect: &Effect) -> Result<Run, ResolveError> {
    let Effect::Pay {
        who,
        cost,
        times,
        unpaid,
        ..
    } = effect
    else {
        return Err(wrong_effect("Pay"));
    };
    let times = usize::try_from(cx.scope.amount(times)?.max(0)).unwrap_or(usize::MAX);
    if let [mtg_cards::cost::CostItem::OneOf(alternatives)] = cost.0.as_slice()
        && times == 1
    {
        return super::r281_pay_one_of::run(cx, who, alternatives);
    }
    if times == 1
        && let Some(alternatives) = super::r5501_echo_rather::r5501_alternatives(cx, effect)
    {
        return super::r281_pay_one_of::run(cx, who, &alternatives);
    }
    let free = free_cost(cost, times, unpaid).filter(|_| !upkeep_of_what_left(cx));
    let (cost, times) = free.as_ref().map_or((cost, times), |free| (free, 1));
    // Any other cost paid no times is paid, and nobody is asked.
    if times == 0 {
        return Ok(Run::Done {
            next: Next::Enter(0),
            events: Vec::new(),
            bound: Vec::new(),
            snapshots: Vec::new(),
        });
    }
    let template = Price {
        granter: cx.scope.granter,
        ..price_of(&repeated(&c6_eg_counted(cx, cost)?, times))?
    };
    // The source is lost once; a cost that loses it several times over is not one payment.
    if times > 1 && template.moves_source() {
        return Err(ResolveError::Unsupported(leaving_name(template.leaves)));
    }
    let floor = w6c_pay_x::r4707_floor(cost);
    let (none, one) = (w6c_pay_x::at(&template, 0), w6c_pay_x::at(&template, 1));
    let idle_at_none = |x: Option<u32>| {
        floor == 0 && is_nothing(&none) && super::ce9_yes_does::is_idle(cx, w6c_pay_x::bound(x))
    };
    if none == one && cx.journal().is_empty() && idle_at_none(None) {
        return Ok(Run::Done {
            next: Next::Enter(1),
            events: Vec::new(),
            bound: Vec::new(),
            snapshots: Vec::new(),
        });
    }
    let state = cx.state();
    let mut journal = cx
        .journal()
        .iter()
        .filter(|entry| state.is_alive(entry.0))
        .peekable();
    let mut paid = None;
    for player in asked_order(cx.scope.players(who)?, cx.journal()) {
        let Some((_, asked)) = journal.next_if(|entry| entry.0 == player) else {
            if state.is_alive(player) {
                let mut asked = question(cx, player, &template, floor);
                // An X that can only be 0 and does nothing as 0 is no payment.
                let only_none = none != one
                    && (w6c_pay_x::r306_cap(cx, cost)? == Some(0) || !can_pay(cx, player, &one))
                    && idle_at_none(Some(0));
                if (only_none || r6105_unpayable(cx, cost)?)
                    && let DecisionKind::YesNo(options) = &mut asked.kind
                {
                    options.only_no = true;
                }
                return Ok(Run::Ask(asked));
            }
            continue;
        };
        match asked {
            Choice::YesNo(false) => {}
            Choice::YesNo(true) => {
                let cap = w6c_pay_x::r306_cap(cx, cost)?;
                let (price, x) = match w6c_pay_x::announced(
                    cx,
                    player,
                    &template,
                    (floor, cap),
                    &mut journal,
                )? {
                    w6c_pay_x::Announced::Ask(decision) => return Ok(Run::Ask(decision)),
                    w6c_pay_x::Announced::Price(price, x) => (price, x),
                };
                match settle(cx, player, &price, &mut journal)? {
                    Settled::Ask(decision) => return Ok(Run::Ask(decision)),
                    Settled::Paid(events, took) => {
                        paid = Some((events, x, took));
                        break;
                    }
                }
            }
            other => return Err(unexpected(other, player)),
        }
    }
    if journal.next().is_some() {
        return Err(ResolveError::Invalid(
            "an answer was given to a question that was not asked".into(),
        ));
    }
    let next = Next::Enter(usize::from(paid.is_none()));
    let (events, x, took) = paid.unwrap_or_default();
    let (took, snapshots) = crate::resolve::value::r5520_took(cx.state(), &took);
    let mut bound = w6c_pay_x::bound(x);
    bound.extend(took);
    if next == Next::Enter(0) && template.leaves == Leaves::Exiled {
        bound.extend(found_in_exile(cx));
    }
    Ok(Run::Done {
        next,
        events,
        bound,
        snapshots,
    })
}

/// The card a payment exiled after the ability had followed it out of play, bound as the object it is in exile: "exile it
/// and collect evidence 4. If you do, return this card to the battlefield" finds it there (CR 400.7j).
fn found_in_exile(cx: &Cx<'_>) -> Option<(String, Vec<Target>)> {
    let found = cx.scope.cls2_found_again(cx.scope.source)?.reference();
    let exiled = ObjectRef {
        counter: found.counter + 1,
        ..found
    };
    Some((
        crate::resolve::RK2_ITSELF.to_owned(),
        vec![Target::Object(exiled)],
    ))
}

/// The {0}, the 0 life or the no {E} that a cost of mana, life or energy paid no times comes to, which a player may still
/// refuse to pay (CR 118.5) where a refusal does something; nothing for any other cost.
fn free_cost(cost: &Cost, times: usize, unpaid: &[Effect]) -> Option<Cost> {
    if times > 0 || unpaid.is_empty() {
        return None;
    }
    let all = |of: fn(&CostItem) -> bool| cost.0.iter().all(of);
    if all(|item| matches!(item, CostItem::Mana(_))) {
        Some(Cost::mana(mtg_cards::mana::ManaCostX::new(
            0,
            ManaCost::ZERO,
        )))
    } else if all(|item| matches!(item, CostItem::PayLife(_))) {
        Some(Cost(vec![CostItem::PayLife(Amount::Fixed(0))]))
    } else if all(|item| matches!(item, CostItem::PayEnergy(_))) {
        Some(Cost(vec![CostItem::PayEnergy(Amount::Fixed(0))]))
    } else {
        None
    }
}

/// Whether the price takes nothing from anybody: {0}, 0 life, no counters, no cards.
fn is_nothing(price: &Price) -> bool {
    let empty = |part: &Part| match part {
        Part::Life(count)
        | Part::Energy(count)
        | Part::ExileTop(count)
        | Part::Among { count, .. } => *count == 0,
        Part::Pick(pick) => pick.count == 0 && !pick.up_to && !pick.r6702_total,
        _ => false,
    };
    price
        .mana
        .as_ref()
        .is_none_or(|mana| *mana == ManaCost::ZERO)
        && price.x == 0
        && price.parts.iter().all(empty)
        && !price.tap
        && !price.untap
        && !price.moves_source()
}

/// What the payment is for: a cumulative upkeep cost when the resolving ability is the trigger of cumulative upkeep (its
/// payment is logged as `PaidCumulativeUpkeep`, CR 702.24a), else a cost that is neither a spell's nor an ability's.
fn r5512_spend(cx: &Cx<'_>) -> Spend {
    if is_cumulative_upkeep(cx) {
        Spend::cumulative_upkeep()
    } else {
        Spend::other()
    }
}

/// Whether the resolving ability is the cumulative upkeep of a permanent that has left the battlefield, which asks for
/// nothing, not even a payment of {0} (CR 702.24a, "if this permanent is on the battlefield").
fn upkeep_of_what_left(cx: &Cx<'_>) -> bool {
    let state = cx.state();
    let here = |named: &ObjectRef| {
        state
            .object(named.id)
            .is_some_and(|now| now.zone() == Zone::Battlefield && now.reference() == *named)
    };
    is_cumulative_upkeep(cx)
        && !cx
            .scope
            .objects(&Ref::This)
            .is_ok_and(|named| named.iter().any(here))
}

/// Whether the resolving ability is the trigger of cumulative upkeep.
fn is_cumulative_upkeep(cx: &Cx<'_>) -> bool {
    cx.state()
        .object(cx.resolving.object())
        .and_then(|object| object.ability())
        .is_some_and(|ability| {
            ability.shared_rules().effects().iter().any(|effect| {
                matches!(effect, Effect::Pay { paid, .. } if paid.iter().any(|step| matches!(
                    step,
                    Effect::Performed { action: mtg_cards::did::Action::PaidCumulativeUpkeep, .. }
                )))
            })
        })
}

/// Whether the cost pays the mana cost of an object that has none, or of no object: having no mana cost is an unpayable
/// cost (CR 202.1b, 118.6), so a token creature can't be kept by paying "that creature's mana cost" (Tariff).
fn r6105_unpayable(cx: &Cx<'_>, cost: &Cost) -> Result<bool, ResolveError> {
    for item in &cost.0 {
        if let CostItem::ManaCostOf(of) = item {
            let state = cx.state();
            let costed = cx
                .scope
                .objects(of)?
                .into_iter()
                .find_map(|named| state.object(named.id))
                .is_some_and(|object| object.mana_cost().is_some());
            if !costed {
                return Ok(true);
            }
        }
    }
    Ok(false)
}

/// The cost with the life or energy of a counted amount ("pay that much life", "pay X life, where X is ...", "pay an
/// amount of {E} equal to ..."), the cards of a counted
/// draw ("you may draw cards equal to its power") and the cards of a counted
/// discard ("discard your hand") or exile from a graveyard ("exiles all cards from their graveyard") counted as the
/// effect resolves (CR 119.4, CR 608.2h), as is the damage of "unless they have ~ deal that much damage to them"; a negative
/// count pays nothing.
pub(super) fn c6_eg_counted(cx: &Cx<'_>, cost: &Cost) -> Result<Cost, ResolveError> {
    let mut counted = cost.clone();
    for item in &mut counted.0 {
        if let CostItem::ManaCostOf(of) = item {
            let state = cx.state();
            let mana = cx
                .scope
                .objects(of)?
                .into_iter()
                .find_map(|named| state.object(named.id))
                .and_then(|object| object.mana_cost().cloned())
                .unwrap_or(ManaCost::ZERO);
            *item = CostItem::Mana(mtg_cards::mana::ManaCostX::new(0, mana));
            continue;
        }
        // "{X}, where X is your life total": generic mana of the number counted now.
        if let CostItem::GenericOf(amount) = item {
            let count = cx.scope.amount(amount)?.clamp(0, i64::from(u32::MAX));
            let generic =
                mtg_core::mana::ManaCost::from_symbols([mtg_core::mana::ManaSymbol::Generic(
                    u32::try_from(count).unwrap_or(u32::MAX),
                )]);
            *item = CostItem::Mana(mtg_cards::mana::ManaCostX::new(0, generic));
            continue;
        }
        if let CostItem::Discard { count: amount, .. }
        | CostItem::ExileFromGraveyard { count: amount, .. } = item
            && !matches!(amount, Amount::Fixed(_) | Amount::X)
        {
            let count = cx.scope.amount(amount)?.clamp(0, i64::from(i32::MAX));
            *amount = Amount::Fixed(i32::try_from(count).unwrap_or(i32::MAX));
            continue;
        }
        if let CostItem::PayLife(amount)
        | CostItem::PayEnergy(amount)
        | CostItem::Draw(amount)
        | CostItem::DamageToYou(amount) = item
            && !matches!(amount, Amount::Fixed(_) | Amount::X)
        {
            let count = cx.scope.amount(amount)?.clamp(0, i64::from(i32::MAX));
            *amount = Amount::Fixed(i32::try_from(count).unwrap_or(i32::MAX));
        }
    }
    Ok(counted)
}

/// The cost paid `times` times at once: the mana repeated so that it adds up, and the number of life, energy, counters
/// and objects every other part takes multiplied, so that the whole of it is asked, checked and paid as one part (two
/// parts of 1 life would each look payable with 1 life).
pub(super) fn repeated(cost: &Cost, times: usize) -> Cost {
    let factor = i32::try_from(times).unwrap_or(i32::MAX);
    let times_over = |amount: &Amount| match amount {
        Amount::Fixed(number) => Amount::Fixed(number.saturating_mul(factor)),
        other => other.clone(),
    };
    Cost(
        cost.0
            .iter()
            .flat_map(|item| match item {
                CostItem::Mana(_) => vec![item.clone(); times],
                CostItem::PayLife(amount) => vec![CostItem::PayLife(times_over(amount))],
                CostItem::PayEnergy(amount) => vec![CostItem::PayEnergy(times_over(amount))],
                CostItem::SpendCounters { counter, count } => vec![CostItem::SpendCounters {
                    counter: counter.clone(),
                    count: times_over(count),
                }],
                // The library and the hand must hold the cards of every payment at once.
                CostItem::Draw(amount) => vec![CostItem::Draw(times_over(amount))],
                // Each payment takes the cards under the ones before it: one part of the cards of every payment, else
                // each part would take the same top card (cumulative upkeep with two age counters).
                CostItem::ExileTop(amount) => vec![CostItem::ExileTop(times_over(amount))],
                CostItem::Mill(amount) => vec![CostItem::Mill(times_over(amount))],
                CostItem::DiscardRandom(amount) => {
                    vec![CostItem::DiscardRandom(times_over(amount))]
                }
                CostItem::RemoveCounters {
                    counter,
                    count,
                    from,
                } => vec![CostItem::RemoveCounters {
                    counter: counter.clone(),
                    count: times_over(count),
                    from: from.clone(),
                }],
                CostItem::Sacrifice { filter, count } => vec![CostItem::Sacrifice {
                    filter: filter.clone(),
                    count: times_over(count),
                }],
                CostItem::Discard { count, filter } => vec![CostItem::Discard {
                    count: times_over(count),
                    filter: filter.clone(),
                }],
                CostItem::ExileFromGraveyard {
                    filter,
                    count,
                    any_player,
                } => {
                    vec![CostItem::ExileFromGraveyard {
                        filter: filter.clone(),
                        any_player: *any_player,
                        count: times_over(count),
                    }]
                }
                CostItem::ExileFromHand { filter, count } => vec![CostItem::ExileFromHand {
                    filter: filter.clone(),
                    count: times_over(count),
                }],
                CostItem::ReturnToHand { filter, count } => vec![CostItem::ReturnToHand {
                    filter: filter.clone(),
                    count: times_over(count),
                }],
                CostItem::ExilePermanents { filter, count } => vec![CostItem::ExilePermanents {
                    filter: filter.clone(),
                    count: times_over(count),
                }],
                CostItem::TapPermanents { filter, count } => vec![CostItem::TapPermanents {
                    filter: filter.clone(),
                    count: times_over(count),
                }],
                // These are refused by `price_of` however often they are repeated.
                other => vec![other.clone(); times],
            })
            .collect(),
    )
}

pub(super) fn unexpected(answer: &Choice, player: PlayerId) -> ResolveError {
    ResolveError::Invalid(format!(
        "{answer:?} is no answer to the payment put to {player:?}"
    ))
}

/// The name of the payment that loses the source.
fn leaving_name(leaves: Leaves) -> &'static str {
    match leaves {
        Leaves::Exiled => "Effect.Pay.ExileSelf",
        Leaves::Discarded => "Effect.Pay.DiscardSelf",
        Leaves::Sacrificed | Leaves::Stays => "Effect.Pay.SacrificeSelf",
    }
}

/// Whether the source is where the payment takes it from and no rule keeps it there: a sacrifice takes a permanent of
/// the payer's from the battlefield, an exile takes the source from the zone it is in.
fn source_may_leave(cx: &Cx<'_>, player: PlayerId, leaves: Leaves) -> bool {
    let (state, source) = (cx.state(), cx.scope.source);
    let Some(object) = state.object(source.id) else {
        return leaves == Leaves::Stays;
    };
    // A source that changed zones is a new object (CR 400.7) that no payment of this ability can take, unless its own
    // event moved it: "when this creature dies, you may exile it" exiles the card in the graveyard (CR 400.7e).
    if leaves != Leaves::Stays
        && object.counter() != source.counter
        && !(leaves == Leaves::Exiled && cx.scope.cls2_found_again(source).is_some())
    {
        return false;
    }
    let source = source.id;
    match leaves {
        Leaves::Stays => true,
        Leaves::Sacrificed => {
            object.zone() == Zone::Battlefield
                && crate::characteristics::controller_of_object(state, object) == player
                && crate::prohibit::may_sacrifice(state, player, source)
        }
        Leaves::Exiled => crate::prohibit::may_exile(state, source),
        Leaves::Discarded => false,
    }
}

/// The move of the source that the payment makes, after its other parts.
fn source_leaves(state: &GameState, source: ObjectId, leaves: Leaves) -> Option<Event> {
    let object = state.object(source)?;
    match leaves {
        Leaves::Sacrificed => Some(Event::ZoneChanged {
            object: source,
            from: Zone::Battlefield,
            to: Zone::Graveyard(object.owner()),
            cause: ZoneCause::Sacrificed,
        }),
        Leaves::Exiled => Some(Event::ZoneChanged {
            object: source,
            from: object.zone(),
            to: Zone::Exile,
            cause: ZoneCause::Exiled,
        }),
        Leaves::Stays | Leaves::Discarded => None,
    }
}

/// The price of a cost an effect asks for: mana, with the `{X}` the payer announces once they say yes, and the parts the
/// engine pays (life, counters removed from the source, energy, objects picked). A cost that loses the source, taps it or
/// has a part that counts X is refused by name.
pub(super) fn price_of(cost: &Cost) -> Result<Price, ResolveError> {
    let mut price = Price::helped(cost).map_err(ResolveError::Unsupported)?;
    price.pays = crate::r4707_pay_costs::PaysFor::Effect;
    // Only an activated ability untaps its source as a cost.
    if price.untap {
        return Err(ResolveError::Unsupported("Cost.Untap"));
    }
    match price.leaves {
        // A resolution has no hand to discard the source from.
        Leaves::Discarded => return Err(ResolveError::Unsupported("Effect.Pay.DiscardSelf")),
        Leaves::Sacrificed | Leaves::Exiled | Leaves::Stays => {}
    }
    // Energy, life, counters from among permanents and evidence are the parts whose X is announced with a payment an
    // effect asks for ("pay any amount of life", "remove any number of +1/+1 counters from among creatures you control",
    // "you may collect evidence X").
    if price.parts.iter().any(|part| {
        part.is_counted()
            && !part.is_counted_energy()
            && !part.is_counted_life()
            && !part.r4710_is_counted_among()
            && !part.r6702_is_counted_evidence()
    }) {
        return Err(ResolveError::Unsupported("Effect.Pay.X.Parts"));
    }
    if price.tap || (price.mana.is_none() && price.parts.is_empty() && !price.moves_source()) {
        return Err(ResolveError::Invalid(
            "a payment is mana, life, counters, energy or objects picked".into(),
        ));
    }
    Ok(price)
}

/// Whether the player has the mana, the life, the counters, the energy and the objects for `price`: the mana floating or
/// from the permanents they may tap, other than the ones the other parts take.
pub(super) fn can_pay(cx: &Cx<'_>, player: PlayerId, price: &Price) -> bool {
    let state = cx.state();
    if !source_may_leave(cx, player, price.leaves) {
        return false;
    }
    // "Spells and abilities your opponents control can't cause you to sacrifice permanents": not as a price either.
    if price.ce6_sacrifices() && crate::rules::ep24_spared_sacrifice(state, player, cx.controller())
    {
        return false;
    }
    let Some(claimed) = price.claimed(state, player, cx.scope.source.id) else {
        return false;
    };
    let promised = cx.resolving.cle2_passes.life_promised(player);
    let left = |seat: &crate::player::Player| {
        i64::from(seat.life()) - i64::from(promised) - i64::from(price.life())
    };
    if promised > 0 && price.life() > 0 && state.player(player).is_none_or(|seat| left(seat) < 0) {
        return false;
    }
    state.player(player).is_some_and(|seat| {
        price.mana.as_ref().is_none_or(|mana| {
            let mana = &crate::rules::ep24_life_for_mana(state, player, mana.clone());
            let mut sources = mana_options(state, player);
            crate::mana_takes::leave(&mut sources, &claimed);
            reserve_energy(&mut sources, price.energy());
            let life = seat
                .life()
                .saturating_sub(i32::try_from(price.life()).unwrap_or(i32::MAX));
            can_afford_with(
                mana,
                seat.mana(),
                &sources,
                waterbend_help(state, player, cx.scope.source.id, price, &claimed).help(),
                life,
                &r5512_spend(cx).r111_by(state, player),
            )
        })
    })
}

/// "Pay {2}?", "Pay {X}{R}?", "Pay 2 life?", "Discard a card?": the parts of the cost as a card says them, with No the
/// only answer when the player cannot pay it with the least X the cost allows (`floor`, 0 unless "one or more").
fn question(cx: &Cx<'_>, player: PlayerId, price: &Price, floor: u32) -> Decision {
    Decision {
        player,
        kind: DecisionKind::YesNo(YesNoOptions {
            only_no: !can_pay(cx, player, &w6c_pay_x::at(price, floor)),
            unseen: needs_hand(cx, player, price),
            ..YesNoOptions::new(cx.scope.source.id, wording::pay(&said(price)))
        }),
    }
}

/// Whether what a player can pay depends on a card in their hand: a discard, a reveal or an exile from the hand, in the
/// cost or in a mana source they would use, which may itself be a card of the hand (a Spirit Guide).
fn needs_hand(cx: &Cx<'_>, player: PlayerId, price: &Price) -> bool {
    fn hand(part: &Part) -> bool {
        match part {
            Part::Pick(pick) => matches!(pick.kind, Kind::Discard | Kind::ExileHand | Kind::Reveal),
            Part::X(inner) => hand(inner),
            _ => false,
        }
    }
    price.parts.iter().any(hand)
        || mana_options(cx.state(), player)
            .iter()
            .any(|option| option.exile || option.takes.iter().any(|take| take.exile))
}

/// What the cost asks, part by part: "Pay {1}", "Pay 2 life", "Discard a card".
pub(super) fn said(price: &Price) -> Vec<String> {
    price
        .mana
        .iter()
        .map(|mana| w6c_pay_x::mana_text(mana, price.x))
        .chain(price.parts.iter().map(Part::text))
        .chain(match price.leaves {
            Leaves::Sacrificed => Some("Sacrifice this permanent".to_owned()),
            Leaves::Exiled => Some("Exile this".to_owned()),
            Leaves::Stays | Leaves::Discarded => None,
        })
        .collect()
}

/// Where a player who said yes stands.
pub(super) enum Settled {
    /// The next question: which objects to take, or the payment of the mana.
    Ask(Decision),
    /// Everything is paid, with these events; the objects the parts took.
    Paid(Vec<Event>, Vec<ObjectId>),
}

/// The payment of the mana and the picks of the parts of a player who said yes, read from the journal in the order
/// they were asked. The mana comes first (the costs are paid in any order, CR 601.2h), from the sources the parts would
/// leave ([`Price::claimed`]): a pick then never takes what the mana needs (CR 118.3), and the taps and sacrifices of
/// the payment never change a pick already asked.
pub(super) fn settle<'a>(
    cx: &Cx<'_>,
    player: PlayerId,
    price: &Price,
    journal: &mut Peekable<impl Iterator<Item = &'a (PlayerId, Choice)>>,
) -> Result<Settled, ResolveError> {
    let state = cx.state();
    let source = cx.scope.source.id;
    if price.mana.is_some() {
        match journal.next_if(|entry| entry.0 == player) {
            Some((_, Choice::YesNo(true))) => {}
            None => {
                let claimed = price.claimed(state, player, source).unwrap_or_default();
                return payment(cx, player, price, &claimed).map(Settled::Ask);
            }
            Some((_, other)) => return Err(unexpected(other, player)),
        }
    }
    let mut taken: Vec<Vec<ObjectId>> = Vec::new();
    for part in &price.parts {
        let Part::Pick(pick) = part else { continue };
        let barred = price.barred(part, source, &taken);
        let mut candidates = pick.candidates(&Payer {
            state,
            player,
            source,
            barred: &barred,
            granter: price.granter,
            pays: crate::r4707_pay_costs::PaysFor::Effect,
        });
        price.keep_for_later((state, player, source), part, &taken, &mut candidates);
        // Too few cards, or too little power or mana value among them (a pick by total).
        if pick.short(state, &candidates) {
            return Err(ResolveError::Invalid(format!(
                "{player:?} said yes to a cost they cannot pay"
            )));
        }
        // Nothing to choose between: the part takes what there is.
        if let Some(all) = pick.unasked(state, &candidates) {
            taken.push(all);
            continue;
        }
        match journal.next_if(|entry| entry.0 == player) {
            Some((_, Choice::Cards(cards))) => {
                // Refused like the same pick of an announced cost (`Pending::check_picked`).
                if let Some(illegal) = pick.weak(state, cards) {
                    return Err(ResolveError::Illegal(illegal));
                }
                taken.push(cards.clone());
            }
            None => {
                let (min, max) = pick.bounds(state, &candidates);
                let groups = pick.r4709_groups(state, &candidates);
                let total = pick.r6702_cards_total(state, &candidates);
                return Ok(Settled::Ask(Decision {
                    player,
                    kind: DecisionKind::ChooseCards(CardsOptions {
                        one_per_name: false,
                        source,
                        from: candidates,
                        min,
                        max,
                        text: pick.text(),
                        can_cancel: false,
                        total,
                        groups,
                        kinds: Vec::new(),
                        targeted: Box::default(),
                    }),
                }));
            }
            Some((_, other)) => return Err(unexpected(other, player)),
        }
    }
    let counters = match counters_among(cx, player, price, &taken, journal)? {
        Ok(counters) => counters,
        Err(question) => return Ok(Settled::Ask(question)),
    };
    let mut chosen = Chosen::new(&[], &counters);
    let took: Vec<ObjectId> = taken.iter().flatten().copied().collect();
    let mut picks = taken.iter();
    let mut events = Vec::new();
    for part in &price.parts {
        let picked = if matches!(part, Part::Pick(_)) {
            picks.next().map_or(&[][..], Vec::as_slice)
        } else {
            &[]
        };
        events.extend(part.w2f_events(state, (player, source), picked, &mut chosen));
    }
    events.extend(source_leaves(state, source, price.leaves));
    // Paying a waterbend cost is waterbending, however it was paid.
    if price.has_waterbend() {
        events.push(Event::Bent {
            player,
            element: crate::events::Bending::Water,
        });
    }
    Ok(Settled::Paid(events, took))
}

/// The counters each part that removes some from among several permanents takes, read from the journal, or the question
/// for the next one that can take them in more than one way.
fn counters_among<'a>(
    cx: &Cx<'_>,
    player: PlayerId,
    price: &Price,
    taken: &[Vec<ObjectId>],
    journal: &mut Peekable<impl Iterator<Item = &'a (PlayerId, Choice)>>,
) -> Result<Result<Vec<Vec<CountersOn>>, Decision>, ResolveError> {
    let source = cx.scope.source.id;
    let mut counters = Vec::new();
    for part in &price.parts {
        let barred = price.barred(part, source, taken);
        let Some((total, from, text)) = part.among(&Payer {
            state: cx.state(),
            player,
            source,
            barred: &barred,
            granter: price.granter,
            pays: crate::r4707_pay_costs::PaysFor::Effect,
        }) else {
            continue;
        };
        let options = CountersOptions {
            source,
            total,
            from,
            text,
            can_cancel: false,
        };
        if let Some(only) = options.only() {
            counters.push(only);
            continue;
        }
        match journal.next_if(|entry| entry.0 == player) {
            Some((_, Choice::Counters(chosen))) => counters.push(chosen.clone()),
            None => {
                return Ok(Err(Decision {
                    player,
                    kind: DecisionKind::RemoveCounters(options),
                }));
            }
            Some((_, other)) => return Err(unexpected(other, player)),
        }
    }
    Ok(Ok(counters))
}

/// The payment decision of a player who said yes: no way back, since saying no was the way out. The permanents the other
/// parts would take (`claimed`) are not offered to tap, and the life they pay is not there to spend.
fn payment(
    cx: &Cx<'_>,
    player: PlayerId,
    price: &Price,
    claimed: &[ObjectId],
) -> Result<Decision, ResolveError> {
    let state = cx.state();
    let mana = price.mana.clone().unwrap_or(ManaCost::ZERO);
    let mut sources = mana_options(state, player);
    crate::mana_takes::leave(&mut sources, claimed);
    reserve_energy(&mut sources, price.energy());
    payment_decision(
        state,
        player,
        cx.scope.source.id,
        mana,
        sources,
        waterbend_help(state, player, cx.scope.source.id, price, claimed),
        r5512_spend(cx).r111_by(state, player),
        false,
        price.life(),
    )
    .map(|options| Decision {
        player,
        kind: DecisionKind::PayMana(options),
    })
    .ok_or_else(|| ResolveError::Invalid(format!("{player:?} is not in the game")))
}

#[cfg(test)]
mod tests {
    //! Goal: a payment asks the players it names in turn order "Pay {2}?" until one says yes and then for the payment itself (no way back), asks a player who cannot pay in the same words with No as the only answer (for every kind of mana cost: generic, coloured, hybrid, Phyrexian, floating, tapped and wrong-coloured sources, and a source in the hand, which keeps that No asked), skips a player who left the game, enters the paid effects once a payment is logged and the unpaid ones when nobody paid, reads a player's answers back from the journal (paying spends what could pay), refuses answers it did not ask for, asks a player who pays a cost with {X} for X from 0 to the most they can pay and binds the X paid, and refuses by name a cost the effect cannot ask (discarding the source, tapping it, a part that counts X).
    use std::sync::Arc;

    use mtg_cards::CardDefinition;
    use mtg_core::color::Color;
    use mtg_core::mana::ManaType;
    use rstest::rstest;

    use super::*;
    use crate::decision::PayOptions;
    use crate::events::Event;
    use crate::fixtures::{creature, state};
    use crate::fold::apply_event;
    use crate::player::LossReason;
    use crate::resolve::{Resolving, Scope};
    use crate::state::GameState;
    use crate::zones::Zone;

    const ME: PlayerId = PlayerId(0);

    fn forest() -> Arc<CardDefinition> {
        Arc::new(CardDefinition::basic_land(Some(Color::Green)))
    }

    /// Seat 0 controls the source and the first of `lands` Forests; seat `n` the `lands[n]`th.
    fn game(lands: &[usize]) -> GameState {
        let battlefield = |seat: usize, extra: Vec<Arc<CardDefinition>>| {
            let mut cards = vec![forest(); lands[seat]];
            cards.extend(extra);
            cards
        };
        let mut battlefields = vec![battlefield(0, vec![creature("Source", 1, 1)])];
        battlefields.extend((1..lands.len()).map(|seat| battlefield(seat, Vec::new())));
        state(vec![Vec::new(); lands.len()], battlefields)
    }

    fn effect(json: &str) -> Effect {
        serde_json::from_str(json).unwrap()
    }

    fn pay(who: &str, cost: &str) -> Effect {
        effect(&format!(
            r#"{{"Pay":{{"who":{who},"cost":{cost},"paid":[{{"Draw":{{}}}}],"unpaid":[{{"Draw":{{}}}}]}}}}"#
        ))
    }

    fn run_with(
        game: &GameState,
        journal: &[(usize, bool)],
        effect: &Effect,
    ) -> Result<Run, ResolveError> {
        let journal = journal
            .iter()
            .map(|(seat, yes)| (PlayerId::from_index(*seat), Choice::YesNo(*yes)))
            .collect();
        run_journal(game, journal, effect)
    }

    fn run_journal(
        game: &GameState,
        journal: Vec<(PlayerId, Choice)>,
        effect: &Effect,
    ) -> Result<Run, ResolveError> {
        let source = game
            .zone(Zone::Battlefield)
            .iter()
            .filter_map(|id| game.object(*id))
            .find(|o| o.card().name == "Source")
            .unwrap();
        let resolving = Resolving {
            journal,
            ..Resolving::begin(source.id())
        };
        let cx = Cx {
            scope: Scope::announcing(game, ME, source.reference()),
            resolving: &resolving,
        };
        run(&cx, effect)
    }

    /// What the effect leaves: who is asked what, or where the resolution goes next.
    #[derive(Debug, PartialEq, Eq)]
    enum Said {
        Asks(usize, String),
        /// Asked in the same words, but No is the only answer.
        Declines(usize, String),
        Pays(usize, String, bool),
        Goes(Next),
    }

    fn said(run: Result<Run, ResolveError>) -> Said {
        match run.unwrap() {
            Run::Ask(Decision {
                player,
                kind: DecisionKind::YesNo(options),
            }) if options.only_no => Said::Declines(player.index(), options.text),
            Run::Ask(Decision {
                player,
                kind: DecisionKind::YesNo(options),
            }) => Said::Asks(player.index(), options.text),
            Run::Ask(Decision {
                player,
                kind: DecisionKind::PayMana(options),
            }) => Said::Pays(player.index(), options.cost.to_string(), options.can_cancel),
            Run::Ask(other) => panic!("unexpected question {other:?}"),
            Run::Cast(cast) => panic!("unexpected cast {cast:?}"),
            Run::Done {
                events,
                bound,
                snapshots,
                next,
            } => {
                assert!(events.is_empty() && bound.is_empty() && snapshots.is_empty());
                Said::Goes(next)
            }
        }
    }

    const PAID: Said = Said::Goes(Next::Enter(0));
    const UNPAID: Said = Said::Goes(Next::Enter(1));

    fn asks(seat: usize) -> Said {
        Said::Asks(seat, "Pay {2}?".into())
    }

    fn cannot(seat: usize) -> Said {
        Said::Declines(seat, "Pay {2}?".into())
    }

    #[test]
    fn the_player_is_asked_in_the_words_of_the_card_and_then_for_the_payment_without_a_way_back() {
        let game = game(&[2, 0]);
        let pay = pay(r#""You""#, r#""{2}""#);
        assert_eq!(said(run_with(&game, &[], &pay)), asks(0));
        assert_eq!(
            said(run_with(&game, &[(0, true)], &pay)),
            Said::Pays(0, "{2}".into(), false)
        );
    }

    #[test]
    fn the_payment_decision_offers_the_sources_of_the_payer_for_the_source_of_the_effect() {
        let game = game(&[2, 0]);
        let Ok(Run::Ask(Decision {
            kind: DecisionKind::PayMana(options),
            ..
        })) = run_with(&game, &[(0, true)], &pay(r#""You""#, r#""{2}""#))
        else {
            panic!("a payment was expected");
        };
        let PayOptions {
            spell,
            sources,
            auto_available,
            can_cancel,
            ..
        } = options;
        assert_eq!(game.object(spell).unwrap().card().name, "Source");
        assert_eq!(sources.len(), 2);
        assert!(auto_available && !can_cancel);
    }

    #[rstest]
    #[case::no(&[(0, false)], UNPAID)]
    #[case::paid(&[(0, true), (0, true)], PAID)]
    fn the_answers_decide_which_effects_follow(
        #[case] given: &[(usize, bool)],
        #[case] said_: Said,
    ) {
        // The payment spent the lands, so the player could not pay again: the answers are read first.
        let game = game(&[0, 0]);
        assert_eq!(
            said(run_with(&game, given, &pay(r#""You""#, r#""{2}""#))),
            said_
        );
    }

    #[rstest]
    #[case::no(&[(1, false)], UNPAID)]
    #[case::paid(&[(1, true), (1, true)], PAID)]
    fn answers_of_a_player_the_effect_no_longer_names_are_still_read(
        #[case] given: &[(usize, bool)],
        #[case] said_: Said,
    ) {
        // "Unless its controller pays": the payment sacrificed the target, so nobody is named any more, but the
        // controller's answers were given and are read, not refused as unasked.
        let game = game(&[0, 0]);
        let who = r#"{"ControllerOf":{"Target":0}}"#;
        assert_eq!(said(run_with(&game, given, &pay(who, r#""{2}""#))), said_);
    }

    /// What seat 0 has to pay with: untapped Forests, Forests that are tapped, green mana floating and life lost.
    #[derive(Clone, Copy)]
    struct Means {
        untapped: usize,
        tapped: usize,
        floating: u32,
        life_lost: u32,
    }

    const NOTHING: Means = Means {
        untapped: 0,
        tapped: 0,
        floating: 0,
        life_lost: 0,
    };

    fn means(means: Means) -> GameState {
        let mut game = game(&[means.untapped + means.tapped, 0]);
        let lands: Vec<_> = game
            .zone(Zone::Battlefield)
            .iter()
            .copied()
            .filter(|id| game.object(*id).unwrap().card().name == "Forest")
            .collect();
        let events = lands
            .into_iter()
            .skip(means.untapped)
            .map(|object| Event::PermanentTapped { object })
            .chain((0..means.floating).map(|_| Event::ManaAdded {
                player: ME,
                mana: ManaType::Green,
                source: None,
                only: Vec::new(),
                lasts: mtg_cards::spend::ManaLasts::Step,
            }))
            .chain((means.life_lost > 0).then_some(Event::LifeLost {
                player: ME,
                amount: means.life_lost,
            }));
        for event in events {
            apply_event(&mut game, &event).unwrap();
        }
        game
    }

    #[rstest]
    // Generic mana: lands, floating mana, or both.
    #[case::two_lands_for_two("{2}", Means { untapped: 2, ..NOTHING }, true)]
    #[case::one_land_for_two("{2}", Means { untapped: 1, ..NOTHING }, false)]
    #[case::no_land_for_two("{2}", NOTHING, false)]
    #[case::floating_mana_pays("{2}", Means { floating: 2, ..NOTHING }, true)]
    #[case::a_land_and_floating_mana_pay("{2}", Means { untapped: 1, floating: 1, ..NOTHING }, true)]
    #[case::too_little_of_both("{3}", Means { untapped: 1, floating: 1, ..NOTHING }, false)]
    // Coloured mana: the colour is needed.
    #[case::the_colour_from_lands("{G}{G}", Means { untapped: 2, ..NOTHING }, true)]
    #[case::the_colour_floating("{G}", Means { floating: 1, ..NOTHING }, true)]
    #[case::the_wrong_colour("{R}", Means { untapped: 2, ..NOTHING }, false)]
    #[case::generic_met_but_not_the_colour("{1}{R}", Means { untapped: 2, ..NOTHING }, false)]
    // Lands that are tapped make nothing.
    #[case::only_tapped_lands("{1}", Means { tapped: 2, ..NOTHING }, false)]
    #[case::a_tapped_land_beside_an_untapped_one("{2}", Means { untapped: 1, tapped: 1, ..NOTHING }, false)]
    // Hybrid: either colour, or two generic.
    #[case::hybrid_with_one_of_its_colours("{R/G}", Means { untapped: 1, ..NOTHING }, true)]
    #[case::hybrid_with_neither_colour("{R/W}", Means { untapped: 2, ..NOTHING }, false)]
    #[case::two_generic_for_a_hybrid_symbol("{2/R}", Means { untapped: 2, ..NOTHING }, true)]
    #[case::one_land_for_a_two_generic_hybrid_symbol("{2/R}", Means { untapped: 1, ..NOTHING }, false)]
    // Phyrexian: the colour or two life, and a payment may take a player to 0 life (CR 119.4).
    #[case::phyrexian_with_the_colour("{G/P}", Means { untapped: 1, ..NOTHING }, true)]
    #[case::phyrexian_with_life("{R/P}", NOTHING, true)]
    #[case::phyrexian_with_exactly_the_life("{R/P}", Means { life_lost: 18, ..NOTHING }, true)]
    #[case::phyrexian_with_too_little_life("{R/P}", Means { life_lost: 19, ..NOTHING }, false)]
    #[case::two_phyrexian_symbols_with_the_life("{R/P}{R/P}", Means { life_lost: 16, ..NOTHING }, true)]
    #[case::two_phyrexian_symbols_one_life_short("{R/P}{R/P}", Means { life_lost: 17, ..NOTHING }, false)]
    #[case::phyrexian_with_a_land_and_life_for_the_rest("{R/P}{G/P}", Means { untapped: 1, life_lost: 18, ..NOTHING }, true)]
    fn a_player_who_cannot_pay_is_asked_the_same_question_with_no_the_only_answer(
        #[case] cost: &str,
        #[case] having: Means,
        #[case] can_pay: bool,
    ) {
        let game = means(having);
        let text = format!("Pay {cost}?");
        let expected = if can_pay {
            Said::Asks(0, text)
        } else {
            Said::Declines(0, text)
        };
        let effect = pay(r#""You""#, &format!(r#""{cost}""#));
        assert_eq!(said(run_with(&game, &[], &effect)), expected);
    }

    #[rstest]
    #[case::can_pay(Means { untapped: 2, ..NOTHING }, false)]
    #[case::cannot_pay(NOTHING, true)]
    fn the_source_and_the_words_are_the_same_whether_or_not_the_player_can_pay(
        #[case] having: Means,
        #[case] only_no: bool,
    ) {
        let game = means(having);
        let Ok(Run::Ask(Decision { player, kind })) =
            run_with(&game, &[], &pay(r#""You""#, r#""{2}""#))
        else {
            panic!("the player is asked");
        };
        assert_eq!(player, ME);
        let DecisionKind::YesNo(options) = kind else {
            panic!("a yes-or-no question is asked");
        };
        let source = game
            .zone(Zone::Battlefield)
            .iter()
            .find(|id| game.object(**id).unwrap().card().name == "Source")
            .unwrap();
        assert_eq!(options.source, *source);
        assert_eq!(options.text, "Pay {2}?");
        assert_eq!(options.only_no, only_no);
    }

    #[rstest]
    #[case::mana(r#""{2}""#, false)]
    #[case::life(r#"[{"PayLife":2}]"#, false)]
    #[case::discard(r#"[{"Discard":{"count":1}}]"#, true)]
    fn a_payment_that_needs_a_card_from_the_hand_is_marked_unseen(
        #[case] cost: &str,
        #[case] unseen: bool,
    ) {
        let game = means(NOTHING);
        let Ok(Run::Ask(Decision {
            kind: DecisionKind::YesNo(options),
            ..
        })) = run_with(&game, &[], &pay(r#""You""#, cost))
        else {
            panic!("the player is asked");
        };
        assert_eq!(options.unseen, unseen);
    }

    /// Seat 0 controls the source and `lands` Forests and holds `guides` Spirit Guides.
    fn guided(lands: usize, guides: usize) -> GameState {
        let rules: mtg_cards::ability::Ability = serde_json::from_str(
            r#"{"Activated":{"from":"Hand","cost":["ExileSelf"],"effects":[{"AddMana":{"mana":{"Fixed":["Red"]}}}]}}"#,
        )
        .unwrap();
        let guide = Arc::new(CardDefinition::new("Guide").with_rules(rules));
        let mut battlefield = vec![forest(); lands];
        battlefield.push(creature("Source", 1, 1));
        state(
            vec![vec![guide; guides], Vec::new()],
            vec![battlefield, Vec::new()],
        )
    }

    #[rstest]
    #[case::hand_source(0, 1, r#""{R}""#, false, true)]
    #[case::battlefield_source(1, 0, r#""{1}""#, false, false)]
    #[case::both(1, 1, r#""{1}{R}""#, false, true)]
    #[case::declined_with_a_guide(1, 1, r#""{3}""#, true, true)]
    #[case::declined_without_one(1, 0, r#""{3}""#, true, false)]
    fn a_mana_source_in_the_hand_counts_and_keeps_an_unpayable_no_asked(
        #[case] lands: usize,
        #[case] guides: usize,
        #[case] cost: &str,
        #[case] only_no: bool,
        #[case] unseen: bool,
    ) {
        let game = guided(lands, guides);
        let Ok(Run::Ask(Decision {
            kind: DecisionKind::YesNo(options),
            ..
        })) = run_with(&game, &[], &pay(r#""You""#, cost))
        else {
            panic!("the player is asked");
        };
        assert_eq!((options.only_no, options.unseen), (only_no, unseen));
        let sole = crate::choose::sole_answer(
            &game,
            &Decision {
                player: ME,
                kind: DecisionKind::YesNo(options),
            },
        );
        assert_eq!(
            sole.is_some(),
            only_no && !unseen,
            "declined without asking"
        );
    }

    /// [`guided`] with a Cadaverous Bloom (exile a card from your hand: add {B}{B} or {G}{G}) in play beside no land.
    fn bloomed(guides: usize, others: usize) -> GameState {
        let guide: mtg_cards::ability::Ability = serde_json::from_str(
            r#"{"Activated":{"from":"Hand","cost":["ExileSelf"],"effects":[{"AddMana":{"mana":{"Fixed":["Red"]}}}]}}"#,
        )
        .unwrap();
        let bloom: mtg_cards::ability::Ability = serde_json::from_str(
            r#"{"Activated":{"cost":[{"ExileFromHand":{"filter":[]}}],"effects":[{"AddMana":{"mana":{"OneOfLists":[["Black","Black"],["Green","Green"]]}}}]}}"#,
        )
        .unwrap();
        let guide = Arc::new(CardDefinition::new("Guide").with_rules(guide));
        let bloom = Arc::new(CardDefinition::new("Bloom").with_rules(bloom));
        let mut hand = vec![guide; guides];
        hand.extend((0..others).map(|_| forest()));
        state(
            vec![hand, Vec::new()],
            vec![vec![bloom, creature("Source", 1, 1)], Vec::new()],
        )
    }

    #[rstest]
    #[case::the_guide_exiled_for_black(1, 0, r#""{B}{B}""#, false)]
    #[case::the_guide_cannot_also_add_red(1, 0, r#""{B}{B}{R}""#, true)]
    #[case::another_card_to_exile(1, 1, r#""{B}{B}{R}""#, false)]
    #[case::a_second_guide_to_exile(2, 0, r#""{B}{B}{R}""#, false)]
    #[case::two_uses_and_a_guide_need_three_cards(1, 1, r#""{B}{B}{B}{B}{R}""#, true)]
    #[case::two_guides_cannot_pay_two_uses_and_red(2, 0, r#""{B}{B}{B}{B}{R}""#, true)]
    fn a_hand_card_is_a_guide_or_the_card_a_bloom_exiles_never_both(
        #[case] guides: usize,
        #[case] others: usize,
        #[case] cost: &str,
        #[case] only_no: bool,
    ) {
        let game = bloomed(guides, others);
        let Ok(Run::Ask(Decision {
            kind: DecisionKind::YesNo(options),
            ..
        })) = run_with(&game, &[], &pay(r#""You""#, cost))
        else {
            panic!("the player is asked");
        };
        assert_eq!(options.only_no, only_no);
    }

    #[test]
    fn a_no_from_a_player_who_cannot_pay_leads_to_the_unpaid_effects() {
        let game = game(&[0, 0]);
        let effect = pay(r#""You""#, r#""{2}""#);
        assert_eq!(said(run_with(&game, &[], &effect)), cannot(0));
        assert_eq!(said(run_with(&game, &[(0, false)], &effect)), UNPAID);
    }

    #[rstest]
    #[case::none_is_a_cost_of_nothing("{1}", "0", 0, &[], Said::Asks(0, "Pay {0}?".into()))]
    #[case::none_of_a_cost_nobody_can_pay("{9}", "0", 0, &[], Said::Asks(0, "Pay {0}?".into()))]
    #[case::nothing_refused("{9}", "0", 0, &[(0, false)], UNPAID)]
    #[case::no_life("[{\"PayLife\":1}]", "0", 0, &[], Said::Asks(0, "Pay 0 life?".into()))]
    #[case::no_life_refused("[{\"PayLife\":1}]", "0", 0, &[(0, false)], UNPAID)]
    #[case::no_energy_refused("[{\"PayEnergy\":1}]", "0", 0, &[(0, false)], UNPAID)]
    #[case::none_of_another_cost_has_paid("[{\"ExileTop\":1}]", "0", 0, &[], PAID)]
    #[case::once("{1}", "1", 2, &[], Said::Asks(0, "Pay {1}?".into()))]
    #[case::twice("{1}", "2", 2, &[], Said::Asks(0, "Pay {2}?".into()))]
    #[case::three_times_with_two_lands("{1}", "3", 2, &[], Said::Declines(0, "Pay {3}?".into()))]
    #[case::two_colours_twice("{G}{1}", "2", 4, &[], Said::Asks(0, "Pay {2}{G}{G}?".into()))]
    #[case::life_twice("[{\"PayLife\":1}]", "2", 0, &[], Said::Asks(0, "Pay 2 life?".into()))]
    #[case::c6_eg_counted_life("[{\"PayLife\":{\"Life\":\"You\"}}]", "1", 0, &[], Said::Asks(0, "Pay 20 life?".into()))]
    #[case::c6_eg_counted_life_twice("[{\"PayLife\":{\"Life\":\"You\"}}]", "2", 0, &[], Said::Declines(0, "Pay 40 life?".into()))]
    #[case::yes_to_twice("{1}", "2", 2, &[(0, true)], Said::Pays(0, "{2}".into(), false))]
    #[case::paid_twice("{1}", "2", 2, &[(0, true), (0, true)], PAID)]
    #[case::declined("{1}", "2", 2, &[(0, false)], UNPAID)]
    fn a_cost_paid_several_times_is_asked_as_all_of_them_together_and_one_paid_no_times_as_zero(
        #[case] cost: &str,
        #[case] times: &str,
        #[case] lands: usize,
        #[case] given: &[(usize, bool)],
        #[case] said_: Said,
    ) {
        let cost = if cost.starts_with('[') {
            cost.to_owned()
        } else {
            format!("\"{cost}\"")
        };
        let effect = effect(&format!(
            r#"{{"Pay":{{"cost":{cost},"times":{times},"paid":[{{"Draw":{{}}}}],"unpaid":[{{"Draw":{{}}}}]}}}}"#
        ));
        let game = game(&[lands, 0]);
        assert_eq!(said(run_with(&game, given, &effect)), said_);
    }

    #[test]
    fn mana_paid_no_times_is_not_asked_about_when_a_refusal_does_nothing() {
        let effect = effect(r#"{"Pay":{"cost":"{1}","times":0,"paid":[{"Draw":{}}]}}"#);
        assert_eq!(said(run_with(&game(&[0, 0]), &[], &effect)), PAID);
    }

    #[rstest]
    #[case::one_life_once_with_one("1", 19, Said::Asks(0, "Pay 1 life?".into()))]
    #[case::one_life_twice_with_one("2", 19, Said::Declines(0, "Pay 2 life?".into()))]
    #[case::one_life_twice_with_two("2", 18, Said::Asks(0, "Pay 2 life?".into()))]
    #[case::one_life_three_times_with_two("3", 18, Said::Declines(0, "Pay 3 life?".into()))]
    fn a_cost_in_life_paid_several_times_is_payable_only_with_the_life_for_all_of_it(
        #[case] times: &str,
        #[case] life_lost: u32,
        #[case] said_: Said,
    ) {
        let effect = effect(&format!(
            r#"{{"Pay":{{"cost":[{{"PayLife":1}}],"times":{times},"paid":[{{"Draw":{{}}}}],"unpaid":[{{"Draw":{{}}}}]}}}}"#
        ));
        let game = means(Means {
            life_lost,
            ..NOTHING
        });
        assert_eq!(said(run_with(&game, &[], &effect)), said_);
    }

    #[rstest]
    #[case::the_first_is_asked(&[3, 3, 3, 3], &[], asks(1))]
    #[case::the_first_says_no(&[3, 3, 3, 3], &[(1, false)], asks(2))]
    #[case::two_say_no(&[3, 3, 3, 3], &[(1, false), (2, false)], asks(3))]
    #[case::all_say_no(&[3, 3, 3, 3], &[(1, false), (2, false), (3, false)], UNPAID)]
    #[case::the_second_pays(&[3, 3, 3, 3], &[(1, false), (2, true)], Said::Pays(2, "{2}".into(), false))]
    #[case::the_second_has_paid(&[3, 3, 3, 3], &[(1, false), (2, true), (2, true)], PAID)]
    #[case::the_first_pays_and_nobody_else_is_asked(&[3, 3, 3, 3], &[(1, true), (1, true)], PAID)]
    #[case::the_first_cannot_pay_and_is_asked_all_the_same(&[3, 0, 3, 3], &[], cannot(1))]
    #[case::the_next_is_asked_after_a_player_who_could_not_pay_said_no(&[3, 0, 3, 3], &[(1, false)], asks(2))]
    #[case::a_player_who_cannot_pay_is_asked_in_turn(&[3, 3, 0, 3], &[(1, false)], cannot(2))]
    #[case::and_the_one_after_him_is_asked_next(&[3, 3, 0, 3], &[(1, false), (2, false)], asks(3))]
    #[case::none_can_pay_and_all_are_asked(&[3, 0, 1, 1], &[], cannot(1))]
    #[case::none_can_pay_and_all_say_no(&[3, 0, 1, 1], &[(1, false), (2, false), (3, false)], UNPAID)]
    fn several_players_are_asked_in_turn_order_until_one_pays(
        #[case] lands: &[usize],
        #[case] given: &[(usize, bool)],
        #[case] said_: Said,
    ) {
        let game = game(lands);
        let opponents = pay(r#""Opponents""#, r#""{2}""#);
        assert_eq!(said(run_with(&game, given, &opponents)), said_);
    }

    #[test]
    fn a_player_who_left_the_game_is_not_asked_and_has_not_paid() {
        let mut game = game(&[0, 3, 3]);
        let opponents = pay(r#""Opponents""#, r#""{2}""#);
        assert_eq!(said(run_with(&game, &[], &opponents)), asks(1));
        apply_event(
            &mut game,
            &Event::PlayerLost {
                player: PlayerId(1),
                reason: LossReason::Conceded,
            },
        )
        .unwrap();
        assert_eq!(said(run_with(&game, &[], &opponents)), asks(2));
        // Said yes and left before paying: their answer is not read, the payment is not made and the next player is
        // asked; the answers of the others are read as before.
        assert_eq!(said(run_with(&game, &[(1, true)], &opponents)), asks(2));
        assert_eq!(
            said(run_with(&game, &[(1, true), (2, false)], &opponents)),
            UNPAID
        );
        assert_eq!(
            said(run_with(&game, &[(1, true), (2, true)], &opponents)),
            Said::Pays(2, "{2}".into(), false)
        );
    }

    #[test]
    fn nobody_is_asked_when_nobody_is_named() {
        // A target that was never chosen names nobody: nothing was paid.
        let game = game(&[3, 3]);
        assert_eq!(
            said(run_with(&game, &[], &pay(r#"{"Target":0}"#, r#""{2}""#))),
            UNPAID
        );
    }

    #[rstest]
    #[case::wrong_kind(vec![(ME, Choice::Number(1))])]
    #[case::a_no_with_a_payment(vec![(ME, Choice::YesNo(false)), (ME, Choice::YesNo(true))])]
    #[case::an_answer_after_the_payment(vec![(ME, Choice::YesNo(true)), (ME, Choice::YesNo(true)), (ME, Choice::YesNo(true))])]
    #[case::a_yes_then_another_kind(vec![(ME, Choice::YesNo(true)), (ME, Choice::Option(0))])]
    fn an_answer_to_a_question_that_was_not_asked_is_refused(
        #[case] journal: Vec<(PlayerId, Choice)>,
    ) {
        let game = game(&[2, 2]);
        let error = run_journal(&game, journal, &pay(r#""You""#, r#""{2}""#)).unwrap_err();
        assert!(matches!(error, ResolveError::Invalid(_)), "{error:?}");
    }

    #[test]
    fn an_answer_of_a_player_the_effect_does_not_name_is_refused() {
        // The player named said no, so the answer of the other seat answers nothing.
        let game = game(&[0, 2]);
        let journal = [(0, false), (1, true)];
        let error = run_with(&game, &journal, &pay(r#""You""#, r#""{2}""#)).unwrap_err();
        assert!(matches!(error, ResolveError::Invalid(_)), "{error:?}");
    }

    #[rstest]
    #[case::counted_mill(r#"[{"Mill":"X"}]"#, ResolveError::Unsupported("Effect.Pay.X.Parts"))]
    #[case::discarding_the_source(
        r#"["DiscardSelf"]"#,
        ResolveError::Unsupported("Effect.Pay.DiscardSelf")
    )]
    #[case::mana_and_discarding_the_source(
        r#"[{"Mana":"{2}"},"DiscardSelf"]"#,
        ResolveError::Unsupported("Effect.Pay.DiscardSelf")
    )]
    #[case::tapping(
        r#"[{"Mana":"{1}"},"Tap"]"#,
        ResolveError::Invalid(
            "a payment is mana, life, counters, energy or objects picked".into()
        )
    )]
    #[case::nothing("[]", ResolveError::Invalid(
            "a payment is mana, life, counters, energy or objects picked".into()
        ))]
    fn a_cost_the_effect_cannot_ask_is_refused_by_name(
        #[case] cost: &str,
        #[case] expected: ResolveError,
    ) {
        let game = game(&[2, 0]);
        let error = run_with(&game, &[], &pay(r#""You""#, cost)).unwrap_err();
        assert_eq!(error, expected);
    }

    #[test]
    fn another_effect_is_refused_by_name() {
        let game = game(&[0, 0]);
        let error = run_with(&game, &[], &effect(r#"{"Draw":{}}"#)).unwrap_err();
        assert_eq!(
            error,
            ResolveError::Invalid("the Pay primitive was given another effect".into())
        );
    }

    fn w6c_number(run: Result<Run, ResolveError>) -> (u32, Option<u32>) {
        match run.unwrap() {
            Run::Ask(Decision {
                kind: DecisionKind::ChooseNumber(options),
                ..
            }) => (options.min, options.max),
            other => panic!("a value of X was expected: {other:?}"),
        }
    }

    #[rstest]
    #[case::three_forests_x_and_green("{X}{G}", 3, "Pay {X}{G}?", 2)]
    #[case::three_forests_x_alone("{X}", 3, "Pay {X}?", 3)]
    #[case::two_x("{X}{X}", 5, "Pay {X}{X}?", 2)]
    #[case::only_the_green("{X}{G}", 1, "Pay {X}{G}?", 0)]
    fn w6c_a_payment_with_x_asks_for_x_up_to_the_most_the_player_can_pay(
        #[case] cost: &str,
        #[case] lands: usize,
        #[case] question: &str,
        #[case] most: u32,
    ) {
        let game = game(&[lands, 0]);
        let pay = pay(r#""You""#, &format!(r#""{cost}""#));
        assert_eq!(
            said(run_with(&game, &[], &pay)),
            Said::Asks(0, question.into())
        );
        assert_eq!(
            w6c_number(run_with(&game, &[(0, true)], &pay)),
            (0, Some(most))
        );
        let chosen = vec![(ME, Choice::YesNo(true)), (ME, Choice::Number(most))];
        let Run::Ask(Decision {
            kind: DecisionKind::PayMana(options),
            ..
        }) = run_journal(&game, chosen, &pay).unwrap()
        else {
            panic!("a payment was expected");
        };
        assert_eq!(
            options.cost.mana_value(),
            most * (1 + u32::from(cost == "{X}{X}")) + u32::from(cost.contains('G'))
        );
    }

    #[test]
    fn w6c_a_payment_with_x_binds_the_x_paid_and_enters_the_paid_effects() {
        let game = game(&[3, 0]);
        let pay = pay(r#""You""#, r#""{X}{G}""#);
        let journal = vec![
            (ME, Choice::YesNo(true)),
            (ME, Choice::Number(2)),
            (ME, Choice::YesNo(true)),
        ];
        let Run::Done { bound, next, .. } = run_journal(&game, journal, &pay).unwrap() else {
            panic!("the payment was expected to be done");
        };
        assert_eq!(next, Next::Enter(0));
        assert_eq!(bound, vec![("~x:2".to_owned(), Vec::new())]);
    }

    #[rstest]
    #[case::another_kind(vec![(ME, Choice::YesNo(true)), (ME, Choice::YesNo(true))])]
    fn w6c_another_answer_for_x_is_refused(#[case] journal: Vec<(PlayerId, Choice)>) {
        let game = game(&[3, 0]);
        let error = run_journal(&game, journal, &pay(r#""You""#, r#""{X}{G}""#)).unwrap_err();
        assert!(matches!(error, ResolveError::Invalid(_)), "{error:?}");
    }

    /// Seat 0 controls the Source and holds `held` energy.
    fn energy_game(held: u32) -> GameState {
        let mut game = crate::fixtures::setup(
            vec![Vec::new(); 2],
            vec![vec![creature("Source", 1, 1)], Vec::new()],
        );
        game.players[0].counters =
            vec![(mtg_cards::value::CounterKind::Other("energy".into()), held)];
        GameState::from_setup(&game).unwrap()
    }

    const ENERGY_X: &str = r#"[{"PayEnergy":"X"}]"#;

    #[rstest]
    #[case::none_held(0, 0)]
    #[case::one_held(1, 1)]
    #[case::five_held(5, 5)]
    fn pay_x_energy_asks_for_x_up_to_the_energy_held(#[case] held: u32, #[case] most: u32) {
        let game = energy_game(held);
        let pay = pay(r#""You""#, ENERGY_X);
        assert_eq!(
            said(run_with(&game, &[], &pay)),
            Said::Asks(0, "Pay X {E}?".into())
        );
        assert_eq!(
            w6c_number(run_with(&game, &[(0, true)], &pay)),
            (0, Some(most))
        );
    }

    #[rstest]
    #[case::none(5, 0)]
    #[case::some(5, 3)]
    #[case::all(5, 5)]
    #[case::all_of_one(1, 1)]
    fn pay_x_energy_takes_the_amount_announced_and_binds_it(#[case] held: u32, #[case] x: u32) {
        let game = energy_game(held);
        let journal = vec![(ME, Choice::YesNo(true)), (ME, Choice::Number(x))];
        let Run::Done {
            events,
            bound,
            next,
            ..
        } = run_journal(&game, journal, &pay(r#""You""#, ENERGY_X)).unwrap()
        else {
            panic!("the payment was expected to be done");
        };
        assert_eq!(next, Next::Enter(0));
        assert_eq!(bound, vec![(format!("~x:{x}"), Vec::new())]);
        let paid: i32 = events
            .iter()
            .map(|event| match event {
                Event::CountersChanged(changed) => changed.delta,
                other => panic!("unexpected event {other:?}"),
            })
            .sum();
        assert_eq!(paid, -i32::try_from(x).unwrap());
    }

    #[rstest]
    #[case::none(0)]
    #[case::some(7)]
    #[case::all(20)]
    fn l31b_pay_x_life_takes_the_amount_announced_and_binds_it(#[case] x: u32) {
        let game = energy_game(0);
        let journal = vec![(ME, Choice::YesNo(true)), (ME, Choice::Number(x))];
        let Run::Done { events, bound, .. } =
            run_journal(&game, journal, &pay(r#""You""#, r#"[{"PayLife":"X"}]"#)).unwrap()
        else {
            panic!("the payment was expected to be done");
        };
        assert_eq!(bound, vec![(format!("~x:{x}"), Vec::new())]);
        let paid: u32 = events
            .iter()
            .map(|event| match event {
                Event::LifePaid { amount, .. } => *amount,
                other => panic!("unexpected event {other:?}"),
            })
            .sum();
        assert_eq!(paid, x);
    }

    #[test]
    fn l31b_pay_x_life_beyond_the_life_total_is_refused() {
        let game = energy_game(0);
        let journal = vec![(ME, Choice::YesNo(true)), (ME, Choice::Number(21))];
        let run = run_journal(&game, journal, &pay(r#""You""#, r#"[{"PayLife":"X"}]"#));
        assert!(matches!(run, Err(ResolveError::Invalid(_))), "{run:?}");
    }

    #[test]
    fn pay_x_energy_beyond_the_energy_held_is_refused() {
        let game = energy_game(2);
        let journal = vec![(ME, Choice::YesNo(true)), (ME, Choice::Number(3))];
        let run = run_journal(&game, journal, &pay(r#""You""#, ENERGY_X));
        assert!(matches!(run, Err(ResolveError::Invalid(_))), "{run:?}");
    }

    #[test]
    fn w6c_a_player_without_the_mana_for_x_zero_can_only_decline() {
        let game = game(&[0, 0]);
        let pay = pay(r#""You""#, r#""{X}{G}""#);
        assert_eq!(
            said(run_with(&game, &[], &pay)),
            Said::Declines(0, "Pay {X}{G}?".into())
        );
    }

    #[rstest::rstest]
    #[case::draw(r#"[{"Draw":1}]"#, r#"[{"Draw":3}]"#)]
    #[case::draw_two(r#"[{"Draw":2}]"#, r#"[{"Draw":6}]"#)]
    #[case::discard_at_random(r#"[{"DiscardRandom":1}]"#, r#"[{"DiscardRandom":3}]"#)]
    #[case::fb27_exile_top(r#"[{"ExileTop":1}]"#, r#"[{"ExileTop":3}]"#)]
    #[case::fb27_mill(r#"[{"Mill":1}]"#, r#"[{"Mill":3}]"#)]
    #[case::spent_counters(
        r#"[{"SpendCounters":{"counter":{"Other":"ectoplasm"},"count":2}}]"#,
        r#"[{"SpendCounters":{"counter":{"Other":"ectoplasm"},"count":6}}]"#
    )]
    fn a_cost_paid_several_times_asks_for_all_the_cards_at_once(
        #[case] once: &str,
        #[case] thrice: &str,
    ) {
        let once: Cost = serde_json::from_str(once).unwrap();
        let thrice: Cost = serde_json::from_str(thrice).unwrap();
        assert_eq!(repeated(&once, 3), thrice);
    }
}
