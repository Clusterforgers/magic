//! "Put one of them onto the battlefield": of the objects an event or an earlier step named, a player chooses one that can
//! still be moved, since a choice of what is gone is impossible (CR 608.2d, 400.7).

use mtg_cards::effect::Effect;
use mtg_cards::refs::{Pred, Ref};

use super::ce7_hosts::steps_after;
use crate::characteristics::controller_of;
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

/// Leaves out of the candidates of a choice bound to `bind`, which the next step sacrifices, what its controller cannot
/// sacrifice, whoever chooses: nobody is asked for a permanent the sacrifice would pass over (CR 101.2, 608.2d). A step
/// that only reveals the choice is passed over. Of a choice that names the rest too ("sacrifices one of them, return the
/// other") nothing is left out when nothing can be sacrificed, as the other one is still returned.
pub(super) fn keep_sacrificeable(
    cx: &Cx<'_>,
    (bind, rest): (&str, bool),
    all: &mut Vec<Target>,
    own: &mut [Vec<Target>],
) {
    let sacrificed = |later: &[Effect]| match later
        .iter()
        .find(|step| !matches!(step, Effect::Reveal { .. }))?
    {
        Effect::Sacrifice { filter, .. } => {
            matches!(filter.0.as_slice(), [Pred::Is(Ref::Bound(name))] if name == bind)
                .then_some(())
        }
        _ => None,
    };
    if steps_after(cx, sacrificed).is_none() {
        return;
    }
    let state = cx.state();
    let can = |target: &Target| {
        target.object().is_none_or(|one| {
            controller_of(state, one.id).is_none_or(|player| {
                !crate::rules::ep24_spared_sacrifice(state, player, cx.controller())
                    && crate::prohibit::may_sacrifice(state, player, one.id)
            })
        })
    };
    if rest && !all.iter().any(can) {
        return;
    }
    for mine in own {
        mine.retain(can);
    }
    all.retain(can);
}
