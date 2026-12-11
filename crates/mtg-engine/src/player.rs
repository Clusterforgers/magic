//! Per-player state: life, status, mana pool and mulligan progress.

use std::collections::BTreeMap;

use mtg_cards::keyword::Keyword;
use mtg_cards::value::CounterKind;
use mtg_core::ids::PlayerId;
use serde::{Deserialize, Serialize};

use crate::mana::ManaPool;

/// Why a player lost the game.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
pub enum LossReason {
    /// Life total of 0 or less (CR 704.5a).
    ZeroLife,
    /// Attempted to draw from an empty library (CR 704.5b).
    EmptyLibrary,
    /// Ten or more poison counters (CR 704.5c).
    Poison,
    /// The player gave up (CR 104.3a).
    Conceded,
    /// A reason in words: a format's own condition, such as commander damage, or an opponent who won by an effect.
    Format(String),
    /// Another player reached the life total that wins the game, a house rule.
    OpponentReachedLife,
    /// Dealt 21 or more combat damage by one commander (CR 903.10a).
    CommanderDamage,
    /// The seat's leader lost, a campaign rule: a boss's minion falls with the boss ([`crate::schemes`]).
    LeaderFell,
}

/// Whether a player is still in the game.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub enum PlayerStatus {
    /// Still playing.
    InGame,
    /// Eliminated.
    Lost(LossReason),
}

/// Progress of one player through the opening-hand procedure.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
pub enum MulliganStatus {
    /// A new hand must be dealt.
    NeedsHand,
    /// Waiting for the keep-or-mulligan decision.
    Deciding,
    /// Chose to mulligan; waiting for the rest of the table to decide.
    Mulliganing,
    /// Kept; this many cards still go to the bottom.
    Bottoming(usize),
    /// Kept; the cards that may begin the game on the battlefield are still to be put there.
    Opening,
    /// Kept after a mulligan in a style that scries; the top card of the library is looked at before the hand is final.
    Scrying,
    /// Hand is final.
    Kept,
}

/// A player seat.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct Player {
    pub(crate) id: PlayerId,
    pub(crate) life: i32,
    pub(crate) status: PlayerStatus,
    pub(crate) mana: ManaPool,
    pub(crate) failed_draws: u32,
    pub(crate) mulligans: u32,
    pub(crate) mulligan: MulliganStatus,
    pub(crate) keywords: Vec<Keyword>,
    pub(crate) counters: BTreeMap<CounterKind, u32>,
    /// Cards still to exile from the hand for a card that began the game on the battlefield (Gemstone Caverns).
    pub(crate) opening_exile: u32,
    /// The emblem the player gets on becoming a Spirit; `None` for a player who loses at 0 life as usual.
    pub(crate) spirit_form: Option<std::sync::Arc<mtg_cards::CardDefinition>>,
    /// Whether the player is a Spirit ([`crate::spirits`]).
    pub(crate) spirit: bool,
    /// A boss seat's phases, in the order they begin ([`crate::phases`]).
    pub(crate) phases: Vec<crate::phases::BossPhase>,
    /// How many of them have begun.
    pub(crate) phase: u8,
    /// A boss seat's scheme deck, in the order its schemes are set in motion ([`crate::schemes`]).
    pub(crate) schemes: Vec<std::sync::Arc<mtg_cards::CardDefinition>>,
    /// How many schemes it has set in motion.
    pub(crate) schemes_set: u32,
    /// The emblem of the scheme in motion.
    pub(crate) scheme: Option<mtg_core::ids::ObjectId>,
    /// Every how many of its turns a scheme is set in motion; 0 and 1 both mean each turn.
    pub(crate) scheme_every: u32,
    /// The seat whose loss makes this one lose too: a boss's minion ([`crate::schemes::leaders_fall`]).
    pub(crate) leader: Option<PlayerId>,
    /// The names of the cards it started with held in its command zone (a boss's commander card).
    pub(crate) held: Vec<String>,
    /// A reworked boss seat's public sheet ([`crate::boss_sheet`]).
    pub(crate) sheet: crate::boss_sheet::SheetSlot,
    /// How a Delves boss seat weighs the heroes' threat ([`crate::spotlight`]).
    pub(crate) personality: crate::spotlight::PersonalitySlot,
    /// How a Delves boss seat spreads its pressure over two standing heroes, when not the default ([`crate::spotlight`]).
    pub(crate) duo: crate::spotlight::DuoSlot,
}

impl Player {
    pub(crate) fn new(
        id: PlayerId,
        life: i32,
        mulligan: MulliganStatus,
        keywords: Vec<Keyword>,
    ) -> Self {
        Player {
            id,
            life,
            status: PlayerStatus::InGame,
            mana: ManaPool::default(),
            failed_draws: 0,
            mulligans: 0,
            mulligan,
            keywords,
            counters: BTreeMap::new(),
            opening_exile: 0,
            spirit_form: None,
            spirit: false,
            phases: Vec::new(),
            phase: 0,
            schemes: Vec::new(),
            schemes_set: 0,
            scheme: None,
            scheme_every: 1,
            leader: None,
            held: Vec::new(),
            sheet: crate::boss_sheet::SheetSlot::default(),
            personality: crate::spotlight::PersonalitySlot::default(),
            duo: crate::spotlight::DuoSlot::default(),
        }
    }

    /// The seat id.
    pub const fn id(&self) -> PlayerId {
        self.id
    }

    /// Current life total.
    pub const fn life(&self) -> i32 {
        self.life
    }

    /// Whether the player is in the game or has lost.
    pub const fn status(&self) -> &PlayerStatus {
        &self.status
    }

    /// How many boss phases the player has, and how many of them have begun.
    pub fn phases(&self) -> (usize, usize) {
        (self.phases.len(), usize::from(self.phase))
    }

    /// The names of the cards the player started with held in its command zone, which only an effect casts.
    pub fn held(&self) -> impl Iterator<Item = &str> {
        self.held.iter().map(String::as_str)
    }

    /// A reworked boss seat's public sheet: its innate, modifier, relics and the words of its phases.
    pub fn boss_sheet(&self) -> Option<&crate::boss_sheet::BossSheet> {
        self.sheet.0.as_deref()
    }

    /// How the seat weighs the heroes' threat when it is a Delves boss.
    pub fn personality(&self) -> mtg_core::personality::Personality {
        self.personality.0
    }

    /// How the seat spreads its pressure over two standing heroes as a Delves boss, when not the default.
    pub fn duo(&self) -> Option<crate::spotlight::Duo> {
        self.duo.0
    }

    /// The player's boss phases, in the order they begin.
    pub fn boss_phases(&self) -> &[crate::phases::BossPhase] {
        &self.phases
    }

    /// The names of the player's boss phases, in order.
    pub fn phase_names(&self) -> impl Iterator<Item = &str> {
        self.phases.iter().map(|phase| phase.emblem.name.as_str())
    }

    /// The player's scheme in motion and its Omen (the scheme set in motion next), by name; `None` without a scheme
    /// deck.
    pub fn schemes(&self) -> Option<(Option<&str>, &str)> {
        let deck = &self.schemes;
        let len = u32::try_from(deck.len()).ok().filter(|n| *n > 0)?;
        let at = |n: u32| {
            deck.get(usize::try_from(n % len).unwrap_or(0))
                .map(|c| c.name.as_str())
        };
        let current = self
            .scheme
            .and_then(|_| self.schemes_set.checked_sub(1))
            .and_then(at);
        Some((current, at(self.schemes_set)?))
    }

    /// The seat whose loss makes this one lose too.
    pub const fn leader(&self) -> Option<PlayerId> {
        self.leader
    }

    /// Whether the player is a Spirit: at 0 life, kept in the game by a living teammate.
    pub const fn is_spirit(&self) -> bool {
        self.spirit
    }

    /// Whether the player is still in the game.
    pub const fn is_in_game(&self) -> bool {
        matches!(self.status, PlayerStatus::InGame)
    }

    /// Mana currently floating.
    pub const fn mana(&self) -> &ManaPool {
        &self.mana
    }

    /// Mulligans taken so far.
    pub const fn mulligans(&self) -> u32 {
        self.mulligans
    }

    /// Opening-hand progress.
    pub const fn mulligan_status(&self) -> MulliganStatus {
        self.mulligan
    }

    /// The counters on the player, by kind in a fixed order; a kind they have none of is not listed.
    pub fn counters(&self) -> impl Iterator<Item = (&CounterKind, u32)> {
        self.counters.iter().map(|(kind, count)| (kind, *count))
    }

    /// How many counters of `kind` are on the player.
    pub fn counters_of(&self, kind: &CounterKind) -> u32 {
        self.counters.get(kind).copied().unwrap_or(0)
    }

    /// The keywords the player's setup gives them (hexproof, CR 702.11d); `keywords::player_keywords` is the reader.
    pub fn keywords(&self) -> &[Keyword] {
        &self.keywords
    }
}
