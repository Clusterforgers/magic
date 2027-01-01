//! The steps of an announcement: what its player answered so far, and the way back to each (`Answer::Back`).
//!
//! A step back gives the answers before it again against the state of now (`again.rs`) and asks the next question. It is
//! refused where the choice would be informed: once something random or hidden came after the answer (a card drawn by a
//! mana ability activated for the payment, a target the game chose at random), or once another seat answered a question
//! of the announcement (`docs/engine.md`, The way back).

use mtg_core::ids::{ObjectId, PlayerId};
use serde::{Deserialize, Serialize};

use super::{Next, Pending, Phase, What, XCost, announce};
use crate::choose::{
    CardsChoice, ChoiceOption, CostsChoice, CountersChoice, CountersOn, DivideChoice, ModeChoice,
    NumberChoice, OptionChoice, Target, TargetChoice,
};
use crate::decision::{Answer, Decision, DecisionKind};
use crate::events::Event;
use crate::state::GameState;
use crate::take_back;

/// One answer of the spell or ability being announced, for the seat that announces it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
pub struct AnnouncedStep {
    /// The `n` of `Answer::Back(n)` that asks this step again; left out when there is no way back to it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub back: Option<u32>,
    /// What was chosen.
    pub chose: StepChoice,
}

/// What a step of an announcement chose, as the player reads it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
pub enum StepChoice {
    /// One of a list: the face, the way to cast, the alternative of a cost, a player, a creature type.
    Option(ChoiceOption),
    /// The optional costs paid, as their labels; empty when none is.
    Costs(Vec<String>),
    /// How many times an optional cost that may be repeated is paid.
    Times {
        /// The cost, as its label.
        cost: String,
        /// How many times.
        times: u32,
    },
    /// The modes in printed order, in the words of the card; empty words for a mode without any.
    Modes(Vec<String>),
    /// The value of X.
    X(u32),
    /// A number that is no X ("choose a number between 0 and 7").
    Number(u32),
    /// The targets of one specification; empty when none was taken.
    Targets(Vec<Target>),
    /// The share of each target.
    Shares(Vec<(Target, u32)>),
    /// The counters a part of the cost removes from among several permanents.
    Counters {
        /// The counters that go.
        counters: Vec<CountersOn>,
        /// What the cost asks, in the words of the question.
        text: String,
    },
    /// The permanents and cards given up for a part of the cost.
    Cards {
        /// The objects.
        cards: Vec<ObjectId>,
        /// What is done with them, in the words of the question ("Sacrifice a creature."); empty when it has none.
        text: String,
    },
    /// The cards of one of the piles a resolving effect has the player make.
    Pile {
        /// The pile's name ("first").
        name: String,
        /// The objects in it.
        cards: Vec<ObjectId>,
    },
}

/// What begins an announcement, which the table may know: the questions after it are its player's alone.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Announcement {
    /// A play made with priority: a spell, an ability, a special action.
    Play,
    /// An attack whose cost is being paid.
    Attack,
    /// A block whose cost is being paid.
    Block,
}

/// An answer the announcement took, kept to be given again (`again.rs`) and to be shown to its player.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Given {
    /// The answer.
    pub(super) answer: Answer,
    /// The seat whose question it answered.
    by: PlayerId,
    /// What it chose, for the line of steps.
    chose: Option<StepChoice>,
    /// The length of the log when it was given.
    at: usize,
    /// The position of the random generator when it was given.
    rng: u64,
    /// How many choices the game had made at random for the announcement when it was given.
    drawn: u32,
}

impl Given {
    /// Keeps `later`'s time of being given: an answer given again was decided when it was first given.
    pub(super) const fn first_given(mut self, first: &Given) -> Given {
        self.at = first.at;
        self.rng = first.rng;
        self
    }
}

impl Pending {
    /// The record of `answer` to `decision`, the question the announcement asks now, given when the log had `at` events
    /// and the random generator stood at `rng`.
    pub(crate) fn given(&self, decision: &Decision, answer: Answer, at: usize, rng: u64) -> Given {
        Given {
            by: decision.player,
            chose: self.chosen(&decision.kind, &answer),
            answer,
            at,
            rng,
            drawn: self.drawn(),
        }
    }

    /// How many choices the game has made at random for this announcement; the event that ends it spends their draws.
    fn drawn(&self) -> u32 {
        u32::from(self.choices.random_modes) + u32::from(self.choices.random_targets)
    }

    /// How many answers the announcement took.
    pub(crate) fn taken(&self) -> usize {
        self.answers.len()
    }

    /// What `answer` to `kind` chose, in the words of the question; `None` for an answer that is no step.
    fn chosen(&self, kind: &DecisionKind, answer: &Answer) -> Option<StepChoice> {
        Some(match (kind, answer) {
            (DecisionKind::ChooseOption(options), Answer::ChooseOption(OptionChoice(at))) => {
                StepChoice::Option(options.options.get(*at)?.clone())
            }
            (DecisionKind::ChooseCosts(options), Answer::ChooseCosts(CostsChoice::Costs(paid))) => {
                StepChoice::Costs(
                    options
                        .optional
                        .iter()
                        .filter(|cost| paid.contains(&cost.index))
                        .map(|cost| cost.label.clone())
                        .collect(),
                )
            }
            (DecisionKind::ChooseMode(options), Answer::ChooseMode(ModeChoice::Modes(modes))) => {
                let mut modes = modes.clone();
                modes.sort_unstable();
                let words = |mode: usize| {
                    let option = options.modes.iter().find(|option| option.index == mode);
                    option.and_then(|option| option.label.clone())
                };
                StepChoice::Modes(
                    modes
                        .into_iter()
                        .map(|mode| words(mode).unwrap_or_default())
                        .collect(),
                )
            }
            (DecisionKind::ChooseNumber(_), Answer::ChooseNumber(NumberChoice::Number(number))) => {
                self.number(*number)
            }
            (
                DecisionKind::ChooseTargets(_),
                Answer::ChooseTargets(TargetChoice::Targets(targets)),
            ) => StepChoice::Targets(targets.clone()),
            (
                DecisionKind::DivideAmount(_),
                Answer::DivideAmount(DivideChoice::Division(shares)),
            )
            | (
                DecisionKind::ChooseTargets(_),
                Answer::ChooseTargets(TargetChoice::Shares(shares)),
            ) => StepChoice::Shares(shares.clone()),
            (DecisionKind::ChooseCards(options), Answer::ChooseCards(CardsChoice(cards))) => {
                StepChoice::Cards {
                    cards: cards.clone(),
                    text: options.text.clone(),
                }
            }
            (
                DecisionKind::RemoveCounters(options),
                Answer::RemoveCounters(CountersChoice::Removed(removed)),
            ) => StepChoice::Counters {
                counters: crate::choose::held::taken(&options.from, removed),
                text: options.text.clone(),
            },
            _ => return None,
        })
    }

    /// What the number answered to the question asked now stands for: the times a cost is paid, an X or a plain number.
    fn number(&self, number: u32) -> StepChoice {
        let needs = self.needs.as_ref();
        if self.done.asked == Some(Phase::Optional) {
            let cost = needs
                .and_then(|needs| {
                    let index = needs.repeatable().nth(self.done.repeated.unwrap_or(0))?;
                    needs.optional.get(index)
                })
                .map_or_else(String::new, |cost| cost.label.clone());
            return StepChoice::Times {
                cost,
                times: number,
            };
        }
        match needs.and_then(|needs| needs.x.as_ref()) {
            Some(XCost::R110Chosen { .. }) => StepChoice::Number(number),
            _ => StepChoice::X(number),
        }
    }

    /// Whether nothing its player could not have known came since the first of the answers from `n` on was given: no
    /// random or hidden event in `log`, no choice the game made at random, no answer of another seat.
    fn uninformed(&self, state: &GameState, log: &[Event], n: usize) -> bool {
        let Some(first) = self.answers.get(n) else {
            return true;
        };
        self.answers[n..]
            .iter()
            .all(|given| given.by == self.player)
            && first.drawn == self.drawn()
            && first.rng == state.rng_index()
            && !log
                .get(first.at..)
                .unwrap_or_default()
                .iter()
                .any(|event| take_back::informs(event, self.player))
    }

    /// The announcement with its first `n` answers given again against `state`, which asks its player the next question;
    /// `None` when there is no way back there. All of its answers ask the question of now again.
    pub(crate) fn back(&self, state: &GameState, log: &[Event], n: usize) -> Option<Pending> {
        if n > self.answers.len() || !self.uninformed(state, log, n) {
            return None;
        }
        let mut back = self.clone();
        back.answers.truncate(n);
        back.again(state);
        // What was asked before is asked again: the announcement never ends by a step back.
        match announce(state, &mut back) {
            Next::Ask(decision) if decision.player == self.player => Some(back),
            _ => None,
        }
    }

    /// The answers of its player so far, each with the way back to it when `may_back` says the question asked now
    /// allows one.
    pub(crate) fn steps(
        &self,
        state: &GameState,
        log: &[Event],
        may_back: bool,
    ) -> Vec<AnnouncedStep> {
        let own = self.answers.iter().enumerate();
        own.filter(|(_, given)| given.by == self.player)
            .filter_map(|(n, given)| {
                // In the state it was given in, an answer is always asked again.
                let back = may_back
                    && if given.at == log.len() {
                        self.uninformed(state, log, n)
                    } else {
                        self.back(state, log, n).is_some()
                    };
                Some(AnnouncedStep {
                    back: u32::try_from(n).ok().filter(|_| back),
                    chose: given.chose.clone()?,
                })
            })
            .collect()
    }

    /// What began it, for one its player may back out of; `None` for a triggered ability and a cast a resolution offers,
    /// which are on the table already.
    pub(crate) const fn announcement(&self) -> Option<Announcement> {
        match self.what {
            _ if self.granted.is_some() => None,
            What::Spell(_) | What::Ability(_) => Some(Announcement::Play),
            What::Attack(..) => Some(Announcement::Attack),
            What::Block(_) => Some(Announcement::Block),
            What::Trigger(_) => None,
        }
    }
}
