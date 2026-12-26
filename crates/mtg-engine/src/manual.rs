//! Manual actions: what a seat does by hand for a card the engine does not run, as the same events the
//! effects produce.
//!
//! `PriorityAction::Manual` and `Engine::manual` carry a [`ManualAction`]. A seat in the game may take one at any time; it is
//! checked here against the state, answered with the `Event::ManualAction` that names the seat and the action and the
//! events of the change (a `ZoneChanged`, a `CountersChanged`, a `TokenCreated`, a `LifeLost`), and committed like the
//! events of any effect, so replacement effects, triggers and state-based actions follow it as they follow a spell.

use std::sync::Arc;

use mtg_cards::CardDefinition;
use mtg_cards::ability::Ability;
use mtg_cards::assemble::token_definition;
use mtg_cards::card::TokenSpec;
use mtg_cards::keyword::Keyword;
use mtg_cards::value::CounterKind;
use mtg_core::card::{CardType, Subtype};
use mtg_core::color::Color;
use mtg_core::ids::{ObjectId, PlayerId};
use mtg_core::mana::ManaType;
use serde::{Deserialize, Serialize};
use thiserror::Error;

use crate::attach;
use crate::battle;
use crate::caps::caps;
use crate::choose::Target;
use crate::combat::DamageTarget;
use crate::counters::CountersChanged;
use crate::events::{Event, ZoneCause};
use crate::format::ExtraZone;
use crate::loyalty;
use crate::manual_grant::ManualKeyword;
use crate::object::{GameObject, ObjectKind, ObjectRef, PermanentState};
use crate::rules::{cant_draw, cant_gain_life, cant_lose_life};
use crate::saga;
use crate::state::GameState;
use crate::steps::draw;
use crate::tokens::TokenCreated;
use crate::zones::Zone;

/// Most cards one action moves or draws.
pub const MAX_CARDS: u32 = 10;
/// Most tokens one action creates.
pub const MAX_TOKENS: u32 = 10;
/// Most counters one action puts on or takes off.
pub const MAX_COUNTERS: i32 = 99;
/// Most life one action gains or loses.
pub const MAX_LIFE: i32 = 1000;
/// Most characters of a custom token's name.
pub const MAX_NAME_CHARS: usize = 40;
/// Most characters of a subtype or of the name of a kind of counter.
pub const MAX_WORD_CHARS: usize = 24;
/// Most subtypes of a custom token.
pub const MAX_SUBTYPES: usize = 6;
/// Largest power or toughness of a custom token.
pub const MAX_STAT: i32 = 99;
/// Most damage one action deals.
pub const MAX_DAMAGE: u32 = 99;
/// Most mana one action adds.
pub const MAX_MANA: u32 = 20;
/// Most characters of a note on a card.
pub const MAX_NOTE_CHARS: usize = 80;
/// Fewest faces of a die rolled by hand.
pub const MIN_SIDES: u32 = 2;
/// Most faces of a die rolled by hand.
pub const MAX_SIDES: u32 = 100;

/// Where a card goes: a zone of its owner, or the shared battlefield or exile.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
pub enum ManualZone {
    /// The battlefield, under its owner's control.
    Battlefield,
    /// Its owner's hand.
    Hand,
    /// Its owner's graveyard.
    Graveyard,
    /// Exile.
    Exile,
    /// The top of its owner's library.
    LibraryTop,
    /// The bottom of its owner's library.
    LibraryBottom,
    /// Its owner's command zone, in a game that has one.
    Command,
}

impl ManualZone {
    /// The zone this names for a card of `owner`.
    pub const fn zone(self, owner: PlayerId) -> Zone {
        match self {
            ManualZone::Battlefield => Zone::Battlefield,
            ManualZone::Hand => Zone::Hand(owner),
            ManualZone::Graveyard => Zone::Graveyard(owner),
            ManualZone::Exile => Zone::Exile,
            ManualZone::LibraryTop | ManualZone::LibraryBottom => Zone::Library(owner),
            ManualZone::Command => Zone::Command(owner),
        }
    }
}

/// Which card a seat shows to every seat.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
pub enum ManualReveal {
    /// A card of the seat's hand.
    Hand {
        /// The card.
        object: ObjectId,
    },
    /// The top card of the seat's library.
    Top {},
}

/// What a seat rolls by hand.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
pub enum ManualRoll {
    /// A coin: the result is 1 for heads and 2 for tails.
    Coin {},
    /// A die with 2 to 100 faces: the result is a face from 1 to `sides`.
    Die {
        /// How many faces.
        sides: u32,
    },
}

/// A token from the list of the common ones; the first three are the predefined tokens of `cards/tokens`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
pub enum CommonToken {
    /// A Treasure artifact.
    Treasure,
    /// A Clue artifact.
    Clue,
    /// A Food artifact.
    Food,
    /// A white 1/1 Soldier creature.
    Soldier,
    /// A black 2/2 Zombie creature.
    Zombie,
    /// A red 1/1 Goblin creature.
    Goblin,
    /// A white 1/1 Spirit creature with flying.
    Spirit,
    /// A green 1/1 Saproling creature.
    Saproling,
    /// A green 3/3 Beast creature.
    Beast,
    /// A colorless 1/1 Thopter artifact creature with flying.
    Thopter,
    /// A colorless 1/1 Servo artifact creature.
    Servo,
    /// A white 1/1 Human creature.
    Human,
    /// A green 1/1 Insect creature.
    Insect,
    /// A green 1/1 Squirrel creature.
    Squirrel,
    /// A green 2/2 Wolf creature.
    Wolf,
    /// A white 1/1 Bird creature with flying.
    Bird,
    /// A red 4/4 Dragon creature with flying.
    Dragon,
    /// A white 4/4 Angel creature with flying.
    Angel,
}

impl CommonToken {
    /// Every token of the list, in the order a menu shows them.
    pub const ALL: [CommonToken; 18] = [
        CommonToken::Treasure,
        CommonToken::Clue,
        CommonToken::Food,
        CommonToken::Soldier,
        CommonToken::Zombie,
        CommonToken::Goblin,
        CommonToken::Spirit,
        CommonToken::Saproling,
        CommonToken::Beast,
        CommonToken::Thopter,
        CommonToken::Servo,
        CommonToken::Human,
        CommonToken::Insect,
        CommonToken::Squirrel,
        CommonToken::Wolf,
        CommonToken::Bird,
        CommonToken::Dragon,
        CommonToken::Angel,
    ];

    /// What the token is, or `None` when a predefined token's file is missing.
    fn spec(self) -> Option<TokenSpec> {
        let predefined = |id: &str| {
            mtg_cards::builtin::library()
                .ok()
                .and_then(|library| library.token(id))
                .map(|file| file.token.clone())
        };
        let creature = |name: &str, colors: &[Color], stats: (i32, i32), flying: bool| TokenSpec {
            name: name.to_owned(),
            colors: colors.to_vec(),
            supertypes: Vec::new(),
            types: vec![CardType::Creature],
            subtypes: vec![Subtype(name.to_owned())],
            power: Some(stats.0),
            toughness: Some(stats.1),
            abilities: if flying {
                vec![Ability::Keyword(Keyword::Flying)]
            } else {
                Vec::new()
            },
            mana_cost: None,
        };
        let artifact_creature = |name: &str, flying: bool| TokenSpec {
            types: vec![CardType::Artifact, CardType::Creature],
            ..creature(name, &[], (1, 1), flying)
        };
        Some(match self {
            CommonToken::Treasure => predefined("treasure")?,
            CommonToken::Clue => predefined("clue")?,
            CommonToken::Food => predefined("food")?,
            CommonToken::Soldier => creature("Soldier", &[Color::White], (1, 1), false),
            CommonToken::Zombie => creature("Zombie", &[Color::Black], (2, 2), false),
            CommonToken::Goblin => creature("Goblin", &[Color::Red], (1, 1), false),
            CommonToken::Spirit => creature("Spirit", &[Color::White], (1, 1), true),
            CommonToken::Saproling => creature("Saproling", &[Color::Green], (1, 1), false),
            CommonToken::Beast => creature("Beast", &[Color::Green], (3, 3), false),
            CommonToken::Thopter => artifact_creature("Thopter", true),
            CommonToken::Servo => artifact_creature("Servo", false),
            CommonToken::Human => creature("Human", &[Color::White], (1, 1), false),
            CommonToken::Insect => creature("Insect", &[Color::Green], (1, 1), false),
            CommonToken::Squirrel => creature("Squirrel", &[Color::Green], (1, 1), false),
            CommonToken::Wolf => creature("Wolf", &[Color::Green], (2, 2), false),
            CommonToken::Bird => creature("Bird", &[Color::White], (1, 1), true),
            CommonToken::Dragon => creature("Dragon", &[Color::Red], (4, 4), true),
            CommonToken::Angel => creature("Angel", &[Color::White], (4, 4), true),
        })
    }
}

/// A token the acting seat describes: a name, colours, types, subtypes, keywords and, for a creature, power and toughness.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
pub struct CustomToken {
    /// What it is called.
    pub name: String,
    /// Its colours.
    pub colors: Vec<Color>,
    /// Its card types: creature, artifact, enchantment or land.
    pub types: Vec<CardType>,
    /// Its subtypes.
    pub subtypes: Vec<String>,
    /// Its power, which a creature has and nothing else may.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub power: Option<i32>,
    /// Its toughness, which a creature has and nothing else may.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub toughness: Option<i32>,
    /// Its keyword abilities, which the token carries the way a token a card makes does.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    #[cfg_attr(feature = "ts", ts(as = "Option<Vec<ManualKeyword>>", optional))]
    pub keywords: Vec<ManualKeyword>,
}

impl CustomToken {
    /// What the token is, or why the description cannot be a token.
    fn spec(&self) -> Result<TokenSpec, ManualRefusal> {
        let bad = ManualRefusal::BadToken;
        let name = self.name.trim();
        if name.is_empty()
            || name.chars().count() > MAX_NAME_CHARS
            || name.chars().any(char::is_control)
        {
            return Err(bad("a name of 1 to 40 characters"));
        }
        let allowed = |ty: &CardType| {
            matches!(
                ty,
                CardType::Creature | CardType::Artifact | CardType::Enchantment | CardType::Land
            )
        };
        if self.types.is_empty() || !self.types.iter().all(allowed) {
            return Err(bad("creature, artifact, enchantment or land as its types"));
        }
        if self.typed_subtypes().len() > MAX_SUBTYPES
            || self.subtypes.iter().any(|word| {
                let word = word.trim();
                word.is_empty()
                    || word.chars().count() > MAX_WORD_CHARS
                    || !word
                        .chars()
                        .all(|c| c.is_alphabetic() || matches!(c, ' ' | '-' | '\''))
            })
        {
            return Err(bad("up to 6 subtypes of letters"));
        }
        let creature = self.types.contains(&CardType::Creature);
        let stats = match (creature, self.power.zip(self.toughness)) {
            (true, Some((power, toughness)))
                if (0..=MAX_STAT).contains(&power) && (0..=MAX_STAT).contains(&toughness) =>
            {
                Some((power, toughness))
            }
            (false, None) if self.power.is_none() && self.toughness.is_none() => None,
            _ => return Err(bad("power and toughness from 0 to 99 on a creature only")),
        };
        let mut colors = self.colors.clone();
        colors.sort_unstable();
        colors.dedup();
        let mut types = self.types.clone();
        types.sort_unstable();
        types.dedup();
        Ok(TokenSpec {
            name: name.to_owned(),
            colors,
            supertypes: Vec::new(),
            types,
            subtypes: self.typed_subtypes(),
            power: stats.map(|(power, _)| power),
            toughness: stats.map(|(_, toughness)| toughness),
            abilities: self.abilities(),
            mana_cost: None,
        })
    }
}

impl CustomToken {
    /// The keyword abilities in the order of the list, without repeats.
    fn abilities(&self) -> Vec<Ability> {
        ManualKeyword::ALL
            .into_iter()
            .filter(|keyword| self.keywords.contains(keyword))
            .map(|keyword| Ability::Keyword(keyword.keyword()))
            .collect()
    }

    /// The typed subtypes as the engine spells them: split on whitespace, capitalised (also after a hyphen or
    /// apostrophe), without repeats.
    fn typed_subtypes(&self) -> Vec<Subtype> {
        let mut out: Vec<Subtype> = Vec::new();
        for word in self
            .subtypes
            .iter()
            .flat_map(|typed| typed.split_whitespace())
        {
            let mut capital = true;
            let mut spelled = String::new();
            for c in word.chars() {
                if capital {
                    spelled.extend(c.to_uppercase());
                } else {
                    spelled.extend(c.to_lowercase());
                }
                capital = matches!(c, '-' | '\'');
            }
            let subtype = Subtype(spelled);
            if !out.contains(&subtype) {
                out.push(subtype);
            }
        }
        out
    }
}

/// The token a manual action creates.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
pub enum ManualToken {
    /// One of the common tokens.
    Common(CommonToken),
    /// A token the seat describes.
    Custom(Box<CustomToken>),
    /// A token one of the seat's cards makes, with all its abilities (`manual_tokens::card_tokens`).
    Card {
        /// The name of a card the seat owns.
        card: String,
        /// Its place among the tokens that card makes.
        index: u32,
    },
}

/// What a seat does by hand, as at a real table: any seat carries out the effect of a card on any seat's cards and on any
/// seat in the game. A card in another seat's hand or in a library is never named, and discards, reveals, notes,
/// sacrifices, library looks, draws, tokens and mana are the acting seat's own.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
pub enum ManualAction {
    /// Move any seat's card or token from the battlefield, a graveyard, exile, the command zone or the acting seat's hand
    /// to a zone of its owner. A token that leaves the battlefield ceases to exist.
    Move {
        /// The object.
        object: ObjectId,
        /// Where it goes.
        to: ManualZone,
    },
    /// Move the top cards of a library, the top card first, to its owner's hand, graveyard, exile or the bottom of the
    /// library.
    MoveTop {
        /// How many cards, 1 to 10.
        count: u32,
        /// Where they go.
        to: ManualZone,
        /// Whose library; the acting seat's when left out.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        #[cfg_attr(feature = "ts", ts(optional))]
        library: Option<PlayerId>,
    },
    /// Put counters on a permanent (a positive `delta`) or take them off (a negative one).
    Counters {
        /// The permanent.
        object: ObjectId,
        /// The kind of counter.
        counter: CounterKind,
        /// How many, from -99 to 99 and not 0.
        delta: i32,
    },
    /// Put counters on a seat in the game (poison, energy, experience) or take them off.
    PlayerCounters {
        /// The seat.
        player: PlayerId,
        /// The kind of counter.
        counter: CounterKind,
        /// How many, from -99 to 99 and not 0.
        delta: i32,
    },
    /// A seat in the game gains (a positive `delta`) or loses life.
    Life {
        /// The seat.
        player: PlayerId,
        /// How much, from -1000 to 1000 and not 0.
        delta: i32,
    },
    /// Create tokens under the seat's control.
    CreateToken {
        /// What they are.
        token: ManualToken,
        /// How many, 1 to 10.
        count: u32,
    },
    /// Create tokens under the seat's control that are copies of a permanent on the battlefield (CR 707.2).
    CopyToken {
        /// The permanent copied, of any seat.
        object: ObjectId,
        /// How many, 1 to 10.
        count: u32,
    },
    /// Tap an untapped permanent.
    Tap {
        /// The permanent.
        object: ObjectId,
    },
    /// Untap a tapped permanent.
    Untap {
        /// The permanent.
        object: ObjectId,
    },
    /// The seat draws cards.
    Draw {
        /// How many, 1 to 10.
        count: u32,
    },
    /// The seat discards a card from its hand.
    Discard {
        /// The card.
        object: ObjectId,
    },
    /// Attach an Aura, Equipment or Fortification on the battlefield to a permanent.
    Attach {
        /// The attachment.
        object: ObjectId,
        /// The permanent it is attached to.
        to: ObjectId,
    },
    /// Take an Aura, Equipment or Fortification on the battlefield off what it is attached to.
    Unattach {
        /// The attachment.
        object: ObjectId,
    },
    /// A card deals damage to a player or to a creature, planeswalker or battle, as its ability would.
    Damage {
        /// The card that deals it, in a zone every seat sees.
        source: ObjectId,
        /// Who or what is dealt it.
        target: DamageTarget,
        /// How much, 1 to 99.
        amount: u32,
    },
    /// Add mana to the seat's pool, until the step ends.
    AddMana {
        /// The kind of mana.
        mana: ManaType,
        /// How much, 1 to 20.
        count: u32,
    },
    /// A creature on the battlefield gets +power/+toughness until end of turn.
    Pump {
        /// The creature.
        object: ObjectId,
        /// Power change, from -99 to 99.
        power: i32,
        /// Toughness change, from -99 to 99.
        toughness: i32,
    },
    /// A transforming double-faced permanent on the battlefield is turned over to its other face.
    Transform {
        /// The permanent.
        object: ObjectId,
    },
    /// A double-faced card in a zone the seat sees into, not on the battlefield, is put onto it with its back face up.
    MoveBack {
        /// The card.
        object: ObjectId,
    },
    /// A creature of the seat may attack this turn as though it did not have defender.
    AttackDespiteDefender {
        /// The creature.
        object: ObjectId,
    },
    /// A creature of the seat can block extra creatures this turn.
    BlockAdditional {
        /// The creature.
        object: ObjectId,
        /// How many more creatures, 1 to 99.
        count: u32,
    },
    /// The seat looks at the top cards of its library, all of a shorter one; only it learns them.
    LookTop {
        /// How many, 1 to 10.
        count: u32,
    },
    /// The seat puts the top cards of its library, all of which it looked at, back: some on top in a new order, some
    /// on the bottom, some into its graveyard. Together the lists are the top cards, each read from the top down.
    ArrangeTop {
        /// The cards that stay on top, the next card drawn first.
        top: Vec<ObjectId>,
        /// The cards put on the bottom, the last of them the bottom card.
        bottom: Vec<ObjectId>,
        /// The cards put into the graveyard.
        graveyard: Vec<ObjectId>,
    },
    /// The seat shuffles its library.
    Shuffle {},
    /// The seat shows a card of its hand or its top card to every seat, which identify it until it leaves the place it
    /// was shown in (a library that is shuffled hides it too).
    Reveal {
        /// The card.
        what: ManualReveal,
    },
    /// The seat puts a short note on a card in a zone every seat sees into, or clears the note with an empty text.
    Note {
        /// The card, which the seat owns or controls.
        object: ObjectId,
        /// The text, up to 80 characters on one line.
        text: String,
    },
    /// The seat flips a coin or rolls a die: the engine draws the result from the game's random stream and tells
    /// every seat.
    Roll {
        /// A coin or a die.
        kind: ManualRoll,
    },
    /// The seat looks through its whole library; only it learns the cards, until the library is shuffled.
    Search {},
    /// The seat puts a card of its library that it looked at into its hand, then shuffles the library.
    Tutor {
        /// The card.
        object: ObjectId,
    },
    /// A permanent the seat controls stops being summoning sick: it may attack and pay `{T}` costs this turn.
    RemoveSickness {
        /// The permanent.
        object: ObjectId,
    },
    /// The seat sacrifices a permanent it controls.
    Sacrifice {
        /// The permanent.
        object: ObjectId,
    },
    /// Give a permanent a keyword the engine applies or a line of text, until end of turn or for good.
    GrantAbility {
        /// The permanent, whoever controls it.
        object: ObjectId,
        /// What it gets.
        grant: crate::manual_grant::ManualGrant,
        /// Whether it ends with the turn; otherwise it lasts as long as the permanent stays.
        until_end_of_turn: bool,
    },
    /// A seat gains control of a permanent on the battlefield that another seat controls, or a card in a graveyard or in
    /// exile is put onto the battlefield under that seat's control.
    GiveControl {
        /// The permanent or card.
        object: ObjectId,
        /// The seat that gains control, the acting seat or another.
        to: PlayerId,
    },
}

/// Why a manual action is refused.
#[derive(Debug, Clone, PartialEq, Eq, Error)]
pub enum ManualRefusal {
    /// The object is not in the game, or is an ability.
    #[error("{0:?} is not a card or permanent in the game")]
    Unknown(ObjectId),
    /// The action works only on what the seat owns or controls: a discard, a reveal, a note, a sacrifice.
    #[error("a seat does this only to what it owns or controls")]
    NotYours,
    /// The object is in another seat's hand, in a library or face down where the seat may not look.
    #[error("{0:?} is in a place the seat cannot look into")]
    Hidden(ObjectId),
    /// The object is in a zone this action does not work on.
    #[error("{object:?} is in {zone:?}, where this action does not apply")]
    WrongZone {
        /// The object.
        object: ObjectId,
        /// Where it is.
        zone: Zone,
    },
    /// The action would change nothing.
    #[error("nothing would change")]
    NoChange,
    /// A number is out of its range.
    #[error("{0} is out of range")]
    OutOfRange(&'static str),
    /// There are fewer counters or cards than the action takes.
    #[error("there are not enough {0}")]
    NotEnough(&'static str),
    /// The destination does not exist in this game, or the card cannot go there.
    #[error("the card cannot go to {0:?}")]
    NoDestination(ManualZone),
    /// A rule in force keeps the seat from doing it.
    #[error("a rule keeps the seat from {0}")]
    Forbidden(&'static str),
    /// The object is not an Aura, Equipment or Fortification, or the host is not a permanent it can be attached to.
    #[error("{0:?} cannot be attached this way")]
    NotAttachable(ObjectId),
    /// A custom token or a kind of counter is not acceptable.
    #[error("a token or counter needs {0}")]
    BadToken(&'static str),
    /// The target is neither a player in the game nor a creature, planeswalker or battle on the battlefield.
    #[error("only a player, creature, planeswalker or battle is dealt damage")]
    NotDamageable,
    /// The object is not a creature on the battlefield.
    #[error("{0:?} is not a creature on the battlefield")]
    NotACreature(ObjectId),
    /// The object is not a transforming double-faced permanent on the battlefield.
    #[error("{0:?} is not a transforming double-faced permanent on the battlefield")]
    NotTransformable(ObjectId),
    /// The card is not a double-faced card outside the battlefield.
    #[error("{0:?} is not a double-faced card outside the battlefield")]
    NotDoubleFaced(ObjectId),
    /// A replacement choice is being made; the action waits until it is answered.
    #[error("a replacement choice is being made; try again once it is answered")]
    Settling,
    /// The game has not begun its first turn.
    #[error("manual actions start with the first turn")]
    NotStarted,
    /// The cards are not the top cards of the seat's library, or it has not looked at all of them.
    #[error("only the top cards of the library the seat looked at are put back")]
    NotLookedAt,
    /// The card is not in the seat's library, or the seat has not looked at it.
    #[error("only a card of the library the seat looked through is put into its hand")]
    NotFound,
    /// The seat named is not in the game.
    #[error("that seat is not in the game")]
    NoSuchSeat,
}

/// Whether `player` may take `action` in `state`, or why not; the check `PriorityAction::Manual` answers to.
pub fn check(
    state: &GameState,
    player: PlayerId,
    action: &ManualAction,
) -> Result<(), ManualRefusal> {
    events(state, player, action).map(drop)
}

/// The events of `action` taken by `player`, who holds priority: the `Event::ManualAction` that names it and the events of
/// the change. Nothing is changed when the action is refused.
pub(crate) fn events(
    state: &GameState,
    player: PlayerId,
    action: &ManualAction,
) -> Result<Vec<Event>, ManualRefusal> {
    let changes = match action {
        ManualAction::Move { object, to } => moves(state, player, *object, *to)?,
        ManualAction::MoveTop { count, to, library } => {
            move_top(state, library.unwrap_or(player), *count, *to)?
        }
        ManualAction::Counters {
            object,
            counter,
            delta,
        } => {
            let held = permanent(state, *object)?;
            let on = Target::Object(held.reference());
            let now = held.permanent().map_or(0, |p| p.counters_of(counter));
            counters(on, counter, *delta, now)?
        }
        ManualAction::PlayerCounters {
            player: who,
            counter,
            delta,
        } => {
            let now = seat_in_game(state, *who)?.counters_of(counter);
            counters(Target::Player(*who), counter, *delta, now)?
        }
        ManualAction::Life { player: who, delta } => {
            seat_in_game(state, *who)?;
            life(state, *who, *delta)?
        }
        ManualAction::CreateToken { token, count } => create_tokens(state, player, token, *count)?,
        ManualAction::CopyToken { object, count } => copy_tokens(state, player, *object, *count)?,
        ManualAction::Tap { object } => tap(state, *object, true)?,
        ManualAction::Untap { object } => tap(state, *object, false)?,
        ManualAction::Draw { count } => draws(state, player, *count)?,
        ManualAction::Discard { object } => discard(state, player, *object)?,
        ManualAction::Attach { object, to } => attach(state, *object, *to)?,
        ManualAction::Unattach { object } => {
            let attachment = attachment(state, *object)?;
            if state.host_of(attachment.id()).is_none() {
                return Err(ManualRefusal::NoChange);
            }
            vec![Event::Unattached { object: *object }]
        }
        ManualAction::Damage {
            source,
            target,
            amount,
        } => crate::manual_effects::damage(state, player, *source, *target, *amount)?,
        ManualAction::AddMana { mana, count } => {
            crate::manual_effects::mana(player, *mana, *count)?
        }
        ManualAction::Pump {
            object,
            power,
            toughness,
        } => crate::manual_effects::pump(state, player, *object, *power, *toughness)?,
        ManualAction::Transform { object } => {
            crate::manual_faces::transform(state, player, *object)?
        }
        ManualAction::MoveBack { object } => {
            crate::manual_faces::move_back(state, player, *object)?
        }
        ManualAction::AttackDespiteDefender { object } => {
            crate::manual_faces::attack_despite_defender(state, player, *object)?
        }
        ManualAction::BlockAdditional { object, count } => {
            crate::manual_faces::block_additional(state, player, *object, *count)?
        }
        ManualAction::LookTop { count } => crate::manual_library::look_top(state, player, *count)?,
        ManualAction::ArrangeTop {
            top,
            bottom,
            graveyard,
        } => crate::manual_library::arrange_top(state, player, top, bottom, graveyard)?,
        ManualAction::Shuffle {} => crate::manual_library::shuffle(state, player),
        ManualAction::Reveal { what } => crate::manual_show::reveal(state, player, *what)?,
        ManualAction::Note { object, text } => {
            crate::manual_show::note(state, player, *object, text)?
        }
        ManualAction::Roll { kind } => crate::manual_roll::roll(state, player, *kind)?,
        ManualAction::GrantAbility {
            object,
            grant,
            until_end_of_turn,
        } => crate::manual_grant::grant(state, player, *object, grant, *until_end_of_turn)?,
        ManualAction::Search {}
        | ManualAction::Tutor { .. }
        | ManualAction::RemoveSickness { .. }
        | ManualAction::Sacrifice { .. }
        | ManualAction::GiveControl { .. } => crate::manual_control::events(state, player, action)?,
    };
    let mut events = Vec::with_capacity(changes.len() + 1);
    events.push(Event::ManualAction {
        player,
        action: Box::new(action.clone()),
    });
    events.extend(changes);
    Ok(events)
}

/// The seat draws `count` cards, 1 to 10, unless a rule keeps it from drawing.
fn draws(state: &GameState, player: PlayerId, count: u32) -> Result<Vec<Event>, ManualRefusal> {
    if !(1..=MAX_CARDS).contains(&count) {
        return Err(ManualRefusal::OutOfRange("the number of cards"));
    }
    if cant_draw(state, player) {
        return Err(ManualRefusal::Forbidden("drawing"));
    }
    Ok(draw(state, player, usize::try_from(count).unwrap_or(0)))
}

/// The seat discards `id`, a card of its hand.
fn discard(state: &GameState, player: PlayerId, id: ObjectId) -> Result<Vec<Event>, ManualRefusal> {
    let card = own(state, player, id)?;
    if card.zone() != Zone::Hand(player) {
        return Err(ManualRefusal::WrongZone {
            object: id,
            zone: card.zone(),
        });
    }
    Ok(vec![Event::CardDiscarded { player, object: id }])
}

/// Taps (`tap`) or untaps the permanent `id`, which must be untapped or tapped now.
fn tap(state: &GameState, id: ObjectId, tap: bool) -> Result<Vec<Event>, ManualRefusal> {
    let held = permanent(state, id)?;
    if held.permanent().is_some_and(PermanentState::tapped) == tap {
        return Err(ManualRefusal::NoChange);
    }
    Ok(vec![if tap {
        Event::PermanentTapped { object: id }
    } else {
        Event::PermanentUntapped { object: id }
    }])
}

/// The object `id` when the seat owns or controls it.
pub(crate) fn own(
    state: &GameState,
    player: PlayerId,
    id: ObjectId,
) -> Result<&GameObject, ManualRefusal> {
    let object = state
        .object(id)
        .filter(|object| object.kind() != ObjectKind::Ability)
        .ok_or(ManualRefusal::Unknown(id))?;
    if object.owner() == player || object.controller() == player {
        Ok(object)
    } else {
        Err(ManualRefusal::NotYours)
    }
}

/// The permanent `id`, whoever controls it.
pub(crate) fn permanent(state: &GameState, id: ObjectId) -> Result<&GameObject, ManualRefusal> {
    let object = state
        .object(id)
        .filter(|object| object.kind() != ObjectKind::Ability)
        .ok_or(ManualRefusal::Unknown(id))?;
    if object.zone() == Zone::Battlefield {
        Ok(object)
    } else {
        Err(ManualRefusal::WrongZone {
            object: id,
            zone: object.zone(),
        })
    }
}

/// The object `id`, a card, token or permanent of any seat, when it lies where the seat may name it: not in another
/// seat's hand (unless shown to all), not in a library of another seat and not face down in a zone where the seat may
/// not look at it. A face-down permanent on the battlefield is named; what it is stays hidden until it turns up.
pub(crate) fn named(
    state: &GameState,
    player: PlayerId,
    id: ObjectId,
) -> Result<&GameObject, ManualRefusal> {
    let object = state
        .object(id)
        .filter(|object| object.kind() != ObjectKind::Ability)
        .ok_or(ManualRefusal::Unknown(id))?;
    let hidden = match object.zone() {
        Zone::Hand(owner) => owner != player && !state.is_shown_to(player, id),
        Zone::Library(owner) => owner != player,
        Zone::Battlefield | Zone::Stack => false,
        _ => !state.may_look_at(player, id),
    };
    if hidden {
        Err(ManualRefusal::Hidden(id))
    } else {
        Ok(object)
    }
}

/// The seat `who` when it is still in the game.
pub(crate) fn seat_in_game(
    state: &GameState,
    who: PlayerId,
) -> Result<&crate::player::Player, ManualRefusal> {
    state
        .player(who)
        .filter(|seat| seat.is_in_game())
        .ok_or(ManualRefusal::NoSuchSeat)
}

pub(crate) fn moves(
    state: &GameState,
    player: PlayerId,
    id: ObjectId,
    to: ManualZone,
) -> Result<Vec<Event>, ManualRefusal> {
    let object = named(state, player, id)?;
    let from = object.zone();
    // A library card is not one the seat can name, and the stack holds spells that resolve or are countered.
    if matches!(from, Zone::Stack | Zone::Library(_)) {
        return Err(ManualRefusal::WrongZone {
            object: id,
            zone: from,
        });
    }
    let owner = object.owner();
    let there = to.zone(owner);
    let has_command_zone = state.format().extra_zones().contains(&ExtraZone::Command);
    if !state.zones.exists(there) || (to == ManualZone::Command && !has_command_zone) {
        return Err(ManualRefusal::NoDestination(to));
    }
    let spell = object.base_types().contains(CardType::Instant)
        || object.base_types().contains(CardType::Sorcery);
    if there == from && !matches!(to, ManualZone::LibraryTop | ManualZone::LibraryBottom) {
        return Err(ManualRefusal::NoChange);
    }
    if to == ManualZone::Battlefield && spell {
        return Err(ManualRefusal::NoDestination(to));
    }
    let mut events = vec![Event::ZoneChanged {
        object: id,
        from,
        to: there,
        cause: ZoneCause::Moved,
    }];
    if to == ManualZone::LibraryBottom && object.kind() != ObjectKind::Token {
        events.push(Event::LibraryBottomed {
            player: owner,
            cards: vec![id],
            random: false,
        });
    }
    if to == ManualZone::Battlefield {
        events.extend(loyalty::entering(state, id));
        events.extend(battle::entering(state, id));
        events.extend(saga::entering(state, id));
    }
    Ok(events)
}

/// The top `count` cards of the library of `player`, any seat in the game, move to `to`.
fn move_top(
    state: &GameState,
    player: PlayerId,
    count: u32,
    to: ManualZone,
) -> Result<Vec<Event>, ManualRefusal> {
    seat_in_game(state, player)?;
    if !(1..=MAX_CARDS).contains(&count) {
        return Err(ManualRefusal::OutOfRange("the number of cards"));
    }
    if !matches!(
        to,
        ManualZone::Hand | ManualZone::Graveyard | ManualZone::Exile | ManualZone::LibraryBottom
    ) {
        return Err(ManualRefusal::NoDestination(to));
    }
    let library = Zone::Library(player);
    let top: Vec<ObjectId> = state
        .zone(library)
        .iter()
        .rev()
        .take(usize::try_from(count).unwrap_or(0))
        .copied()
        .collect();
    if top.len() < usize::try_from(count).unwrap_or(usize::MAX) {
        return Err(ManualRefusal::NotEnough("cards in the library"));
    }
    if to == ManualZone::LibraryBottom {
        return Ok(vec![Event::LibraryBottomed {
            player,
            cards: top,
            random: false,
        }]);
    }
    Ok(top
        .into_iter()
        .map(|object| Event::ZoneChanged {
            object,
            from: library,
            to: to.zone(player),
            cause: ZoneCause::Moved,
        })
        .collect())
}

/// A change of `delta` counters of `kind` on `on`, which holds `now` of them.
fn counters(
    on: Target,
    kind: &CounterKind,
    delta: i32,
    now: u32,
) -> Result<Vec<Event>, ManualRefusal> {
    if delta == 0 || delta.abs() > MAX_COUNTERS {
        return Err(ManualRefusal::OutOfRange("the number of counters"));
    }
    if let CounterKind::Other(name) = kind {
        let name = name.trim();
        if name.is_empty()
            || name.chars().count() > MAX_WORD_CHARS
            || !name
                .chars()
                .all(|c| c.is_alphanumeric() || matches!(c, ' ' | '-' | '+' | '/'))
        {
            return Err(ManualRefusal::BadToken("a name of letters"));
        }
    }
    if delta < 0 && now < delta.unsigned_abs() {
        return Err(ManualRefusal::NotEnough("counters there"));
    }
    Ok(vec![Event::CountersChanged(CountersChanged {
        on,
        counter: kind.clone(),
        delta,
    })])
}

fn life(state: &GameState, who: PlayerId, delta: i32) -> Result<Vec<Event>, ManualRefusal> {
    if delta == 0 || delta.abs() > MAX_LIFE {
        return Err(ManualRefusal::OutOfRange("the life"));
    }
    let amount = delta.unsigned_abs();
    if delta > 0 {
        if cant_gain_life(state, who) {
            return Err(ManualRefusal::Forbidden("gaining life"));
        }
        Ok(vec![Event::LifeGained {
            player: who,
            amount,
        }])
    } else {
        if cant_lose_life(state, who) {
            return Err(ManualRefusal::Forbidden("losing life"));
        }
        Ok(vec![Event::LifeLost {
            player: who,
            amount,
        }])
    }
}

fn create_tokens(
    state: &GameState,
    player: PlayerId,
    token: &ManualToken,
    count: u32,
) -> Result<Vec<Event>, ManualRefusal> {
    if !(1..=MAX_TOKENS).contains(&count) {
        return Err(ManualRefusal::OutOfRange("the number of tokens"));
    }
    let spec = match token {
        ManualToken::Common(common) => common
            .spec()
            .ok_or(ManualRefusal::BadToken("a token of the list"))?,
        ManualToken::Custom(custom) => custom.spec()?,
        ManualToken::Card { card, index } => {
            crate::manual_tokens::card_token(state, player, card, *index)
                .ok_or(ManualRefusal::BadToken("a token one of your cards makes"))?
        }
    };
    let definition = Arc::new(token_definition(&spec, &caps()));
    Ok(made_tokens(
        state,
        player,
        (&definition, false),
        None,
        count,
    ))
}

/// `count` tokens of `definition` for `player`, each followed by the loyalty counters a token planeswalker enters with
/// (CR 306.5b), as an effect that creates one proposes them.
fn made_tokens(
    state: &GameState,
    player: PlayerId,
    (definition, back_up): (&Arc<CardDefinition>, bool),
    copy_of: Option<ObjectRef>,
    count: u32,
) -> Vec<Event> {
    let first = state.next_object().get();
    (0..u64::from(count))
        .flat_map(|made| {
            let object = ObjectId(first + made);
            let mut token = TokenCreated {
                object,
                copy_of,
                back_up,
                controller: player,
                name: String::new(),
                tapped: false,
                attacking: None,
                blocking: None,
                definition: Arc::clone(definition),
            };
            let name = token.shown().name.clone();
            token.name = name;
            let counters: Vec<Event> = crate::r371_token_loyalty::entering(object, token.shown())
                .into_iter()
                .chain(crate::saga::r121_token_entering(object, token.shown()))
                .collect();
            std::iter::once(Event::TokenCreated(token)).chain(counters)
        })
        .collect()
}

fn copy_tokens(
    state: &GameState,
    player: PlayerId,
    object: ObjectId,
    count: u32,
) -> Result<Vec<Event>, ManualRefusal> {
    if !(1..=MAX_TOKENS).contains(&count) {
        return Err(ManualRefusal::OutOfRange("the number of tokens"));
    }
    let original = permanent(state, object)?;
    let (values, back_up) = crate::copies::token_values(state, original.reference(), None)
        .ok_or(ManualRefusal::BadToken("a permanent that can be copied"))?;
    let definition = Arc::new(values);
    Ok(made_tokens(
        state,
        player,
        (&definition, back_up),
        Some(original.reference()),
        count,
    ))
}

/// The attachment `id` on the battlefield, whoever controls it.
fn attachment(state: &GameState, id: ObjectId) -> Result<&GameObject, ManualRefusal> {
    let object = permanent(state, id)?;
    if attach::kind_of(state, id).is_none() {
        return Err(ManualRefusal::NotAttachable(id));
    }
    Ok(object)
}

/// Attaches `id` to `to`, any two permanents of the battlefield.
fn attach(state: &GameState, id: ObjectId, to: ObjectId) -> Result<Vec<Event>, ManualRefusal> {
    attachment(state, id)?;
    permanent(state, to)?;
    if id == to {
        return Err(ManualRefusal::NotAttachable(id));
    }
    if state.host_of(id).is_some_and(|host| host == to) {
        return Err(ManualRefusal::NoChange);
    }
    Ok(vec![Event::Attached { object: id, to }])
}

#[cfg(test)]
mod tests {
    //! Goal: every token of the common list is a real description, a custom token is accepted only as a name, types, subtypes and a size that a token can have, a zone names the zone of the card's owner, and an action keeps the wire form it was given.
    use rstest::rstest;

    use super::*;

    #[test]
    fn every_common_token_is_described() {
        for token in CommonToken::ALL {
            let spec = token.spec().unwrap_or_else(|| panic!("{token:?}"));
            assert!(!spec.name.is_empty() && !spec.types.is_empty(), "{token:?}");
            let creature = spec.types.contains(&CardType::Creature);
            assert_eq!(spec.power.is_some(), creature, "{token:?}");
            assert_eq!(spec.toughness.is_some(), creature, "{token:?}");
        }
        let names: std::collections::BTreeSet<_> = CommonToken::ALL
            .iter()
            .filter_map(|token| token.spec())
            .map(|spec| spec.name)
            .collect();
        assert_eq!(
            names.len(),
            CommonToken::ALL.len(),
            "each is called differently"
        );
    }

    fn custom(
        name: &str,
        types: &[CardType],
        subtypes: &[&str],
        size: Option<(i32, i32)>,
    ) -> CustomToken {
        CustomToken {
            name: name.into(),
            colors: vec![Color::Red, Color::Red, Color::Blue],
            types: types.to_vec(),
            subtypes: subtypes.iter().map(|s| (*s).to_owned()).collect(),
            power: size.map(|(power, _)| power),
            toughness: size.map(|(_, toughness)| toughness),
            keywords: Vec::new(),
        }
    }

    #[rstest]
    #[case::a_creature(custom("Imp", &[CardType::Creature], &["Imp"], Some((1, 2))), true)]
    #[case::a_name_with_spaces_trimmed(custom(" Big Imp ", &[CardType::Creature], &[], Some((0, 0))), true)]
    #[case::an_artifact_creature(custom("Gizmo", &[CardType::Artifact, CardType::Creature], &["Construct"], Some((99, 99))), true)]
    #[case::a_land(custom("Isle", &[CardType::Land], &["Island"], None), true)]
    #[case::an_enchantment(custom("Aura of Calm", &[CardType::Enchantment], &[], None), true)]
    #[case::a_name_of_forty_characters(custom(&"x".repeat(40), &[CardType::Artifact], &[], None), true)]
    #[case::a_name_too_long(custom(&"x".repeat(41), &[CardType::Artifact], &[], None), false)]
    #[case::no_name(custom("", &[CardType::Artifact], &[], None), false)]
    #[case::a_control_character(custom("Im\np", &[CardType::Artifact], &[], None), false)]
    #[case::no_type(custom("Imp", &[], &[], None), false)]
    #[case::a_type_that_is_no_token(custom("Imp", &[CardType::Planeswalker], &[], None), false)]
    #[case::a_creature_with_no_size(custom("Imp", &[CardType::Creature], &[], None), false)]
    #[case::a_land_with_a_size(custom("Isle", &[CardType::Land], &[], Some((1, 1))), false)]
    #[case::a_negative_power(custom("Imp", &[CardType::Creature], &[], Some((-1, 1))), false)]
    #[case::a_huge_toughness(custom("Imp", &[CardType::Creature], &[], Some((1, 100))), false)]
    #[case::a_subtype_with_a_digit(custom("Imp", &[CardType::Creature], &["Imp2"], Some((1, 1))), false)]
    #[case::a_blank_subtype(custom("Imp", &[CardType::Creature], &[" "], Some((1, 1))), false)]
    #[case::too_many_subtypes(custom("Imp", &[CardType::Creature], &["A", "B", "C", "D", "E", "F", "G"], Some((1, 1))), false)]
    fn a_custom_token_is_a_token_or_is_refused(#[case] token: CustomToken, #[case] accepted: bool) {
        assert_eq!(token.spec().is_ok(), accepted, "{token:?}");
    }

    #[test]
    fn a_custom_token_is_described_once_whatever_it_repeats() {
        let spec = custom(
            " Imp ",
            &[CardType::Creature, CardType::Creature],
            &[" Imp "],
            Some((1, 2)),
        )
        .spec()
        .unwrap();
        assert_eq!(spec.name, "Imp");
        assert_eq!(spec.colors, [Color::Blue, Color::Red]);
        assert_eq!(spec.types, [CardType::Creature]);
        assert_eq!(spec.subtypes, [Subtype("Imp".into())]);
        let mut flier = custom("Imp", &[CardType::Creature], &[], Some((1, 1)));
        flier.keywords = vec![
            ManualKeyword::Vigilance,
            ManualKeyword::Flying,
            ManualKeyword::Vigilance,
        ];
        assert_eq!(
            flier.spec().unwrap().abilities,
            [Keyword::Flying, Keyword::Vigilance].map(Ability::Keyword),
            "each keyword once, in the order of the list"
        );
    }

    #[rstest]
    #[case::lower(&["egg"], &["Egg"])]
    #[case::upper(&["EGG"], &["Egg"])]
    #[case::padded_two_words(&[" dinosaur egg "], &["Dinosaur", "Egg"])]
    #[case::canonical(&["Egg"], &["Egg"])]
    #[case::hyphen(&["half-elf"], &["Half-Elf"])]
    #[case::repeat(&["egg", "Egg"], &["Egg"])]
    fn typed_subtypes_take_the_canonical_spelling(#[case] typed: &[&str], #[case] want: &[&str]) {
        let spec = custom("dinosaur egg", &[CardType::Creature], typed, Some((0, 1)))
            .spec()
            .unwrap();
        let want: Vec<Subtype> = want.iter().map(|s| Subtype((*s).into())).collect();
        assert_eq!(spec.subtypes, want);
        assert_eq!(spec.name, "dinosaur egg");
    }

    #[rstest]
    #[case(ManualZone::Battlefield, Zone::Battlefield)]
    #[case(ManualZone::Hand, Zone::Hand(PlayerId(2)))]
    #[case(ManualZone::Graveyard, Zone::Graveyard(PlayerId(2)))]
    #[case(ManualZone::Exile, Zone::Exile)]
    #[case(ManualZone::LibraryTop, Zone::Library(PlayerId(2)))]
    #[case(ManualZone::LibraryBottom, Zone::Library(PlayerId(2)))]
    #[case(ManualZone::Command, Zone::Command(PlayerId(2)))]
    fn a_zone_names_the_zone_of_the_cards_owner(#[case] to: ManualZone, #[case] expected: Zone) {
        assert_eq!(to.zone(PlayerId(2)), expected);
    }

    #[rstest]
    #[case(ManualAction::Move { object: ObjectId(3), to: ManualZone::LibraryTop }, r#"{"Move":{"object":3,"to":"LibraryTop"}}"#)]
    #[case(ManualAction::Life { player: PlayerId(1), delta: -2 }, r#"{"Life":{"player":1,"delta":-2}}"#)]
    #[case(ManualAction::MoveTop { count: 2, to: ManualZone::Graveyard, library: None }, r#"{"MoveTop":{"count":2,"to":"Graveyard"}}"#)]
    #[case(ManualAction::MoveTop { count: 2, to: ManualZone::Graveyard, library: Some(PlayerId(3)) }, r#"{"MoveTop":{"count":2,"to":"Graveyard","library":3}}"#)]
    #[case(ManualAction::CreateToken { token: ManualToken::Common(CommonToken::Treasure), count: 2 }, r#"{"CreateToken":{"token":{"Common":"Treasure"},"count":2}}"#)]
    #[case(ManualAction::Counters { object: ObjectId(4), counter: CounterKind::PlusOnePlusOne, delta: 1 }, r#"{"Counters":{"object":4,"counter":"+1/+1","delta":1}}"#)]
    fn an_action_has_the_wire_form_clients_send(#[case] action: ManualAction, #[case] json: &str) {
        assert_eq!(serde_json::to_string(&action).unwrap(), json);
        assert_eq!(serde_json::from_str::<ManualAction>(json).unwrap(), action);
    }
}
