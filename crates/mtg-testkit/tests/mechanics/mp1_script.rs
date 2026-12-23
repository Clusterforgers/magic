//! Plays a table written as lines of text with cards of the corpus, so a table reads as the game it is.
//!
//! Setup, before `do`: `players N`, `commander`, `at TURN SEAT STEP` and `bf|hand|lib|gy|cmd SEAT card; card*3`; a
//! library that is not named holds Forests. Plays: `cast|act NAME`, `turnup NAME`, `res` (the top of the stack resolves),
//! `settle` (the stack empties), `until STEP [TURN]`, `to SEAT` (that seat gets priority), `concede SEAT`. Answers, taken by
//! the next question they fit: `y`, `n`, `num N`, `opt TEXT`, `modes I J`, `costs I J`, `cards NAME; NAME`, `tgt NAME; P1`,
//! `attack NAME>SEAT; ...`; a question without one is answered with the least. Facts: `life SEAT N`, `on SEAT NAME [P/T]`,
//! `off NAME`, `count SEAT NAME N`, `in hand|gy|exile|cmd|lib SEAT NAME`, `stack N`, `can|cannot cast NAME`.

use std::sync::Arc;

use mtg_cards::CardDefinition;
use mtg_core::ids::{ObjectId, PlayerId};
use mtg_engine::characteristics::characteristics;
use mtg_engine::choose::{
    CardsChoice, CostsChoice, ModeChoice, NumberChoice, OptionChoice, Target, TargetChoice,
    YesNoChoice,
};
use mtg_engine::combat::AttackTarget;
use mtg_engine::decision::{Answer, Decision, DecisionKind, PayChoice, PriorityAction};
use mtg_engine::turn::Step;
use mtg_engine::zones::Zone;
use mtg_testkit::cards::forest;
use mtg_testkit::corpus::card;
use mtg_testkit::{Driver, Scenario, ready};

/// The first word of a line and the rest.
fn split(line: &str) -> (&str, &str) {
    line.split_once(' ').unwrap_or((line, ""))
}

fn step(name: &str) -> Step {
    serde_json::from_value(serde_json::Value::String(name.to_owned())).unwrap()
}

fn seat(text: &str) -> PlayerId {
    PlayerId::from_index(text.trim().parse().unwrap())
}

fn indices(text: &str) -> Vec<usize> {
    text.split_whitespace()
        .map(|index| index.parse().unwrap())
        .collect()
}

/// The cards of a setup line: `Shock; Forest*4`.
fn cards(text: &str) -> Vec<Arc<CardDefinition>> {
    text.split(';')
        .map(str::trim)
        .flat_map(|entry| {
            let (name, count) = entry.rsplit_once('*').unwrap_or((entry, "1"));
            let found = card(name.trim()).unwrap_or_else(|error| panic!("{name}: {error}"));
            std::iter::repeat_n(found, count.trim().parse().unwrap())
        })
        .collect()
}

/// A table being played, with the lines still to come.
struct Play<'a> {
    driver: Driver,
    lines: Vec<&'a str>,
    at: usize,
}

impl Play<'_> {
    fn name(&self, id: ObjectId) -> String {
        self.driver
            .state()
            .object(id)
            .map(|object| object.card().name.clone())
            .unwrap_or_default()
    }

    fn picked(&self, from: &[ObjectId], names: &str) -> Vec<ObjectId> {
        let mut picked: Vec<ObjectId> = Vec::new();
        for name in names.split(';').map(str::trim) {
            let found = from
                .iter()
                .find(|id| !picked.contains(id) && self.name(**id) == name);
            picked.push(*found.unwrap_or_else(|| {
                let open: Vec<String> = from.iter().map(|id| self.name(*id)).collect();
                panic!("{name} is not among {open:?}")
            }));
        }
        picked
    }

    fn targets(&self, legal: &[Target], names: &str) -> Vec<Target> {
        let mut picked: Vec<Target> = Vec::new();
        for name in names.split(';').map(str::trim) {
            let found = legal.iter().find(|target| {
                !picked.contains(target)
                    && match target {
                        Target::Player(player) => name == format!("P{}", player.index()),
                        Target::Object(object) => self.name(object.id) == name,
                    }
            });
            picked.push(*found.unwrap_or_else(|| panic!("{name} is no legal target")));
        }
        picked
    }

    /// What the next line answers `decision` with, if it is an answer to it.
    fn scripted(&self, decision: &Decision) -> Option<Answer> {
        let (word, rest) = split(self.lines.get(self.at)?);
        Some(match (&decision.kind, word) {
            (DecisionKind::YesNo(_), "y") => Answer::YesNo(YesNoChoice(true)),
            (DecisionKind::YesNo(_), "n") => Answer::YesNo(YesNoChoice(false)),
            (DecisionKind::ChooseNumber(_), "num") => {
                Answer::ChooseNumber(NumberChoice::Number(rest.parse().unwrap()))
            }
            (DecisionKind::ChooseOption(options), "opt") => {
                let at = options.options.iter().position(|option| {
                    serde_json::to_string(option)
                        .unwrap()
                        .contains(rest.trim())
                });
                Answer::ChooseOption(OptionChoice(
                    at.unwrap_or_else(|| panic!("no option {rest} in {options:?}")),
                ))
            }
            (DecisionKind::ChooseMode(_), "modes") => {
                Answer::ChooseMode(ModeChoice::Modes(indices(rest)))
            }
            (DecisionKind::ChooseCosts(_), "costs") => {
                Answer::ChooseCosts(CostsChoice::Costs(indices(rest)))
            }
            (DecisionKind::ChooseCards(options), "cards") => {
                Answer::ChooseCards(CardsChoice(self.picked(&options.from, rest)))
            }
            (DecisionKind::ChooseTargets(options), "tgt") => {
                Answer::ChooseTargets(TargetChoice::Targets(self.targets(&options.legal, rest)))
            }
            (DecisionKind::DeclareAttackers(options), "attack") => {
                let mut open: Vec<ObjectId> =
                    options.attackers.iter().map(|one| one.object).collect();
                let attacks = rest.split(';').map(|attack| {
                    let (name, player) = attack.split_once('>').unwrap();
                    let id = self.picked(&open, name)[0];
                    open.retain(|other| *other != id);
                    (id, AttackTarget::Player(seat(player)))
                });
                Answer::DeclareAttackers(attacks.collect())
            }
            _ => return None,
        })
    }

    /// Answers a question that is no priority: as the next line says, else with the least it takes.
    fn answer(&mut self, decision: &Decision) {
        let answer = if let Some(answer) = self.scripted(decision) {
            self.at += 1;
            answer
        } else {
            match &decision.kind {
                DecisionKind::PayMana(_) => Answer::PayMana(PayChoice::Auto),
                DecisionKind::ChooseTargets(options) => {
                    Answer::ChooseTargets(TargetChoice::Targets(
                        options
                            .legal
                            .iter()
                            .copied()
                            .take(options.min as usize)
                            .collect(),
                    ))
                }
                DecisionKind::ChooseNumber(options) => {
                    Answer::ChooseNumber(NumberChoice::Number(options.min))
                }
                DecisionKind::ChooseCosts(_) => Answer::ChooseCosts(CostsChoice::Costs(Vec::new())),
                _ => Driver::passive_answer(decision),
            }
        };
        self.driver
            .answer(answer)
            .unwrap_or_else(|error| panic!("line {}: {error}", self.at));
    }

    /// Passes priority and answers questions until `done` holds at a priority.
    fn play_on(&mut self, done: impl Fn(&Driver) -> bool) {
        for _ in 0..2000 {
            let Ok(decision) = self.driver.decision().cloned() else {
                return;
            };
            if !matches!(decision.kind, DecisionKind::Priority(_)) {
                self.answer(&decision);
            } else if done(&self.driver) {
                return;
            } else {
                self.driver.pass().unwrap();
            }
        }
        panic!("line {} never comes to its end", self.at);
    }

    fn announce(&mut self) {
        self.play_on(|_| true);
    }

    fn zone(&self, name: &str, player: PlayerId) -> Vec<ObjectId> {
        let state = self.driver.state();
        let zone = match name {
            "hand" => Zone::Hand(player),
            "gy" => Zone::Graveyard(player),
            "cmd" => Zone::Command(player),
            "lib" => Zone::Library(player),
            "exile" => Zone::Exile,
            other => panic!("no zone {other}"),
        };
        let owned = |id: &&ObjectId| {
            state
                .object(**id)
                .is_some_and(|object| object.owner() == player)
        };
        state.zone(zone).iter().filter(owned).copied().collect()
    }

    /// The permanents named `name`, those `player` controls when one is given.
    fn permanents(&self, name: &str, player: Option<PlayerId>) -> Vec<ObjectId> {
        let state = self.driver.state();
        let named = |id: &ObjectId| {
            self.name(*id) == name
                && player.is_none_or(|player| {
                    state
                        .object(*id)
                        .is_some_and(|object| object.controller() == player)
                })
        };
        state
            .zone(Zone::Battlefield)
            .iter()
            .copied()
            .filter(named)
            .collect()
    }

    fn castable(&self, name: &str) -> bool {
        match &self.driver.decision().unwrap().kind {
            DecisionKind::Priority(options) => {
                options.castable.iter().any(|id| self.name(*id) == name)
            }
            _ => false,
        }
    }

    /// One line of play, or a fact that must hold.
    fn line(&mut self, line: &str) {
        let (word, rest) = split(line);
        let (first, more) = split(rest);
        match word {
            "cast" => {
                self.driver
                    .begin_cast(rest)
                    .unwrap_or_else(|error| panic!("{line}: {error}"));
                self.announce();
            }
            "act" => {
                self.driver
                    .begin_activation(rest)
                    .unwrap_or_else(|error| panic!("{line}: {error}"));
                self.announce();
            }
            "turnup" => {
                let id = self
                    .driver
                    .state()
                    .zone(Zone::Battlefield)
                    .iter()
                    .copied()
                    .find(|id| {
                        self.driver
                            .state()
                            .object(*id)
                            .is_some_and(|object| object.whole_card().name == rest)
                    })
                    .unwrap_or_else(|| panic!("{rest} is not on the battlefield"));
                self.driver
                    .answer(Answer::Priority(PriorityAction::TurnFaceUp(id)))
                    .unwrap_or_else(|error| panic!("{line}: {error}"));
                self.announce();
            }
            "res" => {
                let size = self.driver.state().stack().len();
                self.play_on(|driver| driver.state().stack().len() != size);
            }
            "settle" => self.play_on(|driver| driver.state().stack().is_empty()),
            "until" => {
                let (wanted, turn) = (step(first), more.parse::<u32>().ok());
                self.play_on(|driver| {
                    let now = driver.state().turn();
                    now.step() == wanted && turn.is_none_or(|turn| turn == now.number())
                });
            }
            "to" => {
                let player = seat(rest);
                self.play_on(|driver| {
                    driver
                        .decision()
                        .is_ok_and(|decision| decision.player == player)
                });
            }
            "concede" => {
                self.driver.concede(seat(rest)).unwrap();
            }
            _ => self.fact(line),
        }
    }

    fn fact(&self, line: &str) {
        let (word, rest) = split(line);
        let (first, more) = split(rest);
        match word {
            "life" => {
                let life = self.driver.state().player(seat(first)).unwrap().life();
                assert_eq!(life.to_string(), more, "{line}");
            }
            "stack" => {
                let size = self.driver.state().stack().len();
                assert_eq!(size.to_string(), rest, "{line}");
            }
            "on" => {
                let (name, size) = match more.rsplit_once(' ') {
                    Some((name, size)) if size.contains('/') => (name, Some(size)),
                    _ => (more, None),
                };
                let sizes: Vec<String> = self
                    .permanents(name, Some(seat(first)))
                    .into_iter()
                    .filter_map(|id| characteristics(self.driver.state(), id))
                    .map(|now| {
                        format!("{}/{}", now.power.unwrap_or(0), now.toughness.unwrap_or(0))
                    })
                    .collect();
                assert!(!sizes.is_empty(), "{line}: not there");
                if let Some(size) = size {
                    assert!(sizes.iter().any(|one| one == size), "{line}: {sizes:?}");
                }
            }
            "off" => assert_eq!(self.permanents(rest, None), [], "{line}"),
            "count" => {
                let (name, count) = more.rsplit_once(' ').unwrap();
                let there = self.permanents(name, Some(seat(first))).len();
                assert_eq!(there.to_string(), count, "{line}");
            }
            "in" => {
                let (player, name) = split(more);
                let held: Vec<String> = self
                    .zone(first, seat(player))
                    .into_iter()
                    .map(|id| self.name(id))
                    .collect();
                assert!(held.iter().any(|one| one == name), "{line}: {held:?}");
            }
            "can" => assert!(self.castable(more), "{line}"),
            "cannot" => assert!(!self.castable(more), "{line}"),
            _ => panic!("line {}: {line} is not taken", self.at),
        }
    }
}

/// Plays the lines of `script` in order; every answer must be taken and every fact must hold.
pub(crate) fn play(script: &str) {
    let lines: Vec<&str> = script
        .lines()
        .map(str::trim)
        .filter(|line| !line.is_empty())
        .collect();
    let start = lines.iter().position(|line| *line == "do").unwrap();
    let players = lines[..start]
        .iter()
        .find_map(|line| line.strip_prefix("players "))
        .map_or(2, |count| count.parse().unwrap());
    let mut scenario = Scenario::new(players).at(3, 0, Step::Main1);
    for player in 0..players {
        scenario = scenario.library(player, std::iter::repeat_with(forest).take(30));
    }
    for line in &lines[..start] {
        let (word, rest) = split(line);
        let (first, more) = split(rest);
        let held = || (seat(first).index(), cards(more));
        scenario = match word {
            "players" => scenario,
            "commander" => scenario.format(Arc::new(mtg_engine::format::Commander)),
            "at" => {
                let (active, name) = split(more);
                scenario.at(first.parse().unwrap(), seat(active).index(), step(name))
            }
            "bf" => scenario.battlefield(held().0, held().1.into_iter().map(ready)),
            "hand" => scenario.hand(held().0, held().1),
            "lib" => scenario.library(held().0, held().1),
            "gy" => scenario.graveyard(held().0, held().1),
            "cmd" => scenario.commanders(held().0, held().1),
            other => panic!("no setup {other}"),
        };
    }
    let mut table = Play {
        driver: Driver::from_scenario(scenario).unwrap(),
        lines,
        at: start + 1,
    };
    while let Some(line) = table.lines.get(table.at).copied() {
        table.at += 1;
        table.line(line);
    }
}
