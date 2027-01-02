//! A bot that always picks uniformly at random among the legal options it is offered.

use std::hash::{Hash, Hasher};

use mtg_cards::spend::SpendOn;
use mtg_core::color::Color;
use mtg_core::ids::ObjectId;
use mtg_core::mana::{ManaCost, ManaType, PHYREXIAN_LIFE, Resolution};
use mtg_engine::choose::{
    CardsChoice, CardsOptions, CostsChoice, CostsOptions, CountersChoice, CountersOptions,
    DivideChoice, DivideOptions, ModeChoice, NumberChoice, NumberOptions, OptionChoice,
    OrderChoice, ReplacementChoice, ScryChoice, Target, TargetChoice, TriggersChoice, YesNoChoice,
    YesNoOptions,
};
use mtg_engine::combat::AttackTarget;
use mtg_engine::decision::{
    Answer, AttackOptions, BlockOptions, DamageOptions, DecisionKind, MulliganChoice, PayChoice,
    PayOptions, PriorityAction, PriorityOptions,
};
use mtg_engine::error::IllegalAnswer;
use mtg_engine::hash::StableHasher;
use mtg_engine::help::{Convoked, Used, reduce, without_tapped};
use mtg_engine::mana::{ManaOption, ManaSource, Payment, check_payment};
use mtg_engine::rng::GameRng;
use mtg_engine::spend::Restricted;
use mtg_engine::turn::Step;
use mtg_engine::zones::Zone;
use mtg_engine::{Decision, Engine, EngineError, Event, GameState};

use crate::windows::{Mode, SeatWindows, Side, Stop};

/// Picks random legal answers from a seeded generator, so a bot game is reproducible from its seed.
#[derive(Debug, Clone)]
pub struct RandomBot {
    rng: GameRng,
    partial_payments: bool,
    symbol_choices: bool,
    taxed: Taxed,
    repeats: Repeats,
    /// The card whose plays the bot prefers at priority ([`RandomBot::favouring`]).
    favoured: Option<String>,
}

/// Where the bot is in declaring an attack that costs mana.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Taxed {
    /// No attack with a cost is waiting for its payment.
    Idle,
    /// The last answer declared an attack that costs mana, so the next decision is the payment of it.
    Paying,
    /// The payment of that attack was backed out of: the declaration that comes back must not repeat it.
    BackedOut,
}

/// An attack as the declaration lists it: each attacker and what it attacks.
type Attack = Vec<(ObjectId, AttackTarget)>;

/// `attackers` without its last creatures that are not required to attack, as few as leave a declaration the rules
/// accept (a creature that attacks only beside others goes with them); `None` once only required ones are left, which
/// cost nothing (a requirement never makes a player pay, CR 508.1d).
fn smaller_attack(
    options: &AttackOptions,
    attackers: &[(ObjectId, AttackTarget)],
) -> Option<Attack> {
    let mut smaller = attackers.to_vec();
    loop {
        let at = smaller
            .iter()
            .rposition(|(object, _)| !options.required.contains(object))?;
        smaller.remove(at);
        if options.accepts(&smaller) {
            return Some(smaller);
        }
    }
}

/// One creature the bot would attack with, the defender it picked and what that costs it (CR 508.1h).
struct Pick<'a> {
    object: ObjectId,
    target: AttackTarget,
    tax: Option<&'a ManaCost>,
    required: bool,
}

/// `picks` as a declaration cut back to the `mana` its player surely has: the creatures that attack for nothing stay
/// and the taxed ones that are not required are dropped last to first until the tax fits, so a crowd of creatures
/// that a tax holds back still attacks where it is free. The flag tells whether the declaration still costs mana. One
/// pass over the picks: a board of thousands of tokens must not make the bot's turn quadratic.
fn within_budget(picks: &[Pick<'_>], mana: u32) -> (Attack, bool) {
    let mut owed: u32 = picks
        .iter()
        .filter_map(|pick| pick.tax)
        .map(ManaCost::mana_value)
        .fold(0, u32::saturating_add);
    let mut keep = vec![true; picks.len()];
    for (at, pick) in picks.iter().enumerate().rev() {
        if owed <= mana {
            break;
        }
        if let Some(tax) = pick
            .tax
            .filter(|tax| !pick.required && tax.mana_value() > 0)
        {
            keep[at] = false;
            owed = owed.saturating_sub(tax.mana_value());
        }
    }
    let kept = picks.iter().zip(&keep).filter(|(_, keep)| **keep);
    let taxed = kept
        .clone()
        .any(|(pick, _)| pick.tax.is_some_and(|tax| !tax.symbols().is_empty()));
    let attack = kept.map(|(pick, _)| (pick.object, pick.target)).collect();
    (attack, taxed)
}

/// `attack` cut back to the mana its player surely has (`AttackOptions::mana`, CR 508.1h): its taxed creatures that are
/// not required are dropped last to first until the tax fits ([`within_budget`]), and a declaration the rules no longer
/// accept becomes the plain legal attack. A declaration that costs nothing is kept as it is.
pub fn affordable_attack(options: &AttackOptions, attack: &[(ObjectId, AttackTarget)]) -> Attack {
    if options.cost_of(attack).symbols().is_empty() {
        return attack.to_vec();
    }
    let picks: Vec<Pick<'_>> = attack
        .iter()
        .map(|(object, target)| Pick {
            object: *object,
            target: *target,
            tax: options
                .attackers
                .iter()
                .find(|option| option.object == *object)
                .and_then(|option| option.tax.iter().find(|(taxed, _)| taxed == target))
                .map(|(_, cost)| cost),
            required: options.required.contains(object),
        })
        .collect();
    let (kept, _) = within_budget(&picks, options.mana);
    if options.accepts(&kept) {
        kept
    } else {
        options.legal_attack()
    }
}

/// `blocks` without every block of its last creature that is not required to block, cut back to a declaration the
/// rules accept (an attacker left with too few blockers loses them, else what the rules require). `None` once the
/// declaration is what the rules require, which costs nothing (a requirement never makes a player pay, CR 509.1d).
fn smaller_block(options: &BlockOptions, blocks: &[(ObjectId, ObjectId)]) -> Option<Block> {
    let legal = options.legal_blocks();
    if blocks == legal.as_slice() {
        return None;
    }
    let (blocker, _) = blocks
        .iter()
        .rev()
        .find(|(blocker, _)| !options.required.contains(blocker))?;
    let mut smaller: Block = blocks
        .iter()
        .copied()
        .filter(|(other, _)| other != blocker)
        .collect();
    for (attacker, needed) in &options.min_blockers {
        if smaller.iter().filter(|(_, a)| a == attacker).count() < *needed {
            smaller.retain(|(_, a)| a != attacker);
        }
    }
    Some(if options.accepts(&smaller) {
        smaller
    } else {
        legal
    })
}

/// A block as the declaration lists it: each blocker and the attacker it blocks.
type Block = Vec<(ObjectId, ObjectId)>;

thread_local! {
    /// Answers [`apply_answer`] applied on this thread ([`applied`]).
    static APPLIED: std::cell::Cell<u64> = const { std::cell::Cell::new(0) };
}

/// The answers [`apply_answer`] applied on this thread so far: the work the searches did, the same on every machine.
pub fn applied() -> u64 {
    APPLIED.with(std::cell::Cell::get)
}

/// Applies a bot's `answer` to the `decision` it answers.
///
/// An attack or a block the engine refuses because its player cannot pay for it (CR 508.1h, 509.1d) is taken back
/// one creature at a time, the creatures that are not required first, until the engine accepts it; so a game of bots
/// never fails on the cost of attacking or blocking, whatever mana its attack budget (`AttackOptions::mana`) left out
/// of account or its random block never counted. A pick for a cost by total power or mana value (crew, collect
/// evidence) refused as too little takes every card offered, which the engine asked only because together they have
/// enough. The engine is untouched by a refusal.
pub fn apply_answer(
    engine: &mut Engine,
    decision: &Decision,
    answer: Answer,
) -> Result<Vec<Event>, EngineError> {
    let mut answer = answer;
    APPLIED.with(|cell| cell.set(cell.get() + 1));
    // The sets of alike cards are tried from the random first pick to the last, then once more from the first set.
    let mut wrapped = false;
    loop {
        let refused = match engine.apply(answer.clone()) {
            Err(
                error @ EngineError::Illegal(
                    IllegalAnswer::AttackUnaffordable(_)
                    | IllegalAnswer::BlockUnaffordable(_)
                    | IllegalAnswer::TooLittlePower { .. }
                    | IllegalAnswer::TooLittleValue { .. }
                    | IllegalAnswer::TooFewCardTypes { .. }
                    | IllegalAnswer::WrongPick(
                        R5518_ALIKE_SAME_NAME
                        | R5518_ALIKE_SHARE_COLOR
                        | R702_ALIKE_SHARE_CARD_TYPE
                        | R6012_ALIKE_SHARE_CREATURE_TYPE
                        | R112_ONE_GRAVEYARD,
                    ),
                ),
            ) => error,
            result => return result,
        };
        let smaller = match (&decision.kind, &answer) {
            // Cards of several graveyards: as many of the first card's owner's, else of the first owner with enough.
            (DecisionKind::ChooseCards(options), Answer::ChooseCards(CardsChoice(cards)))
                if matches!(
                    refused,
                    EngineError::Illegal(IllegalAnswer::WrongPick(R112_ONE_GRAVEYARD))
                ) =>
            {
                let narrowed = r112_one_owner(options, engine.state(), cards.first().copied());
                let size = cards
                    .len()
                    .clamp(narrowed.min as usize, narrowed.max as usize);
                let next: Vec<ObjectId> = narrowed.from.iter().copied().take(size).collect();
                (next != *cards && narrowed.from.len() < options.from.len())
                    .then_some(Answer::ChooseCards(CardsChoice(next)))
            }
            (DecisionKind::ChooseCards(options), Answer::ChooseCards(CardsChoice(cards)))
                if matches!(refused, EngineError::Illegal(IllegalAnswer::WrongPick(_))) =>
            {
                r5518_next_set(&options.from, cards)
                    .or_else(|| {
                        (!std::mem::replace(&mut wrapped, true))
                            .then(|| options.from.iter().take(cards.len()).copied().collect())
                    })
                    .map(|next| Answer::ChooseCards(CardsChoice(next)))
            }
            (DecisionKind::ChooseCards(options), Answer::ChooseCards(CardsChoice(cards)))
                if cards.len() < options.from.len()
                    && options.total.is_none()
                    && takes_all(options) =>
            {
                Some(Answer::ChooseCards(CardsChoice(options.from.clone())))
            }
            (DecisionKind::DeclareBlockers(options), Answer::DeclareBlockers(blocks)) => {
                smaller_block(options, blocks).map(Answer::DeclareBlockers)
            }
            (DecisionKind::DeclareAttackers(options), Answer::DeclareAttackers(attackers)) => {
                smaller_attack(options, attackers).map(Answer::DeclareAttackers)
            }
            (
                DecisionKind::DeclareAttackers(options),
                Answer::DeclareExerting {
                    attackers, exert, ..
                },
            ) => smaller_attack(options, attackers).map(|smaller| {
                let exert = exert
                    .iter()
                    .copied()
                    .filter(|object| smaller.iter().any(|(attacker, _)| attacker == object))
                    .collect();
                w11a_declaration(smaller, exert)
            }),
            _ => None,
        };
        match smaller {
            Some(smaller) => answer = smaller,
            None => return Err(refused),
        }
    }
}

/// The refusal of a pick of cards that are not alike as the cost asks (`IllegalAnswer::WrongPick`).
const R5518_ALIKE_SAME_NAME: &str = "cards with the same name";
/// The refusal of a pick of cards that share no color.
const R5518_ALIKE_SHARE_COLOR: &str = "cards that share a color";
/// The refusal of a pick of cards that share no card type (Craft with two that share a card type).
const R702_ALIKE_SHARE_CARD_TYPE: &str = "cards that share a card type";
/// The refusal of a pick of objects that share no creature type (a behold before its type is chosen).
const R6012_ALIKE_SHARE_CREATURE_TYPE: &str = "objects that share a creature type";

/// Whether a pick of cards may take every card offered: its upper bound reaches them all.
fn takes_all(options: &CardsOptions) -> bool {
    usize::try_from(options.max).is_ok_and(|max| max >= options.from.len())
}

/// The next set of as many of `from` as `picked`, in the order of `from` (the next combination), `None` after the last:
/// a pick refused because its cards are not alike tries the sets one after another.
fn r5518_next_set(from: &[ObjectId], picked: &[ObjectId]) -> Option<Vec<ObjectId>> {
    let mut at: Vec<usize> = picked
        .iter()
        .map(|id| from.iter().position(|offered| offered == id))
        .collect::<Option<_>>()?;
    at.sort_unstable();
    let size = at.len();
    let last = (0..size).rev().find(|&i| at[i] < from.len() - size + i)?;
    at[last] += 1;
    for i in last + 1..size {
        at[i] = at[i - 1] + 1;
    }
    Some(at.into_iter().map(|i| from[i]).collect())
}

/// The answer that declares `attackers` and exerts `exert`: a plain declaration while nothing is exerted.
pub fn w11a_declaration(attackers: Attack, exert: Vec<ObjectId>) -> Answer {
    if exert.is_empty() {
        Answer::DeclareAttackers(attackers)
    } else {
        Answer::DeclareExerting {
            attackers,
            exert,
            bands: Vec::new(),
            r114_enlist: Vec::new(),
        }
    }
}

/// A way to produce one mana while paying: floating mana or a tap.
enum Supply {
    Floating(ManaType),
    Restricted(Restricted),
    Tap(ManaSource, ManaType),
}

/// The restricted mana in the pool that the payment may spend.
fn allowed_restricted(options: &PayOptions) -> impl Iterator<Item = Restricted> + '_ {
    options
        .pool
        .restricted()
        .iter()
        .filter(|unit| options.spend.allows(&unit.only))
        .cloned()
}

impl Supply {
    fn mana(&self) -> ManaType {
        match self {
            Supply::Floating(m) | Supply::Tap(_, m) => *m,
            Supply::Restricted(unit) => unit.mana,
        }
    }

    /// Whether the mana may pay a generic part: such mana of CR 112 (a unit or a source that adds it) may not.
    fn pays_generic(&self, options: &PayOptions) -> bool {
        match self {
            Supply::Floating(_) => true,
            Supply::Restricted(unit) => !unit.only.contains(&SpendOn::R112NotGeneric),
            Supply::Tap(source, mana) => !options.sources.iter().any(|o| {
                o.source == *source
                    && o.produces == *mana
                    && o.only.contains(&SpendOn::R112NotGeneric)
            }),
        }
    }
}

/// Every action a priority decision offers, passing first; the bot picks one of them at random.
pub(crate) fn priority_actions(options: &PriorityOptions) -> Vec<PriorityAction> {
    let mut actions = vec![PriorityAction::Pass];
    actions.extend(
        options
            .playable_lands
            .iter()
            .map(|o| PriorityAction::PlayLand(*o)),
    );
    // A land face of a modal double-faced card is played as that face, the back one included.
    actions.extend(
        options
            .faces
            .iter()
            .filter(|option| option.land)
            .map(|option| PriorityAction::PlayLandFace(option.card, option.face)),
    );
    actions.extend(
        options
            .castable
            .iter()
            .map(|o| PriorityAction::CastSpell(*o)),
    );
    actions.extend(
        options
            .mana_abilities
            .iter()
            .map(|m| PriorityAction::ActivateMana(m.source)),
    );
    actions.extend(
        options
            .abilities
            .iter()
            .map(|a| PriorityAction::Activate(*a)),
    );
    actions.extend(
        options
            .suspendable
            .iter()
            .map(|o| PriorityAction::Suspend(*o)),
    );
    actions.extend(
        options
            .foretellable
            .iter()
            .map(|o| PriorityAction::Foretell(*o)),
    );
    actions.extend(options.plottable.iter().map(|o| PriorityAction::Plot(*o)));
    actions.extend(
        options
            .r120_discardable
            .iter()
            .map(|o| PriorityAction::R120Discard(*o)),
    );
    actions.extend(
        options
            .turnable
            .iter()
            .map(|o| PriorityAction::TurnFaceUp(*o)),
    );
    actions.extend(
        options
            .faces
            .iter()
            .filter(|option| option.prepared)
            .map(|option| PriorityAction::CastPrepared(option.card)),
    );
    if options.companion {
        actions.push(PriorityAction::BringCompanion);
    }
    actions
}

/// The object a play of the priority decision is about, when it is a play of one card: casting, playing, suspending,
/// foretelling or turning it face up, or activating one of its abilities.
fn played_object(action: &PriorityAction) -> Option<ObjectId> {
    match action {
        PriorityAction::PlayLand(object)
        | PriorityAction::PlayLandFace(object, _)
        | PriorityAction::CastSpell(object)
        | PriorityAction::Suspend(object)
        | PriorityAction::Foretell(object)
        | PriorityAction::Plot(object)
        | PriorityAction::R120Discard(object)
        | PriorityAction::TurnFaceUp(object)
        | PriorityAction::CastPrepared(object) => Some(*object),
        PriorityAction::ActivateMana(source) => Some(source.object),
        PriorityAction::Activate(ability) => Some(ability.object),
        _ => None,
    }
}

/// Most times the bot activates one ability of one source in one step, however much each activation changes: an
/// ability that is free (an `{X}` at X = 0, a mana ability that pays its cost back) is offered again and again, and a
/// table of bots that each take it with chance n / (n + 1) passes a step only after a number of rounds that grows with
/// the power of the seats.
pub const STEP_REPEATS: u32 = 3;

/// What a bot that is shown the game ([`RandomBot::choose_in`]) activated in the step it is in.
///
/// It holds back an activation of an ability it already activated in the step when the table looks as it did when it
/// last chose that ability (the activation changed nothing [`observable`] reads), or once it has taken it
/// [`STEP_REPEATS`] times.
#[derive(Debug, Clone, Default)]
struct Repeats {
    /// The turn and step the record is of.
    step: Option<(u32, Step)>,
    /// Each activation taken in the step: how often, and what the table looked like when it was last chosen.
    taken: Vec<(PriorityAction, u32, u64)>,
}

impl Repeats {
    /// Starts a new record when `state` is in another step than the last one seen.
    fn enter(&mut self, state: &GameState) {
        let step = Some((state.turn().number(), state.turn().step()));
        if self.step != step {
            self.step = step;
            self.taken.clear();
        }
    }

    /// Whether `action` is an activation to hold back now; `seen` caches the look of the table.
    fn holds_back(
        &self,
        action: &PriorityAction,
        state: &GameState,
        seen: &mut Option<u64>,
    ) -> bool {
        let Some((_, count, before)) = self.taken.iter().find(|(taken, ..)| taken == action) else {
            return false;
        };
        *count >= STEP_REPEATS || *seen.get_or_insert_with(|| observable(state)) == *before
    }

    /// Records `action` when it is an activation; `seen` is the look of the table if it was already worked out.
    fn taken(&mut self, action: &PriorityAction, state: &GameState, seen: Option<u64>) {
        if !matches!(
            action,
            PriorityAction::Activate(_) | PriorityAction::ActivateMana(_)
        ) {
            return;
        }
        let look = seen.unwrap_or_else(|| observable(state));
        match self.taken.iter_mut().find(|(taken, ..)| taken == action) {
            Some((_, count, before)) => {
                *count += 1;
                *before = look;
            }
            None => self.taken.push((action.clone(), 1, look)),
        }
    }
}

/// A fingerprint of what an activation can change that a player sees or values: the players (life, mana pool,
/// counters), every object outside the stack with its zone, place and state, and the continuous effects. The stack,
/// the counters of ids and timestamps and the turn's tallies are left out, so an activation that resolves to nothing
/// leaves it as it was.
/// The picked targets whose taxes can be paid for together and that fit the total the options set ("with total power 10 or less"), the smallest values first;
/// all of them when the options set none. The engine offers only sets whose smallest values reach the least count.
pub fn rmt1_within_total(
    options: &mtg_engine::choose::TargetOptions,
    picked: Vec<Target>,
) -> Vec<Target> {
    let mut paid: Vec<Target> = Vec::new();
    for target in picked {
        paid.push(target);
        if !options.ce8_pays_for(&paid) {
            paid.pop();
        }
    }
    let picked = paid;
    let Some(total) = &options.total else {
        return picked;
    };
    let value = |target: &Target| {
        options
            .legal
            .iter()
            .position(|legal| legal == target)
            .and_then(|at| total.values.get(at).copied())
            .unwrap_or(i32::MAX)
    };
    let mut sorted = picked;
    sorted.sort_by_key(value);
    let mut sum = 0i64;
    sorted
        .into_iter()
        .take_while(|target| {
            sum += i64::from(value(target));
            sum <= i64::from(total.most)
        })
        .collect()
}

/// The refusal of a pick for a cost that takes its cards from one graveyard ("Exile two cards from a single graveyard").
const R112_ONE_GRAVEYARD: &str = "cards from a single graveyard";

/// Whether the choice of cards is a cost that takes them all from one graveyard, as its question says.
pub fn r112_one_graveyard(options: &CardsOptions) -> bool {
    options.text.contains(" from a single graveyard")
}

/// The options of a choice from a single graveyard cut to the cards of one owner who has as many as the least count:
/// the owner of `first` when they have enough, else the first in the order offered, so any pick is legal; the options
/// unchanged when no owner has enough.
pub fn r112_one_owner(
    options: &CardsOptions,
    state: &GameState,
    first: Option<ObjectId>,
) -> CardsOptions {
    let owner = |id: ObjectId| state.object(id).map(mtg_engine::object::GameObject::owner);
    let of = |player| -> Vec<ObjectId> {
        options
            .from
            .iter()
            .copied()
            .filter(|id| owner(*id) == Some(player))
            .collect()
    };
    let enough = |cards: &Vec<ObjectId>| !cards.is_empty() && cards.len() >= options.min as usize;
    let from = first.and_then(owner).map(of).filter(enough).or_else(|| {
        options
            .from
            .iter()
            .filter_map(|id| owner(*id))
            .map(of)
            .find(enough)
    });
    let Some(from) = from else {
        return options.clone();
    };
    let max = options
        .max
        .min(u32::try_from(from.len()).unwrap_or(u32::MAX));
    CardsOptions {
        from,
        max,
        min: options.min.min(max),
        ..options.clone()
    }
}

/// The options of a choice of cards with different names, cut to the first card of each name, so any pick is legal.
fn rmt1_one_per_name(options: &CardsOptions, state: &GameState) -> CardsOptions {
    let mut seen: Vec<&str> = Vec::new();
    let mut from = Vec::new();
    for id in &options.from {
        let name = state.object(*id).map(|object| object.card().name.as_str());
        if name.is_none_or(|name| !seen.contains(&name)) {
            seen.extend(name);
            from.push(*id);
        }
    }
    let max = options
        .max
        .min(u32::try_from(from.len()).unwrap_or(u32::MAX));
    CardsOptions {
        from,
        max,
        min: options.min.min(max),
        ..options.clone()
    }
}

fn observable(state: &GameState) -> u64 {
    let mut hasher = StableHasher::default();
    state.players().hash(&mut hasher);
    let mut zones = vec![Zone::Battlefield, Zone::Exile, Zone::PhasedOut];
    for player in state.players() {
        let id = player.id();
        zones.extend([
            Zone::Library(id),
            Zone::Hand(id),
            Zone::Graveyard(id),
            Zone::Command(id),
        ]);
    }
    for zone in zones {
        state.zone(zone).len().hash(&mut hasher);
        for id in state.zone(zone) {
            id.hash(&mut hasher);
            state.object(*id).hash(&mut hasher);
        }
    }
    // Each effect by what it does, not by its id, timestamp or place in the list: an activation that sets again what an
    // earlier one set leaves one identical effect in the place of the other (at the end of the list), which changes
    // nothing a player sees.
    state.effects().len().hash(&mut hasher);
    let mut effects = 0u64;
    for effect in state.effects() {
        let mut one = StableHasher::default();
        (
            effect.layer,
            &effect.selector,
            &effect.modification,
            &effect.duration,
            effect.source,
            effect.controller,
            effect.anchor,
        )
            .hash(&mut one);
        effects = effects.wrapping_add(one.finish());
    }
    effects.hash(&mut hasher);
    hasher.finish()
}

impl RandomBot {
    /// A bot using substream `stream` of the generator keyed by `seed`.
    ///
    /// Its choices stay fixed (cancel, automatic and exact payments) because seeded fixtures, such as the
    /// transcripts the web tests pin, replay its games; new kinds of answer are opt-in.
    pub fn new(seed: u64, stream: u64) -> Self {
        RandomBot {
            rng: GameRng::substream(seed, stream),
            partial_payments: false,
            symbol_choices: false,
            taxed: Taxed::Idle,
            repeats: Repeats::default(),
            favoured: None,
        }
    }

    /// Chooses from here on by substream `stream` of the generator keyed by `seed`, keeping what it knows of the game.
    pub fn reseed(&mut self, seed: u64, stream: u64) {
        self.rng = GameRng::substream(seed, stream);
    }

    /// Also pays by choosing part of a payment and letting the engine finish it (`PayChoice::Complete`).
    #[must_use]
    pub const fn with_partial_payments(mut self) -> Self {
        self.partial_payments = true;
        self
    }

    /// Also chooses how to pay hybrid and Phyrexian symbols itself, paying life in place of mana at random.
    ///
    /// Without it a cost with such a symbol is paid automatically or cancelled, and a plain cost is
    /// answered exactly as before.
    #[must_use]
    pub const fn with_symbol_choices(mut self) -> Self {
        self.symbol_choices = true;
        self
    }

    /// Also prefers to play the card called `name` at priority: three times in four, when the table offers a play of it
    /// (casting it, playing it as a land, activating one of its abilities), it takes one of those, else it chooses at
    /// random as before.
    #[must_use]
    pub fn favouring(mut self, name: impl Into<String>) -> Self {
        self.favoured = Some(name.into());
        self
    }

    /// Chooses the stops and the Full Control mode this bot plays a game with.
    ///
    /// The mode is `Off` in two games out of five, `NextWindow` in one and `Held` in two. Each of the eleven steps
    /// where a player gets priority holds a stop with chance one in four on each side, and half the stops are kept.
    /// This takes from the bot's own random stream, so a bot that calls it before its first answer, in a game and in
    /// the one it is compared with, plays the same.
    pub fn windows(&mut self) -> SeatWindows {
        let mode = match self.rng.below(5) {
            0 | 1 => Mode::Off,
            2 => Mode::NextWindow,
            _ => Mode::Held,
        };
        let mut stops = Vec::new();
        for side in [Side::Own, Side::Opponent] {
            for step in Step::ALL.into_iter().filter(|step| step.grants_priority()) {
                if self.rng.below(4) == 0 {
                    let keep = self.rng.below(2) == 0;
                    stops.push(Stop { side, step, keep });
                }
            }
        }
        SeatWindows { stops, mode }
    }

    /// [`Self::choose`] for a game in `state`: at priority it holds back an activation it already took in this step when
    /// the table looks as it did then or when it took it [`STEP_REPEATS`] times, so a free ability that changes nothing
    /// cannot keep a step going. It draws as `choose` does until it holds one back.
    pub fn choose_in(&mut self, decision: &Decision, state: &GameState) -> Answer {
        match &decision.kind {
            DecisionKind::Priority(options) => {
                if self.taxed == Taxed::Paying {
                    self.taxed = Taxed::Idle;
                }
                Answer::Priority(self.guarded_priority(options, state))
            }
            DecisionKind::ChooseCards(options) if options.one_per_name => {
                self.cards(&rmt1_one_per_name(options, state))
            }
            DecisionKind::ChooseCards(options) if r112_one_graveyard(options) => {
                let first = options
                    .from
                    .get(self.rng.index(options.from.len().max(1)))
                    .copied();
                self.cards(&r112_one_owner(options, state, first))
            }
            DecisionKind::ChooseCards(options)
                if !(options.groups.is_empty() && options.kinds.is_empty()) =>
            {
                self.cards(&options.one_per_group())
            }
            DecisionKind::ChooseCards(options) if options.text.starts_with("Forage:") => {
                self.r5515_forage(options, state)
            }
            DecisionKind::Loop(options) => {
                crate::loop_answer::loop_answer_in(state, decision.player, options)
            }
            _ => self.choose(decision),
        }
    }

    /// A random attacker or none for each creature that may block; a creature that can block an additional creature may
    /// take more of the others.
    fn w14c_random_blocks(
        &mut self,
        options: &mtg_engine::decision::BlockOptions,
    ) -> Vec<(ObjectId, ObjectId)> {
        let mut blocks = Vec::new();
        for option in &options.blockers {
            // One extra slot stands for "do not block".
            let pick = self.rng.index(option.can_block.len() + 1);
            let Some(attacker) = option.can_block.get(pick) else {
                continue;
            };
            blocks.push((option.object, *attacker));
            for other in option.can_block.iter().filter(|a| *a != attacker) {
                let named = blocks.iter().filter(|(b, _)| *b == option.object).count();
                if named <= option.extra && self.rng.index(2) == 0 {
                    blocks.push((option.object, *other));
                }
            }
        }
        blocks
    }

    /// Answers `decision` with a uniformly random legal choice.
    pub fn choose(&mut self, decision: &Decision) -> Answer {
        // The decision that follows a declaration with a cost is the payment of it.
        let paying_attack = self.taxed == Taxed::Paying;
        if paying_attack {
            self.taxed = Taxed::Idle;
        }
        match &decision.kind {
            DecisionKind::Mulligan(options) => {
                let mulligan = options.can_mulligan && self.rng.below(2) == 0;
                Answer::Mulligan(if mulligan {
                    MulliganChoice::Mulligan
                } else {
                    MulliganChoice::Keep
                })
            }
            DecisionKind::BottomCards(options) => {
                Answer::BottomCards(self.subset(&options.hand, options.count))
            }
            DecisionKind::Discard(options) => {
                Answer::Discard(self.subset(&options.hand, options.count))
            }
            DecisionKind::Priority(options) => Answer::Priority(self.priority(options)),
            DecisionKind::PayMana(options) => Answer::PayMana(self.pay_for(options, paying_attack)),
            DecisionKind::DeclareAttackers(options) => self.w11a_attack_answer(options),
            DecisionKind::DeclareBlockers(options) => {
                let mut blocks = self.w14c_random_blocks(options);
                // An attacker that may be blocked by few creatures only (one at most) keeps the first blockers it got.
                for (attacker, most) in &options.max_blockers {
                    let mut kept = 0;
                    blocks.retain(|(_, a)| {
                        kept += usize::from(a == attacker);
                        a != attacker || kept <= *most
                    });
                }
                // A limit on the declaration keeps the creatures that must block first.
                let mut blocks = options.w8a_capped(&blocks);
                // An attacker that needs several blockers (menace) is left alone unless it got that many.
                for (attacker, needed) in &options.min_blockers {
                    let got = blocks.iter().filter(|(_, a)| a == attacker).count();
                    if got < *needed {
                        blocks.retain(|(_, a)| a != attacker);
                    }
                }
                // A random choice the rules refuse (a requirement left out, a creature alone that cannot block alone):
                // the bot blocks as the rules require and no more.
                if !options.accepts(&blocks) {
                    blocks = options.legal_blocks();
                }
                Answer::DeclareBlockers(blocks)
            }
            DecisionKind::AssignDamage(options) => Answer::AssignDamage(self.divide(options)),
            DecisionKind::ChooseTargets(options) => {
                // Any number between the bounds; a bot never backs out of a cast it began.
                let spread =
                    usize::try_from(options.max.saturating_sub(options.min)).unwrap_or(0) + 1;
                let wanted = options.min as usize + self.rng.index(spread);
                let picked = self.pick(options.c10_dice_choosable(), wanted);
                Answer::ChooseTargets(TargetChoice::Targets(rmt1_within_total(options, picked)))
            }
            DecisionKind::ChooseMode(options) => self.modes(options),
            DecisionKind::ChooseNumber(options) => self.number(options),
            DecisionKind::ChooseName(options) => Answer::ChooseName(options.kinds.absent()),
            DecisionKind::DivideAmount(options) => {
                Answer::DivideAmount(DivideChoice::Division(self.share_out(options)))
            }
            DecisionKind::RemoveCounters(options) => self.counters(options),
            DecisionKind::ChooseCards(options) => self.cards(&options.one_per_group()),
            DecisionKind::OrderCards(options) => {
                // Every card once, in a random order.
                Answer::OrderCards(OrderChoice(
                    self.subset(&options.cards, options.cards.len()),
                ))
            }
            DecisionKind::Scry(options) => {
                // A random order of every card, cut at a random place into the top pile and the bottom pile.
                let mut cards = self.subset(&options.cards, options.cards.len());
                let at = self.rng.index(cards.len() + 1);
                let bottom = cards.split_off(at);
                Answer::Scry(ScryChoice { top: cards, bottom })
            }
            DecisionKind::YesNo(options) => self.yes_no(options),
            DecisionKind::ChooseOption(options) => {
                Answer::ChooseOption(OptionChoice(self.rng.index(options.options.len().max(1))))
            }
            DecisionKind::ChooseCosts(options) => self.costs(options),
            DecisionKind::OrderTriggers(options) => {
                Answer::OrderTriggers(TriggersChoice((0..options.triggers.len()).collect()))
            }
            DecisionKind::ChooseReplacement(_) => Answer::ChooseReplacement(ReplacementChoice(0)),
            DecisionKind::Loop(options) => {
                crate::loop_answer::loop_answer(decision.player, options)
            }
            DecisionKind::R706ChooseDice(options) => {
                // Between the bounds, at random.
                let spread = options.max.saturating_sub(options.min) + 1;
                let wanted = options.min + self.rng.index(spread);
                let dice: Vec<usize> = (0..options.results.len()).collect();
                Answer::R706ChooseDice(self.pick(&dice, wanted))
            }
            DecisionKind::R509BlockPiles(options) => {
                let creatures: Vec<ObjectId> = options.creatures.iter().map(|c| c.object).collect();
                let count = self.rng.index(creatures.len() + 1);
                let chosen = self.subset(&creatures, count);
                Answer::R509BlockPiles(options.spread(&chosen))
            }
            DecisionKind::P170aAssignSectors(options) => {
                Answer::P170aAssignSectors(self.p170a_sectors(&options.creatures))
            }
        }
    }

    /// Each creature in a sector at random.
    fn p170a_sectors(
        &mut self,
        creatures: &[ObjectId],
    ) -> Vec<(ObjectId, mtg_engine::p170a_sectors::Sector)> {
        let all = mtg_engine::p170a_sectors::Sector::ALL;
        creatures
            .iter()
            .map(|creature| (*creature, all[self.rng.index(all.len())]))
            .collect()
    }

    fn pick<T: Copy>(&mut self, from: &[T], count: usize) -> Vec<T> {
        let mut items = from.to_vec();
        self.rng.shuffle(&mut items);
        items.truncate(count);
        items
    }

    fn subset(&mut self, from: &[ObjectId], count: usize) -> Vec<ObjectId> {
        let mut cards = from.to_vec();
        self.rng.shuffle(&mut cards);
        cards.truncate(count);
        cards
    }

    fn priority(&mut self, options: &PriorityOptions) -> PriorityAction {
        let mut actions = priority_actions(options);
        actions.swap_remove(self.rng.index(actions.len()))
    }

    /// A play of the favoured card among `actions`, taken three times in four; none when no card is favoured or the
    /// table offers no play of it, in which case the generator is not drawn from.
    fn favoured_play(
        &mut self,
        actions: &[PriorityAction],
        state: &GameState,
    ) -> Option<PriorityAction> {
        let name = self.favoured.as_deref()?;
        let plays: Vec<&PriorityAction> = actions
            .iter()
            .filter(|action| {
                played_object(action)
                    .and_then(|object| state.object(object))
                    .is_some_and(|object| object.card().name == name)
            })
            .collect();
        if plays.is_empty() || self.rng.below(4) == 0 {
            return None;
        }
        let at = self.rng.index(plays.len());
        plays.get(at).map(|action| (*action).clone())
    }

    /// [`Self::priority`] without the activations [`Repeats`] holds back in this step of `state`.
    fn guarded_priority(&mut self, options: &PriorityOptions, state: &GameState) -> PriorityAction {
        self.repeats.enter(state);
        let mut seen = None;
        let mut actions = priority_actions(options);
        actions.retain(|action| !self.repeats.holds_back(action, state, &mut seen));
        let action = match self.favoured_play(&actions, state) {
            Some(favoured) => favoured,
            None => actions.swap_remove(self.rng.index(actions.len())),
        };
        self.repeats.taken(&action, state, seen);
        action
    }

    /// [`Self::pay`], remembering that the payment of an attack was backed out of (`attack`).
    fn pay_for(&mut self, options: &PayOptions, attack: bool) -> PayChoice {
        let choice = self.pay(options);
        if attack && matches!(choice, PayChoice::Cancel) {
            self.taxed = Taxed::BackedOut;
        }
        choice
    }

    fn pay(&mut self, options: &PayOptions) -> PayChoice {
        let manual = if options.spend.r111_pays.is_some() {
            // Mana that pays as other mana (Celestial Dawn): the random payments match types to symbols, so the engine pays.
            None
        } else if !options.help.is_empty() {
            self.random_helped_payment(options)
        } else if options.cost.is_plain() {
            self.random_payment(&options.cost, options)
        } else if self.symbol_choices {
            self.random_symbol_payment(options)
        } else {
            None
        };
        // The random payments read {S} as generic mana: only one that snow mana makes up is an answer.
        let manual =
            manual.filter(|payment| options.cost.snow() == 0 || pays_with_snow(options, payment));
        let mut choices = Vec::new();
        if options.can_cancel {
            choices.push(PayChoice::Cancel);
        }
        if options.auto_available {
            choices.push(PayChoice::Auto);
        } else if let Some(ability) = options.announced.first() {
            // Only a mana ability that does more than add mana (Vexing Puzzlebox) pays the rest.
            choices.push(PayChoice::Activate(*ability));
        }
        if let Some(payment) = manual {
            if self.partial_payments {
                choices.push(PayChoice::Complete(self.some_of(&payment, options.life)));
            }
            choices.push(PayChoice::Manual(payment));
        }
        // A payment is always possible when a cast is offered, so only a cancel-less decision can end up empty.
        if choices.is_empty() {
            return PayChoice::Auto;
        }
        let pick = self.rng.index(choices.len());
        choices.swap_remove(pick)
    }

    /// A random attack: each creature joins at random, one that must attack always does, and an attack that costs
    /// more than the player surely has (CR 508.1h) is cut back to what it can pay ([`within_budget`]). After backing
    /// out of the payment of an attack the declaration comes back and the bot does only what the rules require, so
    /// backing out ends the step.
    /// A declaration of attackers chosen at random, with the attackers it exerts.
    fn w11a_attack_answer(&mut self, options: &AttackOptions) -> Answer {
        let mut attackers = self.attack(options);
        if !options.accepts(&attackers) {
            self.taxed = Taxed::Idle;
            attackers = options.legal_attack();
        }
        let exert = self.w11a_exert(options, &attackers);
        w11a_declaration(attackers, exert)
    }

    /// The attackers it exerts: each that may be exerted, at random; no draw from the generator for a declaration
    /// with none, so games without exert play as before.
    fn w11a_exert(&mut self, options: &AttackOptions, attackers: &Attack) -> Vec<ObjectId> {
        attackers
            .iter()
            .map(|(object, _)| *object)
            .filter(|object| {
                options
                    .attackers
                    .iter()
                    .any(|option| option.object == *object && option.exert)
            })
            .filter(|_| self.rng.below(2) == 0)
            .collect()
    }

    fn attack(&mut self, options: &AttackOptions) -> Attack {
        if self.taxed == Taxed::BackedOut {
            self.taxed = Taxed::Idle;
            return options.legal_attack();
        }
        let mut picks = Vec::new();
        for option in &options.attackers {
            let required = options.required.contains(&option.object);
            if (self.rng.below(2) == 0 || required) && !option.defenders.is_empty() {
                let target = option.defenders[self.rng.index(option.defenders.len())];
                // A creature that is required to attack attacks where it costs nothing.
                let target = match option.free_defender() {
                    Some(free) if required && option.tax.iter().any(|(t, _)| *t == target) => free,
                    _ => target,
                };
                let tax = option.tax.iter().find(|(t, _)| *t == target);
                picks.push(Pick {
                    object: option.object,
                    target,
                    tax: tax.map(|(_, cost)| cost),
                    required,
                });
            }
        }
        let (attackers, taxed) = within_budget(&picks, options.mana);
        // A limit on the declaration keeps the creatures that must attack first.
        let attackers = options.w8a_capped(&attackers);
        let taxed = taxed && !options.cost_of(&attackers).symbols().is_empty();
        if taxed {
            self.taxed = Taxed::Paying;
        }
        attackers
    }

    /// A random part of `payment` (possibly all or none of it), the way a player who has paid part by hand leaves it.
    ///
    /// `life` is the payer's life total, which decides how much of the life paid can be left to the engine.
    fn some_of(&mut self, payment: &Payment, life: i32) -> Payment {
        let mut keep =
            |len: usize| -> Vec<bool> { (0..len).map(|_| self.rng.below(2) == 0).collect() };
        let pool_keep = keep(payment.pool.len());
        let restricted_keep = keep(payment.restricted.len());
        let tap_keep = keep(payment.taps.len());
        let convoke_keep = keep(payment.convoke.len());
        let improvise_keep = keep(payment.improvise.len());
        let delve_keep = keep(payment.delve.len());
        Payment {
            pool: payment
                .pool
                .iter()
                .zip(pool_keep)
                .filter_map(|(m, k)| k.then_some(*m))
                .collect(),
            restricted: payment
                .restricted
                .iter()
                .zip(restricted_keep)
                .filter(|(_, k)| *k)
                .map(|(unit, _)| unit.clone())
                .collect(),
            taps: payment
                .taps
                .iter()
                .zip(tap_keep)
                .filter_map(|(t, k)| k.then_some(*t))
                .collect(),
            life: self.some_life(payment.life, life),
            convoke: payment
                .convoke
                .iter()
                .zip(convoke_keep)
                .filter_map(|(c, k)| k.then_some(*c))
                .collect(),
            improvise: payment
                .improvise
                .iter()
                .zip(improvise_keep)
                .filter_map(|(c, k)| k.then_some(*c))
                .collect(),
            delve: payment
                .delve
                .iter()
                .zip(delve_keep)
                .filter_map(|(c, k)| k.then_some(*c))
                .collect(),
        }
    }

    /// A random payment that taps some of the creatures and exiles some of the cards offered to help, and pays the rest
    /// of a random way to pay the cost with mana.
    fn random_helped_payment(&mut self, options: &PayOptions) -> Option<Payment> {
        if !options.cost.is_plain() && !self.symbol_choices {
            return None;
        }
        let mut ways: Vec<Resolution> = options
            .cost
            .resolutions()
            .into_iter()
            .filter(|r| r.life <= options.max_life)
            .collect();
        self.rng.shuffle(&mut ways);
        ways.into_iter().find_map(|way| {
            let used = self.random_help(&way.cost, options);
            let rest = reduce(&way.cost, &used).ok()?;
            let mut open = options.clone();
            open.sources = without_tapped(&options.sources, &used, &Used::default()).into_owned();
            let mut payment = self.random_payment(&rest, &open)?;
            payment.life = way.life;
            payment.convoke = used.convoke;
            payment.improvise = used.improvise;
            payment.delve = used.delve;
            Some(payment)
        })
    }

    /// Some of the creatures and cards offered, each creature paying {1} or a colour the plain `cost` still needs.
    fn random_help(&mut self, cost: &ManaCost, options: &PayOptions) -> Used {
        let mut needs = ManaType::ALL.map(|mana| cost.required(mana));
        let mut generic = cost.generic();
        let mut creatures = options.help.convoke.clone();
        self.rng.shuffle(&mut creatures);
        let mut convoke = Vec::new();
        for creature in creatures {
            if self.rng.below(2) == 0 {
                continue;
            }
            let mut ways: Vec<Option<Color>> = Vec::new();
            if generic > 0 {
                ways.push(None);
            }
            ways.extend(
                creature
                    .colors
                    .iter()
                    .filter(|c| needs[ManaType::from(**c).index()] > 0)
                    .map(|c| Some(*c)),
            );
            if ways.is_empty() {
                continue;
            }
            let pays = ways[self.rng.index(ways.len())];
            match pays {
                Some(color) => needs[ManaType::from(color).index()] -= 1,
                None => generic -= 1,
            }
            convoke.push(Convoked {
                creature: creature.creature,
                pays,
            });
        }
        let mut artifacts = options.help.improvise.clone();
        self.rng.shuffle(&mut artifacts);
        // A waterbend cost takes only so many.
        let most = options
            .help
            .improvise_most
            .map_or(usize::MAX, |most| most as usize);
        let mut improvise = Vec::new();
        for artifact in artifacts {
            let convoked = convoke.iter().any(|c: &Convoked| c.creature == artifact);
            if generic > 0 && improvise.len() < most && !convoked && self.rng.below(2) == 0 {
                generic -= 1;
                improvise.push(artifact);
            }
        }
        let most = options.help.delve.len().min(generic as usize);
        let cards = usize::try_from(self.rng.below(most as u64 + 1)).unwrap_or(0);
        Used {
            convoke,
            improvise,
            delve: options.help.delve[..cards].to_vec(),
        }
    }

    /// A random part of the `paid` life, in steps of one symbol; all of it when taking the rest would be the engine's call to make alone.
    ///
    /// A completion adds life only where it leaves some, so a payment that takes the last life keeps it whole.
    fn some_life(&mut self, paid: u32, life: i32) -> u32 {
        if paid == 0 || i64::from(life) - i64::from(paid) < 1 {
            return paid;
        }
        let steps = u64::from(paid / PHYREXIAN_LIFE);
        u32::try_from(self.rng.below(steps + 1)).unwrap_or(0) * PHYREXIAN_LIFE
    }

    /// A random exact payment of a cost with hybrid or Phyrexian symbols: a random way to pay each, life included.
    fn random_symbol_payment(&mut self, options: &PayOptions) -> Option<Payment> {
        let mut ways: Vec<Resolution> = options
            .cost
            .resolutions()
            .into_iter()
            .filter(|r| r.life <= options.max_life)
            .collect();
        self.rng.shuffle(&mut ways);
        ways.into_iter().find_map(|way| {
            let mut payment = self.random_payment(&way.cost, options)?;
            payment.life = way.life;
            Some(payment)
        })
    }

    /// A random payment of the plain `cost` when some source adds several mana or is sacrificed: sources and floating
    /// mana in random order, each taken while it still helps, a tap counted with the extra of its kind the payment may
    /// spend (Snowfall's {U} for an upkeep); `None` when what was taken has a part to spare.
    fn random_planned_payment(&mut self, cost: &ManaCost, options: &PayOptions) -> Option<Payment> {
        let mut supply: Vec<(Supply, u32)> = options
            .sources
            .iter()
            .filter(|o| options.spend.allows(&o.only))
            .map(|o| {
                let made = o.r120_for(&options.spend).made();
                let count = made.iter().filter(|mana| **mana == o.produces).count();
                (
                    Supply::Tap(o.source, o.produces),
                    u32::try_from(count).unwrap_or(o.count),
                )
            })
            .collect();
        for mana in ManaType::ALL {
            supply.extend((0..options.pool.get(mana)).map(|_| (Supply::Floating(mana), 1)));
        }
        supply.extend(allowed_restricted(options).map(|unit| (Supply::Restricted(unit), 1)));
        self.rng.shuffle(&mut supply);
        let mut needs = ManaType::ALL.map(|mana| cost.required(mana));
        let mut generic = cost.generic();
        let mut payment = Payment::default();
        let mut tapped = Vec::new();
        for (item, count) in supply {
            if needs.iter().all(|n| *n == 0) && generic == 0 {
                break;
            }
            let mana = item.mana();
            if let Supply::Tap(source, _) = item
                && tapped.contains(&source.object)
            {
                continue;
            }
            let slot = &mut needs[mana.index()];
            let used = (*slot).min(count);
            let generic_too = item.pays_generic(options);
            if used == 0 && (generic == 0 || !generic_too) {
                continue;
            }
            *slot -= used;
            if generic_too {
                generic = generic.saturating_sub(count - used);
            }
            match item {
                Supply::Floating(m) => payment.pool.push(m),
                Supply::Restricted(unit) => payment.restricted.push(unit),
                Supply::Tap(source, _) => {
                    tapped.push(source.object);
                    payment.taps.push(source);
                }
            }
        }
        check_payment(
            cost,
            &options.pool,
            &options.sources,
            &[],
            options.life,
            &options.spend,
            &payment,
        )
        .ok()
        .map(|_| payment)
    }

    /// A random exact payment of the plain `cost`: required colors first, then random mana for the generic part. A tap
    /// is read as the payment counts it, so one whose restricted extra the payment may spend adds more than one mana.
    fn random_payment(&mut self, cost: &ManaCost, options: &PayOptions) -> Option<Payment> {
        let simple = |o: &ManaOption| o.r120_for(&options.spend).is_simple();
        if !options.sources.iter().all(simple) {
            return self.random_planned_payment(cost, options);
        }
        let mut supply: Vec<Supply> = options
            .sources
            .iter()
            .filter(|o| options.spend.allows(&o.only))
            .map(|o| Supply::Tap(o.source, o.produces))
            .collect();
        for mana in ManaType::ALL {
            supply.extend((0..options.pool.get(mana)).map(|_| Supply::Floating(mana)));
        }
        supply.extend(allowed_restricted(options).map(Supply::Restricted));
        self.rng.shuffle(&mut supply);
        let mut chosen = Vec::new();
        // A permanent is tapped once, so choosing one of its abilities drops the others from the supply.
        let take = |supply: &mut Vec<Supply>, pos: usize, chosen: &mut Vec<Supply>| {
            let item = supply.remove(pos);
            if let Supply::Tap(source, _) = item {
                supply.retain(
                    |s| !matches!(s, Supply::Tap(other, _) if other.object == source.object),
                );
            }
            chosen.push(item);
        };
        for mana in ManaType::ALL {
            for _ in 0..cost.required(mana) {
                let pos = supply.iter().position(|s| s.mana() == mana)?;
                take(&mut supply, pos, &mut chosen);
            }
        }
        for _ in 0..cost.generic() {
            let pos = supply.iter().position(|s| s.pays_generic(options))?;
            take(&mut supply, pos, &mut chosen);
        }
        let mut payment = Payment::default();
        for item in chosen {
            match item {
                Supply::Floating(m) => payment.pool.push(m),
                Supply::Restricted(unit) => payment.restricted.push(unit),
                Supply::Tap(source, _) => payment.taps.push(source),
            }
        }
        Some(payment)
    }

    /// Yes or no at random, No when it is the only answer. The die is rolled either way, so a seed plays the same
    /// whether or not a payment can be made.
    fn yes_no(&mut self, options: &YesNoOptions) -> Answer {
        let yes = self.rng.below(2) == 0;
        Answer::YesNo(YesNoChoice(yes && !options.only_no))
    }

    /// A forage pick: one Food, or three cards of the graveyard (CR 701.61a), never a mix.
    fn r5515_forage(&mut self, options: &CardsOptions, state: &GameState) -> Answer {
        let (cards, foods): (Vec<ObjectId>, Vec<ObjectId>) = options.from.iter().partition(|id| {
            state
                .object(**id)
                .is_some_and(|object| matches!(object.zone(), Zone::Graveyard(_)))
        });
        let exile = cards.len() >= 3 && (foods.is_empty() || self.rng.index(2) == 0);
        let picked = if exile {
            self.subset(&cards, 3)
        } else {
            self.subset(&foods, 1)
        };
        Answer::ChooseCards(CardsChoice(picked))
    }

    /// Any cards among those offered, as many as the bounds allow. A cost that takes any number of creatures for their
    /// power (crew) is the one question with room between the bounds that a bot may not answer short, and it cannot
    /// check the power here: it takes every creature offered, as the engine asked only because together they have enough.
    /// A cost that takes up to fewer than those offered ("sacrifice up to three") is answered within its bounds, and one
    /// whose question states a total takes a random pick fitted to it ([`CardsOptions::within_total`]).
    fn cards(&mut self, options: &CardsOptions) -> Answer {
        if options.can_cancel
            && options.max > options.min
            && options.total.is_none()
            && takes_all(options)
        {
            return Answer::ChooseCards(CardsChoice(options.from.clone()));
        }
        let spread = usize::try_from(options.max.saturating_sub(options.min)).unwrap_or(0) + 1;
        let wanted = options.min as usize + self.rng.index(spread);
        let picked = self.subset(&options.from, wanted);
        Answer::ChooseCards(CardsChoice(options.within_total(picked)))
    }

    /// Any number of the modes offered between the bounds, in no particular order, a mode more than once only where it
    /// may repeat; modes with costs take the cheapest set, the one that can be paid for, and with a favoured card as often a dearer one
    /// alone or more of them. A bot never backs out of a cast.
    fn modes(&mut self, options: &mtg_engine::choose::ModeOptions) -> Answer {
        let offered: Vec<usize> = options.modes.iter().map(|mode| mode.index).collect();
        let spread = usize::try_from(options.max.saturating_sub(options.min)).unwrap_or(0) + 1;
        let mut wanted = options.min as usize + self.rng.index(spread);
        if options.none_or_most && wanted > 0 {
            wanted = options.max as usize;
        }
        let chosen = if offered.is_empty() {
            Vec::new()
        } else if !options.cheapest.is_empty() {
            let fewest = options.min.max(1) as usize;
            if self.favoured.is_none() {
                options.cheapest.iter().copied().take(fewest).collect()
            } else if fewest == 1 && self.rng.below(2) == 0 {
                vec![offered[self.rng.index(offered.len())]]
            } else {
                let most = options.cheapest.len().min(options.max as usize);
                let taken = fewest + self.rng.index(most.saturating_sub(fewest) + 1);
                options.cheapest.iter().copied().take(taken).collect()
            }
        } else if options.repeat {
            (0..wanted)
                .map(|_| offered[self.rng.index(offered.len())])
                .collect()
        } else {
            self.pick(&offered, wanted)
        };
        // Modes counted in pawprints: the last ones go until the rest fit within the most.
        let weight = |index: usize| {
            options
                .modes
                .iter()
                .find(|mode| mode.index == index)
                .and_then(|mode| mode.weight)
                .unwrap_or(1)
        };
        let mut chosen = chosen;
        while chosen.iter().map(|index| weight(*index)).sum::<u32>() > options.max {
            chosen.pop();
        }
        Answer::ChooseMode(ModeChoice::Modes(chosen))
    }

    /// Any number in range that is allowed; with no upper bound, a few above the lowest. A bot never backs out of a
    /// cast.
    fn number(&mut self, options: &NumberOptions) -> Answer {
        let top = options.max.unwrap_or_else(|| options.min.saturating_add(3));
        let allowed: Vec<u32> = (options.min..=top)
            .filter(|number| !options.except.contains(number))
            .collect();
        let at = self.rng.index(allowed.len().max(1));
        let picked = allowed.get(at).copied().unwrap_or(options.min);
        Answer::ChooseNumber(NumberChoice::Number(picked))
    }

    /// Any of the optional costs on offer, none included.
    fn costs(&mut self, options: &CostsOptions) -> Answer {
        let indices: Vec<usize> = options.optional.iter().map(|cost| cost.index).collect();
        let wanted = self.rng.index(indices.len() + 1);
        let mut chosen = self.pick(&indices, wanted);
        // A gift is promised to one opponent at most.
        let mut promised = false;
        chosen.retain(|index| {
            let promise = *index >= mtg_engine::keywords::gift::SEAT_BASE;
            let keep = !(promise && promised);
            promised |= promise;
            keep
        });
        chosen.sort_unstable();
        if chosen.is_empty() {
            return Answer::ChooseCosts(options.least());
        }
        Answer::ChooseCosts(CostsChoice::Costs(chosen))
    }

    /// Shares an amount among the targets of a spell: one each, then the rest a point at a time at random.
    fn share_out(&mut self, options: &DivideOptions) -> Vec<(Target, u32)> {
        let least = options.least();
        let mut shares: Vec<(Target, u32)> = options.among.iter().map(|t| (*t, least)).collect();
        let given = u32::try_from(shares.len()).unwrap_or(u32::MAX);
        let spare = options.total.saturating_sub(given.saturating_mul(least));
        for _ in 0..if shares.is_empty() { 0 } else { spare } {
            let pick = self.rng.index(shares.len());
            shares[pick].1 += 1;
        }
        shares
    }

    /// Takes the counters of a cost one at a time at random from the lines that still hold some.
    fn counters(&mut self, options: &CountersOptions) -> Answer {
        let mut removed = vec![0; options.from.len()];
        for _ in 0..options.total {
            let left: Vec<usize> = (0..removed.len())
                .filter(|at| removed[*at] < options.from[*at].count)
                .collect();
            if left.is_empty() {
                break;
            }
            removed[left[self.rng.index(left.len())]] += 1;
        }
        Answer::RemoveCounters(CountersChoice::Removed(removed))
    }

    /// Splits combat damage randomly among blockers, one point at a time.
    ///
    /// With trample half the divisions give every blocker its lethal damage first (when the power covers it) and
    /// leave a random part of the rest for the player or planeswalker attacked.
    fn divide(&mut self, options: &DamageOptions) -> Vec<(ObjectId, u32)> {
        let mut shares: Vec<(ObjectId, u32)> = options.blockers.iter().map(|b| (*b, 0)).collect();
        // A recipient that takes the damage whole gets all of it, or nothing goes to the offered objects at all.
        if !options.whole.is_empty() {
            let pick = self.rng.index(options.whole.len() + 1);
            if let Some(whole) = options.whole.get(pick)
                && let Some(share) = shares.iter_mut().find(|(b, _)| b == whole)
            {
                share.1 = options.power;
                return shares;
            }
            if options.excess.is_some() || options.unblocked {
                return shares;
            }
            if let Some(first) = shares.iter_mut().find(|(b, _)| options.whole.contains(b)) {
                first.1 = options.power;
            }
            return shares;
        }
        let needed: u32 = options.lethal.iter().sum();
        let past_the_blockers = options.excess.is_some() && needed <= options.power;
        let mut to_spread = options.power;
        if past_the_blockers && self.rng.below(2) == 0 {
            for (share, lethal) in shares.iter_mut().zip(&options.lethal) {
                share.1 = *lethal;
            }
            let spare = options.power - needed;
            let kept = u32::try_from(self.rng.index(spare as usize + 1)).unwrap_or(0);
            to_spread = spare - kept;
        }
        for _ in 0..to_spread {
            let pick = self.rng.index(shares.len());
            shares[pick].1 += 1;
        }
        shares
    }
}

/// Whether the payment, one without helpers, pays the cost with as much snow mana as it asks for.
fn pays_with_snow(options: &PayOptions, payment: &Payment) -> bool {
    options.help.is_empty()
        && check_payment(
            &options.cost,
            &options.pool,
            &options.sources,
            &[],
            options.life,
            &options.spend,
            payment,
        )
        .is_ok()
}

#[cfg(test)]
mod tests {
    //! Goal: every answer the bot gives is legal for the decision, across all decision kinds.
    use super::*;
    use crate::cards::{
        bear, colorless_hybrid_elf, colorless_phyrexian_elf, double_phyrexian_ogre, elf, forest,
        free_creature, giant, hybrid_bear, hybrid_phyrexian_elf, island, mono_hybrid_bear,
        phyrexian_bear, swamp, wastes,
    };
    use crate::scenario::{Scenario, ready};
    use mtg_cards::CardDefinition;
    use mtg_core::card::Supertype;
    use mtg_engine::turn::Step;
    use proptest::prelude::*;
    use std::sync::Arc;

    proptest! {
        #[test]
        fn bot_answers_are_always_accepted(seed in any::<u64>(), step in 0usize..4, partial in any::<bool>()) {
            let step = [Step::Main1, Step::DeclareAttackers, Step::Main2, Step::Cleanup][step];
            let mut engine = Scenario::new(3)
                .at(2, 0, step)
                .hand(0, std::iter::repeat_n(forest(), 10).chain([bear(), bear()]))
                .battlefield(0, [ready(forest()), ready(forest()), ready(free_creature("A", 2, 2)), ready(free_creature("B", 1, 3))])
                .battlefield(1, [ready(free_creature("C", 2, 2)), ready(free_creature("D", 3, 3))])
                .build()
                .unwrap();
            let mut bot = RandomBot::new(seed, 0);
            if partial {
                bot = bot.with_partial_payments();
            }
            for _ in 0..200 {
                let Some(decision) = engine.decision().cloned() else { break };
                let answer = bot.choose(&decision);
                prop_assert!(engine.apply(answer).is_ok(), "bot gave an illegal answer to {decision:?}");
            }
        }

        #[test]
        fn bot_answers_to_hybrid_and_phyrexian_costs_are_always_accepted(
            seed in any::<u64>(), partial in any::<bool>(), symbol_choices in any::<bool>(), life in 1i32..9
        ) {
            let hand = [hybrid_bear(), mono_hybrid_bear(), phyrexian_bear(), double_phyrexian_ogre(), hybrid_phyrexian_elf(), colorless_hybrid_elf(), colorless_phyrexian_elf()];
            let mut engine = Scenario::new(2)
                .hand(0, hand.into_iter().cycle().take(14))
                .battlefield(0, [ready(forest()), ready(island()), ready(swamp()), ready(wastes())])
                .life(0, life)
                .build()
                .unwrap();
            let mut bot = RandomBot::new(seed, 0);
            if partial {
                bot = bot.with_partial_payments();
            }
            if symbol_choices {
                bot = bot.with_symbol_choices();
            }
            for _ in 0..120 {
                let Some(decision) = engine.decision().cloned() else { break };
                let answer = bot.choose(&decision);
                prop_assert!(engine.apply(answer).is_ok(), "bot gave an illegal answer to {decision:?}");
            }
        }
    }

    #[test]
    fn a_snow_cost_is_paid_with_snow_mana() {
        let snow = |land: &CardDefinition| land.clone().with_supertype(Supertype::Snow);
        for seed in 0..40 {
            let mut cold = CardDefinition::clone(&bear());
            cold.mana_cost = Some(ManaCost::from_symbols([
                mtg_core::mana::ManaSymbol::Generic(1),
                mtg_core::mana::ManaSymbol::Snow,
            ]));
            let lands = [forest(), forest(), forest()].map(ready);
            let mut engine = Scenario::new(2)
                .hand(0, std::iter::repeat_n(Arc::new(cold), 7))
                .battlefield(
                    0,
                    lands.into_iter().chain([ready(Arc::new(snow(&forest())))]),
                )
                .build()
                .unwrap();
            let mut bot = RandomBot::new(seed, 0)
                .with_partial_payments()
                .with_symbol_choices();
            for _ in 0..60 {
                let Some(decision) = engine.decision().cloned() else {
                    break;
                };
                let answer = bot.choose(&decision);
                assert!(engine.apply(answer).is_ok(), "seed {seed}: {decision:?}");
            }
        }
    }

    /// A cancelable pick of `offered` cards between `min` and `max`, as a cost asks it.
    fn cost_pick(offered: u64, min: u32, max: u32) -> CardsOptions {
        CardsOptions {
            source: ObjectId(0),
            from: (1..=offered).map(ObjectId).collect(),
            min,
            max,
            text: String::new(),
            can_cancel: true,
            one_per_name: false,
            total: None,
            groups: Vec::new(),
            kinds: Vec::new(),
            targeted: Box::default(),
        }
    }

    #[rstest::rstest]
    #[case::sacrifice_up_to_three_of_twelve(12, 0, 3, false)]
    #[case::sacrifice_up_to_three_of_two(2, 0, 3, true)]
    #[case::crew_takes_every_creature(4, 1, 4, true)]
    #[case::exactly_two(5, 2, 2, false)]
    fn a_cost_pick_stays_within_its_bounds(
        #[case] offered: u64,
        #[case] min: u32,
        #[case] max: u32,
        #[case] all: bool,
    ) {
        let options = cost_pick(offered, min, max);
        for seed in 0..40 {
            let Answer::ChooseCards(CardsChoice(picked)) = RandomBot::new(seed, 0).cards(&options)
            else {
                panic!("a pick of cards was expected");
            };
            assert!(
                (min as usize..=max as usize).contains(&picked.len()),
                "{picked:?}"
            );
            if all {
                assert_eq!(picked, options.from);
            }
        }
    }

    #[test]
    fn plain_costs_get_the_same_answers_whether_or_not_symbols_are_chosen() {
        // Seeded fixtures replay the plain bot, so the opt-in must not change a single draw of it.
        let build = || {
            Scenario::new(2)
                .hand(0, [bear(), giant(), elf()])
                .battlefield(0, std::iter::repeat_n(ready(forest()), 4))
                .build()
                .unwrap()
        };
        for seed in 0..40 {
            let (mut first, mut second) = (build(), build());
            let mut plain = RandomBot::new(seed, 0);
            let mut choosing = RandomBot::new(seed, 0).with_symbol_choices();
            for _ in 0..60 {
                let (Some(a), Some(b)) = (first.decision().cloned(), second.decision().cloned())
                else {
                    break;
                };
                let (answer_a, answer_b) = (plain.choose(&a), choosing.choose(&b));
                assert_eq!(answer_a, answer_b, "seed {seed}");
                first.apply(answer_a).unwrap();
                second.apply(answer_b).unwrap();
            }
        }
    }

    #[test]
    fn a_bot_favouring_a_card_takes_a_play_of_it_three_times_in_four() {
        let engine = Scenario::new(2)
            .at(2, 0, Step::Main1)
            .hand(0, [forest(), forest(), bear(), giant()])
            .battlefield(0, std::iter::repeat_n(ready(forest()), 3))
            .build()
            .unwrap();
        let decision = engine.decision().cloned().unwrap();
        let DecisionKind::Priority(options) = &decision.kind else {
            panic!("priority expected: {decision:?}");
        };
        let offered = priority_actions(options).len();
        assert!(offered >= 4, "pass, two lands, the bear: {offered}");
        let takes_bear = |bot: &mut RandomBot| match bot.choose_in(&decision, engine.state()) {
            Answer::Priority(PriorityAction::CastSpell(object)) => {
                engine.state().object(object).unwrap().card().name == "Grizzly Bears"
            }
            _ => false,
        };
        let favoured = (0..400)
            .filter(|&seed| takes_bear(&mut RandomBot::new(seed, 0).favouring("Grizzly Bears")))
            .count();
        // Three in four, and one in `offered` of the rest.
        assert!((270..=360).contains(&favoured), "{favoured} of 400");
        // A card the table offers no play of changes nothing, not even a draw of the generator.
        for seed in 0..60 {
            let plain = RandomBot::new(seed, 0).choose_in(&decision, engine.state());
            let other = RandomBot::new(seed, 0)
                .favouring("Black Lotus")
                .choose_in(&decision, engine.state());
            assert_eq!(plain, other, "seed {seed}");
        }
    }

    #[test]
    fn a_play_is_about_the_card_of_the_object_it_names() {
        let object = ObjectId(5);
        let source = mtg_engine::mana::ManaSource { object, ability: 0 };
        let ability = mtg_engine::abilities::AbilityRef::printed(object, 1);
        for (action, expected) in [
            (PriorityAction::Pass, None),
            (PriorityAction::PlayLand(object), Some(object)),
            (PriorityAction::PlayLandFace(object, 1), Some(object)),
            (PriorityAction::CastSpell(object), Some(object)),
            (PriorityAction::ActivateMana(source), Some(object)),
            (PriorityAction::Activate(ability), Some(object)),
            (PriorityAction::Suspend(object), Some(object)),
            (PriorityAction::Foretell(object), Some(object)),
            (PriorityAction::Plot(object), Some(object)),
            (PriorityAction::TurnFaceUp(object), Some(object)),
            (PriorityAction::CastPrepared(object), Some(object)),
            (PriorityAction::BringCompanion, None),
        ] {
            assert_eq!(played_object(&action), expected, "{action:?}");
        }
    }

    /// A free "becomes an artifact" for ever: the first use changes how the table looks, and the next ones, which leave
    /// one identical effect in the place of the older, do not.
    #[test]
    fn a_set_that_sets_again_what_it_set_leaves_the_table_looking_as_it_did() {
        use mtg_cards::CardDefinition;
        use mtg_core::card::CardType;
        let rules: mtg_cards::ability::Ability = serde_json::from_str(
            r#"{"Activated":{"cost":"{0}","effects":[{"Continuous":{"affected":"This","mods":[{"SetTypes":["Artifact"]}],"duration":"Forever"}}]}}"#,
        )
        .unwrap();
        let shape = std::sync::Arc::new(
            CardDefinition::new("Shape")
                .with_type(CardType::Creature)
                .with_power_toughness(1, 1)
                .with_rules(rules),
        );
        let mut engine = Scenario::new(2)
            .at(2, 0, Step::Main1)
            .battlefield(0, [ready(shape)])
            .build()
            .unwrap();
        let mut looks = vec![observable(engine.state())];
        for _ in 0..3 {
            let decision = engine.decision().cloned().unwrap();
            let DecisionKind::Priority(options) = &decision.kind else {
                panic!("priority expected: {decision:?}");
            };
            let ability = options.abilities[0];
            let activate = Answer::Priority(PriorityAction::Activate(ability));
            apply_answer(&mut engine, &decision, activate).unwrap();
            // Pay the nothing it costs, then pass until it resolves.
            loop {
                let waiting = engine.decision().cloned().unwrap();
                let answer = match waiting.kind {
                    DecisionKind::PayMana(_) => Answer::PayMana(PayChoice::Auto),
                    _ if engine.state().stack().is_empty() => break,
                    _ => Answer::Priority(PriorityAction::Pass),
                };
                apply_answer(&mut engine, &waiting, answer).unwrap();
            }
            looks.push(observable(engine.state()));
        }
        assert_eq!(engine.state().effects().len(), 1, "one effect, not three");
        assert_ne!(looks[0], looks[1], "the first use sets it");
        assert_eq!(looks[1], looks[2], "the second sets the same again");
        assert_eq!(looks[2], looks[3]);
    }
}
