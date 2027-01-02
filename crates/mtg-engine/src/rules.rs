//! The rules of the game that spells, abilities and permanents change: attack and block requirements, spells that can't
//! be countered, players who can't gain life, draw or search, library tops that are revealed, and triggers that trigger
//! an additional time (`docs/engine.md`, Rules of the game).
//!
//! The rules in force are gathered like the layers: from the `Effect::Rule`s that resolved and still last, and from the
//! `Ability::Rule`s that permanents have (read through `ability_reader`, so a permanent that lost its abilities lost
//! its rules) and that spells on the stack have for themselves. The result is kept with the state until an event that
//! can change it (`GameState::rules`), and each rule is read by one function that the one place deciding it asks.

mod player_effects;

pub use player_effects::{PlayerEffect, player_effect_sources, player_effects};

use std::cell::Cell;
use std::collections::{BTreeMap, BTreeSet};
use std::sync::{Arc, OnceLock};

use mtg_cards::ability::Ability;
use mtg_cards::cost::{Cost, CostItem};
use mtg_cards::effect::Place;
use mtg_cards::keyword::Keyword;
use mtg_cards::mana::ManaCostX;
use mtg_cards::modify::{Attacked, CastRider, GameRule, ManaChange, Prohibited, SpendAs};
use mtg_cards::refs::{Pred, Ref, Selector, ZoneKind};
use mtg_cards::trigger::{ReplaceBy, ReplaceWhen, TriggerPattern};
use mtg_cards::value::{Cmp, Condition, CounterKind, StatKind};
use mtg_core::ids::{EffectId, ObjectId, PlayerId};
use mtg_core::mana::{ManaCost, ManaType};
use serde::{Deserialize, Serialize};

use crate::ability_reader::{abilities_of, definition_has_rule, is_rule, may_hold};
use crate::characteristics::{characteristics, controller_of_object};
use crate::choose::Target;
use crate::combat::AttackTarget;
use crate::effects::{Duration, lasts};
use crate::error::EngineError;
use crate::fold::invalid;
use crate::object::{GameObject, ObjectKind, ObjectRef, PermanentState};

/// A spend permission in force: the player, how the mana may be spent, the spells and the abilities' sources it is for,
/// whether only abilities had of other objects are meant, and the rule's source, which `This` in those selectors names.
type SpendManaAsHeld = (
    PlayerId,
    mtg_cards::modify::SpendAs,
    Option<Selector>,
    Option<Selector>,
    bool,
    Option<ObjectRef>,
);
use crate::resolve::{ResolveError, Scope};
use crate::state::{GameState, Stage, Tally};
use crate::zones::Zone;

/// A rule of the game as the engine plays it: the players or objects the data's references named, found when the rule
/// began (an effect) or whenever the state changes (a static ability).
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
pub enum Rule {
    /// The creatures attack each combat if able (CR 508.1d).
    MustAttack(Vec<ObjectRef>),
    /// Each creature attacks the player paired with it each combat of its duration if able (Encore, CR 702.141).
    MustAttackPlayers(Vec<(ObjectRef, PlayerId)>),
    /// Creatures attack the planeswalker each combat if able (CR 508.1d): the creatures named and every creature the
    /// players control as attackers are declared.
    MustAttackAt {
        /// The creatures named.
        creatures: Vec<ObjectRef>,
        /// The players whose creatures attack it.
        players: Vec<PlayerId>,
        /// The planeswalker they attack.
        at: ObjectRef,
        /// The players whose next turn the rule lasts through: the named players, or the controllers of the named
        /// creatures as it began.
        turn_of: Vec<PlayerId>,
    },
    /// Each of the players attacks with at least one creature each combat if able (CR 508.1d); with defenders named,
    /// one attacking one of them.
    MustAttackWithOne {
        /// The players who must attack.
        players: Vec<PlayerId>,
        /// The players and planeswalkers the creature attacks; any defender when empty.
        at: Vec<AttackTarget>,
    },
    /// The rule of a resolved spell or ability over a group that objects arriving later join (CR 611.2c): `rule` as it
    /// began, read over the group as it is now.
    Arriving {
        /// The rule, with the objects it named as it began.
        rule: Box<Rule>,
        /// The group.
        group: Box<crate::later_arrivals::LaterArrivals>,
        /// The player the creatures of the group must attack, for `MustAttackPlayers`.
        attacked: Option<PlayerId>,
        /// The other players any one of whom they may attack in place of that one ("attack a player other than you").
        #[serde(default, skip_serializing_if = "Vec::is_empty")]
        or_attacked: Vec<PlayerId>,
    },
    /// The creatures block each combat if able (CR 509.1c).
    MustBlock(Vec<ObjectRef>),
    /// The creatures block the attacker if able (Provoke, CR 509.1c).
    MustBlockAttacker {
        /// The creatures that must block it.
        blockers: Vec<ObjectRef>,
        /// The attacking creature.
        attacker: ObjectRef,
    },
    /// A permission or a limit on how the creatures take part in combat.
    Combat {
        /// What the rule says of them.
        #[cfg_attr(feature = "ts", ts(type = "unknown"))]
        quirk: mtg_cards::modify::CombatQuirk,
        /// The creatures.
        creatures: Vec<ObjectRef>,
    },
    /// The players may target the permanents and the players as though they did not have hexproof, and shroud when `shroud`.
    IgnoreHexproof {
        /// The players whose spells and abilities may.
        by: Vec<PlayerId>,
        /// The permanents covered.
        what: Vec<ObjectRef>,
        /// The players covered.
        players: Vec<PlayerId>,
        /// Shroud is ignored too.
        shroud: bool,
    },
    /// Creatures can't attack the players unless their controller pays for each of them as the attack is declared
    /// (CR 508.1h).
    AttackTax(AttackTax),
    /// Creatures can't block unless their controller pays for each of them as blockers are declared (CR 509.1d).
    BlockTax(crate::block_tax::BlockTax),
    /// No more than this many creatures can attack each combat (CR 508.1c).
    AttackLimit(u32),
    /// No more than `most` creatures can attack each of the players or planeswalkers each combat (CR 508.1c).
    AttackLimitAt {
        /// The most creatures that can attack each of them.
        most: u32,
        /// The players and planeswalkers it protects.
        at: Vec<AttackTarget>,
    },
    /// No more than this many creatures can block each combat (CR 509.1b).
    BlockLimit(u32),
    /// No more than `most` creatures each of the players controls can block each combat (CR 509.1b).
    BlockLimitEach {
        /// The most creatures each of them can block with.
        most: u32,
        /// The players whose blocks it limits.
        who: Vec<PlayerId>,
    },
    /// The spells can't be countered.
    CantBeCountered(Vec<ObjectRef>),
    /// The spell enters with additional counters and gains a keyword: mana with such a rider was spent to cast it, or an
    /// effect says so.
    EntersWith {
        /// The spell, on the stack.
        spell: ObjectRef,
        /// The additional counters it enters with.
        counters: u32,
        /// The kind of those counters.
        #[serde(
            default = "CounterKind::plus_one",
            skip_serializing_if = "CounterKind::is_plus_one"
        )]
        #[cfg_attr(feature = "ts", ts(as = "Option<CounterKind>", optional))]
        counter: CounterKind,
        /// The keyword the permanent gains.
        #[cfg_attr(feature = "ts", ts(type = "unknown"))]
        keyword: Option<Keyword>,
        /// The keyword lasts until end of turn; otherwise while the permanent stays.
        this_turn: bool,
        /// The keyword lasts until the next turn of the player who spent the mana.
        #[serde(default, skip_serializing_if = "std::ops::Not::not")]
        #[cfg_attr(feature = "ts", ts(as = "Option<bool>", optional))]
        until_your_next_turn: bool,
    },
    /// The permanents can't be regenerated.
    CantBeRegenerated(Vec<ObjectRef>),
    /// Damage that would be dealt to these permanents can't be prevented or dealt to another recipient instead.
    DamageStaysOn(Vec<ObjectRef>),
    /// Damage these sources would deal to a creature can't be prevented or dealt to another recipient instead.
    DamageStaysFrom(Vec<ObjectRef>),
    /// The players can't gain life.
    CantGainLife(Vec<PlayerId>),
    /// The players can't lose life (CR 119.8).
    CantLoseLife(Vec<PlayerId>),
    /// Damage dealt to the players causes no loss of life.
    NoLifeLossFromDamage(Vec<PlayerId>),
    /// Damage can't take the life total of the players below the floor while it is at least that much (CR 614.1, 120.3a).
    LifeFloor {
        /// The players.
        players: Vec<PlayerId>,
        /// The life total damage leaves them at least at.
        floor: i32,
    },
    /// The players gain life rather than lose life from radiation.
    RadiationGainsLife(Vec<PlayerId>),
    /// The players' life totals can't change (CR 119.7, 119.8).
    LifeTotalCantChange(Vec<PlayerId>),
    /// The colors of the mana symbols in the costs of the players' spells are drawn anew each round within their
    /// commanders' color identity (`cost_colors`).
    CostColorsDrawn(Vec<PlayerId>),
    /// The players pay no commander tax.
    NoCommanderTax(Vec<PlayerId>),
    /// The players have the keyword, such as protection from everything.
    PlayersHave {
        /// The players.
        who: Vec<PlayerId>,
        /// The keyword they have.
        #[cfg_attr(feature = "ts", ts(type = "unknown"))]
        keyword: Keyword,
    },
    /// The mana the permanents the selector picks add as the players tap them for mana changes (CR 106.6, 614.1).
    ManaProduced {
        /// The permanents, judged as they are tapped.
        #[cfg_attr(feature = "ts", ts(type = "unknown"))]
        what: Selector,
        /// The players whose taps are changed.
        who: Vec<PlayerId>,
        /// The change.
        #[cfg_attr(feature = "ts", ts(type = "unknown"))]
        change: ManaChange,
    },
    /// The players can't draw cards.
    CantDraw(Vec<PlayerId>),
    /// The players draw from the bottom of their libraries.
    DrawFromBottom(Vec<PlayerId>),
    /// The players can't search libraries.
    CantSearch(Vec<PlayerId>),
    /// Spells and abilities the players control can't cause their controller to search their own library.
    OwnSpellsCantSearch(Vec<PlayerId>),
    /// A permanent with a counter of this kind that would untap during its controller's untap step loses all of them
    /// instead (CR 614.1a).
    UntapRemovesCounters(CounterKind),
    /// The players search only the top `count` cards of a library they would search (CR 614.1a).
    SearchTop {
        /// Who searches that way.
        players: Vec<PlayerId>,
        /// How many cards from the top.
        count: u32,
    },
    /// The players may vote an additional time (CR 701.38d).
    VoteAgain(Vec<PlayerId>),
    /// The player chooses which creatures the players listed block with and how they block (CR 509.1a); the last rule
    /// in force for a player is the one that applies.
    R6400ChoosesBlocks {
        /// Who declares the blocks.
        chooser: PlayerId,
        /// Whose blocks.
        whose: Vec<PlayerId>,
    },
    /// The player casts every ballot of each vote, each still counting as its voter's (CR 701.38); the last rule in
    /// force applies.
    R6400ChoosesVotes(PlayerId),
    /// The player chooses which creatures attack, the active player what each attacks (CR 508.1a); the last rule in
    /// force applies.
    R5081ChoosesAttackers(PlayerId),
    /// The sources the selector picks are colorless sources of damage (CR 609.7), judged when the damage would be dealt.
    R6097ColorlessDamage(#[cfg_attr(feature = "ts", ts(type = "unknown"))] Selector),
    /// The players get an additional vote (CR 701.38d).
    ExtraVote(Vec<PlayerId>),
    /// The turn order runs the other way round the table.
    ReverseTurnOrder,
    /// Each player may attack only the nearest opponent on the left (`Some(true)`) or the right of them and the
    /// planeswalkers that opponent controls; nothing when no side was chosen.
    AttackOnlyNearest(Option<bool>),
    /// The players skip each extra turn they would begin (CR 500.7).
    SkipExtraTurns(Vec<PlayerId>),
    /// Each power-up ability of the permanents can be activated an additional time.
    PowerUpAgain(Vec<ObjectRef>),
    /// The players flip two coins for each coin they would flip and ignore one (CR 705.3).
    FlipTwoCoins(Vec<PlayerId>),
    /// The players can't control more than `most` creatures with one name (`GameRule::SameNameLimit`).
    SameNameLimit {
        /// The players.
        players: Vec<PlayerId>,
        /// The most creatures of one name.
        most: u32,
    },
    /// The cards and tokens the players own flip to be exiled on their way to a graveyard (`GameRule::FlipOrExiled`).
    FlipOrExiled(Vec<PlayerId>),
    /// The players flip in their untap steps, and on a loss the permanents stay tapped (`GameRule::FlipOrStayTapped`).
    FlipOrStayTapped {
        /// The players.
        players: Vec<PlayerId>,
        /// The permanents held down on a loss.
        held: Vec<ObjectRef>,
    },
    /// The players flip as they would gain life, and on a loss gain none (`GameRule::FlipOrNoLifeGain`).
    FlipOrNoLifeGain(Vec<PlayerId>),
    /// The players' first set of coin flips each turn comes up heads and is won (`GameRule::R6700FirstFlipsHeads`).
    R6700FirstFlipsHeads(Vec<PlayerId>),
    /// The players face each villainous choice an additional time (`GameRule::R6700VillainousAgain`).
    R6700VillainousAgain(Vec<PlayerId>),
    /// The players roll one die more for each roll of one or more dice and ignore the lowest roll.
    ExtraDie(Vec<PlayerId>),
    /// After the players roll, they may pay to increase or decrease one result by `by` (`GameRule::R6402ChangeRoll`).
    R6402ChangeRoll {
        /// Whose rolls.
        players: Vec<PlayerId>,
        /// The permanent with the rule: it pays the counters and counts the once-each-turn use.
        source: ObjectRef,
        /// What a change costs.
        #[cfg_attr(feature = "ts", ts(type = "unknown"))]
        pay: mtg_cards::modify::R6402RollPay,
        /// How much the result goes up or down.
        by: u32,
        /// Only once each turn for the permanent.
        once: bool,
    },
    /// The players may pay `cost` in addition as they cast a spell of `spells`, for a ticket and a sticker on the spell
    /// (`GameRule::R114StickerKicker`).
    R114StickerKicker {
        /// Who casts the spells.
        players: Vec<PlayerId>,
        /// The permanent with the rule.
        source: ObjectRef,
        /// The spells.
        #[cfg_attr(feature = "ts", ts(type = "unknown"))]
        spells: mtg_cards::refs::Selector,
        /// The sticker kicker cost.
        #[cfg_attr(feature = "ts", ts(type = "unknown"))]
        cost: mtg_cards::cost::Cost,
    },
    /// The players may pay any amount of mana in addition as they cast a spell of `spells`, for as many +1/+1 counters on
    /// the permanent it becomes (`GameRule::R6012fPayAnyAmount`).
    R6012fPayAnyAmount {
        /// Who casts the spells.
        players: Vec<PlayerId>,
        /// The permanent with the rule.
        source: ObjectRef,
        /// The spells.
        #[cfg_attr(feature = "ts", ts(type = "unknown"))]
        spells: mtg_cards::refs::Selector,
    },
    /// The permanent notes the mana value of each card put into exile (`GameRule::R113NoteExiledManaValue`).
    R113NoteExiled {
        /// The permanent with the rule, whose memory holds the notes.
        source: ObjectRef,
    },
    /// The players who roll dice of `sides` faces may exchange one result with a number the permanent stored in `slot`
    /// (`GameRule::R113ExchangeRoll`).
    R113ExchangeRoll {
        /// Whose rolls.
        players: Vec<PlayerId>,
        /// The permanent with the rule, whose memory holds the numbers.
        source: ObjectRef,
        /// How many faces the dice have.
        sides: u32,
        /// The memory slot.
        slot: String,
    },
    /// A rule about planar dice or planeswalking (Ichor Elixir, Susan Foreman): no game the engine plays has a planar
    /// deck, so it changes nothing.
    Planar,
    /// The players may pay `cost` to reroll dice right after they roll (`GameRule::R706Reroll`).
    R706Reroll {
        /// Whose rolls.
        players: Vec<PlayerId>,
        /// The permanent with the rule: it counts the once-each-turn use.
        source: ObjectRef,
        /// What a reroll costs.
        #[cfg_attr(feature = "ts", ts(type = "string"))]
        cost: mtg_core::mana::ManaCost,
        /// Only once each turn for the permanent.
        once: bool,
    },
    /// The next roll of the players has one die more and the rule's controller chooses the roll ignored
    /// (`GameRule::R706IgnoreChosen`); read from the rule changes themselves, which the roll ends.
    R706IgnoreChosen(Vec<PlayerId>),
    /// Blocks are declared as piles this turn (`GameRule::R509BlockPiles`).
    R509BlockPiles,
    /// A creature in a sector can be blocked only by creatures in the same sector (`GameRule::P170aSectorBlocks`).
    P170aSectorBlocks,
    /// The players keep unspent mana of the type (every type when absent) as steps and phases end (CR 500.4).
    KeepUnspentMana(Vec<PlayerId>, Option<ManaType>),
    /// Unspent mana the players would lose becomes mana of the type instead.
    UnspentManaBecomes(Vec<PlayerId>, ManaType),
    /// The players draw no more than this many cards each turn.
    DrawLimit(Vec<PlayerId>, u32),
    /// The players may pay 2 life rather than each mana symbol of the color in a cost.
    PayLifeForMana(
        Vec<PlayerId>,
        #[cfg_attr(feature = "ts", ts(type = "unknown"))] mtg_core::color::Color,
    ),
    /// The players may pay 2 life as they cast a spell the selector picks to have it cost one symbol of the color less.
    PayLifeForOneSymbol {
        /// The players.
        players: Vec<PlayerId>,
        /// The color of the symbol.
        #[cfg_attr(feature = "ts", ts(type = "unknown"))]
        color: mtg_core::color::Color,
        /// The spells it is for.
        #[cfg_attr(feature = "ts", ts(type = "unknown"))]
        spells: Selector,
    },
    /// Spells and abilities of the players' opponents can't make them sacrifice permanents.
    OpponentsCantMakeSacrifice(Vec<PlayerId>),
    /// Spells and abilities of the players' opponents can't make them discard cards or sacrifice permanents.
    OpponentsCantMakeDiscardOrSacrifice(Vec<PlayerId>),
    /// The players may spend mana as though it were mana of any color or type (CR 609.4b), to cast the spells the selector
    /// picks or for everything when there is none.
    SpendManaAs {
        /// The players.
        players: Vec<PlayerId>,
        /// Any color or any type.
        #[cfg_attr(feature = "ts", ts(type = "unknown"))]
        spend_as: mtg_cards::modify::SpendAs,
        /// The spells it is for; everything when absent.
        #[cfg_attr(feature = "ts", ts(type = "unknown"))]
        spells: Option<Selector>,
        /// With `spells`, the permanents whose abilities it is also for.
        #[cfg_attr(feature = "ts", ts(type = "unknown"))]
        abilities: Option<Selector>,
        /// Only for the abilities the permanents have of other objects.
        #[serde(default, skip_serializing_if = "std::ops::Not::not")]
        given: bool,
    },
    /// The players play with the top card of their library revealed.
    RevealTop(Vec<PlayerId>),
    /// The players play with their hands revealed to every seat.
    RevealHand(Vec<PlayerId>),
    /// The cards stay revealed in their owners' hands and can't be played: `GameRule::R119PlaysRevealed`.
    R119PlaysRevealed(Vec<ObjectRef>),
    /// The rule's controller controls the players while they search their libraries (CR 722).
    ControlSearches(Vec<PlayerId>),
    /// The players exile each card they find while they search their libraries, and the rule's controller may play
    /// those cards while they remain exiled (Opposition Agent).
    ExileFound(Vec<PlayerId>),
    /// The players have no maximum hand size (CR 402.2).
    NoMaxHandSize(Vec<PlayerId>),
    /// The players may activate each of their planeswalkers' loyalty abilities twice each turn (CR 606.3).
    LoyaltyTwice(Vec<PlayerId>),
    /// The loyalty abilities of the permanent may be activated twice each turn (Urza, Planeswalker; CR 606.3).
    P158LoyaltyTwiceThis(ObjectRef),
    /// The players may activate one loyalty ability of each of their planeswalkers once more this turn (CR 606.3).
    R6600LoyaltyOnceMore(Vec<PlayerId>),
    /// The next time each creature adapts, it adapts as though it had no +1/+1 counters (CR 701.46a); read by the adapt.
    R6600AdaptsFresh(Vec<ObjectRef>),
    /// The loyalty ability `ability` printed on the permanent may be activated `times` more times this turn.
    R6603LoyaltyAgain {
        /// The planeswalker.
        permanent: ObjectRef,
        /// The index of the ability among the rules of its card.
        ability: usize,
        /// How many more activations.
        times: u32,
    },
    /// The players may pay the cost rather than the echo cost of each permanent they control (CR 702.30).
    EchoRather {
        /// The players it covers.
        players: Vec<PlayerId>,
        /// The cost they may pay instead.
        #[cfg_attr(feature = "ts", ts(type = "unknown"))]
        cost: mtg_cards::cost::Cost,
    },
    /// The controller reveals the first card they draw each turn (only on their turns with `your_turns`, only when
    /// they choose to with `may`).
    RevealFirstDraw {
        /// Whether the reveal is optional.
        may: bool,
        /// Whether it works only on the controller's turns.
        your_turns: bool,
    },
    /// Creatures the players control can boast twice during each of their turns (CR 702.142c).
    BoastTwice(Vec<PlayerId>),
    /// The players reveal each card they draw as they draw it.
    R111RevealDraws(Vec<PlayerId>),
    /// The players may activate loyalty abilities of planeswalkers they control whenever they could cast an instant.
    LoyaltyAnyTime(Vec<PlayerId>),
    /// The controller may activate loyalty abilities of the planeswalkers the selector picks whenever they could cast an
    /// instant.
    Clread13LoyaltyAnyTimeOf(#[cfg_attr(feature = "ts", ts(type = "unknown"))] Selector),
    /// Each player's loyalty abilities cost this many more loyalty counters to activate.
    LoyaltyCostsMore(Vec<(PlayerId, u32)>),
    /// The players' maximum hand size is this many cards (CR 402.2).
    MaxHandSize(Vec<(PlayerId, u32)>),
    /// The players' maximum hand size changes by this many cards, after any size that is set (CR 402.2).
    HandSizeChange(Vec<(PlayerId, i64)>),
    /// The legend rule does not apply to the players' permanents (CR 704.5j).
    NoLegendRule(Vec<PlayerId>),
    /// The players may play the cards of other players' graveyards as though they were in their own (CR 609.4a).
    Ce6OthersGraveyardsAsOwn(Vec<PlayerId>),
    /// The legend rule does not apply to the permanents the selector picks, judged for the rule's controller (CR
    /// 704.5j).
    NoLegendRuleFor(#[cfg_attr(feature = "ts", ts(type = "unknown"))] Selector),
    /// Any player may pay the mana to ignore the other effects of the rule's source until end of turn (CR 116.2).
    PayToIgnore(ManaCost),
    /// The rule's controller may pay the mana any time they could cast an instant, a special action (CR 116.2), and each
    /// payment does the effects at once (`r114_pay_to_do`).
    R114PayToDo {
        /// What each payment costs.
        cost: ManaCost,
        /// What each payment does, with `Target(0)` read as `fixed`.
        #[cfg_attr(feature = "ts", ts(type = "unknown"))]
        effects: Vec<mtg_cards::effect::Effect>,
        /// The object or player the spell that began the rule targeted, as it was then (CR 611.2c).
        fixed: Vec<crate::choose::Target>,
    },
    /// The rule's controller may pay the mana once, any time they have priority, to call off a delayed trigger that waits: a
    /// special action (CR 116.2) offered as ending an effect is (`e15g_paid`).
    PayToCallOff {
        /// What it costs.
        cost: ManaCost,
        /// The trigger called off.
        trigger: crate::triggers::DelayedId,
    },
    /// The players may pay the cost to ignore the other effects of the rule's source until end of turn (CR 116.2).
    PayToIgnoreBy {
        /// Who may pay.
        payers: Vec<PlayerId>,
        /// What ignoring the effects costs.
        #[cfg_attr(feature = "ts", ts(type = "unknown"))]
        cost: Cost,
    },
    /// The controller may activate abilities of the creatures the selector picks as though they had haste (CR 302.6).
    AbilitiesAsThoughHaste(#[cfg_attr(feature = "ts", ts(type = "unknown"))] Selector),
    /// The permanents the selector picks that the rule's controller controls untap during the untap steps of the players
    /// (CR 502.3).
    UntapDuring {
        /// The permanents, judged when the step untaps.
        #[cfg_attr(feature = "ts", ts(type = "unknown"))]
        what: Selector,
        /// The players whose untap steps untap them.
        whose: Vec<PlayerId>,
    },
    /// The players choose artifact, creature or land during their untap steps and untap only permanents of that type
    /// (CR 502.3).
    R112UntapChosenType(Vec<PlayerId>),
    /// The controller draws a card during the draw steps of the players, after their own draw (CR 504.1).
    Ce7DrawDuring(Vec<PlayerId>),
    /// The players can't untap more than `count` of their permanents the selector picks during their untap steps (CR
    /// 502.3).
    UntapLimit {
        /// The players whose untap steps are limited.
        who: Vec<PlayerId>,
        /// The permanents counted, judged when the step untaps.
        #[cfg_attr(feature = "ts", ts(type = "unknown"))]
        what: Selector,
        /// The most of them that untap.
        count: u32,
    },
    /// The players skip their draw steps (CR 614.10).
    SkipDrawStep(Vec<PlayerId>),
    /// The players may activate exhaust abilities again during their turns until they activate one.
    R6007ExhaustAgain(Vec<PlayerId>),
    /// The players may put a land card their cascade exiled onto the battlefield tapped, once for each such rule.
    R122CascadeLand(Vec<PlayerId>),
    /// The permanents can't have more than `most` counters of the kind (`GameRule::R6500CounterCap`).
    R6500CounterCap {
        /// The permanents capped.
        named: Vec<ObjectRef>,
        /// The kind of counter.
        counter: CounterKind,
        /// The most they may have.
        most: u32,
    },
    /// The players' planeswalkers stay on the battlefield with 0 loyalty (`GameRule::R6500ZeroLoyaltyStays`).
    R6500ZeroLoyaltyStays(Vec<PlayerId>),
    /// The players may look at the top card of their library any time.
    LookAtTop(Vec<PlayerId>),
    /// The players may look at the top card of the owners' libraries any time.
    LookAtTopOf {
        /// Who looks.
        players: Vec<PlayerId>,
        /// Whose libraries.
        owners: Vec<PlayerId>,
    },
    /// The players may tap lands they don't control for mana, the mana spent only as `only` says (`GameRule::R605TapOthersLands`).
    R605TapOthersLands {
        /// The players.
        players: Vec<PlayerId>,
        /// What the mana may be spent on; anything when empty.
        only: Vec<mtg_cards::spend::SpendOn>,
    },
    /// The players may look at the face-down cards in exile the selector picks (CR 406.3).
    LookAtExiled {
        /// The players who may look.
        who: Vec<PlayerId>,
        /// The cards, judged when a seat looks; every face-down card in exile when empty.
        #[cfg_attr(feature = "ts", ts(type = "unknown"))]
        what: Selector,
        /// Only these objects, as they were named when the rule began; every card `what` selects when absent.
        only: Option<Vec<ObjectRef>>,
    },
    /// The players may look at the face-down permanents the selector picks any time (CR 708.5).
    LookAtFaceDown {
        /// The players who may look.
        who: Vec<PlayerId>,
        /// The permanents, judged when a seat looks; every face-down permanent when empty.
        #[cfg_attr(feature = "ts", ts(type = "unknown"))]
        what: Selector,
    },
    /// Each player may play this many lands more on each of their turns (CR 305.2).
    AdditionalLandPlays(Vec<(PlayerId, u32)>),
    /// The players may cast the cards the selector picks from a zone, without paying their mana costs or as though they
    /// had flash (CR 601.3).
    MayCast {
        /// The players who may cast.
        who: Vec<PlayerId>,
        /// The cards they may cast, judged when they are cast; every card when empty.
        #[cfg_attr(feature = "ts", ts(type = "unknown"))]
        what: Selector,
        /// The zone they are cast from; wherever they are when absent.
        #[cfg_attr(feature = "ts", ts(type = "unknown"))]
        from: Option<ZoneKind>,
        /// They are cast without paying their mana costs.
        free: bool,
        /// They are cast as though they had flash.
        flash: bool,
        /// Only these objects, as they were named when the rule began; every card `what` selects when absent.
        only: Option<Vec<ObjectRef>>,
        /// A land among the cards may be played too.
        play: bool,
        /// Only once during each of the rule controller's turns, and only on their turns.
        #[serde(default, skip_serializing_if = "std::ops::Not::not")]
        #[cfg_attr(feature = "ts", ts(optional, as = "Option<bool>"))]
        once: bool,
        /// With `once`, once each turn on every player's turn.
        #[serde(default, skip_serializing_if = "std::ops::Not::not")]
        #[cfg_attr(feature = "ts", ts(optional, as = "Option<bool>"))]
        any_turn: bool,
        /// What the caster pays in addition to the other costs of a cast through it.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        #[cfg_attr(feature = "ts", ts(optional, type = "unknown"))]
        additional: Option<Box<Cost>>,
        /// What a cast through it pays rather than the mana cost; an amount in it counts the card cast.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        #[cfg_attr(feature = "ts", ts(optional, type = "unknown"))]
        rather: Option<Box<Cost>>,
        /// How the mana of a cast through it may be spent.
        #[serde(default, skip_serializing_if = "SpendAs::is_normal")]
        #[cfg_attr(feature = "ts", ts(optional, type = "unknown"))]
        spend_as: SpendAs,
        /// The permission is open only while this holds for the controller of the rule; always when absent.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        #[cfg_attr(feature = "ts", ts(optional, type = "unknown"))]
        when: Option<Box<Condition>>,
        /// It opens no zone: its free cast or cost is offered for the casts the players may make anyway.
        #[serde(default, skip_serializing_if = "std::ops::Not::not")]
        #[cfg_attr(feature = "ts", ts(optional, as = "Option<bool>"))]
        any_cast: bool,
        /// What a spell cast through it gets ("If you cast a spell this way, that artifact enters tapped").
        #[serde(default, skip_serializing_if = "Vec::is_empty")]
        #[cfg_attr(feature = "ts", ts(optional, type = "unknown"))]
        riders: Vec<CastRider>,
        /// At most this many of the `only` objects may be cast or played through it within the turn.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        #[cfg_attr(feature = "ts", ts(optional))]
        limit: Option<u32>,
    },
    /// Each owner may cast the exiled card paired with them for `cost` rather than its mana cost (CR 118.9, 601.2f), while it
    /// stays exiled.
    MayCastRather {
        /// The owner of each card and the card, as it was named when the rule began.
        casts: Vec<(PlayerId, ObjectRef)>,
        /// The mana paid in place of the mana cost.
        cost: ManaCost,
    },
    /// A triggered ability of a permanent the rule's controller controls triggers an additional time when the event
    /// the pattern describes causes it.
    TriggerAgain {
        /// The event that causes the trigger; every event when absent.
        #[cfg_attr(feature = "ts", ts(optional, type = "unknown"))]
        cause: Option<Box<TriggerPattern>>,
        /// Only abilities of the permanents it selects trigger again; every permanent of the controller when absent.
        #[cfg_attr(feature = "ts", ts(type = "unknown"))]
        source: Option<Selector>,
    },
    /// The next spell its controller casts that `what` selects gets the benefit; the cast ends the rule.
    NextSpell {
        /// The cards the cast must match, judged when it is cast; every card when empty.
        #[cfg_attr(feature = "ts", ts(type = "unknown"))]
        what: Selector,
        /// What the spell gets; a cost change counts its times (`per`) as a fixed number.
        #[cfg_attr(feature = "ts", ts(type = "unknown"))]
        benefit: mtg_cards::modify::SpellBenefit,
    },
    /// Each spell its controller casts that `what` picks, judged as it is cast, gains the keyword until it leaves the stack
    /// (`r112_spells_gain`).
    R112SpellsGain {
        /// The cards cast.
        #[cfg_attr(feature = "ts", ts(type = "unknown"))]
        what: Selector,
        /// The keyword gained.
        #[cfg_attr(feature = "ts", ts(type = "unknown"))]
        keyword: mtg_cards::keyword::Keyword,
    },
    /// The spells `applies_to` selects cost `mana` more or less to cast (CR 601.2f); "you" is the rule's controller.
    SpellCost {
        /// The spells, judged as they are cast.
        #[cfg_attr(feature = "ts", ts(type = "unknown"))]
        applies_to: Selector,
        /// More or less.
        #[cfg_attr(feature = "ts", ts(type = "unknown"))]
        change: mtg_cards::ability::CostChange,
        /// The mana added or removed.
        #[cfg_attr(feature = "ts", ts(type = "unknown"))]
        mana: mtg_cards::mana::ManaCostX,
        /// How many times, counted as each spell is cast.
        #[cfg_attr(feature = "ts", ts(type = "unknown"))]
        #[serde(
            default = "mtg_cards::value::Amount::one",
            skip_serializing_if = "mtg_cards::value::Amount::is_one"
        )]
        per: mtg_cards::value::Amount,
    },
    /// Damage from the sources can't be prevented (CR 614.17); every source when the selector is empty.
    DamageCantBePrevented {
        /// The sources, judged when the damage would be dealt.
        #[cfg_attr(feature = "ts", ts(type = "unknown"))]
        source: Selector,
        /// Only combat damage (`true`) or only other damage (`false`); both when absent.
        combat: Option<bool>,
    },
    /// A prevention shield (CR 615): it replaces damage with nothing, up to an amount, until it is used up or ends.
    PreventDamage(Box<DamageShield>),
    /// A regeneration shield (CR 701.19): the next time the permanent would be destroyed, it regenerates instead.
    Regenerate(ObjectRef),
    /// A shield over deaths (CR 614): each of the permanents or spells, fixed when it was made, that would go from the
    /// battlefield or the stack to a graveyard, or with `leaves` from the battlefield to any other zone, goes to the zone
    /// instead ("if that creature would die this turn, exile it instead", "if it would leave the battlefield, exile it
    /// instead").
    DiesInstead {
        /// The permanents and spells it covers.
        objects: Vec<ObjectRef>,
        /// Where they go instead.
        #[cfg_attr(feature = "ts", ts(type = "unknown"))]
        to: ZoneKind,
        /// The place in its owner's library a countered spell goes to, when `to` is the library.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        #[cfg_attr(feature = "ts", ts(type = "unknown", optional))]
        place: Option<Place>,
        /// It covers a spell that is countered only, not one that resolves or fizzles.
        #[serde(default, skip_serializing_if = "std::ops::Not::not")]
        #[cfg_attr(feature = "ts", ts(as = "Option<bool>", optional))]
        countered: bool,
        /// A card named in another zone is covered as the spell it becomes when cast, one zone change on (CR 400.7).
        #[serde(default, skip_serializing_if = "std::ops::Not::not")]
        #[cfg_attr(feature = "ts", ts(as = "Option<bool>", optional))]
        cast: bool,
        /// It covers any move from the battlefield ("if it would leave the battlefield"), not only one to a graveyard.
        #[serde(default, skip_serializing_if = "std::ops::Not::not")]
        #[cfg_attr(feature = "ts", ts(as = "Option<bool>", optional))]
        leaves: bool,
    },
    /// A shield over the resolution of spells (CR 608.2n): each of the spells, fixed when it was made, that would be put
    /// into a graveyard as it resolves is replaced by `by` instead ("exile that card with a dream counter on it instead
    /// of putting it into your graveyard as it resolves").
    R6503ResolvesInstead {
        /// The spells it covers.
        objects: Vec<ObjectRef>,
        /// What happens instead: a move to another zone, or other steps.
        #[cfg_attr(feature = "ts", ts(type = "unknown"))]
        by: mtg_cards::trigger::ReplaceBy,
    },
    /// A shield over any event of a kind, judged when the event would happen: "if a creature would die this turn, exile it
    /// instead", "permanents enter tapped this turn". The controller and source of the effect that made it read its references.
    Replaces {
        /// The event it replaces.
        #[cfg_attr(feature = "ts", ts(type = "unknown"))]
        when: ReplaceWhen,
        /// What happens instead.
        #[cfg_attr(feature = "ts", ts(type = "unknown"))]
        by: ReplaceBy,
        /// The players a draw shield covers, fixed as it began ("if target player would draw a card"); empty when its
        /// event names them.
        #[serde(default, skip_serializing_if = "Vec::is_empty")]
        #[cfg_attr(feature = "ts", ts(optional, as = "Option<Vec<PlayerId>>"))]
        players: Vec<PlayerId>,
        /// The targets of the ability that made it, by the names `Ref::Target` reads them under, fixed as it began
        /// (CR 611.2c): "the next time target land would be destroyed", "enter as copies of the chosen creature".
        #[serde(default, skip_serializing_if = "Vec::is_empty")]
        #[cfg_attr(feature = "ts", ts(skip))]
        bound: Vec<(String, Vec<Target>)>,
        /// The copiable values of each bound target as it last existed on the battlefield, kept as it leaves: what a
        /// permanent entering as a copy of it copies once it is gone (the Mystic Reflection ruling, CR 707.2).
        #[serde(default, skip_serializing_if = "Vec::is_empty")]
        #[cfg_attr(feature = "ts", ts(skip))]
        lki: Vec<(ObjectRef, std::sync::Arc<mtg_cards::CardDefinition>)>,
    },
    /// Cards in graveyards can't be the targets of spells or abilities (CR 115.4).
    GraveyardCardsUntargetable,
    /// All damage is dealt as though its source had wither (CR 702.80).
    DamageAsWither,
    /// A player losing unspent mana loses that much life (mana burn).
    ManaBurn,
    /// Creatures can attack the players and their planeswalkers as though they had haste (CR 302.6).
    AttackAsThoughHasteAt(Vec<PlayerId>),
    /// The players may spend mana of the color as though it were mana of the other color, or of any color when none is
    /// named, for as long as an effect of a spell or ability lasts (CR 609.4b).
    Clread24SpendColorAs {
        /// The players.
        players: Vec<PlayerId>,
        /// The color of the mana.
        mana: mtg_core::color::Color,
        /// The color it may be spent as; any color when absent.
        as_color: Option<mtg_core::color::Color>,
    },
    /// The players can't lose the game, and the other players can't win it (CR 104.3).
    CantLoseGame {
        /// The players who can't lose.
        who: Vec<PlayerId>,
        /// The players who can't win.
        winless: Vec<PlayerId>,
        /// Only the loss for having 0 or less life does not happen (CR 704.5a).
        #[serde(default, skip_serializing_if = "std::ops::Not::not")]
        life_only: bool,
    },
    /// The players can't cast spells, only during this player's turns when one is named.
    CantCastSpells {
        /// The players who can't cast spells.
        who: Vec<PlayerId>,
        /// The player during whose turns they can't; every turn when absent.
        turn: Option<PlayerId>,
    },
    /// Each creature the players control assigns combat damage equal to its toughness (CR 510.1a).
    ToughnessAssignsDamage(Vec<PlayerId>),
    /// Lethal damage to each creature the players control is determined by its power (CR 704.5g): `GameRule::LethalByPower`.
    LethalByPower(Vec<PlayerId>),
    /// All damage dealt to the players is dealt as though its source had infect: `GameRule::DamageAsInfect`.
    DamageAsInfect(Vec<PlayerId>),
    /// The players can't venture more than `per_turn` times each turn: `GameRule::VentureLimit`.
    VentureLimit {
        /// Who is limited.
        who: Vec<PlayerId>,
        /// The ventures each turn.
        per_turn: u32,
    },
    /// The players and objects can't do the action (CR 101.2): `GameRule::Cant`.
    Cant {
        /// The players and objects it is about.
        who: Vec<Target>,
        /// What they can't do.
        #[cfg_attr(feature = "ts", ts(type = "unknown"))]
        action: Box<Prohibited>,
    },
}

/// A tax on attacking: whom it protects, which attackers it taxes and what each costs.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
pub struct AttackTax {
    /// The players it protects.
    pub players: Vec<PlayerId>,
    /// Whether it protects the players, the planeswalkers they control or both.
    #[cfg_attr(feature = "ts", ts(type = "\"Player\" | \"Planeswalkers\" | \"Both\""))]
    pub attacked: Attacked,
    /// The attackers it taxes, judged when the attack is declared; every creature when empty.
    #[cfg_attr(feature = "ts", ts(type = "unknown"))]
    pub creatures: Selector,
    /// What each taxed creature costs, counted when the rule began or the state last changed.
    pub mana: ManaCost,
    /// The life each taxed creature costs, counted the same way.
    #[serde(default)]
    pub life: u32,
    /// The permanents each taxed creature costs besides, sacrificed, returned or tapped (CR 508.1g), each a fixed
    /// number counted the same way.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    #[cfg_attr(feature = "ts", ts(type = "unknown"))]
    pub costs: Vec<mtg_cards::cost::CostItem>,
    /// The mana is paid once for each counter on the taxed creature as the attack is declared.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    #[cfg_attr(feature = "ts", ts(optional, as = "Option<bool>"))]
    pub per_counter: bool,
}

/// What a prevention shield protects and how much it prevents.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
pub struct DamageShield {
    /// The players and objects it protects, fixed when it was made; anything when absent.
    pub to: Option<Vec<Target>>,
    /// The kind of object it protects ("creatures you control"), judged when the damage would be dealt (CR 611.2c);
    /// no limit when absent.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(type = "unknown", optional))]
    pub each: Option<Selector>,
    /// The sources of the damage it prevents, judged when the damage would be dealt; any source when empty.
    #[cfg_attr(feature = "ts", ts(type = "unknown"))]
    pub source: Selector,
    /// The sources it prevents damage from, fixed when it was made (a target spell or object); any when absent.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub from: Option<Vec<Target>>,
    /// Only combat damage (`true`) or only other damage (`false`); both when absent.
    pub combat: Option<bool>,
    /// What it still prevents; all damage when absent.
    pub left: Option<u32>,
    /// What happens as it prevents damage, reading the damage as `ReplaceBy::PreventAnd` does; nothing when empty.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    #[cfg_attr(feature = "ts", ts(type = "unknown", optional))]
    pub then: Vec<mtg_cards::effect::Effect>,
    /// What happens does so for damage that can't be prevented too (`ReplaceBy::PreventAnd`, not `PreventedAnd`).
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    #[cfg_attr(feature = "ts", ts(skip))]
    pub rf1a_anyway: bool,
    /// It prevents the next damage event it covers and ends ("the next time a source of your choice would deal damage").
    #[serde(default)]
    pub once: bool,
    /// What it does to the damage it covers in place of preventing it: scales it or sends it elsewhere.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(type = "unknown", optional))]
    pub instead: Option<mtg_cards::trigger::ReplaceBy>,
    /// The player or object the damage it redirects is dealt to, fixed when it was made (`ReplaceBy::RedirectUpTo`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub redirect: Option<Target>,
    /// The targets of the ability that made it, by the names its effects read them under, fixed when it was made
    /// ("if damage is prevented this way, ~ deals that much damage to any target").
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    #[cfg_attr(feature = "ts", ts(skip))]
    pub bound: Vec<(String, Vec<Target>)>,
    /// It covers only damage that a resolving spell or ability targeting the recipient causes
    /// (`ReplaceWhen::R123DamageByTargeting`).
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    #[cfg_attr(feature = "ts", ts(as = "Option<bool>", optional))]
    pub r123_by_targeting: bool,
}

impl DamageShield {
    /// Whether it can never prevent anything again: it is used up, or every object it protects, or every source it
    /// names, is a new object or gone.
    fn spent(&self, state: &GameState) -> bool {
        let gone = |named: &Target| match named {
            Target::Player(_) => false,
            Target::Object(named) => state
                .object(named.id)
                .is_none_or(|o| o.counter() != named.counter),
        };
        self.from.as_ref().is_some_and(|from| from.iter().all(gone))
            || self.left == Some(0)
            || self.each.is_none()
                && self.to.as_ref().is_some_and(|to| {
                    !to.is_empty()
                        && to.iter().all(|target| match target {
                            Target::Player(_) => false,
                            Target::Object(named) => state
                                .object(named.id)
                                .is_none_or(|o| o.counter() != named.counter),
                        })
                })
    }
}

/// A rule of the game that a resolved spell or ability changed for a while (CR 611).
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
pub struct RuleEffect {
    /// Unique id, from the counter that continuous effects share.
    pub id: EffectId,
    /// The rule.
    pub rule: Rule,
    /// How long it lasts.
    #[cfg_attr(
        feature = "ts",
        ts(
            type = "\"UntilEndOfTurn\" | \"UntilEndOfCombat\" | \"UntilYourNextTurn\" | \"UntilYourNextEndStep\" | \"UntilEndOfYourNextTurn\" | \"UntilEndOfCombatOnYourNextTurn\" | \"UntilItsControllersNextCombatEnds\" | \"WhileSourceOnBattlefield\" | \"Forever\""
        )
    )]
    pub duration: Duration,
    /// The object whose spell or ability made it, as it was then; `WhileSourceOnBattlefield` follows this object.
    pub source: Option<ObjectRef>,
    /// Who controlled that spell or ability: whose next turn `UntilYourNextTurn` waits for, and whose permanents a rule
    /// that triggers again is about.
    pub controller: PlayerId,
    /// The number of the turn it began in.
    pub turn: u32,
}

impl RuleEffect {
    /// Whether the rule still applies in `state`: its duration has not ended and an object it names is still the object
    /// it named. A rule that does not stops applying at once; the `RuleExpired` event only removes it.
    pub fn is_active(&self, state: &GameState) -> bool {
        !self.ended(state) && crate::effects::r109_in_that_combat(state, &self.duration)
    }

    /// Whether the rule has ended for good, so housekeeping removes it: its duration has run out or an object it names is
    /// gone. A rule that waits for its combat phase has not ended.
    pub fn ended(&self, state: &GameState) -> bool {
        !(lasts(
            state,
            &self.duration,
            self.turn,
            self.controller,
            self.source,
        ) && !self.spent(state)
            && (self.duration != Duration::WhileTapped || self.r5509_stays_tapped(state))
            && self.r611_stays_on_top(state)
            && self.clp_sees_its_source(state)
            && !self.clread17_followed(state))
    }

    /// Whether a rule that lasts "for as long as" its source remains on the battlefield can see it: a source that is phased
    /// out ends the rule for good (CR 702.26f). Every such rule is about something else than its source.
    fn clp_sees_its_source(&self, state: &GameState) -> bool {
        self.duration != Duration::WhileSourceOnBattlefield
            || crate::effects::phased_in(state, self.source)
    }

    /// Whether the card a `Duration::R611WhileOnTop` rule follows is still the top card of a library; true for any other
    /// duration.
    fn r611_stays_on_top(&self, state: &GameState) -> bool {
        let Duration::R611WhileOnTop(card) = &self.duration else {
            return true;
        };
        let Ref::R111Object(card) = &**card else {
            return false;
        };
        state.object(*card).is_some_and(|object| {
            matches!(object.zone(), Zone::Library(_))
                && state.zone(object.zone()).last() == Some(card)
        })
    }

    /// Whether the source has made a later rule that lasts until it exiles another card
    /// (`Duration::Clread17UntilExilesAnother`), which ends this one.
    fn clread17_followed(&self, state: &GameState) -> bool {
        self.duration == Duration::Clread17UntilExilesAnother
            && state.rule_effects().iter().any(|later| {
                later.duration == self.duration && later.source == self.source && later.id > self.id
            })
    }

    /// Whether every object a prohibition names is still tapped on the battlefield (`Duration::WhileTapped`); a rule
    /// of any other kind names no object to follow.
    fn r5509_stays_tapped(&self, state: &GameState) -> bool {
        let Rule::Cant { who, .. } = &self.rule else {
            return false;
        };
        let named: Vec<ObjectRef> = who
            .iter()
            .filter_map(|subject| match subject {
                Target::Object(named) => Some(*named),
                Target::Player(_) => None,
            })
            .collect();
        crate::effects::r5509_stays_tapped(state, &named)
    }

    /// Whether every object the rule names has become a new object or is gone: it can never apply to anything again.
    fn spent(&self, state: &GameState) -> bool {
        let gone = |r: &ObjectRef| state.object(r.id).is_none_or(|o| o.counter() != r.counter);
        match &self.rule {
            Rule::MustAttack(named)
            | Rule::R6600AdaptsFresh(named)
            | Rule::MustBlock(named)
            | Rule::CantBeCountered(named)
            | Rule::CantBeRegenerated(named)
            | Rule::DamageStaysOn(named)
            | Rule::DamageStaysFrom(named)
            | Rule::R119PlaysRevealed(named)
            | Rule::R6500CounterCap { named, .. }
            | Rule::MayCast {
                only: Some(named), ..
            } => named.iter().all(gone),
            Rule::EntersWith { spell, .. } => gone(spell),
            Rule::R6503ResolvesInstead { objects, .. } => objects.iter().all(gone),
            Rule::DiesInstead { objects, cast, .. } => objects.iter().all(|named| {
                // A card named in another zone is the spell on the stack one zone change on (CR 400.7).
                let cast_now = *cast
                    && state
                        .object(named.id)
                        .is_some_and(|o| o.counter() == named.counter + 1);
                gone(named) && !cast_now
            }),
            Rule::MustAttackPlayers(pairs) => pairs.iter().all(|(named, _)| gone(named)),
            Rule::MustAttackAt {
                creatures,
                players,
                at,
                ..
            } => gone(at) || (players.is_empty() && creatures.iter().all(gone)),
            Rule::MustBlockAttacker { blockers, attacker } => {
                gone(attacker) || blockers.iter().all(gone)
            }
            Rule::Combat { creatures, .. } => creatures.iter().all(gone),
            Rule::Regenerate(named) => gone(named),
            // A prohibition about objects alone ends once each has become a new object (CR 400.7).
            Rule::Cant { who, .. } => who.iter().all(|subject| match subject {
                Target::Object(named) => gone(named),
                Target::Player(_) => false,
            }),
            Rule::PayToCallOff { trigger, .. } => !state
                .delayed()
                .iter()
                .any(|waiting| waiting.id() == *trigger),
            Rule::PreventDamage(shield) => shield.spent(state),
            _ => false,
        }
    }
}

/// What a requirement to attack a planeswalker binds: one creature, or every creature of a player.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub(crate) enum AttackerOf {
    /// The creature named.
    Creature(ObjectRef),
    /// Each creature the player controls.
    Player(PlayerId),
}

/// A trigger that triggers an additional time: whose permanents, and the event that causes it.
#[derive(Debug, Clone)]
pub(crate) struct Again {
    /// The player whose permanents' abilities trigger again.
    pub(crate) controller: PlayerId,
    /// The object that has the rule, for the pattern's `This`.
    pub(crate) source: ObjectRef,
    /// The permanents whose abilities trigger again; every one of the controller when absent.
    pub(crate) from: Option<Selector>,
    /// The event that causes the trigger; every event when absent.
    pub(crate) cause: Option<TriggerPattern>,
}

/// A change to the mana of a tap that a permanent in play or an effect has in force.
#[derive(Debug, Clone)]
pub(crate) struct ManaRule {
    /// The player who controls the rule.
    pub(crate) controller: PlayerId,
    /// The permanent or effect that has the rule.
    pub(crate) source: ObjectRef,
    /// The players whose taps are changed.
    pub(crate) who: Vec<PlayerId>,
    /// The permanents tapped that it covers.
    pub(crate) what: Selector,
    /// The change.
    pub(crate) change: ManaChange,
}

/// What a rule does to a player's maximum hand size (CR 402.2).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum HandSize {
    /// No maximum.
    NoMaximum,
    /// This maximum.
    Set(u32),
    /// The maximum is changed by this much.
    Change(i64),
}

/// A rule about the maximum hand size of a player, with when it was made (`made`).
#[derive(Debug, Clone, Copy)]
struct HandRule {
    made: (bool, u64),
    player: PlayerId,
    size: HandSize,
}

/// The rules in force in a state.
// Independent rules in force, not the states of one machine.
#[allow(clippy::struct_excessive_bools)]
#[derive(Debug, Default)]
pub(crate) struct RulesInForce {
    /// The combat permissions and requirements of `combat_quirks`.
    pub(crate) quirks: crate::combat_quirks::QuirkRules,
    must_attack: BTreeSet<ObjectId>,
    /// The players who must attack with at least one creature, each with the defenders it attacks (any when empty).
    pub(crate) attack_with_one: Vec<(Vec<PlayerId>, Vec<AttackTarget>)>,
    attack_players: Vec<(ObjectId, PlayerId)>,
    /// The planeswalkers creatures attack if able: by creature, and by the player whose creatures do.
    attack_at: Vec<(AttackerOf, ObjectRef)>,
    must_block: BTreeSet<ObjectId>,
    uncounterable: BTreeSet<ObjectId>,
    unregenerable: BTreeSet<ObjectId>,
    /// The permanents whose damage can't be prevented or dealt to another recipient.
    damage_stays: BTreeSet<ObjectId>,
    /// The sources whose damage to a creature can't be prevented or dealt to another recipient.
    damage_stays_from: BTreeSet<ObjectId>,
    no_life_gain: BTreeSet<PlayerId>,
    no_life_loss: BTreeSet<PlayerId>,
    no_damage_loss: BTreeSet<PlayerId>,
    life_floors: BTreeMap<PlayerId, Vec<i32>>,
    radiation_gains: BTreeSet<PlayerId>,
    no_life_change: BTreeSet<PlayerId>,
    /// The players whose costs have their colors drawn anew, one bit for each seat by index (a set this small keeps the
    /// cached rules small).
    cost_colors: u64,
    /// The players who pay no commander tax, one bit for each seat by index.
    no_commander_tax: u64,
    player_keywords: Vec<(PlayerId, Keyword)>,
    no_draw: BTreeSet<PlayerId>,
    draw_bottom: BTreeSet<PlayerId>,
    no_search: BTreeSet<PlayerId>,
    no_own_search: BTreeSet<PlayerId>,
    /// The fewest top cards each player may search of a library (Aven Mindcensor); every card when absent.
    search_top: BTreeMap<PlayerId, u32>,
    /// The kinds of counter that hold a permanent down in its controller's untap step (Freyalise's Winds).
    pub(crate) untap_removes: BTreeSet<CounterKind>,
    /// The changes to the mana of a tap.
    pub(crate) mana: Vec<ManaRule>,
    vote_again: BTreeSet<PlayerId>,
    /// The players who choose how others block, by whose blocks, the last in force winning.
    r6400_block_choosers: BTreeMap<PlayerId, PlayerId>,
    /// The player who casts every ballot, the last in force winning.
    r6400_vote_chooser: Option<PlayerId>,
    /// Who chooses the attackers, if a rule says another player does (CR 508.1a).
    r5081_attack_chooser: Option<PlayerId>,
    /// The rules that make sources colorless sources of damage (CR 609.7).
    r6097_colorless: Vec<Unpreventable>,
    /// The players who get an additional vote (CR 701.38d), once for each rule that gives one.
    extra_vote: Vec<PlayerId>,
    /// How many rules reverse the turn order; an odd count runs it the other way.
    r376_reversals: usize,
    /// The sides each player may attack only the nearest opponent on, left `true`, one entry for each rule.
    r376_nearest: Vec<bool>,
    skip_extra_turns: BTreeSet<PlayerId>,
    /// One entry for each rule that lets a permanent's power-up abilities be activated an additional time.
    power_up_again: Vec<ObjectRef>,
    /// One entry for each rule that doubles a player's coins: a player listed twice flips four.
    flip_two: Vec<PlayerId>,
    /// The most creatures of one name each player may control, the lowest of the rules that name them.
    same_name_limit: BTreeMap<PlayerId, u32>,
    /// The players whose cards and tokens flip to be exiled on their way to a graveyard.
    flip_exiled: BTreeMap<PlayerId, ObjectRef>,
    /// The permanents each player's untap step flip holds down on a loss.
    flip_stay_tapped: BTreeMap<PlayerId, BTreeSet<ObjectId>>,
    /// The players who flip as they would gain life.
    flip_no_gain: BTreeMap<PlayerId, ObjectRef>,
    /// The players whose first set of coin flips each turn comes up heads.
    r6700_first_heads: BTreeSet<PlayerId>,
    /// One entry for each rule that makes a player face a villainous choice an additional time.
    r6700_villainous_again: Vec<PlayerId>,
    /// One entry for each rule that adds a die to a player's rolls: a player listed twice rolls two more.
    extra_die: Vec<PlayerId>,
    /// The rules that let a player change a result after they roll, in timestamp order.
    r6402_change_roll: Vec<R6402RollChanger>,
    /// The rules that let a player exchange a result with a number a permanent stored, in timestamp order.
    r113_exchange_roll: Vec<R113RollExchanger>,
    /// The rules that let a player reroll dice after they roll, in timestamp order.
    r706_reroll: Vec<R706Reroller>,
    /// Whether blocks are declared as piles this turn.
    r509_block_piles: bool,
    /// Whether a creature in a sector can be blocked only by creatures in the same sector.
    p170a_sector_blocks: bool,
    /// The permanents that note the mana value of each card put into exile, in timestamp order.
    r113_note_exiled: Vec<ObjectRef>,
    /// The sticker kickers each player's spells may be paid for, one for each rule, in timestamp order.
    r114_sticker_kickers: Vec<R114Kicker>,
    /// The rules that let a player pay any amount of mana in addition for a spell (`Rule::R6012fPayAnyAmount`), one for each
    /// rule, in timestamp order.
    r6012f_any_amount: Vec<(PlayerId, ObjectRef, mtg_cards::refs::Selector)>,
    /// The players who keep unspent mana as steps end, with the type kept (every type when `None`).
    keep_mana: Vec<(PlayerId, Option<ManaType>)>,
    /// The players whose lost mana becomes another type, in timestamp order.
    mana_becomes: Vec<(PlayerId, ManaType)>,
    /// The most cards each listed player may draw in a turn.
    draw_limit: Vec<(PlayerId, u32)>,
    /// The players who may pay 2 life rather than mana of a color.
    life_for_mana: Vec<(PlayerId, mtg_core::color::Color)>,
    /// The players who may pay 2 life for one symbol of a color of the spells a selector picks, once for each rule.
    life_for_one: Vec<(PlayerId, mtg_core::color::Color, Selector)>,
    /// The players whose opponents' spells and abilities can't make them sacrifice.
    spared_sacrifice: BTreeSet<PlayerId>,
    /// The players whose opponents' spells and abilities can't make them discard.
    spared_discard: BTreeSet<PlayerId>,
    /// The players who may spend mana as though it were of any color or type, with the spells it is for.
    spend_mana_as: Vec<SpendManaAsHeld>,
    reveal_top: BTreeSet<PlayerId>,
    reveal_hand: BTreeSet<PlayerId>,
    /// The cards a rule keeps revealed in their owners' hands (`Rule::R119PlaysRevealed`).
    r119_revealed: Vec<ObjectRef>,
    /// Who controls each player while they search their library, the latest rule last.
    control_searches: Vec<(PlayerId, PlayerId)>,
    /// Whose searches exile what they find, with the controller and source of each rule that says so.
    exile_found: Vec<(PlayerId, PlayerId, Option<ObjectRef>)>,
    /// The players who may activate each planeswalker's loyalty abilities twice each turn.
    loyalty_twice: BTreeSet<PlayerId>,
    /// The planeswalkers whose loyalty abilities may be activated twice each turn.
    p158_loyalty_twice: Vec<ObjectRef>,
    /// For each player, how many more loyalty activations of each of their planeswalkers the rules in force allow.
    loyalty_once_more: BTreeMap<PlayerId, u32>,
    /// The loyalty abilities that may be activated more times this turn, with how many more each rule allows.
    r6603_loyalty_again: Vec<(ObjectRef, usize, u32)>,
    /// The costs each player may pay rather than the echo cost of a permanent they control, in the order the rules began.
    echo_rather: Vec<(PlayerId, mtg_cards::cost::Cost)>,
    /// The reveals of first draws in force: the controller, the source, whether optional, whether on their turns only.
    reveal_first_draw: Vec<(PlayerId, Option<ObjectRef>, bool, bool)>,
    /// The players whose creatures can boast twice during each of their turns.
    pub(crate) boast_twice: BTreeSet<PlayerId>,
    /// The players who reveal each card they draw.
    pub(crate) r111_reveal_draws: BTreeSet<PlayerId>,
    /// The players who may activate loyalty abilities whenever they could cast an instant.
    loyalty_any_time: BTreeSet<PlayerId>,
    /// The planeswalkers whose loyalty abilities the controller of a rule may activate whenever they could cast an instant.
    clread13_loyalty_any_time_of: Vec<NoLegendFor>,
    /// The loyalty counters each player's loyalty abilities cost in addition.
    loyalty_more: BTreeMap<PlayerId, u32>,
    skip_draw: BTreeSet<PlayerId>,
    /// The players who may activate exhaust abilities again (`R6007ExhaustAgain`).
    exhaust_again: BTreeSet<PlayerId>,
    /// How many cascade lands each player may put onto the battlefield (`R122CascadeLand`).
    r122_cascade_lands: BTreeMap<PlayerId, u32>,
    /// The counter caps on permanents: the permanent, the kind and the most it may have (`R6500CounterCap`).
    r6500_caps: Vec<(ObjectId, CounterKind, u32)>,
    /// The players whose planeswalkers stay with 0 loyalty (`R6500ZeroLoyaltyStays`).
    r6500_zero_loyalty: BTreeSet<PlayerId>,
    look_top: BTreeSet<PlayerId>,
    /// Who may look at the top card of whose library (`Rule::LookAtTopOf`): the looker, then the owner.
    pub(crate) cle3_look_top_of: BTreeSet<(PlayerId, PlayerId)>,
    r605_tap_others: Vec<(PlayerId, Vec<mtg_cards::spend::SpendOn>)>,
    extra_lands: BTreeMap<PlayerId, u32>,
    again: Vec<Again>,
    /// What the rules do to the maximum hand sizes, in timestamp order once they are gathered.
    hand_sizes: Vec<HandRule>,
    no_legend: BTreeSet<PlayerId>,
    /// The players other graveyards are open to as their own.
    pub(crate) ce6_graveyards_as_own: BTreeSet<PlayerId>,
    no_legend_for: Vec<NoLegendFor>,
    /// The sources whose effects a player may pay to ignore, with the price (`Rule::PayToIgnore`).
    pay_to_ignore: Vec<Ignorable>,
    /// The creatures whose abilities may be activated as though they had haste, by rule.
    haste_for_abilities: Vec<NoLegendFor>,
    untap_during: Vec<UntapDuring>,
    untap_limits: Vec<crate::rmt4_untap_limit::UntapLimit>,
    /// The players who choose the card type they untap during their untap steps (`Rule::R112UntapChosenType`).
    r112_untap_chosen: Vec<(PlayerId, ObjectId)>,
    /// Who draws a card during whose draw steps, once for each rule (`Rule::Ce7DrawDuring`).
    ce7_draw_during: Vec<(PlayerId, Vec<PlayerId>)>,
    unpreventable: Vec<Unpreventable>,
    casts: Vec<Cast>,
    taxes: Vec<Taxing>,
    block_taxes: Vec<crate::block_tax::BlockTaxing>,
    looks: Vec<Look>,
    face_down_looks: Vec<Look>,
    attack_limit: Option<u32>,
    attack_limit_at: BTreeMap<AttackTarget, u32>,
    block_limit: Option<u32>,
    block_limit_each: BTreeMap<PlayerId, u32>,
    /// The prohibitions (`prohibit.rs`).
    pub(crate) cants: Vec<crate::prohibit::Banned>,
    /// The spell cost rules of static abilities, with their controllers and sources; those of resolved effects are read
    /// from the effects (`announce/modifiers.rs`).
    pub(crate) static_spell_costs: Vec<(Rule, PlayerId, ObjectRef)>,
    /// The rules about targets in graveyards, losing, casting and combat damage.
    pub(crate) w17b: crate::w17b_statics::W17bRules,
    /// All damage is dealt as though its source had wither.
    pub(crate) damage_as_wither: bool,
    /// Players losing unspent mana lose that much life.
    pub(crate) mana_burn: bool,
    /// The players creatures can attack as though they had haste.
    pub(crate) haste_at: BTreeSet<PlayerId>,
    /// The players who may spend mana of a color as another color, or as any color when none is named, by an effect.
    pub(crate) clread24_spend_color_as: Vec<(
        PlayerId,
        mtg_core::color::Color,
        Option<mtg_core::color::Color>,
    )>,
}

/// A tax on attacking in force, with whose it is.
#[derive(Debug, Clone)]
pub(crate) struct Taxing {
    /// The controller of the effect or permanent that taxes, for the selector's "you".
    pub(crate) controller: PlayerId,
    /// The object that taxes, for the selector's "this"; none for a rule that no object began.
    pub(crate) source: Option<ObjectRef>,
    /// The tax.
    pub(crate) tax: AttackTax,
}

/// A permission to look at face-down cards in exile, with whose it is.
#[derive(Debug, Clone)]
pub(crate) struct Look {
    /// The controller of the effect or permanent that gives it, for the selector's "you".
    controller: PlayerId,
    /// The object that gives it.
    source: ObjectRef,
    /// The players who may look.
    who: Vec<PlayerId>,
    /// The cards they may look at; every face-down card in exile when empty.
    what: Selector,
    /// Only these objects; every card `what` selects when absent.
    only: Option<Vec<ObjectRef>>,
}

/// A permission to cast cards, with whose it is.
#[derive(Debug, Clone)]
// The flags mirror those of `CastPermission`.
#[allow(clippy::struct_excessive_bools)]
pub(crate) struct Cast {
    /// The controller of the effect or permanent that gives it, for the selector's "you".
    pub(crate) controller: PlayerId,
    /// The object that gives it.
    pub(crate) source: ObjectRef,
    /// The players who may cast.
    pub(crate) who: Vec<PlayerId>,
    /// The cards they may cast; every card when empty.
    pub(crate) what: Selector,
    /// The zone they are cast from; wherever they are when absent.
    pub(crate) from: Option<ZoneKind>,
    /// Cast without paying their mana costs.
    pub(crate) free: bool,
    /// Cast as though they had flash.
    pub(crate) flash: bool,
    /// Only these objects; every card `what` selects when absent.
    pub(crate) only: Option<Vec<ObjectRef>>,
    /// A land among the cards may be played too.
    pub(crate) play: bool,
    /// Only once during each of the controller's turns, and only on their turns.
    pub(crate) once: bool,
    /// With `once`, once each turn on every player's turn.
    pub(crate) any_turn: bool,
    /// What the caster pays in addition to the other costs of a cast through it.
    pub(crate) additional: Option<Cost>,
    /// How the mana of a cast through it may be spent.
    pub(crate) spend_as: SpendAs,
    /// The permission is open only while this holds for the controller.
    pub(crate) when: Option<Condition>,
    /// The mana paid in place of the mana cost of the card.
    pub(crate) rather: Option<ManaCost>,
    /// What is paid in place of the mana cost of the card, its amounts counted for the card cast.
    pub(crate) instead: Option<Cost>,
    /// It opens no zone: it covers only a card its player may cast anyway.
    pub(crate) opens_no_zone: bool,
    /// What a spell cast through it gets.
    pub(crate) riders: Vec<CastRider>,
    /// At most this many of the `only` objects may be cast or played through it while it lasts.
    pub(crate) limit: Option<u32>,
    /// The effect that gives it; none for one an ability of the source holds.
    pub(crate) effect: Option<EffectId>,
}

impl Cast {
    /// Whether a cast through the permission from `zone` is for the printed mana cost, with what the permission adds: not a free
    /// cast and not one for another mana cost.
    pub(crate) fn adds_to_printed(&self, zone: ZoneKind) -> bool {
        !self.free && self.rather.is_none() && self.instead.is_none() && self.from == Some(zone)
    }

    /// Whether the permission lets its cards be cast as though they had flash for their mana cost: one that waives or replaces
    /// the cost gives flash to a cast through it alone.
    pub(crate) fn clread16_flash_alone(&self) -> bool {
        self.flash && !self.free && self.rather.is_none() && self.instead.is_none()
    }

    /// Whether the permission reaches the zone `card` is in for `player`: another player's graveyard, hand or library only
    /// when the permission names the cards it covers or their owner ("from an opponent's graveyard", "from that player's
    /// hand"), so "from your graveyard" stays at home.
    fn reaches(&self, player: PlayerId, card: &GameObject) -> bool {
        match card.zone() {
            Zone::Graveyard(owner) | Zone::Hand(owner) | Zone::Library(owner)
                if owner != player =>
            {
                self.only.is_some() || self.names_owner()
            }
            _ => true,
        }
    }

    /// Whether the permission may open `zone` of players other than the caster.
    pub(crate) fn cle3_opens_others(&self, zone: ZoneKind) -> bool {
        self.from == Some(zone) && (self.only.is_some() || self.names_owner())
    }

    /// Whether the permission's cards are named by their owner (`Pred::OwnedBy`).
    pub(crate) fn names_owner(&self) -> bool {
        self.what
            .0
            .iter()
            .any(|pred| matches!(pred, mtg_cards::refs::Pred::OwnedBy(_)))
    }

    /// Whether the permission lets `player` cast the card `card`, which is in its zone now.
    pub(crate) fn covers(&self, state: &GameState, player: PlayerId, card: &GameObject) -> bool {
        // "As though those cards were in your graveyard": what the player's own graveyard allows covers it too.
        self.ce6_covers(state, player, card)
            || crate::ce6_as_own::view(state, player, card.id()).is_some_and(|view| {
                view.object(card.id())
                    .is_some_and(|lent| self.ce6_covers(&view, player, lent))
            })
    }

    /// [`Cast::covers`] for the card where it lies.
    fn ce6_covers(&self, state: &GameState, player: PlayerId, card: &GameObject) -> bool {
        (!self.opens_no_zone
            || self.ce8_of_the_card(card)
            || r305c_cast_anyway(state, player, card))
            && self.c11b_open(state)
            && self.r5503_open(state)
            && self.when_holds(state, player)
            && self.who.contains(&player)
            && self.reaches(player, card)
            && self
                .only
                .as_ref()
                .is_none_or(|only| only.contains(&card.reference()))
            && self
                .from
                .is_none_or(|zone| crate::resolve::zone_kind(card.zone()) == zone)
            && (self.what.is_empty()
                || Scope::r114_permitted(state, (self.controller, self.source), player)
                    .selects(&self.what, card.reference())
                    .unwrap_or(false)
                // "Cast spells with mana value 4 or greater": one with {X} in its cost by an X that makes it one
                // (CR 202.3e, 601.3e).
                || card.card().x_in_cost > 0
                    && card.zone() != Zone::Stack
                    && (1..=Self::ASKED_X).any(|x| self.picks_with_x(state, player, card.id(), x)))
    }

    /// The most X a permission is asked about before the spell is announced.
    const ASKED_X: u32 = 20;

    /// Whether it is the card's own permission to be cast as though it had flash, which opens no zone and holds for a cast
    /// in any way from any zone (CR 702.8a).
    fn ce8_of_the_card(&self, card: &GameObject) -> bool {
        self.flash && self.from.is_none() && self.source == card.reference()
    }

    /// Whether the permission picks the card `id` when it is cast with `x`.
    pub(crate) fn picks_with_x(
        &self,
        state: &GameState,
        player: PlayerId,
        id: ObjectId,
        x: u32,
    ) -> bool {
        self.what.is_empty()
            || state.object(id).is_some_and(|card| {
                Scope {
                    cast_x: Some((id, x)),
                    ..Scope::r114_permitted(state, (self.controller, self.source), player)
                }
                .selects(&self.what, card.reference())
                .unwrap_or(false)
            })
    }

    /// Whether the condition of the permission holds for `player`, who would cast through it; a condition that cannot be read
    /// does not.
    fn when_holds(&self, state: &GameState, player: PlayerId) -> bool {
        self.when.as_ref().is_none_or(|condition| {
            Scope::announcing(state, player, self.source)
                .holds(condition)
                .unwrap_or(false)
        })
    }

    /// Whether a permission that works once each turn is open: it is its controller's turn (any turn with `any_turn`) and
    /// no spell was cast through it this turn (`Tally::C11bOnceUsed` of its source and the cards it covers). Any other permission is always open.
    fn c11b_open(&self, state: &GameState) -> bool {
        !self.once
            || ((self.any_turn || state.is_active(self.controller))
                && state.object_tallied(self.source, None, Tally::C11bOnceUsed(self.mp4_covered()))
                    == 0)
    }

    /// What tells the permissions of one source apart: the effect that gives it (each resolution gives one of its own), or
    /// for a static one the cards it covers, 0 for every card ("you may play a land and cast a permanent spell of each
    /// permanent type from your graveyard").
    fn mp4_covered(&self) -> u64 {
        match self.effect {
            Some(effect) => crate::hash::stable_hash(&(effect, &self.what)),
            None if self.what.is_empty() => 0,
            None => crate::hash::stable_hash(&self.what),
        }
    }

    /// The source and covered cards by which the uses of a permission that works once each turn are counted.
    fn mp4_once_key(&self) -> OnceKey {
        (self.source, self.mp4_covered())
    }

    /// Whether a permission with a limit has room for another card while it lasts, over every turn it spans. Any other
    /// permission always has.
    pub(crate) fn r5503_open(&self, state: &GameState) -> bool {
        self.limit.is_none_or(|limit| {
            let used = state.p158_limit_uses.get(&self.limit_key());
            used.copied().unwrap_or(0) < limit
        })
    }

    /// The greatest mana value of a card it covers ("a spell with mana value X or less"); the greatest number of all where
    /// it names none.
    fn most_mana_value(&self, state: &GameState) -> i64 {
        let scope = Scope::announcing(state, self.controller, self.source);
        let most = self.what.0.iter().filter_map(|pred| match pred {
            Pred::Compare {
                stat: StatKind::ManaValue,
                op: Cmp::Le,
                to,
            } => scope.amount(to).ok(),
            _ => None,
        });
        most.min().map_or(i64::MAX, i64::from)
    }

    /// What keys the uses of a limited permission.
    fn limit_key(&self) -> LimitKey {
        (self.effect, self.source, self.mp4_covered())
    }

    /// Whether its uses are counted: it works once each turn or for a number of cards.
    const fn counted(&self) -> bool {
        self.once || self.limit.is_some()
    }

    /// Whether the permission lets `player` play the land `card` from the zone it is in.
    pub(crate) fn plays(&self, state: &GameState, player: PlayerId, card: &GameObject) -> bool {
        self.play && self.covers(state, player, card)
    }
}

/// Permanents the legend rule does not apply to: whose rule it is and which permanents.
#[derive(Debug, Clone)]
pub(crate) struct NoLegendFor {
    /// The player the selector is judged for.
    pub(crate) controller: PlayerId,
    /// The object that has the rule.
    pub(crate) source: ObjectRef,
    /// The permanents.
    pub(crate) what: Selector,
}

/// Permanents that untap in other untap steps: whose rule it is, which permanents, and whose steps.
#[derive(Debug, Clone)]
pub(crate) struct UntapDuring {
    /// The player whose permanents untap.
    pub(crate) controller: PlayerId,
    /// The object that has the rule.
    pub(crate) source: ObjectRef,
    /// The permanents, among those the controller controls.
    pub(crate) what: Selector,
    /// The players whose untap steps untap them.
    pub(crate) whose: Vec<PlayerId>,
}

/// Damage that can't be prevented: whose rule it is, and which damage it covers.
#[derive(Debug, Clone)]
struct Unpreventable {
    controller: PlayerId,
    source: ObjectRef,
    from: Selector,
    combat: Option<bool>,
}

impl RulesInForce {
    /// The players with a total damage can't take their life below.
    pub(crate) fn floored_players(&self) -> impl Iterator<Item = PlayerId> + '_ {
        self.life_floors.keys().copied()
    }

    /// Keeps the least limit on the attacks at each of the defenders.
    fn w14a_limit_attacks_at(&mut self, most: u32, at: &[AttackTarget]) {
        for target in at {
            let least = self
                .attack_limit_at
                .get(target)
                .map_or(most, |was| (*was).min(most));
            self.attack_limit_at.insert(*target, least);
        }
    }

    /// Keeps the least limit on the blocks of each of the players.
    fn w14a_limit_blocks(&mut self, most: u32, who: &[PlayerId]) {
        for player in who {
            let least = self
                .block_limit_each
                .get(player)
                .map_or(most, |was| (*was).min(most));
            self.block_limit_each.insert(*player, least);
        }
    }

    /// Puts what a rule does to the maximum hand size of `player` in force; `gather` dates it.
    fn put_hand(&mut self, player: PlayerId, size: HandSize) {
        self.hand_sizes.push(HandRule {
            made: (false, 0),
            player,
            size,
        });
    }

    /// The maximum hand size of `player` in force, `base` where no rule has a say; none for no maximum. The rules apply in
    /// timestamp order (CR 613.11), so one that sets a size counts after "no maximum hand size" and before what changes it.
    fn hand_size(&self, player: PlayerId, base: Option<usize>) -> Option<usize> {
        self.hand_sizes
            .iter()
            .filter(|rule| rule.player == player)
            .fold(base, |now, rule| match rule.size {
                HandSize::NoMaximum => None,
                HandSize::Set(size) => Some(usize::try_from(size).unwrap_or(usize::MAX)),
                HandSize::Change(by) => now.map(|now| {
                    let size = i64::try_from(now).unwrap_or(i64::MAX).saturating_add(by);
                    usize::try_from(size.max(0)).unwrap_or(usize::MAX)
                }),
            })
    }

    /// Puts a rule about hands, the legend rule or the untap step in force.
    fn put_option(&mut self, rule: &Rule, controller: PlayerId, source: Option<ObjectRef>) {
        match rule {
            Rule::MaxHandSize(sizes) => {
                for (player, size) in sizes {
                    self.put_hand(*player, HandSize::Set(*size));
                }
            }
            Rule::HandSizeChange(changes) => {
                for (player, by) in changes {
                    self.put_hand(*player, HandSize::Change(*by));
                }
            }
            Rule::NoLegendRule(players) => self.no_legend.extend(players),
            Rule::Ce6OthersGraveyardsAsOwn(players) => self.ce6_graveyards_as_own.extend(players),
            Rule::TriggerAgain {
                cause,
                source: from,
            } => {
                if let Some(source) = source {
                    self.again.push(Again {
                        controller,
                        source,
                        from: from.clone(),
                        cause: cause.as_deref().cloned(),
                    });
                }
            }
            Rule::AbilitiesAsThoughHaste(what) => {
                if let Some(source) = source {
                    self.haste_for_abilities.push(NoLegendFor {
                        controller,
                        source,
                        what: what.clone(),
                    });
                }
            }
            Rule::Clread13LoyaltyAnyTimeOf(what) => {
                if let Some(source) = source {
                    self.clread13_loyalty_any_time_of.push(NoLegendFor {
                        controller,
                        source,
                        what: what.clone(),
                    });
                }
            }
            Rule::NoLegendRuleFor(what) => {
                if let Some(source) = source {
                    self.no_legend_for.push(NoLegendFor {
                        controller,
                        source,
                        what: what.clone(),
                    });
                }
            }
            Rule::PayToIgnore(cost) => {
                if let Some(source) = source {
                    self.pay_to_ignore.push(Ignorable {
                        source,
                        payers: None,
                        cost: Cost(vec![CostItem::Mana(ManaCostX::new(0, cost.clone()))]),
                    });
                }
            }
            Rule::PayToIgnoreBy { payers, cost } => {
                if let Some(source) = source {
                    self.pay_to_ignore.push(Ignorable {
                        source,
                        payers: Some(payers.clone()),
                        cost: cost.clone(),
                    });
                }
            }
            Rule::UntapDuring { what, whose } => {
                if let Some(source) = source {
                    self.untap_during.push(UntapDuring {
                        controller,
                        source,
                        what: what.clone(),
                        whose: whose.clone(),
                    });
                }
            }
            _ => {}
        }
    }

    /// Opens the flash or free cast of a `NextSpell` rule; costs and keywords are read from the rule when a spell is
    /// announced.
    fn put_next_spell(
        &mut self,
        what: &Selector,
        benefit: &mtg_cards::modify::SpellBenefit,
        controller: PlayerId,
        source: Option<ObjectRef>,
    ) {
        use mtg_cards::modify::SpellBenefit;
        let (free, flash) = match benefit {
            SpellBenefit::Free => (true, false),
            SpellBenefit::Flash => (false, true),
            // "Rather than pay the mana cost of the next spell you cast this turn, you may pay ...": a cast for that cost.
            SpellBenefit::Rather(cost) => {
                if let Some(source) = source {
                    self.casts.push(Cast {
                        controller,
                        source,
                        who: vec![controller],
                        what: what.clone(),
                        from: None,
                        free: false,
                        flash: false,
                        only: None,
                        play: false,
                        once: false,
                        any_turn: false,
                        additional: None,
                        spend_as: SpendAs::Normal,
                        when: None,
                        rather: None,
                        instead: Some(cost.clone()),
                        opens_no_zone: false,
                        riders: Vec::new(),
                        limit: None,
                        effect: None,
                    });
                }
                return;
            }
            SpellBenefit::Cost { .. }
            | SpellBenefit::Keyword(_)
            | SpellBenefit::Uncounterable
            | SpellBenefit::R6503Resolves(_)
            | SpellBenefit::R112SpendAs(_) => {
                return;
            }
        };
        if let Some(source) = source {
            self.casts.push(Cast {
                controller,
                source,
                who: vec![controller],
                what: what.clone(),
                from: None,
                free,
                flash,
                only: None,
                play: false,
                once: false,
                any_turn: false,
                additional: None,
                spend_as: SpendAs::Normal,
                when: None,
                rather: None,
                instead: None,
                opens_no_zone: false,
                riders: Vec::new(),
                limit: None,
                effect: None,
            });
        }
    }

    /// Puts a rule in force. `controller` and `source` are those of the effect or the permanent that has the rule.
    #[allow(clippy::too_many_lines)]
    fn put(&mut self, rule: &Rule, controller: PlayerId, source: Option<ObjectRef>) {
        let ids = |named: &[ObjectRef]| named.iter().map(|r| r.id).collect::<Vec<_>>();
        match rule {
            Rule::MustAttack(named) => self.must_attack.extend(ids(named)),
            Rule::MustAttackWithOne { players, at } => {
                self.attack_with_one.push((players.clone(), at.clone()));
            }
            Rule::MustAttackPlayers(pairs) => self
                .attack_players
                .extend(pairs.iter().map(|(named, player)| (named.id, *player))),
            Rule::MustAttackAt {
                creatures,
                players,
                at,
                ..
            } => {
                self.attack_at.extend(
                    creatures
                        .iter()
                        .map(|named| (AttackerOf::Creature(*named), *at))
                        .chain(
                            players
                                .iter()
                                .map(|player| (AttackerOf::Player(*player), *at)),
                        ),
                );
            }
            Rule::MustBlock(named) => self.must_block.extend(ids(named)),
            Rule::MustBlockAttacker { .. } | Rule::Combat { .. } | Rule::IgnoreHexproof { .. } => {
                self.quirks.put(rule);
            }
            Rule::AttackTax(tax) => self.taxes.push(Taxing {
                controller,
                source,
                tax: tax.clone(),
            }),
            Rule::BlockTax(tax) => self.block_taxes.push(crate::block_tax::BlockTaxing {
                controller,
                source,
                tax: tax.clone(),
            }),
            Rule::AttackLimit(most) => {
                self.attack_limit = Some(self.attack_limit.map_or(*most, |was| was.min(*most)));
            }
            Rule::AttackLimitAt { most, at } => self.w14a_limit_attacks_at(*most, at),
            Rule::BlockLimit(most) => {
                self.block_limit = Some(self.block_limit.map_or(*most, |was| was.min(*most)));
            }
            Rule::BlockLimitEach { most, who } => self.w14a_limit_blocks(*most, who),
            Rule::CantBeCountered(named) => self.uncounterable.extend(ids(named)),
            Rule::CantBeRegenerated(named) => self.unregenerable.extend(ids(named)),
            Rule::DamageStaysOn(named) => self.damage_stays.extend(ids(named)),
            Rule::DamageStaysFrom(named) => self.damage_stays_from.extend(ids(named)),
            Rule::CantGainLife(players) => self.no_life_gain.extend(players),
            Rule::CantLoseLife(players) => self.no_life_loss.extend(players),
            Rule::NoLifeLossFromDamage(players) => self.no_damage_loss.extend(players),
            Rule::LifeFloor { players, floor } => {
                for player in players {
                    self.life_floors.entry(*player).or_default().push(*floor);
                }
            }
            Rule::RadiationGainsLife(players) => self.radiation_gains.extend(players),
            Rule::LifeTotalCantChange(players) => self.no_life_change.extend(players),
            Rule::CostColorsDrawn(players) => {
                self.cost_colors |= players
                    .iter()
                    .map(|p| seat_bit(*p))
                    .fold(0, |all, bit| all | bit);
            }
            Rule::NoCommanderTax(players) => {
                self.no_commander_tax |= players
                    .iter()
                    .map(|p| seat_bit(*p))
                    .fold(0, |all, bit| all | bit);
            }
            Rule::PlayersHave { who, keyword } => self
                .player_keywords
                .extend(who.iter().map(|player| (*player, keyword.clone()))),
            Rule::CantDraw(players) => self.no_draw.extend(players),
            Rule::DrawFromBottom(players) => self.draw_bottom.extend(players),
            Rule::CantSearch(players) => self.no_search.extend(players),
            Rule::OwnSpellsCantSearch(players) => self.no_own_search.extend(players),
            Rule::UntapRemovesCounters(kind) => {
                self.untap_removes.insert(kind.clone());
            }
            Rule::SearchTop { players, count } => {
                for player in players {
                    let top = self.search_top.entry(*player).or_insert(*count);
                    *top = (*top).min(*count);
                }
            }
            Rule::ManaProduced { what, who, change } => {
                if let Some(source) = source {
                    self.mana.push(ManaRule {
                        controller,
                        source,
                        who: who.clone(),
                        what: what.clone(),
                        change: *change,
                    });
                }
            }
            Rule::VoteAgain(players) => self.vote_again.extend(players),
            Rule::R6400ChoosesBlocks { chooser, whose } => {
                for player in whose {
                    self.r6400_block_choosers.insert(*player, *chooser);
                }
            }
            Rule::R6400ChoosesVotes(chooser) => self.r6400_vote_chooser = Some(*chooser),
            Rule::R5081ChoosesAttackers(chooser) => self.r5081_attack_chooser = Some(*chooser),
            Rule::R6097ColorlessDamage(from) => {
                if let Some(source) = source {
                    self.r6097_colorless.push(Unpreventable {
                        controller,
                        source,
                        from: from.clone(),
                        combat: None,
                    });
                }
            }
            Rule::ExtraVote(players) => self.extra_vote.extend(players),
            Rule::ReverseTurnOrder => self.r376_reversals += 1,
            Rule::AttackOnlyNearest(left) => self.r376_nearest.extend(left),
            Rule::SkipExtraTurns(players) => self.skip_extra_turns.extend(players),
            Rule::PowerUpAgain(objects) => self.power_up_again.extend(objects),
            Rule::FlipTwoCoins(players) => self.flip_two.extend(players),
            Rule::SameNameLimit { players, most } => {
                for player in players {
                    let limit = self.same_name_limit.entry(*player).or_insert(*most);
                    *limit = (*limit).min(*most);
                }
            }
            Rule::FlipOrExiled(players) => {
                if let Some(source) = source {
                    self.flip_exiled
                        .extend(players.iter().map(|player| (*player, source)));
                }
            }
            Rule::FlipOrStayTapped { players, held } => {
                for player in players {
                    self.flip_stay_tapped
                        .entry(*player)
                        .or_default()
                        .extend(held.iter().map(|object| object.id));
                }
            }
            Rule::FlipOrNoLifeGain(players) => {
                if let Some(source) = source {
                    self.flip_no_gain
                        .extend(players.iter().map(|player| (*player, source)));
                }
            }
            Rule::R6700FirstFlipsHeads(players) => self.r6700_first_heads.extend(players),
            Rule::R6700VillainousAgain(players) => self.r6700_villainous_again.extend(players),
            Rule::ExtraDie(players) => self.extra_die.extend(players),
            Rule::R6402ChangeRoll {
                players,
                source,
                pay,
                by,
                once,
            } => self
                .r6402_change_roll
                .extend(players.iter().map(|player| R6402RollChanger {
                    player: *player,
                    source: *source,
                    pay: pay.clone(),
                    by: *by,
                    once: *once,
                })),
            Rule::R113NoteExiled { source } => self.r113_note_exiled.push(*source),
            Rule::R706Reroll {
                players,
                source,
                cost,
                once,
            } => self
                .r706_reroll
                .extend(players.iter().map(|player| R706Reroller {
                    player: *player,
                    source: *source,
                    cost: cost.clone(),
                    once: *once,
                })),
            Rule::R509BlockPiles => self.r509_block_piles = true,
            Rule::P170aSectorBlocks => self.p170a_sector_blocks = true,
            Rule::R114StickerKicker {
                players,
                source,
                spells,
                cost,
            } => self
                .r114_sticker_kickers
                .extend(players.iter().map(|player| R114Kicker {
                    player: *player,
                    source: *source,
                    spells: spells.clone(),
                    cost: cost.clone(),
                })),
            Rule::R6012fPayAnyAmount {
                players,
                source,
                spells,
            } => self.r6012f_any_amount.extend(
                players
                    .iter()
                    .map(|player| (*player, *source, spells.clone())),
            ),
            Rule::R113ExchangeRoll {
                players,
                source,
                sides,
                slot,
            } => self
                .r113_exchange_roll
                .extend(players.iter().map(|player| R113RollExchanger {
                    player: *player,
                    source: *source,
                    sides: *sides,
                    slot: slot.clone(),
                })),
            Rule::KeepUnspentMana(players, mana) => {
                self.keep_mana.extend(players.iter().map(|p| (*p, *mana)));
            }
            Rule::SpendManaAs {
                players,
                spend_as,
                spells,
                abilities,
                given,
            } => {
                self.spend_mana_as.extend(players.iter().map(|p| {
                    let (spells, abilities) = (spells.clone(), abilities.clone());
                    (*p, *spend_as, spells, abilities, *given, source)
                }));
            }
            Rule::DrawLimit(players, most) => {
                self.draw_limit.extend(players.iter().map(|p| (*p, *most)));
            }
            Rule::OpponentsCantMakeSacrifice(players) => self.spared_sacrifice.extend(players),
            Rule::OpponentsCantMakeDiscardOrSacrifice(players) => {
                self.spared_sacrifice.extend(players);
                self.spared_discard.extend(players);
            }
            Rule::PayLifeForOneSymbol {
                players,
                color,
                spells,
            } => {
                self.life_for_one
                    .extend(players.iter().map(|p| (*p, *color, spells.clone())));
            }
            Rule::PayLifeForMana(players, color) => {
                self.life_for_mana
                    .extend(players.iter().map(|p| (*p, *color)));
            }
            Rule::UnspentManaBecomes(players, into) => {
                self.mana_becomes
                    .extend(players.iter().map(|p| (*p, *into)));
            }
            Rule::RevealTop(players) => self.reveal_top.extend(players),
            Rule::RevealHand(players) => self.reveal_hand.extend(players),
            Rule::R119PlaysRevealed(cards) => {
                self.r119_revealed.extend(cards.iter().copied());
                let who: Vec<Target> = cards.iter().map(|card| Target::Object(*card)).collect();
                for action in [
                    Prohibited::Cast {
                        filter: Selector::default(),
                        more_than: None,
                        unless: None,
                    },
                    Prohibited::PlayLands(Selector::default()),
                ] {
                    self.cants.push(crate::prohibit::Banned::new(
                        &who, &action, controller, source,
                    ));
                }
            }
            Rule::ExileFound(players) => self
                .exile_found
                .extend(players.iter().map(|player| (*player, controller, source))),
            Rule::ControlSearches(players) => self
                .control_searches
                .extend(players.iter().map(|player| (*player, controller))),
            Rule::NoMaxHandSize(players) => {
                for player in players {
                    self.put_hand(*player, HandSize::NoMaximum);
                }
            }
            Rule::LoyaltyTwice(players) => self.loyalty_twice.extend(players),
            Rule::P158LoyaltyTwiceThis(permanent) => self.p158_loyalty_twice.push(*permanent),
            Rule::R6600LoyaltyOnceMore(players) => {
                for player in players {
                    let more = self.loyalty_once_more.entry(*player).or_default();
                    *more = more.saturating_add(1);
                }
            }
            Rule::R6603LoyaltyAgain {
                permanent,
                ability,
                times,
            } => self
                .r6603_loyalty_again
                .push((*permanent, *ability, *times)),
            Rule::EchoRather { players, cost } => self
                .echo_rather
                .extend(players.iter().map(|player| (*player, cost.clone()))),
            Rule::RevealFirstDraw { may, your_turns } => {
                self.reveal_first_draw
                    .push((controller, source, *may, *your_turns));
            }
            Rule::BoastTwice(players) => self.boast_twice.extend(players),
            Rule::R111RevealDraws(players) => self.r111_reveal_draws.extend(players),
            Rule::LoyaltyAnyTime(players) => self.loyalty_any_time.extend(players),
            Rule::LoyaltyCostsMore(more) => {
                for (player, plus) in more {
                    let held = self.loyalty_more.entry(*player).or_insert(0);
                    *held = held.saturating_add(*plus);
                }
            }
            Rule::MaxHandSize(_)
            | Rule::HandSizeChange(_)
            | Rule::NoLegendRule(_)
            | Rule::Ce6OthersGraveyardsAsOwn(_)
            | Rule::NoLegendRuleFor(_)
            | Rule::PayToIgnore(_)
            | Rule::PayToIgnoreBy { .. }
            | Rule::PayToCallOff { .. }
            | Rule::AbilitiesAsThoughHaste(_)
            | Rule::Clread13LoyaltyAnyTimeOf(_)
            | Rule::UntapDuring { .. } => {
                self.put_option(rule, controller, source);
            }
            Rule::SkipDrawStep(players) => self.skip_draw.extend(players),
            Rule::R6007ExhaustAgain(players) => self.exhaust_again.extend(players),
            Rule::R122CascadeLand(players) => {
                for player in players {
                    *self.r122_cascade_lands.entry(*player).or_default() += 1;
                }
            }
            Rule::R6500CounterCap {
                named,
                counter,
                most,
            } => self.r6500_caps.extend(
                ids(named)
                    .into_iter()
                    .map(|id| (id, counter.clone(), *most)),
            ),
            Rule::R6500ZeroLoyaltyStays(players) => self.r6500_zero_loyalty.extend(players),
            Rule::Ce7DrawDuring(whose) => {
                self.ce7_draw_during.push((controller, whose.clone()));
            }
            Rule::R112UntapChosenType(players) => {
                if let Some(source) = source {
                    self.r112_untap_chosen
                        .extend(players.iter().map(|player| (*player, source.id)));
                }
            }
            Rule::UntapLimit { who, what, count } => {
                if let Some(source) = source {
                    self.untap_limits.push(crate::rmt4_untap_limit::UntapLimit {
                        controller,
                        source,
                        who: who.clone(),
                        what: what.clone(),
                        count: *count,
                    });
                }
            }
            Rule::LookAtTop(players) => self.look_top.extend(players),
            Rule::LookAtTopOf { players, owners } => {
                for player in players {
                    self.cle3_look_top_of
                        .extend(owners.iter().map(|owner| (*player, *owner)));
                }
            }
            Rule::R605TapOthersLands { players, only } => self
                .r605_tap_others
                .extend(players.iter().map(|player| (*player, only.clone()))),
            Rule::LookAtExiled { who, what, only } => {
                if let Some(source) = source {
                    self.looks.push(Look {
                        controller,
                        source,
                        who: who.clone(),
                        what: what.clone(),
                        only: only.clone(),
                    });
                }
            }
            Rule::LookAtFaceDown { who, what } => {
                if let Some(source) = source {
                    self.face_down_looks.push(Look {
                        controller,
                        source,
                        who: who.clone(),
                        what: what.clone(),
                        only: None,
                    });
                }
            }
            Rule::AdditionalLandPlays(plays) => {
                for (player, count) in plays {
                    let total = self.extra_lands.entry(*player).or_default();
                    *total = total.saturating_add(*count);
                }
            }
            Rule::TriggerAgain { .. } => self.put_option(rule, controller, source),
            Rule::DamageCantBePrevented {
                source: from,
                combat,
            } => {
                if let Some(source) = source {
                    self.unpreventable.push(Unpreventable {
                        controller,
                        source,
                        from: from.clone(),
                        combat: *combat,
                    });
                }
            }
            Rule::MayCast {
                who,
                what,
                from,
                free,
                flash,
                only,
                play,
                once,
                any_turn,
                additional,
                rather,
                spend_as,
                when,
                any_cast,
                riders,
                limit,
            } => {
                if let Some(source) = source {
                    self.casts.push(Cast {
                        limit: *limit,
                        effect: None,
                        riders: riders.clone(),
                        opens_no_zone: *any_cast,
                        controller,
                        source,
                        who: who.clone(),
                        what: what.clone(),
                        from: *from,
                        free: *free,
                        flash: *flash,
                        only: only.clone(),
                        play: *play,
                        once: *once,
                        any_turn: *any_turn,
                        additional: additional.as_deref().cloned(),
                        spend_as: *spend_as,
                        when: when.as_deref().cloned(),
                        rather: None,
                        instead: rather.as_deref().cloned(),
                    });
                }
            }
            Rule::MayCastRather { casts, cost } => {
                if let Some(source) = source {
                    for (owner, card) in casts {
                        self.casts.push(Cast {
                            controller,
                            source,
                            who: vec![*owner],
                            what: Selector::default(),
                            from: Some(ZoneKind::Exile),
                            free: false,
                            flash: false,
                            only: Some(vec![*card]),
                            play: false,
                            once: false,
                            any_turn: false,
                            additional: None,
                            spend_as: SpendAs::Normal,
                            when: None,
                            rather: Some(cost.clone()),
                            instead: None,
                            opens_no_zone: false,
                            riders: Vec::new(),
                            limit: None,
                            effect: None,
                        });
                    }
                }
            }
            Rule::NextSpell { what, benefit } => {
                self.put_next_spell(what, benefit, controller, source);
            }
            Rule::Cant { who, action } => self.cants.push(crate::prohibit::Banned::new(
                who, action, controller, source,
            )),
            // Shields are read by the replacement step, spell costs by the cost step and the bonuses of a spell's mana
            // where it resolves (`spend_rider::entering`), from the rule changes themselves.
            // The adapt reads its rule from the rule changes themselves, a payment to do something its rule effect (`r114_pay_to_do`).
            // `each_rule` gives an `Arriving` rule over the objects of its group.
            Rule::Arriving { .. }
            | Rule::EntersWith { .. }
            | Rule::R114PayToDo { .. }
            | Rule::R6600AdaptsFresh(_)
            | Rule::Planar
            | Rule::R706IgnoreChosen(_)
            | Rule::SpellCost { .. }
            | Rule::R112SpellsGain { .. }
            | Rule::PreventDamage(_)
            | Rule::Regenerate(_)
            | Rule::DiesInstead { .. }
            | Rule::R6503ResolvesInstead { .. }
            | Rule::Replaces { .. } => {}
            Rule::DamageAsWither => self.damage_as_wither = true,
            Rule::ManaBurn => self.mana_burn = true,
            Rule::Clread24SpendColorAs {
                players,
                mana,
                as_color,
            } => {
                self.clread24_spend_color_as
                    .extend(players.iter().map(|player| (*player, *mana, *as_color)));
            }
            Rule::AttackAsThoughHasteAt(players) => {
                self.haste_at
                    .extend(crate::r303b_haste_at::r303b_named(players));
            }
            Rule::GraveyardCardsUntargetable
            | Rule::CantLoseGame { .. }
            | Rule::CantCastSpells { .. }
            | Rule::ToughnessAssignsDamage(_)
            | Rule::LethalByPower(_)
            | Rule::DamageAsInfect(_)
            | Rule::VentureLimit { .. } => self.w17b.w17b_put(rule, source),
        }
    }
}

/// The exiled cards `only` names, each with its owner, to be cast for `cost` rather than their mana costs.
fn may_cast_rather(
    scope: &Scope<'_>,
    only: &Ref,
    cost: &mtg_cards::mana::ManaCostX,
) -> Result<Rule, ResolveError> {
    let casts = w17b_rule_objects(scope, only, Zone::Exile)?
        .into_iter()
        .filter_map(|named| Some((scope.state.object(named.id)?.owner(), named)))
        .collect();
    Ok(Rule::MayCastRather {
        casts,
        cost: cost.rest().clone(),
    })
}

/// The benefit of a `NextSpell` rule with the times of a cost change counted now.
fn next_spell(
    scope: &Scope<'_>,
    what: &Selector,
    benefit: &mtg_cards::modify::SpellBenefit,
) -> Result<Rule, ResolveError> {
    use mtg_cards::modify::SpellBenefit;
    let benefit = match benefit {
        SpellBenefit::Cost { change, mana, per } => SpellBenefit::Cost {
            change: *change,
            mana: mana.clone(),
            per: mtg_cards::value::Amount::Fixed(
                i32::try_from(scope.amount(per)?.clamp(0, 100)).unwrap_or(0),
            ),
        },
        other => other.clone(),
    };
    Ok(Rule::NextSpell {
        what: what.clone(),
        benefit,
    })
}

/// The players and planeswalkers `at` names, as what creatures attack.
fn w10a_defenders(scope: &Scope<'_>, at: &Ref) -> Result<Vec<AttackTarget>, ResolveError> {
    Ok(scope
        .refs(at)?
        .into_iter()
        .map(|named| match named {
            Target::Player(player) => AttackTarget::Player(player),
            Target::Object(object) => AttackTarget::Planeswalker(object.id),
        })
        .collect())
}

/// "Each opponent can't block with more than one creature this combat": the limit and the players it names.
fn w14a_block_limit_each(scope: &Scope<'_>, most: u32, who: &Ref) -> Result<Rule, ResolveError> {
    Ok(Rule::BlockLimitEach {
        most,
        who: scope.players(who)?,
    })
}

/// "No more than N creatures can attack you each combat": the limit and the defenders it names.
fn attack_limit_at(scope: &Scope<'_>, most: u32, at: &Ref) -> Result<Rule, ResolveError> {
    Ok(Rule::AttackLimitAt {
        most,
        at: w10a_defenders(scope, at)?,
    })
}

/// The objects `who` names in `scope` that are in `zone` now: what the source is attached to for `Attached`.
fn w17b_rule_objects(
    scope: &Scope<'_>,
    who: &Ref,
    zone: Zone,
) -> Result<Vec<ObjectRef>, ResolveError> {
    let named = if matches!(who, Ref::Attached) {
        scope.host().into_iter().collect()
    } else {
        scope.objects(who)?
    };
    // An object that has changed zones since it was named is a new object (CR 400.7).
    Ok(named
        .into_iter()
        .filter(|named| {
            scope
                .state
                .object(named.id)
                .is_some_and(|o| o.counter() == named.counter && o.zone() == zone)
        })
        .collect())
}

/// The battlefield objects `who` names in `scope`.
pub(crate) fn lower_objects(scope: &Scope<'_>, who: &Ref) -> Result<Vec<ObjectRef>, ResolveError> {
    w17b_rule_objects(scope, who, Zone::Battlefield)
}

/// The cards a cast permission covers as its rule begins: a card the resolution bound or targets and `what` names ("you
/// may cast that card", `Pred::Is(Ref::Bound)`; "you may cast target card", `Pred::Is(Ref::Target)`) is named by `only`
/// as it is now, since the name ends with the resolution and the card that leaves its zone is a new object (CR 400.7);
/// the rest of `what` still judges it.
fn r116_bound_only(
    permission: &mtg_cards::modify::CastPermission,
) -> (Selector, Option<mtg_cards::refs::Ref>) {
    if permission.only.is_some() {
        return (permission.what.clone(), permission.only.clone());
    }
    let named = permission
        .what
        .0
        .iter()
        .enumerate()
        .find_map(|(at, pred)| match pred {
            mtg_cards::refs::Pred::Is(
                named @ (mtg_cards::refs::Ref::Bound(_) | mtg_cards::refs::Ref::Target(_)),
            ) => Some((at, named.clone())),
            _ => None,
        });
    let mut what = permission.what.clone();
    let only = named.map(|(at, named)| {
        what.0.remove(at);
        named
    });
    (what, only)
}

/// The objects a cast permission names: "it" of a triggered ability whose source or subject left the battlefield is the
/// card in the graveyard or exile it became, one zone change on (CR 400.7).
fn clread13_permitted(scope: &Scope<'_>, only: &Ref) -> Result<Vec<ObjectRef>, ResolveError> {
    let mut named = scope.objects(only)?;
    if matches!(only, Ref::This) && scope.cause.is_some() {
        for seen in &mut named {
            if let Some(now) = scope.state.object(seen.id)
                && now.counter() == seen.counter + 1
                && matches!(now.zone(), Zone::Graveyard(_) | Zone::Exile)
            {
                *seen = now.reference();
            }
        }
    }
    for card in scope.followed_cards(only) {
        if !named.contains(&card.reference()) {
            named.push(card.reference());
        }
    }
    Ok(named)
}

/// What the data's references name in `scope`, as the engine plays the rule: the permanents, the spells or the players.
/// A rule the engine does not play refuses by name.
#[allow(clippy::too_many_lines)] // one arm for every rule
pub(crate) fn lower_rule(scope: &Scope<'_>, wanted: &GameRule) -> Result<Rule, ResolveError> {
    let objects = |who: &Ref, zone: Zone| w17b_rule_objects(scope, who, zone);
    Ok(match wanted {
        GameRule::DamageCantBePrevented { source, combat } => Rule::DamageCantBePrevented {
            source: source.clone(),
            combat: *combat,
        },
        GameRule::MustAttack(who) => Rule::MustAttack(objects(who, Zone::Battlefield)?),
        GameRule::R6702MustAttackOneOf { who, players } => {
            let players = scope.players(players)?;
            Rule::MustAttackPlayers(
                objects(who, Zone::Battlefield)?
                    .into_iter()
                    .flat_map(|creature| players.iter().map(move |player| (creature, *player)))
                    .collect(),
            )
        }
        GameRule::R6600AdaptsFresh(who) => Rule::R6600AdaptsFresh(objects(who, Zone::Battlefield)?),
        GameRule::MustAttackPlayers { who, players } => Rule::MustAttackPlayers({
            let creatures = objects(who, Zone::Battlefield)?;
            match scope.players(players)?.as_slice() {
                // Every creature of a group attacks the one player named.
                [player] => creatures.into_iter().map(|c| (c, *player)).collect(),
                // With more tokens than one for each player (Doubling Season) the players share them out.
                players => {
                    let count = creatures.len().max(players.len());
                    creatures
                        .into_iter()
                        .enumerate()
                        .filter_map(|(at, c)| Some((c, *players.get(at * players.len() / count)?)))
                        .collect()
                }
            }
        }),
        GameRule::MustAttackAt { who, of, at } => {
            let creatures = match who {
                Some(who) => objects(who, Zone::Battlefield)?,
                None => Vec::new(),
            };
            let players = match of {
                Some(of) => scope.players(of)?,
                None => Vec::new(),
            };
            let mut turn_of = players.clone();
            for creature in &creatures {
                if let Some(controller) =
                    crate::characteristics::controller_of(scope.state, creature.id)
                    && !turn_of.contains(&controller)
                {
                    turn_of.push(controller);
                }
            }
            match objects(at, Zone::Battlefield)?.first() {
                Some(at) => Rule::MustAttackAt {
                    creatures,
                    players,
                    at: *at,
                    turn_of,
                },
                None => Rule::MustAttackAt {
                    creatures: Vec::new(),
                    players: Vec::new(),
                    at: scope.source,
                    turn_of,
                },
            }
        }
        GameRule::MustAttackWithOne { who, at } => Rule::MustAttackWithOne {
            players: scope.players(who)?,
            at: at
                .as_ref()
                .map(|at| w10a_defenders(scope, at))
                .transpose()?
                .unwrap_or_default(),
        },
        GameRule::MustBlock(who) => Rule::MustBlock(objects(who, Zone::Battlefield)?),
        GameRule::MustBlockAttacker { .. }
        | GameRule::Combat { .. }
        | GameRule::IgnoreHexproof { .. } => crate::combat_quirks::lower(scope, wanted)?,
        GameRule::AttackTax {
            who,
            attacked,
            attackers,
            mana,
            life,
            per,
            cost,
        } => {
            let times = usize::try_from(scope.amount(per)?.max(0)).unwrap_or(usize::MAX);
            Rule::AttackTax(AttackTax {
                players: scope.players(who)?,
                attacked: *attacked,
                creatures: attackers.clone(),
                mana: repeated(mana.rest(), times),
                life: life.saturating_mul(u32::try_from(times).unwrap_or(u32::MAX)),
                costs: crate::announce::r6400_combat_costs::r6400_repeated(cost, times),
                per_counter: false,
            })
        }
        GameRule::R6601AttackTaxPerCounter {
            who,
            attacked,
            attackers,
            mana,
        } => Rule::AttackTax(AttackTax {
            players: scope.players(who)?,
            attacked: *attacked,
            creatures: attackers.clone(),
            mana: mana.rest().clone(),
            life: 0,
            costs: Vec::new(),
            per_counter: true,
        }),
        GameRule::BlockTax { .. } => crate::block_tax::lower(scope, wanted)?,
        GameRule::AttackLimit(most) => Rule::AttackLimit(*most),
        GameRule::AttackLimitAt { most, at } => attack_limit_at(scope, *most, at)?,
        GameRule::BlockLimit(most) => Rule::BlockLimit(*most),
        GameRule::BlockLimitEach { most, who } => w14a_block_limit_each(scope, *most, who)?,
        GameRule::CantBeCountered(who) => Rule::CantBeCountered(objects(who, Zone::Stack)?),
        GameRule::DamageStaysOn(who) => Rule::DamageStaysOn(objects(who, Zone::Battlefield)?),
        GameRule::DamageStaysFrom(who) => Rule::DamageStaysFrom(scope.objects(who)?),
        GameRule::CantBeRegenerated(who) => {
            Rule::CantBeRegenerated(objects(who, Zone::Battlefield)?)
        }
        GameRule::CantGainLife(who) => Rule::CantGainLife(scope.players(who)?),
        GameRule::CantLoseLife(who) => Rule::CantLoseLife(scope.players(who)?),
        GameRule::NoLifeLossFromDamage(who) => Rule::NoLifeLossFromDamage(scope.players(who)?),
        GameRule::LifeFloor { who, floor } => Rule::LifeFloor {
            players: scope.players(who)?,
            floor: *floor,
        },
        GameRule::RadiationGainsLife(who) => Rule::RadiationGainsLife(scope.players(who)?),
        GameRule::LifeTotalCantChange(who) => Rule::LifeTotalCantChange(scope.players(who)?),
        GameRule::CostColorsDrawn(who) => Rule::CostColorsDrawn(scope.players(who)?),
        GameRule::NoCommanderTax(who) => Rule::NoCommanderTax(scope.players(who)?),
        GameRule::PlayersHave { who, keyword } => Rule::PlayersHave {
            who: scope.players(who)?,
            // A player holds it who chose nothing: "the chosen card name" is what the source chose.
            keyword: crate::resolve::prim::chosen_in(scope, keyword),
        },
        GameRule::CantDraw(who) => Rule::CantDraw(scope.players(who)?),
        GameRule::DrawFromBottom(who) => Rule::DrawFromBottom(scope.players(who)?),
        GameRule::CantSearch(who) => Rule::CantSearch(scope.players(who)?),
        GameRule::OwnSpellsCantSearch(who) => Rule::OwnSpellsCantSearch(scope.players(who)?),
        GameRule::UntapRemovesCounters(kind) => Rule::UntapRemovesCounters(kind.clone()),
        GameRule::SearchTop { who, count } => Rule::SearchTop {
            players: scope.players(who)?,
            count: *count,
        },
        GameRule::ManaProduced { what, who, change } => Rule::ManaProduced {
            what: what.clone(),
            who: scope.players(who)?,
            change: *change,
        },
        GameRule::VoteAgain(who) => Rule::VoteAgain(scope.players(who)?),
        GameRule::R6400ChoosesBlocks { chooser, whose } => Rule::R6400ChoosesBlocks {
            chooser: one_player(scope, chooser)?,
            whose: scope.players(whose)?,
        },
        GameRule::R6400ChoosesVotes { chooser } => {
            Rule::R6400ChoosesVotes(one_player(scope, chooser)?)
        }
        GameRule::R5081ChoosesAttackers { chooser } => {
            Rule::R5081ChoosesAttackers(one_player(scope, chooser)?)
        }
        GameRule::R6097ColorlessDamage(from) => Rule::R6097ColorlessDamage(from.clone()),
        GameRule::ExtraVote(who) => Rule::ExtraVote(scope.players(who)?),
        GameRule::ReverseTurnOrder => Rule::ReverseTurnOrder,
        GameRule::AttackOnlyNearest(side) => {
            let word = match side {
                mtg_cards::modify::SideOf::Entered => scope.entered_choice(),
                mtg_cards::modify::SideOf::ChosenAs(name) => scope.chosen_value(name),
            };
            Rule::AttackOnlyNearest(match word {
                Some(crate::object::Chosen::Word(word)) if word == "left" => Some(true),
                Some(crate::object::Chosen::Word(word)) if word == "right" => Some(false),
                _ => None,
            })
        }
        GameRule::SkipExtraTurns(who) => Rule::SkipExtraTurns(scope.players(who)?),
        GameRule::PowerUpAgain(which) => Rule::PowerUpAgain(objects(
            &mtg_cards::refs::Ref::Each(which.clone()),
            Zone::Battlefield,
        )?),
        GameRule::FlipTwoCoins(who) => Rule::FlipTwoCoins(scope.players(who)?),
        GameRule::SameNameLimit { who, most } => Rule::SameNameLimit {
            players: scope.players(who)?,
            most: *most,
        },
        GameRule::FlipOrExiled(who) => Rule::FlipOrExiled(scope.players(who)?),
        GameRule::FlipOrStayTapped { who, what } => Rule::FlipOrStayTapped {
            players: scope.players(who)?,
            held: objects(&mtg_cards::refs::Ref::Each(what.clone()), Zone::Battlefield)?,
        },
        GameRule::FlipOrNoLifeGain(who) => Rule::FlipOrNoLifeGain(scope.players(who)?),
        GameRule::R6700FirstFlipsHeads(who) => Rule::R6700FirstFlipsHeads(scope.players(who)?),
        GameRule::R6700VillainousAgain(who) => Rule::R6700VillainousAgain(scope.players(who)?),
        GameRule::ExtraDie(who) => Rule::ExtraDie(scope.players(who)?),
        GameRule::R6402ChangeRoll { who, pay, by, once } => Rule::R6402ChangeRoll {
            players: scope.players(who)?,
            source: scope.source,
            pay: pay.clone(),
            by: *by,
            once: *once,
        },
        GameRule::R114StickerKicker { who, spells, cost } => Rule::R114StickerKicker {
            players: scope.players(who)?,
            source: scope.source,
            spells: spells.clone(),
            cost: cost.clone(),
        },
        GameRule::R6012fPayAnyAmount { who, spells } => Rule::R6012fPayAnyAmount {
            players: scope.players(who)?,
            source: scope.source,
            spells: spells.clone(),
        },
        GameRule::R113NoteExiledManaValue => Rule::R113NoteExiled {
            source: scope.source,
        },
        GameRule::R113ExchangeRoll { who, sides, slot } => Rule::R113ExchangeRoll {
            players: scope.players(who)?,
            source: scope.source,
            sides: *sides,
            slot: slot.clone(),
        },
        GameRule::ExtraPlanarDie(_) | GameRule::PlaneswalkLookTwo(_) => Rule::Planar,
        GameRule::R706Reroll { who, cost, once } => Rule::R706Reroll {
            players: scope.players(who)?,
            source: scope.source,
            cost: cost.rest().clone(),
            once: *once,
        },
        GameRule::R706IgnoreChosen(who) => Rule::R706IgnoreChosen(scope.players(who)?),
        GameRule::R509BlockPiles => Rule::R509BlockPiles,
        GameRule::P170aSectorBlocks => Rule::P170aSectorBlocks,
        GameRule::KeepUnspentMana { who, mana } => {
            Rule::KeepUnspentMana(scope.players(who)?, *mana)
        }
        GameRule::SpendManaAs {
            who,
            spend_as,
            spells,
            abilities,
            given,
        } => Rule::SpendManaAs {
            players: scope.players(who)?,
            spend_as: *spend_as,
            spells: spells.clone(),
            abilities: abilities.clone(),
            given: *given,
        },
        GameRule::DrawLimit { who, most } => Rule::DrawLimit(scope.players(who)?, *most),
        GameRule::PayLifeForMana { who, color } => {
            Rule::PayLifeForMana(scope.players(who)?, *color)
        }
        GameRule::PayLifeForOneSymbol { who, color, spells } => Rule::PayLifeForOneSymbol {
            players: scope.players(who)?,
            color: *color,
            spells: spells.clone(),
        },
        GameRule::OpponentsCantMakeSacrifice(who) => {
            Rule::OpponentsCantMakeSacrifice(scope.players(who)?)
        }
        GameRule::OpponentsCantMakeDiscardOrSacrifice(who) => {
            Rule::OpponentsCantMakeDiscardOrSacrifice(scope.players(who)?)
        }
        GameRule::UnspentManaBecomes { who, into } => {
            Rule::UnspentManaBecomes(scope.players(who)?, *into)
        }
        GameRule::RevealTop(who) => Rule::RevealTop(scope.players(who)?),
        GameRule::RevealHand(who) => Rule::RevealHand(scope.players(who)?),
        GameRule::R119PlaysRevealed { card, .. } => Rule::R119PlaysRevealed(
            scope
                .objects(card)?
                .into_iter()
                .filter(|named| {
                    scope.state.object(named.id).is_some_and(|o| {
                        o.counter() == named.counter && matches!(o.zone(), Zone::Hand(_))
                    })
                })
                .collect(),
        ),
        GameRule::ControlSearches(who) => Rule::ControlSearches(scope.players(who)?),
        GameRule::ExileFound(who) => Rule::ExileFound(scope.players(who)?),
        GameRule::MayCast(permission) => {
            let (what, only) = r116_bound_only(permission);
            Rule::MayCast {
                who: scope.players(&permission.who)?,
                what,
                from: permission.from,
                free: permission.free,
                flash: permission.flash,
                only: only
                    .as_ref()
                    .map(|named| clread13_permitted(scope, named))
                    .transpose()?,
                play: permission.play,
                once: permission.once,
                any_turn: permission.any_turn,
                additional: permission.additional.clone().map(Box::new),
                rather: permission.rather.clone().map(Box::new),
                spend_as: permission.spend_as,
                when: permission.when.clone().map(Box::new),
                any_cast: permission.any_cast,
                riders: permission.riders.clone(),
                limit: permission.limit,
            }
        }
        GameRule::NextSpell { what, benefit, .. } => next_spell(scope, what, benefit)?,
        GameRule::R112SpellsGain { what, keyword } => Rule::R112SpellsGain {
            what: what.clone(),
            keyword: keyword.clone(),
        },
        GameRule::SpellCost {
            applies_to,
            change,
            mana,
            per,
        } => Rule::SpellCost {
            applies_to: applies_to.clone(),
            change: *change,
            mana: mana.clone(),
            per: per.clone(),
        },
        GameRule::MayCastRather { only, cost } => may_cast_rather(scope, only, cost)?,
        GameRule::TriggerAgain { cause, source } => Rule::TriggerAgain {
            cause: cause.clone().map(Box::new),
            source: source.clone(),
        },
        GameRule::MaxHandSize { .. }
        | GameRule::HandSizeChange { .. }
        | GameRule::NoLegendRule(_)
        | GameRule::Ce6OthersGraveyardsAsOwn(_)
        | GameRule::NoLegendRuleFor(_)
        | GameRule::PayToIgnore(_)
        | GameRule::R114PayToDo { .. }
        | GameRule::PayToIgnoreBy { .. }
        | GameRule::AbilitiesAsThoughHaste(_)
        | GameRule::Clread13LoyaltyAnyTimeOf(_)
        | GameRule::UntapDuring { .. } => lower_option(scope, wanted)?,
        GameRule::LookAtTopAnyTime(who) => Rule::LookAtTop(scope.players(who)?),
        GameRule::LookAtTopOfAnyTime { who, whose } => Rule::LookAtTopOf {
            players: scope.players(who)?,
            owners: scope.players(whose)?,
        },
        GameRule::R605TapOthersLands { who, only } => Rule::R605TapOthersLands {
            players: scope.players(who)?,
            only: only.clone(),
        },
        GameRule::R112UntapChosenType(who) => Rule::R112UntapChosenType(scope.players(who)?),
        GameRule::Ce7DrawDuring(whose) => Rule::Ce7DrawDuring(scope.players(whose)?),
        GameRule::UntapLimit { who, what, count } => Rule::UntapLimit {
            who: scope.players(who)?,
            what: what.clone(),
            count: *count,
        },
        GameRule::LookAtExiled { who, what, only } => Rule::LookAtExiled {
            who: scope.players(who)?,
            what: what.clone(),
            only: only
                .as_ref()
                .map(|named| scope.objects(named))
                .transpose()?,
        },
        GameRule::LookAtFaceDown { who, what } => Rule::LookAtFaceDown {
            who: scope.players(who)?,
            what: what.clone(),
        },
        GameRule::NoMaxHandSize(who) => Rule::NoMaxHandSize(scope.players(who)?),
        GameRule::LoyaltyTwice(who) => Rule::LoyaltyTwice(scope.players(who)?),
        GameRule::P158LoyaltyTwiceThis => Rule::P158LoyaltyTwiceThis(scope.source),
        GameRule::R6600LoyaltyOnceMore(who) => Rule::R6600LoyaltyOnceMore(scope.players(who)?),
        GameRule::R6603LoyaltyAgain(times) => r6603_lower_loyalty_again(scope, *times)?,
        GameRule::EchoRather(cost) => Rule::EchoRather {
            players: scope.players(&Ref::You)?,
            cost: cost.clone(),
        },
        GameRule::RevealFirstDraw { may, your_turns } => Rule::RevealFirstDraw {
            may: *may,
            your_turns: *your_turns,
        },
        GameRule::BoastTwice(who) => Rule::BoastTwice(scope.players(who)?),
        GameRule::R111RevealDraws(who) => Rule::R111RevealDraws(scope.players(who)?),
        GameRule::LoyaltyAnyTime(who) => Rule::LoyaltyAnyTime(scope.players(who)?),
        GameRule::LoyaltyCostsMore { who, plus } => Rule::LoyaltyCostsMore(
            scope
                .players(who)?
                .into_iter()
                .map(|player| (player, *plus))
                .collect(),
        ),
        GameRule::SkipDrawStep(who) => Rule::SkipDrawStep(scope.players(who)?),
        GameRule::R6007ExhaustAgain(who) => Rule::R6007ExhaustAgain(scope.players(who)?),
        GameRule::R122CascadeLand(who) => Rule::R122CascadeLand(scope.players(who)?),
        GameRule::R6500CounterCap {
            what,
            counter,
            most,
        } => Rule::R6500CounterCap {
            named: objects(what, Zone::Battlefield)?,
            counter: counter.clone(),
            most: *most,
        },
        GameRule::R6500ZeroLoyaltyStays(who) => Rule::R6500ZeroLoyaltyStays(scope.players(who)?),
        GameRule::AdditionalLandPlays { who, count } => {
            let count = u32::try_from(scope.amount(count)?.max(0)).unwrap_or(u32::MAX);
            Rule::AdditionalLandPlays(
                scope
                    .players(who)?
                    .into_iter()
                    .map(|player| (player, count))
                    .collect(),
            )
        }
        // Eligibility is read from the definition when a seat is checked (`CardDefinition::can_be_commander`); no
        // rule is ever in force and an effect cannot start one.
        GameRule::Cant { who, action } => {
            let (who, action) = crate::cant_named::lower(scope, scope.refs(who)?, action)?;
            Rule::Cant {
                who,
                action: Box::new(action),
            }
        }
        GameRule::CanBeCommander => return Err(ResolveError::Unsupported("Rule.CanBeCommander")),
        // The deck check reads it from the card; nothing changes in a game.
        GameRule::AnyNumberInDeck => return Err(ResolveError::Unsupported("Rule.AnyNumberInDeck")),
        GameRule::UpToInDeck(_) => return Err(ResolveError::Unsupported("Rule.UpToInDeck")),
        GameRule::R116Rulebreaker(_) => {
            return Err(ResolveError::Unsupported("Rule.R116Rulebreaker"));
        }
        // A draft rule works only during a booster draft; nothing changes in a game.
        GameRule::Draft(_) => return Err(ResolveError::Unsupported("Rule.Draft")),
        GameRule::DamageAsWither => Rule::DamageAsWither,
        GameRule::ManaBurn => Rule::ManaBurn,
        GameRule::AttackAsThoughHasteAt(who) => Rule::AttackAsThoughHasteAt(scope.players(who)?),
        // A copy effect reads it from the spell's card (`copy_spell`); it is no rule of the game.
        GameRule::CantBeCopied => return Err(ResolveError::Unsupported("Rule.CantBeCopied")),
        // Read off the battlefield as costs are totalled (`r110_sacrifice_tax`), never lowered.
        GameRule::R110SacrificeTax { .. } => {
            return Err(ResolveError::Unsupported("Rule.R110SacrificeTax"));
        }
        // An effect of a spell or ability holds it for a while ("Until end of turn, you may spend white mana as though it
        // were mana of any color."); that of a permanent is read off the battlefield as a payment is made.
        GameRule::R111SpendColorAs {
            who,
            mana,
            as_color,
            others_colorless: false,
            r112_own_abilities: false,
        } => Rule::Clread24SpendColorAs {
            players: scope.players(who)?,
            mana: *mana,
            as_color: *as_color,
        },
        GameRule::R111SpendColorAs { .. } => {
            return Err(ResolveError::Unsupported("Rule.R111SpendColorAs"));
        }
        // The cleanup step reads it from the permanent (`r5516_damage`); it is no rule of the game.
        GameRule::KeepsDamage => return Err(ResolveError::Unsupported("Rule.KeepsDamage")),
        // The announcement reads it from the permanents as targets are chosen (`announce::r5509_flagbearer`).
        GameRule::Flagbearers => return Err(ResolveError::Unsupported("Rule.Flagbearers")),
        // A resolving spell reads it from the card in the graveyard (`Pred::Named`); it is no rule of the game.
        GameRule::CountsAsNamed(_) => return Err(ResolveError::Unsupported("Rule.CountsAsNamed")),
        // A search reads it from the cards of the library (`r7011_cast_while_searching`); it is no rule of the game.
        GameRule::R7011CastWhileSearching => {
            return Err(ResolveError::Unsupported("Rule.R7011CastWhileSearching"));
        }
        // Read where devotion is counted, within the layers (`Scope::devotion`).
        GameRule::DevotionIncreased { .. } => {
            return Err(ResolveError::Unsupported("Rule.DevotionIncreased"));
        }
        GameRule::CantSpendMana => return Err(ResolveError::Unsupported("Rule.CantSpendMana")),
        // The cost of the cast reads it from the card (`r5500_tax_life`); it is no rule of the game.
        GameRule::TaxAsLife(_) => return Err(ResolveError::Unsupported("Rule.TaxAsLife")),
        // A plot reads it from the permanents (`r6018_plot_less`); it is no rule of the game.
        GameRule::R6018PlotLess(_) => return Err(ResolveError::Unsupported("Rule.R6018PlotLess")),
        // A plot reads it from the permanents (`r111_plot_top`); it is no rule of the game.
        GameRule::R111PlotFromLibraryTop(_) => {
            return Err(ResolveError::Unsupported("Rule.R111PlotFromLibraryTop"));
        }
        // The ways of casting read it from the permanents (`r111_way_riders`); it is no rule of the game.
        GameRule::R111CastWayFrom { .. } => {
            return Err(ResolveError::Unsupported("Rule.R111CastWayFrom"));
        }
        GameRule::SpendOnlyFrom(_) => return Err(ResolveError::Unsupported("Rule.SpendOnlyFrom")),
        GameRule::R112SpendOnlyFromWay { .. } => {
            return Err(ResolveError::Unsupported("Rule.R112SpendOnlyFromWay"));
        }
        GameRule::GraveyardCardsUntargetable
        | GameRule::CantLoseGame { .. }
        | GameRule::CantCastSpells { .. }
        | GameRule::ToughnessAssignsDamage(_)
        | GameRule::LethalByPower(_)
        | GameRule::DamageAsInfect(_)
        | GameRule::VentureLimit { .. }
        | GameRule::CountersRemain => crate::w17b_statics::w17b_lower(scope, wanted)?,
    })
}

/// The rules about hands, the legend rule and the untap step, with their players and amounts resolved.
fn lower_option(scope: &Scope<'_>, wanted: &GameRule) -> Result<Rule, ResolveError> {
    Ok(match wanted {
        GameRule::MaxHandSize { who, size } => {
            let size = u32::try_from(scope.amount(size)?.max(0)).unwrap_or(u32::MAX);
            Rule::MaxHandSize(
                scope
                    .players(who)?
                    .into_iter()
                    .map(|player| (player, size))
                    .collect(),
            )
        }
        GameRule::HandSizeChange { who, by } => {
            let by = scope.amount(by)?;
            Rule::HandSizeChange(
                scope
                    .players(who)?
                    .into_iter()
                    .map(|player| (player, by))
                    .collect(),
            )
        }
        GameRule::NoLegendRule(who) => Rule::NoLegendRule(scope.players(who)?),
        GameRule::Ce6OthersGraveyardsAsOwn(who) => {
            Rule::Ce6OthersGraveyardsAsOwn(scope.players(who)?)
        }
        GameRule::NoLegendRuleFor(what) => Rule::NoLegendRuleFor(what.clone()),
        GameRule::PayToIgnore(cost) => Rule::PayToIgnore(cost.rest().clone()),
        GameRule::R114PayToDo { cost, effects } => Rule::R114PayToDo {
            cost: cost.rest().clone(),
            effects: effects.clone(),
            fixed: scope.refs(&Ref::Target(0)).unwrap_or_default(),
        },
        GameRule::PayToIgnoreBy { payer, cost } => Rule::PayToIgnoreBy {
            payers: scope.players(payer)?,
            cost: cost.clone(),
        },
        GameRule::AbilitiesAsThoughHaste(what) => Rule::AbilitiesAsThoughHaste(what.clone()),
        GameRule::Clread13LoyaltyAnyTimeOf(what) => Rule::Clread13LoyaltyAnyTimeOf(what.clone()),
        GameRule::UntapDuring { what, whose } => Rule::UntapDuring {
            what: what.clone(),
            whose: scope.players(whose)?,
        },
        _ => return Err(ResolveError::Unsupported("Rule")),
    })
}

/// The cost paid `times` over: its symbols repeated, the generic ones added up.
pub(crate) fn repeated(cost: &ManaCost, times: usize) -> ManaCost {
    ManaCost::from_symbols(
        cost.symbols()
            .iter()
            .copied()
            .cycle()
            .take(cost.symbols().len().saturating_mul(times)),
    )
}

/// Whether a rule names no player and no object, so putting it in force changes nothing.
#[allow(clippy::too_many_lines)] // one arm for every rule
pub(crate) fn names_nothing(rule: &Rule) -> bool {
    match rule {
        Rule::AttackTax(tax) => {
            tax.players.is_empty()
                || (tax.mana.symbols().is_empty() && tax.life == 0 && tax.costs.is_empty())
        }
        Rule::BlockTax(tax) => {
            tax.mana.symbols().is_empty() && tax.life == 0 && tax.costs.is_empty()
        }
        Rule::MustAttack(named)
        | Rule::R6600AdaptsFresh(named)
        | Rule::MustBlock(named)
        | Rule::CantBeCountered(named)
        | Rule::DamageStaysOn(named)
        | Rule::DamageStaysFrom(named)
        | Rule::CantBeRegenerated(named)
        | Rule::R119PlaysRevealed(named)
        | Rule::R6500CounterCap { named, .. }
        | Rule::PowerUpAgain(named) => named.is_empty(),
        Rule::EntersWith {
            counters, keyword, ..
        } => *counters == 0 && keyword.is_none(),
        Rule::MustAttackPlayers(pairs) => pairs.is_empty(),
        Rule::MustAttackAt {
            creatures, players, ..
        } => creatures.is_empty() && players.is_empty(),
        Rule::MustBlockAttacker { blockers, .. } => blockers.is_empty(),
        Rule::Combat { creatures, .. } => creatures.is_empty(),
        Rule::IgnoreHexproof {
            by, what, players, ..
        } => by.is_empty() || (what.is_empty() && players.is_empty()),
        Rule::LifeFloor { players, .. }
        | Rule::MustAttackWithOne { players, .. }
        | Rule::CantGainLife(players)
        | Rule::CantLoseLife(players)
        | Rule::NoLifeLossFromDamage(players)
        | Rule::RadiationGainsLife(players)
        | Rule::LifeTotalCantChange(players)
        | Rule::CostColorsDrawn(players)
        | Rule::NoCommanderTax(players)
        | Rule::CantDraw(players)
        | Rule::DrawFromBottom(players)
        | Rule::CantSearch(players)
        | Rule::OwnSpellsCantSearch(players)
        | Rule::SearchTop { players, .. }
        | Rule::VoteAgain(players)
        | Rule::R6400ChoosesBlocks { whose: players, .. }
        | Rule::ExtraVote(players)
        | Rule::SkipExtraTurns(players)
        | Rule::FlipTwoCoins(players)
        | Rule::SameNameLimit { players, .. }
        | Rule::FlipOrExiled(players)
        | Rule::FlipOrNoLifeGain(players)
        | Rule::FlipOrStayTapped { players, .. }
        | Rule::R6700FirstFlipsHeads(players)
        | Rule::R6700VillainousAgain(players)
        | Rule::ExtraDie(players)
        | Rule::R6402ChangeRoll { players, .. }
        | Rule::R113ExchangeRoll { players, .. }
        | Rule::R706Reroll { players, .. }
        | Rule::R706IgnoreChosen(players)
        | Rule::R114StickerKicker { players, .. }
        | Rule::R6012fPayAnyAmount { players, .. }
        | Rule::KeepUnspentMana(players, _)
        | Rule::UnspentManaBecomes(players, _)
        | Rule::DrawLimit(players, _)
        | Rule::PayLifeForMana(players, _)
        | Rule::PayLifeForOneSymbol { players, .. }
        | Rule::OpponentsCantMakeSacrifice(players)
        | Rule::OpponentsCantMakeDiscardOrSacrifice(players)
        | Rule::SpendManaAs { players, .. }
        | Rule::Clread24SpendColorAs { players, .. }
        | Rule::RevealTop(players)
        | Rule::RevealHand(players)
        | Rule::ControlSearches(players)
        | Rule::ExileFound(players)
        | Rule::LookAtTop(players)
        | Rule::LookAtTopOf { players, .. }
        | Rule::R605TapOthersLands { players, .. }
        | Rule::SkipDrawStep(players)
        | Rule::R6007ExhaustAgain(players)
        | Rule::R122CascadeLand(players)
        | Rule::R6500ZeroLoyaltyStays(players)
        | Rule::NoLegendRule(players)
        | Rule::Ce6OthersGraveyardsAsOwn(players)
        | Rule::NoMaxHandSize(players)
        | Rule::LoyaltyTwice(players)
        | Rule::R6600LoyaltyOnceMore(players)
        | Rule::EchoRather { players, .. }
        | Rule::BoastTwice(players)
        | Rule::R111RevealDraws(players)
        | Rule::LoyaltyAnyTime(players)
        | Rule::AttackAsThoughHasteAt(players) => players.is_empty(),
        Rule::MayCastRather { casts, .. } => casts.is_empty(),
        Rule::MaxHandSize(sizes) => sizes.is_empty(),
        Rule::R6603LoyaltyAgain { times, .. } => *times == 0,
        Rule::LoyaltyCostsMore(more) => more.iter().all(|(_, plus)| *plus == 0),
        Rule::HandSizeChange(changes) => changes.is_empty(),
        Rule::UntapDuring { whose, .. } => whose.is_empty(),
        Rule::PayToIgnoreBy { payers, .. } => payers.is_empty(),
        Rule::AttackLimitAt { at, .. } => at.is_empty(),
        Rule::AdditionalLandPlays(plays) => plays.iter().all(|(_, count)| *count == 0),
        Rule::LookAtExiled { who, only, .. } | Rule::MayCast { who, only, .. } => {
            who.is_empty() || only.as_ref().is_some_and(Vec::is_empty)
        }
        Rule::BlockLimitEach { who, .. }
        | Rule::LookAtFaceDown { who, .. }
        | Rule::UntapLimit { who, .. }
        | Rule::R112UntapChosenType(who)
        | Rule::Ce7DrawDuring(who)
        | Rule::PlayersHave { who, .. }
        | Rule::ManaProduced { who, .. } => who.is_empty(),
        Rule::Cant { who, .. } => who.is_empty(),
        Rule::Arriving { .. }
        | Rule::TriggerAgain { .. }
        | Rule::R112SpellsGain { .. }
        | Rule::NextSpell { .. }
        | Rule::SpellCost { .. }
        | Rule::DamageCantBePrevented { .. }
        | Rule::Regenerate(_)
        | Rule::Replaces { .. }
        | Rule::AttackLimit(_)
        | Rule::BlockLimit(_)
        | Rule::NoLegendRuleFor(_)
        | Rule::PayToIgnore(_)
        | Rule::PayToCallOff { .. }
        | Rule::R114PayToDo { .. }
        | Rule::AbilitiesAsThoughHaste(_)
        | Rule::Clread13LoyaltyAnyTimeOf(_)
        | Rule::ReverseTurnOrder
        | Rule::DamageAsWither
        | Rule::ManaBurn
        | Rule::RevealFirstDraw { .. }
        | Rule::UntapRemovesCounters(_)
        | Rule::R6400ChoosesVotes(_)
        | Rule::R5081ChoosesAttackers(_)
        | Rule::R6097ColorlessDamage(_)
        | Rule::R113NoteExiled { .. }
        | Rule::R509BlockPiles
        | Rule::P170aSectorBlocks
        | Rule::P158LoyaltyTwiceThis(_) => false,
        Rule::Planar => true,
        Rule::AttackOnlyNearest(left) => left.is_none(),
        Rule::PreventDamage(shield) => {
            shield.to.as_ref().is_some_and(Vec::is_empty)
                || shield.from.as_ref().is_some_and(Vec::is_empty)
        }
        Rule::DiesInstead { objects, .. } | Rule::R6503ResolvesInstead { objects, .. } => {
            objects.is_empty()
        }
        Rule::GraveyardCardsUntargetable
        | Rule::CantLoseGame { .. }
        | Rule::CantCastSpells { .. }
        | Rule::ToughnessAssignsDamage(_)
        | Rule::LethalByPower(_)
        | Rule::DamageAsInfect(_)
        | Rule::VentureLimit { .. } => crate::w17b_statics::w17b_names_nothing(rule),
    }
}

thread_local! {
    /// Whether the rules of a state are being gathered on this thread.
    static GATHERING: Cell<bool> = const { Cell::new(false) };
}

/// Whether the rules of a state are being gathered on this thread.
pub(crate) fn gathering() -> bool {
    GATHERING.with(Cell::get)
}

/// Ends the gathering of this thread, whether it returned or unwound.
struct Gathering;

impl Gathering {
    fn enter() -> Gathering {
        GATHERING.with(|gathering| gathering.set(true));
        Gathering
    }
}

impl Drop for Gathering {
    fn drop(&mut self) {
        GATHERING.with(|gathering| gathering.set(false));
    }
}

/// Gathers the rules in force in `state`.
fn gather(state: &GameState) -> RulesInForce {
    let mut found = RulesInForce::default();
    each_rule(state, |rule, controller, source, effect| {
        let before = found.casts.len();
        let hands = found.hand_sizes.len();
        found.put(rule, controller, source);
        for cast in &mut found.casts[before..] {
            cast.effect = effect;
        }
        for hand in &mut found.hand_sizes[hands..] {
            hand.made = made(state, source, effect);
        }
        if let (None, Some(source), Rule::SpellCost { .. }) = (effect, source, rule) {
            found
                .static_spell_costs
                .push((rule.clone(), controller, source));
        }
    });
    found.hand_sizes.sort_by_key(|rule| rule.made);
    found
}

/// When a rule was made: a static one with the permanent it is on (CR 613.7), one a spell or ability made after those, in
/// the order they were made.
fn made(state: &GameState, source: Option<ObjectRef>, effect: Option<EffectId>) -> (bool, u64) {
    let entered = || {
        source
            .and_then(|source| state.object(source.id))
            .and_then(GameObject::permanent)
            .map_or(0, PermanentState::timestamp)
    };
    effect.map_or_else(|| (false, entered()), |id| (true, id.0))
}

/// Every rule in force in `state` with its controller and the object it comes from, when one does.
pub(crate) fn rules_by_source(state: &GameState) -> Vec<(Rule, PlayerId, Option<ObjectRef>)> {
    let mut found = Vec::new();
    let _gathering = Gathering::enter();
    each_rule(state, |rule, controller, source, _| {
        found.push((rule.clone(), controller, source));
    });
    found
}

/// Calls `found` with each rule in force in `state`, its controller, its source and the effect that made it: none for a
/// static rule, which an ability of the source holds.
fn each_rule(
    state: &GameState,
    mut found: impl FnMut(&Rule, PlayerId, Option<ObjectRef>, Option<EffectId>),
) {
    for effect in state
        .rule_effects()
        .iter()
        .filter(|effect| effect.is_active(state) && !crate::r377_skips::r377_waits(state, effect))
    {
        if let Rule::Arriving {
            rule,
            group,
            attacked,
            or_attacked,
        } = &effect.rule
        {
            let players: Vec<PlayerId> = attacked.iter().chain(or_attacked).copied().collect();
            let now = crate::later_arrivals::rule_now(state, rule, group, &players);
            found(&now, effect.controller, effect.source, Some(effect.id));
        } else {
            found(
                &effect.rule,
                effect.controller,
                effect.source,
                Some(effect.id),
            );
        }
    }
    if !state.rules_possible {
        return;
    }
    // A rule that a permanent has works from the battlefield, one a spell has for itself from the stack, and a card's
    // permission to cast itself from its owner's graveyard, from exile or from a hand ("you may cast this spell as though
    // it had flash if ...", CR 601.2a, 113.6) from there.
    // A rule that works from the command zone ("as long as ~ is in the command zone or on the battlefield") works
    // from its owner's command zone.
    let graveyards = state.players().iter().flat_map(|player| {
        [
            (Zone::Graveyard(player.id()), ZoneKind::Graveyard),
            (Zone::Hand(player.id()), ZoneKind::Hand),
            (Zone::Command(player.id()), ZoneKind::Command),
            (Zone::Library(player.id()), ZoneKind::Library),
        ]
    });
    for (zone, from) in [
        (Zone::Battlefield, ZoneKind::Battlefield),
        (Zone::Stack, ZoneKind::Stack),
        (Zone::Exile, ZoneKind::Exile),
    ]
    .into_iter()
    .chain(graveyards)
    {
        let lying = state.zone(zone);
        // Of a library only the top card is ever cast.
        let lying = if from == ZoneKind::Library {
            lying
                .split_last()
                .map_or(lying, |(top, _)| std::slice::from_ref(top))
        } else {
            lying
        };
        for &id in lying {
            let Some(object) = state.object(id).filter(|o| o.kind() != ObjectKind::Ability) else {
                continue;
            };
            if !may_hold(state, object, definition_has_rule, is_rule) {
                continue;
            }
            let controller = controller_of_object(state, object);
            if !state.is_alive(controller) {
                continue;
            }
            let scope = Scope::announcing(state, controller, object.reference());
            for (_, ability) in abilities_of(state, id) {
                let Ability::Rule {
                    rule,
                    condition,
                    from: works_from,
                } = &*ability
                else {
                    continue;
                };
                if !matches!(
                    from,
                    ZoneKind::Hand | ZoneKind::Battlefield | ZoneKind::Stack
                ) && crate::ce8_own_flash::permits(&ability)
                {
                    crate::ce8_own_flash::gather(
                        state,
                        object,
                        (rule, condition.as_ref()),
                        &mut found,
                    );
                    continue;
                }
                if *works_from != from
                    || condition
                        .as_ref()
                        .is_some_and(|condition| !scope.holds(condition).unwrap_or(false))
                {
                    continue;
                }
                if let Ok(lowered) = lower_rule(&scope, rule) {
                    found(&lowered, controller, Some(object.reference()), None);
                }
            }
        }
    }
}

/// The rules of a game in which none can be in force, and of one whose rules are being gathered (the gathering reads
/// objects, never the rules).
static NONE: RulesInForce = RulesInForce {
    quirks: crate::combat_quirks::QuirkRules::NONE,
    must_attack: BTreeSet::new(),
    attack_with_one: Vec::new(),
    attack_players: Vec::new(),
    attack_at: Vec::new(),
    must_block: BTreeSet::new(),
    uncounterable: BTreeSet::new(),
    unregenerable: BTreeSet::new(),
    damage_stays: BTreeSet::new(),
    damage_stays_from: BTreeSet::new(),
    no_life_gain: BTreeSet::new(),
    no_damage_loss: BTreeSet::new(),
    life_floors: BTreeMap::new(),
    radiation_gains: BTreeSet::new(),
    no_life_change: BTreeSet::new(),
    no_life_loss: BTreeSet::new(),
    cost_colors: 0,
    no_commander_tax: 0,
    player_keywords: Vec::new(),
    no_draw: BTreeSet::new(),
    draw_bottom: BTreeSet::new(),
    no_search: BTreeSet::new(),
    no_own_search: BTreeSet::new(),
    search_top: BTreeMap::new(),
    untap_removes: BTreeSet::new(),
    mana: Vec::new(),
    vote_again: BTreeSet::new(),
    r6400_block_choosers: BTreeMap::new(),
    r6400_vote_chooser: None,
    r5081_attack_chooser: None,
    r6097_colorless: Vec::new(),
    extra_vote: Vec::new(),
    r376_reversals: 0,
    r376_nearest: Vec::new(),
    skip_extra_turns: BTreeSet::new(),
    power_up_again: Vec::new(),
    flip_two: Vec::new(),
    same_name_limit: BTreeMap::new(),
    flip_exiled: BTreeMap::new(),
    flip_stay_tapped: BTreeMap::new(),
    flip_no_gain: BTreeMap::new(),
    r6700_first_heads: BTreeSet::new(),
    r6700_villainous_again: Vec::new(),
    extra_die: Vec::new(),
    r6402_change_roll: Vec::new(),
    r113_exchange_roll: Vec::new(),
    r706_reroll: Vec::new(),
    r509_block_piles: false,
    p170a_sector_blocks: false,
    r113_note_exiled: Vec::new(),
    r114_sticker_kickers: Vec::new(),
    r6012f_any_amount: Vec::new(),
    keep_mana: Vec::new(),
    mana_becomes: Vec::new(),
    draw_limit: Vec::new(),
    life_for_mana: Vec::new(),
    life_for_one: Vec::new(),
    spared_sacrifice: BTreeSet::new(),
    spared_discard: BTreeSet::new(),
    spend_mana_as: Vec::new(),
    reveal_top: BTreeSet::new(),
    reveal_hand: BTreeSet::new(),
    r119_revealed: Vec::new(),
    control_searches: Vec::new(),
    exile_found: Vec::new(),
    loyalty_twice: BTreeSet::new(),
    p158_loyalty_twice: Vec::new(),
    loyalty_once_more: BTreeMap::new(),
    r6603_loyalty_again: Vec::new(),
    echo_rather: Vec::new(),
    reveal_first_draw: Vec::new(),
    boast_twice: BTreeSet::new(),
    r111_reveal_draws: BTreeSet::new(),
    loyalty_any_time: BTreeSet::new(),
    clread13_loyalty_any_time_of: Vec::new(),
    loyalty_more: BTreeMap::new(),
    skip_draw: BTreeSet::new(),
    exhaust_again: BTreeSet::new(),
    r122_cascade_lands: BTreeMap::new(),
    r6500_caps: Vec::new(),
    r6500_zero_loyalty: BTreeSet::new(),
    look_top: BTreeSet::new(),
    cle3_look_top_of: BTreeSet::new(),
    r605_tap_others: Vec::new(),
    extra_lands: BTreeMap::new(),
    again: Vec::new(),
    hand_sizes: Vec::new(),
    no_legend: BTreeSet::new(),
    ce6_graveyards_as_own: BTreeSet::new(),
    no_legend_for: Vec::new(),
    pay_to_ignore: Vec::new(),
    haste_for_abilities: Vec::new(),
    untap_during: Vec::new(),
    untap_limits: Vec::new(),
    r112_untap_chosen: Vec::new(),
    ce7_draw_during: Vec::new(),
    unpreventable: Vec::new(),
    casts: Vec::new(),
    taxes: Vec::new(),
    block_taxes: Vec::new(),
    looks: Vec::new(),
    face_down_looks: Vec::new(),
    attack_limit: None,
    attack_limit_at: BTreeMap::new(),
    block_limit: None,
    block_limit_each: BTreeMap::new(),
    cants: Vec::new(),
    static_spell_costs: Vec::new(),
    w17b: crate::w17b_statics::W17B_NONE,
    damage_as_wither: false,
    mana_burn: false,
    haste_at: BTreeSet::new(),
    clread24_spend_color_as: Vec::new(),
};

/// The rules of a state, built when first asked for and dropped when the state changes.
#[derive(Default)]
pub(crate) struct RulesCache {
    /// The rules in force.
    settled: Arc<OnceLock<RulesInForce>>,
    /// What a pass over the layers reads of them, which sees each permanent as printed: never the rules in force.
    during_pass: Arc<OnceLock<RulesInForce>>,
}

impl RulesCache {
    /// Forgets the result: the state it was built for has changed. A twin of the state before the change keeps it.
    pub(crate) fn reset(&mut self) {
        for slot in [&mut self.settled, &mut self.during_pass] {
            match Arc::get_mut(slot) {
                Some(rules) => drop(rules.take()),
                None => *slot = Arc::default(),
            }
        }
    }

    /// The cache of a copy that is the same state until one of the two changes.
    pub(crate) fn twin(&self) -> RulesCache {
        RulesCache {
            settled: Arc::clone(&self.settled),
            during_pass: Arc::clone(&self.during_pass),
        }
    }
}

// A clone may be changed by hand, so it gathers its own rules when it first needs them; `GameState::twin` shares them.
impl Clone for RulesCache {
    fn clone(&self) -> Self {
        RulesCache::default()
    }
}

impl std::fmt::Debug for RulesCache {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("RulesCache")
    }
}

impl GameState {
    /// The rules in force now: none while no rule can be (a game of cards that change none costs nothing).
    pub(crate) fn rules(&self) -> &RulesInForce {
        if (self.rule_effects.is_empty() && !self.rules_possible) || GATHERING.with(Cell::get) {
            return &NONE;
        }
        let slot = if crate::layers::computing() {
            &self.rules_cache.during_pass
        } else {
            &self.rules_cache.settled
        };
        slot.get_or_init(|| {
            let _gathering = Gathering::enter();
            gather(self)
        })
    }

    /// The top card of `player`'s library while a rule has it revealed to every seat: the house rule for every
    /// library once the opening shuffle has made its order unknown, or a card rule for the libraries it names.
    pub fn revealed_top(&self, player: PlayerId) -> Option<ObjectId> {
        let by_house = self.ruleset().revealed_library_top() && self.stage() != Stage::PreGame;
        if !by_house && !self.rules().reveal_top.contains(&player) {
            return None;
        }
        self.zone(Zone::Library(player)).last().copied()
    }

    /// Who controls `player` while they search their library, by the latest rule in force that says so: the one place the
    /// answerer of a search reads this rule.
    pub fn search_controller(&self, player: PlayerId) -> Option<PlayerId> {
        self.rules()
            .control_searches
            .iter()
            .rev()
            .find(|(searched, by)| *searched == player && *by != player && self.is_alive(*by))
            .map(|(_, by)| *by)
    }

    /// The rules under which `player` exiles what they find in their library, as the player who may play those cards and
    /// the source of the rule; an opponent's rule whose controller has left does nothing.
    pub fn exile_found_by(&self, player: PlayerId) -> Vec<(PlayerId, Option<ObjectRef>)> {
        self.rules()
            .exile_found
            .iter()
            .filter(|(searched, by, _)| *searched == player && *by != player && self.is_alive(*by))
            .map(|(_, by, source)| (*by, *source))
            .collect()
    }

    /// Whether any rule reveals first draws.
    pub(crate) fn r4708_any_first_draw_reveals(&self) -> bool {
        !self.rules().reveal_first_draw.is_empty()
    }

    /// The sources whose rules reveal the first card `player` draws this turn, each with whether its reveal is optional,
    /// in the order the rules were gathered.
    pub(crate) fn r4708_first_draw_reveals(&self, player: PlayerId) -> Vec<(ObjectId, bool)> {
        let active = self.active_player().is_some() && self.is_active(player);
        self.rules()
            .reveal_first_draw
            .iter()
            .filter(|(by, _, _, your_turns)| *by == player && (active || !*your_turns))
            .filter_map(|(_, source, may, _)| source.map(|source| (source.id, *may)))
            .collect()
    }

    /// Whether a rule keeps the card revealed in its owner's hand (`Rule::R119PlaysRevealed`).
    pub fn r119_card_revealed(&self, card: ObjectRef) -> bool {
        self.rules().r119_revealed.contains(&card)
    }

    /// Whether a rule has `player` play with their hand revealed to every seat.
    pub fn hand_revealed(&self, player: PlayerId) -> bool {
        self.rules().reveal_hand.contains(&player)
    }
}

/// Folds `RuleCreated`: the change joins those in state; a duration that follows the source needs one, and an id is
/// used once.
pub(crate) fn fold_created(state: &mut GameState, effect: &RuleEffect) -> Result<(), EngineError> {
    if effect.duration == Duration::WhileSourceOnBattlefield && effect.source.is_none() {
        return Err(invalid(
            "a rule that lasts while its source stays has a source",
        ));
    }
    if state.rule_effects.iter().any(|e| e.id == effect.id) {
        return Err(invalid(format!("duplicate rule {:?}", effect.id)));
    }
    state.next_effect = state.next_effect.max(effect.id.0 + 1);
    if matches!(
        effect.rule,
        Rule::PreventDamage(_)
            | Rule::Regenerate(_)
            | Rule::DiesInstead { .. }
            | Rule::R6503ResolvesInstead { .. }
            | Rule::Replaces { .. }
            | Rule::EntersWith {
                keyword: Some(_),
                ..
            }
    ) || matches!(&effect.rule, Rule::MayCast { riders, .. } if !riders.is_empty())
    {
        state.possible.replacements = true;
    }
    if matches!(
        &effect.rule,
        Rule::PlayersHave {
            keyword: Keyword::Protection(_),
            ..
        }
    ) {
        state.possible.protection = true;
    }
    if changes_costs(effect) {
        state.possible.costs = true;
    }
    // A keyword the spells gain as they are cast may trigger on that cast (cascade): its triggers are watched on the
    // stack from now on.
    if matches!(
        effect.rule,
        Rule::R112SpellsGain { .. }
            | Rule::NextSpell {
                benefit: mtg_cards::modify::SpellBenefit::Keyword(_),
                ..
            }
    ) {
        state.possible.elsewhere = true;
        state.triggers_possible = true;
        state.statics_possible = true;
    }
    state.rule_effects.push(effect.clone());
    Ok(())
}

/// Whether a rule in force changes the costs of spells (`GameState::possible`): a cost change of the next spell or of
/// every matching spell for a time, undaunted given to the next spell among them.
pub(crate) const fn changes_costs(effect: &RuleEffect) -> bool {
    matches!(
        effect.rule,
        Rule::NextSpell {
            benefit: mtg_cards::modify::SpellBenefit::Cost { .. }
                | mtg_cards::modify::SpellBenefit::Keyword(mtg_cards::keyword::Keyword::Undaunted),
            ..
        } | Rule::SpellCost { .. }
    )
}

/// Folds `ShieldUsed`: the shield prevents no more than `left`.
pub(crate) fn fold_used(state: &mut GameState, id: EffectId, left: u32) -> Result<(), EngineError> {
    let shield = state
        .rule_effects
        .iter_mut()
        .find_map(|effect| match &mut effect.rule {
            Rule::PreventDamage(shield) if effect.id == id => Some(shield),
            _ => None,
        });
    match shield {
        Some(shield) => {
            shield.left = Some(left);
            Ok(())
        }
        None => Err(invalid(format!("unknown prevention shield {id:?}"))),
    }
}

/// Ends the `NextSpell` rules the cast of `spell` by `player` spends (the card is judged where it is cast from, as the
/// announcement judged it), and says whether one of them keeps the spell from being countered and what replaces its
/// move into a graveyard as it resolves (`SpellBenefit::R6503Resolves`).
pub(crate) fn spend_next_spells(
    state: &mut GameState,
    player: PlayerId,
    spell: ObjectId,
    choices: &crate::choose::Choices,
) -> (bool, Vec<mtg_cards::trigger::ReplaceBy>) {
    let Some(target) = state.object(spell).map(GameObject::reference) else {
        return (false, Vec::new());
    };
    let spent: Vec<EffectId> = state
        .rule_effects
        .iter()
        .filter_map(|effect| {
            let Rule::NextSpell { what, .. } = &effect.rule else {
                return None;
            };
            let scope = Scope {
                casting: Some((spell, player)),
                cast_targets: Some(crate::resolve::CastTargets {
                    choices,
                    judging: None,
                }),
                ..Scope::announcing(state, effect.controller, effect.source.unwrap_or(target))
            };
            (effect.controller == player
                && (what.is_empty() || scope.selects(what, target).unwrap_or(false)))
            .then_some(effect.id)
        })
        .collect();
    let uncounterable = state.rule_effects.iter().any(|effect| {
        spent.contains(&effect.id)
            && matches!(
                effect.rule,
                Rule::NextSpell {
                    benefit: mtg_cards::modify::SpellBenefit::Uncounterable,
                    ..
                }
            )
    });
    let resolves = state
        .rule_effects
        .iter()
        .filter(|effect| spent.contains(&effect.id))
        .filter_map(|effect| match &effect.rule {
            Rule::NextSpell {
                benefit: mtg_cards::modify::SpellBenefit::R6503Resolves(by),
                ..
            } => Some(by.clone()),
            _ => None,
        })
        .collect();
    state
        .rule_effects
        .retain(|effect| !spent.contains(&effect.id));
    (uncounterable, resolves)
}

/// Keeps the copiable values of a permanent leaving the battlefield in each shield that names it as what entering
/// permanents copy (`ReplaceBy::NextBatch` of `AsCopy`), as it last existed there (CR 707.2).
pub(crate) fn r109_keep_copiable(state: &mut GameState, id: ObjectId) {
    let Some(left) = state
        .object(id)
        .filter(|object| object.zone() == crate::zones::Zone::Battlefield)
        .map(GameObject::reference)
    else {
        return;
    };
    let names = |rule: &Rule| match rule {
        Rule::Replaces {
            by: ReplaceBy::NextBatch(inner),
            bound,
            ..
        } if matches!(**inner, ReplaceBy::AsCopy { .. }) => bound
            .iter()
            .any(|(_, targets)| targets.contains(&Target::Object(left))),
        _ => false,
    };
    if !state.rule_effects.iter().any(|effect| names(&effect.rule)) {
        return;
    }
    let Some(values) = crate::copies::copiable_values(state, left, None) else {
        return;
    };
    let values = std::sync::Arc::new(values);
    for effect in &mut state.rule_effects {
        if names(&effect.rule)
            && let Rule::Replaces { lki, .. } = &mut effect.rule
        {
            lki.push((left, values.clone()));
        }
    }
}

/// The spell `spell` on the stack is put elsewhere as it resolves, as a `NextSpell` rule its cast spent said: a shield of
/// its own that names the spell (`Rule::R6503ResolvesInstead`), and so no other object once it leaves the stack.
pub(crate) fn r6503_resolves_from_now(
    state: &mut GameState,
    player: PlayerId,
    spell: ObjectId,
    by: mtg_cards::trigger::ReplaceBy,
) {
    let Some(named) = state.object(spell).map(GameObject::reference) else {
        return;
    };
    let effect = RuleEffect {
        id: EffectId(state.next_effect),
        rule: Rule::R6503ResolvesInstead {
            objects: vec![named],
            by,
        },
        duration: Duration::Forever,
        source: Some(named),
        controller: player,
        turn: state.turn().number(),
    };
    state.next_effect += 1;
    state.rule_effects.push(effect);
    state.possible.replacements = true;
}

/// The spell `spell` on the stack can't be countered from now on, as a `NextSpell` rule its cast spent said: a rule of its
/// own that names the spell, and so no other object once it leaves the stack.
pub(crate) fn uncounterable_from_now(state: &mut GameState, player: PlayerId, spell: ObjectId) {
    let Some(named) = state.object(spell).map(GameObject::reference) else {
        return;
    };
    let effect = RuleEffect {
        id: EffectId(state.next_effect),
        rule: Rule::CantBeCountered(vec![named]),
        duration: Duration::Forever,
        source: Some(named),
        controller: player,
        turn: state.turn().number(),
    };
    state.next_effect += 1;
    state.rule_effects.push(effect);
}

/// Folds `RuleExpired`: the change leaves the state.
pub(crate) fn fold_expired(state: &mut GameState, id: EffectId) -> Result<(), EngineError> {
    let before = state.rule_effects.len();
    state.rule_effects.retain(|e| e.id != id);
    if state.rule_effects.len() == before {
        return Err(invalid(format!("unknown rule {id:?}")));
    }
    state
        .p158_limit_uses
        .retain(|(effect, ..), _| *effect != Some(id));
    Ok(())
}

/// Ends the shields over a counter ("if that spell is countered this way, exile it instead"): they are about the counter
/// the resolution that made them did, so none outlives that resolution, also when the spell was not countered.
pub(crate) fn cle2_end_counter_shields(state: &mut GameState) {
    state.rule_effects.retain(|effect| {
        !matches!(
            effect.rule,
            Rule::DiesInstead {
                countered: true,
                ..
            }
        )
    });
}

/// The most creatures that may attack together this combat, the least of the limits in force (CR 508.1c); none while
/// no rule limits the declaration.
pub fn attack_limit(state: &GameState) -> Option<usize> {
    state
        .rules()
        .attack_limit
        .map(|most| usize::try_from(most).unwrap_or(usize::MAX))
}

/// The most creatures that may attack each limited player or planeswalker together this combat, the least of the
/// limits on it in force (CR 508.1c); empty while no rule limits the attacks at one.
pub fn w10a_attack_limits_at(state: &GameState) -> Vec<(AttackTarget, usize)> {
    state
        .rules()
        .attack_limit_at
        .iter()
        .map(|(target, most)| (*target, usize::try_from(*most).unwrap_or(usize::MAX)))
        .collect()
}

/// The most creatures `player` may block with this combat, the least of the limits on every declaration and on theirs
/// in force (CR 509.1b); none while no rule limits the declaration.
pub fn block_limit(state: &GameState, player: PlayerId) -> Option<usize> {
    let rules = state.rules();
    let theirs = rules.block_limit_each.get(&player).copied();
    let most = match (rules.block_limit, theirs) {
        (Some(all), Some(each)) => Some(all.min(each)),
        (all, each) => all.or(each),
    };
    most.map(|most| usize::try_from(most).unwrap_or(usize::MAX))
}

/// Whether the creature `id` attacks each combat if able: the one place the attack declaration reads this requirement.
pub fn must_attack(state: &GameState, id: ObjectId) -> bool {
    state.rules().must_attack.contains(&id)
}

/// The players the creature `id` attacks this combat if able, in the order the rules named them: the one place the attack
/// declaration reads this requirement.
pub fn must_attack_players(state: &GameState, id: ObjectId) -> Vec<PlayerId> {
    state
        .rules()
        .attack_players
        .iter()
        .filter(|(object, _)| *object == id)
        .map(|(_, player)| *player)
        .collect()
}

/// The planeswalkers the creature `id` attacks this combat if able, in the order the rules named them: those a rule names
/// it for, and those a rule names its controller for.
pub fn must_attack_at(state: &GameState, id: ObjectId) -> Vec<ObjectId> {
    let controller = crate::characteristics::controller_of(state, id);
    let counter = state.object(id).map(crate::object::GameObject::counter);
    state
        .rules()
        .attack_at
        .iter()
        .filter(|(by, _)| match by {
            AttackerOf::Creature(named) => named.id == id && Some(named.counter) == counter,
            AttackerOf::Player(player) => Some(*player) == controller,
        })
        .filter(|(_, at)| {
            state
                .object(at.id)
                .is_some_and(|o| o.counter() == at.counter)
        })
        .map(|(_, at)| at.id)
        .collect()
}

/// Whether the creature `id` blocks each combat if able: the one place the block declaration reads this requirement.
pub fn must_block(state: &GameState, id: ObjectId) -> bool {
    state.rules().must_block.contains(&id)
}

/// Whether the spell `id` can't be countered: the one place a counter reads this rule.
pub fn cant_be_countered(state: &GameState, id: ObjectId) -> bool {
    state.rules().uncounterable.contains(&id)
}

/// Whether a prohibition keeps the spell `id` from being countered by the spell or ability `by`.
pub(crate) fn cant_be_countered_by(state: &GameState, id: ObjectId, by: ObjectId) -> bool {
    state.object(by).is_some_and(|by| {
        crate::prohibit::forbidden(
            state,
            crate::prohibit::Doing::BeCountered {
                object: id,
                by: by.reference(),
            },
        )
    })
}

/// Whether the permanent `id` can't be regenerated: the one place a regeneration shield reads this rule.
pub fn cant_be_regenerated(state: &GameState, id: ObjectId) -> bool {
    state.rules().unregenerable.contains(&id)
}

/// Whether `player` can't gain life: the one place a gain of life reads this rule. A life total that can't change
/// gains none either.
pub fn cant_gain_life(state: &GameState, player: PlayerId) -> bool {
    let rules = state.rules();
    rules.no_life_gain.contains(&player) || rules.no_life_change.contains(&player)
}

/// Whether the colors of the mana symbols in the costs of `player`'s spells are drawn anew within their commanders' color
/// identity: the one place a spell's cost reads this rule (`cost_colors`).
pub fn cost_colors_drawn(state: &GameState, player: PlayerId) -> bool {
    state.rules().cost_colors & seat_bit(player) != 0
}

/// Whether `player` pays no commander tax now (CR 903.8).
pub fn pays_no_commander_tax(state: &GameState, player: PlayerId) -> bool {
    state.rules().no_commander_tax & seat_bit(player) != 0
}

/// The bit of `player` in a set of seats by index; none for a seat past the 64th.
fn seat_bit(player: PlayerId) -> u64 {
    u32::try_from(player.index())
        .ok()
        .and_then(|at| 1u64.checked_shl(at))
        .unwrap_or(0)
}

/// Whether `player` can't lose life (CR 119.8): the one place a loss or payment of life reads this rule. A life total
/// that can't change loses none either.
pub fn cant_lose_life(state: &GameState, player: PlayerId) -> bool {
    let rules = state.rules();
    rules.no_life_loss.contains(&player) || rules.no_life_change.contains(&player)
}

/// The life total damage can't take `player` below at `life`, if a rule sets one: the highest floor the total is at or above,
/// since a floor that is not yet reached has nothing to hold (CR 614.1); the one place the damage events read this rule.
pub fn damage_life_floor(state: &GameState, player: PlayerId, life: i32) -> Option<i32> {
    state
        .rules()
        .life_floors
        .get(&player)
        .and_then(|floors| floors.iter().copied().filter(|floor| life >= *floor).max())
}

/// Whether damage dealt to `player` causes no loss of life: the one place the damage events read this rule.
pub fn damage_causes_no_life_loss(state: &GameState, player: PlayerId) -> bool {
    state.rules().no_damage_loss.contains(&player) || cant_lose_life(state, player)
}

/// Whether `player` gains life rather than loses life from radiation: the one place the rad rule reads this rule.
pub(crate) fn w8b_radiation_gains_life(state: &GameState, player: PlayerId) -> bool {
    state.rules().radiation_gains.contains(&player)
}

/// The keywords the rules in force give `player` for a time, such as protection from everything.
pub(crate) fn granted_player_keywords(state: &GameState, player: PlayerId) -> Vec<&Keyword> {
    state
        .rules()
        .player_keywords
        .iter()
        .filter(|(who, _)| *who == player)
        .map(|(_, keyword)| keyword)
        .collect()
}

/// How many times each power-up ability of `source` can be activated: once, and once more for each rule that lets it be
/// activated an additional time.
pub(crate) fn power_up_allowance(state: &GameState, source: ObjectRef) -> u32 {
    let again = state
        .rules()
        .power_up_again
        .iter()
        .filter(|object| object.id == source.id)
        .count();
    u32::try_from(again).unwrap_or(u32::MAX).saturating_add(1)
}

/// Whether `player` skips each extra turn they would begin: the one place the turn order reads this rule.
pub fn skips_extra_turns(state: &GameState, player: PlayerId) -> bool {
    state.rules().skip_extra_turns.contains(&player)
}

/// The rule "you may activate ~'s loyalty ability N more times this turn" as the loyalty ability that resolves makes it:
/// about that ability of its source; refused by name when no loyalty ability of a permanent is resolving.
fn r6603_lower_loyalty_again(scope: &Scope<'_>, times: u32) -> Result<Rule, ResolveError> {
    let unsupported = || ResolveError::Unsupported("Rule.R6603LoyaltyAgain");
    let state = scope.state;
    let ability = state
        .resolving()
        .and_then(|running| state.object(running.object))
        .and_then(GameObject::ability)
        .filter(|ability| {
            ability.source() == scope.source
                && ability.origin().is_printed()
                && matches!(ability.rules(), mtg_cards::ability::Ability::Loyalty { .. })
        })
        .ok_or_else(unsupported)?;
    Ok(Rule::R6603LoyaltyAgain {
        permanent: scope.source,
        ability: ability.index(),
        times,
    })
}

/// How many more times this turn the loyalty ability `ability` of `permanent` may be activated than its planeswalker's
/// loyalty abilities otherwise may.
pub fn r6603_loyalty_again(state: &GameState, permanent: ObjectRef, ability: usize) -> u32 {
    state
        .rules()
        .r6603_loyalty_again
        .iter()
        .filter(|(on, index, _)| *on == permanent && *index == ability)
        .map(|(_, _, times)| *times)
        .sum()
}

/// How many times each turn `player` may activate the loyalty abilities of one planeswalker they control: twice under a
/// rule that allows it (Oath of Teferi) or under one of `permanent` itself (Urza, Planeswalker), else once (CR 606.3), and
/// once more for each rule that grants one more activation this turn (The Chain Veil).
pub fn loyalty_activations(state: &GameState, player: PlayerId, permanent: ObjectRef) -> u32 {
    let rules = state.rules();
    let base: u32 =
        if rules.loyalty_twice.contains(&player) || rules.p158_loyalty_twice.contains(&permanent) {
            2
        } else {
            1
        };
    let more = state
        .rules()
        .loyalty_once_more
        .get(&player)
        .copied()
        .unwrap_or(0);
    base.saturating_add(more)
}

/// The costs `player` may pay rather than the echo cost of a permanent they control (Thick-Skinned Goblin), in the
/// order the rules began, each once.
pub(crate) fn echo_rather(state: &GameState, player: PlayerId) -> Vec<mtg_cards::cost::Cost> {
    let mut costs: Vec<mtg_cards::cost::Cost> = Vec::new();
    for (whose, cost) in &state.rules().echo_rather {
        if *whose == player && !costs.contains(cost) {
            costs.push(cost.clone());
        }
    }
    costs
}

/// Whether `player` may activate loyalty abilities whenever they could cast an instant (Teferi's Talent's emblem).
pub fn loyalty_any_time(state: &GameState, player: PlayerId) -> bool {
    state.rules().loyalty_any_time.contains(&player)
}

/// Whether a rule of `player` lets them activate loyalty abilities of `object` whenever they could cast an instant.
pub fn clread13_loyalty_any_time_of(
    state: &GameState,
    player: PlayerId,
    object: &GameObject,
) -> bool {
    state
        .rules()
        .clread13_loyalty_any_time_of
        .iter()
        .any(|rule| {
            rule.controller == player
                && Scope::announcing(state, rule.controller, rule.source)
                    .selects(&rule.what, object.reference())
                    .unwrap_or(false)
        })
}

/// The loyalty counters the loyalty abilities `player` activates cost in addition (Carth the Lion), 0 under no such rule.
pub fn loyalty_costs_more(state: &GameState, player: PlayerId) -> u32 {
    state
        .rules()
        .loyalty_more
        .get(&player)
        .copied()
        .unwrap_or(0)
}

/// Whether `player` can't draw cards: the one place a draw reads this rule.
pub fn cant_draw(state: &GameState, player: PlayerId) -> bool {
    state.rules().no_draw.contains(&player)
}

/// Whether `player` draws from the bottom of their library: the one place a draw reads this rule.
pub(crate) fn draws_from_bottom(state: &GameState, player: PlayerId) -> bool {
    state.rules().draw_bottom.contains(&player)
}

/// Whether `player` may activate an exhaust ability of theirs that was activated before: a rule in force says so, it is
/// their turn and they haven't activated an exhaust ability this turn (Elvish Refueler).
/// Whether any counter cap is in force.
pub(crate) fn r6500_any_counter_caps(state: &GameState) -> bool {
    !state.rules().r6500_caps.is_empty()
}

/// The most counters of the kind the permanent `id` may have, the lowest of the caps in force; none without one.
pub(crate) fn r6500_counter_cap(
    state: &GameState,
    id: ObjectId,
    kind: &CounterKind,
) -> Option<u32> {
    state
        .rules()
        .r6500_caps
        .iter()
        .filter(|(capped, counter, _)| *capped == id && counter == kind)
        .map(|(_, _, most)| *most)
        .min()
}

/// Whether the planeswalkers `player` controls stay on the battlefield with 0 loyalty (CR 704.5i).
pub fn r6500_zero_loyalty_stays(state: &GameState, player: PlayerId) -> bool {
    state.rules().r6500_zero_loyalty.contains(&player)
}

/// How many lands `player` may put onto the battlefield from among the cards their cascade exiled (`R122CascadeLand`).
pub(crate) fn r122_cascade_lands(state: &GameState, player: PlayerId) -> u32 {
    state
        .rules()
        .r122_cascade_lands
        .get(&player)
        .copied()
        .unwrap_or(0)
}

pub(crate) fn r6007_exhaust_again(state: &GameState, player: PlayerId) -> bool {
    state.rules().exhaust_again.contains(&player)
        && state.active_player().is_some()
        && state.is_active(player)
        && !state.tallies.records.iter().any(|record| {
            record.player == Some(player)
                && record.event
                    == mtg_cards::value::TallyEvent::KindActivated(
                        mtg_cards::ability::ActivationKind::Exhaust,
                    )
        })
}

/// Whether the limit `limit` of an ability `player` activates holds: an exhaust ability (once each game) does not hold
/// `player` back while they may activate exhaust abilities again.
pub(crate) fn r6007_limit_holds(
    state: &GameState,
    player: PlayerId,
    limit: mtg_cards::ability::Limit,
) -> bool {
    !(limit == mtg_cards::ability::Limit::OncePerGame && r6007_exhaust_again(state, player))
}

/// Whether `player` skips their draw step: the one place the turn's steps read this rule.
pub(crate) fn skips_draw_step(state: &GameState, player: PlayerId) -> bool {
    state.rules().skip_draw.contains(&player)
}

/// What the mana `player` gets by tapping a land another player controls may be spent on, when a rule lets them tap such
/// lands for mana (`Rule::R605TapOthersLands`); a rule with no restriction wins over one with some.
pub(crate) fn r605_tap_others(
    state: &GameState,
    player: PlayerId,
) -> Option<Vec<mtg_cards::spend::SpendOn>> {
    let granted = &state.rules().r605_tap_others;
    let mine = || granted.iter().filter(|(who, _)| *who == player);
    mine()
        .find(|(_, only)| only.is_empty())
        .or_else(|| mine().next())
        .map(|(_, only)| only.clone())
}

/// Whether `player` may look at the top card of their library any time: the one place the sight of a seat reads this
/// rule.
pub(crate) fn looks_at_top(state: &GameState, player: PlayerId) -> bool {
    state.rules().look_top.contains(&player)
}

/// Whether `viewer` may look at the top card of `owner`'s library any time: of their own by `looks_at_top`, of another's by
/// a rule that names both.
pub(crate) fn cle3_looks_at_top_of(state: &GameState, viewer: PlayerId, owner: PlayerId) -> bool {
    (viewer == owner && looks_at_top(state, owner))
        || state.rules().cle3_look_top_of.contains(&(viewer, owner))
}

/// How many lands more than the format's limit `player` may play in a turn: the one place a land play reads this rule.
pub(crate) fn extra_land_plays(state: &GameState, player: PlayerId) -> u32 {
    state
        .rules()
        .extra_lands
        .get(&player)
        .copied()
        .unwrap_or_default()
}

/// Whether a rule lets the controller of the creature `id` activate its abilities as though it had haste, judged for the
/// rule's controller.
pub(crate) fn ep24_abilities_as_though_haste(state: &GameState, id: ObjectId) -> bool {
    let Some(object) = state.object(id) else {
        return false;
    };
    state.rules().haste_for_abilities.iter().any(|rule| {
        Scope::announcing(state, rule.controller, rule.source)
            .selects(&rule.what, object.reference())
            .unwrap_or(false)
    })
}

/// Whether a rule lets `player` pay 2 life for a colored symbol of some cost.
pub(crate) fn life_for_symbols(state: &GameState, player: PlayerId) -> bool {
    let rules = state.rules();
    rules.life_for_mana.iter().any(|(who, _)| *who == player)
        || rules.life_for_one.iter().any(|(who, ..)| *who == player)
}

/// The cost `player` pays for `mana` under the rules that let them pay 2 life rather than mana of a color: each symbol of
/// such a color is Phyrexian.
pub(crate) fn ep24_life_for_mana(state: &GameState, player: PlayerId, mana: ManaCost) -> ManaCost {
    state
        .rules()
        .life_for_mana
        .iter()
        .filter(|(who, _)| *who == player)
        .fold(mana, |mana, (_, color)| mana.with_phyrexian(*color))
}

/// `mana` as `player` may pay it for the spell `spell`: one symbol of the color made Phyrexian for each rule that lets
/// them pay 2 life to cast a spell like it for that much less (an ability's cost is left as it is).
pub(crate) fn r284_life_for_one(
    state: &GameState,
    player: PlayerId,
    spell: Option<ObjectId>,
    mana: ManaCost,
) -> ManaCost {
    let Some(object) = spell.and_then(|id| state.object(id)) else {
        return mana;
    };
    let reference = object.reference();
    state
        .rules()
        .life_for_one
        .iter()
        .filter(|(who, _, spells)| {
            *who == player
                && Scope::announcing(state, player, reference)
                    .selects(spells, reference)
                    .unwrap_or(false)
        })
        .fold(mana, |mana, (_, color, _)| mana.with_one_phyrexian(*color))
}

/// How many more cards `player` may draw this turn under the draw limits in force; `None` when no limit holds.
pub(crate) fn ep24_draws_left(state: &GameState, player: PlayerId) -> Option<usize> {
    let most = state
        .rules()
        .draw_limit
        .iter()
        .filter(|(who, _)| *who == player)
        .map(|(_, most)| *most)
        .min()?;
    let drawn = state.tallied(player, crate::state::Tally::Drawn);
    usize::try_from(most.saturating_sub(drawn)).ok()
}

/// Whether a spell or ability `by` controls can't make `player` sacrifice permanents: a rule spares `player` from their
/// opponents' effects.
pub(crate) fn ep24_spared_sacrifice(state: &GameState, player: PlayerId, by: PlayerId) -> bool {
    state.is_opponent(by, player) && state.rules().spared_sacrifice.contains(&player)
}

/// Whether a spell or ability `by` controls can't make `player` discard cards: a rule spares `player` from their
/// opponents' effects.
pub(crate) fn r4702_spared_discard(state: &GameState, player: PlayerId, by: PlayerId) -> bool {
    state.is_opponent(by, player) && state.rules().spared_discard.contains(&player)
}

/// How `player` may spend mana on the spell `spell`, or on the ability `ability` when `spell` is `None`, under the rules
/// in force: any type over any color over the normal rule.
pub(crate) fn ep24_spend_as(
    state: &GameState,
    player: PlayerId,
    spell: Option<ObjectId>,
    ability: Option<crate::abilities::AbilityRef>,
) -> SpendAs {
    let source = ability.map(|address| address.object);
    let mut found = SpendAs::Normal;
    for (who, spend_as, spells, abilities, given, rule_source) in &state.rules().spend_mana_as {
        if *who != player {
            continue;
        }
        // "To activate those abilities": the ones it has of other objects.
        if *given && !ability.is_some_and(|address| address.source.is_lent()) {
            continue;
        }
        // "This" in the selector is the rule's source ("to activate ~'s abilities"), else the object judged.
        let selects = |selector: &Selector, id: ObjectId| {
            state.object(id).is_some_and(|object| {
                let reference = object.reference();
                Scope::announcing(state, player, rule_source.unwrap_or(reference))
                    .selects(selector, reference)
                    .unwrap_or(false)
            })
        };
        let applies = match (spells, spell) {
            // Only to activate the abilities of the permanents `abilities` selects ("to activate abilities of
            // creatures you control"): no spell.
            (None, None) if abilities.is_some() => abilities
                .as_ref()
                .zip(source)
                .is_some_and(|(abilities, source)| selects(abilities, source)),
            (None, Some(_)) if abilities.is_some() => false,
            (None, _) => true,
            (Some(spells), Some(spell)) => selects(spells, spell),
            (Some(_), None) => abilities
                .as_ref()
                .zip(source)
                .is_some_and(|(abilities, source)| selects(abilities, source)),
        };
        if applies {
            match spend_as {
                SpendAs::AnyType => return SpendAs::AnyType,
                SpendAs::AnyColor => found = SpendAs::AnyColor,
                SpendAs::Normal | SpendAs::ColorlessAsAnyColor | SpendAs::SnowAsAnyColor => {}
            }
        }
    }
    found
}

/// What happens to the unspent mana `player` would lose as a step or phase ends: the types kept (every type when the
/// list holds `None`), and the type the rest becomes instead of being lost (the earliest such rule).
pub(crate) fn ep24_unspent_mana(
    state: &GameState,
    player: PlayerId,
) -> (Vec<Option<ManaType>>, Option<ManaType>) {
    let rules = state.rules();
    let kept = rules
        .keep_mana
        .iter()
        .filter(|(who, _)| *who == player)
        .map(|(_, mana)| *mana)
        .collect();
    let becomes = rules
        .mana_becomes
        .iter()
        .find(|(who, _)| *who == player)
        .map(|(_, into)| *into);
    (kept, becomes)
}

/// How many dice `player` rolls more than asked, ignoring as many of the lowest rolls: one for each rule that adds one, at
/// most 8.
pub fn ep29_extra_dice(state: &GameState, player: PlayerId) -> u32 {
    let extra = state
        .rules()
        .extra_die
        .iter()
        .filter(|who| **who == player)
        .count()
        .min(8);
    u32::try_from(extra).unwrap_or(0)
}

/// A rule that lets one player change a result after they roll (`Rule::R6402ChangeRoll`), for that player.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct R6402RollChanger {
    /// Whose rolls.
    pub(crate) player: PlayerId,
    /// The permanent with the rule.
    pub(crate) source: ObjectRef,
    /// What a change costs.
    pub(crate) pay: mtg_cards::modify::R6402RollPay,
    /// How much the result goes up or down.
    pub(crate) by: u32,
    /// Only once each turn for the permanent.
    pub(crate) once: bool,
}

/// A rule that lets one player reroll dice after they roll (`Rule::R706Reroll`), for that player.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct R706Reroller {
    /// Whose rolls.
    pub(crate) player: PlayerId,
    /// The permanent with the rule.
    pub(crate) source: ObjectRef,
    /// What a reroll costs.
    pub(crate) cost: mtg_core::mana::ManaCost,
    /// Only once each turn for the permanent.
    pub(crate) once: bool,
}

/// The rules that let `player` reroll dice after they roll, in timestamp order.
pub(crate) fn r706_rerollers(state: &GameState, player: PlayerId) -> Vec<R706Reroller> {
    state
        .rules()
        .r706_reroll
        .iter()
        .filter(|reroller| reroller.player == player)
        .cloned()
        .collect()
}

/// The rule changes in force that add a die to `player`'s next roll and let their controller ignore one
/// (`Rule::R706IgnoreChosen`), in timestamp order: each change with its controller and source.
pub(crate) fn r706_ignorers(
    state: &GameState,
    player: PlayerId,
) -> Vec<(mtg_core::ids::EffectId, PlayerId, Option<ObjectRef>)> {
    state
        .rule_effects()
        .iter()
        .filter(|effect| effect.is_active(state))
        .filter(|effect| matches!(&effect.rule, Rule::R706IgnoreChosen(players) if players.contains(&player)))
        .map(|effect| (effect.id, effect.controller, effect.source))
        .collect()
}

/// Whether blocks are declared as piles this turn (`Rule::R509BlockPiles`).
pub(crate) fn r509_block_piles(state: &GameState) -> bool {
    state.rules().r509_block_piles
}

/// Whether a creature in a sector can be blocked only by creatures in the same sector (`Rule::P170aSectorBlocks`).
pub(crate) fn p170a_sector_blocks(state: &GameState) -> bool {
    state.rules().p170a_sector_blocks
}

/// The rules that let `player` change a result after they roll, in timestamp order.
pub(crate) fn r6402_roll_changers(state: &GameState, player: PlayerId) -> Vec<R6402RollChanger> {
    state
        .rules()
        .r6402_change_roll
        .iter()
        .filter(|changer| changer.player == player)
        .cloned()
        .collect()
}

/// A rule that lets one player exchange a result of a roll with a number a permanent stored (`Rule::R113ExchangeRoll`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct R113RollExchanger {
    /// Whose rolls.
    pub(crate) player: PlayerId,
    /// The permanent with the rule, whose memory holds the numbers.
    pub(crate) source: ObjectRef,
    /// How many faces the dice have.
    pub(crate) sides: u32,
    /// The memory slot.
    pub(crate) slot: String,
}

/// A sticker kicker a player's spells may be paid for (`Rule::R114StickerKicker`), one for each rule.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct R114Kicker {
    /// Who casts the spells.
    pub(crate) player: PlayerId,
    /// The permanent with the rule.
    pub(crate) source: ObjectRef,
    /// The spells.
    pub(crate) spells: mtg_cards::refs::Selector,
    /// The sticker kicker cost.
    pub(crate) cost: mtg_cards::cost::Cost,
}

/// The sticker kickers of `player`'s spells, in timestamp order.
pub(crate) fn r114_sticker_kickers(state: &GameState, player: PlayerId) -> Vec<R114Kicker> {
    state
        .rules()
        .r114_sticker_kickers
        .iter()
        .filter(|kicker| kicker.player == player)
        .cloned()
        .collect()
}

/// The permanents that let `player` pay any amount of mana in addition for a spell, with the spells each allows, in
/// timestamp order (`Rule::R6012fPayAnyAmount`).
pub(crate) fn r6012f_any_amounts(
    state: &GameState,
    player: PlayerId,
) -> Vec<(ObjectRef, mtg_cards::refs::Selector)> {
    state
        .rules()
        .r6012f_any_amount
        .iter()
        .filter(|(who, _, _)| *who == player)
        .map(|(_, source, spells)| (*source, spells.clone()))
        .collect()
}

/// The permanents that note the mana value of each card put into exile (`Rule::R113NoteExiled`), in timestamp order.
pub(crate) fn r113_noters(state: &GameState) -> Vec<ObjectRef> {
    state.rules().r113_note_exiled.clone()
}

/// The rules that let `player` exchange a result of a roll of dice with `sides` faces, in timestamp order.
pub(crate) fn r113_roll_exchangers(
    state: &GameState,
    player: PlayerId,
    sides: u32,
) -> Vec<R113RollExchanger> {
    state
        .rules()
        .r113_exchange_roll
        .iter()
        .filter(|exchanger| exchanger.player == player && exchanger.sides == sides)
        .cloned()
        .collect()
}

/// Whether a limit on creatures with the same name holds for any player.
pub(crate) fn same_name_limited(state: &GameState) -> bool {
    !state.rules().same_name_limit.is_empty()
}

/// The most creatures with one name `player` may control, when a rule limits it (Mirror Hall).
pub fn same_name_limit(state: &GameState, player: PlayerId) -> Option<u32> {
    state.rules().same_name_limit.get(&player).copied()
}

/// Whether a card or token `owner` owns flips to be exiled on its way to a graveyard (No Rest): the source of the rule.
pub(crate) fn flips_or_exiled(state: &GameState, owner: PlayerId) -> Option<ObjectRef> {
    state.rules().flip_exiled.get(&owner).copied()
}

/// The permanents `player`'s untap step flip holds down on a loss, when a rule makes them flip (Stone Sleep).
pub fn flip_stay_tapped(state: &GameState, player: PlayerId) -> Option<&BTreeSet<ObjectId>> {
    state.rules().flip_stay_tapped.get(&player)
}

/// Whether any player's cards and tokens flip on their way to a graveyard (No Rest).
pub(crate) fn flips_or_exiled_any(state: &GameState) -> bool {
    !state.rules().flip_exiled.is_empty()
}

/// Whether any player flips as they would gain life (No Mercy).
pub(crate) fn flips_or_no_life_gain_any(state: &GameState) -> bool {
    !state.rules().flip_no_gain.is_empty()
}

/// Whether `player` flips as they would gain life, gaining none on a loss (No Mercy): the source of the rule.
pub(crate) fn flips_or_no_life_gain(state: &GameState, player: PlayerId) -> Option<ObjectRef> {
    state.rules().flip_no_gain.get(&player).copied()
}

/// How many coins `player` flips for one coin they would flip: two for each rule that doubles them, at most 32.
pub fn ep22_coins_per_flip(state: &GameState, player: PlayerId) -> u32 {
    let doublings = state
        .rules()
        .flip_two
        .iter()
        .filter(|who| **who == player)
        .count()
        .min(5);
    1 << doublings
}

/// Whether a rule makes `player`'s first set of coin flips each turn come up heads and be won (Edgar, King of Figaro).
pub(crate) fn r6700_first_heads(state: &GameState, player: PlayerId) -> bool {
    state.rules().r6700_first_heads.contains(&player)
}

/// How many additional times `player` faces each villainous choice: one for each rule that adds one.
pub(crate) fn r6700_villainous_extra(state: &GameState, player: PlayerId) -> usize {
    state
        .rules()
        .r6700_villainous_again
        .iter()
        .filter(|seat| **seat == player)
        .count()
}

/// How many additional votes `player` gets while voting (CR 701.38d): one for each rule that gives one.
pub fn ep33_extra_votes(state: &GameState, player: PlayerId) -> usize {
    state
        .rules()
        .extra_vote
        .iter()
        .filter(|seat| **seat == player)
        .count()
}

/// The sides on which each player may attack only the nearest opponent, one for each rule in force; none when no rule
/// limits attacks so.
pub(crate) fn r376_nearest_sides(state: &GameState) -> Vec<mtg_cards::refs::Side> {
    state
        .rules()
        .r376_nearest
        .iter()
        .map(|left| {
            if *left {
                mtg_cards::refs::Side::Left
            } else {
                mtg_cards::refs::Side::Right
            }
        })
        .collect()
}

/// Whether the game's turn order runs the other way round the table: an odd number of rules reverse it.
pub fn r376_turn_order_reversed(state: &GameState) -> bool {
    state.rules().r376_reversals % 2 == 1
}

/// The player who chooses how `player`'s creatures block instead of `player` (CR 509.1a), if a rule says so.
pub fn r6400_block_chooser(state: &GameState, player: PlayerId) -> Option<PlayerId> {
    state
        .rules()
        .r6400_block_choosers
        .get(&player)
        .copied()
        .filter(|chooser| *chooser != player)
}

/// The player who casts every ballot of a vote (CR 701.38), if a rule says so.
pub fn r6400_vote_chooser(state: &GameState) -> Option<PlayerId> {
    state.rules().r6400_vote_chooser
}

/// The player who chooses which creatures attack in place of the active player (CR 508.1a), if a rule says another
/// player does.
pub fn r5081_attack_chooser(state: &GameState) -> Option<PlayerId> {
    state
        .rules()
        .r5081_attack_chooser
        .filter(|chooser| Some(*chooser) != state.active_player() && state.is_alive(*chooser))
}

/// Whether a rule makes the source `dealer` a colorless source of damage (CR 609.7): what looks at the damage it deals
/// reads it without colors. The source is judged as `source` names it, as it is or as it last existed.
pub(crate) fn r6097_colorless_damage(
    state: &GameState,
    source: crate::keywords::Source<'_>,
) -> bool {
    state.rules().r6097_colorless.iter().any(|rule| {
        let mut scope = Scope::announcing(state, rule.controller, rule.source);
        scope.snapshots = source.snapshots.to_vec();
        scope.selects(&rule.from, source.object).unwrap_or(false)
    })
}

/// The one player `who` names: the first, or an error for none.
fn one_player(scope: &Scope<'_>, who: &Ref) -> Result<PlayerId, ResolveError> {
    scope
        .players(who)?
        .first()
        .copied()
        .ok_or_else(|| ResolveError::Invalid("the rule names no player to choose".into()))
}

/// Whether `player` may vote an additional time while voting (CR 701.38d).
pub fn w17c_votes_again(state: &GameState, player: PlayerId) -> bool {
    state.rules().vote_again.contains(&player)
}

/// Whether `player` can't search libraries: the one place a search reads this rule.
pub fn cant_search(state: &GameState, player: PlayerId) -> bool {
    state.rules().no_search.contains(&player)
}

/// How many cards from the top of a library `player` searches, when a rule limits it (Aven Mindcensor).
pub fn search_top(state: &GameState, player: PlayerId) -> Option<u32> {
    state.rules().search_top.get(&player).copied()
}

/// Whether `player`'s own spells and abilities can't cause them to search their own library: the one place a search
/// reads this rule.
pub fn own_spells_cant_search(state: &GameState, player: PlayerId) -> bool {
    state.rules().no_own_search.contains(&player)
}

/// Whether damage `source` would deal to the permanent `id` can't be prevented or dealt instead to another recipient:
/// that of every source to it (Whippoorwill), or that of this source to a creature (Lava Burst).
pub(crate) fn damage_stays_on(state: &GameState, source: ObjectId, id: ObjectId) -> bool {
    let rules = state.rules();
    rules.damage_stays.contains(&id)
        || (rules.damage_stays_from.contains(&source)
            && characteristics(state, id).is_some_and(|chars| chars.is_creature()))
}

/// Whether the damage `dealer` would deal can't be prevented: the one place a prevention effect reads this rule. A source
/// that is gone is read as it is in the state (the damage of a creature that dies in the same step is dealt first).
pub(crate) fn damage_cant_be_prevented(state: &GameState, dealer: ObjectId, combat: bool) -> bool {
    // An extra turn taken under "During that turn, damage can't be prevented."
    if state.turn().r109_unpreventable {
        return true;
    }
    state.rules().unpreventable.iter().any(|rule| {
        rule.combat.is_none_or(|only| only == combat)
            && (rule.from.is_empty()
                || state.object(dealer).is_some_and(|object| {
                    Scope::announcing(state, rule.controller, rule.source)
                        .selects(&rule.from, object.reference())
                        .unwrap_or(false)
                }))
    })
}

/// Whether a rule in force lets some player look at face-down cards in exile (`sight::r406_keep_looks`).
pub(crate) fn r406_exile_looks(state: &GameState) -> bool {
    !state.rules().looks.is_empty()
}

/// Whether a rule in force lets `viewer` look at `card`, a face-down card in exile (CR 406.3) or a face-down permanent
/// (CR 708.5): the one place the sight of a seat reads these rules.
pub(crate) fn grants_look(state: &GameState, viewer: PlayerId, card: &GameObject) -> bool {
    let looks = match card.zone() {
        Zone::Exile => &state.rules().looks,
        Zone::Battlefield => &state.rules().face_down_looks,
        _ => return false,
    };
    looks.iter().any(|look| {
        look.who.contains(&viewer)
            && look
                .only
                .as_ref()
                .is_none_or(|only| only.contains(&card.reference()))
            && (look.what.is_empty()
                || Scope::r114_permitted(state, (look.controller, look.source), viewer)
                    .selects(&look.what, card.reference())
                    .unwrap_or(false))
    })
}

/// Whether `player` may cast `card` without a permission that opens no zone: from their hand, as their commander from
/// their command zone, from where a rule lets them, or from a zone another permission opens for its mana cost.
fn r305c_cast_anyway(state: &GameState, player: PlayerId, card: &GameObject) -> bool {
    match card.zone() {
        Zone::Hand(owner) => owner == player,
        Zone::Command(owner) => {
            owner == player && (state.is_commander(card.id()) || state.in_satchel(card.id()))
        }
        zone => {
            opens_by_itself(state, player, card)
                || cast_permissions(state).iter().any(|other| {
                    !other.opens_no_zone
                        && other.adds_to_printed(crate::resolve::zone_kind(zone))
                        && other.covers(state, player, card)
                })
        }
    }
}

/// Whether a rule lets `player` cast `card` for its mana cost from where it lies outside the hand: a creature card on an
/// adventure, the spell of their prepared permanent, or a half with aftermath in their graveyard (CR 702.127a, 715.3d).
fn opens_by_itself(state: &GameState, player: PlayerId, card: &GameObject) -> bool {
    match card.zone() {
        Zone::Exile => {
            (card.on_adventure() == Some(player) && card.face().is_none())
                || (card.owner() == player && crate::prepared::permanent_of(state, card).is_some())
        }
        Zone::Graveyard(owner) => {
            owner == player && crate::keywords::aftermath::has(state, card.id())
        }
        _ => false,
    }
}

/// What the uses of a permission that works once each turn are counted by: its source and the cards it covers.
pub(crate) type OnceKey = (ObjectRef, u64);

/// What the uses of a limited permission are counted by: the effect that gives it, its source and the cards it covers.
pub(crate) type LimitKey = (Option<EffectId>, ObjectRef, u64);

/// The permissions to cast cards in force: the one place a cast reads them (`ways`).
pub(crate) fn cast_permissions(state: &GameState) -> &[Cast] {
    &state.rules().casts
}

/// The permissions that alone let `player` cast the card `id` for its mana cost from where it is; `None` when it needs
/// none or the permission reads the card as in the player's own graveyard.
pub(crate) fn limited_permissions(
    state: &GameState,
    player: PlayerId,
    id: ObjectId,
) -> Option<Vec<&Cast>> {
    let card = state.object(id)?;
    if cle3_starts_at_home(player, card.zone()) {
        return None;
    }
    let open: Vec<&Cast> = cast_permissions(state)
        .iter()
        .filter(|cast| !cast.opens_no_zone && cast.ce6_covers(state, player, card))
        .collect();
    (!open.is_empty()).then_some(open)
}

/// Whether a card is cast from `from` by `player` without a permission: their own hand, or a command zone.
fn cle3_starts_at_home(player: PlayerId, from: Zone) -> bool {
    matches!(from, Zone::Hand(owner) if owner == player) || matches!(from, Zone::Command(_))
}

/// Whether `events` may use up a permission that works once each turn: a cast or land play while one is in force. The use
/// is judged by the state before it (`Action::R8002UsedPermission`), which only then is kept.
pub(crate) fn may_use_once_permission(state: &GameState, events: &[crate::events::Event]) -> bool {
    use crate::events::Event;
    events
        .iter()
        .any(|event| matches!(event, Event::SpellCast { .. } | Event::LandPlayed { .. }))
        && cast_permissions(state).iter().any(|cast| cast.once)
}

/// How a card leaves its zone to be played: what tells the permission it goes through.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum PlayedAs {
    /// Played as a land, by the face given (none for the card itself).
    Land(Option<u8>),
    /// Cast, in the way chosen; none for its mana cost.
    Spell(Option<mtg_cards::value::CastWay>),
    /// Cast as a prototyped spell without paying its mana cost.
    PrototypeFree,
    /// Cast as a prototyped spell for a cost a permission puts in place of its mana cost.
    PrototypeRather,
}

impl PlayedAs {
    /// How the spell announced with `choices` is cast.
    pub(crate) fn cast(choices: &crate::choose::Choices) -> Self {
        let mark = choices.cost_variant() & crate::ways::PROTOTYPE_RATHER;
        if choices.way != Some(mtg_cards::value::CastWay::Prototype) {
            return Self::Spell(choices.way);
        }
        match mark {
            crate::ways::PROTOTYPE_FREE => Self::PrototypeFree,
            crate::ways::PROTOTYPE_RATHER => Self::PrototypeRather,
            _ => Self::Spell(choices.way),
        }
    }

    /// Whether the spell is cast without paying its mana cost.
    fn is_free(self) -> bool {
        matches!(
            self,
            Self::PrototypeFree | Self::Spell(Some(mtg_cards::value::CastWay::Free))
        )
    }

    /// The state with `card` as the spell it is when cast like this, when that is another one than the card.
    fn view(self, state: &GameState, card: ObjectId) -> Option<GameState> {
        use mtg_cards::value::CastWay;
        match self {
            Self::PrototypeFree | Self::PrototypeRather => {
                crate::ways::as_cast(state, card, Some(CastWay::Prototype))
            }
            Self::Spell(Some(CastWay::FaceDown)) => crate::face_down::laid_down(state, card),
            _ => None,
        }
    }
}

/// Whether a cast for `way` works in any zone the card can be cast from for its mana cost, so it goes through the
/// permission that opens the zone: the mana cost itself, an alternative cost of the card and the keywords that name no zone.
fn opened_with_its_zone(way: Option<mtg_cards::value::CastWay>) -> bool {
    way.is_none_or(|way| {
        way == mtg_cards::value::CastWay::Alternative
            || crate::mp1_ways_anywhere::open_anywhere(way)
    })
}

/// The permission whose use the play of `card` by `player` from `from` counts: the first that covers it as it is played,
/// when each one that does counts its uses, or the one its caster chose among them. A land goes through a permission to play cards, a cast for the mana cost or a
/// cost of the card that works in every zone (`mp1_ways_anywhere`: dash, evoke, face down) through one that opens the zone
/// (neither from the player's own hand or a command zone), a free cast through a free one, and a cast for the cost a
/// permission puts in place of the mana cost through the first with such a cost, which is the way that cast takes
/// (`ways::rather_way`). None for a way that names its zone itself (flashback).
fn counted_permission(
    state: &GameState,
    player: PlayerId,
    card: ObjectId,
    from: Zone,
    (kind, through): (PlayedAs, Option<u8>),
) -> Option<&Cast> {
    let covering = counted_permissions(state, player, card, from, kind);
    covering
        .get(usize::from(through.unwrap_or(0)))
        .or(covering.first())
        .copied()
}

/// What the permissions are called that the cast or land play of `card` by `player` from `from` may use up, in the order
/// `counted_permission` numbers them: the card that gives each, with the card type it is for where it gives several.
pub(crate) fn clw_permissions(
    state: &GameState,
    player: PlayerId,
    card: ObjectId,
    from: Zone,
    kind: PlayedAs,
) -> Vec<String> {
    let covering = counted_permissions(state, player, card, from, kind);
    covering
        .iter()
        .map(|cast| {
            let name = state
                .object(cast.source.id)
                .map_or_else(String::new, |source| source.card().name.clone());
            let kinds: Vec<String> = (cast.what.0.iter())
                .filter_map(|pred| match pred {
                    Pred::Type(kind) => Some(format!("{kind:?}").to_lowercase()),
                    _ => None,
                })
                .collect();
            if kinds.is_empty() {
                name
            } else {
                let ending = match kind {
                    PlayedAs::Land(_) => "",
                    _ => " spell",
                };
                format!("{name}, as the {}{ending}", kinds.join(" "))
            }
        })
        .collect()
}

/// The permissions that count their uses and cover the play of `card`, each of another key, when none that counts none
/// does: the play uses up one of them (`counted_permission`).
fn counted_permissions(
    state: &GameState,
    player: PlayerId,
    card: ObjectId,
    from: Zone,
    kind: PlayedAs,
) -> Vec<&Cast> {
    let mut found: Vec<&Cast> = covering_permissions(state, player, card, from, kind);
    if found.iter().any(|cast| !cast.counted()) {
        return Vec::new();
    }
    let mut keys = BTreeSet::new();
    found.retain(|cast| keys.insert(cast.limit_key()));
    found
}

/// The permissions through which the play of `card` can go, in the order they are found (`counted_permission`).
fn covering_permissions(
    state: &GameState,
    player: PlayerId,
    card: ObjectId,
    from: Zone,
    kind: PlayedAs,
) -> Vec<&Cast> {
    use mtg_cards::value::CastWay;
    let casts = cast_permissions(state);
    let zone = crate::resolve::zone_kind(from);
    let away = !cle3_starts_at_home(player, from);
    let laid = kind.view(state, card);
    let faced = match kind {
        PlayedAs::Land(face) => state.with_face(card, face),
        PlayedAs::Spell(_) | PlayedAs::PrototypeFree | PlayedAs::PrototypeRather => {
            state.with_face(card, None)
        }
    };
    let judged = laid.as_ref().unwrap_or(&faced);
    let Some(card) = judged.object(card) else {
        return Vec::new();
    };
    let covering = casts
        .iter()
        .filter(|cast| cast.covers(judged, player, card));
    match kind {
        PlayedAs::Land(_) if away => covering
            .filter(|cast| cast.play && cast.from == Some(zone))
            .collect(),
        _ if kind.is_free() => covering.filter(|cast| cast.free).collect(),
        PlayedAs::Spell(way) => {
            let covering: Vec<&Cast> = covering.collect();
            let rather = covering
                .iter()
                .copied()
                .find(|cast| way == Some(CastWay::Alternative) && cast.instead.is_some());
            if let Some(first) = rather {
                // Each permission with the same cost may be the one used ("you may cast one spell for each", the As
                // Foretold ruling), the one that reaches the least first: the wider one is left for another spell.
                let mut alike: Vec<&Cast> = covering
                    .into_iter()
                    .filter(|cast| cast.instead == first.instead)
                    .collect();
                alike.sort_by_key(|cast| cast.most_mana_value(state));
                alike
            } else if away && opened_with_its_zone(way) {
                covering
                    .into_iter()
                    .filter(|cast| cast.adds_to_printed(zone))
                    .collect()
            } else {
                Vec::new()
            }
        }
        PlayedAs::PrototypeRather => covering
            .into_iter()
            .find(|cast| cast.instead.is_some() || cast.rather.is_some())
            .into_iter()
            .collect(),
        PlayedAs::Land(_) | PlayedAs::PrototypeFree => Vec::new(),
    }
}

/// The key of the limited permission the play of `card` by `player` from `from` uses up (`counted_permission`).
pub(crate) fn r5503_limit_use(
    state: &GameState,
    player: PlayerId,
    card: ObjectId,
    from: Zone,
    kind: (PlayedAs, Option<u8>),
) -> Option<LimitKey> {
    counted_permission(state, player, card, from, kind)
        .filter(|cast| cast.limit.is_some())
        .map(Cast::limit_key)
}

/// The key of the permission that works once each turn which the play of `card` by `player` from `from` uses up
/// (`counted_permission`).
pub(crate) fn c11b_once_source(
    state: &GameState,
    player: PlayerId,
    card: ObjectId,
    from: Zone,
    kind: (PlayedAs, Option<u8>),
) -> Option<OnceKey> {
    counted_permission(state, player, card, from, kind)
        .filter(|cast| cast.once)
        .map(Cast::mp4_once_key)
}

/// The riders a cast of `card` by `player` from `from` for `way` takes from the permission it goes through, found as
/// `counted_permission` does: one whose uses are counted comes after the others.
pub(crate) fn r401_cast_riders(
    state: &GameState,
    player: PlayerId,
    card: ObjectId,
    from: Zone,
    (kind, through): (PlayedAs, Option<u8>),
) -> Vec<CastRider> {
    if through.is_some()
        && let Some(cast) = counted_permission(state, player, card, from, (kind, through))
    {
        return cast.riders.clone();
    }
    let free = kind.is_free();
    let way = match kind {
        PlayedAs::Spell(way) => way,
        PlayedAs::PrototypeRather => Some(mtg_cards::value::CastWay::Alternative),
        PlayedAs::Land(_) | PlayedAs::PrototypeFree => None,
    };
    // A cast for the cost a permission puts in place of the mana cost (Glimpse the Cosmos) takes that permission's riders.
    let rather = way == Some(mtg_cards::value::CastWay::Alternative);
    if (!free && !opened_with_its_zone(way)) || cle3_starts_at_home(player, from) {
        return Vec::new();
    }
    let view = kind.view(state, card);
    let judged = view.as_ref().unwrap_or(state);
    let Some(card) = judged.object(card) else {
        return Vec::new();
    };
    let zone = crate::resolve::zone_kind(from);
    let opening: Vec<&Cast> = cast_permissions(state)
        .iter()
        .filter(|cast| {
            !cast.opens_no_zone && cast.from == Some(zone) && cast.covers(judged, player, card)
        })
        .collect();
    let with_cost = |cast: &Cast| cast.rather.is_some() || cast.instead.is_some();
    // A card's own alternative cost goes through the permission that opens the zone.
    let rather = rather && opening.iter().any(|cast| with_cost(cast));
    let mut covering: Vec<&Cast> = opening
        .into_iter()
        .filter(|cast| {
            if free {
                cast.free
            } else if rather {
                with_cost(cast)
            } else {
                cast.adds_to_printed(zone)
            }
        })
        .collect();
    covering.sort_by_key(|cast| cast.counted());
    covering.first().map_or_default(|cast| cast.riders.clone())
}

/// Whether a permission that lets `player` cast `spell` from the zone it is in says that some of the mana is spent as
/// `spend_as` says (`ColorlessAsAnyColor`, `SnowAsAnyColor`; CR 609.4b).
pub(crate) fn permission_spends_as(
    state: &GameState,
    player: PlayerId,
    spell: &GameObject,
    spend_as: SpendAs,
) -> bool {
    let zone = crate::resolve::zone_kind(spell.zone());
    cast_permissions(state).iter().any(|cast| {
        cast.spend_as == spend_as && cast.from == Some(zone) && cast.covers(state, player, spell)
    })
}

/// The riders of the permission `player` plays the land `card` through, from the zone it is in: the first permission that
/// covers it, one without riders and one that works every time before the others, or the one its player chose; none for a
/// land in a hand.
pub(crate) fn en1_land_riders(
    state: &GameState,
    player: PlayerId,
    card: ObjectId,
    (face, through): (Option<u8>, Option<u8>),
) -> Vec<CastRider> {
    let Some(card) = state.object(card) else {
        return Vec::new();
    };
    if through.is_some() {
        let kind = (PlayedAs::Land(face), through);
        return counted_permission(state, player, card.id(), card.zone(), kind)
            .map_or_default(|cast| cast.riders.clone());
    }
    if card.zone() == Zone::Hand(player) {
        return Vec::new();
    }
    let zone = crate::resolve::zone_kind(card.zone());
    let mut covering: Vec<&Cast> = cast_permissions(state)
        .iter()
        .filter(|cast| cast.play && cast.from == Some(zone) && cast.covers(state, player, card))
        .collect();
    covering.sort_by_key(|cast| (cast.counted(), !cast.riders.is_empty()));
    covering.first().map_or_default(|cast| cast.riders.clone())
}

/// The taxes on blocking in force: the one place the block declaration reads this rule (`block_tax`).
pub(crate) fn block_taxes(state: &GameState) -> &[crate::block_tax::BlockTaxing] {
    &state.rules().block_taxes
}

/// The taxes on attacking in force: the one place the attack declaration reads this rule (`attack_tax`).
pub(crate) fn attack_taxes(state: &GameState) -> &[Taxing] {
    &state.rules().taxes
}

/// The maximum hand size of `player` under the rules in force, `base` where no rule has a say and none for no maximum: the
/// one place cleanup reads it.
pub(crate) fn max_hand_size(
    state: &GameState,
    player: PlayerId,
    base: Option<usize>,
) -> Option<usize> {
    state.rules().hand_size(player, base)
}

/// Whether the legend rule does not apply to the permanents `player` controls: the one place the state-based actions
/// read this rule.
pub fn no_legend_rule(state: &GameState, player: PlayerId) -> bool {
    state.rules().no_legend.contains(&player)
}

/// Whether a rule says the legend rule does not apply to the permanent `id`, judged for the rule's controller: the
/// one place the state-based actions read these rules.
pub fn no_legend_rule_for(state: &GameState, id: ObjectId) -> bool {
    let Some(object) = state.object(id) else {
        return false;
    };
    state.rules().no_legend_for.iter().any(|rule| {
        Scope::announcing(state, rule.controller, rule.source)
            .selects(&rule.what, object.reference())
            .unwrap_or(false)
    })
}

/// A source whose effects a player may pay to ignore until end of turn (`Rule::PayToIgnore`, `Rule::PayToIgnoreBy`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Ignorable {
    /// The source.
    pub(crate) source: ObjectRef,
    /// Who may pay; `None` for any player.
    pub(crate) payers: Option<Vec<PlayerId>>,
    /// The price.
    pub(crate) cost: Cost,
}

/// The sources whose effects a player may pay to ignore until end of turn, with the price (`Rule::PayToIgnore`).
pub(crate) fn pay_to_ignore(state: &GameState) -> &[Ignorable] {
    &state.rules().pay_to_ignore
}

/// The untap limits in force (CR 502.3).
/// The players who choose the card type they untap during their untap steps, with the source of the rule
/// (`Rule::R112UntapChosenType`).
pub(crate) fn r112_untap_chosen(state: &GameState) -> &[(PlayerId, ObjectId)] {
    &state.rules().r112_untap_chosen
}

pub(crate) fn untap_limits(state: &GameState) -> &[crate::rmt4_untap_limit::UntapLimit] {
    &state.rules().untap_limits
}

/// The players who draw a card during the draw step of `active` besides it, once for each rule that says so, in turn order.
pub(crate) fn ce7_draws_during(state: &GameState, active: PlayerId) -> Vec<PlayerId> {
    let rules = &state.rules().ce7_draw_during;
    if rules.is_empty() {
        return Vec::new();
    }
    let drawing = |player: PlayerId| {
        rules
            .iter()
            .filter(move |(who, whose)| *who == player && whose.contains(&active))
            .map(move |_| player)
    };
    state
        .turn_order_from(active)
        .into_iter()
        .flat_map(drawing)
        .collect()
}

/// The permanents that untap during the untap step of `active` besides its own: those each rule in force selects among
/// the permanents its controller controls, in battlefield order.
pub(crate) fn untap_during(state: &GameState, active: PlayerId) -> Vec<ObjectId> {
    let mut found = Vec::new();
    for rule in state
        .rules()
        .untap_during
        .iter()
        .filter(|rule| rule.whose.contains(&active))
    {
        let scope = Scope::announcing(state, rule.controller, rule.source);
        for &id in state.zone(Zone::Battlefield) {
            let Some(object) = state.object(id) else {
                continue;
            };
            if crate::characteristics::controller_of(state, id) == Some(rule.controller)
                && !found.contains(&id)
                && scope
                    .selects(&rule.what, object.reference())
                    .unwrap_or(false)
            {
                found.push(id);
            }
        }
    }
    found
}

/// The triggers that trigger an additional time: the one place trigger detection reads this rule.
pub(crate) fn triggers_again(state: &GameState) -> &[Again] {
    &state.rules().again
}

#[cfg(test)]
mod tests {
    //! Goal: a rule of the game is in force for the players and objects its references name and for as long as its source has it or its duration lasts: a static rule stops with its source, with its condition and with the abilities its source loses, an effect ends by the rule of its duration or when the objects it named are gone, two rules of one kind together name whoever either names and each ends alone, the order the rules began in changes nothing, and a rule the engine does not play refuses by name.
    use std::sync::Arc;

    use mtg_cards::CardDefinition;
    use mtg_core::card::CardType;
    use rstest::rstest;

    use super::*;
    use crate::effects::{ContinuousEffect, Modification, Selector};
    use crate::events::{Event, ZoneCause};
    use crate::fixtures::{creature, state};
    use crate::fold::apply_event;
    use crate::turn::Step;

    const ME: PlayerId = PlayerId(0);
    const FOE: PlayerId = PlayerId(1);

    /// What a table asks of the rules in force.
    #[derive(Debug, Clone, Copy)]
    enum Probe {
        Life(PlayerId),
        Draw(PlayerId),
        Search(PlayerId),
        Top(PlayerId),
        Looks(PlayerId),
        Plays(PlayerId, u32),
        Attack(&'static str),
        Block(&'static str),
    }

    use Probe::{Attack, Block, Draw, Life, Looks, Plays, Search, Top};

    fn ability(json: &str) -> Ability {
        serde_json::from_str(json).unwrap()
    }

    fn rule_ability(rule: &str) -> Ability {
        ability(&format!(r#"{{"Rule":{{"rule":{rule}}}}}"#))
    }

    /// A creature of seat 0 that has the abilities.
    fn holder(rules: Vec<Ability>) -> Arc<CardDefinition> {
        let card = CardDefinition::new("Holder")
            .with_type(CardType::Creature)
            .with_power_toughness(1, 1);
        Arc::new(rules.into_iter().fold(card, CardDefinition::with_rules))
    }

    /// Seat 0 controls the holder and a Wolf, seat 1 a Bear.
    fn game(rules: Vec<Ability>) -> GameState {
        state(
            vec![vec![], vec![]],
            vec![
                vec![holder(rules), creature("Wolf", 2, 2)],
                vec![creature("Bear", 2, 2)],
            ],
        )
    }

    fn id(game: &GameState, name: &str) -> ObjectId {
        game.objects()
            .find(|o| o.card().name == name)
            .map(GameObject::id)
            .unwrap()
    }

    fn named(game: &GameState, name: &str) -> ObjectRef {
        game.object(id(game, name)).unwrap().reference()
    }

    fn holds(game: &GameState, probe: Probe) -> bool {
        match probe {
            Life(player) => cant_gain_life(game, player),
            Draw(player) => cant_draw(game, player),
            Search(player) => cant_search(game, player),
            Top(player) => game.revealed_top(player).is_some(),
            Looks(player) => looks_at_top(game, player),
            Plays(player, extra) => extra_land_plays(game, player) == extra,
            Attack(name) => must_attack(game, id(game, name)),
            Block(name) => must_block(game, id(game, name)),
        }
    }

    fn leaves(game: &mut GameState, name: &str) {
        let object = id(game, name);
        let owner = game.object(object).unwrap().owner();
        let event = Event::ZoneChanged {
            object,
            from: Zone::Battlefield,
            to: Zone::Graveyard(owner),
            cause: ZoneCause::Moved,
        };
        apply_event(game, &event).unwrap();
    }

    /// A rule of an effect of seat 0 that began in turn 3, with the holder as its source.
    fn effect(game: &GameState, rule: Rule, duration: Duration) -> RuleEffect {
        RuleEffect {
            id: EffectId(game.next_effect),
            rule,
            duration,
            source: Some(named(game, "Holder")),
            controller: ME,
            turn: 3,
        }
    }

    fn put_in_force(game: &mut GameState, rule: Rule) {
        let effect = effect(game, rule, Duration::Forever);
        apply_event(
            game,
            &Event::RuleCreated {
                effect: effect.into(),
            },
        )
        .unwrap();
    }

    #[rstest]
    #[case::my_life(r#"{"CantGainLife":"You"}"#, &[(Life(ME), true), (Life(FOE), false)])]
    #[case::their_life(r#"{"CantGainLife":"Opponents"}"#, &[(Life(ME), false), (Life(FOE), true)])]
    #[case::everyones_life(r#"{"CantGainLife":"EachPlayer"}"#, &[(Life(ME), true), (Life(FOE), true)])]
    #[case::my_draws(r#"{"CantDraw":"You"}"#, &[(Draw(ME), true), (Draw(FOE), false)])]
    #[case::their_draws(r#"{"CantDraw":"Opponents"}"#, &[(Draw(ME), false), (Draw(FOE), true)])]
    #[case::everyones_draws(r#"{"CantDraw":"EachPlayer"}"#, &[(Draw(ME), true), (Draw(FOE), true)])]
    #[case::my_searches(r#"{"CantSearch":"You"}"#, &[(Search(ME), true), (Search(FOE), false)])]
    #[case::their_searches(r#"{"CantSearch":"Opponents"}"#, &[(Search(ME), false), (Search(FOE), true)])]
    #[case::everyones_searches(r#"{"CantSearch":"EachPlayer"}"#, &[(Search(ME), true), (Search(FOE), true)])]
    #[case::my_top(r#"{"RevealTop":"You"}"#, &[(Top(ME), true), (Top(FOE), false)])]
    #[case::their_top(r#"{"RevealTop":"Opponents"}"#, &[(Top(ME), false), (Top(FOE), true)])]
    #[case::every_top(r#"{"RevealTop":"EachPlayer"}"#, &[(Top(ME), true), (Top(FOE), true)])]
    #[case::my_look(r#"{"LookAtTopAnyTime":"You"}"#, &[(Looks(ME), true), (Looks(FOE), false)])]
    #[case::their_look(r#"{"LookAtTopAnyTime":"Opponents"}"#, &[(Looks(ME), false), (Looks(FOE), true)])]
    #[case::every_look(r#"{"LookAtTopAnyTime":"EachPlayer"}"#, &[(Looks(ME), true), (Looks(FOE), true)])]
    #[case::looking_is_not_revealing(r#"{"LookAtTopAnyTime":"You"}"#, &[(Top(ME), false), (Top(FOE), false)])]
    #[case::an_extra_land(r#"{"AdditionalLandPlays":{}}"#, &[(Plays(ME, 1), true), (Plays(FOE, 0), true), (Plays(FOE, 1), false)])]
    #[case::two_extra_lands(r#"{"AdditionalLandPlays":{"count":2}}"#, &[(Plays(ME, 2), true), (Plays(ME, 1), false), (Plays(FOE, 0), true)])]
    #[case::an_extra_land_each(r#"{"AdditionalLandPlays":{"who":"EachPlayer"}}"#, &[(Plays(ME, 1), true), (Plays(FOE, 1), true)])]
    #[case::an_extra_land_for_them(r#"{"AdditionalLandPlays":{"who":"Opponents"}}"#, &[(Plays(ME, 0), true), (Plays(FOE, 1), true)])]
    #[case::lands_by_a_count(r#"{"AdditionalLandPlays":{"count":{"Count":[{"Type":"Creature"},{"ControlledBy":"You"}]}}}"#, &[(Plays(ME, 2), true), (Plays(FOE, 0), true)])]
    #[case::this_attacks(r#"{"MustAttack":"This"}"#, &[(Attack("Holder"), true), (Attack("Wolf"), false), (Attack("Bear"), false)])]
    #[case::my_creatures_attack(r#"{"MustAttack":{"Each":[{"Type":"Creature"},{"ControlledBy":"You"}]}}"#, &[(Attack("Holder"), true), (Attack("Wolf"), true), (Attack("Bear"), false)])]
    #[case::their_creatures_attack(r#"{"MustAttack":{"Each":[{"Type":"Creature"},{"ControlledBy":"Opponents"}]}}"#, &[(Attack("Holder"), false), (Attack("Wolf"), false), (Attack("Bear"), true)])]
    #[case::all_creatures_attack(r#"{"MustAttack":{"Each":[{"Type":"Creature"}]}}"#, &[(Attack("Holder"), true), (Attack("Wolf"), true), (Attack("Bear"), true)])]
    #[case::this_blocks(r#"{"MustBlock":"This"}"#, &[(Block("Holder"), true), (Block("Wolf"), false)])]
    #[case::all_creatures_block(r#"{"MustBlock":{"Each":[{"Type":"Creature"}]}}"#, &[(Block("Holder"), true), (Block("Wolf"), true), (Block("Bear"), true)])]
    #[case::attacking_is_not_blocking(r#"{"MustAttack":"This"}"#, &[(Block("Holder"), false)])]
    fn a_static_rule_names_the_players_and_objects_its_references_name(
        #[case] rule: &str,
        #[case] probes: &[(Probe, bool)],
    ) {
        let game = game(vec![rule_ability(rule)]);
        for (probe, expected) in probes {
            assert_eq!(holds(&game, *probe), *expected, "{probe:?}");
        }
    }

    #[rstest]
    #[case::life(r#"{"CantGainLife":"EachPlayer"}"#, Life(ME))]
    #[case::draws(r#"{"CantDraw":"EachPlayer"}"#, Draw(FOE))]
    #[case::searches(r#"{"CantSearch":"EachPlayer"}"#, Search(ME))]
    #[case::top(r#"{"RevealTop":"EachPlayer"}"#, Top(FOE))]
    #[case::look(r#"{"LookAtTopAnyTime":"EachPlayer"}"#, Looks(ME))]
    #[case::lands(r#"{"AdditionalLandPlays":{"who":"EachPlayer"}}"#, Plays(FOE, 1))]
    #[case::attack(r#"{"MustAttack":"This"}"#, Attack("Holder"))]
    #[case::block(r#"{"MustBlock":"This"}"#, Block("Holder"))]
    fn a_static_rule_stops_with_its_source(#[case] rule: &str, #[case] probe: Probe) {
        let mut game = game(vec![rule_ability(rule)]);
        assert!(holds(&game, probe));
        let holder = id(&game, "Holder");
        leaves(&mut game, "Holder");
        assert_ne!(game.object(holder).unwrap().zone(), Zone::Battlefield);
        assert!(!holds(&game, probe));
    }

    #[rstest]
    #[case::asked_first_by_a_pass(true)]
    #[case::asked_first_afterwards(false)]
    fn a_rule_names_what_the_layers_make_of_a_permanent_whoever_asks_first(#[case] pass: bool) {
        let not_a_creature =
            ability(r#"{"Static":{"affected":"This","mods":[{"RemoveType":"Creature"}]}}"#);
        let rule = rule_ability(r#"{"MustAttack":{"Each":[{"Type":"Creature"}]}}"#);
        let game = game(vec![rule, not_a_creature]);
        if pass {
            crate::layers::within_a_pass(|| {
                let _ = game.rules();
            });
        }
        assert!(!holds(&game, Attack("Holder")), "it is no creature");
        assert!(holds(&game, Attack("Wolf")));
    }

    #[test]
    fn a_static_rule_with_a_condition_applies_while_it_holds() {
        let rule = ability(r#"{"Rule":{"rule":{"CantGainLife":"You"},"condition":"YourTurn"}}"#);
        let mut game = game(vec![rule]);
        assert!(holds(&game, Life(ME)), "it is the holder's turn");
        game.turn.active = FOE;
        game.rules_cache.reset();
        assert!(!holds(&game, Life(ME)), "it is another seat's turn");
        game.turn.active = ME;
        game.rules_cache.reset();
        assert!(holds(&game, Life(ME)));
    }

    #[test]
    fn a_permanent_that_lost_its_abilities_has_no_rule() {
        let mut game = game(vec![rule_ability(r#"{"CantDraw":"EachPlayer"}"#)]);
        assert!(holds(&game, Draw(ME)));
        let holder = named(&game, "Holder");
        let lost = ContinuousEffect::new(
            EffectId(game.next_effect),
            Selector::Objects(vec![holder]),
            Modification::LoseAbilities,
            Duration::Forever,
            game.next_timestamp,
        );
        apply_event(
            &mut game,
            &Event::EffectCreated {
                effect: lost.into(),
            },
        )
        .unwrap();
        assert!(!holds(&game, Draw(ME)));
    }

    #[test]
    fn a_card_in_a_hand_has_no_rule() {
        let game = state(
            vec![
                vec![holder(vec![rule_ability(r#"{"CantDraw":"EachPlayer"}"#)])],
                vec![],
            ],
            vec![vec![], vec![]],
        );
        assert!(game.rules_possible);
        assert!(!holds(&game, Draw(ME)) && !holds(&game, Draw(FOE)));
    }

    #[rstest]
    #[case::end_of_turn_stays_through_the_turn(Duration::UntilEndOfTurn, (3, ME, Step::End), true)]
    #[case::end_of_turn_waits_for_the_cleanup_event(Duration::UntilEndOfTurn, (4, FOE, Step::Main1), true)]
    #[case::forever(Duration::Forever, (9, FOE, Step::Main2), true)]
    #[case::combat_before_it(Duration::UntilEndOfCombat, (3, ME, Step::Main1), true)]
    #[case::combat_to_its_last_step(Duration::UntilEndOfCombat, (3, ME, Step::EndCombat), true)]
    #[case::combat_after_it(Duration::UntilEndOfCombat, (3, ME, Step::Main2), false)]
    #[case::combat_of_another_turn(Duration::UntilEndOfCombat, (4, FOE, Step::Main1), false)]
    #[case::your_turn_still_going(Duration::UntilYourNextTurn, (3, ME, Step::End), true)]
    #[case::your_turn_when_another_seat_plays(Duration::UntilYourNextTurn, (4, FOE, Step::Main1), true)]
    #[case::your_turn_when_it_comes_again(Duration::UntilYourNextTurn, (5, ME, Step::Upkeep), false)]
    #[case::while_the_source_stays(Duration::WhileSourceOnBattlefield, (3, ME, Step::Main1), true)]
    fn a_rule_of_an_effect_lasts_as_long_as_its_duration(
        #[case] duration: Duration,
        #[case] now: (u32, PlayerId, Step),
        #[case] active: bool,
    ) {
        let mut game = game(Vec::new());
        let rule = effect(&game, Rule::CantGainLife(vec![ME]), duration);
        (game.turn.number, game.turn.active, game.turn.step) = now;
        assert_eq!(rule.is_active(&game), active);
        apply_event(
            &mut game,
            &Event::RuleCreated {
                effect: rule.into(),
            },
        )
        .unwrap();
        assert_eq!(holds(&game, Life(ME)), active);
    }

    #[test]
    fn a_rule_that_lasts_while_its_source_stays_ends_when_it_leaves() {
        let mut game = game(Vec::new());
        let rule = effect(
            &game,
            Rule::CantDraw(vec![ME, FOE]),
            Duration::WhileSourceOnBattlefield,
        );
        apply_event(
            &mut game,
            &Event::RuleCreated {
                effect: rule.into(),
            },
        )
        .unwrap();
        assert!(holds(&game, Draw(FOE)));
        leaves(&mut game, "Holder");
        assert!(!holds(&game, Draw(FOE)));
        let ended = crate::sba::housekeeping(&game);
        assert!(matches!(ended.as_slice(), [Event::RuleExpired { .. }]));
        for event in &ended {
            apply_event(&mut game, event).unwrap();
        }
        assert_eq!(game.rule_effects(), []);
    }

    #[test]
    fn a_rule_that_names_objects_is_spent_when_they_are_gone() {
        let mut game = game(Vec::new());
        let wolf = named(&game, "Wolf");
        put_in_force(&mut game, Rule::MustAttack(vec![wolf]));
        assert!(holds(&game, Attack("Wolf")));
        leaves(&mut game, "Wolf");
        assert!(!holds(&game, Attack("Wolf")));
        assert!(
            game.rule_effects()
                .iter()
                .all(|rule| !rule.is_active(&game))
        );
    }

    /// Moves `object` through each zone in turn, from the zone it is in; the object it is then is a new one.
    fn moved_through(game: &mut GameState, object: ObjectId, zones: &[Zone]) -> ObjectRef {
        for to in zones {
            let from = game.object(object).unwrap().zone();
            let event = Event::ZoneChanged {
                object,
                from,
                to: *to,
                cause: ZoneCause::Exiled,
            };
            apply_event(game, &event).unwrap();
        }
        game.object(object).unwrap().reference()
    }

    /// Exiles the permanent `name`.
    fn exiled(game: &mut GameState, name: &str) -> ObjectRef {
        let object = id(game, name);
        moved_through(game, object, &[Zone::Exile])
    }

    fn permission(only: Option<Vec<ObjectRef>>, play: bool) -> Rule {
        Rule::MayCast {
            rather: None,
            who: vec![ME],
            what: mtg_cards::refs::Selector::default(),
            from: Some(ZoneKind::Exile),
            free: false,
            flash: false,
            only,
            play,
            once: false,
            any_turn: false,
            additional: None,
            spend_as: SpendAs::Normal,
            when: None,
            any_cast: false,
            riders: Vec::new(),
            limit: None,
        }
    }

    #[rstest]
    #[case::the_card_named(0, ME, true)]
    #[case::another_player(0, FOE, false)]
    #[case::the_other_card(1, ME, false)]
    fn a_permission_to_play_covers_the_exiled_cards_it_names_and_no_other(
        #[case] card: usize,
        #[case] player: PlayerId,
        #[case] covered: bool,
    ) {
        let mut game = game(Vec::new());
        let named = [exiled(&mut game, "Wolf"), exiled(&mut game, "Bear")];
        put_in_force(&mut game, permission(Some(vec![named[0]]), true));
        let [permission] = cast_permissions(&game) else {
            panic!("one permission");
        };
        let object = game.object(named[card].id).unwrap();
        assert_eq!(permission.covers(&game, player, object), covered);
        assert_eq!(permission.plays(&game, player, object), covered);
    }

    #[rstest]
    #[case::while_it_holds(Condition::YourTurn, true)]
    #[case::while_it_fails(Condition::Not(Box::new(Condition::YourTurn)), false)]
    fn a_permission_with_a_condition_covers_only_while_it_holds(
        #[case] when: Condition,
        #[case] covered: bool,
    ) {
        let mut game = game(Vec::new());
        let wolf = exiled(&mut game, "Wolf");
        let mut rule = permission(Some(vec![wolf]), false);
        if let Rule::MayCast { when: slot, .. } = &mut rule {
            *slot = Some(Box::new(when));
        }
        put_in_force(&mut game, rule);
        let [permission] = cast_permissions(&game) else {
            panic!("one permission");
        };
        let mine = game.turn().active() == permission.controller;
        let object = game.object(wolf.id).unwrap();
        assert_eq!(permission.covers(&game, ME, object), covered == mine);
    }

    #[test]
    fn a_permission_without_the_play_covers_a_cast_and_no_land_play() {
        let mut game = game(Vec::new());
        let wolf = exiled(&mut game, "Wolf");
        put_in_force(&mut game, permission(Some(vec![wolf]), false));
        let [permission] = cast_permissions(&game) else {
            panic!("one permission");
        };
        let object = game.object(wolf.id).unwrap();
        assert!(permission.covers(&game, ME, object));
        assert!(!permission.plays(&game, ME, object));
    }

    #[test]
    fn a_card_that_left_exile_and_came_back_is_a_new_object_the_permission_does_not_cover() {
        let mut game = game(Vec::new());
        let wolf = exiled(&mut game, "Wolf");
        let bear = exiled(&mut game, "Bear");
        put_in_force(&mut game, permission(Some(vec![wolf, bear]), true));
        let back = moved_through(&mut game, wolf.id, &[Zone::Graveyard(ME), Zone::Exile]);
        assert_ne!(back.counter, wolf.counter);
        let [permission] = cast_permissions(&game) else {
            panic!("one permission while a card it names is where it was");
        };
        assert!(!permission.covers(&game, ME, game.object(back.id).unwrap()));
        assert!(permission.covers(&game, ME, game.object(bear.id).unwrap()));
        moved_through(&mut game, bear.id, &[Zone::Graveyard(FOE)]);
        assert!(
            cast_permissions(&game).is_empty(),
            "every card it names is gone"
        );
        assert!(
            game.rule_effects()
                .iter()
                .all(|rule| !rule.is_active(&game))
        );
    }

    #[rstest]
    #[case::no_card(Some(Vec::new()), true)]
    #[case::a_card(Some(vec![ObjectRef { id: ObjectId(0), counter: 0 }]), false)]
    #[case::any_card(None, false)]
    fn a_permission_that_names_no_card_begins_nothing(
        #[case] only: Option<Vec<ObjectRef>>,
        #[case] nothing: bool,
    ) {
        assert_eq!(names_nothing(&permission(only, true)), nothing);
    }

    #[test]
    fn two_rules_of_one_kind_name_whoever_either_names_and_each_ends_alone() {
        let mut game = game(vec![rule_ability(r#"{"CantGainLife":"You"}"#)]);
        let mut fresh = effect(
            &game,
            Rule::CantGainLife(vec![FOE]),
            Duration::UntilEndOfTurn,
        );
        fresh.turn = game.turn().number();
        apply_event(
            &mut game,
            &Event::RuleCreated {
                effect: fresh.clone().into(),
            },
        )
        .unwrap();
        assert!(holds(&game, Life(ME)) && holds(&game, Life(FOE)));
        apply_event(&mut game, &Event::RuleExpired { id: fresh.id }).unwrap();
        assert!(holds(&game, Life(ME)) && !holds(&game, Life(FOE)));
        leaves(&mut game, "Holder");
        assert!(!holds(&game, Life(ME)));
    }

    #[test]
    fn the_same_rule_twice_is_one_rule() {
        let mut game = game(vec![rule_ability(r#"{"CantDraw":"You"}"#)]);
        put_in_force(&mut game, Rule::CantDraw(vec![ME]));
        put_in_force(&mut game, Rule::CantDraw(vec![ME]));
        assert!(holds(&game, Draw(ME)) && !holds(&game, Draw(FOE)));
        let ids: Vec<EffectId> = game.rule_effects().iter().map(|rule| rule.id).collect();
        for id in ids {
            apply_event(&mut game, &Event::RuleExpired { id }).unwrap();
        }
        assert!(holds(&game, Draw(ME)), "the static rule is still in force");
    }

    #[rstest]
    #[case::in_the_order_listed(false)]
    #[case::in_the_reverse_order(true)]
    fn the_order_rules_began_in_changes_nothing(#[case] reversed: bool) {
        let mut game = game(vec![rule_ability(r#"{"CantSearch":"You"}"#)]);
        let wolf = named(&game, "Wolf");
        let mut rules = vec![
            Rule::CantDraw(vec![FOE]),
            Rule::MustBlock(vec![wolf]),
            Rule::RevealTop(vec![ME, FOE]),
        ];
        if reversed {
            rules.reverse();
        }
        for rule in rules {
            put_in_force(&mut game, rule);
        }
        let probes = [
            Search(ME),
            Search(FOE),
            Draw(ME),
            Draw(FOE),
            Block("Wolf"),
            Block("Bear"),
            Top(ME),
            Top(FOE),
        ];
        let seen: Vec<bool> = probes.iter().map(|probe| holds(&game, *probe)).collect();
        assert_eq!(
            seen,
            [true, false, false, true, true, false, true, true],
            "the same rules in force whichever began first"
        );
    }

    #[rstest]
    #[case::creatures_that_exist(r#"{"MustAttack":{"Each":[{"Type":"Creature"}]}}"#, false)]
    #[case::no_such_creature(r#"{"MustAttack":{"Each":[{"Type":"Planeswalker"}]}}"#, true)]
    #[case::no_spell_on_the_stack(
        r#"{"CantBeCountered":{"Each":[{"Type":"Creature"},"Spell"]}}"#,
        true
    )]
    #[case::players(r#"{"RevealTop":"Opponents"}"#, false)]
    fn a_rule_that_names_nothing_is_not_begun(#[case] rule: &str, #[case] nothing: bool) {
        let game = game(Vec::new());
        let scope = Scope::announcing(&game, ME, named(&game, "Holder"));
        let wanted: GameRule = serde_json::from_str(rule).unwrap();
        assert_eq!(
            names_nothing(&lower_rule(&scope, &wanted).unwrap()),
            nothing
        );
    }

    #[rstest]
    #[case::a_commander(r#""CanBeCommander""#, "Rule.CanBeCommander")]
    fn a_rule_the_engine_does_not_play_refuses_by_its_name(
        #[case] rule: &str,
        #[case] name: &'static str,
    ) {
        let game = game(Vec::new());
        let scope = Scope::announcing(&game, ME, named(&game, "Holder"));
        let wanted: GameRule = serde_json::from_str(rule).unwrap();
        assert_eq!(
            lower_rule(&scope, &wanted).err(),
            Some(ResolveError::Unsupported(name))
        );
    }

    #[test]
    fn a_rule_that_triggers_again_holds_a_pattern_and_the_player_whose_permanents_it_is_about() {
        let cause = r#"{"ZoneChange":{"what":[{"Type":"Creature"}],"to":"Battlefield"}}"#;
        let rule = format!(r#"{{"TriggerAgain":{{"cause":{cause}}}}}"#);
        let game = game(vec![rule_ability(&rule)]);
        let again = triggers_again(&game);
        assert_eq!(again.len(), 1);
        assert_eq!(again[0].controller, ME);
        assert_eq!(again[0].source, named(&game, "Holder"));
        assert_eq!(
            again[0].cause,
            Some(serde_json::from_str::<TriggerPattern>(cause).unwrap())
        );
    }

    #[test]
    fn the_top_of_a_revealed_library_is_shown_to_every_seat_and_nothing_below_it() {
        let mut game = game(vec![rule_ability(r#"{"RevealTop":"You"}"#)]);
        let library = game.zone(Zone::Library(ME)).to_vec();
        let (top, second) = (library[library.len() - 1], library[library.len() - 2]);
        assert_eq!(game.revealed_top(ME), Some(top));
        assert_eq!(game.revealed_top(FOE), None);
        for viewer in [ME, FOE] {
            assert!(game.is_shown_to(viewer, top));
            assert!(!game.is_shown_to(viewer, second));
        }
        // Drawing the card shows the next one; the drawn card is in a hand, which only its owner sees.
        let drawn = Event::CardDrawn {
            player: ME,
            object: top,
        };
        apply_event(&mut game, &drawn).unwrap();
        assert_eq!(game.revealed_top(ME), Some(second));
        assert!(game.is_shown_to(FOE, second) && !game.is_shown_to(FOE, top));
    }

    /// A table of `seats` players: seat 0 controls the holder with the rules, a Forest sits in its hand and in its
    /// graveyard, and every seat has a library of five creatures.
    fn table(seats: usize, rules: Vec<Ability>) -> GameState {
        let forest = || {
            Arc::new(CardDefinition::basic_land(Some(
                mtg_core::color::Color::Green,
            )))
        };
        let mut battlefields = vec![vec![holder(rules)]];
        battlefields.extend((1..seats).map(|_| Vec::new()));
        let mut hands = vec![vec![forest(), forest()]];
        hands.extend((1..seats).map(|_| Vec::new()));
        let mut setup = crate::fixtures::setup(hands, battlefields);
        setup.players[0].graveyard = vec![forest()];
        match GameState::from_setup(&setup) {
            Ok(state) => state,
            Err(error) => panic!("the setup is valid: {error}"),
        }
    }

    #[rstest]
    #[case::you("You", 1)]
    #[case::each_player("EachPlayer", 0)]
    #[case::opponents("Opponents", 0)]
    fn rules_about_players_reach_each_seat_of_a_table_of_two_to_four(
        #[values(2, 3, 4)] seats: usize,
        #[case] who: &str,
        #[case] fixed: usize,
    ) {
        let reached = match who {
            "You" => fixed,
            "Opponents" => seats - 1,
            _ => seats,
        };
        let look = rule_ability(&format!(r#"{{"LookAtTopAnyTime":"{who}"}}"#));
        let lands = rule_ability(&format!(
            r#"{{"AdditionalLandPlays":{{"who":"{who}","count":2}}}}"#
        ));
        let game = table(seats, vec![look, lands]);
        let seats = (0..seats).map(|n| PlayerId(u64::try_from(n).unwrap()));
        assert_eq!(
            seats
                .clone()
                .filter(|seat| looks_at_top(&game, *seat))
                .count(),
            reached
        );
        assert_eq!(
            seats.map(|seat| extra_land_plays(&game, seat)).sum::<u32>(),
            2 * u32::try_from(reached).unwrap()
        );
    }

    #[test]
    fn two_sources_of_extra_land_plays_add_up_and_each_ends_alone() {
        let one = || rule_ability(r#"{"AdditionalLandPlays":{}}"#);
        let mut game = game(vec![one(), one()]);
        assert_eq!(extra_land_plays(&game, ME), 2);
        // A second permanent that has the rule joins the first: the count follows the sources in play.
        let wolf = id(&game, "Wolf");
        let effect = effect(
            &game,
            Rule::AdditionalLandPlays(vec![(ME, 3)]),
            Duration::Forever,
        );
        apply_event(
            &mut game,
            &Event::RuleCreated {
                effect: effect.into(),
            },
        )
        .unwrap();
        assert_eq!(extra_land_plays(&game, ME), 5);
        assert_eq!(extra_land_plays(&game, FOE), 0);
        leaves(&mut game, "Holder");
        assert_eq!(
            extra_land_plays(&game, ME),
            3,
            "the effect outlasts the holder"
        );
        assert!(game.object(wolf).is_some());
    }

    #[test]
    fn extra_land_plays_let_the_active_player_play_more_lands_in_a_turn() {
        let rules = vec![rule_ability(r#"{"AdditionalLandPlays":{}}"#)];
        let plain = table(2, Vec::new());
        let extra = table(2, rules);
        let playable =
            |game: &GameState| crate::priority::priority_options(game, ME).playable_lands;
        let play = |game: &mut GameState| {
            let land = playable(game)[0];
            let event = Event::LandPlayed {
                player: ME,
                object: land,
                face: None,
                through: None,
            };
            apply_event(game, &event).unwrap();
        };
        let (mut plain, mut extra) = (plain, extra);
        assert_eq!(playable(&plain).len(), 2);
        play(&mut plain);
        play(&mut extra);
        assert_eq!(playable(&plain), Vec::<ObjectId>::new(), "one land a turn");
        assert_eq!(playable(&extra).len(), 1, "one more with the rule");
        play(&mut extra);
        assert_eq!(playable(&extra), Vec::<ObjectId>::new());
        extra.turn.lands_played = 0;
        assert_eq!(playable(&extra).len(), 0, "the hand is empty");
    }

    #[test]
    fn the_top_card_is_shown_to_its_owner_alone_while_a_rule_lets_them_look() {
        let mut game = game(vec![rule_ability(r#"{"LookAtTopAnyTime":"You"}"#)]);
        let library = game.zone(Zone::Library(ME)).to_vec();
        let (top, second) = (library[library.len() - 1], library[library.len() - 2]);
        assert!(game.is_shown_to(ME, top));
        assert!(!game.is_shown_to(FOE, top), "an opponent does not see it");
        assert!(!game.is_shown_to(ME, second), "nothing below the top");
        assert_eq!(
            game.revealed_top(ME),
            None,
            "it is not revealed to the table"
        );
        let drawn = Event::CardDrawn {
            player: ME,
            object: top,
        };
        apply_event(&mut game, &drawn).unwrap();
        assert!(game.is_shown_to(ME, second), "the next card is the top");
        leaves(&mut game, "Holder");
        assert!(
            !game.is_shown_to(ME, second),
            "the rule ended with its source"
        );
    }

    #[test]
    fn a_land_in_the_graveyard_is_played_under_a_permission_to_play_lands_from_there() {
        let permission = r#"{"MayCast":{"what":[{"Type":"Land"}],"from":"Graveyard","play":true}}"#;
        let playable =
            |game: &GameState| crate::priority::priority_options(game, ME).playable_lands;
        let graveyard = |game: &GameState| game.zone(Zone::Graveyard(ME)).to_vec();
        let mut game = table(2, vec![rule_ability(permission)]);
        let card = graveyard(&game)[0];
        assert!(playable(&game).contains(&card));
        let event = Event::LandPlayed {
            player: ME,
            object: card,
            face: None,
            through: None,
        };
        apply_event(&mut game, &event).unwrap();
        assert_eq!(game.object(card).unwrap().zone(), Zone::Battlefield);
        assert_eq!(graveyard(&game), Vec::<ObjectId>::new());
        let without = table(2, Vec::new());
        assert!(!playable(&without).contains(&graveyard(&without)[0]));
        // The permission does not reach a graveyard of another seat.
        assert_eq!(
            crate::priority::priority_options(&game, FOE).playable_lands,
            Vec::<ObjectId>::new()
        );
    }

    /// Each seat has a Forest in hand and in the graveyard and a library of two.
    #[rstest]
    #[case::hand("Hand", r#"{"Type":"Land"},{"OwnedBy":"Opponents"}"#, true)]
    #[case::graveyard("Graveyard", r#"{"Type":"Land"},{"OwnedBy":"Opponents"}"#, true)]
    #[case::top_card("Library", r#""TopOfLibrary",{"OwnedBy":"Opponents"}"#, true)]
    #[case::hand_of_no_owner("Hand", r#"{"Type":"Land"}"#, false)]
    #[case::graveyard_of_no_owner("Graveyard", r#"{"Type":"Land"}"#, false)]
    #[case::top_card_of_no_owner("Library", r#""TopOfLibrary""#, false)]
    fn cle3_a_land_of_another_player_is_played_where_the_permission_names_the_owner(
        #[values(2, 3, 4)] seats: usize,
        #[case] from: &str,
        #[case] what: &str,
        #[case] open: bool,
    ) {
        let forest = || {
            Arc::new(CardDefinition::basic_land(Some(
                mtg_core::color::Color::Green,
            )))
        };
        let permission =
            format!(r#"{{"MayCast":{{"what":[{what}],"from":"{from}","play":true}}}}"#);
        let mut battlefields = vec![vec![holder(vec![rule_ability(&permission)])]];
        battlefields.extend((1..seats).map(|_| Vec::new()));
        let hands = (0..seats).map(|_| vec![forest()]).collect();
        let mut setup = crate::fixtures::setup(hands, battlefields);
        for player in &mut setup.players {
            player.graveyard = vec![forest()];
            player.library = vec![forest(), forest()];
        }
        let game = GameState::from_setup(&setup).unwrap();
        let playable = crate::priority::priority_options(&game, ME).playable_lands;
        for seat in game.players().iter().map(crate::player::Player::id).skip(1) {
            let zone = match from {
                "Hand" => Zone::Hand(seat),
                "Graveyard" => Zone::Graveyard(seat),
                _ => Zone::Library(seat),
            };
            let cards = game.zone(zone);
            let card = *cards.last().unwrap();
            assert_eq!(playable.contains(&card), open);
            assert!(
                cards.iter().all(|id| *id == card || !playable.contains(id)),
                "only the top card of a library"
            );
            if !open {
                continue;
            }
            let mut game = game.clone();
            let event = Event::LandPlayed {
                player: ME,
                object: card,
                face: None,
                through: None,
            };
            apply_event(&mut game, &event).unwrap();
            let land = game.object(card).unwrap();
            assert_eq!((land.zone(), land.owner()), (Zone::Battlefield, seat));
            assert_eq!(crate::characteristics::controller_of(&game, card), Some(ME));
        }
    }

    #[test]
    fn a_game_whose_cards_change_no_rule_gathers_nothing() {
        let game = game(Vec::new());
        assert!(!game.rules_possible && game.rule_effects().is_empty());
        assert!(std::ptr::eq(game.rules(), &raw const NONE));
    }

    #[test]
    fn a_clone_gathers_its_own_rules() {
        let mut game = game(vec![rule_ability(r#"{"CantDraw":"You"}"#)]);
        assert!(holds(&game, Draw(ME)));
        let copy = game.clone();
        leaves(&mut game, "Holder");
        assert!(!holds(&game, Draw(ME)));
        assert!(holds(&copy, Draw(ME)), "the copy still has the holder");
    }

    /// Seat 0 controls the holder with the grant; the top card of seat 0's library is exiled face down sealed by `by`
    /// (the holder, or another permanent when `by_holder` is false); returns the card.
    fn sealed(game: &mut GameState, by_holder: bool) -> ObjectId {
        let by = if by_holder {
            game.zone(Zone::Battlefield)[0]
        } else {
            game.zone(Zone::Hand(ME))[0]
        };
        let by = game.object(by).unwrap().reference();
        let card = *game.zone(Zone::Library(ME)).last().unwrap();
        let seal = Event::ZoneChanged {
            object: card,
            from: Zone::Library(ME),
            to: Zone::Exile,
            cause: ZoneCause::Sealed { by },
        };
        apply_event(game, &seal).unwrap();
        card
    }

    #[rstest]
    #[case::no_grant(None, true, &[])]
    #[case::you_look_at_what_it_exiled(Some("{}"), true, &[0])]
    #[case::not_at_what_another_exiled(Some("{}"), false, &[])]
    #[case::each_player(Some(r#"{"who":"EachPlayer"}"#), true, &[0, 1, 2, 3])]
    #[case::opponents(Some(r#"{"who":"Opponents"}"#), true, &[1, 2, 3])]
    fn a_sealed_card_is_looked_at_only_through_a_grant_kept_after_the_grant_ends(
        #[values(2, 3, 4)] seats: usize,
        #[case] grant: Option<&str>,
        #[case] by_holder: bool,
        #[case] lookers: &[usize],
    ) {
        let rules = grant
            .map(|who| {
                let mut rule: serde_json::Value = serde_json::from_str(who).unwrap();
                rule["what"] = serde_json::json!([{"ExiledWith": "This"}]);
                rule_ability(&format!(r#"{{"LookAtExiled":{rule}}}"#))
            })
            .into_iter()
            .collect();
        let mut game = table(seats, rules);
        let card = sealed(&mut game, by_holder);
        let sees = |game: &GameState| -> Vec<usize> {
            (0..seats)
                .filter(|seat| game.may_look_at(PlayerId::from_index(*seat), card))
                .collect()
        };
        let expected: Vec<usize> = lookers
            .iter()
            .copied()
            .filter(|seat| *seat < seats)
            .collect();
        assert_eq!(sees(&game), expected);
        // The holder leaves: whoever the grant let look keeps looking while the card stays in exile.
        leaves(&mut game, "Holder");
        assert_eq!(sees(&game), expected);
    }
}
