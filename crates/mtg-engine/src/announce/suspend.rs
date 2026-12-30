//! Suspending a card (CR 702.62a): a special action that does not use the stack. The announcement is only the payment of
//! the suspend cost, which can be backed out of; the events that follow it exile the card face up with its time counters.
//! The payment is shared with foretell (`announce/foretell.rs`).

use mtg_core::ids::{ObjectId, PlayerId};
use mtg_core::mana::{ManaCost, ManaSymbol};

use super::{Done, Next, Phase, x::largest_run};
use crate::cast::payment_decision;
use crate::choose::Target;
use crate::choose::{Choices, NumberOptions};
use crate::counters::CountersChanged;
use crate::decision::{Decision, DecisionKind, PayOptions};
use crate::events::{Event, ZoneCause};
use crate::help::Offered;
use crate::keywords::suspend::time_counter;
use crate::mana::can_afford;
use crate::object::ObjectRef;
use crate::priority::mana_options;
use crate::spend::Spend;
use crate::state::GameState;
use crate::ways;
use crate::zones::Zone;

/// The payment decision of the suspend cost of `card`, or nothing when it cannot be suspended now. Suspend X asks X
/// first (`ChooseNumber`, from the least the keyword allows to the most the player can pay for), kept in `choices.x`, and the card takes X time counters.
pub(super) fn next(
    state: &GameState,
    player: PlayerId,
    card: ObjectId,
    choices: &Choices,
    done: &mut Done,
) -> Next {
    if let Some((mana, symbols, least)) = ways::suspend_x_of(state, card) {
        if !done.x {
            let spend = Spend::other().r111_by(state, player);
            let most = most_x(state, player, card, (&mana, symbols), &spend);
            if most.is_none_or(|most| most < least) {
                return Next::Drop;
            }
            done.asked = Some(Phase::X);
            return Next::Ask(Decision {
                player,
                kind: DecisionKind::ChooseNumber(NumberOptions {
                    source: card,
                    min: least,
                    max: most,
                    except: Vec::new(),
                    text: "Choose a value for X.".to_owned(),
                    can_cancel: true,
                    cost: Some(mana),
                    per_x: symbols,
                    x_left: Box::default(),
                    secret: false,
                }),
            });
        }
        let x = choices.x.unwrap_or(0);
        let cost = mana.with(ManaSymbol::Generic(symbols.saturating_mul(x)));
        return pay(state, player, card, cost, || events(state, card, Some(x)));
    }
    let Some((_, cost)) = ways::suspend_of(state, card) else {
        return Next::Drop;
    };
    pay(state, player, card, cost, || events(state, card, None))
}

/// The payment decision of `cost` for a special action on `card`, which completes with `events` once it is paid. A cost of
/// nothing needs no payment decision, and one that cannot be paid drops the action.
pub(super) fn pay(
    state: &GameState,
    player: PlayerId,
    card: ObjectId,
    cost: ManaCost,
    events: impl FnOnce() -> Option<Vec<Event>>,
) -> Next {
    pay_for(
        state,
        player,
        card,
        (cost, Spend::other().r111_by(state, player)),
        events,
    )
}

/// As [`pay`], for a special action that restricted mana may pay for as `spend` says ("to turn permanents face up").
pub(super) fn pay_for(
    state: &GameState,
    player: PlayerId,
    card: ObjectId,
    (cost, spend): (ManaCost, Spend),
    events: impl FnOnce() -> Option<Vec<Event>>,
) -> Next {
    if cost.mana_value() == 0 {
        return events().map_or(Next::Drop, Next::Commit);
    }
    affordable(state, player, card, cost, spend).map_or(Next::Drop, |options| {
        Next::Ask(Decision {
            player,
            kind: DecisionKind::PayMana(options),
        })
    })
}

/// The payment of `cost` for a special action on `card`, while the player can pay it.
fn affordable(
    state: &GameState,
    player: PlayerId,
    card: ObjectId,
    cost: ManaCost,
    spend: Spend,
) -> Option<PayOptions> {
    payment_decision(
        state,
        player,
        card,
        cost,
        mana_options(state, player),
        Offered::default(),
        spend,
        true,
        0,
    )
    .filter(|options| {
        can_afford(
            &options.cost,
            &options.pool,
            &options.sources,
            options.life,
            &options.spend,
        )
    })
}

/// The most X the player can pay for in a special action on `card` that costs `mana` and X more for each of `symbols`;
/// none when not even X = 0 is paid for.
pub(super) fn most_x(
    state: &GameState,
    player: PlayerId,
    card: ObjectId,
    (mana, symbols): (&ManaCost, u32),
    spend: &Spend,
) -> Option<u32> {
    largest_run(|x| {
        let cost = mana
            .clone()
            .with(ManaSymbol::Generic(symbols.saturating_mul(x)));
        cost.mana_value() == 0 || affordable(state, player, card, cost, spend.clone()).is_some()
    })
}

/// The events of suspending `card`: it is exiled face up and takes its time counters, X of them for suspend X. They come
/// between the life and the mana of the payment.
pub(crate) fn events(state: &GameState, card: ObjectId, x: Option<u32>) -> Option<Vec<Event>> {
    let (fixed, _) = ways::suspend_of(state, card)?;
    let time = match x {
        Some(x) => x,
        None => fixed,
    };
    let object = state.object(card)?;
    let Zone::Hand(_) = object.zone() else {
        return None;
    };
    Some(vec![
        Event::ZoneChanged {
            object: card,
            from: object.zone(),
            to: Zone::Exile,
            cause: ZoneCause::Exiled,
        },
        Event::CountersChanged(CountersChanged {
            on: Target::Object(ObjectRef {
                id: card,
                counter: object.counter() + 1,
            }),
            counter: time_counter(),
            delta: i32::try_from(time).ok()?,
        }),
    ])
}
