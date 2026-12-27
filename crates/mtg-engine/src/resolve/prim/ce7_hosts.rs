//! What a resolution lets a player choose to attach an Aura or Equipment to is something it can be attached to: an
//! impossible choice is no choice (CR 608.2d, 303.4g, 301.5). The steps after the choice say what is attached to it.

use mtg_cards::effect::{Destination, Effect, branches};
use mtg_cards::refs::Ref;

use crate::attach::{legal_host, legal_host_entering, legal_player_host};
use crate::choose::Target;
use crate::object::ObjectRef;
use crate::resolve::{Cx, tree};
use crate::zones::Zone;

/// Leaves out of the candidates of the choice bound to `bind` those nothing the later steps attach to it can be
/// attached to. A choice for anything else, or for something not named yet, stays as it is.
pub(super) fn keep(cx: &Cx<'_>, bind: &str, all: &mut Vec<Target>, own: &mut [Vec<Target>]) {
    let Some(attachments) = attached_later(cx, bind) else {
        return;
    };
    let fits = |target: &Target| {
        attachments.iter().any(|named| {
            let state = cx.state();
            match target {
                Target::Player(player) => legal_player_host(state, named.id, *player),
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
        })
    };
    all.retain(fits);
    for mine in own {
        mine.retain(fits);
    }
}

/// What the steps after the running one attach to what `bind` names; none when they attach nothing to it or what they
/// attach is not there yet.
fn attached_later(cx: &Cx<'_>, bind: &str) -> Option<Vec<ObjectRef>> {
    let state = cx.state();
    if cx.resolving.r115_continuing() {
        return None;
    }
    let object = state.object(cx.resolving.object())?;
    let rules = crate::resolve::rules_of(state, object)?;
    let later = tree::later(
        rules.effects(),
        &object.choices().modes,
        cx.resolving.position(),
    )?;
    let what = later.iter().find_map(|step| attaches(step, bind))?;
    let named: Vec<ObjectRef> = cx
        .scope
        .objects(what)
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
