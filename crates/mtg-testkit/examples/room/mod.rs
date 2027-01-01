//! What stood against a pilot who won: whether any other hand at the table held an instant answer in the turn it won,
//! whether the mana for it was open, spent or never there, and what became of it (`combo_pilot` with `ROOM=1`).

use std::sync::{Arc, Mutex};

use mtg_core::ids::{ObjectId, PlayerId};
use mtg_engine::choose::{Target, TargetChoice};
use mtg_engine::decision::{Answer, DecisionKind, PriorityAction};
use mtg_engine::zones::Zone;
use mtg_engine::{Decision, Engine, GameState};
use mtg_testkit::bot::apply_answer;
use mtg_testkit::brain::combo::stops::piece_met;
use mtg_testkit::brain::combo::{decks, near, piece, seeks};
use mtg_testkit::brain::threat::traits;
use mtg_testkit::brain::winner;
use mtg_testkit::brain::{SeatBrain, Seen};

/// The best that stood against the pilot in a turn, the least first.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Default)]
pub enum Stood {
    /// No hand held an instant answer.
    #[default]
    Nothing,
    /// One did, which costs more than its holder has sources.
    Dear,
    /// Its holder had spent the mana for one that meets no piece.
    Spent,
    /// Its holder had spent the mana for a counterspell or for removal that meets a piece on the table.
    TappedOut,
    /// The mana was open, and it could be cast at nothing while the holder was asked.
    NoAim,
    /// It could be cast in reply to the pilot, at nothing that belongs to a combo or finds one.
    Unfit,
    /// It could be cast in reply at such a card and was not.
    LetPass,
    /// One was cast in reply to the pilot.
    Cast,
}

/// Every value of [`Stood`] with its words.
pub const STOOD: [(Stood, &str); 8] = [
    (Stood::Nothing, "no answer in any hand"),
    (Stood::Dear, "held, never the mana for it"),
    (Stood::Spent, "held, mana spent, meets no piece"),
    (Stood::TappedOut, "held, its mana spent, meets a piece"),
    (Stood::NoAim, "held, mana open, nothing to aim at"),
    (Stood::Unfit, "castable at nothing that matters"),
    (Stood::LetPass, "castable at a piece, let pass"),
    (Stood::Cast, "one cast in reply"),
];

/// A turn of the pilot.
#[derive(Debug, Clone, Default)]
pub struct Turn {
    /// Its number.
    pub number: u32,
    /// What stood against it.
    pub stood: Stood,
    /// The most any opponent, who knows the public cards alone, made of the pilot's nearness at the turn before.
    pub peril: f64,
    /// The chance the model gave the pilot there.
    pub chance: f64,
    /// What was let pass and what could have been cast at it.
    pub passed: Vec<(String, String)>,
    /// The answers aimed from this turn to the next of the pilot at a card of a combo or one that finds it, and at
    /// anything else of the pilot's.
    pub at_piece: u32,
    /// The others.
    pub at_other: u32,
    /// Whether an ability on the table that removes or counters could be used at such a card in reply, and was not.
    pub ability: bool,
}

/// The turns of the pilot in a game.
pub type Room = Arc<Mutex<Vec<Turn>>>;

/// A brain whose questions tell what stands against the pilot.
pub struct Watching {
    /// The brain.
    pub inner: Box<dyn SeatBrain>,
    /// The seat of the pilot.
    pub pilot: PlayerId,
    /// Where it is noted.
    pub room: Room,
    /// The seed of the deal.
    pub deal: u64,
}

/// The name of the card `id` is, or is an ability of.
fn name(state: &GameState, id: ObjectId) -> String {
    let source = state.source_object(id).or_else(|| state.object(id));
    source.map_or_else(String::new, |source| source.whole_card().name.clone())
}

/// Whether the card `id` of the pilot is part of a combo or finds one.
fn matters(state: &GameState, id: ObjectId) -> bool {
    let source = state.source_object(id).or_else(|| state.object(id));
    source.is_some_and(|object| {
        let card = object.whole_card();
        piece(card).is_some() || seeks(card)
    })
}

/// Whether `play` of the player asked now counters a spell or removes a permanent of the pilot that is part of a combo or
/// finds one: what is aimed at a player, a graveyard or the library stops none.
fn fits(engine: &Engine, decision: &Decision, play: PriorityAction, pilot: PlayerId) -> bool {
    let source = match &play {
        PriorityAction::CastSpell(id) => *id,
        PriorityAction::Activate(ability) => ability.object,
        _ => return false,
    };
    let source = engine.state().object(source);
    let read = source
        .map(|source| traits(source.whole_card()))
        .unwrap_or_default();
    let mut cast = engine.clone();
    let answer = Answer::Priority(play);
    if apply_answer(&mut cast, decision, answer).is_err() {
        return false;
    }
    let state = cast.state();
    let matters = |target: &Target| {
        let object = target.object().and_then(|at| state.object(at.id));
        object.is_some_and(|object| {
            let reached = if state.zone(Zone::Battlefield).contains(&object.id()) {
                read.removal
            } else {
                read.counter && state.stack().contains(&object.id())
            };
            reached && object.controller() == pilot && matters(state, object.id())
        })
    };
    match cast.decision().map(|asked| &asked.kind) {
        Some(DecisionKind::ChooseTargets(options)) => {
            options.c10_dice_choosable().iter().any(matters)
        }
        // Modes and costs are asked first.
        Some(DecisionKind::ChooseMode(_) | DecisionKind::ChooseCosts(_)) => read.counter,
        _ => false,
    }
}

impl Watching {
    /// Notes what the answers of the pilot's opponents are aimed at.
    fn note_aim(&self, decision: &Decision, answer: &Answer, state: &GameState) {
        let (
            DecisionKind::ChooseTargets(options),
            Answer::ChooseTargets(TargetChoice::Targets(chosen)),
        ) = (&decision.kind, answer)
        else {
            return;
        };
        let source = state.source_object(options.source);
        let source = source.or_else(|| state.object(options.source));
        let reads = source.is_some_and(|source| decks::read(source.whole_card()).answer);
        let mut room = self.room.lock().unwrap();
        let Some(turn) = room
            .last_mut()
            .filter(|_| reads && decision.player != self.pilot)
        else {
            return;
        };
        for target in chosen {
            let object = target.object().and_then(|at| state.object(at.id));
            if let Some(object) = object.filter(|object| object.controller() == self.pilot) {
                if matters(state, object.id()) {
                    turn.at_piece += 1;
                } else {
                    turn.at_other += 1;
                }
            }
        }
    }

    fn begin(&self, engine: &Engine) -> Turn {
        let state = engine.state();
        let mut turn = Turn {
            number: state.turn().number(),
            ..Turn::default()
        };
        for player in state.alive_players().filter(|player| *player != self.pilot) {
            let seen = Seen::new(state, player);
            let bodies = seen.bodies();
            let own = || bodies.iter().filter(|b| b.controller == player && b.source);
            let (all, open) = (own().count(), own().filter(|b| !b.tapped).count());
            let peril = near(&seen, self.pilot, &bodies).chance();
            turn.peril = turn.peril.max(peril);
            let table = winner::read(&seen, &bodies);
            let sides = table.sides.iter().zip(winner::model().chances(&table));
            for (side, chance) in sides {
                if side.player == self.pilot {
                    turn.chance = turn.chance.max(chance);
                }
            }
            for id in seen.own_hand() {
                if !seen.card(*id).is_some_and(|card| decks::read(card).answer) {
                    continue;
                }
                let cost = seen.mana_value(*id) as usize;
                turn.stood = turn.stood.max(if cost <= open {
                    Stood::NoAim
                } else if cost <= all {
                    let read = seen.card(*id).map(traits).unwrap_or_default();
                    let nearest = near(&seen, self.pilot, &bodies);
                    let met = piece_met(&seen, *id, self.pilot, &nearest, &bodies);
                    if read.counter || met.is_some() {
                        Stood::TappedOut
                    } else {
                        Stood::Spent
                    }
                } else {
                    Stood::Dear
                });
            }
        }
        turn
    }
}

impl SeatBrain for Watching {
    fn choose(&mut self, decision: &Decision, table: Option<&Engine>) -> Answer {
        let answer = self.inner.choose(decision, table);
        if let Some(engine) = table {
            self.note_aim(decision, &answer, engine.state());
        }
        let Some(engine) = table.filter(|engine| !engine.announcing()) else {
            return answer;
        };
        let state = engine.state();
        if !state.is_active(self.pilot) {
            return answer;
        }
        let mut room = self.room.lock().unwrap();
        if room
            .last()
            .is_none_or(|turn| turn.number != state.turn().number())
        {
            room.push(self.begin(engine));
        }
        let turn = room.last_mut().unwrap();
        let (DecisionKind::Priority(options), Some(top)) = (&decision.kind, state.stack().last())
        else {
            return answer;
        };
        let theirs = state
            .object(*top)
            .is_some_and(|top| top.controller() == self.pilot);
        if decision.player == self.pilot || !theirs {
            return answer;
        }
        let seen = Seen::new(state, decision.player);
        let answers = |id: &&ObjectId| seen.card(**id).is_some_and(|card| decks::read(card).answer);
        let castable: Vec<&ObjectId> = options.castable.iter().filter(answers).collect();
        let aimed = castable.iter().find(|id| {
            fits(
                engine,
                decision,
                PriorityAction::CastSpell(***id),
                self.pilot,
            )
        });
        let used = matches!(&answer, Answer::Priority(PriorityAction::Activate(_)));
        turn.ability |= !used
            && options.abilities.iter().any(|ability| {
                let card = seen.card(ability.object).map(traits).unwrap_or_default();
                (card.counter || card.removal)
                    && fits(
                        engine,
                        decision,
                        PriorityAction::Activate(*ability),
                        self.pilot,
                    )
            });
        if let Some(could) = aimed.or(castable.first()) {
            let cast =
                matches!(&answer, Answer::Priority(PriorityAction::CastSpell(id)) if answers(&id));
            turn.stood = turn.stood.max(match aimed {
                _ if cast => Stood::Cast,
                Some(_) => Stood::LetPass,
                None => Stood::Unfit,
            });
            if !cast && aimed.is_some() {
                let said = format!(
                    "deal {} turn {}: {}",
                    self.deal,
                    turn.number,
                    name(state, *top)
                );
                turn.passed.push((said, name(state, **could)));
            }
        }
        answer
    }

    fn holds_priority(&self) -> bool {
        self.inner.holds_priority()
    }
}

/// Prints for the turns the pilot won in what stood against it there, and in the `BEFORE` turns of it before.
pub fn tell(games: &[Vec<Turn>]) {
    const BEFORE: usize = 2;
    let all = games.len().max(1) as f64;
    println!("{} games the pilot won", games.len());
    for (stood, words) in STOOD {
        let count = |turns: &dyn Fn(&Vec<Turn>) -> Stood| {
            100.0 * games.iter().filter(|game| turns(game) == stood).count() as f64 / all
        };
        let last = count(&|game| game.last().map_or(Stood::Nothing, |turn| turn.stood));
        let near = count(&|game| {
            let turns = game.iter().rev().take(1 + BEFORE);
            turns.map(|turn| turn.stood).max().unwrap_or_default()
        });
        println!(
            "{words:38} {last:5.1}% in the turn it won, {near:5.1}% at best in the last three"
        );
    }
    let (piece, other) = games.iter().flatten().fold((0, 0), |(piece, other), turn| {
        (piece + turn.at_piece, other + turn.at_other)
    });
    println!("answers aimed at a piece or what finds one {piece}, at anything else {other}");
    let share = |holds: &dyn Fn(&Vec<Turn>) -> bool| {
        100.0 * games.iter().filter(|game| holds(game)).count() as f64 / all
    };
    println!(
        "{:.1}% with an answer spent on something else in the last three turns",
        share(&|game| game
            .iter()
            .rev()
            .take(1 + BEFORE)
            .any(|turn| turn.at_other > 0))
    );
    println!(
        "{:.1}% with an ability on the table that fits, let pass",
        share(&|game| game.last().is_some_and(|turn| turn.ability))
    );
    if std::env::var("PASSED").is_ok() {
        for (top, could) in games
            .iter()
            .filter_map(|game| game.last())
            .flat_map(|t| &t.passed)
        {
            println!("  passed: {top} <- {could}");
        }
    }
    let mean = |of: &dyn Fn(&Turn) -> f64, back: usize| {
        let turns = games.iter().filter_map(|game| game.iter().rev().nth(back));
        let (n, sum) = turns.fold((0.0, 0.0), |(n, sum), turn| (n + 1.0, sum + of(turn)));
        sum / f64::max(n, 1.0)
    };
    for back in 0..4 {
        println!(
            "{back} turns of the pilot before the end: chance of a combo {:.2}, the model's of a win {:.2}",
            mean(&|turn| turn.peril, back),
            mean(&|turn| turn.chance, back)
        );
    }
}
