//! The initial setup of a game and the state it builds.

use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;

use mtg_cards::CardDefinition;
use mtg_cards::keyword::Keyword;
use mtg_cards::value::CounterKind;
use mtg_core::card::{CardType, Supertype};
use mtg_core::house::HouseRules;
use mtg_core::ids::{ObjectId, PlayerId};

use crate::combat::CombatState;
use crate::commanders::Commanders;
use crate::companions::CompanionStage;
use crate::error::SetupError;
use crate::format::{ExtraZone, FormatRules, RuleSet};
use crate::layers::LayersCache;
use crate::object::{Chosen, Designations, FaceDown, GameObject, ObjectRef, PermanentState};
use crate::player::{MulliganStatus, Player};
use crate::rules::{RulesCache, changes_costs};
use crate::state::{GameState, Possible, Stage};
use crate::turn::{Step, TurnState};
use crate::zones::{Zone, Zones};

/// A permanent that starts on the battlefield (scenario setups).
#[derive(Debug, Clone)]
pub struct PresetPermanent {
    /// The card.
    pub card: Arc<CardDefinition>,
    /// Starts tapped.
    pub tapped: bool,
    /// Starts summoning sick.
    pub summoning_sick: bool,
    /// Damage already marked.
    pub damage: u32,
    /// Counters already on it, by kind; a kind listed twice adds up.
    pub counters: Vec<(CounterKind, u32)>,
    /// The permanent it starts attached to, as (seat, place in that seat's `battlefield`).
    pub attached_to: Option<(usize, usize)>,
    /// The seat of the player it starts attached to (an Aura that enchants a player).
    pub attached_player: Option<usize>,
    /// The creature it starts paired with (soulbond), as (seat, place in that seat's `battlefield`); that creature names it back.
    pub paired_with: Option<(usize, usize)>,
    /// The seat that protects it (a battle), as if its controller had chosen that player as it entered.
    pub protector: Option<usize>,
}

impl PresetPermanent {
    /// An untapped, ready permanent.
    pub fn new(card: Arc<CardDefinition>) -> Self {
        PresetPermanent {
            card,
            tapped: false,
            summoning_sick: false,
            damage: 0,
            counters: Vec::new(),
            attached_to: None,
            attached_player: None,
            paired_with: None,
            protector: None,
        }
    }
}

impl From<Arc<CardDefinition>> for PresetPermanent {
    fn from(card: Arc<CardDefinition>) -> Self {
        PresetPermanent::new(card)
    }
}

/// One seat's starting contents.
#[derive(Debug, Clone, Default)]
pub struct PlayerSetup {
    /// Library, top card first.
    pub library: Vec<Arc<CardDefinition>>,
    /// Starting hand (scenario setups; normal games deal from the library).
    pub hand: Vec<Arc<CardDefinition>>,
    /// Permanents already in play.
    pub battlefield: Vec<PresetPermanent>,
    /// Graveyard, oldest card first.
    pub graveyard: Vec<Arc<CardDefinition>>,
    /// Starting life; the format's default when `None`.
    pub life: Option<i32>,
    /// Keywords the player has from the start, such as hexproof (CR 702.11d).
    pub keywords: Vec<Keyword>,
    /// Counters on the player from the start, by kind; a kind listed twice adds up.
    pub counters: Vec<(CounterKind, u32)>,
    /// The commanders the seat starts with in the command zone (CR 903.6), one or a pair of partners; the cards
    /// of the deck are the other ones.
    pub commanders: Vec<Arc<CardDefinition>>,
    /// The companion the seat names (CR 702.139): a card outside its deck that the game keeps outside the game until the
    /// seat pays to put it into its hand.
    pub companion: Option<Arc<CardDefinition>>,
    /// The seat's Attraction deck (CR 717.2), top card first: cards outside its deck that begin the game face down in
    /// its command zone.
    pub attractions: Vec<crate::un33_attractions::AttractionCard>,
    /// The seat's Contraption deck (Unstable), top card first: cards outside its deck that begin the game face down in
    /// its command zone.
    pub contraptions: Vec<Arc<CardDefinition>>,
    /// The seat's sticker sheets (CR 123): outside the game; it plays with three of them, chosen at random as the game
    /// begins.
    pub stickers: Vec<Arc<CardDefinition>>,
    /// Emblems the seat starts with in its command zone (CR 114), each made with
    /// [`emblem_definition`](crate::w6b_emblems::emblem_definition).
    pub emblems: Vec<Arc<CardDefinition>>,
    /// The cards of the seat's Satchel (a Delves hero's earned cards), in its command zone from the start and castable
    /// from there like cards in hand ([`crate::satchel`]).
    pub satchel: Vec<Arc<CardDefinition>>,
    /// The reusable cards of the seat's Satchel (a Delves boss's), after the others: each returns to the Satchel as it
    /// leaves the stack or the battlefield and costs {2} more for each earlier cast ([`crate::satchel`]).
    pub satchel_reusable: Vec<Arc<CardDefinition>>,
    /// The land count the seat's opening hand must hold; such a seat takes no mulligan ([`crate::opening_lands`]).
    pub opening_lands: Option<crate::opening_lands::OpeningLands>,
    /// A reworked boss seat's public sheet, which names its innate, modifier, relics and phases ([`crate::boss_sheet`]).
    pub boss_sheet: Option<Arc<crate::boss_sheet::BossSheet>>,
    /// How a Delves boss weighs the heroes' threat when it eyes one ([`crate::spotlight::threat`]).
    pub personality: mtg_core::personality::Personality,
    /// The share of the window's pressure, in percent, one of two standing heroes may take before a Delves boss leaves
    /// them alone, when not the default ([`crate::spotlight::cap_percent`]).
    pub duo_cap: Option<u32>,
    /// Cards the seat starts with in its command zone that nothing lets it cast from there; only an effect casts them (a
    /// Delves boss's commander card, cast by its last phase).
    pub held: Vec<Arc<CardDefinition>>,
    /// The emblem the seat gets when it becomes a Spirit; with one, the seat at 0 life stays in the game as a Spirit
    /// while a teammate lives ([`crate::spirits`]).
    pub spirit: Option<Arc<CardDefinition>>,
    /// A boss seat's phases, in the order they begin ([`crate::phases`]).
    pub phases: Vec<crate::phases::BossPhase>,
    /// A boss seat's scheme deck, in the order its schemes are set in motion ([`crate::schemes`]).
    pub schemes: Vec<Arc<CardDefinition>>,
    /// Every how many of the seat's turns a scheme is set in motion, from its first scheme turn; 0 and 1 mean each turn.
    pub scheme_every: u32,
    /// The seat whose loss makes this one lose too ([`crate::schemes::leaders_fall`]).
    pub leader: Option<PlayerId>,
}

/// Where the game starts.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Start {
    /// Pick a first player, shuffle, deal opening hands and mulligan.
    Mulligan,
    /// Skip the opening: the game begins at the start of this step (its turn-based actions still run).
    At {
        /// Turn number, from 1.
        turn: u32,
        /// The active player.
        active: PlayerId,
        /// The step.
        step: Step,
    },
}

/// Everything needed to reproduce a game: replaying events over this setup yields the state.
#[derive(Debug, Clone)]
pub struct GameSetup {
    /// The format's rules.
    pub format: Arc<dyn FormatRules>,
    /// What the table's creator set in place of the format's values.
    pub house_rules: HouseRules,
    /// Seed for shuffles and the first-player roll.
    pub seed: u64,
    /// Seats in turn order.
    pub players: Vec<PlayerSetup>,
    /// Where the game starts.
    pub start: Start,
    /// Whether decks are checked against the format (off for scenario setups).
    pub validate_decks: bool,
    /// The cards an effect may conjure, by name; a name missing here conjures nothing.
    pub conjurable: Arc<BTreeMap<String, Arc<CardDefinition>>>,
    /// Whether the opening deals each library in its given order and seat 0 plays first; a mulligan still shuffles.
    pub stacked: bool,
}

impl GameSetup {
    /// A normal game start with one deck per seat.
    pub fn new(
        format: Arc<dyn FormatRules>,
        seed: u64,
        decks: Vec<Vec<Arc<CardDefinition>>>,
    ) -> Self {
        GameSetup {
            format,
            house_rules: HouseRules::default(),
            seed,
            players: decks
                .into_iter()
                .map(|library| PlayerSetup {
                    library,
                    ..PlayerSetup::default()
                })
                .collect(),
            start: Start::Mulligan,
            validate_decks: true,
            conjurable: Arc::default(),
            stacked: false,
        }
    }

    /// The setup whose effects may conjure these cards, each under the name an effect asks for it by.
    #[must_use]
    pub fn with_conjurable(
        mut self,
        cards: impl IntoIterator<Item = (String, Arc<CardDefinition>)>,
    ) -> Self {
        self.conjurable = Arc::new(cards.into_iter().collect());
        self
    }

    /// The setup with these commanders, one list for each seat in table order, starting in the command zone.
    #[must_use]
    pub fn with_commanders(mut self, commanders: Vec<Vec<Arc<CardDefinition>>>) -> Self {
        for (player, cards) in self.players.iter_mut().zip(commanders) {
            player.commanders = cards;
        }
        self
    }

    /// The setup with these Attraction decks, one entry for each seat in table order, top card first.
    #[must_use]
    pub fn with_attractions(
        mut self,
        decks: Vec<Vec<crate::un33_attractions::AttractionCard>>,
    ) -> Self {
        for (player, deck) in self.players.iter_mut().zip(decks) {
            player.attractions = deck;
        }
        self
    }

    /// The setup with these Contraption decks, one entry for each seat in table order, top card first.
    #[must_use]
    pub fn with_contraptions(mut self, decks: Vec<Vec<Arc<CardDefinition>>>) -> Self {
        for (player, deck) in self.players.iter_mut().zip(decks) {
            player.contraptions = deck;
        }
        self
    }

    /// The setup with these sticker sheets, one entry for each seat in table order.
    #[must_use]
    pub fn with_stickers(mut self, sheets: Vec<Vec<Arc<CardDefinition>>>) -> Self {
        for (player, sheets) in self.players.iter_mut().zip(sheets) {
            player.stickers = sheets;
        }
        self
    }

    /// The setup with these starting emblems, one list for each seat in table order.
    #[must_use]
    pub fn with_emblems(mut self, emblems: Vec<Vec<Arc<CardDefinition>>>) -> Self {
        for (player, cards) in self.players.iter_mut().zip(emblems) {
            player.emblems = cards;
        }
        self
    }

    /// The setup with these Satchels, one list for each seat in table order.
    #[must_use]
    pub fn with_satchels(mut self, satchels: Vec<Vec<Arc<CardDefinition>>>) -> Self {
        for (player, cards) in self.players.iter_mut().zip(satchels) {
            player.satchel = cards;
        }
        self
    }

    /// The setup with these Spirit emblems, one entry for each seat in table order.
    #[must_use]
    pub fn with_spirits(mut self, spirits: Vec<Option<Arc<CardDefinition>>>) -> Self {
        for (player, card) in self.players.iter_mut().zip(spirits) {
            player.spirit = card;
        }
        self
    }

    /// The setup with these boss phases, one list for each seat in table order.
    #[must_use]
    pub fn with_phases(mut self, phases: Vec<Vec<crate::phases::BossPhase>>) -> Self {
        for (player, list) in self.players.iter_mut().zip(phases) {
            player.phases = list;
        }
        self
    }

    /// The setup with these companions, one entry for each seat in table order.
    #[must_use]
    pub fn with_companions(mut self, companions: Vec<Option<Arc<CardDefinition>>>) -> Self {
        for (player, card) in self.players.iter_mut().zip(companions) {
            player.companion = card;
        }
        self
    }

    /// The setup with `house_rules` laid over the format's values.
    #[must_use]
    pub fn with_house_rules(mut self, house_rules: HouseRules) -> Self {
        self.house_rules = house_rules;
        self
    }

    /// The rules the game plays by: the format's values with the house rules over them.
    pub fn ruleset(&self) -> RuleSet<'_> {
        RuleSet::new(&*self.format, &self.house_rules).for_players(self.players.len())
    }

    /// Checks seat count, decks and the starting point.
    pub fn validate(&self) -> Result<(), SetupError> {
        self.house_rules.validate_for(self.players.len())?;
        if self.players.len() < 2 {
            return Err(SetupError::TooFewPlayers(self.players.len()));
        }
        let has_command_zone = self.format.extra_zones().contains(&ExtraZone::Command);
        if let Some(seat) = self
            .players
            .iter()
            .position(|player| !player.commanders.is_empty())
            .filter(|_| !has_command_zone)
        {
            return Err(SetupError::NoCommandZone { seat });
        }
        if self.validate_decks {
            for (seat, player) in self.players.iter().enumerate() {
                let deck: Vec<_> = player
                    .library
                    .iter()
                    .chain(&player.hand)
                    .chain(player.battlefield.iter().map(|p| &p.card))
                    .chain(&player.graveyard)
                    .cloned()
                    .collect();
                self.format
                    .validate_seat(&deck, &player.commanders, &self.ruleset())
                    .map_err(|source| SetupError::InvalidDeck {
                        player: PlayerId::from_index(seat),
                        source,
                    })?;
                if let Some(companion) = &player.companion {
                    self.format
                        .validate_companion(companion, &deck, &player.commanders, &self.ruleset())
                        .map_err(|source| SetupError::InvalidCompanion {
                            player: PlayerId::from_index(seat),
                            source,
                        })?;
                }
            }
        }
        for (seat, player) in self.players.iter().enumerate() {
            for (index, preset) in player.battlefield.iter().enumerate() {
                let host = preset.attached_to;
                if host.is_some_and(|(host_seat, place)| {
                    (host_seat, place) == (seat, index)
                        || self
                            .players
                            .get(host_seat)
                            .is_none_or(|p| place >= p.battlefield.len())
                }) {
                    return Err(SetupError::BadAttachment { seat, index });
                }
                if preset
                    .attached_player
                    .is_some_and(|enchanted| enchanted >= self.players.len())
                {
                    return Err(SetupError::BadAttachment { seat, index });
                }
                if let Some(partner) = preset.paired_with {
                    let named_back = self
                        .players
                        .get(partner.0)
                        .and_then(|p| p.battlefield.get(partner.1))
                        .is_some_and(|other| other.paired_with == Some((seat, index)));
                    if partner == (seat, index) || !named_back {
                        return Err(SetupError::BadPairing { seat, index });
                    }
                }
            }
        }
        if let Start::At { turn, active, step } = self.start {
            if turn == 0 {
                return Err(SetupError::InvalidStart("turns start at 1"));
            }
            if matches!(
                step,
                Step::DeclareBlockers | Step::FirstStrikeDamage | Step::CombatDamage
            ) {
                return Err(SetupError::InvalidStart(
                    "combat can only be entered at declare attackers",
                ));
            }
            if active.index() >= self.players.len() {
                return Err(SetupError::InvalidStart("active player does not exist"));
            }
        }
        Ok(())
    }
}

/// The permanent state a starting permanent begins with; `host` is the object it starts attached to.
fn preset_state(
    preset: &PresetPermanent,
    host: Option<ObjectId>,
    enchanted: Option<PlayerId>,
    owner: PlayerId,
) -> PermanentState {
    let mut counters: BTreeMap<CounterKind, u32> = BTreeMap::new();
    for (kind, count) in &preset.counters {
        if *count > 0 {
            *counters.entry(kind.clone()).or_default() += count;
        }
    }
    // A planeswalker starts with its printed loyalty unless the setup says how many loyalty counters it holds (CR 306.5b).
    // A battle starts with its printed defense, a protector aside (CR 310.4b).
    if preset.card.type_set().contains(CardType::Battle)
        && !counters.contains_key(&CounterKind::defense())
        && let Some(defense) = preset.card.defense.filter(|defense| *defense > 0)
    {
        counters.insert(CounterKind::defense(), defense);
    }
    if preset.card.type_set().contains(CardType::Planeswalker)
        && !counters.contains_key(&CounterKind::Loyalty)
        && let Some(loyalty) = preset.card.loyalty.filter(|loyalty| *loyalty > 0)
    {
        counters.insert(CounterKind::Loyalty, loyalty);
    }
    PermanentState {
        tapped: preset.tapped,
        designations: Designations::default(),
        damage: preset.damage,
        deathtouched: false,
        damage_by: BTreeMap::new(),
        summoning_sick: preset.summoning_sick,
        new_to: None,
        counters,
        keyword_stamps: BTreeMap::new(),
        // Every object of a fresh game is on its first incarnation (counter 0).
        attached_to: host.map(|id| ObjectRef { id, counter: 0 }),
        attached_player: enchanted,
        // The permanents of a starting position share one time; a game begins with them in play.
        timestamp: 0,
        observed: (!preset.summoning_sick).then_some(owner),
        chosen: preset
            .protector
            .map(|seat| Chosen::Player(PlayerId::from_index(seat))),
        r110_secret: false,
        paid: Vec::new(),
        way: None,
        x: None,
        face: None,
        spent: Vec::new(),
        spent_from: std::sync::Arc::default(),
        convoked: Vec::new(),
        delved: Vec::new(),
        r6702_crafted: Vec::new(),
        copy: None,
        merged: None,
        phased: crate::object::PhasedState::default(),
        exerted: crate::w11a_exert::W11aExerted::default(),
        paired: crate::soulbond::Pairing::default(),
        doors: crate::dk1c5_rooms::Doors::entering(&preset.card, None),
    }
}

/// How many cards each seat's starting deck holds: its library, its commanders and the deck cards a scenario starts
/// elsewhere (hand, battlefield, graveyard).
fn r119_deck_sizes(setup: &GameSetup) -> BTreeMap<PlayerId, u32> {
    setup
        .players
        .iter()
        .enumerate()
        .map(|(seat, player)| {
            let cards = player.library.len()
                + player.hand.len()
                + player.battlefield.len()
                + player.graveyard.len()
                + player.commanders.len();
            (
                PlayerId::from_index(seat),
                u32::try_from(cards).unwrap_or(u32::MAX),
            )
        })
        .collect()
}

/// The seat `owner` as its setup describes it: its life (the format's unless it names one), keywords and counters.
fn starting_player(
    owner: PlayerId,
    setup: &PlayerSetup,
    life: i32,
    status: MulliganStatus,
) -> Player {
    let mut player = Player::new(
        owner,
        setup.life.unwrap_or(life),
        status,
        setup.keywords.clone(),
    );
    player.spirit_form.clone_from(&setup.spirit);
    player.phases.clone_from(&setup.phases);
    player.schemes.clone_from(&setup.schemes);
    player.scheme_every = setup.scheme_every.max(1);
    player.leader = setup.leader;
    player.held = setup.held.iter().map(|card| card.name.clone()).collect();
    player.sheet = crate::boss_sheet::SheetSlot(setup.boss_sheet.clone());
    player.personality = crate::spotlight::PersonalitySlot(setup.personality);
    player.duo_cap = crate::spotlight::DuoCapSlot(setup.duo_cap);
    for (kind, count) in &setup.counters {
        if *count > 0 {
            *player.counters.entry(kind.clone()).or_default() += count;
        }
    }
    player
}

impl GameState {
    /// Builds the initial state; objects get sequential ids per seat: library, hand, battlefield, graveyard.
    // One field for each part of the state, so the list is as long as the state.
    #[allow(clippy::too_many_lines)]
    pub fn from_setup(setup: &GameSetup) -> Result<GameState, SetupError> {
        setup.validate()?;
        let seats = setup.players.len();
        let mut objects = BTreeMap::new();
        let mut zones = Zones::new(seats);
        let mut players = Vec::with_capacity(seats);
        let mut next_id = 0u64;
        let mut create = |owner: PlayerId, card: &Arc<CardDefinition>, zone: Zone| {
            let id = ObjectId(next_id);
            next_id += 1;
            zones.insert(zone, id, crate::zones::Placement::Top);
            objects.insert(id, GameObject::new(id, owner, Arc::clone(card), zone));
            id
        };
        let mut presets = Vec::new();
        let mut commander_ids = Vec::new();
        let mut un33 = crate::un33_attractions::Attractions::default();
        let mut p170b = crate::p170b_contraptions::Contraptions::default();
        let mut un34 = crate::un34_stickers::Stickers::default();
        let mut placed: BTreeMap<(usize, usize), ObjectId> = BTreeMap::new();
        let mut emblems = Vec::new();
        let mut satchel_ids = Vec::new();
        let mut reusable_ids = Vec::new();
        for (seat, setup_player) in setup.players.iter().enumerate() {
            let owner = PlayerId::from_index(seat);
            for card in setup_player.library.iter().rev() {
                create(owner, card, Zone::Library(owner));
            }
            for card in &setup_player.hand {
                create(owner, card, Zone::Hand(owner));
            }
            for (index, preset) in setup_player.battlefield.iter().enumerate() {
                let id = create(owner, &preset.card, Zone::Battlefield);
                placed.insert((seat, index), id);
                presets.push((id, preset.clone()));
            }
            for card in &setup_player.graveyard {
                create(owner, card, Zone::Graveyard(owner));
            }
            for card in &setup_player.commanders {
                commander_ids.push((create(owner, card, Zone::Command(owner)), Arc::clone(card)));
            }
            // The Attraction deck lies face down in the command zone, its top card the last one made.
            for attraction in setup_player.attractions.iter().rev() {
                let id = create(owner, &attraction.card, Zone::Command(owner));
                un33.add(owner, id, attraction.lights);
            }
            for card in setup_player.contraptions.iter().rev() {
                let id = create(owner, card, Zone::Command(owner));
                p170b.add(owner, id);
            }
            for card in &setup_player.emblems {
                emblems.push(create(owner, card, Zone::Command(owner)));
            }
            for card in &setup_player.satchel {
                satchel_ids.push(create(owner, card, Zone::Command(owner)));
            }
            for card in &setup_player.satchel_reusable {
                reusable_ids.push(create(owner, card, Zone::Command(owner)));
            }
            for card in &setup_player.held {
                create(owner, card, Zone::Command(owner));
            }
            un34.bring(owner, setup_player.stickers.clone());
            let status = match setup.start {
                Start::Mulligan => MulliganStatus::NeedsHand,
                Start::At { .. } => MulliganStatus::Kept,
            };
            let life = setup.ruleset().starting_life(owner);
            players.push(starting_player(owner, setup_player, life, status));
        }
        // A companion is no object yet: it keeps the id it will have in the hand. It is revealed with the opening
        // procedure, or at once in a game that skips it.
        let mut companions = crate::companions::Companions::default();
        let stage = match setup.start {
            Start::Mulligan => CompanionStage::Hidden,
            Start::At { .. } => CompanionStage::Revealed,
        };
        for (seat, setup_player) in setup.players.iter().enumerate() {
            if let Some(card) = &setup_player.companion {
                companions.name(
                    PlayerId::from_index(seat),
                    ObjectId(next_id),
                    Arc::clone(card),
                    stage,
                );
                next_id += 1;
            }
        }
        for id in &emblems {
            if let Some(object) = objects.get_mut(id) {
                object.kind = crate::object::ObjectKind::Emblem;
            }
        }
        // The cards of the Attraction decks lie face down (CR 717.2).
        for id in un33.lights.keys() {
            if let Some(object) = objects.get_mut(id) {
                object.face_down = Some(FaceDown::Attraction);
            }
        }
        for id in &p170b.cards {
            if let Some(object) = objects.get_mut(id) {
                object.face_down = Some(FaceDown::Contraption);
            }
        }
        for (id, preset) in presets {
            if let Some(object) = objects.get_mut(&id) {
                let host = preset.attached_to.and_then(|place| placed.get(&place));
                let owner = object.owner();
                let enchanted = preset.attached_player.map(PlayerId::from_index);
                object.permanent = Some(preset_state(&preset, host.copied(), enchanted, owner));
                if let (Some(permanent), Some(partner)) = (
                    object.permanent.as_mut(),
                    preset.paired_with.and_then(|place| placed.get(&place)),
                ) {
                    permanent.paired = crate::soulbond::Pairing(Some(ObjectRef {
                        id: *partner,
                        counter: 0,
                    }));
                }
            }
        }
        let (stage, turn, first_player) = match setup.start {
            Start::Mulligan => (Stage::PreGame, (0, PlayerId(0), Step::Untap), PlayerId(0)),
            Start::At { turn, active, step } => {
                let back = usize::try_from(turn - 1).unwrap_or(0) % seats;
                let first = PlayerId::from_index((active.index() + seats - back) % seats);
                (Stage::Turns, (turn, active, step), first)
            }
        };
        let lives = players
            .iter()
            .map(|player| (player.id(), player.life()))
            .collect();
        let mut game = GameState {
            format: Arc::clone(&setup.format),
            house_rules: setup.house_rules.clone(),
            seed: setup.seed,
            conjurable: Arc::clone(&setup.conjurable),
            rng_index: 0,
            stage,
            first_player,
            players,
            objects: objects.into(),
            ceased: crate::shared_objects::Objects::new(),
            zones,
            extra_turns: Vec::new(),
            turn: TurnState {
                number: turn.0,
                active: turn.1,
                step: turn.2,
                lands_played: 0,
                round: if turn.0 == 0 {
                    0
                } else {
                    (turn.0 - 1) / u32::try_from(seats).unwrap_or(u32::MAX).max(1) + 1
                },
                regular: turn.1,
                extra: false,
                no_power_up: false,
                r109_unpreventable: false,
                combats: 0,
                ahead: Vec::new(),
                r306_steps: Vec::new(),
                r109_marks: Vec::new(),
                r109_given: 0,
                r109_combat: 0,
                r5500_lone: Vec::new(),
                r5500_in_lone: false,
                r306_seen: 0,
                r306_again: 0,
                ending: false,
                passed: Vec::new(),
            },
            priority: None,
            combat: CombatState::default(),
            effects: Vec::new(),
            rule_effects: Vec::new(),
            next_effect: 0,
            // The permanents of a starting position have timestamp 0; what enters or begins later is after them.
            next_timestamp: 1,
            next_object: next_id,
            resolving: None,
            r288_resolved_chapter: None,
            pending_triggers: Vec::new(),
            trigger_round: 0,
            trigger_runs: Vec::new(),
            delayed: Vec::new(),
            next_delayed: 0,
            r6703_ignored: Vec::new(),
            r112_untap_types: Vec::new(),
            r6703_countered_in: None,
            mp6_judged: None,
            leaving: crate::last_seen::Run::Over,
            limits_spent: BTreeSet::new(),
            game_limits_spent: BTreeSet::new(),
            r5515_power_ups: BTreeMap::new(),
            cls3_text_boxes: BTreeMap::new(),
            loyalty_used: BTreeMap::new(),
            modes_ever: BTreeSet::new(),
            tallies: crate::shared_objects::Shared::default(),
            r379_votes: Vec::new(),
            r379_cast_game: BTreeMap::new(),
            r5512_creature_cast_at: None,
            r6401_rolled_at: BTreeMap::new(),
            r6700_flip_sets: BTreeMap::new(),
            r379_since: crate::r379_since::Since::default(),
            triggers_possible: false,
            statics_possible: false,
            layers: LayersCache::default(),
            rules_possible: false,
            rules_cache: RulesCache::default(),
            checked: crate::checked::Checked::default(),
            offered: crate::sight::Offered::default(),
            possible: Possible::default(),
            result: None,
            loop_draw: None,
            hurts: crate::fall::Hurts::default(),
            falls: Vec::new(),
            loop_offer: None,
            day_night: None,
            seat_turns: crate::shared_objects::Shared::default(),
            cast_names: std::collections::BTreeMap::new(),
            p158_limit_uses: std::collections::BTreeMap::new(),
            r5522: crate::shared_objects::Shared::new(crate::r5522_history::R5522Game {
                r119_deck_sizes: r119_deck_sizes(setup),
                ..Default::default()
            }),
            r111: crate::shared_objects::Shared::default(),
            rmt8_turns: crate::rmt8_turns::turns_before(turn.0, first_player, seats),
            rmt8_lives: lives,
            rmt8_upkeeps: std::collections::BTreeMap::new(),
            spotlight: crate::spotlight::Spotlight::default(),
            rivalry: crate::rivalry::Rivalry::default(),
            last_turn_of: None,
            monarch: None,
            ce7_monarch_object: None,
            player_controls: Vec::new(),
            citys_blessing: std::collections::BTreeSet::new(),
            ce8_worlds: Vec::new(),
            ce8_graves: BTreeMap::new(),
            enduring_story: std::collections::BTreeSet::new(),
            speeds: crate::speed::Speeds::default(),
            ring: crate::ring::Rings::new(),
            w11d: crate::w11d_dungeon::W11dDungeons::default(),
            un33,
            p170b,
            un34,
            w15a_initiative: None,
            commanders: Commanders::of(commander_ids),
            satchels: crate::satchel::Satchels::of(satchel_ids, reusable_ids),
            opening_rules: crate::opening_lands::OpeningRules::of(
                setup
                    .players
                    .iter()
                    .enumerate()
                    .filter_map(|(seat, player)| {
                        Some((PlayerId::from_index(seat), player.opening_lands?))
                    }),
                setup.stacked,
            ),
            companions,
            looked_by_hand: Vec::new(),
            r5504_looked: Vec::new(),
            looked_face_down: Vec::new(),
            commander_colors: Vec::new(),
            circled: Vec::new(),
            r6051_emblems: Vec::new(),
            revealed_by_hand: Vec::new(),
            notes: Vec::new(),
            memory: crate::memory::Memory::new(),
            restart: None,
        };
        game.note_what_cards_can_do();
        // An Attraction card goes to the junkyard by a replacement effect (CR 717.6).
        if !game.un33.is_empty() || !game.p170b.is_empty() {
            game.possible.replacements = true;
        }
        // A commander is moved by a replacement effect and costs a tax, so both are looked for in its game.
        // A reusable Satchel card costs a tax as a commander does.
        if game.commanders.any() || game.satchels.any_reusable() {
            game.possible.replacements = true;
            game.possible.costs = true;
        }
        Ok(game)
    }

    /// Whether a permanent holds a counter with a replacement effect of its own (shield, finality).
    fn holds_replacing_counter(&self) -> bool {
        self.objects().any(|object| {
            object.permanent.as_ref().is_some_and(|held| {
                held.counters()
                    .any(|(kind, _)| crate::counters::replaces_events(kind))
            })
        })
    }

    /// Whether some card has an activated ability that players other than its controller may activate.
    fn others_may_activate(&self) -> bool {
        self.any_face(crate::ability_reader::definition_lets_others_activate)
    }

    /// Whether any card of the game can trigger something or has a static ability, which the state then watches for.
    fn note_what_cards_can_do(&mut self) {
        let triggers = self.any_face(crate::ability_reader::definition_triggers);
        let statics = self.any_face(crate::ability_reader::definition_has_static);
        self.triggers_possible = triggers;
        self.statics_possible = statics;
        let rules = self.any_face(crate::ability_reader::definition_has_rule);
        self.rules_possible = rules;
        let elsewhere = self.any_face(crate::ability_reader::definition_works_elsewhere);
        self.possible.elsewhere = elsewhere;
        self.possible.others_activate = self.others_may_activate();
        self.possible.by_hand = self.any_face(crate::triggers::waits_by_hand);
        let states = self.any_face(crate::ability_reader::definition_has_state_trigger);
        self.possible.states = states;
        let counters = self.objects().any(|object| {
            object.permanent().is_some_and(|permanent| {
                permanent
                    .counters()
                    .any(|(kind, _)| crate::counters::changes_characteristics(kind))
            })
        });
        self.possible.counters = counters;
        let attachments = self.objects().any(|object| {
            object
                .def
                .each_face()
                .any(crate::attach::definition_attaches)
                || object
                    .permanent()
                    .is_some_and(|permanent| permanent.attached_to().is_some())
        });
        self.possible.attachments = attachments;
        let pairs = self.objects().any(|object| {
            object
                .permanent()
                .is_some_and(|p| p.paired_with().is_some())
        });
        self.possible.pairs = pairs;
        let legends = self.objects().any(|object| {
            object
                .def
                .each_face()
                .any(|face| face.supertypes.contains(&Supertype::Legendary))
        });
        let supertypes = self.any_face(crate::ability_reader::definition_gives_supertype);
        self.possible.supertypes = supertypes;
        self.possible.pools = self.any_face(crate::ability_reader::r5523_static_reads_pool);
        self.possible.legends = legends || supertypes;
        let costs = self.any_face(crate::ability_reader::definition_has_cost_modifier);
        // A rule in force that changes costs counts too, as it did when it began.
        self.possible.costs = costs || self.rule_effects.iter().any(changes_costs);
        let replacements = self.any_face(crate::ability_reader::definition_has_replacement);
        self.possible.replacements = replacements || self.holds_replacing_counter();
        // Copies of a card share a name and a definition, so each name is read once.
        let mut read = std::collections::BTreeSet::new();
        let counter_log = self.objects().any(|object| {
            read.insert(object.def.name.as_str())
                && object
                    .def
                    .each_face()
                    .any(crate::ability_reader::definition_reads_counter_log)
        });
        read.clear();
        let protection = self.objects().any(|object| {
            read.insert(object.def.name.as_str())
                && object
                    .def
                    .each_face()
                    .any(crate::ability_reader::definition_has_protection)
        }) || self.players.iter().any(|player| {
            player
                .keywords()
                .iter()
                .any(|keyword| matches!(keyword, mtg_cards::keyword::Keyword::Protection(_)))
        });
        read.clear();
        let graves = self.objects().any(|object| {
            read.insert(object.def.name.as_str())
                && (object.def.each_face()).any(crate::ability_reader::ce8_reads_graveyard_order)
        });
        read.clear();
        let spell_words = self.objects().any(|object| {
            read.insert(object.def.name.as_str())
                && (object.def.each_face()).any(crate::ability_reader::cls2_changes_spell_words)
        });
        self.possible.cls2_spell_words = spell_words;
        self.possible.protection = protection;
        self.possible.counter_log = counter_log;
        self.possible.ce8_graves = graves;
        self.note_ability_stickers();
        self.note_designations();
    }

    /// Notes what the ability stickers of the seats' sheets can give a permanent (CR 123), as a card would: a game whose
    /// only trigger or protection is on a sticker watches for it too.
    fn note_ability_stickers(&mut self) {
        use crate::ability_reader as reader;
        let Some(stuck) = crate::un34_stickers::ability_sticker_rules(&self.un34) else {
            return;
        };
        self.triggers_possible |= reader::definition_triggers(&stuck);
        self.statics_possible |= reader::definition_has_static(&stuck);
        self.rules_possible |= reader::definition_has_rule(&stuck);
        self.possible.elsewhere |= reader::definition_works_elsewhere(&stuck);
        self.possible.states |= reader::definition_has_state_trigger(&stuck);
        self.possible.attachments |= crate::attach::definition_attaches(&stuck);
        self.possible.supertypes |= reader::definition_gives_supertype(&stuck);
        self.possible.controls |= reader::definition_sets_controller(&stuck);
        self.possible.mp6_changes |= reader::mp6_definition_changes_what_enters(&stuck);
        self.possible.clread27_grants |= reader::clread27_grants_entering(&stuck);
        self.possible.legends |= self.possible.supertypes;
        self.possible.pools |= reader::r5523_static_reads_pool(&stuck);
        self.possible.costs |= reader::definition_has_cost_modifier(&stuck);
        self.possible.replacements |= reader::definition_has_replacement(&stuck);
        self.possible.protection |= reader::definition_has_protection(&stuck);
        self.possible.counter_log |= reader::definition_reads_counter_log(&stuck);
        self.possible.ce8_graves |= reader::ce8_reads_graveyard_order(&stuck);
    }

    /// Notes whether some card sets who controls a permanent or can bring day and night, the city's blessing, an
    /// enduring story or speed, or changes what permanents are, so what enters is judged with it.
    fn note_designations(&mut self) {
        self.possible.mp6_changes |=
            self.any_face(crate::ability_reader::mp6_definition_changes_what_enters);
        self.possible.clread27_grants |=
            self.any_face(crate::ability_reader::clread27_grants_entering);
        self.possible.controls = self.any_face(crate::ability_reader::definition_sets_controller);
        let keeps_copies = self.objects().any(|object| object.facts.keeps_copy());
        self.possible.keeps_copies = keeps_copies;
        self.possible.day_night = self.any_face(crate::ability_reader::definition_has_day_night);
        self.possible.ascend = self.any_face(crate::ability_reader::definition_has_ascend);
        self.possible.storied = self.any_face(crate::ability_reader::definition_has_storied);
        self.possible.engines = self.any_face(crate::ability_reader::definition_has_engines);
        self.possible.sectors =
            self.any_face(crate::ability_reader::p170a_definition_has_space_sculptor);
    }

    /// Whether some face of a card of the game satisfies `test`.
    fn any_face(&self, test: fn(&mtg_cards::CardDefinition) -> bool) -> bool {
        self.objects()
            .any(|object| object.def.each_face().any(test))
    }
}

#[cfg(test)]
mod tests {
    //! Goal: a starting permanent can hold counters and start attached to a permanent of any seat, a bad attachment is refused by name, and the state names a permanent's host and attachments only while the host is the very object it was attached to; a snapshot carries both.
    use mtg_core::card::CardType;
    use rstest::rstest;

    use super::*;
    use crate::events::{Event, ZoneCause};
    use crate::fixtures::{creature, setup};
    use crate::fold::apply_event;
    use crate::snapshot::snapshot;

    fn aura() -> Arc<CardDefinition> {
        Arc::new(CardDefinition::new("Halo").with_type(CardType::Enchantment))
    }

    fn halo_on(host: (usize, usize)) -> PresetPermanent {
        PresetPermanent {
            attached_to: Some(host),
            ..PresetPermanent::new(aura())
        }
    }

    /// Seat 0: a Bear with counters, a Halo on the Bear and a Halo on seat 1's Ogre; seat 1: the Ogre.
    fn game() -> GameState {
        let mut setup = setup(vec![vec![], vec![]], vec![vec![], vec![]]);
        setup.players[0].battlefield = vec![
            PresetPermanent {
                counters: vec![
                    (CounterKind::Charge, 1),
                    (CounterKind::PlusOnePlusOne, 1),
                    (CounterKind::PlusOnePlusOne, 1),
                    (CounterKind::Poison, 0),
                ],
                ..PresetPermanent::new(creature("Bear", 2, 2))
            },
            halo_on((0, 0)),
            halo_on((1, 0)),
        ];
        setup.players[1].battlefield = vec![PresetPermanent::new(creature("Ogre", 4, 4))];
        GameState::from_setup(&setup).unwrap()
    }

    /// The Bear, the Halo on it, the Halo on the Ogre and the Ogre, in battlefield order.
    fn cast(game: &GameState) -> [ObjectId; 4] {
        [0, 1, 2, 3].map(|at| game.zone(Zone::Battlefield)[at])
    }

    #[test]
    fn counters_add_up_and_attachments_find_their_hosts_across_seats() {
        let game = game();
        let [bear, on_bear, on_ogre, ogre] = cast(&game);
        let counters: Vec<_> = game
            .object(bear)
            .unwrap()
            .permanent()
            .unwrap()
            .counters()
            .map(|(kind, count)| (kind.clone(), count))
            .collect();
        // Equal kinds add up, a count of zero is no counter, and the order is the kind's.
        assert_eq!(
            counters,
            [(CounterKind::PlusOnePlusOne, 2), (CounterKind::Charge, 1)]
        );
        assert_eq!(game.host_of(on_bear), Some(bear));
        assert_eq!(game.host_of(on_ogre), Some(ogre));
        assert_eq!(game.host_of(bear), None);
        assert_eq!(game.attachments_of(bear), [on_bear]);
        assert_eq!(game.attachments_of(ogre), [on_ogre]);
        assert_eq!(game.attachment_index().len(), 2);
        let shot = snapshot(&game, bear).unwrap();
        assert_eq!(shot.counters, counters);
        assert_eq!(shot.attachments, [on_bear]);
    }

    #[test]
    fn a_host_that_left_or_returned_as_a_new_object_holds_nothing() {
        let mut game = game();
        let [bear, on_bear, on_ogre, ogre] = cast(&game);
        let moved = |object, from, to| Event::ZoneChanged {
            object,
            from,
            to,
            cause: ZoneCause::Moved,
        };
        let home = Zone::Graveyard(PlayerId(1));
        apply_event(&mut game, &moved(ogre, Zone::Battlefield, home)).unwrap();
        assert_eq!(game.attachments_of(ogre), []);
        assert_eq!(game.host_of(on_ogre), None);
        // It returns as a new object: the Halo was attached to the old one.
        apply_event(&mut game, &moved(ogre, home, Zone::Battlefield)).unwrap();
        assert_eq!(game.attachments_of(ogre), []);
        assert_eq!(game.host_of(on_ogre), None);
        // The other host is untouched.
        assert_eq!(game.host_of(on_bear), Some(bear));
    }

    #[rstest]
    #[case::to_itself((0, 0), 0, 0)]
    #[case::to_a_seat_that_is_not_there((7, 0), 0, 0)]
    #[case::to_a_place_that_is_not_there((1, 5), 0, 0)]
    fn a_bad_attachment_is_refused_by_name(
        #[case] host: (usize, usize),
        #[case] seat: usize,
        #[case] index: usize,
    ) {
        let mut setup = setup(vec![vec![], vec![]], vec![vec![], vec![]]);
        setup.players[0].battlefield = vec![halo_on(host)];
        setup.players[1].battlefield = vec![PresetPermanent::new(creature("Ogre", 4, 4))];
        assert_eq!(
            GameState::from_setup(&setup).unwrap_err(),
            SetupError::BadAttachment { seat, index }
        );
    }
}
