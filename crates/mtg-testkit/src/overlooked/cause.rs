//! Why a bot did not play a better move: it was in no list the bot compares, it was compared and judged lower, or a rule,
//! a margin or the clock dropped it.

use mtg_core::ids::PlayerId;
use mtg_engine::choose::TargetChoice;
use mtg_engine::decision::{Answer, DecisionKind, PriorityAction};
use mtg_engine::{Decision, Engine};

use super::judge::redealt;
use super::wide::key;
use crate::brain::priority::{Window, plays, window};
use crate::brain::seen::Seen;
use crate::brain::targets::rank_targets;
use crate::brain::{Horizon, Search, Settings, combat};

/// Why a better move was not played.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Cause {
    /// A: in no list any level compares.
    NeverOffered,
    /// B: compared, and what it brings is in no term of the evaluation or beyond the horizon.
    JudgedLower,
    /// C: dropped by a rule, a margin or the clock.
    Cut(&'static str),
}

impl Cause {
    /// Its letter in the lists of gaps.
    pub const fn letter(self) -> char {
        match self {
            Cause::NeverOffered => 'A',
            Cause::JudgedLower => 'B',
            Cause::Cut(_) => 'C',
        }
    }

    /// Why, in words.
    pub const fn words(self) -> &'static str {
        match self {
            Cause::NeverOffered => "in no list",
            Cause::JudgedLower => "judged lower",
            Cause::Cut(why) => why,
        }
    }
}

/// The worlds the evaluation's opinion is averaged over.
const OPINIONS: usize = 6;

/// What the bots' evaluation says `better` gains over `chosen`: once the stack has settled, and after the combat of the
/// next turn, on average over a few redealt worlds; `None` where neither could be simulated.
pub fn opinion(
    engine: &Engine,
    seat: PlayerId,
    chosen: &Answer,
    better: &Answer,
    seed: u64,
) -> [Option<f64>; 2] {
    [Horizon::Settle, Horizon::NextTurn].map(|horizon| {
        let gains: Vec<f64> = (0..OPINIONS)
            .filter_map(|world| {
                let table = redealt(engine, seat, seed, world);
                let score = |answer: &Answer| {
                    let settings = Settings {
                        lookahead: horizon == Horizon::NextTurn,
                        fair: horizon == Horizon::NextTurn,
                        ..Settings::NORMAL.untimed()
                    };
                    Search::new(seat, settings, seed).outcome(&table, answer.clone(), horizon)
                };
                Some(score(better)?.score - score(chosen)?.score)
            })
            .collect();
        (!gains.is_empty()).then(|| gains.iter().sum::<f64>() / super::judge::count(gains.len()))
    })
}

/// What a play must gain by the evaluation for a pass in its place to have another reason: the margin of the policy.
const MARGIN: f64 = 0.25;

/// Why `better` was not played: `tried` are the answers the bot simulated, `gains` the [`opinion`] of its evaluation.
pub fn cause(
    engine: &Engine,
    decision: &Decision,
    better: &Answer,
    tried: &[Answer],
    gains: [Option<f64>; 2],
) -> Cause {
    let state = engine.state();
    let wanted = key(state, better);
    if tried.iter().any(|answer| key(state, answer) == wanted) {
        return if gains[0].is_some_and(|gain| gain > MARGIN) && gains[1].is_none_or(|g| g > MARGIN)
        {
            Cause::Cut("a margin or a cost over a better score")
        } else {
            Cause::JudgedLower
        };
    }
    let seen = Seen::new(state, decision.player);
    match (&decision.kind, better) {
        (DecisionKind::Priority(_), Answer::Priority(PriorityAction::Pass)) => {
            // Passing on an empty stack is the table as it stands, which no simulation has to find.
            Cause::JudgedLower
        }
        (DecisionKind::Priority(options), Answer::Priority(play)) => {
            let known = matches!(
                play,
                PriorityAction::PlayLand(_)
                    | PriorityAction::CastSpell(_)
                    | PriorityAction::Activate(_)
                    | PriorityAction::TurnFaceUp(_)
                    | PriorityAction::UnlockDoor(..)
                    | PriorityAction::BringCompanion
            );
            let window = window(&seen);
            match () {
                () if !known => Cause::NeverOffered,
                () if window == Window::Idle => Cause::Cut("the window counts as idle"),
                () if window == Window::Main && !options.playable_lands.is_empty() => {
                    Cause::Cut("a land goes first")
                }
                () if !plays(&seen, options).contains(play) => Cause::Cut("a filter of the plays"),
                () => Cause::Cut("the budget, or made before this turn"),
            }
        }
        (DecisionKind::DeclareAttackers(options), Answer::DeclareAttackers(_)) => {
            let listed = combat::attack_candidates(&seen, options);
            let mut listed = listed.into_iter().map(Answer::DeclareAttackers);
            if listed.any(|answer| key(state, &answer) == wanted) {
                Cause::Cut("the level compares no attacks")
            } else {
                Cause::NeverOffered
            }
        }
        (DecisionKind::DeclareBlockers(options), Answer::DeclareBlockers(_)) => {
            let listed = combat::block_candidates(engine, decision.player, options, 500);
            let mut listed = listed.into_iter().map(Answer::DeclareBlockers);
            if listed.any(|answer| key(state, &answer) == wanted) {
                Cause::Cut("the level compares blocks by forecast alone")
            } else {
                Cause::NeverOffered
            }
        }
        (
            DecisionKind::ChooseTargets(options),
            Answer::ChooseTargets(TargetChoice::Targets(targets)),
        ) => {
            let ranked = rank_targets(&seen, options);
            match () {
                () if targets.len() != 1 => Cause::NeverOffered,
                () if targets.iter().all(|target| ranked.contains(target)) => {
                    Cause::Cut("ranked behind the targets tried")
                }
                () => Cause::Cut("the aim keeps it out"),
            }
        }
        _ => Cause::NeverOffered,
    }
}
