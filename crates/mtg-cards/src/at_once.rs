//! Which steps players take at the same time (CR 101.4): a repeat over players whose body only does what players can do at
//! once is one action for all of them, and the review sheet says so.

use crate::cost::CostItem;
use crate::effect::{Effect, branches};
use crate::refs::{Pred, Ref};

/// Whether the players of the repeat act at the same time: a repeat over a group of players whose body only does things
/// players can do at once.
pub fn acts_together(effect: &Effect) -> bool {
    let Effect::RepeatEach {
        over,
        bind,
        effects,
    } = effect
    else {
        return false;
    };
    let each_player = players(over)
        && effects
            .iter()
            .all(|step| at_once(step) && !one_player_again(step, bind));
    each_player || ce8_each_thing(effect) || pays_for_each(effect) || offers_for_each(effect)
}

/// Whether the repeat lets the controller or owner of each of several permanents do one thing with it ("for each permanent
/// chosen this way, its controller may exile it"): each says yes or no in turn order, then all of it is done at once
/// (CR 101.4, 608.2e).
pub fn offers_for_each(effect: &Effect) -> bool {
    let Effect::RepeatEach {
        over,
        bind,
        effects,
    } = effect
    else {
        return false;
    };
    matches!(over, Ref::Each(_) | Ref::Bound(_) | Ref::Target(_))
        && matches!(effects.as_slice(), [Effect::May { who, .. }] if its_player(who, bind))
        && branches(&effects[0])
            .into_iter()
            .flatten()
            .all(|step| matches!(step, Effect::Exile { .. } | Effect::Sacrifice { .. }))
}

/// Whether the reference is the controller or owner of what `bind` names.
fn its_player(who: &Ref, bind: &str) -> bool {
    matches!(who, Ref::ControllerOf(of) | Ref::OwnerOf(of)
        if matches!(&**of, Ref::Bound(name) if name == bind))
}

/// Whether the repeat has the controller or owner of each of several permanents pay life or mana for it or have something
/// done ("for each creature, its controller sacrifices it unless they pay X life"): every player chooses for all of theirs
/// in turn order, then all of it happens at once (CR 101.4).
pub fn pays_for_each(effect: &Effect) -> bool {
    let Effect::RepeatEach {
        over,
        bind,
        effects,
    } = effect
    else {
        return false;
    };
    matches!(over, Ref::Each(_) | Ref::Bound(_))
        && !effects.is_empty()
        && effects.iter().all(|step| {
            matches!(step, Effect::Pay { who, cost, .. }
                if its_player(who, bind)
                    && !cost.0.is_empty()
                    && cost.0.iter().all(|item| matches!(item, CostItem::PayLife(_) | CostItem::Mana(_))))
                && branches(step).into_iter().flatten().all(acts)
        })
}

/// Whether the repeat attaches or moves counters for each of several permanents, which all happen at once after every
/// choice is made ("for each of those tokens, you may attach an Equipment you control to it").
pub fn ce8_each_thing(effect: &Effect) -> bool {
    fn moves(step: &Effect) -> bool {
        matches!(step, Effect::Attach { .. } | Effect::MoveCounters { .. })
            || matches!(step, Effect::May { .. }) && branches(step).into_iter().flatten().any(moves)
    }
    fn chooses_or_moves(step: &Effect) -> bool {
        match step {
            Effect::May { .. } => branches(step).into_iter().flatten().all(chooses_or_moves),
            Effect::Choose { .. } | Effect::ChooseValue { .. } => true,
            _ => moves(step),
        }
    }
    let Effect::RepeatEach { over, effects, .. } = effect else {
        return false;
    };
    matches!(over, Ref::Each(_) | Ref::Bound(_))
        && effects.iter().all(chooses_or_moves)
        && effects.iter().any(moves)
        || one_deed_for_each(effect)
}

/// Whether the repeat does one thing for each of several permanents, each number taken before any of it is done: it puts
/// counters on each or gives it something ("double the power of each creature you control"), or each deals its damage
/// ("each creature deals damage to itself equal to its power"), all of it at once (CR 608.2f).
fn one_deed_for_each(effect: &Effect) -> bool {
    let Effect::RepeatEach {
        over,
        bind,
        effects,
    } = effect
    else {
        return false;
    };
    matches!(over, Ref::Each(_) | Ref::Bound(_) | Ref::Target(_))
        && match effects.as_slice() {
            [Effect::DealDamage { .. }] => true,
            [
                Effect::PutCounters {
                    on: Ref::Bound(on), ..
                }
                | Effect::Continuous {
                    affected: Ref::Bound(on),
                    ..
                },
            ] => on == bind,
            _ => false,
        }
}

/// Whether the step has one player search or choose from cards of their own again and again, once for each player of the
/// repeat ("for each opponent who does, return a creature card from your graveyard"), or take the top card of one library:
/// each pass sees what the one before it took.
fn one_player_again(step: &Effect, each: &str) -> bool {
    match step {
        Effect::Search { who, .. } | Effect::LookAtTop { who, .. } => {
            !matches!(who, Ref::Bound(name) if name == each)
        }
        Effect::Choose {
            who: Ref::You,
            from: Ref::Each(pool),
            ..
        } => pool.0.iter().any(|filter| {
            matches!(
                filter,
                Pred::OwnedBy(Ref::You) | Pred::ControlledBy(Ref::You)
            )
        }),
        _ => branches(step)
            .into_iter()
            .flatten()
            .any(|inner| one_player_again(inner, each)),
    }
}

/// How the passes of a repeat follow each other, in the words of the review sheet: nothing where only things are repeated
/// for and each pass stands alone.
pub fn passes_words(effect: &Effect) -> &'static str {
    let Effect::RepeatEach {
        over,
        bind,
        effects,
    } = effect
    else {
        return "";
    };
    let of_players = match over {
        // A name holds players when a step of the body is done by it.
        Ref::Bound(_) => effects.iter().any(|step| done_by(step, bind)),
        over => players(over),
    };
    if ce8_each_thing(effect)
        || pays_for_each(effect)
        || offers_for_each(effect)
        || of_players && acts_together(effect)
    {
        " (all choose first, then all of it happens at once)"
    } else if of_players {
        " (one after another: each finishes before the next begins)"
    } else {
        ""
    }
}

/// Whether the step or one inside it is done by the player `name` holds.
fn done_by(step: &Effect, name: &str) -> bool {
    let by_name = serde_json::to_value(step).is_ok_and(|value| {
        value
            .as_object()
            .and_then(|step| step.values().next())
            .and_then(|fields| fields.get("who")?.get("Bound")?.as_str())
            .is_some_and(|who| who == name)
    });
    by_name
        || branches(step)
            .into_iter()
            .flatten()
            .any(|inner| done_by(inner, name))
}

/// Whether the reference can be a group of players; a name is one when it holds players (the engine asks what it holds).
fn players(over: &Ref) -> bool {
    if let Ref::Union(several) = over {
        return several
            .iter()
            .all(|one| players(one) || matches!(one, Ref::You | Ref::Defending | Ref::Triggering));
    }
    matches!(
        over,
        Ref::EachPlayer
            | Ref::Opponents
            | Ref::OtherPlayers
            | Ref::OpponentsOf(_)
            | Ref::PlayersWhere { .. }
            | Ref::Bound(_)
    )
}

/// Whether the step is one that players can do at once with the others.
fn at_once(step: &Effect) -> bool {
    // What one player's answer counters is gone before the next is asked.
    if matches!(step, Effect::Counter { .. }) {
        return false;
    }
    if acts(step) || chooses(step) {
        return true;
    }
    matches!(
        step,
        Effect::If { .. } | Effect::May { .. } | Effect::OneOf { .. } | Effect::Pay { .. }
    ) && branches(step).into_iter().flatten().all(at_once)
}

/// Whether the step is a choice or a look, which each player makes in their turn, before anyone acts.
const fn chooses(step: &Effect) -> bool {
    matches!(
        step,
        Effect::Choose { .. }
            | Effect::ChooseValue { .. }
            | Effect::ChooseAtRandom { .. }
            | Effect::Bind { .. }
            | Effect::Let { .. }
            | Effect::Reveal { .. }
            | Effect::LookAtTop { .. }
            | Effect::Search { .. }
            | Effect::Remember { .. }
            | Effect::RememberValue { .. }
    )
}

/// Whether the step does something to the game that all the players do at the same time.
pub fn acts(step: &Effect) -> bool {
    match step {
        Effect::Sacrifice { .. }
        | Effect::SacrificeUpTo { .. }
        | Effect::Destroy { .. }
        | Effect::Counter { .. }
        | Effect::Exile { .. }
        | Effect::Move { .. }
        | Effect::Discard { .. }
        | Effect::Draw { .. }
        | Effect::Mill { .. }
        | Effect::Scry { .. }
        | Effect::Shuffle { .. }
        | Effect::LoseLife { .. }
        | Effect::GainLife { .. }
        | Effect::DealDamage { .. }
        | Effect::CreateToken { .. }
        | Effect::PutCounters { .. }
        | Effect::RemoveCounters { .. }
        | Effect::MoveCounters { .. }
        | Effect::Attach { .. }
        | Effect::Tap { .. }
        | Effect::Untap { .. }
        | Effect::Goad { .. }
        | Effect::EndGoad { .. }
        | Effect::Continuous { .. }
        | Effect::ExileTop { .. }
        | Effect::ExileUntil { .. }
        | Effect::RevealUntil { .. }
        | Effect::SetLife { .. }
        | Effect::Rule { .. }
        | Effect::DelayedTrigger { .. }
        | Effect::Reflexive { .. }
        | Effect::Performed { .. } => true,
        Effect::Together { effects } => effects.iter().all(acts),
        // A payment in mana is made as it is announced (CR 601.2g), so the players pay it one after another.
        Effect::Pay { cost, .. } => !cost.0.is_empty() && cost.0.iter().all(paid_without_mana),
        _ => false,
    }
}

/// Whether the part of a cost is paid with cards, permanents or life.
fn paid_without_mana(item: &CostItem) -> bool {
    match item {
        CostItem::Discard { .. } | CostItem::Sacrifice { .. } | CostItem::PayLife(_) => true,
        CostItem::OneOf(ways) => ways.iter().all(|way| way.0.iter().all(paid_without_mana)),
        _ => false,
    }
}
