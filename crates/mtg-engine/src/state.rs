//! The complete game state; only [`apply_event`](crate::fold::apply_event) mutates it.

use std::collections::{BTreeMap, BTreeSet};
use std::hash::{Hash, Hasher};
use std::sync::Arc;

use mtg_core::card::Subtype;
use mtg_core::house::HouseRules;
use mtg_core::ids::{ObjectId, PlayerId};
use serde::{Deserialize, Serialize};

use mtg_cards::ability::Limit;
use mtg_cards::value::TallyEvent;

use crate::abilities::AbilitySource;
use crate::combat::CombatState;
use crate::effects::ContinuousEffect;
use crate::format::{FormatRules, RuleSet};
use crate::hash::stable_hash;
use crate::layers::LayersCache;
use crate::object::{GameObject, ObjectRef};
use crate::player::Player;
use crate::priority::PriorityState;
use crate::resolve::Resolving;
use crate::rules::{RuleEffect, RulesCache};
use crate::triggers::{Delayed, PendingTrigger};
use crate::turn::{ExtraTurn, TurnState};
use crate::zones::{Zone, Zones};

/// How the game ended.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
pub enum GameResult {
    /// One player is left standing.
    Winner(PlayerId),
    /// Everyone lost at once (or no one is left).
    Draw,
    /// The players of one team are the only ones left (CR 104.2a, CR 808.6): the team, counted from 0, wins.
    Team(u32),
}

/// The coarse phase of the whole game.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
pub enum Stage {
    /// Nothing has happened yet; the first player and shuffles come next.
    PreGame,
    /// Players are choosing opening hands.
    Mulligan,
    /// Turns are being played.
    Turns,
    /// The game has ended.
    Finished,
}

/// What the cards of a game can do that the engine looks for only when they can, so a game of plain cards pays nothing
/// for it; derived from the setup and the tokens made.
// Independent facts the setup and the folds note by name, not the states of one machine.
#[allow(clippy::struct_excessive_bools)]
#[derive(Debug, Clone, Copy, Default)]
pub(crate) struct Possible {
    /// Some card has an ability that works from a zone other than the battlefield.
    pub(crate) elsewhere: bool,
    /// Some card has an activated ability that players other than its controller may activate.
    pub(crate) others_activate: bool,
    /// Some card has a state trigger or gives one.
    pub(crate) states: bool,
    /// A +1/+1, -1/-1 or keyword counter has been on a permanent, so the layers work out its power, toughness and keywords
    /// (CR 613.4c, 122.1b).
    pub(crate) counters: bool,
    /// A permanent has been suspected, so the layers give it menace (CR 701.60c).
    pub(crate) suspected: bool,
    /// Some card is an Aura, an Equipment or a Fortification, or a permanent starts attached.
    pub(crate) attachments: bool,
    /// Some card has a replacement effect, printed, given or added by a keyword, or a token made has one.
    pub(crate) replacements: bool,
    /// Some card is legendary.
    pub(crate) legends: bool,
    /// Some card has a static ability that reads a mana pool ("for each unspent green mana you have"), so the layers
    /// are worked out again as mana is added, spent or emptied.
    pub(crate) pools: bool,
    /// A copy effect was made that ends with what another object does (it comes off, untaps or leaves).
    pub(crate) ends_copies: bool,
    /// Some card has a static ability that gives a supertype ("enchanted permanent is legendary").
    pub(crate) supertypes: bool,
    /// Some card has a static ability that sets who controls a permanent ("you control enchanted creature"), so a
    /// creature in combat may change sides as the ability comes or goes.
    pub(crate) controls: bool,
    /// None of them, nor an effect that does the same, worked when the creatures in combat were last asked who controls
    /// them (`control_watch`).
    pub(crate) controls_quiet: bool,
    /// Some card or token made has a cost modifier, so the cost of a spell is worked out against the permanents.
    pub(crate) costs: bool,
    /// Some card has a static ability that changes the types, colors or abilities of permanents, so a permanent may enter
    /// as something else than its card (CR 614.12).
    pub(crate) mp6_changes: bool,
    /// Some card has a static ability that gives permanents an effect about their own entering ("Commander creatures you own
    /// have \"This creature enters with ...\""), which works as they enter (CR 614.12).
    pub(crate) clread27_grants: bool,
    /// Some card has daybound or nightbound, so the day and night are watched.
    pub(crate) day_night: bool,
    /// Some card has ascend, so the city's blessing is watched.
    pub(crate) ascend: bool,
    /// Some card has storied, so the enduring story is watched.
    pub(crate) storied: bool,
    /// Some card has start your engines!, so the speed it starts is watched.
    pub(crate) engines: bool,
    /// Some card, token or player has protection or an effect that gives it, so damage is checked against it.
    pub(crate) protection: bool,
    /// A card has been exiled until a permanent leaves the battlefield, so the cards waiting in exile are watched.
    pub(crate) linked_exile: bool,
    /// Two creatures have been paired (soulbond), so the pairs are watched.
    pub(crate) pairs: bool,
    /// Some card asks for the counters put this turn on what it names ("each creature you put a counter on this turn"), so
    /// the turn's log keeps them with the permanent as it was.
    pub(crate) counter_log: bool,
    /// Some card reads the order of a graveyard, so an owner orders cards put there together (`ce8_graves`).
    pub(crate) ce8_graves: bool,
    /// Some card changes the color words in the text of spells, so a card being cast is read with them changed.
    pub(crate) cls2_spell_words: bool,
    /// Some card has a line played by hand that waits for an event, so the events are looked through for it.
    pub(crate) by_hand: bool,
    /// Some card or token made keeps a permanent a copy of another object (`copies::r707_static`).
    pub(crate) keeps_copies: bool,
    /// Some card has space sculptor, so the sectors are watched (`p170a_sectors`).
    pub(crate) sectors: bool,
}

/// A kind of event the game counts in a turn: for each player ("your second card each turn") or for each object
/// ("becomes the target for the first time each turn").
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub(crate) enum Tally {
    /// An investigation (CR 701.16a).
    L31aInvestigated,
    /// A waterbend cost paid (Avatar).
    Waterbent,
    /// An earthbend done (Avatar).
    Earthbent,
    /// A firebending ability resolved (Avatar).
    Firebent,
    /// An airbend done (Avatar).
    Airbent,
    /// A die rolled (CR 706).
    R5508DiceRolled,
    /// A die rolled with this result (CR 706.2), counted for the player who rolled it.
    R6402Rolled(u32),
    /// A die's result changed through a permanent's rule (counted for the permanent: "Do this only once each turn").
    R6402Changed,
    /// Dice rerolled through a permanent's rule (counted for the permanent: "Once each turn").
    R706Rerolled,
    /// A card drawn.
    Drawn,
    /// A venture into the dungeon (counted for the player).
    R377Ventured,
    /// A card drawn (counted for the card as it lies in the hand it was drawn into).
    Dk26Drawn,
    /// The number of the draw of the turn a card was drawn by, for its owner (counted for the card as it lies in the hand
    /// it was drawn into): the card is the last one drawn while it equals the owner's `Drawn`.
    R5500DrawnNth,
    /// A card drawn by the active player in the draw step under way (cleared as each draw step begins).
    C6BlkDrawStepDrawn,
    /// A time the player would draw a card, the draw kept or replaced (counted for the player).
    R109WouldDraw,
    /// A spell cast.
    Cast,
    /// An instant or sorcery spell cast (counted for the player).
    CastInstantOrSorcery,
    /// A noncreature spell cast (counted for the player).
    C10AnyNoncreatureCast,
    /// A creature spell cast (counted for the player).
    C11aCreatureCast,
    /// An artifact spell cast (counted for the player).
    C11aArtifactCast,
    /// A spell cast through a permission that works once each turn (counted for the permission's source).
    C11bOnceUsed(u64),
    /// A creature exerted (counted for the object, and for the player who exerted it).
    W11aExerted,
    /// Life gained, once for each event.
    Gained,
    /// An object declared as an attacker (counted for the object).
    Attacked,
    /// An object chosen as a target of a spell or ability (counted for the object, and for the controller of what targets it).
    Targeted,
    /// An object dealt damage, once for each event (counted for the object).
    Damaged,
    /// A source that dealt combat damage to a player, once for each event (counted for the source).
    R6018HitPlayer,
    /// A card put into a graveyard by a discard (counted for the card as it lies there, and for the player who discarded
    /// it, once for each discard).
    Discarded,
    /// A permanent put into a graveyard from the battlefield (counted for its owner, gravestorm).
    Graved,
    /// A card put into a graveyard by a mill (counted for the card as it lies there: "a card that was milled this turn").
    W13bMilled,
    /// A creature put into a graveyard from the battlefield, a token too (counted for its owner).
    Died,
    /// A nontoken creature put into a graveyard from the battlefield (counted for its owner).
    DiedNontoken,
    /// A creature put into a graveyard from the battlefield, a token too (counted for the player who controlled it as it died).
    DiedUnder,
    /// A nontoken creature put into a graveyard from the battlefield (counted for the player who controlled it as it died).
    DiedNontokenUnder,
    /// A Phyrexian put into a graveyard from the battlefield (counted for the player who controlled it as it died).
    W14bPhyrexianDiedUnder,
    /// A card that left a graveyard for any zone (counted for its owner).
    W21aLeftGraveyard,
    /// A creature card that left a graveyard for any zone (counted for its owner).
    R6100CreatureCardLeftGraveyard,
    /// A creature put into exile from the battlefield (counted for the player who controlled it as it left).
    R6100CreatureExiledUnder,
    /// A land its controller tapped for mana: a mana ability of the land with the tap in its cost (counted for the player
    /// who activated it).
    R6401LandTappedForMana,
    /// A permanent that left the battlefield for any zone (counted for the player who controlled it as it left).
    PermanentsLeftUnder,
    /// A nonland permanent that left the battlefield for any zone (counted for the player who controlled it as it left).
    NonlandLeft,
    /// A creature that left the battlefield for any zone (counted for the player who controlled it as it left).
    CreaturesLeftUnder,
    /// A spell cast with warp (counted for its caster).
    Warped,
    /// A card put into a graveyard from the battlefield (counted for the card as it lies there).
    W21aGraved,
    /// An object that moved into the zone it lies in from a zone of the kind (counted for the object as it lies there).
    ArrivedFrom(mtg_cards::refs::ZoneKind),
    /// A creature declared as an attacker (counted for its controller, once for each creature).
    Attackers,
    /// A Vehicle that became crewed (counted for the object).
    Crewed,
    /// A Mount that became saddled (counted for the object).
    Saddled,
    /// A permanent that became tapped (counted for the object).
    E16aTapped,
    /// Damage dealt to a player after prevention (counted for the player, by the amount).
    Hurt,
    /// Combat damage dealt to a player after prevention (counted for the player, by the amount).
    E16aCombatHurt,
    /// Noncombat damage dealt to a player after prevention (counted for the player, by the amount).
    E16aNoncombatHurt,
    /// A permanent put onto the battlefield, from any zone or made as a token (counted for the permanent).
    Entered,
    /// Life lost, by damage that causes it, by a loss and by a payment (counted for the player, by the amount).
    Lost,
    /// A time life was lost, once for each loss, payment or damage that causes one (counted for the player).
    Losses,
    /// A card cycled (counted for the player).
    Cycled,
    /// A surveil (counted for the player).
    Surveilled,
    /// An Attraction visited (counted for the player who rolled, CR 701.52a).
    AttractionsVisited,
    /// A scry (counted for the player).
    Scried,
    /// A search of the player's own library (counted for the player).
    OwnLibrarySearched,
    /// A permanent sacrificed (counted for the player who controlled it).
    Sacrificed,
    /// A permanent card put into a graveyard from anywhere (counted for its owner).
    Descended,
    /// A card put into a graveyard from anywhere, a token excepted (counted for its owner).
    /// A card the player owns put into exile (`TurnTally::CardsExiled`).
    R287Exiled,
    /// A permanent put into the player's hand from the battlefield (`TurnTally::PermanentsToHand`).
    R287ToHand,
    /// A card put into the player's graveyard from anywhere but the battlefield (`TurnTally::CardsGravedNotFromBattlefield`).
    R287GravedElsewhere,
    /// A card put into the player's graveyard from the zone (`TurnTally::CardsGravedFrom`).
    Cle3GravedFrom(mtg_cards::refs::ZoneKind),
    /// A card the player played from exile, cast or as a land (`TurnTally::PlayedFromExile`).
    R287PlayedFromExile,
    /// A land the player played or a spell they cast from anywhere other than their hand (`TurnTally::PlayedNotFromHand`).
    R5522PlayedNotFromHand,
    /// Energy counters removed from the player, by the number (`TurnTally::EnergyPaidOrLost`).
    R5522EnergyLost,
    /// Oil counters removed from a permanent, by the number, counted for its controller (`TurnTally::OilCountersRemovedUnder`).
    R5522OilRemoved,
    /// A permanent that entered the battlefield face down, counted for its controller (`TurnTally::EnteredFaceDownUnder`).
    R5522EnteredFaceDown,
    /// A permanent turned face up, counted for the player who turned it (`TurnTally::TurnedFaceUp`).
    R5522TurnedFaceUp,
    G10cCardsGraved,
    /// A creature card put into a graveyard from anywhere, a token excepted (counted for its owner).
    G10cCreatureCardsGraved,
    /// A crime committed (CR 700.13), once for each spell or ability (counted for the player who committed it).
    G10cCrimes,
    /// A dilemma faced: the modes of a spell or ability chosen (counted for the player who chose them).
    R116Dilemmas,
    /// A token created (counted for the player who controls it).
    Tokens,
    /// A kind of counter put on a permanent or a card in exile, once for each event (counted for the object).
    Countered,
    /// Life gained, by the amount (counted for the player).
    GainedTotal,
    /// A land played from a hand or another zone (counted for the player).
    LandsPlayed,
    /// Mana spent to cast spells, by the amount (counted for the player; expend, CR 701.59).
    W9aSpellMana,
    /// Players made to guess or to group into piles (counted for the spell or ability that did).
    R112Grouped,
    /// The spell was the first its caster cast this game (counted for the spell and its caster; CR 601.2i).
    R117FirstOfGame,
}

/// The events counted in the turn so far.
#[derive(Debug, Clone, Default)]
pub(crate) struct Tallies {
    /// How many events of each kind each player has had.
    pub(crate) players: BTreeMap<(PlayerId, Tally), u32>,
    /// How many events of each kind each object has had, by the player who caused them where that matters (the
    /// controller of what targets it; `None` counts them all). An object that changed zones is a new one.
    pub(crate) objects: BTreeMap<(ObjectRef, Option<PlayerId>, Tally), u32>,
    /// The creatures that dealt combat damage to a player, in the order they did.
    pub(crate) hits: Vec<CombatHit>,
    /// The monarch as the turn began (CR 724): who held the designation before anything in the turn changed it.
    pub(crate) monarch_began: Option<PlayerId>,
    /// The creatures tapped to crew or saddle a permanent, as (permanent, saddled, creature).
    pub(crate) crews: BTreeSet<(ObjectRef, bool, ObjectRef)>,
    /// The objects that dealt damage to an object this turn, as (the object damaged, the source of the damage).
    pub(crate) damaged_by: BTreeSet<(ObjectRef, ObjectRef)>,
    /// The creatures exploited this turn, as (the creature that exploited, the creature sacrificed) (CR 702.110b).
    pub(crate) exploits: BTreeSet<(ObjectRef, ObjectId)>,
    /// The modes the abilities chose, as (source, where the ability comes from, its index, the mode).
    pub(crate) modes: BTreeSet<(ObjectRef, AbilitySource, usize, usize)>,
    /// How many times each ability resolved, as (source, where the ability comes from, its index).
    pub(crate) resolved: BTreeMap<(ObjectRef, AbilitySource, usize), u32>,
    /// How many times each ability was activated, keyed as `resolved` (a mana ability with {T} is not logged).
    pub(crate) activated: BTreeMap<(ObjectRef, AbilitySource, usize), u32>,
    /// How many times each ability with a several-times limit was used, keyed as `resolved`.
    pub(crate) limit_uses: BTreeMap<(ObjectRef, AbilitySource, usize), u32>,
    /// The events of the logged kinds in the order they happened, each with the player it counts for and the object as it was.
    pub(crate) logged: Vec<(TallyEvent, PlayerId, Arc<crate::snapshot::Snapshot>)>,
    /// The spells that left the stack this turn, as they last were on it: "copy that spell" copies one by last known
    /// information (CR 608.2h, 707.10).
    pub(crate) left_spells: Vec<crate::copies::KeptSpell>,
    /// The abilities that left the stack this turn while one that is about them was still on it, as they last were:
    /// "copy that ability" copies one by last known information (CR 608.2h, 707.10).
    pub(crate) left_abilities: Vec<crate::object::GameObject>,
    /// What was done this turn, as records of references (`turn_log`).
    pub(crate) records: Vec<crate::turn_log::Record>,
    /// Where in `records` the combat phase now going on, or the latest, began.
    pub(crate) combat_from: usize,
    /// The cards put into a graveyard this combat and the creatures that could attack this turn (`r5522_history`).
    pub(crate) r5522: Box<crate::r5522_history::R5522Turn>,
    /// The players who put a nontoken permanent onto the battlefield this turn (`r111_history`).
    pub(crate) r111: Box<crate::r111_history::R111Turn>,
    /// The cards a surveil chose for the graveyard that have not moved there yet, with the player who surveilled; the move
    /// that follows the `Surveilled` event counts each one for that player (`Pred::R117SurveilledBy`).
    pub(crate) r117_surveilling: BTreeMap<ObjectId, PlayerId>,
    /// How many times counters of each kind were put on each object (`Nth` over `CountersPut` of one kind).
    pub(crate) r120_counter_kinds: BTreeMap<(ObjectRef, mtg_cards::value::CounterKind), u32>,
    /// The same by the player who put them: the controller of the spell or ability that did, else of the object.
    pub(crate) cle3_counters_by:
        BTreeMap<(ObjectRef, mtg_cards::value::CounterKind, PlayerId), u32>,
}

/// A creature that dealt combat damage to a player this turn, as it was then (prowl, CR 702.76).
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub(crate) struct CombatHit {
    /// Who controlled it.
    pub(crate) controller: PlayerId,
    /// Its creature types.
    pub(crate) types: Vec<Subtype>,
    /// It had every creature type (changeling).
    pub(crate) every_type: bool,
    /// It was a commander (freerunning, CR 702.173a).
    pub(crate) commander: bool,
}

/// The state of one game; a pure fold of events over the initial setup.
#[derive(Debug, Clone)]
pub struct GameState {
    pub(crate) format: Arc<dyn FormatRules>,
    /// What the table's creator set in place of the format's values.
    pub(crate) house_rules: HouseRules,
    pub(crate) seed: u64,
    /// The cards an effect may conjure, by name.
    pub(crate) conjurable: Arc<BTreeMap<String, Arc<mtg_cards::CardDefinition>>>,
    pub(crate) rng_index: u64,
    pub(crate) stage: Stage,
    pub(crate) first_player: PlayerId,
    pub(crate) players: Vec<Player>,
    pub(crate) objects: crate::shared_objects::Objects,
    /// Tokens that left the battlefield and so cease to exist, and objects that left the game with their owner, kept
    /// for the abilities of theirs still to come.
    pub(crate) ceased: crate::shared_objects::Objects,
    pub(crate) zones: Zones,
    pub(crate) turn: TurnState,
    /// The extra turns still to take, the latest added last: it is taken first (CR 500.7).
    pub(crate) extra_turns: Vec<ExtraTurn>,
    /// The controls of players scheduled or under way (CR 722), oldest first.
    pub(crate) player_controls: Vec<crate::player_control::PlayerControl>,
    pub(crate) priority: Option<PriorityState>,
    pub(crate) combat: CombatState,
    pub(crate) effects: Vec<ContinuousEffect>,
    /// The rules of the game that resolved spells and abilities changed and that still last.
    pub(crate) rule_effects: Vec<RuleEffect>,
    pub(crate) next_effect: u64,
    pub(crate) next_timestamp: u64,
    pub(crate) next_object: u64,
    pub(crate) resolving: Option<Resolving>,
    /// The last chapter ability that resolved (the ability, its Saga and its chapter number), for the final chapter
    /// triggers; the fold sets it again from the log, so the fingerprint leaves it out.
    pub(crate) r288_resolved_chapter: Option<(ObjectId, ObjectRef, u32)>,
    pub(crate) pending_triggers: Vec<Arc<PendingTrigger>>,
    pub(crate) trigger_round: u32,
    /// The runs of triggered abilities on the stack (`TriggerRun`); the fold sets them again from the log, so the
    /// fingerprint leaves them out.
    pub(crate) trigger_runs: Vec<crate::triggers::TriggerRun>,
    pub(crate) delayed: Vec<Delayed>,
    pub(crate) next_delayed: u64,
    /// The players who paid this turn to ignore the effects of a source (`GameRule::PayToIgnore`), with the source.
    pub(crate) r6703_ignored: Vec<(PlayerId, ObjectRef)>,
    /// The card type each player chose to untap this turn (`Rule::R112UntapChosenType`).
    pub(crate) r112_untap_types: Vec<(PlayerId, mtg_core::card::CardType)>,
    /// The countered spell a replacement just put onto the battlefield, whose countering ends next (Desertion).
    pub(crate) r6703_countered_in: Option<ObjectId>,
    /// The permanent a view of the replacement step puts onto the battlefield to judge it: its mana cost is not yet counted
    /// for devotion. Never set in a game.
    pub(crate) mp6_judged: Option<ObjectId>,
    /// The latest event took a permanent off the battlefield (`last_seen`); it follows from the log, so the fingerprint
    /// leaves it out.
    pub(crate) leaving: crate::last_seen::Run,
    pub(crate) limits_spent: BTreeSet<(ObjectRef, AbilitySource, usize)>,
    /// The once-each-game abilities used, as `limits_spent`; a new turn keeps them.
    pub(crate) game_limits_spent: BTreeSet<(ObjectRef, AbilitySource, usize)>,
    /// How many times each power-up ability was activated, for the object that has it; a new turn keeps them.
    pub(crate) r5515_power_ups: BTreeMap<(ObjectRef, AbilitySource, usize), u32>,
    /// The text box each object took from the other as an exchange of text boxes began, by the effect that keeps it.
    pub(crate) cls3_text_boxes: BTreeMap<mtg_core::ids::EffectId, crate::layers::Cls3TextBoxes>,
    /// The planeswalkers that had a loyalty ability activated this turn: no more than one for each (CR 606.3).
    pub(crate) loyalty_used: BTreeMap<ObjectRef, u32>,
    /// The modes the abilities that choose a mode not yet chosen chose, in any turn, as (source, where the ability comes
    /// from, its index, the mode); a source that changed zones is a new object with none.
    pub(crate) modes_ever: BTreeSet<(ObjectRef, AbilitySource, usize, usize)>,
    /// What the game has counted this turn, from zero at the turn's start.
    pub(crate) tallies: crate::shared_objects::Shared<Tallies>,
    /// The ballots of every vote of the game, in order: each voter with the place of the choice they voted for.
    pub(crate) r379_votes: Vec<Vec<(PlayerId, u32)>>,
    /// The spells each player has cast this game.
    pub(crate) r379_cast_game: BTreeMap<PlayerId, u32>,
    /// The timestamp clock as the latest creature spell of the game was cast (`r5512_until_cast.rs`).
    pub(crate) r5512_creature_cast_at: Option<u64>,
    /// The timestamp clock as each number was last rolled on a die this game (`r6401_history.rs`).
    pub(crate) r6401_rolled_at: BTreeMap<u32, u64>,
    /// Each player's first set of coin flips of a turn: the turn's number and the spell or ability it was flipped for
    /// (`r6700_flips.rs`).
    pub(crate) r6700_flip_sets: BTreeMap<PlayerId, (u32, Option<ObjectId>)>,
    /// The "since your last turn" history (`r379_since.rs`); derived from the turn events and left out of the hash, so a
    /// game hashes as it did before it was kept.
    pub(crate) r379_since: crate::r379_since::Since,
    /// Whether any card of the game has a triggered ability or sets up a delayed one; derived from the setup.
    pub(crate) triggers_possible: bool,
    /// Whether any card of the game has a static ability; derived from the setup and the tokens made.
    pub(crate) statics_possible: bool,
    /// What the layers make of every permanent, worked out when first asked for and dropped at the next event.
    pub(crate) layers: LayersCache,
    /// Whether any card of the game has a rule of the game as an ability; derived from the setup and the tokens made.
    pub(crate) rules_possible: bool,
    /// The rules in force, gathered when first asked for and dropped at the next event that can change them.
    pub(crate) rules_cache: RulesCache,
    /// Whether everything done before a player gets priority was found done, until an event other than priority's own.
    pub(crate) checked: crate::checked::Checked,
    /// The cards the pending question offers, worked out when first asked for and dropped at the next event.
    pub(crate) offered: crate::sight::Offered,
    /// What the cards of the game can do that the engine looks for only when they can.
    pub(crate) possible: Possible,
    pub(crate) result: Option<GameResult>,
    /// The cards of the loop of mandatory actions that drew the game (`Event::LoopDrawn`).
    pub(crate) loop_draw: Option<Vec<String>>,
    /// What hurt each player since the last priority ([`crate::fall`]); words for the table, so no part of the hash.
    pub(crate) hurts: crate::fall::Hurts,
    /// When each player who lost did and what they fell to, in order.
    pub(crate) falls: Vec<crate::fall::Loss>,
    /// The loop offer waiting for its answer (`Event::LoopOffered`), dropped by the next event.
    pub(crate) loop_offer: Option<Box<crate::loops::LoopOffer>>,
    /// Day or night (CR 726); neither until a permanent with daybound or nightbound appears.
    pub(crate) day_night: Option<crate::day_night::DayNight>,
    /// Each seat's latest finished turn, kept as it ends.
    pub(crate) seat_turns:
        crate::shared_objects::Shared<BTreeMap<PlayerId, crate::turn_summary::TurnSummary>>,
    /// The seat whose turn ended last.
    pub(crate) last_turn_of: Option<PlayerId>,
    /// How many spells of each name each player has cast this game ("you've cast another spell named ~ this game").
    pub(crate) cast_names: BTreeMap<(PlayerId, String), u32>,
    /// How many cards each permission with a limit let be cast or played while it lasted, by its source and the first
    /// object it names ("You may play up to two of those cards until the end of your next turn").
    pub(crate) p158_limit_uses: BTreeMap<crate::rules::LimitKey, u32>,
    /// The cards each player cycled by name, the damage dealt to players and the lands untapped as the turn began (`r5522_history`).
    pub(crate) r5522: crate::shared_objects::Shared<crate::r5522_history::R5522Game>,
    /// What each player did during their latest turn and attacked in their latest combat (`r111_history`).
    pub(crate) r111: crate::shared_objects::Shared<crate::r111_history::R111Game>,
    /// How many turns each player has begun this game (`rmt8_turns`).
    pub(crate) rmt8_turns: BTreeMap<PlayerId, u32>,
    /// Each player's life total as the current turn began (`rmt8_turns`).
    pub(crate) rmt8_lives: BTreeMap<PlayerId, i32>,
    /// The turns each player's two latest upkeeps began in, the earlier first (`rmt8_turns`).
    pub(crate) rmt8_upkeeps: BTreeMap<PlayerId, [u32; 2]>,
    /// The monarch (CR 724): at most one player, from the first card that makes one.
    pub(crate) monarch: Option<PlayerId>,
    /// The object that stands for the monarch's title (`ce7_titles`).
    pub(crate) ce7_monarch_object: Option<ObjectId>,
    /// The players who have the city's blessing (CR 702.131), for the rest of the game.
    pub(crate) citys_blessing: std::collections::BTreeSet<PlayerId>,
    /// The permanents that became world permanents at the same time last (CR 704.5k).
    pub(crate) ce8_worlds: Vec<ObjectRef>,
    /// The batches of cards put into a graveyard together whose owner has yet to order them, first batch first
    /// (`ce8_graves`).
    pub(crate) ce8_graves: BTreeMap<PlayerId, Vec<Vec<ObjectId>>>,
    /// The players who have an enduring story (storied), for the rest of the game.
    pub(crate) enduring_story: std::collections::BTreeSet<PlayerId>,
    /// Each player's speed (CR 702.179) and the rise the turn owes.
    pub(crate) speeds: crate::speed::Speeds,
    /// Each tempted player's Ring (CR 701.54).
    pub(crate) ring: crate::ring::Rings,
    /// The dungeons (CR 309): each player's venture marker and the dungeons they completed.
    pub(crate) w11d: crate::w11d_dungeon::W11dDungeons,
    /// The Attraction decks and the lights of the Attraction cards (CR 717).
    pub(crate) un33: crate::un33_attractions::Attractions,
    /// The Contraption decks, the sprocket markers and the crank that asks (Unstable).
    pub(crate) p170b: crate::p170b_contraptions::Contraptions,
    /// The sticker sheets and the stickers on permanents (CR 123).
    pub(crate) un34: crate::un34_stickers::Stickers,
    /// Who has the initiative (CR 725) and the object that stands for it.
    pub(crate) w15a_initiative: Option<crate::w15a_initiative::W15aHeld>,
    /// The commanders of the game and what is counted for them (CR 903); empty outside Commander.
    pub(crate) commanders: crate::commanders::Commanders,
    /// The cards set up in each Delves hero's Satchel (`satchel`).
    pub(crate) satchels: crate::satchel::Satchels,
    /// The seats' opening hand rules (`opening_lands`).
    pub(crate) opening_rules: crate::opening_lands::OpeningRules,
    /// The companions the seats named, outside the game until their owners bring them in (CR 702.139).
    pub(crate) companions: crate::companions::Companions,
    /// The cards of a library its owner looked at by hand (`ManualAction::LookTop`), known to that seat while each is
    /// still the object it looked at and the library has not been shuffled.
    pub(crate) looked_by_hand: Vec<(PlayerId, crate::object::ObjectRef)>,
    /// The hands shown before a permanent enters, for the choice made as it does (`replace::r5504_look`); forgotten when an
    /// object next moves.
    pub(crate) r5504_looked: Vec<crate::resolve::Shown>,
    /// The face-down permanents a seat looked at by an effect (`Effect::LookAtFaceDown`) and the face-down cards in exile
    /// a rule let it look at (`sight::r406_keep_looks`), known to that seat while each is still the object it looked at.
    pub(crate) looked_face_down: Vec<(PlayerId, crate::object::ObjectRef)>,
    /// The colors chosen before the game began for commanders that are the chosen color, by card id
    /// (`r404_commander_color`).
    pub(crate) commander_colors: Vec<(ObjectId, mtg_core::color::Color)>,
    /// The colors circled before the game began for cards that circle colors as their deck is built, by card id
    /// (`circled`).
    pub(crate) circled: Vec<(ObjectId, Vec<mtg_core::color::Color>)>,
    /// The emblems that cease to exist in the cleanup step (`Effect::R6051PlayerGains`).
    pub(crate) r6051_emblems: Vec<ObjectId>,
    /// The cards a seat showed to every seat by hand (`ManualAction::Reveal`), identified by all while each is still the
    /// object it showed in the place it was shown in (a shuffle ends it for a library).
    pub(crate) revealed_by_hand: Vec<crate::object::ObjectRef>,
    /// The notes seats put on cards by hand (`ManualAction::Note`), kept while the card is still the object it was put on.
    pub(crate) notes: Vec<(crate::object::ObjectRef, String)>,
    /// What each source remembers by slot (`Effect::Remember`); ends with the source.
    pub(crate) memory: crate::memory::Memory,
    /// The restart under way (CR 727): who restarted the game and the cards that enter after the opening.
    pub(crate) restart: Option<crate::restart::Restart>,
    /// The pressure the boss's side put on each hero of a campaign fight (`spotlight`).
    pub(crate) spotlight: crate::spotlight::Spotlight,
    /// The damage each player dealt to each other player lately (`rivalry`).
    pub(crate) rivalry: crate::rivalry::Rivalry,
}

impl GameState {
    /// The format being played.
    pub fn format(&self) -> &dyn FormatRules {
        &*self.format
    }

    /// What the table's creator set in place of the format's values.
    pub fn house_rules(&self) -> &HouseRules {
        &self.house_rules
    }

    /// The rules the game plays by: the format's values with the house rules over them.
    pub fn ruleset(&self) -> RuleSet<'_> {
        RuleSet::new(&*self.format, &self.house_rules).for_players(self.players.len())
    }

    /// The game seed.
    pub const fn seed(&self) -> u64 {
        self.seed
    }

    /// Number of random draws consumed so far (selects the next RNG substream).
    pub const fn rng_index(&self) -> u64 {
        self.rng_index
    }

    /// Coarse game stage.
    pub const fn stage(&self) -> Stage {
        self.stage
    }

    /// The player who took the first turn.
    pub const fn first_player(&self) -> PlayerId {
        self.first_player
    }

    /// All seats, indexed by player id.
    pub fn players(&self) -> &[Player] {
        &self.players
    }

    /// One seat.
    pub fn player(&self, id: PlayerId) -> Option<&Player> {
        self.players.get(id.index())
    }

    /// Looks up an object.
    pub fn object(&self, id: ObjectId) -> Option<&GameObject> {
        self.objects.get(&id)
    }

    /// Every object in the game, in id order.
    pub fn objects(&self) -> impl Iterator<Item = &GameObject> {
        self.objects.values()
    }

    /// Whether `id` was a token that has left the battlefield and so ceased to exist (CR 111.7), or an object that left
    /// the game with its owner (CR 800.4a).
    pub fn has_ceased(&self, id: ObjectId) -> bool {
        self.ceased.contains_key(&id)
    }

    /// The object an ability comes from: `id` in the game, or the token it was before it ceased to exist. An ability
    /// outlives its source (CR 113.7a), and it needs the card the source was printed on.
    pub fn source_object(&self, id: ObjectId) -> Option<&GameObject> {
        self.objects.get(&id).or_else(|| self.ceased.get(&id))
    }

    /// The permanent `id` is attached to (it is an Aura or Equipment), if that host is still the very object it was
    /// attached to and on the battlefield (or the card in a graveyard it was attached to there): a host that left is a
    /// new object (CR 400.7).
    pub fn host_of(&self, id: ObjectId) -> Option<ObjectId> {
        let object = self.object(id).filter(|o| o.zone() == Zone::Battlefield)?;
        let attached = object.permanent()?.attached_to()?;
        let host = self.object(attached.id)?;
        // A card in a graveyard hosts only an Aura that enchants one there (`attach::dk27_enchants_graveyard`).
        let here = host.zone() == Zone::Battlefield || matches!(host.zone(), Zone::Graveyard(_));
        (here && host.counter() == attached.counter).then_some(attached.id)
    }

    /// The player `id` is attached to (an Aura that enchants a player), while that player is still in the game: a
    /// player who left takes the Auras on them away (CR 800.4a, 704.5m).
    pub fn player_host_of(&self, id: ObjectId) -> Option<PlayerId> {
        let object = self.object(id).filter(|o| o.zone() == Zone::Battlefield)?;
        let player = object.permanent()?.attached_player()?;
        self.is_alive(player).then_some(player)
    }

    /// The permanents that may be attached, in no order: none while no card of the game attaches
    /// (`Possible::attachments`), so a snapshot of each permanent of a crowded table does not scan the table.
    fn attachable(&self) -> &[ObjectId] {
        if self.possible.attachments {
            self.zone(Zone::Battlefield)
        } else {
            &[]
        }
    }

    /// The permanents `attached` holds for, in id order.
    fn attached(&self, attached: impl Fn(ObjectId) -> bool) -> Vec<ObjectId> {
        let mut ids: Vec<ObjectId> = self
            .attachable()
            .iter()
            .copied()
            .filter(|id| attached(*id))
            .collect();
        ids.sort_unstable();
        ids
    }

    /// The permanents attached to the player `player`, in id order.
    pub fn attachments_of_player(&self, player: PlayerId) -> Vec<ObjectId> {
        self.attached(|id| self.player_host_of(id) == Some(player))
    }

    /// The permanents attached to `id`, in id order.
    pub fn attachments_of(&self, id: ObjectId) -> Vec<ObjectId> {
        self.attached(|attached| self.host_of(attached) == Some(id))
    }

    /// Every host with the permanents attached to it, each list in id order: `attachments_of` for all hosts in one pass.
    pub fn attachment_index(&self) -> BTreeMap<ObjectId, Vec<ObjectId>> {
        let mut index: BTreeMap<ObjectId, Vec<ObjectId>> = BTreeMap::new();
        for attached in self.attachable() {
            if let Some(host) = self.host_of(*attached) {
                index.entry(host).or_default().push(*attached);
            }
        }
        for ids in index.values_mut() {
            ids.sort_unstable();
        }
        index
    }

    /// Number of objects in the game.
    pub fn object_count(&self) -> usize {
        self.objects.len()
    }

    /// Contents of a zone.
    pub fn zone(&self, zone: Zone) -> &[ObjectId] {
        self.zones.get(zone)
    }

    /// The stack, top last.
    pub fn stack(&self) -> &[ObjectId] {
        self.zones.get(Zone::Stack)
    }

    /// Turn structure position.
    pub const fn turn(&self) -> &TurnState {
        &self.turn
    }

    /// The extra turns still to take, the latest added last: it is taken first (CR 500.7).
    pub fn extra_turns(&self) -> &[ExtraTurn] {
        &self.extra_turns
    }

    /// Current priority state, if a priority round is under way.
    pub const fn priority(&self) -> Option<&PriorityState> {
        self.priority.as_ref()
    }

    /// Combat in progress.
    pub const fn combat(&self) -> &CombatState {
        &self.combat
    }

    /// Registered continuous effects.
    pub fn effects(&self) -> &[ContinuousEffect] {
        &self.effects
    }

    /// Registered changes to the rules of the game.
    pub fn rule_effects(&self) -> &[RuleEffect] {
        &self.rule_effects
    }

    /// The spell or ability that is resolving, with its journal.
    pub const fn resolving(&self) -> Option<&Resolving> {
        self.resolving.as_ref()
    }

    /// The run of triggered abilities the ability `object` went on the stack with, if it is one of a run still there.
    pub fn trigger_run_of(&self, object: ObjectId) -> Option<&crate::triggers::TriggerRun> {
        self.trigger_runs
            .iter()
            .find(|run| run.members.iter().any(|member| member.object == object))
    }

    /// Triggered abilities that triggered and wait to go on the stack, in the order they triggered.
    pub fn pending_triggers(&self) -> &[Arc<PendingTrigger>] {
        &self.pending_triggers
    }

    /// Delayed triggered abilities waiting for their event.
    pub fn delayed(&self) -> &[Delayed] {
        &self.delayed
    }

    /// Whether detecting triggers can find anything in this game: a card with a triggered ability or an effect that
    /// sets one up exists, so a game of vanilla cards pays nothing for them.
    pub(crate) fn watches(&self) -> bool {
        self.triggers_possible || !self.delayed.is_empty() || !self.ring.is_empty()
    }

    /// The key the uses of an ability are counted under. The abilities a permanent has as a copy are not those it had
    /// before, nor those of an earlier copy of the same thing, so each copy effect counts from none.
    pub(crate) fn rul6_instance(
        &self,
        source: ObjectRef,
        origin: AbilitySource,
        ability: usize,
    ) -> (ObjectRef, AbilitySource, usize) {
        let copied = match origin {
            AbilitySource::Printed | AbilitySource::PrintedKeyword(_) => self
                .object(source.id)
                .filter(|object| object.counter() == source.counter)
                .and_then(|object| object.copy_effect())
                .and_then(|copy| usize::try_from(copy.timestamp()).ok()),
            _ => None,
        };
        // An index of an ability is far below the shift, so no two instances share a key.
        let instance = copied.map_or(0, |timestamp| timestamp.wrapping_add(1) << 12);
        (source, origin, ability | instance)
    }

    /// Whether the once-each-turn ability `ability` of `source` has been used this turn, or the once-each-game one this game.
    pub(crate) fn limit_spent(
        &self,
        limit: Limit,
        source: ObjectRef,
        origin: AbilitySource,
        ability: usize,
    ) -> bool {
        let key = self.rul6_instance(source, origin, ability);
        if let Limit::TimesPerTurn(most) = limit {
            return self.tallies.limit_uses.get(&key).copied().unwrap_or(0) >= most;
        }
        if limit == Limit::PowerUp {
            return self.turn.no_power_up
                || self.r5515_power_ups.get(&key).copied().unwrap_or(0)
                    >= crate::rules::power_up_allowance(self, source);
        }
        self.limits_spent.contains(&key) || self.game_limits_spent.contains(&key)
    }

    /// Counts one more resolution of the ability this turn.
    pub(crate) fn count_resolution(
        &mut self,
        source: ObjectRef,
        origin: AbilitySource,
        index: usize,
    ) {
        let key = self.rul6_instance(source, origin, index);
        let count = self.tallies.resolved.entry(key).or_insert(0);
        *count = count.saturating_add(1);
    }

    /// How many times the ability has resolved this turn.
    pub(crate) fn ability_resolutions(
        &self,
        source: ObjectRef,
        origin: AbilitySource,
        index: usize,
    ) -> u32 {
        self.tallies
            .resolved
            .get(&self.rul6_instance(source, origin, index))
            .copied()
            .unwrap_or(0)
    }

    /// How many times the ability at (source, where it comes from, its index) was activated this turn.
    pub(crate) fn cle3_activations(&self, ability: &(ObjectRef, AbilitySource, usize)) -> u32 {
        self.tallies.activated.get(ability).copied().unwrap_or(0)
    }

    /// Records a use of a limited ability; `false` when its limit was already spent.
    pub(crate) fn spend_limit(
        &mut self,
        limit: Limit,
        source: ObjectRef,
        origin: AbilitySource,
        ability: usize,
    ) -> bool {
        let key = self.rul6_instance(source, origin, ability);
        match limit {
            Limit::OncePerTurn | Limit::OncePerTurnDone => self.limits_spent.insert(key),
            Limit::OncePerGame => self.game_limits_spent.insert(key),
            Limit::PowerUp => {
                let most = crate::rules::power_up_allowance(self, source);
                let used = self.r5515_power_ups.entry(key).or_insert(0);
                *used < most && {
                    *used += 1;
                    true
                }
            }
            Limit::TimesPerTurn(most) => {
                let used = self.tallies.limit_uses.entry(key).or_insert(0);
                *used < most && {
                    *used += 1;
                    true
                }
            }
        }
    }

    /// The permanent `gone` leaves: when it returns it is a new object (CR 400.7), and what it gives to others then is a
    /// new ability, whose limit no use of the one before has spent.
    pub(crate) fn cls3_forget_given(&mut self, gone: ObjectId) {
        type Key = (ObjectRef, AbilitySource, usize);
        let stays = |(_, origin, _): &Key| origin.cls3_given_by() != Some(gone);
        self.limits_spent.retain(stays);
        self.game_limits_spent.retain(stays);
        self.r5515_power_ups.retain(|key, _| stays(key));
        if self.tallies.limit_uses.keys().any(|key| !stays(key)) {
            self.tallies.limit_uses.retain(|key, _| stays(key));
        }
    }

    /// A new turn begins: the abilities used once each turn and the planeswalkers that activated a loyalty ability are free again.
    pub(crate) fn clear_turn_uses(&mut self) {
        self.limits_spent.clear();
        self.loyalty_used.clear();
        self.tallies = crate::shared_objects::Shared::default();
        self.tallies.monarch_began = self.monarch;
    }

    /// Counts one more event of the kind for the player this turn.
    pub(crate) fn tally(&mut self, player: PlayerId, kind: Tally) {
        let count = self.tallies.players.entry((player, kind)).or_insert(0);
        *count = count.saturating_add(1);
    }

    /// Counts `by` more of the kind for the player this turn.
    pub(crate) fn tally_by(&mut self, player: PlayerId, kind: Tally, by: u32) {
        let count = self.tallies.players.entry((player, kind)).or_insert(0);
        *count = count.saturating_add(by);
    }

    /// Counts a loss of `amount` life for the player this turn: the life lost, and one more time life was lost.
    pub(crate) fn tally_loss(&mut self, player: PlayerId, amount: u32) {
        self.tally_by(player, Tally::Lost, amount);
        self.tally(player, Tally::Losses);
    }

    /// How many permanents were put into a graveyard from the battlefield this turn, whoever owned them.
    pub(crate) fn graved_this_turn(&self) -> u32 {
        self.players()
            .iter()
            .map(|player| self.tallied(player.id(), Tally::Graved))
            .sum()
    }

    /// Logs an event of the kind for the player with the object `id` as it is now (`Amount::Tally`).
    pub(crate) fn log_event(&mut self, event: TallyEvent, player: PlayerId, id: ObjectId) {
        if let Some(shot) = crate::snapshot::snapshot(self, id) {
            self.log_shot(event, player, Arc::new(shot));
        }
    }

    /// Logs an event of the kind for the player with the object as `shot` says.
    pub(crate) fn log_shot(
        &mut self,
        event: TallyEvent,
        player: PlayerId,
        shot: Arc<crate::snapshot::Snapshot>,
    ) {
        self.tallies.logged.push((event, player, shot));
    }

    /// What the turn so far has logged, in order: the kind of event, the player it counts for and the object as it was.
    /// An event happened to an object under whoever controlled it then (CR 608.2h), which a check may ask again.
    pub fn clw_turn_log(
        &self,
    ) -> impl ExactSizeIterator<Item = (TallyEvent, PlayerId, &crate::snapshot::Snapshot)> {
        let logged = self.tallies.logged.iter();
        logged.map(|(event, player, shot)| (*event, *player, &**shot))
    }

    /// How many spells and abilities made players guess or group cards or permanents into piles this turn.
    pub(crate) fn r112_grouped(&self) -> usize {
        self.tallies
            .objects
            .keys()
            .filter(|(_, by, kind)| by.is_none() && *kind == Tally::R112Grouped)
            .count()
    }

    /// How many events of the kind the player has had this turn.
    pub(crate) fn tallied(&self, player: PlayerId, kind: Tally) -> u32 {
        let counted = self.tallies.players.get(&(player, kind));
        counted.copied().unwrap_or(0)
    }

    /// Counts one more event of the kind for the object this turn, and for `by` when a player caused it.
    pub(crate) fn tally_object(&mut self, object: ObjectRef, by: Option<PlayerId>, kind: Tally) {
        let keys = std::iter::once(None).chain(by.map(Some));
        for key in keys {
            let count = self.tallies.objects.entry((object, key, kind)).or_insert(0);
            *count = count.saturating_add(1);
        }
    }

    /// How many events of the kind the object has had this turn, caused by `by` (any player when `None`).
    pub(crate) fn object_tallied(
        &self,
        object: ObjectRef,
        by: Option<PlayerId>,
        kind: Tally,
    ) -> u32 {
        let key = (object, by, kind);
        self.tallies.objects.get(&key).copied().unwrap_or(0)
    }

    /// Records that `source` dealt damage to the permanent `victim` this turn.
    pub(crate) fn note_damaged_by(&mut self, victim: ObjectId, source: ObjectId) {
        let reference = |id: ObjectId| self.object(id).map(GameObject::reference);
        if let (Some(victim), Some(source)) = (reference(victim), reference(source)) {
            self.tallies.damaged_by.insert((victim, source));
        }
    }

    /// Whether `source`, named before its one move to a zone off the battlefield and the stack, dealt damage to `victim`
    /// this turn as the card it became: a source sacrificed to pay for its own ability deals that ability's damage from
    /// there ("Sacrifice this: it deals 3 damage to target creature. If a Werewolf is dealt damage this way, ...").
    pub(crate) fn damaged_by_departed(&self, victim: ObjectRef, source: ObjectRef) -> bool {
        self.object(source.id).is_some_and(|now| {
            now.counter() == source.counter + 1
                && !matches!(now.zone(), Zone::Battlefield | Zone::Stack)
                && self.damaged_by(victim, now.reference())
        })
    }

    /// Whether `source` dealt damage this turn to the permanent that became the card `victim` in a graveyard: "a creature
    /// dealt damage by this creature this turn died" (CR 400.7, a card finds the object it was one move before).
    pub(crate) fn clread24_damaged_before_it_died(
        &self,
        victim: ObjectRef,
        source: ObjectRef,
    ) -> bool {
        let lies = (self.object(victim.id)).is_some_and(|card| {
            card.counter() == victim.counter && matches!(card.zone(), Zone::Graveyard(_))
        });
        lies && victim
            .counter
            .checked_sub(1)
            .is_some_and(|counter| self.damaged_by(ObjectRef { counter, ..victim }, source))
    }

    /// Whether `source` dealt damage to `victim` this turn.
    pub(crate) fn damaged_by(&self, victim: ObjectRef, source: ObjectRef) -> bool {
        self.tallies.damaged_by.contains(&(victim, source))
    }

    /// Whether `creature` was tapped this turn to crew (`saddle` false) or saddle (true) `permanent`.
    pub(crate) fn crewed_by(
        &self,
        permanent: ObjectRef,
        saddle: bool,
        creature: ObjectRef,
    ) -> bool {
        self.tallies.crews.contains(&(permanent, saddle, creature))
    }

    /// Whether `player` discarded the card `id` this turn and it still lies in the graveyard it went to: the condition of
    /// mayhem (CR 702.190a). A card that left the graveyard and came back is a new object and was not discarded.
    pub(crate) fn discarded_this_turn(&self, player: PlayerId, id: ObjectId) -> bool {
        self.object(id).is_some_and(|card| {
            matches!(card.zone(), Zone::Graveyard(_))
                && self.object_tallied(card.reference(), Some(player), Tally::Discarded) > 0
        })
    }

    /// Whether an opponent of `player` lost life this turn: the condition of spectacle (CR 702.137a).
    pub(crate) fn opponent_lost_life(&self, player: PlayerId) -> bool {
        self.players()
            .iter()
            .filter(|other| self.is_opponent(player, other.id()))
            .any(|other| self.tallied(other.id(), Tally::Lost) > 0)
    }

    /// Whether a creature `player` controlled dealt combat damage to a player this turn and shared a creature type with
    /// a card that has the types `types` (every one when `every_type`): the condition of prowl (CR 702.76a).
    pub(crate) fn dealt_combat_damage_with(
        &self,
        player: PlayerId,
        types: &[Subtype],
        every_type: bool,
    ) -> bool {
        self.tallies.hits.iter().any(|hit| {
            hit.controller == player
                && ((every_type && (hit.every_type || !hit.types.is_empty()))
                    || (hit.every_type && !types.is_empty())
                    || hit.types.iter().any(|t| types.contains(t)))
        })
    }

    /// Whether a creature `player` controlled dealt combat damage to a player this turn and was an Assassin or a commander:
    /// the condition of freerunning (CR 702.173a).
    pub(crate) fn freerunning_open(&self, player: PlayerId) -> bool {
        self.tallies.hits.iter().any(|hit| {
            hit.controller == player
                && (hit.commander || hit.every_type || hit.types.iter().any(|t| t.0 == "Assassin"))
        })
    }

    /// Whether a loyalty ability of the planeswalker `permanent` has been activated this turn (CR 606.3).
    #[cfg(test)]
    pub(crate) fn loyalty_spent(&self, permanent: ObjectRef) -> bool {
        self.r6603_loyalty_spent_by(permanent, None)
    }

    /// [`Self::loyalty_spent`] for the printed loyalty ability at `ability` of the planeswalker, which a rule may let be
    /// activated more times this turn ("you may activate ~'s loyalty ability two more times this turn").
    pub(crate) fn r6603_loyalty_spent_by(
        &self,
        permanent: ObjectRef,
        ability: Option<usize>,
    ) -> bool {
        let used = self.loyalty_used.get(&permanent).copied().unwrap_or(0);
        let limit = crate::characteristics::controller_of(self, permanent.id).map_or(1, |player| {
            crate::rules::loyalty_activations(self, player, permanent)
        });
        let more = ability.map_or(0, |ability| {
            crate::rules::r6603_loyalty_again(self, permanent, ability)
        });
        used >= limit.saturating_add(more)
    }

    /// The id the next object created during the game gets (abilities on the stack, and tokens later).
    pub const fn next_object(&self) -> ObjectId {
        ObjectId(self.next_object)
    }

    /// The result once the game is over.
    pub const fn result(&self) -> Option<GameResult> {
        self.result
    }

    /// The cards of the loop of mandatory actions that drew the game, if one did (CR 104.4b).
    pub fn loop_draw(&self) -> Option<&[String]> {
        self.loop_draw.as_deref()
    }

    /// The loop offer waiting for its answer, if one is.
    pub fn loop_offer(&self) -> Option<&crate::loops::LoopOffer> {
        self.loop_offer.as_deref()
    }

    /// Whether `id` is a seat still in the game.
    pub fn is_alive(&self, id: PlayerId) -> bool {
        self.player(id).is_some_and(Player::is_in_game)
    }

    /// Players still in the game, in seat order.
    pub fn alive_players(&self) -> impl Iterator<Item = PlayerId> + '_ {
        self.players
            .iter()
            .filter(|p| p.is_in_game())
            .map(Player::id)
    }

    /// Players still in the game in turn order, starting at `start` (or the next living seat).
    pub fn turn_order_from(&self, start: PlayerId) -> Vec<PlayerId> {
        let n = self.players.len();
        let reversed = crate::rules::r376_turn_order_reversed(self);
        (0..n)
            .map(|i| r376_seat_after(start.index(), i, n, reversed))
            .filter(|i| self.players[*i].is_in_game())
            .map(PlayerId::from_index)
            .collect()
    }

    /// The active player, or `None` once they have left the game: the turn goes on without one (CR 800.4).
    pub fn active_player(&self) -> Option<PlayerId> {
        Some(self.turn.active).filter(|player| self.is_alive(*player))
    }

    /// Who comes first in the turn's order of play: the active player, or the next player in turn order after
    /// the one who left (CR 800.4); the seat itself if nobody is left.
    pub fn active_or_next(&self) -> PlayerId {
        let active = self.turn.active;
        self.turn_order_from(active)
            .first()
            .copied()
            .unwrap_or(active)
    }

    /// Whether a turn of `next` that follows one of `previous` opens a round: turns go through the seats in turn order
    /// from the first player, so a round opens when the order wraps round to or past the seat that just played. Teams
    /// that share their turns (Two-Headed Giant) take one turn each per round, so the order there is the teams' from the
    /// first player's team.
    pub(crate) fn opens_round(&self, previous: PlayerId, next: PlayerId) -> bool {
        let (seats, first) = (self.players.len().max(1), self.first_player.index());
        let reversed = crate::rules::r376_turn_order_reversed(self);
        let shared = self.teams().filter(|teams| teams.shares_turns());
        let place = |seat: PlayerId| {
            if let Some(teams) = shared {
                let count = usize::try_from(teams.count().max(1)).unwrap_or(1);
                let team =
                    |seat: PlayerId| usize::try_from(teams.team_of(seat)).unwrap_or(0) % count;
                let (own, firsts) = (team(seat), team(self.first_player));
                return if reversed {
                    (firsts + count - own) % count
                } else {
                    (own + count - firsts) % count
                };
            }
            if reversed {
                (first % seats + seats - seat.index() % seats) % seats
            } else {
                (seat.index() + seats - first % seats) % seats
            }
        };
        place(next) <= place(previous)
    }

    /// Whether the turn now being played is the last of its round: the next turn is the first of another.
    pub(crate) fn ends_round(&self) -> bool {
        let regular = self.turn.regular;
        self.extra_turns.is_empty()
            && self.opens_round(regular, self.next_turn_seat(regular).unwrap_or(regular))
    }

    /// The other players still in the game, nearest first, going round the table from `player` to the given side
    /// (CR 101.4): the left is the next seat, whichever way the turns pass.
    pub fn r376_seats_from(&self, player: PlayerId, side: mtg_cards::refs::Side) -> Vec<PlayerId> {
        let n = self.players.len().max(1);
        (1..n)
            .map(|i| match side {
                mtg_cards::refs::Side::Left => (player.index() + i) % n,
                mtg_cards::refs::Side::Right => (player.index() + n - i) % n,
            })
            .filter(|i| {
                self.players
                    .get(*i)
                    .is_some_and(crate::player::Player::is_in_game)
            })
            .map(PlayerId::from_index)
            .collect()
    }

    /// The next living player after `player` in turn order (possibly `player` itself).
    pub fn next_alive_after(&self, player: PlayerId) -> Option<PlayerId> {
        let n = self.players.len();
        let reversed = crate::rules::r376_turn_order_reversed(self);
        (1..=n)
            .map(|i| r376_seat_after(player.index(), i, n, reversed))
            .find(|i| self.players[*i].is_in_game())
            .map(PlayerId::from_index)
    }

    /// The seats that left the game between `from` and `to` in turn order.
    pub(crate) fn seats_left_between(&self, from: PlayerId, to: PlayerId) -> Vec<PlayerId> {
        let n = self.players.len();
        let reversed = crate::rules::r376_turn_order_reversed(self);
        (1..=n)
            .map(|i| PlayerId::from_index(r376_seat_after(from.index(), i, n, reversed)))
            .take_while(|seat| *seat != to)
            .filter(|seat| !self.is_alive(*seat))
            .collect()
    }

    /// Fingerprint of the whole state; equal for any two states reached by the same events.
    pub fn state_hash(&self) -> u64 {
        stable_hash(self)
    }
}

impl Hash for GameState {
    #[allow(clippy::too_many_lines)]
    fn hash<H: Hasher>(&self, state: &mut H) {
        self.format.name().hash(state);
        self.house_rules.hash(state);
        self.seed.hash(state);
        self.rng_index.hash(state);
        self.stage.hash(state);
        self.first_player.hash(state);
        self.players.hash(state);
        self.objects.hash(state);
        self.ceased.hash(state);
        self.zones.hash(state);
        self.turn.hash(state);
        // A game that added no extra turn hashes as it did before they existed.
        if !self.extra_turns.is_empty() {
            self.extra_turns.hash(state);
        }
        self.priority.hash(state);
        self.combat.hash(state);
        self.effects.hash(state);
        // A game with no change to a rule hashes as it did before they existed.
        if !self.rule_effects.is_empty() {
            self.rule_effects.hash(state);
        }
        self.next_effect.hash(state);
        self.next_timestamp.hash(state);
        self.next_object.hash(state);
        self.resolving.hash(state);
        // A game outside a campaign fight hashes as it did before the spotlight.
        if !self.spotlight.is_empty() {
            self.spotlight.hash(state);
        }
        if !self.rivalry.is_empty() {
            self.rivalry.hash(state);
        }
        self.pending_triggers.hash(state);
        self.trigger_round.hash(state);
        self.delayed.hash(state);
        self.next_delayed.hash(state);
        // A game where nobody paid to ignore an effect hashes as it did before the rule existed.
        if !self.r6703_ignored.is_empty() {
            self.r6703_ignored.hash(state);
        }
        if !self.r112_untap_types.is_empty() {
            self.r112_untap_types.hash(state);
        }
        if self.r6703_countered_in.is_some() {
            self.r6703_countered_in.hash(state);
        }
        self.limits_spent.hash(state);
        // A game with no once-a-game ability hashes as it did before they existed.
        if !self.game_limits_spent.is_empty() {
            self.game_limits_spent.hash(state);
        }
        // A game with no power-up ability activated hashes as it did before they existed.
        if !self.r5515_power_ups.is_empty() {
            self.r5515_power_ups.hash(state);
        }
        if !self.cls3_text_boxes.is_empty() {
            self.cls3_text_boxes.hash(state);
        }
        // A game with no planeswalker hashes as it did before they existed.
        if !self.loyalty_used.is_empty() {
            self.loyalty_used.hash(state);
        }
        if !self.modes_ever.is_empty() {
            self.modes_ever.hash(state);
        }
        // A game with no vote hashes as it did before votes were logged.
        if !self.r379_votes.is_empty() {
            self.r379_votes.hash(state);
        }
        // A game hashes as it did before the spells of the game were counted until a spell is cast.
        if !self.r379_cast_game.is_empty() {
            self.r379_cast_game.hash(state);
        }
        // A game hashes as it did before until a creature spell is cast.
        if let Some(at) = self.r5512_creature_cast_at {
            at.hash(state);
        }
        // Likewise until a die is rolled.
        if !self.r6401_rolled_at.is_empty() {
            self.r6401_rolled_at.hash(state);
        }
        // Likewise until a coin is flipped.
        if !self.r6700_flip_sets.is_empty() {
            self.r6700_flip_sets.hash(state);
        }
        // Likewise a game in which no seat looked at its library by hand.
        if !self.looked_by_hand.is_empty() {
            self.looked_by_hand.hash(state);
        }
        // Likewise while no permanent waits for a choice made having seen a hand.
        // A card of a library a player learned of changes nothing in the game.
        let in_library = |shown: &&crate::resolve::Shown| {
            let zone = self.object(shown.card.id).map(GameObject::zone);
            matches!(zone, Some(Zone::Library(_)))
        };
        let looked = self.r5504_looked.iter().filter(|shown| !in_library(shown));
        let looked: Vec<_> = looked.collect();
        if !looked.is_empty() {
            looked.hash(state);
        }
        // Likewise a game in which no seat looked at a face-down permanent.
        if !self.looked_face_down.is_empty() {
            self.looked_face_down.hash(state);
        }
        // Likewise a game with no color chosen for a commander.
        if !self.commander_colors.is_empty() {
            self.commander_colors.hash(state);
        }
        // Likewise a game with no colors circled.
        if !self.circled.is_empty() {
            self.circled.hash(state);
        }
        // Likewise a game with no emblem that lasts the turn.
        if !self.r6051_emblems.is_empty() {
            self.r6051_emblems.hash(state);
        }
        // Likewise a game in which nothing was shown or noted by hand.
        if !self.revealed_by_hand.is_empty() {
            self.revealed_by_hand.hash(state);
        }
        if !self.notes.is_empty() {
            self.notes.hash(state);
        }
        // Likewise a game in which nothing was remembered.
        if !self.memory.is_empty() {
            self.memory.hash(state);
        }
        // Likewise a game that was never restarted.
        if let Some(restart) = &self.restart {
            restart.hash(state);
        }
        // Likewise a game that counted nothing this turn.
        if !self.tallies.players.is_empty() {
            self.tallies.players.hash(state);
        }
        if !self.tallies.objects.is_empty() {
            self.tallies.objects.hash(state);
        }
        if !self.tallies.hits.is_empty() {
            self.tallies.hits.hash(state);
        }
        if let Some(began) = self.tallies.monarch_began {
            began.hash(state);
        }
        if !self.tallies.crews.is_empty() {
            self.tallies.crews.hash(state);
        }
        if !self.tallies.damaged_by.is_empty() {
            self.tallies.damaged_by.hash(state);
        }
        if !self.tallies.exploits.is_empty() {
            self.tallies.exploits.hash(state);
        }
        if !self.tallies.modes.is_empty() {
            self.tallies.modes.hash(state);
        }
        if !self.tallies.resolved.is_empty() {
            self.tallies.resolved.hash(state);
        }
        if !self.tallies.cle3_counters_by.is_empty() {
            self.tallies.cle3_counters_by.hash(state);
        }
        if !self.tallies.activated.is_empty() {
            self.tallies.activated.hash(state);
        }
        if !self.tallies.records.is_empty() {
            self.tallies.records.hash(state);
            self.tallies.combat_from.hash(state);
        }
        if !self.tallies.r5522.is_empty() {
            self.tallies.r5522.hash(state);
        }
        if !self.tallies.r111.is_empty() {
            self.tallies.r111.hash(state);
        }
        if !self.tallies.logged.is_empty() {
            self.tallies.logged.hash(state);
        }
        if !self.tallies.left_spells.is_empty() {
            self.tallies.left_spells.hash(state);
        }
        if !self.tallies.left_abilities.is_empty() {
            self.tallies.left_abilities.hash(state);
        }
        self.result.hash(state);
        // A game that has seen neither day nor night hashes as it did before they existed.
        if let Some(day_night) = self.day_night {
            day_night.hash(state);
        }
        self.hash_turn_summaries(state);
        // A game where no spell was cast hashes as it did before the names were counted.
        if !self.cast_names.is_empty() {
            self.cast_names.hash(state);
        }
        if !self.p158_limit_uses.is_empty() {
            self.p158_limit_uses.hash(state);
        }
        // Likewise a game where no card was cycled and no player was dealt damage.
        if !self.r5522.is_empty() {
            self.r5522.hash(state);
        }
        if !self.r111.is_empty() {
            self.r111.hash(state);
        }
        self.rmt8_turns.hash(state);
        self.rmt8_lives.hash(state);
        self.rmt8_upkeeps.hash(state);
        // Likewise a game where no player controlled another.
        if !self.player_controls.is_empty() {
            self.player_controls.hash(state);
        }
        // Likewise a game without a monarch.
        if let Some(monarch) = self.monarch {
            monarch.hash(state);
        }
        // Likewise a game the Ring has not tempted anyone in.
        if !self.ring.is_empty() {
            self.ring.hash(state);
        }
        // Likewise a game where nobody has the city's blessing.
        if !self.ce8_graves.is_empty() {
            "graves together".hash(state);
            self.ce8_graves.hash(state);
        }
        if !self.ce8_worlds.is_empty() {
            "worlds together".hash(state);
            self.ce8_worlds.hash(state);
        }
        if !self.citys_blessing.is_empty() {
            self.citys_blessing.hash(state);
        }
        // Likewise a game where nobody has an enduring story.
        if !self.enduring_story.is_empty() {
            self.enduring_story.hash(state);
        }
        // Likewise a game where nobody has speed.
        if !self.speeds.is_empty() {
            self.speeds.hash(state);
        }
        // Likewise a game where nobody ventured.
        if !self.w11d.is_empty() {
            self.w11d.hash(state);
        }
        // Likewise a game without Attractions.
        if !self.un33.is_empty() {
            self.un33.hash(state);
        }
        // Likewise a game without Contraptions.
        if !self.p170b.is_empty() {
            self.p170b.hash(state);
        }
        // And a game without stickers.
        if !self.un34.is_empty() {
            self.un34.hash(state);
        }
        // Likewise a game where nobody took the initiative.
        if let Some(held) = self.w15a_initiative {
            held.hash(state);
        }
        // Likewise a game without commanders.
        self.commanders.hash(state);
        // Likewise a game without Satchels.
        self.satchels.hash(state);
        // Likewise a game without opening hand rules.
        self.opening_rules.hash(state);
        // Likewise a game without companions.
        self.companions.hash(state);
    }
}

/// The seat `steps` places on from `seat` in turn order among `seats` seats: to the left, or to the right while the turn
/// order is reversed.
fn r376_seat_after(seat: usize, steps: usize, seats: usize, reversed: bool) -> usize {
    let seats = seats.max(1);
    if reversed {
        (seat % seats + seats - steps % seats) % seats
    } else {
        (seat + steps) % seats
    }
}

#[cfg(test)]
mod tests {
    //! Goal: the active player is none once they have left the game, the first player in turn order of that turn is the next seat in the game, wrapping round the table and skipping the seats that left before, a round ends with the last seat in play before the first player, and the creatures that dealt combat damage this turn open prowl for the cards that share a creature type with one and are forgotten at the next turn, and a card counts for mayhem only while it lies in the graveyard a discard of its owner this turn put it in.
    use mtg_core::ids::PlayerId;
    use rstest::rstest;

    use super::*;
    use crate::events::{Event, ZoneCause};
    use crate::fixtures::setup;
    use crate::fold::apply_event;
    use crate::player::LossReason;

    #[rstest]
    #[case::in_the_game(3, 0, &[], Some(0), 0)]
    #[case::middle_seat_left(3, 1, &[1], None, 2)]
    #[case::last_seat_left_wraps(3, 2, &[2], None, 0)]
    #[case::skips_a_seat_that_left_before(4, 1, &[1, 2], None, 3)]
    #[case::wraps_over_a_seat_that_left_before(4, 3, &[3, 0], None, 1)]
    #[case::others_left_not_the_active_one(4, 1, &[2, 3], Some(1), 1)]
    fn the_active_player_and_who_comes_first_when_they_have_left(
        #[case] seats: usize,
        #[case] active: usize,
        #[case] left: &[usize],
        #[case] player: Option<usize>,
        #[case] first: usize,
    ) {
        let mut game =
            GameState::from_setup(&setup(vec![Vec::new(); seats], vec![Vec::new(); seats]))
                .unwrap();
        game.turn.active = PlayerId::from_index(active);
        for seat in left {
            let lost = Event::PlayerLost {
                player: PlayerId::from_index(*seat),
                reason: LossReason::Conceded,
            };
            apply_event(&mut game, &lost).unwrap();
        }
        assert_eq!(game.active_player(), player.map(PlayerId::from_index));
        assert_eq!(game.active_or_next(), PlayerId::from_index(first));
    }

    #[rstest]
    #[case::the_first_seat_of_the_table_mid_round(3, 0, &[], 0, false)]
    #[case::the_second_seat_mid_round(3, 0, &[], 1, false)]
    #[case::the_last_seat_ends_it(3, 0, &[], 2, true)]
    #[case::a_first_player_in_the_middle_ends_at_the_seat_before(4, 2, &[], 1, true)]
    #[case::and_not_before(4, 2, &[], 0, false)]
    #[case::the_seat_before_the_end_has_left(4, 0, &[3], 2, true)]
    #[case::the_first_seat_has_left(4, 0, &[0], 3, true)]
    #[case::the_only_one_left(3, 0, &[1, 2], 0, true)]
    fn a_round_ends_with_the_last_seat_in_play_before_the_first_players(
        #[case] seats: usize,
        #[case] first: usize,
        #[case] left: &[usize],
        #[case] active: usize,
        #[case] ends: bool,
    ) {
        let mut game =
            GameState::from_setup(&setup(vec![Vec::new(); seats], vec![Vec::new(); seats]))
                .unwrap();
        game.first_player = PlayerId::from_index(first);
        game.turn.active = PlayerId::from_index(active);
        game.turn.regular = game.turn.active;
        for seat in left {
            let lost = Event::PlayerLost {
                player: PlayerId::from_index(*seat),
                reason: LossReason::Conceded,
            };
            apply_event(&mut game, &lost).unwrap();
        }
        assert_eq!(game.ends_round(), ends);
    }

    #[rstest]
    #[case::side_by_side_the_other_team_goes_second(&[0, 0, 1, 1], 0, 0, 2, false)]
    #[case::and_the_first_team_opens_the_next_round(&[0, 0, 1, 1], 0, 2, 0, true)]
    #[case::alternating_seats_the_other_team_goes_second(&[0, 1, 0, 1], 0, 0, 1, false)]
    #[case::and_the_first_team_again_opens_the_next_round(&[0, 1, 0, 1], 0, 1, 2, true)]
    #[case::the_second_team_again_is_no_new_round(&[0, 1, 0, 1], 0, 2, 3, false)]
    #[case::the_other_team_going_first_has_the_first_turn_of_a_round(&[0, 0, 1, 1], 2, 0, 2, true)]
    #[case::and_the_first_team_goes_second_in_it(&[0, 0, 1, 1], 2, 2, 0, false)]
    fn a_round_of_shared_turns_is_each_team_once(
        #[case] teams: &[u32],
        #[case] first: usize,
        #[case] previous: usize,
        #[case] next: usize,
        #[case] opens: bool,
    ) {
        let mut game =
            GameState::from_setup(&setup(vec![Vec::new(); 4], vec![Vec::new(); 4])).unwrap();
        game.house_rules.teams = Some(mtg_core::teams::Teams {
            mode: mtg_core::teams::TeamMode::TwoHeadedGiant,
            seats: teams.to_vec(),
        });
        game.first_player = PlayerId::from_index(first);
        let (previous, next) = (PlayerId::from_index(previous), PlayerId::from_index(next));
        assert_eq!(game.opens_round(previous, next), opens);
    }

    #[test]
    fn single_turns_are_a_round_of_every_seat_even_in_teams_that_do_not_share() {
        let mut game =
            GameState::from_setup(&setup(vec![Vec::new(); 4], vec![Vec::new(); 4])).unwrap();
        game.house_rules.teams = Some(mtg_core::teams::Teams {
            mode: mtg_core::teams::TeamMode::Teams,
            seats: vec![0, 1, 0, 1],
        });
        let seat = PlayerId::from_index;
        assert!(!game.opens_round(seat(0), seat(1)));
        assert!(!game.opens_round(seat(2), seat(3)));
        assert!(game.opens_round(seat(3), seat(0)));
    }

    #[rstest]
    #[case::no_extra_turn_waiting(false, true)]
    #[case::an_extra_turn_waiting(true, false)]
    fn a_waiting_extra_turn_keeps_the_round_open(#[case] waiting: bool, #[case] ends: bool) {
        let mut game =
            GameState::from_setup(&setup(vec![Vec::new(); 3], vec![Vec::new(); 3])).unwrap();
        game.turn.active = PlayerId::from_index(2);
        game.turn.regular = PlayerId::from_index(2);
        if waiting {
            let added = Event::ExtraTurnAdded {
                player: PlayerId::from_index(0),
                skip_untap: false,
                no_power_up: false,
                r109_unpreventable: false,
                r6703_end: None,
            };
            apply_event(&mut game, &added).unwrap();
        }
        assert_eq!(game.ends_round(), ends);
    }

    fn subtypes(names: &[&str]) -> Vec<Subtype> {
        names
            .iter()
            .map(|name| Subtype((*name).to_owned()))
            .collect()
    }

    #[rstest]
    #[case::a_shared_type(0, &["Goblin", "Rogue"], false, 0, &["Rogue"], false, true)]
    #[case::no_shared_type(0, &["Goblin"], false, 0, &["Rogue"], false, false)]
    #[case::a_creature_of_another_player(1, &["Rogue"], false, 0, &["Rogue"], false, false)]
    #[case::a_changeling_spell_and_a_creature_with_a_type(0, &["Elf"], false, 0, &[], true, true)]
    #[case::a_changeling_creature_and_a_spell_with_a_type(0, &[], true, 0, &["Rogue"], false, true)]
    #[case::a_creature_with_no_type_and_a_changeling_spell(0, &[], false, 0, &[], true, false)]
    #[case::a_changeling_creature_and_a_changeling_spell(0, &[], true, 0, &[], true, true)]
    fn a_creature_that_dealt_combat_damage_opens_prowl_for_a_card_that_shares_a_type(
        #[case] hit_by: usize,
        #[case] creature_types: &[&str],
        #[case] creature_has_every_type: bool,
        #[case] caster: usize,
        #[case] card_types: &[&str],
        #[case] card_has_every_type: bool,
        #[case] open: bool,
    ) {
        let mut game =
            GameState::from_setup(&setup(vec![Vec::new(); 3], vec![Vec::new(); 3])).unwrap();
        game.tallies.hits.push(CombatHit {
            controller: PlayerId::from_index(hit_by),
            types: subtypes(creature_types),
            every_type: creature_has_every_type,
            commander: false,
        });
        let found = game.dealt_combat_damage_with(
            PlayerId::from_index(caster),
            &subtypes(card_types),
            card_has_every_type,
        );
        assert_eq!(found, open);
        game.clear_turn_uses();
        assert!(!game.dealt_combat_damage_with(
            PlayerId::from_index(caster),
            &subtypes(card_types),
            card_has_every_type
        ));
    }

    /// What happens to the one card of seat 0 that sits in its hand.
    #[derive(Debug, Clone, Copy)]
    enum Fate {
        /// A discard (`CardDiscarded`).
        Discard,
        /// A discard whose move a replacement effect logged as a zone change.
        DiscardMoved,
        /// Put into the graveyard by some other effect.
        Moved,
        /// Discarded, then exiled, then put into the graveyard again.
        DiscardThenAnotherZone,
    }

    #[rstest]
    #[case::a_discard(Fate::Discard, true)]
    #[case::a_discard_logged_as_a_move(Fate::DiscardMoved, true)]
    #[case::any_other_move(Fate::Moved, false)]
    #[case::a_card_that_left_and_came_back(Fate::DiscardThenAnotherZone, false)]
    fn only_a_card_discarded_into_a_graveyard_this_turn_counts_for_mayhem(
        #[case] fate: Fate,
        #[case] counted: bool,
        #[values(2, 3, 4)] seats: usize,
    ) {
        let hands = (0..seats)
            .map(|seat| vec![crate::fixtures::creature(&format!("Card {seat}"), 1, 1)])
            .collect();
        let mut game = GameState::from_setup(&setup(hands, vec![Vec::new(); seats])).unwrap();
        let me = PlayerId::from_index(0);
        let card = game.zone(Zone::Hand(me))[0];
        let moved = |from, to, cause| Event::ZoneChanged {
            object: card,
            from,
            to,
            cause,
        };
        let events = match fate {
            Fate::Discard => vec![Event::CardDiscarded {
                player: me,
                object: card,
            }],
            Fate::DiscardMoved => vec![moved(
                Zone::Hand(me),
                Zone::Graveyard(me),
                ZoneCause::Discarded,
            )],
            Fate::Moved => vec![moved(Zone::Hand(me), Zone::Graveyard(me), ZoneCause::Moved)],
            Fate::DiscardThenAnotherZone => vec![
                Event::CardDiscarded {
                    player: me,
                    object: card,
                },
                moved(Zone::Graveyard(me), Zone::Exile, ZoneCause::Exiled),
                moved(Zone::Exile, Zone::Graveyard(me), ZoneCause::Moved),
            ],
        };
        for event in &events {
            apply_event(&mut game, event).unwrap();
        }
        assert_eq!(game.zone(Zone::Graveyard(me)), [card]);
        assert_eq!(game.discarded_this_turn(me, card), counted);
        // Nobody else discarded it.
        for seat in 1..seats {
            assert!(!game.discarded_this_turn(PlayerId::from_index(seat), card));
        }
        game.clear_turn_uses();
        assert!(!game.discarded_this_turn(me, card), "the turn is over");
    }
}
