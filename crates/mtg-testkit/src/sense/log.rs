//! A watched game as a player would retell it: a line per play and per thing that happened, and each turn opens with
//! every seat's life, hand and lands and the hand and board of the seat whose turn it is.

use std::fmt::Write as _;

use mtg_cards::value::CounterKind;
use mtg_core::ids::{ObjectId, PlayerId};
use mtg_engine::choose::{Choices, Target, TargetChoice};
use mtg_engine::combat::{AttackTarget, DamageTarget};
use mtg_engine::decision::{Answer, DecisionKind};
use mtg_engine::events::{Event, ResolutionOutcome, ZoneCause};
use mtg_engine::state::GameState;
use mtg_engine::turn::Step;
use mtg_engine::zones::Zone;
use mtg_engine::{Decision, Engine};

use super::read::name;
use crate::brain::seen::Seen;

/// The log of one game so far.
#[derive(Default)]
pub struct Log {
    told: usize,
    text: String,
    /// The line being gathered: how it opens, and the items that follow.
    open: Option<(String, Vec<String>)>,
    /// The step to name before the next line.
    step: Option<Step>,
}

impl Log {
    /// What has been told.
    pub fn text(&self) -> &str {
        &self.text
    }

    /// Adds `item` to the line that opens with `head`, or starts it.
    fn add(&mut self, head: String, item: String) {
        match &mut self.open {
            Some((open, items)) if *open == head => items.push(item),
            _ => {
                self.close();
                self.open = Some((head, vec![item]));
            }
        }
    }

    /// Writes the gathered line.
    fn close(&mut self) {
        let Some((head, items)) = self.open.take() else {
            return;
        };
        if let Some(step) = self.step.take() {
            let _ = writeln!(self.text, " -- {step:?}");
        }
        let _ = writeln!(self.text, " {head}{}", counted(items));
    }

    /// Tells what happened up to `decision` and the answer given to it.
    pub fn answered(&mut self, engine: &Engine, decision: &Decision, answer: &Answer) {
        self.catch_up(engine);
        if let Some(said) = said(engine, decision, answer) {
            self.add(format!("s{}: ", decision.player.index()), said);
        }
    }

    /// Tells every event not told yet.
    pub fn catch_up(&mut self, engine: &Engine) {
        let events = engine.events();
        for event in events.get(self.told..).unwrap_or_default() {
            match event {
                Event::TurnBegan { number, active, .. } => {
                    self.close();
                    self.step = None;
                    let head = header(engine.state(), *number, *active);
                    self.text.push_str(&head);
                }
                Event::StepBegan { step } => {
                    self.close();
                    let named = matches!(step, Step::Main2 | Step::End | Step::DeclareAttackers);
                    self.step = named.then_some(*step);
                }
                _ => {
                    if let Some((head, item)) = told(engine, event) {
                        self.add(head, item);
                    }
                }
            }
        }
        self.told = events.len();
    }
}

/// `items` in one string, equal ones counted.
fn counted(items: Vec<String>) -> String {
    let mut counted: Vec<(String, u32)> = Vec::new();
    for item in items {
        match counted.iter_mut().find(|(have, _)| *have == item) {
            Some((_, count)) => *count += 1,
            None => counted.push((item, 1)),
        }
    }
    let words: Vec<String> = counted
        .into_iter()
        .map(|(item, count)| {
            if count > 1 {
                format!("{item} x{count}")
            } else {
                item
            }
        })
        .collect();
    words.join(", ")
}

/// The opening of a turn.
fn header(state: &GameState, turn: u32, active: PlayerId) -> String {
    let mut out = format!("== T{turn} s{}", active.index());
    let seen = Seen::new(state, active);
    let bodies = seen.bodies();
    for player in state.players() {
        let id = player.id();
        if !state.is_alive(id) {
            let _ = write!(out, " | s{} out", id.index());
            continue;
        }
        let lands = bodies
            .iter()
            .filter(|b| b.controller == id && b.is_land())
            .count();
        let _ = write!(
            out,
            " | s{} {} life {} cards {lands} lands",
            id.index(),
            player.life(),
            state.zone(Zone::Hand(id)).len()
        );
    }
    let named = |id: ObjectId| {
        state
            .source_object(id)
            .map_or_default(|object| object.card().name.clone())
    };
    let hand: Vec<String> = seen.own_hand().iter().map(|id| named(*id)).collect();
    let board: Vec<String> = bodies
        .iter()
        .filter(|b| b.controller == active && !b.is_land())
        .map(|b| {
            let host = state
                .object(b.id)
                .and_then(mtg_engine::object::GameObject::permanent)
                .and_then(mtg_engine::object::PermanentState::attached_to);
            let on = host.map_or_default(|host| format!(" on {}", named(host.id)));
            let size = if b.is_creature() {
                format!(" {}/{}", b.power(), b.toughness())
            } else {
                String::new()
            };
            format!("{}{size}{on}", named(b.id))
        })
        .collect();
    let _ = write!(
        out,
        "\n   hand: {}\n   board: {}\n",
        counted(hand),
        counted(board)
    );
    out
}

/// A target by name.
fn target(engine: &Engine, target: &Target) -> String {
    match target {
        Target::Player(player) => format!("s{}", player.index()),
        Target::Object(aim) => owned(engine, aim.id),
    }
}

/// An object by name with its controller's seat.
fn owned(engine: &Engine, id: ObjectId) -> String {
    let holder = engine
        .state()
        .object(id)
        .map_or_default(|found| format!("s{}'s ", found.controller().index()));
    format!("{holder}{}", name(engine, id))
}

/// The choices of a spell or ability in short.
fn chosen(engine: &Engine, choices: &Choices) -> String {
    let mut out = String::new();
    if !choices.modes.is_empty() {
        let _ = write!(out, " modes {:?}", choices.modes);
    }
    if let Some(x) = choices.x {
        let _ = write!(out, " X={x}");
    }
    if !choices.optional_costs.is_empty() {
        let _ = write!(out, " costs {:?}", choices.optional_costs);
    }
    let aims: Vec<String> = choices
        .targets
        .iter()
        .flatten()
        .map(|aim| target(engine, aim))
        .collect();
    if !aims.is_empty() {
        let _ = write!(out, " -> {}", aims.join(" + "));
    }
    out
}

/// How a permanent left the battlefield.
fn departure(engine: &Engine, object: ObjectId, to: Zone, cause: &ZoneCause) -> (String, String) {
    let why = match (cause, to) {
        (ZoneCause::Sacrificed, _) => "sacrificed",
        (ZoneCause::Destroyed, _) => "destroyed",
        (_, Zone::Hand(_)) => "back to hand",
        (_, Zone::Library(_)) => "into the library",
        (_, Zone::Exile) => "exiled",
        (_, Zone::Command(_)) => "to the command zone",
        _ => "dies",
    };
    let owner = engine
        .state()
        .source_object(object)
        .map_or_default(|o| format!("s{}'s ", o.owner().index()));
    (format!("{why}: "), owner + &name(engine, object))
}

/// A card that reaches a hand or the battlefield from elsewhere than a draw or a land drop.
fn arrival(engine: &Engine, object: ObjectId, from: Zone, to: Zone) -> Option<(String, String)> {
    let from = match from {
        Zone::Library(_) => "library",
        Zone::Graveyard(_) => "graveyard",
        Zone::Exile => "exile",
        Zone::Hand(_) => "hand",
        _ => return None,
    };
    let to = match to {
        Zone::Battlefield => "battlefield",
        Zone::Hand(_) => "hand",
        _ => return None,
    };
    Some((format!("{from} to {to}: "), name(engine, object)))
}

/// An event as the head of its line and the item it adds, when a player would mention it.
fn told(engine: &Engine, event: &Event) -> Option<(String, String)> {
    let seat = |player: &PlayerId| format!("s{}", player.index());
    let of = |object: &ObjectId| name(engine, *object);
    Some(match event {
        Event::MulliganTaken { player, .. } => {
            (format!("{} mulligans", seat(player)), String::new())
        }
        Event::HandDealt { player, cards } => (
            format!("{} is dealt ", seat(player)),
            cards.iter().map(of).collect::<Vec<_>>().join(", "),
        ),
        Event::LandPlayed { player, object, .. } => {
            (format!("{} plays ", seat(player)), of(object))
        }
        Event::SpellCast {
            player,
            object,
            choices,
        } => (
            format!("{} CASTS ", seat(player)),
            of(object) + &chosen(engine, choices),
        ),
        Event::AbilityPutOnStack(put) => {
            let aimed = !put.choices.targets.iter().all(Vec::is_empty);
            if put.cause.is_some() && !aimed {
                return None;
            }
            let what = if put.cause.is_some() {
                "trigger"
            } else {
                "USES"
            };
            (
                format!("s{} {what} ", put.controller.index()),
                format!(
                    "{}#{}{}",
                    of(&put.source.id),
                    put.ability,
                    chosen(engine, &put.choices)
                ),
            )
        }
        Event::ResolutionEnded { object, outcome } if *outcome != ResolutionOutcome::Resolved => {
            (format!("{outcome:?}: "), of(object))
        }
        Event::CardDrawn { player, object } => (format!("{} draws ", seat(player)), of(object)),
        Event::CardDiscarded { player, object } => {
            (format!("{} discards ", seat(player)), of(object))
        }
        Event::AttackersDeclared { attackers, player } if !attackers.is_empty() => {
            let all: Vec<String> = attackers
                .iter()
                .map(|(id, at)| match at {
                    AttackTarget::Player(player) => format!("{} -> {}", of(id), seat(player)),
                    AttackTarget::Planeswalker(at) => {
                        format!("{} -> {}", of(id), owned(engine, *at))
                    }
                })
                .collect();
            (format!("{} ATTACKS ", seat(player)), counted(all))
        }
        Event::BlockersDeclared { blocks, player } if !blocks.is_empty() => {
            let all: Vec<String> = blocks
                .iter()
                .map(|(a, b)| format!("{} x {}", of(a), of(b)))
                .collect();
            (format!("{} BLOCKS ", seat(player)), counted(all))
        }
        Event::DamageDealt {
            source,
            target: DamageTarget::Player(player),
            amount,
            ..
        } => (
            format!("damage to {}: ", seat(player)),
            format!("{} {amount}", of(source)),
        ),
        Event::ZoneChanged {
            object,
            from: Zone::Battlefield,
            to,
            cause,
        } => departure(engine, *object, *to, cause),
        Event::ZoneChanged {
            object,
            from,
            to,
            cause,
        } if !matches!(cause, ZoneCause::LandPlayed) => arrival(engine, *object, *from, *to)?,
        _ => return told_of_players(engine, event),
    })
}

/// [`told`] for life, tokens, counters and turns.
fn told_of_players(engine: &Engine, event: &Event) -> Option<(String, String)> {
    let seat = |player: &PlayerId| format!("s{}", player.index());
    Some(match event {
        Event::LifeGained { player, amount } => {
            (format!("{} gains life ", seat(player)), amount.to_string())
        }
        Event::LifeLost { player, amount } => {
            (format!("{} loses life ", seat(player)), amount.to_string())
        }
        Event::LifePaid { player, amount, .. } => {
            (format!("{} pays life ", seat(player)), amount.to_string())
        }
        Event::TokenCreated(token) => (
            format!("s{} makes ", token.controller.index()),
            token.name.clone(),
        ),
        Event::CountersChanged(change) => {
            let kind = match &change.counter {
                CounterKind::PlusOnePlusOne => "+1/+1".to_owned(),
                CounterKind::Other(kind) => kind.clone(),
                kind => format!("{kind:?}"),
            };
            (
                "counters: ".to_owned(),
                format!(
                    "{kind} {:+} on {}",
                    change.delta,
                    target(engine, &change.on)
                ),
            )
        }
        Event::PlayerLost { player, reason } => (
            format!("**** {} LOSES ", seat(player)),
            format!("{reason:?}"),
        ),
        Event::ExtraTurnAdded { player, .. } => (
            format!("{} takes an extra turn", seat(player)),
            String::new(),
        ),
        _ => return None,
    })
}

/// An answer worth a word: a choice no event tells.
fn said(engine: &Engine, decision: &Decision, answer: &Answer) -> Option<String> {
    let of = |id: &ObjectId| name(engine, *id);
    let list = |ids: &[ObjectId]| ids.iter().map(of).collect::<Vec<_>>().join(" + ");
    Some(match (&decision.kind, answer) {
        (DecisionKind::ChooseCards(options), Answer::ChooseCards(picked)) => format!(
            "[{}: {}] {{{}}} of {}",
            of(&options.source),
            options.text,
            list(&picked.0),
            options.from.len()
        ),
        (DecisionKind::YesNo(options), Answer::YesNo(yes)) => format!(
            "[{}: {}] {}",
            of(&options.source),
            options.text,
            if yes.0 { "yes" } else { "no" }
        ),
        (DecisionKind::ChooseOption(options), Answer::ChooseOption(at)) => format!(
            "[{}: {}] {:?} of {}",
            of(&options.source),
            options.text,
            options.options.get(at.0),
            options.options.len()
        ),
        (DecisionKind::ChooseName(options), Answer::ChooseName(named)) => {
            format!("[{}] names {}", of(&options.source), named.0)
        }
        (DecisionKind::ChooseNumber(options), Answer::ChooseNumber(number)) => format!(
            "[{}] {number:?} of {}..{:?}",
            of(&options.source),
            options.min,
            options.max
        ),
        (DecisionKind::ChooseMode(options), Answer::ChooseMode(mode)) => format!(
            "[{}] {mode:?} of {}",
            of(&options.source),
            options.modes.len()
        ),
        (DecisionKind::ChooseCosts(options), Answer::ChooseCosts(costs)) => {
            format!("[{}] {costs:?}", of(&options.source))
        }
        (
            DecisionKind::ChooseTargets(options),
            Answer::ChooseTargets(TargetChoice::Targets(picked)),
        ) if picked.is_empty() => {
            format!(
                "[{}] no target of {}",
                of(&options.source),
                options.legal.len()
            )
        }
        (DecisionKind::Scry(_), Answer::Scry(scry)) => format!(
            "scry: top {{{}}} bottom {{{}}}",
            list(&scry.top),
            list(&scry.bottom)
        ),
        _ => return None,
    })
}
