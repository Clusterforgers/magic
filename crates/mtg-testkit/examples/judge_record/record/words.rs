//! The words of a protocol: each event, each question with its answer, and the table as it changes.

mod behind;
mod changes;
mod events;
mod questions;
mod quoted;

use std::cell::RefCell;
use std::collections::{BTreeMap, BTreeSet};
use std::fmt::Write as _;
use std::sync::Arc;

use mtg_cards::CardDefinition;
use mtg_cards::ability::Ability;
use mtg_cards::compile::{keyword_text, render_cost, rules_words};
use mtg_cards::keyword::Keyword;
use mtg_core::card::{CardType, Subtype, Supertype};
use mtg_core::ids::{ObjectId, PlayerId};
use mtg_engine::abilities::{AbilityRef, AbilitySource, Cause, PutOnStack};
use mtg_engine::ability_reader::{abilities_of, ability, keyword_adding};
use mtg_engine::characteristics::goaded_by;
use mtg_engine::choose::{Choice, Choices, CountersOn, Target};
use mtg_engine::combat::{AttackTarget, DamageForm, DamageTarget};
use mtg_engine::decision::DecisionKind;
use mtg_engine::events::{
    Counted, DeathCause, NothingToDo, ResolutionOutcome, StateRule, ZoneCause,
};
use mtg_engine::keywords::keywords_of;
use mtg_engine::object::{GameObject, ObjectKind};
use mtg_engine::state::{GameResult, GameState};
use mtg_engine::triggers::{DelayedId, Triggered, effect_words};
use mtg_engine::zones::Zone;
use mtg_engine::{Engine, Event, characteristics};

use super::plain::{plain, spaced};

/// The longest a line without words of its own may be.
const LONGEST: usize = 420;
/// The card types a permanent may have.
const TYPES: [CardType; 7] = [
    CardType::Artifact,
    CardType::Battle,
    CardType::Creature,
    CardType::Enchantment,
    CardType::Land,
    CardType::Planeswalker,
    CardType::Kindred,
];

/// What a choice without any target is told as.
const UNAIMED: &str = "no target chosen";

/// Writes the protocol of one game.
pub struct Scribe {
    text: String,
    names: BTreeMap<ObjectId, String>,
    seen: BTreeSet<String>,
    /// Each permanent's line as the protocol last showed it.
    shown: BTreeMap<ObjectId, String>,
    /// Life, hand, library and counters of each seat as last shown.
    seats: Vec<String>,
    /// Permanents that became tapped and mana made since the last line.
    tapped: Vec<ObjectId>,
    mana: Vec<String>,
    offered: String,
    /// Steps that began since the last line.
    steps: Vec<String>,
    /// What was refused the active player this turn, as last told.
    refused: String,
    untapped: Vec<ObjectId>,
    /// The words of each ability already written, by source and ability.
    told: BTreeSet<String>,
    /// The keyword and cost of the abilities seats were offered.
    labels: BTreeMap<AbilityRef, String>,
    /// The answer drawn at random for the decision under way.
    draw: Option<String>,
    /// Whether the seat's last answer was to a question the protocol tells of, so that the event of the choice need not.
    asked: bool,
    /// What had no words of its own.
    gaps: RefCell<BTreeSet<String>>,
    /// The printed lines each object was told by.
    lines: RefCell<BTreeMap<ObjectId, BTreeSet<String>>>,
    /// The card whose spell or ability is resolving, and the one that made each token and emblem.
    resolving: String,
    /// How long the protocol was as the last resolution began.
    began: usize,
    /// Where each ability on the stack comes from, and where the one that is resolving does.
    given: BTreeMap<ObjectId, AbilitySource>,
    resolving_from: AbilitySource,
    /// What each effect, rule and delayed trigger was told as, by its number, to say what ends or happens later.
    changes: BTreeMap<u64, String>,
    delayed: BTreeMap<DelayedId, String>,
    /// The keyword of the last ability of each object that came from one.
    keyworded: BTreeMap<ObjectId, String>,
    origins: BTreeMap<ObjectId, String>,
    /// The last ability that triggered in the batch being told.
    last_trigger: Option<Triggered>,
}

impl Scribe {
    pub fn new(head: String) -> Scribe {
        Scribe {
            last_trigger: None,
            text: head,
            names: BTreeMap::new(),
            seen: BTreeSet::new(),
            shown: BTreeMap::new(),
            seats: Vec::new(),
            tapped: Vec::new(),
            mana: Vec::new(),
            offered: String::new(),
            steps: Vec::new(),
            refused: String::new(),
            untapped: Vec::new(),
            told: BTreeSet::new(),
            labels: BTreeMap::new(),
            draw: None,
            asked: false,
            gaps: RefCell::new(BTreeSet::new()),
            lines: RefCell::new(BTreeMap::new()),
            resolving: String::new(),
            began: 0,
            given: BTreeMap::new(),
            resolving_from: AbilitySource::Printed,
            changes: BTreeMap::new(),
            delayed: BTreeMap::new(),
            keyworded: BTreeMap::new(),
            origins: BTreeMap::new(),
        }
    }

    /// The protocol and the names of the cards that were seen outside a library.
    pub fn finish(mut self, end: &str) -> (String, BTreeSet<String>) {
        self.pay();
        writeln!(self.text, "\n== END: {end} ==").unwrap();
        (self.text, self.seen)
    }

    fn line(&mut self, words: &str) {
        self.pay();
        let (start, rest) = words.split_at(usize::from(words.starts_with('\n')));
        self.text.push_str(start);
        self.text.push_str(&rest.replace('\n', " / "));
        self.text.push('\n');
    }

    /// Writes the steps begun, the taps and the mana made since the last line.
    fn pay(&mut self) {
        if !self.steps.is_empty() {
            let steps = std::mem::take(&mut self.steps).join(" · ");
            writeln!(self.text, "-- {steps} --").unwrap();
        }
        if !self.untapped.is_empty() {
            let untapped = std::mem::take(&mut self.untapped);
            let untapped = self.names_of(untapped);
            writeln!(self.text, "  untaps: {untapped}").unwrap();
        }
        if !self.tapped.is_empty() {
            let tapped = std::mem::take(&mut self.tapped);
            let tapped = self.names_of(tapped);
            writeln!(self.text, "  tapped: {tapped}").unwrap();
        }
        if !self.mana.is_empty() {
            let mana = std::mem::take(&mut self.mana).join(", ");
            writeln!(self.text, "  mana: {mana}").unwrap();
        }
    }

    /// The name of an object without its number.
    fn known(&self, id: ObjectId) -> &str {
        self.names.get(&id).map_or("?", String::as_str)
    }

    fn name(&self, id: ObjectId) -> String {
        match self.known(id).strip_prefix("ability of ") {
            Some(source) => format!("ability #{} of {source}", id.get()),
            None => format!("{}#{}", self.known(id), id.get()),
        }
    }

    fn names_of(&self, ids: impl IntoIterator<Item = ObjectId>) -> String {
        ids.into_iter()
            .map(|id| self.name(id))
            .collect::<Vec<_>>()
            .join(", ")
    }

    fn target(&self, target: &Target) -> String {
        match target {
            Target::Player(player) => seat(*player),
            Target::Object(object) => self.name(object.id),
        }
    }

    fn damaged(&self, target: DamageTarget) -> String {
        match target {
            DamageTarget::Player(player) => seat(player),
            DamageTarget::Object(id) => self.name(id),
        }
    }

    fn attacked(&self, target: AttackTarget) -> String {
        match target {
            AttackTarget::Player(player) => seat(player),
            AttackTarget::Planeswalker(id) => self.name(id),
        }
    }

    /// The words of a value the record has none for, cut when they are long.
    fn told_plainly(&self, value: &impl std::fmt::Debug) -> String {
        Self::cut(&plain(&format!("{value:?}"), &|id| self.name(ObjectId(id))))
    }

    /// As [`Scribe::told_plainly`], and notes the gap: a `kind` of thing the record has no words for.
    fn wordless(&self, kind: &str, value: &impl std::fmt::Debug) -> String {
        let shown = format!("{value:?}");
        let name = shown.split(['(', ' ']).next().unwrap_or("");
        self.gaps.borrow_mut().insert(format!("{kind}: {name}"));
        self.told_plainly(value)
    }

    /// What the record had no words for.
    pub fn gaps(&self) -> BTreeSet<String> {
        self.gaps.borrow().clone()
    }

    fn cut(text: &str) -> String {
        if text.len() <= LONGEST {
            return text.to_owned();
        }
        format!("{}…", &text[..text.floor_char_boundary(LONGEST)])
    }

    fn choices(&self, state: &GameState, choices: &Choices) -> String {
        let mut parts = Vec::new();
        if !choices.modes.is_empty() {
            let modes: Vec<String> = choices
                .modes
                .iter()
                .map(|mode| (mode + 1).to_string())
                .collect();
            parts.push(format!("mode {}", modes.join("+")));
        }
        if let Some(x) = choices.x {
            parts.push(format!("X={x}"));
        }
        if let Some(way) = &choices.way {
            parts.push(format!("cast by {}", spaced(&format!("{way:?}"))));
        }
        if let Some(face) = choices.face {
            parts.push(format!("face {}", face + 1));
        }
        if !choices.optional_costs.is_empty() {
            let costs: Vec<String> = choices
                .optional_costs
                .iter()
                .map(|cost| (cost + 1).to_string())
                .collect();
            parts.push(format!("optional cost {} paid", costs.join(" and ")));
        }
        let targets: Vec<String> = choices
            .targets
            .iter()
            .map(|slot| {
                let slot: Vec<String> = slot
                    .iter()
                    .map(|target| match target {
                        Target::Object(object) => {
                            let zone = state
                                .object(object.id)
                                .map_or(Zone::Battlefield, GameObject::zone);
                            match zone {
                                Zone::Battlefield => self.name(object.id),
                                zone => format!("{} ({})", self.name(object.id), place(zone)),
                            }
                        }
                        Target::Player(player) => seat(*player),
                    })
                    .collect();
                format!("[{}]", slot.join(", "))
            })
            .collect();
        if choices.targets.iter().all(Vec::is_empty) && !targets.is_empty() {
            parts.push(UNAIMED.to_owned());
        } else if !targets.is_empty() {
            parts.push(format!("targets {}", targets.join(" ")));
        }
        if !choices.division.is_empty() {
            let shares: Vec<String> = choices
                .division
                .iter()
                .map(|(target, share)| format!("{} {share}", self.target(target)))
                .collect();
            parts.push(format!("divided {}", shares.join(", ")));
        }
        if parts.is_empty() {
            String::new()
        } else {
            format!(" — {}", parts.join("; "))
        }
    }

    /// Learns the names of what the state holds.
    fn learn(&mut self, engine: &Engine) {
        let state = engine.state();
        for object in state.objects() {
            let name = if let Some(ability) = object.ability() {
                format!(
                    "ability of {}",
                    self.names
                        .get(&ability.source().id)
                        .map_or("?", String::as_str)
                )
            } else if let Some(origin) = self.emblem(object) {
                format!("Emblem of {origin}")
            } else {
                object.card().name.clone()
            };
            let known = self.names.get(&object.id());
            if known != Some(&name) {
                self.names.insert(object.id(), name);
            }
            if !matches!(object.zone(), Zone::Library(_)) && object.ability().is_none() {
                let printed = object.own_card().name.clone();
                self.seen.insert(printed);
            }
        }
    }

    /// The card that made an emblem.
    fn emblem(&self, object: &GameObject) -> Option<&String> {
        (object.card().name == "Emblem").then(|| self.origins.get(&object.id()))?
    }

    /// Names an object an event brings: a copy or an ability may be gone again before the next question.
    fn christen(&mut self, event: &Event) {
        let (object, name) = match event {
            Event::ResolutionBegan { object } => {
                self.resolving = self.printed_name(*object);
                self.resolving_from = self.given.remove(object).unwrap_or_default();
                return;
            }
            Event::EmblemCreated(made) => {
                let origin = self.resolving.clone();
                self.origins.insert(made.object, origin.clone());
                (made.object, format!("Emblem of {origin}"))
            }
            Event::TokenCreated(token) => {
                self.origins.insert(token.object, self.resolving.clone());
                (token.object, format!("{} (token)", token.name))
            }
            Event::AbilityPutOnStack(put) => {
                self.given.insert(put.object, put.origin);
                let name = format!("ability of {}", self.known(put.source.id));
                (put.object, name)
            }
            Event::SpellCopied(copy) => (copy.object, copy.definition.name.clone()),
            Event::CardCopied(copy) => (copy.object, copy.definition.name.clone()),
            Event::AbilityCopied(copy) => (copy.object, self.known(copy.of.id).to_owned()),
            _ => return,
        };
        self.names.insert(object, name);
    }

    /// Writes the events of one answer, in order, against the state after them.
    pub fn events(&mut self, engine: &Engine, events: &[Event]) {
        if engine
            .state()
            .objects()
            .any(|object| !self.names.contains_key(&object.id()))
        {
            self.learn(engine);
        }
        for event in events {
            self.christen(event);
        }
        self.last_trigger = None;
        for event in events {
            match event {
                Event::TurnBegan {
                    number,
                    active,
                    extra,
                } => {
                    let extra = if *extra { " (extra turn)" } else { "" };
                    let words = format!("\n== TURN {number}: {}{extra} ==", seat(*active));
                    self.line(&words);
                    self.shown.clear();
                    self.seats.clear();
                    self.offered.clear();
                    self.refused.clear();
                    self.told.clear();
                }
                Event::StepBegan { step } => {
                    if self.steps.is_empty() {
                        self.pay();
                    }
                    self.steps.push(format!("{step:?}"));
                }
                Event::ResolutionEnded {
                    object,
                    outcome: ResolutionOutcome::Resolved,
                } if self.is_silent() => {
                    let words = format!("  {} resolves and nothing happens", self.name(*object));
                    self.line(&words);
                }
                event => {
                    if let Some(words) = self.event(engine.state(), event) {
                        self.line(&format!("  {words}"));
                    }
                    if matches!(event, Event::ResolutionBegan { .. }) {
                        self.began = self.text.len();
                    }
                }
            }
        }
        self.learn(engine);
        let state = engine.state();
        let settled = engine
            .decision()
            .is_some_and(|asked| matches!(asked.kind, DecisionKind::Priority(_)));
        if settled || state.result().is_some() {
            self.table(state, true);
        }
    }

    /// The words of one event; none for the engine's own bookkeeping.
    #[expect(clippy::too_many_lines, reason = "one arm for each event")]
    fn event(&mut self, state: &GameState, event: &Event) -> Option<String> {
        match event {
            Event::StepDone {
                amounts, branch, ..
            } => counted(amounts, branch.as_deref()),
            Event::PriorityGranted { .. }
            | Event::PriorityPassed { .. }
            | Event::Remembered(_)
            | Event::MulliganDeclared { .. }
            | Event::DamageCleared
            | Event::CombatEnded
            | Event::MulliganPhaseBegan
            | Event::MulliganPhaseEnded
            | Event::AttackersChosen { .. }
            | Event::FailedDrawsChecked { .. }
            | Event::MulliganTaken { .. }
            | Event::MulliganKept { .. } => None,
            Event::NothingToDo { player, kind } => Some(format!(
                "{} has no creature able to {}",
                seat(*player),
                match kind {
                    NothingToDo::Attack => "attack",
                    NothingToDo::Block => "block",
                }
            )),
            Event::SpellResolved { object } => Some(self.resolved(state, *object)),
            Event::ManaAbilityActivated {
                player,
                source,
                tapped,
                ..
            } => {
                // A plain tap is told by the mana it makes.
                (!tapped).then(|| {
                    format!(
                        "{} uses a mana ability of {}",
                        seat(*player),
                        self.name(source.id)
                    )
                })
            }
            Event::ManaPoolEmptied {
                player,
                kept,
                becomes,
                ..
            } => (!kept.is_empty()).then(|| {
                let kept: String = kept.iter().map(|kind| kind.symbol()).collect();
                let becomes = becomes.map_or_else(String::new, |kind| {
                    format!(", which becomes {}", kind.symbol())
                });
                format!("{} keeps the mana {kept}{becomes}", seat(*player))
            }),
            Event::ChoiceMade { player, choice } => {
                if std::mem::take(&mut self.asked) {
                    return None;
                }
                Some(format!(
                    "{} has only one choice, taken without a question: {}",
                    seat(*player),
                    self.chosen(choice)
                ))
            }
            Event::TriggersOrdered { player, order } => {
                if order.len() < 2 || std::mem::take(&mut self.asked) {
                    return None;
                }
                let order: Vec<String> = order.iter().map(|at| (at + 1).to_string()).collect();
                Some(format!(
                    "{}'s triggers go on the stack in the order {}",
                    seat(*player),
                    order.join(", ")
                ))
            }
            Event::ManaAdded { .. }
            | Event::ManaSpent { .. }
            | Event::PermanentTapped { .. }
            | Event::PermanentUntapped { .. } => {
                self.gather(event);
                None
            }
            Event::SpellCast { .. }
            | Event::LandPlayed { .. }
            | Event::AbilityActivated { .. }
            | Event::AbilityTriggered(_)
            | Event::AbilityPutOnStack(_)
            | Event::ResolutionBegan { .. }
            | Event::ResolutionEnded { .. } => self.stack_words(state, event),
            Event::ZoneChanged { .. }
            | Event::CreatureDied { .. }
            | Event::TokenCreated(_)
            | Event::Entered { .. }
            | Event::CardDrawn { .. }
            | Event::CardDiscarded { .. }
            | Event::HandDealt { .. } => Some(self.move_words(state, event)),
            Event::DamageDealt { .. }
            | Event::LifeGained { .. }
            | Event::LifeLost { .. }
            | Event::CountersChanged(_)
            | Event::AttackersDeclared { .. }
            | Event::BlockersDeclared { .. } => self.combat_words(state, event),
            Event::DelayedTriggerCreated(set) => {
                let words = self.delayed_words(state, set);
                self.delayed.insert(set.id, words);
                Some(self.delayed(state, set))
            }
            _ => self
                .change_words(state, event)
                .or_else(|| Some(self.effect_words(state, event))),
        }
    }

    /// Whether nothing was told since the resolution under way began.
    fn is_silent(&self) -> bool {
        self.began == self.text.len()
            && self.tapped.is_empty()
            && self.untapped.is_empty()
            && self.mana.is_empty()
    }

    /// Where a spell is once it has resolved.
    fn resolved(&self, state: &GameState, id: ObjectId) -> String {
        let name = self.name(id);
        match state.object(id) {
            None => format!("{name} has resolved and is gone"),
            Some(object) if object.zone() == Zone::Battlefield => {
                format!(
                    "{name} resolves: it enters under {}",
                    seat(object.controller())
                )
            }
            Some(object) => format!("{name} has resolved → {}", place(object.zone())),
        }
    }

    /// Notes a tap, an untap or mana for the line that sums them up.
    fn gather(&mut self, event: &Event) {
        match event {
            Event::ManaAdded {
                player,
                mana,
                source,
                only,
                ..
            } => {
                let from = source.map_or_else(String::new, |id| format!(" from {}", self.name(id)));
                let only = if only.is_empty() {
                    String::new()
                } else {
                    let spent = [
                        "spend this mana",
                        "mana is spent",
                        "spend mana",
                        "that mana",
                    ];
                    match source.and_then(|id| Some((id, self.line_with(id, &spent)?))) {
                        Some((id, line)) if self.told.insert(format!("{} {line}", id.get())) => {
                            format!(" with “{line}”")
                        }
                        Some(_) => " with that condition".to_owned(),
                        None => format!(" only for {}", self.told_plainly(only)),
                    }
                };
                self.tapped.retain(|id| Some(*id) != *source);
                self.mana
                    .push(format!("{} {}{from}{only}", seat(*player), mana.symbol()));
            }
            Event::ManaSpent { player, mana, .. } => {
                let mana: String = mana.iter().map(|kind| kind.symbol()).collect();
                self.mana.push(format!("{} SPENT {mana}", seat(*player)));
            }
            Event::PermanentTapped { object } => {
                self.tapped.push(*object);
            }
            Event::PermanentUntapped { object } => {
                self.untapped.push(*object);
            }
            _ => {}
        }
    }

    /// The words of a play and of what happens to an object on the stack.
    fn stack_words(&mut self, state: &GameState, event: &Event) -> Option<String> {
        Some(match event {
            Event::SpellCast {
                player,
                object,
                choices,
            } => {
                let from = state.object(*object).and_then(GameObject::cast_record);
                let from = from.map_or_else(String::new, |(zone, _)| {
                    format!(" from {}", spaced(&format!("{zone:?}")))
                });
                format!(
                    "{} CASTS {}{from}{}",
                    seat(*player),
                    self.name(*object),
                    self.choices(state, choices)
                )
            }
            Event::LandPlayed { player, object, .. } => {
                format!("{} plays land {}", seat(*player), self.name(*object))
            }
            Event::AbilityTriggered(triggered) => self.triggered(state, triggered),
            Event::AbilityPutOnStack(put) => self.put_on_stack(state, put),
            Event::AbilityActivated { player, source, .. } => {
                format!("{} ACTIVATES {}", seat(*player), self.name(source.id))
            }
            Event::ResolutionBegan { object } => format!("resolving {}", self.name(*object)),
            Event::ResolutionEnded { object, outcome } => {
                let outcome = match outcome {
                    ResolutionOutcome::Resolved => return None,
                    ResolutionOutcome::Fizzled => "does nothing: its targets are illegal",
                    ResolutionOutcome::Countered => "is countered",
                    ResolutionOutcome::Lapsed => "does nothing: its condition is no longer met",
                };
                format!("{} {outcome}", self.name(*object))
            }
            _ => return None,
        })
    }

    /// The words of an ability that triggers.
    fn triggered(&mut self, state: &GameState, triggered: &Triggered) -> String {
        let source = triggered.source.id;
        let address = AbilityRef {
            object: source,
            ability: triggered.ability,
            source: triggered.origin,
        };
        let face = other_face(state, triggered);
        let rules = match face {
            Some(face) => face.rules.get(triggered.ability).cloned(),
            None => ability(state, address),
        };
        let words = match triggered.delayed {
            Some(id) => self.later(id),
            None => rules.map_or_else(String::new, |rules| self.told(state, address, &rules)),
        };
        let name = match face {
            Some(face) => format!("{}#{}", face.name, source.get()),
            None => self.name(source),
        };
        let by = self.triggered_by(&triggered.cause);
        let delayed = if triggered.delayed.is_some() {
            " (delayed)"
        } else {
            ""
        };
        let again = self.again(state, triggered);
        format!(
            "TRIGGERS{delayed}: {name} ({}){words}{by}{again}",
            seat(triggered.controller),
        )
    }

    /// What a delayed trigger was told as when it was set up.
    fn later(&self, id: DelayedId) -> String {
        self.delayed
            .get(&id)
            .map_or_else(String::new, |words| format!(" {words}"))
    }

    /// What made an ability trigger: who dealt how much damage to whom, or who the event was about.
    fn triggered_by(&self, cause: &Cause) -> String {
        let subjects: Vec<String> = cause.subjects.iter().map(|one| self.target(one)).collect();
        let subjects = subjects.join(", ");
        let dealers = cause
            .source
            .iter()
            .chain(&cause.dealers)
            .map(|dealer| dealer.id);
        let dealers = self.names_of(dealers.collect::<BTreeSet<_>>());
        if !dealers.is_empty() && cause.amount == 0 {
            // A ward or a spell that targets something: nothing was dealt.
            return format!(" — {dealers} to {subjects}");
        }
        if !dealers.is_empty() {
            return format!(" — {dealers} dealt {} to {subjects}", cause.amount);
        }
        let amount = match cause.amount {
            0 => String::new(),
            amount => format!(", number {amount}"),
        };
        match cause.subjects.as_slice() {
            [] => amount,
            [Target::Player(_)] => format!(" — for {subjects}{amount}"),
            _ => format!(" — because of {subjects}{amount}"),
        }
    }

    /// The words of an ability that goes on the stack, or of a mana ability, which never does (CR 605.3b, 605.4a).
    fn put_on_stack(&mut self, state: &GameState, put: &PutOnStack) -> String {
        let source = put.source.id;
        let address = AbilityRef {
            object: source,
            ability: put.ability,
            source: put.origin,
        };
        let held = state.object(put.object).and_then(|object| object.ability());
        let rules = held.map_or_else(
            || ability(state, address),
            |held| Some(Arc::new(held.rules().clone())),
        );
        let words = match (put.delayed, &rules) {
            (Some(id), _) => self.later(id),
            (None, Some(rules)) => self.told(state, address, rules),
            (None, None) => String::new(),
        };
        let mut choices = self.choices(state, &put.choices);
        if choices.contains(UNAIMED)
            && let Some(aims) = rules.as_deref().and_then(Self::aims)
        {
            choices = choices.replace(UNAIMED, &format!("{UNAIMED} as {aims}"));
        }
        let of = format!("{} ({})", self.name(source), seat(put.controller));
        let mana =
            rules.is_some_and(|rules| rules.is_mana_ability() || rules.is_triggered_mana_ability());
        if mana {
            return format!("mana ability of {of}, done at once without the stack{words}{choices}");
        }
        let kind = if put.cause.is_some() || put.delayed.is_some() {
            "trigger"
        } else {
            "activated ability"
        };
        format!(
            "stack ← {kind} of {of} #{}{words}{choices}",
            put.object.get()
        )
    }

    /// What was chosen, in words.
    fn chosen(&self, choice: &Choice) -> String {
        let held = |cards: &[ObjectId]| match cards {
            [] => "none".to_owned(),
            cards => self.names_of(cards.iter().copied()),
        };
        match choice {
            Choice::Number(number) | Choice::SecretNumber(number) => number.to_string(),
            Choice::Name(name) => name.clone(),
            Choice::Cards(cards) | Choice::Order(cards) => held(cards),
            Choice::Scry(split) => {
                format!("on top {}; below {}", held(&split.top), held(&split.bottom))
            }
            Choice::YesNo(yes) => if *yes { "yes" } else { "no" }.to_owned(),
            Choice::Option(at) | Choice::Vote(at) | Choice::Replacement(at) => {
                format!("number {}", at + 1)
            }
            Choice::Targets(targets) => {
                let targets: Vec<String> = targets.iter().map(|one| self.target(one)).collect();
                targets.join(", ")
            }
            Choice::Division(shares) => {
                let shares: Vec<String> = shares
                    .iter()
                    .map(|(target, share)| format!("{share} to {}", self.target(target)))
                    .collect();
                shares.join(", ")
            }
            Choice::Counters(gone) => self.counters(gone),
        }
    }

    /// Why a card changes its place.
    fn cause(&self, cause: &ZoneCause) -> String {
        match cause {
            ZoneCause::StateBased(rule) => match rule {
                StateRule::Died(cause) => format!("dies: {}", death(*cause)),
                StateRule::ZeroLoyalty => "no loyalty left".to_owned(),
                StateRule::LegendRule => "the legend rule".to_owned(),
                StateRule::UnattachedAura => "an Aura attached to nothing legal".to_owned(),
                StateRule::ZeroDefense => "no defense left".to_owned(),
                StateRule::ExtraRole => "a newer Role on the same creature".to_owned(),
                StateRule::WorldRule => "the world rule".to_owned(),
                StateRule::Unnamed => "a state-based action".to_owned(),
            },
            ZoneCause::Buried => "destroyed, can't be regenerated".to_owned(),
            ZoneCause::LandPlayed => "played as a land".to_owned(),
            cause => self.told_plainly(cause),
        }
    }

    /// The words of a card or token that changes its place.
    fn move_words(&self, state: &GameState, event: &Event) -> String {
        match event {
            Event::ZoneChanged {
                object,
                from,
                to,
                cause,
            } => {
                let cause = self.cause(cause);
                format!(
                    "{}: {} → {} ({cause})",
                    self.name(*object),
                    place(*from),
                    place(*to)
                )
            }
            Event::CreatureDied { object, cause } => {
                let last = self.shown.get(object).cloned().unwrap_or_default();
                // A card has left the game with its owner; a token has ceased to exist.
                let gone = if last.contains(" token") {
                    "gone (token)"
                } else {
                    "gone from the game with its owner"
                };
                let to = state
                    .object(*object)
                    .map_or_else(|| gone.to_owned(), |card| place(card.zone()));
                let owner = if last.is_empty() {
                    ""
                } else {
                    "; last shown as "
                };
                format!(
                    "{} DIES by state-based action ({}), now {to}{owner}{last}",
                    self.name(*object),
                    death(*cause)
                )
            }
            Event::CardDrawn { player, object } => {
                format!("{} draws {}", seat(*player), self.name(*object))
            }
            Event::TokenCreated(token) => {
                let def = &token.definition;
                let size = def
                    .power
                    .zip(def.toughness)
                    .map_or_else(String::new, |(p, t)| format!(" {p}/{t}"));
                let attacking = token.attacking.map_or_else(String::new, |to| {
                    format!(" attacking {}", self.attacked(to))
                });
                let colors: String = def
                    .colors()
                    .iter()
                    .map(|color| mtg_core::mana::ManaType::from(color).symbol())
                    .collect();
                let colors = if colors.is_empty() {
                    "colorless".to_owned()
                } else {
                    colors
                };
                let tapped = if token.tapped { " tapped" } else { "" };
                let copy = token
                    .copy_of
                    .as_ref()
                    .map_or_else(String::new, |of| format!(" copy of {}", self.name(of.id)));
                let text = own_text(def);
                format!(
                    "{} creates token {}{size} {colors}{copy}{tapped}{attacking}{text}",
                    seat(token.controller),
                    self.name(token.object)
                )
            }
            Event::HandDealt { player, cards } => {
                format!(
                    "{} is dealt {}",
                    seat(*player),
                    self.names_of(cards.iter().copied())
                )
            }
            Event::CardDiscarded { player, object } => {
                format!("{} discards {}", seat(*player), self.name(*object))
            }
            Event::Entered {
                object,
                tapped,
                controller,
                chosen,
            } => {
                let tapped = if *tapped { " tapped" } else { "" };
                let chosen = chosen.as_ref().map_or_else(String::new, |chosen| {
                    format!(" with {} chosen", self.told_plainly(chosen))
                });
                format!(
                    "{} enters{tapped} under {}{chosen}",
                    self.name(*object),
                    seat(*controller)
                )
            }
            event => self.wordless("event", event),
        }
    }

    /// The words of damage, life, counters and combat.
    fn combat_words(&self, state: &GameState, event: &Event) -> Option<String> {
        Some(match event {
            Event::DamageDealt {
                source,
                target,
                amount,
                deathtouch,
                form,
                toxic,
                ..
            } => {
                let form = match form {
                    DamageForm::Normal => "",
                    DamageForm::Wither | DamageForm::Infect | DamageForm::CountersApart => {
                        " (as counters)"
                    }
                    DamageForm::NoLifeLoss => " (no life is lost for it)",
                    DamageForm::LossTimes(_) => " (more life is lost for it)",
                };
                let toxic = if *toxic > 0 {
                    format!(" (toxic {toxic})")
                } else {
                    String::new()
                };
                let lifelink = if keywords_of(state, *source).contains(&&Keyword::Lifelink) {
                    " (lifelink)"
                } else {
                    ""
                };
                let changed = self.changed_damage(state, event).unwrap_or_default();
                format!(
                    "{} deals {amount} damage to {}{}{form}{toxic}{lifelink}{changed}",
                    self.name(*source),
                    self.damaged(*target),
                    if *deathtouch { " (deathtouch)" } else { "" }
                )
            }
            Event::LifeGained { player, amount } => {
                format!("{} gains {amount} life", seat(*player))
            }
            Event::LifeLost { player, amount } => format!("{} loses {amount} life", seat(*player)),
            Event::CountersChanged(change) => {
                format!(
                    "counters on {}: {:+} {}",
                    self.target(&change.on),
                    change.delta,
                    self.counter(&change.counter)
                )
            }
            Event::AttackersDeclared { attackers, .. } if attackers.is_empty() => return None,
            Event::AttackersDeclared { player, attackers } => {
                // A team attacks together, each creature under its own controller.
                let mut sides: BTreeMap<PlayerId, Vec<String>> = BTreeMap::new();
                for (id, target) in attackers {
                    let side = mtg_engine::characteristics::controller_of(state, *id);
                    let words = format!("{} → {}", self.name(*id), self.attacked(*target));
                    sides
                        .entry(side.unwrap_or(*player))
                        .or_default()
                        .push(words);
                }
                let sides: Vec<String> = sides
                    .into_iter()
                    .map(|(side, attackers)| {
                        format!("{} ATTACKS: {}", seat(side), attackers.join(", "))
                    })
                    .collect();
                sides.join(" | ")
            }
            Event::BlockersDeclared { player, blocks } => {
                let blocks: Vec<String> = blocks
                    .iter()
                    .map(|(blocker, attacker)| {
                        format!("{} blocks {}", self.name(*blocker), self.name(*attacker))
                    })
                    .collect();
                format!(
                    "{} BLOCKS: {}",
                    seat(*player),
                    if blocks.is_empty() {
                        "nothing".into()
                    } else {
                        blocks.join(", ")
                    }
                )
            }
            event => self.wordless("event", event),
        })
    }

    /// The words of an ability in quotes, after the keyword that gives it, the first time in a turn that its source is told
    /// of.
    fn told(&mut self, state: &GameState, address: AbilityRef, rules: &Ability) -> String {
        let source = address.object;
        let keyword = keyword_adding(state, address).map(|keyword| self.keyword(&keyword));
        let words = if let Some(keyword) = &keyword {
            self.keyworded.insert(source, keyword.clone());
            // A keyword says what its ability does (CR 702).
            written(state, source, rules).unwrap_or_default()
        } else {
            self.rules_text(state, address, rules)
        };
        let key = format!("{} {keyword:?} {words}", source.get());
        if words.is_empty() && keyword.is_none() {
            return String::new();
        }
        if !self.told.insert(key) {
            return " (text above)".to_owned();
        }
        match keyword {
            None => format!(" “{words}”"),
            Some(keyword) if words.is_empty() => format!(" “{keyword}”"),
            Some(keyword) => format!(" “{keyword}: {words}”"),
        }
    }

    /// The words of the rules `rules` at `address`, told plainly as a gap when there are none.
    fn rules_text(&self, state: &GameState, address: AbilityRef, rules: &Ability) -> String {
        self.spoken(state, address, rules)
            .unwrap_or_else(|| self.unspoken(address.object, rules))
    }

    /// The words of the rules `rules`: those written for it, else the printed line that holds it.
    fn spoken(&self, state: &GameState, address: AbilityRef, rules: &Ability) -> Option<String> {
        written(state, address.object, rules).or_else(|| self.quoted(state, address, rules))
    }

    /// Notes that an ability of `source` has no words, and tells it plainly.
    fn unspoken(&self, source: ObjectId, rules: &Ability) -> String {
        let words = self.told_plainly(rules);
        let gap = format!("ability of {}: {words}", self.known(source));
        self.gaps.borrow_mut().insert(gap);
        words
    }

    /// A counter by its name.
    fn counter(&self, kind: &mtg_cards::value::CounterKind) -> String {
        use mtg_cards::value::CounterKind;
        match kind {
            CounterKind::PlusOnePlusOne => "+1/+1".to_owned(),
            CounterKind::MinusOneMinusOne => "-1/-1".to_owned(),
            CounterKind::Other(name) => name.clone(),
            kind => self.told_plainly(kind),
        }
    }

    /// Counters on permanents: how many of which kind on which.
    fn counters(&self, lines: &[CountersOn]) -> String {
        let lines: Vec<String> = lines
            .iter()
            .map(|line| {
                format!(
                    "{} {} on {}",
                    line.count,
                    self.counter(&line.counter),
                    self.name(line.on)
                )
            })
            .collect();
        lines.join(", ")
    }

    /// Life, hand, library and counters of each seat that differ from what was last shown; more at the start of a turn.
    fn seat_lines(&mut self, state: &GameState, whole: bool) -> Vec<String> {
        let mut lines = Vec::new();
        for player in state.players() {
            let id = player.id();
            let counters: Vec<String> = player
                .counters()
                .map(|(kind, count)| format!("{}×{count}", self.counter(kind)))
                .collect();
            let mut line = format!(
                "{} life {} hand {} library {}",
                seat(id),
                player.life(),
                state.zone(Zone::Hand(id)).len(),
                state.zone(Zone::Library(id)).len()
            );
            if !player.is_in_game() {
                line = format!("{} out", seat(id));
            }
            if !counters.is_empty() {
                write!(line, " {}", counters.join(" ")).unwrap();
            }
            if whole && player.is_in_game() && state.turn().active() == id {
                write!(
                    line,
                    " | hand: {}",
                    self.names_of(state.zone(Zone::Hand(id)).iter().copied())
                )
                .unwrap();
            }
            if whole && let Some(top) = state.revealed_top(id) {
                write!(line, " | top of library, revealed: {}", self.name(top)).unwrap();
            }
            if whole && player.is_in_game() {
                write!(
                    line,
                    " | graveyard: {}",
                    self.names_of(state.zone(Zone::Graveyard(id)).iter().copied())
                )
                .unwrap();
                write!(
                    line,
                    " | command: {}",
                    self.names_of(state.zone(Zone::Command(id)).iter().copied())
                )
                .unwrap();
            }
            let brief = line.split(" | ").next().unwrap_or("").to_owned();
            if self.seats.get(id.index()) != Some(&brief) {
                lines.push(format!("  . {line}"));
                if self.seats.len() <= id.index() {
                    self.seats.resize(id.index() + 1, String::new());
                }
                self.seats[id.index()] = brief;
            }
        }
        lines
    }

    /// How often each commander was cast and whom it dealt combat damage.
    fn commander_lines(&self, state: &GameState) -> Vec<String> {
        let mut lines = Vec::new();
        for id in state.commanders() {
            let struck: Vec<String> = state
                .players()
                .iter()
                .map(|player| (player.id(), state.commander_damage(id, player.id())))
                .filter(|(_, damage)| *damage > 0)
                .map(|(player, damage)| format!("{damage} to {}", seat(player)))
                .collect();
            let casts = state.commander_casts(id);
            if casts > 0 {
                lines.push(format!(
                    "  . commander {}: cast {casts}×, combat damage dealt: {}",
                    self.name(id),
                    if struck.is_empty() {
                        "none".into()
                    } else {
                        struck.join(", ")
                    }
                ));
            }
        }
        lines
    }

    /// Writes what is on the table and differs from what the protocol last showed (`+` new, `~` changed, `-` gone).
    fn table(&mut self, state: &GameState, only_changes: bool) {
        let whole = self.shown.is_empty() && self.seats.is_empty();
        if whole && !only_changes {
            return;
        }
        let mut lines = self.seat_lines(state, whole);
        if whole {
            lines.extend(self.commander_lines(state));
        }
        if whole && !state.zone(Zone::Exile).is_empty() {
            lines.push(format!("  . exile: {}", self.exiled(state)));
        }
        let ids: Vec<ObjectId> = state.zone(Zone::Battlefield).to_vec();
        let mut now = BTreeMap::new();
        for id in &ids {
            now.insert(*id, self.permanent(state, *id));
        }
        for (id, _) in self.shown.iter().filter(|(id, _)| !now.contains_key(id)) {
            lines.push(format!("  - {}", self.name(*id)));
        }
        let mut order = ids;
        order.sort_by_key(|id| {
            (
                state
                    .object(*id)
                    .map(|object| characteristics(state, *id).map(|_| object.controller())),
                *id,
            )
        });
        let mut plain: BTreeMap<String, Vec<ObjectId>> = BTreeMap::new();
        for id in order {
            let line = &now[&id];
            let mark = match self.shown.get(&id) {
                Some(shown) if shown == line => continue,
                Some(_) => '~',
                None if whole => ' ',
                None => '+',
            };
            if whole && line.ends_with("basic") {
                plain
                    .entry(line.replace(&format!("#{}", id.get()), ""))
                    .or_default()
                    .push(id);
                continue;
            }
            // A land that only tapped or untapped says nothing.
            let same = |shown: &String| shown.replace(" T ", " ") == line.replace(" T ", " ");
            let land = line.contains("[Land]") || line.ends_with("basic");
            if land && self.shown.get(&id).is_some_and(same) {
                continue;
            }
            lines.push(format!("  {mark} {line}"));
        }
        for (line, ids) in plain {
            let ids: Vec<String> = ids.iter().map(|id| format!("#{}", id.get())).collect();
            lines.push(format!("    {line} ×{}: {}", ids.len(), ids.join(" ")));
        }
        if !lines.is_empty() {
            self.line(if whole { "  TABLE" } else { "  table:" });
            for line in lines {
                self.line(&line);
            }
        }
        self.shown = now;
    }

    /// The cards in exile, each with its counters and whether it lies face down.
    fn exiled(&self, state: &GameState) -> String {
        let cards = state
            .zone(Zone::Exile)
            .iter()
            .filter_map(|id| state.object(*id));
        let cards = cards.map(|card| {
            let mut words = self.name(card.id());
            for (kind, count) in card.card_counters() {
                write!(words, " {}×{count}", self.counter(kind)).unwrap();
            }
            if card.face_down().is_some() {
                words.push_str(" (face down)");
            }
            words
        });
        cards.collect::<Vec<_>>().join(", ")
    }

    /// The keywords of a permanent and the abilities something gave it.
    fn keywords(&self, state: &GameState, id: ObjectId) -> String {
        let mut line = String::new();
        let keywords: BTreeSet<String> = keywords_of(state, id)
            .into_iter()
            .map(|keyword| self.keyword(keyword))
            .collect();
        if !keywords.is_empty() {
            write!(
                line,
                " {{{}}}",
                keywords.into_iter().collect::<Vec<_>>().join(", ")
            )
            .unwrap();
        }
        let given: Vec<String> = abilities_of(state, id)
            .into_iter()
            .filter(|(address, _)| matches!(address.source, AbilitySource::Granted(_)))
            .map(|(address, rules)| self.rules_text(state, address, &rules))
            .collect();
        if !given.is_empty() {
            write!(line, " given “{}”", given.join("” “")).unwrap();
        }
        line
    }

    /// A keyword as a player reads it, with its number or quality; a cost stands on the card.
    fn keyword(&self, keyword: &Keyword) -> String {
        if let Some(words) = keyword_text(keyword) {
            return words;
        }
        if let Keyword::Ward(cost) = keyword
            && let Some(cost) = render_cost(cost)
        {
            return format!("ward {cost}");
        }
        if let Keyword::Macro { amount, .. } = keyword
            && *amount > 0
        {
            return format!("{} {amount}", keyword.shown_name().to_lowercase());
        }
        let shown = format!("{keyword:?}");
        let name = keyword.shown_name().to_lowercase();
        let Some((_, held)) = shown.split_once('(') else {
            return name;
        };
        let held = held.trim_end_matches(')');
        if !held.is_empty() && held.chars().all(|c| c.is_ascii_digit()) {
            format!("{name} {held}")
        } else if shown.contains('{') || shown.contains("Cost") {
            name
        } else {
            self.told_plainly(keyword)
        }
    }

    /// The line of one permanent: whose it is, its size and what differs from its card.
    #[expect(
        clippy::too_many_lines,
        reason = "one part for each thing a permanent shows"
    )]
    fn permanent(&self, state: &GameState, id: ObjectId) -> String {
        let (Some(object), Some(now)) = (state.object(id), characteristics(state, id)) else {
            return self.name(id);
        };
        let Some(held) = object.permanent() else {
            return self.name(id);
        };
        let card = object.card();
        let controller =
            mtg_engine::characteristics::controller_of(state, id).unwrap_or(object.controller());
        let mut line = format!("{} {}", seat(controller), now.name_for(&self.name(id)));
        if let (Some(power), Some(toughness)) = (now.power, now.toughness) {
            // Only a creature and a Vehicle have power and toughness (CR 208.3).
            if now.is_creature() || now.has_subtype(&card.subtypes, &Subtype("Vehicle".to_owned()))
            {
                write!(line, " {power}/{toughness}").unwrap();
            }
        }
        if held.tapped() {
            line.push_str(" T");
        }
        if held.sick_for(controller) && now.is_creature() {
            line.push_str(" sick");
        }
        if held.damage() > 0 {
            write!(line, " damage {}", held.damage()).unwrap();
        }
        if object.owner() != controller {
            write!(line, " owner {}", seat(object.owner())).unwrap();
        }
        let counters: Vec<String> = held
            .counters()
            .map(|(kind, count)| format!("{}×{count}", self.counter(kind)))
            .collect();
        if !counters.is_empty() {
            write!(line, " counters {}", counters.join(" ")).unwrap();
        }
        let types: Vec<String> = TYPES
            .iter()
            .filter(|kind| now.types.contains(**kind))
            .map(|kind| format!("{kind:?}"))
            .collect();
        let mut subtypes: Vec<String> = Vec::new();
        let every_type = now.all_creature_types && now.is_creature();
        if every_type {
            subtypes.push("every creature type".to_owned());
        }
        for subtype in card.subtypes.iter().chain(&now.subtypes) {
            if every_type && subtype.is_creature_type() {
                continue;
            }
            if now.has_subtype(&card.subtypes, subtype) && !subtypes.contains(&subtype.0) {
                subtypes.push(subtype.0.clone());
            }
        }
        let basic = types == ["Land"]
            && card
                .supertypes
                .iter()
                .any(|kind| format!("{kind:?}") == "Basic");
        if !basic || now.types != card.type_set() {
            let dash = if subtypes.is_empty() { "" } else { " — " };
            let legendary =
                mtg_engine::characteristics::has_supertype(state, id, Supertype::Legendary);
            let legendary = if legendary { "Legendary " } else { "" };
            let kinds = types.join(" ");
            write!(line, " [{legendary}{kinds}{dash}{}]", subtypes.join(" ")).unwrap();
        }
        let colors: String = now
            .colors
            .iter()
            .map(|color| mtg_core::mana::ManaType::from(color).symbol())
            .collect();
        if now.colors != card.colors() {
            write!(line, " colors {colors}").unwrap();
        }
        line.push_str(&self.keywords(state, id));
        if object.kind() == ObjectKind::Token {
            line.push_str(" token");
        }
        if let Some(face) = object.face().filter(|face| *face > 0) {
            write!(line, " face {}", face + 1).unwrap();
        }
        if held.copy().is_some() {
            line.push_str(" copy");
            if object.own_card().name != card.name {
                write!(line, " (its card is {})", object.own_card().name).unwrap();
            }
        }
        if object.face_down().is_some() {
            write!(line, " FACE DOWN (its card is {})", object.own_card().name).unwrap();
        }
        if let Some(host) = held.attached_to() {
            write!(line, " on {}", self.name(host.id)).unwrap();
        }
        if let Some(host) = held.attached_player() {
            write!(line, " on {}", seat(host)).unwrap();
        }
        if let Some(chosen) = held.chosen() {
            write!(line, " chosen {}", self.told_plainly(chosen)).unwrap();
        }
        let goaders: Vec<String> = goaded_by(state, id).into_iter().map(seat).collect();
        if !goaders.is_empty() {
            write!(line, " goaded by {}", goaders.join(", ")).unwrap();
        }
        if state.ring_bearer(controller) == Some(id) {
            let level = state.ring_level(controller);
            write!(line, " RING-BEARER (level {level}, CR 701.54c)").unwrap();
        }
        if state.is_commander(id) {
            line.push_str(" commander");
        }
        if state
            .combat()
            .attackers()
            .iter()
            .any(|attacker| attacker.object() == id)
        {
            line.push_str(" ATTACKING");
        }
        if basic && !card.is_type(CardType::Creature) {
            line.push_str(" basic");
        }
        line
    }
}

/// The words of the rules `rules` of `source`: the printed line, else the card writer's, else what a keyword or the frame
/// of a card says.
fn written(state: &GameState, source: ObjectId, rules: &Ability) -> Option<String> {
    let card = state.object(source).map(GameObject::card);
    if let Some(line) = card.and_then(|card| card.printed_line(rules)) {
        return Some(line.text.clone());
    }
    let words = rules_words(rules)
        .or_else(|| Some(effect_words(rules, "~", card)).filter(|words| !words.is_empty()))?;
    // In the text of a token `~` is the token.
    let inner = |(at, part): (usize, &str)| match at % 2 {
        1 => part.replace('~', "this token"),
        _ => part.to_owned(),
    };
    let tokens = words.contains(" token");
    Some(if tokens {
        let parts: Vec<String> = words.split('"').enumerate().map(inner).collect();
        parts.join("\"")
    } else {
        words
    })
}

/// What a token says beside its keywords; a copy's text is on the card it copies.
fn own_text(token: &CardDefinition) -> String {
    let words = token.rules.iter().filter_map(|rules| match &**rules {
        Ability::Keyword(_) => None,
        rules => rules_words(rules),
    });
    let words = words
        .collect::<Vec<_>>()
        .join(" ")
        .replace('~', "this token");
    if words.is_empty() {
        words
    } else {
        format!(" “{words}”")
    }
}

/// Why a creature dies by itself.
const fn death(cause: DeathCause) -> &'static str {
    match cause {
        DeathCause::LethalDamage => "lethal damage",
        DeathCause::Deathtouch => "damage of a source with deathtouch",
        DeathCause::ZeroToughness => "toughness 0 or less",
    }
}

/// What a step of a resolution counted and how it judged the way its spell was cast: "counts 3 (the number of creatures
/// you control)".
fn counted(amounts: &[Counted], branch: Option<&str>) -> Option<String> {
    let amounts = amounts
        .iter()
        .map(|amount| format!("counts {} ({})", amount.value, amount.reason));
    let told: Vec<String> = amounts.chain(branch.map(str::to_owned)).collect();
    (!told.is_empty()).then(|| told.join("; "))
}

/// The face whose printed ability triggered, when the source shows another one by now.
fn other_face<'s>(state: &'s GameState, triggered: &Triggered) -> Option<&'s CardDefinition> {
    let object = state.object(triggered.source.id)?;
    let was = triggered.snapshot.face?;
    let printed = triggered.origin == AbilitySource::Printed && triggered.delayed.is_none();
    (printed && object.face() != Some(was))
        .then(|| object.whole_card().faces.get(usize::from(was)))
        .flatten()
}

/// A seat's short name.
fn seat(player: PlayerId) -> String {
    format!("P{}", player.index())
}

/// A zone's short name.
fn place(zone: Zone) -> String {
    match zone {
        Zone::Library(player) => format!("{} library", seat(player)),
        Zone::Hand(player) => format!("{} hand", seat(player)),
        Zone::Graveyard(player) => format!("{} graveyard", seat(player)),
        Zone::Command(player) => format!("{} command", seat(player)),
        Zone::Battlefield => "battlefield".into(),
        Zone::Stack => "stack".into(),
        Zone::Exile => "exile".into(),
        Zone::PhasedOut => "phased out".into(),
    }
}

/// How a game ended.
pub fn result(result: GameResult) -> String {
    match result {
        GameResult::Winner(player) => format!("{} wins", seat(player)),
        GameResult::Draw => "a draw".to_owned(),
        // A team is two neighbours, as the head of the record says.
        GameResult::Team(team) => format!("the team of P{} and P{} wins", team * 2, team * 2 + 1),
    }
}
