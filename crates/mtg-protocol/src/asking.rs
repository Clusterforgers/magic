//! What asks a decision: the spell or ability it belongs to, as the seat that answers may see it.
//!
//! The table shows the asking card beside the question, marks the asked clause in its rules text and places the
//! question in the run of triggers it is one of (`docs/protocol.md`, Decisions).

use std::sync::Arc;

use mtg_cards::CardIdentity;
use mtg_cards::ability::Ability;
use mtg_cards::compile::{AskedPlace, asked_clause, mode_line};
use mtg_cards::effect::Effect;
use mtg_core::ids::{ObjectId, PlayerId};
use mtg_engine::choose::{TargetOptions, spec_words};
use mtg_engine::resolve::{AsOne, AskedAt, AskedPart, as_one, asked_at, stack_rules};
use mtg_engine::state::GameState;
use mtg_engine::triggers::{effect_words, public_cause};
use mtg_engine::zones::Zone;
use mtg_engine::{AnnouncedStep, Decision, DecisionKind, Engine};
use serde::{Deserialize, Serialize};
use ts_rs::TS;

use crate::view::ObjectView;
use crate::wording_memo::rules_words_of;

/// The spell or ability a decision belongs to, for the seat that answers.
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize, TS)]
pub struct AskingView {
    /// The spell or ability on the stack that asks; left out when what asks is not on the stack (a cost being paid for
    /// an ability, a trigger whose targets are chosen as it goes on the stack).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub stack: Option<ObjectId>,
    /// Whether that spell or ability is resolving now; false while it is being cast or put on the stack.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    #[ts(as = "Option<bool>", optional)]
    pub resolving: bool,
    /// The card it comes from (the spell itself, the source of an ability) while the viewer sees that object; left out
    /// once the source has left its zone or is hidden.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub source: Option<ObjectId>,
    /// The name of the source as the viewer reads it, kept after the source has left; empty while it is hidden.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    #[ts(as = "Option<String>", optional)]
    pub name: String,
    /// The printed card of the source as last seen, for its picture once the source has left its zone; left out while
    /// `source` is set, for a source with no printed card (a token) and while the source is hidden.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub identity: Option<CardIdentity>,
    /// The index of the asking ability among the rules of its source; left out for a spell.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub ability: Option<usize>,
    /// The rules text of the asking spell or ability in the card writer's words, its card's name for `~`; left out for
    /// rules the writer cannot word and while the source is hidden.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub text: Option<String>,
    /// The clause of `text` the decision asks about, as the first and one past the last UTF-16 code unit: the effect the
    /// resolution stands at or the modes chosen (`mtg_engine::resolve::asked_at`), else the "you may" or the target's
    /// words of the question; left out when no clause is found.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub clause: Option<(u32, u32)>,
    /// Whether the question is not in the words of the source (`YesNoOptions::foreign`): a rule of the game asks it,
    /// such as a commander's return to the command zone (CR 903.9), or another object's effect does. Nothing of the
    /// source's text is marked, here or by the table.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    #[ts(as = "Option<bool>", optional)]
    pub foreign: bool,
    /// What triggered the asking ability, while every player sees that object.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub cause: Option<AskingCause>,
    /// The run of triggered abilities the asking one went on the stack with, when there are two or more.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub run: Option<RunView>,
    /// The questions that belong to the one asked and are answered with it (`Answer::AsOne`): the types of several mana
    /// added at once, or the same choice about each of several cards. Left out for a question that stands alone.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub as_one: Option<AsOne>,
    /// What the seat answered so far to the spell or ability it is announcing, in order, each with the `n` of
    /// `Answer::Back` that asks it again; left out while there is none and at any other decision. No other seat is
    /// told of a step.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    #[ts(as = "Option<Vec<AnnouncedStep>>", optional)]
    pub steps: Vec<AnnouncedStep>,
}

/// The object whose event triggered an ability.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct AskingCause {
    /// The object: the creature that entered, the spell that was cast.
    pub object: ObjectId,
    /// Its name as the viewer reads it.
    pub name: String,
    /// Whether the event is the object entering the battlefield.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    #[ts(as = "Option<bool>", optional)]
    pub entered: bool,
}

/// Triggered abilities one player put on the stack together, in the order they resolve.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct RunView {
    /// Tells this run from the others on the stack.
    pub id: u32,
    /// The place of the asking ability among `entries`, from 1.
    pub index: u32,
    /// Every ability of the run, the first to resolve first.
    pub entries: Vec<RunEntryView>,
}

/// One triggered ability of a run.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct RunEntryView {
    /// Its object on the stack; left out once it has resolved or left the stack.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub object: Option<ObjectId>,
    /// Its source while the viewer sees that object.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub source: Option<ObjectId>,
    /// The name of its source as the viewer reads it; empty while hidden.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    #[ts(as = "Option<String>", optional)]
    pub name: String,
    /// What it does in the words of its card, without the event it waits for; left out once it is gone, for an ability
    /// the writer cannot word and while the source is hidden.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub text: Option<String>,
    /// Whether it has resolved or left the stack.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    #[ts(as = "Option<bool>", optional)]
    pub done: bool,
}

/// The object a decision names as what asks, and the question in the card's words where the decision carries one.
fn asked(kind: &DecisionKind) -> Option<(ObjectId, Question<'_>)> {
    Some(match kind {
        DecisionKind::YesNo(options) if options.foreign => (options.source, Question::None),
        DecisionKind::YesNo(options) => (options.source, Question::May(&options.text)),
        DecisionKind::ChooseTargets(options) => (options.source, Question::Target(options)),
        DecisionKind::PayMana(options) => (options.spell, Question::None),
        DecisionKind::ChooseMode(options) => (options.source, Question::None),
        DecisionKind::ChooseNumber(options) => (options.source, Question::None),
        DecisionKind::ChooseName(options) => (options.source, Question::None),
        DecisionKind::DivideAmount(options) => (options.source, Question::None),
        DecisionKind::ChooseCards(options) => (options.source, Question::None),
        DecisionKind::OrderCards(options) => (options.source, Question::None),
        DecisionKind::Scry(options) => (options.source, Question::None),
        DecisionKind::ChooseOption(options) => (options.source, Question::None),
        DecisionKind::ChooseCosts(options) => (options.source, Question::None),
        DecisionKind::R706ChooseDice(options) => (options.source?, Question::None),
        _ => return None,
    })
}

/// What a decision asks, for finding its clause in the rules text.
#[derive(Clone, Copy)]
enum Question<'a> {
    /// Nothing to look for.
    None,
    /// A "you may": the question in the card's words ("Pay {1}?").
    May(&'a str),
    /// A target specification: its words ("target creature you control") at its place among the targets.
    Target(&'a TargetOptions),
}

impl AskingView {
    /// What asks `decision`, a decision `engine` waits on, as the seat that answers it may see it: [`of`](AskingView::of)
    /// with the steps of the announcement when it is the engine's own decision.
    pub fn asked_by(engine: &Engine, decision: &Decision) -> Option<AskingView> {
        let mut view = Self::of(engine.state(), decision.player, decision)?;
        if engine.decision() == Some(decision) {
            view.steps = engine.announced_steps(decision.player);
        }
        Some(view)
    }

    /// What asks `decision`, as `viewer` may see it; `None` for a decision no spell or ability asks (priority, combat,
    /// the opening hand).
    pub fn of(state: &GameState, viewer: PlayerId, decision: &Decision) -> Option<AskingView> {
        let mut view = Self::named(state, viewer, decision)?;
        if matches!(&decision.kind, DecisionKind::YesNo(options) if options.foreign) {
            view.foreign = true;
            view.clause = None;
        }
        view.as_one = as_one(state, decision);
        Some(view)
    }

    /// What asks `decision` by the object it names, its clause found in that object's words.
    fn named(state: &GameState, viewer: PlayerId, decision: &Decision) -> Option<AskingView> {
        let (named, question) = asked(&decision.kind)?;
        let stack = asking_stack_object(state, named);
        let Some(stack) = stack else {
            // Not on the stack: the named object itself, while the viewer sees it.
            let view = ObjectView::of(state, viewer, named)?;
            // A card being cast off the battlefield reads as the spell it becomes.
            let (text, clause) = state
                .object(named)
                .filter(|object| object.ability().is_none() && object.zone() != Zone::Battlefield)
                .map_or_default(|_| {
                    spell_words(state, named, &decision.kind, &view.name, question)
                });
            return Some(AskingView {
                source: Some(named),
                name: view.name,
                text,
                clause,
                ..AskingView::default()
            });
        };
        let object = state.object(stack)?;
        let view = ObjectView::of(state, viewer, stack)?;
        let resolving = state
            .resolving()
            .is_some_and(|running| running.object() == stack);
        let asked = asked_at(state, stack, &decision.kind);
        let Some(ability) = object.ability() else {
            let (text, clause) = spell_words(state, stack, &decision.kind, &view.name, question);
            return Some(AskingView {
                stack: Some(stack),
                resolving,
                source: Some(stack),
                name: view.name,
                text,
                clause,
                ..AskingView::default()
            });
        };
        let source = ability.source();
        let seen = state
            .object(source.id)
            .filter(|found| found.counter() == source.counter)
            .and_then(|_| ObjectView::of(state, viewer, source.id));
        // An ability keeps its source's card, so the card the source last was shows once the source has left.
        let identity = object
            .card()
            .identity
            .clone()
            .filter(|_| seen.is_none() && !view.name.is_empty());
        let text = view.rules_text;
        let marked = text.as_deref().and_then(|text| {
            marked(
                text,
                asked.as_ref(),
                Some(ability.rules()),
                &view.name,
                question,
            )
        });
        let cause = ability.cause().and_then(|cause| {
            let object = public_cause(state, cause)?;
            let name = ObjectView::of(state, viewer, object)?.name;
            Some(AskingCause {
                object,
                name,
                entered: text.as_deref().is_some_and(waits_for_entering),
            })
        });
        Some(AskingView {
            stack: Some(stack),
            resolving,
            source: seen.map(|seen| seen.id),
            name: view.name,
            identity,
            ability: Some(ability.index()),
            text,
            clause: marked,
            cause,
            run: run_of(state, viewer, stack),
            foreign: false,
            as_one: None,
            steps: Vec::new(),
        })
    }
}

/// The spell or ability on the stack that asks about `named`: the one resolving when it is `named` or comes from it,
/// else `named` itself while it is on the stack.
fn asking_stack_object(state: &GameState, named: ObjectId) -> Option<ObjectId> {
    let on_stack = |id: ObjectId| {
        state
            .object(id)
            .filter(|object| object.zone() == Zone::Stack)
    };
    if let Some(resolving) = state
        .resolving()
        .and_then(|running| on_stack(running.object()))
    {
        let from = resolving.ability().map(|ability| ability.source().id);
        if resolving.id() == named || from == Some(named) {
            return Some(resolving.id());
        }
    }
    on_stack(named).map(mtg_engine::object::GameObject::id)
}

/// Whether the event a triggered ability's text waits for is something entering the battlefield.
fn waits_for_entering(text: &str) -> bool {
    text.split(", ")
        .next()
        .is_some_and(|event| event.contains(" enters"))
}

/// The words of the spell `id` runs, its name `name` for `~`, and the clause `kind` asks about; nothing while the viewer
/// does not see its name or the writer cannot word it.
fn spell_words(
    state: &GameState,
    id: ObjectId,
    kind: &DecisionKind,
    name: &str,
    question: Question<'_>,
) -> (Option<String>, Option<(u32, u32)>) {
    let asked = asked_at(state, id, kind);
    let rules = asked
        .as_ref()
        .map(|asked| Arc::clone(&asked.rules))
        .or_else(|| stack_rules(state, id))
        .filter(|_| !name.is_empty());
    let text = rules
        .as_deref()
        .and_then(rules_words_of)
        .map(|words| words.replace('~', name));
    let clause = text
        .as_deref()
        .and_then(|text| marked(text, asked.as_ref(), rules.as_deref(), name, question));
    (text, clause)
}

/// The clause of `text` (the words of the asking rules `rules`, `name` for `~`) the decision asks about, in UTF-16 code
/// units: a target's own words at its place, else the place the engine asks at, else the words of the question.
fn marked(
    text: &str,
    asked: Option<&AskedAt>,
    rules: Option<&Ability>,
    name: &str,
    question: Question<'_>,
) -> Option<(u32, u32)> {
    if let Question::Target(options) = question
        && let Some((start, end)) = target_words(text, rules, options)
    {
        return utf16_span(text, start, end);
    }
    let placed = asked.and_then(|asked| {
        let place = match &asked.part {
            AskedPart::Modes(path) => AskedPlace::Modes(path),
            AskedPart::Effect(path) => AskedPlace::Effect(path),
        };
        asked_clause(&asked.rules, place, name, text)
    });
    match placed {
        Some(span) => utf16_span(text, span.start, span.end),
        None => clause_of(text, question),
    }
}

/// The byte span `start..end` of `text` in UTF-16 code units.
fn utf16_span(text: &str, start: usize, end: usize) -> Option<(u32, u32)> {
    let units = |to: usize| u32::try_from(text.get(..to)?.encode_utf16().count()).ok();
    Some((units(start)?, units(end)?))
}

/// The run `stack` is one of, when it holds two or more abilities.
fn run_of(state: &GameState, viewer: PlayerId, stack: ObjectId) -> Option<RunView> {
    let run = state.trigger_run_of(stack)?;
    let members: Vec<_> = run.resolving_order().collect();
    if members.len() < 2 {
        return None;
    }
    let index = members.iter().position(|member| member.object == stack)?;
    let entries = members
        .iter()
        .map(|member| {
            let waiting = state
                .object(member.object)
                .filter(|object| object.zone() == Zone::Stack);
            let source = state
                .object(member.source.id)
                .filter(|found| found.counter() == member.source.counter)
                .and_then(|_| ObjectView::of(state, viewer, member.source.id));
            match waiting
                .and_then(|object| Some((object, ObjectView::of(state, viewer, object.id())?)))
            {
                Some((object, view)) => {
                    let text = object
                        .ability()
                        .filter(|_| !view.name.is_empty())
                        .map(|ability| effect_of(ability.rules(), &view.name))
                        .filter(|text| !text.is_empty());
                    RunEntryView {
                        object: Some(member.object),
                        source: source.map(|source| source.id),
                        name: view.name,
                        text,
                        done: false,
                    }
                }
                None => RunEntryView {
                    object: None,
                    name: source.as_ref().map_or_default(|source| source.name.clone()),
                    source: source.map(|source| source.id),
                    text: None,
                    done: true,
                },
            }
        })
        .collect();
    Some(RunView {
        id: run.id(),
        index: u32::try_from(index + 1).unwrap_or(u32::MAX),
        entries,
    })
}

/// What `rules` does in the card's words, the source by `name`.
fn effect_of(rules: &Ability, name: &str) -> String {
    effect_words(rules, name)
}

/// The sentences that carry on a "you may": what happens if the player does or does not.
const FOLLOW_UPS: [&str; 6] = [
    "If you do,",
    "If you don't,",
    "If you can't,",
    "When you do,",
    "If they do,",
    "If they don't,",
];

/// The clause of `text` that `question` asks about, in UTF-16 code units.
fn clause_of(text: &str, question: Question<'_>) -> Option<(u32, u32)> {
    let lower = text.to_ascii_lowercase();
    let (start, end) = match question {
        Question::None => return None,
        Question::Target(options) => {
            let words = options.wording.trim().to_ascii_lowercase();
            let at = phrase_at(&lower, &words, 0..lower.len())?;
            (at, at + words.len())
        }
        Question::May(asked) => {
            const MAY: &str = "you may ";
            let stem = asked.trim().trim_end_matches('?').to_ascii_lowercase();
            let found = (!stem.is_empty())
                .then(|| lower.find(&stem))
                .flatten()
                .map(|at| {
                    if lower[..at].ends_with(MAY) {
                        at - MAY.len()
                    } else {
                        at
                    }
                });
            // A question in other words marks the text's one "you may"; of two or more, none.
            let only_may = || {
                let mut mays = lower.match_indices(MAY).map(|(at, _)| at);
                mays.next().filter(|_| mays.next().is_none())
            };
            let start = found.or_else(only_may)?;
            let mut end = sentence_end(text, start);
            // "If you do, draw a card." belongs to the question it follows.
            while let Some(rest) = text.get(end..).map(str::trim_start)
                && FOLLOW_UPS.iter().any(|lead| rest.starts_with(lead))
            {
                end = sentence_end(text, text.len() - rest.len());
            }
            (start, end)
        }
    };
    utf16_span(text, start, end)
}

/// The words of the target specification `options` asks for in `text` (the words of `rules`), in bytes: the line of its
/// mode, and in it the specifications' words in their order, so that two specifications worded alike ("Target creature
/// you control fights target creature you don't control") each mark their own.
fn target_words(
    text: &str,
    rules: Option<&Ability>,
    options: &TargetOptions,
) -> Option<(usize, usize)> {
    let lower = text.to_ascii_lowercase();
    let (range, specs, index) = match options.mode {
        Some((mode, index)) => {
            let (mode, index) = (usize::from(mode), usize::from(index));
            let [Effect::Modal { modes, .. }] = rules?.effects() else {
                return None;
            };
            let range = mode_line(text, mode).unwrap_or(0..text.len());
            (range, &modes.get(mode)?.targets[..], index)
        }
        None => (
            0..text.len(),
            rules.map_or(&[][..], Ability::targets),
            options.spec,
        ),
    };
    let asked = options.wording.trim().to_ascii_lowercase();
    let mut from = range.start;
    for spec in specs.iter().take(index) {
        let words = spec_words(spec).to_ascii_lowercase();
        if let Some(at) = phrase_at(&lower, &words, from..range.end) {
            from = at + words.len();
        }
    }
    let at = phrase_at(&lower, &asked, from..range.end)
        .or_else(|| phrase_at(&lower, &asked, range.clone()))?;
    Some((at, at + asked.len()))
}

/// Where `words` first stand in `lower` within `range` as whole words, in bytes.
fn phrase_at(lower: &str, words: &str, range: std::ops::Range<usize>) -> Option<usize> {
    if words.is_empty() {
        return None;
    }
    let part = lower.get(range.clone())?;
    let edge = |c: Option<char>| !c.is_some_and(char::is_alphanumeric);
    part.match_indices(words)
        .map(|(at, _)| range.start + at)
        .find(|&at| {
            edge(lower[..at].chars().next_back()) && edge(lower[at + words.len()..].chars().next())
        })
}

/// One past the period that ends the sentence `from` lies in; the end of `text` when it has none.
fn sentence_end(text: &str, from: usize) -> usize {
    text.get(from..)
        .and_then(|rest| rest.find(". ").map(|at| from + at + 1))
        .unwrap_or(text.len())
}

#[cfg(test)]
mod tests {
    //! Goal: the asked clause of a rules text is the "you may" sentence the question names with the sentences that
    //! depend on it, or the words of a target, as UTF-16 offsets; a text without the clause marks nothing.
    use rstest::rstest;

    use super::*;

    fn marked(text: &str, question: Question<'_>) -> Option<String> {
        let (start, end) = clause_of(text, question)?;
        let units: Vec<u16> = text.encode_utf16().collect();
        String::from_utf16(&units[start as usize..end as usize]).ok()
    }

    #[rstest]
    #[case::pay_then_if_you_do(
        "Whenever another creature you control with power 2 or less enters, you may pay {1}. If you do, draw a card.",
        "Pay {1}?",
        Some("you may pay {1}. If you do, draw a card.")
    )]
    #[case::a_plain_may(
        "Whenever another creature enters, you may gain 1 life.",
        "Gain 1 life?",
        Some("you may gain 1 life.")
    )]
    #[case::the_second_may_of_two(
        "When Seer enters, you may draw a card. Then you may discard a card. If you do, gain 2 life.",
        "Discard a card?",
        Some("you may discard a card. If you do, gain 2 life.")
    )]
    #[case::a_question_in_other_words_marks_the_first_may(
        "When Seer enters, you may put a +1/+1 counter on it. Draw a card.",
        "Grow?",
        Some("you may put a +1/+1 counter on it.")
    )]
    #[case::a_question_in_other_words_marks_none_of_two_mays(
        "When Seer enters, you may draw a card. Then you may discard a card.",
        "Grow?",
        None
    )]
    #[case::no_question_marks_the_first_may(
        "At the beginning of your upkeep, you may scry 1.",
        "",
        Some("you may scry 1.")
    )]
    #[case::offsets_count_utf16_units(
        "Choose one — you may draw a card.",
        "Draw a card?",
        Some("you may draw a card.")
    )]
    #[case::nothing_to_mark("When Seer enters, draw a card.", "Draw a card?", Some("draw a card."))]
    #[case::no_clause("When Seer enters, each player loses 1 life.", "Pay {2}?", None)]
    fn a_may_marks_its_sentence_and_what_depends_on_it(
        #[case] text: &str,
        #[case] question: &str,
        #[case] clause: Option<&str>,
    ) {
        assert_eq!(marked(text, Question::May(question)).as_deref(), clause);
    }

    /// A creature you control, then any creature.
    const FIGHT: &str = r#"{"Spell":{"targets":[
        {"what":{"Object":[{"Type":"Creature"},{"ControlledBy":"You"}]}},
        {"what":{"Object":[{"Type":"Creature"}]}}
    ],"effects":[]}}"#;

    /// A bounce of a creature you control, or a creature destroyed.
    const CHARM: &str = r#"{"Spell":{"effects":[{"Modal":{"choose":{"min":1,"max":1},"modes":[
        {"targets":[{"what":{"Object":[{"Type":"Creature"},{"ControlledBy":"You"}]}}],"effects":[]},
        {"targets":[{"what":{"Object":[{"Type":"Creature"}]}}],"effects":[]}
    ]}}]}}"#;

    /// The words of the target `spec` (of the mode `mode`, as its `index`) of `rules` that `text` marks.
    fn target_marked(
        text: &str,
        rules: &str,
        spec: usize,
        mode: Option<(u16, u16)>,
    ) -> Option<(u32, String)> {
        let place = mode.map(|(mode, index)| (usize::from(mode), usize::from(index)));
        let rules: Ability = serde_json::from_str(rules).expect("rules");
        let specs = match (place, rules.effects()) {
            (Some((mode, _)), [Effect::Modal { modes, .. }]) => modes[mode].targets.clone(),
            _ => rules.targets().to_vec(),
        };
        let index = place.map_or(spec, |(_, index)| index);
        let options = TargetOptions {
            source: ObjectId(1),
            spec,
            legal: Vec::new(),
            min: 1,
            max: 1,
            can_cancel: false,
            wording: spec_words(&specs[index]),
            triggered: false,
            apart: Vec::new(),
            together: None,
            total: None,
            paid: Box::default(),
            mode,
            divide: None,
        };
        let (start, end) =
            super::marked(text, None, Some(&rules), "Seer", Question::Target(&options))?;
        let units: Vec<u16> = text.encode_utf16().collect();
        Some((
            start,
            String::from_utf16(&units[start as usize..end as usize]).ok()?,
        ))
    }

    #[rstest]
    #[case::the_first_of_two_alike(
        "Target creature you control fights target creature you don't control.",
        FIGHT,
        0,
        None,
        "Target creature you control",
        0
    )]
    #[case::the_second_of_two_alike(
        "Target creature you control fights target creature you don't control.",
        FIGHT,
        1,
        None,
        "target creature",
        35
    )]
    #[case::the_second_after_mana_symbols(
        "{T}, Pay {B/P}: Target creature you control fights another target creature.",
        FIGHT,
        1,
        None,
        "target creature",
        59
    )]
    #[case::in_the_first_mode(
        "Choose one —\n• Return target creature you control to its owner's hand.\n• Destroy target creature.",
        CHARM,
        0,
        Some((0, 0)),
        "target creature you control",
        22
    )]
    #[case::in_the_second_mode_alone(
        "Choose one —\n• Return target creature you control to its owner's hand.\n• Destroy target creature.",
        CHARM,
        0,
        Some((1, 0)),
        "target creature",
        81
    )]
    fn a_target_marks_its_own_words_at_its_place(
        #[case] text: &str,
        #[case] rules: &str,
        #[case] spec: usize,
        #[case] mode: Option<(u16, u16)>,
        #[case] words: &str,
        #[case] start: u32,
    ) {
        assert_eq!(
            target_marked(text, rules, spec, mode),
            Some((start, words.to_owned()))
        );
    }

    #[test]
    fn a_decision_without_a_question_marks_nothing() {
        assert_eq!(clause_of("You may draw a card.", Question::None), None);
    }

    #[rstest]
    #[case::enters(
        "Whenever another creature you control enters, you may gain 1 life.",
        true
    )]
    #[case::dies("Whenever a creature dies, target player enters the dungeon.", false)]
    #[case::upkeep("At the beginning of your upkeep, draw a card.", false)]
    fn the_event_is_an_entering_only_before_the_first_comma(
        #[case] text: &str,
        #[case] entered: bool,
    ) {
        assert_eq!(waits_for_entering(text), entered);
    }
}
