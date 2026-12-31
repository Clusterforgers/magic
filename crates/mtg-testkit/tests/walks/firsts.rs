//! Goal: no choice a player is offered while a spell is cast or an ability activated ends it: each mode, target, X, way, cost and card offered leads to at least one finished announcement (CR 601.2b, 601.2c, 602.2b).

use std::sync::Arc;

use mtg_cards::CardDefinition;
use mtg_core::ids::{ObjectId, PlayerId};
use mtg_engine::Engine;
use mtg_engine::choose::{
    CardsChoice, CostsChoice, ModeChoice, NumberChoice, OptionChoice, Target, TargetChoice,
};
use mtg_engine::decision::{Answer, DecisionKind};
use mtg_testkit::offers::{leads_on, plays};
use rstest::rstest;

use crate::boards::{Board, deal};
use crate::offered::about;
use crate::pool::{PARTS, part, report};

/// Questions of one announcement whose choices are all tried, one after the other.
const DEPTH: usize = 5;

/// Ways to answer the rest before a choice counts as one that ends the announcement.
const PATIENCE: u64 = 400;

/// First choices of a question followed on the way to one for cards.
const FOLLOWED: usize = 3;

/// Values of a number tried: the least ones and the greatest.
const NUMBERS: u32 = 6;

/// How many sets of others are named beside one choice.
const WAYS: usize = 40;

/// How many cards more than the least are named beside one that a total asks company for.
const MORE: u32 = 4;

/// The boards the announcements are walked on.
const BOARDS: [Board; 6] = [
    Board::Creatures,
    Board::Artifacts,
    Board::Graveyard,
    Board::Stack,
    Board::Poor(4),
    Board::Few,
];

/// One thing a question offers, and the answers that take it: with others beside it where the question asks for several.
struct Choice {
    said: String,
    answers: Vec<Answer>,
}

/// `one` with `others` up to `least` of them, in a few ways.
fn filled<T: Copy + PartialEq>(one: T, others: &[T], least: usize) -> Vec<Vec<T>> {
    let rest: Vec<T> = others
        .iter()
        .copied()
        .filter(|other| *other != one)
        .collect();
    let more = least.saturating_sub(1);
    if more == 0 {
        return vec![vec![one]];
    }
    (0..rest.len().max(1))
        .take(WAYS)
        .map(|from| {
            let ring = rest.iter().cycle().skip(from).take(more.min(rest.len()));
            std::iter::once(one).chain(ring.copied()).collect()
        })
        .collect()
}

/// What tells an object from its twins: its card, whose it is, where it lies and whether it is tapped.
fn looks(engine: &Engine, id: ObjectId) -> String {
    engine.state().object(id).map_or_default(|object| {
        let tapped = object
            .permanent()
            .is_some_and(mtg_engine::object::PermanentState::tapped);
        format!(
            "{} of {:?} in {:?}{}",
            object.card().name,
            object.controller(),
            object.zone(),
            if tapped { ", tapped" } else { "" }
        )
    })
}

/// The choices of the question `engine` waits for, twins once; none for a payment and for what is no announcement.
fn choices(engine: &Engine, player: PlayerId) -> Vec<Choice> {
    // What another player chooses may end it (the one asked to assist).
    let Some(decision) = engine.decision().filter(|asked| asked.player == player) else {
        return Vec::new();
    };
    let mut made: Vec<Choice> = match &decision.kind {
        DecisionKind::ChooseTargets(options) => {
            let least = options.min as usize;
            (options.legal.iter())
                .map(|target| Choice {
                    said: match target {
                        Target::Player(player) => format!("target {player:?}"),
                        Target::Object(object) => format!("target {}", looks(engine, object.id)),
                    },
                    answers: filled(*target, &options.legal, least)
                        .into_iter()
                        .map(|targets| Answer::ChooseTargets(TargetChoice::Targets(targets)))
                        .collect(),
                })
                .collect()
        }
        DecisionKind::ChooseMode(options) => {
            let every: Vec<usize> = options.modes.iter().map(|mode| mode.index).collect();
            let least = options.min as usize;
            every
                .iter()
                .map(|mode| Choice {
                    said: format!("mode {mode} (least {least}, most {})", options.max),
                    answers: if options.repeat {
                        vec![vec![*mode; least.max(1)]]
                    } else {
                        filled(*mode, &every, least)
                    }
                    .into_iter()
                    .map(|modes| Answer::ChooseMode(ModeChoice::Modes(modes)))
                    .collect(),
                })
                // The most modes told can be taken together by some choice of them.
                .chain(
                    (options.max > options.min.max(1) && !options.repeat).then(|| Choice {
                        said: format!("{} modes together", options.max),
                        answers: (0..1_u32 << every.len().min(10))
                            .filter(|set| set.count_ones() == options.max)
                            .map(|set| {
                                let taken = every.iter().enumerate();
                                let modes = taken
                                    .filter(|(at, _)| set & (1 << at) != 0)
                                    .map(|(_, mode)| *mode)
                                    .collect();
                                Answer::ChooseMode(ModeChoice::Modes(modes))
                            })
                            .collect(),
                    }),
                )
                .collect()
        }
        DecisionKind::ChooseNumber(options) => {
            let most = options.max.unwrap_or(options.min + NUMBERS);
            (options.min..=most)
                .filter(|number| *number < options.min + NUMBERS || *number == most)
                .filter(|number| !options.except.contains(number))
                .map(|number| Choice {
                    said: format!("number {number}"),
                    answers: vec![Answer::ChooseNumber(NumberChoice::Number(number))],
                })
                .collect()
        }
        DecisionKind::ChooseOption(options) => (0..options.options.len())
            .map(|at| Choice {
                said: format!("option {:?}", options.options[at]),
                answers: vec![Answer::ChooseOption(OptionChoice(at))],
            })
            .collect(),
        DecisionKind::ChooseCards(options) => (options.from.iter())
            .map(|card| Choice {
                said: format!("card {} for {:?}", looks(engine, *card), options.text),
                // The least that may be named with it, then one more each time: a total wants more than the count says.
                answers: (options.min.max(1)..=options.max.min(options.min.max(1) + MORE))
                    .flat_map(|count| filled(*card, &options.from, count as usize))
                    .map(|cards| Answer::ChooseCards(CardsChoice(cards)))
                    .collect(),
            })
            .collect(),
        DecisionKind::ChooseCosts(options) => {
            (options.without.is_none().then(Vec::new).into_iter())
                .chain(options.optional.iter().map(|cost| vec![cost.index]))
                .map(|costs| Choice {
                    said: format!("costs {costs:?}"),
                    answers: vec![Answer::ChooseCosts(CostsChoice::Costs(costs))],
                })
                .collect()
        }
        _ => Vec::new(),
    };
    let mut seen: Vec<String> = Vec::new();
    made.retain(|choice| {
        let fresh = !seen.contains(&choice.said);
        seen.push(choice.said.clone());
        fresh
    });
    made
}

/// Whether `answer` leads to a finished announcement once each card of the next question for cards is tried: a cost that
/// takes just the right creature is met by naming each, where chance seldom does. The first choices of at most `depth`
/// questions before it are followed.
fn leads_by_each_card(engine: &Engine, answer: &Answer, player: PlayerId, depth: usize) -> bool {
    let mut next = engine.clone();
    let mark = next.events().len();
    if next.apply(answer.clone()).is_err() || next.events().len() > mark {
        return false;
    }
    let cards = matches!(
        next.decision().map(|asked| &asked.kind),
        Some(DecisionKind::ChooseCards(_))
    );
    let offered = choices(&next, player);
    let mut answers = offered.iter().flat_map(|choice| &choice.answers);
    if cards {
        answers.any(|then| leads_on(&next, then, player, 11, 1).is_ok())
    } else {
        depth > 0
            && answers
                .take(FOLLOWED)
                .any(|then| leads_by_each_card(&next, then, player, depth - 1))
    }
}

/// The choices of the announcement `engine` is in that no way to answer the rest of it finishes, question after question.
fn ends(engine: &Engine, player: PlayerId) -> Vec<String> {
    let mut found = Vec::new();
    let mut now = engine.clone();
    for depth in 0..DEPTH {
        let mut onward: Vec<Answer> = Vec::new();
        for choice in choices(&now, player) {
            let mut why = String::new();
            let tries = |tries: u64, why: &mut String| {
                choice.answers.iter().find(|answer| {
                    leads_on(&now, answer, player, 11, tries)
                        .map_err(|ended| *why = ended)
                        .is_ok()
                })
            };
            let led = tries(1, &mut why)
                .or_else(|| tries(PATIENCE, &mut why))
                .or_else(|| {
                    let mut led = choice.answers.iter();
                    led.find(|answer| leads_by_each_card(&now, answer, player, DEPTH))
                });
            match led {
                Some(answer) => onward.push(answer.clone()),
                None => found.push(format!(
                    "question {depth}\t{}\t{}",
                    choice.said,
                    why.chars().take(900).collect::<String>()
                )),
            }
        }
        // Another choice each time, so that the walks of the boards differ.
        let Some(answer) = onward.get(depth % onward.len().max(1)) else {
            break;
        };
        let mark = now.events().len();
        if now.apply(answer.clone()).is_err() || now.events().len() > mark {
            break;
        }
    }
    found
}

/// What the plays of `card` offered on `board` ask that ends them.
fn dead_ends(board: Board, card: &Arc<CardDefinition>, walked: &mut usize) -> Vec<String> {
    let name = &card.name;
    let Ok(driver) = deal(board, card, 7) else {
        return Vec::new();
    };
    let engine = driver.engine();
    let Some((player, DecisionKind::Priority(options))) =
        engine.decision().map(|asked| (asked.player, &asked.kind))
    else {
        return Vec::new();
    };
    let ours = |id: ObjectId| {
        engine
            .state()
            .object(id)
            .is_some_and(|object| object.card().name == *name)
    };
    let mut found = Vec::new();
    for action in plays(options) {
        if !about(&action).is_some_and(ours) {
            continue;
        }
        let mut begun = engine.clone();
        let mark = begun.events().len();
        if begun.apply(Answer::Priority(action.clone())).is_err() || begun.events().len() > mark {
            continue;
        }
        *walked += 1;
        for end in ends(&begun, player) {
            found.push(format!("{name}\t{board:?}\t{action:?}\t{end}"));
        }
    }
    found
}

#[rstest]
fn every_choice_offered_leads_to_a_finished_announcement(
    #[values(0, 1, 2, 3, 4, 5, 6, 7)] tens: usize,
    #[values(0, 1, 2, 3, 4, 5)] ones: usize,
) {
    let at = tens * 6 + ones;
    assert!(at < PARTS);
    let cards = part(at);
    let mut walked = 0;
    let mut found = Vec::new();
    for card in &cards {
        for board in BOARDS {
            found.extend(dead_ends(board, card, &mut walked));
        }
    }
    eprintln!("{walked} announcements were walked");
    report("firsts", at, cards.len(), &found);
}
