//! What a resolution lets a player choose to attach an Aura or Equipment to is something it can be attached to: an
//! impossible choice is no choice (CR 608.2d, 303.4g, 301.5). The steps after the choice say what is attached to it.

use mtg_cards::effect::{Destination, Effect, branches};
use mtg_cards::refs::Ref;

use mtg_core::ids::PlayerId;

use crate::attach::{
    hosts_when_entering, legal_host, legal_host_entering, legal_player_host,
    player_hosts_when_entering,
};
use crate::choose::Target;
use crate::object::ObjectRef;
use crate::resolve::{Cx, tree};
use crate::zones::Zone;

/// Leaves out of the candidates of the choice bound to `bind` those nothing the later steps attach to it can be
/// attached to, and those a later step can't attach where it says or another pass of the repeat attaches elsewhere. A
/// choice for anything else, or for something not named yet, stays as it is.
pub(super) fn keep(cx: &Cx<'_>, bind: &str, all: &mut Vec<Target>, own: &mut [Vec<Target>]) {
    if let Some(under) = ce9b_enters_later(cx, bind) {
        let fits = |target: &Target| {
            target
                .object()
                .is_none_or(|card| ce9b_may_enter(cx, card, under))
        };
        all.retain(fits);
        for mine in own {
            mine.retain(fits);
        }
        return;
    }
    if let Some(hosts) = ce8_hosts_later(cx, bind) {
        let elsewhere = cx.resolving.cle2_passes.ce8_chosen(bind);
        let fits = |target: &Target| {
            target.object().is_some_and(|what| {
                !elsewhere.contains(target) && hosts.iter().any(|host| can_hold(cx, what, *host))
            })
        };
        all.retain(fits);
        for mine in own {
            mine.retain(fits);
        }
        return;
    }
    let Some(attachments) = attached_later(cx, bind) else {
        return;
    };
    let fits = |target: &Target| {
        attachments
            .iter()
            .any(|named| can_hold(cx, *named, *target))
    };
    all.retain(fits);
    for mine in own {
        mine.retain(fits);
    }
}

/// Whether `named` can be attached to the player or object.
fn can_hold(cx: &Cx<'_>, named: ObjectRef, target: Target) -> bool {
    let state = cx.state();
    match target {
        Target::Player(player) => legal_player_host(state, named.id, player),
        Target::Object(host) => {
            let here = state
                .object(named.id)
                .is_some_and(|object| object.zone() == Zone::Battlefield);
            if here {
                legal_host(state, named.id, host.id)
            } else {
                legal_host_entering(state, named.id, host.id)
            }
        }
    }
}

/// Whether the effects of a "may" choose something on the battlefield to attach and there is nothing that could be, so
/// that nobody is asked (CR 608.2d).
pub(super) fn ce8_nothing_to_attach(
    cx: &Cx<'_>,
    effects: &[Effect],
) -> Result<bool, crate::resolve::ResolveError> {
    let [
        Effect::Choose {
            from, count, bind, ..
        },
        Effect::Attach { what, to, .. },
    ] = effects
    else {
        return Ok(false);
    };
    if count.min != mtg_cards::value::Amount::one() {
        return Ok(false);
    }
    let named = |reference: &Ref| matches!(reference, Ref::Bound(name) if name == bind);
    let elsewhere = cx.resolving.cle2_passes.ce8_chosen(bind);
    let from = cx.scope.refs(from)?;
    let (what, hosts) = if named(what) {
        (from, cx.scope.refs(to)?)
    } else if named(to) {
        (cx.scope.refs(what)?, from)
    } else {
        return Ok(false);
    };
    Ok(!what
        .iter()
        .filter(|target| !elsewhere.contains(target))
        .filter_map(|target| target.object())
        .any(|what| hosts.iter().any(|host| can_hold(cx, what, *host))))
}

/// The steps after the running one, in its own list.
pub(super) fn steps_after<T>(cx: &Cx<'_>, find: impl Fn(&[Effect]) -> Option<T>) -> Option<T> {
    let state = cx.state();
    if cx.resolving.r115_continuing() {
        return None;
    }
    let object = state.object(cx.resolving.object())?;
    let rules = crate::resolve::rules_of(state, object)?;
    find(tree::later(
        rules.effects(),
        &object.choices().modes,
        cx.resolving.position(),
    )?)
}

/// Whose control cards enter the battlefield under.
#[derive(Debug, Clone, Copy)]
enum Ce9bUnder {
    /// Their owners'.
    Owners,
    /// The player's.
    Player(PlayerId),
}

/// For a choice bound to `bind` that a later step puts onto the battlefield as chosen: whose control the cards enter
/// under.
fn ce9b_enters_later(cx: &Cx<'_>, bind: &str) -> Option<Ce9bUnder> {
    let under = steps_after(cx, |later| {
        later.iter().find_map(|step| match step {
            Effect::Move {
                what: Ref::Bound(name),
                to:
                    Destination::Battlefield {
                        under,
                        transformed: false,
                        ..
                    },
                ..
            } if name == bind => Some(under.clone()),
            _ => None,
        })
    })?;
    match under {
        None => Some(Ce9bUnder::Owners),
        Some(under) => cx
            .scope
            .players(&under)
            .ok()?
            .first()
            .copied()
            .map(Ce9bUnder::Player),
    }
}

/// Whether the card can be put onto the battlefield: an Aura with nothing to enchant can't (CR 303.4g).
fn ce9b_may_enter(cx: &Cx<'_>, card: ObjectRef, under: Ce9bUnder) -> bool {
    let state = cx.state();
    let Some(card) = state.object(card.id) else {
        return true;
    };
    let controller = match under {
        Ce9bUnder::Owners => card.owner(),
        Ce9bUnder::Player(player) => player,
    };
    card.zone() == Zone::Battlefield
        || hosts_when_entering(state, card, controller).is_none_or(|hosts| {
            !hosts.is_empty() || !player_hosts_when_entering(state, card, controller).is_empty()
        })
}

/// The players and objects the next step attaches one thing chosen as `bind` to.
fn ce8_hosts_later(cx: &Cx<'_>, bind: &str) -> Option<Vec<Target>> {
    let to = steps_after(cx, |later| match later {
        [
            Effect::Attach {
                what: Ref::Bound(name),
                to,
                ..
            },
            ..,
        ] if name == bind => Some(to.clone()),
        _ => None,
    })?;
    let hosts = cx.scope.refs(&to).ok()?;
    (!hosts.is_empty()).then_some(hosts)
}

/// What the steps after the running one attach to what `bind` names; none when they attach nothing to it or what they
/// attach is not there yet.
fn attached_later(cx: &Cx<'_>, bind: &str) -> Option<Vec<ObjectRef>> {
    let state = cx.state();
    let what = steps_after(cx, |later| {
        later.iter().find_map(|step| attaches(step, bind)).cloned()
    })?;
    let named: Vec<ObjectRef> = cx
        .scope
        .objects(&what)
        .ok()?
        .into_iter()
        .filter(|named| {
            state
                .object(named.id)
                .is_some_and(|object| object.counter() == named.counter)
        })
        .collect();
    (!named.is_empty()).then_some(named)
}

/// What the step, or one within it, attaches to what `bind` names.
fn attaches<'a>(step: &'a Effect, bind: &str) -> Option<&'a Ref> {
    let named = |to: &Ref| matches!(to, Ref::Bound(name) if name == bind);
    match step {
        Effect::Attach { what, to, .. } if named(to) => Some(what),
        Effect::Move {
            what,
            to: Destination::BattlefieldAttached { to, .. },
            ..
        } if named(to) => Some(what),
        _ => branches(step)
            .into_iter()
            .flatten()
            .find_map(|inner| attaches(inner, bind)),
    }
}
