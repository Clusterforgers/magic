//! What the fold notes on its way for the moments of a game: each with the step it happened in and the step it began.

use std::collections::BTreeMap;

use mtg_core::ids::ObjectId;
use mtg_engine::{Event, GameResult};

use crate::steps::StepCounter;

/// Something that may be part of a moment. Seats are indices, cards are names; a face-down card has none.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum Note {
    /// A turn began.
    Turn { seat: usize },
    /// A spell or ability starts to resolve.
    Resolves { seat: usize, card: Option<String> },
    /// A spell was cast.
    Cast { seat: usize },
    /// An opponent's damage or drain reached a player.
    Hit {
        by: usize,
        seat: usize,
        amount: u32,
        card: Option<String>,
        combat: bool,
    },
    /// A life total changed to this.
    Life { seat: usize, life: i32 },
    /// A permanent is on the battlefield from now on; said again when an effect gives it to another seat.
    Entered {
        object: ObjectId,
        seat: usize,
        creature: bool,
        land: bool,
        commander: bool,
        card: Option<String>,
        by: Option<String>,
    },
    /// A permanent left the battlefield.
    Left {
        object: ObjectId,
        holder: usize,
        land: bool,
        /// By a rule of the game and not by the effect that resolves: a creature that died of its damage.
        by_rule: bool,
    },
    /// A card was drawn beyond the turn's.
    Drew { seat: usize, card: Option<String> },
    /// An opponent countered a spell.
    Countered {
        by: usize,
        caster: usize,
        card: Option<String>,
        spell: Option<String>,
        worth: u32,
    },
    /// A permanent of an opponent was taken.
    Taken {
        by: usize,
        from: usize,
        card: Option<String>,
        taken: Option<String>,
        worth: u32,
    },
    /// A player is out of the game.
    Out {
        seat: usize,
        by: Option<usize>,
        conceded: bool,
    },
    /// The game is over.
    Ended { result: GameResult },
}

/// A note with its place in the replay.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Noted {
    /// The step it happened in.
    pub(crate) step: u32,
    /// The step its cause began: the spell was cast, the attack declared.
    pub(crate) since: u32,
    pub(crate) note: Note,
}

/// The notes of a game in the order of its log.
#[derive(Debug, Clone, Default)]
pub(crate) struct Notes {
    counter: StepCounter,
    step: u32,
    /// The step each spell and ability went on the stack.
    began: BTreeMap<ObjectId, u32>,
    /// The step of the turn's last attack.
    attack: Option<u32>,
    pub(crate) list: Vec<Noted>,
}

impl Notes {
    /// Follows the log to its next event.
    pub(crate) fn next(&mut self, event: &Event) {
        self.step = self.counter.next(event);
    }

    /// The step the log has reached.
    pub(crate) fn step(&self) -> u32 {
        self.step
    }

    pub(crate) fn on_the_stack(&mut self, object: ObjectId) {
        self.began.insert(object, self.step);
    }

    pub(crate) fn attacked(&mut self) {
        self.attack = Some(self.step);
    }

    /// Adds a note whose cause is the spell or ability `cause`, or the attack for damage of combat.
    pub(crate) fn push(&mut self, cause: Option<ObjectId>, note: Note) {
        if matches!(note, Note::Turn { .. }) {
            self.attack = None;
        }
        let began = match (&note, cause) {
            (Note::Hit { combat: true, .. }, _) => self.attack,
            (_, Some(object)) => self.began.get(&object).copied(),
            _ => None,
        };
        self.list.push(Noted {
            step: self.step,
            since: began.unwrap_or(self.step).min(self.step),
            note,
        });
    }
}
