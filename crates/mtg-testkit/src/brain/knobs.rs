//! The policy's tunable constants, read from a per-thread table so a tuner can play two settings against each other
//! (SPSA, `examples/spsa_tune.rs`); every brain plays with [`Knobs::TUNED`] unless a tuner swaps them in.

use std::cell::Cell;

use super::eval::looks_ahead;
use super::kept::lent;

/// The policy constants a brain plays with.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Knobs {
    /// What a play must gain over passing.
    pub margin: f64,
    /// What each mana source a main-phase play adds counts while the seat has few.
    pub ramp: f64,
    /// Mana sources below which ramp counts.
    pub ramp_until: f64,
    /// What an instant must gain to be cast in the seat's own main phase.
    pub instant_wait: f64,
    /// What a flash permanent must gain to be cast in the seat's own main phase.
    pub flash_wait: f64,
    /// The share of held interaction's worth a tap-out pays.
    pub tap_out: f64,
    /// The share of removal's and tricks' worth a tap-out loses (they still work on the seat's own turn).
    pub reactive: f64,
    /// What one piece of held interaction is worth with no card in the opponents' hands.
    pub hold_base: f64,
    /// What each card in the opponents' hands adds to it.
    pub hold_per_card: f64,
    /// What it is worth more where a combo is sure to come.
    pub hold_combo: f64,
    /// The rules on known combos in play (`docs/bots.md`, Known combos): 1 for all, 2 for those on the combos of others
    /// ([`Rule::Nearing`] to [`Rule::Timely`]), 3 for the seat's own ([`Rule::Assemble`],
    /// [`Rule::Shield`], [`Rule::Echo`], [`Rule::Assault`]), 0 for none.
    pub combos: f64,
    /// Each further piece of held interaction counts this share of the one before.
    pub hold_decay: f64,
    /// A held wipe's share of the hold value.
    pub wipe: f64,
    /// A held counterspell's share.
    pub counter: f64,
    /// Held instant removal's share.
    pub removal: f64,
    /// A held fog's share.
    pub fog: f64,
    /// Held burn's share.
    pub burn: f64,
    /// A held trick's share.
    pub trick: f64,
    /// A blocker worth less than this share of the attacker trades up.
    pub trade_up: f64,
    /// What each untapped blocker an attacked player keeps counts against focusing them.
    pub wall: f64,
    /// What a lethal hit in a combat forecast costs.
    pub lethal_hit: f64,
    /// Lands the seat wants before more stop counting.
    pub lands_wanted: f64,
    /// 1 to aim at a multiplayer table by threat (opposing life counted flat, never low life alone), 0 for the former
    /// low-life lean.
    pub archenemy: f64,
    /// What each point of damage an opponent dealt the seat's team lately adds to focusing them (retaliation).
    pub rival: f64,
    /// What each point of damage an opponent took lately, past the least-hit opponent, takes from focusing them.
    pub spread: f64,
    /// How sharply the chance to win tells opponents apart ([`super::threat::chances`]); 0 counts them alike.
    pub keen: f64,
    /// What the opponents, each counted by their chance to win, weigh in the evaluation, as a share of what they weigh
    /// counted alike.
    pub rivals: f64,
    /// The common-sense rules in play, counted from the first ([`Rule`]); 0 plays without them, as a yardstick
    /// (`main-<level>` of `examples/bot_tournament.rs`).
    pub sense: f64,
    /// The number of one common-sense rule that is left out alone; 0 for none.
    pub without: f64,
    /// The number of one rule past 79 that plays alone beside those before; 0 plays all.
    pub only: f64,
    /// The pack of rules that is left out whole, for measuring ([`pack_of`]); 0 for none.
    pub pack: f64,
    /// Whether a brain that searches ahead follows the rules for whom to attack too ([`Rule::Contender`] to
    /// [`Rule::Steady`]): it goes at the likeliest winner and spares the weakest, and outlasts one to three opponents
    /// in a hundred fewer; 0 leaves them to Normal.
    pub aim: f64,
    /// Where the fitted model of who wins ([`super::winner`]) judges a position in place of the evaluation: 0 nowhere, 1
    /// where the tree search ends its playouts, 2 at the end of every simulation too.
    pub winner: f64,
    /// Who aims attacks and harm at a table of several opponents by the model's chances of each, in place of
    /// [`Knobs::aim`]: 0 no one, 1 a brain that does not search ahead, 2 every brain.
    pub winner_aim: f64,
    /// How near an opponent has to be to a combo ([`super::combo::Near::chance`]) before [`Knobs::winner_aim`] counts; 0
    /// at every table.
    pub winner_from: f64,
    /// Who keeps the mana of an answer while an opponent is near a combo ([`Rule::Reserve`]): 0 no one, 1 a brain that does
    /// not search ahead, 2 every brain.
    pub answers: f64,
    /// What a play that takes the mana of an answer costs where an opponent's combo is sure to come.
    pub reserve: f64,
    /// The rules past [`FIRST_ON_TRIAL`] that play though they are off, a bit for each ([`on_trial`]); 0 for none.
    pub trial: u32,
}

/// The first rule [`Knobs::trial`] has a bit for.
pub const FIRST_ON_TRIAL: u32 = 129;

/// The bit of rule `number` in [`Knobs::trial`]; 0 for a rule that has none.
pub fn on_trial(number: u32) -> u32 {
    number
        .checked_sub(FIRST_ON_TRIAL)
        .and_then(|at| 1_u32.checked_shl(at))
        .unwrap_or(0)
}

/// Defines the rules and [`names_rule`], which knows the number of each.
macro_rules! numbered {
    ($(#[$about:meta])* pub enum $rule:ident { $($(#[$doc:meta])* $name:ident = $number:literal,)* }) => {
        $(#[$about])*
        pub enum $rule { $($(#[$doc])* $name = $number,)* }

        /// Whether `number` is that of a rule, so a tool can refuse one that leaves nothing out.
        pub fn names_rule(number: f64) -> bool {
            [$($number),*].into_iter().any(|rule: u8| (f64::from(rule) - number).abs() < 0.5)
        }
    };
}

numbered! {
/// A rule against plays no person would make, each measured by the detectors of [`crate::sense`]; the knob `sense`
/// keeps those up to its number.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Rule {
    /// Only the attacked player's creatures count as blockers of an attack.
    OwnBlockers = 1,
    /// An attack that surely kills counts evasion and tapped blockers, and goes ahead.
    SureKill = 2,
    /// A pass on an empty stack is worth the table as it stands, not the next step.
    PassStands = 4,
    /// A card that draws or makes tokens once is no engine.
    OneShot = 5,
    /// Blocks are built toward survival when no single one is enough.
    Survive = 6,
    /// Names, colours and creature types are chosen by the cards on the table and in hand.
    Naming = 7,
    /// A sacrifice weighs engines, commanders and needed lands.
    LeastLoss = 8,
    /// An opening hand of no land or of lands alone goes back while five cards remain.
    BadHand = 9,
    /// A permanent is worth more on the table than its card in hand.
    Deploy = 10,
    /// Every play of a decision meets the same luck in its simulation: a question is answered alike each time.
    SameLuck = 11,
    /// An optional cost is paid only when it changes something for the better.
    CostsLast = 12,
    /// Cards a question shows are read, and kept, found, drawn or buried by what the seat needs.
    Shown = 13,
    /// A permanent that finds a card once, at the cost of itself or as it enters, is no engine.
    FindsOnce = 14,
    /// A permanent returned to hand is a tapped land first and never the one that asks.
    Returns = 15,
    /// Mana left over is spent on cards that replace themselves, and a source that pays for itself comes first.
    SpareMana = 16,
    /// A permanent counts as the same whatever the number the engine gave it.
    SameTable = 17,
    /// Blocks and attacks weigh engines and commanders beyond their bodies.
    Keepers = 18,
    /// Any number of permanents or targets are taken by side, and each is tapped or untapped by whose it is.
    Sides = 19,
    /// Several modes are chosen together, by the side their targets are on.
    Modes = 20,
    /// The land played is one that stays, by what it lets the seat cast and the colours it lacks.
    Lands = 21,
    /// A creature the attacked player's blockers hold off goes at a player who is open to it.
    OpenPlayer = 22,
    /// Two creatures block together when that kills.
    Gangs = 23,
    /// A second new hand goes back with a single land as well.
    OneLand = 24,
    /// What a sure kill does not need attacks another opponent.
    Surplus = 25,
    /// Life that the opponents' next attacks can take is not paid for a play.
    ShortLife = 26,
    /// A card chosen from a graveyard, a library or exile, or to be cast free, is the best of each tried, none by chance.
    Singles = 27,
    /// A target is chosen for each player that has one, and as many as a total allows.
    EachPlayer = 28,
    /// A planeswalker's ability that loses nothing is used, and an Equipment lying about is put on with the mana left.
    Idle = 29,
    /// A Vehicle is crewed, and a Mount saddled, by the least that is enough.
    Crew = 30,
    /// Cards of the hand are given where that may be none: the dearest onto the battlefield, spares for new cards.
    Rummage = 31,
    /// Cards a play lets the seat play from exile count for it.
    FromExile = 32,
    /// Mana held for an answer keeps a seat among several opponents from its own plays by a share of its worth.
    Develop = 33,
    /// A permanent whose worth the evaluation does not see is cast with mana nothing else uses.
    Unspent = 34,
    /// A spell that exiles itself is no wipe, and one that lets its caster play more is no fog.
    Reads = 35,
    /// An engine or a commander does not attack where a far lesser creature stops it.
    Engines = 36,
    /// A spell with X in its cost waits for an X worth its card.
    SmallX = 37,
    /// An artifact with nothing left to do is spent for its card or land with mana that is left over.
    CashIn = 38,
    /// The seat does not sweep the creatures away while most of them are its own.
    OwnWipe = 39,
    /// Every number of a short range is tried, not the ends and the middle alone.
    Numbers = 40,
    /// A process that may be repeated is looked at one time after the other, never to the end of the library.
    Enough = 41,
    /// Each opposing player a spell may hit is tried beside its likeliest targets.
    Faces = 42,
    /// A mana source or a search for lands is kept while the seat has few lands.
    Ramp = 43,
    /// A spell with any number of targets is tried with a few of them beside all.
    Fewer = 44,
    /// Cards parted into two piles for an opponent are parted evenly.
    Piles = 45,
    /// The tree search does not overrule the cast of a permanent that has no reason to wait.
    Late = 46,
    /// A sorcery that lasts for the turn alone is judged by the attack it makes.
    Strikes = 47,
    /// A land that makes no mana is no mana source until it has found one.
    Sources = 48,
    /// A land is searched for in the seat's own turn as soon as nothing is lost by it, first for a colour it lacks.
    Searches = 49,
    /// No search for an ability that changes nothing, or that moves an Equipment a second time in a step.
    Undone = 50,
    /// Several targets are taken as whole sets in a search and in the games it plays out too, not one alone.
    Sets = 51,
    /// A loop runs until the seat has what it can use of what it makes, not a fixed number of times.
    Rounds = 52,
    /// A card is put aside for a later turn (foretold, plotted, suspended) with mana nothing else uses, and the spell of
    /// a prepared permanent and the payments an effect offers are plays like others.
    Aside = 53,
    /// Two or three spells that use the mana better than the best single one are cast in its place.
    Pairs = 54,
    /// A spell that makes mana is judged by the best permanent its mana casts.
    Rituals = 55,
    /// An ability that costs mana is used as often as the mana allows, not three times a turn.
    Sinks = 56,
    /// What grows as a land enters is cast before the land when the mana is there without it.
    Growing = 57,
    /// A card worth less to the seat than an unseen one is cycled with mana left over.
    Cycles = 59,
    /// An amount shared among targets goes where it kills most, not at one target or by chance.
    Shares = 60,
    /// A gift is promised to the opponent it helps least and joins no set of the other costs.
    Promises = 61,
    /// A simulation and the tree look at the modes and extra costs of a play, and puts all the mana there is into X.
    Looks = 62,
    /// Triggers, replacement effects and cards put back go in the better order.
    Orders = 63,
    /// What a permanent enters as a copy of, and which of two of a legend stays, is what is worth most.
    Gained = 64,
    /// A question of a play made in combat is judged once the combat is over.
    Moments = 65,
    /// A target chosen before the seat's own combat is judged by the attack it leads to.
    Ahead = 66,
    /// Of cards given up or paid with the least and the most valuable ones are tried, none by chance.
    Swaps = 68,
    /// Burn goes at what it kills before what it only scratches, and at a player before that when it kills nothing.
    Burnt = 69,
    /// Creatures attack a planeswalker they take out when it is worth more than their damage, and block for their own.
    Walkers = 70,
    /// A block counts what the planeswalker under attack is worth.
    Guards = 72,
    /// The blocks of a simulation are chosen by arithmetic over the whole combat, not by a few forecasts.
    Reckoned = 73,
    /// Creatures that block together are worth what is left when the attacker's player divides its damage.
    Divided = 74,
    /// Modes that cost mana are compared as the others are: each one and every set the mana pays for.
    Priced = 77,
    /// An X asked for before the seat's own combat is judged by the attack it leads to, as a target is.
    Reach = 78,
    /// Of a creature that cannot attack, or deals no damage, half the toughness counts.
    Walls = 79,
    /// The attack is weighed as a whole ([`super::clash`]): numbers, real evasion, blocks by several, splits.
    Clash = 80,
    /// Twenty-one damage of one commander and ten poison counters are deaths a block is made against.
    OtherDeaths = 81,
    /// Three creatures block together when that kills and two do not.
    Triples = 82,
    /// A creature that regenerates itself for mana the seat has blocks as one that lives.
    Regrowth = 83,
    /// An ability or instant for this turn alone is judged by the attack it makes, as a sorcery is.
    Openers = 84,
    /// Who may block whom is asked of the rules (protection, menace, "can't be blocked"), not read off flying alone.
    Evasion = 85,
    /// A seat whose blocks leave it dead looks at more of them than its budget of forecasts allows.
    LastStand = 86,
    /// A creature that leaves something when it dies is worth that much less in a fight ([`super::leavings`]).
    Leavings = 87,
    /// A creature that deals damage by its toughness fights with that, and one that attacks despite defender attacks.
    Sturdy = 88,
    /// An answer that keeps the seat's creatures from attacking a player costs what that attack is worth
    /// ([`super::truce`]).
    Truce = 89,
    /// Of two spells the mana pays for, the one the other profits from is cast first.
    Order = 90,
    /// Without a land to play, a spell that finds cards is cast before the others the mana still pays for.
    Finders = 91,
    /// The land on the back of a card is played too; one that is a spell on its front only while the lands out do not
    /// pay for what else the seat holds.
    LandFaces = 92,
    /// An Equipment is moved before combat for the attack it makes, not only for the creature it leaves.
    Equips = 93,
    /// Without a look at the next turn, a play that takes the mana of an answer in hand has to beat half the answer's
    /// worth, not all of it.
    Tempo = 94,
    /// A turn that is added or skipped and a loss that is set count before they come ([`super::later`]).
    Due = 98,
    /// The life a fight costs anyway is no price of a trick or an answer cast in it.
    FightLife = 100,
    /// The abilities of a permanent that wait for a state of its own count as the state comes: the level of a Class, a
    /// stone that is harnessed, the charge of a Spacecraft ([`super::later`]).
    Stages = 101,
    /// A play that lets the seat cast a card from its graveyard, exile or library is judged with that card cast.
    Permits = 102,
    /// A card is searched onto the top of the library when nothing better is there to do ([`super::untold`]).
    OnTop = 103,
    /// Mana that is left over looks at the next draws ([`super::untold`]).
    Peeks = 104,
    /// An ability that adds a combat is judged by the end of the turn.
    Again = 105,
    /// After the attack a creature is untapped to block with it.
    Wakes = 106,
    /// A creature the seat goaded attacks another player ([`super::eval::pressure`]).
    Goads = 107,
    /// A trick that draws a card and a spell that takes one back from the graveyard are cast with mana that is left over.
    Recalls = 108,
    /// What a trigger that waits for a step will do counts, and what it brings back is not lost ([`super::later`]).
    Waits = 109,
    /// A turn of another player that the seat will control is worth a turn ([`super::later`]).
    Reins = 110,
    /// The monarch, the initiative, emblems, energy and experience count ([`super::later`]).
    Holds = 111,
    /// Only a creature that lessens the attacks to come stays home for them ([`super::combat::safe_attack`]).
    VainGuard = 112,
    /// Whom the seat goes at is read from what wins games: life, mana and cards in hand beside the table
    /// ([`super::threat::danger`]), by a brain that searches ahead.
    Contender = 113,
    /// An attack goes where the damage no blocker makes a loss lowers an opponent's chance to win most, not away from
    /// blockers by their number ([`super::combat::aims`]).
    Through = 114,
    /// The evaluation weighs each opponent by their chance to win, not the strongest alone.
    Rivals = 115,
    /// Among several opponents a simulation chooses the creatures of an attack, not whom it goes at.
    Steady = 116,
    /// How near a player is to a known combo counts in what they threaten and in their chance to win
    /// ([`super::combo::near`]).
    Nearing = 117,
    /// An opposing permanent counts by the combos that hang on it, and an opponent's standing by the nearest one.
    Pieces = 118,
    /// A spell threatens what the combo it completes does, and a tutor what it finds.
    Stops = 119,
    /// An answer in hand is worth more the nearer an opponent is to a combo.
    Kept = 120,
    /// An instant that removes something waits while a combo lacks a card: the card that completes it shows on the stack.
    Timely = 121,
    /// The seat finds the missing card of its own combo, holds what the combo casts from hand and plays it when it wins
    /// ([`super::combo::plan`]).
    Assemble = 122,
    /// The seat's own pieces of a combo are not given up or risked for less.
    Shield = 123,
    /// An instant that holds blockers off for the turn is judged before combat by the attack it makes.
    Parted = 124,
    /// A planeswalker's ability that costs no loyalty is used when it brings the seat as much as any opponent.
    Level = 125,
    /// A play that takes the mana of an instant answer in hand costs more the nearer an opponent is to a combo.
    Reserve = 126,
    /// The seat answers its own spells and abilities where its combo needs it ([`super::combo::rounds`]).
    Echo = 127,
    /// The seat goes round its combos that win in combat ([`super::combo::assault`]).
    Assault = 128,
    /// Life counts for less the nearer one commander's damage is to losing the game, and a commander that gets through
    /// for the rest of it is lethal.
    Danger = 130,
    /// The next attack is read with the rules on who may block whom, beyond flying and menace.
    Unblocked = 131,
    /// The next attack tramples over its blockers.
    Trample = 132,
    /// Cards that may be used from a graveyard count as part of a card in hand.
    Graves = 133,
    /// Burn spells in hand that kill an opponent together are cast at them ([`super::volley`]).
    Volley = 134,
    /// The mana of a counterspell is worth little while no opponent holds a card it could stop.
    Unneeded = 135,
    /// A creature that dies in the combat under way costs next to nothing to give up.
    Doomed = 136,
    /// Triggers of attacking are worth what they do on a copy of the game, and win before blocks where they kill.
    Onset = 138,
    /// Attackers are exerted, and enlist creatures that stay home, where that gains ([`super::charge`]).
    Effort = 139,
    /// The sources that pay leave the colours of what else the seat holds ([`super::purse`]).
    Purse = 140,
    /// An effect that may be ended or ignored for a payment is, where that gains something.
    Relief = 141,
    /// Lands that stay tapped and a turn without spells cost the mana they take ([`super::bound`]).
    Bound = 142,
    /// A combo goes round too where its pieces leave and come back, pay for each other or are copies, and one that draws
    /// the library goes on until what wins lies in hand ([`super::combo::rounds`]).
    Circles = 143,
    /// An effect that untaps permanents untaps the seat's own, what makes mana first.
    Untaps = 144,
    /// A combo that lies whole is broken while a piece of it waits on the stack ([`super::combo::stops::last_chance`]).
    LastChance = 145,
    /// In a duel a creature that would hold back as much as it deals does not attack
    /// ([`super::combat::plan_attack`]).
    Sentries = 146,
    /// The other seats of a simulation answer what a play asks them (modes, cards, yes or no) for themselves, not at
    /// random ([`super::sim::Search::quick`]).
    Replies = 147,
    /// Cards of the hand that go on top of the library are drawn again: those the seat cannot use before then go
    /// ([`super::needs::Needs::later`]).
    PutBack = 148,
    /// A creature that leaves the battlefield in this turn's end step anyway is worth next to nothing in a fight
    /// ([`super::leavings::passing`]).
    Passing = 149,
    /// Answers that bring the seat different cards it has seen are told apart by what it needs, not by their number
    /// alone ([`super::needs::brought`]).
    Prized = 150,
    /// The defenders an attack is weighed against give up what it takes to live, also where no single block saves them
    /// ([`super::clash::better_attack`]).
    Chumps = 151,
    /// A card drawn unseen in a simulation counts as what the library holds on average, not as the one that came
    /// ([`super::threat::average_draw`]).
    Drawn = 152,
    /// The mana of an answer is worth no more than what the opponents can cast next ([`super::priority::hold_cost`]).
    Stakes = 154,
    /// Before its own combat the seat reads its attack against the creatures that are untapped now
    /// ([`super::eval::Field::pressure`]).
    Ready = 155,
    /// Among several opponents the seat's own life counts for more: each of them may come for it ([`super::eval::own_life`]).
    Beset = 156,
    /// Among several opponents an attack to come that kills the seat costs a share of all the seat has, and so more than
    /// any it lives through ([`super::eval::Terms::fallen`]).
    Deadly = 157,
    /// Among several opponents the next attack at the seat counts a third of the power its creatures would stop
    /// ([`super::eval::Field`]).
    Breach = 158,
    /// Among several opponents an attack to come costs the share of all the seat has that seats facing one as hard lost of
    /// their games before their next turn, whether it kills by itself or not ([`super::eval::Terms::fallen`]).
    Looming = 159,
}
}

/// The rules past the knob `sense` that met their bar: they play wherever all up to [`FIRST_ON_TRIAL`] do.
const ACCEPTED: [u8; 5] = [148, 149, 150, 151, 152];

/// Whether the current thread plays by `rule`.
pub fn follows(rule: Rule) -> bool {
    let (knobs, number) = (knobs(), f64::from(rule as u8));
    // Rules are whole numbers: half a step tells two apart.
    let alone = knobs.only < 0.5 || number < 80.0 || (knobs.only - number).abs() < 0.5;
    let is = |pack: f64| (knobs.pack - pack).abs() < 0.5;
    let left_out = (knobs.without - number).abs() < 0.5
        || knobs.pack > 0.5 && (is(pack_of(rule)) || is(PACKS) && new(rule));
    let aims = !matches!(rule as u8, 113..=116) || knobs.aim > 0.5 || !looks_ahead();
    // 1 for both halves, 2 for the combos of others alone, 3 for the seat's own.
    let half = |half: f64| (knobs.combos - 1.0).abs() < 0.5 || (knobs.combos - half).abs() < 0.5;
    let combos = match rule as u8 {
        117..=121 => half(2.0),
        122 | 123 | 127 | 128 | 143 => half(3.0),
        126 => knobs.answers > if looks_ahead() { 1.5 } else { 0.5 },
        _ => true,
    };
    // What goes round a combo plays wherever the seat goes for its own.
    let since = if matches!(rule, Rule::Circles) {
        Rule::Assault as u8
    } else {
        rule as u8
    };
    let accepted =
        ACCEPTED.contains(&(rule as u8)) || matches!(rule, Rule::Beset) && !looks_ahead();
    let plays = knobs.sense >= f64::from(since)
        || knobs.sense >= f64::from(FIRST_ON_TRIAL) && accepted
        || knobs.trial & on_trial(u32::from(rule as u8)) != 0;
    plays && !left_out && alone && aims && combos
}

/// The packs of rules there are; one of them is left out whole by the knob `pack`.
pub const PACKS: f64 = 12.0;

/// Whether `rule` came after the last release: together they are the last pack, which plays as the released bots do.
fn new(rule: Rule) -> bool {
    matches!(rule as u8, 73 | 74 | 87..=89 | 98 | 100..)
}

/// The pack `rule` belongs to: 1 plays at priority (53 to 59, from 90, 134, 135, 140 to 142, 144 and 154), 2
/// answers to a play's other questions (60 to 69, 148 and 150), 3 planeswalkers and the evaluation (70 to 79, 125, 130 to
/// 133, 152 and 155 to 159), 4 combat (80 to 89, 112, 124, 136, 138, 139, 149 and 151), 5 blocks by arithmetic (73 and 74), 6 what a play gives up or
/// sets for later (87 to 89 and 98), 7 what comes later (101 and 109 to 111), 8 the rest of the turn (100, 102 and 105 to
/// 107), 9 what no zone shows (103, 104 and 108), 10 the combos of others (117 to 121, 126 and 145), 11 the seat's own
/// (122, 123, 127, 128 and 143); 0 for the rules before them. The last pack is those that are new since the last
/// release, whatever else they belong to.
fn pack_of(rule: Rule) -> f64 {
    match rule as u8 {
        60..=69 | 148 | 150 => 2.0,
        73 | 74 => 5.0,
        87..=89 | 98 => 6.0,
        70..=79 | 125 | 130..=133 | 152 | 155..=159 => 3.0,
        80..=89 | 112 | 124 | 136 | 138 | 139 | 149 | 151 => 4.0,
        101 | 109..=111 => 7.0,
        103 | 104 | 108 => 9.0,
        117..=121 | 126 | 145 => 10.0,
        122 | 123 | 127 | 128 | 143 => 11.0,
        134 | 135 | 140..=142 | 144 | 154 => 1.0,
        100.. => 8.0,
        53.. => 1.0,
        _ => 0.0,
    }
}

impl Knobs {
    /// The knobs bots play with, `rule` followed for certain or left out.
    pub fn playing(rule: Rule, follow: bool) -> Knobs {
        let number = u32::from(rule as u8);
        Knobs {
            trial: if follow { on_trial(number) } else { 0 },
            without: if follow {
                Knobs::TUNED.without
            } else {
                f64::from(number)
            },
            ..Knobs::TUNED
        }
    }

    /// The hand-set constants before tuning.
    pub const HAND_SET: Knobs = Knobs {
        margin: 0.25,
        ramp: 4.0,
        ramp_until: 5.0,
        instant_wait: 1.0,
        flash_wait: 2.0,
        tap_out: 1.0,
        reactive: 0.25,
        hold_base: 4.0,
        hold_per_card: 1.6,
        hold_combo: 10.0,
        combos: 0.0,
        hold_decay: 0.5,
        wipe: 1.4,
        counter: 1.0,
        removal: 0.8,
        fog: 0.6,
        burn: 0.5,
        trick: 0.35,
        trade_up: 0.6,
        wall: 8.0,
        lethal_hit: 500.0,
        lands_wanted: 6.0,
        archenemy: 1.0,
        rival: 0.4,
        spread: 0.2,
        keen: 1.0,
        rivals: 1.0,
        sense: 129.0,
        without: 0.0,
        only: 0.0,
        pack: 0.0,
        aim: 1.0,
        winner: 0.0,
        winner_aim: 2.0,
        winner_from: 0.25,
        answers: 0.0,
        reserve: 30.0,
        trial: 0,
    };

    /// The constants every brain plays with.
    pub const TUNED: Knobs = Knobs::HAND_SET;
}

thread_local! {
    static KNOBS: Cell<Knobs> = const { Cell::new(Knobs::TUNED) };
}

/// The constants the current thread plays with.
pub fn knobs() -> Knobs {
    KNOBS.with(Cell::get)
}

/// Runs `work` with `knobs` on the current thread, then restores the constants it had.
pub fn with_knobs<T>(knobs: Knobs, work: impl FnOnce() -> T) -> T {
    lent(&KNOBS, knobs, work)
}

#[cfg(test)]
mod tests {
    //! Goal: a thread plays with the tuned constants unless a tuner swaps others in for a while, and the rule named is
    //! left out alone.
    use mtg_core::ids::PlayerId;

    use super::super::Seen;
    use super::super::eval::facing;
    use super::*;
    use crate::scenario::Scenario;

    #[test]
    fn swapped_constants_last_only_while_the_work_runs() {
        assert_eq!(knobs(), Knobs::TUNED);
        let mut other = Knobs::TUNED;
        other.margin += 1.0;
        let seen = with_knobs(other, knobs);
        assert_eq!(seen, other);
        assert_eq!(knobs(), Knobs::TUNED);
    }

    #[test]
    fn a_rule_is_followed_up_to_the_sense_unless_it_is_left_out() {
        let plays = |sense: f64, without: f64| {
            let mut knobs = Knobs::TUNED;
            (knobs.sense, knobs.without) = (sense, without);
            let rules = [Rule::SureKill, Rule::Rounds, Rule::Walkers];
            with_knobs(knobs, || rules.map(follows))
        };
        assert_eq!(plays(99.0, 0.0), [true, true, true]);
        assert_eq!(plays(52.0, 0.0), [true, true, false]);
        assert_eq!(plays(99.0, 52.0), [true, false, true]);
        assert_eq!(plays(52.0, 2.0), [false, true, false]);
    }

    #[test]
    fn a_pack_is_left_out_whole() {
        let rules = [
            Rule::Rounds,
            Rule::Pairs,
            Rule::Tempo,
            Rule::Burnt,
            Rule::Guards,
            Rule::Divided,
            Rule::Clash,
        ];
        let plays = |pack: f64| {
            let mut knobs = Knobs::TUNED;
            knobs.pack = pack;
            with_knobs(knobs, || rules.map(follows))
        };
        assert_eq!(plays(0.0), [true; 7]);
        assert_eq!(plays(1.0), [true, false, false, true, true, true, true]);
        assert_eq!(plays(2.0), [true, true, true, false, true, true, true]);
        assert_eq!(plays(3.0), [true, true, true, true, false, true, true]);
        assert_eq!(plays(4.0), [true, true, true, true, true, true, false]);
        assert_eq!(plays(5.0), [true, true, true, true, true, false, true]);
        assert_eq!(plays(PACKS), plays(5.0));
    }

    #[test]
    fn a_brain_that_searches_ahead_aims_by_the_table_only_when_told() {
        let rules = [
            Rule::VainGuard,
            Rule::Contender,
            Rule::Through,
            Rule::Rivals,
            Rule::Steady,
        ];
        let engine = Scenario::new(3).build().unwrap();
        let seen = Seen::new(engine.state(), PlayerId::from_index(0));
        let plays = |ahead: bool, aim: f64| {
            let knobs = Knobs {
                aim,
                ..Knobs::TUNED
            };
            with_knobs(knobs, || facing(&seen, ahead, || rules.map(follows)))
        };
        assert_eq!(plays(true, 0.0), [true, false, false, false, false]);
        assert_eq!(plays(true, 1.0), [true; 5]);
        assert_eq!(plays(false, 0.0), [true; 5]);
    }

    #[test]
    fn a_life_among_several_counts_more_for_a_brain_that_does_not_search() {
        for seats in 2..=5 {
            let engine = Scenario::new(seats).build().unwrap();
            let seen = Seen::new(engine.state(), PlayerId::from_index(0));
            let loss = |ahead: bool, follow: bool| {
                let knobs = Knobs::playing(Rule::Beset, follow);
                let own = || super::super::eval::own_loss(20, 5);
                with_knobs(knobs, || facing(&seen, ahead, own))
            };
            let plays = |ahead: bool| {
                with_knobs(Knobs::TUNED, || {
                    facing(&seen, ahead, || super::super::eval::own_loss(20, 5))
                })
            };
            assert!((plays(false) - loss(false, true)).abs() < 1e-9);
            assert!((plays(true) - loss(true, false)).abs() < 1e-9);
            assert_eq!(loss(false, true) > loss(false, false), seats > 2, "{seats}");
        }
    }

    #[test]
    fn a_number_without_a_rule_is_known() {
        let missing = [0.0, 3.0, 67.0, 71.5, 200.0, -1.0];
        assert!(missing.into_iter().all(|number| !names_rule(number)));
        let rules = [Rule::OwnBlockers, Rule::Rounds, Rule::Walkers];
        assert!(
            rules
                .into_iter()
                .all(|rule| names_rule(f64::from(rule as u8)))
        );
    }
}
