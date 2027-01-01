//! Whether a yes to "you may" does anything (CR 608.2d: a player can't choose an option that's impossible). The effects are
//! run on a copy of the state as the engine would run them after a yes, up to the first event that changes something or
//! the first question: a permanent that has left, nothing to sacrifice, no card to discard and no creature to copy all
//! come to an end without either, and nobody is asked.

use mtg_cards::effect::{Effect, branches};
use mtg_cards::refs::{Pred, ZoneKind};
use mtg_cards::value::Amount;
use mtg_core::ids::PlayerId;
use serde_json::Value;

use super::left_name;
use super::may::performed_name;
use super::repeat_each::repeat_at;
use crate::answers::{Outcome, handle};
use crate::choose::{CardsChoice, OptionChoice, Target};
use crate::decision::{Answer, DecisionKind};
use crate::events::Event;
use crate::flow::Progress;
use crate::fold::apply_event;
use crate::memory::Held;
use crate::resolve::cle2_passes::Passes;
use crate::resolve::{Bindings, Cx, Next, rules_of, tree};
use crate::state::GameState;
use crate::zones::Zone;

/// The most steps that are looked at; past them the yes counts as one that does something.
const MOST_STEPS: usize = 256;

/// What comes of a yes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Yes {
    /// Something, or it takes a player to tell.
    Something,
    /// Nothing, as every player can see.
    Nothing,
    /// Nothing, which hangs on cards only the player asked sees.
    NothingUnseen,
}

/// What comes of the yes of `player` to the "may" the resolution stands at, whose answer is bound to `bind`.
pub(super) fn of(cx: &Cx<'_>, player: PlayerId, effects: &[Effect], bind: Option<&str>) -> Yes {
    if discards_the_hand(effects) && asks_if_done(cx) {
        return Yes::Something;
    }
    let mut bound = Bindings::default();
    bound.insert(
        performed_name(cx.resolving.position()),
        vec![Target::Player(cx.controller())],
    );
    if let Some(name) = bind {
        bound.insert(name.to_owned(), vec![Target::Player(player)]);
    }
    match runs_out(cx, 0, bound) {
        Some(true) if on_unseen_cards(cx, player, effects) => Yes::NothingUnseen,
        Some(true) => Yes::Nothing,
        _ => Yes::Something,
    }
}

/// Whether the effects are "discard your hand", which a player with no cards in it can do as well (CR 701.9a).
fn discards_the_hand(effects: &[Effect]) -> bool {
    matches!(effects, [Effect::Discard { count: Amount::Count(cards), filter: None, .. }]
        if matches!(cards.0.as_slice(), [Pred::In(ZoneKind::Hand), Pred::OwnedBy(_)]))
}

/// Whether the rules after the step ask "if you do" (CR 608.2c).
fn asks_if_done(cx: &Cx<'_>) -> bool {
    let state = cx.state();
    let Some(object) = state.object(cx.resolving.object()) else {
        return false;
    };
    rules_of(state, object).is_some_and(|rules| {
        let modes = &object.choices().modes;
        read_after(rules.effects(), modes, cx.resolving.position()).contains("\"Performed\"")
    })
}

/// Whether neither the payment of nothing nor its refusal does anything, so that there is nothing to ask (a {0} paid to
/// keep what has left, an X that can only be 0); `paid` holds the names the payment binds.
pub(super) fn is_idle(cx: &Cx<'_>, paid: Vec<(String, Vec<Target>)>) -> bool {
    runs_out(cx, 0, paid.into_iter().collect()) == Some(true)
        && runs_out(cx, 1, Bindings::default()) == Some(true)
}

/// Whether the effects of the branch end with nothing done, `bound` holding the names the answer binds; `None` when that
/// cannot be told.
fn runs_out(cx: &Cx<'_>, branch: usize, bound: Bindings) -> Option<bool> {
    let state = cx.state();
    let at = cx.resolving.position();
    let object = state.object(cx.resolving.object())?;
    let rules = rules_of(state, object)?;
    let effects = rules.effects();
    let inside = tree::after(effects, &object.choices().modes, at, Next::Enter(branch));
    if !(inside.len() > at.len() && inside.starts_with(at)) {
        // A price without effects on one side does nothing there; any other step is not one of the object's own.
        let step = tree::effect_at(effects, &object.choices().modes, at)?;
        let empty = |step| {
            branches(step)
                .get(branch)
                .is_none_or(|side| side.is_empty())
        };
        return (matches!(step, Effect::Pay { .. }) && empty(step)).then_some(true);
    }
    from_step(cx, at, inside, bound.into_iter().collect())
}

/// Whether one more pass of the repeat `cx` stands at does nothing, `bound` holding the names it begins with.
pub(super) fn is_idle_pass(
    cx: &Cx<'_>,
    player: PlayerId,
    effects: &[Effect],
    bound: Vec<(String, Vec<Target>)>,
) -> bool {
    let at = repeat_at(cx);
    let inside = [at.as_slice(), &[0, 0]].concat();
    !on_unseen_cards(cx, player, effects) && from_step(cx, &at, inside, bound) == Some(true)
}

/// Whether the effects of the step at `at` do nothing from `inside` on.
fn from_step(
    cx: &Cx<'_>,
    at: &[usize],
    inside: Vec<usize>,
    bound: Vec<(String, Vec<Target>)>,
) -> Option<bool> {
    let state = cx.state();
    let resolving = state.resolving()?;
    if resolving.object() != cx.resolving.object()
        || resolving.position() != cx.resolving.position()
    {
        return None;
    }
    let object = state.object(cx.resolving.object())?;
    let after = read_after(
        rules_of(state, object)?.effects(),
        &object.choices().modes,
        at,
    );
    let mut copy = state.clone();
    // Of players who act together (CR 101.4) the one asked is looked at alone: an action does not wait for the others.
    if let Some(alone) = copy.resolving.as_mut() {
        alone.cle2_passes = Passes::default();
        for (name, others) in &mut alone.bindings {
            if name.ends_with(&left_name("")) {
                others.clear();
            }
        }
    }
    let begun = vec![Event::StepDone {
        position: inside,
        bound,
        snapshots: Vec::new(),
        amounts: Vec::new(),
        branch: None,
    }];
    let mut steps = MOST_STEPS;
    // The names the answer binds are read by the steps inside alone.
    ends_idle(
        copy,
        begun,
        (cx.resolving.position(), at, &after),
        &mut steps,
    )
}

/// Whether the step at `at`, asked at `asked`, ends in the game `copy` with nothing done once `events` happen; `after` holds
/// the rules that run then. A choice of one named option or one card is looked at with each of them, any other question counts as something.
fn ends_idle(
    mut copy: GameState,
    mut events: Vec<Event>,
    (asked, at, after): (&[usize], &[usize], &str),
    steps: &mut usize,
) -> Option<bool> {
    loop {
        *steps = steps.checked_sub(1)?;
        for event in &events {
            let ends = matches!(event, Event::ResolutionEnded { object, .. }
                if copy.resolving().is_some_and(|resolving| resolving.object() == *object));
            if !(ends
                || is_record(event)
                || remembers_nothing(&copy, event)
                || changes_nobody(&copy, event))
            {
                return Some(false);
            }
            if let Event::StepDone { bound, .. } = event
                && copy.resolving()?.position() != asked
                && bound.iter().any(|(name, who)| {
                    !who.is_empty() && !name.starts_with('?') && read_by(after, name)
                })
            {
                return Some(false);
            }
            apply_event(&mut copy, event).ok()?;
        }
        let Some(resolving) = copy.resolving() else {
            return Some(true);
        };
        let inside = resolving.position().strip_prefix(at);
        if inside.is_none_or(|inside| inside == [tree::NEXT_PASS]) {
            return Some(true);
        }
        events = match crate::flow::next(&copy) {
            Progress::Events(events) => events,
            Progress::Decide(question) => {
                let Some(answers) = single_picks(&question.kind) else {
                    return Some(false);
                };
                for chosen in answers {
                    let Ok(Outcome::Events(events)) = handle(&copy, None, false, &question, chosen)
                    else {
                        return Some(false);
                    };
                    if !ends_idle(copy.clone(), events, (asked, at, after), steps)? {
                        return Some(false);
                    }
                }
                return Some(true);
            }
            _ => return Some(false),
        };
    }
}

/// Every answer to a question that takes one of several named options or exactly one card; `None` for any other.
fn single_picks(question: &DecisionKind) -> Option<Vec<Answer>> {
    match question {
        DecisionKind::ChooseOption(options) => Some(
            (0..options.options.len())
                .map(|option| Answer::ChooseOption(OptionChoice(option)))
                .collect(),
        ),
        DecisionKind::ChooseCards(options) if options.min == 1 && options.max == 1 => Some(
            (options.from.iter())
                .map(|card| Answer::ChooseCards(CardsChoice(vec![*card])))
                .collect(),
        ),
        _ => None,
    }
}

/// The rules that run after the step at `position`, as they are written.
fn read_after(effects: &[Effect], chosen: &[usize], position: &[usize]) -> String {
    (1..=position.len())
        .filter_map(|length| tree::later(effects, chosen, &position[..length]))
        .filter_map(|later| serde_json::to_string(later).ok())
        .collect()
}

/// Whether the rules written in `after` read the name `bound`, of which only the part a card gives counts.
fn read_by(after: &str, bound: &str) -> bool {
    let name = bound.rsplit(':').next().unwrap_or(bound);
    after.contains(&format!("\"{name}\""))
}

/// Whether `event` says how far the resolution is and changes nothing else.
const fn is_record(event: &Event) -> bool {
    matches!(
        event,
        Event::StepDone { .. }
            | Event::ChoiceMade { .. }
            | Event::PilesReopened { .. }
            | Event::OptionTaken { .. }
            | Event::ConditionsFailed { .. }
            | Event::PriorityGranted { .. }
    )
}

/// Whether `event` begins a continuous effect on objects that are all gone.
fn changes_nobody(state: &GameState, event: &Event) -> bool {
    let Event::EffectCreated { effect } = event else {
        return false;
    };
    let crate::effects::Selector::Objects(objects) = &effect.selector else {
        return false;
    };
    !objects
        .iter()
        .any(|named| (state.object(named.id)).is_some_and(|object| object.reference() == *named))
}

/// Whether `event` writes nothing down where nothing is written.
fn remembers_nothing(state: &GameState, event: &Event) -> bool {
    let Event::Remembered(change) = event else {
        return false;
    };
    change.objects.is_empty()
        && change.values.iter().all(|value| *value == Held::Number(0))
        && !(change.replace && (state.memory).contains_key(&(change.source, change.slot.clone())))
}

/// Whether the effects take cards of a hand or library of `player` that has some: that they find none there is for the
/// player alone to know. Any card will do for a discard without a filter, so that one hides nothing.
fn on_unseen_cards(cx: &Cx<'_>, player: PlayerId, effects: &[Effect]) -> bool {
    let holds = |zone: Zone| !cx.state().zone(zone).is_empty();
    let (hand, library) = (holds(Zone::Hand(player)), holds(Zone::Library(player)));
    if !(hand || library) {
        return false;
    }
    let written = serde_json::to_value(effects).unwrap_or_default();
    hand && (reads_zone(&written, "Hand") || discards_some_kind(&written))
        || library && reads_zone(&written, "Library")
}

/// Whether the rules `written` name cards in the zone `zone`.
fn reads_zone(written: &Value, zone: &str) -> bool {
    match written {
        Value::Object(fields) => (fields.iter())
            .any(|(name, value)| name == "In" && *value == *zone || reads_zone(value, zone)),
        Value::Array(rules) => rules.iter().any(|rule| reads_zone(rule, zone)),
        _ => false,
    }
}

/// Whether the rules `written` discard a card of some kind.
fn discards_some_kind(written: &Value) -> bool {
    match written {
        Value::Object(fields) => fields.iter().any(|(name, value)| {
            name == "Discard" && value.get("filter").is_some_and(|filter| !filter.is_null())
                || discards_some_kind(value)
        }),
        Value::Array(rules) => rules.iter().any(discards_some_kind),
        _ => false,
    }
}
