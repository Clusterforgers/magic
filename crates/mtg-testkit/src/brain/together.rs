//! One thought for the equal triggers of a crowd: the answer a seat found for one of them is given to the next ones too,
//! and thought over again every few, so a thousand triggers that ask the same are not searched a thousand times.

use mtg_core::ids::PlayerId;
use mtg_engine::triggers::SameQuestion;
use mtg_engine::zones::Zone;
use mtg_engine::{Answer, Engine};

/// How many equal triggers have to wait for one answer to stand for several; fewer are each thought over.
pub const CROWD: u32 = 20;
/// How many triggers one answer stands for before the seat looks at the table again.
pub const TOGETHER: usize = 10;

/// The answer given for equal triggers, and for how many of them it still stands.
#[derive(Debug, Clone, Default)]
pub struct Together(Option<Given>);

#[derive(Debug, Clone)]
struct Given {
    asked: SameQuestion,
    answer: Answer,
    left: usize,
    life: i64,
}

impl Together {
    /// The answer the seat gave to an equal trigger, where this one asks the same. It stands no longer once the seat lost
    /// life since or runs out of cards: the next of them may be one too many.
    pub fn given(&mut self, engine: &Engine, seat: PlayerId) -> Option<Answer> {
        let given = self.0.as_mut()?;
        let state = engine.state();
        let safe =
            life(engine, seat) >= given.life && state.zone(Zone::Library(seat)).len() > TOGETHER;
        if given.left == 0 || !safe || !given.asked.takes(engine, &given.answer) {
            return None;
        }
        given.left -= 1;
        Some(given.answer.clone())
    }

    /// Keeps the `answer` the seat gives to a trigger that stands for a crowd of them. Targets are chosen one by one: what
    /// one trigger kills the next need not aim at.
    pub fn note(&mut self, engine: &Engine, seat: PlayerId, answer: &Answer) {
        if !matches!(
            answer,
            Answer::YesNo(_) | Answer::ChooseOption(_) | Answer::ChooseMode(_)
        ) {
            return;
        }
        self.0 = (engine.same_question())
            .filter(|asked| asked.times() >= CROWD)
            .map(|asked| Given {
                asked,
                answer: answer.clone(),
                left: TOGETHER - 1,
                life: life(engine, seat),
            });
    }
}

fn life(engine: &Engine, seat: PlayerId) -> i64 {
    (engine.state().player(seat)).map_or(0, |player| i64::from(player.life()))
}
