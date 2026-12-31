//! Damage a payment deals to the payer: a painland, and a triggered mana ability that deals damage with its mana (Barbflare
//! Gremlin), take life while the mana is made, which is before a cost is paid (CR 601.2g, 601.2h, 605.4a). A payment that
//! also pays life pays it with what the damage leaves. Damage alone bars nothing: a player may tap a painland at 1 life.
//!
//! The planners of `mana.rs` ask here only when a source takes life. They plan with the life total, then again with less
//! until what they plan fits; when nothing does they plan without the sources that deal damage. Life a source asks
//! (Mana Confluence) counts with the life paid for symbols.

use mtg_cards::effect::Effect;
use mtg_cards::refs::Ref;
use mtg_core::ids::PlayerId;

use crate::Event;
use crate::combat::DamageTarget;
use crate::error::PaymentError;
use crate::mana::{ManaOption, Payment, keeps_some};
use crate::spend::Spend;

/// The life `effects`, done with the mana of a tap, take from the player `named` stands for: fixed damage and life loss.
pub(crate) fn taken_from(effects: &[Effect], named: &[Ref]) -> u32 {
    let one = |effect: &Effect| match effect {
        Effect::DealDamage {
            to: who, amount, ..
        }
        | Effect::LoseLife { who, amount }
            if named.contains(who) =>
        {
            amount.fixed().unwrap_or(0)
        }
        Effect::If {
            then, otherwise, ..
        } => taken_from(then, named).max(taken_from(otherwise, named)),
        _ => 0,
    };
    effects.iter().map(one).fold(0, u32::saturating_add)
}

/// Whether `effects`, done with the mana of a tap, are nothing but fixed damage or life loss to its player.
pub(crate) fn only_hurt(effects: &[Effect]) -> bool {
    !effects.is_empty()
        && effects.iter().all(|effect| match effect {
            Effect::DealDamage {
                to: who, amount, ..
            }
            | Effect::LoseLife { who, amount } => {
                *who == Ref::You && amount.fixed().is_some_and(|taken| taken > 0)
            }
            _ => false,
        })
}

/// Whether a source takes life from the payer: damage it deals or life it asks.
pub(crate) fn any(sources: &[ManaOption]) -> bool {
    sources
        .iter()
        .any(|option| option.ce8_dealt > 0 || option.life > 0)
}

/// What a payment takes from the life total.
struct Taken {
    /// Life paid: for symbols and by the sources that ask it.
    paid: i64,
    /// Damage the sources deal.
    dealt: i64,
}

/// What `payment` takes with `sources`.
fn taken(payment: &Payment, sources: &[ManaOption]) -> Taken {
    let mut taken = Taken {
        paid: i64::from(payment.life),
        dealt: 0,
    };
    for tap in &payment.taps {
        if let Some(option) = sources.iter().find(|option| option.source == *tap) {
            taken.paid += i64::from(option.life);
            taken.dealt += i64::from(option.ce8_dealt);
        }
    }
    taken
}

/// Whether the life that is left pays what the payment pays after the damage. `reserved` is the life other parts of the
/// cost pay, already taken off `life`; with `spare` some of it has to be left.
fn fits(taken: &Taken, life: i32, reserved: u32, spare: bool) -> bool {
    if taken.paid == 0 && (taken.dealt == 0 || reserved == 0) {
        return true;
    }
    taken.paid + taken.dealt + i64::from(spare) <= i64::from(life)
}

/// Finds a payment with a life total and a list of sources.
type Plan<'a> = &'a dyn Fn(i32, &[ManaOption]) -> Option<Payment>;

/// The payment `plan` finds that its own damage leaves the life to pay, and some more beyond what the player chose
/// themselves: `kept` is that part, whose sources stay.
fn fitting(
    sources: &[ManaOption],
    life: i32,
    spend: &Spend,
    kept: &Payment,
    plan: Plan<'_>,
) -> Option<Payment> {
    let fits = |payment: &Payment| {
        let spare = payment.life > kept.life || kept.taps.len() < payment.taps.len();
        fits(&taken(payment, sources), life, spend.ce8_reserved, spare)
    };
    let mut left = life;
    while let Some(payment) = plan(left, sources) {
        if fits(&payment) {
            return Some(payment);
        }
        let takes = taken(&payment, sources);
        // With no life paid less of it changes nothing: only other sources do.
        if takes.paid == 0 || left <= 0 {
            break;
        }
        let after = i64::from(life) - takes.dealt;
        left = i32::try_from(after.clamp(0, i64::from(left - 1))).unwrap_or(0);
    }
    // The sources that ask life are there only while the payer keeps some after all of them (`mana::usable`).
    let asking = keeps_some(sources, spend, life);
    let harmless: Vec<ManaOption> = sources
        .iter()
        .filter(|option| {
            (option.ce8_dealt == 0 && (option.life == 0 || asking))
                || kept.taps.contains(&option.source)
        })
        .cloned()
        .collect();
    plan(life, &harmless).filter(fits)
}

/// [`crate::mana::auto_payment_with`] by `plan` over sources that deal damage.
pub(crate) fn auto(
    sources: &[ManaOption],
    life: i32,
    spend: &Spend,
    plan: Plan<'_>,
) -> Option<Payment> {
    fitting(sources, life, spend, &Payment::default(), plan)
}

/// Completes a payment with a life total and a list of sources.
type Completes<'a> = &'a dyn Fn(i32, &[ManaOption]) -> Result<Payment, PaymentError>;

/// [`crate::mana::complete_payment_with`] by `plan` over sources that deal damage.
pub(crate) fn complete(
    sources: &[ManaOption],
    life: i32,
    spend: &Spend,
    partial: &Payment,
    plan: Completes<'_>,
) -> Result<Payment, PaymentError> {
    let found = fitting(sources, life, spend, partial, &|life, sources| {
        plan(life, sources).ok()
    });
    found.ok_or_else(|| {
        plan(life, sources).map_or_else(
            |error| error,
            |payment| too_much(&taken(&payment, sources), life),
        )
    })
}

/// Refuses a payment whose damage leaves too little of the life it pays.
pub(crate) fn check(
    payment: &Payment,
    sources: &[ManaOption],
    life: i32,
    spend: &Spend,
) -> Result<(), PaymentError> {
    let takes = taken(payment, sources);
    if fits(&takes, life, spend.ce8_reserved, false) {
        Ok(())
    } else {
        Err(too_much(&takes, life))
    }
}

/// The refusal: what is to be paid, and the life the damage leaves for it.
fn too_much(takes: &Taken, life: i32) -> PaymentError {
    let left = i64::from(life) - takes.dealt;
    PaymentError::NotEnoughLife {
        paid: u32::try_from(takes.paid).unwrap_or(u32::MAX),
        have: i32::try_from(left).unwrap_or(i32::MIN),
    }
}

/// Refuses events that pay life the payer no longer has by then: damage that a replacement effect made more is not in the
/// plan.
pub(crate) fn affords(player: PlayerId, life: i32, events: &[Event]) -> Result<(), PaymentError> {
    let mut left = i64::from(life);
    for event in events {
        match event {
            Event::DamageDealt {
                target: DamageTarget::Player(hit),
                amount,
                ..
            } if *hit == player => {
                left -= i64::from(*amount);
            }
            Event::LifePaid {
                player: by, amount, ..
            } if *by == player => {
                if *amount > 0 && i64::from(*amount) > left {
                    return Err(PaymentError::NotEnoughLife {
                        paid: *amount,
                        have: i32::try_from(left).unwrap_or(i32::MIN),
                    });
                }
                left -= i64::from(*amount);
            }
            _ => {}
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    //! Goal: over every small set of lands that deal damage or ask life, each cost with symbols life pays, each life total
    //! and life reserved for other parts of the cost: the automatic payment is one the game takes and leaves life when it
    //! pays any, what can be afforded is what some payment pays, and damage alone bars nothing.
    use mtg_core::ids::ObjectId;
    use mtg_core::mana::{ManaCost, ManaType};
    use rstest::rstest;

    use super::*;
    use crate::mana::{
        ManaPool, ManaSource, auto_payment, can_afford, check_payment, complete_payment,
    };

    /// The kinds of land: what each makes, the damage it deals and the life it asks.
    const KINDS: [(ManaType, u32, u32); 5] = [
        (ManaType::Black, 0, 0),
        (ManaType::Black, 1, 0),
        (ManaType::Blue, 1, 0),
        (ManaType::Black, 0, 1),
        (ManaType::Blue, 1, 1),
    ];

    fn land(at: usize, kind: usize) -> ManaOption {
        let (produces, dealt, life) = KINDS[kind];
        let source = ManaSource {
            object: ObjectId(u64::try_from(at).unwrap()),
            ability: 0,
        };
        ManaOption {
            extra: dealt > 0 || life > 0,
            ce8_dealt: dealt,
            life,
            ..ManaOption::new(source, produces)
        }
    }

    /// Every list of up to three lands, each multiset once.
    fn boards() -> Vec<Vec<ManaOption>> {
        let mut lists: Vec<Vec<usize>> = vec![Vec::new()];
        let mut from = 0;
        for _ in 0..3 {
            let until = lists.len();
            for at in from..until {
                let last = lists[at].last().copied().unwrap_or(0);
                for kind in last..KINDS.len() {
                    let mut more = lists[at].clone();
                    more.push(kind);
                    lists.push(more);
                }
            }
            from = until;
        }
        lists
            .into_iter()
            .map(|list| {
                (list
                    .into_iter()
                    .enumerate()
                    .map(|(at, kind)| land(at, kind)))
                .collect()
            })
            .collect()
    }

    /// Every payment that taps some of the lands and pays some life.
    fn payments(board: &[ManaOption]) -> Vec<Payment> {
        (0..1usize << board.len())
            .flat_map(|picked| {
                let taps: Vec<ManaSource> = (board.iter().enumerate())
                    .filter(|(at, _)| picked & (1 << at) != 0)
                    .map(|(_, option)| option.source)
                    .collect();
                [0, 2, 4].map(|life| Payment {
                    taps: taps.clone(),
                    life,
                    ..Payment::default()
                })
            })
            .collect()
    }

    #[rstest]
    fn a_payment_leaves_the_life_it_pays(
        #[values("{B}", "{B/P}", "{1}{B/P}", "{B/P}{B/P}", "{1}{B/P}{B/P}", "{U}{B/P}")] cost: &str,
        #[values(0, 1)] reserved: u32,
    ) {
        let cost = ManaCost::parse(cost).unwrap();
        let pool = ManaPool::default();
        let spend = Spend {
            ce8_reserved: reserved,
            ..Spend::other()
        };
        for board in boards() {
            for life in 1..8 {
                let taken: Vec<Payment> = payments(&board)
                    .into_iter()
                    .filter(|p| check_payment(&cost, &pool, &board, &[], life, &spend, p).is_ok())
                    .collect();
                for payment in &taken {
                    let takes = super::taken(payment, &board);
                    let alone = takes.paid == 0 && (reserved == 0 || takes.dealt == 0);
                    assert!(alone || takes.paid + takes.dealt <= i64::from(life));
                }
                let told = format!("{cost} at {life} life with {board:?}");
                let affords = can_afford(&cost, &pool, &board, life, &spend);
                assert_eq!(affords, !taken.is_empty(), "{told}");
                let auto = auto_payment(&cost, &pool, &board, life, &spend);
                if let Some(auto) = &auto {
                    assert!(taken.contains(auto), "{told}: {auto:?}");
                    let takes = super::taken(auto, &board);
                    assert!(
                        takes.paid == 0 || takes.paid + takes.dealt < i64::from(life),
                        "{told}"
                    );
                }
                let whole =
                    complete_payment(&cost, &pool, &board, &[], life, &spend, &Payment::default());
                assert_eq!(whole.is_ok(), auto.is_some(), "{told}");
            }
        }
    }

    #[rstest]
    #[case::just_enough(5, 1, 4, true)]
    #[case::one_short(4, 1, 4, false)]
    #[case::nothing_paid(1, 3, 0, true)]
    fn events_pay_only_life_that_is_there(
        #[case] life: i32,
        #[case] dealt: u32,
        #[case] paid: u32,
        #[case] fine: bool,
    ) {
        let player = PlayerId::from_index(0);
        let mut events = vec![Event::DamageDealt {
            source: ObjectId(1),
            target: DamageTarget::Player(player),
            amount: dealt,
            deathtouch: false,
            form: crate::combat::DamageForm::Normal,
            toxic: 0,
            unpreventable: false,
        }];
        if paid > 0 {
            events.push(Event::LifePaid {
                player,
                amount: paid,
                beyond: 0,
            });
        }
        assert_eq!(affords(player, life, &events).is_ok(), fine);
        assert!(affords(PlayerId::from_index(1), 0, &events).is_ok());
    }
}
