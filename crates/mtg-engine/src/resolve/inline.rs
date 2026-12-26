//! Effects that run in the middle of something else, without the stack: what a mana ability does besides adding mana,
//! and what a replacement effect does instead of the event it replaces.
//!
//! The effects run step by step over the effect tree as a resolution does (`tree::after`), each step's names bound for
//! the steps after it, but the events are not folded between steps: they are proposed together.

use mtg_cards::effect::Effect;
use mtg_core::ids::{ObjectId, PlayerId};

use super::prim;
use super::{Cx, Next, ResolveError, Resolving, Run, START, Scope, tree};
use crate::abilities::Cause;
use crate::choose::Choice;
use crate::decision::Decision;
use crate::events::Event;
use crate::object::{GameObject, ObjectRef};
use crate::state::GameState;

/// What effects run in the middle of an event came to.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum Inline {
    /// The events of the effects.
    Events(Vec<Event>),
    /// The effects are a single "may" its player declined: the event happens as it is ("you may ... instead").
    Declined,
    /// A player has to answer first; the answers so far were used in order.
    Ask(Decision),
    /// The effects reached a spell cast (CR 608.2g): the events of the steps before it, and the cast and the steps after it
    /// to go on as part of the resolution, from `position` with the names and objects the steps before it bound and moved.
    R115Continue {
        /// The events of the steps before the cast.
        events: Vec<Event>,
        /// Where the steps go on.
        position: Vec<usize>,
        /// Names the steps before it bound.
        bound: Vec<(String, Vec<crate::choose::Target>)>,
        /// Objects the steps before it moved away, as they were.
        snapshots: Vec<crate::snapshot::Snapshot>,
    },
}

/// The answers given so far to the questions of effects run inline, in the order they were asked.
pub(crate) type Answers<'a> = &'a mut dyn FnMut() -> Option<(PlayerId, Choice)>;

/// What the other replacement effects made of the events of one step of an inline run.
pub(crate) enum R114Replaced {
    /// The events that happen in place of the step's.
    Events(Vec<Event>),
    /// A player has to answer first.
    Ask(Decision),
}

/// Passes the draws one step of a replacement's run makes through the other replacement effects, in the state the steps
/// before it leave: "draw a card, then reveal it" reveals only a card that was drawn (CR 614.6, 121.6).
pub(crate) type R114Replace<'a> =
    &'a mut dyn FnMut(&GameState, Vec<Event>) -> Result<R114Replaced, ResolveError>;

/// The events of `effects` run now for `player` as the controller of `source`, each as the effect proposes it.
///
/// An effect that needs an answer is an error: a mana ability asks nobody anything (CR 605.3b). `ability` is the mana
/// ability they are of, for the times it was activated.
pub(crate) fn run_inline(
    state: &GameState,
    player: PlayerId,
    source: &GameObject,
    effects: &[Effect],
    ability: Option<super::value::Cle3Ability>,
) -> Result<Vec<Event>, ResolveError> {
    let base = Base::Mana {
        state,
        player,
        source: source.reference(),
        ability,
    };
    match drive(
        &base,
        source.id,
        effects,
        &mut || None,
        (None, &[]),
        None,
        false,
    )?
    .0
    {
        Inline::Events(events) => Ok(events),
        Inline::Declined => Ok(Vec::new()),
        Inline::Ask(_) | Inline::R115Continue { .. } => Err(ResolveError::Invalid(
            "an effect run in the middle of something else asked a question".into(),
        )),
    }
}

/// The events of `effects` run now for `player` as the controller of `source`, with names bound before the first step: what
/// a special action does ("If you do, prevent the next 1 damage that would be dealt to that permanent or player"). An effect
/// that needs an answer is an error.
pub(crate) fn r114_run_bound(
    state: &GameState,
    player: PlayerId,
    source: ObjectRef,
    effects: &[Effect],
    bound: &[(String, Vec<crate::choose::Target>)],
) -> Result<Vec<Event>, ResolveError> {
    let base = Base::Mana {
        state,
        player,
        source,
        ability: None,
    };
    match drive(
        &base,
        source.id,
        effects,
        &mut || None,
        (None, bound),
        None,
        false,
    )?
    .0
    {
        Inline::Events(events) => Ok(events),
        Inline::Declined => Ok(Vec::new()),
        Inline::Ask(_) | Inline::R115Continue { .. } => Err(ResolveError::Invalid(
            "a special action's effects asked a question".into(),
        )),
    }
}

/// The names a shield fixed as it began, with what each stands for.
type Mp3Bound<'a> = &'a [(String, Vec<crate::choose::Target>)];

/// The events of `effects` that a replacement effect of `source` runs in place of the event `cause` describes: the
/// effects read its player or object (`Triggering`), its amount and the source of its damage (`Dealer`).
///
/// A question is asked of the player the effect names, the controller of the replacement by default (CR 614.1, 616):
/// `answer` gives the answers so far in order, and the first question left without one comes back as `Inline::Ask`.
/// `replace` passes the draws of a step through the other replacement effects before the steps after it run (CR 614.6).
/// `entering` is the card an "as enters" replacement runs for and the permanent it becomes (`Scope::r614_enters`), and
/// `bound` what a shield fixed as it began.
pub(crate) fn w5d_run_instead(
    state: &GameState,
    (player, source): (PlayerId, ObjectRef),
    cause: &Cause,
    effects: &[Effect],
    answer: Answers<'_>,
    replace: Option<R114Replace<'_>>,
    (entering, bound): (Option<(ObjectRef, ObjectRef)>, Mp3Bound<'_>),
) -> Result<Inline, ResolveError> {
    let base = Base::Instead {
        state,
        player,
        source,
        cause,
        r614_enters: entering,
    };
    drive(
        &base,
        source.id,
        effects,
        answer,
        (None, bound),
        replace,
        true,
    )
    .map(|(ran, _)| ran)
}

/// The events of the `effects` a triggered mana ability has besides its mana, run on the spot for its controller with the
/// tap that triggered it as its cause (CR 605.4a).
pub(crate) fn mp3_run_triggered(
    state: &GameState,
    by: (PlayerId, ObjectRef),
    cause: &Cause,
    effects: &[Effect],
) -> Result<Vec<Event>, ResolveError> {
    match r370_run_instead_bound(state, by, cause, effects, &[], &mut || None)? {
        Inline::Events(events) => Ok(events),
        Inline::Declined => Ok(Vec::new()),
        Inline::Ask(_) | Inline::R115Continue { .. } => Err(ResolveError::Invalid(
            "a triggered mana ability asked a question".into(),
        )),
    }
}

/// `w5d_run_instead` with names bound before the first step: the targets a damage shield fixed as it began.
pub(crate) fn r370_run_instead_bound(
    state: &GameState,
    (player, source): (PlayerId, ObjectRef),
    cause: &Cause,
    effects: &[Effect],
    bound: &[(String, Vec<crate::choose::Target>)],
    answer: Answers<'_>,
) -> Result<Inline, ResolveError> {
    let base = Base::Instead {
        state,
        player,
        source,
        cause,
        r614_enters: None,
    };
    drive(
        &base,
        source.id,
        effects,
        answer,
        (None, bound),
        None,
        false,
    )
    .map(|(ran, _)| ran)
}

/// [`w5d_run_instead`] that also works out `count` once the effects have run, in the scope their steps leave (the names
/// they bound, the state they left): "As ~ enters, ... ~ enters with a +1/+1 counter on it for each ...".
pub(crate) fn r304_run_then_count(
    state: &GameState,
    (player, source): (PlayerId, ObjectRef),
    cause: &Cause,
    (effects, count): (&[Effect], &mtg_cards::value::Amount),
    answer: Answers<'_>,
    entering: Option<(ObjectRef, ObjectRef)>,
) -> Result<(Inline, i64), ResolveError> {
    let base = Base::Instead {
        state,
        player,
        source,
        cause,
        r614_enters: entering,
    };
    drive(
        &base,
        source.id,
        effects,
        answer,
        (Some(count), &[]),
        None,
        false,
    )
}

/// Runs the effect tree from its first effect to its end: a question takes the next answer and runs the step again, and
/// a finished step folds its names into the run (`fold::step_done`). An effect that needs its own events folded first
/// (`Next::Again`) or casts a spell is an error.
///
/// A step reads the state the steps before it leave ("draw a card, then discard a card" offers the card drawn): their
/// events are folded onto a copy of the state, which the real fold repeats in the same order once the batch is applied.
fn drive(
    base: &Base<'_>,
    object: ObjectId,
    effects: &[Effect],
    answer: Answers<'_>,
    (count, bound): (
        Option<&mtg_cards::value::Amount>,
        &[(String, Vec<crate::choose::Target>)],
    ),
    mut replace: Option<R114Replace<'_>>,
    continues: bool,
) -> Result<(Inline, i64), ResolveError> {
    let mut resolving = Resolving::begin(object);
    // What a shield fixed as it began is what a step before the first one bound: names, kept numbers and the X.
    let start = resolving.position.clone();
    crate::fold::step_done(&mut resolving, &start, bound, &[]).map_err(ResolveError::Invalid)?;
    let mut events = Vec::new();
    let mut steps = 0_usize;
    let mut moved = std::collections::BTreeSet::new();
    let mut after: Option<GameState> = None;
    while let Some(effect) = tree::effect_at(effects, &[], &resolving.position) {
        steps += 1;
        if steps > 10_000 {
            return Err(ResolveError::Invalid(
                "effects run in the middle of an event went on without end".into(),
            ));
        }
        // A cast goes on as part of the resolution the replaced event is in, with the names bound so far (CR 608.2g).
        if continues && matches!(effect, Effect::CastFromZone { .. }) {
            return Ok((
                Inline::R115Continue {
                    events,
                    position: resolving.position.clone(),
                    bound: resolving
                        .bindings
                        .iter()
                        .map(|(name, targets)| (name.clone(), targets.clone()))
                        .collect(),
                    snapshots: resolving.snapshots.clone(),
                },
                0,
            ));
        }
        match step(base, after.as_ref(), &resolving, effect)? {
            Run::Ask(decision) => match answer() {
                Some(given) => resolving.journal.push(given),
                None => return Ok((Inline::Ask(decision), 0)),
            },
            Run::Cast(_) => {
                return Err(ResolveError::Invalid(
                    "an effect run in the middle of something else casts no spell".into(),
                ));
            }
            Run::Done {
                events: made,
                mut bound,
                snapshots,
                next,
            } => {
                if next == Next::Again {
                    return Err(ResolveError::Invalid(
                        "an effect run in the middle of something else cannot wait for its own events"
                            .into(),
                    ));
                }
                let made = match replace.as_mut() {
                    Some(replace) if r114_draws(effect, &made) => {
                        match replace(after.as_ref().unwrap_or_else(|| base.state()), made)? {
                            R114Replaced::Events(replaced) => {
                                r114_rebind(&mut bound, &replaced);
                                replaced
                            }
                            R114Replaced::Ask(decision) => return Ok((Inline::Ask(decision), 0)),
                        }
                    }
                    _ => made,
                };
                if resolving.position == START
                    && next == Next::Sibling
                    && matches!(effects, [Effect::May { .. }])
                {
                    return Ok((Inline::Declined, 0));
                }
                // An object an earlier step moved is a new object (CR 400.7): a later step's move of it finds nothing.
                // A step that read the folded state found it as the new object it is, which it may move.
                let made: Vec<Event> = if after.is_some() {
                    made
                } else {
                    made.into_iter()
                        .filter_map(|event| still_there(event, &moved))
                        .collect()
                };
                moved.extend(made.iter().filter_map(moved_object));
                let position = tree::after(effects, &[], &resolving.position, next);
                if !made.is_empty() && tree::effect_at(effects, &[], &position).is_some() {
                    let state = after.as_ref().unwrap_or_else(|| base.state());
                    after = folded(state, &made, base.r614_permanent());
                }
                // The run keeps the counters it puts and removes, as a resolution's fold does ("removed this way").
                for event in &made {
                    if let Event::CountersChanged(changed) = event {
                        super::prim::r110_remove_put::r110_note(&mut resolving, changed);
                    }
                }
                events.extend(made);
                crate::fold::step_done(&mut resolving, &position, &bound, &snapshots)
                    .map_err(ResolveError::Invalid)?;
            }
        }
    }
    let counted = match count {
        Some(amount) => base.scope(after.as_ref(), &resolving).amount(amount)?,
        None => 0,
    };
    Ok((Inline::Events(events), counted))
}

/// Where effects run inline read their scope from.
enum Base<'s> {
    /// A mana ability's effects besides its mana, announced by `player` for `source`.
    Mana {
        state: &'s GameState,
        player: PlayerId,
        source: ObjectRef,
        ability: Option<super::value::Cle3Ability>,
    },
    /// A replacement effect of `source`, controlled by `player`, in place of the event `cause` describes; for an "as
    /// enters" replacement, the card it runs for and the permanent that card becomes.
    Instead {
        state: &'s GameState,
        player: PlayerId,
        source: ObjectRef,
        cause: &'s Cause,
        r614_enters: Option<(ObjectRef, ObjectRef)>,
    },
}

/// `state` with `events` folded onto a copy of it, or `None` when one of them does not fold there: the steps after then
/// read the state the run began in, as they did before any step was folded. The counters put on `entering`, a permanent
/// that is not there before its card enters, and the form it takes wait for it and are not folded.
fn folded(state: &GameState, events: &[Event], entering: Option<ObjectRef>) -> Option<GameState> {
    let mut copy = state.clone();
    let waits = |event: &Event| {
        matches!(event, Event::CountersChanged(changed)
            if entering.is_some_and(|permanent| changed.on == crate::choose::Target::Object(permanent)))
            || matches!(event, Event::BecameCopy(copy)
                if entering.is_some_and(|permanent| copy.object == permanent.id))
    };
    events
        .iter()
        .filter(|event| !waits(event))
        .all(|event| crate::fold::apply_event(&mut copy, event).is_ok())
        .then_some(copy)
}

impl Base<'_> {
    /// The state the run began in.
    const fn state(&self) -> &GameState {
        match self {
            Base::Mana { state, .. } | Base::Instead { state, .. } => state,
        }
    }

    /// The permanent the card an "as enters" replacement runs for becomes; none for any other run.
    const fn r614_permanent(&self) -> Option<ObjectRef> {
        match self {
            Base::Instead {
                r614_enters: Some((_, permanent)),
                ..
            } => Some(*permanent),
            _ => None,
        }
    }

    /// The scope of a step: the base read in `after` (the state the steps before it left) when given, with the names and
    /// objects the steps before it bound and moved away.
    fn scope<'a>(&'a self, after: Option<&'a GameState>, resolving: &'a Resolving) -> Scope<'a> {
        let mut scope = match self {
            Base::Mana {
                state,
                player,
                source,
                ability,
            } => Scope {
                cle3_mana: *ability,
                ..Scope::announcing(after.unwrap_or(state), *player, *source)
            },
            Base::Instead {
                state,
                player,
                source,
                cause,
                r614_enters,
            } => Scope {
                r614_enters: *r614_enters,
                ..Scope::triggered(after.unwrap_or(state), *player, *source, cause)
            },
        };
        scope.bindings = &resolving.bindings;
        scope.inline = Some(resolving);
        scope.departed = &resolving.snapshots;
        scope.snapshots.extend(resolving.snapshots.iter());
        scope
    }
}

/// One step of the run at the position `resolving` stands at.
fn step(
    base: &Base<'_>,
    after: Option<&GameState>,
    resolving: &Resolving,
    effect: &Effect,
) -> Result<Run, ResolveError> {
    let cx = Cx {
        scope: base.scope(after, resolving),
        resolving,
    };
    prim::run(&cx, effect)
}

/// The object a zone change moves.
const fn moved_object(event: &Event) -> Option<ObjectId> {
    match event {
        Event::ZoneChanged { object, .. } => Some(*object),
        _ => None,
    }
}

/// The event with the objects in `moved` taken out of it: a move of one of them is no event, and a library bottomed
/// keeps the other cards.
fn still_there(event: Event, moved: &std::collections::BTreeSet<ObjectId>) -> Option<Event> {
    match event {
        Event::ZoneChanged { object, .. } if moved.contains(&object) => None,
        Event::LibraryBottomed {
            player,
            cards,
            random,
        } => {
            let cards: Vec<ObjectId> = cards
                .into_iter()
                .filter(|card| !moved.contains(card))
                .collect();
            (!cards.is_empty()).then_some(Event::LibraryBottomed {
                player,
                cards,
                random,
            })
        }
        other => Some(other),
    }
}

/// Whether the step is a draw whose events the other replacement effects see before the steps after it run.
fn r114_draws(effect: &Effect, events: &[Event]) -> bool {
    matches!(effect, Effect::Draw { .. })
        && events.iter().any(|event| {
            matches!(
                event,
                Event::CardDrawn { .. } | Event::DrewFromEmptyLibrary { .. }
            )
        })
}

/// The names a draw step bound keep only the cards that were drawn once the other replacement effects had their way: a card
/// a replacement put elsewhere was never drawn, so "reveal it" finds nothing (CR 614.6).
fn r114_rebind(bound: &mut [(String, Vec<crate::choose::Target>)], events: &[Event]) {
    let drawn: Vec<ObjectId> = events
        .iter()
        .filter_map(|event| match event {
            Event::CardDrawn { object, .. } => Some(*object),
            _ => None,
        })
        .collect();
    for (_, targets) in bound.iter_mut() {
        targets.retain(|target| match target {
            crate::choose::Target::Object(object) => drawn.contains(&object.id),
            crate::choose::Target::Player(_) => true,
        });
    }
}
