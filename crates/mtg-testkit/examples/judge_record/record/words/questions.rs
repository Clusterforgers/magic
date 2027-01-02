//! The words of a question, of what a seat may do and of its answer.

use std::collections::BTreeMap;
use std::fmt::Write as _;
use std::sync::Arc;

use mtg_cards::ability::{Ability, LoyaltyCost};
use mtg_cards::compile::{AskedPlace, asked_clause, render_cost_from};
use mtg_core::ids::{ObjectId, PlayerId};
use mtg_engine::abilities::{AbilityObject, AbilityRef, AbilitySource};
use mtg_engine::ability_reader::{ability, keyword_adding};
use mtg_engine::choose::{
    CardsChoice, ChoiceOption, CostsChoice, CountersChoice, CountersOn, DivideChoice, ModeBar,
    ModeChoice, NameChoice, NumberChoice, OptionChoice, OrderChoice, ReplacementChoice, ScryChoice,
    Target, TargetChoice, TriggersChoice, YesNoChoice,
};
use mtg_engine::combat::AttackTarget;
use mtg_engine::decision::{
    Answer, AttackOptions, DecisionKind, MulliganChoice, PayChoice, PriorityAction,
    PriorityOptions, Unplayable, UnplayableCard, Why,
};
use mtg_engine::loops::LoopAnswer;
use mtg_engine::mana::Payment;
use mtg_engine::object::GameObject;
use mtg_engine::resolve::{AskedPart, asked_at, stack_rules};
use mtg_engine::state::GameState;
use mtg_engine::{Decision, Engine};

use super::{Scribe, place, seat};

impl Scribe {
    /// Writes what a seat is asked and answers; a pass says nothing, a play is told by its events.
    pub fn decision(&mut self, engine: &Engine, decision: &Decision, answer: &Answer) {
        let state = engine.state();
        let player = seat(decision.player);
        self.learn(engine);
        self.label(state, &decision.kind);
        let drawn = self.draw.take();
        let by = drawn
            .as_ref()
            .map_or_else(String::new, |_| format!(" (DRAWN by {player})"));
        self.asked = !matches!(decision.kind, DecisionKind::Priority(_));
        match (&decision.kind, answer) {
            (DecisionKind::Priority(options), _) => {
                self.offer(state, decision.player, options, answer);
                if let Some(answer) = drawn {
                    self.line(&format!("  DRAWN by {player}: {answer}"));
                }
            }
            (DecisionKind::PayMana(options), answer) => {
                let how = match answer {
                    Answer::PayMana(PayChoice::Auto) => String::new(),
                    answer => format!(" => {}", self.answer(&decision.kind, answer)),
                };
                let words = format!(
                    "  {player} is to pay {} for {}{how}{by}",
                    options.cost,
                    self.name(options.spell)
                );
                self.line(&words);
            }
            (DecisionKind::DeclareAttackers(_), Answer::DeclareAttackers(attackers))
                if attackers.is_empty() => {}
            (DecisionKind::Mulligan(options), answer) => {
                let words = format!(
                    "  {player} {} (mulligans so far: {}){by}",
                    self.answer(&decision.kind, answer),
                    options.mulligans_taken
                );
                self.line(&words);
            }
            (kind, answer) => {
                let asked = seats_named(&self.question(state, kind, answer));
                let words = format!(
                    "  {player} asked {} {asked} => {}{by}",
                    kind.name(),
                    self.answer(kind, answer)
                );
                self.line(&words);
            }
        }
    }

    /// How a seat pays when it picks the mana itself.
    fn payment(&self, payment: &Payment) -> String {
        let mut parts = Vec::new();
        let mut list = |label: &str, ids: Vec<ObjectId>| {
            if !ids.is_empty() {
                parts.push(format!("{label} {}", self.names_of(ids)));
            }
        };
        list("taps", payment.taps.iter().map(|tap| tap.object).collect());
        list("improvise", payment.improvise.clone());
        list("delve", payment.delve.clone());
        if !payment.convoke.is_empty() {
            parts.push(format!("convoke {}", self.told_plainly(&payment.convoke)));
        }
        let held: String = payment.pool.iter().map(|kind| kind.symbol()).collect();
        let bound: String = payment
            .restricted
            .iter()
            .map(|held| held.mana.symbol())
            .collect();
        if !held.is_empty() {
            parts.push(format!("floating {held}"));
        }
        if !bound.is_empty() {
            parts.push(format!("floating {bound} with a condition on its use"));
        }
        if payment.life > 0 {
            parts.push(format!("{} life", payment.life));
        }
        if parts.is_empty() {
            return "pays nothing".to_owned();
        }
        format!("pays with {}", parts.join("; "))
    }

    /// What `kind` asks, in words.
    #[expect(clippy::too_many_lines, reason = "one arm for each question")]
    fn question(&self, state: &GameState, kind: &DecisionKind, answer: &Answer) -> String {
        let about = |source: ObjectId, text: &str| {
            let text = if text.is_empty() {
                self.clause(state, source, kind)
            } else {
                // What the choice is for, where the text of the question leaves it open.
                self.purpose(state, source, kind)
                    .filter(|clause| !text.contains(clause.trim_end_matches('.')))
                    .map_or_else(
                        || text.to_owned(),
                        |clause| format!("{text} (for “{clause}”)"),
                    )
            };
            if state.object(source).is_none() && !self.names.contains_key(&source) {
                return format!("for the token about to enter (#{}): {text}", source.get());
            }
            format!("for {}: {text}", self.name(source))
        };
        let cards = |cards: &[ObjectId]| self.names_of(cards.iter().copied());
        match kind {
            // These two have lines of their own.
            DecisionKind::Mulligan(_)
            | DecisionKind::Priority(_)
            | DecisionKind::DeclareBlockers(_) => String::new(),
            DecisionKind::PayMana(options) => {
                format!("{} for {}", options.cost, self.name(options.spell))
            }
            DecisionKind::BottomCards(options) => format!(
                "to put {} on the bottom from [{}]",
                options.count,
                cards(&options.hand)
            ),
            DecisionKind::Discard(options) => {
                format!(
                    "to discard {} from [{}]",
                    options.count,
                    cards(&options.hand)
                )
            }
            DecisionKind::ChooseOption(options) => {
                let taken: Vec<String> =
                    options.options.iter().map(|one| self.option(one)).collect();
                let barred = options
                    .barred
                    .iter()
                    .map(|one| format!("{} ({})", self.option(&one.option), self.bar(&one.why)));
                format!(
                    "{} of [{}]{}",
                    about(options.source, &options.text),
                    taken.join(", "),
                    not_open(barred)
                )
            }
            DecisionKind::ChooseCards(options) => format!(
                "{} ({}) from [{}]",
                about(options.source, &options.text),
                between(options.min, Some(options.max)),
                cards(&options.from)
            ),
            DecisionKind::OrderCards(options) => {
                format!(
                    "{} [{}]",
                    about(options.source, &options.text),
                    cards(&options.cards)
                )
            }
            DecisionKind::Scry(options) => {
                format!(
                    "{} [{}]",
                    about(options.source, &options.text),
                    cards(&options.cards)
                )
            }
            DecisionKind::YesNo(options) => {
                let mut words = about(options.source, &options.text);
                if let Some((yes, no)) = options.either {
                    write!(words, " (yes: {yes}, no: {no})").unwrap();
                }
                if options.only_no {
                    words.push_str(" (it can't be done: no is the only answer)");
                }
                words
            }
            DecisionKind::ChooseMode(options) => {
                let modes: Vec<String> = options
                    .modes
                    .iter()
                    .map(|mode| {
                        let mut words = (mode.index + 1).to_string();
                        if let Some(label) = &mode.label {
                            write!(words, " “{label}”").unwrap();
                        }
                        if let Some(cost) = &mode.cost {
                            write!(words, " for {cost}").unwrap();
                        }
                        words
                    })
                    .collect();
                let barred = options.barred.iter().map(|mode| {
                    let label = mode.label.as_ref();
                    let label = label.map_or_else(String::new, |label| format!(" “{label}”"));
                    let why = match mode.why {
                        ModeBar::Used => "chosen before",
                        ModeBar::NoTarget | ModeBar::XTarget { .. } => "no legal target",
                        ModeBar::Cost => "its cost can't be paid",
                    };
                    format!("{}{label} ({why})", mode.index + 1)
                });
                format!(
                    "for {} ({}) of [{}]{}",
                    self.name(options.source),
                    between(options.min, Some(options.max)),
                    modes.join(", "),
                    not_open(barred)
                )
            }
            DecisionKind::ChooseNumber(options) => format!(
                "{} ({})",
                about(options.source, &options.text),
                between(options.min, options.max)
            ),
            DecisionKind::ChooseName(options) => about(options.source, &options.text),
            DecisionKind::RemoveCounters(options) => format!(
                "{}: {} of [{}]",
                about(options.source, &options.text),
                options.total,
                self.counters(&options.from)
            ),
            DecisionKind::DivideAmount(options) => {
                let among: Vec<String> = options.among.iter().map(|one| self.target(one)).collect();
                let text = if options.text.is_empty() {
                    "to divide"
                } else {
                    &options.text
                };
                format!(
                    "for {}: {text}: {} among [{}]",
                    self.name(options.source),
                    options.total,
                    among.join(", ")
                )
            }
            DecisionKind::ChooseTargets(options) => {
                let legal: Vec<String> = options
                    .legal
                    .iter()
                    .map(|target| self.target(target))
                    .collect();
                let barred = options.barred.iter().map(|one| {
                    let target = self.target(&one.target);
                    format!("{target} (it would leave none for {})", one.wants)
                });
                format!(
                    "for {} “{}” ({}), legal [{}]{}",
                    self.name(options.source),
                    options.wording,
                    between(options.min, Some(options.max)),
                    legal.join(", "),
                    not_open(barred)
                )
            }
            DecisionKind::ChooseCosts(options) => {
                let costs: Vec<String> = options
                    .optional
                    .iter()
                    .map(|cost| format!("{} “{}”", cost.index + 1, cost.label))
                    .collect();
                let barred = options.barred.iter().map(|cost| {
                    let why = self.bar(&cost.why);
                    format!("{} “{}” ({why})", cost.index + 1, cost.label)
                });
                format!(
                    "which optional costs of {} to pay: [{}]{}",
                    self.name(options.source),
                    costs.join(", "),
                    not_open(barred)
                )
            }
            DecisionKind::OrderTriggers(options) => {
                let triggers: Vec<String> = options
                    .triggers
                    .iter()
                    .enumerate()
                    .map(|(at, entry)| {
                        let words = &entry.text;
                        let whose = entry
                            .controller
                            .map_or_else(String::new, |player| format!(" ({})", seat(player)));
                        let source = self.name(entry.source.id);
                        format!("{} {source}{whose} “{words}”", at + 1)
                    })
                    .collect();
                format!(
                    "in which order they go on the stack, the last one resolves first: [{}]",
                    triggers.join(", ")
                )
            }
            DecisionKind::ChooseReplacement(options) => {
                let candidates: Vec<String> = options
                    .candidates
                    .iter()
                    .enumerate()
                    .map(|(at, one)| format!("{} {} “{}”", at + 1, self.name(one.source), one.text))
                    .collect();
                format!(
                    "what applies first: {} [{}]",
                    options.text,
                    candidates.join(", ")
                )
            }
            DecisionKind::AssignDamage(options) => format!(
                "how {} divides its {} damage among [{}]{}",
                self.name(options.attacker),
                options.power,
                cards(&options.blockers),
                options.excess.map_or_else(String::new, |over| {
                    format!(", what is over to {}", self.damaged(over))
                })
            ),
            DecisionKind::DeclareAttackers(options) => self.declined(options, answer),
            DecisionKind::Loop(options) => format!(
                "how often the loop of {} runs, {} times at most",
                options.cards.join(", "),
                options.max
            ),
            DecisionKind::R706ChooseDice(options) => format!(
                "{} the dice {:?} of a roll of {} ({} to {})",
                options.text,
                options.results,
                seat(options.roller),
                options.min,
                options.max
            ),
            DecisionKind::R509BlockPiles(options) => {
                let creatures = options.creatures.iter().map(|one| one.object);
                format!(
                    "{} piles of [{}] for the attackers [{}]",
                    options.text,
                    self.names_of(creatures),
                    cards(&options.attackers)
                )
            }
            DecisionKind::P170aAssignSectors(options) => {
                format!(
                    "{} sectors for [{}]",
                    options.text,
                    cards(&options.creatures)
                )
            }
        }
    }

    /// The words of the clause the question `kind` for `source` stands at, where the engine gives it none.
    fn clause(&self, state: &GameState, source: ObjectId, kind: &DecisionKind) -> String {
        if let Some(clause) = self.purpose(state, source, kind) {
            return format!("“{clause}”");
        }
        if let Some((_, text)) = self.asking(state, source, kind) {
            return format!("its part of “{text}”");
        }
        // Nothing resolves: a permanent about to enter asks, or an effect that replaces an event.
        self.line_with(source, &["you may", "as this", "if you"])
            .map_or_else(
                || self.wordless("question", kind),
                |line| format!("“its text: {line}”"),
            )
    }

    /// The clause of the resolving text that asks `kind`, when it is found there.
    fn purpose(&self, state: &GameState, source: ObjectId, kind: &DecisionKind) -> Option<String> {
        let (rules, text) = self.asking(state, source, kind)?;
        let at = asked_at(state, resolving(state, source), kind)?;
        let place = match &at.part {
            AskedPart::Modes(path) => AskedPlace::Modes(path),
            AskedPart::Effect(path) => AskedPlace::Effect(path),
        };
        let span = asked_clause(&rules, place, self.known(source), &text)?;
        text.get(span).map(str::to_owned)
    }

    /// The rules and the text of what asks the question `kind` for `source`.
    fn asking(
        &self,
        state: &GameState,
        source: ObjectId,
        kind: &DecisionKind,
    ) -> Option<(Arc<Ability>, String)> {
        let stack = resolving(state, source);
        let rules = asked_at(state, stack, kind)
            .map(|at| at.rules.clone())
            .or_else(|| stack_rules(state, stack))?;
        let held = state.object(stack).and_then(|object| object.ability());
        let address = AbilityRef {
            object: source,
            ability: 0,
            source: held.map_or(AbilitySource::Printed, AbilityObject::origin),
        };
        let text = self.spoken(state, address, &rules)?;
        Some((rules, text.replace('~', self.known(source))))
    }

    /// One of the options of a choice.
    pub(super) fn option(&self, option: &ChoiceOption) -> String {
        match option {
            ChoiceOption::Player(player) | ChoiceOption::SecretPlayer(player) => seat(*player),
            ChoiceOption::Color(color) => self.told_plainly(color),
            ChoiceOption::Label(text) | ChoiceOption::Secret(text) => text.clone(),
            ChoiceOption::Object(id) | ChoiceOption::SecretObject(id) => self.name(*id),
            ChoiceOption::Side(side) => self.told_plainly(side),
        }
    }

    /// What `answer` says to `kind`, in words.
    #[expect(clippy::too_many_lines, reason = "one arm for each kind of answer")]
    pub(super) fn answer(&self, kind: &DecisionKind, answer: &Answer) -> String {
        let cards = |cards: &[ObjectId]| match cards {
            [] => "none".to_owned(),
            cards => self.names_of(cards.iter().copied()),
        };
        let shares = |shares: &[(Target, u32)]| {
            let shares: Vec<String> = shares
                .iter()
                .map(|(target, share)| format!("{share} to {}", self.target(target)))
                .collect();
            shares.join(", ")
        };
        let numbered = |picked: &[usize]| match picked {
            [] => "none".to_owned(),
            picked => {
                let picked: Vec<String> = picked.iter().map(|at| (at + 1).to_string()).collect();
                picked.join(", ")
            }
        };
        match answer {
            Answer::Undo
            | Answer::ChooseTargets(TargetChoice::Cancel)
            | Answer::ChooseMode(ModeChoice::Cancel)
            | Answer::ChooseNumber(NumberChoice::Cancel)
            | Answer::DivideAmount(DivideChoice::Cancel)
            | Answer::RemoveCounters(CountersChoice::Cancel)
            | Answer::ChooseCosts(CostsChoice::Cancel)
            | Answer::PayMana(PayChoice::Cancel) => "takes it back".to_owned(),
            Answer::Mulligan(MulliganChoice::Keep) => "keeps".to_owned(),
            Answer::Mulligan(MulliganChoice::Mulligan) => {
                "takes a mulligan: shuffles the hand away and draws seven".to_owned()
            }
            Answer::Mulligan(MulliganChoice::R115ExileHand(id)) => {
                format!("exiles the hand with {}", self.name(*id))
            }
            Answer::BottomCards(held) | Answer::Discard(held) => cards(held),
            Answer::ChooseCards(CardsChoice(held)) | Answer::OrderCards(OrderChoice(held)) => {
                cards(held)
            }
            Answer::Priority(action) => self.action(action),
            Answer::PayMana(PayChoice::Auto) => "pays".to_owned(),
            Answer::PayMana(PayChoice::Manual(payment) | PayChoice::Complete(payment)) => {
                self.payment(payment)
            }
            Answer::PayMana(PayChoice::Activate(ability)) => {
                format!("first uses {}", self.uses(std::iter::once(ability)))
            }
            Answer::DeclareAttackers(attackers) => self.attack(attackers),
            Answer::DeclareExerting {
                attackers,
                exert,
                bands,
                r114_enlist,
            } => {
                let mut words = self.attack(attackers);
                if !exert.is_empty() {
                    write!(words, "; exerted: {}", cards(exert)).unwrap();
                }
                for band in bands {
                    write!(words, "; a band of {}", cards(band)).unwrap();
                }
                for (attacker, helper) in r114_enlist {
                    write!(
                        words,
                        "; {} enlists {}",
                        self.name(*attacker),
                        self.name(*helper)
                    )
                    .unwrap();
                }
                words
            }
            Answer::DeclareBlockers(blocks) if blocks.is_empty() => "no block".to_owned(),
            Answer::DeclareBlockers(blocks) => {
                let blocks: Vec<String> = blocks
                    .iter()
                    .map(|(blocker, attacker)| {
                        format!("{} blocks {}", self.name(*blocker), self.name(*attacker))
                    })
                    .collect();
                blocks.join(", ")
            }
            Answer::AssignDamage(damage) => {
                let damage: Vec<String> = damage
                    .iter()
                    .map(|(id, share)| format!("{share} to {}", self.name(*id)))
                    .collect();
                damage.join(", ")
            }
            Answer::ChooseTargets(TargetChoice::Targets(targets)) if targets.is_empty() => {
                "no target".to_owned()
            }
            Answer::ChooseTargets(TargetChoice::Targets(targets)) => {
                let targets: Vec<String> = targets.iter().map(|one| self.target(one)).collect();
                targets.join(", ")
            }
            Answer::ChooseTargets(TargetChoice::Shares(held))
            | Answer::DivideAmount(DivideChoice::Division(held)) => shares(held),
            Answer::RemoveCounters(CountersChoice::Removed(removed)) => match kind {
                DecisionKind::RemoveCounters(options) => {
                    let gone: Vec<CountersOn> = (options.from.iter().zip(removed))
                        .filter(|(_, count)| **count > 0)
                        .map(|(line, count)| CountersOn {
                            count: *count,
                            ..line.clone()
                        })
                        .collect();
                    self.counters(&gone)
                }
                _ => format!("{removed:?}"),
            },
            Answer::ChooseTargets(TargetChoice::Remove) => "takes it off the stack".to_owned(),
            Answer::ChooseMode(ModeChoice::Modes(modes)) => format!("mode {}", numbered(modes)),
            Answer::ChooseNumber(NumberChoice::Number(number)) => number.to_string(),
            Answer::ChooseName(NameChoice(name)) => name.clone(),
            Answer::Scry(ScryChoice { top, bottom }) => {
                format!("on top {}; below {}", cards(top), cards(bottom))
            }
            Answer::YesNo(YesNoChoice(yes)) => if *yes { "yes" } else { "no" }.to_owned(),
            Answer::ChooseOption(OptionChoice(at)) => match kind {
                DecisionKind::ChooseOption(options) => options
                    .options
                    .get(*at)
                    .map_or_else(|| numbered(&[*at]), |one| self.option(one)),
                _ => numbered(&[*at]),
            },
            Answer::ChooseCosts(CostsChoice::Costs(costs)) => numbered(costs),
            Answer::OrderTriggers(TriggersChoice(order)) => numbered(order),
            Answer::ChooseReplacement(ReplacementChoice(at)) => numbered(&[*at]),
            Answer::Loop(LoopAnswer::Repeat(times)) => format!("{times} times"),
            Answer::Loop(LoopAnswer::Stop) => "goes on without it".to_owned(),
            Answer::Loop(LoopAnswer::Draw) => "a draw".to_owned(),
            Answer::R706ChooseDice(dice) => format!("dice {}", numbered(dice)),
            Answer::R509BlockPiles(piles) => {
                let piles: Vec<String> = piles
                    .iter()
                    .map(|pile| format!("[{}]", cards(pile)))
                    .collect();
                piles.join(" ")
            }
            Answer::P170aAssignSectors(sectors) => self.told_plainly(sectors),
            Answer::AsOne(answers) => {
                let answers: Vec<String> =
                    answers.iter().map(|one| self.answer(kind, one)).collect();
                format!("at once: {}", answers.join("; "))
            }
            Answer::Back(steps) => format!("goes back to its first {steps} answers"),
        }
    }

    /// What a seat does with priority, in words.
    fn action(&self, action: &PriorityAction) -> String {
        let (does, id) = match action {
            PriorityAction::Pass => return "passes".to_owned(),
            PriorityAction::BringCompanion => return "brings the companion".to_owned(),
            PriorityAction::EndEffect(effect) => return format!("ends effect {}", effect.get()),
            PriorityAction::R114PayToDo(effect) => {
                return format!("pays for effect {}", effect.get());
            }
            PriorityAction::ActivateMana(source) => {
                return format!("makes mana: {}", self.told_plainly(source));
            }
            PriorityAction::Activate(ability) => {
                return format!("activates {}", self.uses(std::iter::once(ability)));
            }
            PriorityAction::Manual(action) => {
                return format!("does by hand: {}", self.told_plainly(action));
            }
            PriorityAction::PlayLandFace(id, face) => {
                return format!("plays land {} by face {}", self.name(*id), face + 1);
            }
            PriorityAction::UnlockDoor(id, door) => {
                return format!("unlocks door {} of {}", door + 1, self.name(*id));
            }
            PriorityAction::PlayLand(id) => ("plays land", id),
            PriorityAction::CastSpell(id) => ("casts", id),
            PriorityAction::Suspend(id) => ("suspends", id),
            PriorityAction::Foretell(id) => ("foretells", id),
            PriorityAction::Plot(id) => ("plots", id),
            PriorityAction::R120Discard(id) => ("discards", id),
            PriorityAction::TurnFaceUp(id) => ("turns face up", id),
            PriorityAction::CastPrepared(id) => ("casts the prepared spell of", id),
            PriorityAction::IgnoreEffect(id) => ("pays to ignore", id),
            PriorityAction::UndoMana(id) => ("takes back the mana of", id),
        };
        format!("{does} {}", self.name(*id))
    }

    /// Who attacks whom.
    fn attack(&self, attackers: &[(ObjectId, AttackTarget)]) -> String {
        let attackers: Vec<String> = attackers
            .iter()
            .map(|(id, target)| format!("{} → {}", self.name(*id), self.attacked(*target)))
            .collect();
        attackers.join(", ")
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
            return String::new();
        }
        format!("(offered and not taken: {})", declined.join("; "))
    }

    /// Marks an answer drawn at random in place of the bot's; the questions of a drawn play are answered at random too.
    pub fn drawn(&mut self, engine: &Engine, decision: &Decision, answer: &Answer) {
        self.learn(engine);
        self.label(engine.state(), &decision.kind);
        self.draw = Some(self.answer(&decision.kind, answer));
    }

    /// Says why the engine did not take a drawn answer.
    pub fn refused_draw(&mut self, error: &str) {
        let answer = self.draw.take().unwrap_or_default();
        let words = Self::cut(&format!(
            "DRAWN answer refused, the bot plays on: {answer}: {error}"
        ));
        self.line(&format!("  {words}"));
    }

    /// Learns the keyword and the cost of each ability a seat may use or not.
    fn label(&mut self, state: &GameState, kind: &DecisionKind) {
        let DecisionKind::Priority(options) = kind else {
            return;
        };
        let idle = options.inactive.iter().map(|held| &held.ability);
        for address in options.abilities.iter().chain(idle) {
            let Some(rules) = ability(state, *address) else {
                continue;
            };
            let cost = match &*rules {
                Ability::Activated { cost, from, .. } => render_cost_from(cost, *from),
                Ability::Loyalty { cost, .. } => Some(loyalty(*cost)),
                _ => None,
            };
            let keyword = keyword_adding(state, *address).map(|keyword| self.keyword(&keyword));
            let label: Vec<String> = keyword.into_iter().chain(cost).collect();
            if !label.is_empty() {
                let label = label.join(" ").replace('~', self.known(address.object));
                self.labels.insert(*address, label);
            }
        }
    }

    /// The reason a card or an ability of `id` can't be used, with the condition its own card sets.
    fn why_of(&self, id: ObjectId, reason: Unplayable, why: Option<&Why>) -> String {
        let words = [
            "only if",
            "only during",
            "only before",
            "only after",
            "only as",
            "spell only",
        ];
        match why {
            Some(Why::OwnCondition) => self.line_with(id, &words).map_or_else(
                || self.why(reason, why),
                |line| format!("its own condition is not met: “{line}”"),
            ),
            _ if reason == Unplayable::Targets => {
                let words = self.why(reason, why);
                (self.line_with(id, &["target", "enchant "]))
                    .map_or_else(|| words.clone(), |line| format!("{words} for “{line}”"))
            }
            _ => self.why(reason, why),
        }
    }

    /// Why a card can't be played: what each of its ways or faces lacks when it has several.
    fn why_unplayable(&self, card: &UnplayableCard) -> String {
        if card.options.len() < 2 {
            return self.why_of(card.card, card.reason, card.why.as_ref());
        }
        let ways = card
            .options
            .iter()
            .map(|way| format!("{}: {}", self.option(&way.option), self.bar(&way.why)));
        ways.collect::<Vec<_>>().join("; ")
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
        for (label, faces) in [
            ("one face:", &options.faces),
            ("unlock:", &options.unlockable),
        ] {
            // A face named as its card is the card, which is listed already.
            let faces: Vec<String> = faces
                .iter()
                .filter(|face| face.name != self.known(face.card))
                .map(|face| format!("{} of {}", face.name, self.name(face.card)))
                .collect();
            list(label, faces.join(", "));
        }
        for end in &options.endable {
            list(
                "pay:",
                format!("{} to end an effect on {}", end.cost, self.name(end.object)),
            );
        }
        for paid in &options.ignorable {
            let words = paid.words.as_deref().unwrap_or("to ignore its effect");
            list(
                "pay:",
                format!("{} for {} ({words})", paid.cost, self.name(paid.object)),
            );
        }
        if !options.r114_payable.is_empty() {
            list("pay:", self.told_plainly(&options.r114_payable));
        }
        if options.companion {
            list("other:", "to bring the companion for {3}".to_owned());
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
                let why = self.why_unplayable(card);
                refused.entry(why).or_default().push(card.card);
            }
            for (reason, cards) in refused {
                list(&format!("not castable ({reason}):"), self.names_of(cards));
            }
            let idle: Vec<String> = options
                .inactive
                .iter()
                .map(|held| {
                    // A card of the same name may lie where the ability does work.
                    let zone = state.object(held.ability.object).map(GameObject::zone);
                    format!(
                        "{}{} ({})",
                        self.uses(std::iter::once(&held.ability)),
                        zone.map_or_else(String::new, |zone| format!(" on the {}", place(zone))),
                        self.why_of(held.ability.object, held.reason, held.why.as_ref())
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

    /// Why an option of a question is not open.
    fn bar(&self, why: &Why) -> String {
        self.why(Unplayable::Restricted, Some(why))
    }

    /// Why something can't be done: what the engine names, else the kind of the refusal.
    fn why(&self, reason: Unplayable, why: Option<&Why>) -> String {
        let Some(why) = why else {
            return match reason {
                Unplayable::Timing => "not at this time",
                Unplayable::LandPlayed => "a land was played",
                Unplayable::Mana => "too little mana",
                Unplayable::Targets => "no legal target",
                Unplayable::Cost => "a cost that can't be paid",
                Unplayable::Restricted => "an effect or a rule forbids it",
            }
            .to_owned();
        };
        match why {
            Why::Target { needs, .. } => format!("no legal target: {needs}"),
            Why::Mana {
                cost,
                at_hand,
                missing,
                ..
            } => {
                let missing: String = missing.iter().map(|kind| kind.symbol()).collect();
                let lacks = if !missing.is_empty() {
                    format!(", lacks {missing}")
                } else if *at_hand >= cost.mana_value() {
                    ", which can't make its colors all at once".to_owned()
                } else {
                    String::new()
                };
                format!("too little mana: {cost}, has {at_hand}{lacks}")
            }
            Why::SorcerySpeed => "only at sorcery speed".to_owned(),
            Why::OwnCondition => "its own condition is not met".to_owned(),
            Why::Unmet { needs } => format!("only if {needs}"),
            Why::Counters {
                counter,
                needs,
                has,
            } => format!("needs {needs} {counter} counters, has {has}"),
            Why::ForbiddenBy { source, name, .. } => {
                let by = source.map_or_else(
                    || name.clone().unwrap_or_else(|| "a rule".to_owned()),
                    |id| self.name(id),
                );
                format!("forbidden by {by}")
            }
            Why::SplitSecond { spell, .. } => format!("split second of {}", self.name(*spell)),
            Why::SummoningSick => "summoning sick".to_owned(),
            Why::Tapped => "tapped".to_owned(),
            Why::LimitSpent => "used as often as it may be".to_owned(),
            Why::Part { needs } => format!("needs {needs}"),
            Why::OtherCost => "a cost other than mana that can't be paid".to_owned(),
            Why::NoWay => "no way to cast it from there".to_owned(),
            Why::Host { needs, .. } => format!("nothing to attach it to: {needs}"),
            Why::XTarget {
                needs, least, most, ..
            } => format!("no target for X from {least} to {most}: {needs}"),
            Why::LeastX { least, .. } => format!("too little mana for the least X, {least}"),
            Why::ChosenColor { at_hand, .. } => {
                format!("too little mana of the chosen color, has {at_hand}")
            }
        }
    }

    pub(super) fn uses<'a>(&self, abilities: impl Iterator<Item = &'a AbilityRef>) -> String {
        abilities
            .map(|address| {
                if let Some(label) = self.labels.get(address) {
                    return format!("{} ({label})", self.name(address.object));
                }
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
}

/// `text` with the record's names of the players in place of the seats the engine counts from one: "Have seat 2 draw a
/// card?" is "Have P1 draw a card?".
fn seats_named(text: &str) -> String {
    let mut parts = text.split("seat ");
    let mut named = parts.next().unwrap_or_default().to_owned();
    for part in parts {
        let digits = part.len()
            - part
                .trim_start_matches(|sign: char| sign.is_ascii_digit())
                .len();
        let (number, rest) = part.split_at(digits);
        match number
            .parse::<usize>()
            .ok()
            .and_then(|seat| seat.checked_sub(1))
        {
            Some(index) => {
                let _ = write!(named, "P{index}{rest}");
            }
            None => {
                let _ = write!(named, "seat {part}");
            }
        }
    }
    named
}

/// The options of a question that are not open, each with its reason; nothing without any.
fn not_open(barred: impl Iterator<Item = String>) -> String {
    let barred: Vec<String> = barred.collect();
    if barred.is_empty() {
        String::new()
    } else {
        format!(", not open [{}]", barred.join(", "))
    }
}

/// How many may be chosen.
fn between(min: u32, max: Option<u32>) -> String {
    match max {
        Some(max) if max == min => format!("exactly {min}"),
        Some(max) => format!("{min} to {max}"),
        None => format!("{min} or more"),
    }
}

/// The object on the stack that asks for `source`: the one that resolves when it is or comes from `source`.
fn resolving(state: &GameState, source: ObjectId) -> ObjectId {
    let running = state
        .resolving()
        .map(mtg_engine::resolve::Resolving::object);
    running
        .filter(|id| {
            let from = state.object(*id).and_then(|object| object.ability());
            *id == source || from.is_some_and(|ability| ability.source().id == source)
        })
        .unwrap_or(source)
}

/// The loyalty an ability costs or gives.
fn loyalty(cost: LoyaltyCost) -> String {
    match cost {
        LoyaltyCost::Plus(count) => format!("+{count}"),
        LoyaltyCost::Minus(count) => format!("−{count}"),
        LoyaltyCost::Zero => "0".to_owned(),
        LoyaltyCost::MinusX => "−X".to_owned(),
    }
}
