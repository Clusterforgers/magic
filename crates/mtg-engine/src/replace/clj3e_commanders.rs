//! "Shuffles all permanents they own into their library, then draws that many cards" counts the cards really put there:
//! a commander its owner put into the command zone instead (CR 903.9b) is none of them. The step counted what it moves
//! before its owner was asked, so its number is read again here.

use mtg_core::ids::ObjectId;

use crate::choose::Target;
use crate::events::Event;
use crate::resolve::moved_count;
use crate::zones::Zone;

/// The objects `events` move to a zone `to` accepts.
fn moved(events: &[Event], to: impl Fn(Zone) -> bool) -> Vec<ObjectId> {
    let found = events.iter().filter_map(|event| match event {
        Event::ZoneChanged {
            object, to: zone, ..
        } if to(*zone) => Some(*object),
        _ => None,
    });
    found.collect()
}

/// Lowers the number kept with each name the step of the batch `proposed` gives to the objects it moves by the
/// commanders that went to the command zone in `events`, the batch after the replacement effects, in place of a hand or a
/// library.
pub(super) fn recounted(proposed: &[Event], events: &mut [Event]) {
    let meant = moved(proposed, |to| {
        matches!(to, Zone::Hand(_) | Zone::Library(_))
    });
    if meant.is_empty() {
        return;
    }
    let mut gone = moved(events, |to| matches!(to, Zone::Command(_)));
    gone.retain(|object| meant.contains(object));
    if gone.is_empty() {
        return;
    }
    for event in events {
        let Event::StepDone { bound, .. } = event else {
            continue;
        };
        let lower: Vec<(String, usize)> = bound
            .iter()
            .filter_map(|(name, named)| {
                let commanders = named.iter().filter(
                    |one| matches!(one, Target::Object(object) if gone.contains(&object.id)),
                );
                Some((name.clone(), commanders.count())).filter(|(_, count)| *count > 0)
            })
            .collect();
        for (name, _) in bound.iter_mut() {
            for (named, fewer) in &lower {
                let was = (*fewer..=meant.len()).find(|many| *name == moved_count(named, *many));
                if let Some(many) = was {
                    *name = moved_count(named, many - fewer);
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    //! Goal: the number of objects a step moved leaves out the commanders that went to the command zone in place of a hand or a library, counts tokens and the cards that went where they should, and stays as it is for a commander that was to go anywhere else.
    use mtg_core::ids::PlayerId;
    use rstest::rstest;

    use super::*;
    use crate::events::ZoneCause;
    use crate::object::ObjectRef;

    const ME: PlayerId = PlayerId(0);

    fn moves(to: &[Zone]) -> Vec<Event> {
        let each = to.iter().zip(0..).map(|(to, id)| Event::ZoneChanged {
            object: ObjectId(id),
            from: Zone::Battlefield,
            to: *to,
            cause: ZoneCause::Moved,
        });
        each.collect()
    }

    /// The end of a step that moved `many` objects, the last `tokens` of which are gone, counted as `count`.
    fn done(many: u64, tokens: u64, count: usize) -> Event {
        let named = (0..many - tokens).map(|id| {
            Target::Object(ObjectRef {
                id: ObjectId(id),
                counter: 1,
            })
        });
        Event::StepDone {
            position: vec![1],
            bound: vec![
                ("shuffled".to_owned(), named.collect()),
                (moved_count("shuffled", count), Vec::new()),
                (moved_count("before", 3), Vec::new()),
            ],
            snapshots: Vec::new(),
            amounts: Vec::new(),
            branch: None,
        }
    }

    const LIBRARY: Zone = Zone::Library(ME);
    const HAND: Zone = Zone::Hand(ME);
    const COMMAND: Zone = Zone::Command(ME);
    const GRAVEYARD: Zone = Zone::Graveyard(ME);

    #[rstest]
    #[case::all_shuffled(&[LIBRARY, LIBRARY, LIBRARY], &[LIBRARY, LIBRARY, LIBRARY], 0, 3)]
    #[case::one_commander(&[LIBRARY, LIBRARY, LIBRARY], &[COMMAND, LIBRARY, LIBRARY], 0, 2)]
    #[case::two_commanders(&[LIBRARY, LIBRARY, LIBRARY], &[COMMAND, COMMAND, LIBRARY], 0, 1)]
    #[case::beside_a_token(&[LIBRARY, LIBRARY, LIBRARY], &[COMMAND, LIBRARY, LIBRARY], 1, 2)]
    #[case::to_the_hand(&[HAND], &[COMMAND], 0, 0)]
    #[case::to_the_graveyard(&[GRAVEYARD, GRAVEYARD], &[COMMAND, GRAVEYARD], 0, 2)]
    #[case::meant_for_the_command_zone(&[COMMAND, LIBRARY], &[COMMAND, LIBRARY], 0, 2)]
    fn a_commander_in_the_command_zone_is_not_counted(
        #[case] meant: &[Zone],
        #[case] went: &[Zone],
        #[case] tokens: u64,
        #[case] counted: usize,
    ) {
        let many = u64::try_from(meant.len()).unwrap();
        let step = |to: &[Zone], count: usize| {
            let mut events = moves(to);
            events.push(done(many, tokens, count));
            events
        };
        let mut events = step(went, meant.len());
        recounted(&step(meant, meant.len()), &mut events);
        assert_eq!(events, step(went, counted));
    }
}
