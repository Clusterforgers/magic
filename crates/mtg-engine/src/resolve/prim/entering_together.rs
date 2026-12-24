//! "Each player puts a card ... onto the battlefield": every player picks first and the cards enter together (CR 101.4,
//! 608.2). The passes of such a repeat keep their moves back, and the repeat makes them as one when it is done. A repeat
//! inside a process done again and again ("starting with you, each player may put ... Repeat this process") stays one
//! player after another.

use mtg_cards::effect::{Destination, Effect};
use mtg_cards::refs::{Pred, Ref};

use super::repeat_each::repeat_at;
use crate::resolve::{CLEAR, Cx, Next, ResolveError, Run, tree};

/// The move the passes of the repeat keep back: each player it runs over picks cards of their own and puts them onto the
/// battlefield, with nothing after it but the shuffle of their library searched, and the move is the same in every pass
/// but for the cards. One player who picks in every pass picks among the cards the passes before left.
fn kept_move(repeat: &Effect) -> Option<&Effect> {
    let Effect::RepeatEach { bind, effects, .. } = repeat else {
        return None;
    };
    let player = Ref::Bound(bind.clone());
    let (picked, moved) = match effects.as_slice() {
        [
            Effect::Choose {
                who,
                from: Ref::Each(cards),
                bind,
                ..
            },
            moved,
        ] if *who == player && cards.0.contains(&Pred::OwnedBy(player.clone())) => (bind, moved),
        [
            Effect::Search {
                who,
                of: None,
                bind,
                ..
            },
            moved,
            Effect::Shuffle { .. },
        ] if *who == player => (bind, moved),
        _ => return None,
    };
    let Effect::Move {
        what: Ref::Bound(what),
        to: to @ Destination::Battlefield { .. },
        bind: None,
    } = moved
    else {
        return None;
    };
    let same_each_pass = !super::repeat_each::names_item(to, bind);
    (what == picked && same_each_pass).then_some(moved)
}

/// The name under which the cards of the passes so far are kept; no card can write it, since a name has no `?`.
fn kept_name(repeat: &[usize]) -> String {
    let path: Vec<String> = repeat.iter().map(ToString::to_string).collect();
    format!("?entering {}", path.join("."))
}

/// Whether the repeat at `at` is part of a process that is done again and again.
fn in_a_process(effects: &[Effect], chosen: &[usize], at: &[usize]) -> bool {
    (1..at.len()).step_by(2).any(|end| {
        matches!(
            at.get(..end)
                .and_then(|holder| tree::effect_at(effects, chosen, holder)),
            Some(Effect::RepeatWhile { .. })
        )
    })
}

/// The step of a move a pass keeps back, for the effect that runs in the list `effects`: the cards are noted and nothing
/// moves yet. `None` for every other step, which runs as it is.
pub(in crate::resolve) fn keep_back(
    cx: &Cx<'_>,
    effects: &[Effect],
    chosen: &[usize],
    effect: &Effect,
) -> Result<Option<Run>, ResolveError> {
    let position = cx.resolving.position();
    let Effect::Move { what, .. } = effect else {
        return Ok(None);
    };
    let Some(at) = position
        .len()
        .checked_sub(2)
        .and_then(|end| position.get(..end))
        .filter(|at| !at.is_empty())
    else {
        return Ok(None);
    };
    let kept = tree::effect_at(effects, chosen, at)
        .and_then(kept_move)
        .is_some_and(|kept| kept == effect);
    if !kept || in_a_process(effects, chosen, at) {
        return Ok(None);
    }
    let name = kept_name(at);
    let before = cx.resolving.bindings().get(&name).cloned();
    let mut bound = Vec::new();
    if before.is_some() {
        bound.push((format!("{CLEAR}{name}"), Vec::new()));
    }
    let mut cards = before.unwrap_or_default();
    for card in cx.scope.refs(what)? {
        if !cards.contains(&card) {
            cards.push(card);
        }
    }
    bound.push((name, cards));
    Ok(Some(Run::Done {
        events: Vec::new(),
        bound,
        snapshots: Vec::new(),
        next: Next::Sibling,
    }))
}

/// The end of the repeat that runs: the moves its passes kept back, made together; `None` when they kept none.
pub(super) fn enter(cx: &Cx<'_>, repeat: &Effect) -> Result<Option<Run>, ResolveError> {
    let name = kept_name(&repeat_at(cx));
    if !cx.resolving.bindings().contains_key(&name) {
        return Ok(None);
    }
    let Some(Effect::Move { to, .. }) = kept_move(repeat) else {
        return Ok(None);
    };
    let together = Effect::Move {
        what: Ref::Bound(name.clone()),
        to: to.clone(),
        bind: None,
    };
    let mut run = super::run(cx, &together)?;
    if let Run::Done { bound, .. } = &mut run {
        bound.push((format!("{CLEAR}{name}"), Vec::new()));
    }
    Ok(Some(run))
}
