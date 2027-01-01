//! `Effect::MoveCounters`: counters are moved from one permanent onto another (CR 122.5).

use mtg_cards::effect::Effect;
use mtg_cards::refs::Ref;
use mtg_cards::value::CounterKind;

use super::put_counters::{holders, whole};
use super::wrong_effect;
use crate::choose::Target;
use crate::counters::{CountersChanged, held_by, kinds_held};
use crate::events::Event;
use crate::prohibit::Doing;
use crate::resolve::{Cx, ResolveError, Run};
use crate::state::GameState;

/// The first permanent the effect names to give them up loses up to the count of the kind, no more than it has, and the
/// first it names to take them gets that many, in one step. Nothing moves when either is missing (not on the battlefield,
/// changed zones since it was named, not an object), when they are the same permanent, or when the first holds none.
/// A `from` that names a kind of permanent has each of them give up to the count; with `up_to` the controller picks the
/// counters one at a time and may stop; onto a kind of permanent they share out counters of one kind (`ce8_move_among`).
pub(super) fn run(cx: &Cx<'_>, effect: &Effect) -> Result<Run, ResolveError> {
    let mut run = moved(cx, effect)?;
    if let Run::Done { events, .. } = &mut run {
        *events = both_halves(cx.state(), std::mem::take(events));
    }
    Ok(run)
}

/// The moves of `events`, each a removal and the counters put for it, without those of which a rule forbids a half: if
/// either is impossible no counter is moved, and none is removed (CR 122.5).
fn both_halves(state: &GameState, events: Vec<Event>) -> Vec<Event> {
    let can = |event: &Event| {
        let Event::CountersChanged(changed) = event else {
            return true;
        };
        let (on, counter) = (changed.on, changed.counter.clone());
        !crate::prohibit::forbidden(
            state,
            if changed.delta > 0 {
                Doing::PutCounter { on, counter }
            } else {
                Doing::RemoveCounter { on, counter }
            },
        )
    };
    let mut kept = Vec::with_capacity(events.len());
    let mut halves = events.into_iter();
    while let Some(taken) = halves.next() {
        let Some(put) = halves.next() else { break };
        if can(&taken) && can(&put) {
            kept.extend([taken, put]);
        }
    }
    kept
}

/// What [`run`] moves before any rule is asked.
fn moved(cx: &Cx<'_>, effect: &Effect) -> Result<Run, ResolveError> {
    let Effect::MoveCounters {
        from,
        to,
        counter,
        count,
        up_to,
    } = effect
    else {
        return Err(wrong_effect("MoveCounters"));
    };
    let count = whole(cx.scope.amount(count)?);
    if let (Ref::Each(_), Some(counter), true) = (to, counter, *up_to) {
        return super::ce8_move_among::run(cx, from, to, counter, count);
    }
    let Some(target) = holders(cx, to)?.into_iter().find(|t| t.object().is_some()) else {
        return Ok(Run::events(Vec::new()));
    };
    let mut sources = holders(cx, from)?
        .into_iter()
        .filter(|t| t.object().is_some());
    let sources: Vec<Target> = if matches!(from, Ref::Each(_)) {
        sources.filter(|source| *source != target).collect()
    } else {
        sources
            .next()
            .filter(|source| *source != target)
            .into_iter()
            .collect()
    };
    if sources.is_empty() || count <= 0 {
        return Ok(Run::events(Vec::new()));
    }
    let wanted = count.unsigned_abs();
    if *up_to || sources.len() > 1 {
        return several(cx, sources, counter.as_ref(), (wanted, *up_to), target);
    }
    let [source] = sources.as_slice() else {
        return Ok(Run::events(Vec::new()));
    };
    let source = *source;
    let taken: Vec<(CounterKind, u32)> = match counter {
        Some(counter) => vec![(
            counter.clone(),
            held_by(cx.state(), source, counter).min(wanted),
        )],
        None => match any_kind(cx, source, wanted)? {
            Ok(taken) => taken,
            Err(asked) => return Ok(asked),
        },
    };
    let mut events = Vec::new();
    for (counter, moved) in taken {
        let Ok(moved) = i32::try_from(moved) else {
            continue;
        };
        if moved > 0 {
            for (on, delta) in [(source, -moved), (target, moved)] {
                events.push(Event::CountersChanged(CountersChanged {
                    on,
                    counter: counter.clone(),
                    delta,
                }));
            }
        }
    }
    Ok(Run::events(events))
}

/// The counters each of `sources` gives up, up to `wanted` of the kind (any kind when `None`): picked one at a time by
/// the controller where there is a choice, or with `up_to` always, so they may stop; each counter taken goes onto `target`.
fn several(
    cx: &Cx<'_>,
    sources: Vec<Target>,
    counter: Option<&CounterKind>,
    (wanted, up_to): (u32, bool),
    target: Target,
) -> Result<Run, ResolveError> {
    let taken = match super::w2f_any_counters::w2f_pick(cx, sources, counter, wanted, up_to)? {
        Run::Done { events, .. } => events,
        asked => return Ok(asked),
    };
    let mut events = Vec::new();
    for event in taken {
        let Event::CountersChanged(changed) = event else {
            continue;
        };
        let moved = changed.delta.saturating_neg();
        if moved > 0 {
            let onto = CountersChanged {
                on: target,
                counter: changed.counter.clone(),
                delta: moved,
            };
            events.push(Event::CountersChanged(changed));
            events.push(Event::CountersChanged(onto));
        }
    }
    Ok(Run::events(events))
}

/// The counters of any kinds `wanted` takes from `source`: every one when the count reaches all there are or one kind
/// is held, else the kinds the controller picks one at a time (the question of `w2f_any_counters`).
fn any_kind(
    cx: &Cx<'_>,
    source: Target,
    wanted: u32,
) -> Result<Result<Vec<(CounterKind, u32)>, Run>, ResolveError> {
    let held: Vec<(CounterKind, u32)> = kinds_held(cx.state(), source)
        .into_iter()
        .filter(|(_, n)| *n > 0)
        .collect();
    let total: u32 = held.iter().map(|(_, n)| *n).sum();
    if wanted >= total || held.len() == 1 {
        return Ok(Ok(held
            .into_iter()
            .map(|(kind, n)| (kind, n.min(wanted)))
            .collect()));
    }
    match super::w2f_any_counters::w2f_pick(cx, vec![source], None, wanted, false)? {
        Run::Done { events, .. } => Ok(Ok(events
            .into_iter()
            .filter_map(|event| match event {
                Event::CountersChanged(CountersChanged { counter, delta, .. }) => {
                    Some((counter, delta.unsigned_abs()))
                }
                _ => None,
            })
            .collect())),
        asked => Ok(Err(asked)),
    }
}

#[cfg(test)]
mod tests {
    //! Goal: moving counters takes up to the count of the kind off the first permanent (off each of a kind of permanent) and puts as many on the second in one step, never more than the first has and never of another kind; nothing moves when the first holds none, when either is missing (a card elsewhere, an object that changed zones since it was named, a player), or when both are one permanent; it binds nothing and goes on to the next effect; and it refuses another effect by name.
    use mtg_cards::value::CounterKind;
    use mtg_core::ids::PlayerId;
    use rstest::rstest;

    use super::*;
    use crate::choose::Target;
    use crate::fixtures::{creature, setup};
    use crate::object::ObjectRef;
    use crate::resolve::{Next, Resolving, Scope};

    const ME: PlayerId = PlayerId(0);

    /// Seat 0 controls the Source and a Wolf with three +1/+1 counters and holds a Spell; seat 1 controls a Bear.
    fn game() -> GameState {
        let mut game = setup(
            vec![vec![creature("Spell", 1, 1)], vec![]],
            vec![
                vec![creature("Source", 1, 1), creature("Wolf", 2, 2)],
                vec![creature("Bear", 2, 2)],
            ],
        );
        game.players[0].battlefield[1].counters = vec![(CounterKind::PlusOnePlusOne, 3)];
        GameState::from_setup(&game).unwrap()
    }

    fn named(game: &GameState, name: &str) -> ObjectRef {
        game.objects()
            .find(|o| o.card().name == name)
            .map(crate::object::GameObject::reference)
            .unwrap()
    }

    fn proposed(game: &GameState, json: &str) -> Vec<(String, CounterKind, i32)> {
        let source = named(game, "Source");
        let resolving = Resolving::begin(source.id);
        let cx = Cx {
            scope: Scope::announcing(game, ME, source),
            resolving: &resolving,
        };
        let effect: Effect = serde_json::from_str(json).unwrap();
        let Run::Done { events, next, .. } = run(&cx, &effect).unwrap() else {
            panic!("the effect asks nothing");
        };
        assert_eq!(next, Next::Sibling);
        events
            .into_iter()
            .map(|event| {
                let Event::CountersChanged(changed) = event else {
                    panic!("{event:?}");
                };
                let Target::Object(object) = changed.on else {
                    panic!("counters move between objects");
                };
                let holder = game.object(object.id).unwrap().card().name.clone();
                (holder, changed.counter, changed.delta)
            })
            .collect()
    }

    fn plus(holder: &str, delta: i32) -> (String, CounterKind, i32) {
        (holder.to_owned(), CounterKind::PlusOnePlusOne, delta)
    }

    fn moving(from: &str, to: &str, extra: &str) -> String {
        format!(
            r#"{{"MoveCounters":{{"from":{{"Each":[{{"Named":"{from}"}}]}},"to":{{"Each":[{{"Named":"{to}"}}]}},"counter":"+1/+1"{extra}}}}}"#
        )
    }

    #[rstest]
    #[case::one(moving("Wolf", "Bear", ""), vec![plus("Wolf", -1), plus("Bear", 1)])]
    #[case::two(moving("Wolf", "Source", r#","count":2"#), vec![plus("Wolf", -2), plus("Source", 2)])]
    #[case::more_than_there_are(moving("Wolf", "Bear", r#","count":9"#), vec![plus("Wolf", -3), plus("Bear", 3)])]
    #[case::from_a_permanent_with_none(moving("Bear", "Wolf", ""), vec![])]
    #[case::onto_itself(moving("Wolf", "Wolf", ""), vec![])]
    #[case::a_count_of_nothing(moving("Wolf", "Bear", r#","count":0"#), vec![])]
    #[case::from_nothing(moving("Nobody", "Bear", ""), vec![])]
    #[case::onto_nothing(moving("Wolf", "Nobody", ""), vec![])]
    #[case::onto_a_card_in_a_hand(
        r#"{"MoveCounters":{"from":{"Each":[{"Named":"Wolf"}]},"to":{"Each":[{"Named":"Spell"},{"In":"Hand"}]},"counter":"+1/+1"}}"#.to_owned(),
        vec![]
    )]
    #[case::the_first_object_of_several_takes_them(
        r#"{"MoveCounters":{"from":{"Each":[{"Named":"Wolf"}]},"to":{"Each":[{"Type":"Creature"}]},"counter":"+1/+1"}}"#.to_owned(),
        vec![plus("Wolf", -1), plus("Source", 1)]
    )]
    #[case::each_of_a_kind_gives_up_to_the_count(
        r#"{"MoveCounters":{"from":{"Each":[{"Type":"Creature"}]},"to":{"Each":[{"Named":"Bear"}]},"counter":"+1/+1"}}"#.to_owned(),
        vec![plus("Wolf", -1), plus("Bear", 1)]
    )]
    fn it_moves_counters_between_permanents(
        #[case] json: String,
        #[case] expected: Vec<(String, CounterKind, i32)>,
    ) {
        assert_eq!(proposed(&game(), &json), expected);
    }

    #[test]
    fn it_refuses_another_effect_by_name() {
        let game = game();
        let source = named(&game, "Source");
        let resolving = Resolving::begin(source.id);
        let cx = Cx {
            scope: Scope::announcing(&game, ME, source),
            resolving: &resolving,
        };
        let effect: Effect = serde_json::from_str(r#"{"Draw":{}}"#).unwrap();
        assert_eq!(
            run(&cx, &effect).unwrap_err(),
            ResolveError::Invalid("the MoveCounters primitive was given another effect".into())
        );
    }
}
