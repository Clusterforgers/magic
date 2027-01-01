//! What stood open to the bots that lost: `cargo run --release -p mtg-testkit --example lost_games --
//! <duel|pod|giant> <config> <games> <first seed> <threads>` plays the tables of `bot_sense` and notes for every seat the
//! turns in which a thing the bots may not see lay before it: burn in hand that kills together, mana kept for a
//! counterspell nobody gives work, a trick beside a creature kept home, a creature that dies with a use for it, exert and
//! enlist, commander damage, blockers that cannot block, cards to cast from a graveyard, effects to pay off, a colour
//! tapped for the spell before. It prints each kind by turns and by the games the losers and the winners met it in, all
//! of it and in the last two rounds. `LOG=<dir>` writes each game as a player would retell it, with what was noted.
#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::print_stdout,
    clippy::pedantic
)]

use std::collections::{BTreeMap, BTreeSet};
use std::sync::Mutex;
use std::sync::atomic::{AtomicU64, Ordering};

use mtg_cards::ability::Ability;
use mtg_cards::cost::CostItem;
use mtg_cards::keyword::Keyword;
use mtg_core::ids::{ObjectId, PlayerId};
use mtg_engine::combat::pair_may_block;
use mtg_engine::decision::{Answer, DecisionKind, PriorityAction};
use mtg_engine::events::Event;
use mtg_engine::turn::Step;
use mtg_engine::zones::Zone;
use mtg_engine::{Decision, Engine, GameResult};
use mtg_testkit::brain::eval::pressure;
use mtg_testkit::brain::knobs::{Knobs, with_knobs};
use mtg_testkit::brain::seen::Body;
use mtg_testkit::brain::windows::{Seated, Windows};
use mtg_testkit::brain::{Level, SeatBrain, Seen, brain, rules, threat, volley};
use mtg_testkit::sense::decks::{Mode, table};
use mtg_testkit::sense::log::Log;
use mtg_testkit::sense::watch_game;

#[allow(dead_code)]
mod config;

/// A thing that lay open: the seat, the turn, its kind and what it was.
type Note = (usize, u32, &'static str, String);

/// What is noted in one game.
#[derive(Default)]
struct Reader {
    notes: Vec<Note>,
    had: BTreeSet<(usize, u32, &'static str)>,
    /// The spells a seat could cast before it paid for one, with the turn.
    before: BTreeMap<usize, (u32, Vec<ObjectId>)>,
}

impl Reader {
    /// Notes `what` once a turn of a seat.
    fn note(&mut self, seen: &Seen<'_>, kind: &'static str, what: String) {
        let (seat, turn) = (seen.seat().index(), seen.turn().number());
        if self.had.insert((seat, turn, kind)) {
            self.notes.push((seat, turn, kind, what));
        }
    }

    /// Reads one decision with its answer.
    fn read(&mut self, engine: &Engine, decision: &Decision, answer: &Answer) {
        let seen = Seen::new(engine.state(), decision.player);
        let name = |id: ObjectId| seen.card(id).map_or_default(|card| card.name.clone());
        let bodies = seen.bodies();
        let own = |body: &&Body| body.controller == seen.seat();
        match (&decision.kind, answer) {
            (DecisionKind::Priority(options), Answer::Priority(play)) => {
                let passes = *play == PriorityAction::Pass;
                let mine = seen.is_active(seen.seat());
                let step = seen.turn().step();
                if passes && mine && step == Step::Main2 && seen.stack().is_empty() {
                    if let Some((player, bolts)) = volley::kill(&seen, &options.castable) {
                        let cards: Vec<String> = bolts.iter().map(|bolt| name(bolt.id)).collect();
                        self.note(&seen, "burn kills", format!("{player:?} {cards:?}"));
                    }
                    self.counters(&seen, &bodies, &options.castable, &name);
                    for id in seen.state().zone(Zone::Graveyard(seen.seat())) {
                        if options.castable.contains(id) {
                            self.note(&seen, "graveyard card castable", name(*id));
                        }
                    }
                }
                if passes && !(options.endable.is_empty() && options.ignorable.is_empty()) {
                    self.note(&seen, "effect to end", String::new());
                }
                if passes && step == Step::DeclareBlockers {
                    self.doomed(engine, &seen, &bodies, &options.abilities, &name);
                }
                self.colours(&seen, &bodies, options, play, &name);
            }
            (DecisionKind::DeclareAttackers(options), _) => {
                let (sent, exerted) = match answer {
                    Answer::DeclareAttackers(sent) => (sent.clone(), Vec::new()),
                    Answer::DeclareExerting {
                        attackers, exert, ..
                    } => (attackers.clone(), exert.clone()),
                    _ => return,
                };
                let attacks = |id: ObjectId| sent.iter().any(|(sent, _)| *sent == id);
                for option in &options.attackers {
                    if option.exert && !exerted.contains(&option.object) {
                        let how = if attacks(option.object) {
                            "attacks"
                        } else {
                            "home"
                        };
                        self.note(&seen, "exert", format!("{} {how}", name(option.object)));
                    }
                    if !option.r114_enlist.is_empty() {
                        self.note(&seen, "enlist", name(option.object));
                    }
                }
                let open = threat::open_mana(&seen, &bodies);
                let trick = seen.own_hand().iter().find(|id| {
                    seen.mana_value(**id) <= open
                        && seen.card(**id).is_some_and(|card| {
                            let read = threat::traits(card);
                            read.trick && read.fast && !read.permanent
                        })
                });
                let home = bodies.iter().filter(own).find(|body| {
                    body.power() > 0
                        && options.attackers.iter().any(|o| o.object == body.id)
                        && !attacks(body.id)
                });
                if let (Some(trick), Some(home)) = (trick, home) {
                    let what = format!("{} beside {}", name(*trick), name(home.id));
                    self.note(&seen, "trick in hand, one stays home", what);
                }
                self.unseen_blocks(&seen, &bodies);
                self.commanders(&seen, &bodies);
            }
            _ => {}
        }
    }

    /// Mana kept for a counterspell while the opponents hold no more than a card each.
    fn counters(
        &mut self,
        seen: &Seen<'_>,
        bodies: &[Body],
        castable: &[ObjectId],
        name: &dyn Fn(ObjectId) -> String,
    ) {
        let hand = seen.own_hand();
        let counter = hand.iter().find(|id| {
            let card = seen.card(**id);
            card.is_some_and(|card| threat::traits(card).counter)
        });
        let Some(counter) = counter else {
            return;
        };
        let open = threat::open_mana(seen, bodies);
        let kept = castable.iter().find(|id| {
            hand.contains(id)
                && seen.card(**id).is_some_and(|card| {
                    let read = threat::traits(card);
                    read.permanent && !read.fast
                })
                && open.saturating_sub(seen.mana_value(**id)) < seen.mana_value(*counter)
        });
        let Some(kept) = kept else {
            return;
        };
        let held: usize = seen.opponents().iter().map(|p| seen.hand_size(*p)).sum();
        let what = format!(
            "{} for {}, {held} cards opposite",
            name(*kept),
            name(*counter)
        );
        let kind = if held <= seen.opponents().len() {
            "mana for an idle counterspell"
        } else {
            "mana for a counterspell"
        };
        self.note(seen, kind, what);
    }

    /// An own creature that dies in this combat while an ability in reach gives up a creature.
    fn doomed(
        &mut self,
        engine: &Engine,
        seen: &Seen<'_>,
        bodies: &[Body],
        abilities: &[mtg_engine::abilities::AbilityRef],
        name: &dyn Fn(ObjectId) -> String,
    ) {
        let outlet = abilities.iter().find(|ability| {
            rules::printed(seen, **ability).is_some_and(|rule| {
                let costs = rules::costs(rule).iter();
                costs
                    .into_iter()
                    .any(|cost| matches!(cost, CostItem::Sacrifice { .. }))
            })
        });
        let Some(outlet) = outlet else {
            return;
        };
        let forecast = mtg_engine::forecast::pending_combat_forecast(engine.state());
        let dying: Vec<ObjectId> = forecast.iter().flat_map(|f| f.dying()).collect();
        let own = bodies
            .iter()
            .find(|body| body.controller == seen.seat() && dying.contains(&body.id));
        if let Some(own) = own {
            let what = format!("{} with {}", name(own.id), name(outlet.object));
            self.note(seen, "dies with a use for it", what);
        }
    }

    /// A spell that could be cast before another was paid for, with mana enough left and not the colour.
    fn colours(
        &mut self,
        seen: &Seen<'_>,
        bodies: &[Body],
        options: &mtg_engine::decision::PriorityOptions,
        play: &PriorityAction,
        name: &dyn Fn(ObjectId) -> String,
    ) {
        let (seat, turn) = (seen.seat().index(), seen.turn().number());
        if !seen.is_active(seen.seat()) || !seen.stack().is_empty() {
            return;
        }
        if let Some((at, before)) = self.before.remove(&seat)
            && at == turn
        {
            let open = threat::open_mana(seen, bodies);
            let lost = before.into_iter().find(|id| {
                seen.own_hand().contains(id)
                    && seen.mana_value(*id) <= open
                    && !options.castable.contains(id)
            });
            if let Some(lost) = lost {
                self.note(seen, "the colour was spent", name(lost));
            }
        }
        if let PriorityAction::CastSpell(cast) = play {
            let others = options.castable.iter().filter(|id| *id != cast);
            self.before.insert(seat, (turn, others.copied().collect()));
        }
    }

    /// The damage of the next attack at the seat that the evaluation takes for blocked.
    fn unseen_blocks(&mut self, seen: &Seen<'_>, bodies: &[Body]) {
        let team = seen.team_of(seen.seat());
        for player in seen.opponents() {
            let read = pressure(seen, bodies, seen.team_of(player), team);
            let real = exact(seen, bodies, player, seen.seat());
            let life = seen.life(seen.seat());
            if real >= read + 2 {
                let what = format!("{player:?} {read} read, {real} real, life {life}");
                self.note(seen, "evasion not read", what.clone());
                if real >= life && read < life {
                    self.note(seen, "evasion not read, lethal", what);
                }
            }
            let (read, real, life) = (
                pressure(seen, bodies, team, seen.team_of(player)),
                exact(seen, bodies, seen.seat(), player),
                seen.life(player),
            );
            if real >= life && read < life {
                self.note(
                    seen,
                    "own lethal evasion not read",
                    format!("{player:?} {read} read, {real} real, life {life}"),
                );
            }
        }
    }

    /// The commander damage the seat has taken, once one more hit or two lose the game.
    fn commanders(&mut self, seen: &Seen<'_>, bodies: &[Body]) {
        let Some(lethal) = seen.state().ruleset().commander_damage() else {
            return;
        };
        for id in seen.state().commanders() {
            for player in seen.alive() {
                let dealt = seen.commander_damage(id, player);
                let power = bodies
                    .iter()
                    .find(|body| body.id == id)
                    .map_or(0, |body| body.strength());
                if dealt == 0 || power == 0 {
                    continue;
                }
                let left = lethal.saturating_sub(dealt);
                let near = left <= 2 * power as u32 && (left as i32) < seen.life(player);
                if near && player == seen.seat() {
                    self.note(seen, "near death by a commander", format!("{dealt} dealt"));
                }
            }
        }
    }
}

/// The damage the creatures of `attacker` deal `defender` when each untapped creature blocks the biggest attacker the
/// rules let it block.
fn exact(seen: &Seen<'_>, bodies: &[Body], attacker: PlayerId, defender: PlayerId) -> i32 {
    let state = seen.state();
    let mut sent: Vec<&Body> = bodies
        .iter()
        .filter(|body| {
            seen.same_team(body.controller, attacker)
                && body.is_creature()
                && !body.keys.defender
                && !body.cant_attack
        })
        .collect();
    sent.sort_by_key(|body| std::cmp::Reverse(body.strength()));
    let now = seen.is_active(defender);
    let mut walls: Vec<&Body> = bodies
        .iter()
        .filter(|body| {
            seen.same_team(body.controller, defender)
                && body.is_creature()
                && !body.cant_block
                && !(now && body.tapped)
        })
        .collect();
    let mut through = 0;
    for body in sent {
        let needs = mtg_engine::combat::blockers_needed(state, body.id).max(1);
        let able: Vec<usize> = (0..walls.len())
            .filter(|at| pair_may_block(state, body.id, walls[*at].id))
            .take(needs)
            .collect();
        if able.len() == needs {
            able.into_iter().rev().for_each(|at| {
                walls.remove(at);
            });
        } else {
            through += body.strength() * if body.keys.double_strike { 2 } else { 1 };
        }
    }
    through
}

/// Whether the card is used from a graveyard.
fn from_the_grave(card: &mtg_cards::CardDefinition) -> bool {
    card.rules.iter().any(|rule| {
        matches!(
            rule.as_ref(),
            Ability::Keyword(
                Keyword::Flashback(_)
                    | Keyword::Escape(_)
                    | Keyword::Unearth(_)
                    | Keyword::Disturb(_)
                    | Keyword::JumpStart
                    | Keyword::Retrace
                    | Keyword::Embalm(_)
                    | Keyword::Eternalize(_)
                    | Keyword::Encore(_)
                    | Keyword::Scavenge(_)
            )
        )
    })
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let mode = match args[0].as_str() {
        "duel" => Mode::Duel,
        "giant" => Mode::Giant,
        _ => Mode::Pod,
    };
    let of = |at: usize| -> u64 { args[at].parse().unwrap() };
    let (games, first, threads) = (of(2), of(3), of(4));
    let seats = if mode == Mode::Duel { 2 } else { 4 };
    let dir = std::env::var("LOG").ok();
    let next = AtomicU64::new(0);
    // By kind: turns and games of losers, those in their last two rounds, turns and games of winners.
    let all: Mutex<BTreeMap<&'static str, [u32; 6]>> = Mutex::default();
    let seen_seats = Mutex::new((0u32, 0u32));
    std::thread::scope(|scope| {
        for _ in 0..threads {
            scope.spawn(|| {
                loop {
                    let seed = first + next.fetch_add(1, Ordering::SeqCst);
                    if seed >= first + games {
                        break;
                    }
                    let mut brains: Vec<Box<dyn SeatBrain>> = (0..seats)
                        .map(|at| {
                            let seat = PlayerId::from_index(at);
                            let inner = config::named(&args[1]).map_or_else(
                                || brain(Level::Normal, seed, seat, false),
                                |config| config::make(&config, seed, seat),
                            );
                            let windows = Windows::Live;
                            Box::new(Seated { inner, windows }) as Box<dyn SeatBrain>
                        })
                        .collect();
                    let (mut log, mut reader) = (Log::default(), Reader::default());
                    let watched = watch_game(
                        table(mode, seed).unwrap(),
                        12_000,
                        &mut brains,
                        |engine, decision, answer| {
                            if dir.is_some() {
                                log.answered(engine, decision, answer);
                            }
                            with_knobs(Knobs::TUNED, || reader.read(engine, decision, answer));
                        },
                    );
                    let Some(end) = &watched.end else { continue };
                    let Ok(result) = watched.result else {
                        println!("seed {seed}: no result");
                        continue;
                    };
                    let won = |seat: usize| match result {
                        GameResult::Winner(player) => player.index() == seat,
                        GameResult::Team(team) => {
                            end.state().team_of(PlayerId::from_index(seat)) == team
                        }
                        GameResult::Draw => false,
                    };
                    // When and by what each seat fell.
                    let (mut fell, mut turn) = (BTreeMap::new(), 0);
                    for event in end.events_since(0) {
                        match event {
                            Event::TurnBegan { number, .. } => turn = *number,
                            Event::PlayerLost { player, reason } => {
                                fell.insert(player.index(), (turn, format!("{reason:?}")));
                            }
                            _ => {}
                        }
                    }
                    for (seat, (turn, why)) in &fell {
                        reader.notes.push((*seat, *turn, "fell", why.clone()));
                        if why == "CommanderDamage" {
                            let note = (*seat, *turn, "fell to a commander", String::new());
                            reader.notes.push(note);
                        }
                        let grave = end
                            .state()
                            .zone(Zone::Graveyard(PlayerId::from_index(*seat)));
                        let seen = Seen::new(end.state(), PlayerId::from_index(*seat));
                        let left = grave.iter().filter_map(|id| seen.card(*id));
                        let left: Vec<&str> = left
                            .filter(|card| from_the_grave(card))
                            .map(|card| card.name.as_str())
                            .collect();
                        if !left.is_empty() {
                            let note = (*seat, *turn, "graveyard cards left", format!("{left:?}"));
                            reader.notes.push(note);
                        }
                    }
                    let mut all = all.lock().unwrap();
                    let mut games: BTreeSet<(usize, &'static str, usize)> = BTreeSet::new();
                    for (seat, turn, kind, _) in &reader.notes {
                        let row = all.entry(*kind).or_default();
                        if won(*seat) {
                            row[4] += 1;
                            row[5] += u32::from(games.insert((*seat, *kind, 5)));
                            continue;
                        }
                        row[0] += 1;
                        row[1] += u32::from(games.insert((*seat, *kind, 1)));
                        let end = fell.get(seat).map_or(watched.turns, |(turn, _)| *turn);
                        if turn + 2 * seats as u32 >= end {
                            row[2] += 1;
                            row[3] += u32::from(games.insert((*seat, *kind, 3)));
                        }
                    }
                    let winners = (0..seats).filter(|seat| won(*seat)).count() as u32;
                    let mut count = seen_seats.lock().unwrap();
                    count.0 += seats as u32 - winners;
                    count.1 += winners;
                    if let Some(dir) = &dir {
                        log.catch_up(end);
                        let mut text = format!("{}result: {result:?}\n", log.text());
                        for (seat, turn, kind, what) in &reader.notes {
                            text += &format!("note T{turn} s{seat} {kind}: {what}\n");
                        }
                        for found in &watched.findings {
                            let (turn, seat) = (found.turn, found.seat.index());
                            text +=
                                &format!("slip T{turn} s{seat} {:?}: {}\n", found.slip, found.note);
                        }
                        std::fs::write(format!("{dir}/{}-{seed}.log", args[0]), text).unwrap();
                    }
                }
            });
        }
    });
    let (lost, won) = *seen_seats.lock().unwrap();
    println!(
        "{mode:?} {}: {games} games from {first}, {lost} seats lost, {won} won",
        args[1]
    );
    println!(
        "kind: turns of losers, losers it met; the same in their last two rounds; turns of winners, winners it met"
    );
    for (kind, row) in all.lock().unwrap().iter() {
        println!(
            "{kind:<32} {:>5} {:>4} ({:>3.0}%)  {:>4} {:>4} ({:>3.0}%)  {:>5} {:>4} ({:>3.0}%)",
            row[0],
            row[1],
            100.0 * f64::from(row[1]) / f64::from(lost.max(1)),
            row[2],
            row[3],
            100.0 * f64::from(row[3]) / f64::from(lost.max(1)),
            row[4],
            row[5],
            100.0 * f64::from(row[5]) / f64::from(won.max(1)),
        );
    }
}
