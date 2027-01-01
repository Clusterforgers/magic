//! What each order of replacement effects leads to, in words for the player who chooses which applies first.
//!
//! Each effect of a question is tried first on the very events the question is about (`replace::process` changes no
//! state), and what comes out is counted: tokens, counters, damage, life, cards drawn and cards moved. The words name
//! tokens and counters, which every player sees, and never a card.
//!
//! A batch may do the same to several players and permanents at once, and each of them is asked about on its own (CR
//! 616.1): the words leave out what becomes of the others the batch happens to, but for the damage an effect of the question
//! redirects to one of them (CR 614.9), which is what the choice does.

use std::collections::BTreeMap;

use mtg_core::halt::{self, Halt};
use mtg_core::ids::{ObjectId, PlayerId};

use crate::choose::{Choice, ReplacementOptions, Target};
use crate::combat::DamageTarget;
use crate::counters::CountersChanged;
use crate::decision::DecisionKind;
use crate::events::Event;
use crate::replace::{Processed, process};
use crate::state::GameState;
use crate::wording::number_of;
use crate::zones::Zone;

/// The most times the replacement step is tried for one question; a question that needs more says no results.
const MOST_TRIED: usize = 40;

/// The work (`halt::spent`) a question's tries may take: where thousands of tokens arrive, what each choice comes to is
/// left unsaid rather than waited for.
const MOST_WORK: u64 = 100_000;

/// What a batch comes to, a sentence for each kind of thing.
type Outcome = Vec<String>;

/// What an event of a batch happens to, as far as the words of a result count it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Subject {
    /// Damage dealt to this player or permanent, or prevented.
    Damage(DamageTarget),
    /// Counters put on or removed from this player or object.
    Counters(Target),
    /// Tokens this player creates.
    Tokens(PlayerId),
    /// This object moves to another zone.
    Move(ObjectId),
}

impl Subject {
    /// What `event` happens to; `None` for an event that names its player in the words or is not counted.
    pub(crate) fn of(event: &Event) -> Option<Subject> {
        match event {
            Event::DamageDealt { target, .. } | Event::DamagePrevented { target, .. } => {
                Some(Subject::Damage(*target))
            }
            Event::CountersChanged(changed) => Some(Subject::Counters(changed.on)),
            Event::TokenCreated(token) => Some(Subject::Tokens(token.controller)),
            Event::ZoneChanged { object, .. } => Some(Subject::Move(*object)),
            _ => None,
        }
    }
}

/// The replacement step tried on one batch for one player.
struct Trial<'a> {
    state: &'a GameState,
    proposed: &'a [Event],
    others: &'a [Subject],
    /// The damage the others are dealt without the events the question is about.
    own_damage: u64,
    player: PlayerId,
    left: usize,
}

/// The damage `events` deal to `others`.
fn dealt_to(events: &[Event], others: &[Subject]) -> u64 {
    events
        .iter()
        .filter(|event| Subject::of(event).is_some_and(|subject| others.contains(&subject)))
        .map(|event| match event {
            Event::DamageDealt { amount, .. } => u64::from(*amount),
            _ => 0,
        })
        .sum()
}

/// The damage the `others` of `proposed` are dealt without the rest of the batch; as much as there can be when a question
/// of their own comes first, so that none of it counts as redirected to them.
fn own_damage(state: &GameState, proposed: &[Event], others: &[Subject]) -> u64 {
    let theirs: Vec<Event> = proposed
        .iter()
        .filter(|event| Subject::of(event).is_some_and(|subject| others.contains(&subject)))
        .cloned()
        .collect();
    if theirs.is_empty() {
        return 0;
    }
    match process(state, theirs, &[]) {
        Ok(Processed::Events(events)) => dealt_to(&events, others),
        _ => u64::MAX,
    }
}

impl Trial<'_> {
    /// Every outcome `answers` can still lead to, each once; `None` when a question other than the order of effects
    /// follows, or the tries run out.
    fn outcomes(&mut self, answers: &mut Vec<(PlayerId, Choice)>) -> Option<Vec<Outcome>> {
        self.left = self.left.checked_sub(1)?;
        match process(self.state, self.proposed.to_vec(), answers).ok()? {
            Processed::Events(events) => {
                let redirected = dealt_to(&events, self.others).saturating_sub(self.own_damage);
                Some(vec![said(&events, self.player, self.others, redirected)])
            }
            Processed::Ask { decision, .. } => {
                let DecisionKind::ChooseReplacement(options) = decision.kind else {
                    return None;
                };
                let mut found: Vec<Outcome> = Vec::new();
                for index in 0..options.candidates.len() {
                    answers.push((decision.player, Choice::Replacement(index)));
                    let after = self.outcomes(answers);
                    answers.pop();
                    for outcome in after? {
                        if !found.contains(&outcome) {
                            found.push(outcome);
                        }
                    }
                }
                Some(found)
            }
        }
    }
}

/// Fills in what `proposed` becomes with each effect of `options` applied first, `journal` being the answers before
/// this question and `player` the one who chooses. The question is about the `about` of the batch: what happens to the
/// others of it is left out.
pub(crate) fn fill(
    state: &GameState,
    (proposed, about): (&[Event], &[Subject]),
    journal: &[(PlayerId, Choice)],
    player: PlayerId,
    options: &mut ReplacementOptions,
) {
    let others: Vec<Subject> = if about.is_empty() {
        Vec::new()
    } else {
        proposed
            .iter()
            .filter_map(Subject::of)
            .filter(|subject| !about.contains(subject))
            .collect()
    };
    let mut trial = Trial {
        state,
        proposed,
        others: &others,
        own_damage: own_damage(state, proposed, &others),
        player,
        left: MOST_TRIED,
    };
    let mut answers = journal.to_vec();
    let count = options.candidates.len();
    let mut tried = || -> Vec<Option<Vec<Outcome>>> {
        let each = (0..count).map(|index| {
            answers.push((player, Choice::Replacement(index)));
            let outcomes = trial.outcomes(&mut answers);
            answers.pop();
            outcomes
        });
        each.collect()
    };
    let most = Halt::after(halt::spent() + MOST_WORK);
    let Some(found) =
        halt::caught(|| halt::until(most, || crate::priority::as_playout(&mut tried)))
    else {
        // The halt of the work around this one goes on.
        halt::check();
        return;
    };
    let every: Vec<&Outcome> = found.iter().flatten().flatten().collect();
    // What the batch comes to whichever is first says nothing about the choice, unless nothing else can be said.
    let known = found.iter().all(Option::is_some);
    let differ = every.iter().any(|outcome| Some(outcome) != every.first());
    let before = said(proposed, player, &others, 0);
    let news = |line: &String| {
        if known && differ {
            !every.iter().all(|outcome| outcome.contains(line))
        } else {
            !before.contains(line)
        }
    };
    for (candidate, outcomes) in options.candidates.iter_mut().zip(&found) {
        let mut said: Vec<String> = Vec::new();
        for outcome in outcomes.iter().flatten() {
            let lines: Vec<&str> = outcome
                .iter()
                .filter(|line| news(line))
                .map(String::as_str)
                .collect();
            let line = lines.join(" ");
            if !line.is_empty() && !said.contains(&line) {
                said.push(line);
            }
        }
        candidate.result = either(&said);
    }
}

/// The outcomes a later choice decides between as one sentence: "Put 5 or 6 +1/+1 counters." while they differ in one
/// number, else each after "or".
fn either(said: &[String]) -> String {
    let [first, rest @ ..] = said else {
        return String::new();
    };
    let words: Vec<&str> = first.split(' ').collect();
    let mut numbers: Vec<(usize, u64)> = Vec::new();
    for other in rest {
        let others: Vec<&str> = other.split(' ').collect();
        let mut apart = words
            .iter()
            .zip(&others)
            .enumerate()
            .filter(|(_, (a, b))| a != b);
        let one = apart
            .next()
            .and_then(|(at, (_, b))| Some((at, b.parse().ok()?)));
        match one.filter(|_| others.len() == words.len() && apart.next().is_none()) {
            Some(one) => numbers.push(one),
            None => return said.join(" Or: "),
        }
    }
    let Some(at) = numbers.first().map(|(at, _)| *at) else {
        return first.clone();
    };
    let Some(own) = words.get(at).and_then(|word| word.parse().ok()) else {
        return said.join(" Or: ");
    };
    if numbers.iter().any(|(other, _)| *other != at) {
        return said.join(" Or: ");
    }
    let mut all: Vec<u64> = numbers.iter().map(|(_, n)| *n).chain([own]).collect();
    all.sort_unstable();
    let all: Vec<String> = all.iter().map(u64::to_string).collect();
    let mut words: Vec<String> = words.iter().map(|word| (*word).to_owned()).collect();
    words[at] = match all.split_last() {
        Some((last, [one])) => format!("{one} or {last}"),
        Some((last, more)) => format!("{}, or {last}", more.join(", ")),
        None => String::new(),
    };
    words.join(" ")
}

/// The counters `changed` puts on or removes: "Put 2 +1/+1 counters."
pub(crate) fn counters_said(changed: &CountersChanged) -> String {
    counters(i64::from(changed.delta), changed.counter.name())
}

fn counters(delta: i64, kind: &str) -> String {
    let n = usize::try_from(delta.unsigned_abs()).unwrap_or(usize::MAX);
    let counters = number_of(n, &format!("{kind} counter"));
    if delta < 0 {
        format!("Remove {counters}.")
    } else {
        format!("Put {counters}.")
    }
}

/// What `events` do but to the `others`, a sentence for each kind of thing, for `player`, who is not named; `redirected`
/// is the damage the others are dealt in place of whom the question is about.
fn said(events: &[Event], player: PlayerId, others: &[Subject], redirected: u64) -> Vec<String> {
    let mut tokens: BTreeMap<String, usize> = BTreeMap::new();
    let mut put: BTreeMap<String, i64> = BTreeMap::new();
    let mut players: BTreeMap<(PlayerId, &str), u64> = BTreeMap::new();
    let mut moved: BTreeMap<&str, usize> = BTreeMap::new();
    let (mut damage, mut prevented) = (redirected, 0_u64);
    let counted =
        |event: &&Event| Subject::of(event).is_none_or(|subject| !others.contains(&subject));
    for event in events.iter().filter(counted) {
        match event {
            Event::TokenCreated(token) => {
                *tokens.entry(token.name.clone()).or_default() += 1;
            }
            Event::CountersChanged(changed) => {
                *put.entry(changed.counter.name().to_owned()).or_default() +=
                    i64::from(changed.delta);
            }
            Event::DamageDealt { amount, .. } => damage += u64::from(*amount),
            Event::DamagePrevented { amount, .. } => prevented += u64::from(*amount),
            Event::LifeGained { player, amount } => {
                *players.entry((*player, "gain")).or_default() += u64::from(*amount);
            }
            Event::LifeLost { player, amount } => {
                *players.entry((*player, "lose")).or_default() += u64::from(*amount);
            }
            Event::CardDrawn { player, .. } => {
                *players.entry((*player, "draw")).or_default() += 1;
            }
            Event::ZoneChanged { to, .. } => *moved.entry(place(*to)).or_default() += 1,
            _ => {}
        }
    }
    let mut lines: Vec<String> = Vec::new();
    lines.extend(
        tokens
            .iter()
            .map(|(name, n)| format!("Create {}.", number_of(*n, &format!("{name} token")))),
    );
    lines.extend(
        put.iter()
            .filter(|(_, delta)| **delta != 0)
            .map(|(kind, delta)| counters(*delta, kind)),
    );
    lines.extend((damage > 0).then(|| format!("Deal {damage} damage.")));
    lines.extend((prevented > 0).then(|| format!("Prevent {prevented} damage.")));
    lines.extend(players.iter().map(|((who, verb), n)| {
        let what = if *verb == "draw" {
            number_of(usize::try_from(*n).unwrap_or(usize::MAX), "card")
        } else {
            format!("{n} life")
        };
        if *who == player {
            let mut verb = (*verb).to_owned();
            if let Some(first) = verb.get_mut(..1) {
                first.make_ascii_uppercase();
            }
            format!("{verb} {what}.")
        } else {
            format!("Seat {} {verb}s {what}.", who.index() + 1)
        }
    }));
    lines.extend(
        moved
            .iter()
            .map(|(to, n)| format!("Put {} {to}.", number_of(*n, "card"))),
    );
    lines
}

/// Where a card goes, after "Put 1 card".
fn place(zone: Zone) -> &'static str {
    match zone {
        Zone::Library(_) => "into a library",
        Zone::Hand(_) => "into a hand",
        Zone::Battlefield | Zone::PhasedOut => "onto the battlefield",
        Zone::Graveyard(_) => "into a graveyard",
        Zone::Stack => "on the stack",
        Zone::Exile => "into exile",
        Zone::Command(_) => "into the command zone",
    }
}
