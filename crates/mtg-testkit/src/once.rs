//! How many questions one play asks of one player in a row, with nothing between them the player could not know
//! (`docs/ui-measure.md`, How many questions a play asks): what hangs together should be asked once.
//!
//! [`Once::look`] is shown every game before each answer. A question follows the one before it when the same player is
//! asked and nothing was drawn, seen, rolled or done by another in between. What `Engine::as_one` lets one answer hold
//! counts as one question, and a question with one answer in sight counts as none.

use mtg_core::ids::PlayerId;
use mtg_engine::choose::sole_answer;
use mtg_engine::decision::{Decision, DecisionKind};
use mtg_engine::resolve::Then;
use mtg_engine::{Engine, Event};

/// Where a question comes from.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Play {
    /// A spell being cast.
    Cast,
    /// An ability being activated.
    Activation,
    /// A triggered ability on its way to the stack.
    Trigger,
    /// A spell or ability as it resolves.
    Resolution,
    /// Anything else: a step, a rule.
    Rule,
}

/// What the ways to make a payment differ in for its player, the first that holds.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Pays {
    /// There is one way to pay; the table makes it.
    OneWay,
    /// One payment leaves all that any other would, for whoever looks at the table; the table makes it.
    NothingLost,
    /// Every payment leaves the payer the same of what they hold.
    Same,
    /// The proposed payment leaves the payer all they hold that any payment would, and another would not.
    KeepsAll,
    /// No payment keeps everything: one card or ability stands against another.
    Trade,
    /// The proposed payment takes something beside plain mana: a creature, a Treasure, life, a source with another use.
    Gives,
    /// It is no payment of a spell or ability, or has no proposal, or too many ways to compare.
    Apart,
}

impl Pays {
    /// What the payment `engine` asks for now is.
    pub fn of(engine: &Engine) -> Pays {
        if engine.pays_one_way() {
            return Pays::OneWay;
        }
        if engine.best_payment().is_some() {
            return Pays::NothingLost;
        }
        match engine.payment_stakes() {
            None => Pays::Apart,
            Some(found) if !found.plain => Pays::Gives,
            Some(found) if found.settled && found.equal => Pays::Same,
            Some(found) if found.settled => Pays::KeepsAll,
            Some(_) => Pays::Trade,
        }
    }
}

/// A question as a player meets it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Asked {
    /// The kind of decision.
    pub kind: &'static str,
    /// Its words without the numbers, to tell the same question asked again.
    pub words: String,
    /// What asks it.
    pub play: Play,
    /// The name of the card that asks it.
    pub card: String,
    /// What its ways differ in, for a payment.
    pub pays: Option<Pays>,
    /// The object that asks, which two equal triggers of one permanent share.
    pub source: Option<u64>,
    /// How many of the questions that follow are answered with it.
    with: u32,
    /// What joins them (`Then`), or the same question about several.
    joins: &'static str,
}

/// Why a question follows another.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Cause {
    /// The same pick again.
    Again,
    /// A number, then the cards or permanents it counts.
    NumberThenPicks,
    /// A number, then targets.
    NumberThenTargets,
    /// Modes, then their targets.
    ModesThenTargets,
    /// The targets of one specification after those of another.
    TargetsThenTargets,
    /// Optional costs, then what they take or how often they are paid.
    CostsThenMore,
    /// A way or an option, then what hangs on it.
    OptionThenMore,
    /// A yes, then what hangs on it.
    YesThenMore,
    /// The cards of a cost, then something else of the announcement.
    CostThenMore,
    /// Another trigger of a card of the same name.
    EqualTrigger,
    /// The next of several different triggers, or the first after their order.
    NextTrigger,
    /// The payment at the end.
    Payment,
    /// Anything else.
    Other,
}

/// A question that followed another of the same run.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Followed {
    /// Why.
    pub cause: Cause,
    /// The question before.
    pub before: Asked,
    /// The question that followed.
    pub after: Asked,
    /// Its place in the run, from 1 for the second question; that of the question before for one answered with it.
    pub place: usize,
    /// What lets one answer hold both, the name of a `Then` or "times"; `None` for a question of its own.
    pub joined: Option<&'static str>,
}

/// The questions of a game, run by run.
#[derive(Debug, Clone, Default)]
pub struct Once {
    seen: usize,
    last: Option<(PlayerId, Asked)>,
    place: usize,
    joined: u32,
    /// Every question that followed another.
    pub followed: Vec<Followed>,
    /// Every question asked, those that followed another included.
    pub asked: usize,
    /// The runs of two questions and more, by their length.
    pub lengths: Vec<usize>,
}

/// Whether `event` may tell `player` something they did not know, or shows that the play is over.
fn tells(event: &Event, player: PlayerId) -> bool {
    match event {
        Event::ChoiceMade { player: who, .. } => *who != player,
        Event::StepBegan { .. }
        | Event::TurnBegan { .. }
        | Event::PriorityPassed { .. }
        | Event::CardDrawn { .. }
        | Event::LibraryLooked(_)
        | Event::HandLooked(_)
        | Event::Revealed(_)
        | Event::Scried(_)
        | Event::Surveilled(_)
        | Event::ChosenAtRandom { .. }
        | Event::PlayersChosenAtRandom { .. }
        | Event::KindChosenAtRandom { .. }
        | Event::DieRolled { .. }
        | Event::CoinFlipped { .. }
        | Event::FaceDownLooked { .. }
        | Event::R110ChoiceRevealed { .. }
        | Event::Explored { .. }
        | Event::Clashed { .. }
        | Event::ManualAction { .. } => true,
        Event::ZoneChanged { from, .. } => {
            matches!(from, mtg_engine::zones::Zone::Library(_))
        }
        _ => false,
    }
}

/// The words of a question, its numbers left out.
fn words(kind: &DecisionKind) -> String {
    let text = match kind {
        DecisionKind::ChooseCards(asked) => &asked.text,
        DecisionKind::ChooseTargets(asked) => &asked.wording,
        DecisionKind::ChooseNumber(asked) => &asked.text,
        DecisionKind::ChooseOption(asked) => &asked.text,
        DecisionKind::YesNo(asked) => &asked.text,
        _ => return String::new(),
    };
    text.chars().filter(|sign| !sign.is_ascii_digit()).collect()
}

fn asked(engine: &Engine, decision: &Decision) -> Asked {
    let state = engine.state();
    let name = |id| {
        state
            .object(id)
            .map_or_else(String::new, |object| object.card().name.clone())
    };
    let (play, source) = if let Some(now) = engine.announced_now() {
        let play = match (now.trigger, now.ability) {
            (Some(_), _) => Play::Trigger,
            (None, Some(_)) => Play::Activation,
            (None, None) => Play::Cast,
        };
        (play, Some(now.source))
    } else if let Some(resolving) = state.resolving() {
        let object = resolving.object();
        let source = state
            .object(object)
            .and_then(|found| found.ability())
            .map_or(object, |ability| ability.source().id);
        (Play::Resolution, Some(source))
    } else {
        (Play::Rule, None)
    };
    let (with, joins) = engine
        .as_one()
        .map_or((0, ""), |run| match run.then.as_deref() {
            // The cards of a cost are asked one payment after another.
            Some(Then::Cards(_)) if decision.kind.name() == "yes-no" => (1, "CardsOfYes"),
            Some(Then::Cards(options)) => {
                (u32::MAX, if options.min > 0 { "CardsOfX" } else { "Cards" })
            }
            Some(Then::Others(later)) => (u32::try_from(later.len()).unwrap_or(0), "Others"),
            Some(Then::Number(_)) => (1, "Number"),
            Some(Then::Targets(_)) => (1, "Targets"),
            Some(Then::Split(_)) => (1, "Split"),
            Some(Then::Choices(_)) => (1, "Choices"),
            Some(Then::Target(_)) => (1, "Target"),
            None => (run.times.saturating_sub(1), "times"),
        });
    Asked {
        kind: decision.kind.name(),
        pays: matches!(decision.kind, DecisionKind::PayMana(_)).then(|| Pays::of(engine)),
        words: words(&decision.kind),
        play,
        card: source.map_or_else(String::new, name),
        source: source.map(mtg_core::ids::ObjectId::get),
        with,
        joins,
    }
}

/// Why `after` follows `before`.
fn cause(before: &Asked, after: &Asked) -> Cause {
    let trigger = |one: &Asked| one.play == Play::Trigger;
    if after.kind == "pay-mana" {
        return Cause::Payment;
    }
    if before.kind == "order-triggers" || trigger(before) != trigger(after) {
        return Cause::NextTrigger;
    }
    if trigger(after) && before.kind == after.kind && before.words == after.words {
        return Cause::EqualTrigger;
    }
    if trigger(after) && (before.source != after.source || after.kind == "choose-mode") {
        return Cause::NextTrigger;
    }
    match (before.kind, after.kind) {
        (one, other) if one == other && before.words == after.words => Cause::Again,
        ("choose-number", "choose-cards") => Cause::NumberThenPicks,
        ("choose-number", "choose-targets") => Cause::NumberThenTargets,
        ("choose-mode", "choose-targets") => Cause::ModesThenTargets,
        ("choose-targets", "choose-targets") => Cause::TargetsThenTargets,
        ("choose-costs", _) => Cause::CostsThenMore,
        ("choose-option", _) => Cause::OptionThenMore,
        ("yes-no", _) => Cause::YesThenMore,
        ("choose-cards", _) if after.play != Play::Resolution => Cause::CostThenMore,
        _ => Cause::Other,
    }
}

impl Once {
    /// Takes note of the question `engine` asks now, before it is answered.
    pub fn look(&mut self, engine: &Engine) {
        let Some(decision) = engine.decision() else {
            return;
        };
        let events = engine.events();
        let new = events.get(self.seen.min(events.len())..).unwrap_or(&[]);
        let player = decision.player;
        // What a search takes out of the library is what its player picked.
        let searched = new
            .iter()
            .any(|event| matches!(event, Event::CardsFound(_)));
        let told = new.iter().any(|event| {
            tells(event, player) && !(searched && matches!(event, Event::ZoneChanged { .. }))
        });
        self.seen = events.len();
        let apart = matches!(
            decision.kind,
            DecisionKind::Priority(_)
                | DecisionKind::Mulligan(_)
                | DecisionKind::BottomCards(_)
                | DecisionKind::DeclareAttackers(_)
                | DecisionKind::DeclareBlockers(_)
                | DecisionKind::Discard(_)
        );
        if apart || told || self.last.as_ref().is_some_and(|(who, _)| *who != player) {
            self.end();
        }
        if apart || sole_answer(engine.state(), decision).is_some() {
            return;
        }
        let now = asked(engine, decision);
        if let Some((_, before)) = &self.last {
            let same_play = before.play == now.play && before.source == now.source;
            if self.joined > 0
                && same_play
                && (self.joined != u32::MAX || now.kind == "choose-cards")
            {
                if self.joined != u32::MAX {
                    self.joined -= 1;
                }
                self.followed.push(Followed {
                    cause: cause(before, &now),
                    before: before.clone(),
                    after: now,
                    place: self.place,
                    joined: Some(before.joins),
                });
                return;
            }
            self.place += 1;
            self.followed.push(Followed {
                cause: cause(before, &now),
                before: before.clone(),
                after: now.clone(),
                place: self.place,
                joined: None,
            });
        }
        self.asked += 1;
        self.joined = now.with;
        self.last = Some((player, now));
    }

    /// Ends the run that is open.
    pub fn end(&mut self) {
        if self.place > 0 {
            self.lengths.push(self.place + 1);
        }
        (self.place, self.joined, self.last) = (0, 0, None);
    }
}
