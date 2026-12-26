//! Detectors for plays no person would make: a [`Watch`] follows a game of bots, reads every answer against the board it
//! was given on, and notes each [`Slip`] with the words to find it again. What an answer leads to is played out in
//! worlds redealt from what its seat knows, so no one is blamed for a card or a coin they could not foresee. `examples/bot_sense.rs` plays the tables of
//! [`decks`] and counts them.

pub mod decks;
mod fleeting;
mod habits;
pub mod log;
mod picks;
mod read;

use mtg_core::ids::{ObjectId, PlayerId};
use mtg_engine::decision::{Answer, DecisionKind, PriorityAction};
use mtg_engine::turn::Step;
use mtg_engine::zones::Zone;
use mtg_engine::{Decision, Engine, GameResult, GameSetup};

use crate::bot::apply_answer;
use crate::brain::SeatBrain;
use crate::brain::knobs::{Knobs, with_knobs};
use crate::harness::CROWDED_TABLE;

/// Permanents on the table above which answers are no longer read: one reading would take minutes.
const READABLE_TABLE: usize = 120;
/// Spells and abilities on the stack above which they are not read either.
const READABLE_STACK: usize = 12;

/// Redealt worlds an answer is read in; a slip is noted when it shows in each.
const WORLDS: u64 = 3;

/// A play that hurts the seat that makes it, by a rule a player would agree with.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Slip {
    /// A spell that changes nothing once it has resolved.
    SpellForNothing,
    /// An ability that changes nothing once it has resolved.
    AbilityForNothing,
    /// Removal at a creature that dies anyway.
    RemovalOfTheDying,
    /// A play that leaves the seat's side clearly worse off than passing does.
    HurtsItself,
    /// A play that loses the seat the game at once.
    Suicide,
    /// A wipe that costs the seat's side more than all its opponents.
    WipesItself,
    /// A counterspell on a small spell.
    CountersHarmless,
    /// A counterspell on a spell of its own side.
    CountersItself,
    /// A pass under a spell that wins the game, with a counterspell to cast.
    LetsWinThrough,
    /// A better permanent sacrificed with a clearly worse one there.
    SacrificesBetter,
    /// A card worth casting discarded with a spare land in hand, or a needed land with a card out of reach.
    DiscardsBetter,
    /// Life paid down to three or less.
    PaysLifeLow,
    /// Attackers that each die to a waiting blocker for nothing.
    ChumpAttack,
    /// No lethal attack made at the last opposing team.
    MissesWinningAttack,
    /// No lethal attack made at one opponent of several.
    MissesKill,
    /// A creature stays home from a player with no blockers though its seat is safe.
    SparesOpenPlayer,
    /// Blocks that lose the game where others do not.
    DiesUnblocked,
    /// A commander that blocks to die for nothing.
    CommanderChump,
    /// Another good creature that blocks to die for nothing.
    PointlessChump,
    /// A turn ended with a land to play.
    LandNotPlayed,
    /// A turn ended with a creature or other permanent castable, and nothing held.
    PermanentNotCast,
    /// One Equipment moved twice in a step.
    EquipShuffle,
    /// A creature made stronger for the turn by an ability that then neither attacks nor blocks.
    PumpForNothing,
    /// A seven-card hand of at most one land or at least six kept.
    KeepsBadHand,
    /// An attack or removal at the player far behind, turn after turn.
    PicksOnTheWeakest,
    /// A mode, number, option or yes that is worth far less than another offered.
    WorseChoice,
    /// A creature type or colour none of its cards has, with one that many have offered; a card name left blank.
    EmptyName,
    /// An optional cost paid for nothing.
    CostForNothing,
    /// A turn ended with the win in hand.
    HoldsWin,
    /// A spell or ability that leaves a teammate worse off and no opponent.
    HurtsTeammate,
    /// The commander left uncast at the end of two turns in a row that could pay for it.
    CommanderHeld,
    /// A spell that draws or finds cards left in hand the same way.
    CardsHeld,
    /// The same permanent castable at the end of turn after turn, with no answer held.
    PermanentHeld,
    /// A land that gives itself up for another left on the table the same way.
    FetchIdle,
    /// An Equipment left lying, or on a far worse creature than the best, the same way.
    EquipmentIdle,
    /// A planeswalker that used none of its abilities in a turn.
    WalkerIdle,
    /// An ability never used in the six turns that could pay for it.
    AbilityForgotten,
    /// Lands tapped before the main phase that a permanent in hand needed.
    ManaSpentEarly,
    /// Life paid for an ability at ten life or less while behind.
    SpendsShortLife,
    /// A land buried, or an expensive card kept on top, with too few lands.
    BuriesLand,
    /// An untapped land, or the one just played, returned to hand instead of a tapped one.
    ReturnsBetter,
    /// A search that finds a land late or a card far out of reach.
    TutorsBadly,
    /// 0 chosen for an X that could have been more.
    ZeroForX,
    /// Removal spent on next to nothing beside a real threat.
    SmallTarget,
    /// Cards, targets or modes worth clearly less than another set of those offered.
    WorsePick,
    /// Treasure spent with lands left untapped.
    TreasureSpent,
    /// An engine or a commander that attacks into an even trade with far less.
    RisksEngine,
    /// Spare cards kept where each one given draws another.
    KeepsSpares,
    /// More creatures tapped for a total power than it asks.
    OverCrews,
    /// Twice the damage a kill needs sent at one player, with another open to the rest.
    Overkill,
    /// The last card of its own library drawn or milled.
    EmptiesLibrary,
}

impl Slip {
    /// How much one slip costs its seat, from 1 (looks odd) to 10 (loses the game).
    pub const fn harm(self) -> u32 {
        match self {
            Slip::Suicide
            | Slip::MissesWinningAttack
            | Slip::DiesUnblocked
            | Slip::HoldsWin
            | Slip::LetsWinThrough => 10,
            Slip::WipesItself | Slip::MissesKill | Slip::EmptiesLibrary => 7,
            Slip::HurtsItself
            | Slip::CountersItself
            | Slip::HurtsTeammate
            | Slip::KeepsBadHand
            | Slip::CommanderChump => 5,
            Slip::SpellForNothing
            | Slip::RemovalOfTheDying
            | Slip::PaysLifeLow
            | Slip::ChumpAttack
            | Slip::SacrificesBetter
            | Slip::PointlessChump
            | Slip::CommanderHeld
            | Slip::SpendsShortLife
            | Slip::BuriesLand
            | Slip::RisksEngine
            | Slip::PermanentNotCast => 4,
            Slip::CountersHarmless
            | Slip::DiscardsBetter
            | Slip::WorseChoice
            | Slip::EmptyName
            | Slip::PicksOnTheWeakest
            | Slip::CardsHeld
            | Slip::FetchIdle
            | Slip::WalkerIdle
            | Slip::ManaSpentEarly
            | Slip::ReturnsBetter
            | Slip::TutorsBadly
            | Slip::ZeroForX
            | Slip::SmallTarget
            | Slip::Overkill
            | Slip::OverCrews
            | Slip::PermanentHeld
            | Slip::KeepsSpares
            | Slip::WorsePick
            | Slip::LandNotPlayed => 3,
            Slip::SparesOpenPlayer
            | Slip::CostForNothing
            | Slip::EquipmentIdle
            | Slip::AbilityForgotten
            | Slip::TreasureSpent => 2,
            Slip::AbilityForNothing | Slip::EquipShuffle | Slip::PumpForNothing => 1,
        }
    }
}

/// One slip, with what is needed to find it again.
#[derive(Debug, Clone)]
pub struct Finding {
    /// What the seat did.
    pub slip: Slip,
    /// Who did it.
    pub seat: PlayerId,
    /// The turn.
    pub turn: u32,
    /// The cards and numbers it was read from.
    pub note: String,
}

/// A play whose spell or ability has not been announced whole yet.
struct Announced {
    before: Engine,
    seat: PlayerId,
    play: PriorityAction,
    name: String,
}

/// `engine` as `seat` may imagine it: its hidden cards, coins and dice dealt anew from `key`.
fn imagined(engine: &Engine, seat: PlayerId, key: u64) -> Engine {
    let mut world = engine.clone();
    world.redeal(seat, key);
    world
}

/// The slips `read` finds in every one of the worlds of the answer numbered `answer`, as the first world words them.
fn in_every_world(
    answer: u64,
    mut read: impl FnMut(u64) -> Vec<(Slip, String)>,
) -> Vec<(Slip, String)> {
    let mut keys = (0..WORLDS).map(|world| answer * WORLDS + world);
    let mut slips = keys.next().map_or_default(&mut read);
    for key in keys {
        if slips.is_empty() {
            break;
        }
        let also = read(key);
        slips.retain(|(slip, _)| also.iter().any(|(other, _)| other == slip));
    }
    slips
}

/// Follows one game and notes the slips of every seat.
#[derive(Default)]
pub struct Watch {
    /// Answers read so far.
    read: u64,
    findings: Vec<Finding>,
    announced: Option<Announced>,
    /// Equipment moved so far, by turn, step and Equipment.
    moved: Vec<(u32, Step, ObjectId)>,
    /// By seat: the player far behind it last hit and in how many of its turns in a row.
    bullied: Vec<(PlayerId, PlayerId, u32, u32)>,
    habits: habits::Habits,
    fleeting: fleeting::Fleeting,
}

impl Watch {
    /// The slips noted so far.
    pub fn findings(&self) -> &[Finding] {
        &self.findings
    }

    fn note(&mut self, engine: &Engine, slip: Slip, seat: PlayerId, note: String) {
        self.findings.push(Finding {
            slip,
            seat,
            turn: engine.state().turn().number(),
            note,
        });
    }

    /// Reads `answer`, about to be given to `decision` in `engine`.
    pub fn answered(&mut self, engine: &Engine, decision: &Decision, answer: &Answer) {
        for (seat, note) in self.fleeting.unused(engine) {
            self.note(engine, Slip::PumpForNothing, seat, note);
        }
        self.resolve_announced(engine, decision);
        let seat = decision.player;
        self.read += 1;
        let mut slips = in_every_world(self.read, |key| {
            let world = imagined(engine, seat, key);
            let mut slips = read::slips(&world, decision, answer);
            slips.extend(picks::slips(&world, decision, answer));
            slips
        });
        slips.extend(self.habits.read(engine, decision, answer));
        for (slip, note) in slips {
            self.note(engine, slip, seat, note);
        }
        if let Some(weakest) = read::picks_on(engine, decision, answer) {
            self.bully(engine, seat, weakest);
        }
        if let (DecisionKind::Priority(_), Answer::Priority(play)) = (&decision.kind, answer)
            && let Some(object) = read::played_object(play)
        {
            self.announced = Some(Announced {
                before: engine.clone(),
                seat,
                play: play.clone(),
                name: read::name(engine, object),
            });
        }
    }

    /// Judges the last play once its announcement is over, as it stands with no reply.
    fn resolve_announced(&mut self, engine: &Engine, decision: &Decision) {
        if engine.announcing() || !matches!(decision.kind, DecisionKind::Priority(_)) {
            return;
        }
        let Some(played) = self.announced.take() else {
            return;
        };
        let turn = engine.state().turn().number();
        let slips = in_every_world(self.read, |key| {
            read::outcome(
                &imagined(&played.before, played.seat, key),
                &imagined(engine, played.seat, key),
                played.seat,
                &played.play,
                &played.name,
            )
        });
        for (slip, note) in slips {
            self.note(engine, slip, played.seat, note);
        }
        let (before, seat) = (&played.before, played.seat);
        let again = self
            .fleeting
            .made(before, engine, seat, &played.play, &played.name);
        if let Some((slip, note)) = again {
            self.note(engine, slip, seat, note);
        }
        if let PriorityAction::Activate(ability) = &played.play
            && read::is_equipment(engine, ability.object)
        {
            let moved = (turn, played.before.state().turn().step(), ability.object);
            if self.moved.contains(&moved) {
                self.note(engine, Slip::EquipShuffle, played.seat, played.name);
            }
            self.moved.push(moved);
        }
    }

    /// Counts the turns in a row `seat` hit `weakest`; the third is a slip.
    fn bully(&mut self, engine: &Engine, seat: PlayerId, weakest: PlayerId) {
        let turn = engine.state().turn().number();
        let round = 2 * u32::try_from(engine.state().players().len()).unwrap_or(4);
        let entry = self.bullied.iter().position(|held| held.0 == seat);
        let count = match entry.map(|at| self.bullied.swap_remove(at)) {
            Some((_, who, count, last)) if who == weakest && turn == last => {
                self.bullied.push((seat, who, count, last));
                return;
            }
            Some((_, who, count, last)) if who == weakest && turn - last <= round => count + 1,
            _ => 1,
        };
        self.bullied.push((seat, weakest, count, turn));
        if count >= 3 {
            let note = format!("seat {} for the {count}. turn", weakest.index());
            self.note(engine, Slip::PicksOnTheWeakest, seat, note);
        }
    }
}

/// How a watched game ended.
#[derive(Debug, Clone)]
pub struct Watched {
    /// The result, or why there is none.
    pub result: Result<GameResult, String>,
    /// The slips of every seat.
    pub findings: Vec<Finding>,
    /// Answers given.
    pub answers: usize,
    /// The most answers given in one turn.
    pub longest: usize,
    /// The turn it ended on.
    pub turns: u32,
    /// The game where it stopped, if it began.
    pub end: Option<Box<Engine>>,
}

/// Plays `setup` with one brain per seat, at most `most` answers, and reads every answer; `shown` is handed each
/// decision with its answer before it is given.
pub fn watch_game(
    setup: GameSetup,
    most: usize,
    brains: &mut [Box<dyn SeatBrain>],
    mut shown: impl FnMut(&Engine, &Decision, &Answer),
) -> Watched {
    let mut watch = Watch::default();
    let mut answers = 0;
    let mut turns = 0;
    let (mut longest, mut begun) = (0, 0);
    let mut end = None;
    let result = (|| {
        let mut engine = Engine::new(setup).map_err(|fault| fault.to_string())?;
        while let Some(decision) = engine.decision().cloned() {
            if answers >= most {
                end = Some(Box::new(engine));
                return Err(format!("no result after {answers} answers"));
            }
            let permanents = engine.state().zone(Zone::Battlefield).len();
            let crowded =
                matches!(decision.kind, DecisionKind::Priority(_)) && permanents > CROWDED_TABLE;
            let answer = if crowded {
                Answer::Priority(PriorityAction::Pass)
            } else {
                brains
                    .get_mut(decision.player.index())
                    .ok_or("a decision for no seat")?
                    .choose(&decision, Some(&engine))
            };
            let stacked = engine.state().stack().len();
            if permanents <= READABLE_TABLE && stacked <= READABLE_STACK {
                // The detectors read alike whatever the seats play by.
                with_knobs(Knobs::TUNED, || watch.answered(&engine, &decision, &answer));
            }
            shown(&engine, &decision, &answer);
            apply_answer(&mut engine, &decision, answer).map_err(|fault| fault.to_string())?;
            answers += 1;
            longest = longest.max(answers - begun);
            if engine.state().turn().number() != turns {
                (turns, begun) = (engine.state().turn().number(), answers);
            }
        }
        let result = engine.result();
        end = Some(Box::new(engine));
        result.ok_or_else(|| "no decision left".to_owned())
    })();
    Watched {
        result,
        findings: watch.findings,
        answers,
        longest,
        turns,
        end,
    }
}
