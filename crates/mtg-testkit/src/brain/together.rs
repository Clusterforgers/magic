//! One thought for the equal triggers of a crowd: the answer a seat found for one of them is given to the next ones too,
//! and thought over again every few, so a thousand triggers that ask the same are not searched a thousand times. A seat
//! that lets one of them resolve lets the next ones too.

use mtg_core::ids::{ObjectId, PlayerId};
use mtg_engine::decision::PriorityAction;
use mtg_engine::triggers::SameQuestion;
use mtg_engine::zones::Zone;
use mtg_engine::{Answer, DecisionKind, Engine};

/// How many equal triggers have to wait for one answer to stand for several; fewer are each thought over.
pub const CROWD: u32 = 20;
/// How many triggers one answer stands for before the seat looks at the table again.
pub const TOGETHER: usize = 10;
/// Of more triggers that wait to resolve one pass lets this part go.
const PART: usize = 8;

/// The answer given for equal triggers, and for how many of them it still stands.
#[derive(Debug, Clone, Default)]
pub struct Together {
    given: Option<Given>,
    passed: Option<Passed>,
}

#[derive(Debug, Clone)]
struct Given {
    asked: SameQuestion,
    answer: Answer,
    left: usize,
    life: i64,
}

/// The pass that let one of a crowd of equal triggers resolve.
#[derive(Debug, Clone)]
struct Passed {
    /// The triggers behind it that it lets go too.
    next: Vec<ObjectId>,
    life: i64,
    hand: Vec<ObjectId>,
}

impl Together {
    /// The answer the seat gave to an equal trigger, where this one asks the same. It stands no longer once the seat lost
    /// life since or runs out of cards: the next of them may be one too many.
    pub fn given(&mut self, engine: &Engine, seat: PlayerId) -> Option<Answer> {
        let asked = engine.decision()?;
        if matches!(asked.kind, DecisionKind::Priority(_)) {
            return (self.lets_go(engine, seat)).then_some(Answer::Priority(PriorityAction::Pass));
        }
        let given = self.given.as_mut()?;
        let state = engine.state();
        let safe =
            life(engine, seat) >= given.life && state.zone(Zone::Library(seat)).len() > TOGETHER;
        if given.left == 0 || !safe || !given.asked.takes(engine, &given.answer) {
            return None;
        }
        given.left -= 1;
        Some(given.answer.clone())
    }

    /// Whether the trigger on top of the stack is one the seat's last pass lets go with the others: it still has more than
    /// half of the life it had then and holds the same cards.
    fn lets_go(&self, engine: &Engine, seat: PlayerId) -> bool {
        let state = engine.state();
        self.passed.as_ref().is_some_and(|passed| {
            let top = state.zone(Zone::Stack).last();
            top.is_some_and(|top| passed.next.contains(top))
                && 2 * life(engine, seat) > passed.life
                && passed.hand == state.zone(Zone::Hand(seat))
        })
    }

    /// Keeps the pass of `seat` for the triggers that wait behind the one it lets resolve, where they are a crowd.
    pub fn note_pass(&mut self, engine: &Engine, seat: PlayerId) {
        let equal = engine.equal_on_top();
        let crowd = u32::try_from(equal.len()).is_ok_and(|waiting| waiting >= CROWD);
        self.passed = crowd.then(|| Passed {
            next: equal[1..TOGETHER.max(equal.len() / PART)].to_vec(),
            life: life(engine, seat),
            hand: engine.state().zone(Zone::Hand(seat)).to_vec(),
        });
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
        self.given = (engine.same_question())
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
