//! Values: amounts, conditions and the small enums they use. They are evaluated, never run.

use std::fmt;

use serde::de::{self, MapAccess, Visitor};
use serde::{Deserialize, Deserializer, Serialize, Serializer};

use mtg_core::card::CardType;
use mtg_core::color::Color;
use mtg_core::mana::ManaType;

use crate::cost::Cost;
use crate::keyword::Keyword;
use crate::refs::{Pred, Ref, Selector, ZoneKind};
use crate::spend::SpendFilter;
use crate::trigger::Step;

/// A characteristic of an object that has a number.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum StatKind {
    /// Power.
    Power,
    /// Toughness.
    Toughness,
    /// Mana value.
    ManaValue,
    /// Loyalty.
    Loyalty,
    /// How many colors it has (CR 105.4): none for a colorless object.
    Colors,
    /// Its basic land types (CR 305.6): how many as a number, each type once among objects (`Amount::Distinct`, domain).
    BasicLandTypes,
    /// Its printed power, as the card has it before any effect (a face-down or copied object reads what it is now).
    BasePower,
    /// Its printed toughness, as the card has it before any effect.
    BaseToughness,
    /// The mana spent to cast it, while it is a spell or when it was cast.
    ManaSpent,
    /// How many colors there are among the mana spent to cast it (CR 105.4): none when no colored mana was spent.
    ColorsSpent,
    /// How much mana from Treasures was spent to cast it ("for each mana from a Treasure spent to cast them").
    TreasureManaSpent,
    /// How much mana from artifact sources was spent to cast it ("for each mana from an artifact source spent to cast it").
    ArtifactManaSpent,
    /// How many colored mana symbols its mana cost has (a hybrid symbol is one); none without a mana cost.
    ColoredManaSymbols,
    /// The amount of generic mana in its mana cost (CR 107.4b): its generic symbols and, on the stack, the value of each
    /// {X}; none without a mana cost.
    R107GenericMana,
    /// How many times its kicker costs were paid, while it is a spell or the permanent it became (CR 702.33).
    Kicks,
    /// Its name: no number, so only `Amount::Distinct` reads it (the different names among the objects).
    Name,
    /// Its creature types: no number, so only `Amount::MostCommon` reads it (the most creatures sharing one type).
    CreatureType,
    /// The kinds of counters on it: no number, so only `Amount::Distinct` reads it (each kind once among the objects).
    CounterKinds,
    /// How many supertypes, card types and subtypes it has together ("for each supertype, card type, and subtype it has").
    R374Types,
    /// How many creature types it has ("for each of its creature types"); a creature with every creature type has each.
    R374CreatureTypes,
    /// The total of its bushido values (CR 702.45b, "for each point of bushido it has").
    R374Bushido,
    /// Its total toxic value (CR 702.164c): the total of its toxic values.
    R374Toxic,
    /// Its mana cost: no number, so only `Amount::Distinct` reads it ("different mana costs"); a card without one has none.
    R374ManaCost,
    /// Its colors as one value: no number, so only `Amount::Distinct` reads it ("different color pairs" among objects of two
    /// colors); a colorless object has none.
    R374ColorSet,
    /// How many of the colors its source chose as the source entered it is ("for each of the chosen colors it is").
    R4700ChosenColors,
    /// Its subtypes: no number, so only `Amount::Distinct` reads it (each subtype once among the objects: "the number of
    /// planeswalker types among planeswalkers you control").
    Subtypes,
    /// Its permanent types (artifact, battle, creature, enchantment, land, planeswalker): no number, so only
    /// `Amount::Distinct` reads it ("the number of permanent types among cards in your graveyard").
    R6018PermanentTypes,
    /// The life paid to activate it, for an activated ability on the stack: its cost's life and the life paid for its
    /// Phyrexian mana symbols ("that much life").
    R6104LifePaid,
    /// The number it stations permanents with (CR 702.184a): its power, or its toughness while a rule says it stations
    /// using its toughness (`CombatQuirk::R6500StationsByToughness`).
    R6500StationValue,
    /// How many times a mode was chosen for it, while it is a spell (CR 700.2): a mode chosen twice counts twice.
    R112ModesChosen,
}

/// A comparison between two numbers.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum Cmp {
    /// Equal.
    Eq,
    /// Not equal.
    Ne,
    /// Less than.
    Lt,
    /// Less than or equal.
    Le,
    /// Greater than.
    Gt,
    /// Greater than or equal.
    Ge,
}

impl Cmp {
    /// Whether `left` compares to `right` this way.
    pub const fn holds(self, left: i64, right: i64) -> bool {
        match self {
            Cmp::Eq => left == right,
            Cmp::Ne => left != right,
            Cmp::Lt => left < right,
            Cmp::Le => left <= right,
            Cmp::Gt => left > right,
            Cmp::Ge => left >= right,
        }
    }
}

/// The alternative cost a spell is cast for (CR 118.9): what a permanent and its abilities remember of how it was cast.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
pub enum CastWay {
    /// Flashback (CR 702.34): from a graveyard, exiled when it leaves the stack.
    Flashback,
    /// Evoke (CR 702.74): sacrificed as it enters.
    Evoke,
    /// Overload (CR 702.96): every "target" reads "each".
    Overload,
    /// Cleave (CR 702.148): the spell reads without the words in square brackets.
    Cleave,
    /// Madness (CR 702.35): from exile after it was discarded.
    Madness,
    /// Miracle (CR 702.94): from a hand for its miracle cost when it is the first card its owner drew this turn.
    Miracle,
    /// Suspend (CR 702.62): cast without paying its mana cost as the last time counter leaves; a creature has haste.
    Suspend,
    /// Foretell (CR 702.143): from exile, face down, on a later turn than it was foretold, for its foretell cost.
    Foretold,
    /// Plot (CR 702.170): from exile, face up, as a sorcery on a later turn than it was plotted, without paying its mana cost.
    Plotted,
    /// Escape (CR 702.138): from a graveyard for its escape cost, which exiles other cards of the graveyard; the permanent remembers that it escaped.
    Escape,
    /// Dash (CR 702.109): the creature has haste and returns to its owner's hand at the next end step.
    Dash,
    /// Bestow (CR 702.103): cast as an Aura spell with enchant creature; the permanent is an Aura while it is attached.
    Bestow,
    /// Blitz (CR 702.152): the creature has haste and "When this creature dies, draw a card" and is sacrificed at the next end step.
    Blitz,
    /// Prowl (CR 702.76): a spell cast for its prowl cost, which its abilities read as "if its prowl cost was paid".
    Prowl,
    /// Spectacle (CR 702.137): a spell cast from a hand for its spectacle cost, which its abilities read as "if its spectacle cost was paid".
    Spectacle,
    /// Freerunning (CR 702.173): a spell cast from a hand for its freerunning cost, which its abilities read as "if its freerunning cost was paid".
    Freerunning,
    /// Mayhem (CR 702.190): a spell cast from a graveyard for its mayhem cost, which its abilities read as "if its mayhem cost was paid".
    Mayhem,
    /// Disturb (CR 702.146): the back face of a transforming double-faced card cast from a graveyard for its disturb cost, which its abilities read as "if its disturb cost was paid"; exiled when it leaves the stack.
    Disturb,
    /// Awaken (CR 702.113): a spell cast from a hand for its awaken cost, which also puts counters on a land and animates it.
    Awaken,
    /// Jump-start (CR 702.133): from a graveyard for its mana cost and the discard of a card; exiled when it leaves the stack.
    JumpStart,
    /// Retrace (CR 702.81): from a graveyard for its mana cost and the discard of a land card.
    Retrace,
    /// Morph, megamorph and disguise (CR 702.37c, 702.168): from a hand face down as a 2/2 creature spell for {3}; the permanent lies face down until it is turned face up.
    FaceDown,
    /// Mutate (CR 702.140): a creature spell cast from a hand for its mutate cost that targets a non-Human creature with the same owner and merges with it as it resolves.
    Mutate,
    /// Warp (the alternative cost table): a card cast from a hand for its warp cost, which its abilities read as "if its warp cost was paid".
    Warp,
    /// Surge: a spell cast from a hand for its surge cost after the caster cast another spell this turn.
    Surge,
    /// Web-slinging: a spell cast from a hand for its web-slinging cost, which returns a tapped creature the caster controls.
    WebSlinging,
    /// Sneak: a spell cast from a hand in the declare blockers step for its sneak cost, which returns an unblocked attacker the caster controls; the permanent enters tapped and attacking what that creature attacked.
    Sneak,
    /// Prototype (CR 702.160): a permanent spell cast from a hand for its prototype cost; the spell and the permanent have the prototype mana cost, colours, power and toughness.
    Prototype,
    /// Impending: a permanent spell cast from a hand for its impending cost; it enters with time counters and is no creature while it has one.
    Impending,
    /// Without paying its mana cost, by a permission or an effect (CR 118.9).
    Free,
    /// Emerge (CR 702.119): from a hand for its emerge cost and the sacrifice of a creature, reduced by that creature's mana value.
    Emerge,
    /// Harmonize (CR 702.180): from a graveyard for its harmonize cost, reduced by the power of a creature tapped for it; exiled when it leaves the stack.
    Harmonize,
    /// An alternative cost the card prints in a static line, chosen per card (CR 118.9): cast from where `AltCast` names for the cost it gives.
    Alternative,
    /// Offering (CR 702.48).
    Offering,
    /// Beam me up: from a graveyard for its beam me up cost and the return of a creature its caster controls to its owner's
    /// hand; exiled when it leaves the stack.
    R116BeamMeUp,
    /// For its suspend cost rather than its mana cost, from a hand, by an effect ("If you do, pay its suspend cost rather
    /// than its mana cost"): no time counters, no haste (CR 118.9).
    R122SuspendCost,
    /// Face down as a 2/2 creature spell, by an effect and free ("cast that card face down as a 2/2 creature spell without
    /// paying its mana cost"): the permanent is turned face up before it deals or is dealt damage or becomes tapped.
    R6008FaceDown,
}

impl CastWay {
    /// Whether a spell cast this way is cast face down as a 2/2 creature spell (CR 708.4): for its morph or disguise, or
    /// by an effect.
    pub const fn casts_face_down(self) -> bool {
        matches!(self, CastWay::FaceDown | CastWay::R6008FaceDown)
    }

    /// Whether the way pays another cost in place of the mana cost (CR 118.9); jump-start and retrace add a cost to it.
    pub const fn replaces_cost(self) -> bool {
        !matches!(
            self,
            CastWay::JumpStart | CastWay::Retrace | CastWay::Offering
        )
    }

    /// Whether a spell cast this way is exiled when it leaves the stack (flashback, jump-start, harmonize, disturb).
    pub const fn exiles_the_spell(self) -> bool {
        matches!(
            self,
            CastWay::Flashback | CastWay::JumpStart | CastWay::Harmonize | CastWay::R116BeamMeUp
        )
    }
}

/// A kind of counter.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
pub enum CounterKind {
    /// A +1/+1 counter.
    #[serde(rename = "+1/+1")]
    PlusOnePlusOne,
    /// A -1/-1 counter.
    #[serde(rename = "-1/-1")]
    MinusOneMinusOne,
    /// A loyalty counter.
    #[serde(rename = "loyalty")]
    Loyalty,
    /// A poison counter.
    #[serde(rename = "poison")]
    Poison,
    /// A charge counter.
    #[serde(rename = "charge")]
    Charge,
    /// Any other counter, by its lowercase name.
    Other(String),
}

impl CounterKind {
    /// A +1/+1 counter, the kind an effect means that names none.
    pub const fn plus_one() -> Self {
        CounterKind::PlusOnePlusOne
    }

    /// Whether it is a +1/+1 counter.
    pub const fn is_plus_one(&self) -> bool {
        matches!(self, CounterKind::PlusOnePlusOne)
    }

    /// Whether a counter of this kind is one a player holds (CR 122.1f-h: poison, energy, experience, rad, ticket);
    /// every other kind sits on a permanent or a card.
    pub fn held_by_players(&self) -> bool {
        match self {
            CounterKind::Poison => true,
            CounterKind::Other(name) => {
                matches!(name.as_str(), "energy" | "experience" | "rad" | "ticket")
            }
            _ => false,
        }
    }

    /// The lore counter of a Saga (CR 714).
    pub fn lore() -> Self {
        CounterKind::Other("lore".to_owned())
    }

    /// The defense counter of a battle (CR 310.4).
    pub fn defense() -> Self {
        CounterKind::Other("defense".to_owned())
    }

    /// The keyword a counter of this kind gives its permanent (CR 122.1b): a counter named for one of the
    /// keywords the rule lists.
    pub fn keyword(&self) -> Option<Keyword> {
        let CounterKind::Other(name) = self else {
            return None;
        };
        Some(match name.as_str() {
            "flying" => Keyword::Flying,
            "first strike" => Keyword::FirstStrike,
            "double strike" => Keyword::DoubleStrike,
            "deathtouch" => Keyword::Deathtouch,
            "decayed" => Keyword::Decayed,
            "exalted" => Keyword::Exalted,
            "haste" => Keyword::Haste,
            "hexproof" => Keyword::Hexproof,
            "indestructible" => Keyword::Indestructible,
            "lifelink" => Keyword::Lifelink,
            "menace" => Keyword::Menace,
            "reach" => Keyword::Reach,
            "shadow" => Keyword::Shadow,
            "skulk" => Keyword::Skulk,
            "trample" => Keyword::Trample,
            "vigilance" => Keyword::Vigilance,
            name => return hexproof_from(name.strip_prefix("hexproof from ")?),
        })
    }

    /// The power and toughness one counter of this kind adds (CR 122.1a, 613.4c): `+1/+1` adds (1, 1), `-1/-1` adds
    /// (-1, -1) and a counter named for its numbers such as `+2/+0` or `-0/-1` adds those; any other kind adds nothing.
    pub fn power_toughness(&self) -> (i32, i32) {
        match self {
            CounterKind::PlusOnePlusOne => (1, 1),
            CounterKind::MinusOneMinusOne => (-1, -1),
            CounterKind::Other(name) => name
                .split_once('/')
                .and_then(|(power, toughness)| Some((signed(power)?, signed(toughness)?)))
                .unwrap_or((0, 0)),
            _ => (0, 0),
        }
    }

    /// The kind as a card names it: `+1/+1`, `poison`, `charge`.
    pub fn name(&self) -> &str {
        match self {
            CounterKind::PlusOnePlusOne => "+1/+1",
            CounterKind::MinusOneMinusOne => "-1/-1",
            CounterKind::Loyalty => "loyalty",
            CounterKind::Poison => "poison",
            CounterKind::Charge => "charge",
            CounterKind::Other(name) => name,
        }
    }
}

/// The keyword of a counter named for a variant of hexproof, by the quality as cards print it: a counter of each variant
/// is a kind of its own (rulings of Kathril, Aspect Warper).
fn hexproof_from(quality: &str) -> Option<Keyword> {
    let colors = |op, count| Pred::Compare {
        stat: StatKind::Colors,
        op,
        to: Amount::Fixed(count),
    };
    let quality = match quality {
        "white" => Pred::Color(Color::White),
        "blue" => Pred::Color(Color::Blue),
        "black" => Pred::Color(Color::Black),
        "red" => Pred::Color(Color::Red),
        "green" => Pred::Color(Color::Green),
        "monocolored" => colors(Cmp::Eq, 1),
        "multicolored" => colors(Cmp::Ge, 2),
        "artifacts" => Pred::Type(CardType::Artifact),
        "creatures" => Pred::Type(CardType::Creature),
        "enchantments" => Pred::Type(CardType::Enchantment),
        "instants" => Pred::Type(CardType::Instant),
        "planeswalkers" => Pred::Type(CardType::Planeswalker),
        _ => return None,
    };
    Some(Keyword::HexproofFrom(Selector(vec![quality])))
}

/// A counter's signed number written with its sign (`+2`, `-0`).
fn signed(text: &str) -> Option<i32> {
    let (sign, digits) = match text.split_at_checked(1)? {
        ("+", digits) => (1, digits),
        ("-", digits) => (-1, digits),
        _ => return None,
    };
    if digits.is_empty() || !digits.bytes().all(|b| b.is_ascii_digit()) {
        return None;
    }
    digits.parse::<i32>().ok().map(|n| sign * n)
}

/// Whether it is day or night (CR 726.1).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
pub enum DayNight {
    /// It is day.
    Day,
    /// It is night.
    Night,
}

/// What the game counts for a player in a turn.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum TurnTally {
    /// The creatures the player attacked with, each declared attacker once (CR 508.1).
    Attackers,
    /// The damage dealt to the player after prevention, by any source.
    DamageTaken,
    /// The combat damage the player took.
    CombatDamageTaken,
    /// The noncombat damage the player took.
    NoncombatDamageTaken,
    /// The times the player gained life, once for each gain of any amount.
    LifeGained,
    /// The times counters were put on the object (read through an object reference, not a player): one for each
    /// counter kind put, whatever the number ("a counter was put on it this turn").
    CountersPut,
    /// The life the player gained, by amount (`LifeGained` counts the gains). Summed over the players named.
    LifeGainedTotal,
    /// The creatures that attacked this turn, whoever controls them. Summed over the players named.
    CreaturesAttacked,
    /// The spells the player cast this turn: while a spell is being cast the one being cast is not counted, so "the
    /// second spell you cast each turn" is a count of one.
    SpellsCast,
    /// The instant and sorcery spells the player cast this turn ("the number of instant and sorcery spells you've cast
    /// this turn").
    InstantsAndSorceriesCast,
    /// The noncreature spells the player cast this turn ("if you've cast a noncreature spell this turn").
    NoncreatureSpellsCast,
    /// The creature spells the player cast this turn ("the first creature spell you cast each turn" is a count of zero).
    CreatureSpellsCast,
    /// The artifact spells the player cast this turn ("the first artifact spell you cast each turn").
    ArtifactSpellsCast,
    /// The cards the player discarded this turn, once for each discard ("for each card you've discarded this turn").
    Discarded,
    /// The life the players lost, added up over the players read ("for each 1 life your opponents have lost this turn"):
    /// a loss, a payment or damage that takes life; infect damage does not.
    LifeLost,
    /// The most life any one of the players read lost this turn, never their sum ("an opponent lost 3 or more life this
    /// turn": `Opponents`; "a player lost 4 or more life this turn": `EachPlayer`).
    LifeLostMost,
    /// The creatures put into a graveyard from the battlefield, tokens included, added up over the owners read ("the number
    /// of creatures that died this turn": `EachPlayer`; "for each creature put into your graveyard from the battlefield
    /// this turn": `You`).
    CreaturesDied,
    /// The same without the tokens ("for each nontoken creature put into your graveyard from the battlefield this turn").
    NontokenCreaturesDied,
    /// The cards the player drew this turn ("for each card you've drawn this turn").
    Drawn,
    /// The lands the player played this turn: a land put onto the battlefield by an effect is not played (CR 305.1).
    LandsPlayed,
    /// The creatures that died under the control of the players read, tokens included: put into a graveyard from the
    /// battlefield while they controlled them ("a creature died under your control this turn"). Added up over the players.
    CreaturesDiedUnder,
    /// The same without the tokens ("for each nontoken creature that died under your control this turn").
    NontokenCreaturesDiedUnder,
    /// The Phyrexians put into a graveyard from the battlefield while the players read controlled them ("if a Phyrexian died
    /// under your control this turn"), tokens included. Added up over the players.
    PhyrexiansDiedUnder,
    /// The cards that left the graveyards of the players read this turn, to any zone ("if a card left your graveyard this
    /// turn"). Added up over the players.
    CardsLeftGraveyard,
    /// The permanents that left the battlefield for any zone while the players read controlled them (revolt: "if a
    /// permanent left the battlefield under your control this turn"). Added up over the players.
    PermanentsLeftUnder,
    /// The times the player scried this turn, once for each scry that looked at a card.
    Scried,
    /// The times the player searched their own library this turn.
    OwnLibrarySearched,
    /// The Attractions the player visited this turn, once for each visit (CR 701.52a); an Attraction that left since
    /// still counts.
    AttractionsVisited,
    /// The times the player surveilled this turn, once for each surveil that looked at a card.
    Surveilled,
    /// The permanents the player sacrificed this turn, each once, as the player who controlled it.
    Sacrificed,
    /// The permanent cards put into the player's graveyard from anywhere this turn (descended, CR 702.188 of the Lost Caverns rules); a token is no card.
    Descended,
    /// The damage dealt this turn, after prevention, to the objects the reference names, as the objects they were then (a
    /// creature that died since counts what it was dealt before it died), and to the players it names; added up.
    DamageDealtTo,
    /// The cards put into the player's graveyard from anywhere this turn, each once; a token is no card.
    CardsGraved,
    /// The creature cards put into the player's graveyard from anywhere this turn, each once; a token is no card.
    CreatureCardsGraved,
    /// The crimes the player committed this turn (CR 700.13): each spell they cast and each ability they put on the stack
    /// that targets an opponent, something an opponent controls or a card in an opponent's graveyard, once.
    Crimes,
    /// The dilemmas the player faced this turn: each spell or ability they chose one or more modes for as it was cast,
    /// activated or put on the stack, once.
    R116Dilemmas,
    /// The dungeons the player has completed this game (CR 309.7), each completion once; not reset by the turn.
    DungeonsCompleted,
    /// The differently named dungeons the player has completed this game (CR 309.7); not reset by the turn.
    Clread17DungeonsNamed,
    /// The spells the player has cast this game; not reset by the turn ("the first spell you've cast this game").
    SpellsCastThisGame,
    /// The nonland permanents that left the battlefield for any zone while the players read controlled them (void).
    /// Added up over the players.
    NonlandPermanentsLeft,
    /// The spells the player cast with warp this turn (void). Added up over the players.
    SpellsWarped,
    /// The dice the player rolled this turn, each die once, a die rolled again counted again ("if you've rolled three or
    /// more dice this turn"). Added up over the players.
    DiceRolled,
    /// The creatures that left the battlefield for any zone while the players read controlled them ("for each creature that
    /// left the battlefield under your control this turn"). Added up over the players.
    CreaturesLeftUnder,
    /// The cards the players read own that were put into exile this turn, from anywhere; a token is no card ("if one or
    /// more cards were put into exile this turn": `EachPlayer`). Added up over the players.
    CardsExiled,
    /// The permanents put into the player's hand from the battlefield this turn ("if a permanent was put into your hand
    /// from the battlefield this turn"). Added up over the players.
    PermanentsToHand,
    /// The cards put into the player's graveyard from the zone this turn, each time once, whether or not they are still
    /// there; a token is no card ("the number of cards that were put into your graveyard from your hand or library this
    /// turn" adds two up). Added up over the players.
    CardsGravedFrom(ZoneKind),
    /// The cards put into the player's graveyard from anywhere other than the battlefield this turn; a token is no card.
    /// Added up over the players.
    CardsGravedNotFromBattlefield,
    /// The cards the player played from exile this turn: spells cast and lands played from exile ("if you didn't play a
    /// card from exile this turn"). Added up over the players.
    PlayedFromExile,
    /// The lands the player played and the spells they cast this turn from anywhere other than their hand ("if you've
    /// played a land or cast a spell this turn from anywhere other than your hand"). Added up over the players.
    PlayedNotFromHand,
    /// The energy counters the player paid or lost this turn, by the number ("if you've paid or lost four or more {E}
    /// this turn"). Added up over the players.
    EnergyPaidOrLost,
    /// The oil counters removed this turn from permanents the players controlled, by the number ("if an oil counter was
    /// removed from a permanent you controlled this turn"). Added up over the players.
    OilCountersRemovedUnder,
    /// The permanents that entered the battlefield face down under the players' control this turn ("if a permanent
    /// entered the battlefield face down under your control this turn"). Added up over the players.
    EnteredFaceDownUnder,
    /// The permanents the players turned face up this turn ("you turned a permanent face up this turn"). Added up over
    /// the players.
    TurnedFaceUp,
    /// The untapped lands the player controlled as the turn began, before its untap step ("the number of untapped lands
    /// they controlled at the beginning of this turn"). Added up over the players.
    UntappedLandsAsTurnBegan,
    /// The cards the players drew this turn ("for each card your opponents have drawn this turn"). Added up over the
    /// players.
    CardsDrawnTotal,
    /// The noncombat damage the players took this turn ("the total amount of noncombat damage dealt to your opponents
    /// this turn"). Added up over the players.
    NoncombatDamageTakenTotal,
    /// All the damage the players took this turn ("the damage dealt to your opponents this turn"). Added up over the
    /// players, those who have left the game among them (the Notorious Throng ruling, CR 800.4i).
    DamageTakenTotal,
    /// The creature cards that left the graveyards of the players read this turn, to any zone ("if a creature card left
    /// your graveyard this turn"). Added up over the players.
    R6100CreatureCardsLeftGraveyard,
    /// The creatures put into exile from the battlefield while the players read controlled them, tokens included ("the
    /// number of creatures that were exiled under your opponents' control this turn"). Added up over the players.
    R6100CreaturesExiledUnder,
    /// The lands the players read tapped for mana this turn: each activation of a land's mana ability with the tap in
    /// its cost ("each player who tapped a land for mana this turn"). Added up over the players.
    R6401LandsTappedForMana,
    /// The dice the players rolled this turn whose result was this number, each die once (CR 706.2: the result after
    /// any modification): "as long as you've rolled a 6 this turn". Added up over the players.
    R6402Rolled(u32),
    /// The total power of the creatures the players attacked with this combat, each as it was declared an attacker (CR
    /// 508.1; pack tactics: "if you attacked with creatures with total power 6 or greater this combat"). Added up over
    /// the players; zero before attackers are declared.
    R115AttackPower,
    /// The times this turn the players attacked with creatures of this total power or more, each creature as it was
    /// declared: "for the first time each turn" is the one after which there is one. Added up over the players.
    ClfrstAttacksOfPower(u32),
    /// The times the players waterbent this turn (`Action::Waterbent`). Added up over the players.
    Waterbent,
    /// The times the players earthbent this turn (`Action::Earthbent`). Added up over the players.
    Earthbent,
    /// The times the players firebent this turn (`Action::Firebent`). Added up over the players.
    Firebent,
    /// The times the players airbent this turn (`Action::Airbent`). Added up over the players.
    Airbent,
}

/// A kind of event the game logs for the turn with the object it was about, which `Amount::Tally` filters and counts.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum TallyEvent {
    /// A permanent was tapped to pay the cost of an activated ability (the object is the tapped permanent, the other the
    /// source of the ability): "Merfolk tapped this turn to pay for its abilities".
    R110TappedForCost,
    /// A creature was tapped to pay for a crew or saddle ability (CR 702.122c, 702.171c; the object is the creature, the
    /// other the permanent): "if an Assassin crewed it this turn".
    Crewed,
    /// A token was created (the object is the token, as it entered).
    TokenCreated,
    /// A spell was cast (the object is the spell, as it was cast).
    SpellCast,
    /// A permanent entered the battlefield, a token included (the object as it entered, under the controller it entered with).
    Entered,
    /// A permanent was put into a graveyard from the battlefield (the object as it last existed there, tokens included).
    Died,
    /// Damage was dealt (the dealer; an amount counts the damage dealt, `Pred::DidThisTurn` reads who it went to).
    Damaged,
    /// A permanent was dealt excess damage (CR 120.10): the permanent, for its controller then; an amount counts the
    /// excess.
    DealtExcess,
    /// A creature was declared as an attacker (the attacker; `Pred::DidThisTurn` reads who it attacks).
    Attacked,
    /// A creature was declared as a blocker (the blocker; `Pred::DidThisTurn` reads the attacker it blocks).
    Blocked,
    /// An ability was activated, a mana ability too except of a land that is nothing else (the source of the ability).
    Activated,
    /// An activated ability with a target was activated, a mana ability excepted (each object it targets, as it was then,
    /// for the player who activated it): "the first activated ability you activate during your turn that targets a
    /// creature you control".
    R6024ActivatedTargeting,
    /// Counters were put on a permanent or a card in exile by a spell or ability (the object; an amount counts the
    /// counters put, for the player who controlled the spell or ability).
    CountersPut,
    /// +1/+1 counters were put on a permanent or a card in exile by a spell or ability, as for `CountersPut`; an amount
    /// counts the +1/+1 counters put.
    PlusOneCountersPut,
    /// A permanent was sacrificed (as it last was, for its controller).
    Sacrificed,
    /// An ability of the kind was activated (the source, as for `Activated`): "the first equip ability you activate each
    /// turn", "if you've activated a loyalty ability this turn", "if you cycled two or more cards this turn".
    KindActivated(crate::ability::ActivationKind),
    /// A permanent was destroyed by a spell or ability (as it last existed on the battlefield, for the player who controlled
    /// the spell or ability): "if a noncreature permanent under your control was destroyed this turn by a spell or ability
    /// an opponent controlled".
    Destroyed,
    /// A spell was countered by a spell or ability (as it was on the stack, for the player who controlled the spell or
    /// ability that countered it): "if a creature spell you cast this turn was countered by a spell or ability an opponent
    /// controlled".
    Countered,
    /// A card was discarded (the card as it lies in the graveyard it went to, for the player who discarded it): "the first
    /// time each turn you discard one or more nonland cards".
    Discarded,
    /// A permanent regenerated (CR 701.19), as it was then, for its controller: "if this creature regenerated this turn",
    /// "for each time it regenerated this turn".
    Regenerated,
    /// A permanent was turned face up (the permanent, for its controller): "a creature you control that was turned face
    /// up this turn".
    TurnedFaceUp,
    /// A creature fought (CR 701.14), whatever damage it came to (the creature, for its controller; `Pred::DidThisTurn`
    /// reads the creature it fought): "if you control a creature that fought this turn".
    Fought,
    /// Noncombat damage was dealt (the dealer, as for `Damaged`; an amount counts the damage dealt): "if red sources you
    /// controlled dealt 4 or more noncombat damage this turn".
    R6100NoncombatDamaged,
}

impl TallyEvent {
    /// Whether the turn's log keeps whom or what an event of the kind was done to.
    pub const fn keeps_whom(self) -> bool {
        matches!(
            self,
            TallyEvent::R110TappedForCost
                | TallyEvent::Crewed
                | TallyEvent::Damaged
                | TallyEvent::R6100NoncombatDamaged
                | TallyEvent::Fought
                | TallyEvent::DealtExcess
                | TallyEvent::Attacked
                | TallyEvent::Blocked
        )
    }
}

/// Which result of the latest die roll an amount reads.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum DieResult {
    /// The number a single die rolled ("the result").
    Only,
    /// The result the roller chose among several dice ("that result").
    Chosen,
    /// The result they did not choose ("the other result").
    Other,
    /// How many of the dice of a roll of several dice (`RollDice` with `count`) came up odd ("for each odd result").
    Odd,
    /// How many of them came up even ("for each even result").
    Even,
    /// The total of their results ("the total of those results").
    Total,
    /// How many of them rolled this number ("if you rolled 6 exactly seven times").
    Times(u32),
    /// How many different numbers the dice of the resolution rolled ("for each different result").
    Distinct,
}

/// A keyword with an optional additional cost whose payments its own abilities count (`Amount::KeywordPaid`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
pub enum PaidKeyword {
    /// Replicate (CR 702.56).
    Replicate,
    /// Squad (CR 702.157).
    Squad,
    /// Casualty (CR 702.153).
    Casualty,
    /// Conspire (CR 702.78).
    Conspire,
    /// Offspring (CR 702.175).
    Offspring,
}

/// A number, fixed or worked out when the effect runs.
///
/// A fixed amount is a bare JSON number; the other forms are serde's usual tagged shape.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub enum Amount {
    /// A fixed number.
    Fixed(i32),
    /// The X announced for the spell or ability (CR 107.3).
    X,
    /// How many objects match the selector when the effect runs.
    Count(Selector),
    /// A characteristic of the referenced object (its last known value if it left); of several objects, their total.
    Stat {
        /// The object.
        of: Ref,
        /// The characteristic.
        stat: StatKind,
    },
    /// A player's life total.
    Life(Ref),
    /// How many times the player has cast their commanders from the command zone this game, all of them together
    /// (CR 903.8): the count behind the commander tax.
    CommanderCasts(Ref),
    /// How many times the commanders the reference names were cast from the command zone this game, each counted
    /// alone ("the number of times it's been cast from the command zone this game").
    CastsFromCommand(Ref),
    /// A player's speed (CR 702.179): 0 until start your engines! gives them one, at most 4.
    Speed(Ref),
    /// How many counters of a kind are on the object or player.
    Counters {
        /// The object or player.
        on: Ref,
        /// The kind of counter.
        counter: CounterKind,
    },
    /// How many counters of any kind are on the object or player, all kinds together (CR 122.1).
    AnyCounters(Ref),
    /// The sum of the amounts (negative numbers subtract).
    Sum(Vec<Amount>),
    /// The amount times a fixed factor, which may be negative: "gain 2 life for each creature you control" is the
    /// factor 2 of a `Count`.
    Times {
        /// The factor.
        by: i32,
        /// The amount multiplied.
        of: Box<Amount>,
    },
    /// Two to the power of the amount ("draws 2ˣ cards"); a negative power is 0.
    TwoToThe(Box<Amount>),
    /// The amount, but no more than `most` ("This effect can't reduce the amount of mana this spell costs by more than
    /// {5}" over a reduction of {1} for each).
    AtMost {
        /// The amount capped.
        of: Box<Amount>,
        /// The most it can be.
        most: i32,
    },
    /// Half of the amount, rounded up or down, never below zero ("half their life, rounded up").
    Half {
        /// The amount halved.
        of: Box<Amount>,
        /// Rounded up; else down.
        up: bool,
    },
    /// This target's share of the amount divided as the controller chose.
    Divided,
    /// The amount divided evenly, rounded down, among the targets the effect names.
    EvenShare(Box<Amount>),
    /// How many targets were chosen for the target specification with this index.
    TargetCount(u8),
    /// The controller's devotion to the colors: the mana symbols of those colors among the mana costs of the
    /// permanents they control (CR 700.5).
    Devotion(Vec<Color>),
    /// The mana symbols of `color` in the mana costs of the objects `of` names (chroma); a hybrid symbol counts once for each
    /// of its colors.
    ManaSymbols {
        /// The color counted.
        color: Color,
        /// The objects whose mana costs are read.
        of: Ref,
    },
    /// The greatest value of the characteristic among the objects that match the selector; zero when none match.
    Greatest {
        /// The objects compared.
        of: Selector,
        /// The characteristic.
        stat: StatKind,
    },
    /// The greatest value of the characteristic among the spells the players `who` names cast this turn that the selector
    /// matched as they were cast ("the greatest mana value among instant and sorcery spells you've cast this turn"); zero
    /// when there are none.
    GreatestCast {
        /// The players whose spells are read.
        who: Ref,
        /// The spells compared, as they were cast.
        of: Selector,
        /// The characteristic.
        stat: StatKind,
    },
    /// The sum of the characteristic over the objects that match the selector.
    Total {
        /// The objects added up.
        of: Selector,
        /// The characteristic.
        stat: StatKind,
    },
    /// How many different values of the characteristic there are among the objects that match the selector ("the number
    /// of different powers among creatures you control", "three or more creatures with different powers"); with
    /// `BasicLandTypes`, the basic land types among them, a land of several types counting each (domain).
    Distinct {
        /// The objects compared.
        of: Selector,
        /// The characteristic.
        stat: StatKind,
    },
    /// How many card types there are among the objects that match the selector.
    CardTypes(Selector),
    /// How many card types there are among the objects the reference names, each one that left judged as it last was:
    /// "three or more card types among the sacrificed permanents".
    R6702CardTypesOf(Ref),
    /// How many players the reference names: `Players(Opponents)` is the number of opponents.
    Players(Ref),
    /// The lowest life total among the players the reference names (a player "has 13 or less life": `EachPlayer`; "an
    /// opponent has 10 or less life": `Opponents`). With no player named it is larger than any life total, so "at most"
    /// is false.
    LowestLife(Ref),
    /// The highest life total among the players the reference names ("each opponent has 10 or less life": `Opponents`).
    /// With no player named it is smaller than any life total, so "at most" is true of no one.
    HighestLife(Ref),
    /// The fewest cards in a hand among the players the reference names (a player "has one or fewer cards in hand":
    /// `EachPlayer`). With no player named it is larger than any hand, so "at most" is false.
    LowestHand(Ref),
    /// The life the players lost to the effects of the spell or ability that is resolving ("you gain life equal to the
    /// life lost this way"): the amounts of its `LifeLost` events so far.
    LifeLostThisWay,
    /// The life stakes of a flip that doubles with each flip ("Double the life stakes with each flip"): 1, doubled for
    /// each coin flip the resolving spell or ability made before its latest one.
    R6702FlipStakes,
    /// The damage the resolving spell or ability has dealt so far, after prevention, to every player and object together
    /// ("you gain life equal to the damage dealt this way"); zero outside a resolution.
    DamageDealtThisWay,
    /// How many permanents the resolving spell or ability has destroyed so far that matched the selector as they last
    /// existed ("for each creature destroyed this way", "creatures you controlled that were destroyed this way"); tokens
    /// count, and a permanent regenerated or indestructible was not destroyed.
    Destroyed(Selector),
    /// How many of the permanents the resolving spell or ability has destroyed so far died (CR 700.4) and matched the
    /// selector as they last existed ("for each creature that died this way", "if a white creature dies this way"): one a
    /// replacement sent elsewhere was destroyed and did not die; tokens count.
    CleDied(Selector),
    /// How many permanents the resolving spell or ability has exiled from the battlefield so far that matched the selector
    /// as they last existed ("the number of creatures exiled this way"); tokens count.
    Exiled(Selector),
    /// How many permanents the resolving spell or ability has phased out so far that match the selector ("for each
    /// creature that phased out this way"); what phased out with them as attachments counts too.
    PhasedOut(Selector),
    /// How many times the kicker costs of the spell were paid, a multikicker once for each payment (CR 702.33); a
    /// permanent and its abilities read the spell it came from, and zero is no kicker paid.
    Kicks,
    /// How many times the "you may" additional costs of the spell were paid, a repeatable one once for each payment ("for
    /// each card exiled this way" after "you may exile any number of white cards"); a permanent and its abilities read the
    /// spell it came from.
    AdditionalPaid,
    /// How many times the "you may" additional cost of the spell with exactly this cost was paid ("for each additional
    /// {1}{R} you paid"); a permanent and its abilities read the spell it came from.
    R117AdditionalPaidWith(Cost),
    /// How many times the additional cost of the keyword was paid for the spell, whether its card prints the keyword or
    /// another object gave it; the abilities of the keyword read it, and a permanent reads the spell it came from.
    KeywordPaid(PaidKeyword),
    /// How many times the permanents the reference names have mutated: the cards merged into each, less the one it was
    /// (CR 702.140; "the number of times this creature has mutated"); zero for a permanent that never merged.
    Mutations(Ref),
    /// One if the caster promised a gift as they cast the spell the ability reads, else zero (CR 702.174).
    Promised,
    /// How many times the ability that reads it has resolved this turn, this resolution included; zero outside a resolving
    /// ability (Ashling's "if this is the third time this ability has resolved this turn").
    ResolvedThisTurn,
    /// How many times the ability that reads it has been activated this turn, whether those activations resolved or not
    /// ("if this ability has been activated four or more times this turn"); a mana ability counts the activation under
    /// way. Zero outside a resolving activated ability.
    ActivatedThisTurn,
    /// How many permanents this permanent devoured as it entered (CR 702.82); zero once it has left the battlefield.
    Devoured,
    /// How many of the permanents this permanent devoured as it entered the selector matches, each as it last existed
    /// on the battlefield ("the number of Goblins it devoured"); zero once it has left the battlefield.
    R6500DevouredMatching(Selector),
    /// How many counters of the kind the cost of the resolving ability removed from its source ("for each charge counter removed this
    /// way" after "Remove all charge counters from ~"); zero outside such an ability.
    RemovedThisWay(CounterKind),
    /// How many counters of the kind the steps before it removed, from anything, in the resolution or the replacement it
    /// belongs to, and in the one that set up its delayed or reflexive trigger ("when one or more counters are removed
    /// this way, it deals that much damage"); zero when none was removed.
    R110RemovedThisWay(CounterKind),
    /// How many counters of the kind the steps before it put on objects (not players), in the resolution or the
    /// replacement it belongs to, and in the one that set up its delayed or reflexive trigger ("If you put two or more
    /// +1/+1 counters on creatures this way"); zero when none was put.
    R119PutThisWay(CounterKind),
    /// The number a `Let` of the resolving spell or ability fixed under the name; zero before it ran.
    Bound(String),
    /// One if the spell was cast for this alternative cost, else zero (a target specification that only awaken adds reads it in its most).
    CastWith(CastWay),
    /// How many colors there are among the mana spent to cast the spell the source is or came from (CR 702.44, sunburst).
    ColorsSpent,
    /// How many permanents were put into a graveyard from the battlefield this turn, tokens included (CR 702.69, gravestorm).
    PermanentsGraved,
    /// The largest count of the kind among the players the reference names this turn ("you attacked with three or more
    /// creatures this turn": `You`; "an opponent was dealt 7 or more damage this turn": `Opponents`).
    Tallied {
        /// The players read.
        who: Ref,
        /// What is counted.
        what: TurnTally,
    },
    /// The largest count of the objects the selector names among the players the reference names, each player taken as
    /// "you" (`[Land, ControlledBy You]` is the lands that player controls): "an opponent controls seven or more
    /// lands" compares it with `Opponents`.
    Largest {
        /// The players compared.
        who: Ref,
        /// The objects counted for each, written for "you"; with no word on whose they are, those the player controls, or
        /// owns in a zone other than the battlefield.
        of: Selector,
    },
    /// The smallest count of the objects the selector names among the players the reference names, each player taken as
    /// "you": "each player who controls the fewest creatures" compares their own count with it; zero when no player is
    /// named.
    Smallest {
        /// The players compared.
        who: Ref,
        /// The objects counted for each, written for "you".
        of: Selector,
    },
    /// The most counters of the kind that any one of the players the reference names holds ("the most poison counters
    /// among your opponents"); never the sum, and zero when no player is named.
    HighestCounters {
        /// The players compared.
        who: Ref,
        /// The kind of counter.
        counter: CounterKind,
    },
    /// The life total the players the reference names began the game with (the least of them).
    StartingLife(Ref),
    /// How many turns the players have begun this game (the most of them).
    TurnsTaken(Ref),
    /// The players' life total as the turn began (the most of them).
    LifeAsTurnBegan(Ref),
    /// The cards the filter selects that lie above the source in its owner's graveyard, put there after it ("with three or
    /// more creature cards above it"); with `directly` only the card right above it counts ("with a creature card
    /// directly above it"). 0 when the source is in no graveyard.
    CardsAbove {
        /// Which cards count.
        filter: Selector,
        /// Only the card directly above the source.
        directly: bool,
    },
    /// The most spells one of the players the reference names cast during the previous turn ("no spells were cast last turn":
    /// `EachPlayer`, equal to 0; "a player cast two or more spells last turn": at least 2); 0 before any turn has ended.
    CastLastTurn(Ref),
    /// `Tallied` of the turn that ended last, whoever's it was ("if you lost life last turn", "if an opponent lost life
    /// last turn"); 0 before any turn has ended. Only a count of players: not damage to objects, counters or dungeons.
    TalliedLastTurn {
        /// The players read.
        who: Ref,
        /// What is counted.
        what: TurnTally,
    },
    /// The size of the party of the player the reference names (CR 700.8): the most roles among Cleric, Rogue, Warrior and
    /// Wizard their creatures fill, each creature filling one role and each role once, so 0 to 4; the largest when it names several.
    Party(Ref),
    /// The amount of the event that triggered the ability ("that much", "that many", "the damage dealt"): the damage
    /// dealt, the life gained or lost, the counters put or removed; for a batch ("one or more") how many of its events
    /// the pattern found, and for a batch of damage the damage dealt in all.
    Triggering,
    /// The different sources that dealt damage this turn while one of the players the reference names controlled them,
    /// each object once ("three or more sources you controlled dealt damage this turn"); a source that left and came back
    /// is another.
    SourcesDealtDamage(Ref),
    /// The most damage one source dealt this turn while one of the players the reference names controlled it, all its
    /// damage added up ("if a source you controlled dealt 5 or more damage this turn"); 0 when none dealt any.
    MostDamageBySource(Ref),
    /// The most damage one source dealt to one permanent or player this turn, its hits of that recipient added up ("the
    /// greatest amount of damage dealt by a source to a permanent or player this turn"); 0 when none was dealt.
    R110MostDamageToOne,
    /// The events of the kind this turn whose object the filter selects, counted for the players the reference names
    /// ("the second creature token you created this turn").
    Tally {
        /// The kind of event.
        event: TallyEvent,
        /// The players whose events are counted.
        who: Ref,
        /// The objects the events were about, as they were then; empty selects every one.
        filter: Selector,
    },
    /// The events of the kind this turn that were done to what `to` names, as it is the same object still, by objects the
    /// filter selects as they were then ("an Assassin crewed it this turn"). Only the kinds that keep whom they were done
    /// to count.
    TallyTo {
        /// The kind of event.
        event: TallyEvent,
        /// The objects and players it was done to.
        to: Ref,
        /// The objects that did it, as they were then; empty selects every one.
        filter: Selector,
    },
    /// How many times counters of the kind were put on what `on` names this turn, whatever the number, by the players
    /// `by` names or by anyone ("during any turn you put a lore counter on this Saga").
    CountersPutOn {
        /// The objects the counters were put on.
        on: Ref,
        /// The kind of the counters.
        counter: CounterKind,
        /// Who put them.
        by: Option<Ref>,
    },
    /// How many cards were ever exiled with the permanents named, also those that have left exile since; a token is no
    /// card and a card exiled twice counts twice ("if three or more cards have been exiled with this artifact").
    CardsEverExiledWith(Ref),
    /// The number of colors in the color identity of the commanders the players named have, all together (CR 903.4).
    CommanderColors(Ref),
    /// The numbers the sources named by `on` remember in `slot` (`Effect::RememberValue`), added up; 0 when none is held.
    Remembered {
        /// The object whose memory is read.
        on: Ref,
        /// The name of the memory.
        slot: String,
        /// Only the numbers kept for these players (`Effect::RememberValue` with `per`).
        per: Option<Ref>,
    },
    /// The damage the objects `by` names dealt this turn, after prevention, to the players and objects `to` names, each
    /// dealer as the object it is now (one that left and came back is another): "if it has dealt 10 or more damage to that
    /// player this turn".
    DamageDealtByTo {
        /// The objects that dealt the damage.
        by: Ref,
        /// The players and objects it was dealt to.
        to: Ref,
    },
    /// The damage dealt this turn, after prevention, to the players and objects `to` names (as they were then) by
    /// sources while one of the players `players` names controlled them: "the amount of damage dealt to ~ this turn by
    /// sources they controlled".
    DamageToFromPlayers {
        /// The players and objects it was dealt to.
        to: Ref,
        /// The players who controlled the sources.
        players: Ref,
    },
    /// The damage dealt this turn, after prevention, to the players and objects `to` names (as they were then) by sources
    /// the filter selects as each was when it dealt the damage, one that has left included: "the amount of damage dealt to
    /// this creature this turn by other sources named Blazing Effigy".
    DamageToFromSources {
        /// The players and objects it was dealt to.
        to: Ref,
        /// The sources, judged as they were when they dealt it.
        by: Selector,
    },
    /// How many different sources the selector picks dealt damage this turn to a player or object the reference names, each
    /// judged as it was when it dealt it and counted once however often it did ("a player who was dealt combat damage by
    /// three or more Pirates this turn"): one that left since still counts.
    DamageDealers {
        /// The players and objects it was dealt to.
        to: Ref,
        /// The sources, judged as they were when they dealt it.
        by: Selector,
        /// Only combat damage.
        combat: bool,
    },
    /// The number of the turn, counting from 1 (CR 500).
    TurnNumber,
    /// The stickers on the objects the reference names (CR 123), only those of the kind when one is given ("for each name
    /// sticker on it"); a card keeps its stickers in every zone.
    Stickers {
        /// The objects.
        on: Ref,
        /// Only stickers of this kind.
        kind: Option<crate::ability::StickerKind>,
    },
    /// The spells the players named have cast this game with the same name as the object with the ability, that object
    /// included when it was cast ("if ... you've cast another spell named ~ this game": 2 or more).
    CastSameNameThisGame(Ref),
    /// The times the players named have cycled a card with the same name as the object with the ability this game, that
    /// object included ("if you've cycled a card named ~ four or more times this game").
    CycledSameNameThisGame(Ref),
    /// How many times the controller may put a land card from among the cards their cascade exiled onto the battlefield
    /// tapped: one for each `GameRule::R122CascadeLand` they hold ("As you cascade, you may put a land card ...").
    R122CascadeLands,
    /// `Tally` over the turn that ended last ("if you had another creature enter the battlefield under your control last
    /// turn"); only the kinds kept as objects (`Entered`, `SpellCast`, `Died` and the like), not the records.
    TallyLastTurn {
        /// The kind of event.
        event: TallyEvent,
        /// The players whose events are counted.
        who: Ref,
        /// The objects the events were about, as they were then; empty selects every one.
        filter: Selector,
    },
    /// The stat of the objects of this turn's events of the kind, added up ("the total mana value of other spells you've
    /// cast this turn"); only the kinds kept as objects.
    TallyTotal {
        /// The kind of event.
        event: TallyEvent,
        /// The players whose events are counted.
        who: Ref,
        /// The objects the events were about, as they were then; empty selects every one.
        filter: Selector,
        /// The stat added up.
        stat: StatKind,
    },
    /// How many card types there are among the objects of the turn's log of the kind, as they were then ("for each card
    /// type among permanents you've sacrificed this turn").
    TallyTypes {
        /// The kind of event.
        event: TallyEvent,
        /// The players whose events are counted.
        who: Ref,
        /// The objects the events were about, as they were then; empty selects every one.
        filter: Selector,
    },
    /// The number of unique vowels on the name sticker the resolving spell or ability put on last ("where X is the
    /// number of unique vowels on that sticker"); 0 when it put none.
    StickerVowels,
    /// The name stickers on the objects the reference names whose words pass the test ("for each name sticker on this
    /// Aura with eight or more letters", "that begins with the chosen letter"); a card keeps its stickers in every zone.
    NameStickers {
        /// The objects.
        on: Ref,
        /// The test of a sticker's words.
        words: crate::ability::NameWords,
    },
    /// How many times the letter stands in the words of the name stickers on the objects the reference names, in either
    /// case ("the number of u's in name stickers on this enchantment").
    StickerLetters {
        /// The objects.
        on: Ref,
        /// The letter, one of a to z.
        letter: String,
    },
    /// The total power or toughness of the power and toughness stickers on the objects the reference names ("the total
    /// power of all stickers on permanents you control"); no other sticker has a power or toughness.
    StickerStats {
        /// The objects.
        on: Ref,
        /// `Power` or `Toughness`.
        stat: StatKind,
    },
    /// How many targets the spell or ability that triggered this one has.
    TriggeringTargets,
    /// How many players have lost the game ("for each player who has lost the game").
    PlayersLost,
    /// How many targets the spell being cast has, every specification's targets counted ("for each target"): read by a
    /// cost modifier as the cost is determined (CR 601.2f).
    CastTargets,
    /// How many objects the selector matches among the targets of the spell being cast, each counted once ("for each
    /// creature it targets"): read by a cost modifier as the cost is determined (CR 601.2f).
    CastTargetsOf(Selector),
    /// A result of the latest die roll of the resolving spell or ability ("X, where X is the result", "equal to that result").
    DieResult(DieResult),
    /// The first amount when the condition holds when the effect runs, else the second ("X is 3 if you control a Goblin, else 1").
    When {
        /// The fact checked.
        condition: Box<Condition>,
        /// The amount when it holds.
        then: Box<Amount>,
        /// The amount when it does not.
        otherwise: Box<Amount>,
    },
    /// How much mana was spent to cast the spell the source is or came from: of the one type, or of all types when none is named,
    /// and only the mana of sources of that kind when one is ("mana from a Treasure", tapped before the cast or during it).
    ManaSpent {
        /// The type counted; all mana when none.
        of: Option<ManaType>,
        /// The kind of source the mana came from; any source when none.
        from: Option<Box<SpendFilter>>,
    },
    /// How many different colors of mana the players the reference names hold in their pools, all together.
    ManaColors(Ref),
    /// How many permanents share the value of the characteristic that most of the objects the selector names share
    /// ("the most common color among creatures you control", with `Colors` each color counted once per object); zero when none match.
    MostCommon {
        /// The objects compared.
        of: Selector,
        /// The characteristic.
        stat: StatKind,
    },
    /// A whole number from `min` to `max`, drawn from the game's seeded random stream, so a replay of the log draws it again.
    Random {
        /// The lowest number.
        min: i32,
        /// The highest number.
        max: i32,
    },
    /// How much mana the players the reference names hold in their pools, restricted mana included.
    ManaInPool(Ref),
    /// How much mana of one type the players the reference names hold in their pools ("for each unspent green mana you
    /// have"), restricted mana included.
    ManaInPoolOf {
        /// Whose pools.
        who: Ref,
        /// The type of mana counted.
        mana: ManaType,
    },
    /// How much mana of the types was spent on the payment the trigger event is about ("for each {B} or {R} spent this
    /// way" of a cumulative upkeep paid, CR 702.24a); kept by the trigger.
    R119SpentOnTriggering(Vec<ManaType>),
    /// The doors unlocked among the Rooms the selector names (CR 709.5), both doors of a Room counting twice.
    Doors(Selector),
    /// The number the controller of the source chose as the source entered the battlefield; 0 when it chose none.
    Chosen,
    /// The number the resolution remembered under the name (`Effect::ChooseValue`); 0 for a value that is no number.
    ChosenAs(String),
    /// How many of the objects the reference names satisfy the filter, an object that left the zone judged as it was
    /// (CR 400.7): "the number of Humans among the sacrificed creatures". Zero when the reference names none.
    CountOf {
        /// The objects counted from.
        of: Ref,
        /// What each must satisfy.
        filter: Selector,
    },
    /// The product of the amounts: "X times the number of ...".
    Product(Vec<Amount>),
    /// The amount divided by another, rounded up or down; zero when the divisor is zero or less: "a third of their
    /// life, rounded up", "X divided evenly, rounded down, among the creatures".
    Quotient {
        /// The amount divided.
        of: Box<Amount>,
        /// What it is divided by.
        by: Box<Amount>,
        /// Rounded up; else down.
        up: bool,
    },
    /// How far apart the two amounts are, never negative: "the difference between its power and toughness".
    Difference(Box<Amount>, Box<Amount>),
    /// The amount, but never more than the number ("to a maximum of 10").
    R374AtMost(Box<Amount>, u32),
    /// Any number up to the amount, chosen with the shares of a divided amount (`TargetSpec::divide` alone): "distribute up
    /// to that many counters among".
    DividedUpTo(Box<Amount>),
    /// The inner amount for the caster as the spell was cast ("for each creature you controlled as you cast this spell"); a
    /// copy that was not cast reads it now.
    CountedAsCast(Box<Amount>),
    /// As much again: what a doubling of power or toughness adds, which keeps an amount below zero where every other
    /// change counts it as 0 (CR 107.1b, 701.10b).
    Ce6Doubling(Box<Amount>),
    /// The damage the resolution in progress has dealt to what the reference names so far, after prevention ("each player
    /// dealt damage this way"); zero outside a resolution.
    Ce6DealtThisWayTo(Ref),
    /// A number a booster draft noted for cards of this name; 0 in a game without a draft.
    Drafted(crate::r4711_noted::DraftNote),
    /// The number the first player `by` names chose in the resolution's `ChooseNumbers` remembered under the name; 0
    /// when they chose none ("each player loses life equal to the number of items they revealed").
    R112NumberChosen {
        /// The name of the `ChooseNumbers`.
        name: String,
        /// The player.
        by: Ref,
    },
    /// The greatest count of equal numbers stored on the first object `on` names in the memory slot (`Effect::R112RollStore`):
    /// "the greatest number of stored results on it of the same value"; 0 when none is stored.
    R112MostAlike {
        /// The object.
        on: Ref,
        /// The memory slot.
        slot: String,
    },
    /// How many spells and abilities caused one or more players to guess or to group cards or permanents into a pile this
    /// turn (`Effect::SeparatePiles`, `R112Piles`, `R112GuessNumber`).
    R112GroupedThisTurn,
    /// The number stored at a place of the memory slot of the first object `on` names (`Effect::R112RollStore`), counted
    /// from 0: "the first result"; 0 when nothing is stored there.
    R113Stored {
        /// The object.
        on: Ref,
        /// The memory slot.
        slot: String,
        /// The place of the number, from 0.
        index: u32,
    },
    /// How many of the objects `of` names have a value of the stat that another of them has too: "for each of those cards
    /// that has the same mana value as another card revealed this way".
    R113SharesWithAnother {
        /// The objects.
        of: Ref,
        /// The stat compared.
        stat: StatKind,
    },
    /// The greatest value of the stat among the objects `of` names, each judged as it was when it left (CR 400.7): "the
    /// greatest mana value among cards revealed this way"; zero when it names none.
    R117GreatestOf {
        /// The objects.
        of: Ref,
        /// The stat compared.
        stat: StatKind,
    },
    /// The greatest number the first object `on` names noted this turn (`GameRule::R113NoteExiledManaValue`): "the greatest
    /// number noted for it this turn"; 0 when it noted none.
    R113GreatestNoted {
        /// The object.
        on: Ref,
    },
    /// How many words the first object `on` names has noted (`Effect::R112NoteChosen`): "for each creature type noted for
    /// target permanent you control named Volo's Journal"; 0 when it noted none.
    R113NotedWords {
        /// The object.
        on: Ref,
    },
}

impl Amount {
    /// The default amount: one.
    pub const fn one() -> Amount {
        Amount::Fixed(1)
    }

    /// Whether this is the fixed amount one, so serialization can leave it out.
    pub const fn is_one(&self) -> bool {
        matches!(self, Amount::Fixed(1))
    }

    /// The amount of nothing: zero.
    pub const fn zero() -> Amount {
        Amount::Fixed(0)
    }

    /// Whether this is the fixed amount zero, so serialization can leave it out.
    pub const fn is_zero(&self) -> bool {
        matches!(self, Amount::Fixed(0))
    }

    /// The number of a fixed amount; `None` for any other.
    pub fn fixed(&self) -> Option<u32> {
        match self {
            Amount::Fixed(number) => u32::try_from(*number).ok(),
            _ => None,
        }
    }
}

/// The tagged forms of [`Amount`], read by serde so errors keep their path.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
enum Tagged {
    X,
    Count(Selector),
    Stat {
        of: Ref,
        stat: StatKind,
    },
    Life(Ref),
    CommanderCasts(Ref),
    CastsFromCommand(Ref),
    Speed(Ref),
    Counters {
        on: Ref,
        counter: CounterKind,
    },
    AnyCounters(Ref),
    Sum(Vec<Amount>),
    Times {
        by: i32,
        of: Box<Amount>,
    },
    TwoToThe(Box<Amount>),
    AtMost {
        of: Box<Amount>,
        most: i32,
    },
    Half {
        of: Box<Amount>,
        up: bool,
    },
    Divided,
    EvenShare(Box<Amount>),
    TargetCount(u8),
    Devotion(Vec<Color>),
    ManaSymbols {
        color: Color,
        of: Ref,
    },
    Greatest {
        of: Selector,
        stat: StatKind,
    },
    GreatestCast {
        who: Ref,
        of: Selector,
        stat: StatKind,
    },
    Total {
        of: Selector,
        stat: StatKind,
    },
    Distinct {
        of: Selector,
        stat: StatKind,
    },
    CardTypes(Selector),
    R6702CardTypesOf(Ref),
    Players(Ref),
    LowestLife(Ref),
    HighestLife(Ref),
    LowestHand(Ref),
    LifeLostThisWay,
    R6702FlipStakes,
    DamageDealtThisWay,
    Destroyed(Selector),
    CleDied(Selector),
    Exiled(Selector),
    PhasedOut(Selector),
    Kicks,
    AdditionalPaid,
    R117AdditionalPaidWith(Cost),
    KeywordPaid(PaidKeyword),
    Mutations(Ref),
    Promised,
    ResolvedThisTurn,
    ActivatedThisTurn,
    R6500DevouredMatching(Selector),
    Devoured,
    RemovedThisWay(CounterKind),
    R110RemovedThisWay(CounterKind),
    R119PutThisWay(CounterKind),
    Bound(String),
    CastWith(CastWay),
    ColorsSpent,
    PermanentsGraved,
    Tallied {
        who: Ref,
        what: TurnTally,
    },
    Largest {
        who: Ref,
        of: Selector,
    },
    Smallest {
        who: Ref,
        of: Selector,
    },
    HighestCounters {
        who: Ref,
        counter: CounterKind,
    },
    StartingLife(Ref),
    TurnsTaken(Ref),
    LifeAsTurnBegan(Ref),
    CardsAbove {
        filter: Selector,
        #[serde(default)]
        directly: bool,
    },
    CastLastTurn(Ref),
    TalliedLastTurn {
        who: Ref,
        what: TurnTally,
    },
    Party(Ref),
    Triggering,
    SourcesDealtDamage(Ref),
    MostDamageBySource(Ref),
    R110MostDamageToOne,
    Tally {
        event: TallyEvent,
        who: Ref,
        filter: Selector,
    },
    TallyTo {
        event: TallyEvent,
        to: Ref,
        #[serde(default, skip_serializing_if = "Selector::is_empty")]
        filter: Selector,
    },
    CountersPutOn {
        on: Ref,
        counter: CounterKind,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        by: Option<Ref>,
    },
    CardsEverExiledWith(Ref),
    Remembered {
        on: Ref,
        slot: String,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        per: Option<Ref>,
    },
    DamageDealtByTo {
        by: Ref,
        to: Ref,
    },
    DamageToFromPlayers {
        to: Ref,
        players: Ref,
    },
    DamageToFromSources {
        to: Ref,
        by: Selector,
    },
    DamageDealers {
        to: Ref,
        by: Selector,
        #[serde(default)]
        combat: bool,
    },
    CommanderColors(Ref),
    TurnNumber,
    Stickers {
        on: Ref,
        #[serde(default)]
        kind: Option<crate::ability::StickerKind>,
    },
    StickerVowels,
    NameStickers {
        on: Ref,
        words: crate::ability::NameWords,
    },
    StickerLetters {
        on: Ref,
        letter: String,
    },
    StickerStats {
        on: Ref,
        stat: StatKind,
    },
    CastSameNameThisGame(Ref),
    CycledSameNameThisGame(Ref),
    R122CascadeLands,
    TallyLastTurn {
        event: TallyEvent,
        who: Ref,
        filter: Selector,
    },
    TallyTotal {
        event: TallyEvent,
        who: Ref,
        filter: Selector,
        stat: StatKind,
    },
    TallyTypes {
        event: TallyEvent,
        who: Ref,
        filter: Selector,
    },
    TriggeringTargets,
    PlayersLost,
    CastTargets,
    CastTargetsOf(Selector),
    DieResult(DieResult),
    When {
        condition: Box<Condition>,
        then: Box<Amount>,
        otherwise: Box<Amount>,
    },
    ManaSpent {
        of: Option<ManaType>,
        #[serde(default)]
        from: Option<Box<SpendFilter>>,
    },
    ManaColors(Ref),
    MostCommon {
        of: Selector,
        stat: StatKind,
    },
    Random {
        min: i32,
        max: i32,
    },
    ManaInPool(Ref),
    ManaInPoolOf {
        who: Ref,
        mana: ManaType,
    },
    R119SpentOnTriggering(Vec<ManaType>),
    Doors(Selector),
    Chosen,
    ChosenAs(String),
    CountOf {
        of: Ref,
        filter: Selector,
    },
    Product(Vec<Amount>),
    Quotient {
        of: Box<Amount>,
        by: Box<Amount>,
        up: bool,
    },
    Difference(Box<Amount>, Box<Amount>),
    R374AtMost(Box<Amount>, u32),
    /// Any number up to the amount, chosen with the shares of a divided amount (`TargetSpec::divide` alone): "distribute up
    /// to that many counters among".
    DividedUpTo(Box<Amount>),
    CountedAsCast(Box<Amount>),
    Ce6Doubling(Box<Amount>),
    Ce6DealtThisWayTo(Ref),
    Drafted(crate::r4711_noted::DraftNote),
    R112NumberChosen {
        name: String,
        by: Ref,
    },
    R112MostAlike {
        on: Ref,
        slot: String,
    },
    R112GroupedThisTurn,
    R113Stored {
        on: Ref,
        slot: String,
        index: u32,
    },
    R113SharesWithAnother {
        of: Ref,
        stat: StatKind,
    },
    R117GreatestOf {
        of: Ref,
        stat: StatKind,
    },
    R113GreatestNoted {
        on: Ref,
    },
    R113NotedWords {
        on: Ref,
    },
}

/// The tagged forms of [`Amount`] by reference, written by serde.
#[derive(Serialize)]
enum TaggedRef<'a> {
    X,
    Count(&'a Selector),
    Stat {
        of: &'a Ref,
        stat: StatKind,
    },
    Life(&'a Ref),
    CommanderCasts(&'a Ref),
    CastsFromCommand(&'a Ref),
    Speed(&'a Ref),
    Counters {
        on: &'a Ref,
        counter: &'a CounterKind,
    },
    AnyCounters(&'a Ref),
    Sum(&'a [Amount]),
    Times {
        by: i32,
        of: &'a Amount,
    },
    TwoToThe(&'a Amount),
    AtMost {
        of: &'a Amount,
        most: i32,
    },
    Half {
        of: &'a Amount,
        up: bool,
    },
    Divided,
    EvenShare(&'a Amount),
    TargetCount(u8),
    Devotion(&'a [Color]),
    ManaSymbols {
        color: &'a Color,
        of: &'a Ref,
    },
    Greatest {
        of: &'a Selector,
        stat: StatKind,
    },
    GreatestCast {
        who: &'a Ref,
        of: &'a Selector,
        stat: StatKind,
    },
    Total {
        of: &'a Selector,
        stat: StatKind,
    },
    Distinct {
        of: &'a Selector,
        stat: StatKind,
    },
    CardTypes(&'a Selector),
    R6702CardTypesOf(&'a Ref),
    Players(&'a Ref),
    LowestLife(&'a Ref),
    HighestLife(&'a Ref),
    LowestHand(&'a Ref),
    LifeLostThisWay,
    R6702FlipStakes,
    DamageDealtThisWay,
    Destroyed(&'a Selector),
    CleDied(&'a Selector),
    Exiled(&'a Selector),
    PhasedOut(&'a Selector),
    Kicks,
    AdditionalPaid,
    R117AdditionalPaidWith(&'a Cost),
    KeywordPaid(PaidKeyword),
    Mutations(&'a Ref),
    Promised,
    ResolvedThisTurn,
    ActivatedThisTurn,
    R6500DevouredMatching(&'a Selector),
    Devoured,
    RemovedThisWay(&'a CounterKind),
    R110RemovedThisWay(&'a CounterKind),
    R119PutThisWay(&'a CounterKind),
    Bound(&'a str),
    CastWith(CastWay),
    ColorsSpent,
    PermanentsGraved,
    Tallied {
        who: &'a Ref,
        what: TurnTally,
    },
    Largest {
        who: &'a Ref,
        of: &'a Selector,
    },
    Smallest {
        who: &'a Ref,
        of: &'a Selector,
    },
    HighestCounters {
        who: &'a Ref,
        counter: &'a CounterKind,
    },
    StartingLife(&'a Ref),
    TurnsTaken(&'a Ref),
    LifeAsTurnBegan(&'a Ref),
    CastLastTurn(&'a Ref),
    TalliedLastTurn {
        who: &'a Ref,
        what: TurnTally,
    },
    Party(&'a Ref),
    CardsAbove {
        filter: &'a Selector,
        #[serde(skip_serializing_if = "std::ops::Not::not")]
        directly: bool,
    },
    Triggering,
    SourcesDealtDamage(&'a Ref),
    MostDamageBySource(&'a Ref),
    R110MostDamageToOne,
    Tally {
        event: TallyEvent,
        who: &'a Ref,
        filter: &'a Selector,
    },
    TallyTo {
        event: TallyEvent,
        to: &'a Ref,
        #[serde(skip_serializing_if = "Selector::is_empty")]
        filter: &'a Selector,
    },
    CountersPutOn {
        on: &'a Ref,
        counter: &'a CounterKind,
        #[serde(skip_serializing_if = "Option::is_none")]
        by: Option<&'a Ref>,
    },
    CardsEverExiledWith(&'a Ref),
    Remembered {
        on: &'a Ref,
        slot: &'a str,
        #[serde(skip_serializing_if = "Option::is_none")]
        per: Option<&'a Ref>,
    },
    DamageDealtByTo {
        by: &'a Ref,
        to: &'a Ref,
    },
    DamageToFromPlayers {
        to: &'a Ref,
        players: &'a Ref,
    },
    DamageToFromSources {
        to: &'a Ref,
        by: &'a Selector,
    },
    DamageDealers {
        to: &'a Ref,
        by: &'a Selector,
        #[serde(skip_serializing_if = "std::ops::Not::not")]
        combat: bool,
    },
    CommanderColors(&'a Ref),
    TurnNumber,
    Stickers {
        on: &'a Ref,
        #[serde(skip_serializing_if = "Option::is_none")]
        kind: Option<crate::ability::StickerKind>,
    },
    StickerVowels,
    NameStickers {
        on: &'a Ref,
        words: &'a crate::ability::NameWords,
    },
    StickerLetters {
        on: &'a Ref,
        letter: &'a str,
    },
    StickerStats {
        on: &'a Ref,
        stat: StatKind,
    },
    CastSameNameThisGame(&'a Ref),
    CycledSameNameThisGame(&'a Ref),
    R122CascadeLands,
    TallyLastTurn {
        event: TallyEvent,
        who: &'a Ref,
        filter: &'a Selector,
    },
    TallyTotal {
        event: TallyEvent,
        who: &'a Ref,
        filter: &'a Selector,
        stat: StatKind,
    },
    TallyTypes {
        event: TallyEvent,
        who: &'a Ref,
        filter: &'a Selector,
    },
    TriggeringTargets,
    PlayersLost,
    CastTargets,
    CastTargetsOf(&'a Selector),
    DieResult(DieResult),
    When {
        condition: &'a Condition,
        then: &'a Amount,
        otherwise: &'a Amount,
    },
    ManaSpent {
        of: Option<ManaType>,
        #[serde(skip_serializing_if = "Option::is_none")]
        from: Option<&'a SpendFilter>,
    },
    ManaColors(&'a Ref),
    MostCommon {
        of: &'a Selector,
        stat: StatKind,
    },
    Random {
        min: i32,
        max: i32,
    },
    ManaInPool(&'a Ref),
    ManaInPoolOf {
        who: &'a Ref,
        mana: &'a ManaType,
    },
    R119SpentOnTriggering(&'a Vec<ManaType>),
    Doors(&'a Selector),
    Chosen,
    ChosenAs(&'a String),
    CountOf {
        of: &'a Ref,
        filter: &'a Selector,
    },
    Product(&'a [Amount]),
    Quotient {
        of: &'a Amount,
        by: &'a Amount,
        up: bool,
    },
    Difference(&'a Amount, &'a Amount),
    R374AtMost(&'a Amount, u32),
    DividedUpTo(&'a Amount),
    CountedAsCast(&'a Amount),
    Ce6Doubling(&'a Amount),
    Ce6DealtThisWayTo(&'a Ref),
    Drafted(crate::r4711_noted::DraftNote),
    R112NumberChosen {
        name: &'a String,
        by: &'a Ref,
    },
    R112MostAlike {
        on: &'a Ref,
        slot: &'a String,
    },
    R112GroupedThisTurn,
    R113Stored {
        on: &'a Ref,
        slot: &'a String,
        index: &'a u32,
    },
    R113SharesWithAnother {
        of: &'a Ref,
        stat: &'a StatKind,
    },
    R117GreatestOf {
        of: &'a Ref,
        stat: &'a StatKind,
    },
    R113GreatestNoted {
        on: &'a Ref,
    },
    R113NotedWords {
        on: &'a Ref,
    },
}

impl From<Tagged> for Amount {
    #[allow(clippy::too_many_lines)] // one arm for each tagged form
    fn from(tagged: Tagged) -> Amount {
        match tagged {
            Tagged::X => Amount::X,
            Tagged::Count(selector) => Amount::Count(selector),
            Tagged::Stat { of, stat } => Amount::Stat { of, stat },
            Tagged::Life(who) => Amount::Life(who),
            Tagged::CommanderCasts(who) => Amount::CommanderCasts(who),
            Tagged::CastsFromCommand(what) => Amount::CastsFromCommand(what),
            Tagged::Speed(who) => Amount::Speed(who),
            Tagged::Counters { on, counter } => Amount::Counters { on, counter },
            Tagged::AnyCounters(on) => Amount::AnyCounters(on),
            Tagged::Sum(parts) => Amount::Sum(parts),
            Tagged::Times { by, of } => Amount::Times { by, of },
            Tagged::TwoToThe(of) => Amount::TwoToThe(of),
            Tagged::AtMost { of, most } => Amount::AtMost { of, most },
            Tagged::Half { of, up } => Amount::Half { of, up },
            Tagged::Divided => Amount::Divided,
            Tagged::EvenShare(total) => Amount::EvenShare(total),
            Tagged::TargetCount(index) => Amount::TargetCount(index),
            Tagged::Devotion(colors) => Amount::Devotion(colors),
            Tagged::ManaSymbols { color, of } => Amount::ManaSymbols { color, of },
            Tagged::Greatest { of, stat } => Amount::Greatest { of, stat },
            Tagged::GreatestCast { who, of, stat } => Amount::GreatestCast { who, of, stat },
            Tagged::Total { of, stat } => Amount::Total { of, stat },
            Tagged::CardTypes(of) => Amount::CardTypes(of),
            Tagged::R6702CardTypesOf(of) => Amount::R6702CardTypesOf(of),
            Tagged::Players(who) => Amount::Players(who),
            Tagged::LowestLife(who) => Amount::LowestLife(who),
            Tagged::HighestLife(who) => Amount::HighestLife(who),
            Tagged::LowestHand(who) => Amount::LowestHand(who),
            Tagged::LifeLostThisWay => Amount::LifeLostThisWay,
            Tagged::R6702FlipStakes => Amount::R6702FlipStakes,
            Tagged::DamageDealtThisWay => Amount::DamageDealtThisWay,
            Tagged::Distinct { of, stat } => Amount::Distinct { of, stat },
            Tagged::Destroyed(of) => Amount::Destroyed(of),
            Tagged::CleDied(of) => Amount::CleDied(of),
            Tagged::Exiled(of) => Amount::Exiled(of),
            Tagged::PhasedOut(of) => Amount::PhasedOut(of),
            Tagged::Kicks => Amount::Kicks,
            Tagged::AdditionalPaid => Amount::AdditionalPaid,
            Tagged::R117AdditionalPaidWith(cost) => Amount::R117AdditionalPaidWith(cost),
            Tagged::KeywordPaid(keyword) => Amount::KeywordPaid(keyword),
            Tagged::Mutations(of) => Amount::Mutations(of),
            Tagged::Promised => Amount::Promised,
            Tagged::ResolvedThisTurn => Amount::ResolvedThisTurn,
            Tagged::ActivatedThisTurn => Amount::ActivatedThisTurn,
            Tagged::R6500DevouredMatching(filter) => Amount::R6500DevouredMatching(filter),
            Tagged::Devoured => Amount::Devoured,
            Tagged::RemovedThisWay(counter) => Amount::RemovedThisWay(counter),
            Tagged::R110RemovedThisWay(counter) => Amount::R110RemovedThisWay(counter),
            Tagged::R119PutThisWay(counter) => Amount::R119PutThisWay(counter),
            Tagged::Bound(name) => Amount::Bound(name),
            Tagged::CastWith(way) => Amount::CastWith(way),
            Tagged::ColorsSpent => Amount::ColorsSpent,
            Tagged::PermanentsGraved => Amount::PermanentsGraved,
            Tagged::Tallied { who, what } => Amount::Tallied { who, what },
            Tagged::Largest { who, of } => Amount::Largest { who, of },
            Tagged::Smallest { who, of } => Amount::Smallest { who, of },
            Tagged::HighestCounters { who, counter } => Amount::HighestCounters { who, counter },
            Tagged::StartingLife(who) => Amount::StartingLife(who),
            Tagged::TurnsTaken(who) => Amount::TurnsTaken(who),
            Tagged::LifeAsTurnBegan(who) => Amount::LifeAsTurnBegan(who),
            Tagged::CastLastTurn(who) => Amount::CastLastTurn(who),
            Tagged::TalliedLastTurn { who, what } => Amount::TalliedLastTurn { who, what },
            Tagged::Party(who) => Amount::Party(who),
            Tagged::CardsAbove { filter, directly } => Amount::CardsAbove { filter, directly },
            Tagged::Triggering => Amount::Triggering,
            Tagged::R110MostDamageToOne => Amount::R110MostDamageToOne,
            Tagged::DieResult(which) => Amount::DieResult(which),
            Tagged::Tally { event, who, filter } => Amount::Tally { event, who, filter },
            Tagged::TallyTo { event, to, filter } => Amount::TallyTo { event, to, filter },
            Tagged::CountersPutOn { on, counter, by } => Amount::CountersPutOn { on, counter, by },
            Tagged::CardsEverExiledWith(on) => Amount::CardsEverExiledWith(on),
            Tagged::Remembered { on, slot, per } => Amount::Remembered { on, slot, per },
            Tagged::DamageDealtByTo { by, to } => Amount::DamageDealtByTo { by, to },
            Tagged::DamageToFromPlayers { to, players } => {
                Amount::DamageToFromPlayers { to, players }
            }
            Tagged::DamageToFromSources { to, by } => Amount::DamageToFromSources { to, by },
            Tagged::DamageDealers { to, by, combat } => Amount::DamageDealers { to, by, combat },
            Tagged::CommanderColors(who) => Amount::CommanderColors(who),
            Tagged::SourcesDealtDamage(who) => Amount::SourcesDealtDamage(who),
            Tagged::MostDamageBySource(who) => Amount::MostDamageBySource(who),
            Tagged::TurnNumber => Amount::TurnNumber,
            Tagged::Stickers { on, kind } => Amount::Stickers { on, kind },
            Tagged::StickerVowels => Amount::StickerVowels,
            Tagged::NameStickers { on, words } => Amount::NameStickers { on, words },
            Tagged::StickerLetters { on, letter } => Amount::StickerLetters { on, letter },
            Tagged::StickerStats { on, stat } => Amount::StickerStats { on, stat },
            Tagged::CastSameNameThisGame(who) => Amount::CastSameNameThisGame(who),
            Tagged::CycledSameNameThisGame(who) => Amount::CycledSameNameThisGame(who),
            Tagged::R122CascadeLands => Amount::R122CascadeLands,
            Tagged::TallyLastTurn { event, who, filter } => {
                Amount::TallyLastTurn { event, who, filter }
            }
            Tagged::TallyTotal {
                event,
                who,
                filter,
                stat,
            } => Amount::TallyTotal {
                event,
                who,
                filter,
                stat,
            },
            Tagged::TallyTypes { event, who, filter } => Amount::TallyTypes { event, who, filter },
            Tagged::TriggeringTargets => Amount::TriggeringTargets,
            Tagged::PlayersLost => Amount::PlayersLost,
            Tagged::CastTargets => Amount::CastTargets,
            Tagged::CastTargetsOf(selector) => Amount::CastTargetsOf(selector),
            Tagged::When {
                condition,
                then,
                otherwise,
            } => Amount::When {
                condition,
                then,
                otherwise,
            },
            Tagged::ManaSpent { of, from } => Amount::ManaSpent { of, from },
            Tagged::ManaColors(who) => Amount::ManaColors(who),
            Tagged::MostCommon { of, stat } => Amount::MostCommon { of, stat },
            Tagged::Random { min, max } => Amount::Random { min, max },
            Tagged::ManaInPool(who) => Amount::ManaInPool(who),
            Tagged::ManaInPoolOf { who, mana } => Amount::ManaInPoolOf { who, mana },
            Tagged::R119SpentOnTriggering(of) => Amount::R119SpentOnTriggering(of),
            Tagged::Doors(of) => Amount::Doors(of),
            Tagged::Chosen => Amount::Chosen,
            Tagged::ChosenAs(name) => Amount::ChosenAs(name),
            Tagged::CountOf { of, filter } => Amount::CountOf { of, filter },
            Tagged::Product(parts) => Amount::Product(parts),
            Tagged::Quotient { of, by, up } => Amount::Quotient { of, by, up },
            Tagged::Difference(left, right) => Amount::Difference(left, right),
            Tagged::R374AtMost(inner, most) => Amount::R374AtMost(inner, most),
            Tagged::DividedUpTo(inner) => Amount::DividedUpTo(inner),
            Tagged::CountedAsCast(inner) => Amount::CountedAsCast(inner),
            Tagged::Ce6Doubling(inner) => Amount::Ce6Doubling(inner),
            Tagged::Ce6DealtThisWayTo(to) => Amount::Ce6DealtThisWayTo(to),
            Tagged::Drafted(note) => Amount::Drafted(note),
            Tagged::R112NumberChosen { name, by } => Amount::R112NumberChosen { name, by },
            Tagged::R112MostAlike { on, slot } => Amount::R112MostAlike { on, slot },
            Tagged::R112GroupedThisTurn => Amount::R112GroupedThisTurn,
            Tagged::R113Stored { on, slot, index } => Amount::R113Stored { on, slot, index },
            Tagged::R113SharesWithAnother { of, stat } => {
                Amount::R113SharesWithAnother { of, stat }
            }
            Tagged::R117GreatestOf { of, stat } => Amount::R117GreatestOf { of, stat },
            Tagged::R113GreatestNoted { on } => Amount::R113GreatestNoted { on },
            Tagged::R113NotedWords { on } => Amount::R113NotedWords { on },
        }
    }
}

impl Serialize for Amount {
    // One arm for each variant of the amount.
    #[allow(clippy::too_many_lines)]
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        match self {
            Amount::Fixed(n) => serializer.serialize_i32(*n),
            Amount::X => TaggedRef::X.serialize(serializer),
            Amount::Count(selector) => TaggedRef::Count(selector).serialize(serializer),
            Amount::Stat { of, stat } => TaggedRef::Stat { of, stat: *stat }.serialize(serializer),
            Amount::Life(who) => TaggedRef::Life(who).serialize(serializer),
            Amount::CommanderCasts(who) => TaggedRef::CommanderCasts(who).serialize(serializer),
            Amount::CastsFromCommand(what) => {
                TaggedRef::CastsFromCommand(what).serialize(serializer)
            }
            Amount::Speed(who) => TaggedRef::Speed(who).serialize(serializer),
            Amount::Counters { on, counter } => {
                TaggedRef::Counters { on, counter }.serialize(serializer)
            }
            Amount::AnyCounters(on) => TaggedRef::AnyCounters(on).serialize(serializer),
            Amount::Sum(parts) => TaggedRef::Sum(parts).serialize(serializer),
            Amount::Times { by, of } => TaggedRef::Times { by: *by, of }.serialize(serializer),
            Amount::TwoToThe(of) => TaggedRef::TwoToThe(of).serialize(serializer),
            Amount::AtMost { of, most } => {
                TaggedRef::AtMost { of, most: *most }.serialize(serializer)
            }
            Amount::Half { of, up } => TaggedRef::Half { of, up: *up }.serialize(serializer),
            Amount::Divided => TaggedRef::Divided.serialize(serializer),
            Amount::EvenShare(total) => TaggedRef::EvenShare(total).serialize(serializer),
            Amount::TargetCount(index) => TaggedRef::TargetCount(*index).serialize(serializer),
            Amount::Devotion(colors) => TaggedRef::Devotion(colors).serialize(serializer),
            Amount::ManaSymbols { color, of } => {
                TaggedRef::ManaSymbols { color, of }.serialize(serializer)
            }
            Amount::Greatest { of, stat } => {
                TaggedRef::Greatest { of, stat: *stat }.serialize(serializer)
            }
            Amount::GreatestCast { who, of, stat } => TaggedRef::GreatestCast {
                who,
                of,
                stat: *stat,
            }
            .serialize(serializer),
            Amount::Total { of, stat } => {
                TaggedRef::Total { of, stat: *stat }.serialize(serializer)
            }
            Amount::CardTypes(of) => TaggedRef::CardTypes(of).serialize(serializer),
            Amount::R6702CardTypesOf(of) => TaggedRef::R6702CardTypesOf(of).serialize(serializer),
            Amount::Players(who) => TaggedRef::Players(who).serialize(serializer),
            Amount::LowestLife(who) => TaggedRef::LowestLife(who).serialize(serializer),
            Amount::HighestLife(who) => TaggedRef::HighestLife(who).serialize(serializer),
            Amount::LowestHand(who) => TaggedRef::LowestHand(who).serialize(serializer),
            Amount::LifeLostThisWay => TaggedRef::LifeLostThisWay.serialize(serializer),
            Amount::R6702FlipStakes => TaggedRef::R6702FlipStakes.serialize(serializer),
            Amount::DamageDealtThisWay => TaggedRef::DamageDealtThisWay.serialize(serializer),
            Amount::Distinct { of, stat } => {
                TaggedRef::Distinct { of, stat: *stat }.serialize(serializer)
            }
            Amount::Destroyed(of) => TaggedRef::Destroyed(of).serialize(serializer),
            Amount::CleDied(of) => TaggedRef::CleDied(of).serialize(serializer),
            Amount::Exiled(of) => TaggedRef::Exiled(of).serialize(serializer),
            Amount::PhasedOut(of) => TaggedRef::PhasedOut(of).serialize(serializer),
            Amount::Kicks => TaggedRef::Kicks.serialize(serializer),
            Amount::AdditionalPaid => TaggedRef::AdditionalPaid.serialize(serializer),
            Amount::R117AdditionalPaidWith(cost) => {
                TaggedRef::R117AdditionalPaidWith(cost).serialize(serializer)
            }
            Amount::KeywordPaid(keyword) => TaggedRef::KeywordPaid(*keyword).serialize(serializer),
            Amount::Mutations(of) => TaggedRef::Mutations(of).serialize(serializer),
            Amount::Promised => TaggedRef::Promised.serialize(serializer),
            Amount::ResolvedThisTurn => TaggedRef::ResolvedThisTurn.serialize(serializer),
            Amount::ActivatedThisTurn => TaggedRef::ActivatedThisTurn.serialize(serializer),
            Amount::R6500DevouredMatching(filter) => {
                TaggedRef::R6500DevouredMatching(filter).serialize(serializer)
            }
            Amount::Devoured => TaggedRef::Devoured.serialize(serializer),
            Amount::RemovedThisWay(counter) => {
                TaggedRef::RemovedThisWay(counter).serialize(serializer)
            }
            Amount::R110RemovedThisWay(counter) => {
                TaggedRef::R110RemovedThisWay(counter).serialize(serializer)
            }
            Amount::R119PutThisWay(counter) => {
                TaggedRef::R119PutThisWay(counter).serialize(serializer)
            }
            Amount::Bound(name) => TaggedRef::Bound(name).serialize(serializer),
            Amount::CastWith(way) => TaggedRef::CastWith(*way).serialize(serializer),
            Amount::ColorsSpent => TaggedRef::ColorsSpent.serialize(serializer),
            Amount::PermanentsGraved => TaggedRef::PermanentsGraved.serialize(serializer),
            Amount::Tallied { who, what } => {
                TaggedRef::Tallied { who, what: *what }.serialize(serializer)
            }
            Amount::Largest { who, of } => TaggedRef::Largest { who, of }.serialize(serializer),
            Amount::Smallest { who, of } => TaggedRef::Smallest { who, of }.serialize(serializer),
            Amount::HighestCounters { who, counter } => {
                TaggedRef::HighestCounters { who, counter }.serialize(serializer)
            }
            Amount::StartingLife(who) => TaggedRef::StartingLife(who).serialize(serializer),
            Amount::TurnsTaken(who) => TaggedRef::TurnsTaken(who).serialize(serializer),
            Amount::LifeAsTurnBegan(who) => TaggedRef::LifeAsTurnBegan(who).serialize(serializer),
            Amount::CastLastTurn(who) => TaggedRef::CastLastTurn(who).serialize(serializer),
            Amount::TalliedLastTurn { who, what } => {
                TaggedRef::TalliedLastTurn { who, what: *what }.serialize(serializer)
            }
            Amount::Party(who) => TaggedRef::Party(who).serialize(serializer),
            Amount::CardsAbove { filter, directly } => TaggedRef::CardsAbove {
                filter,
                directly: *directly,
            }
            .serialize(serializer),
            Amount::Triggering => TaggedRef::Triggering.serialize(serializer),
            Amount::R110MostDamageToOne => TaggedRef::R110MostDamageToOne.serialize(serializer),
            Amount::DieResult(which) => TaggedRef::DieResult(*which).serialize(serializer),
            Amount::TallyTo { event, to, filter } => TaggedRef::TallyTo {
                event: *event,
                to,
                filter,
            }
            .serialize(serializer),
            Amount::CountersPutOn { on, counter, by } => TaggedRef::CountersPutOn {
                on,
                counter,
                by: by.as_ref(),
            }
            .serialize(serializer),
            Amount::CardsEverExiledWith(on) => {
                TaggedRef::CardsEverExiledWith(on).serialize(serializer)
            }
            Amount::Tally { event, who, filter } => TaggedRef::Tally {
                event: *event,
                who,
                filter,
            }
            .serialize(serializer),
            Amount::Remembered { on, slot, per } => TaggedRef::Remembered {
                on,
                slot,
                per: per.as_ref(),
            }
            .serialize(serializer),
            Amount::DamageToFromPlayers { to, players } => {
                TaggedRef::DamageToFromPlayers { to, players }.serialize(serializer)
            }
            Amount::DamageToFromSources { to, by } => {
                TaggedRef::DamageToFromSources { to, by }.serialize(serializer)
            }
            Amount::DamageDealers { to, by, combat } => {
                let combat = *combat;
                TaggedRef::DamageDealers { to, by, combat }.serialize(serializer)
            }
            Amount::DamageDealtByTo { by, to } => {
                TaggedRef::DamageDealtByTo { by, to }.serialize(serializer)
            }
            Amount::CommanderColors(who) => TaggedRef::CommanderColors(who).serialize(serializer),
            Amount::MostDamageBySource(who) => {
                TaggedRef::MostDamageBySource(who).serialize(serializer)
            }
            Amount::SourcesDealtDamage(who) => {
                TaggedRef::SourcesDealtDamage(who).serialize(serializer)
            }
            Amount::TurnNumber => TaggedRef::TurnNumber.serialize(serializer),
            Amount::Stickers { on, kind } => {
                TaggedRef::Stickers { on, kind: *kind }.serialize(serializer)
            }
            Amount::StickerVowels => TaggedRef::StickerVowels.serialize(serializer),
            Amount::NameStickers { on, words } => {
                TaggedRef::NameStickers { on, words }.serialize(serializer)
            }
            Amount::StickerStats { on, stat } => {
                TaggedRef::StickerStats { on, stat: *stat }.serialize(serializer)
            }
            Amount::StickerLetters { on, letter } => {
                TaggedRef::StickerLetters { on, letter }.serialize(serializer)
            }
            Amount::CastSameNameThisGame(who) => {
                TaggedRef::CastSameNameThisGame(who).serialize(serializer)
            }
            Amount::CycledSameNameThisGame(who) => {
                TaggedRef::CycledSameNameThisGame(who).serialize(serializer)
            }
            Amount::R122CascadeLands => TaggedRef::R122CascadeLands.serialize(serializer),
            Amount::TallyLastTurn { event, who, filter } => TaggedRef::TallyLastTurn {
                event: *event,
                who,
                filter,
            }
            .serialize(serializer),
            Amount::TallyTotal {
                event,
                who,
                filter,
                stat,
            } => TaggedRef::TallyTotal {
                event: *event,
                who,
                filter,
                stat: *stat,
            }
            .serialize(serializer),
            Amount::TallyTypes { event, who, filter } => TaggedRef::TallyTypes {
                event: *event,
                who,
                filter,
            }
            .serialize(serializer),
            Amount::TriggeringTargets => TaggedRef::TriggeringTargets.serialize(serializer),
            Amount::PlayersLost => TaggedRef::PlayersLost.serialize(serializer),
            Amount::CastTargets => TaggedRef::CastTargets.serialize(serializer),
            Amount::CastTargetsOf(selector) => {
                TaggedRef::CastTargetsOf(selector).serialize(serializer)
            }
            Amount::When {
                condition,
                then,
                otherwise,
            } => TaggedRef::When {
                condition,
                then,
                otherwise,
            }
            .serialize(serializer),
            Amount::ManaSpent { of, from } => TaggedRef::ManaSpent {
                of: *of,
                from: from.as_deref(),
            }
            .serialize(serializer),
            Amount::ManaColors(who) => TaggedRef::ManaColors(who).serialize(serializer),
            Amount::MostCommon { of, stat } => {
                TaggedRef::MostCommon { of, stat: *stat }.serialize(serializer)
            }
            Amount::Random { min, max } => TaggedRef::Random {
                min: *min,
                max: *max,
            }
            .serialize(serializer),
            Amount::ManaInPool(who) => TaggedRef::ManaInPool(who).serialize(serializer),
            Amount::ManaInPoolOf { who, mana } => {
                TaggedRef::ManaInPoolOf { who, mana }.serialize(serializer)
            }
            Amount::R119SpentOnTriggering(of) => {
                TaggedRef::R119SpentOnTriggering(of).serialize(serializer)
            }
            Amount::Doors(of) => TaggedRef::Doors(of).serialize(serializer),
            Amount::Chosen => TaggedRef::Chosen.serialize(serializer),
            Amount::ChosenAs(name) => TaggedRef::ChosenAs(name).serialize(serializer),
            Amount::CountOf { of, filter } => {
                TaggedRef::CountOf { of, filter }.serialize(serializer)
            }
            Amount::Product(parts) => TaggedRef::Product(parts).serialize(serializer),
            Amount::Quotient { of, by, up } => {
                TaggedRef::Quotient { of, by, up: *up }.serialize(serializer)
            }
            Amount::Difference(left, right) => {
                TaggedRef::Difference(left, right).serialize(serializer)
            }
            Amount::DividedUpTo(inner) => TaggedRef::DividedUpTo(inner).serialize(serializer),
            Amount::R374AtMost(inner, most) => {
                TaggedRef::R374AtMost(inner, *most).serialize(serializer)
            }
            Amount::CountedAsCast(inner) => TaggedRef::CountedAsCast(inner).serialize(serializer),
            Amount::Ce6Doubling(inner) => TaggedRef::Ce6Doubling(inner).serialize(serializer),
            Amount::Ce6DealtThisWayTo(to) => TaggedRef::Ce6DealtThisWayTo(to).serialize(serializer),
            Amount::Drafted(note) => TaggedRef::Drafted(*note).serialize(serializer),
            Amount::R112NumberChosen { name, by } => {
                TaggedRef::R112NumberChosen { name, by }.serialize(serializer)
            }
            Amount::R112MostAlike { on, slot } => {
                TaggedRef::R112MostAlike { on, slot }.serialize(serializer)
            }
            Amount::R112GroupedThisTurn => TaggedRef::R112GroupedThisTurn.serialize(serializer),
            Amount::R113Stored { on, slot, index } => {
                TaggedRef::R113Stored { on, slot, index }.serialize(serializer)
            }
            Amount::R113SharesWithAnother { of, stat } => {
                TaggedRef::R113SharesWithAnother { of, stat }.serialize(serializer)
            }
            Amount::R117GreatestOf { of, stat } => {
                TaggedRef::R117GreatestOf { of, stat }.serialize(serializer)
            }
            Amount::R113GreatestNoted { on } => {
                TaggedRef::R113GreatestNoted { on }.serialize(serializer)
            }
            Amount::R113NotedWords { on } => TaggedRef::R113NotedWords { on }.serialize(serializer),
        }
    }
}

struct AmountVisitor;

impl<'de> Visitor<'de> for AmountVisitor {
    type Value = Amount;

    fn expecting(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("a number, \"X\", \"Divided\", or a one-key map such as {\"Count\": [...]}")
    }

    fn visit_i64<E: de::Error>(self, value: i64) -> Result<Amount, E> {
        i32::try_from(value)
            .map(Amount::Fixed)
            .map_err(|_| E::custom(format!("amount {value} is out of range")))
    }

    fn visit_u64<E: de::Error>(self, value: u64) -> Result<Amount, E> {
        i32::try_from(value)
            .map(Amount::Fixed)
            .map_err(|_| E::custom(format!("amount {value} is out of range")))
    }

    fn visit_str<E: de::Error>(self, value: &str) -> Result<Amount, E> {
        Tagged::deserialize(de::value::StrDeserializer::<E>::new(value)).map(Amount::from)
    }

    fn visit_map<A: MapAccess<'de>>(self, map: A) -> Result<Amount, A::Error> {
        Tagged::deserialize(de::value::MapAccessDeserializer::new(map)).map(Amount::from)
    }
}

impl<'de> Deserialize<'de> for Amount {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Amount, D::Error> {
        deserializer.deserialize_any(AmountVisitor)
    }
}

/// A fact about the game, true or false when it is checked.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub enum Condition {
    /// The condition is false.
    Not(Box<Condition>),
    /// The spell the reference names would destroy a permanent the selector picks if it resolved now (CR 701.8, the
    /// Equinox rulings): "if it would destroy a land you control". Only a destruction the spell itself names counts, with
    /// its targets as chosen; one left to a choice, a chance or a game rule does not.
    R7018WouldDestroy {
        /// The spell.
        spell: Ref,
        /// The permanents.
        what: Selector,
    },
    /// Every condition is true.
    All(Vec<Condition>),
    /// At least one condition is true.
    Any(Vec<Condition>),
    /// Two amounts compare this way.
    Compare {
        /// The left amount.
        left: Amount,
        /// The comparison.
        op: Cmp,
        /// The right amount.
        right: Amount,
    },
    /// The referenced object has the selector's characteristics (its zone is ignored).
    Matches {
        /// The object tested.
        subject: Ref,
        /// The predicates it must satisfy.
        selector: Selector,
    },
    /// "You" (the player tested, in a `PlayersWhere`) were dealt damage this game by a source the selector matches as it
    /// was when it dealt it ("each opponent dealt combat damage this game by a creature named ~", "target opponent
    /// previously dealt damage by it": an object that left and came back is another); only combat damage with `combat`.
    DamagedThisGameBy {
        /// The sources, as they were when they dealt the damage.
        by: Selector,
        /// Only combat damage.
        #[serde(default, skip_serializing_if = "crate::effect::is_false")]
        combat: bool,
    },
    /// The inner condition is checked as the ability triggers and not again as it resolves (an "if" that is no intervening
    /// "if", Forge's `NoResolvingCheck`).
    AtTrigger(Box<Condition>),
    /// The number of referenced objects that have the selector's characteristics (zone ignored) compares this way.
    CountOf {
        /// The objects counted.
        subject: Ref,
        /// The predicates each must satisfy.
        selector: Selector,
        /// The comparison.
        op: Cmp,
        /// The amount compared with.
        right: Amount,
    },
    /// The spell was kicked (any kicker cost was paid); a permanent and its abilities read the spell it came from.
    Kicked,
    /// The spell was kicked with this one of its kicker costs ('Kicker {W} and/or {2}{B}'): "if it was kicked with its {W}
    /// kicker"; a permanent and its abilities read the spell it came from.
    KickedWith(Cost),
    /// The optional additional cost of the spell ("As an additional cost to cast this spell, you may ...") was paid; a
    /// permanent and its abilities read the spell it came from.
    AdditionalCostPaid,
    /// The spell was cast for this alternative cost; a permanent and its abilities read the spell it came from.
    CastWith(CastWay),
    /// The spell is cast by the resolution of an ability of its own card ("It costs {4} less to cast this way." of a card
    /// that gains "you may cast it"): the cost modifier of a granted cast.
    R112CastByOwnAbility,
    /// At least `least` mana from sources of the kind was spent to cast the spell or activate the ability, mana abilities
    /// included, that the trigger event is about ("if mana from a Treasure was spent to cast it or activate it", CR 601.2h,
    /// 602.2b); kept by the trigger, so it holds on resolution after that spell or ability is gone.
    R113SpentFromTriggering {
        /// The kind of source.
        from: crate::spend::SpendFilter,
        /// The fewest mana from such sources.
        least: u32,
    },
    /// The spell was cast at a time its caster couldn't have cast a sorcery (CR 307.1): another turn, a step that is no
    /// main phase or a stack that held more; a permanent and its abilities read the spell it came from.
    CastOffSorceryTiming,
    /// The inner condition held for the caster as the spell was cast ("if you controlled a Dragon as you cast this spell");
    /// a permanent and its abilities read the spell it came from.
    AsCast(Box<Condition>),
    /// The inner condition holds for the spell as its announcement ends, read with its X and its targets (CR 601.2e): the
    /// condition of a permission to cast it as though it had flash ("if it targets a permanent you control", "if X is 3 or
    /// less"); it is taken to hold before then, so the cast may begin.
    R401OnCast(Box<Condition>),
    /// The spell being announced has a target the selector picks: "it targets a commander".
    R401Targets(crate::refs::Selector),
    /// At least one mana of this type was spent to cast the spell (CR 601.2h): "if {R} was spent to cast this spell"; a
    /// permanent and its abilities read the spell it came from, as the mana it was cast with.
    ManaSpent(ManaType),
    /// It is the controller's turn.
    YourTurn,
    /// The turn is an extra turn (CR 500.7): "~ can't attack during extra turns".
    ExtraTurn,
    /// The player the reference names (all of them when it names several) took the first turn of the game.
    StartingPlayer(Ref),
    /// "You" are one of the players the reference names: inside a `PlayersWhere` test, the player tested ("each other
    /// opponent" is each opponent not among "that player").
    Among(Ref),
    /// A player the reference names (any of them when it names several) searched their own zone of that kind earlier in
    /// this resolution, whether or not they found a card ("If you search your library this way, shuffle").
    Searched {
        /// Who searched; the controller when absent.
        #[serde(default = "Ref::you", skip_serializing_if = "Ref::is_you")]
        who: Ref,
        /// The zone searched.
        zone: ZoneKind,
    },
    /// The word the resolution's `ChooseValue` of words bound under the name is this one ("on the top or bottom"): false
    /// when nothing was chosen.
    ChosenWord {
        /// The name the word was bound to.
        name: String,
        /// The word asked about.
        word: String,
    },
    /// The source's controller chose this word as the source entered the battlefield (`ReplaceBy::ChooseWord`, a
    /// Siege's "Khans"): false for a permanent that entered without the choice.
    EnteredAs(String),
    /// The effect just before this one in its list was carried out in full ("if you do"): a "may" that was
    /// accepted, a cost that was paid, cards that were moved.
    Performed,
    /// "You" paid this turn to ignore the effects of the source (`GameRule::PayToIgnore`); inside a `PlayersWhere`, the
    /// player tested did.
    PaidToIgnore,
    /// A player the reference names paid this turn to ignore the effects of the source (`GameRule::PayToIgnoreBy`):
    /// "enchanted creature can't attack" holds until the creature's controller pays.
    PaidToIgnoreBy(Ref),
    /// A player the reference names is the monarch (CR 724): any of them when it names several, so `EachPlayer` is "there is a
    /// monarch" and its `Not` "there is no monarch".
    Monarch(Ref),
    /// A player the reference names has the initiative (CR 725, "if you have the initiative").
    Initiative(Ref),
    /// A player the reference names has completed a dungeon this game (CR 309.7, "if you've completed a dungeon").
    CompletedDungeon(Ref),
    /// A player the reference names was the monarch as the turn began: the designation they held before anything in the
    /// turn changed it ("if you were the monarch as the turn began").
    MonarchAtTurnStart(Ref),
    /// A player the reference names attacked you (not a planeswalker you control) during their latest finished turn
    /// ("if a player attacked you during their last turn").
    AttackedYouLastTurn(Ref),
    /// "You" attacked a player the reference names, or a planeswalker they controlled as it was attacked, this turn: in a
    /// `PlayersWhere` test over opponents with `Ref::Asker`, "each opponent who attacked you or a planeswalker you
    /// control this turn".
    R123AttackedThisTurn(Ref),
    /// The player has the city's blessing (CR 702.131).
    CitysBlessing(Ref),
    /// A player the reference names has an enduring story (storied).
    EnduringStory(Ref),
    /// A player the reference names was dealt combat damage since their latest turn ended ("if you haven't been dealt combat
    /// damage since your last turn" is its negation).
    CombatDamagedSinceLastTurn(Ref),
    /// In the vote that triggered the ability (`TriggerPattern::Did` with `FinishedVoting`), "you" voted for a choice a
    /// player `with` names voted for (`same`), or for a choice none of them voted for ("each opponent who voted for a
    /// choice you didn't vote for").
    VotedAs {
        /// The players whose votes are compared with those of "you".
        with: Ref,
        /// A shared choice when true; a choice they did not vote for when false.
        same: bool,
    },
    /// A player the reference names has max speed, a speed of 4 (CR 702.179): "Max speed — ...".
    MaxSpeed(Ref),
    /// It is day (CR 726): "if it's day".
    IsDay,
    /// It is night (CR 726): "if it's night".
    IsNight,
    /// It is neither day nor night (CR 726.2): before a card or a permanent with daybound or nightbound has made it day.
    NeitherDayNorNight,
    /// The referenced permanents are controlled by the controller and came under their control since their last turn began (echo, CR 702.30a): read in the upkeep, once that turn has begun.
    NewlyControlled(Ref),
    /// A requirement made the referenced creature attack in the combat in progress (goad, "attacks each combat if able",
    /// CR 508.1d), as attackers were declared: "if that creature had to attack this combat".
    P158HadToAttack(Ref),
    /// The turn is in this step or main phase: "Activate only during the declare blockers step" (with `YourTurn` for
    /// "during your upkeep").
    Step(Step),
    /// The turn has not reached its declare attackers step: "Activate only ... before attackers are declared".
    BeforeAttackers,
    /// The turn has not reached a combat damage step, in any of its combat phases: "Cast this spell only before the
    /// combat damage step" (CR 506.7).
    Cle2BeforeCombatDamage,
    /// The turn is in its combat phase after blockers are declared: "Activate only during combat after blockers are
    /// declared" (the declare blockers step, the combat damage steps and the end of combat step).
    AfterBlockers,
    /// The turn is in its combat phase: "Activate only during combat".
    InCombat,
    /// The turn is in the first combat phase it has had: "if it's the first combat phase of the turn" (CR 500.8).
    FirstCombat,
    /// The current step is the first of its kind this turn, before any added one: "if it's the first end step of the
    /// turn", "at the beginning of enchanted player's first upkeep each turn" (CR 500.8).
    FirstStep,
    /// A player the reference names was attacked in the combat phase in progress, not only a planeswalker they
    /// control or a battle they protect (CR 508.6); an attacker that left combat still counts: "if you've been
    /// attacked this step" in the declare attackers step.
    AttackedThisCombat(Ref),
    /// The player could cast a sorcery now (CR 307.1): their own turn, a main phase and an empty stack ("can cast
    /// spells only any time they could cast a sorcery").
    SorceryTiming,
    /// The turn is past its combat phase: "Cast this spell only after combat" (the postcombat main phase and the end phase).
    AfterCombat,
    /// The sticker whose putting on triggered the ability is of this kind ("If it's an art sticker"), read only in a
    /// trigger on putting a sticker on.
    TriggeringSticker(crate::ability::StickerKind),
    /// The referenced Class compares to the level this way (CR 716.2): a Class that has gained no level is level 1.
    Level {
        /// The Class read; `This` for the Class with the ability.
        of: Ref,
        /// How its level compares to `level`.
        op: Cmp,
        /// The level compared to.
        level: u32,
    },
    /// A booster draft made the note ("if you guessed correctly for a card named ~"); never true without a draft.
    Drafted(crate::r4711_noted::DraftNote),
    /// The creature `by` names exploited the creature `what` names this turn ("if it exploited that creature",
    /// CR 702.110b).
    Exploited {
        /// The creature that exploited.
        by: Ref,
        /// The creature sacrificed, named as it was or as it is now.
        what: Ref,
    },
    /// A player `player` names was attacked this turn by a creature `by` selects as it was when declared as an attacker
    /// ("if they were attacked this turn by an Assassin you controlled"); attacking their planeswalker doesn't count.
    AttackedThisTurnBy {
        /// The player attacked.
        player: Ref,
        /// The attackers that count, as they were when declared.
        by: Selector,
    },
    /// The Ring has tempted a player the reference names `times` or more times this game (CR 701.54), 1 to 4: "if the
    /// Ring has tempted you two or more times this game".
    RingTempted {
        /// The players read.
        who: Ref,
        /// The fewest temptations, at most 4 (the Ring's level).
        times: u32,
    },
    /// Every player the reference names has a speed greater than each other player's speed (CR 702.179): "if that
    /// opponent's speed is greater than each other player's speed"; false when it names nobody.
    FastestPlayer(Ref),
    /// A player the reference names has completed the dungeon of this name this game (CR 309.7): "if you haven't
    /// completed Tomb of Annihilation" is its negation.
    CompletedNamedDungeon {
        /// The players read.
        who: Ref,
        /// The dungeon's name.
        dungeon: String,
    },
    /// "You" (the player tested) cast a spell or put a nontoken permanent onto the battlefield during your latest turn (a
    /// land played, a permanent spell resolved, or an effect you controlled put it there); false before your first turn ended.
    R111CastOrPutLastTurn,
    /// "You" (the player tested) were attacked by the object the reference names during its controller's latest combat
    /// phase, as the object it is now (one that left and came back is another): "an opponent that ~ didn't attack during
    /// your last combat" is its negation.
    R111AttackedLastCombat(Ref),
    /// "You" (the player tested) were dealt damage this turn by a source the selector matches as it was when it dealt it
    /// ("if you were dealt damage this turn by a red instant or sorcery spell").
    R111DamagedThisTurnBy(Selector),
    /// The colour the source chose as it entered is the most common colour among the objects the selector matches and is
    /// not tied for most common (CR 105.1: each object counts once for each of its colours): "the chosen color is the most
    /// common color among nontoken permanents the chosen player controls but isn't tied for most common". False for a source
    /// that chose no colour.
    R115MostCommonColor(Selector),
    /// This spell is the first spell its controller has cast this game (CR 601.2i): "if this spell is the first spell
    /// you've cast this game". False for a copy, which was not cast, and for any other spell.
    R117FirstSpellThisGame,
    /// A player the reference names (any of them when it names several) has begun an extra turn this game (CR 500.7): "if
    /// you haven't begun an extra turn this game" is its negation. The current turn counts once it has begun.
    R118BegunExtraTurn(Ref),
    /// A player the reference names (any of them when it names several) began the game with at least `at_least` cards in
    /// their starting deck, the commanders included (CR 103.1, 903.5): "if you had 200 or more cards in your starting deck".
    R119StartingDeck {
        /// Whose deck.
        #[serde(default = "Ref::you", skip_serializing_if = "Ref::is_you")]
        who: Ref,
        /// The least number of cards.
        at_least: u32,
    },
    /// The objects the reference names, one or more, share a card type (CR 205.2a): "if all cards exiled with this Saga
    /// share a card type"; false when it names none.
    R119ShareCardType(Ref),
}

#[cfg(test)]
mod tests {
    //! Goal: amounts are bare numbers when fixed and keep serde's tagged shape otherwise, with errors that say what was expected; of the ways to cast, only jump-start and retrace keep the mana cost.
    use super::*;
    use mtg_core::card::CardType;
    use rstest::rstest;

    use crate::refs::Pred;

    #[rstest]
    #[case::plus_one(CounterKind::PlusOnePlusOne, (1, 1))]
    #[case::minus_one(CounterKind::MinusOneMinusOne, (-1, -1))]
    #[case::plus_two_plus_two(CounterKind::Other("+2/+2".into()), (2, 2))]
    #[case::power_only(CounterKind::Other("+1/+0".into()), (1, 0))]
    #[case::toughness_down(CounterKind::Other("+0/-1".into()), (0, -1))]
    #[case::negative_zero(CounterKind::Other("-0/-1".into()), (0, -1))]
    #[case::big(CounterKind::Other("+12/-3".into()), (12, -3))]
    #[case::keyword(CounterKind::Other("flying".into()), (0, 0))]
    #[case::unsigned(CounterKind::Other("2/2".into()), (0, 0))]
    #[case::garbage(CounterKind::Other("+a/+1".into()), (0, 0))]
    #[case::poison(CounterKind::Poison, (0, 0))]
    fn counters_add_power_and_toughness(#[case] kind: CounterKind, #[case] added: (i32, i32)) {
        assert_eq!(kind.power_toughness(), added);
    }

    #[rstest]
    #[case::flashback(CastWay::Flashback, true)]
    #[case::evoke(CastWay::Evoke, true)]
    #[case::overload(CastWay::Overload, true)]
    #[case::madness(CastWay::Madness, true)]
    #[case::suspend(CastWay::Suspend, true)]
    #[case::foretold(CastWay::Foretold, true)]
    #[case::plotted(CastWay::Plotted, true)]
    #[case::escape(CastWay::Escape, true)]
    #[case::dash(CastWay::Dash, true)]
    #[case::blitz(CastWay::Blitz, true)]
    #[case::prowl(CastWay::Prowl, true)]
    #[case::spectacle(CastWay::Spectacle, true)]
    #[case::freerunning(CastWay::Freerunning, true)]
    #[case::prototype(CastWay::Prototype, true)]
    #[case::mayhem(CastWay::Mayhem, true)]
    #[case::disturb(CastWay::Disturb, true)]
    #[case::emerge(CastWay::Emerge, true)]
    #[case::harmonize(CastWay::Harmonize, true)]
    #[case::r116_beam_me_up(CastWay::R116BeamMeUp, true)]
    #[case::r122_suspend_cost(CastWay::R122SuspendCost, true)]
    #[case::r6008_face_down(CastWay::R6008FaceDown, true)]
    #[case::r301_offering_adds_to_the_cost(CastWay::Offering, false)]
    #[case::mutate(CastWay::Mutate, true)]
    #[case::face_down(CastWay::FaceDown, true)]
    #[case::warp(CastWay::Warp, true)]
    #[case::surge(CastWay::Surge, true)]
    #[case::web_slinging(CastWay::WebSlinging, true)]
    #[case::impending(CastWay::Impending, true)]
    #[case::free(CastWay::Free, true)]
    #[case::jump_start(CastWay::JumpStart, false)]
    #[case::retrace(CastWay::Retrace, false)]
    fn only_a_way_that_adds_a_cost_keeps_the_mana_cost(
        #[case] way: CastWay,
        #[case] replaces: bool,
    ) {
        assert_eq!(way.replaces_cost(), replaces);
    }

    #[rstest]
    #[case::fixed(Amount::Fixed(3), "3")]
    #[case::negative(Amount::Fixed(-1), "-1")]
    #[case::x(Amount::X, r#""X""#)]
    #[case::divided(Amount::Divided, r#""Divided""#)]
    #[case::half(
        Amount::Half { of: Box::new(Amount::Life(Ref::You)), up: true },
        r#"{"Half":{"of":{"Life":"You"},"up":true}}"#
    )]
    #[case::count(
        Amount::Count(Selector(vec![Pred::Type(CardType::Creature)])),
        r#"{"Count":[{"Type":"Creature"}]}"#
    )]
    #[case::stat(
        Amount::Stat { of: Ref::Target(0), stat: StatKind::Power },
        r#"{"Stat":{"of":{"Target":0},"stat":"Power"}}"#
    )]
    #[case::sum(
        Amount::Sum(vec![Amount::TargetCount(0), Amount::Fixed(-1)]),
        r#"{"Sum":[{"TargetCount":0},-1]}"#
    )]
    #[case::times(
        Amount::Times { by: -1, of: Box::new(Amount::Players(Ref::Opponents)) },
        r#"{"Times":{"by":-1,"of":{"Players":"Opponents"}}}"#
    )]
    #[case::even(Amount::EvenShare(Box::new(Amount::X)), r#"{"EvenShare":"X"}"#)]
    #[case::opponents(Amount::Players(Ref::Opponents), r#"{"Players":"Opponents"}"#)]
    #[case::lowest_life(Amount::LowestLife(Ref::EachPlayer), r#"{"LowestLife":"EachPlayer"}"#)]
    #[case::highest_life(Amount::HighestLife(Ref::Opponents), r#"{"HighestLife":"Opponents"}"#)]
    #[case::lowest_hand(Amount::LowestHand(Ref::EachPlayer), r#"{"LowestHand":"EachPlayer"}"#)]
    #[case::life_lost_this_way(Amount::LifeLostThisWay, r#""LifeLostThisWay""#)]
    #[case::damage_dealt_this_way(Amount::DamageDealtThisWay, r#""DamageDealtThisWay""#)]
    #[case::died_this_way(Amount::CleDied(Selector(vec![Pred::Type(CardType::Creature)])), r#"{"CleDied":[{"Type":"Creature"}]}"#)]
    #[case::destroyed_this_way(Amount::Destroyed(Selector(vec![Pred::Type(CardType::Creature)])), r#"{"Destroyed":[{"Type":"Creature"}]}"#)]
    #[case::exiled_this_way(Amount::Exiled(Selector(vec![Pred::Type(CardType::Creature)])), r#"{"Exiled":[{"Type":"Creature"}]}"#)]
    #[case::distinct(Amount::Distinct { of: Selector(vec![Pred::Type(CardType::Creature)]), stat: StatKind::Power }, r#"{"Distinct":{"of":[{"Type":"Creature"}],"stat":"Power"}}"#)]
    #[case::tally(Amount::Tally { event: TallyEvent::TokenCreated, who: Ref::You, filter: Selector(vec![Pred::Type(CardType::Creature)]) }, r#"{"Tally":{"event":"TokenCreated","who":"You","filter":[{"Type":"Creature"}]}}"#)]
    #[case::tally_to(Amount::TallyTo { event: TallyEvent::Crewed, to: Ref::This, filter: Selector(vec![Pred::Type(CardType::Creature)]) }, r#"{"TallyTo":{"event":"Crewed","to":"This","filter":[{"Type":"Creature"}]}}"#)]
    #[case::counters_put_on(Amount::CountersPutOn { on: Ref::This, counter: CounterKind::PlusOnePlusOne, by: Some(Ref::You) }, r#"{"CountersPutOn":{"on":"This","counter":"+1/+1","by":"You"}}"#)]
    #[case::cards_ever_exiled_with(
        Amount::CardsEverExiledWith(Ref::This),
        r#"{"CardsEverExiledWith":"This"}"#
    )]
    #[case::activated_this_turn(Amount::ActivatedThisTurn, r#""ActivatedThisTurn""#)]
    #[case::remembered(Amount::Remembered { on: Ref::This, slot: "n".to_owned(), per: None }, r#"{"Remembered":{"on":"This","slot":"n"}}"#)]
    #[case::damage_dealt_by_to(Amount::DamageDealtByTo { by: Ref::This, to: Ref::TriggeringPlayer }, r#"{"DamageDealtByTo":{"by":"This","to":"TriggeringPlayer"}}"#)]
    #[case::commander_colors(Amount::CommanderColors(Ref::You), r#"{"CommanderColors":"You"}"#)]
    #[case::r5502_sources_dealt_damage(
        Amount::SourcesDealtDamage(Ref::You),
        r#"{"SourcesDealtDamage":"You"}"#
    )]
    #[case::r6008_damage_to_from_players(
        Amount::DamageToFromPlayers { to: Ref::This, players: Ref::You },
        r#"{"DamageToFromPlayers":{"to":"This","players":"You"}}"#
    )]
    #[case::r378d_damage_to_from_sources(
        Amount::DamageToFromSources { to: Ref::This, by: Selector(vec![Pred::Other, Pred::Named("Blazing Effigy".to_owned())]) },
        r#"{"DamageToFromSources":{"to":"This","by":["Other",{"Named":"Blazing Effigy"}]}}"#
    )]
    #[case::clread5_dealers_of_combat_damage(
        Amount::DamageDealers { to: Ref::You, by: Selector(vec![Pred::Type(CardType::Creature)]), combat: true },
        r#"{"DamageDealers":{"to":"You","by":[{"Type":"Creature"}],"combat":true}}"#
    )]
    #[case::clread5_dealers_of_damage(
        Amount::DamageDealers { to: Ref::You, by: Selector(vec![]), combat: false },
        r#"{"DamageDealers":{"to":"You","by":[]}}"#
    )]
    #[case::r6008_most_damage_by_one_source(
        Amount::MostDamageBySource(Ref::You),
        r#"{"MostDamageBySource":"You"}"#
    )]
    #[case::turn_number(Amount::TurnNumber, r#""TurnNumber""#)]
    #[case::triggering_targets(Amount::TriggeringTargets, r#""TriggeringTargets""#)]
    #[case::when(
        Amount::When { condition: Box::new(Condition::YourTurn), then: Box::new(Amount::Fixed(3)), otherwise: Box::new(Amount::X) },
        r#"{"When":{"condition":"YourTurn","then":3,"otherwise":"X"}}"#
    )]
    #[case::mana_spent(Amount::ManaSpent { of: Some(ManaType::Red), from: None }, r#"{"ManaSpent":{"of":"Red"}}"#)]
    #[case::all_mana_spent(Amount::ManaSpent { of: None, from: None }, r#"{"ManaSpent":{"of":null}}"#)]
    #[case::mana_colors(Amount::ManaColors(Ref::You), r#"{"ManaColors":"You"}"#)]
    #[case::r119_spent_on_triggering(
        Amount::R119SpentOnTriggering(vec![ManaType::Black, ManaType::Red]),
        r#"{"R119SpentOnTriggering":["Black","Red"]}"#
    )]
    #[case::mana_in_pool(Amount::ManaInPool(Ref::You), r#"{"ManaInPool":"You"}"#)]
    #[case::mana_in_pool_of(
        Amount::ManaInPoolOf { who: Ref::You, mana: ManaType::Green },
        r#"{"ManaInPoolOf":{"who":"You","mana":"Green"}}"#
    )]
    #[case::most_common(Amount::MostCommon { of: Selector(vec![Pred::Type(CardType::Creature)]), stat: StatKind::Colors }, r#"{"MostCommon":{"of":[{"Type":"Creature"}],"stat":"Colors"}}"#)]
    #[case::random(Amount::Random { min: 1, max: 6 }, r#"{"Random":{"min":1,"max":6}}"#)]
    #[case::doors(Amount::Doors(Selector(vec![Pred::Type(CardType::Enchantment)])), r#"{"Doors":[{"Type":"Enchantment"}]}"#)]
    #[case::base_power(Amount::Stat { of: Ref::This, stat: StatKind::BasePower }, r#"{"Stat":{"of":"This","stat":"BasePower"}}"#)]
    #[case::base_toughness(Amount::Stat { of: Ref::This, stat: StatKind::BaseToughness }, r#"{"Stat":{"of":"This","stat":"BaseToughness"}}"#)]
    #[case::the_number_a_permanent_chose(Amount::Chosen, r#""Chosen""#)]
    #[case::the_number_a_resolution_chose(Amount::ChosenAs("n".to_owned()), r#"{"ChosenAs":"n"}"#)]
    #[case::c11e_the_other_result(Amount::DieResult(DieResult::Other), r#"{"DieResult":"Other"}"#)]
    #[case::counters(
        Amount::Counters { on: Ref::This, counter: CounterKind::PlusOnePlusOne },
        r#"{"Counters":{"on":"This","counter":"+1/+1"}}"#
    )]
    fn amounts_have_stable_json(#[case] value: Amount, #[case] json: &str) {
        assert_eq!(serde_json::to_string(&value).unwrap(), json);
        assert_eq!(serde_json::from_str::<Amount>(json).unwrap(), value);
    }

    #[rstest]
    #[case::float("1.5", "expected a number")]
    #[case::unknown_word(r#""Y""#, "unknown variant `Y`")]
    #[case::two_keys(r#"{"Life":"You","extra":1}"#, "line 1 column")]
    #[case::too_big("99999999999", "out of range")]
    fn bad_amounts_say_why(#[case] json: &str, #[case] expected: &str) {
        let error = serde_json::from_str::<Amount>(json)
            .unwrap_err()
            .to_string();
        assert!(error.contains(expected), "{error}");
    }

    #[test]
    fn comparisons_hold_as_written() {
        assert!(Cmp::Ge.holds(40, 40));
        assert!(!Cmp::Lt.holds(2, 2));
        assert!(Cmp::Ne.holds(1, 2));
    }
}
