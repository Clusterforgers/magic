//! A decision in words a person can judge: the table as the seat sees it, what it was asked, and an answer by card names.

use std::fmt::Write as _;

use mtg_cards::value::CounterKind;
use mtg_core::ids::ObjectId;
use mtg_engine::combat::AttackTarget;
use mtg_engine::decision::{Answer, DecisionKind};
use mtg_engine::zones::Zone;
use mtg_engine::{Decision, Engine};

use super::wide::{attack_of, renamed};
use crate::brain::seen::{Body, Seen};

/// `id` by its card's name and number.
fn named(engine: &Engine, id: ObjectId) -> String {
    let object = engine.state().object(id);
    let name = object.map_or("?", |object| object.card().name.as_str());
    format!("{name}#{}", id.0)
}

/// `answer` by the names of its cards.
pub fn words(engine: &Engine, answer: &Answer) -> String {
    let name = |id: ObjectId| named(engine, id);
    let listed = |pairs: Vec<String>, none: &str| {
        if pairs.is_empty() {
            none.to_owned()
        } else {
            pairs.join(", ")
        }
    };
    match answer {
        Answer::DeclareAttackers(_) | Answer::DeclareExerting { .. } => {
            let sent = attack_of(answer).iter().map(|(id, target)| match target {
                AttackTarget::Player(player) => format!("{} at s{}", name(*id), player.index()),
                AttackTarget::Planeswalker(at) => format!("{} at {}", name(*id), name(*at)),
            });
            let mut said = format!("attack [{}]", listed(sent.collect(), "nobody"));
            if let Answer::DeclareExerting {
                exert, r114_enlist, ..
            } = answer
            {
                let exerted = exert.iter().map(|id| format!(" exerting {}", name(*id)));
                let enlisted = r114_enlist
                    .iter()
                    .map(|(_, id)| format!(" enlisting {}", name(*id)));
                said.extend(exerted.chain(enlisted));
            }
            said
        }
        Answer::DeclareBlockers(blocks) => {
            let pairs = blocks
                .iter()
                .map(|(id, attacker)| format!("{} on {}", name(*id), name(*attacker)));
            format!("block [{}]", listed(pairs.collect(), "nobody"))
        }
        other => {
            let said = renamed(&format!("{other:?}"), name);
            // Printed abilities are the rule; the rest of the wrapping says nothing.
            said.replace("Priority(", "(")
                .replace(", source: Printed", "")
                .replace("AbilityRef ", "")
                .replace("ObjectRef ", "")
        }
    }
}

/// A permanent in a word: its name, its size, what it carries.
fn permanent(engine: &Engine, body: &Body) -> String {
    let mut word = named(engine, body.id);
    if body.is_creature() {
        let _ = write!(word, " {}/{}", body.power(), body.toughness());
    }
    let object = engine.state().object(body.id);
    if let Some(held) = object.and_then(|object| object.permanent()) {
        for (kind, count) in held.counters() {
            let _ = match kind {
                CounterKind::Loyalty => write!(word, " loyalty {count}"),
                kind => write!(word, " {count} {kind:?}"),
            };
        }
        if let Some(host) = held.attached_to() {
            let _ = write!(word, " on #{}", host.id.0);
        }
    }
    if mtg_engine::keywords::summoning_sick(engine.state(), body.id) && body.is_creature() {
        word.push_str(" new");
    }
    if body.tapped {
        word.push_str(" T");
    }
    word
}

/// The table as the seat asked sees it: every player's life, hand, lands and permanents, its own hand, the stack and the
/// attack under way, and the question.
pub fn table(engine: &Engine, decision: &Decision) -> String {
    let state = engine.state();
    let seen = Seen::new(state, decision.player);
    let turn = state.turn();
    let mut out = format!(
        "turn {} of s{}, {:?}; s{} is asked for {}",
        turn.number(),
        turn.active().index(),
        turn.step(),
        decision.player.index(),
        decision.kind.name()
    );
    let bodies = seen.bodies();
    for player in state.players() {
        let id = player.id();
        if !state.is_alive(id) {
            continue;
        }
        let own = |body: &&Body| body.controller == id;
        let lands: Vec<&Body> = bodies.iter().filter(own).filter(|b| b.is_land()).collect();
        let open = lands.iter().filter(|body| !body.tapped).count();
        let others: Vec<String> = bodies
            .iter()
            .filter(own)
            .filter(|body| !body.is_land())
            .map(|body| permanent(engine, body))
            .collect();
        let _ = write!(
            out,
            "\n  s{} life {} hand {} library {} lands {} ({open} untapped): {}",
            id.index(),
            player.life(),
            seen.hand_size(id),
            seen.library_size(id),
            lands.len(),
            others.join(", ")
        );
    }
    let list = |ids: &[ObjectId]| {
        let names: Vec<String> = ids.iter().map(|id| named(engine, *id)).collect();
        names.join(", ")
    };
    let _ = write!(out, "\n  hand: {}", list(seen.own_hand()));
    let command = state.zone(Zone::Command(decision.player));
    if !command.is_empty() {
        let _ = write!(out, "\n  command zone: {}", list(command));
    }
    if !seen.stack().is_empty() {
        let _ = write!(out, "\n  stack, top last: {}", list(seen.stack()));
    }
    let fighting: Vec<String> = state
        .combat()
        .attackers()
        .iter()
        .map(|attacker| format!("{attacker:?}"))
        .map(|text| renamed(&text, |id| named(engine, id)))
        .collect();
    if !fighting.is_empty() {
        let _ = write!(out, "\n  attackers: {}", fighting.join("; "));
    }
    let asked = match &decision.kind {
        DecisionKind::ChooseCards(options) => options.text.clone(),
        DecisionKind::YesNo(options) => options.text.clone(),
        DecisionKind::ChooseOption(options) => format!("{} {:?}", options.text, options.options),
        DecisionKind::ChooseNumber(options) => options.text.clone(),
        DecisionKind::ChooseMode(options) => format!("{:?}", options.modes),
        DecisionKind::ChooseCosts(options) => format!("{:?}", options.optional),
        DecisionKind::ChooseTargets(options) => {
            format!("for {}: {}", named(engine, options.source), options.wording)
        }
        _ => String::new(),
    };
    if !asked.is_empty() {
        let _ = write!(out, "\n  asked: {asked}");
    }
    out
}
