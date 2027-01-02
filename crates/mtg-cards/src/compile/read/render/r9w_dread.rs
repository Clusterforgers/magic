//! Manifest dread (CR 701.62): the look at the top two cards, the choice of one, its manifest and then the other put
//! into the graveyard, written as "manifest dread" or "its controller manifests dread", and the step
//! on "that creature" after it: "manifest dread, then attach ~ to that creature", "manifest dread, then put three +1/+1
//! counters on that creature".

use super::{Effect, Ref, Writer};
use crate::compile::read::counters;
use crate::effect::Destination;
use crate::refs::Bounds;
use crate::value::Amount;

/// The steps of manifest dread: the look, the choice, the manifest, the move to the graveyard and the log.
const STEPS: usize = 5;

/// The player who manifests dread and the name of the manifested creature, when the effects open with the four steps
/// of manifest dread and the log of it with the card put into the graveyard, all by that one player.
fn dread(effects: &[Effect]) -> Option<(&Ref, Option<&str>)> {
    let (
        Effect::LookAtTop {
            who: who @ Ref::You,
            count: Amount::Fixed(2),
            bind: looked,
        }
        | Effect::PlayerLooksAtTop {
            who,
            count: Amount::Fixed(2),
            bind: looked,
            ..
        },
        steps,
    ) = effects.split_first()?
    else {
        return None;
    };
    // Who manifests dread looks at their own library, and nobody else learns the cards.
    if matches!(&effects[0], Effect::PlayerLooksAtTop { of, .. } if of != who) {
        return None;
    }
    let [
        Effect::Choose {
            who: chooser,
            from: Ref::Bound(from),
            count,
            bind: kept,
            rest_as: Some(rest),
            differ: None,
        },
        Effect::Manifest {
            who: manifests,
            count: manifested,
            from: None,
            cards: Some(Ref::Bound(taken)),
            bind,
        },
        Effect::Move {
            what: Ref::Bound(moved),
            to: Destination::Graveyard,
            bind: None,
        },
        Effect::Performed {
            action: crate::did::Action::ManifestedDread,
            who: logged,
            times,
            card: Some(Ref::Bound(put)),
            value: None,
            to: None,
        },
        ..,
    ] = steps
    else {
        return None;
    };
    let same = chooser == who
        && manifests == who
        && logged == who
        && from == looked
        && taken == kept
        && moved == rest
        && put == rest;
    (same && Bounds::is_one(count) && *manifested == Amount::one() && *times == Amount::one())
        .then_some(())?;
    Some((who, bind.as_deref()))
}

impl Writer<'_> {
    /// Manifest dread and the step on the creature it made, as one sentence, and the number of effects they cover.
    pub(super) fn r9w_dread(effects: &[Effect]) -> Option<(Vec<String>, usize)> {
        let (who, name) = dread(effects)?;
        // "Manifest dread twice": the four steps again by the same player, neither creature named.
        if name.is_none()
            && *who == Ref::You
            && let Some((again, None)) = effects.get(STEPS..).and_then(dread)
            && again == who
        {
            return Some((vec!["manifest dread twice".to_owned()], 2 * STEPS));
        }
        let head = match who {
            Ref::You => "manifest dread",
            Ref::ControllerOf(of) if **of == Ref::Target(0) => "its controller manifests dread",
            _ => return None,
        };
        let Some(name) = name else {
            return Some((vec![head.to_owned()], STEPS));
        };
        let it = Ref::Bound(name.to_owned());
        (*who == Ref::You).then_some(())?;
        let then = match effects.get(STEPS)? {
            Effect::Attach {
                what: Ref::This,
                to,
                bind: None,
            } if *to == it => "attach ~ to that creature".to_owned(),
            Effect::PutCounters {
                on,
                counter,
                count,
                by: None,
            } if *on == it => {
                format!("put {} on that creature", counters::text(counter, count)?)
            }
            _ => return None,
        };
        Some((vec![format!("{head}, then {then}")], STEPS + 1))
    }
}
