//! Payments in an effect: "you may pay {1}. If you do, draw a card." (`Pay` with `paid` effects) and "... unless that
//! player pays {2}", "... unless that player pays 3 life", "... unless you discard a card" (`Pay` with `unpaid` effects).
//! The cost is one part: mana, life, energy, a discard or, after "you may", a sacrifice. Read from the wording and
//! written back.

use super::amounts::{cards, cards_text, points, points_text};
use super::costs;
use super::effects::{mana_cost, one_sentence};
use super::tokens::Reader;
use crate::cost::{Cost, CostItem};
use crate::effect::Effect;
use crate::refs::Ref;
use crate::value::{Amount, Condition};

/// "If you do, discard a card." after a sentence that was a "you may": the sentence runs when the player accepted it
/// (CR 608.2c), which an `If` of `Performed` asks. After any other sentence it is not read.
pub fn after_may(r: &mut Reader<'_>, effects: &mut Vec<Effect>) -> Option<()> {
    matches!(
        effects.last()?,
        Effect::May { .. } | Effect::CastFromZone { .. }
    )
    .then_some(())?;
    r.need("if you do")?;
    r.punct(',').then_some(())?;
    let then = one_sentence(r)?;
    r.sentence_end().then(|| {
        effects.push(Effect::If {
            condition: Condition::Performed,
            then,
            otherwise: Vec::new(),
        });
    })
}

/// "You may pay {1}. If you do, draw a card.", "You may pay 2 life. If you do, ...", "You may sacrifice a creature. If
/// you do, ...": the player pays or not, and the sentence after "if you do" follows a payment.
pub fn may_pay(r: &mut Reader<'_>) -> Option<Vec<Effect>> {
    r.word("then");
    r.need("you may")?;
    let mut counted = None;
    let mut x_paid = false;
    let cost = if r.word("pay") {
        if let Some((cost, amount)) = r.attempt(super::c10_pa_pay_x::c10_pa_x_life) {
            counted = Some(amount);
            cost
        } else if let Some(cost) = r.attempt(w6c_x_mana) {
            x_paid = true;
            cost
        } else {
            after_pay(r)?
        }
    } else {
        let cost = costs::cost(r)?;
        // A payment the player announces (an X) is not asked in the middle of a resolution.
        let more = super::t20e_payments::t20e_may_cost(r, &cost);
        (more
            || matches!(
                cost.0.as_slice(),
                [CostItem::Discard {
                    count: Amount::Fixed(_),
                    filter: None
                } | CostItem::Sacrifice {
                    count: Amount::Fixed(_),
                    ..
                } | CostItem::Forage]
            ))
        .then_some(cost)?
    };
    r.sentence_end().then_some(())?;
    let reflexive = super::w20b_reflexive::w20b_payment_link(r)?;
    // The X the payer announces is the X of the sentence after "if you do".
    let x_free = r.x_free;
    r.x_free |= x_paid;
    let from = r.targets.len();
    // "the discarded card's mana value" after "if you do" names what the payment took, unless the ability's own cost
    // took something (then it names that).
    // Only a payment that pays mana and takes objects ("pay {1}{R} and discard a card"); a sacrifice alone binds its own
    // name ("the sacrificed creature").
    let took = !r.paid
        && costs::takes_objects(&cost)
        && cost.0.iter().any(|item| matches!(item, CostItem::Mana(_)));
    r.paid |= took;
    let mut paid = super::t20e_payments::t20e_returned(r).or_else(|| one_sentence(r));
    // Every sentence after "When you do" is the reflexive trigger (CR 603.12): "It gains trample until end of turn."
    while reflexive && paid.is_some() && r117_04_more(r) {
        r.punct('.');
        paid = paid.zip(one_sentence(r)).map(|(mut first, more)| {
            first.extend(more);
            first
        });
    }
    r.paid &= !took;
    r.x_free = x_free;
    let mut paid = paid?;
    // Only a "When you do" whose steps choose a target reads here; the other reflexive wordings stay unread.
    (!reflexive || r.targets.len() > from).then_some(())?;
    if let Some(amount) = &counted {
        paid = super::c10_pa_pay_x::c10_pa_put_in(r, paid, amount);
    }
    if reflexive {
        paid = vec![super::w20b_reflexive::w20b_trigger(r, from, &paid)?];
    }
    // A target chosen before the payment that names the X paid: the payment is sized by the target.
    let (cost, times) = if x_paid && !reflexive {
        super::r117_04_x_target::r117_04_sized(&mut r.targets, from, &cost)
            .unwrap_or((cost, Amount::one()))
    } else {
        (cost, Amount::one())
    };
    Some(vec![Effect::Pay {
        who: Ref::You,
        cost,
        times,
        paid,
        unpaid: Vec::new(),
    }])
}

/// Whether another sentence of the effects follows: a period, then neither the end nor a restriction.
fn r117_04_more(r: &mut Reader<'_>) -> bool {
    r.lookahead(|r| {
        (r.punct('.') && !r.end() && !super::abilities::at_restriction(r)).then_some(())
    })
    .is_some()
}

/// After "you may pay": mana with an `{X}` the payer announces once they say yes ("{X}{R}"); the X of the sentence after it is
/// that one, whatever the mana cost of the card.
fn w6c_x_mana(r: &mut Reader<'_>) -> Option<Cost> {
    let mut text = String::new();
    while let Some(symbol) = r.symbol() {
        text.push('{');
        text.push_str(symbol);
        text.push('}');
    }
    let cost: crate::mana::ManaCostX = text.parse().ok()?;
    cost.has_x().then(|| Cost::mana(cost))
}

/// What follows "unless": who pays and what, for the sentence before it (`unpaid`).
pub fn unless(r: &mut Reader<'_>, unpaid: &[Effect]) -> Option<(Ref, Cost)> {
    let who = if r.words("its controller") {
        // The controller of a countered spell: the only object a sentence names.
        let countered = matches!(
            unpaid,
            [Effect::Counter {
                what: Ref::Target(0),
                ..
            }]
        );
        countered.then(|| Ref::ControllerOf(Box::new(Ref::Target(0))))?
    } else if r.that_player && r.words("that player") {
        Ref::Triggering
    } else if r.words("any player") {
        // The players are asked in turn order until one pays (`Effect::Pay`).
        Ref::EachPlayer
    } else if r.words("you") {
        // A player who pays so that a counter or a choice they made does not happen is not one the table reads.
        let nonsense = unpaid
            .iter()
            .any(|effect| matches!(effect, Effect::Counter { .. } | Effect::May { .. }));
        (!nonsense).then_some(Ref::You)?
    } else {
        return None;
    };
    let third = who != Ref::You;
    let cost = if r.word(if third { "pays" } else { "pay" }) {
        after_pay(r)?
    } else if r.word(if third { "discards" } else { "discard" }) {
        Cost(vec![CostItem::Discard {
            count: cards(r)?,
            filter: None,
        }])
    } else {
        return None;
    };
    Some((who, cost))
}

/// The cost after "pay": `{2}`, `3 life`, `{E}{E}`.
fn after_pay(r: &mut Reader<'_>) -> Option<Cost> {
    if let Some(mana) = r.attempt(mana_cost) {
        // "{1}{R} and discard a card": the two are paid together.
        let mut mana = mana;
        if let [CostItem::Mana(paid)] = mana.0.as_slice()
            && !paid.has_x()
            && let Some(discard) = r.attempt(costs::r5520_and_discard)
        {
            mana.0.push(discard);
        }
        return Some(mana);
    }
    if let Some(energy) = r.attempt(|r| {
        let before = std::mem::replace(&mut r.x_free, false);
        let energy = costs::energy(r);
        r.x_free = before;
        energy
    }) {
        return Some(Cost(vec![CostItem::PayEnergy(energy)]));
    }
    let amount = points(r)?;
    // A number of life that is X or what a trigger counted is not the payer's to choose.
    matches!(amount, Amount::Fixed(_)).then_some(())?;
    r.word("life").then_some(())?;
    Some(Cost(vec![CostItem::PayLife(amount)]))
}

/// The one part of a payment, as the verb phrase of the player who pays it: "pay {1}", "pay 2 life", "discard a card".
pub(super) fn phrase(cost: &Cost) -> Option<String> {
    let [item] = cost.0.as_slice() else {
        return super::pay_phrases::phrase(cost);
    };
    match item {
        // An `{X}` is announced by the payer ("you may pay {X}{R}").
        CostItem::Mana(mana) => Some(format!("pay {mana}")),
        CostItem::PayLife(amount @ (Amount::Fixed(_) | Amount::X)) => {
            Some(format!("pay {} life", points_text(amount)?))
        }
        CostItem::Discard {
            count: count @ Amount::Fixed(_),
            filter: None,
        } => Some(format!("discard {}", cards_text(count)?)),
        CostItem::SacrificeSelf => Some("sacrifice ~".to_owned()),
        CostItem::ExileSelf => Some("exile ~ from your graveyard".to_owned()),
        CostItem::Forage => Some("forage".to_owned()),
        CostItem::PayEnergy(Amount::Fixed(_))
        | CostItem::ExiledToGraveyard {
            count: Amount::Fixed(_),
            ..
        }
        | CostItem::ReturnToHand {
            count: Amount::Fixed(_),
            ..
        }
        | CostItem::Sacrifice {
            count: Amount::Fixed(_),
            ..
        } => lower(&costs::text(cost)?),
        _ => super::pay_phrases::phrase(cost),
    }
}

fn lower(text: &str) -> Option<String> {
    let mut chars = text.chars();
    let first = chars.next()?;
    Some(format!("{}{}", first.to_lowercase(), chars.as_str()))
}

/// "you may pay {1}. If you do, draw a card": the payment and the sentence that follows it.
pub fn may_pay_text(cost: &Cost, paid: &str) -> Option<String> {
    Some(format!("you may {}. If you do, {paid}", phrase(cost)?))
}

/// "unless they sacrifice a creature of their choice": another player sacrifices a permanent so that the sentence before
/// does not happen to them.
pub fn unless_sacrifice_text(who: &Ref, cost: &Cost) -> Option<String> {
    let [
        CostItem::Sacrifice {
            count: Amount::Fixed(1),
            ..
        },
    ] = cost.0.as_slice()
    else {
        return None;
    };
    let phrase = lower(&costs::text(cost)?)?;
    (*who != Ref::You).then(|| format!("unless they {phrase} of their choice"))
}

/// "unless that player pays {2}", "unless you discard a card": what follows the sentence that happens without payment.
pub fn unless_text(payer: &str, who: &Ref, cost: &Cost) -> Option<String> {
    let phrase = phrase(cost)?;
    // A sacrifice is read only after "you may".
    (!phrase.starts_with("sacrifice")).then_some(())?;
    let verb = if *who == Ref::You {
        phrase
    } else {
        let (verb, rest) = phrase.split_once(' ')?;
        format!("{verb}s {rest}")
    };
    Some(format!("unless {payer} {verb}"))
}
