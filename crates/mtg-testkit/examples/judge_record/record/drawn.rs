//! The plays a bot would not choose: one seat of a game of the second round takes, at a set share of its decisions, an
//! offered play or a legal answer drawn at random.

use mtg_core::ids::PlayerId;
use mtg_engine::Decision;
use mtg_engine::decision::{Answer, DecisionKind, PayChoice, PriorityAction};
use mtg_engine::rng::GameRng;
use mtg_engine::state::GameState;
use mtg_testkit::RandomBot;

/// One decision in so many is drawn.
const ONE_IN: usize = 6;
/// Draws looked at before the seat plays on as its bot.
const DRAWS: usize = 16;

/// The seat that draws some of its plays.
pub struct Drawn {
    seat: PlayerId,
    rng: GameRng,
    random: RandomBot,
    /// Whether the questions now asked belong to a drawn play.
    within: bool,
}

/// An answer and how it came about.
pub struct Chosen {
    pub answer: Answer,
    /// Whether it was drawn in place of the bot's.
    pub drawn: bool,
}

impl Chosen {
    /// The answer of the seat's bot.
    pub const fn by_bot(answer: Answer) -> Chosen {
        Chosen {
            answer,
            drawn: false,
        }
    }
}

impl Drawn {
    pub fn new(seed: u64, seat: PlayerId) -> Drawn {
        Drawn {
            seat,
            rng: GameRng::substream(seed, 90_200),
            random: RandomBot::new(seed, 90_201),
            within: false,
        }
    }

    /// The bot's answer `bots`, or one drawn in its place.
    pub fn answer(
        &mut self,
        decision: &Decision,
        state: &GameState,
        bots: impl FnOnce() -> Answer,
    ) -> Chosen {
        if decision.player != self.seat || matches!(decision.kind, DecisionKind::Mulligan(_)) {
            return Chosen::by_bot(bots());
        }
        let priority = matches!(decision.kind, DecisionKind::Priority(_));
        if self.within && !priority {
            // What a drawn play asks is answered at random too, but never called off.
            let answer = match self.random.choose_in(decision, state) {
                Answer::PayMana(PayChoice::Cancel) => match &decision.kind {
                    DecisionKind::PayMana(options) if options.auto_available => {
                        Answer::PayMana(PayChoice::Auto)
                    }
                    _ => Answer::PayMana(PayChoice::Cancel),
                },
                answer => answer,
            };
            return Chosen::by_bot(answer);
        }
        self.within = false;
        let bots = bots();
        let paying = matches!(decision.kind, DecisionKind::PayMana(_));
        if paying || self.rng.index(ONE_IN) != 0 {
            return Chosen::by_bot(bots);
        }
        for _ in 0..DRAWS {
            let answer = self.random.choose_in(decision, state);
            let idle = matches!(
                answer,
                Answer::Priority(PriorityAction::Pass | PriorityAction::ActivateMana(_))
            );
            if !idle && answer != bots {
                self.within = priority;
                return Chosen {
                    answer,
                    drawn: true,
                };
            }
        }
        Chosen::by_bot(bots)
    }
}
