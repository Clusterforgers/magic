//! The fold from a finished game's log to its facts: one pass over the events that keeps only what the counting needs.
//!
//! It keeps its own small picture of the table instead of replaying the game through the engine, so a log written by an
//! older version still folds: an event it cannot read is skipped and counted. A permanent's types and power are the
//! printed ones of its face; its controller follows the log.

use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;

use mtg_cards::CardDefinition;
use mtg_cards::ability::Ability;
use mtg_cards::keyword::Keyword;
use mtg_cards::value::{CastWay, CounterKind};
use mtg_core::card::CardType;
use mtg_core::ids::{EffectId, ObjectId, PlayerId};
use mtg_core::teams::TeamMode;
use mtg_engine::choose::{Choices, Target};
use mtg_engine::combat::{AttackTarget, DamageForm, DamageTarget};
use mtg_engine::effects::{ContinuousEffect, Modification, Selector};
use mtg_engine::events::{NothingToDo, ResolutionOutcome, StateRule, ZoneCause};
use mtg_engine::manual::ManualAction;
use mtg_engine::player::LossReason;
use mtg_engine::turn::Step;
use mtg_engine::zones::Zone;
use mtg_engine::{Event, GameResult};
use mtg_protocol::rest::{StatKey, StatsCard};

use crate::facts::{Against, CardFacts, FACTS_VERSION, GameFacts, SeatFacts, StyleFacts};
use crate::notes::{Note, Notes};
use crate::table::{Table, named};

/// Own turns in which a missing land counts.
const LAND_TURNS: u32 = 6;

/// An even split is kept in thousandths of a creature.
const SHARE: u32 = 1000;

/// One object as the fold sees it.
#[derive(Debug, Clone)]
struct Thing {
    owner: usize,
    /// Who controls it when no control effect does.
    base: usize,
    /// The control effects on it, the latest last.
    control: Vec<(EffectId, usize)>,
    card: Arc<CardDefinition>,
    /// What it is a copy of, while it is one.
    copied: Option<Arc<CardDefinition>>,
    face: u8,
    face_down: bool,
    commander: bool,
    zone: Zone,
    tapped: bool,
    /// The turn it came under its controller.
    since: u32,
    /// The seat whose damage, counters or shrinking it bears the last.
    hurt_by: Option<usize>,
}

impl Thing {
    fn controller(&self) -> usize {
        self.control.last().map_or(self.base, |(_, seat)| *seat)
    }

    fn definition(&self) -> &CardDefinition {
        self.copied.as_ref().unwrap_or(&self.card).face(self.face)
    }

    fn is(&self, kind: CardType) -> bool {
        if self.face_down {
            return kind == CardType::Creature;
        }
        self.definition().is_type(kind)
    }

    fn has(&self, keyword: &Keyword) -> bool {
        !self.face_down
            && self
                .definition()
                .rules
                .iter()
                .any(|rule| matches!(&**rule, Ability::Keyword(has) if has == keyword))
    }

    /// Whether its printed side can attack on `turn`: untapped, there since before it or hasty, no defender, power.
    fn could_attack(&self, turn: u32) -> bool {
        self.zone == Zone::Battlefield
            && self.is(CardType::Creature)
            && !self.tapped
            && (self.since < turn || self.has(&Keyword::Haste))
            && !self.has(&Keyword::Defender)
            && (self.face_down || self.definition().power.is_some_and(|power| power > 0))
    }

    /// What it is worth to who watches: its mana value, a commander at least that of a heavy card.
    fn worth(&self) -> u32 {
        let value = self.definition().mana_value();
        if self.commander { value.max(5) } else { value }
    }

    /// Its name, unless it is face down.
    fn shown(&self) -> Option<StatsCard> {
        (!self.face_down).then(|| {
            let whole = self.copied.as_ref().unwrap_or(&self.card);
            named(whole)
        })
    }
}

/// One seat while the game runs.
#[derive(Debug, Clone, Default)]
struct Player {
    values: BTreeMap<StatKey, i32>,
    against: BTreeMap<usize, Against>,
    cards: BTreeMap<String, CardFacts>,
    hit_card: Option<StatsCard>,
    style: StyleFacts,
    life: i32,
    pool: u32,
    turns: u32,
    land_this_turn: bool,
    drew_for_turn: bool,
    /// The opponent whose doing its last loss of life, poison or forced draw was.
    blow: Option<usize>,
    out: Option<Out>,
    hurt_on_turn: Option<u32>,
}

/// How a seat went out.
#[derive(Debug, Clone, Copy)]
struct Out {
    turn: u32,
    by: Option<usize>,
    /// Which group of losses it belongs to: those of one moment share it.
    group: u32,
}

impl Player {
    fn add(&mut self, key: StatKey, count: u32) {
        let sum = self.values.entry(key).or_default();
        *sum = sum.saturating_add(i32::try_from(count).unwrap_or(i32::MAX));
    }

    fn raise(&mut self, key: StatKey, value: u32) -> bool {
        let value = i32::try_from(value).unwrap_or(i32::MAX);
        let most = self.values.entry(key).or_default();
        let higher = value > *most;
        if higher {
            *most = value;
        }
        higher
    }
}

/// The spell or ability that resolves.
#[derive(Debug, Clone, Copy)]
struct Resolving {
    object: ObjectId,
    seat: usize,
    source: ObjectId,
}

/// The state of a fold; feed it a log event by event and [`Fold::finish`] it.
#[derive(Debug, Clone)]
#[allow(clippy::struct_excessive_bools)] // independent marks of the turn and the game
pub struct Fold<'a> {
    table: &'a Table,
    things: BTreeMap<ObjectId, Thing>,
    /// The abilities on the stack: who controls each and what it comes from.
    abilities: BTreeMap<ObjectId, (usize, ObjectId)>,
    players: Vec<Player>,
    turn: u32,
    active: usize,
    step: Step,
    resolving: Option<Resolving>,
    /// Whether the active side's attack of this turn was looked at.
    attack_seen: bool,
    /// Whether a declare attackers step began and nothing was declared yet.
    attack_due: bool,
    first_blood: bool,
    /// The running group of losses, and whether something else happened since the last one.
    group: u32,
    group_open: bool,
    result: Option<GameResult>,
    skipped: u32,
    /// What the moments are found in, when they are asked for.
    notes: Option<Notes>,
}

/// Folds `events` of a game at `table` to its facts.
pub fn fold<'e>(table: &Table, events: impl IntoIterator<Item = &'e Event>) -> GameFacts {
    let mut state = Fold::new(table);
    for event in events {
        state.event(event);
    }
    state.finish()
}

/// Folds a stored log: an event this version cannot read is skipped and counted.
pub fn fold_stored(
    table: &Table,
    events: impl IntoIterator<Item = serde_json::Value>,
) -> GameFacts {
    let mut state = Fold::new(table);
    for event in events {
        match serde_json::from_value::<Event>(event) {
            Ok(event) => state.event(&event),
            Err(_) => state.skip(),
        }
    }
    state.finish()
}

impl<'a> Fold<'a> {
    /// The start of a game at `table`.
    pub fn new(table: &'a Table) -> Fold<'a> {
        let things = table
            .cards
            .iter()
            .map(|(id, card)| {
                let thing = Thing::new(card.owner, Arc::clone(&card.definition), card.zone);
                let commander = card.commander;
                (*id, Thing { commander, ..thing })
            })
            .collect();
        let players = table
            .lives
            .iter()
            .map(|life| Player {
                life: *life,
                values: BTreeMap::from([(StatKey::LowestLife, *life)]),
                ..Player::default()
            })
            .collect();
        Fold {
            table,
            things,
            abilities: BTreeMap::new(),
            players,
            turn: 0,
            active: 0,
            step: Step::Untap,
            resolving: None,
            attack_seen: false,
            attack_due: false,
            first_blood: false,
            group: 0,
            group_open: false,
            result: None,
            skipped: 0,
            notes: None,
        }
    }

    /// A fold that also keeps what the moments of the game are found in.
    pub(crate) fn with_notes(table: &'a Table) -> Fold<'a> {
        Fold {
            notes: Some(Notes::default()),
            ..Fold::new(table)
        }
    }

    /// The facts once the log is over, with the notes taken on the way.
    pub(crate) fn finish_with_notes(mut self) -> (GameFacts, Notes) {
        let notes = self.notes.take().unwrap_or_default();
        (self.finish(), notes)
    }

    /// Notes something that may be part of a moment.
    fn note(&mut self, note: Note) {
        if let Some(notes) = &mut self.notes {
            notes.push(self.resolving.map(|now| now.object), note);
        }
    }

    /// The name of the card a spell or ability comes from, unless it is face down.
    fn name_of(&self, object: ObjectId) -> Option<String> {
        let source = self
            .abilities
            .get(&object)
            .map_or(object, |ability| ability.1);
        let thing = self.things.get(&source)?;
        thing.shown().map(|card| card.name)
    }

    /// The name of the card whose spell or ability resolves.
    fn doing(&self) -> Option<String> {
        self.resolving.and_then(|now| self.name_of(now.source))
    }

    /// Counts an event that could not be read.
    pub fn skip(&mut self) {
        self.skipped = self.skipped.saturating_add(1);
    }

    /// Takes the next event of the log.
    // One arm per event the facts read.
    #[allow(clippy::too_many_lines)]
    pub fn event(&mut self, event: &Event) {
        if let Some(notes) = &mut self.notes {
            notes.next(event);
        }
        if !matches!(
            event,
            Event::PlayerLost { .. } | Event::ObjectLeftGame { .. }
        ) {
            self.group_open = false;
        }
        match event {
            Event::MulliganTaken { player, .. } => self.add(*player, StatKey::Mulligans, 1),
            Event::TurnBegan { number, active, .. } => self.turn_began(*number, active.index()),
            Event::StepBegan { step } => {
                self.settle_attack();
                self.step = *step;
                self.attack_due = *step == Step::DeclareAttackers && !self.attack_seen;
            }
            Event::NothingToDo {
                kind: NothingToDo::Attack,
                ..
            } => self.attack_due = false,
            Event::LandPlayed {
                player,
                object,
                face,
                ..
            } => {
                self.add(*player, StatKey::LandsPlayed, 1);
                if let Some(seat) = self.players.get_mut(player.index()) {
                    seat.land_this_turn = true;
                }
                let from = self
                    .things
                    .get(object)
                    .map_or(Zone::Stack, |land| land.zone);
                self.moved(*object, from, Zone::Battlefield, ZoneCause::LandPlayed);
                if let Some(thing) = self.things.get_mut(object) {
                    thing.base = player.index();
                    thing.face = face.unwrap_or(0);
                }
            }
            Event::SpellCast {
                player,
                object,
                choices,
            } => self.spell_cast(player.index(), *object, choices),
            Event::SpellResolved { object } => {
                let stays = self.things.get(object).is_some_and(|spell| {
                    !spell.is(CardType::Instant) && !spell.is(CardType::Sorcery)
                });
                let owner = self
                    .things
                    .get(object)
                    .map_or(self.active, |spell| spell.owner);
                let to = if stays {
                    Zone::Battlefield
                } else {
                    Zone::Graveyard(PlayerId::from_index(owner))
                };
                self.moved(*object, Zone::Stack, to, ZoneCause::Moved);
            }
            Event::OpeningCardsPlayed { player, cards } => {
                for card in cards {
                    let hand = Zone::Hand(*player);
                    self.moved(*card, hand, Zone::Battlefield, ZoneCause::Moved);
                }
            }
            Event::AbilityPutOnStack(put) => {
                let ability = (put.controller.index(), put.source.id);
                self.abilities.insert(put.object, ability);
                self.on_the_stack(put.object);
            }
            Event::AbilityCopied(copy) => {
                let source = self
                    .abilities
                    .get(&copy.of.id)
                    .map_or(copy.of.id, |ability| ability.1);
                self.abilities
                    .insert(copy.object, (copy.controller.index(), source));
            }
            Event::SpellCopied(copy) => {
                let seat = copy.controller.index();
                let thing = Thing::new(seat, Arc::clone(&copy.definition), Zone::Stack);
                self.things.insert(copy.object, thing);
            }
            Event::CardCopied(copy) => {
                let seat = self.resolving.map_or(self.active, |now| now.seat);
                let thing = Thing::new(seat, Arc::clone(&copy.definition), Zone::Exile);
                self.things.insert(copy.object, thing);
            }
            Event::SpellControlGained { object, player } => {
                if let Some(thing) = self.things.get_mut(object) {
                    thing.base = player.index();
                }
            }
            Event::ResolutionBegan { object } => {
                let (seat, source) = self.on_stack(*object);
                self.resolving = Some(Resolving {
                    object: *object,
                    seat,
                    source,
                });
                if self.notes.is_some() {
                    let card = self.doing();
                    self.note(Note::Resolves { seat, card });
                }
            }
            Event::ResolutionEnded { object, outcome } => self.resolution_ended(*object, *outcome),
            Event::DamageDealt {
                source,
                target,
                amount,
                form,
                toxic,
                ..
            } => match target {
                DamageTarget::Player(player) => {
                    self.damage_player(*source, player.index(), *amount, *form, *toxic);
                }
                DamageTarget::Object(object) => self.damage_object(*source, *object, *amount),
            },
            Event::LifeLost { player, amount } => {
                self.change_life(player.index(), -signed(*amount));
                self.blow(player.index());
                self.drained(player.index(), *amount);
            }
            Event::LifePaid {
                player,
                amount,
                beyond,
            } => {
                self.change_life(player.index(), -signed(amount.saturating_add(*beyond)));
                if let Some(seat) = self.players.get_mut(player.index()) {
                    seat.blow = None;
                }
            }
            Event::LifeGained { player, amount } => {
                self.add(*player, StatKey::LifeGained, *amount);
                self.change_life(player.index(), signed(*amount));
            }
            Event::SpiritRevived { player, life } => {
                if let Some(seat) = self.players.get_mut(player.index()) {
                    seat.life = *life;
                }
                self.note_life(player.index());
            }
            Event::DrewFromEmptyLibrary { player } => self.blow(player.index()),
            Event::CountersChanged(change) => match change.on {
                Target::Player(player)
                    if change.counter == CounterKind::Poison
                        && change.delta > 0
                        && self.resolving.is_some() =>
                {
                    self.blow(player.index());
                }
                Target::Object(object) if change.delta > 0 => {
                    let shrinks = change.counter.power_toughness().1 < 0;
                    if let (true, Some(now), Some(thing)) =
                        (shrinks, self.resolving, self.things.get_mut(&object.id))
                    {
                        thing.hurt_by = Some(now.seat);
                    }
                }
                _ => {}
            },
            Event::ManaAdded { player, .. } => {
                if let Some(seat) = self.players.get_mut(player.index()) {
                    seat.pool = seat.pool.saturating_add(1);
                }
            }
            Event::ManaSpent { player, mana, .. } => {
                let spent = count(mana.len());
                self.add(*player, StatKey::ManaSpent, spent);
                if let Some(seat) = self.players.get_mut(player.index()) {
                    seat.pool = seat.pool.saturating_sub(spent);
                }
            }
            Event::ManaPoolEmptied {
                player,
                kept,
                becomes,
                ..
            } => {
                if let Some(seat) = self.players.get_mut(player.index())
                    && becomes.is_none()
                {
                    let lost = seat.pool.saturating_sub(count(kept.len()));
                    seat.pool -= lost;
                    seat.add(StatKey::ManaLost, lost);
                }
            }
            Event::CardDrawn { player, .. } => self.card_drawn(player.index()),
            Event::AttackersDeclared { player, attackers } => {
                self.attackers(player.index(), attackers);
            }
            Event::BlockersDeclared { player, blocks } => self.blockers(player.index(), blocks),
            Event::PermanentTapped { object } => self.tap(*object, true),
            Event::PermanentUntapped { object } => self.tap(*object, false),
            Event::ZoneChanged {
                object,
                from,
                to,
                cause,
            } => self.moved(*object, *from, *to, *cause),
            Event::PermanentPhasedOut { object, .. } => self.phase(*object, Zone::PhasedOut),
            Event::PermanentPhasedIn { object } => self.phase(*object, Zone::Battlefield),
            Event::Entered {
                object,
                tapped,
                controller,
                ..
            } => {
                if let Some(thing) = self.things.get_mut(object) {
                    thing.base = controller.index();
                    thing.tapped = *tapped;
                }
                self.note_entry(*object);
                self.count_creatures(controller.index());
            }
            Event::TokenCreated(token) => {
                let seat = token.controller.index();
                let mut thing = Thing::new(seat, Arc::clone(&token.definition), Zone::Battlefield);
                thing.since = self.turn;
                thing.tapped = token.tapped;
                thing.face = u8::from(token.back_up);
                self.things.insert(token.object, thing);
                self.note_entry(token.object);
                self.add(token.controller, StatKey::Tokens, 1);
                self.count_creatures(seat);
            }
            Event::CreatureDied { object, cause } => {
                let owner = self
                    .things
                    .get(object)
                    .map_or(self.active, |thing| thing.owner);
                let to = Zone::Graveyard(PlayerId::from_index(owner));
                let cause = ZoneCause::StateBased(StateRule::Died(*cause));
                self.moved(*object, Zone::Battlefield, to, cause);
            }
            Event::EffectCreated { effect } => self.effect_created(effect),
            Event::EffectExpired { id } => self.effect_expired(*id),
            Event::Transformed { object, face } => {
                if let Some(thing) = self.things.get_mut(object) {
                    thing.face = face.unwrap_or(u8::from(thing.face == 0));
                }
            }
            Event::Flipped { object } => {
                if let Some(thing) = self.things.get_mut(object) {
                    thing.face = 1;
                }
            }
            Event::TurnedFaceUp { object, .. } => self.turn_over(*object, false),
            Event::TurnedFaceDown { object, .. } => self.turn_over(*object, true),
            Event::BecameCopy(copy) => {
                if let Some(thing) = self.things.get_mut(&copy.object) {
                    thing.copied = Some(Arc::clone(&copy.definition));
                }
            }
            Event::CopyEnded { object, .. } => {
                if let Some(thing) = self.things.get_mut(object) {
                    thing.copied = None;
                }
            }
            Event::ManualAction { player, action } => self.by_hand(player.index(), action),
            Event::GameRestarted { .. } => self.restart(),
            Event::ObjectLeftGame { object } => {
                self.things.remove(object);
            }
            Event::PlayerLost { player, reason } => self.lost(player.index(), reason),
            Event::GameEnded { result } => {
                self.result = Some(*result);
                self.note(Note::Ended { result: *result });
            }
            _ => {}
        }
    }

    /// The facts once the log is over.
    pub fn finish(mut self) -> GameFacts {
        self.settle_attack();
        let places: Vec<(u32, bool)> = (0..self.players.len())
            .map(|seat| self.place(seat))
            .collect();
        for out in self.players.clone().iter().filter_map(|player| player.out) {
            if let Some(player) = out.by.and_then(|by| self.players.get_mut(by)) {
                player.add(StatKey::KnockOuts, 1);
            }
        }
        let table = self.table;
        let seats = self
            .players
            .into_iter()
            .zip(places)
            .enumerate()
            .map(|(seat, (player, (place, won)))| {
                let mut values = player.values;
                values.insert(StatKey::Turns, signed(player.turns));
                values.retain(|key, value| *value != 0 || *key == StatKey::LowestLife);
                SeatFacts {
                    place,
                    won,
                    out_on_turn: player.out.map(|out| out.turn),
                    out_by: player.out.and_then(|out| out.by),
                    hurt_on_turn: player.hurt_on_turn,
                    values,
                    against: player
                        .against
                        .into_values()
                        .filter(|one| one.damage + one.attacks_all + one.removal > 0)
                        .collect(),
                    cards: player.cards.into_values().collect(),
                    hit_card: player.hit_card,
                    commanders: table.commanders.get(seat).cloned().unwrap_or_default(),
                    colors: table.colors.get(seat).cloned().unwrap_or_default(),
                    style: player.style,
                }
            })
            .collect();
        GameFacts {
            version: FACTS_VERSION,
            ended: self.result.is_some(),
            turns: self.turn,
            skipped: self.skipped,
            teams: table.teams.as_ref().map(|teams| teams.seats.clone()),
            seats,
        }
    }

    fn add(&mut self, player: PlayerId, key: StatKey, count: u32) {
        self.add_to(player.index(), key, count);
    }

    fn add_to(&mut self, seat: usize, key: StatKey, count: u32) {
        if let Some(player) = self.players.get_mut(seat) {
            player.add(key, count);
        }
    }

    fn against(&mut self, seat: usize, other: usize) -> Option<&mut Against> {
        let player = self.players.get_mut(seat)?;
        Some(player.against.entry(other).or_insert_with(|| Against {
            seat: other,
            ..Against::default()
        }))
    }

    /// Whether it is the turn of `seat`: its own, or its team's where a team shares the turn.
    fn on_turn(&self, seat: usize) -> bool {
        seat == self.active
            || (self.shares_turns() && self.table.team_of(seat) == self.table.team_of(self.active))
    }

    fn shares_turns(&self) -> bool {
        self.table.teams.as_ref().is_some_and(|teams| {
            matches!(teams.mode, TeamMode::TwoHeadedGiant | TeamMode::SharedTurns)
        })
    }

    fn is_in(&self, seat: usize) -> bool {
        self.players
            .get(seat)
            .is_some_and(|player| player.out.is_none())
    }

    fn opponents_in(&self, seat: usize) -> Vec<usize> {
        (0..self.players.len())
            .filter(|other| self.is_in(*other) && self.table.opposed(seat, *other))
            .collect()
    }

    /// Who controls the object on the stack and what it comes from; a spell comes from itself.
    fn on_stack(&self, object: ObjectId) -> (usize, ObjectId) {
        self.abilities.get(&object).copied().unwrap_or_else(|| {
            let seat = self
                .things
                .get(&object)
                .map_or(self.active, |thing| thing.base);
            (seat, object)
        })
    }

    /// Who deals the damage of `source`: the controller of the ability that resolves from it, else its own.
    fn dealer(&self, source: ObjectId) -> Option<usize> {
        match self.resolving {
            Some(now) if now.source == source || now.object == source => Some(now.seat),
            _ => self.things.get(&source).map(Thing::controller),
        }
    }

    fn turn_began(&mut self, number: u32, active: usize) {
        self.settle_attack();
        self.missed_lands();
        self.turn = number.max(self.turn);
        self.active = active;
        self.attack_seen = false;
        self.resolving = None;
        self.note(Note::Turn { seat: active });
        for seat in 0..self.players.len() {
            if !self.on_turn(seat) || !self.is_in(seat) {
                continue;
            }
            let lands = self.things.values().filter(|thing| {
                thing.zone == Zone::Battlefield
                    && thing.controller() == seat
                    && thing.is(CardType::Land)
            });
            let idle = count(lands.filter(|land| !land.tapped).count());
            if let Some(player) = self.players.get_mut(seat) {
                if player.turns > 0 {
                    player.add(StatKey::LandsIdle, idle);
                }
                player.turns += 1;
                player.land_this_turn = false;
                player.drew_for_turn = false;
            }
        }
    }

    /// Counts the turn that ends as one without a land for those whose turn it was.
    fn missed_lands(&mut self) {
        if self.turn == 0 {
            return;
        }
        for seat in 0..self.players.len() {
            if self.on_turn(seat)
                && self.is_in(seat)
                && let Some(player) = self.players.get_mut(seat)
                && !player.land_this_turn
                && (1..=LAND_TURNS).contains(&player.turns)
            {
                player.add(StatKey::LandsMissed, 1);
            }
        }
    }

    fn spell_cast(&mut self, seat: usize, object: ObjectId, choices: &Choices) {
        let hidden = matches!(
            choices.way,
            Some(CastWay::FaceDown | CastWay::R6008FaceDown)
        );
        let Some(thing) = self.things.get_mut(&object) else {
            self.add_to(seat, StatKey::SpellsCast, 1);
            return;
        };
        thing.base = seat;
        thing.control.clear();
        thing.face = choices.face.unwrap_or(0);
        thing.face_down = hidden;
        thing.zone = Zone::Stack;
        let kinds: Vec<StatKey> = [
            (CardType::Creature, StatKey::CreatureSpells),
            (CardType::Instant, StatKey::InstantSpells),
            (CardType::Sorcery, StatKey::SorcerySpells),
            (CardType::Artifact, StatKey::ArtifactSpells),
            (CardType::Enchantment, StatKey::EnchantmentSpells),
            (CardType::Planeswalker, StatKey::PlaneswalkerSpells),
        ]
        .into_iter()
        .filter(|(kind, _)| thing.is(*kind))
        .map(|(_, key)| key)
        .collect();
        let (commander, card) = (thing.commander, thing.shown());
        self.on_the_stack(object);
        self.note(Note::Cast { seat });
        let Some(player) = self.players.get_mut(seat) else {
            return;
        };
        player.add(StatKey::SpellsCast, 1);
        for key in kinds {
            player.add(key, 1);
        }
        if commander {
            player.add(StatKey::CommanderCasts, 1);
        }
        if let Some(card) = card {
            player.card(card).casts += 1;
        }
    }

    fn resolution_ended(&mut self, object: ObjectId, outcome: ResolutionOutcome) {
        if self.resolving.is_some_and(|now| now.object == object) {
            self.resolving = None;
        } else if outcome == ResolutionOutcome::Countered
            && !self.abilities.contains_key(&object)
            && let Some(now) = self.resolving
            && let Some(caster) = self.things.get(&object).map(|spell| spell.base)
            && self.table.opposed(now.seat, caster)
        {
            self.add_to(now.seat, StatKey::Counterspells, 1);
            let spell = self.things.get(&object);
            let note = Note::Countered {
                by: now.seat,
                caster,
                card: self.doing(),
                spell: spell.and_then(Thing::shown).map(|card| card.name),
                worth: spell.map_or(0, Thing::worth),
            };
            self.note(note);
            if let Some(against) = self.against(now.seat, caster) {
                against.removal += 1;
            }
        }
        self.abilities.remove(&object);
    }

    fn damage_player(
        &mut self,
        source: ObjectId,
        seat: usize,
        amount: u32,
        form: DamageForm,
        toxic: u32,
    ) {
        let lost = match form {
            DamageForm::Normal | DamageForm::Wither => amount,
            DamageForm::LossTimes(times) => amount.saturating_mul(times),
            DamageForm::Infect | DamageForm::NoLifeLoss | DamageForm::CountersApart => 0,
        };
        self.change_life(seat, -signed(lost));
        let Some(dealer) = self.dealer(source) else {
            return;
        };
        if (amount == 0 && toxic == 0) || !self.table.opposed(dealer, seat) {
            if dealer == seat && lost > 0 {
                self.set_blow(seat, None);
            }
            return;
        }
        self.set_blow(seat, Some(dealer));
        if amount == 0 {
            return;
        }
        if self.notes.is_some() {
            let card = self.name_of(source);
            self.note(Note::Hit {
                by: dealer,
                seat,
                amount,
                card,
                combat: self.resolving.is_none(),
            });
        }
        let combat = self.resolving.is_none()
            && matches!(self.step, Step::FirstStrikeDamage | Step::CombatDamage);
        let thing = self.things.get(&source);
        let card = thing.and_then(Thing::shown);
        let commander = thing.is_some_and(|thing| thing.commander);
        self.add_to(seat, StatKey::DamageTaken, amount);
        let turn = self.turn;
        if let Some(player) = self.players.get_mut(seat) {
            player.hurt_on_turn.get_or_insert(turn);
        }
        if let Some(against) = self.against(dealer, seat) {
            against.damage += amount;
        }
        let first = !std::mem::replace(&mut self.first_blood, true);
        let Some(player) = self.players.get_mut(dealer) else {
            return;
        };
        player.add(StatKey::DamageToPlayers, amount);
        player.style.damage_turns += amount.saturating_mul(player.turns.max(1));
        if first {
            player.add(StatKey::FirstBlood, 1);
        }
        if combat {
            player.add(StatKey::CombatDamage, amount);
            player.style.hits += 1;
            if commander {
                player.add(StatKey::CommanderDamage, amount);
            }
        }
        if player.raise(StatKey::BiggestHit, amount) {
            player.hit_card.clone_from(&card);
        }
        if let Some(card) = card {
            player.card(card).damage += amount;
        }
    }

    fn damage_object(&mut self, source: ObjectId, target: ObjectId, amount: u32) {
        let Some(dealer) = self.dealer(source) else {
            return;
        };
        let Some(thing) = self.things.get_mut(&target) else {
            return;
        };
        if amount == 0 {
            return;
        }
        thing.hurt_by = Some(dealer);
        let (creature, holder) = (thing.is(CardType::Creature), thing.controller());
        if creature && self.table.opposed(dealer, holder) {
            self.add_to(dealer, StatKey::DamageToCreatures, amount);
        }
    }

    /// Changes a life total and, where a team shares one, the teammates' with it.
    fn change_life(&mut self, seat: usize, change: i32) {
        let Some(life) = self.players.get(seat).map(|player| player.life) else {
            return;
        };
        let life = life.saturating_add(change);
        let shared = self
            .table
            .teams
            .as_ref()
            .is_some_and(|teams| teams.mode == TeamMode::TwoHeadedGiant);
        for (other, player) in self.players.iter_mut().enumerate() {
            if other == seat || (shared && self.table.team_of(other) == self.table.team_of(seat)) {
                player.life = life;
                if player.out.is_none() {
                    let lowest = player.values.entry(StatKey::LowestLife).or_insert(life);
                    *lowest = life.min(*lowest);
                }
            }
        }
        self.note_life(seat);
    }

    fn note_life(&mut self, seat: usize) {
        if let Some(life) = self.players.get(seat).map(|player| player.life) {
            self.note(Note::Life { seat, life });
        }
    }

    /// Life an opponent's spell or ability took without damage is a hit as well to who watches.
    fn drained(&mut self, seat: usize, amount: u32) {
        let by = self.players.get(seat).and_then(|player| player.blow);
        if let (true, Some(by)) = (self.notes.is_some() && amount > 0, by) {
            let card = self.doing();
            self.note(Note::Hit {
                by,
                seat,
                amount,
                card,
                combat: false,
            });
        }
    }

    fn on_the_stack(&mut self, object: ObjectId) {
        if let Some(notes) = &mut self.notes {
            notes.on_the_stack(object);
        }
    }

    /// Notes a creature or a commander that is on the battlefield now, for who controls it.
    fn note_entry(&mut self, object: ObjectId) {
        if self.notes.is_none() {
            return;
        }
        let Some(thing) = self.things.get(&object) else {
            return;
        };
        let note = Note::Entered {
            object,
            seat: thing.controller(),
            creature: thing.is(CardType::Creature),
            land: thing.is(CardType::Land),
            commander: thing.commander && !thing.face_down,
            card: thing.shown().map(|card| card.name),
            by: self.doing(),
        };
        self.note(note);
    }

    /// Notes who is behind what just happened to `seat`: the opponent whose spell or ability resolves, else nobody.
    fn blow(&mut self, seat: usize) {
        let by = self
            .resolving
            .map(|now| now.seat)
            .filter(|by| self.table.opposed(*by, seat));
        self.set_blow(seat, by);
    }

    fn set_blow(&mut self, seat: usize, by: Option<usize>) {
        if let Some(player) = self.players.get_mut(seat) {
            player.blow = by;
        }
    }

    fn card_drawn(&mut self, seat: usize) {
        let own = self.step == Step::Draw && self.resolving.is_none() && self.on_turn(seat);
        let Some(player) = self.players.get_mut(seat) else {
            return;
        };
        if own && !player.drew_for_turn {
            player.drew_for_turn = true;
        } else {
            player.add(StatKey::ExtraCards, 1);
            if self.notes.is_some() && self.turn > 0 {
                let card = self.doing();
                self.note(Note::Drew { seat, card });
            }
        }
    }

    fn attackers(&mut self, declared_by: usize, attackers: &[(ObjectId, AttackTarget)]) {
        self.attack_due = false;
        if let Some(notes) = &mut self.notes {
            notes.attacked();
        }
        let shared = self.shares_turns();
        let mut by_seat: BTreeMap<usize, Vec<usize>> = BTreeMap::new();
        for (attacker, target) in attackers {
            let seat = match self.things.get_mut(attacker) {
                Some(thing) if shared => thing.controller(),
                Some(thing) => {
                    // The log says who controls it, whatever effect of a card on the table gave it away.
                    thing.settle(declared_by);
                    declared_by
                }
                None => declared_by,
            };
            let defender = match target {
                AttackTarget::Player(player) => Some(player.index()),
                AttackTarget::Planeswalker(object) => {
                    self.things.get(object).map(Thing::controller)
                }
            };
            let targets = by_seat.entry(seat).or_default();
            targets.extend(defender.filter(|other| self.table.opposed(seat, *other)));
        }
        for (seat, targets) in by_seat {
            let sent = count(targets.len());
            self.add_to(seat, StatKey::Attacks, sent);
            self.add_to(seat, StatKey::AttackTurns, u32::from(!self.attack_seen));
            let opponents = self.opponents_in(seat);
            let even = (sent * SHARE)
                .checked_div(count(opponents.len()))
                .unwrap_or(0);
            for other in opponents {
                let hit = count(targets.iter().filter(|target| **target == other).count());
                if let Some(against) = self.against(seat, other) {
                    against.attacks += hit;
                    against.attacks_all += sent;
                    against.attacks_even += even;
                }
            }
        }
        let gone: BTreeSet<ObjectId> = attackers.iter().map(|(attacker, _)| *attacker).collect();
        self.stayed_home(&gone);
    }

    /// Counts the creatures of the side on turn that could have attacked and did not, once a turn.
    fn stayed_home(&mut self, gone: &BTreeSet<ObjectId>) {
        if std::mem::replace(&mut self.attack_seen, true) {
            return;
        }
        for seat in 0..self.players.len() {
            if self.on_turn(seat) && self.is_in(seat) {
                let left = self.things.iter().filter(|(id, thing)| {
                    !gone.contains(id)
                        && thing.controller() == seat
                        && thing.could_attack(self.turn)
                });
                let left = count(left.count());
                self.add_to(seat, StatKey::AttacksLeft, left);
            }
        }
    }

    /// A declare attackers step that went by without a declaration: everybody stayed home.
    fn settle_attack(&mut self) {
        if std::mem::take(&mut self.attack_due) {
            self.stayed_home(&BTreeSet::new());
        }
    }

    fn blockers(&mut self, declared_by: usize, blocks: &[(ObjectId, ObjectId)]) {
        let shared = self.shares_turns();
        let blockers: BTreeSet<ObjectId> = blocks.iter().map(|(blocker, _)| *blocker).collect();
        for blocker in blockers {
            let seat = match self.things.get_mut(&blocker) {
                Some(thing) if shared => thing.controller(),
                Some(thing) => {
                    thing.settle(declared_by);
                    declared_by
                }
                None => declared_by,
            };
            self.add_to(seat, StatKey::Blocks, 1);
        }
    }

    fn tap(&mut self, object: ObjectId, tapped: bool) {
        if let Some(thing) = self.things.get_mut(&object) {
            thing.tapped = tapped;
        }
    }

    fn turn_over(&mut self, object: ObjectId, down: bool) {
        if let Some(thing) = self.things.get_mut(&object) {
            thing.face_down = down;
        }
    }

    fn phase(&mut self, object: ObjectId, zone: Zone) {
        if let Some(thing) = self.things.get_mut(&object) {
            thing.zone = zone;
        }
    }

    fn moved(&mut self, object: ObjectId, from: Zone, to: Zone, cause: ZoneCause) {
        if from == Zone::Battlefield && to != Zone::Battlefield {
            self.left(object, to, cause);
        }
        let turn = self.turn;
        let Some(thing) = self.things.get_mut(&object) else {
            return;
        };
        thing.zone = to;
        thing.tapped = false;
        thing.hurt_by = None;
        thing.control.clear();
        thing.copied = None;
        if to == Zone::Battlefield {
            thing.since = turn;
            if let Some(by) = cause.enters_under() {
                thing.base = by.index();
                thing.face_down = true;
            } else if from != Zone::Stack && cause != ZoneCause::LandPlayed {
                // An effect that says otherwise is followed by `Entered`.
                thing.base = thing.owner;
                thing.face = 0;
                thing.face_down = false;
            }
            let seat = thing.controller();
            self.note_entry(object);
            self.count_creatures(seat);
        } else {
            thing.base = if to == Zone::Stack {
                thing.base
            } else {
                thing.owner
            };
            if to != Zone::Stack {
                thing.face = 0;
                thing.face_down = false;
            }
        }
    }

    /// A permanent leaves the battlefield: whose doing it was, and whether a creature died.
    fn left(&mut self, object: ObjectId, to: Zone, cause: ZoneCause) {
        let Some(thing) = self.things.get(&object) else {
            return;
        };
        let holder = thing.controller();
        let by_rule = matches!(cause, ZoneCause::StateBased(_));
        let land = thing.is(CardType::Land);
        // The rule of dying creatures says it is one, whatever its printed types say.
        let by_damage = matches!(cause, ZoneCause::StateBased(StateRule::Died(_)));
        let died = matches!(to, Zone::Graveyard(_)) && (thing.is(CardType::Creature) || by_damage);
        let killer = if by_rule {
            thing.hurt_by.filter(|_| by_damage)
        } else {
            self.resolving.map(|now| now.seat)
        };
        if self.notes.is_some() {
            let note = Note::Left {
                object,
                holder,
                land,
                by_rule,
            };
            self.note(note);
        }
        let killer = killer.filter(|by| self.table.opposed(*by, holder));
        if died {
            self.add_to(holder, StatKey::CreaturesLost, 1);
        }
        let Some(killer) = killer else {
            return;
        };
        if died {
            self.add_to(killer, StatKey::CreaturesKilled, 1);
        }
        if !by_rule {
            self.add_to(killer, StatKey::Removal, 1);
            if let Some(against) = self.against(killer, holder) {
                against.removal += 1;
            }
        }
    }

    fn effect_created(&mut self, effect: &ContinuousEffect) {
        let Selector::Objects(objects) = &effect.selector else {
            return;
        };
        match &effect.modification {
            Modification::SetController(player) => {
                for object in objects {
                    self.note_theft(object.id, player.index());
                    if let Some(thing) = self.things.get_mut(&object.id) {
                        thing.control.push((effect.id, player.index()));
                        thing.since = self.turn;
                    }
                }
                self.count_creatures(player.index());
            }
            Modification::ModifyPowerToughness { toughness, .. } if *toughness < 0 => {
                for object in objects {
                    if let Some(thing) = self.things.get_mut(&object.id) {
                        thing.hurt_by = Some(effect.controller.index());
                    }
                }
            }
            _ => {}
        }
    }

    /// Notes a permanent `thief` takes from an opponent.
    fn note_theft(&mut self, object: ObjectId, thief: usize) {
        if self.notes.is_none() {
            return;
        }
        let Some(thing) = self.things.get(&object) else {
            return;
        };
        let from = thing.controller();
        if thing.zone != Zone::Battlefield || !self.table.opposed(thief, from) {
            return;
        }
        let note = Note::Taken {
            by: thief,
            from,
            card: self.doing(),
            taken: thing.shown().map(|card| card.name),
            worth: thing.worth(),
        };
        self.note(note);
    }

    fn effect_expired(&mut self, id: EffectId) {
        let turn = self.turn;
        for thing in self.things.values_mut() {
            let before = thing.control.len();
            thing.control.retain(|(effect, _)| *effect != id);
            if thing.control.len() != before {
                thing.since = turn;
            }
        }
    }

    fn count_creatures(&mut self, seat: usize) {
        let creatures = self.things.values().filter(|thing| {
            thing.zone == Zone::Battlefield
                && thing.controller() == seat
                && thing.is(CardType::Creature)
        });
        let creatures = count(creatures.count());
        if let Some(player) = self.players.get_mut(seat) {
            player.raise(StatKey::MostCreatures, creatures);
        }
    }

    /// A life total a player lowered by hand is that player's doing, as a card played by hand says.
    fn by_hand(&mut self, player: usize, action: &ManualAction) {
        if let ManualAction::Life { player: who, delta } = action
            && *delta < 0
        {
            let by = self.table.opposed(player, who.index()).then_some(player);
            self.set_blow(who.index(), by);
        }
    }

    fn restart(&mut self) {
        let table = self.table;
        self.abilities.clear();
        self.things.retain(|id, _| table.cards.contains_key(id));
        for (id, thing) in &mut self.things {
            if let Some(card) = table.cards.get(id) {
                let fresh = Thing::new(card.owner, Arc::clone(&card.definition), card.zone);
                *thing = Thing {
                    commander: card.commander,
                    ..fresh
                };
            }
        }
        for (player, life) in self.players.iter_mut().zip(&table.lives) {
            player.life = *life;
            player.pool = 0;
        }
    }

    fn lost(&mut self, seat: usize, reason: &LossReason) {
        if !std::mem::replace(&mut self.group_open, true) {
            self.group += 1;
        }
        let (turn, group, resolving) = (self.turn, self.group, self.resolving);
        let by_effect = resolving
            .map(|now| now.seat)
            .filter(|by| self.table.opposed(*by, seat));
        let Some(player) = self.players.get_mut(seat) else {
            return;
        };
        let by = match reason {
            LossReason::ZeroLife
            | LossReason::Poison
            | LossReason::CommanderDamage
            | LossReason::EmptyLibrary => player.blow,
            LossReason::Format(_) => by_effect,
            LossReason::Conceded | LossReason::OpponentReachedLife | LossReason::LeaderFell => None,
        };
        player.out = Some(Out { turn, by, group });
        let conceded = matches!(reason, LossReason::Conceded);
        self.note(Note::Out { seat, by, conceded });
    }

    /// The place of `seat` and whether it won.
    fn place(&self, seat: usize) -> (u32, bool) {
        let team = self.table.team_of(seat);
        let won = match self.result {
            Some(GameResult::Winner(player)) => self.table.team_of(player.index()) == team,
            Some(GameResult::Team(winners)) => self.table.in_teams() && winners == team,
            Some(GameResult::Draw) | None => false,
        };
        if won {
            return (1, true);
        }
        // A team is out with its last member; those of a team still in when the game ends went out last of all.
        let end = self.group + 1;
        let out_at = |team: u32| {
            (0..self.players.len())
                .filter(|other| self.table.team_of(*other) == team)
                .filter_map(|other| self.players.get(other))
                .map(|player| player.out.map_or(end, |out| out.group))
                .max()
                .unwrap_or(end)
        };
        let teams: BTreeSet<u32> = (0..self.players.len())
            .map(|seat| self.table.team_of(seat))
            .collect();
        let own = out_at(team);
        let later = teams.iter().filter(|other| out_at(**other) > own).count();
        // Somebody won, whether or not the log shows this side going out after them.
        let decided = !matches!(self.result, Some(GameResult::Draw) | None);
        let floor = if decided { 2 } else { 1 };
        (count(later + 1).max(floor), false)
    }
}

impl Player {
    fn card(&mut self, card: StatsCard) -> &mut CardFacts {
        let name = card.name.clone();
        self.cards.entry(name).or_insert(CardFacts {
            card,
            casts: 0,
            damage: 0,
        })
    }
}

impl Thing {
    fn new(owner: usize, card: Arc<CardDefinition>, zone: Zone) -> Thing {
        Thing {
            owner,
            base: owner,
            control: Vec::new(),
            card,
            copied: None,
            face: 0,
            face_down: false,
            commander: false,
            zone,
            tapped: false,
            since: 0,
            hurt_by: None,
        }
    }

    /// Takes the controller the log names where the fold thought otherwise.
    fn settle(&mut self, seat: usize) {
        if self.controller() != seat {
            self.control.clear();
            self.base = seat;
        }
    }
}

/// An amount as a signed number.
fn signed(amount: u32) -> i32 {
    i32::try_from(amount).unwrap_or(i32::MAX)
}

/// A length as a count.
fn count(length: usize) -> u32 {
    u32::try_from(length).unwrap_or(u32::MAX)
}
