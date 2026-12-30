//! What a player picks among as "a source of your choice" (CR 609.7a): a permanent, a spell on the stack, an object an
//! object on the stack refers to, or an object in the command zone. An ability on the stack is no source of damage; what
//! it came from is, in whichever zone that is now.

use mtg_cards::refs::{Pred, Ref, Selector, ZoneKind};
use mtg_core::ids::ObjectId;

use crate::abilities::AbilityObject;
use crate::choose::Target;
use crate::object::GameObject;
use crate::resolve::{Cx, ResolveError};

/// Whether `from` names every source of damage a player may choose, before what else it asks of one.
pub(crate) fn among_sources(from: &Ref) -> bool {
    let Ref::Each(selector) = from else {
        return false;
    };
    matches!(selector.0.first(), Some(Pred::AnyOf(zones)) if zones.len() == 3
        && [ZoneKind::Battlefield, ZoneKind::Stack, ZoneKind::Command]
            .iter()
            .all(|zone| zones.contains(&Pred::In(*zone))))
}

/// Puts the source of each ability on the stack in the place of the ability, once, when a source of damage is chosen.
/// What else the choice asks ("a red source of your choice") is asked of the source, for the ability has no color of
/// its own.
pub(super) fn keep(
    cx: &Cx<'_>,
    from: &Ref,
    candidates: &mut Vec<Target>,
    own: &mut [Vec<Target>],
) -> Result<(), ResolveError> {
    let Ref::Each(selector) = from else {
        return Ok(());
    };
    if !among_sources(from) {
        return Ok(());
    }
    let state = cx.state();
    let ability = |id: ObjectId| state.object(id).and_then(GameObject::ability);
    let asked = Selector(selector.0.iter().skip(1).cloned().collect());
    let mut sources = Vec::new();
    for source in (state.stack().iter()).filter_map(|id| ability(*id).map(AbilityObject::source)) {
        // The damage is compared with the object as it is now, a card in the graveyard included.
        if let Some(now) = state.object(source.id).map(GameObject::reference)
            && cx.scope.selects(&asked, now)?
        {
            sources.push(now);
        }
    }
    for list in std::iter::once(candidates).chain(own) {
        list.retain(|target| {
            target
                .object()
                .is_none_or(|object| ability(object.id).is_none())
        });
        for source in &sources {
            let known =
                |target: &Target| target.object().is_some_and(|other| other.id == source.id);
            if !list.iter().any(known) {
                list.push(Target::Object(*source));
            }
        }
    }
    Ok(())
}
