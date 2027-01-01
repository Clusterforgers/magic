//! "Put one of them onto the battlefield": of the objects an event or an earlier step named, a player chooses one that can
//! still be moved, since a choice of what is gone is impossible (CR 608.2d, 400.7).

use mtg_cards::effect::Effect;
use mtg_cards::refs::{Pred, Ref};
use mtg_core::ids::PlayerId;

use super::ce7_hosts::steps_after;
use crate::choose::Target;
use crate::resolve::{Cx, ResolveError};

/// Leaves out of the candidates of the choice `from` bound to `bind`, which the next step moves, those the move would not
/// find. A choice whose next step does anything else knows them as they last were (CR 608.2h), and so does one of which
/// nothing is left.
pub(super) fn keep(
    cx: &Cx<'_>,
    (from, bind): (&Ref, &str),
    all: &mut Vec<Target>,
    own: &mut [Vec<Target>],
) -> Result<(), ResolveError> {
    if !matches!(from, Ref::Triggering | Ref::Bound(_)) {
        return Ok(());
    }
    let moves = |later: &[Effect]| match later.first()? {
        Effect::Move { what, .. } | Effect::Exile { what, .. } => {
            matches!(what, Ref::Bound(name) if name == bind).then_some(())
        }
        _ => None,
    };
    if steps_after(cx, moves).is_none() {
        return Ok(());
    }
    let found = super::move_to::clw_movable(cx, from)?;
    let fits = |target: &Target| target.object().is_none_or(|one| found.contains(&one.id));
    all.retain(fits);
    for mine in own {
        mine.retain(fits);
    }
    Ok(())
}

/// Leaves out of the candidates of a choice bound to `bind`, which the next step has the same players sacrifice, what
/// those players cannot sacrifice: nobody is asked for a permanent the sacrifice would pass over (CR 101.2, 608.2d).
/// A choice that names the rest too is made all the same, as another step reads it.
pub(super) fn keep_sacrificeable(
    cx: &Cx<'_>,
    (who, bind, rest): (&Ref, &str, bool),
    choosers: &[PlayerId],
    all: &mut Vec<Target>,
    own: &mut [Vec<Target>],
) {
    let sacrificed = |later: &[Effect]| match later.first()? {
        Effect::Sacrifice {
            who: by, filter, ..
        } => (by == who
            && matches!(filter.0.as_slice(), [Pred::Is(Ref::Bound(name))] if name == bind))
        .then_some(()),
        _ => None,
    };
    if rest || steps_after(cx, sacrificed).is_none() {
        return;
    }
    let state = cx.state();
    let can = |player: PlayerId, target: &Target| {
        !crate::rules::ep24_spared_sacrifice(state, player, cx.controller())
            && (target.object())
                .is_none_or(|one| crate::prohibit::may_sacrifice(state, player, one.id))
    };
    for (player, mine) in choosers.iter().zip(own.iter_mut()) {
        mine.retain(|target| can(*player, target));
    }
    all.retain(|target| choosers.iter().any(|player| can(*player, target)));
}
