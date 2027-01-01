//! "Move any number of +1/+1 counters from ~ onto other creatures": the controller chooses the permanents and how many
//! each of them gets as the ability resolves, then all the counters move at once (CR 122.5, 608.2d).

use mtg_cards::refs::Ref;
use mtg_cards::value::CounterKind;
use mtg_core::ids::ObjectId;

use super::put_counters::holders;
use super::r6702_distribute::{Cle3Shared, cle3_shares};
use crate::choose::Target;
use crate::counters::{CountersChanged, held_by};
use crate::events::Event;
use crate::prohibit::Doing;
use crate::resolve::{Cx, ResolveError, Run};

/// Up to `count` counters of the kind leave the first permanent `from` names, each for one of the others `to` names, as
/// its controller shares them out; none when there is no counter to move or nothing to move one onto.
pub(super) fn run(
    cx: &Cx<'_>,
    from: &Ref,
    to: &Ref,
    counter: &CounterKind,
    count: i32,
) -> Result<Run, ResolveError> {
    let source = holders(cx, from)?.into_iter().find_map(Target::object);
    let Some(source) = source else {
        return Ok(Run::events(Vec::new()));
    };
    let held = held_by(cx.state(), Target::Object(source), counter);
    let onto: Vec<_> = holders(cx, to)?
        .into_iter()
        .filter_map(Target::object)
        .filter(|holder| *holder != source)
        .filter(|holder| {
            let (on, counter) = (Target::Object(*holder), counter.clone());
            !crate::prohibit::forbidden(cx.state(), Doing::PutCounter { on, counter })
        })
        .collect();
    let among: Vec<ObjectId> = onto.iter().map(|holder| holder.id).collect();
    let name = cx
        .state()
        .object(source.id)
        .map_or_else(String::new, |object| object.card().name.clone());
    let shares = match cle3_shares(
        cx,
        cx.controller(),
        held.min(u32::try_from(count).unwrap_or(0)),
        &among,
        Cle3Shared::Moved(counter.name(), &name),
    )? {
        Ok(shares) => shares,
        Err(asked) => return Ok(asked),
    };
    let mut events = Vec::new();
    for (id, share) in shares {
        let (Some(holder), Ok(moved)) = (
            onto.iter().find(|holder| holder.id == id),
            i32::try_from(share),
        ) else {
            continue;
        };
        for (on, delta) in [(source, -moved), (*holder, moved)] {
            events.push(Event::CountersChanged(CountersChanged {
                on: Target::Object(on),
                counter: counter.clone(),
                delta,
            }));
        }
    }
    Ok(Run::events(events))
}
