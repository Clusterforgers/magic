//! The `as` name of a `Mill`, `Draw`, `Sacrifice`, `Destroy` or `Move`: the objects the step moved, as the objects they become.

use mtg_cards::effect::Effect;
use mtg_core::ids::ObjectId;

use crate::choose::Target;
use crate::events::Event;
use crate::object::ObjectRef;
use crate::resolve::{Cx, LET, Next, Run};

const MOVED: &str = "~moved";

/// The entry that keeps how many objects the step named `name` moved, for `Amount::Bound("<name>~moved")`.
pub(super) fn count_entry(name: &str, moved: usize) -> (String, Vec<Target>) {
    (format!("{LET}{moved}:{name}{MOVED}"), Vec::new())
}

/// The name the effect binds its moved objects to, when it has one.
fn name(effect: &Effect) -> Option<&str> {
    match effect {
        Effect::Mill { bind, .. }
        | Effect::Surveil { bind, .. }
        | Effect::Draw { bind, .. }
        | Effect::Sacrifice { bind, .. }
        | Effect::SacrificeUpTo { bind, .. }
        | Effect::Destroy { bind, .. }
        | Effect::Move { bind, .. } => bind.as_deref(),
        _ => None,
    }
}

/// The cards the step put elsewhere in a library. One that was in that library already changes no zone, so it stays the
/// object it was ("put the revealed cards on the bottom of your library").
fn clread21_within_library(events: &[Event]) -> impl Iterator<Item = ObjectId> + '_ {
    events
        .iter()
        .flat_map(|event| match event {
            Event::LibraryBottomed { cards, .. } | Event::LibraryInserted { cards, .. } => {
                cards.as_slice()
            }
            _ => &[],
        })
        .copied()
}

/// Adds the objects a finished step moved to its bound names under the effect's `as`; a step that asks or runs again, or
/// an effect with no name, passes through. Each object is the one it becomes (CR 400.7): a later step reads the card in its
/// new zone.
pub(super) fn bind(cx: &Cx<'_>, effect: &Effect, mut run: Run) -> Run {
    let Some(name) = name(effect) else {
        return run;
    };
    if let Run::Done {
        events,
        bound,
        next,
        ..
    } = &mut run
        && !matches!(next, Next::Again)
    {
        let mut moved: Vec<Target> = Vec::new();
        let mut count: Vec<_> = Vec::new();
        for event in events.iter() {
            let (Event::ZoneChanged { object, .. } | Event::CardDrawn { object, .. }) = event
            else {
                continue;
            };
            if !count.contains(object) {
                count.push(*object);
            }
            let Some(live) = cx.state().object(*object) else {
                continue;
            };
            let target = Target::Object(ObjectRef {
                id: *object,
                counter: live.counter() + 1,
            });
            if !moved.contains(&target) {
                moved.push(target);
            }
        }
        if matches!(effect, Effect::Move { .. }) {
            for card in clread21_within_library(events) {
                if !count.contains(&card)
                    && let Some(live) = cx.state().object(card)
                {
                    count.push(card);
                    moved.push(Target::Object(live.reference()));
                }
            }
        }
        bound.push((name.to_owned(), moved));
        // A token that left the battlefield is gone (CR 111.7), so the objects cannot count it: the number is kept apart.
        bound.push(count_entry(name, count.len()));
    }
    run
}

#[cfg(test)]
mod tests {
    //! Goal: a Mill, Draw, Sacrifice, Destroy or Move with an `as` name keeps how many objects it moved (tokens that ceased to exist included) and binds exactly the objects it moved, each as the object it becomes (its counter one on, or the same card when it stays in its library), and without a name binds nothing.
    use mtg_core::ids::PlayerId;
    use rstest::rstest;

    use super::*;
    use crate::fixtures::{creature, setup};
    use crate::resolve::{Resolving, Scope, prim};
    use crate::state::GameState;
    use crate::zones::Zone;

    const ME: PlayerId = PlayerId(0);

    fn game() -> GameState {
        let table = setup(
            vec![Vec::new(); 2],
            vec![vec![creature("Source", 1, 1)], Vec::new()],
        );
        GameState::from_setup(&table).unwrap()
    }

    /// The game, the events of a step and the names it bound.
    type Ran = (GameState, Vec<Event>, Vec<(String, Vec<Target>)>);

    fn bound_by(json: &str) -> Ran {
        let game = game();
        let effect: Effect = serde_json::from_str(json).unwrap();
        let source = game.objects().find(|o| o.card().name == "Source").unwrap();
        let resolving = Resolving::begin(source.id());
        let cx = Cx {
            scope: Scope::announcing(&game, ME, source.reference()),
            resolving: &resolving,
        };
        let Ok(Run::Done { events, bound, .. }) = prim::run(&cx, &effect) else {
            panic!("the step needs no answer");
        };
        (game.clone(), events, bound)
    }

    #[rstest]
    #[case::mill(r#"{"Mill":{"count":2,"as":"it"}}"#, 2)]
    #[case::mill_nothing(r#"{"Mill":{"count":0,"as":"it"}}"#, 0)]
    #[case::sacrifice(r#"{"Sacrifice":{"filter":[],"as":"it"}}"#, 1)]
    #[case::destroy(r#"{"Destroy":{"what":"This","as":"it"}}"#, 1)]
    #[case::move_to_graveyard(r#"{"Move":{"what":"This","to":"Graveyard","as":"it"}}"#, 1)]
    fn a_named_step_binds_the_objects_it_moved(#[case] json: &str, #[case] count: usize) {
        let (game, events, bound) = bound_by(json);
        let it = bound
            .iter()
            .find(|(name, _)| name == "it")
            .map(|(_, targets)| targets.clone())
            .unwrap();
        assert_eq!(it.len(), count);
        assert!(
            bound
                .iter()
                .any(|(name, _)| *name == format!("{LET}{count}:it{MOVED}")),
            "{bound:?}"
        );
        assert_eq!(events.len(), count);
        for (event, target) in events.iter().zip(&it) {
            let Event::ZoneChanged { object, .. } = event else {
                panic!("a zone change");
            };
            let before = game.object(*object).unwrap().counter();
            let renewed = ObjectRef {
                id: *object,
                counter: before + 1,
            };
            assert_eq!(*target, Target::Object(renewed));
        }
    }

    #[rstest]
    #[case::sacrifice(r#"{"Sacrifice":{"filter":[],"as":"it"}}"#, Zone::Battlefield)]
    #[case::destroy(r#"{"Destroy":{"what":"This","as":"it"}}"#, Zone::Battlefield)]
    #[case::mill(r#"{"Mill":{"count":1,"as":"it"}}"#, Zone::Library(ME))]
    fn a_later_step_moves_the_object_the_name_holds(#[case] json: &str, #[case] from: Zone) {
        let (mut game, events, bound) = bound_by(json);
        let moved = match events.first() {
            Some(Event::ZoneChanged { object, .. }) => *object,
            other => panic!("expected a zone change, got {other:?}"),
        };
        assert_eq!(game.object(moved).unwrap().zone(), from);
        for event in &events {
            crate::fold::apply_event(&mut game, event).unwrap();
        }
        let next: Effect =
            serde_json::from_str(r#"{"Move":{"what":{"Bound":"it"},"to":"Hand"}}"#).unwrap();
        let source = game.objects().find(|o| o.card().name == "Source").unwrap();
        let resolving = Resolving::begin(source.id());
        let bindings: crate::resolve::Bindings = bound.into_iter().collect();
        let mut scope = Scope::announcing(&game, ME, source.reference());
        scope.bindings = &bindings;
        let cx = Cx {
            scope,
            resolving: &resolving,
        };
        let run = prim::run(&cx, &next);
        let Ok(Run::Done { events, .. }) = run else {
            panic!("the move needs no answer: {run:?}");
        };
        let hand = Zone::Hand(game.object(moved).unwrap().owner());
        assert!(
            matches!(events.as_slice(), [Event::ZoneChanged { object, to, .. }] if *object == moved && *to == hand)
        );
    }

    #[rstest]
    #[case::two(2, 2)]
    #[case::none(0, 0)]
    #[case::more_than_the_library_holds(9, 5)]
    fn a_named_draw_binds_the_cards_it_drew(#[case] asked: usize, #[case] drew: usize) {
        let (game, events, bound) =
            bound_by(&format!(r#"{{"Draw":{{"count":{asked},"as":"it"}}}}"#));
        let it = bound
            .iter()
            .find(|(name, _)| name == "it")
            .map(|(_, t)| t.clone())
            .unwrap();
        let cards: Vec<_> = events
            .iter()
            .filter_map(|event| match event {
                Event::CardDrawn { object, .. } => Some(*object),
                _ => None,
            })
            .collect();
        assert_eq!(it.len(), drew.min(cards.len()));
        assert_eq!(cards.len(), drew);
        for (object, target) in cards.iter().zip(&it) {
            let renewed = ObjectRef {
                id: *object,
                counter: game.object(*object).unwrap().counter() + 1,
            };
            assert_eq!(*target, Target::Object(renewed));
        }
        assert!(
            bound
                .iter()
                .any(|(name, _)| *name == format!("{LET}{drew}:it{MOVED}")),
            "{bound:?}"
        );
    }

    #[rstest]
    #[case::mill(r#"{"Mill":{"count":2}}"#)]
    #[case::draw(r#"{"Draw":{"count":2}}"#)]
    #[case::destroy(r#"{"Destroy":{"what":"This"}}"#)]
    fn an_unnamed_step_binds_no_moved_objects(#[case] json: &str) {
        let (_, _, bound) = bound_by(json);
        assert!(bound.iter().all(|(name, _)| name != "it"));
    }

    #[rstest]
    #[case::the_bottom(r#""Bottom""#)]
    #[case::beneath_the_top(r#"{"Below":2}"#)]
    fn clread21_a_card_moved_within_its_library_keeps_its_name(#[case] place: &str) {
        let game = game();
        let top = *game.zone(Zone::Library(ME)).last().unwrap();
        let effect: Effect = serde_json::from_str(&format!(
            r#"{{"Move":{{"what":{{"Bound":"top"}},"to":{{"Library":{{"place":{place}}}}},"as":"put"}}}}"#
        ))
        .unwrap();
        let source = game.objects().find(|o| o.card().name == "Source").unwrap();
        let card = Target::Object(game.object(top).unwrap().reference());
        let mut resolving = Resolving::begin(source.id());
        resolving.bindings.insert("top".to_owned(), vec![card]);
        let cx = Cx {
            scope: Scope {
                bindings: &resolving.bindings,
                ..Scope::announcing(&game, ME, source.reference())
            },
            resolving: &resolving,
        };
        let Ok(Run::Done { bound, .. }) = prim::run(&cx, &effect) else {
            panic!("the step needs no answer");
        };
        assert!(bound.contains(&("put".to_owned(), vec![card])), "{bound:?}");
        assert!(bound.contains(&count_entry("put", 1)), "{bound:?}");
    }
}
