//! A commander taken from the command zone: "Put your commander into your hand from the command zone."

use super::super::{Bounds, Destination, Effect, Pred, Ref, ZoneKind};

/// The sentence for a commander you own that you choose in the command zone and put into your hand, and the two effects
/// it covers; a player with two commanders there puts one of them.
pub(super) fn text(effects: &[Effect]) -> Option<(String, usize)> {
    let [
        Effect::Choose {
            who: Ref::You,
            from: Ref::Each(selector),
            count,
            bind,
            rest_as: None,
            differ: None,
        },
        Effect::Move {
            what: Ref::Bound(moved),
            to: Destination::Hand,
            ..
        },
        ..,
    ] = effects
    else {
        return None;
    };
    let commander = [
        Pred::Commander,
        Pred::OwnedBy(Ref::You),
        Pred::In(ZoneKind::Command),
    ];
    (selector.0 == commander && *count == Bounds::default() && moved == bind).then(|| {
        (
            "put your commander into your hand from the command zone".to_owned(),
            2,
        )
    })
}
