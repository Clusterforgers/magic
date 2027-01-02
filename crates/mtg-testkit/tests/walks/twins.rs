//! Goal: two games that must go alike (this is not a test module itself): each answer of the first is given in the
//! second in the names of the second, and what happened and what is asked next are compared step by step.

use std::collections::BTreeMap;

use mtg_core::card::CardType;
use mtg_core::ids::{ObjectId, PlayerId};
use mtg_core::mana::ManaType;
use mtg_engine::abilities::{AbilityRef, AbilitySource, Grant};
use mtg_engine::choose::{
    CardsChoice, Choice, CostsChoice, DivideChoice, OptionChoice, OrderChoice, ReplacementChoice,
    ReplacementOptions, ScryChoice, Target, TargetChoice, TriggersChoice,
};
use mtg_engine::combat::AttackTarget;
use mtg_engine::decision::{
    Answer, Decision, DecisionKind, MulliganChoice, PayChoice, PriorityAction,
};
use mtg_engine::mana::{ManaSource, Payment};
use mtg_engine::manual::{ManualAction, ManualZone};
use mtg_engine::object::{GameObject, ObjectRef};
use mtg_engine::turn::Step;
use mtg_engine::zones::Zone;
use mtg_engine::{Engine, Event};
use mtg_testkit::RandomBot;
use mtg_testkit::bot::{apply_answer, w11a_declaration};

/// The number of a gift promised to the first seat, among the costs a player pays (`keywords/gift.rs`).
const SEAT_BASE: usize = 1 << 16;

/// What the objects and seats of the first game are called in the second.
#[derive(Debug, Clone, Default)]
pub struct Names {
    /// The seats are this many places further round the table.
    pub turned: usize,
    /// The seats at the table.
    pub seats: usize,
    /// The objects both games began with.
    begun: BTreeMap<u64, u64>,
    /// From this number of the first game on, objects are made in the same order from that number of the second.
    made: Vec<(u64, u64)>,
    /// The card that is a token in the second game.
    token: Option<ObjectId>,
}

impl Names {
    /// Whether the seats sit in another order in the second game.
    fn moved(&self) -> bool {
        self.turned > 0
    }

    /// Pairs the cards of two games by their places in each zone.
    pub fn paired(a: &Engine, b: &Engine, turned: usize) -> Names {
        let (one, two) = (a.state(), b.state());
        let seats = one.players().len();
        let mut names = Names {
            turned,
            seats,
            begun: BTreeMap::new(),
            made: vec![(one.next_object().get(), two.next_object().get())],
            token: None,
        };
        let of = |engine: &Engine, seat: usize| -> Vec<Vec<ObjectId>> {
            let state = engine.state();
            let seat = PlayerId::from_index(seat);
            let field = state.zone(Zone::Battlefield).iter().copied();
            let field = field.filter(|id| state.object(*id).is_some_and(|o| o.owner() == seat));
            let exile = state.zone(Zone::Exile).iter().copied();
            let exile = exile.filter(|id| state.object(*id).is_some_and(|o| o.owner() == seat));
            vec![
                state.zone(Zone::Library(seat)).to_vec(),
                state.zone(Zone::Hand(seat)).to_vec(),
                state.zone(Zone::Graveyard(seat)).to_vec(),
                state.zone(Zone::Command(seat)).to_vec(),
                state.zone(Zone::Stack).to_vec(),
                field.collect(),
                exile.collect(),
            ]
        };
        for seat in 0..seats {
            let there = (seat + turned) % seats;
            for (mine, theirs) in of(a, seat).into_iter().zip(of(b, there)) {
                let pairs = mine.into_iter().zip(theirs);
                names.begun.extend(pairs.map(|(a, b)| (a.get(), b.get())));
            }
        }
        names
    }

    /// Calls the objects made from now on by their order.
    pub fn count_from_here(&mut self, a: &Engine, b: &Engine) {
        self.made
            .push((a.state().next_object().get(), b.state().next_object().get()));
    }

    /// The second game makes one object the first does not.
    pub fn one_more(&mut self) {
        if let Some((_, there)) = self.made.last_mut() {
            *there += 1;
        }
    }

    /// Calls `a` of the first game `b`.
    pub fn call(&mut self, a: ObjectId, b: ObjectId) {
        self.begun.insert(a.get(), b.get());
    }

    /// Calls the card `a` of the first game the token `b`, which never changed zones.
    pub fn call_token(&mut self, a: ObjectId, b: ObjectId) {
        self.call(a, b);
        self.token = Some(a);
    }

    fn number(&self, id: u64) -> u64 {
        if let Some(named) = self.begun.get(&id) {
            return *named;
        }
        self.made
            .iter()
            .rev()
            .find(|(from, _)| *from <= id)
            .map_or(id, |(from, to)| id - from + to)
    }

    /// The object in the second game.
    pub fn object(&self, id: ObjectId) -> ObjectId {
        ObjectId(self.number(id.get()))
    }

    /// The seat in the second game.
    pub fn seat(&self, player: PlayerId) -> PlayerId {
        PlayerId::from_index((player.index() + self.turned) % self.seats.max(1))
    }

    /// `text` of the first game in the names of the second.
    pub fn text(&self, text: &str) -> String {
        if self.turned == 0
            && self.begun.iter().all(|(a, b)| a == b)
            && self.made.iter().all(|(a, b)| a == b)
        {
            return text.to_owned();
        }
        let mut said = String::with_capacity(text.len());
        let mut rest = text;
        while let Some(at) = rest
            .find("Id(")
            .into_iter()
            .chain(rest.find("R110Seat(").map(|at| at + 6))
            .min()
        {
            let (before, after) = rest.split_at(at + 3);
            said.push_str(before);
            let end = after.find(')').unwrap_or(0);
            let number = after[..end].parse::<u64>();
            match number {
                Ok(number) if before.ends_with("ObjectId(") => {
                    said.push_str(&self.number(number).to_string());
                }
                // The seat nobody has ("that planeswalker's controller", said of a player) is nobody's in both.
                Ok(number) if number == u64::from(u8::MAX) => said.push_str(&after[..end]),
                Ok(number) if before.ends_with("PlayerId(") || before.ends_with("Seat(") => {
                    let seat = self.seat(PlayerId(number));
                    said.push_str(&seat.get().to_string());
                }
                _ => said.push_str(&after[..end]),
            }
            rest = &after[end..];
        }
        said.push_str(rest);
        // A gift promised to a seat stands as a number of its own; so does the ability of a land type.
        if self.turned > 0 && said.contains("6553") && !said.contains("ability: 6553") {
            let gift = |seat: usize| (SEAT_BASE + seat).to_string();
            for seat in 0..self.seats {
                let there = self.seat(PlayerId::from_index(seat)).index();
                said = said.replace(&gift(seat), &format!("gift {there}"));
            }
            for seat in 0..self.seats {
                said = said.replace(&format!("gift {seat}"), &gift(seat));
            }
        }
        said
    }

    fn all(&self, ids: &[ObjectId]) -> Vec<ObjectId> {
        ids.iter().map(|id| self.object(*id)).collect()
    }

    fn pairs(&self, pairs: &[(ObjectId, ObjectId)]) -> Vec<(ObjectId, ObjectId)> {
        pairs
            .iter()
            .map(|(a, b)| (self.object(*a), self.object(*b)))
            .collect()
    }

    fn target(&self, target: &Target) -> Target {
        match target {
            Target::Player(player) => Target::Player(self.seat(*player)),
            Target::Object(object) => Target::Object(ObjectRef {
                id: self.object(object.id),
                counter: if self.token == Some(object.id) {
                    0
                } else {
                    object.counter
                },
            }),
        }
    }

    fn attacks(&self, attacks: &[(ObjectId, AttackTarget)]) -> Vec<(ObjectId, AttackTarget)> {
        attacks
            .iter()
            .map(|(id, at)| {
                let at = match at {
                    AttackTarget::Player(player) => AttackTarget::Player(self.seat(*player)),
                    AttackTarget::Planeswalker(id) => AttackTarget::Planeswalker(self.object(*id)),
                };
                (self.object(*id), at)
            })
            .collect()
    }

    fn payment(&self, paid: &Payment) -> Payment {
        let mut paid = paid.clone();
        for ManaSource { object, .. } in &mut paid.taps {
            *object = self.object(*object);
        }
        for one in &mut paid.convoke {
            one.creature = self.object(one.creature);
        }
        paid.improvise = self.all(&paid.improvise);
        paid.delve = self.all(&paid.delve);
        paid
    }

    fn ability(&self, mut ability: AbilityRef) -> AbilityRef {
        ability.object = self.object(ability.object);
        if let AbilitySource::Granted(grant) | AbilitySource::GrantedKeyword(grant) =
            &mut ability.source
        {
            match grant {
                Grant::Borrowed { donor: from, .. }
                | Grant::R111Lent { donor: from, .. }
                | Grant::Static { source: from, .. } => *from = self.object(*from),
                Grant::Ring { player, .. } => *player = self.seat(*player),
                _ => {}
            }
        }
        ability
    }

    /// What a player does at priority, in the second game.
    pub fn action(&self, action: &PriorityAction) -> PriorityAction {
        use PriorityAction as P;
        match action {
            P::PlayLand(id) => P::PlayLand(self.object(*id)),
            P::PlayLandFace(id, face) => P::PlayLandFace(self.object(*id), *face),
            P::CastSpell(id) => P::CastSpell(self.object(*id)),
            P::ActivateMana(source) => P::ActivateMana(ManaSource {
                object: self.object(source.object),
                ..*source
            }),
            P::Activate(ability) => P::Activate(self.ability(*ability)),
            P::Suspend(id) => P::Suspend(self.object(*id)),
            P::Foretell(id) => P::Foretell(self.object(*id)),
            P::Plot(id) => P::Plot(self.object(*id)),
            P::R120Discard(id) => P::R120Discard(self.object(*id)),
            P::TurnFaceUp(id) => P::TurnFaceUp(self.object(*id)),
            P::CastPrepared(id) => P::CastPrepared(self.object(*id)),
            P::UnlockDoor(id, door) => P::UnlockDoor(self.object(*id), *door),
            P::IgnoreEffect(id) => P::IgnoreEffect(self.object(*id)),
            P::UndoMana(id) => P::UndoMana(self.object(*id)),
            other => other.clone(),
        }
    }

    /// The same answer in the second game.
    pub fn answer(&self, answer: &Answer) -> Answer {
        let shares = |shares: &[(Target, u32)]| -> Vec<(Target, u32)> {
            shares.iter().map(|(t, n)| (self.target(t), *n)).collect()
        };
        match answer {
            Answer::Mulligan(MulliganChoice::R115ExileHand(id)) => {
                Answer::Mulligan(MulliganChoice::R115ExileHand(self.object(*id)))
            }
            Answer::BottomCards(ids) => Answer::BottomCards(self.all(ids)),
            Answer::Priority(action) => Answer::Priority(self.action(action)),
            Answer::PayMana(PayChoice::Manual(paid)) => {
                Answer::PayMana(PayChoice::Manual(self.payment(paid)))
            }
            Answer::PayMana(PayChoice::Complete(paid)) => {
                Answer::PayMana(PayChoice::Complete(self.payment(paid)))
            }
            Answer::PayMana(PayChoice::Activate(ability)) => {
                Answer::PayMana(PayChoice::Activate(self.ability(*ability)))
            }
            Answer::DeclareAttackers(attacks) => Answer::DeclareAttackers(self.attacks(attacks)),
            Answer::DeclareExerting {
                attackers,
                exert,
                bands,
                r114_enlist,
            } => Answer::DeclareExerting {
                attackers: self.attacks(attackers),
                exert: self.all(exert),
                bands: bands.iter().map(|band| self.all(band)).collect(),
                r114_enlist: self.pairs(r114_enlist),
            },
            Answer::DeclareBlockers(blocks) => Answer::DeclareBlockers(self.pairs(blocks)),
            Answer::AssignDamage(shares) => Answer::AssignDamage(
                shares
                    .iter()
                    .map(|(id, n)| (self.object(*id), *n))
                    .collect(),
            ),
            Answer::Discard(ids) => Answer::Discard(self.all(ids)),
            Answer::ChooseTargets(TargetChoice::Targets(targets)) => Answer::ChooseTargets(
                TargetChoice::Targets(targets.iter().map(|t| self.target(t)).collect()),
            ),
            Answer::ChooseTargets(TargetChoice::Shares(given)) => {
                Answer::ChooseTargets(TargetChoice::Shares(shares(given)))
            }
            Answer::DivideAmount(DivideChoice::Division(given)) => {
                Answer::DivideAmount(DivideChoice::Division(shares(given)))
            }
            Answer::ChooseCards(CardsChoice(ids)) => {
                Answer::ChooseCards(CardsChoice(self.all(ids)))
            }
            // A gift is promised to a seat by a number of its own (CR 702.174a).
            Answer::ChooseCosts(CostsChoice::Costs(costs)) => {
                let cost = |cost: &usize| match cost.checked_sub(SEAT_BASE) {
                    Some(seat) => SEAT_BASE + self.seat(PlayerId::from_index(seat)).index(),
                    None => *cost,
                };
                Answer::ChooseCosts(CostsChoice::Costs(costs.iter().map(cost).collect()))
            }
            Answer::OrderCards(OrderChoice(ids)) => Answer::OrderCards(OrderChoice(self.all(ids))),
            Answer::Scry(ScryChoice { top, bottom }) => Answer::Scry(ScryChoice {
                top: self.all(top),
                bottom: self.all(bottom),
            }),
            Answer::R509BlockPiles(piles) => {
                Answer::R509BlockPiles(piles.iter().map(|pile| self.all(pile)).collect())
            }
            Answer::P170aAssignSectors(sectors) => Answer::P170aAssignSectors(
                sectors
                    .iter()
                    .map(|(id, s)| (self.object(*id), *s))
                    .collect(),
            ),
            Answer::AsOne(answers) => {
                Answer::AsOne(answers.iter().map(|one| self.answer(one)).collect())
            }
            other => other.clone(),
        }
    }
}

/// What of two games is compared, and what the rules let differ.
#[derive(Debug, Clone, Copy, Default)]
#[allow(clippy::struct_excessive_bools)]
pub struct Held {
    /// Events of these names are not compared.
    pub but: &'static [&'static str],
    /// What is asked is compared by its kind alone, for a relation that offers more or other ways to pay.
    pub kinds_only: bool,
    /// With `kinds_only`, what a player may do at priority is compared whole all the same.
    pub offers: bool,
    /// The number of an effect says nothing.
    pub effects_apart: bool,
    /// How often an object has changed zones says nothing.
    pub counts_apart: bool,
    /// The rules of what is copied say nothing.
    pub rules_apart: bool,
    /// Which mana paid says nothing.
    pub mana_apart: bool,
    /// Mana of any color can be spent as any color in one game alone, so it is compared while no other mana is about.
    pub any_mana: bool,
}

/// Two games side by side.
pub struct Twins {
    pub a: Engine,
    pub b: Engine,
    pub names: Names,
    pub held: Held,
    /// What went differently first.
    pub wrong: Option<String>,
    bot: RandomBot,
    left: usize,
    /// Answers given in both.
    pub answers: usize,
    /// Whether what happens now is not compared.
    pub quiet: bool,
    /// A permanent and the token that is its copy.
    pub own: Option<(ObjectId, ObjectId)>,
    /// The games parted by chance and are compared no more.
    over: bool,
    /// Whether the permanent and its copy are only just coming.
    pub fresh: bool,
}

/// What the engine notes for itself: the events that follow from it say what it means.
const NOTES: [&str; 5] = [
    "LoopOffered",
    "ManualAction",
    "NothingToDo",
    "Remembered",
    "StepDone",
];

/// What a player may play and activate at priority.
fn plays(kind: &DecisionKind) -> String {
    match kind {
        DecisionKind::Priority(options) => format!(
            "plays {:?} {:?} {:?}",
            options.playable_lands, options.castable, options.abilities
        ),
        _ => kind.name().to_owned(),
    }
}

/// What of two lists of parts is in one alone, for a finding.
fn apart(one: &str, two: &str) -> String {
    let (one, two) = (parts(one), parts(two));
    let only = |list: &[&str], other: &[&str]| -> String {
        let mut other = other.to_vec();
        let mut only = Vec::new();
        for part in list {
            match other.iter().position(|one| one == part) {
                Some(at) => drop(other.swap_remove(at)),
                None => only.push(*part),
            }
        }
        only.join(" ").chars().take(240).collect()
    };
    format!("{} / {}", only(&one, &two), only(&two, &one))
}

/// Where two texts part, with what stands around it.
fn parting(one: &str, two: &str) -> String {
    let at = one
        .bytes()
        .zip(two.bytes())
        .take_while(|(a, b)| a == b)
        .count();
    let around = |text: &str| -> String {
        let skip = text[..]
            .char_indices()
            .filter(|(byte, _)| *byte < at)
            .count()
            .saturating_sub(110);
        text.chars().skip(skip).take(170).collect()
    };
    format!("{} <> {}", around(one), around(two))
}

/// The name of an event or a value printed by `Debug`.
pub fn word(text: &str) -> &str {
    text.split(|letter: char| !letter.is_alphanumeric())
        .next()
        .unwrap_or_default()
}

/// `text` with the number after each `mark` taken out.
fn without(text: &str, mark: &str) -> String {
    let mut said = String::with_capacity(text.len());
    let mut parts = text.split(mark);
    said.push_str(parts.next().unwrap_or_default());
    for part in parts {
        said.push_str(mark);
        said.push_str(part.trim_start_matches(|letter: char| letter.is_ascii_digit()));
    }
    said
}

/// `text` with the list after each `mark` taken out.
fn emptied(text: &str, mark: &str) -> String {
    let mut parts = text.split(mark);
    let mut said = parts.next().unwrap_or_default().to_owned();
    for part in parts {
        said.push_str(mark);
        said.push_str(&part[part.find(']').unwrap_or(0)..]);
    }
    said
}

/// The object an event makes.
fn made(event: &Event) -> Option<ObjectId> {
    match event {
        Event::TokenCreated(token) => Some(token.object),
        Event::SpellCopied(copy) => Some(copy.object),
        Event::CardCopied(copy) => Some(copy.object),
        Event::RadiationBegan { object, .. } => Some(*object),
        _ => None,
    }
}

/// The parts of a text in an order of their own, for lists the two games keep in the order of their numbers.
fn parts(text: &str) -> Vec<&str> {
    let mut parts: Vec<&str> = text
        .split([',', '[', ']', '{', '}', '(', ')', ' '])
        .filter(|part| !part.is_empty())
        .collect();
    parts.sort_unstable();
    parts
}

impl Twins {
    /// Two games paired by the places of their cards.
    pub fn new(a: Engine, b: Engine, turned: usize, held: Held) -> Twins {
        let names = Names::paired(&a, &b, turned);
        let state = a.state();
        let asked = a.decision().map(|asked| &asked.kind);
        let waits = !matches!(asked, Some(DecisionKind::Priority(_)))
            || state.stack().len() + state.pending_triggers().len() > 1;
        let moved = names.moved();
        Twins {
            names,
            a,
            b,
            held,
            wrong: None,
            bot: RandomBot::new(17, 1),
            left: 700,
            answers: 0,
            quiet: false,
            own: None,
            // What triggered before the games were paired may wait in another order.
            over: moved && waits,
            fresh: false,
        }
    }

    fn told(&self, text: String) -> String {
        let mut text = text;
        if self.names.moved() {
            text = ["seat ", "Seat ", "player ", "timestamp: "]
                .iter()
                .fold(text, |text, mark| without(&text, mark));
            if let Some(at) = text.find("proposal: Some(") {
                text.truncate(at);
            }
            // A question of no spell or ability names one of the cards it is about.
            if text.contains("OrderCards(") || text.contains("ChooseCards(") {
                text = without(&text, "{ source: ObjectId(");
            }
            // The groups of the legal targets are numbers the question makes up for itself.
            text = ["keys: [", "groups: [", "apart: ["]
                .iter()
                .fold(text, |text, mark| emptied(&text, mark));
        }
        // Effects made at one time are numbered by the seats they reach.
        if self.held.effects_apart || self.names.moved() {
            text = without(&without(&text, "EffectId("), "timestamp: ");
        }
        if self.held.counts_apart {
            text = without(&text, "counter: ");
        }
        text
    }

    /// What an event says, as far as it is compared: a snapshot repeats what other events said.
    fn said(&self, event: &Event) -> String {
        match event {
            Event::AbilityTriggered(made) => {
                format!(
                    "AbilityTriggered {:?} {} {:?} {:?} {:?} {:?}",
                    made.source,
                    made.ability,
                    made.origin,
                    made.controller,
                    made.cause.subjects,
                    made.cause.amount
                )
            }
            Event::AbilityPutOnStack(put) => format!(
                "AbilityPutOnStack {:?} {:?} {:?} {:?} {:?} {:?} {:?}",
                put.object,
                put.source,
                put.controller,
                put.choices.targets,
                put.choices.modes,
                put.choices.x,
                put.choices.division
            ),
            Event::DelayedTriggerCreated(made) => {
                format!("DelayedTriggerCreated {:?}", made.source)
            }
            // The place of what is chosen in a list the games keep in orders of their own; what follows says what it was.
            Event::ChoiceMade {
                player,
                choice: Choice::Option(_) | Choice::Vote(_) | Choice::Replacement(_),
            } => format!("ChoiceMade {player:?}"),
            // A token sacrificed for mana is named by nothing any more.
            Event::ManaAdded { player, mana, .. } if self.held.mana_apart => {
                format!("ManaAdded {player:?} {mana:?}")
            }
            Event::AnnouncementRewound { object, .. } => format!("AnnouncementRewound {object:?}"),
            Event::VotesFinished { .. } => "VotesFinished".to_owned(),
            Event::TriggersOrdered { player, .. } => format!("TriggersOrdered {player:?}"),
            Event::TriggerRemoved { source, .. } => format!("TriggerRemoved {source:?}"),
            Event::SpellCast { .. } if self.held.mana_apart => {
                let text = format!("{event:?}");
                text.split(", spent:").next().unwrap_or_default().to_owned()
            }
            Event::SpellCopied(copy) if self.held.mana_apart => {
                format!("SpellCopied {:?} {:?}", copy.object, copy.of)
            }
            Event::TokenCreated(token) if self.held.rules_apart => {
                format!(
                    "TokenCreated {:?} {} {:?}",
                    token.object, token.name, token.controller
                )
            }
            // The entering itself: a card moves and a token is made (CR 111.1).
            Event::ZoneChanged {
                object,
                to: Zone::Battlefield,
                ..
            } if self.entering(*object, true) => String::new(),
            Event::TokenCreated(token) if self.entering(token.object, false) => String::new(),
            _ if self.held.mana_apart => {
                let text = format!("{event:?}");
                text.split("spent: [").next().unwrap_or_default().to_owned()
            }
            _ => format!("{event:?}"),
        }
    }

    /// Whether `object` is the card (`first`) or the token compared, and has only just come.
    fn entering(&self, object: ObjectId, first: bool) -> bool {
        let own = self
            .own
            .map(|(card, token)| if first { card } else { token });
        self.fresh && own == Some(object)
    }

    /// Whether the permanent and the token that is its copy are both in play: only the card is still something elsewhere
    /// (CR 111.7).
    pub fn both_stay(&self) -> bool {
        let here = |engine: &Engine, id: ObjectId| {
            (engine.state().object(id)).is_some_and(|object| object.zone() == Zone::Battlefield)
        };
        self.own
            .is_none_or(|(card, token)| here(&self.a, card) && here(&self.b, token))
    }

    /// Whether the first seat has mana that is not of any color it likes, for which a permission to spend it as any color
    /// counts (CR 609.4b).
    fn other_mana(&self) -> bool {
        let state = self.a.state();
        let seat = PlayerId(0);
        if state
            .player(seat)
            .is_some_and(|player| !player.mana().is_empty())
        {
            return true;
        }
        let asked = self.a.decision().filter(|asked| asked.player == seat);
        let Some(DecisionKind::Priority(options)) = asked.map(|asked| &asked.kind) else {
            return false;
        };
        let mut lands: BTreeMap<ObjectId, Vec<ManaType>> = BTreeMap::new();
        for option in &options.mana_abilities {
            let of = lands.entry(option.source.object).or_default();
            if !of.contains(&option.produces) {
                of.push(option.produces);
            }
        }
        let makes_mana = |id: ObjectId| {
            let object = state.object(id);
            object.is_some_and(|object| format!("{:?}", object.card().rules).contains("AddMana"))
        };
        lands.values().any(|kinds| kinds.len() < 5)
            || options.abilities.iter().any(|one| makes_mana(one.object))
    }

    /// Pairs the objects made at one time for several players or targets, which the seats put in another order.
    fn pair(&mut self, one: &[Event], two: &[Event]) {
        let made = |events: &[Event]| -> Vec<(ObjectId, String)> {
            let mut list = Vec::new();
            for event in events {
                if let Some(id) = made(event) {
                    let own = format!("{id:?}");
                    list.push((id, self.said(event).replacen(&own, "it", 1)));
                }
            }
            list
        };
        let one_copies = one
            .iter()
            .any(|event| matches!(event, Event::SpellCopied(_)));
        let (one, mut two) = (made(one), made(two));
        if !self.names.moved() || one.len() < 2 || one.len() != two.len() {
            return;
        }
        let mut pairs = Vec::new();
        for (id, text) in one {
            let text = self.told(self.names.text(&text));
            let Some(at) = two
                .iter()
                .position(|(_, other)| self.told(other.clone()) == text)
            else {
                return;
            };
            pairs.push((id, two.remove(at).0));
        }
        // The copies of a spell go on the stack in the order its controller likes (CR 707.10, 405.3).
        let spells = one_copies && pairs.windows(2).any(|two| two[0].1 > two[1].1);
        self.over |= spells;
        for (a, b) in pairs {
            self.names.call(a, b);
        }
    }

    /// The abilities of `player` that wait for the stack to be put in order.
    fn waiting(&self, engine: &Engine, player: PlayerId) -> Vec<String> {
        let waiting = engine.state().pending_triggers().iter();
        waiting
            .filter(|one| !one.ordered() && one.trigger().controller == player)
            .map(|one| self.said(&Event::AbilityTriggered(Box::new(one.trigger().clone()))))
            .collect()
    }

    /// Whether the same ability triggered twice at one time, in another order in the second game (`parted`).
    fn crossed(&self, one: &[Event], two: &[Event]) -> bool {
        let fired = |events: &[Event], named: bool| {
            let mut fired: BTreeMap<String, Vec<String>> = BTreeMap::new();
            for event in events {
                if let Event::AbilityTriggered(made) = event {
                    let said =
                        |text: String| self.told(if named { self.names.text(&text) } else { text });
                    let key = said(format!(
                        "{:?} {} {:?}",
                        made.source, made.ability, made.controller
                    ));
                    fired.entry(key).or_default().push(said(self.said(event)));
                }
            }
            fired
        };
        let (one, two) = (fired(one, true), fired(two, false));
        one.iter().any(|(key, said)| {
            two.get(key).is_some_and(|other| {
                let sorted = |list: &[String]| {
                    let mut list = list.to_vec();
                    list.sort();
                    list
                };
                said != other && sorted(said) == sorted(other)
            })
        })
    }

    /// Whether one of the abilities that triggered does so a limited number of times a turn: of several events at one time
    /// it takes any (CR 603.2h).
    fn limited(&self, events: &[Event]) -> bool {
        events.iter().any(|event| match event {
            Event::AbilityTriggered(made) => {
                (self.a.state().object(made.source.id)).is_some_and(|object| {
                    format!("{:?}", object.own_card().rules).contains("limit: Some(")
                })
            }
            _ => false,
        })
    }

    /// Whether two abilities wait in another order in the second game and no player is asked: the engine leaves the order
    /// of the same ability twice to the order of its events, and either is one its controller may choose (CR 603.3b).
    fn parted(&self) -> bool {
        let heap = |list: &[String]| {
            let mut heap = list.to_vec();
            heap.sort();
            heap
        };
        (0..self.names.seats).map(PlayerId::from_index).any(|seat| {
            let one: Vec<String> = (self.waiting(&self.a, seat).into_iter())
                .map(|text| self.told(self.names.text(&text)))
                .collect();
            let there = self.names.seat(seat);
            let two: Vec<String> = (self.waiting(&self.b, there).into_iter())
                .map(|text| self.told(text))
                .collect();
            one != two && heap(&one) == heap(&two)
        })
    }

    /// What came up by chance: the places the cards of a shuffled library came from and what was chosen at random. No rule
    /// says what comes up (CR 701.9b, 701.24a), and one stream of chance serves the seats in their order, so two games
    /// it treats in different ways are compared no more.
    fn by_chance(events: &[Event]) -> Vec<String> {
        let chance = |event: &&Event| match event {
            Event::LibraryShuffled { .. }
            | Event::ChosenAtRandom { .. }
            | Event::PlayersChosenAtRandom { .. }
            | Event::KindChosenAtRandom { .. }
            | Event::DieRolled { .. }
            | Event::CoinFlipped { .. } => true,
            Event::SpellCast { choices, .. } => choices.random_targets > 0 || choices.random_modes,
            Event::AbilityPutOnStack(put) => {
                put.choices.random_targets > 0 || put.choices.random_modes
            }
            Event::StepDone { amounts, .. } => format!("{amounts:?}").contains("at random"),
            _ => false,
        };
        let mut said: Vec<String> = (events.iter().filter(chance))
            .map(|event| match event {
                Event::StepDone { amounts, .. } => format!("{amounts:?}"),
                Event::SpellCast { choices, .. } => {
                    format!("{:?} {:?}", choices.targets, choices.modes)
                }
                Event::AbilityPutOnStack(put) => {
                    format!("{:?} {:?}", put.choices.targets, put.choices.modes)
                }
                event => format!("{event:?}"),
            })
            .collect();
        said.sort();
        said
    }

    /// Compares two lists of events. What happens at one time has no order, so the events of one answer are compared as
    /// they stand first and else as a heap; what goes on the stack and what resolves keeps its order.
    fn compare(&mut self, one: &[Event], two: &[Event]) {
        if self.wrong.is_some() || self.quiet || self.over {
            return;
        }
        // A token that left stays gone and a card comes back or moves on (CR 111.7, 111.8).
        let own = self.own.filter(|_| !self.fresh);
        let moved_on = |events: &[Event], id: Option<ObjectId>| {
            events.iter().any(|event| {
                matches!(event, Event::ZoneChanged { object, from, .. }
                    if *from != Zone::Battlefield && Some(*object) == id)
            })
        };
        let (card, token) = own.unzip();
        if moved_on(one, card) != moved_on(two, token) {
            self.over = true;
            return;
        }
        // What is done with the card it became is not done with a token (CR 111.7), which is gone too before its owner leaves
        // the game with the card (CR 800.4a).
        let gone = !self.both_stay();
        let of_the_gone = |event: &Event, text: &str, id: Option<ObjectId>| {
            let leaving = matches!(
                event,
                Event::ZoneChanged { .. }
                    | Event::CreatureDied { .. }
                    | Event::AbilityTriggered(_)
                    | Event::AbilityPutOnStack(_)
            );
            gone && !leaving && id.is_some_and(|id| text.contains(&format!("{id:?}")))
        };
        let kept = |events: &[Event], id: Option<ObjectId>| -> Vec<String> {
            events
                .iter()
                .map(|event| (event, self.said(event)))
                .filter(|(event, text)| !text.is_empty() && !of_the_gone(event, text, id))
                .map(|(_, text)| text)
                .filter(|text| !self.held.but.contains(&word(text)) && !NOTES.contains(&word(text)))
                .collect()
        };
        let mut chance = Twins::by_chance(one);
        if !chance.is_empty() {
            chance = chance.iter().map(|text| self.names.text(text)).collect();
            chance.sort();
        }
        if chance != Twins::by_chance(two) {
            self.over = true;
            return;
        }
        let limited = self.names.moved() && self.limited(one);
        let one: Vec<String> = kept(one, card)
            .iter()
            .map(|text| self.told(self.names.text(text)))
            .collect();
        let two: Vec<String> = kept(two, token).into_iter().map(|t| self.told(t)).collect();
        if one == two {
            return;
        }
        let ordered = |list: &[String]| -> Vec<String> {
            let ordered = [
                "AbilityPutOnStack",
                "ResolutionBegan",
                "StepBegan",
                "SpellCast",
            ];
            list.iter()
                .filter(|text| ordered.contains(&word(text)))
                .cloned()
                .collect()
        };
        let heap = |list: &[String]| -> Vec<String> {
            let mut heap: Vec<String> = list.iter().map(|text| parts(text).join(" ")).collect();
            heap.sort();
            heap
        };
        let (a, b) = (heap(&one), heap(&two));
        if a == b && ordered(&one) == ordered(&two) {
            return;
        }
        let only = |list: &[String], other: &[String]| -> String {
            let other = heap(other);
            let mut only = list
                .iter()
                .filter(|text| !other.contains(&parts(text).join(" ")));
            only.next().map_or("nothing".to_owned(), String::clone)
        };
        let kind = if a == b { "order" } else { "event" };
        let (one, two) = (only(&one, &two), only(&two, &one));
        if limited && word(&one) == "AbilityTriggered" {
            self.over = true;
            return;
        }
        let apart = apart(&one, &two);
        let named = self.named(&one);
        let word = word(&one).to_owned();
        let parting = parting(&one, &two);
        self.wrong = Some(format!("{kind} {word}\t{named}\t{apart}\t{parting}"));
    }

    /// Compares what is asked now.
    fn compare_asked(&mut self) {
        if self.wrong.is_some() || self.quiet || self.over {
            return;
        }
        let (one, two) = (self.a.decision(), self.b.decision());
        if self.held.any_mana && self.other_mana() {
            self.over = true;
            return;
        }
        let same = match (one, two) {
            (Some(one), Some(two)) if self.held.kinds_only => {
                let offers = !self.held.offers
                    || parts(&self.names.text(&plays(&one.kind))) == parts(&plays(&two.kind));
                self.names.seat(one.player) == two.player
                    && one.kind.name() == two.kind.name()
                    && offers
            }
            (None, None) => true,
            _ => {
                let (one, two) = (
                    self.told(self.names.text(&format!("{one:?}"))),
                    self.told(format!("{two:?}")),
                );
                one == two || parts(&one) == parts(&two)
            }
        };
        if same {
            return;
        }
        // The abilities of all land cards in all graveyards and the like are numbered in the order of the seats.
        let borrowed = |asked: Option<&Decision>| {
            let text = format!("{asked:?}");
            text.split("ability: ").skip(1).any(|rest| {
                let digits = rest.split(|letter: char| !letter.is_ascii_digit());
                let number = digits.into_iter().next().and_then(|text| text.parse().ok());
                number.is_some_and(|number: u32| (128..60_000).contains(&number))
            })
        };
        if self.names.moved() && (borrowed(one) || borrowed(two)) {
            self.over = true;
            return;
        }
        let (mut one, mut two) = match (one, two) {
            (Some(a), Some(b)) if self.held.offers => (plays(&a.kind), plays(&b.kind)),
            _ => (format!("{one:?}"), format!("{two:?}")),
        };
        one = self.told(self.names.text(&one));
        two = self.told(two);
        let apart = apart(&one, &two);
        let kind = |asked: Option<&Decision>| asked.map_or("nothing", |asked| asked.kind.name());
        let (a, b) = (kind(self.a.decision()), kind(self.b.decision()));
        let named = self.named(&two);
        let parting = parting(&one, &two);
        if std::env::var_os("SAME_GAME").is_some() {
            println!(
                "asked\n{one}\n{two}\nas the first game says it\n{:?}",
                self.a.decision()
            );
        }
        self.wrong = Some(format!("asked {a} <> {b}\t{named}\t{apart}\t{parting}"));
    }

    /// The names of the objects a text of the second game speaks of, and what is resolving there.
    fn named(&self, text: &str) -> String {
        let state = self.b.state();
        let name = |id: ObjectId| {
            state
                .object(id)
                .map_or("?".to_owned(), |object| object.card().name.clone())
        };
        let ids = text
            .split("ObjectId(")
            .skip(1)
            .filter_map(|rest| rest.split(')').next()?.parse().ok());
        let mut names: Vec<String> = ids.take(2).map(|id| name(ObjectId(id))).collect();
        let resolving = state.resolving().map(|now| format!("{now:?}"));
        if let Some(id) = resolving.as_deref().and_then(|text| {
            text.split("ObjectId(")
                .nth(1)?
                .split(')')
                .next()?
                .parse()
                .ok()
        }) {
            names.push(format!("while {}", name(ObjectId(id))));
        }
        names.join(", ")
    }

    /// `answer` to `one` as an answer to `two`, where a thing is chosen by its place in a list the games keep in orders of
    /// their own.
    fn placed(&self, answer: &Answer, one: &DecisionKind, two: &DecisionKind) -> Answer {
        fn all<T: std::fmt::Debug>(list: &[T]) -> Vec<String> {
            list.iter().map(|one| format!("{one:?}")).collect()
        }
        use DecisionKind as D;
        let effectless = |text: String| without(&self.told(text), "EffectId(");
        let place = |one: Vec<String>, two: &[String], at: usize| -> usize {
            let one: Vec<String> = one
                .iter()
                .map(|text| effectless(self.names.text(text)))
                .collect();
            let two: Vec<String> = two.iter().map(|text| effectless(text.clone())).collect();
            let Some(wanted) = one.get(at) else { return at };
            let nth = one[..at].iter().filter(|text| *text == wanted).count();
            let mut same = (0..two.len()).filter(|at| two[*at] == *wanted);
            same.nth(nth).unwrap_or(at)
        };
        match (answer, one, two) {
            (
                Answer::ChooseOption(OptionChoice(at)),
                D::ChooseOption(one),
                D::ChooseOption(two),
            ) => Answer::ChooseOption(OptionChoice(place(
                all(&one.options),
                &all(&two.options),
                *at,
            ))),
            (
                Answer::ChooseReplacement(ReplacementChoice(at)),
                D::ChooseReplacement(one),
                D::ChooseReplacement(two),
            ) => {
                // What each leads to tells of the whole batch, which the games keep in orders of their own.
                let all = |asked: &ReplacementOptions| -> Vec<String> {
                    (asked.candidates.iter())
                        .map(|one| format!("{:?} {} {:?}", one.source, one.ability, one.shield))
                        .collect()
                };
                let at = place(all(one), &all(two), *at);
                Answer::ChooseReplacement(ReplacementChoice(at))
            }
            (
                Answer::OrderTriggers(TriggersChoice(order)),
                D::OrderTriggers(one),
                D::OrderTriggers(two),
            ) => {
                let list = |engine: &Engine, all: Vec<String>| {
                    let player = engine.decision().map(|asked| asked.player);
                    let waiting = player.map_or(Vec::new(), |player| self.waiting(engine, player));
                    if waiting.len() == all.len() {
                        waiting
                    } else {
                        all
                    }
                };
                let one = list(&self.a, all(&one.triggers));
                let two = list(&self.b, all(&two.triggers));
                let place = |at: &usize| place(one.clone(), &two, *at);
                Answer::OrderTriggers(TriggersChoice(order.iter().map(place).collect()))
            }
            _ => self.names.answer(answer),
        }
    }

    /// Prints an answer of the first game and what followed in both.
    fn show(&self, answer: &Answer, one: &[Event], two: &[Event]) {
        println!("== {answer:?}");
        for (game, events) in [("A", one), ("B", two)] {
            for event in events {
                let said: String = self.said(event).chars().take(300).collect();
                println!("{game} {said}");
            }
        }
    }

    /// Gives `answer` in both games; `false` once they differ or either is over.
    fn give(&mut self, answer: &Answer) -> bool {
        let (Some(one), Some(two)) = (self.a.decision().cloned(), self.b.decision().cloned())
        else {
            return false;
        };
        let theirs = self.placed(answer, &one.kind, &two.kind);
        if std::env::var_os("SAME_GAME").is_some() {
            println!("{:?}\n{:?}\n{answer:?} is {theirs:?}", one.kind, two.kind);
        }
        let done = (
            apply_answer(&mut self.a, &one, answer.clone()),
            apply_answer(&mut self.b, &two, theirs),
        );
        self.answers += 1;
        match done {
            (Ok(one), Ok(two)) => {
                if std::env::var_os("SAME_GAME").is_some() {
                    self.show(answer, &one, &two);
                }
                self.pair(&one, &two);
                self.compare(&one, &two);
                self.over |= !self.both_stay();
                self.compare_asked();
                // Which of several lands or cards pays a cost is the engine's own choice when it is left to it.
                if (self.names.moved() || self.own.is_some())
                    && self.wrong.is_some()
                    && matches!(answer, Answer::PayMana(_))
                {
                    self.wrong = None;
                    self.over = true;
                }
                let ordering = |engine: &Engine| {
                    let asked = engine.decision().map(|asked| &asked.kind);
                    matches!(asked, Some(DecisionKind::OrderTriggers(_)))
                };
                self.over |= self.names.moved()
                    && (self.crossed(&one, &two) || !ordering(&self.a) && self.parted());
            }
            (Err(_), Err(_)) => return false,
            // One game asks what the other doesn't while they are not compared.
            _ if self.quiet => self.over = true,
            // A card in the graveyard may be chosen there, a token ceased to exist (CR 111.7).
            _ if !self.both_stay() => self.over = true,
            (one, two) => {
                self.wrong = Some(format!(
                    "refused\t{answer:?}\t{:?} <> {:?}",
                    one.err(),
                    two.err()
                ));
            }
        }
        self.wrong.is_none() && !self.over
    }

    /// Answers one question in both games.
    pub fn step(&mut self) -> bool {
        self.left = self.left.saturating_sub(1);
        if self.left == 0 || self.wrong.is_some() {
            return false;
        }
        let Some(decision) = self.a.decision().cloned() else {
            return false;
        };
        let given = match &decision.kind {
            DecisionKind::Priority(_) => Answer::Priority(PriorityAction::Pass),
            DecisionKind::PayMana(options) if options.auto_available => {
                Answer::PayMana(PayChoice::Auto)
            }
            DecisionKind::DeclareAttackers(options)
                if self.a.state().active_player() == Some(PlayerId(0)) =>
            {
                let all: Vec<(ObjectId, AttackTarget)> = options
                    .attackers
                    .iter()
                    .filter_map(|one| Some((one.object, *one.defenders.first()?)))
                    .collect();
                if options.accepts(&all) {
                    w11a_declaration(all, Vec::new())
                } else {
                    self.bot.choose_in(&decision, self.a.state())
                }
            }
            _ => match self.bot.choose_in(&decision, self.a.state()) {
                Answer::PayMana(PayChoice::Cancel) => Answer::PayMana(PayChoice::Auto),
                other => other,
            },
        };
        self.give(&given)
    }

    /// Plays on with a bot for each seat of the first game, which plays what it is offered.
    pub fn plays(&mut self, seed: u64, seats: usize) {
        let mut bots: Vec<RandomBot> = (0_u64..)
            .take(seats)
            .map(|at| RandomBot::new(seed, at))
            .collect();
        for _ in 0..1200 {
            let Some(decision) = self.a.decision().cloned() else {
                return;
            };
            let bot = &mut bots[decision.player.index()];
            let given = match (bot.choose_in(&decision, self.a.state()), &decision.kind) {
                // What the engine proposes follows the numbers of the lands, so the first game's is given in both; mana
                // that names a card it may be spent on is left to the engine.
                (Answer::PayMana(choice), DecisionKind::PayMana(options)) => {
                    let plain = |paid: &Payment| paid.restricted.is_empty();
                    Answer::PayMana(match choice {
                        PayChoice::Manual(paid) if plain(&paid) => PayChoice::Manual(paid),
                        PayChoice::Cancel => PayChoice::Cancel,
                        _ => match &options.proposal {
                            Some(paid) if plain(paid) => PayChoice::Manual(Payment::clone(paid)),
                            _ => PayChoice::Auto,
                        },
                    })
                }
                (other, _) => other,
            };
            if !self.give(&given) {
                return;
            }
        }
    }

    /// Answers until the stack is empty and seat 0 of the first game holds priority.
    pub fn settle(&mut self) -> bool {
        loop {
            let state = self.a.state();
            let free = state.stack().is_empty() && state.resolving().is_none();
            match self.a.decision() {
                Some(asked) if free && matches!(asked.kind, DecisionKind::Priority(_)) => {
                    return true;
                }
                Some(_) => {}
                None => return false,
            }
            if !self.step() {
                return false;
            }
        }
    }

    /// Passes to `step` of the turn `turn`.
    pub fn until(&mut self, turn: u32, step: Step) -> bool {
        while self.a.state().turn().number() < turn
            || (self.a.state().turn().number() == turn && self.a.state().turn().step() != step)
        {
            if !self.step() {
                return false;
            }
        }
        self.settle()
    }

    /// Takes `action` where the first game allows it, and settles; the second must allow it too.
    pub fn act(&mut self, action: &PriorityAction) -> bool {
        let answer = Answer::Priority(action.clone());
        let theirs = Answer::Priority(self.names.action(action));
        match (self.a.apply(answer), self.b.apply(theirs)) {
            (Ok(one), Ok(two)) => {
                self.compare(&one, &two);
                self.over |= !self.both_stay();
                self.compare_asked();
                self.settle()
            }
            (Err(_), Err(_)) => true,
            _ if self.held.any_mana && self.other_mana() => false,
            (one, two) => {
                let text = format!("refused\t{action:?}\t{:?} <> {:?}", one.err(), two.err());
                self.wrong.get_or_insert(text);
                false
            }
        }
    }

    /// The first seat (and its twin) does `one` in the first game and `two` in the second by hand, and both settle.
    pub fn by_hand(&mut self, one: &ManualAction, two: &ManualAction) -> bool {
        let seat = PlayerId(0);
        let there = self.names.seat(seat);
        match (self.a.manual(seat, one), self.b.manual(there, two)) {
            (Ok(one), Ok(two)) => {
                self.compare(&one, &two);
                self.over |= !self.both_stay();
            }
            (Err(_), Err(_)) => return true,
            (one, two) => {
                let text = format!("refused\t{:?} <> {:?}", one.err(), two.err());
                self.wrong.get_or_insert(text);
                return false;
            }
        }
        self.compare_asked();
        self.settle()
    }

    /// The ability of `of` with number `index`, activated at `at` in both games.
    pub fn at(&mut self, at: ObjectId, of: ObjectId, index: usize) -> bool {
        let ability = AbilityRef {
            object: of,
            ability: index,
            source: AbilitySource::Printed,
        };
        self.quiet = true;
        let answer = Answer::Priority(PriorityAction::Activate(ability));
        let mut done = self.a.apply(answer.clone()).is_ok() && self.b.apply(answer).is_ok();
        for engine in [&mut self.a, &mut self.b] {
            let target = engine.state().object(at).map(GameObject::reference);
            let Some(target) = target else { return false };
            if matches!(
                engine.decision().map(|d| &d.kind),
                Some(DecisionKind::ChooseTargets(_))
            ) {
                let targets = TargetChoice::Targets(vec![Target::Object(target)]);
                done &= engine.apply(Answer::ChooseTargets(targets)).is_ok();
            } else {
                done = false;
            }
        }
        let done = done && self.settle();
        self.quiet = false;
        done
    }

    /// Whether every permanent and every player of the two games are the same now.
    pub fn alike(&mut self) -> bool {
        let table = |engine: &Engine| -> Vec<String> { crate::shot::shot(engine, "").lines() };
        let one: Vec<String> = table(&self.a)
            .iter()
            .map(|line| self.names.text(line))
            .collect();
        let two = table(&self.b);
        let only = |list: &[String], other: &[String]| {
            let line = list.iter().find(|line| !other.contains(line));
            line.map_or("nothing".to_owned(), |line| {
                line.chars().take(400).collect()
            })
        };
        if one != two {
            let (one, two) = (only(&one, &two), only(&two, &one));
            self.wrong.get_or_insert(format!("table\t{one}\t<> {two}"));
        }
        self.wrong.is_none()
    }

    /// The first permanent of the first game `wanted` picks.
    pub fn find(&self, wanted: impl Fn(&GameObject) -> bool) -> Option<ObjectId> {
        let state = self.a.state();
        let mut field = state.zone(Zone::Battlefield).iter().copied();
        field.find(|id| state.object(*id).is_some_and(&wanted))
    }

    /// A busy turn of the first seat and the turns round to its next one, with the card called `name`.
    pub fn busy(&mut self, name: &str) -> bool {
        self.settle() && self.abilities(name) && self.ups_and_downs() && self.hand() && self.round()
    }

    /// Each ability of the card called `name` that is offered, once.
    pub fn abilities(&mut self, name: &str) -> bool {
        let Some(DecisionKind::Priority(options)) = self.a.decision().map(|asked| &asked.kind)
        else {
            return true;
        };
        let state = self.a.state();
        let ours: Vec<PriorityAction> = options
            .abilities
            .iter()
            .filter(|ability| {
                state
                    .object(ability.object)
                    .is_some_and(|object| object.own_card().name == name)
            })
            .map(|ability| PriorityAction::Activate(*ability))
            .collect();
        ours.iter().all(|action| self.act(action))
    }

    /// Life goes up and down, a card is drawn, a creature dies on each side.
    fn ups_and_downs(&mut self) -> bool {
        let seats: Vec<PlayerId> = self.a.state().alive_players().collect();
        let mut done = vec![(PlayerId(0), 2)];
        done.extend(seats.iter().map(|seat| (*seat, -1)));
        for (player, delta) in done {
            let there = self.names.seat(player);
            let life = |player| ManualAction::Life { player, delta };
            if !self.by_hand(&life(player), &life(there)) {
                return false;
            }
        }
        let draw = ManualAction::Draw { count: 1 };
        if !self.by_hand(&draw, &draw) {
            return false;
        }
        for seat in seats.into_iter().rev() {
            let found = self.find(|object| {
                object.controller() == seat
                    && object.card().is_type(CardType::Creature)
                    && object.card().name.starts_with("Plain")
            });
            let Some(object) = found else { continue };
            let to = ManualZone::Graveyard;
            let there = self.names.object(object);
            if !self.by_hand(
                &ManualAction::Move { object, to },
                &ManualAction::Move { object: there, to },
            ) {
                return false;
            }
        }
        true
    }

    /// Plays the hand of the first seat.
    fn hand(&mut self) -> bool {
        let hand: Vec<ObjectId> = self.a.state().zone(Zone::Hand(PlayerId(0))).to_vec();
        hand.into_iter().all(|card| {
            let land = self
                .a
                .state()
                .object(card)
                .is_some_and(|object| object.card().is_type(CardType::Land));
            self.act(&if land {
                PriorityAction::PlayLand(card)
            } else {
                PriorityAction::CastSpell(card)
            })
        })
    }

    /// Combat, the end of the turn and the turns to the first seat's next one.
    fn round(&mut self) -> bool {
        let turn = self.a.state().turn().number();
        let seats = u32::try_from(self.names.seats).unwrap_or(2);
        self.until(turn, Step::End) && self.until(turn + seats, Step::Main1)
    }
}
