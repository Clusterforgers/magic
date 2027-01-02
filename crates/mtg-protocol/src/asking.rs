//! What asks a decision: the spell or ability it belongs to, as the seat that answers may see it.
//!
//! The table shows the asking card beside the question, marks the asked clause in its rules text and places the
//! question in the run of triggers it is one of (`docs/protocol.md`, Decisions).

use std::sync::Arc;

use mtg_cards::ability::Ability;
use mtg_cards::compile::{AskedPlace, mode_line};
use mtg_cards::effect::{Destination, Effect, branches};
use mtg_cards::frame_words::frame_words;
use mtg_cards::modify::GameRule;
use mtg_cards::read::plain_words;
use mtg_cards::refs::Ref;
use mtg_cards::{CardDefinition, CardIdentity};
use mtg_core::card::CardType;
use mtg_core::ids::{ObjectId, PlayerId};
use mtg_engine::choose::{ChoiceOption, Target, TargetOptions, spec_words};
use mtg_engine::mana_stakes::AtStake;
use mtg_engine::resolve::{
    AsOne, AskedAt, AskedPart, Meant, Then, as_one, asked_at, effects_from, meant, meant_ahead,
    modes_asked, stack_rules,
};
use mtg_engine::state::GameState;
use mtg_engine::triggers::{effect_words, given_words, public_cause};
use mtg_engine::zones::Zone;
use mtg_engine::{AnnouncedStep, Announcing, Decision, DecisionKind, Engine};
use serde::{Deserialize, Serialize};
use ts_rs::TS;

use crate::consequence;
use crate::naming;
use crate::question;
use crate::view::ObjectView;
use crate::wording::{named, target_spans};
use crate::wording_memo::{clause_asked, rules_words_of};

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
    /// The question in the words of the card, what happens to what is chosen with it ("Destroy target artifact.");
    /// left out when the decision's own words say as much, and then the table shows those.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub question: Option<String>,
    /// The words of Yes for a question answered by yes or no: the verb of its clause ("Draw a card"); left out when the
    /// question opens with no verb.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub yes: Option<String>,
    /// The words of No where it is something to do of its own ("Under"); left out where No only leaves the thing be.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub no: Option<String>,
    /// What each option gives, in the order of the options, for a choice of words that say nothing by themselves ("Khans or
    /// Dragons") and for a vote ("each vote, investigate"), empty where the card says nothing of one; left out for any other question.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    #[ts(as = "Option<Vec<String>>", optional)]
    pub gives: Vec<String>,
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
    /// added at once, the same choice about each of several cards, or the question the answer leads to. Left out for a
    /// question that stands alone.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub as_one: Option<AsOne>,
    /// The targets of the same spell or ability that may be chosen with those asked for, in the order they are announced:
    /// one `Answer::AsOne` holds a `ChooseTargets` for the question itself and one for each of these. Left out where the
    /// question stands alone.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    #[ts(as = "Option<Vec<LaterView>>", optional)]
    pub later: Vec<LaterView>,
    /// Where the cards of a search go when they are parted with it (`Then::Split`): the place of the cards picked out
    /// and that of the others ("onto the battlefield tapped", "into your hand").
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    #[ts(as = "Option<Vec<String>>", optional)]
    pub places: Vec<String>,
    /// The two piles a yes or no chooses between, that of Yes first (Fact or Fiction); left out for any other question.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    #[ts(as = "Option<Vec<PileView>>", optional)]
    pub piles: Vec<PileView>,
    /// What the seat answered so far to the spell or ability it is announcing, in order, each with the `n` of
    /// `Answer::Back` that asks it again; left out while there is none and at any other decision. No other seat is
    /// told of a step.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    #[ts(as = "Option<Vec<AnnouncedStep>>", optional)]
    pub steps: Vec<AnnouncedStep>,
    /// How many equal triggers ask this one after the other, the asking one among them: one answer may stand for them all
    /// (`ClientMessage::AnswerSame`). Left out for a question that stands alone.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub same: Option<u32>,
    /// Whether what the asking spell or ability does to the target it asks for harms it, so an opponent's is the likely
    /// one and the table offers those first; left out where it helps, where that depends on the game and for any other
    /// question. The server sets it.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    #[ts(as = "Option<bool>", optional)]
    pub harms: bool,
    /// What the seat holds that one way to pay leaves it mana for and another does not, for a payment; left out where
    /// there is nothing such and for any other question. The server sets it.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    #[ts(as = "Option<Vec<AtStake>>", optional)]
    pub at_stake: Vec<AtStake>,
}

/// Targets that may be chosen with those a question asks for.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct LaterView {
    /// What may be chosen.
    pub options: TargetOptions,
    /// The questions of the same answer, 0 the one asked and 1 the first of `later`, whose targets these may not name again.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    #[ts(as = "Option<Vec<u32>>", optional)]
    pub apart: Vec<u32>,
    /// What they are for, in the card's words ("Destroy target enchantment"); left out where the card has none.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub question: Option<String>,
    /// Their clause of the asking rules text, as `AskingView::clause` has it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub clause: Option<(u32, u32)>,
}

/// One of two piles a yes or no chooses between.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct PileView {
    /// Its cards whose face the viewer sees.
    pub cards: Vec<ObjectId>,
    /// How many more lie in it face down.
    #[serde(default, skip_serializing_if = "is_zero")]
    #[ts(as = "Option<usize>", optional)]
    pub hidden: usize,
}

/// Whether nothing is counted.
#[expect(
    clippy::trivially_copy_pass_by_ref,
    reason = "serde passes a reference"
)]
fn is_zero(count: &usize) -> bool {
    *count == 0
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
        DecisionKind::RemoveCounters(options) => (options.source, Question::None),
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
    /// What asks the pending `decision` of `engine`, as `viewer` may see it, with the steps of the announcement for the seat
    /// that is asked; `None` for a decision no spell or ability asks (priority, combat, the opening hand).
    pub fn in_game(engine: &Engine, viewer: PlayerId, decision: &Decision) -> Option<AskingView> {
        let mut view = Self::with(
            engine.state(),
            viewer,
            decision,
            engine.announced_now().as_ref(),
        )?;
        if viewer == decision.player && engine.decision() == Some(decision) {
            view.steps = engine.announced_steps(viewer);
            view.as_one = engine.as_one();
            view.part_targets(engine, viewer, decision.player);
            view.same = engine.same_question().map(|same| same.times());
        }
        Some(view)
    }

    /// Moves the targets one answer may choose with those asked for (`Then::Others`) to `later`, each with its question: a
    /// page that does not know them reads the rest and answers one question after the other.
    fn part_targets(&mut self, engine: &Engine, viewer: PlayerId, player: PlayerId) {
        let Some(Then::Others(later)) = self.as_one.as_ref().and_then(|run| run.then.as_deref())
        else {
            return;
        };
        let announcing = engine.announced_now();
        self.later = later
            .iter()
            .map(|one| {
                let kind = DecisionKind::ChooseTargets(one.options.clone());
                let asked = Decision { player, kind };
                let view = Self::with(engine.state(), viewer, &asked, announcing.as_ref());
                LaterView {
                    options: one.options.clone(),
                    apart: one.apart.clone(),
                    clause: view.as_ref().and_then(|view| view.clause),
                    question: view.and_then(|view| view.question),
                }
            })
            .collect();
        self.as_one = None;
    }

    /// [`AskingView::in_game`] from the state alone, which knows no ability before it is on the stack.
    pub fn of(state: &GameState, viewer: PlayerId, decision: &Decision) -> Option<AskingView> {
        Self::with(state, viewer, decision, None)
    }

    fn with(
        state: &GameState,
        viewer: PlayerId,
        decision: &Decision,
        announcing: Option<&Announcing<'_>>,
    ) -> Option<AskingView> {
        let mut view = Self::named(state, viewer, decision, announcing)?;
        let foreign = matches!(&decision.kind, DecisionKind::YesNo(options) if options.foreign);
        if foreign {
            view.foreign = true;
            view.clause = None;
        } else {
            view.question = view
                .question_of(state, decision, announcing)
                .or_else(|| view.kept_for(state, decision, announcing));
            if let Some(cost) = view.x_costs(state, decision, announcing) {
                view.question = view
                    .question
                    .map(|question| question::x_with_cost(&question, &cost));
            }
        }
        view.gives = view.given_by(state, decision);
        if view.gives.is_empty() {
            view.gives = view.votes_give(decision);
        }
        view.as_one = as_one(state, decision);
        if !foreign && !view.asks_of_several() {
            view.name_what_is_meant(state, viewer, decision, announcing);
        }
        if let DecisionKind::YesNo(options) = &decision.kind {
            view.yes = question::yes_label(view.question.as_deref().unwrap_or(&options.text));
            if options.text.ends_with(" enters untapped?") {
                view.no = Some("Enter tapped".to_owned());
            }
            if let Some((yes, no)) = options.either {
                view.yes = Some(yes.to_owned());
                view.no = Some(no.to_owned());
            }
        }
        view.asks_for_one_of_two(state, viewer, decision);
        view.places = view.places_of(state, decision);
        Some(view)
    }

    /// What a vote for each option does, an empty text for one the card says nothing of; empty for any other question.
    fn votes_give(&self, decision: &Decision) -> Vec<String> {
        let (DecisionKind::ChooseOption(options), Some(text)) = (&decision.kind, &self.text) else {
            return Vec::new();
        };
        if !options.text.starts_with("Vote for ") {
            return Vec::new();
        }
        let given: Vec<String> = options
            .options
            .iter()
            .map(|option| match option {
                ChoiceOption::Label(word) | ChoiceOption::Secret(word) => {
                    question::vote_gives(text, word).unwrap_or_default()
                }
                _ => String::new(),
            })
            .collect();
        if given.iter().all(String::is_empty) {
            return Vec::new();
        }
        given
    }

    /// What each word chosen as the card enters gives it; empty unless the card says so of every one.
    fn given_by(&self, state: &GameState, decision: &Decision) -> Vec<String> {
        let DecisionKind::ChooseOption(options) = &decision.kind else {
            return Vec::new();
        };
        let Some(source) = state
            .object(options.source)
            .filter(|_| !self.name.is_empty())
        else {
            return Vec::new();
        };
        let given = |option: &ChoiceOption| {
            let ChoiceOption::Label(word) = option else {
                return None;
            };
            let mut faces = source.card().each_face();
            let does = faces.find_map(|face| face.printed.given_by(word))?;
            Some(named(does, &self.name))
        };
        let all: Option<Vec<String>> = options.options.iter().map(given).collect();
        all.unwrap_or_default()
    }

    /// The face of the card that asks, `source` where the view names no other.
    fn face_of<'a>(&self, state: &'a GameState, source: ObjectId) -> Option<&'a CardDefinition> {
        let card = state.object(self.source.unwrap_or(source))?.card();
        let mut faces = card.each_face();
        Some(faces.find(|face| face.name == self.name).unwrap_or(card))
    }

    /// The words of each rule of `face`.
    fn lines_of(&self, face: &CardDefinition) -> Vec<String> {
        let words = |rules: &Arc<Ability>| {
            rules_words_of(rules)
                .map(|words| named(&words, &self.name))
                .or_else(|| Some(face.printed_line(rules)?.text.clone()))
        };
        face.rules.iter().filter_map(words).collect()
    }

    /// What the X being announced costs beside mana, for its question.
    fn x_costs(
        &self,
        state: &GameState,
        decision: &Decision,
        announcing: Option<&Announcing<'_>>,
    ) -> Option<String> {
        let DecisionKind::ChooseNumber(options) = &decision.kind else {
            return None;
        };
        if options.text != "Choose a value for X." || self.name.is_empty() {
            return None;
        }
        match announcing {
            Some(announcing) if announcing.trigger.is_some() => return None,
            Some(announcing) if announcing.ability.is_some() => {
                return question::x_paid_for_ability(self.text.as_deref()?);
            }
            Some(_) => {}
            // A permanent spell without a text of its own is announced without rules; one on the battlefield is not cast.
            None => {
                let zone = state.object(options.source)?.zone();
                if self.resolving || zone == Zone::Battlefield {
                    return None;
                }
            }
        }
        let face = self.face_of(state, options.source)?;
        question::x_paid_for_spell(&self.lines_of(face), &self.name)
    }

    /// The question of a choice the card keeps, or of the X it is cast for, with the line of the card that reads it.
    fn kept_for(
        &self,
        state: &GameState,
        decision: &Decision,
        announcing: Option<&Announcing<'_>>,
    ) -> Option<String> {
        let (source, text) = match &decision.kind {
            DecisionKind::ChooseOption(options) => (options.source, &options.text),
            DecisionKind::ChooseNumber(options) => (options.source, &options.text),
            DecisionKind::ChooseName(options) => (options.source, &options.text),
            _ => return None,
        };
        if self.name.is_empty() {
            return None;
        }
        // What asks as it resolves reads the choice itself, whatever else its card does.
        let own = self.text.iter().filter(|_| self.resolving).cloned();
        let face = self.face_of(state, source)?;
        let printed = if self.resolving {
            Vec::new()
        } else {
            self.lines_of(face)
        };
        let chosen = announcing.map_or(&[][..], |announcing| announcing.modes);
        let lines: Vec<String> = own
            .chain(printed)
            .map(|line| question::of_modes(&line, chosen).unwrap_or(line))
            .collect();
        if text == "Choose a value for X." {
            return question::x_kept_for(&lines, &self.name)
                .or_else(|| Some(format!("Choose X for {}.", self.name)));
        }
        if text == "Choose one." {
            // Its options say what is done, each with a sentence of its own.
            return Some(format!("Choose what {} does.", self.name));
        }
        if text == "Choose an opponent." && face.is_type(CardType::Battle) {
            return Some(format!("Choose an opponent to protect {}.", self.name));
        }
        question::kept_for(text, &lines, &self.name)
    }

    /// Whether one question is asked about each of several cards, whose "it" is none of them.
    fn asks_of_several(&self) -> bool {
        self.as_one.as_ref().is_some_and(|run| run.cards.len() > 1)
    }

    /// Puts the names and numbers the words of the question stand for into it (`naming::named`).
    fn name_what_is_meant(
        &mut self,
        state: &GameState,
        viewer: PlayerId,
        decision: &Decision,
        announcing: Option<&Announcing<'_>>,
    ) {
        let own_words = match &decision.kind {
            DecisionKind::YesNo(options) => &options.text,
            DecisionKind::ChooseCards(options) => &options.text,
            DecisionKind::ChooseOption(options) => &options.text,
            DecisionKind::ChooseNumber(options) => &options.text,
            DecisionKind::ChooseTargets(options) => &options.wording,
            _ => return,
        };
        let bounded = match &decision.kind {
            DecisionKind::ChooseTargets(options) => self
                .question
                .as_deref()
                .and_then(|said| at_most(said, options.max)),
            _ => None,
        };
        if bounded.is_some() {
            self.question = bounded;
        }
        let said = self.question.as_deref().unwrap_or(own_words);
        let Some(meant) = self.meant(state, decision, announcing) else {
            return;
        };
        let known = naming::Known {
            objects: meant
                .objects
                .iter()
                .map(|group| {
                    let names: Vec<String> = group
                        .iter()
                        .filter_map(|id| Some(ObjectView::of(state, viewer, *id)?.name))
                        .filter(|name| !name.is_empty())
                        .collect();
                    // One card of several that may not be seen leaves the others unnamed too.
                    if names.len() == group.len() {
                        names
                    } else {
                        Vec::new()
                    }
                })
                .collect(),
            players: meant
                .players
                .iter()
                .map(|player| {
                    if *player == decision.player {
                        "you".to_owned()
                    } else {
                        format!("seat {}", player.index() + 1)
                    }
                })
                .collect(),
            number: meant.number,
            happened: meant.happened,
            x: meant.x,
            source: self.name.clone(),
            settled: self.resolving,
        };
        let mut named = naming::named(said, &known);
        // The bare words of a target stand inside a sentence of the page.
        if self.question.is_some() || !matches!(decision.kind, DecisionKind::ChooseTargets(_)) {
            named = question::ordered(&named);
        }
        if named != *said {
            self.question = Some(named);
        }
    }

    /// What the asked effect refers back to: the one the resolution stands at, or those a target is chosen for.
    fn meant(
        &self,
        state: &GameState,
        decision: &Decision,
        announcing: Option<&Announcing<'_>>,
    ) -> Option<Meant> {
        if self.resolving {
            let stack = self.stack?;
            let at = asked_at(state, stack, &decision.kind)?;
            let AskedPart::Effect(path) = &at.part else {
                return None;
            };
            let first = effects_from(at.rules.effects(), path)?.first()?;
            return Some(match first {
                Effect::May { effects, .. } => meant(state, stack, effects),
                other => meant(state, stack, std::slice::from_ref(other)),
            });
        }
        let rules = match (announcing, self.stack) {
            (Some(announcing), _) => announcing.rules.clone()?,
            (None, Some(stack)) => stack_rules(state, stack)?,
            (None, None) => return None,
        };
        let effects = match (&decision.kind, rules.effects()) {
            (DecisionKind::ChooseTargets(options), [Effect::Modal { modes, .. }]) => {
                let (mode, _) = options.mode?;
                &modes.get(usize::from(mode))?.effects
            }
            (_, effects) => effects,
        };
        Some(match (announcing, self.stack) {
            (Some(announcing), _) => meant_ahead(state, announcing, effects),
            (None, stack) => meant(state, stack?, effects),
        })
    }

    /// The two places of a search whose cards are parted with it; empty for any other question.
    fn places_of(&self, state: &GameState, decision: &Decision) -> Vec<String> {
        let parted = |run: &AsOne| matches!(run.then.as_deref(), Some(Then::Split(_)));
        if !self.as_one.as_ref().is_some_and(parted) {
            return Vec::new();
        }
        let places = || {
            let stack = state.resolving()?.object();
            let at = asked_at(state, stack, &decision.kind)?;
            let AskedPart::Effect(path) = &at.part else {
                return None;
            };
            let effects = effects_from(at.rules.effects(), path)?;
            question::places(effects.get(1..)?, at_home(state, stack, decision.player))
        };
        places().map_or_else(Vec::new, |places| places.map(str::to_owned).to_vec())
    }

    /// Words a yes or no whose No does something too: a card that goes elsewhere when it is not cast (discover), or one of
    /// two piles (Fact or Fiction), with the question where they go and for each answer the cards of the pile it takes, as
    /// far as `viewer` sees them.
    fn asks_for_one_of_two(&mut self, state: &GameState, viewer: PlayerId, decision: &Decision) {
        let (Some(resolving), DecisionKind::YesNo(_)) = (state.resolving(), &decision.kind) else {
            return;
        };
        let stack = resolving.object();
        let Some(at) = asked_at(state, stack, &decision.kind) else {
            return;
        };
        let AskedPart::Effect(path) = &at.part else {
            return;
        };
        let own = at_home(state, stack, decision.player);
        let Some(effects) = effects_from(at.rules.effects(), path) else {
            return;
        };
        if let Some(unpaid) = consequence::unpaid(effects, own) {
            self.no = Some(unpaid);
            return;
        }
        if let Some(uncast) = question::uncast(effects, own) {
            self.yes = Some("Cast it".to_owned());
            self.no = Some(uncast);
            return;
        }
        let Some((question, taken, other)) = question::piles(effects, own) else {
            return;
        };
        let cards = |name: &str| {
            resolving
                .bindings()
                .get(name)
                .map_or(&[][..], Vec::as_slice)
        };
        let seen = |card: &Target| {
            let id = card.object()?.id;
            let name = ObjectView::of(state, viewer, id)?.name;
            (!name.is_empty()).then_some((id, name))
        };
        let words = |name: &str| {
            question::pile_words(
                cards(name)
                    .iter()
                    .map(|card| seen(card).map(|(_, name)| name)),
            )
        };
        self.yes = Some(words(taken));
        self.no = Some(words(other));
        self.piles = [taken, other]
            .map(|name| {
                let seen: Vec<ObjectId> = cards(name)
                    .iter()
                    .filter_map(|card| Some(seen(card)?.0))
                    .collect();
                PileView {
                    hidden: cards(name).len() - seen.len(),
                    cards: seen,
                }
            })
            .to_vec();
        self.question = Some(question);
    }

    /// The question in the words of the card, when it says more than the decision does.
    fn question_of(
        &self,
        state: &GameState,
        decision: &Decision,
        announcing: Option<&Announcing<'_>>,
    ) -> Option<String> {
        if let DecisionKind::ChooseTargets(options) = &decision.kind
            && announcing.is_none()
            && !self.resolving
            && self.stack.is_some()
            && state.resolving().is_some()
            && !self.name.is_empty()
        {
            // Another spell or ability changes the targets of this one, or chooses those of its copy.
            return Some(question::new_target(
                &self.name,
                &options.wording,
                options.keeps,
            ));
        }
        let controller = match (self.stack, announcing) {
            (Some(stack), _) => state.object(stack)?.controller(),
            (None, Some(announcing)) => announcing.player,
            (None, None) => decision.player,
        };
        let at = self
            .stack
            .and_then(|stack| asked_at(state, stack, &decision.kind));
        let effects = at.as_ref().and_then(|at| match &at.part {
            AskedPart::Effect(path) => effects_from(at.rules.effects(), path),
            AskedPart::Modes(_) => None,
        });
        let chosen = self
            .stack
            .and_then(|stack| chosen_names(state, decision.player, stack));
        let you = if controller == decision.player {
            "you".to_owned()
        } else {
            format!("seat {}", controller.index() + 1)
        };
        // The X is read in the modes chosen, whatever the others do with it.
        let of_modes = announcing
            .filter(|_| matches!(decision.kind, DecisionKind::ChooseNumber(_)))
            .and_then(|announcing| question::of_modes(self.text.as_deref()?, announcing.modes));
        question::question(
            &decision.kind,
            &question::Asked {
                chosen: chosen
                    .as_ref()
                    .map(|(names, several)| (names.as_str(), *several)),
                text: of_modes.as_deref().or(self.text.as_deref()),
                clause: self.clause,
                name: &self.name,
                own: controller == decision.player,
                you: &you,
                effects: effects.unwrap_or_default(),
                later: at.as_ref().map_or_else(Vec::new, |at| match &at.part {
                    AskedPart::Effect(path) => run_later(at.rules.effects(), path),
                    AskedPart::Modes(_) => Vec::new(),
                }),
                pays: announcing
                    .filter(|announcing| announcing.trigger.is_none())
                    .map(|announcing| match announcing.ability {
                        Some(_) => question::Pays::Ability,
                        None => question::Pays::Spell,
                    }),
            },
        )
        .map(|question| match announcing {
            Some(announcing) => with_first_target(state, decision.player, announcing, question),
            None => question,
        })
        .or_else(|| match (&decision.kind, &at) {
            (DecisionKind::YesNo(options), Some(at)) if options.text.is_empty() => {
                let AskedPart::Effect(path) = &at.part else {
                    return None;
                };
                // The writer may leave out what the printed line asks.
                let card = state.object(self.stack?)?.card();
                card.printed_line(&at.rules)
                    .and_then(|line| may_told(&line.text, &at.rules, path, &self.name, &you))
                    .or_else(|| offered(&at.rules, path, &self.name))
            }
            _ => None,
        })
    }

    /// An ability before it is on the stack, `question` asking about its modes, targets or costs. A trigger whose source
    /// has left its zone is named after what the source was, which its controller knows.
    fn announced(
        state: &GameState,
        viewer: PlayerId,
        announcing: &Announcing<'_>,
        kind: &DecisionKind,
        question: Question<'_>,
    ) -> Option<AskingView> {
        let source = announcing.source;
        let there = announcing.trigger.is_none_or(|trigger| {
            state
                .object(source)
                .is_some_and(|object| object.counter() == trigger.source.counter)
        });
        let seen = there
            .then(|| ObjectView::of(state, viewer, source))
            .flatten();
        let name = match (&seen, announcing.trigger) {
            (Some(seen), _) => seen.name.clone(),
            (None, Some(trigger)) if viewer == trigger.controller => {
                state.source_object(source)?.card().name.clone()
            }
            _ => return None,
        };
        let identity = (seen.is_none() && !name.is_empty())
            .then(|| state.source_object(source)?.card().identity.clone())
            .flatten();
        let rules = announcing.rules.as_ref()?;
        let text = (!name.is_empty())
            .then(|| {
                rules_words_of(rules)
                    .or_else(|| frame_words(rules))
                    .map(|words| named(&words, &name))
                    .or_else(|| {
                        let card = state.source_object(source)?.card();
                        Some(card.printed_line(rules)?.text.clone())
                    })
            })
            .flatten();
        let asked = matches!(kind, DecisionKind::ChooseMode(_))
            .then(|| modes_asked(rules))
            .flatten();
        let clause = text
            .as_deref()
            .and_then(|text| marked(text, asked.as_ref(), Some(rules), &name, question));
        let caused_by = announcing.trigger.and_then(|trigger| {
            let object = public_cause(state, &trigger.cause)?;
            Some(AskingCause {
                object,
                name: ObjectView::of(state, viewer, object)?.name,
                entered: text.as_deref().is_some_and(waits_for_entering),
            })
        });
        Some(AskingView {
            source: seen.map(|seen| seen.id),
            name,
            identity,
            ability: announcing.ability,
            text,
            clause,
            cause: caused_by,
            ..AskingView::default()
        })
    }

    /// The spell `cast` before it is on the stack, seen as `view`: its words are those of the face it is cast as, and an
    /// Aura's those of its enchant ability.
    fn cast(
        state: &GameState,
        cast: &Announcing<'_>,
        view: ObjectView,
        kind: &DecisionKind,
        question: Question<'_>,
    ) -> AskingView {
        let name = if view.name.is_empty() {
            view.name
        } else {
            cast.face.clone().unwrap_or(view.name)
        };
        let text = match (&cast.rules, cast.attaches, question) {
            _ if name.is_empty() => None,
            (_, Some(verb), Question::Target(options)) => {
                Some(format!("{verb} {}.", options.wording))
            }
            (Some(rules), ..) => spoken(state, cast.source, rules, &name),
            _ => None,
        };
        let asked = matches!(kind, DecisionKind::ChooseMode(_))
            .then(|| modes_asked(cast.rules.as_ref()?))
            .flatten();
        let clause = text
            .as_deref()
            .and_then(|text| marked(text, asked.as_ref(), cast.rules.as_deref(), &name, question));
        AskingView {
            source: Some(cast.source),
            name,
            text,
            clause,
            ..AskingView::default()
        }
    }

    /// What asks `decision` by the object it names, its clause found in that object's words.
    fn named(
        state: &GameState,
        viewer: PlayerId,
        decision: &Decision,
        announcing: Option<&Announcing<'_>>,
    ) -> Option<AskingView> {
        let (named, question) = asked(&decision.kind)?;
        if let Some(announcing) = announcing
            && announcing.ability.is_some()
            && announcing.source == named
        {
            return Self::announced(state, viewer, announcing, &decision.kind, question);
        }
        let stack = asking_stack_object(state, named);
        let Some(stack) = stack else {
            // Not on the stack: the named object itself, while the viewer sees it.
            let view = ObjectView::of(state, viewer, named)?;
            if let Some(cast) = announcing.filter(|cast| cast.source == named) {
                return Some(Self::cast(state, cast, view, &decision.kind, question));
            }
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
            ..AskingView::default()
        })
    }
}

/// The effects that follow those the one at `path` stands in, the nearest list first.
fn run_later<'a>(root: &'a [Effect], path: &[usize]) -> Vec<&'a Effect> {
    let mut lists = Vec::new();
    let (mut list, mut rest) = (root, path);
    while let [index, branch, deeper @ ..] = rest
        && !deeper.is_empty()
    {
        lists.push(list.get(index + 1..).unwrap_or_default());
        let Some(inner) = list
            .get(*index)
            .and_then(|effect| branches(effect).get(*branch).copied())
        else {
            break;
        };
        (list, rest) = (inner, deeper);
    }
    lists.into_iter().rev().flatten().collect()
}

/// Whether `player` controls the object `stack`.
fn at_home(state: &GameState, stack: ObjectId, player: PlayerId) -> bool {
    state
        .object(stack)
        .is_some_and(|object| object.controller() == player)
}

/// The question its controller is asked for the target `spec` of `rules`, an ability of `card`, or for the target at the
/// second place of `mode` in its mode at the first; `None` where the decision's own words stand.
pub fn target_question(
    card: &CardDefinition,
    rules: &Ability,
    spec: usize,
    mode: Option<(u8, u8)>,
) -> Option<String> {
    let specs = match (mode, rules.effects()) {
        (Some((mode, _)), [Effect::Modal { modes, .. }]) => &modes.get(usize::from(mode))?.targets,
        _ => rules.targets(),
    };
    let wanted = specs.get(mode.map_or(spec, |(_, at)| usize::from(at)))?;
    let options = TargetOptions {
        keeps: false,
        ce7_why: None,
        barred: Box::default(),
        source: ObjectId(0),
        spec,
        legal: Vec::new(),
        min: 1,
        max: 1,
        can_cancel: false,
        wording: spec_words(wanted),
        triggered: false,
        apart: Box::default(),
        divide: None,
        together: None,
        total: None,
        paid: Box::default(),
        mode,
    };
    let text = rules_words_of(rules)
        .map(|words| named(&words, &card.name))
        .or_else(|| Some(card.printed_line(rules)?.text.clone()))?;
    let clause = marked(
        &text,
        None,
        Some(rules),
        &card.name,
        Question::Target(&options),
    );
    question::question(
        &DecisionKind::ChooseTargets(options),
        &question::Asked {
            pays: None,
            text: Some(&text),
            clause,
            name: &card.name,
            own: true,
            you: "you",
            chosen: None,
            effects: &[],
            later: Vec::new(),
        },
    )
}

/// The question of the "you may" at `path` of `rules`, an ability of `card`, whose words the engine lacks; `None` where the
/// page can only ask in general words.
pub fn may_question(card: &CardDefinition, rules: &Ability, path: &[usize]) -> Option<String> {
    if let Some((question, ..)) =
        effects_from(rules.effects(), path).and_then(|effects| question::piles(effects, true))
    {
        return Some(question);
    }
    let own = matches!(
        effects_from(rules.effects(), path)?.first()?,
        Effect::May { who: Ref::You, .. }
    );
    let you = if own { "you" } else { "seat 1" };
    let written = rules_words_of(rules).map(|words| named(&words, &card.name));
    let printed = || Some(card.printed_line(rules)?.text.clone());
    written
        .and_then(|text| may_told(&text, rules, path, &card.name, you))
        .or_else(|| may_told(&printed()?, rules, path, &card.name, you))
        .or_else(|| offered(rules, path, &card.name))
}

/// The question of the "may" at `path` of `rules` in the words `text` of its card, `you` being who that is for the seat that
/// answers: "you" itself, else its name ("seat 2").
fn may_told(text: &str, rules: &Ability, path: &[usize], name: &str, you: &str) -> Option<String> {
    let clause = clause_asked(rules, AskedPlace::Effect(path), name, text).map_or_else(
        || clause_of_may(text, "", rules, path),
        |span| utf16_span(text, span.start, span.end),
    );
    question::may_question(&question::Asked {
        pays: None,
        text: Some(text),
        clause,
        name,
        own: you == "you",
        you,
        chosen: None,
        effects: &[],
        later: Vec::new(),
    })
}

/// The question of the "may" at `path` of `rules` whose card has no sentence for it alone, from what its effects do.
fn offered(rules: &Ability, path: &[usize], name: &str) -> Option<String> {
    let Effect::May { who, effects, .. } = effects_from(rules.effects(), path)?.first()? else {
        return None;
    };
    Some(format!("{}?", plain_words(rules, effects, who, name)?))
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
        .and_then(|rules| spoken(state, id, rules, name));
    let clause = text
        .as_deref()
        .and_then(|text| marked(text, asked.as_ref(), rules.as_deref(), name, question));
    (text, clause)
}

/// The most targets a question names.
const NAMED: usize = 4;

/// The question of up to X targets with the most there may be now: "Exile up to 3 target nonland permanents.".
fn at_most(question: &str, max: u32) -> Option<String> {
    let (before, after) = question.split_once("p to X target")?;
    let after = match after.find(", where X is ") {
        Some(from) => {
            let to = after[from..]
                .find('.')
                .map_or(after.len(), |len| from + len);
            format!("{}{}", &after[..from], &after[to..])
        }
        None => after.to_owned(),
    };
    Some(format!("{before}p to {max} target{after}"))
}

/// `question` with the name of the first target announced where it says "The creature you chose": "Grizzly Bears deals
/// damage equal to its power to target creature you don't control.".
fn with_first_target(
    state: &GameState,
    viewer: PlayerId,
    announcing: &Announcing<'_>,
    question: String,
) -> String {
    let name = || {
        let [target] = announcing.targets.first()?.as_slice() else {
            return None;
        };
        let name = ObjectView::of(state, viewer, target.object()?.id)?.name;
        (!name.is_empty()).then_some(name)
    };
    // "That creature" of a trigger may be the one its event is about.
    let that = announcing
        .trigger
        .is_none()
        .then(|| question.strip_prefix("That creature "))
        .flatten();
    let after = ["The creature you chose ", "The target you chose "]
        .iter()
        .find_map(|lead| question.strip_prefix(lead))
        .or(that);
    match after.and_then(|after| Some((name()?, after))) {
        Some((name, after)) => format!("{name} {after}"),
        None => question,
    }
}

/// The names of the objects and players `stack` targets with one specification, or of its only target, as `viewer` reads them, while
/// each is where it was targeted, and whether they are more than one; `None` where a name would be missing.
fn chosen_names(state: &GameState, viewer: PlayerId, stack: ObjectId) -> Option<(String, bool)> {
    let targets = &state.object(stack)?.choices().targets;
    let all: Vec<&Target> = targets.iter().flatten().collect();
    if all.len() > NAMED || (all.len() > 1 && targets.len() > 1) {
        return None;
    }
    let names: Vec<String> = all
        .into_iter()
        .map(|target| {
            if let Some(player) = target.player() {
                return Some(if player == viewer {
                    "yourself".to_owned()
                } else {
                    format!("seat {}", player.index() + 1)
                });
            }
            let object = target.object()?;
            state
                .object(object.id)
                .filter(|found| found.counter() == object.counter)?;
            let name = ObjectView::of(state, viewer, object.id)?.name;
            (!name.is_empty()).then_some(name)
        })
        .collect::<Option<_>>()?;
    let several = names.len() > 1;
    let (last, others) = names.split_last()?;
    let words = if several {
        format!("{} and {last}", others.join(", "))
    } else {
        last.clone()
    };
    Some((words, several))
}

/// The words of `rules` of the object `id`, its name `name` for `~`: the card writer's, else the printed line.
fn spoken(state: &GameState, id: ObjectId, rules: &Ability, name: &str) -> Option<String> {
    rules_words_of(rules)
        .map(|words| named(&words, name))
        .or_else(|| Some(state.object(id)?.card().printed_line(rules)?.text.clone()))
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
        clause_asked(&asked.rules, place, name, text)
    });
    if let Some(span) = placed {
        return utf16_span(text, span.start, span.end);
    }
    match (question, asked.map(|asked| (&asked.rules, &asked.part))) {
        (Question::May(said), Some((rules, AskedPart::Effect(path)))) => {
            clause_of_may(text, said, rules, path)
        }
        _ => clause_of(text, question),
    }
}

/// The clause of `text` the "may" at `path` of `rules` asks about, `said` being the words the question has; one asked of
/// another player is no "you may" of the text.
fn clause_of_may(text: &str, said: &str, rules: &Ability, path: &[usize]) -> Option<(u32, u32)> {
    let offer = effects_from(rules.effects(), path).and_then(<[Effect]>::first);
    let another = matches!(offer, Some(Effect::May { who, .. }) if *who != Ref::You);
    (!another || !said.is_empty())
        .then(|| clause_of(text, Question::May(said)))
        .flatten()
        .or_else(|| paired_may(text, rules, path))
}

/// The sentence of the "may" at `path` of `rules` in `text`, whose others are as many as `rules` has besides it: each
/// stands at its place among them.
fn paired_may(text: &str, rules: &Ability, path: &[usize]) -> Option<(u32, u32)> {
    fn offers(effects: &[Effect], holder: &[usize], found: &mut Vec<Vec<usize>>) {
        for (at, effect) in effects.iter().enumerate() {
            let mut path = holder.to_vec();
            path.push(at);
            if matches!(
                effect,
                Effect::May { .. }
                    | Effect::Pay { .. }
                    | Effect::PayAnyTimes { .. }
                    | Effect::Rule {
                        rule: GameRule::MayCast(_),
                        ..
                    }
            ) {
                found.push(path.clone());
            }
            for (branch, inner) in branches(effect).into_iter().enumerate() {
                path.push(branch);
                offers(inner, &path, found);
                path.pop();
            }
        }
    }
    let mut found = Vec::new();
    offers(rules.effects(), &[], &mut found);
    let place = found.iter().position(|offer| offer == path)?;
    let mays: Vec<usize> = text
        .match_indices(" may ")
        .filter(|(at, _)| {
            text[..*at].matches('"').count().is_multiple_of(2)
                && !text[*at..].starts_with(" may choose new targets")
        })
        .map(|(at, _)| at)
        .collect();
    let at = if mays.len() == found.len() {
        *mays.get(place)?
    } else {
        let ways = |path: &[usize]| offer_verbs(rules, path);
        ways(path).into_iter().find_map(|own| {
            let alike = |other: &&Vec<usize>| {
                let all = ways(other).concat();
                all.iter().any(|verb| own.contains(verb))
            };
            (found.iter().filter(alike).count() == 1)
                .then(|| same_verb(text, &mays, own))
                .flatten()
        })?
    };
    // From the one who may on: "you", else the whole clause, which names them.
    let from = text[..at]
        .rfind([',', '.', '\n', '\u{2022}', '\u{2014}'])
        .map_or(0, |mark| {
            mark + text[mark..].chars().next().map_or(1, char::len_utf8)
        });
    let start = from + (text[from..at].len() - text[from..at].trim_start().len());
    let end = sentence_end(text, at);
    // "You may ..., and you may ...": the second is asked by itself.
    let end = text[at + 1..end]
        .find(", and you may ")
        .map_or(end, |next| at + 1 + next);
    utf16_span(text, start, end)
}

/// The only one of the places `mays` of `text` whose "may" is followed by one of `verbs`.
fn same_verb(text: &str, mays: &[usize], verbs: &[&str]) -> Option<usize> {
    let mut fits = mays.iter().filter(|at| {
        text[**at..]
            .strip_prefix(" may ")
            .and_then(|said| said.split_whitespace().next())
            .is_some_and(|verb| verbs.contains(&verb))
    });
    let at = fits.next()?;
    fits.next().is_none().then_some(*at)
}

/// The verbs a card may offer with what the "may" at `path` of `rules` does, the likeliest first: what is done with the one
/// chosen ("you may attach it to a creature you control"), then the choice.
fn offer_verbs(rules: &Ability, path: &[usize]) -> Vec<&'static [&'static str]> {
    fn ways(effects: &[Effect], found: &mut Vec<&'static [&'static str]>) {
        match effects.first() {
            Some(Effect::If { then, .. }) => ways(then, found),
            Some(choice @ Effect::Choose { .. }) => {
                ways(&effects[1..], found);
                found.push(verbs(choice));
            }
            Some(first) => found.push(verbs(first)),
            None => {}
        }
    }
    let mut found = Vec::new();
    if let Some(Effect::May { effects, .. }) =
        effects_from(rules.effects(), path).and_then(<[Effect]>::first)
    {
        ways(effects, &mut found);
    }
    found
}

/// The verbs a card offers `effect` with.
fn verbs(effect: &Effect) -> &'static [&'static str] {
    match effect {
        Effect::Attach { .. } => &["attach"],
        Effect::Choose { .. } => &["choose", "return", "copy", "gain", "cast", "remove"],
        Effect::Continuous { .. } => &["have", "gain"],
        Effect::CopyCard { .. } => &["copy"],
        Effect::CreateToken { .. } => &["create"],
        Effect::Draw { .. } => &["draw"],
        Effect::Exile { .. } => &["exile"],
        Effect::LookAtTop { .. } => &["look"],
        Effect::Mill { .. } => &["mill"],
        Effect::Move { to, .. } => match to {
            Destination::Hand => &["return", "put"],
            _ => &["put", "return"],
        },
        Effect::Sacrifice { .. } => &["sacrifice"],
        Effect::Search { .. } => &["search"],
        Effect::Transform { .. } => &["transform"],
        _ => &[],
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
                        .map(|ability| {
                            let (rules, card) = (ability.rules(), object.card());
                            given_words(state, ability.origin(), rules, &view.name)
                                .unwrap_or_else(|| effect_words(rules, &view.name, Some(card)))
                        })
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
    if let Some(at) = phrase_at(&lower, &asked, from..range.end)
        .or_else(|| phrase_at(&lower, &asked, range.clone()))
    {
        return Some((at, at + asked.len()));
    }
    // The card says it in other words ("target nonland permanent an opponent controls"): with as many targets named as
    // the rules have, the one at the same place.
    let spans = target_spans(text.get(range.clone())?);
    let span = spans.get(index).filter(|_| spans.len() == specs.len())?;
    Some((range.start + span.start, range.start + span.end))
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

    /// The words of the rules of each built-in card with one whose data holds `mark`, by its name.
    fn cards_with(mark: &str) -> Vec<(String, Vec<String>)> {
        let holds = |source: &mtg_cards::load::Source| source.text.contains(mark);
        let sources = mtg_cards::builtin::sources().into_iter();
        sources
            .filter(|source| !source.path.contains("tokens/") && holds(source))
            .flat_map(|source| {
                let card: mtg_cards::card::Card = serde_json::from_str(&source.text).unwrap();
                card.faces
            })
            .map(|face| {
                let words = |rules| rules_words_of(rules).map(|words| named(&words, &face.name));
                let lines = face.abilities.iter().filter_map(words).collect();
                (face.name.clone(), lines)
            })
            .collect()
    }

    #[test]
    fn every_x_a_card_asks_beside_mana_is_named_in_its_question() {
        let mut read = 0;
        for (name, lines) in cards_with("AdditionalCost") {
            let opens = format!("As an additional cost to cast {name}, ");
            let costs = lines.iter().filter_map(|line| line.strip_prefix(&opens));
            // An X inside a mana symbol is paid with the mana.
            for cost in costs.filter(|cost| cost.contains(" X ") && !cost.starts_with("you may ")) {
                let named = question::x_paid_for_spell(&lines, &name);
                assert_eq!(named.as_deref(), Some(cost.trim_end_matches('.')), "{name}");
                read += 1;
            }
        }
        assert!(read >= 20, "only {read} cards ask for an X beside mana");
    }

    #[test]
    fn every_word_a_card_votes_for_says_what_the_vote_does() {
        let mut read = 0;
        for (name, lines) in cards_with("\"Vote\"") {
            for line in &lines {
                let Some((_, rest)) = line.split_once("each player votes for ") else {
                    continue;
                };
                let Some((one, rest)) = rest.split_once(" or ") else {
                    continue;
                };
                let (other, _) = rest.split_once(". ").unwrap();
                for word in [one, other] {
                    let gives = question::vote_gives(line, word);
                    assert!(gives.is_some(), "{name}: nothing for {word} in {line:?}");
                    read += 1;
                }
            }
        }
        assert!(read >= 10, "only {read} words are voted for");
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

    const ATTACH: &str = r#"{"May":{"effects":[{"Attach":{"what":{"Target":0},"to":"This"}}]}}"#;

    fn mays(inner: &str) -> Ability {
        serde_json::from_str(&format!(
            r#"{{"Triggered":{{"when":{{"ZoneChange":{{"what":["This"],"to":"Battlefield"}}}},"effects":[{inner}]}}}}"#
        ))
        .unwrap()
    }

    #[rstest]
    #[case::the_outer_of_two(
        "When ~ enters, you may return that card to the battlefield. If you do, you may attach it to ~.",
        &format!(r#"{{"May":{{"effects":[{{"Draw":{{}}}},{ATTACH}]}}}}"#),
        &[0],
        Some("you may return that card to the battlefield.")
    )]
    #[case::the_inner_of_two(
        "When ~ enters, you may return that card to the battlefield. If you do, you may attach it to ~.",
        &format!(r#"{{"May":{{"effects":[{{"Draw":{{}}}},{ATTACH}]}}}}"#),
        &[0, 0, 1],
        Some("you may attach it to ~.")
    )]
    #[case::two_in_one_sentence(
        "When ~ enters, you may draw a card, and you may attach it to ~.",
        &format!("{ATTACH},{ATTACH}"),
        &[0],
        Some("you may draw a card")
    )]
    #[case::after_a_payment(
        "When ~ enters, you may pay {1}. If you do, you may attach it to ~.",
        &format!(r#"{{"Pay":{{"cost":[{{"Mana":"{{1}}"}}],"paid":[{ATTACH}]}}}}"#),
        &[0, 0, 0],
        Some("you may attach it to ~.")
    )]
    #[case::another_player_may(
        "Destroy it. Its controller may draw a card. You may scry 1.",
        &format!("{ATTACH},{ATTACH}"),
        &[0],
        Some("Its controller may draw a card.")
    )]
    #[case::the_only_one_of_its_verb(
        "When ~ enters, you may draw a card. Then you may attach it to ~. You may scry 1.",
        ATTACH,
        &[0],
        Some("Then you may attach it to ~.")
    )]
    #[case::one_too_many(
        "When ~ enters, you may draw a card. Then you may attach it to ~. You may scry 1.",
        &format!("{ATTACH},{ATTACH}"),
        &[0],
        None
    )]
    fn one_may_of_several_stands_at_its_place(
        #[case] text: &str,
        #[case] effects: &str,
        #[case] path: &[usize],
        #[case] clause: Option<&str>,
    ) {
        let found = paired_may(text, &mays(effects), path).map(|(start, end)| {
            let units: Vec<u16> = text.encode_utf16().collect();
            String::from_utf16(&units[start as usize..end as usize]).unwrap()
        });
        assert_eq!(found.as_deref(), clause);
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
        mode: Option<(u8, u8)>,
    ) -> Option<(u32, String)> {
        let place = mode.map(|(mode, index)| (usize::from(mode), usize::from(index)));
        let rules: Ability = serde_json::from_str(rules).expect("rules");
        let specs = match (place, rules.effects()) {
            (Some((mode, _)), [Effect::Modal { modes, .. }]) => modes[mode].targets.clone(),
            _ => rules.targets().to_vec(),
        };
        let index = place.map_or(spec, |(_, index)| index);
        let options = TargetOptions {
            keeps: false,
            ce7_why: None,
            barred: Box::default(),
            source: ObjectId(1),
            spec,
            legal: Vec::new(),
            min: 1,
            max: 1,
            can_cancel: false,
            wording: spec_words(&specs[index]),
            triggered: false,
            apart: Box::default(),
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
        #[case] mode: Option<(u8, u8)>,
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

    #[rstest]
    #[case::explained(
        "Exile up to X target permanents, where X is the number of Bears you control.",
        Some("Exile up to 3 target permanents.")
    )]
    #[case::plain(
        "Up to X target creatures phase out.",
        Some("Up to 3 target creatures phase out.")
    )]
    #[case::exactly_so_many("Exile X target creatures.", None)]
    fn up_to_x_targets_says_how_many_there_may_be(
        #[case] question: &str,
        #[case] expected: Option<&str>,
    ) {
        assert_eq!(at_most(question, 3).as_deref(), expected);
    }
}
