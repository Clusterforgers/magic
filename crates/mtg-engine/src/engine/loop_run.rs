//! The engine's side of loops: noting each answer and priority point, ending a mandatory loop, asking the driver of an
//! optional one, and running the iterations chosen as one batch.

use mtg_core::ids::PlayerId;

use super::Engine;
use crate::decision::{Answer, Decision, DecisionKind, PriorityAction};
use crate::error::{EngineError, IllegalAnswer};
use crate::events::Event;
use crate::loops::{
    Found, How, LOOP_CAP, LOOP_LEAVES, LOOP_PROOF, LOOP_WORK, LoopAnswer, LoopCycle, LoopLife,
    LoopOffer, LoopOptions, LoopStep, LoopSummary, LoopTokens, Taken,
};
use crate::state::{GameResult, Stage};

impl Engine {
    /// How the answer about to be given counts for loops, while the engine watches for them.
    pub(super) fn loop_how(&self, decision: &Decision, answer: &Answer) -> Option<How> {
        (!self.looping && self.state.stage() == Stage::Turns)
            .then(|| How::of(&self.state, decision, answer))
    }

    /// Notes the answer given and the priority point it led to; a loop the point closes is ended, run or offered, and
    /// its events join `events`.
    pub(super) fn watch_loops(
        &mut self,
        taken: Taken,
        events: &mut Vec<Event>,
    ) -> Result<(), EngineError> {
        // What the table does by hand, however often, is no loop of the rules.
        if matches!(taken.answer, Answer::Priority(PriorityAction::Manual(_))) {
            self.watch.clear();
            return Ok(());
        }
        let how = taken.how;
        self.watch.take(taken);
        let Some(decision) = self.decision.as_ref() else {
            return Ok(());
        };
        if matches!(decision.kind, DecisionKind::Priority(_)) {
            self.watch.uncircled();
        } else if self.held.is_none()
            && self.state.stage() == Stage::Turns
            && let Some(cards) = self.watch.circles(&self.state, how, events)
        {
            // The trigger whose target is asked for goes with the game.
            self.pending = None;
            events.extend(self.draw_by_loop(&cards)?);
            return Ok(());
        }
        if !matches!(decision.kind, DecisionKind::Priority(_))
            || self.pending.is_some()
            || self.held.is_some()
            || self.state.stage() != Stage::Turns
        {
            return Ok(());
        }
        let holder = decision.player;
        let Some(found) = self.watch.mark(&self.state, holder, &self.events) else {
            if let Some(cards) = self.closed_maze(holder) {
                events.extend(self.draw_by_loop(&cards)?);
            }
            return Ok(());
        };
        let bounded = found.bounded();
        // Choices between equals end nothing: whoever makes them has no way out of a loop that runs by itself.
        if !bounded
            && !found.wear.up
            && !found.draws()
            && !found.mandatory()
            && self.no_way_out(&found)
        {
            events.extend(self.draw_by_loop(&found.cards)?);
            return Ok(());
        }
        let driven = !found.drivers.is_empty();
        // A cycle that shows cards of a library gives its players something new to act on, so nobody's passes are given
        // for them; the driver of a loop that mills chose it, and may say how often.
        if found.draws() && !(driven && found.mills()) {
            return Ok(());
        }
        if found.mandatory() {
            // No one can do anything else: a loop that never ends is a draw (CR 104.4b), one that ends runs to its end.
            let times = rounds_alone(&found);
            if times > 0 {
                let (ran, more) = self.repeat_loop(&found.cycle(), &found.cards, None, times)?;
                events.extend(more);
                if bounded || ran < times || self.state.result().is_some() {
                    return Ok(());
                }
            }
            events.extend(self.draw_by_loop(&found.cards)?);
            return Ok(());
        }
        // A loop that spends something other than life (mana, cards) ends by itself and needs no shortcut.
        if driven && found.spends() {
            return Ok(());
        }
        let candidates = if driven {
            &found.drivers
        } else {
            &found.responders
        };
        let player = self.first_in_turn_order(candidates);
        let asked = self.watch.offered(found.key);
        let endless = !bounded && (!driven || (found.unrefused && asked >= LOOP_LEAVES));
        let options = LoopOptions {
            cards: found.cards.clone(),
            per_iteration: LoopStep {
                tokens: tokens_of(
                    self.events
                        .since(found.log.0)
                        .get(..found.log.1.saturating_sub(found.log.0))
                        .unwrap_or_default(),
                ),
                life: found.life.clone(),
            },
            mandatory: !driven,
            bounded,
            max: LOOP_CAP.saturating_sub(self.watch.run),
            asked,
            can_draw: endless,
        };
        // The offer is logged, so an engine rebuilt from the log asks it again.
        let offer = LoopOffer {
            player,
            options,
            cycle: found.cycle(),
        };
        let decision = offer.decision();
        let event = Event::LoopOffered(Box::new(offer));
        crate::fold::apply_event(&mut self.state, &event)?;
        self.events.push(event.clone());
        events.push(event);
        self.set_decision(Some(decision));
        Ok(())
    }

    /// The first of `players` in turn order from the active player (CR 732.4: the active player, or the first
    /// involved after them, makes the different choice).
    fn first_in_turn_order(&self, players: &[PlayerId]) -> PlayerId {
        self.state
            .turn_order_from(self.state.active_or_next())
            .into_iter()
            .find(|player| players.contains(player))
            .or_else(|| players.first().copied())
            .unwrap_or_else(|| self.state.active_or_next())
    }

    /// Answers the loop offer the engine waits on.
    pub(super) fn answer_loop(&mut self, answer: Answer) -> Result<Vec<Event>, EngineError> {
        let Some(offer) = self.state.loop_offer().cloned() else {
            return Err(EngineError::NoDecision);
        };
        let Answer::Loop(choice) = answer else {
            return Err(IllegalAnswer::WrongKind {
                expected: "loop",
                got: answer.name(),
            }
            .into());
        };
        let player = self.decision.as_ref().map(|decision| decision.player);
        match choice {
            LoopAnswer::Repeat(times) if times == 0 || times > offer.options.max => {
                Err(IllegalAnswer::NotOffered("number of iterations").into())
            }
            LoopAnswer::Draw if !offer.options.can_draw => {
                Err(IllegalAnswer::NotOffered("draw").into())
            }
            LoopAnswer::Repeat(times) => {
                self.advance()?;
                let (_, events) =
                    self.repeat_loop(&offer.cycle, &offer.options.cards, player, times)?;
                Ok(events)
            }
            LoopAnswer::Draw => self.draw_by_loop(&offer.options.cards),
            LoopAnswer::Stop => {
                let mark = self.events.len();
                self.watch.clear();
                self.commit(vec![Event::LoopStopped {
                    player: offer.player,
                }])?;
                self.advance()?;
                Ok(self.events.since(mark).to_vec())
            }
        }
    }

    /// Ends the game in a draw when the losses just replaced go on without end; whether it did.
    pub(super) fn clteam_lost_again(&mut self, losing: &[PlayerId]) -> Result<bool, EngineError> {
        let stays = |player: &PlayerId| {
            let seat = self.state.player(*player);
            seat.is_some_and(crate::player::Player::is_in_game)
        };
        if losing.is_empty()
            || self.held.is_some()
            || !losing.iter().any(stays)
            || !self.watch.clteam_spared()
        {
            return Ok(false);
        }
        self.pending = None;
        self.draw_by_loop(&[])?;
        Ok(true)
    }

    /// Ends the game in a draw for every player still in it (CR 104.4b, 732.4).
    fn draw_by_loop(&mut self, cards: &[String]) -> Result<Vec<Event>, EngineError> {
        let mark = self.events.len();
        self.watch.clear();
        self.commit(vec![
            Event::LoopDrawn {
                cards: cards.to_vec(),
            },
            Event::GameEnded {
                result: GameResult::Draw,
            },
        ])?;
        self.advance()?;
        Ok(self.events.since(mark).to_vec())
    }

    /// Repeats `cycle`, a cycle of the loop of `cards`, up to `times` times from the priority point it starts at, giving
    /// each recorded answer with the ids of the iteration; it stops early when the game ends, a question differs or an
    /// answer is no longer legal (CR 732.5). Logs `LoopRepeated` after the events it made; returns the iterations run
    /// and the events.
    fn repeat_loop(
        &mut self,
        cycle: &LoopCycle,
        cards: &[String],
        player: Option<PlayerId>,
        times: u32,
    ) -> Result<(u32, Vec<Event>), EngineError> {
        let mark = self.events.len();
        let lives: Vec<(PlayerId, i64)> = self.lives();
        self.looping = true;
        let mut done = 0;
        let mut work = 0usize;
        'run: while done < times && self.state.result().is_none() {
            let starts = self.decision.as_ref().is_some_and(|decision| {
                matches!(decision.kind, DecisionKind::Priority(_))
                    && self.pending.is_none()
                    && crate::loops::shape_at(&self.state, decision.player) == cycle.start
            });
            if !starts {
                break;
            }
            work += self
                .state
                .zone(crate::zones::Zone::Battlefield)
                .len()
                .max(1)
                + self.state.stack().len();
            if work > LOOP_WORK && done > 0 {
                break;
            }
            let base = self.state.next_object;
            for given in &cycle.answers {
                let fits = self.decision.as_ref().is_some_and(|d| {
                    d.player == given.player
                        && d.kind.name() == given.kind
                        && given.at.is_none_or(|at| {
                            crate::loops::shape_at(&self.state, given.player) == at
                        })
                });
                let attack = self.decision.as_ref().and_then(|decision| {
                    crate::loops::attack::again(&self.state, decision, &given.answer)
                });
                let answer =
                    attack.or_else(|| crate::loops::absolute(&self.state, &given.answer, base));
                let Some(answer) = answer.filter(|_| fits) else {
                    break 'run;
                };
                // A pass needs no options; any other answer is judged against them all.
                if answer != Answer::Priority(PriorityAction::Pass) {
                    self.full_priority();
                }
                if crate::priority::as_shortcut(|| self.apply(answer)).is_err() {
                    break 'run;
                }
                if self.state.result().is_some() {
                    done += 1;
                    break 'run;
                }
            }
            done += 1;
        }
        self.looping = false;
        self.full_priority();
        self.watch.run = self.watch.run.saturating_add(done);
        self.watch.clear();
        let made = self.events.len() - mark;
        let after = self.lives();
        let life = lives
            .iter()
            .zip(&after)
            .filter(|(before, now)| before.1 != now.1)
            .map(|(before, now)| LoopLife {
                player: before.0,
                change: now.1 - before.1,
            })
            .collect();
        let summary = LoopSummary {
            player,
            cards: cards.to_vec(),
            iterations: done,
            total: LoopStep {
                tokens: tokens_of(self.events.since(mark)),
                life,
            },
            events: u32::try_from(made).unwrap_or(u32::MAX),
        };
        let event = Event::LoopRepeated(Box::new(summary));
        crate::fold::apply_event(&mut self.state, &event)?;
        self.events.push(event);
        Ok((done, self.events.since(mark).to_vec()))
    }

    /// Works out every option of the priority decision the engine waits on, which a shortcut made with a pass alone.
    pub(super) fn full_priority(&mut self) {
        if let Some(Decision {
            player,
            kind: DecisionKind::Priority(_),
        }) = self.decision
        {
            let options = crate::priority::priority_options(&self.state, player);
            self.set_decision(Some(Decision {
                player,
                kind: DecisionKind::Priority(Box::new(options)),
            }));
        }
    }

    fn lives(&self) -> Vec<(PlayerId, i64)> {
        self.state
            .players()
            .iter()
            .map(|player| (player.id, i64::from(player.life)))
            .collect()
    }
}

/// How many rounds a loop no one can stop runs before it is judged again. Counters and damage that pile up on a permanent
/// may end it, so it first runs on for a while; once the life or the poison has done all it can, a player it did not end
/// the game for stays.
fn rounds_alone(found: &Found) -> u32 {
    match (found.bounded(), found.wear.up) {
        (true, _) if !found.spends() => found.ends_in.unwrap_or(LOOP_CAP).min(LOOP_CAP),
        (true, _) => LOOP_CAP,
        (false, true) => LOOP_PROOF,
        (false, false) => 0,
    }
}

/// The tokens `events` create, by controller and name.
fn tokens_of(events: &[Event]) -> Vec<LoopTokens> {
    let mut tokens: Vec<LoopTokens> = Vec::new();
    for event in events {
        if let Event::TokenCreated(token) = event {
            match tokens
                .iter_mut()
                .find(|seen| seen.controller == token.controller && seen.name == token.name)
            {
                Some(seen) => seen.count += 1,
                None => tokens.push(LoopTokens {
                    controller: token.controller,
                    name: token.name.clone(),
                    count: 1,
                }),
            }
        }
    }
    tokens
}
