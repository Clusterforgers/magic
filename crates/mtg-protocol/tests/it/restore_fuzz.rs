//! Goal: a server may stop at any moment: at random decisions of four-seat games in which each corpus card is played, the game rebuilt from its setup and log alone holds the same state, shows every seat and a spectator the same view, waits for the same seat with the same decision and the same reading of it, and goes on from there; only an announcement or a land play under way is taken back, to the priority it began with.
#![allow(clippy::unwrap_used, clippy::expect_used)]

use std::sync::Arc;

use mtg_core::ids::PlayerId;
use mtg_engine::decision::DecisionKind;
use mtg_engine::rng::GameRng;
use mtg_engine::{Decision, Engine, Event};
use mtg_protocol::{AskingView, StateView};
use mtg_testkit::bot::apply_answer;
use mtg_testkit::corpus::{self, corpus};
use mtg_testkit::smoke::smoke_setup;
use mtg_testkit::{Driver, RandomBot};

const SEATS: usize = 4;

/// Cards of a run; `MTG_RESTORE_CARDS` overrides it.
fn cards() -> usize {
    std::env::var("MTG_RESTORE_CARDS")
        .ok()
        .and_then(|text| text.parse().ok())
        .unwrap_or(90)
}

/// Where the two games differ, by name; nothing for the same game.
fn differs(live: &Engine, back: &Engine) -> Option<String> {
    if live.state().state_hash() != back.state().state_hash() {
        return Some("the state".into());
    }
    for viewer in (0..=SEATS).map(PlayerId::from_index) {
        if StateView::for_player(live.state(), viewer)
            != StateView::for_player(back.state(), viewer)
        {
            return Some(format!("the view of {viewer:?}"));
        }
    }
    let (Some(now), Some(then)) = (live.decision(), back.decision()) else {
        return (live.decision() != back.decision()).then(|| "whether anybody is asked".into());
    };
    // An announcement is no part of the log until it is complete: its first question is asked again.
    if live.announcement().is_some() {
        return (!matches!(then.kind, DecisionKind::Priority(_)) || then.player != now.player)
            .then(|| format!("an announcement comes back as {:?}", then.kind));
    }
    if taken_up_again(now, then) {
        return None;
    }
    if kept(now) != kept(then) {
        return Some(format!("the decision: {now:?} came back as {then:?}"));
    }
    let asked = |engine: &Engine| AskingView::in_game(engine, now.player, then);
    (asked(live) != asked(back)).then(|| "the reading of the decision".into())
}

/// Whether `now` asks how a land enters that `then` offers the same player to play: the play is logged once it is answered.
fn taken_up_again(now: &Decision, then: &Decision) -> bool {
    let land = match &now.kind {
        DecisionKind::ChooseOption(asked) => asked.source,
        DecisionKind::ChooseCards(asked) => asked.source,
        DecisionKind::YesNo(asked) => asked.source,
        // Two ways a land enters are put in an order first.
        DecisionKind::ChooseReplacement(asked) => match asked.candidates.first() {
            Some(first) => first.source,
            None => return false,
        },
        _ => return false,
    };
    matches!(&then.kind, DecisionKind::Priority(offered)
        if now.player == then.player && offered.playable_lands.contains(&land))
}

/// The decision without the mana abilities it offers to undo, which a restart forgets.
fn kept(decision: &Decision) -> Decision {
    let mut decision = decision.clone();
    if let DecisionKind::Priority(options) = &mut decision.kind {
        options.undo_mana.clear();
    }
    decision
}

/// The restores compared, or the first difference.
fn play(name: &str, seed: u64, answers: usize) -> Result<usize, String> {
    let card = corpus::card(name).map_err(|error| error.to_string())?;
    let setup = smoke_setup(&card, SEATS, seed);
    let mut engine = Engine::new(setup.clone()).map_err(|error| error.to_string())?;
    let mut bots: Vec<_> = (0..4u64)
        .map(|seat| RandomBot::new(seed, seat).favouring(card.name.clone()))
        .collect();
    let mut dice = GameRng::substream(seed, 7);
    let mut restored = 0;
    for step in 0..answers {
        let Some(decision) = engine.decision().cloned() else {
            break;
        };
        if dice.below(6) == 0 {
            let log: Vec<Event> = engine.events().to_vec();
            let back = Engine::resume(setup.clone(), log)
                .map_err(|error| format!("{name}, step {step}: {error}"))?;
            if let Some(what) = differs(&engine, &back) {
                return Err(format!("{name}, step {step}: {what}"));
            }
            restored += 1;
            let same = back.decision().map(kept) == Some(kept(&decision));
            if engine.announcement().is_none() && same {
                engine = back;
            }
        }
        let answer = bots[decision.player.index()].choose_in(&decision, engine.state());
        if apply_answer(&mut engine, &decision, answer).is_err() {
            apply_answer(&mut engine, &decision, Driver::passive_answer(&decision))
                .map_err(|error| format!("{name}, step {step}: {error}"))?;
        }
    }
    Ok(restored)
}

#[test]
fn a_game_stopped_at_any_decision_comes_back_as_it_was() {
    let names: Arc<Vec<String>> = Arc::new(corpus().unwrap().names().map(str::to_owned).collect());
    let every = (names.len() / cards()).max(1);
    let workers = std::thread::available_parallelism().map_or(2, usize::from);
    let results: Vec<Result<usize, String>> = std::thread::scope(|scope| {
        let running: Vec<_> = (0..workers)
            .map(|worker| {
                let names = Arc::clone(&names);
                scope.spawn(move || {
                    let mine = names.iter().step_by(every).skip(worker).step_by(workers);
                    mine.map(|name| play(name, 23, 220)).collect::<Vec<_>>()
                })
            })
            .collect();
        running
            .into_iter()
            .flat_map(|worker| worker.join().unwrap())
            .collect()
    });
    let wrong: Vec<_> = results.iter().filter_map(|r| r.as_ref().err()).collect();
    assert!(wrong.is_empty(), "{} games: {wrong:#?}", wrong.len());
    let restored: usize = results.iter().filter_map(|r| r.as_ref().ok()).sum();
    assert!(
        restored > results.len() * 10,
        "{restored} restores compared"
    );
}
