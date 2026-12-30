//! The words of a protocol: each event, each question with its answer, and the table as it changes.

use std::collections::{BTreeMap, BTreeSet};
use std::fmt::Write as _;

use mtg_cards::ability::Ability;
use mtg_cards::compile::{keyword_text, rules_words};
use mtg_core::card::CardType;
use mtg_core::ids::{ObjectId, PlayerId};
use mtg_engine::abilities::{AbilityRef, AbilitySource};
use mtg_engine::ability_reader::{abilities_of, ability};
use mtg_engine::choose::{Choices, Target};
use mtg_engine::combat::{AttackTarget, DamageTarget};
use mtg_engine::decision::{
    Answer, AttackOptions, DecisionKind, PriorityAction, PriorityOptions, Unplayable,
};
use mtg_engine::keywords::keywords_of;
use mtg_engine::object::{GameObject, ObjectKind};
use mtg_engine::state::GameState;
use mtg_engine::zones::Zone;
use mtg_engine::{Decision, Engine, Event, characteristics};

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
}

impl Scribe {
    pub fn new(head: String) -> Scribe {
        Scribe {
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

    fn name(&self, id: ObjectId) -> String {
        let name = self.names.get(&id).map_or("?", String::as_str);
        format!("{name}#{}", id.get())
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

    fn attacked(&self, target: AttackTarget) -> String {
        match target {
            AttackTarget::Player(player) => seat(player),
            AttackTarget::Planeswalker(id) => self.name(id),
        }
    }

    /// The text with every id of an object or player as the name the protocol gives it.
    fn plain(&self, text: &str) -> String {
        let mut out = String::new();
        let mut rest = text;
        while let Some(at) = rest.find("Id(") {
            let (before, after) = rest.split_at(at);
            let Some(end) = after.find(')') else { break };
            let number: Option<u64> = after[3..end].parse().ok();
            match (
                number,
                before.strip_suffix("Object"),
                before.strip_suffix("Player"),
            ) {
                (Some(id), Some(before), _) => {
                    out.push_str(before);
                    out.push_str(&self.name(ObjectId(id)));
                }
                (Some(id), _, Some(before)) => {
                    out.push_str(before);
                    write!(out, "P{id}").unwrap();
                }
                _ => {
                    out.push_str(before);
                    out.push_str(&after[..=end]);
                }
            }
            rest = &after[end + 1..];
        }
        out.push_str(rest);
        // The zone counter of a reference says nothing to a reader.
        while let Some(at) = out.find("ObjectRef { id: ") {
            let Some(end) = out[at..].find(" }") else {
                break;
            };
            let inner = out[at + 16..at + end]
                .split(", counter")
                .next()
                .unwrap_or("")
                .to_owned();
            out.replace_range(at..at + end + 2, &inner);
        }
        out
    }

    fn cut(&self, text: &str) -> String {
        let text = self.plain(text);
        if text.len() <= LONGEST {
            return text;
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
            parts.push(format!("way {way:?}"));
        }
        if let Some(face) = choices.face {
            parts.push(format!("face {}", face + 1));
        }
        if !choices.optional_costs.is_empty() {
            parts.push(format!("optional costs {:?} paid", choices.optional_costs));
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
        if !targets.is_empty() {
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

    /// Writes what a seat is asked and answers; a pass says nothing, a play is told by its events.
    pub fn decision(&mut self, engine: &Engine, decision: &Decision, answer: &Answer) {
        let state = engine.state();
        let player = seat(decision.player);
        match (&decision.kind, answer) {
            (DecisionKind::Priority(options), _) => {
                self.offer(state, decision.player, options, answer);
            }
            (DecisionKind::PayMana(options), _) => {
                let words = format!(
                    "  {player} is to pay {} for {}",
                    options.cost,
                    self.name(options.spell)
                );
                self.line(&words);
            }
            (DecisionKind::DeclareAttackers(_), Answer::DeclareAttackers(attackers))
                if attackers.is_empty() => {}
            (DecisionKind::Mulligan(options), answer) => {
                let keeps = format!("{answer:?}").contains("Keep");
                let words = if keeps { "keeps" } else { "mulligans" };
                let words = format!(
                    "  {player} {words} after {} mulligans",
                    options.mulligans_taken
                );
                self.line(&words);
            }
            (DecisionKind::OrderTriggers(options), _) => {
                let sources: Vec<String> = options
                    .triggers
                    .iter()
                    .map(|entry| self.name(entry.source.id))
                    .collect();
                let answer = self.cut(&format!("{answer:?}"));
                let words = format!(
                    "  {player} orders triggers of [{}] => {answer}",
                    sources.join(", ")
                );
                self.line(&words);
            }
            (kind, answer) => {
                let asked = match kind {
                    DecisionKind::ChooseOption(options) => {
                        self.cut(&format!("{:?}", options.options))
                    }
                    DecisionKind::ChooseCards(options) => format!(
                        "for {}: {} from [{}]",
                        self.name(options.source),
                        options.text,
                        self.names_of(options.from.iter().copied())
                    ),
                    DecisionKind::YesNo(options) => {
                        let text = if options.text.is_empty() {
                            "whether to do what it may (no words given)"
                        } else {
                            &options.text
                        };
                        let only_no = if options.only_no {
                            " (it can't be done: no is the only answer)"
                        } else {
                            ""
                        };
                        format!("for {}: {text}{only_no}", self.name(options.source))
                    }
                    DecisionKind::ChooseMode(options) => {
                        format!("for {}", self.name(options.source))
                    }
                    DecisionKind::Scry(options) => format!("for {}", self.name(options.source)),
                    DecisionKind::ChooseTargets(options) => {
                        let legal: Vec<String> = options
                            .legal
                            .iter()
                            .map(|target| self.target(target))
                            .collect();
                        format!(
                            "for {} “{}”, legal [{}]",
                            self.name(options.source),
                            options.wording,
                            legal.join(", ")
                        )
                    }
                    DecisionKind::DeclareAttackers(options) => self.declined(options, answer),
                    DecisionKind::DeclareBlockers(_) => String::new(),
                    kind => self.cut(&format!("{kind:?}")),
                };
                let answer = self.cut(&format!("{answer:?}"));
                let words = format!("  {player} asked {} {asked} => {answer}", kind.name());
                self.line(&words);
            }
        }
    }

    /// What the attackers of `answer` could have been exerted, banded or enlisted for and were not.
    fn declined(&self, options: &AttackOptions, answer: &Answer) -> String {
        let (attackers, exerted, bands, enlisted) = match answer {
            Answer::DeclareAttackers(attackers) => (attackers, &[][..], &[][..], &[][..]),
            Answer::DeclareExerting {
                attackers,
                exert,
                bands,
                r114_enlist: enlist,
            } => (attackers, &exert[..], &bands[..], &enlist[..]),
            _ => return String::new(),
        };
        let mut declined = Vec::new();
        for option in &options.attackers {
            let id = option.object;
            if attackers.iter().all(|(attacker, _)| *attacker != id) {
                continue;
            }
            let name = self.name(id);
            if option.exert && !exerted.contains(&id) {
                declined.push(format!("exert {name}"));
            }
            if option.banding && !bands.iter().any(|band| band.contains(&id)) {
                declined.push(format!("a band with {name}"));
            }
            let enlists = enlisted.iter().any(|(attacker, _)| *attacker == id);
            if !option.r114_enlist.is_empty() && !enlists {
                let helpers = self.names_of(option.r114_enlist.iter().copied());
                declined.push(format!("{name} enlists one of [{helpers}]"));
            }
        }
        if declined.is_empty() {
            return declined.concat();
        }
        format!("(offered and not taken: {})", declined.join("; "))
    }

    /// Marks an answer drawn at random in place of the bot's; the questions of a drawn play are answered at random too.
    pub fn drawn(&mut self, engine: &Engine, decision: &Decision, answer: &Answer) {
        self.learn(engine);
        let answer = self.cut(&format!("{answer:?}"));
        let words = format!("  DRAWN by {}: {answer}", seat(decision.player));
        self.line(&words);
    }

    /// Says why the engine did not take a drawn answer.
    pub fn refused_draw(&mut self, error: &str) {
        let words = self.cut(&format!("DRAWN answer refused, the bot plays on: {error}"));
        self.line(&format!("  {words}"));
    }

    /// Writes what a seat may do and what is refused it, when that differs from the last such line.
    fn offer(
        &mut self,
        state: &GameState,
        player: PlayerId,
        options: &PriorityOptions,
        answer: &Answer,
    ) {
        let passes = matches!(answer, Answer::Priority(PriorityAction::Pass));
        let main = state.turn().step().is_main()
            && state.stack().is_empty()
            && (state.turn().active() == player
                || (state.shares_turns() && state.are_teammates(state.turn().active(), player)));
        let mut parts = Vec::new();
        let mut list = |label: &str, ids: String| {
            if !ids.is_empty() {
                parts.push(format!("{label} {ids}"));
            }
        };
        list("cast:", self.names_of(options.castable.iter().copied()));
        list("abilities:", self.uses(options.abilities.iter()));
        for (label, cards) in [
            ("suspend:", &options.suspendable),
            ("foretell:", &options.foretellable),
            ("plot:", &options.plottable),
            ("discard:", &options.r120_discardable),
            ("turn face up:", &options.turnable),
        ] {
            list(label, self.names_of(cards.iter().copied()));
        }
        for (label, faces) in [("face:", &options.faces), ("unlock:", &options.unlockable)] {
            let faces: Vec<String> = faces
                .iter()
                .map(|face| format!("{} of {}", face.name, self.name(face.card)))
                .collect();
            list(label, faces.join(", "));
        }
        if !options.endable.is_empty()
            || !options.ignorable.is_empty()
            || !options.r114_payable.is_empty()
            || options.companion
        {
            list(
                "other:",
                "a payment that ends or does something, or the companion".into(),
            );
        }
        if main {
            list(
                "land:",
                self.names_of(options.playable_lands.iter().copied()),
            );
            let mut refused: BTreeMap<String, Vec<ObjectId>> = BTreeMap::new();
            for card in options
                .unplayable
                .iter()
                .filter(|card| card.reason != Unplayable::LandPlayed)
            {
                refused
                    .entry(format!("{:?}", card.reason))
                    .or_default()
                    .push(card.card);
            }
            for (reason, cards) in refused {
                list(&format!("not castable ({reason}):"), self.names_of(cards));
            }
            let idle: Vec<String> = options
                .inactive
                .iter()
                .map(|held| {
                    format!(
                        "{} ({:?})",
                        self.uses(std::iter::once(&held.ability)),
                        held.reason
                    )
                })
                .collect();
            list("not usable:", idle.join(", "));
        }
        let split = parts
            .iter()
            .position(|part| part.starts_with("not "))
            .unwrap_or(parts.len());
        let refused = parts.split_off(split).join(" | ");
        if main && !refused.is_empty() && self.refused.is_empty() {
            self.line(&format!("  {} refused: {refused}", seat(player)));
            self.refused = refused;
        }
        let offer = format!("  {} offered: {}", seat(player), parts.join(" | "));
        if parts.is_empty() || offer == self.offered || (passes && !main) {
            return;
        }
        self.line(&offer);
        self.offered = offer;
    }

    fn uses<'a>(&self, abilities: impl Iterator<Item = &'a AbilityRef>) -> String {
        abilities
            .map(|address| {
                let granted = if address.source == AbilitySource::Printed {
                    ""
                } else {
                    " given"
                };
                format!(
                    "{}/{}{granted}",
                    self.name(address.object),
                    address.ability + 1
                )
            })
            .collect::<Vec<_>>()
            .join(", ")
    }

    /// Writes the events of one answer, in order, against the state after them.
    pub fn events(&mut self, engine: &Engine, events: &[Event]) {
        let fresh: Vec<(ObjectId, String)> = events
            .iter()
            .filter_map(|event| match event {
                Event::TokenCreated(token) => {
                    Some((token.object, format!("{} (token)", token.name)))
                }
                _ => None,
            })
            .collect();
        self.names.extend(fresh);
        for id in engine
            .state()
            .objects()
            .map(GameObject::id)
            .collect::<Vec<_>>()
        {
            if !self.names.contains_key(&id) {
                self.learn(engine);
                break;
            }
        }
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
                event => {
                    if let Some(words) = self.event(engine.state(), event) {
                        self.line(&format!("  {words}"));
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
    fn event(&mut self, state: &GameState, event: &Event) -> Option<String> {
        match event {
            Event::PriorityGranted { .. }
            | Event::PriorityPassed { .. }
            | Event::StepDone { .. }
            | Event::Remembered(_)
            | Event::NothingToDo { .. }
            | Event::ManaPoolEmptied { .. }
            | Event::DamageCleared
            | Event::CombatEnded
            | Event::MulliganPhaseBegan
            | Event::MulliganPhaseEnded
            | Event::AttackersChosen { .. }
            | Event::FailedDrawsChecked { .. }
            | Event::ManaAbilityActivated { .. }
            | Event::ChoiceMade { .. }
            | Event::Scried(_)
            | Event::TriggersOrdered { .. }
            | Event::MulliganDeclared { .. }
            | Event::MulliganTaken { .. }
            | Event::MulliganKept { .. }
            | Event::SpellResolved { .. } => None,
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
            | Event::BlockersDeclared { .. } => self.combat_words(event),
            _ => Some(self.effect_words(event)),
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
                    self.cut(&format!(" only {only:?}"))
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
                let from = from.map_or_else(String::new, |(zone, _)| format!(" from {zone:?}"));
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
            Event::AbilityTriggered(triggered) => {
                let address = AbilityRef {
                    object: triggered.source.id,
                    ability: triggered.ability,
                    source: triggered.origin,
                };
                let words = ability(state, address)
                    .filter(|_| triggered.delayed.is_none())
                    .map_or_else(String::new, |rules| {
                        self.told(state, triggered.source.id, &rules)
                    });
                let subjects: Vec<String> = triggered
                    .cause
                    .subjects
                    .iter()
                    .map(|subject| self.target(subject))
                    .collect();
                let amount = match triggered.cause.amount {
                    0 => String::new(),
                    amount => format!(" amount {amount}"),
                };
                let delayed = if triggered.delayed.is_some() {
                    " (delayed)"
                } else {
                    ""
                };
                format!(
                    "TRIGGERS{delayed}: {} ({}){words} — by {}{amount}",
                    self.name(triggered.source.id),
                    seat(triggered.controller),
                    subjects.join(", ")
                )
            }
            Event::AbilityPutOnStack(put) => {
                let words = state
                    .object(put.object)
                    .and_then(|object| object.ability())
                    .map_or_else(String::new, |held| {
                        self.told(state, put.source.id, held.rules())
                    });
                let kind = if put.cause.is_some() || put.delayed.is_some() {
                    "trigger"
                } else {
                    "activated ability"
                };
                format!(
                    "stack ← {kind} of {} ({}) #{}{words}{}",
                    self.name(put.source.id),
                    seat(put.controller),
                    put.object.get(),
                    self.choices(state, &put.choices)
                )
            }
            Event::AbilityActivated { player, source, .. } => {
                format!("{} ACTIVATES {}", seat(*player), self.name(source.id))
            }
            Event::ResolutionBegan { object } => format!("resolving {}", self.name(*object)),
            Event::ResolutionEnded { object, outcome } => {
                let outcome = self.cut(&format!("{outcome:?}"));
                if outcome.starts_with("Resolved") {
                    return None;
                }
                format!("{} ended: {outcome}", self.name(*object))
            }
            _ => return None,
        })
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
                let cause = self.cut(&format!("{cause:?}"));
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
                    "{} DIES by state-based action ({cause:?}), now {to}{owner}{last}",
                    self.name(*object)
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
                let colors = self.cut(&format!("{:?}", def.colors()));
                let tapped = if token.tapped { " tapped" } else { "" };
                let copy = token
                    .copy_of
                    .as_ref()
                    .map_or_else(String::new, |of| format!(" copy of {}", self.name(of.id)));
                format!(
                    "{} creates token {}{size} {colors}{copy}{tapped}{attacking}",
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
                let chosen = chosen
                    .as_ref()
                    .map_or_else(String::new, |chosen| self.cut(&format!(" with {chosen:?}")));
                format!(
                    "{} enters{tapped} under {}{chosen}",
                    self.name(*object),
                    seat(*controller)
                )
            }
            event => self.cut(&format!("{event:?}")),
        }
    }

    /// The words of damage, life, counters and combat.
    fn combat_words(&self, event: &Event) -> Option<String> {
        Some(match event {
            Event::DamageDealt {
                source,
                target,
                amount,
                ..
            } => {
                let target = match target {
                    DamageTarget::Player(player) => seat(*player),
                    DamageTarget::Object(id) => self.name(*id),
                };
                let more = self.cut(&format!("{event:?}"));
                let more = more
                    .split("deathtouch: ")
                    .nth(1)
                    .unwrap_or("")
                    .contains("Infect");
                format!(
                    "{} deals {amount} damage to {target}{}",
                    self.name(*source),
                    if more { " (as counters)" } else { "" }
                )
            }
            Event::LifeGained { player, amount } => {
                format!("{} gains {amount} life", seat(*player))
            }
            Event::LifeLost { player, amount } => format!("{} loses {amount} life", seat(*player)),
            Event::CountersChanged(change) => {
                format!(
                    "counters on {}: {:+} {:?}",
                    self.target(&change.on),
                    change.delta,
                    change.counter
                )
            }
            Event::AttackersDeclared { attackers, .. } if attackers.is_empty() => return None,
            Event::AttackersDeclared { player, attackers } => {
                let attackers: Vec<String> = attackers
                    .iter()
                    .map(|(id, target)| format!("{} → {}", self.name(*id), self.attacked(*target)))
                    .collect();
                format!("{} ATTACKS: {}", seat(*player), attackers.join(", "))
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
            event => self.cut(&format!("{event:?}")),
        })
    }

    /// The words of an effect and of what has no words of its own.
    fn effect_words(&self, event: &Event) -> String {
        match event {
            Event::LibraryShuffled { player, .. } => format!("{} shuffles", seat(*player)),
            Event::EffectCreated { effect } => {
                let on = self.cut(&format!("{:?}", effect.selector));
                let does = self.cut(&format!("{:?}", effect.modification));
                let source = effect
                    .source
                    .map_or_else(String::new, |of| self.name(of.id));
                format!(
                    "effect {} of {source}: {on} {does}, {:?}",
                    effect.id.get(),
                    effect.duration
                )
            }
            Event::EffectExpired { id } => format!("effect {} ends", id.get()),
            Event::DelayedTriggerCreated(set) => {
                let when = self.cut(&format!("{:?}", set.when));
                format!(
                    "{} sets up a delayed trigger: {when}",
                    self.name(set.source.id)
                )
            }
            Event::PlayerLost { player, reason } => {
                format!("{} LOSES THE GAME ({reason:?})", seat(*player))
            }
            event => self.cut(&format!("{event:?}")),
        }
    }

    /// The words of an ability in quotes, the first time in a turn that its source is told of.
    fn told(&mut self, state: &GameState, source: ObjectId, rules: &Ability) -> String {
        let printed = || {
            let card = state.object(source)?.card();
            card.printed_line(rules).map(|line| line.text.clone())
        };
        let words = rules_words(rules)
            .or_else(printed)
            .unwrap_or_else(|| self.cut(&format!("no words: {rules:?}")));
        if words.is_empty() || !self.told.insert(format!("{}{words}", source.get())) {
            return String::new();
        }
        format!(" “{words}”")
    }

    /// Life, hand, library and counters of each seat that differ from what was last shown; more at the start of a turn.
    fn seat_lines(&mut self, state: &GameState, whole: bool) -> Vec<String> {
        let mut lines = Vec::new();
        for player in state.players() {
            let id = player.id();
            let counters: Vec<String> = player
                .counters()
                .map(|(kind, count)| format!("{kind:?}×{count}"))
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
            lines.push(format!(
                "  . exile: {}",
                self.names_of(state.zone(Zone::Exile).iter().copied())
            ));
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

    /// The keywords of a permanent and the abilities something gave it.
    fn keywords(&self, state: &GameState, id: ObjectId) -> String {
        let mut line = String::new();
        let keywords: BTreeSet<String> = keywords_of(state, id)
            .into_iter()
            .map(|keyword| {
                keyword_text(keyword).unwrap_or_else(|| {
                    let whole = format!("{keyword:?}");
                    let costly = whole.contains("Cost(") || whole.contains("ManaCost");
                    if costly {
                        whole.split('(').next().unwrap_or("").to_owned()
                    } else {
                        self.cut(&whole)
                    }
                })
            })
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
            .map(|(_, rules)| rules_words(&rules).unwrap_or_else(|| "an ability".into()))
            .collect();
        if !given.is_empty() {
            write!(line, " given “{}”", given.join("” “")).unwrap();
        }
        line
    }

    /// The line of one permanent: whose it is, its size and what differs from its card.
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
            write!(line, " {power}/{toughness}").unwrap();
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
            .map(|(kind, count)| format!("{kind:?}×{count}"))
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
        for subtype in card.subtypes.iter().chain(&now.subtypes) {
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
            write!(line, " [{}{dash}{}]", types.join(" "), subtypes.join(" ")).unwrap();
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
            write!(line, " chosen {}", self.cut(&format!("{chosen:?}"))).unwrap();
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
