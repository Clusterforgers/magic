//! Paying for a cast or activation: the payment decision and the events a valid payment produces.
//!
//! What a player has announced lives outside game state until it is paid for (CR 601.2), so backing out is free and
//! leaves no trace in the log (`announce`). The payment puts the spell or ability on the stack with the events of
//! its cast or activation between the life paid and the mana.

use mtg_cards::ability::Ability;
use mtg_cards::cost::CostItem;
use mtg_cards::keyword::Keyword;
use mtg_core::ids::{ObjectId, PlayerId};
use mtg_core::mana::ManaCost;

use crate::abilities::{AbilityRef, PutOnStack};
use crate::ability_reader;
use crate::announce::{Pending, Special, What, companion, foretell, plot, suspend, turn_up};
use crate::answers::Outcome;
use crate::choose::{Choice, Choices};
use crate::decision::{Decision, PayChoice, PayOptions};
use crate::error::{EngineError, IllegalAnswer};
use crate::events::{Event, ZoneCause};
use crate::help::Offered;
use crate::loyalty;
use crate::mana::{
    ManaOption, Payment, check_payment_with, complete_payment_with, max_life_payment,
};
use crate::mana_ability;
use crate::mana_takes::{assignment, r5506_without_announced, without_taken};
use crate::object::{ObjectRef, PermanentState};
use crate::parts::{self, Part};
use crate::price::Price;
use crate::snapshot::snapshot;
use crate::spend::Spend;
use crate::state::GameState;
use crate::zones::Zone;

/// The tap (`{T}`) and the untap (`{Q}`) of the source that `price` asks.
fn turns(price: &Price, object: ObjectId) -> impl Iterator<Item = Event> {
    let tap = price.tap.then_some(Event::PermanentTapped { object });
    let untap = price.untap.then_some(Event::PermanentUntapped { object });
    tap.into_iter().chain(untap)
}

/// The object a part of an activation's cost is paid from: the source, except that an ability an Equipment or Aura
/// gives unattaches that Equipment or Aura ("{T}, Unattach Shuriken") or takes counters off it (Hankyu).
fn paid_from(part: &Part, ability: AbilityRef) -> ObjectId {
    match (part, ability.source.granter()) {
        (Part::Unattach, Some(granter)) => granter,
        (Part::Among { .. }, Some(granter)) if part.takes_from_granter() => granter,
        _ => ability.object,
    }
}

/// The events of activating an ability: the tap and the sacrifice, discard or exile of the source that its cost asks,
/// the activation and the ability on the stack. The mana of its cost is paid around them by [`pay_answer`].
///
/// The source is photographed before the costs, so the ability knows what it was (CR 113.7a); a token sacrificed
/// for it has ceased to exist by then, and the ability still has the rules it was activated from. `rolled` are the answers to
/// the changes of a die the cost rolls (`r114_cost_roll`).
#[allow(clippy::too_many_lines)] // one arm for each kind of ability and of source-moving cost
pub(crate) fn activation_events(
    state: &GameState,
    player: PlayerId,
    ability: AbilityRef,
    choices: &Choices,
    rolled: &[usize],
) -> Option<Vec<Event>> {
    let source = state.object(ability.object)?;
    let rules = crate::r115_cost_choice::r115_as_chosen(
        ability_reader::ability(state, ability)?,
        choices.cost_variant(),
    );
    let mut before = snapshot(state, ability.object)?;
    let mut events = Vec::new();
    let mut shots = Vec::new();
    let mut removed = 0u32;
    // The result of a die rolled as a cost, the X of the ability (`CostItem::R114RollDie`).
    let mut rolled_x = None;
    match &*rules {
        Ability::Activated { cost, .. } => {
            let cost = &*crate::free_activation::cost(state, player, (ability, &rules), cost);
            let price = Price::announced_in(
                cost,
                state,
                player,
                ability.object,
                ability.source.granter(),
            )
            .ok()?
            .at(choices.x.unwrap_or(0));
            let mut price = price;
            price
                .parts
                .extend(crate::r110_sacrifice_tax::r110_ability_parts(
                    state,
                    ability.object,
                    cost,
                ));
            shots = parts::photographed(state, &price.parts, choices.cost_picks());
            shots.extend(parts::rmt5_top_shots(state, player, &price.parts));
            shots.extend(parts::r300_random_shots(
                state,
                player,
                ability.object,
                &price.parts,
            ));
            events.extend(turns(&price, ability.object));
            // The other parts of the cost, in the order it prints them, with the objects the player picked for them.
            let mut picks = choices.cost_picks().iter();
            let mut chosen = parts::Chosen::of(choices);
            for part in &price.parts {
                let picked = if matches!(part, Part::Pick(_)) {
                    picks.next()?.as_slice()
                } else {
                    &[]
                };
                let from = paid_from(part, ability);
                events.extend(part.w2f_events(state, (player, from), picked, &mut chosen));
                if let Part::Counters { counter, count } = part {
                    parts::after_removal(&mut before.counters, counter, *count);
                    removed = removed.saturating_add(*count);
                }
                // "Remove all aim counters from Hankyu" of an ability Hankyu gives another permanent.
                if let Part::Among { count, .. } = part
                    && part.takes_from_granter()
                {
                    removed = removed.saturating_add(*count);
                }
            }
            events.extend(parts::r109_opponent_life::r109_opponent_gains(
                state,
                &price.parts,
                choices,
            ));
            if let Some(roll) = r114_cost_roll(state, player, cost, rolled) {
                let (rolled, result) = roll.ok()?;
                events.extend(rolled);
                rolled_x = Some(result);
            }
            // The costs that move the source come before the activation, which names the source as it was (CR 113.7a): it is
            // sacrificed from the battlefield, discarded from the hand, or exiled from the zone it is in.
            if cost.0.contains(&CostItem::SacrificeSelf) {
                events.push(Event::ZoneChanged {
                    object: ability.object,
                    from: Zone::Battlefield,
                    to: Zone::Graveyard(source.owner()),
                    cause: ZoneCause::Sacrificed,
                });
            }
            if cost.0.contains(&CostItem::DiscardSelf) {
                events.push(Event::CardDiscarded {
                    player,
                    object: ability.object,
                });
                // Cycling is the discard of its cost; it is logged beside it, for what triggers on cycling.
                if matches!(
                    ability_reader::keyword_adding(state, ability),
                    Some(Keyword::Cycling(_) | Keyword::Typecycling { .. })
                ) {
                    events.push(Event::Cycled {
                        player,
                        object: ability.object,
                        x: choices.x.unwrap_or(0),
                    });
                }
            }
            if cost.0.contains(&CostItem::ExileSelf) {
                events.push(Event::ZoneChanged {
                    object: ability.object,
                    from: source.zone(),
                    to: Zone::Exile,
                    cause: ZoneCause::Exiled,
                });
            }
        }
        // The loyalty counters of the cost are paid first (CR 606.4); the source stays, and the ability remembers it as it
        // stands once they are paid.
        Ability::Loyalty { cost, .. } => {
            let more = crate::rules::loyalty_costs_more(state, player);
            loyalty::pay_into(source, (*cost, choices.x, more), &mut before, &mut events)?;
        }
        _ => return None,
    }
    // The cards a permanent exiles to pay for its ability are exiled with it (CR 607.2a).
    if let Some(remembered) = crate::memory::exiled_by(source.reference(), &events, state) {
        let origin = crate::ce6_linked::of_ability(state, ability, &rules);
        events.extend(crate::ce6_linked::apart(origin, &remembered));
        events.push(remembered);
    }
    events.push(Event::AbilityActivated {
        player,
        source: source.reference(),
        ability: ability.ability,
        origin: ability.source,
    });
    events.push(Event::AbilityPutOnStack(Box::new(PutOnStack {
        object: state.next_object(),
        source: source.reference(),
        snapshot: before,
        ability: ability.ability,
        origin: ability.source,
        controller: player,
        choices: Choices {
            x: rolled_x.or(choices.x),
            ..choices.clone()
        }
        .with_cost_shots(shots)
        .with_counters_removed(removed),
        cause: None,
        delayed: None,
    })));
    // Paying a waterbend cost is waterbending, however it was paid (Avatar Aang ruling).
    if let Ability::Activated { cost, .. } = &*rules
        && cost
            .0
            .iter()
            .any(|item| matches!(item, CostItem::Waterbend(_)))
    {
        events.push(Event::Bent {
            player,
            element: crate::events::Bending::Water,
        });
    }
    Some(events)
}

/// The die a cost rolls as it is paid (`CostItem::R114RollDie`, CR 706, 602.2h): the roll from the game's random stream,
/// changed by the rules that let the player change a roll (`Rule::R6402ChangeRoll`, `R113ExchangeRoll`) with the
/// `answers` they gave in the announcement's payment step, logged with the payment, and its result, which is the
/// ability's X. `Err` asks the next of those questions; `None` for a cost that rolls nothing.
fn r114_cost_roll(
    state: &GameState,
    player: PlayerId,
    cost: &mtg_cards::cost::Cost,
    answers: &[usize],
) -> Option<Result<(Vec<Event>, u32), Decision>> {
    let sides = cost.0.iter().find_map(|item| match item {
        CostItem::R114RollDie(sides) => Some(*sides),
        _ => None,
    })?;
    let natural = crate::resolve::prim::roll_dice::rolls(state, player, sides, 1);
    let journal: Vec<(PlayerId, Choice)> = answers
        .iter()
        .map(|index| (player, Choice::Option(*index)))
        .collect();
    let changed = match crate::resolve::prim::r6402_change_roll::r6402_change_in(
        (state, &journal),
        player,
        sides,
        &natural,
        false,
    )
    .ok()?
    {
        Ok(changed) => changed,
        Err(crate::resolve::Run::Ask(decision)) => return Some(Err(decision)),
        Err(_) => return None,
    };
    let result = changed.results.last().copied()?;
    let mut events = changed.events.clone();
    events.extend(changed.rolled(player, sides));
    Some(Ok((events, result)))
}

/// The roll of the cost of `ability` (`r114_cost_roll`) as the announcement's payment step asks it: the next question
/// of a rule that changes the roll, or the life the changes chosen pay. `None` for a cost that rolls nothing.
pub(crate) fn r114_roll_asks(
    state: &GameState,
    player: PlayerId,
    ability: AbilityRef,
    choices: &Choices,
    answers: &[usize],
) -> Option<Result<u32, Decision>> {
    let rules = crate::r115_cost_choice::r115_as_chosen(
        ability_reader::ability(state, ability)?,
        choices.cost_variant(),
    );
    let Ability::Activated { cost, .. } = &*rules else {
        return None;
    };
    let cost = crate::free_activation::cost(state, player, (ability, &rules), cost);
    Some(
        r114_cost_roll(state, player, &cost, answers)?.map(|(events, _)| {
            events
                .iter()
                .map(|event| match event {
                    Event::LifePaid { amount, .. } => *amount,
                    _ => 0,
                })
                .sum()
        }),
    )
}

/// The payment decision for `cost`, which `player` pays with `sources` for `object`: the spell cast, the source of
/// the ability activated or the source of the effect that asks, `reserved_life` of the life being paid by other parts of
/// the cost. `None` when the player is not in the game.
// Every argument is a different thing a payment depends on; the three callers each have them all.
#[allow(clippy::too_many_arguments)]
pub(crate) fn payment_decision(
    state: &GameState,
    player: PlayerId,
    object: ObjectId,
    cost: ManaCost,
    sources: Vec<ManaOption>,
    help: Offered,
    spend: Spend,
    can_cancel: bool,
    reserved_life: u32,
) -> Option<PayOptions> {
    let cost = crate::rules::ep24_life_for_mana(state, player, cost);
    let told = match spend.paying(&cost) {
        std::borrow::Cow::Owned(told) => Some(told),
        std::borrow::Cow::Borrowed(_) => None,
    };
    let mut spend = told.unwrap_or(spend);
    spend.ce8_reserved = reserved_life;
    let seat = state.player(player)?;
    // The life another part of the cost pays is not there for the mana.
    let life = seat
        .life()
        .saturating_sub(i32::try_from(reserved_life).unwrap_or(i32::MAX));
    let pool = if crate::r400_no_mana::r400_no_mana(state, object) {
        crate::mana::ManaPool::default()
    } else {
        crate::r4705_spend_from::r4705_pool(state, object, spend.r112_way, seat.mana())
            .unwrap_or_else(|| seat.mana().clone())
    };
    let narrowed =
        match crate::mana_takes::r112_for_card_way(state, &sources, object, spend.r112_way) {
            std::borrow::Cow::Owned(narrowed) => Some(narrowed),
            std::borrow::Cow::Borrowed(_) => None,
        };
    let sources = narrowed.unwrap_or(sources);
    let proposal = crate::mana::propose(&cost, &pool, &sources, help.help(), life, &spend);
    Some(PayOptions {
        spell: object,
        auto_available: proposal.payment.is_some(),
        proposal: proposal.payment.map(Box::new),
        asked: proposal.asked.map(Box::new),
        ability: None,
        help: Box::new(help),
        spend: Box::new(spend),
        can_cancel,
        attack: false,
        block: false,
        life,
        max_life: max_life_payment(&cost, life),
        cost,
        pool,
        sources,
        announced: Vec::new(),
    })
}

/// How a mana source is used when the game is not at hand: the source and the permanents its cost takes.
type Activate<'a> = &'a dyn Fn(&ManaOption, &[Vec<ObjectId>]) -> Result<Vec<Event>, EngineError>;

/// The object an id names now, which the payment records of what it tapped.
type Refer<'a> = &'a dyn Fn(ObjectId) -> Option<crate::object::ObjectRef>;

/// The offered permanents that are tapped (or gone) and the offered cards that left the graveyard in `state`; no payment may use them.
fn unusable(state: &GameState, player: PlayerId, options: &PayOptions) -> Vec<ObjectId> {
    let tapped = |id: &ObjectId| {
        state
            .object(*id)
            .and_then(|o| o.permanent())
            .is_none_or(PermanentState::tapped)
    };
    let mut gone: Vec<ObjectId> = options
        .sources
        .iter()
        .filter(|o| !o.tapless)
        .map(|o| o.source.object)
        .chain(options.help.convoke.iter().map(|o| o.creature))
        .chain(options.help.improvise.iter().copied())
        .filter(tapped)
        .collect();
    gone.extend(
        options
            .help
            .delve
            .iter()
            .copied()
            .filter(|card| !state.zone(Zone::Graveyard(player)).contains(card)),
    );
    gone
}

/// The events of using a mana source when the game is not at hand: the tap and the mana it adds.
#[cfg(test)]
fn tap_events(player: PlayerId, option: &ManaOption) -> Vec<Event> {
    let mut events = vec![Event::PermanentTapped {
        object: option.source.object,
    }];
    events.extend((0..option.count).map(|_| Event::ManaAdded {
        player,
        mana: option.produces,
        source: Some(option.source.object),
        only: option.only.clone(),
        lasts: mtg_cards::spend::ManaLasts::Step,
    }));
    events
}

/// The events of a valid payment, with the `announced` events of what it is for between the life and the mana.
///
/// `activate` gives the events of using one mana source: its cost, the mana and what else it does (`mana_ability.rs`).
#[allow(clippy::too_many_lines)] // one step for each part of a payment
fn payment_events(
    player: PlayerId,
    options: &PayOptions,
    tapped: &[ObjectId],
    payment: &Payment,
    announced: Vec<Event>,
    activate: Activate<'_>,
    refer: Refer<'_>,
) -> Result<Vec<Event>, EngineError> {
    let spent = check_payment_with(
        &options.cost,
        &options.pool,
        &options.sources,
        options.help(),
        tapped,
        options.life,
        &options.spend,
        payment,
    )
    .map_err(IllegalAnswer::from)?;
    // The permanents the sources take are the engine's to pick (`mana_takes.rs`).
    let paying: Vec<ManaOption> = payment
        .taps
        .iter()
        .filter_map(|tap| options.sources.iter().find(|o| o.source == *tap))
        .cloned()
        .collect();
    // The permanents tapped for convoke or improvise are tapped first and are not there to take, nor is a card of the
    // hand that is a source of the same payment (a Spirit Guide).
    let helped = crate::help::Used::new(&payment.convoke, &payment.improvise, &[]);
    let exiled: Vec<ObjectId> = paying
        .iter()
        .filter(|option| option.exile)
        .map(|option| option.source.object)
        .collect();
    let paying = without_taken(&paying, &|id| helped.taps(id) || exiled.contains(&id));
    let paying = r5506_without_announced(&paying, &announced);
    let mut taken = assignment(&paying.iter().collect::<Vec<_>>())
        .ok_or(IllegalAnswer::NotOffered("permanents to take"))?;
    let mut events = Vec::new();
    // Life is part of the cost, paid in the same step as the mana, so it comes before the spell goes on the stack.
    if payment.life > 0 {
        events.push(Event::LifePaid {
            player,
            amount: payment.life,
            beyond: 0,
        });
    }
    // The spell keeps the mana its cast spends, for "if {R} was spent to cast it" (CR 601.2h).
    let mut announced = announced;
    for event in &mut announced {
        if let Event::AbilityPutOnStack(put) = event
            && payment.life > 0
        {
            put.choices
                .cost_taken
                .get_or_insert_with(Box::default)
                .phyrexian_life = payment.life;
        }
        if let Event::SpellCast { choices, .. } = event {
            // The mana a helper paid with assist was spent to cast it too (CR 702.132a, 601.2h).
            let mut all = choices.spent.take().map_or_default(|held| *held);
            all.extend(spent.mana.iter().copied());
            choices.spent = (!all.is_empty()).then(|| Box::new(all));
            // The spell remembers the creatures that convoked it, as they are now (CR 702.51).
            let convoked: Vec<_> = payment
                .convoke
                .iter()
                .filter_map(|convoked| refer(convoked.creature))
                .collect();
            r282_keep_paid(choices, convoked, payment.life);
            // The cards exiled for delve, as the objects they become in exile (CR 400.7, 702.66).
            let delved: Vec<_> = payment
                .delve
                .iter()
                .filter_map(|card| refer(*card))
                .map(|card| crate::object::ObjectRef {
                    id: card.id,
                    counter: card.counter + 1,
                })
                .collect();
            if !delved.is_empty() {
                choices.cost_taken.get_or_insert_with(Box::default).delved = delved;
            }
        }
    }
    // The permanents the payment taps: the sources of the mana, what their costs take and what helps pay.
    let tapping: Vec<ObjectId> = spent
        .steps
        .iter()
        .map(|step| step.source.object)
        .chain(taken.iter().flatten().flatten().copied())
        .chain(payment.convoke.iter().map(|convoked| convoked.creature))
        .chain(payment.improvise.iter().copied())
        .collect();
    let (later, announced) = r5506_moved_after_mana(announced, &tapping);
    events.extend(announced);
    // The creatures and artifacts tapped and the cards exiled to help pay (CR 702.51, CR 702.126, CR 702.66), before the mana.
    for object in payment
        .convoke
        .iter()
        .map(|convoked| convoked.creature)
        .chain(payment.improvise.iter().copied())
    {
        events.push(Event::PermanentTapped { object });
    }
    for &card in &payment.delve {
        events.push(Event::ZoneChanged {
            object: card,
            from: Zone::Graveyard(player),
            to: Zone::Exile,
            cause: ZoneCause::Exiled,
        });
    }
    // A source that costs mana pays it from the pool just before it adds its own mana. A source used again takes
    // the permanents of its next use, so each step claims one entry of `paying`.
    let mut claimed = vec![false; paying.len()];
    for step in &spent.steps {
        let option = options
            .sources
            .iter()
            .find(|o| o.source == step.source)
            .ok_or(IllegalAnswer::NotOffered("mana source"))?;
        if !step.paid.is_empty() {
            events.push(Event::ManaSpent {
                player,
                mana: step.paid.clone(),
                restricted: step.restricted.clone(),
            });
        }
        let at = paying
            .iter()
            .enumerate()
            .position(|(at, o)| !claimed[at] && o.source == option.source);
        let picked = at.map_or_default(|at| {
            claimed[at] = true;
            std::mem::take(&mut taken[at])
        });
        events.extend(activate(option, &picked)?);
    }
    events.extend(later);
    if !spent.mana.is_empty() {
        events.push(Event::ManaSpent {
            player,
            mana: spent.mana,
            restricted: spent.restricted,
        });
    }
    Ok(events)
}

/// The sacrifices, returns and exiles among `announced` of the permanents `tapping` that the payment taps (the sources of the mana,
/// what their costs take and what helps pay), taken out to follow the mana activations (CR 601.2g, 601.2h), and the rest of
/// `announced`.
fn r5506_moved_after_mana(announced: Vec<Event>, tapping: &[ObjectId]) -> (Vec<Event>, Vec<Event>) {
    announced.into_iter().partition(|event| {
        matches!(event, Event::ZoneChanged { object, from: Zone::Battlefield, .. }
            if tapping.contains(object))
    })
}

/// Validates a payment choice and produces the events of the cast, the activation or the effect it pays for.
///
/// `pending` is the cast or activation in progress; with none, an effect of the resolution under way asked for the
/// payment and its answer joins the journal (`resolve/prim/pay.rs`).
pub(crate) fn pay_answer(
    state: &GameState,
    player: PlayerId,
    options: &PayOptions,
    choice: PayChoice,
    pending: Option<&Pending>,
) -> Result<Outcome, EngineError> {
    // The helper of an assist pays its share when asked, before and apart from the caster's payment (CR 702.132a); so
    // does a teammate for their own creatures of a team's attack.
    if let Some(Pending {
        what: What::Spell(_) | What::Attack(..),
        player: caster,
        ..
    }) = pending
        && *caster != player
    {
        let outcome = pay_with(
            player,
            options,
            &unusable(state, player, options),
            choice,
            Vec::new(),
            &|option, taken| mana_ability::logged_activation(state, player, option, taken),
            &|id| state.object(id).map(crate::object::GameObject::reference),
        )?;
        return Ok(match outcome {
            Outcome::Events(mut events) => {
                mana_ability::r5g_distinct(state, &mut events);
                Outcome::Assisted(events)
            }
            other => other,
        });
    }
    if let PayChoice::Activate(ability) = choice {
        return if options.announced.contains(&ability) {
            Ok(Outcome::PauseFor(ability))
        } else {
            Err(IllegalAnswer::NotOffered("mana ability").into())
        };
    }
    let announced = match choice {
        PayChoice::Cancel => Vec::new(),
        _ => announcement(state, player, pending)?,
    };
    let outcome = pay_with(
        player,
        options,
        &unusable(state, player, options),
        choice,
        announced,
        &|option, taken| mana_ability::logged_activation(state, player, option, taken),
        &|id| state.object(id).map(crate::object::GameObject::reference),
    )?;
    Ok(match outcome {
        Outcome::Events(mut events) => {
            mana_ability::r5g_distinct(state, &mut events);
            let mut events = parts::mill::in_turn(state, player, events);
            record_sources(state, &mut events);
            crate::keywords::r282_compleated::own_symbols(state, &options.cost, &mut events);
            crate::r300c_activation_spent::r300c_keep_spent(&mut events);
            // The mana a cast spends can set off an ability as the spell is cast.
            events.extend(crate::spend_rider::created(state, player, options, &events));
            if let Some(seat) = state.player(player) {
                crate::ce8_dealt::affords(player, seat.life(), &events)
                    .map_err(IllegalAnswer::from)?;
            }
            crate::r281_mana_at_priority::r281_resolve_at_once(state, &mut events);
            Outcome::Events(events)
        }
        other => other,
    })
}

/// The events of a spell being cast: `SpellCast`, and for a cast that the resolution of another spell or ability allowed
/// (`granted`) the yes that resolution reads back from its journal to go on (`resolve/prim/cast_from_zone.rs`).
pub(crate) fn spell_cast(
    state: &GameState,
    player: PlayerId,
    spell: ObjectId,
    choices: &Choices,
    granted: bool,
) -> Vec<Event> {
    let mut events = Vec::with_capacity(3);
    // The cards spliced onto the spell are revealed and stay in the hand (CR 702.47a).
    if !choices.spliced().is_empty() {
        events.push(Event::Revealed(crate::library::Revealed {
            player,
            cards: choices.spliced().to_vec(),
        }));
    }
    events.push(Event::SpellCast {
        player,
        object: spell,
        choices: crate::mp1_given_costs::keep(state, spell, choices),
    });
    if granted {
        events.push(Event::ChoiceMade {
            player,
            choice: Choice::YesNo(true),
        });
    }
    let words = crate::announce::paid_words(state, spell, choices);
    if !words.is_empty() {
        events.push(Event::SpellPaid {
            object: spell,
            words,
        });
    }
    events
}

/// The events of a spell being cast: what its way and optional costs pay besides mana (`parts`, with the objects picked
/// for them in `choices`), then `SpellCast`. `None` when a pick is missing.
pub(crate) fn spell_events(
    state: &GameState,
    player: PlayerId,
    spell: ObjectId,
    parts: &[Part],
    choices: &Choices,
    granted: bool,
) -> Option<Vec<Event>> {
    let mut events = parts::pay(
        state,
        player,
        spell,
        parts,
        choices.cost_picks(),
        &mut parts::Chosen::of(choices),
    )?;
    events.extend(parts::r109_opponent_life::r109_opponent_gains(
        state, parts, choices,
    ));
    let mut shots = parts::photographed(state, parts, choices.cost_picks());
    shots.extend(parts::rmt5_top_shots(state, player, parts));
    shots.extend(parts::r300_random_shots(state, player, spell, parts));
    events.extend(r114_sticker_kicks(state, player, spell, choices));
    events.extend(spell_cast(
        state,
        player,
        spell,
        &choices.clone().with_cost_shots(shots),
        granted,
    ));
    // Paying a spell's waterbend cost is waterbending, however it was paid (Avatar Aang ruling).
    if state
        .object(spell)
        .and_then(|card| crate::announce::required::waterbend_part(card.card(), Some(choices)))
        .is_some()
    {
        events.push(Event::Bent {
            player,
            element: crate::events::Bending::Water,
        });
    }
    Some(events)
}

/// The events of the sticker kickers the spell was paid for, just before it becomes cast (the Wicker Picker rulings):
/// for each, the caster gets a ticket, then the sticker chosen for it, if any, is put on the spell for its tickets.
fn r114_sticker_kicks(
    state: &GameState,
    player: PlayerId,
    spell: ObjectId,
    choices: &Choices,
) -> Vec<Event> {
    let Some(on) = state
        .object(spell)
        .map(crate::object::GameObject::reference)
    else {
        return Vec::new();
    };
    let mut events = Vec::new();
    for kick in choices.r114_stickers() {
        events.push(Event::CountersChanged(crate::counters::CountersChanged {
            on: crate::choose::Target::Player(player),
            counter: crate::un34_stickers::ticket(),
            delta: 1,
        }));
        if let Some(at) = kick.sticker {
            events.extend(crate::un34_stickers::put_events(
                state,
                at,
                on,
                true,
                kick.ce7_after.unwrap_or(0),
            ));
        }
    }
    events
}

/// `events` of a cast with the `Unprepared` of the permanent first when the spell is a copy of its spell face: the
/// permanent stops being prepared as the spell is cast (a copy that is countered does not prepare it again).
fn unpreparing(state: &GameState, spell: ObjectId, mut events: Vec<Event>) -> Vec<Event> {
    if let Some(unprepared) = crate::prepared::unprepare(state, spell) {
        let cast = events
            .iter()
            .position(|event| matches!(event, Event::SpellCast { .. }))
            .unwrap_or(events.len());
        events.insert(cast, unprepared);
    }
    events
}

/// What the spell keeps of its payment: the creatures that convoked it (CR 702.51) and the life paid for Phyrexian
/// symbols, which compleated reads as the planeswalker enters (CR 702.150a).
fn r282_keep_paid(choices: &mut Choices, convoked: Vec<ObjectRef>, life: u32) {
    if !convoked.is_empty() {
        choices.cost_taken.get_or_insert_with(Box::default).convoked = convoked;
    }
    if life > 0 {
        choices
            .cost_taken
            .get_or_insert_with(Box::default)
            .phyrexian_life = life;
    }
}

/// The suspend events of a payment: suspend X takes the X announced in time counters.
fn r282_suspended(state: &GameState, card: ObjectId, choices: &Choices) -> Option<Vec<Event>> {
    let x = crate::ways::suspend_x_of(state, card).and(choices.x);
    suspend::events(state, card, x)
}

/// The events of a declaration of attackers or blockers once it is paid for, with the permanents picked for its costs
/// and the teammates' payments of a team's attack.
fn declared(state: &GameState, player: PlayerId, pending: &Pending) -> Option<Vec<Event>> {
    let choices = &pending.choices;
    match &pending.what {
        What::Attack(attackers, extras) => {
            let paid = pending.done.assist_events.as_deref().unwrap_or_default();
            crate::attack_tax::made(state, player, (attackers, extras), choices, paid)
        }
        What::Block(blocks) => crate::block_tax::made(state, player, blocks, choices),
        _ => None,
    }
}

/// The events that say what a payment is for, which come between the life paid and the mana: the cast of the spell,
/// the activation of the ability, or the answer "paid" to the effect that asked.
#[allow(clippy::too_many_lines)] // one arm for each kind of pending announcement
fn announcement(
    state: &GameState,
    player: PlayerId,
    pending: Option<&Pending>,
) -> Result<Vec<Event>, EngineError> {
    let unexpected = || EngineError::InvalidEvent("a payment was made for nothing".into());
    match pending {
        Some(Pending {
            what: What::Spell(card),
            special: Some(Special::Suspend),
            choices,
            ..
        }) => r282_suspended(state, *card, choices).ok_or_else(unexpected),
        Some(Pending {
            what: What::Spell(card),
            special: Some(Special::Foretell),
            ..
        }) => foretell::events(state, *card).ok_or_else(unexpected),
        Some(Pending {
            what: What::Spell(card),
            special: Some(Special::Plot),
            ..
        }) => plot::events(state, *card).ok_or_else(unexpected),
        Some(Pending {
            special: Some(Special::Companion),
            ..
        }) => companion::events(state, player).ok_or_else(unexpected),
        Some(Pending {
            what: What::Spell(card),
            special: Some(Special::Unlock(door)),
            ..
        }) => crate::dk1c5_rooms::dk1c5_events(state, player, *card, *door).ok_or_else(unexpected),
        Some(Pending {
            special: Some(Special::EndEffect(effect)),
            ..
        }) => crate::e15g_paid::events(state, player, *effect).ok_or_else(unexpected),
        Some(Pending {
            special: Some(Special::R114PayToDo(effect)),
            ..
        }) => crate::r114_pay_to_do::events(state, player, *effect).ok_or_else(unexpected),
        Some(Pending {
            what: What::Spell(source),
            special: Some(Special::IgnoreEffect),
            choices,
            ..
        }) => crate::r6703_ignore::events(state, player, *source, choices).ok_or_else(unexpected),
        Some(Pending {
            what: What::Spell(card),
            special: Some(Special::TurnFaceUp),
            choices,
            ..
        }) => turn_up::events(state, player, *card, choices).ok_or_else(unexpected),
        Some(
            pending @ Pending {
                what: What::Spell(spell),
                choices,
                granted,
                ..
            },
        ) => {
            // The player who helps with assist pays first, in the same batch as the caster's payment (CR 702.132a).
            let helped = match (pending.done.assist_paid, &pending.done.assist_events) {
                (Some(_), Some(events)) => events.clone(),
                _ => Vec::new(),
            };
            let mut cast = spell_events(
                state,
                player,
                *spell,
                &pending.cost_parts(),
                choices,
                granted.is_some(),
            )
            .map(|events| unpreparing(state, *spell, events))
            .ok_or_else(unexpected)?;
            let given: Vec<mtg_core::mana::ManaType> = helped
                .iter()
                .filter_map(|event| match event {
                    Event::ManaSpent { mana, .. } => Some(mana.clone()),
                    _ => None,
                })
                .flatten()
                .collect();
            if !given.is_empty() {
                for event in &mut cast {
                    if let Event::SpellCast { choices, .. } = event {
                        choices.spent = Some(Box::new(given.clone()));
                    }
                }
            }
            Ok(helped.into_iter().chain(cast).collect())
        }
        Some(Pending {
            what: What::Ability(ability),
            choices,
            done,
            ..
        }) => activation_events(state, player, *ability, choices, &done.r114_rolled)
            .ok_or_else(unexpected),
        None if state.resolving().is_some() => Ok(vec![Event::ChoiceMade {
            player,
            choice: Choice::YesNo(true),
        }]),
        Some(
            pending @ Pending {
                what: What::Attack(..) | What::Block(_),
                ..
            },
        ) => declared(state, player, pending).ok_or_else(unexpected),
        Some(Pending {
            what: What::Trigger(_),
            ..
        })
        | None => Err(unexpected()),
    }
}

/// The sources of one spending of `mana` from `pool`, its `restricted` units among them: mana with a rider (snow mana,
/// CR 106.3) keeps its source only when it was added in the same batch (`ridden`).
fn spent_sources(
    pool: &mut crate::mana::ManaPool,
    ridden: &mut Vec<(crate::spend::Restricted, mtg_cards::spend::SpendTraits)>,
    mana: &[mtg_core::mana::ManaType],
    restricted: &[crate::spend::Restricted],
) -> Vec<mtg_cards::spend::SpentFrom> {
    let mut plain = mana.to_vec();
    let mut found = Vec::new();
    for unit in restricted {
        if let Some(at) = plain.iter().position(|m| *m == unit.mana) {
            plain.remove(at);
        }
        pool.spend_restricted(unit);
        if let Some(at) = ridden.iter().position(|(held, _)| held == unit) {
            found.push((unit.mana, Some(ridden.remove(at).1)));
        }
    }
    found.extend(plain.into_iter().map(|m| (m, pool.spend_noting(m))));
    let mut these: Vec<mtg_cards::spend::SpentFrom> = Vec::new();
    for (m, traits) in found {
        let Some(traits) = traits else {
            continue;
        };
        match these.iter_mut().find(|known| known.traits == traits) {
            Some(known) => {
                known.count += 1;
                known.r113_mana.push(m);
            }
            None => these.push(mtg_cards::spend::SpentFrom {
                traits,
                count: 1,
                r113_mana: vec![m],
            }),
        }
    }
    these
}

/// Gives the spell the payment casts the sources of the mana it spends (CR 601.2h): what each was as it made the mana, and
/// how much of its mana was spent. The payment is played out on a copy of the pool, which keeps the source of mana added
/// before the cast; only the last spending is the spell's, the earlier ones pay for mana abilities, and each mana ability
/// that costs mana keeps the sources of the spending just before it (`Event::ManaAbilityActivated::r113_spent_from`).
pub(crate) fn record_sources(state: &GameState, events: &mut [Event]) {
    let Some((last, player)) =
        events
            .iter()
            .enumerate()
            .rev()
            .find_map(|(at, event)| match event {
                Event::ManaSpent { player, .. } => Some((at, *player)),
                _ => None,
            })
    else {
        return;
    };
    let Some(mut pool) = state.player(player).map(|held| held.mana().clone()) else {
        return;
    };
    let mut from: Vec<mtg_cards::spend::SpentFrom> = Vec::new();
    // The sources of the latest spending not yet claimed by a mana ability.
    let mut open: Option<Vec<mtg_cards::spend::SpentFrom>> = None;
    let mut restricted_from: Vec<(crate::spend::Restricted, mtg_cards::spend::SpendTraits)> =
        Vec::new();
    for (at, event) in events.iter_mut().enumerate() {
        match event {
            Event::ManaAdded {
                player: to,
                mana,
                source,
                only,
                lasts,
            } if *to == player => {
                let kind = source.map(|id| crate::spend::source_kind(state, id));
                if let (false, Some(kind)) = (only.is_empty(), kind.clone()) {
                    restricted_from.push((
                        crate::spend::Restricted {
                            mana: *mana,
                            only: only.clone(),
                            lasts: *lasts,
                        },
                        kind,
                    ));
                }
                pool.add_from(*mana, only.clone(), *lasts, kind);
            }
            Event::ManaSpent {
                player: by,
                mana,
                restricted,
            } if *by == player => {
                let these = spent_sources(&mut pool, &mut restricted_from, mana, restricted);
                if at == last {
                    from.clone_from(&these);
                }
                open = Some(these);
            }
            Event::ManaAbilityActivated {
                player: by,
                r113_spent_from,
                ..
            } if *by == player => {
                if let Some(these) = open.take() {
                    *r113_spent_from = these;
                }
            }
            _ => {}
        }
    }
    if from.is_empty() {
        return;
    }
    let from: std::sync::Arc<[mtg_cards::spend::SpentFrom]> = from.into();
    for event in events.iter_mut() {
        // An activation keeps its sources as a spell does ("mana from a Treasure was spent to activate this ability").
        let choices = match event {
            Event::SpellCast { choices, .. } => choices,
            Event::AbilityPutOnStack(put) => &mut put.choices,
            _ => continue,
        };
        choices.cost_taken.get_or_insert_with(Box::default).sources = std::sync::Arc::clone(&from);
    }
}

/// [`pay_answer`] with the tapped permanents and the announcing events already worked out, so it needs no game state.
#[cfg(test)]
pub(crate) fn pay_choice(
    player: PlayerId,
    options: &PayOptions,
    tapped: &[ObjectId],
    choice: PayChoice,
    announced: Vec<Event>,
) -> Result<Outcome, EngineError> {
    pay_with(
        player,
        options,
        tapped,
        choice,
        announced,
        &|option, _| Ok(tap_events(player, option)),
        &|id| Some(crate::object::ObjectRef { id, counter: 0 }),
    )
}

/// [`pay_choice`] with the events of using each mana source given by `activate`.
fn pay_with(
    player: PlayerId,
    options: &PayOptions,
    tapped: &[ObjectId],
    choice: PayChoice,
    announced: Vec<Event>,
    activate: Activate<'_>,
    refer: Refer<'_>,
) -> Result<Outcome, EngineError> {
    let payment = match choice {
        PayChoice::Cancel if options.can_cancel => return Ok(Outcome::CancelCast),
        PayChoice::Cancel => return Err(IllegalAnswer::NotOffered("cancel").into()),
        PayChoice::Activate(_) => return Err(IllegalAnswer::NotOffered("mana ability").into()),
        PayChoice::Manual(payment) => payment,
        PayChoice::Complete(partial) => {
            let complete = |cost: &ManaCost| {
                complete_payment_with(
                    cost,
                    &options.pool,
                    &options.sources,
                    options.help(),
                    tapped,
                    options.life,
                    &options.spend,
                    &partial,
                )
            };
            let base = complete(&options.cost).map_err(IllegalAnswer::from)?;
            crate::mana_plain::wished(
                &options.cost,
                &options.sources,
                &options.spend,
                &base,
                |cost| complete(cost).ok(),
            )
            .unwrap_or(base)
        }
        PayChoice::Auto => match &options.proposal {
            Some(proposal) => (**proposal).clone(),
            None => crate::mana::propose(
                &options.cost,
                &options.pool,
                &options.sources,
                options.help(),
                options.life,
                &options.spend,
            )
            .payment
            .ok_or(IllegalAnswer::NotOffered("automatic payment"))?,
        },
    };
    let events = payment_events(
        player, options, tapped, &payment, announced, activate, refer,
    )?;
    Ok(Outcome::Events(events))
}

/// The events of the automatic payment of `options` with nothing announced: the cost of a mana ability used at priority.
pub(crate) fn auto_pay_events(
    state: &GameState,
    player: PlayerId,
    options: &PayOptions,
) -> Result<Vec<Event>, EngineError> {
    let outcome = pay_with(
        player,
        options,
        &unusable(state, player, options),
        PayChoice::Auto,
        Vec::new(),
        &|option, taken| mana_ability::logged_activation(state, player, option, taken),
        &|id| state.object(id).map(crate::object::GameObject::reference),
    )?;
    match outcome {
        Outcome::Events(events) => Ok(parts::mill::in_turn(state, player, events)),
        _ => Err(IllegalAnswer::NotOffered("automatic payment").into()),
    }
}

#[cfg(test)]
mod tests {
    //! Goal: each payment choice is validated as a whole before it produces events, life is paid in the same step and before the spell goes on the stack, and cancelling follows the options' flag.
    use mtg_core::mana::{ManaCost, ManaType};
    use rstest::rstest;

    use super::*;
    use crate::mana::{ManaOption, ManaPool, ManaSource};

    fn source(object: u64, produces: ManaType) -> ManaOption {
        ManaOption::new(
            ManaSource {
                object: ObjectId(object),
                ability: 0,
            },
            produces,
        )
    }

    fn options_for(
        cost: &str,
        sources: Vec<ManaOption>,
        life: i32,
        can_cancel: bool,
    ) -> PayOptions {
        let cost = ManaCost::parse(cost).unwrap();
        PayOptions {
            spell: ObjectId(9),
            auto_available: crate::mana::auto_payment(
                &cost,
                &ManaPool::default(),
                &sources,
                life,
                &Spend::other(),
            )
            .is_some(),
            proposal: None,
            asked: None,
            ability: None,
            help: Box::default(),
            spend: Box::new(Spend::other()),
            can_cancel,
            announced: Vec::new(),
            attack: false,
            block: false,
            life,
            max_life: max_life_payment(&cost, life),
            cost,
            pool: ManaPool::default(),
            sources,
        }
    }

    fn options(can_cancel: bool) -> PayOptions {
        options_for(
            "{1}{G}",
            vec![source(1, ManaType::Green), source(2, ManaType::White)],
            20,
            can_cancel,
        )
    }

    fn taps(objects: &[u64]) -> Payment {
        Payment {
            taps: objects
                .iter()
                .map(|o| ManaSource {
                    object: ObjectId(*o),
                    ability: 0,
                })
                .collect(),
            ..Payment::default()
        }
    }

    fn outcome(
        options: &PayOptions,
        tapped: &[u64],
        choice: PayChoice,
    ) -> Result<Outcome, EngineError> {
        let tapped: Vec<ObjectId> = tapped.iter().map(|o| ObjectId(*o)).collect();
        let cast = Event::SpellCast {
            player: PlayerId(0),
            object: options.spell,
            choices: Choices::default(),
        };
        pay_choice(PlayerId(0), options, &tapped, choice, vec![cast])
    }

    fn events_of(outcome: Result<Outcome, EngineError>) -> Vec<Event> {
        match outcome {
            Ok(Outcome::Events(events)) => events,
            other => panic!("the payment must be accepted, got {other:?}"),
        }
    }

    #[test]
    fn cancel_follows_the_flag_and_logs_nothing() {
        assert!(matches!(
            outcome(&options(true), &[], PayChoice::Cancel),
            Ok(Outcome::CancelCast)
        ));
        assert_eq!(
            outcome(&options(false), &[], PayChoice::Cancel).unwrap_err(),
            EngineError::Illegal(IllegalAnswer::NotOffered("cancel"))
        );
    }

    #[rstest]
    #[case::manual(PayChoice::Manual(taps(&[1, 2])))]
    #[case::complete_from_nothing(PayChoice::Complete(taps(&[])))]
    #[case::complete_from_one(PayChoice::Complete(taps(&[2])))]
    #[case::auto(PayChoice::Auto)]
    fn every_way_to_pay_casts_and_taps_both_lands(#[case] choice: PayChoice) {
        let events = events_of(outcome(&options(true), &[], choice));
        assert!(matches!(events[0], Event::SpellCast { .. }));
        assert!(
            !events.iter().any(|e| matches!(e, Event::LifePaid { .. })),
            "a plain cost takes no life"
        );
        let tapped: Vec<_> = events
            .iter()
            .filter_map(|e| match e {
                Event::PermanentTapped { object } => Some(object.0),
                _ => None,
            })
            .collect();
        assert_eq!(tapped.len(), 2);
        assert!(tapped.contains(&1) && tapped.contains(&2));
    }

    #[rstest]
    #[case::complete_with_a_tapped_land(PayChoice::Complete(taps(&[2])), &[2])]
    #[case::manual_with_a_tapped_land(PayChoice::Manual(taps(&[1, 2])), &[1])]
    #[case::complete_that_wastes_mana(PayChoice::Complete(taps(&[1, 2, 2])), &[])]
    fn rejected_payments_produce_no_events(#[case] choice: PayChoice, #[case] tapped: &[u64]) {
        assert!(matches!(
            outcome(&options(true), tapped, choice),
            Err(EngineError::Illegal(IllegalAnswer::Payment(_)))
        ));
    }

    fn life_paid(events: &[Event]) -> Vec<u32> {
        events
            .iter()
            .filter_map(|e| match e {
                Event::LifePaid { amount, .. } => Some(*amount),
                _ => None,
            })
            .collect()
    }

    #[rstest]
    #[case::manual(PayChoice::Manual(Payment { life: 2, ..taps(&[1]) }))]
    #[case::complete_that_keeps_the_life(PayChoice::Complete(Payment { life: 2, ..taps(&[]) }))]
    #[case::complete_that_adds_the_life(PayChoice::Complete(taps(&[])))]
    #[case::auto(PayChoice::Auto)]
    fn life_is_paid_once_and_before_the_spell_is_cast(#[case] choice: PayChoice) {
        // {1}{B/P} with a Forest and no Swamp: the Forest pays the generic part, 2 life pays the symbol.
        let options = options_for("{1}{B/P}", vec![source(1, ManaType::Green)], 20, true);
        let events = events_of(outcome(&options, &[], choice));
        assert_eq!(life_paid(&events), [2]);
        assert!(
            matches!(
                events[..],
                [
                    Event::LifePaid {
                        player: PlayerId(0),
                        amount: 2,
                        beyond: 0
                    },
                    Event::SpellCast { .. },
                    ..
                ]
            ),
            "{events:?}"
        );
        let cast_at = events
            .iter()
            .position(|e| matches!(e, Event::SpellCast { .. }));
        let tapped_at = events
            .iter()
            .position(|e| matches!(e, Event::PermanentTapped { .. }));
        assert!(
            cast_at < tapped_at,
            "the mana follows the cast as it always did"
        );
    }

    #[test]
    fn a_payment_with_only_life_spends_no_mana() {
        let options = options_for("{G/P}{G/P}", vec![], 20, true);
        let events = events_of(outcome(&options, &[], PayChoice::Auto));
        assert_eq!(life_paid(&events), [4], "one payment for both symbols");
        assert!(matches!(
            events[..],
            [Event::LifePaid { .. }, Event::SpellCast { .. }]
        ));
    }

    #[rstest]
    #[case::too_much_for_the_cost(PayChoice::Manual(Payment { life: 4, ..taps(&[1]) }))]
    #[case::an_odd_amount(PayChoice::Manual(Payment { life: 1, ..taps(&[1]) }))]
    #[case::more_than_the_life_total(PayChoice::Manual(Payment { life: 2, ..taps(&[1]) }))]
    #[case::life_and_enough_mana(PayChoice::Manual(Payment { life: 2, ..taps(&[1, 2]) }))]
    fn life_that_does_not_fit_is_refused_before_anything_happens(#[case] choice: PayChoice) {
        // One Phyrexian symbol and a life total of 1: no amount of life can be paid.
        let options = options_for(
            "{1}{B/P}",
            vec![source(1, ManaType::Green), source(2, ManaType::Black)],
            1,
            true,
        );
        assert!(matches!(
            outcome(&options, &[], choice),
            Err(EngineError::Illegal(IllegalAnswer::Payment(_)))
        ));
    }

    #[test]
    fn automatic_payment_is_not_offered_when_it_would_take_the_last_life() {
        let options = options_for("{B/P}", vec![], 2, true);
        assert!(!options.auto_available);
        assert_eq!(options.max_life, 2, "paying it by hand is still allowed");
        assert_eq!(
            outcome(&options, &[], PayChoice::Auto).unwrap_err(),
            EngineError::Illegal(IllegalAnswer::NotOffered("automatic payment"))
        );
        let by_hand = events_of(outcome(
            &options,
            &[],
            PayChoice::Manual(Payment {
                life: 2,
                ..Payment::default()
            }),
        ));
        assert_eq!(life_paid(&by_hand), [2]);
    }
}
