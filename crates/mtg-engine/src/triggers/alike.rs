//! Which triggers of several equal cards do the same in every order, so that nobody is asked for one: two Rhystic
//! Studies on one spell, two Soul Wardens on one creature.
//!
//! Two triggers of different cards differ only in which card they come from and what they triggered on. Where the
//! effects can read neither, swapping them changes nothing. The list of such effects is short on purpose: whatever is
//! not on it is the controller's to order.

use mtg_cards::ability::Ability;
use mtg_cards::cost::{Cost, CostItem};
use mtg_cards::effect::{Effect, TokenRef};
use mtg_cards::refs::{Bounds, Ref, TargetSpec, Targetable};
use mtg_cards::value::Amount;

use super::queue::PendingTrigger;
use crate::object::GameObject;
use crate::state::GameState;

/// What the effects of a trigger read beside the table.
#[derive(Debug, Clone, Copy, Default)]
struct Reads {
    /// What it triggered on: the player or object the event was about.
    cause: bool,
    /// What its source is like: the colour, keywords and types of what deals the damage.
    source: bool,
}

/// Whether `one` and each of `others` do the same whichever goes first, though different cards have them: equal cards with
/// one rule, no target but players and "any target", no "if" and no limit, whose effects read neither which of the cards
/// they come from nor, unless both triggered on the same thing, what they triggered on.
pub(super) fn all_alike<'a>(
    state: &GameState,
    one: &PendingTrigger,
    mut others: impl Iterator<Item = &'a PendingTrigger>,
) -> bool {
    interchangeable(one).is_some_and(|reads| others.all(|other| swapped(state, one, other, reads)))
}

/// What the effects of `one` read beside the table, when nothing else tells it from an equal trigger.
fn interchangeable(one: &PendingTrigger) -> Option<Reads> {
    let Ability::Triggered {
        intervening_if: None,
        limit: None,
        targets,
        effects,
        ..
    } = one.rules()
    else {
        return None;
    };
    let mut reads = Reads::default();
    (one.trigger.delayed.is_none()
        && targets.iter().all(|target| aimed(target, &mut reads))
        && effects.iter().all(|effect| plain(effect, &mut reads)))
    .then_some(reads)
}

/// Whether `other` is a trigger equal to `one`, whose effects read `reads`.
fn swapped(state: &GameState, one: &PendingTrigger, other: &PendingTrigger, reads: Reads) -> bool {
    let (a, b) = (&one.trigger, &other.trigger);
    let same_cause =
        || a.cause.subjects == b.cause.subjects && a.cause.snapshots == b.cause.snapshots;
    let same_looks = || {
        a.snapshot.characteristics == b.snapshot.characteristics
            && a.snapshot.keywords == b.snapshot.keywords
    };
    b.delayed.is_none()
        && (std::ptr::eq(one.rules(), other.rules()) || one.rules() == other.rules())
        && same_card(state, one, other)
        && (!reads.cause || same_cause())
        && (!reads.source || same_looks())
}

/// Whether `target` is one that every equal trigger may aim at alike: its controller chooses as each goes on the stack.
/// What the source is like can keep it off a target (protection).
fn aimed(target: &TargetSpec, reads: &mut Reads) -> bool {
    reads.source = true;
    target.divide.is_none()
        && matches!(
            target.what,
            Targetable::AnyTarget | Targetable::Player | Targetable::Opponent
        )
        && matches!(
            target.bounds,
            Bounds {
                min: Amount::Fixed(_),
                max: Some(Amount::Fixed(_)),
                ..
            }
        )
}

/// Whether both come from face-up cards of one name.
fn same_card(state: &GameState, one: &PendingTrigger, other: &PendingTrigger) -> bool {
    let name = |entry: &PendingTrigger| {
        state
            .source_object(entry.trigger.source.id)
            .filter(|object| object.face_down().is_none())
            .map(GameObject::card)
    };
    match (name(one), name(other)) {
        (Some(a), Some(b)) => std::ptr::eq(a, b) || a.name == b.name,
        _ => false,
    }
}

/// Whether `effect` is one whose outcome reads nothing of its source but what `reads` then says.
fn plain(effect: &Effect, reads: &mut Reads) -> bool {
    match effect {
        Effect::Draw { who, count, bind } | Effect::Mill { who, count, bind } => {
            bind.is_none() && fixed(count) && player(who, reads)
        }
        Effect::Surveil {
            who,
            count,
            bind,
            kept,
        } => bind.is_none() && kept.is_none() && fixed(count) && player(who, reads),
        Effect::GainLife { who, amount } | Effect::LoseLife { who, amount } => {
            fixed(amount) && player(who, reads)
        }
        Effect::DealDamage {
            source: None,
            to,
            amount,
            excess: None,
            ..
        } => {
            reads.source = true;
            fixed(amount) && player(to, reads)
        }
        Effect::Scry { who, count }
        | Effect::CreateToken {
            who,
            token: TokenRef::Named(_) | TokenRef::Custom(_),
            count,
            attacking: false,
            against: None,
            blocking: None,
            bind: None,
            ..
        } => fixed(count) && player(who, reads),
        Effect::May { who, effects, bind } => {
            bind.is_none()
                && player(who, reads)
                && effects.iter().all(|effect| plain(effect, reads))
        }
        Effect::Pay {
            who,
            cost,
            times,
            paid,
            unpaid,
        } => {
            only_mana(cost)
                && fixed(times)
                && player(who, reads)
                && paid.iter().chain(unpaid).all(|effect| plain(effect, reads))
        }
        _ => false,
    }
}

/// Whether `cost` is a printed amount of mana and nothing else.
fn only_mana(cost: &Cost) -> bool {
    !cost.has_x() && cost.0.iter().all(|item| matches!(item, CostItem::Mana(_)))
}

/// Whether `amount` is the same number whatever happened before.
const fn fixed(amount: &Amount) -> bool {
    matches!(amount, Amount::Fixed(_))
}

/// Whether `who` names players without the source: you, others by their seat, the target chosen, or whom the event was about.
const fn player(who: &Ref, reads: &mut Reads) -> bool {
    match who {
        Ref::You | Ref::Opponents | Ref::EachPlayer | Ref::OtherPlayers | Ref::Target(_) => true,
        Ref::Triggering | Ref::TriggeringPlayer => {
            reads.cause = true;
            true
        }
        _ => false,
    }
}
