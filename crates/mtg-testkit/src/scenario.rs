//! Scenario builder: "given these cards in these zones, it is turn N, step X".

use std::sync::Arc;

use mtg_cards::CardDefinition;
use mtg_cards::keyword::Keyword;
use mtg_cards::value::CounterKind;
use mtg_core::house::HouseRules;
use mtg_core::ids::PlayerId;
use mtg_engine::PlayerSetup;
use mtg_engine::format::{FormatRules, Normal};
use mtg_engine::turn::Step;
use mtg_engine::{Engine, EngineError, GameSetup, PresetPermanent, Start};
use thiserror::Error;

use crate::cards::forest;
use crate::corpus::{self, CorpusError};

/// Cards in a default filler library, so scenarios never deck unless asked to.
const FILLER_LIBRARY: usize = 30;

/// A scenario that cannot be built.
#[derive(Debug, Clone, PartialEq, Eq, Error)]
pub enum ScenarioError {
    /// A builder call named a player that is not seated.
    #[error("scenario has no player {0}")]
    NoSuchPlayer(usize),
    /// A card was asked for by name and the corpus could not give it.
    #[error(transparent)]
    Corpus(#[from] CorpusError),
    /// The engine rejected the setup.
    #[error(transparent)]
    Engine(#[from] EngineError),
    /// Rules written out in a board do not read.
    #[error("the rules of a board do not read: {0}")]
    Unread(String),
}

/// A permanent that starts untapped and ready to act.
pub fn ready(card: Arc<CardDefinition>) -> PresetPermanent {
    PresetPermanent::new(card)
}

/// A permanent that starts tapped.
pub fn tapped(card: Arc<CardDefinition>) -> PresetPermanent {
    PresetPermanent {
        tapped: true,
        ..PresetPermanent::new(card)
    }
}

/// A permanent that starts summoning sick.
pub fn sick(card: Arc<CardDefinition>) -> PresetPermanent {
    PresetPermanent {
        summoning_sick: true,
        ..PresetPermanent::new(card)
    }
}

/// A permanent that starts with `damage` marked on it.
pub fn damaged(card: Arc<CardDefinition>, damage: u32) -> PresetPermanent {
    PresetPermanent {
        damage,
        ..PresetPermanent::new(card)
    }
}

/// `permanent` with `count` more counters of `kind` on it.
pub fn with_counters(
    mut permanent: PresetPermanent,
    kind: CounterKind,
    count: u32,
) -> PresetPermanent {
    permanent.counters.push((kind, count));
    permanent
}

/// `permanent` attached to the permanent at `place` of `seat`'s battlefield (an Aura or an Equipment).
pub fn attached_to(mut permanent: PresetPermanent, seat: usize, place: usize) -> PresetPermanent {
    permanent.attached_to = Some((seat, place));
    permanent
}

/// `permanent` attached to the player `seat` (an Aura that enchants a player).
pub fn enchanting(mut permanent: PresetPermanent, seat: usize) -> PresetPermanent {
    permanent.attached_player = Some(seat);
    permanent
}

/// `permanent` protected by the player `seat` (a battle).
pub fn protected_by(mut permanent: PresetPermanent, seat: usize) -> PresetPermanent {
    permanent.protector = Some(seat);
    permanent
}

/// Builds a game state directly instead of playing to it.
#[derive(Debug, Clone)]
pub struct Scenario {
    players: Vec<PlayerSetup>,
    library_given: Vec<bool>,
    format: Arc<dyn FormatRules>,
    house_rules: HouseRules,
    seed: u64,
    turn: u32,
    active: usize,
    step: Step,
    error: Option<ScenarioError>,
}

impl Scenario {
    /// A scenario with `players` seats at turn 1, player 0's first main phase.
    pub fn new(players: usize) -> Self {
        Scenario {
            players: vec![PlayerSetup::default(); players],
            library_given: vec![false; players],
            format: Arc::new(Normal),
            house_rules: HouseRules::default(),
            seed: 0,
            turn: 1,
            active: 0,
            step: Step::Main1,
            error: None,
        }
    }

    /// Sets the game seed.
    #[must_use]
    pub fn seed(mut self, seed: u64) -> Self {
        self.seed = seed;
        self
    }

    /// Sets the format.
    #[must_use]
    pub fn format(mut self, format: Arc<dyn FormatRules>) -> Self {
        self.format = format;
        self
    }

    /// Sets the house rules laid over the format's values.
    #[must_use]
    pub fn house_rules(mut self, house_rules: HouseRules) -> Self {
        self.house_rules = house_rules;
        self
    }

    /// Starts at the beginning of `step` of turn `turn`, with `active` as the active player.
    #[must_use]
    pub fn at(mut self, turn: u32, active: usize, step: Step) -> Self {
        self.turn = turn;
        self.active = active;
        self.step = step;
        self
    }

    fn seat(&mut self, player: usize) -> Option<&mut PlayerSetup> {
        if player >= self.players.len() {
            self.error
                .get_or_insert(ScenarioError::NoSuchPlayer(player));
            return None;
        }
        self.players.get_mut(player)
    }

    /// Sets a player's hand.
    #[must_use]
    pub fn hand(
        mut self,
        player: usize,
        cards: impl IntoIterator<Item = Arc<CardDefinition>>,
    ) -> Self {
        if let Some(seat) = self.seat(player) {
            seat.hand = cards.into_iter().collect();
        }
        self
    }

    /// Sets a player's library, top card first.
    #[must_use]
    pub fn library(
        mut self,
        player: usize,
        cards: impl IntoIterator<Item = Arc<CardDefinition>>,
    ) -> Self {
        if let Some(seat) = self.seat(player) {
            seat.library = cards.into_iter().collect();
            self.library_given[player] = true;
        }
        self
    }

    /// Adds permanents to a player's battlefield, after those an earlier call put there.
    #[must_use]
    pub fn battlefield(
        mut self,
        player: usize,
        permanents: impl IntoIterator<Item = PresetPermanent>,
    ) -> Self {
        if let Some(seat) = self.seat(player) {
            seat.battlefield.extend(permanents);
        }
        self
    }

    /// Sets a player's graveyard.
    #[must_use]
    pub fn graveyard(
        mut self,
        player: usize,
        cards: impl IntoIterator<Item = Arc<CardDefinition>>,
    ) -> Self {
        if let Some(seat) = self.seat(player) {
            seat.graveyard = cards.into_iter().collect();
        }
        self
    }

    /// Sets a player's commanders, which start in their command zone (the format must have one).
    #[must_use]
    pub fn commanders(
        mut self,
        player: usize,
        cards: impl IntoIterator<Item = Arc<CardDefinition>>,
    ) -> Self {
        if let Some(seat) = self.seat(player) {
            seat.commanders = cards.into_iter().collect();
        }
        self
    }

    /// Names the card as a player's companion (CR 702.139): it starts outside the game, already revealed.
    #[must_use]
    pub fn companion(mut self, player: usize, card: Arc<CardDefinition>) -> Self {
        if let Some(seat) = self.seat(player) {
            seat.companion = Some(card);
        }
        self
    }

    /// Gives a player sticker sheets (CR 123), in the order the seat brings them.
    #[must_use]
    pub fn stickers(
        mut self,
        player: usize,
        sheets: impl IntoIterator<Item = Arc<CardDefinition>>,
    ) -> Self {
        if let Some(seat) = self.seat(player) {
            seat.stickers = sheets.into_iter().collect();
        }
        self
    }

    /// Gives a player an Attraction deck (CR 717.2), top card first: each card with the numbers lit up on it.
    #[must_use]
    pub fn attractions(
        mut self,
        player: usize,
        cards: impl IntoIterator<Item = (Arc<CardDefinition>, mtg_core::attraction::Lights)>,
    ) -> Self {
        if let Some(seat) = self.seat(player) {
            seat.attractions = cards
                .into_iter()
                .map(|(card, lights)| mtg_engine::un33_attractions::AttractionCard { card, lights })
                .collect();
        }
        self
    }

    /// Gives a player a Contraption deck (Unstable), top card first.
    #[must_use]
    pub fn contraptions(
        mut self,
        player: usize,
        cards: impl IntoIterator<Item = Arc<CardDefinition>>,
    ) -> Self {
        if let Some(seat) = self.seat(player) {
            seat.contraptions = cards.into_iter().collect();
        }
        self
    }

    /// The corpus cards called `names`; one that is not there is recorded and the rest are returned.
    fn corpus_cards<N: AsRef<str>>(
        &mut self,
        names: impl IntoIterator<Item = N>,
    ) -> Vec<Arc<CardDefinition>> {
        let mut found = Vec::new();
        for name in names {
            match corpus::card(name.as_ref()) {
                Ok(card) => found.push(card),
                Err(error) => {
                    self.error.get_or_insert(ScenarioError::Corpus(error));
                }
            }
        }
        found
    }

    /// Sets a player's hand to the corpus cards called `names` (`corpus` module).
    #[must_use]
    pub fn hand_named<N: AsRef<str>>(
        mut self,
        player: usize,
        names: impl IntoIterator<Item = N>,
    ) -> Self {
        let cards = self.corpus_cards(names);
        self.hand(player, cards)
    }

    /// Sets a player's library, top card first, to the corpus cards called `names`.
    #[must_use]
    pub fn library_named<N: AsRef<str>>(
        mut self,
        player: usize,
        names: impl IntoIterator<Item = N>,
    ) -> Self {
        let cards = self.corpus_cards(names);
        self.library(player, cards)
    }

    /// Sets a player's graveyard to the corpus cards called `names`.
    #[must_use]
    pub fn graveyard_named<N: AsRef<str>>(
        mut self,
        player: usize,
        names: impl IntoIterator<Item = N>,
    ) -> Self {
        let cards = self.corpus_cards(names);
        self.graveyard(player, cards)
    }

    /// Adds the corpus cards called `names` to a player's battlefield, untapped and ready.
    #[must_use]
    pub fn battlefield_named<N: AsRef<str>>(
        mut self,
        player: usize,
        names: impl IntoIterator<Item = N>,
    ) -> Self {
        let permanents: Vec<PresetPermanent> =
            self.corpus_cards(names).into_iter().map(ready).collect();
        self.battlefield(player, permanents)
    }

    /// Sets a player's life total.
    #[must_use]
    pub fn life(mut self, player: usize, life: i32) -> Self {
        if let Some(seat) = self.seat(player) {
            seat.life = Some(life);
        }
        self
    }

    /// Gives a player `count` more counters of `kind` from the start.
    #[must_use]
    pub fn counters(mut self, player: usize, kind: CounterKind, count: u32) -> Self {
        if let Some(seat) = self.seat(player) {
            seat.counters.push((kind, count));
        }
        self
    }

    /// Gives a player keywords from the start, such as hexproof (CR 702.11d).
    #[must_use]
    pub fn player_keywords(
        mut self,
        player: usize,
        keywords: impl IntoIterator<Item = Keyword>,
    ) -> Self {
        if let Some(seat) = self.seat(player) {
            seat.keywords = keywords.into_iter().collect();
        }
        self
    }

    /// Gives a player emblems in their command zone from the start.
    #[must_use]
    pub fn emblems(
        mut self,
        player: usize,
        cards: impl IntoIterator<Item = Arc<CardDefinition>>,
    ) -> Self {
        if let Some(seat) = self.seat(player) {
            seat.emblems.extend(cards);
        }
        self
    }

    /// Gives a player Satchel cards in their command zone from the start, castable like cards in hand
    /// (`mtg_engine::satchel`).
    #[must_use]
    pub fn satchel(
        mut self,
        player: usize,
        cards: impl IntoIterator<Item = Arc<CardDefinition>>,
    ) -> Self {
        if let Some(seat) = self.seat(player) {
            seat.satchel.extend(cards);
        }
        self
    }

    /// Gives a player reusable Satchel cards, which return to the Satchel after each cast and cost {2} more for each
    /// earlier cast (`mtg_engine::satchel`).
    #[must_use]
    pub fn satchel_reusable(
        mut self,
        player: usize,
        cards: impl IntoIterator<Item = Arc<CardDefinition>>,
    ) -> Self {
        if let Some(seat) = self.seat(player) {
            seat.satchel_reusable.extend(cards);
        }
        self
    }

    /// Gives a player a reworked boss's public sheet (`mtg_engine::boss_sheet`).
    #[must_use]
    pub fn boss_sheet(mut self, player: usize, sheet: mtg_engine::boss_sheet::BossSheet) -> Self {
        if let Some(seat) = self.seat(player) {
            seat.boss_sheet = Some(Arc::new(sheet));
        }
        self
    }

    /// Gives a boss seat a personality, how it weighs the heroes' threat (`mtg_engine::spotlight::threat`).
    #[must_use]
    pub fn personality(
        mut self,
        player: usize,
        personality: mtg_core::personality::Personality,
    ) -> Self {
        if let Some(seat) = self.seat(player) {
            seat.personality = personality;
        }
        self
    }

    /// Gives a boss seat a share cap for two standing heroes, in percent (`mtg_engine::spotlight::cap_percent`).
    #[must_use]
    pub fn duo_cap(mut self, player: usize, cap: u32) -> Self {
        if let Some(seat) = self.seat(player) {
            seat.duo_cap = Some(cap);
        }
        self
    }

    /// Gives a player the Spirit emblem they get on becoming a Spirit (`mtg_engine::spirits`).
    #[must_use]
    pub fn spirit(mut self, player: usize, card: Arc<CardDefinition>) -> Self {
        if let Some(seat) = self.seat(player) {
            seat.spirit = Some(card);
        }
        self
    }

    /// Gives a player boss phases (`mtg_engine::phases`).
    #[must_use]
    pub fn phases(
        mut self,
        player: usize,
        phases: impl IntoIterator<Item = mtg_engine::phases::BossPhase>,
    ) -> Self {
        if let Some(seat) = self.seat(player) {
            seat.phases.extend(phases);
        }
        self
    }

    /// Gives a player a scheme deck (`mtg_engine::schemes`).
    #[must_use]
    pub fn schemes(
        mut self,
        player: usize,
        deck: impl IntoIterator<Item = Arc<CardDefinition>>,
    ) -> Self {
        if let Some(seat) = self.seat(player) {
            seat.schemes.extend(deck);
        }
        self
    }

    /// Sets a player's schemes in motion every `every` of its turns.
    #[must_use]
    pub fn scheme_every(mut self, player: usize, every: u32) -> Self {
        if let Some(seat) = self.seat(player) {
            seat.scheme_every = every;
        }
        self
    }

    /// Makes a player the minion of `leader`: it loses when the leader does (`mtg_engine::schemes`).
    #[must_use]
    pub fn leader(mut self, player: usize, leader: usize) -> Self {
        if let Some(seat) = self.seat(player) {
            seat.leader = Some(PlayerId::from_index(leader));
        }
        self
    }

    /// The setup this scenario describes (decks are not validated).
    pub fn setup(self) -> Result<GameSetup, ScenarioError> {
        if let Some(error) = self.error {
            return Err(error);
        }
        let mut players = self.players;
        for (seat, given) in players.iter_mut().zip(&self.library_given) {
            if !given {
                seat.library = vec![forest(); FILLER_LIBRARY];
            }
        }
        Ok(GameSetup {
            format: self.format,
            house_rules: self.house_rules,
            seed: self.seed,
            players,
            start: Start::At {
                turn: self.turn,
                active: PlayerId::from_index(self.active),
                step: self.step,
            },
            validate_decks: false,
            conjurable: Arc::default(),
            stacked: false,
        })
    }

    /// Builds the setup and runs the engine to its first decision.
    pub fn build(self) -> Result<Engine, ScenarioError> {
        Ok(Engine::new(self.setup()?)?)
    }
}

#[cfg(test)]
mod tests {
    //! Goal: scenarios place cards exactly where asked and report misuse instead of silently defaulting.
    use super::*;
    use crate::cards::{bear, elf};
    use mtg_engine::zones::Zone;
    use rstest::rstest;

    #[rstest]
    #[case(2)]
    #[case(4)]
    #[case(8)]
    fn zones_hold_the_requested_cards(#[case] seats: usize) {
        let engine = Scenario::new(seats)
            .hand(0, [bear(), elf()])
            .battlefield(1, [ready(bear()), tapped(elf())])
            .graveyard(0, [elf()])
            .library(1, [bear(), elf(), elf()])
            .build()
            .unwrap();
        let state = engine.state();
        let names = |zone: Zone| -> Vec<String> {
            state
                .zone(zone)
                .iter()
                .filter_map(|id| state.object(*id))
                .map(|o| o.card().name.clone())
                .collect()
        };
        assert_eq!(
            names(Zone::Hand(PlayerId(0))),
            ["Grizzly Bears", "Llanowar Elf"]
        );
        assert_eq!(names(Zone::Graveyard(PlayerId(0))), ["Llanowar Elf"]);
        assert_eq!(names(Zone::Battlefield), ["Grizzly Bears", "Llanowar Elf"]);
        // Library lists are top first; the top is the last element of the zone.
        assert_eq!(
            names(Zone::Library(PlayerId(1))),
            ["Llanowar Elf", "Llanowar Elf", "Grizzly Bears"]
        );
        assert_eq!(names(Zone::Library(PlayerId(0))).len(), FILLER_LIBRARY);
    }

    #[test]
    fn corpus_cards_are_placed_by_name() {
        let engine = Scenario::new(2)
            .hand_named(0, ["Lightning Bolt", "grizzly bears"])
            .battlefield_named(0, ["Forest", "Llanowar Elves"])
            .graveyard_named(1, ["Fire // Ice"])
            .library_named(1, ["Opt", "Brainstorm"])
            .build()
            .unwrap();
        let state = engine.state();
        let names = |zone: Zone| -> Vec<String> {
            state
                .zone(zone)
                .iter()
                .filter_map(|id| state.object(*id))
                .map(|o| o.card().name.clone())
                .collect()
        };
        assert_eq!(
            names(Zone::Hand(PlayerId(0))),
            ["Lightning Bolt", "Grizzly Bears"]
        );
        assert_eq!(names(Zone::Battlefield), ["Forest", "Llanowar Elves"]);
        assert_eq!(names(Zone::Graveyard(PlayerId(1))), ["Fire // Ice"]);
        assert_eq!(
            names(Zone::Library(PlayerId(1))),
            ["Brainstorm", "Opt"],
            "the top card is first in the list and last in the zone"
        );
    }

    #[rstest]
    #[case(2)]
    #[case(4)]
    fn a_second_battlefield_call_for_a_seat_adds_to_its_permanents(#[case] seats: usize) {
        let engine = Scenario::new(seats)
            .battlefield(0, [ready(bear())])
            .battlefield(1, [ready(elf())])
            .battlefield(0, [tapped(elf())])
            .battlefield_named(0, ["Forest"])
            .build()
            .unwrap();
        let state = engine.state();
        let held = |seat: usize| -> Vec<(String, bool)> {
            state
                .zone(Zone::Battlefield)
                .iter()
                .filter_map(|id| state.object(*id))
                .filter(|o| o.controller() == PlayerId::from_index(seat))
                .map(|o| {
                    (
                        o.card().name.clone(),
                        o.permanent()
                            .is_some_and(mtg_engine::object::PermanentState::tapped),
                    )
                })
                .collect()
        };
        assert_eq!(
            held(0),
            [
                ("Grizzly Bears".to_owned(), false),
                ("Llanowar Elf".to_owned(), true),
                ("Forest".to_owned(), false)
            ]
        );
        assert_eq!(held(1), [("Llanowar Elf".to_owned(), false)]);
    }

    #[test]
    fn a_name_the_corpus_lacks_is_reported_once_whatever_else_is_asked() {
        let error = Scenario::new(2)
            .hand_named(0, ["Black Lotus", "Ancestral Recall", "Forest"])
            .hand_named(1, ["Mox Pearl"])
            .setup()
            .unwrap_err();
        assert_eq!(
            error,
            ScenarioError::Corpus(CorpusError::UnknownCard("Black Lotus".into()))
        );
    }

    #[test]
    fn preset_flags_become_permanent_state() {
        let engine = Scenario::new(2)
            .battlefield(0, [tapped(bear()), sick(bear()), damaged(bear(), 1)])
            .build()
            .unwrap();
        let state = engine.state();
        let perms: Vec<_> = state
            .zone(Zone::Battlefield)
            .iter()
            .filter_map(|id| state.object(*id)?.permanent())
            .collect();
        assert!(perms[0].tapped() && !perms[0].summoning_sick());
        assert!(perms[1].summoning_sick() && !perms[1].tapped());
        assert_eq!(perms[2].damage(), 1);
    }

    #[test]
    fn a_seat_can_start_with_keywords() {
        let engine = Scenario::new(3)
            .player_keywords(1, [Keyword::Hexproof])
            .build()
            .unwrap();
        let state = engine.state();
        let held: Vec<usize> = (0..3)
            .map(|seat| {
                state
                    .player(PlayerId::from_index(seat))
                    .unwrap()
                    .keywords()
                    .len()
            })
            .collect();
        assert_eq!(held, [0, 1, 0]);
        assert_eq!(
            Scenario::new(2)
                .player_keywords(4, [Keyword::Hexproof])
                .setup()
                .unwrap_err(),
            ScenarioError::NoSuchPlayer(4)
        );
    }

    #[test]
    fn unknown_players_are_reported() {
        let err = Scenario::new(2).hand(5, [bear()]).setup().unwrap_err();
        assert_eq!(err, ScenarioError::NoSuchPlayer(5));
    }

    #[rstest]
    #[case(1, 0)]
    #[case(3, 1)]
    #[case(7, 2)]
    fn scenario_starts_at_the_requested_turn_and_step(#[case] turn: u32, #[case] active: usize) {
        let engine = Scenario::new(3)
            .at(turn, active, Step::Main2)
            .build()
            .unwrap();
        assert_eq!(engine.state().turn().number(), turn);
        assert_eq!(engine.state().turn().active(), PlayerId::from_index(active));
        assert_eq!(engine.state().turn().step(), Step::Main2);
    }
}
