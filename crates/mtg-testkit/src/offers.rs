//! Whether every play a priority window offers can be taken through to the stack: each cast, activation and special
//! action is begun on a copy of the game and its announcement answered until it is put on the stack (or taken) or
//! rewound with nothing done.

use std::fmt;

use mtg_core::ids::PlayerId;
use mtg_engine::choose::{Target, TargetChoice};
use mtg_engine::decision::{
    Answer, Decision, DecisionKind, PayChoice, PriorityAction, PriorityOptions,
};
use mtg_engine::zones::Zone;
use mtg_engine::{Engine, Event};

use crate::bot::{RandomBot, priority_actions};

/// Answers an announcement may take before the probe gives it up as stuck.
const MAX_STEPS: usize = 64;

/// The tries a play gets on top once all of the asked ones failed: an unlucky answer (a creature too cheap for emerge, a
/// target that is no commander) is no wrong offer.
const MORE_TRIES: u64 = 29;

/// A play the priority window offered that ended with nothing done whichever way it was answered.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Unanswered {
    /// The seat that was offered the play.
    pub player: PlayerId,
    /// The turn number.
    pub turn: u32,
    /// The offered action.
    pub action: PriorityAction,
    /// The name of the card or permanent the action is about.
    pub name: String,
    /// How the last try ended: the answer refused, or the question it was left at.
    pub why: String,
    /// The seat's permanents, a tapped one with a `*`, for a scenario that shows the same.
    pub table: String,
}

impl fmt::Display for Unanswered {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "{:?} on turn {}: {:?} ({}): {}; controls {}",
            self.player, self.turn, self.action, self.name, self.why, self.table
        )
    }
}

/// Whether `action` is a play the announcement check covers: a cast, an activation or a special action.
const fn is_play(action: &PriorityAction) -> bool {
    !matches!(
        action,
        PriorityAction::Pass
            | PriorityAction::PlayLand(_)
            | PriorityAction::PlayLandFace(..)
            | PriorityAction::ActivateMana(_)
            | PriorityAction::Manual(_)
    )
}

/// The plays the priority decision of `engine` offers that cannot be taken: each is tried `tries` times with differently
/// seeded answers and [`MORE_TRIES`] on top, the first paying automatically, and counts as answered once a try commits an
/// event.
pub fn unanswered_plays(engine: &Engine, seed: u64, tries: u64) -> Vec<Unanswered> {
    unanswered_among(engine, seed, tries, is_play)
}

/// [`unanswered_plays`] of the plays `wanted` picks.
pub fn unanswered_among(
    engine: &Engine,
    seed: u64,
    tries: u64,
    wanted: impl Fn(&PriorityAction) -> bool,
) -> Vec<Unanswered> {
    let Some(decision) = engine.decision() else {
        return Vec::new();
    };
    let DecisionKind::Priority(options) = &decision.kind else {
        return Vec::new();
    };
    priority_actions(options)
        .into_iter()
        .filter(|action| is_play(action) && wanted(action))
        .filter_map(|action| {
            let mut why = String::new();
            for attempt in 0..tries + MORE_TRIES {
                let mut copy = engine.clone();
                let begun = copy.apply(Answer::Priority(action.clone()));
                why = begun
                    .map_err(|refusal| refusal.to_string())
                    .and_then(|events| taken(copy, &events, decision.player, seed, attempt))
                    .err()?;
            }
            (tries > 0).then(|| Unanswered {
                player: decision.player,
                turn: engine.state().turn().number(),
                name: name_of(engine, &action),
                action,
                why,
                table: table_of(engine, decision.player),
            })
        })
        .collect()
}

/// Whether the cast or activation `action`, which the priority decision of `engine` leaves out, is put on the stack when
/// it is announced all the same: one of `tries` announcements with differently seeded answers commits it.
pub fn announced_anyway(engine: &Engine, action: &PriorityAction, seed: u64, tries: u64) -> bool {
    let Some(player) = engine.decision().map(|decision| decision.player) else {
        return false;
    };
    (0..tries).any(|attempt| {
        let mut copy = engine.clone();
        copy.announce_anyway(action)
            .is_ok_and(|events| taken(copy, &events, player, seed, attempt).is_ok())
    })
}

/// Every action `options` offers, the pass first.
pub fn plays(options: &PriorityOptions) -> Vec<PriorityAction> {
    priority_actions(options)
}

/// Whether `answer` to the question `engine` waits for leads an announcement of `player` to the stack in one of `tries`
/// ways to answer the rest of it; else how the last one ended.
pub fn leads_on(
    engine: &Engine,
    answer: &Answer,
    player: PlayerId,
    seed: u64,
    tries: u64,
) -> Result<(), String> {
    let mut why = "no try".to_owned();
    for attempt in 0..tries {
        let mut copy = engine.clone();
        let begun = copy.apply(answer.clone());
        let ended = begun
            .map_err(|refusal| format!("{refusal}: the answer itself"))
            .and_then(|events| taken(copy, &events, player, seed, attempt));
        match ended {
            Ok(()) => return Ok(()),
            Err(ended) => why = ended,
        }
    }
    Err(why)
}

/// The permanents `player` controls by name, a tapped one with a `*`.
fn table_of(engine: &Engine, player: PlayerId) -> String {
    let state = engine.state();
    let names: Vec<String> = state
        .zone(Zone::Battlefield)
        .iter()
        .filter_map(|id| state.object(*id))
        .filter(|object| object.controller() == player)
        .map(|object| {
            let tapped = object
                .permanent()
                .is_some_and(mtg_engine::object::PermanentState::tapped);
            format!("{}{}", object.card().name, if tapped { "*" } else { "" })
        })
        .collect();
    names.join("; ")
}

/// The name of the object `action` is about.
fn name_of(engine: &Engine, action: &PriorityAction) -> String {
    let object = match action {
        PriorityAction::CastSpell(id)
        | PriorityAction::Suspend(id)
        | PriorityAction::Foretell(id)
        | PriorityAction::Plot(id)
        | PriorityAction::R120Discard(id)
        | PriorityAction::TurnFaceUp(id)
        | PriorityAction::CastPrepared(id) => Some(*id),
        PriorityAction::Activate(ability) => Some(ability.object),
        _ => None,
    };
    object.and_then(|id| engine.state().object(id)).map_or_else(
        || "companion".to_owned(),
        |object| object.card().name.clone(),
    )
}

/// Whether `events`, committed by a try, did what was offered: anything but taking the announcement back.
fn did_something(events: &[Event]) -> bool {
    events
        .iter()
        .any(|event| !matches!(event, Event::AnnouncementRewound { .. }))
}

/// The targets `picked`, halved up to three times over the tries but never fewer than asked for: each may cost more (strive), so a
/// play is offered rightly when some number of them can be paid.
fn fewer(decision: &Decision, mut picked: Vec<Target>, attempt: u64) -> Vec<Target> {
    let least = match &decision.kind {
        DecisionKind::ChooseTargets(options) => options.min as usize,
        _ => picked.len(),
    };
    let halved = (0..attempt % 4).fold(picked.len(), |count, _| count.div_ceil(2));
    picked.truncate(halved.max(least));
    picked
}

/// Whether one try at the play just begun on `copy`, which logged `begun`, gets past its announcement: the announcement is
/// answered by a seeded bot, paying automatically on the first try, with fewer targets on each further one and never
/// cancelling; else how it ended.
fn taken(
    mut copy: Engine,
    begun: &[Event],
    player: PlayerId,
    seed: u64,
    attempt: u64,
) -> Result<(), String> {
    let mark = copy.events().len() - begun.len();
    let done = |events: &[Event], last: &str| {
        did_something(events)
            .then_some(())
            .ok_or_else(|| format!("{events:?} after {last}"))
    };
    let mut last = "no answer".to_owned();
    let stream = u64::try_from(player.index()).unwrap_or(0) + 1;
    let mut bot = RandomBot::new(seed ^ attempt.rotate_left(17), stream);
    for _ in 0..MAX_STEPS {
        if copy.events().len() > mark {
            return done(&copy.events()[mark..], &last);
        }
        let Some(decision) = copy.decision().cloned() else {
            return Ok(());
        };
        // Another player may answer a part of it: "target creature an opponent chooses".
        if matches!(decision.kind, DecisionKind::Priority(_)) {
            return Err(format!("left at {:?}", decision.kind.name()));
        }
        let answer = match &decision.kind {
            // The last life is paid by hand alone (Phyrexian mana).
            DecisionKind::PayMana(options) if !options.auto_available && options.life > 0 => {
                return Ok(());
            }
            DecisionKind::PayMana(options) if attempt == 0 || !options.can_cancel => {
                Answer::PayMana(PayChoice::Auto)
            }
            _ => match bot.choose(&decision) {
                Answer::PayMana(PayChoice::Cancel) => Answer::PayMana(PayChoice::Auto),
                Answer::ChooseTargets(TargetChoice::Targets(picked)) => {
                    Answer::ChooseTargets(TargetChoice::Targets(fewer(&decision, picked, attempt)))
                }
                answer => answer,
            },
        };
        last = format!("{answer:?} to {:?}", decision.kind);
        copy.apply(answer)
            .map_err(|refusal| format!("{refusal}: {last}"))?;
    }
    done(&copy.events()[mark..], &last)
}
