//! The derivation of CR 613 as one pass: what the effects of resolved spells and abilities and the static abilities of
//! the permanents make of every permanent of a state.
//!
//! The pass walks the layers in order and applies, one at a time, the effects that belong to a layer to every
//! permanent at once, so an effect reads the other objects as the earlier layers and the earlier effects of its own
//! layer left them. An effect is a continuous effect a spell or ability made or one modification of a static ability
//! a permanent has at that point of the pass (an ability a layer 6 effect took away is not run, one it gave is; CR
//! 613.6). Within a layer the characteristic-defining abilities apply first (CR 613.3); then the effects follow in
//! timestamp order except that an effect that depends on others waits for them (CR 613.8): effect A depends on B when
//! applying B first changes whether A exists, which objects it applies to or what it does to them, and effects that
//! depend on each other in a loop go by timestamp. The pass finds that out by trying B on a copy of the objects it
//! applies to and asking A again, so no card is named; `reads` only rules out the pairs that cannot meet.
//!
//! The result is kept with the state until the next event changes it (`GameState::layers`); `characteristics`,
//! `controller_of`, `keywords_of` and `ability_reader` all read it, so nothing reads an effect another way
//! (`docs/engine.md`, Continuous effects).

use std::cell::{Cell, RefCell};
use std::collections::{BTreeMap, BTreeSet};
use std::fmt;
use std::sync::{Arc, Mutex, OnceLock};

use mtg_cards::ability::Ability;
use mtg_cards::keyword::Keyword;
use mtg_cards::modify::{Duration, Modification as Wanted};
use mtg_cards::refs::{Pred, Ref, Selector as Named, ZoneKind};
use mtg_cards::value::CounterKind;
use mtg_core::card::Subtype;
use mtg_core::ids::{EffectId, ObjectId, PlayerId};

use crate::abilities::{AbilityRef, AbilitySource, Grant};
use crate::ability_reader::{
    definition_has_static, printed, printed_and_provided, provided, working_here,
};
use crate::by_id::ById;
use crate::characteristics::{Characteristics, base};
use crate::effects::{ContinuousEffect, Layer, Modification, Selector};
use crate::events::Event;
use crate::land_types;
use crate::object::{GameObject, ObjectKind, ObjectRef, PermanentState};
use crate::resolve::{Scope, lower, zone_kind};
use crate::state::GameState;
use crate::text_change::TextWord;
use crate::triggers::Watchers;
use crate::zones::Zone;

pub(crate) mod counts;
mod picked;
mod reads;
mod still;
pub(crate) use still::{Left, left_by};

pub(crate) use picked::{Reading, picked};

use reads::{
    Traits, reads_of_condition, reads_of_modification, reads_of_ref, writes, writes_of_wanted,
};

/// The layers the pass walks, in the order of CR 613.1 (copy effects are worked out with the copiable values, `copies.rs`).
const LAYERS: [Layer; 9] = [
    Layer::Control,
    Layer::Text,
    Layer::Type,
    Layer::Color,
    Layer::Ability,
    Layer::PtCharacteristicDefining,
    Layer::PtSet,
    Layer::PtModify,
    Layer::PtSwitch,
];

thread_local! {
    /// Whether a pass is under way on this thread.
    static COMPUTING: Cell<bool> = const { Cell::new(false) };
    /// The objects outside the battlefield whose characteristic-defining abilities are being worked out.
    static DEFINING: RefCell<Vec<ObjectId>> = const { RefCell::new(Vec::new()) };
    /// What the count under way reads of the objects it looks at, innermost last: an object seen from inside it is
    /// worked out only as far as that.
    static NEEDED: RefCell<Vec<Traits>> = const { RefCell::new(Vec::new()) };
}

/// Whether no pass, characteristic-defining ability or count of the layers is under way on this thread: what an object
/// is read as then is all of it.
pub(crate) fn settled() -> bool {
    !COMPUTING.with(Cell::get)
        && DEFINING.with(|open| open.borrow().is_empty())
        && NEEDED.with(|open| open.borrow().is_empty())
}

/// Whether a pass is under way on this thread, which sees every permanent as printed.
pub(crate) fn computing() -> bool {
    COMPUTING.with(Cell::get)
}

/// Runs `read` as a pass would.
#[cfg(test)]
pub(crate) fn within_a_pass(read: impl FnOnce()) {
    let _computing = Computing::enter();
    read();
}

#[cfg(test)]
thread_local! {
    /// How many times the pass has been worked out on this thread, for the tests that guard the cost of a crowded table.
    static COMPUTED: Cell<u64> = const { Cell::new(0) };
    /// How often an effect was tried to see whether it depends on another.
    static TRIED: Cell<u64> = const { Cell::new(0) };
    /// How many times a few permanents were worked out beside those kept.
    static PATCHED: Cell<u64> = const { Cell::new(0) };
    /// The permanents copied for patches of layers another state shares.
    static COPIED: Cell<usize> = const { Cell::new(0) };
}

/// Ends the pass of this thread, whether it returned or unwound.
struct Computing;

impl Computing {
    fn enter() -> Computing {
        COMPUTING.with(|computing| computing.set(true));
        Computing
    }
}

impl Drop for Computing {
    fn drop(&mut self) {
        COMPUTING.with(|computing| computing.set(false));
    }
}

/// Takes an object off the list of those being defined, whether the work returned or unwound.
struct Defined;

impl Drop for Defined {
    fn drop(&mut self) {
        DEFINING.with(|open| {
            open.borrow_mut().pop();
        });
    }
}

/// Takes what a count reads off the list, whether the work returned or unwound.
struct Needing;

impl Needing {
    fn enter(reads: Traits) -> Needing {
        NEEDED.with(|open| open.borrow_mut().push(reads));
        Needing
    }
}

impl Drop for Needing {
    fn drop(&mut self) {
        NEEDED.with(|open| {
            open.borrow_mut().pop();
        });
    }
}

/// An ability a permanent has: where it is named and what it says.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct HeldAbility {
    pub(crate) address: AbilityRef,
    pub(crate) body: Arc<Ability>,
    /// The timestamp it was given at: 0 for a printed ability, the grant's for one that was given (CR 613.7a).
    since: u64,
    /// The keyword that adds it, for an ability a keyword adds: it goes when the keyword does.
    keyword: Option<Keyword>,
}

impl HeldAbility {
    /// Whether it is a static ability that applies to anything but its source.
    fn reaches_others(&self) -> bool {
        matches!(&*self.body, Ability::Static { affected, .. } if *affected != Ref::This)
    }
}

/// One effect that changed a permanent, in the order the layers applied them.
#[derive(Debug, Clone, PartialEq)]
// `layer` and `timestamp` are read by the tests of the order the effects applied in.
#[allow(dead_code)]
pub(crate) struct Applied {
    /// What the effect is: a resolved spell or ability's, or one modification of a static ability.
    pub(crate) origin: Grant,
    /// The layer it applied in, or none for a restriction.
    pub(crate) layer: Option<Layer>,
    /// Its place in the order of the layer.
    pub(crate) timestamp: u64,
    /// The change.
    pub(crate) modification: Modification,
}

/// What the layers made of a permanent, or what they have made of it so far while the pass is under way.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct Held {
    id: ObjectId,
    pub(crate) chars: Characteristics,
    /// Its power and toughness once the layers that set them are through (7a and 7b, CR 613.4): the base the modifiers
    /// and counters of 7c add to. Until then, as the card prints them.
    pub(crate) base_pt: (Option<i32>, Option<i32>),
    pub(crate) controller: PlayerId,
    /// The abilities it has: the printed ones less those lost, then those given, in the order they were given.
    pub(crate) abilities: Vec<HeldAbility>,
    /// The keywords it has, in the order they were gained; one it already has is not listed twice unless its instances add up.
    pub(crate) keywords: Vec<Keyword>,
    /// The keywords its keyword counters give with the timestamp each held since: an effect older than the counter does not
    /// take it away (CR 613.7).
    counter_keywords: Vec<(Keyword, u64, u32)>,
    /// The keywords it can't have or gain any more (a lock): a later effect that adds one adds nothing.
    locked: Vec<Keyword>,
    /// The mana cost its card prints, which a keyword given "equal to its mana cost" reads.
    own_cost: Option<mtg_core::mana::ManaCost>,
    /// How many X symbols that mana cost holds.
    own_x: u8,
    /// The subtypes its card prints, which a text change can replace (CR 612).
    printed_subtypes: Vec<mtg_core::card::Subtype>,
    /// Whether it has the ability "This creature can't block" its suspected designation gives (CR 701.60c): an effect
    /// that takes every ability away takes it too.
    pub(crate) suspect_cant_block: bool,
    /// Whether its card prints a static ability that applies to anything but itself, whether or not it still has it: an
    /// ability taken away in layer 6 has applied in the layers before (CR 613.6).
    prints_reach: bool,
    /// The effects that changed it.
    pub(crate) applied: Vec<Applied>,
}

impl Held {
    /// A permanent as its card prints it.
    fn new(object: &GameObject) -> Held {
        let id = object.id();
        let mut abilities = Vec::new();
        let mut keywords = Vec::new();
        for (address, rules) in printed(object) {
            abilities.push(HeldAbility {
                address,
                body: Arc::clone(rules),
                since: 0,
                keyword: None,
            });
            if let Ability::Keyword(keyword) = &**rules {
                keywords.push(keyword.clone());
                let source = AbilitySource::PrintedKeyword(address.ability);
                abilities.extend(provided(id, keyword, source).into_iter().map(
                    |(address, body)| HeldAbility {
                        address,
                        body,
                        since: 0,
                        keyword: Some(keyword.clone()),
                    },
                ));
            }
        }
        // A suspected permanent has menace and "This creature can't block" as long as it is suspected (CR 701.60c).
        let suspected = object
            .permanent()
            .is_some_and(crate::object::PermanentState::suspected);
        abilities.extend(crate::r111_way_riders::r111_riders(object).into_iter().map(
            |(address, body)| HeldAbility {
                address,
                body,
                since: 0,
                keyword: None,
            },
        ));
        if suspected && !keywords.contains(&Keyword::Menace) {
            keywords.push(Keyword::Menace);
        }
        for keyword in crate::r111_way_riders::r111_rider_keywords(object) {
            if !keywords.contains(&keyword) {
                keywords.push(keyword);
            }
        }
        let chars = base(object);
        let prints_reach = abilities.iter().any(HeldAbility::reaches_others);
        Held {
            id,
            base_pt: (chars.power, chars.toughness),
            chars,
            controller: object.controller(),
            abilities,
            keywords,
            counter_keywords: Vec::new(),
            locked: Vec::new(),
            own_cost: object.mana_cost().cloned(),
            own_x: object.card().x_in_cost,
            printed_subtypes: object.card().subtypes.clone(),
            suspect_cant_block: suspected,
            prints_reach,
            applied: Vec::new(),
        }
    }

    /// A card that is not on the battlefield as its card prints it, with the characteristic-defining abilities it has
    /// there: the layers change it like a permanent when a static ability names the zone it is in.
    fn outside(state: &GameState, object: &GameObject) -> Held {
        let mut held = Held::new(object);
        held.chars = outside(state, object, None);
        held.base_pt = (held.chars.power, held.chars.toughness);
        held
    }

    /// Whether it has a static ability that applies to anything but itself, or had one in some layer.
    fn reaches_others(&self) -> bool {
        self.prints_reach || self.abilities.iter().any(HeldAbility::reaches_others)
    }

    /// The changes the layers made, applied to `chars`: the characteristics of a card outside the battlefield with its
    /// own defining abilities, then what the effects and static abilities of the game gave it.
    pub(crate) fn replay(&self, chars: &mut Characteristics) {
        for change in &self.applied {
            change.modification.apply(chars);
        }
    }

    /// What is held now, without the record of what changed it but the goad effects, which a selector reads: the copy a
    /// trial changes.
    fn without_history(&self) -> Held {
        Held {
            applied: self
                .applied
                .iter()
                .filter(|applied| matches!(applied.modification, Modification::Goaded { .. }))
                .cloned()
                .collect(),
            ..self.clone()
        }
    }

    /// A text change of a subtype the card prints (CR 612): the printed subtypes of that kind stop counting, so the others
    /// are held as given ones, and the new word is given in place of the old.
    fn retype_printed(&mut self, from: &TextWord, to: &TextWord) {
        let (TextWord::Subtype(from), TextWord::Subtype(to)) = (from, to) else {
            return;
        };
        if from == to
            || !self.printed_subtypes.contains(from)
            || !self.chars.has_subtype(&self.printed_subtypes, from)
        {
            return;
        }
        let creature = from.is_creature_type();
        let of_kind = |subtype: &mtg_core::card::Subtype| {
            if creature {
                subtype.is_creature_type()
            } else {
                land_types::is_land_type(subtype)
            }
        };
        for kept in self
            .printed_subtypes
            .iter()
            .filter(|subtype| of_kind(subtype) && *subtype != from)
        {
            if !self.chars.subtypes.contains(kept) {
                self.chars.subtypes.push(kept.clone());
            }
        }
        if !self.chars.subtypes.contains(to) {
            self.chars.subtypes.push(to.clone());
        }
        if creature {
            self.chars.creature_types_set = true;
        } else {
            self.chars.land_types_set = true;
        }
    }

    /// Whether an effect keeps the object from having the keyword.
    fn cl19_locks(&self, keyword: &Keyword) -> bool {
        (self.locked.iter()).any(|locked| crate::keywords::goes_with(locked, keyword))
    }

    /// Gives back the keywords of the keyword counters put on after the effect with the timestamp `stamp` that `named`
    /// selects, with the abilities they add.
    fn keep_newer_counter_keywords(&mut self, stamp: u64, named: impl Fn(&Keyword) -> bool) {
        for (keyword, since, count) in self.counter_keywords.clone() {
            if since > stamp && named(&keyword) && !self.cl19_locks(&keyword) {
                self.mp6_counter_keyword(&keyword, since, count);
            }
        }
    }

    /// Gives the keyword of `count` counters put on at `since`. Each exalted counter is an instance of exalted (CR
    /// 122.1b, 702.83b), each with its trigger; one trigger of decayed does what several would.
    fn mp6_counter_keyword(&mut self, keyword: &Keyword, since: u64, count: u32) {
        if !self.keywords.contains(keyword) {
            self.keywords.push(keyword.clone());
        }
        let decayed = *keyword == Keyword::Decayed;
        let instances = match keyword {
            Keyword::Decayed => count.min(1),
            Keyword::Exalted => count,
            _ => 0,
        };
        for nth in 0..instances {
            let source = AbilitySource::GrantedKeyword(Grant::Mp6Counter { decayed, nth });
            let added = provided(self.id, keyword, source);
            self.abilities
                .extend(added.into_iter().map(|(address, body)| HeldAbility {
                    address,
                    body,
                    since,
                    keyword: Some(keyword.clone()),
                }));
        }
    }

    /// Takes every ability and keyword away; a land type that sets the abilities (`land`) takes only those of the rules
    /// text, so the "can't block" of a suspected land creature stays (CR 305.7, 701.60c).
    fn lose_abilities(&mut self, land: bool) {
        self.keywords.clear();
        self.abilities.clear();
        self.suspect_cant_block &= land;
    }

    /// Takes away the one ability at `address` ("~ loses this ability"); the others stay.
    fn e15g_lose(&mut self, address: crate::abilities::AbilityRef) {
        self.abilities.retain(|held| {
            !(held.address.ability == address.ability && held.address.source == address.source)
        });
    }

    /// Gives the abilities `borrowed` names, each kept under its donor; an object never borrows from itself.
    fn gain_borrowed(&mut self, borrowed: &[crate::effects::Borrowed], stamp: u64) {
        for ability in borrowed {
            if ability.donor == self.id {
                continue;
            }
            self.abilities.push(HeldAbility {
                address: AbilityRef::granted(
                    self.id,
                    if ability.r111_current {
                        Grant::R111Lent {
                            donor: ability.donor,
                            nth: ability.index,
                        }
                    } else {
                        Grant::Borrowed {
                            donor: ability.donor,
                            ability: ability.index,
                        }
                    },
                ),
                body: Arc::clone(&ability.body),
                since: stamp,
                keyword: None,
            });
        }
    }

    /// Takes the text box of another object (CR 612.1): the abilities and keywords of its own rules text go, and those of
    /// the donor's take their place, each kept under the donor and its index there; the plain mana abilities follow in
    /// `Modification::apply`.
    fn r612_take_text_box(&mut self, text: &crate::effects::R612TextBox, stamp: u64) {
        let own: Vec<Keyword> = self
            .abilities
            .iter()
            .filter(|held| held.address.source == AbilitySource::Printed)
            .filter_map(|held| match &*held.body {
                Ability::Keyword(keyword) => Some(keyword.clone()),
                _ => None,
            })
            .collect();
        self.abilities.retain(|held| {
            !matches!(
                held.address.source,
                AbilitySource::Printed | AbilitySource::PrintedKeyword(_)
            )
        });
        self.keywords.retain(|keyword| !own.contains(keyword));
        for rules in &text.given {
            let origin = Grant::Borrowed {
                donor: text.donor,
                ability: rules.index,
            };
            match &*rules.body {
                Ability::Keyword(keyword) => {
                    self.change(&Modification::AddKeyword(keyword.clone()), origin, stamp);
                }
                _ => self.abilities.push(HeldAbility {
                    address: AbilityRef::granted(self.id, origin),
                    body: Arc::clone(&rules.body),
                    since: stamp,
                    keyword: None,
                }),
            }
        }
    }

    /// Makes the change `modification` says, as the effect `origin` with the timestamp `stamp` gives it.
    #[allow(clippy::too_many_lines)]
    fn change(&mut self, modification: &Modification, origin: Grant, stamp: u64) {
        // An ability that is a keyword gives the keyword, whichever way the effect words it.
        if let Modification::GrantAbility(granted) = modification
            && let Ability::Keyword(keyword) = &**granted
        {
            self.change(&Modification::AddKeyword(keyword.clone()), origin, stamp);
            return;
        }
        // Several keywords given at once are given one at a time, in the order listed.
        if let Modification::AddKeywords(keywords) = modification {
            for keyword in keywords {
                self.change(&Modification::AddKeyword(keyword.clone()), origin, stamp);
            }
            return;
        }
        modification.apply(&mut self.chars);
        match modification {
            Modification::SetController(player) => self.controller = *player,
            Modification::AddKeyword(keyword) => {
                let mut read = keyword
                    .clone()
                    .with_own_mana_cost_x(self.own_cost.as_ref(), self.own_x);
                if let Grant::Static { source, .. } = origin {
                    read = crate::keywords::r116_beam_me_up::r116_fix_granter(read, source);
                }
                let keyword = &read;
                if self.cl19_locks(keyword) {
                    return;
                }
                if !self.keywords.contains(keyword) || keyword.adds_up() {
                    self.keywords.push(keyword.clone());
                }
                // One trigger of replicate, casualty, conspire or offspring counts every payment of the keyword
                // (`Amount::KeywordPaid`): a second instance (printed and given, CR 702.56b) adds a cost to pay, not a
                // second trigger.
                let counted = crate::mp1_given_costs::counted(keyword);
                if counted.is_some()
                    && self.abilities.iter().any(|held| {
                        held.keyword
                            .as_ref()
                            .is_some_and(|other| crate::mp1_given_costs::counted(other) == counted)
                    })
                {
                    return;
                }
                // Each instance of a keyword adds its abilities, which trigger separately (CR 702.21c, 702.91b,
                // 702.108b), so a keyword the object already has adds them again.
                let source = AbilitySource::GrantedKeyword(origin);
                self.abilities
                    .extend(provided(self.id, keyword, source).into_iter().map(
                        |(address, body)| HeldAbility {
                            address,
                            body,
                            since: stamp,
                            keyword: Some(keyword.clone()),
                        },
                    ));
            }
            Modification::RemoveKeyword(keyword) | Modification::LockKeyword(keyword) => {
                if matches!(modification, Modification::LockKeyword(_))
                    && !self.locked.contains(keyword)
                {
                    self.locked.push(keyword.clone());
                }
                let lost = |held: &Keyword| crate::keywords::goes_with(keyword, held);
                self.keywords.retain(|held| !lost(held));
                self.abilities.retain(|held| {
                    !held.keyword.as_ref().is_some_and(lost)
                        && !matches!(&*held.body, Ability::Keyword(named) if lost(named))
                });
                self.keep_newer_counter_keywords(stamp, lost);
            }
            Modification::RemoveKeywordKind(kind) => {
                let kind = *kind;
                self.keywords.retain(|held| !kind.covers(held));
                self.abilities.retain(|held| {
                    !held
                        .keyword
                        .as_ref()
                        .is_some_and(|keyword| kind.covers(keyword))
                        && !matches!(&*held.body, Ability::Keyword(named) if kind.covers(named))
                });
                self.keep_newer_counter_keywords(stamp, |held| kind.covers(held));
            }
            // "Loses all land types" sets no basic land type, so the abilities stay (CR 305.7).
            Modification::SetLandTypes(types) if types.is_empty() => {}
            // The land has no ability of its rules text any more (CR 305.7); a layer 6 effect can still give one.
            Modification::LoseAbilities | Modification::SetLandTypes(_) => {
                self.lose_abilities(matches!(modification, Modification::SetLandTypes(_)));
                self.keep_newer_counter_keywords(stamp, |_| true);
            }
            Modification::LoseAbilitiesExceptMana => {
                self.keywords.clear();
                self.abilities.retain(|held| held.body.is_mana_ability());
                self.suspect_cant_block = false;
                self.keep_newer_counter_keywords(stamp, |_| true);
            }
            Modification::LoseAbility(address) => self.e15g_lose(*address),
            Modification::GrantAbility(granted) => self.abilities.push(HeldAbility {
                address: AbilityRef::granted(self.id, origin),
                body: Arc::clone(granted),
                since: stamp,
                keyword: None,
            }),
            Modification::GainAbilities(borrowed) => self.gain_borrowed(borrowed, stamp),
            Modification::R114StickerAbilities(given) => {
                for sticker in given {
                    let origin = Grant::R114Sticker(sticker.at);
                    match &*sticker.body {
                        Ability::Keyword(keyword) => {
                            self.change(&Modification::AddKeyword(keyword.clone()), origin, stamp);
                        }
                        _ => self.abilities.push(HeldAbility {
                            address: AbilityRef::granted(self.id, origin),
                            body: Arc::clone(&sticker.body),
                            since: stamp,
                            keyword: None,
                        }),
                    }
                }
            }
            Modification::R612TextBoxOf(text) => self.r612_take_text_box(text, stamp),
            Modification::ChangeText { from, to } => {
                self.retype_printed(from, to);
                for held in &mut self.abilities {
                    held.body = crate::text_change::ability(&held.body, from, to);
                    if let Some(keyword) = held.keyword.as_mut() {
                        *keyword = crate::text_change::keyword(keyword, from, to);
                    }
                }
                for keyword in &mut self.keywords {
                    *keyword = crate::text_change::keyword(keyword, from, to);
                }
            }
            // Given one at a time above; an exchange is worked out into `R612TextBoxOf` for each object (`Pass::apply`).
            Modification::AddKeywords(_)
            | Modification::R612ExchangeTextBoxes
            | Modification::AddType(_)
            | Modification::RemoveType(_)
            | Modification::SetTypes(_)
            | Modification::AddSupertype(_)
            | Modification::RemoveSupertype(_)
            | Modification::AddSubtype(_)
            | Modification::R2051RemoveSubtype(_)
            | Modification::SetCreatureTypes(_)
            | Modification::Cle2SetArtifactTypes(_)
            | Modification::GrantText(_)
            | Modification::AddNameWords(_)
            | Modification::Ce6AddNameWords { .. }
            | Modification::SetName(_)
            | Modification::R2013AllCreatureNames
            | Modification::AddAllCreatureTypes
            | Modification::SetColors(_)
            | Modification::AddColors(_)
            | Modification::SetPowerToughness { .. }
            | Modification::SetPower(_)
            | Modification::SetToughness(_)
            | Modification::ModifyPowerToughness { .. }
            | Modification::SwitchPowerToughness
            | Modification::CantAttack
            | Modification::CantAttackYou { .. }
            | Modification::R6601CantAttackPlayers { .. }
            | Modification::CantAttackOwner { .. }
            | Modification::CantBeBlockedUnlessAttackingOwner
            | Modification::CantBlock
            | Modification::R1012ControlKept
            | Modification::R3034CantBeEnchanted
            | Modification::DoesntUntap
            | Modification::R6700KeepsLastLoyalty
            | Modification::CantBeTurnedFaceUp
            | Modification::R119CantBeBeamedUp
            | Modification::CantBeBlocked
            | Modification::CantBeBlockedBy { .. }
            | Modification::CanBlockOnly { .. }
            | Modification::MinBlockers(_)
            | Modification::MaxBlockers(_)
            | Modification::BlockedByAll
            | Modification::BlocksAdditional(_)
            | Modification::Goaded { .. } => {}
        }
    }
}

/// What the layers make of every permanent of a state, and the keywords they give to players.
#[derive(Debug)]
pub(crate) struct Layers {
    held: ById<Held>,
    /// What static abilities give to players ("You have hexproof.").
    players: BTreeMap<PlayerId, PlayerHeld>,
    /// Whether the order of two effects hung on what one does to a permanent ([`Pass::contested`]).
    contested: bool,
    /// The abilities of the battlefield readings pick from these layers.
    pub(crate) picks: picked::Picks,
    /// The objects whose static abilities reach others, in id order, once a patch of a few permanents asked for them.
    reaching: OnceLock<Box<[ObjectId]>>,
}

/// What the layers gave a player: their keywords, and the record of the effects that changed them.
#[derive(Debug, Clone, PartialEq, Default)]
pub(crate) struct PlayerHeld {
    /// The keywords static abilities give them, in the order they were gained.
    pub(crate) keywords: Vec<Keyword>,
    /// The effects that gave them a keyword or took one, in the order applied.
    pub(crate) applied: Vec<Applied>,
}

impl Layers {
    /// The objects whose static abilities reach others, in id order.
    fn reaching(&self) -> &[ObjectId] {
        self.reaching.get_or_init(|| {
            let reach = self.held.iter().filter(|(_, held)| held.reaches_others());
            reach.map(|(id, _)| id).collect()
        })
    }

    /// The layers of a state with nothing to derive.
    const fn bare() -> Layers {
        Layers {
            held: ById::new(),
            players: BTreeMap::new(),
            contested: false,
            picks: picked::Picks::new(),
            reaching: OnceLock::new(),
        }
    }

    /// What the layers made of the permanent `id`, or none for an object that is not on the battlefield.
    pub(crate) fn get(&self, id: ObjectId) -> Option<&Held> {
        self.held.get(id).map(|held| &**held)
    }

    /// The objects the layers made something of, in id order.
    pub(crate) fn held_ids(&self) -> impl Iterator<Item = ObjectId> + '_ {
        self.held.ids().iter().copied()
    }

    /// The keywords the layers gave to the player `id`.
    pub(crate) fn player_keywords(&self, id: PlayerId) -> &[Keyword] {
        self.players
            .get(&id)
            .map_or(&[], |held| held.keywords.as_slice())
    }

    /// What the layers gave the player `id`, or none while they gave nothing.
    pub(crate) fn player(&self, id: PlayerId) -> Option<&PlayerHeld> {
        self.players.get(&id)
    }
}

/// The reading of a state whose pass is under way.
static EMPTY: Layers = Layers::bare();

/// The layers of a state, built when first asked for and dropped when the state changes: the pass's result, or the
/// empty reading of a state with nothing to derive, which keeps the picks of its battlefield all the same.
///
/// It is shared with a twin of the state ([`GameState::twin`]) until one of the two changes.
#[derive(Default)]
pub(crate) struct LayersCache(Arc<Kept>);

/// What is kept of one state, each part worked out when first read.
#[derive(Default)]
struct Kept {
    derived: Slot,
    /// The layers as they were before the events that changed the permanents listed and nothing the layers make of any
    /// other one (`still::Left::Except`); read while `derived` is not worked out, and taken by the reading that works it out.
    before: Mutex<Option<Before>>,
    /// What the effects the pass applies read besides the permanents (`still::reads_of`).
    reads: OnceLock<Reads>,
    /// What the static abilities of the permanents read before some events, with the permanents those events changed, none
    /// of which read anything for others; read while `reads` is not worked out.
    read_before: Option<(Arc<still::Standing>, Vec<ObjectId>)>,
    bare: OnceLock<Layers>,
    /// The layers of the face views of this state (`GameState::with_face`), by card and face: a view differs from the
    /// state by the face of one card, so its layers change exactly when the state's do and are dropped with them.
    faced: Mutex<BTreeMap<(ObjectId, Option<u8>), Slot>>,
    /// The permanents whose rules add sacrifices to costs (`r110_sacrifice_tax`), listed from this state's layers.
    levies: OnceLock<Box<[ObjectId]>>,
    lists: Arc<Lists>,
    /// Whether `derived` was made from `before`, so nothing changed but what the events since listed.
    patched: OnceLock<bool>,
    /// The lists as they were before some events, with the objects those events changed; good while each reading of the
    /// layers since was made from the one before it.
    lists_before: Option<(Arc<Lists>, Vec<ObjectId>)>,
}

/// What the pass over the layers reads besides the permanents.
#[derive(Clone)]
struct Reads {
    /// Of it, what their static abilities read.
    permanents: Arc<still::Standing>,
    /// All of it but what a permanent reads for itself alone.
    all: still::Reads,
    /// What the cards outside the battlefield measure for themselves, while an effect looks at any.
    shown: still::Reads,
}

/// The objects listed from the layers of one state, each list made when first read.
#[derive(Default)]
struct Lists {
    /// The objects whose abilities may work where they are (`card_facts::working`), listed from this state's layers.
    working: OnceLock<Box<[ObjectId]>>,
    /// The permanents with a triggered ability, listed from this state's layers.
    watching: OnceLock<Watchers>,
    /// The permanents with an ability to activate, mana abilities among them, listed from this state's layers.
    acting: OnceLock<Arc<[ObjectId]>>,
    /// The cards elsewhere with a triggered ability that works where they are, listed from this state's layers.
    watching_elsewhere: OnceLock<Watchers>,
    /// The replacement effects that work where they are, of the battlefield alone (a forecast leaves the cards elsewhere
    /// out) and of every zone.
    replacing: [OnceLock<Box<[crate::replace::Source]>>; 2],
}

impl Lists {
    /// Whether every list `older` holds was made here too.
    fn cover(&self, older: &Lists) -> bool {
        let made = |here: bool, there: bool| here || !there;
        made(self.working.get().is_some(), older.working.get().is_some())
            && made(self.acting.get().is_some(), older.acting.get().is_some())
            && made(
                self.watching.get().is_some(),
                older.watching.get().is_some(),
            )
            && self
                .replacing
                .iter()
                .zip(&older.replacing)
                .all(|(here, there)| made(here.get().is_some(), there.get().is_some()))
    }
}

/// `stale` with `changed`, each once.
fn with_changed(mut stale: Vec<ObjectId>, changed: &[ObjectId]) -> Vec<ObjectId> {
    if stale.len() + changed.len() <= SHORT {
        for id in changed {
            if !stale.contains(id) {
                stale.push(*id);
            }
        }
        return stale;
    }
    let known = Ids::of(&stale);
    let mut fresh: Vec<ObjectId> = Vec::with_capacity(changed.len());
    for id in changed {
        // A batch names each object it changes once or twice, side by side.
        if fresh.last() != Some(id) && !known.has(*id) {
            fresh.push(*id);
        }
    }
    drop(known);
    if fresh.len() > 1 {
        let mut met = std::collections::BTreeSet::new();
        fresh.retain(|id| met.insert(*id));
    }
    stale.extend(fresh);
    stale
}

/// How long a list of ids may be to be searched from end to end.
const SHORT: usize = 32;

/// A list of ids asked many times whether it holds one: a long one is sorted first.
struct Ids<'a>(std::borrow::Cow<'a, [ObjectId]>);

impl<'a> Ids<'a> {
    fn of(ids: &'a [ObjectId]) -> Ids<'a> {
        if ids.len() <= SHORT || ids.is_sorted() {
            return Ids(ids.into());
        }
        let mut sorted = ids.to_vec();
        sorted.sort_unstable();
        Ids(sorted.into())
    }

    fn has(&self, id: ObjectId) -> bool {
        if self.0.len() <= SHORT {
            self.0.contains(&id)
        } else {
            self.0.binary_search(&id).is_ok()
        }
    }
}

/// The layers of one state, filled when first read.
type Slot = Arc<OnceLock<Layers>>;

/// The layers of an earlier state with the objects that changed since.
type Before = (Slot, Vec<ObjectId>);

impl Kept {
    /// Whether nothing is kept and nothing kept later could be another state's too.
    fn is_fresh(&mut self) -> bool {
        Arc::get_mut(&mut self.derived).is_some_and(|derived| derived.get().is_none())
            && self.before.get_mut().is_ok_and(|before| before.is_none())
            && self.reads.get().is_none()
            && self.read_before.is_none()
            && self.lists_before.is_none()
            && self.patched.get().is_none()
            && self.bare.get().is_none()
            && self.levies.get().is_none()
            && Arc::get_mut(&mut self.lists).is_some_and(|lists| {
                lists.working.get().is_none()
                    && lists.watching.get().is_none()
                    && lists.acting.get().is_none()
                    && lists.watching_elsewhere.get().is_none()
                    && lists.replacing.iter().all(|kept| kept.get().is_none())
            })
            && self.faced.get_mut().is_ok_and(|faced| faced.is_empty())
    }

    /// The layers `derived` follows from, shared with this state.
    fn before(&self) -> Option<Before> {
        self.before.lock().ok()?.clone()
    }

    /// The layers `derived` follows from for the reading that works it out: its own where no other state shares them.
    fn take_before(&self) -> Option<(Layers, Vec<ObjectId>)> {
        let (slot, changed) = self.before.lock().ok()?.take()?;
        let layers = match Arc::try_unwrap(slot) {
            Ok(slot) => slot.into_inner()?,
            Err(shared) => {
                let before = shared.get()?;
                #[cfg(test)]
                COPIED.with(|count| count.set(count.get() + before.held.len()));
                Layers {
                    held: before.held.clone(),
                    players: before.players.clone(),
                    contested: before.contested,
                    picks: picked::Picks::new(),
                    reaching: before.reaching.clone(),
                }
            }
        };
        Some((layers, changed))
    }

    /// What is known of what the permanents read once `changed`, which read nothing for others, have changed.
    fn read_but_for(&self, changed: &[ObjectId]) -> Option<(Arc<still::Standing>, Vec<ObjectId>)> {
        let (read, stale) = match self.reads.get() {
            Some(reads) => (Arc::clone(&reads.permanents), Vec::new()),
            None => self.read_before.clone()?,
        };
        Some((read, with_changed(stale, changed)))
    }

    /// The lists that are good for all objects but those named once `changed` have changed.
    fn lists_but_for(&self, changed: &[ObjectId]) -> (Arc<Lists>, Vec<ObjectId>) {
        let older = self
            .lists_before
            .as_ref()
            .filter(|_| self.derived.get().is_none() || self.patched.get() == Some(&true))
            .filter(|(older, _)| !self.lists.cover(older));
        match older {
            Some((older, stale)) => (Arc::clone(older), with_changed(stale.clone(), changed)),
            None => (Arc::clone(&self.lists), with_changed(Vec::new(), changed)),
        }
    }
}

impl LayersCache {
    /// Forgets the result: the state it was built for has changed. A twin of the state before the change keeps it.
    pub(crate) fn reset(&mut self) {
        match Arc::get_mut(&mut self.0) {
            Some(kept) => {
                if !kept.is_fresh() {
                    *kept = Kept::default();
                }
            }
            None => *self = LayersCache::default(),
        }
    }

    /// Forgets what the event that follows changes (`still::left_by`) and keeps the rest for the state after it.
    pub(crate) fn keep(&mut self, left: &Left) {
        if *left == Left::Nothing || !self.is_kept() {
            return self.reset();
        }
        if let Left::Except {
            changed,
            read,
            lists,
        } = left
        {
            let known = (!read).then(|| self.0.read_but_for(changed)).flatten();
            return self.keep_all_but(changed, known, *lists);
        }
        if let Some(kept) = Arc::get_mut(&mut self.0) {
            kept.bare.take();
            kept.levies.take();
            if let Ok(faced) = kept.faced.get_mut() {
                faced.clear();
            }
            if *left != Left::LayersAndLists {
                kept.lists = Arc::default();
                kept.lists_before = None;
                kept.read_before = kept.read_but_for(&[]);
                kept.reads.take();
            }
            return;
        }
        // What makes the lists (the permanents, the effects, the cards elsewhere) is what the reads hang on.
        let (lists, lists_before, reads, read_before) = if *left == Left::LayersAndLists {
            let kept = &self.0;
            (
                Arc::clone(&kept.lists),
                kept.lists_before.clone(),
                kept.reads.clone(),
                kept.read_before.clone(),
            )
        } else {
            (
                Arc::default(),
                None,
                OnceLock::new(),
                self.0.read_but_for(&[]),
            )
        };
        self.0 = Arc::new(Kept {
            derived: Arc::clone(&self.0.derived),
            before: Mutex::new(self.0.before()),
            lists,
            lists_before,
            patched: self.0.patched.clone(),
            reads,
            read_before,
            ..Kept::default()
        });
    }

    /// [`LayersCache::keep`] once the event is folded, for what was read in the middle of it: a permanent half made then (one
    /// that has not turned to its face yet) may have read what it does not read now, so what the permanents read is taken
    /// from before the event.
    pub(crate) fn keep_folded(&mut self, left: &Left) {
        match left {
            Left::Except { changed, lists, .. } if self.is_kept() => {
                let known = self.0.read_before.clone();
                self.keep_all_but(changed, known, *lists);
            }
            _ => self.keep(left),
        }
    }

    /// Whether the layers of the state are kept, or those they follow from.
    pub(crate) fn is_kept(&self) -> bool {
        self.0.derived.get().is_some() || self.0.before.lock().is_ok_and(|before| before.is_some())
    }

    /// Keeps the layers for every permanent but those `changed`, which the next reading works out (`patched`), and what is
    /// known of what the permanents read; the lists too when they hold for all others.
    fn keep_all_but(
        &mut self,
        changed: &[ObjectId],
        read_before: Option<(Arc<still::Standing>, Vec<ObjectId>)>,
        lists: bool,
    ) {
        let lists_before = lists.then(|| self.0.lists_but_for(changed));
        let (slot, stale) = match Arc::get_mut(&mut self.0) {
            Some(kept) if kept.derived.get().is_none() => {
                kept.before.get_mut().ok().and_then(Option::take)
            }
            Some(_) => None,
            None => (self.0.before()).filter(|_| self.0.derived.get().is_none()),
        }
        .unwrap_or_else(|| (Arc::clone(&self.0.derived), Vec::new()));
        let next = Kept {
            before: Mutex::new(Some((slot, with_changed(stale, changed)))),
            read_before,
            lists_before,
            ..Kept::default()
        };
        // A run of events with nothing read between them keeps its place.
        match Arc::get_mut(&mut self.0) {
            Some(kept) => *kept = next,
            None => self.0 = Arc::new(next),
        }
    }

    /// The cache of a copy that is the same state until one of the two changes.
    pub(crate) fn twin(&self) -> LayersCache {
        LayersCache(Arc::clone(&self.0))
    }

    /// Has `view`, this state with the card `id` as `face`, keep its layers with this state's: worked out once for as
    /// long as this state's are kept.
    pub(crate) fn share_with_face(&self, view: &mut LayersCache, id: ObjectId, face: Option<u8>) {
        if let Ok(mut faced) = self.0.faced.lock() {
            *view = LayersCache(Arc::new(Kept {
                derived: Arc::clone(faced.entry((id, face)).or_default()),
                ..Kept::default()
            }));
        }
    }
}

// A clone may be changed by hand, so it works out its own layers when it first needs them; `GameState::twin` shares them.
impl Clone for LayersCache {
    fn clone(&self) -> Self {
        LayersCache::default()
    }
}

impl fmt::Debug for LayersCache {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("LayersCache")
    }
}

/// Where the layers `kept` of `state` differ from those `made` afresh.
fn difference(state: &GameState, kept: &Layers, made: &Layers) -> Option<String> {
    let permanent = kept
        .held
        .ids()
        .iter()
        .chain(made.held.ids())
        .find(|id| kept.held.get(**id) != made.held.get(**id));
    if let Some(id) = permanent {
        let name = state
            .object(*id)
            .map(|object| (object.card().name.clone(), object.zone()));
        return Some(format!(
            "{name:?} (cards held elsewhere: {:?}) was {:?}, is {:?}",
            outside_zones(state, &statics_elsewhere(state)),
            kept.held.get(*id),
            made.held.get(*id)
        ));
    }
    (kept.players != made.players)
        .then(|| format!("players were {:?}, are {:?}", kept.players, made.players))
}

impl GameState {
    /// What the layers make of every permanent now: nothing while no effect, no static ability and no +1/+1 or -1/-1 counter
    /// can be in play (a game of cards with none costs nothing) and while the pass itself is under way, which reads its own
    /// objects.
    pub(crate) fn layers(&self) -> &Layers {
        if COMPUTING.with(Cell::get) {
            return &EMPTY;
        }
        if self.derives_nothing() {
            return self.layers.0.bare.get_or_init(Layers::bare);
        }
        self.layers.0.derived.get_or_init(|| {
            let _computing = Computing::enter();
            if let Some((before, changed)) = self.layers.0.take_before()
                && let Some(patched) = still::patched(self, before, &changed)
            {
                debug_assert!(
                    difference(self, &patched, &compute(self)).is_none(),
                    "{changed:?} changed more than itself: {}",
                    difference(self, &patched, &compute(self)).unwrap_or_default()
                );
                let _ = self.layers.0.patched.set(true);
                #[cfg(test)]
                PATCHED.with(|count| count.set(count.get() + 1));
                return patched;
            }
            let _ = self.layers.0.patched.set(false);
            #[cfg(test)]
            COMPUTED.with(|count| count.set(count.get() + 1));
            compute(self)
        })
    }

    /// Whether no effect, no static ability and no counter can be in play for the layers to apply.
    pub(crate) fn derives_nothing(&self) -> bool {
        self.effects.is_empty()
            && self.ring.is_empty()
            && self.un34.on.is_empty()
            && !self.statics_possible
            && !self.possible.counters
            && !self.possible.suspected
    }

    /// What the pass over the layers reads besides the permanents (`still::reads_of`).
    fn layers_read(&self) -> &Reads {
        self.layers.0.reads.get_or_init(|| {
            let permanents = match &self.layers.0.read_before {
                Some((read, changed)) => read.after(self, changed),
                None => still::of_permanents(self),
            };
            debug_assert!(
                permanents == still::of_permanents(self),
                "the permanents read something else after {:?}",
                self.layers.0.read_before
            );
            let (all, shown) = still::reads_of(self, &permanents);
            Reads {
                all,
                shown,
                permanents: Arc::new(permanents),
            }
        })
    }

    /// Where the layers kept over an event differ from those a new pass makes; for debug builds.
    pub(crate) fn layers_differ(&self) -> Option<String> {
        let kept = self.layers.0.derived.get()?;
        let _computing = Computing::enter();
        difference(self, kept, &compute(self))
    }

    /// Whether the layers of this state are kept, or those they follow from: with nothing kept, no event has anything to
    /// leave.
    pub(crate) fn keeps_layers(&self) -> bool {
        self.layers.is_kept()
    }

    /// The lists from before some events, with the objects those changed in id order, while they are good for the others.
    fn lists_before(&self) -> Option<(&Lists, Vec<ObjectId>)> {
        if COMPUTING.with(Cell::get) || self.derives_nothing() {
            return None;
        }
        self.layers();
        let kept = &self.layers.0;
        let (lists, changed) = kept.lists_before.as_ref()?;
        (kept.patched.get() == Some(&true)).then(|| {
            let mut changed = changed.clone();
            changed.sort_unstable();
            (&**lists, changed)
        })
    }

    /// The objects whose abilities may work where they are, in id order (`card_facts::working`): listed once for as
    /// long as the layers are kept, and listed afresh while a pass is under way, whose reading of the objects is its own.
    pub(crate) fn working_objects(&self) -> std::borrow::Cow<'_, [ObjectId]> {
        if COMPUTING.with(Cell::get) {
            return crate::card_facts::working(self).into();
        }
        let kept = self.layers.0.lists.working.get_or_init(|| {
            let before = self
                .lists_before()
                .and_then(|(lists, changed)| Some((lists.working.get()?, changed)));
            match before {
                Some((kept, changed)) => {
                    crate::card_facts::working_but_for(self, kept, &changed).into_boxed_slice()
                }
                None => crate::card_facts::working(self).into_boxed_slice(),
            }
        });
        debug_assert!(
            **kept == *crate::card_facts::working(self),
            "an object works or works no more: {:?}",
            crate::card_facts::differs(self, kept)
        );
        kept.as_ref().into()
    }

    /// The permanents with a triggered ability, listed once for as long as the layers are kept.
    pub(crate) fn watching_permanents(&self) -> &Watchers {
        let kept = self.layers.0.lists.watching.get_or_init(|| {
            let before = self
                .lists_before()
                .and_then(|(lists, changed)| Some((lists.watching.get()?, changed)));
            match before {
                Some((kept, changed)) => kept.permanents_but_for(self, &changed),
                None => Watchers::permanents(self),
            }
        });
        debug_assert!(*kept == Watchers::permanents(self), "a watcher changed");
        kept
    }

    /// The permanents that may have an ability to activate, mana abilities among them, in battlefield order: listed once
    /// for as long as the layers are kept. Every permanent on a small battlefield, where the list costs what it saves, and while a pass
    /// is under way, whose reading of them is its own.
    pub(crate) fn acting_permanents(&self) -> &[ObjectId] {
        let here = self.zone(Zone::Battlefield);
        if here.len() < CROWD || !settled() {
            return here;
        }
        let acts = |id: &ObjectId| crate::ability_reader::acts(self, *id);
        let list = || -> Arc<[ObjectId]> { here.iter().copied().filter(acts).collect() };
        let kept = self.layers.0.lists.acting.get_or_init(|| {
            let before = self
                .lists_before()
                .and_then(|(lists, changed)| Some((lists.acting.get()?, changed)));
            let Some((kept, changed)) = before else {
                return list();
            };
            let is_changed = |id: &ObjectId| changed.binary_search(id).is_ok();
            let now = |id: &ObjectId| {
                self.object(*id)
                    .is_some_and(|object| object.zone() == Zone::Battlefield)
                    && acts(id)
            };
            // Most events tap a permanent or change a number: the list stays, and is shared. One that left and came back
            // lies at the end now.
            let in_order = || {
                let mut kept = kept.iter().peekable();
                for id in here {
                    kept.next_if_eq(&id);
                }
                kept.next().is_none()
            };
            if changed.iter().all(|id| kept.contains(id) == now(id)) && in_order() {
                return Arc::clone(kept);
            }
            if changed.iter().any(now) {
                // In battlefield order, as a new list is.
                let mut kept = kept.iter().filter(|id| !is_changed(id)).peekable();
                let stays = |id: &ObjectId| {
                    kept.next_if(|kept| *kept == id).is_some() || is_changed(id) && acts(id)
                };
                here.iter().copied().filter(stays).collect()
            } else {
                kept.iter().copied().filter(|id| !is_changed(id)).collect()
            }
        });
        debug_assert!(**kept == *list(), "a permanent acts or acts no more");
        kept
    }

    /// The cards that are not on the battlefield with a triggered ability that works where they are, listed once for as
    /// long as the layers are kept.
    pub(crate) fn watching_elsewhere(&self) -> &Watchers {
        let kept = self
            .layers
            .0
            .lists
            .watching_elsewhere
            .get_or_init(|| Watchers::elsewhere(self));
        debug_assert!(*kept == Watchers::elsewhere(self), "a watcher changed");
        kept
    }

    /// The replacement effects `find` lists of this state, kept for as long as the layers are, apart for a state whose
    /// cards outside the battlefield are left out. `mend` makes them from those before some events and the objects these
    /// changed.
    pub(crate) fn replacing(
        &self,
        find: impl FnOnce() -> Vec<crate::replace::Source>,
        mend: impl FnOnce(&[crate::replace::Source], &[ObjectId]) -> Vec<crate::replace::Source>,
    ) -> &[crate::replace::Source] {
        let which = usize::from(self.possible.elsewhere);
        self.layers.0.lists.replacing[which].get_or_init(|| {
            let before = self
                .lists_before()
                .and_then(|(lists, changed)| Some((lists.replacing[which].get()?, changed)));
            match before {
                Some((kept, changed)) => mend(kept, &changed).into_boxed_slice(),
                None => find().into_boxed_slice(),
            }
        })
    }

    /// The permanents `find` lists of this state, kept for as long as the layers are: the sources of a rule that every
    /// mana ability asks for. Listed afresh while a pass or a count of it is under way.
    pub(crate) fn levying(
        &self,
        find: impl Fn(&GameState) -> Vec<ObjectId>,
    ) -> std::borrow::Cow<'_, [ObjectId]> {
        if !settled() {
            return find(self).into();
        }
        self.layers
            .0
            .levies
            .get_or_init(|| find(self).into_boxed_slice())
            .as_ref()
            .into()
    }
}

/// Whether an event leaves what the layers make of the permanents as it was: who has priority, the mana pool, the order
/// and removal of triggers and the journal of a resolution are not among the things the layers read.
pub(crate) fn leaves_alone(event: &Event) -> bool {
    matches!(
        event,
        Event::PriorityGranted { .. }
            | Event::PriorityPassed { .. }
            | Event::ManaAdded { .. }
            | Event::ManaAbilityActivated { .. }
            | Event::ManaSpent { .. }
            | Event::ManaPoolEmptied { .. }
            | Event::TriggersOrdered { .. }
            | Event::TriggerRemoved { .. }
            | Event::AbilityTriggered { .. }
            | Event::StepDone { .. }
            | Event::R115Continued { .. }
            | Event::ChoiceMade { .. }
            | Event::PilesReopened { .. }
            | Event::OptionTaken { .. }
            | Event::LoopOffered(_)
            | Event::LoopStopped { .. }
            | Event::ResolutionBegan { .. }
    )
}

/// Whether the event changes what a mana pool holds, which a static ability may read (Omnath, Locus of Mana).
pub(crate) fn r5523_moves_mana(event: &Event) -> bool {
    matches!(
        event,
        Event::ManaAdded { .. } | Event::ManaSpent { .. } | Event::ManaPoolEmptied { .. }
    )
}

/// How the objects of the game are read: the pass's objects as they are, and perhaps some of them as a trial changed them.
#[derive(Debug, Clone, Copy)]
pub(crate) struct View<'a> {
    base: &'a ById<Held>,
    over: Option<&'a BTreeMap<ObjectId, Arc<Held>>>,
    /// The counts the pass has made of `base`; none while a trial changes some of it.
    pub(crate) counts: Option<&'a counts::Counts>,
}

impl<'a> View<'a> {
    /// The finished layers of a state.
    pub(crate) fn of(layers: &'a Layers) -> View<'a> {
        View {
            base: &layers.held,
            over: None,
            counts: None,
        }
    }

    /// What is held of the permanent `id`.
    pub(crate) fn get(&self, id: ObjectId) -> Option<&'a Held> {
        self.over
            .and_then(|over| over.get(&id))
            .or_else(|| self.base.get(id))
            .map(|held| &**held)
    }

    /// Every permanent with what is held of it, in id order.
    fn iter(self) -> impl Iterator<Item = (ObjectId, &'a Held)> {
        self.base
            .ids()
            .iter()
            .filter_map(move |id| self.get(*id).map(|held| (*id, held)))
    }
}

/// How a layer finds a candidate again once it has been applied.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
enum Key {
    /// A continuous effect of a resolved spell or ability.
    Effect(EffectId),
    /// The modification `usize` of the static ability at this address.
    Static(AbilityRef, usize),
}

/// A static ability's modification, with what it needs to be worked out again.
#[derive(Debug, Clone)]
struct StaticCand {
    /// The permanent with the ability.
    holder: ObjectRef,
    address: AbilityRef,
    body: Arc<Ability>,
    /// The modification's index among the ability's.
    index: usize,
}

/// Where a candidate comes from.
enum Source<'a> {
    Registered(&'a ContinuousEffect),
    Static(StaticCand),
}

/// An effect waiting to apply in the layer being worked through.
struct Cand<'a> {
    key: Key,
    layer: Option<Layer>,
    /// Whether it comes from a characteristic-defining ability, which applies first and depends on none but its kind.
    defining: bool,
    timestamp: u64,
    origin: Grant,
    what: Source<'a>,
    /// The static ability it is a modification of: its modifications apply to the same permanents (CR 613.6), so none
    /// depends on another.
    ability: Option<AbilityRef>,
    /// What it reads of the game and what it writes, which only a layer with several effects needs to know: it is a pair of
    /// them that can depend on each other.
    reads: Traits,
    writes: Traits,
    /// What of `reads` it reads of other objects than its source: all but whether the source still has the ability and
    /// who controls it.
    beyond: Traits,
    known: bool,
    /// Its place in [`Told`].
    place: usize,
}

/// The permanents from which on those that act are listed ([`GameState::acting_permanents`]): with fewer, the list costs
/// more than it saves.
const CROWD: usize = 256;

/// What an effect was found to do: nothing, or what it does to which permanents.
struct Does(Option<Foot>);

/// What the rounds of a layer have found of its effects, by [`Cand::place`]. An effect that applies changes what another
/// does only where it touches it ([`Cand::touched_by`]), so the next round asks again of those alone.
#[derive(Default)]
struct Told {
    /// What each effect does as the pass stands.
    feet: Vec<Option<Does>>,
    /// For each effect, whether it depends on another (CR 613.8a).
    hangs: Vec<Vec<Option<bool>>>,
}

impl Told {
    /// Gives each effect of `waiting` that has none yet a place.
    fn seat(&mut self, waiting: &mut [Cand<'_>]) {
        for cand in waiting {
            if cand.place == usize::MAX {
                cand.place = self.feet.len();
                self.feet.push(None);
                self.hangs.push(Vec::new());
            }
        }
    }

    /// Whether the effect at `a` depends on the one at `b`, as far as it was asked.
    fn hangs(&self, a: usize, b: usize) -> Option<bool> {
        self.hangs[a].get(b).copied().flatten()
    }

    fn note(&mut self, a: usize, b: usize, hangs: bool) {
        let row = &mut self.hangs[a];
        if row.len() <= b {
            row.resize(b + 1, None);
        }
        row[b] = Some(hangs);
    }

    /// Forgets what `chosen`, which has applied to `set`, may have changed for those of `waiting`.
    fn applied(&mut self, chosen: &Cand<'_>, set: &BTreeSet<ObjectId>, waiting: &[Cand<'_>]) {
        let touched = waiting.iter().filter(|cand| {
            cand.ability.is_some() && cand.ability == chosen.ability
                || cand.touched_by(chosen.writes, set)
        });
        for place in touched.map(|cand| cand.place) {
            self.feet[place] = None;
            self.hangs[place].clear();
            for row in &mut self.hangs {
                if let Some(told) = row.get_mut(place) {
                    *told = None;
                }
            }
        }
    }
}

impl Cand<'_> {
    /// Whether an effect that `writes` to the objects `set` may change what it does: most effects read of their own source
    /// alone what others write, and one whose source is left as it is stays as it was.
    fn touched_by(&self, writes: Traits, set: &BTreeSet<ObjectId>) -> bool {
        self.beyond.meets(writes) || self.holder().is_none_or(|holder| set.contains(&holder))
    }

    /// The permanent whose abilities and controller it reads for itself; none for an effect of a resolved spell or ability.
    fn holder(&self) -> Option<ObjectId> {
        match &self.what {
            Source::Static(cand) => Some(cand.holder.id),
            Source::Registered(_) => None,
        }
    }

    /// The order effects apply in when nothing depends on anything: the characteristic-defining abilities first (CR
    /// 613.3), then by timestamp, registered effects by id before static ones by source, ability and modification, with
    /// the loss of abilities first within an ability.
    fn order(&self) -> (bool, u64, Key, bool, Key) {
        // Within one static ability the loss of all abilities applies first, so what the same ability gives stays (CR 613.1f).
        let loses = match &self.what {
            Source::Static(cand) => matches!(
                &*cand.body,
                Ability::Static { mods, .. } if matches!(mods.get(cand.index), Some(Wanted::LoseAbilities | Wanted::LoseAbilitiesExceptMana))
            ),
            Source::Registered(_) => false,
        };
        let group = match self.key {
            Key::Static(address, _) => Key::Static(address, 0),
            key @ Key::Effect(_) => key,
        };
        (!self.defining, self.timestamp, group, !loses, self.key)
    }
}

/// What an effect does now: the change, and the permanents it makes it to.
#[derive(Debug, Clone, PartialEq)]
struct Foot {
    modification: Modification,
    /// What it does to an object whose amounts read the object itself (`Ref::Affected`), else the same change for all.
    each: BTreeMap<ObjectId, Modification>,
    set: BTreeSet<ObjectId>,
    /// The players it gives a keyword to or takes one from.
    players: BTreeSet<PlayerId>,
}

impl Foot {
    /// The change made to the object `id`.
    fn change_for(&self, id: ObjectId) -> &Modification {
        self.each.get(&id).unwrap_or(&self.modification)
    }
}

/// The effects of a static ability that began to apply in an earlier layer: they go on applying to the permanents they
/// began with, whatever has happened to the ability since (CR 613.6).
struct Started {
    holder: ObjectRef,
    body: Arc<Ability>,
    /// The timestamp its effects had (CR 613.7a).
    stamp: u64,
    set: BTreeSet<ObjectId>,
    players: BTreeSet<PlayerId>,
}

/// The players a static ability's `affected` names: a player reference, or the players of a union ("you and permanents
/// you control"); none for objects alone.
fn r305c_affected_players(scope: &Scope<'_>, affected: &Ref) -> BTreeSet<PlayerId> {
    let parts = match affected {
        Ref::Union(parts) => parts.as_slice(),
        other => std::slice::from_ref(other),
    };
    parts
        .iter()
        .filter(|part| is_player_ref(part))
        .filter_map(|part| scope.players(part).ok())
        .flatten()
        .collect()
}

/// The selectors of a union's object parts ("permanents you control" of "you and permanents you control").
fn r305c_union_selectors(parts: &[Ref]) -> impl Iterator<Item = &mtg_cards::refs::Selector> {
    parts.iter().filter_map(|part| match part {
        Ref::Each(selector) => Some(selector),
        _ => None,
    })
}

/// Whether a static ability's `affected` names players: the keywords it changes are the players'.
fn is_player_ref(affected: &Ref) -> bool {
    matches!(
        affected,
        Ref::You
            | Ref::YourTeam
            | Ref::Opponents
            | Ref::OtherPlayers
            | Ref::EachPlayer
            | Ref::AttachedPlayer
    )
}

/// The layer a modification of the data belongs to, or none for a restriction.
fn layer_of(wanted: &Wanted, defining: bool) -> Option<Layer> {
    Some(match wanted {
        Wanted::SetController(_) => Layer::Control,
        Wanted::ChangeTextChosen { .. }
                | Wanted::Lc4ChosenColorWords
| Wanted::ChangeTextChosenTo { .. }
        | Wanted::R612ExchangeTextBoxes
        | Wanted::SetName(_)
        | Wanted::R2013AllCreatureNames
        | Wanted::R121SetChosenName => Layer::Text,
        Wanted::AddType(_)
        | Wanted::RemoveType(_)
        | Wanted::SetTypes(_)
        | Wanted::RemoveSupertype(_)
        | Wanted::AddSupertype(_)
        | Wanted::ThisAbility
        | Wanted::SetLoyalty(_)
        | Wanted::AddSubtype(_)
        | Wanted::R2051RemoveSubtype(_)
        | Wanted::SetCreatureTypes(_)
        | Wanted::Cle2SetArtifactTypes(_)
        | Wanted::SetCreatureTypesOf(_)
        | Wanted::SetLandTypesNthChosen(_)
        | Wanted::SetLandTypes(_)
        | Wanted::SetLandTypesChosen(_)
        | Wanted::SetCreatureTypesChosen(_)
        | Wanted::AddCreatureTypeChosen(_)
        | Wanted::AddLandTypeChosen(_)
        | Wanted::AddChosenSubtype
        | Wanted::AddAllCreatureTypes => Layer::Type,
        Wanted::SetColors(_)
        | Wanted::AddColors(_)
        | Wanted::SetColorsChosen(_)
        | Wanted::SetChosenColor
        | Wanted::AddChosenColor
        | Wanted::SetCommanderColor => Layer::Color,
        Wanted::AddKeyword(_)
        | Wanted::R6601KeywordX { .. }
        | Wanted::R6001AddChosenAbilities
        | Wanted::KeywordsOf { .. }
        | Wanted::AddProtectionFromChosenColor
        | Wanted::AddProtectionFromChosenCardType
        | Wanted::RemoveKeyword(_)
        | Wanted::RemoveKeywordKind(_)
        | Wanted::LockKeyword(_)
        | Wanted::GrantAbility(_)
        | Wanted::LoseThisAbility
        | Wanted::LosePrinted(_)
        | Wanted::GainAbilitiesOf(_)
        | Wanted::GainAbilitiesOfOnceEachTurn(_)
        | Wanted::R111GainNonManaAbilitiesOf(_)
        | Wanted::Ce7GainNonLoyaltyAbilitiesOf(_)
        | Wanted::P160GainLoyaltyAbilitiesOf(_)
        | Wanted::R6702GainActivatedAndTriggeredOf(_)
        | Wanted::R114StickerAbilitiesOf(_)
        | Wanted::LoseAbilities
        | Wanted::LoseAbilitiesExceptMana => Layer::Ability,
        Wanted::SetPT { .. } | Wanted::SetPower(_) | Wanted::SetToughness(_) if defining => {
            Layer::PtCharacteristicDefining
        }
        Wanted::SetPT { .. } | Wanted::SetPower(_) | Wanted::SetToughness(_) => Layer::PtSet,
        Wanted::ModifyPT { .. } => Layer::PtModify,
        Wanted::SwitchPT => Layer::PtSwitch,
        Wanted::CantAttack
        | Wanted::CantAttackYou(_)
        | Wanted::R6601CantAttackPlayers(_)
        | Wanted::CantAttackOwner(_)
        | Wanted::CantBeBlockedUnlessAttackingOwner
        | Wanted::CantBlock
        | Wanted::R1012ControlKept
        | Wanted::R3034CantBeEnchanted
        | Wanted::DoesntUntap
        | Wanted::R6700KeepsLastLoyalty
        | Wanted::CantBeTurnedFaceUp
        | Wanted::R119CantBeBeamedUp
        | Wanted::CantBeBlocked
        | Wanted::CantBeBlockedBy(_)
        | Wanted::CanBlockOnly(_)
        | Wanted::MinBlockers(_)
        | Wanted::MaxBlockers(_)
        | Wanted::BlockedByAll
        | Wanted::BlocksAdditional(_)
        | Wanted::BlocksAdditionalPer(_)
        | Wanted::Goaded
        // A static copy is begun and ended in housekeeping (`copies::r707_static_copies`), not by the layers.
        | Wanted::R707CopyOf { .. } => return None,
    })
}

/// The zone a selector looks in: the one it names, the stack for spells, else the battlefield.
pub(crate) fn zone_named(selector: &Named) -> ZoneKind {
    selector
        .0
        .iter()
        .find_map(|pred| match pred {
            Pred::In(kind) => Some(*kind),
            _ => None,
        })
        .unwrap_or_else(|| {
            if selector.0.contains(&Pred::Spell) {
                ZoneKind::Stack
            } else {
                ZoneKind::Battlefield
            }
        })
}

/// The zones a selector looks in: [`zone_named`], or each zone of an `AnyOf` of zones ("creatures you control ... The same
/// is true for creature spells you control and creature cards you own that aren't on the battlefield").
pub(crate) fn ep22_zones_named(selector: &Named) -> Vec<ZoneKind> {
    // "each Vampire creature card you own that isn't on the battlefield": every other zone but the library, whose cards
    // nobody uses.
    let elsewhere = Pred::Not(Box::new(Pred::In(ZoneKind::Battlefield)));
    if selector.0.contains(&elsewhere) {
        return vec![
            ZoneKind::Hand,
            ZoneKind::Graveyard,
            ZoneKind::Stack,
            ZoneKind::Exile,
            ZoneKind::Command,
        ];
    }
    let listed = selector.0.iter().find_map(|pred| match pred {
        Pred::AnyOf(list) => list
            .iter()
            .map(|each| match each {
                Pred::In(kind) => Some(*kind),
                Pred::Spell => Some(ZoneKind::Stack),
                _ => None,
            })
            .collect::<Option<Vec<ZoneKind>>>(),
        _ => None,
    });
    match listed {
        Some(zones)
            if !zones.is_empty() && !selector.0.iter().any(|p| matches!(p, Pred::In(_))) =>
        {
            zones
        }
        _ => vec![zone_named(selector)],
    }
}

/// The zones other than the battlefield that a static ability of the game names in the selector of what it affects:
/// the cards there are held by the pass like permanents ("Each creature card in your hand has cycling {1}{U}").
fn outside_zones(state: &GameState, elsewhere: &[StaticElsewhere]) -> Vec<ZoneKind> {
    let here = state
        .zone(Zone::Battlefield)
        .iter()
        .filter_map(|id| state.object(*id))
        .flat_map(zones_it_reaches);
    let mut zones = Vec::new();
    for zone in here.chain(
        elsewhere
            .iter()
            .flat_map(|(_, _, held)| zones_reached(&held.body)),
    ) {
        if !zones.contains(&zone) {
            zones.push(zone);
        }
    }
    zones
}

/// The zones other than the battlefield that the static abilities of the permanent `object` name.
fn zones_it_reaches(object: &GameObject) -> Vec<ZoneKind> {
    if object.kind() == ObjectKind::Ability || !definition_has_static(object.card()) {
        return Vec::new();
    }
    let rules = printed(object).map(|(_, rules)| rules);
    rules.flat_map(|rules| zones_reached(rules)).collect()
}

/// The zones other than the battlefield that the static ability `rules` names in the selector of what it affects.
fn zones_reached(rules: &Ability) -> Vec<ZoneKind> {
    let Ability::Static {
        affected: Ref::Each(selector),
        ..
    } = rules
    else {
        return Vec::new();
    };
    let mut zones = ep22_zones_named(selector);
    zones.retain(|zone| *zone != ZoneKind::Battlefield);
    zones
}

/// Whether a static ability of the game changes what spells on the stack are. One that only gives them ways to pay
/// ("enchantment spells you cast have affinity for Auras") leaves types, colors and names alone; those keywords are read
/// apart (`spell_keywords`).
pub(crate) fn changes_spells(state: &GameState) -> bool {
    let changes = |rules: &Ability| {
        let Ability::Static { mods, .. } = rules else {
            return false;
        };
        let ways_to_pay = mods.iter().all(|change| {
            use mtg_cards::keyword::Keyword;
            matches!(
                change,
                Wanted::AddKeyword(
                    Keyword::Affinity(_) | Keyword::Convoke | Keyword::Delve | Keyword::Improvise
                )
            )
        });
        !ways_to_pay && zones_reached(rules).contains(&ZoneKind::Stack)
    };
    let here = state
        .zone(Zone::Battlefield)
        .iter()
        .filter_map(|id| state.object(*id));
    here.filter(|object| {
        object.kind() != ObjectKind::Ability && definition_has_static(object.card())
    })
    .flat_map(printed)
    .any(|(_, rules)| changes(rules))
        || statics_elsewhere(state)
            .iter()
            .any(|(_, _, held)| changes(&held.body))
}

/// Whether an effect names a card outside the battlefield, which the pass then holds ([`hold_named`]).
fn names_elsewhere(state: &GameState) -> bool {
    let named = |effect: &ContinuousEffect| {
        matches!(&effect.selector, Selector::Objects(named) if named.iter().any(|reference| {
            let object = state.object(reference.id);
            object.is_some_and(|object| object.zone() != Zone::Battlefield)
        }))
    };
    state.effects.iter().any(named)
}

/// A static ability of a card outside the battlefield that works in the zone its card is in.
type StaticElsewhere = (ObjectRef, ZoneKind, HeldAbility);

/// The pass: the permanents as the layers have left them so far, and what has been applied.
struct Pass<'a> {
    state: &'a GameState,
    held: ById<Held>,
    players: BTreeMap<PlayerId, PlayerHeld>,
    /// The continuous effects of resolved spells and abilities that still apply.
    registered: Vec<&'a ContinuousEffect>,
    started: BTreeMap<AbilityRef, Started>,
    done: BTreeSet<Key>,
    /// The static abilities of the cards outside the battlefield that work where their cards are, with their holders and
    /// zones, in object order: read once for every layer of the pass.
    elsewhere: Vec<StaticElsewhere>,
    /// The counts made of the permanents as they are now.
    counts: counts::Counts,
    /// Whether one effect was tried to see whether another depends on it (CR 613.8): then every permanent has a say in the
    /// order the effects apply in.
    contested: Cell<bool>,
}

/// The static abilities of the cards of `state` outside the battlefield that work where their cards are (`Pass::elsewhere`).
fn statics_elsewhere(state: &GameState) -> Vec<StaticElsewhere> {
    if !state.possible.elsewhere {
        return Vec::new();
    }
    let mut found = Vec::new();
    for object in state.objects() {
        if object.zone() == Zone::Battlefield
            || object.kind() == ObjectKind::Ability
            || !crate::card_facts::may_apply_elsewhere(object)
        {
            continue;
        }
        for (address, rules) in working_here(object) {
            if matches!(**rules, Ability::Static { .. }) {
                found.push((
                    object.reference(),
                    zone_kind(object.zone()),
                    HeldAbility {
                        address,
                        body: Arc::clone(rules),
                        since: 0,
                        keyword: None,
                    },
                ));
            }
        }
    }
    found
}

/// Works out what the layers make of every permanent of `state`.
///
/// An effect that lasts "for as long as you control ~" ends when its source is no longer controlled by the player of the
/// effect, and who controls the source is itself a result of this pass. The pass therefore applies all such effects
/// first, then drops the earliest one whose source ended up under another player's control and works the pass again
/// without it (a dropped effect never comes back, so this ends), so that the check reads the control as the layers left
/// it and never the control as a stale state records it (CR 611.2b, 613.7).
fn compute(state: &GameState) -> Layers {
    let rings = crate::ring::effects(state);
    let stickers = crate::un34_stickers::effects(state);
    let mut registered: Vec<&ContinuousEffect> = state
        .effects()
        .iter()
        .chain(&rings)
        .chain(&stickers)
        .filter(|effect| effect.is_active_before_control(state))
        .collect();
    let elsewhere = statics_elsewhere(state);
    loop {
        let layers = compute_with(state, &registered, &elsewhere);
        let lost = registered.iter().position(|effect| {
            matches!(
                effect.duration,
                Duration::WhileYouControlSource | Duration::WhileYouControlSourceTapped
            ) && !effect.source.is_some_and(|source| {
                layers
                    .get(source.id)
                    .map(|held| held.controller)
                    .or_else(|| state.object(source.id).map(GameObject::controller))
                    == Some(effect.controller)
            })
        });
        match lost {
            Some(at) => {
                registered.remove(at);
            }
            None => return layers,
        }
    }
}

/// A spell an effect names on the stack is changed by it like a permanent ("target spell becomes red"), and the change
/// stays with the permanent it becomes (CR 400.7a, `effects::follow_spell`); a card an effect names in exile, a
/// graveyard or a hand is changed by it while it stays there (it gains suspend, flashback until end of turn or foretell).
fn hold_named(state: &GameState, registered: &[&ContinuousEffect], held: &mut ById<Held>) {
    for effect in registered.iter().filter(|effect| !effect.entering) {
        if let Selector::Objects(named) = &effect.selector {
            for reference in named {
                if let Some(object) = state.object(reference.id).filter(|object| {
                    matches!(
                        object.zone(),
                        Zone::Stack | Zone::Exile | Zone::Graveyard(_) | Zone::Hand(_)
                    ) && object.kind() != ObjectKind::Ability
                        && object.reference() == *reference
                }) && held.get(reference.id).is_none()
                {
                    held.insert(reference.id, Arc::new(Held::outside(state, object)));
                }
            }
        }
    }
}

/// Whether the pass over these effects has nothing to derive: every permanent is as its card prints it.
fn nothing_applies(
    state: &GameState,
    registered: &[&ContinuousEffect],
    elsewhere: &[StaticElsewhere],
) -> bool {
    // With no effect and no static ability that works where its card is, every permanent is as its card prints it.
    if !registered.is_empty() || !elsewhere.is_empty() {
        return false;
    }
    let mut here = state
        .zone(Zone::Battlefield)
        .iter()
        .filter_map(|id| state.object(*id));
    here.all(|object| {
        let counted = |permanent: &crate::object::PermanentState| {
            state.possible.counters
                && (power_toughness_from_counters(permanent) != (0, 0)
                    || has_keyword_counter(permanent)
                    || hone_counters(permanent) > 0)
        };
        let suspected = |permanent: &crate::object::PermanentState| {
            state.possible.suspected && permanent.suspected()
        };
        !definition_has_static(object.card())
            && !object
                .permanent()
                .is_some_and(|permanent| counted(permanent) || suspected(permanent))
            // A permanent cast for a way its card does not print has the keywords of the way's riders (`r111_way_riders`).
            && crate::r111_way_riders::r111_rider_keywords(object).is_empty()
    })
}

/// The pass over these effects (and the static abilities of the permanents).
fn compute_with(
    state: &GameState,
    registered: &[&ContinuousEffect],
    elsewhere: &[StaticElsewhere],
) -> Layers {
    if nothing_applies(state, registered, elsewhere) {
        return Layers::bare();
    }
    let mut held = ById::new();
    for &id in state.zone(Zone::Battlefield) {
        if let Some(object) = state.object(id)
            && object.kind() != ObjectKind::Ability
        {
            held.insert(id, Arc::new(Held::new(object)));
        }
    }
    let zones = outside_zones(state, elsewhere);
    if !zones.is_empty() {
        for object in state.objects() {
            if object.kind() != ObjectKind::Ability
                && object.zone() != Zone::Battlefield
                && object.zone() != Zone::PhasedOut
                && zones.contains(&zone_kind(object.zone()))
            {
                held.insert(object.id(), Arc::new(Held::outside(state, object)));
            }
        }
    }
    hold_named(state, registered, &mut held);
    run_layers(state, held, registered, elsewhere)
}

/// Runs every layer over the objects of `held`.
fn run_layers(
    state: &GameState,
    held: ById<Held>,
    registered: &[&ContinuousEffect],
    elsewhere: &[StaticElsewhere],
) -> Layers {
    mtg_core::halt::spend_on(held.len());
    let mut pass = Pass {
        state,
        held,
        players: BTreeMap::new(),
        registered: registered.to_vec(),
        started: BTreeMap::new(),
        done: BTreeSet::new(),
        elsewhere: elsewhere.to_vec(),
        counts: counts::Counts::default(),
        contested: Cell::new(false),
    };
    for layer in LAYERS {
        pass.run(Some(layer));
        if layer == Layer::PtSet {
            for (_, held) in pass.held.iter_mut() {
                let held = Arc::make_mut(held);
                // A permanent made a creature with no power and toughness printed or set is 0/0.
                if held.chars.is_creature() {
                    held.chars.power.get_or_insert(0);
                    held.chars.toughness.get_or_insert(0);
                }
                held.base_pt = (held.chars.power, held.chars.toughness);
            }
        }
    }
    pass.run(None);
    Layers {
        held: pass.held.settled(),
        players: pass.players,
        contested: pass.contested.get(),
        picks: picked::Picks::new(),
        reaching: OnceLock::new(),
    }
}

impl<'a> Pass<'a> {
    /// Applies the effects of one layer (none: the restrictions, which come last), one at a time, each chosen again
    /// from what is left once the one before has applied (CR 613.8c).
    fn run(&mut self, layer: Option<Layer>) {
        // What the pass itself changes between two layers is not told to the counts.
        self.counts.clear();
        if layer == Some(Layer::Ability) {
            self.apply_keyword_counters();
        }
        if layer == Some(Layer::PtModify) {
            self.apply_counters();
        }
        let mut waiting = self.candidates(layer);
        Self::order(&mut waiting);
        // A set where no effect reads what any writes stays so as effects leave it: the first goes next each time.
        let mut free = Self::independent(&waiting);
        let mut told = Told::default();
        let mut begun = None;
        while !waiting.is_empty() {
            mtg_core::halt::check();
            // Each effect looks at every object for those it affects.
            mtg_core::halt::spend_on(self.held.len() / 8);
            let at = if free {
                0
            } else {
                told.seat(&mut waiting);
                // The changes one static ability makes in a layer are one effect: what waited for the first of them waits
                // for the others too (CR 613.6, 613.8b).
                let rest =
                    (waiting.iter()).position(|cand| begun.is_some() && cand.ability == begun);
                rest.unwrap_or_else(|| self.next(&waiting, &mut told))
            };
            let chosen = waiting.remove(at);
            begun = chosen.ability;
            let (gives, set) = self.apply(&chosen);
            if !free {
                told.applied(&chosen, &set, &waiting);
            }
            if gives {
                // It gave a static ability, whose modifications of this layer join the others.
                for found in self.candidates(layer) {
                    if !waiting.iter().any(|other| other.key == found.key) {
                        waiting.push(found);
                    }
                }
                Self::order(&mut waiting);
                free = Self::independent(&waiting);
            }
        }
        if layer == Some(Layer::Type) {
            self.sync_land_mana();
        }
    }

    /// The mana abilities of the basic land types each land has once the type layer is through (CR 305.6, 305.7): they
    /// come before the abilities of the layers that follow, which can take them away.
    fn sync_land_mana(&mut self) {
        let state = self.state;
        for (id, held) in self.held.iter_mut() {
            if held.applied.is_empty() {
                continue;
            }
            let held = Arc::make_mut(held);
            if let Some(object) = state
                .object(id)
                .filter(|object| object.zone() == Zone::Battlefield)
            {
                land_types::sync(&mut held.chars, object.card());
            }
        }
    }

    /// The keywords the keyword counters give the permanents (CR 122.1b, 613.1f): they apply first in layer 6, so an
    /// effect that takes the keyword or the abilities away applies after them, and a keyword from two counters or from
    /// a counter and the card is held once, exalted aside, whose every instance triggers.
    fn apply_keyword_counters(&mut self) {
        let state = self.state;
        for (id, held) in self.held.iter_mut() {
            let Some(permanent) = state.object(id).and_then(GameObject::permanent) else {
                continue;
            };
            for (kind, count) in permanent.counters() {
                let Some(keyword) = kind.keyword() else {
                    continue;
                };
                let held = Arc::make_mut(held);
                let since = permanent.keyword_stamps.get(kind).copied().unwrap_or(0);
                held.mp6_counter_keyword(&keyword, since, count);
                held.counter_keywords.push((keyword, since, count));
            }
        }
    }

    /// The power and toughness the counters give the permanents (CR 613.4c): they apply before the other effects of layer
    /// 7c, which then read the result, and after everything that sets power and toughness in layers 7a and 7b.
    fn apply_counters(&mut self) {
        let state = self.state;
        for (id, held) in self.held.iter_mut() {
            let Some(permanent) = state.object(id).and_then(GameObject::permanent) else {
                continue;
            };
            let (power, toughness) = power_toughness_from_counters(permanent);
            if (power, toughness) == (0, 0) {
                continue;
            }
            let held = Arc::make_mut(held);
            held.chars.power = held.chars.power.map(|base| base.saturating_add(power));
            held.chars.toughness = held
                .chars
                .toughness
                .map(|base| base.saturating_add(toughness));
        }
        for (host, honed) in self.honed() {
            if let Some(held) = self.held.get_mut(host).map(Arc::make_mut) {
                held.chars.power = held.chars.power.map(|base| base.saturating_add(honed));
            }
        }
    }

    /// The power the hone counters of each Equipment grant the creature it is attached to: each counter +1/+0, whatever put
    /// it there and whatever became of the Equipment's own abilities.
    fn honed(&self) -> Vec<(ObjectId, i32)> {
        self.held
            .iter()
            .filter_map(|(id, held)| {
                let object = self.state.object(id)?;
                let permanent = object.permanent()?;
                let honed = hone_counters(permanent);
                let equipment = honed > 0
                    && held
                        .chars
                        .has_subtype(&object.card().subtypes, &Subtype("Equipment".to_owned()));
                let host = permanent.attached_to().filter(|_| equipment)?;
                (self.state.object(host.id)?.reference() == host)
                    .then(|| (host.id, i32::try_from(honed).unwrap_or(i32::MAX)))
            })
            .collect()
    }

    /// Puts the waiting effects in the order they apply in when nothing depends on anything, and finds out what each
    /// reads and writes when there are several.
    fn order(waiting: &mut [Cand<'a>]) {
        waiting.sort_by_key(Cand::order);
        if waiting.len() > 1 {
            for cand in waiting.iter_mut().filter(|cand| !cand.known) {
                cand.reads = Self::reads(cand);
                cand.writes = writes_of(cand);
                cand.beyond = Self::reads_beyond(cand).unwrap_or(cand.reads);
                cand.known = true;
            }
        }
    }

    /// The effects of `layer` that have not applied: those of resolved spells and abilities, and the modifications of
    /// the static abilities the permanents have now (the ones that began to apply earlier included).
    fn candidates(&self, layer: Option<Layer>) -> Vec<Cand<'a>> {
        let mut found = Vec::new();
        for &effect in &self.registered {
            let key = Key::Effect(effect.id);
            if effect.layer == layer && !self.done.contains(&key) {
                found.push(Cand {
                    key,
                    layer,
                    defining: false,
                    timestamp: effect.timestamp,
                    origin: crate::ring::grant_of(self.state, effect.id)
                        .unwrap_or(Grant::Effect(effect.id)),
                    what: Source::Registered(effect),
                    ability: None,
                    reads: Traits::NONE,
                    writes: Traits::NONE,
                    beyond: Traits::NONE,
                    known: false,
                    place: usize::MAX,
                });
            }
        }
        for (id, held) in self.held.iter() {
            let Some(object) = self.state.object(id) else {
                continue;
            };
            let Some(permanent) = object.permanent() else {
                continue;
            };
            for ability in &held.abilities {
                self.static_candidates(
                    &mut found,
                    layer,
                    (object.reference(), ZoneKind::Battlefield),
                    permanent.timestamp(),
                    ability,
                );
            }
        }
        // A static ability of a card that is not on the battlefield applies while the card is in the zone it names, with
        // the timestamp the card got as it came there (CR 613.7a, 613.7d).
        for (holder, zone, ability) in &self.elsewhere {
            let stamp = self.state.object(holder.id).map_or(0, |card| card.stamp);
            self.static_candidates(&mut found, layer, (*holder, *zone), stamp, ability);
        }
        for (address, started) in &self.started {
            let held = self.held.get(address.object).is_some_and(|held| {
                held.abilities
                    .iter()
                    .any(|ability| ability.address == *address)
            });
            if !held {
                let kept = HeldAbility {
                    address: *address,
                    body: Arc::clone(&started.body),
                    since: 0,
                    keyword: None,
                };
                self.static_candidates(
                    &mut found,
                    layer,
                    (started.holder, ZoneKind::Battlefield),
                    started.stamp,
                    &kept,
                );
            }
        }
        found
    }

    /// Whether a land type was chosen for the permanent `id` as it entered.
    fn chose_a_land_type(&self, id: ObjectId) -> bool {
        let chosen = (self.state.object(id))
            .and_then(GameObject::permanent)
            .and_then(PermanentState::chosen);
        matches!(chosen, Some(crate::object::Chosen::LandType(_)))
    }

    /// The modifications of the static ability `ability` of `holder`, which is in the zone `zone`, that belong to `layer`.
    fn static_candidates(
        &self,
        found: &mut Vec<Cand<'a>>,
        layer: Option<Layer>,
        (holder, zone): (ObjectRef, ZoneKind),
        entered: u64,
        ability: &HeldAbility,
    ) {
        let Ability::Static {
            mods,
            defining,
            from,
            ..
        } = &*ability.body
        else {
            return;
        };
        // An ability applies only while its source is where it works from.
        if *from != zone {
            return;
        }
        for (index, wanted) in mods.iter().enumerate() {
            // A static copy is begun and ended in housekeeping (`copies::r707_static_copies`).
            if matches!(wanted, Wanted::R707CopyOf { .. }) {
                continue;
            }
            // "Is the chosen type" sets nothing while none is chosen, as for a token about to enter (CR 305.7, 614.12).
            if sets_chosen_land(mods, wanted) && !self.chose_a_land_type(holder.id) {
                continue;
            }
            let key = Key::Static(ability.address, index);
            if layer_of(wanted, *defining) != layer || self.done.contains(&key) {
                continue;
            }
            let origin = match ability.address.source {
                AbilitySource::Printed => Grant::Static {
                    source: holder.id,
                    rule: ability.address.ability,
                    index,
                },
                // A static ability an effect gave grants by the effect and the modification's index.
                AbilitySource::Granted(Grant::Effect(effect)) => {
                    Grant::R6701Nested { effect, index }
                }
                AbilitySource::Granted(grant) | AbilitySource::GrantedKeyword(grant) => grant,
                // A static ability a keyword adds (reconfigure) is named by the rule of the keyword on the card.
                AbilitySource::PrintedKeyword(rule) => Grant::Static {
                    source: holder.id,
                    rule,
                    index,
                },
                // The riders of a way of casting hold no static ability.
                AbilitySource::R111WayRider => continue,
            };
            found.push(Cand {
                key,
                layer,
                defining: *defining,
                // CR 613.7a: the later of the permanent's own and the time the ability was given.
                timestamp: entered.max(ability.since),
                origin,
                what: Source::Static(StaticCand {
                    holder,
                    address: ability.address,
                    body: Arc::clone(&ability.body),
                    index,
                }),
                ability: Some(ability.address),
                reads: Traits::NONE,
                writes: Traits::NONE,
                beyond: Traits::NONE,
                known: false,
                place: usize::MAX,
            });
        }
    }

    /// What the effect does in the world `view`, or none when it does not exist there: a static ability its source no
    /// longer has, or whose condition fails, or that cannot be worked out.
    fn footprint(&self, view: View<'_>, cand: &Cand<'_>) -> Option<Foot> {
        match &cand.what {
            Source::Registered(effect) => {
                let set = match &effect.selector {
                    Selector::Arriving(group) => {
                        let scope = Scope::announcing(self.state, group.controller, group.source)
                            .with_layered(view);
                        view.iter()
                            .filter(|(id, held)| {
                                self.state.object(*id).is_some_and(|object| {
                                    object.zone() == Zone::Battlefield
                                        && scope
                                            .selects_with(&group.what, object, held)
                                            .unwrap_or(false)
                                })
                            })
                            .map(|(id, _)| id)
                            .collect()
                    }
                    Selector::Objects(named) => named
                        .iter()
                        .filter(|reference| {
                            view.get(reference.id).is_some()
                                && self
                                    .state
                                    .object(reference.id)
                                    .is_some_and(|object| object.reference() == **reference)
                        })
                        .map(|reference| reference.id)
                        .collect(),
                    selector => view
                        .iter()
                        .filter(|(id, held)| {
                            self.state.object(*id).is_some_and(|object| {
                                object.zone() == Zone::Battlefield
                                    && selector.matches(object, &held.chars, held.controller)
                            })
                        })
                        .map(|(id, _)| id)
                        .collect(),
                };
                Some(Foot {
                    each: BTreeMap::new(),
                    modification: effect.modification.clone(),
                    set,
                    players: BTreeSet::new(),
                })
            }
            Source::Static(cand) => self.static_footprint(view, cand),
        }
    }

    /// The change a static ability makes, and for each object it applies to the change that differs because its amounts read
    /// the object itself.
    fn lowered(
        &self,
        scope: &Scope<'_>,
        wanted: &Wanted,
        set: &BTreeSet<ObjectId>,
    ) -> Option<(Modification, BTreeMap<ObjectId, Modification>)> {
        let read = std::cell::Cell::new(false);
        let first = set
            .iter()
            .next()
            .and_then(|id| self.state.object(*id))
            .map(GameObject::reference);
        let probe = match first {
            Some(object) => scope.clone().with_affected(object, &read),
            None => scope.clone(),
        };
        let modification = lower(&probe, wanted).ok()?;
        let mut each = BTreeMap::new();
        if read.get() {
            for id in set {
                let object = self.state.object(*id)?.reference();
                let flag = std::cell::Cell::new(false);
                each.insert(
                    *id,
                    lower(&scope.clone().with_affected(object, &flag), wanted).ok()?,
                );
            }
        }
        Some((modification, each))
    }

    fn static_footprint(&self, view: View<'_>, cand: &StaticCand) -> Option<Foot> {
        let Ability::Static {
            affected,
            mods,
            condition,
            ..
        } = &*cand.body
        else {
            return None;
        };
        let started = self.started.get(&cand.address);
        let controller = if let Some(source) = view.get(cand.holder.id) {
            if started.is_none()
                && !source
                    .abilities
                    .iter()
                    .any(|ability| ability.address == cand.address)
            {
                return None;
            }
            source.controller
        } else {
            // A card elsewhere has the abilities it prints, and its owner is the player "you" names.
            self.state
                .object(cand.holder.id)
                .filter(|object| {
                    object.reference() == cand.holder && object.zone() != Zone::Battlefield
                })?
                .controller()
        };
        let scope = Scope::announcing(self.state, controller, cand.holder).with_layered(view);
        let players = match started {
            Some(started) => started.players.clone(),
            None => r305c_affected_players(&scope, affected),
        };
        let set = if let Some(started) = started {
            started.set.clone()
        } else {
            // A condition that reads the affected object holds for some of them and not for the others.
            let asked = std::cell::Cell::new(false);
            let per_object = if let Some(condition) = condition {
                let probe = scope.clone().with_affected(cand.holder, &asked);
                let holds = probe.holds(condition).unwrap_or(false);
                if !asked.get() && !holds {
                    return None;
                }
                asked.get()
            } else {
                false
            };
            let found = |selector: &mtg_cards::refs::Selector| -> BTreeSet<ObjectId> {
                let zones = ep22_zones_named(selector);
                view.iter()
                    .filter(|(id, held)| self.names(&scope, selector, &zones, *id, held))
                    .map(|(id, _)| id)
                    .collect()
            };
            let each = |selector: &mtg_cards::refs::Selector| match view.counts {
                Some(counts) => counts.chosen(selector, controller, cand.holder.id, found),
                None => found(selector),
            };
            let chosen: BTreeSet<ObjectId> = match affected {
                Ref::This => BTreeSet::from([cand.holder.id]),
                Ref::Union(parts) => r305c_union_selectors(parts).flat_map(&each).collect(),
                Ref::Attached => {
                    let host = self.state.host_of(cand.holder.id)?;
                    view.get(host)?;
                    BTreeSet::from([host])
                }
                Ref::Each(selector) => each(selector),
                // The data check keeps every other reference out of a static ability.
                _ => BTreeSet::new(),
            };
            match condition {
                Some(condition) if per_object => chosen
                    .into_iter()
                    .filter(|id| {
                        let flag = std::cell::Cell::new(false);
                        self.state.object(*id).is_some_and(|object| {
                            scope
                                .clone()
                                .with_affected(object.reference(), &flag)
                                .holds(condition)
                                .unwrap_or(false)
                        })
                    })
                    .collect(),
                _ => chosen,
            }
        };
        let wanted = mods.get(cand.index)?;
        let _reading = Needing::enter(reads_of_modification(wanted));
        let (modification, each) = self.lowered_of(&scope, mods, wanted, &set)?;
        Some(Foot {
            modification,
            each,
            set,
            players,
        })
    }

    /// [`lowered`](Self::lowered) for one of the modifications `mods` of an ability: "is the chosen type" sets the land type.
    fn lowered_of(
        &self,
        scope: &Scope<'_>,
        mods: &[Wanted],
        wanted: &Wanted,
        set: &BTreeSet<ObjectId>,
    ) -> Option<(Modification, BTreeMap<ObjectId, Modification>)> {
        if !sets_chosen_land(mods, wanted) {
            return self.lowered(scope, wanted, set);
        }
        let (chosen, each) = self.lowered(scope, &Wanted::AddChosenSubtype, set)?;
        let Modification::AddSubtype(land) = chosen else {
            return None;
        };
        Some((Modification::SetLandTypes(vec![land]), each))
    }

    /// Applies the effect to every permanent it applies to, and notes that a static ability has begun to apply. Whether
    /// what it did was to give a static ability, and the objects it applied to.
    fn apply(&mut self, cand: &Cand<'_>) -> (bool, BTreeSet<ObjectId>) {
        self.done.insert(cand.key);
        let view = View {
            base: &self.held,
            over: None,
            counts: Some(&self.counts),
        };
        let Some(foot) = self.footprint(view, cand) else {
            return (false, BTreeSet::new());
        };
        let kept = match foot.modification {
            Modification::SetController(taker) => self.r1012_kept(view, taker),
            _ => BTreeSet::new(),
        };
        if let Source::Static(this) = &cand.what {
            self.started.entry(this.address).or_insert_with(|| Started {
                holder: this.holder,
                body: Arc::clone(&this.body),
                stamp: cand.timestamp,
                set: foot.set.clone(),
                players: foot.players.clone(),
            });
        }
        for player in &foot.players {
            self.give_player(*player, &foot.modification);
            self.players
                .entry(*player)
                .or_default()
                .applied
                .push(Applied {
                    origin: cand.origin,
                    layer: cand.layer,
                    timestamp: cand.timestamp,
                    modification: foot.modification.clone(),
                });
        }
        let exchanged = self.r612_text_boxes(&foot, cand.origin);
        self.counts.written(writes_of(cand));
        for id in &foot.set {
            if kept.contains(id) {
                continue;
            }
            if matches!(foot.modification, Modification::R612ExchangeTextBoxes)
                && !exchanged.contains_key(id)
            {
                continue;
            }
            if let Some(held) = self.held.get_mut(*id).map(Arc::make_mut) {
                let change = exchanged.get(id).unwrap_or_else(|| foot.change_for(*id));
                held.change(change, cand.origin, cand.timestamp);
                held.applied.push(Applied {
                    origin: cand.origin,
                    layer: cand.layer,
                    timestamp: cand.timestamp,
                    modification: change.clone(),
                });
            }
        }
        let gives = matches!(&foot.modification, Modification::GrantAbility(granted)
            if matches!(&**granted, Ability::Static { .. }))
            && !foot.set.is_empty();
        (gives, foot.set)
    }

    /// The objects `taker` can't gain control of (`Modification::R1012ControlKept`): those a static ability that keeps
    /// control affects in the world so far, while its source's controller, who keeps them, is another player. The
    /// restriction is read here, as the control layer applies, from what the earlier effects of the layer left.
    fn r1012_kept(&self, view: View<'_>, taker: PlayerId) -> BTreeSet<ObjectId> {
        let mut kept = BTreeSet::new();
        for cand in self.candidates(None) {
            let Source::Static(this) = &cand.what else {
                continue;
            };
            let keeps = matches!(&*this.body, Ability::Static { mods, .. }
                if matches!(mods.get(this.index), Some(Wanted::R1012ControlKept)));
            let Some(keeper) = view.get(this.holder.id).map(|held| held.controller) else {
                continue;
            };
            if !keeps || keeper == taker {
                continue;
            }
            if let Some(foot) = self.static_footprint(view, this) {
                kept.extend(
                    foot.set
                        .into_iter()
                        .filter(|id| view.get(*id).is_some_and(|held| held.controller == keeper)),
                );
            }
        }
        kept
    }

    /// The text box each object of an exchange has taken from the other (CR 612.1), as the state keeps them since the
    /// exchange began: nothing that happens to one of the two changes the text box of the other.
    fn r612_text_boxes(&self, foot: &Foot, origin: Grant) -> BTreeMap<ObjectId, Modification> {
        let (Modification::R612ExchangeTextBoxes, Grant::Effect(effect)) =
            (&foot.modification, origin)
        else {
            return BTreeMap::new();
        };
        let Some(kept) = self.state.cls3_text_boxes.get(&effect) else {
            return BTreeMap::new();
        };
        kept.iter()
            .map(|(taker, text)| (*taker, Modification::R612TextBoxOf(text.clone())))
            .collect()
    }

    /// A keyword a static ability gives to a player or takes from them (layer 6).
    fn give_player(&mut self, player: PlayerId, modification: &Modification) {
        match modification {
            Modification::AddKeyword(keyword) => {
                let held = &mut self.players.entry(player).or_default().keywords;
                if !held.contains(keyword) {
                    held.push(keyword.clone());
                }
            }
            Modification::RemoveKeyword(keyword) | Modification::LockKeyword(keyword) => {
                if let Some(held) = self.players.get_mut(&player) {
                    held.keywords
                        .retain(|kept| !crate::keywords::goes_with(keyword, kept));
                }
            }
            Modification::RemoveKeywordKind(kind) => {
                if let Some(held) = self.players.get_mut(&player) {
                    held.keywords.retain(|kept| !kind.covers(kept));
                }
            }
            _ => {}
        }
    }

    /// Whether no effect of `waiting` reads anything one of them writes, so none can depend on another.
    fn independent(waiting: &[Cand<'_>]) -> bool {
        let writes = waiting
            .iter()
            .fold(Traits::NONE, |all, cand| all.or(cand.writes));
        !waiting.iter().any(|cand| cand.reads.meets(writes))
    }

    /// Which of the waiting effects applies next: the first, by timestamp, that depends on no other effect that does
    /// not depend on it in turn. The characteristic-defining abilities go before the others, and neither kind
    /// depends on the other (CR 613.3, 613.8a). `waiting` is in the order of `order`.
    fn next(&self, waiting: &[Cand<'_>], told: &mut Told) -> usize {
        let n = waiting
            .iter()
            .take_while(|cand| cand.defining == waiting[0].defining)
            .count();
        // Most layers have no two effects where one writes what the other reads, so none can depend on another.
        let may = |a: usize, b: usize| {
            a != b
                && waiting[a].reads.meets(waiting[b].writes)
                && (waiting[a].ability.is_none() || waiting[a].ability != waiting[b].ability)
        };
        if n == 1 || Self::independent(&waiting[..n]) {
            return 0;
        }
        let read = waiting[..n]
            .iter()
            .fold(Traits::NONE, |all, cand| all.or(cand.reads));
        let mut depends: Vec<Vec<bool>> = Vec::new();
        let now = View {
            base: &self.held,
            over: None,
            counts: Some(&self.counts),
        };
        for b in 0..n {
            mtg_core::halt::check();
            if !waiting[b].writes.meets(read) {
                continue;
            }
            let mut readers: Vec<usize> = (0..n).filter(|&a| may(a, b)).collect();
            let at_b = waiting[b].place;
            // What an earlier round found stands; a debug build asks again and compares.
            readers.retain(|&a| {
                let known = told.hangs(waiting[a].place, at_b);
                if known == Some(true) {
                    Self::note(&mut depends, n, a, b);
                }
                known.is_none() || cfg!(debug_assertions)
            });
            if readers.is_empty() {
                continue;
            }
            let by_b = self.does(now, &waiting[b], told);
            let none = BTreeSet::new();
            let by_b_set = by_b.as_ref().map_or(&none, |foot| &foot.set);
            let (readers, apart): (Vec<usize>, Vec<usize>) = readers
                .into_iter()
                .partition(|&a| waiting[a].touched_by(waiting[b].writes, by_b_set));
            for &a in &apart {
                told.note(waiting[a].place, at_b, false);
            }
            if !readers.is_empty() {
                self.contested.set(true);
            }
            // `b` applied to what it applies to, on copies of those permanents.
            let trial = by_b.as_ref().filter(|foot| !foot.set.is_empty());
            let trial = trial.filter(|_| !readers.is_empty() || cfg!(debug_assertions));
            if let Some(foot) = trial {
                let changed = self.tried(foot, &waiting[b]);
                let after_b = View {
                    base: &self.held,
                    over: Some(&changed),
                    counts: None,
                };
                debug_assert!(
                    apart.iter().all(|&a| self.footprint(now, &waiting[a])
                        == self.footprint(after_b, &waiting[a])),
                    "{:?} changes what an effect does that reads its own source alone",
                    waiting[b].key
                );
                for a in readers {
                    let known = told.hangs(waiting[a].place, at_b);
                    #[cfg(test)]
                    TRIED.with(|count| count.set(count.get() + u64::from(known.is_none())));
                    let hangs = self.hangs(now, after_b, &waiting[a], &foot.set, told);
                    debug_assert!(
                        known.is_none_or(|known| known == hangs),
                        "{:?} depends on {:?} as before the last effect applied",
                        waiting[a].key,
                        waiting[b].key
                    );
                    told.note(waiting[a].place, at_b, hangs);
                    if hangs {
                        Self::note(&mut depends, n, a, b);
                    }
                }
            } else {
                for a in readers {
                    told.note(waiting[a].place, at_b, false);
                }
            }
            told.feet[at_b] = Some(Does(by_b));
        }
        if depends.is_empty() {
            return 0;
        }
        Self::free(&depends)
    }

    /// Takes what `cand` does out of `told`, or finds it: what an earlier round found stands.
    fn does(&self, now: View<'_>, cand: &Cand<'_>, told: &mut Told) -> Option<Foot> {
        let Some(Does(kept)) = told.feet[cand.place].take() else {
            return self.footprint(now, cand);
        };
        debug_assert!(
            kept == self.footprint(now, cand),
            "{:?} does what it did before the last effect applied",
            cand.key
        );
        kept
    }

    /// Whether `cand` depends on an effect that changes the permanents `changed` from `now` to `after` (CR 613.8a): this
    /// changes whether it exists, what it applies to or what it does.
    fn hangs(
        &self,
        now: View<'_>,
        after: View<'_>,
        cand: &Cand<'_>,
        changed: &BTreeSet<ObjectId>,
        told: &mut Told,
    ) -> bool {
        let who = self.changes_who(now, after, cand, changed);
        if let Some(hangs) = who.filter(|_| !cfg!(debug_assertions)) {
            return hangs;
        }
        let Does(was) =
            told.feet[cand.place].get_or_insert_with(|| Does(self.footprint(now, cand)));
        let hangs = *was != self.footprint(after, cand);
        debug_assert!(
            who.is_none_or(|who| who == hangs),
            "{:?} is told by the permanents {changed:?} alone",
            cand.key
        );
        hangs
    }

    /// The first effect that depends on none but those that depend on it in turn, through any number of effects: two that
    /// reach each other are in a loop, which goes by timestamp (CR 613.8b).
    fn free(depends: &[Vec<bool>]) -> usize {
        let n = depends.len();
        let mut reach = depends.to_vec();
        for k in 0..n {
            let through = reach[k].clone();
            for row in &mut reach {
                if row[k] {
                    for (cell, via) in row.iter_mut().zip(&through) {
                        *cell |= *via;
                    }
                }
            }
        }
        (0..n)
            .find(|&i| (0..n).all(|j| j == i || !depends[i][j] || reach[j][i]))
            .unwrap_or(0)
    }

    /// Notes that `a` of `n` effects depends on `b`.
    fn note(depends: &mut Vec<Vec<bool>>, n: usize, a: usize, b: usize) {
        if depends.is_empty() {
            *depends = vec![vec![false; n]; n];
        }
        depends[a][b] = true;
    }

    /// Whether the effect `cand` applies to others once the permanents `changed` alone are as in `after`; none where that is
    /// not told by whether each of these permanents is one of those it names ("creatures you control with flying").
    fn changes_who(
        &self,
        now: View<'_>,
        after: View<'_>,
        cand: &Cand<'_>,
        changed: &BTreeSet<ObjectId>,
    ) -> Option<bool> {
        let Source::Static(cand) = &cand.what else {
            return None;
        };
        let Ability::Static {
            affected: Ref::Each(selector),
            mods,
            condition: None,
            ..
        } = &*cand.body
        else {
            return None;
        };
        let wanted = mods.get(cand.index)?;
        let alone = reads_of_modification(wanted) == Traits::NONE
            && !sets_chosen_land(mods, wanted)
            && counts::each_alone(selector);
        if !alone || changed.contains(&cand.holder.id) || self.started.contains_key(&cand.address) {
            return None;
        }
        let source = now.get(cand.holder.id)?;
        let mut held = source.abilities.iter();
        if !held.any(|ability| ability.address == cand.address) {
            return Some(false);
        }
        let scope = Scope::announcing(self.state, source.controller, cand.holder);
        let zones = ep22_zones_named(selector);
        let named = |view: View<'_>, id: ObjectId| {
            let scope = scope.clone().with_layered(view);
            view.get(id)
                .is_some_and(|held| self.names(&scope, selector, &zones, id, held))
        };
        Some((changed.iter()).any(|id| named(now, *id) != named(after, *id)))
    }

    /// Whether `selector`, which looks in `zones`, names the object `id` that the pass holds as `held`.
    fn names(
        &self,
        scope: &Scope<'_>,
        selector: &Named,
        zones: &[ZoneKind],
        id: ObjectId,
        held: &Held,
    ) -> bool {
        self.state.object(id).is_some_and(|object| {
            zones.contains(&zone_kind(object.zone()))
                && scope.selects_with(selector, object, held).unwrap_or(false)
        })
    }

    /// The permanents `cand` applies to as `foot`, which is what it does now, would leave them.
    fn tried(&self, foot: &Foot, cand: &Cand<'_>) -> BTreeMap<ObjectId, Arc<Held>> {
        let changed = foot.set.iter().filter_map(|id| {
            let mut trial = self.held.get(*id)?.without_history();
            let change = foot.change_for(*id);
            trial.change(change, cand.origin, cand.timestamp);
            trial.applied.push(Applied {
                origin: cand.origin,
                layer: cand.layer,
                timestamp: cand.timestamp,
                modification: change.clone(),
            });
            Some((*id, Arc::new(trial)))
        });
        changed.collect()
    }

    /// What the effect reads of other objects than its source; none where that is not told apart from the rest. An effect on
    /// its source or its host whose change is fixed, or names no more than its controller, reads its source alone.
    fn reads_beyond(cand: &Cand<'_>) -> Option<Traits> {
        let Source::Static(cand) = &cand.what else {
            return None;
        };
        let Ability::Static {
            affected,
            mods,
            condition,
            ..
        } = &*cand.body
        else {
            return None;
        };
        let wanted = match mods.get(cand.index)? {
            Wanted::SetController(Ref::You) => Traits::NONE,
            wanted => reads_of_modification(wanted),
        };
        let when = condition.as_ref().map_or(Traits::NONE, reads_of_condition);
        Some(reads_of_ref(affected).or(when).or(wanted))
    }

    /// What the effect reads of the game to work out whether it exists, what it applies to and what it does.
    fn reads(cand: &Cand<'_>) -> Traits {
        match &cand.what {
            Source::Registered(effect) => match &effect.selector {
                Selector::Objects(_) => Traits::NONE,
                Selector::AllCreatures => Traits::TYPES,
                Selector::CreaturesControlledBy(_) => Traits::TYPES.or(Traits::CONTROL),
                Selector::Arriving(group) => reads::reads_of_selector(&group.what),
            },
            Source::Static(cand) => {
                let Ability::Static {
                    affected,
                    mods,
                    condition,
                    ..
                } = &*cand.body
                else {
                    return Traits::NONE;
                };
                // The ability itself, and the controller of its source, whom "you" names.
                let own = Traits::RULES;
                let wanted = mods
                    .get(cand.index)
                    .map_or(Traits::NONE, reads_of_modification);
                let when = condition.as_ref().map_or(Traits::NONE, reads_of_condition);
                own.or(reads_of_ref(affected)).or(when).or(wanted)
            }
        }
    }
}

/// Whether a keyword counter is on the permanent.
fn has_keyword_counter(permanent: &PermanentState) -> bool {
    permanent
        .counters()
        .any(|(kind, _)| kind.keyword().is_some())
}

/// Whether a counter is a hone counter.
pub(crate) fn is_hone(kind: &CounterKind) -> bool {
    matches!(kind, CounterKind::Other(name) if name == "hone")
}

/// The hone counters on a permanent: on an Equipment each grants +1/+0 to the equipped creature.
fn hone_counters(permanent: &PermanentState) -> u32 {
    permanent
        .counters()
        .filter(|(kind, _)| is_hone(kind))
        .map(|(_, count)| count)
        .sum()
}

/// What the counters on a permanent add to its power and to its toughness, summed over every kind that carries numbers
/// (`+1/+1`, `-1/-1`, `+2/+0`, `-0/-1`): each counter adds its kind's amount, whatever the other kinds do.
fn power_toughness_from_counters(permanent: &PermanentState) -> (i32, i32) {
    let (mut power, mut toughness) = (0_i64, 0_i64);
    for (kind, count) in permanent.counters() {
        let (p, t) = kind.power_toughness();
        power += i64::from(p) * i64::from(count);
        toughness += i64::from(t) * i64::from(count);
    }
    let clamp = |n: i64| i32::try_from(n).unwrap_or(if n > 0 { i32::MAX } else { i32::MIN });
    (clamp(power), clamp(toughness))
}

/// Whether `wanted`, one of `mods`, takes the land types for the chosen one beside it ("is the chosen type"): the two set
/// the type together (CR 305.7).
fn sets_chosen_land(mods: &[Wanted], wanted: &Wanted) -> bool {
    matches!(wanted, Wanted::SetLandTypes(types) if types.is_empty())
        && mods.contains(&Wanted::AddChosenSubtype)
}

/// What the effect changes in the objects it applies to.
fn writes_of(cand: &Cand<'_>) -> Traits {
    match &cand.what {
        Source::Registered(effect) => writes(&effect.modification),
        Source::Static(cand) => match &*cand.body {
            Ability::Static { mods, .. } => {
                let wanted = mods.get(cand.index);
                if wanted.is_some_and(|wanted| sets_chosen_land(mods, wanted)) {
                    // The land becomes the chosen type and loses its abilities.
                    return writes_of_wanted(&Wanted::SetLandTypesNthChosen(0));
                }
                wanted.map_or(Traits::NONE, writes_of_wanted)
            }
            _ => Traits::NONE,
        },
    }
}

/// The objects of an exchange of text boxes, each with the text box it took.
pub(crate) type Cls3TextBoxes = Vec<(ObjectId, crate::effects::R612TextBox)>;

/// Keeps the text boxes that `effect`, an exchange of them that begins, gives its two objects: what the copiable values of
/// each say then (CR 612.1). The ones of exchanges that have ended are forgotten.
pub(crate) fn cls3_keep_text_boxes(
    state: &mut GameState,
    effect: &crate::effects::ContinuousEffect,
) {
    if !matches!(effect.modification, Modification::R612ExchangeTextBoxes) {
        return;
    }
    let ids: Vec<_> = state.effects.iter().map(|kept| kept.id).collect();
    state.cls3_text_boxes.retain(|id, _| ids.contains(id));
    let Selector::Objects(objects) = &effect.selector else {
        return;
    };
    let &[first, second] = objects.as_slice() else {
        return;
    };
    let mut boxes = Vec::new();
    for (taker, donor) in [(first, second), (second, first)] {
        let Some(object) = state
            .object(donor.id)
            .filter(|object| object.reference() == donor)
        else {
            return;
        };
        let given = printed(object)
            .map(|(address, body)| crate::effects::Borrowed {
                donor: donor.id,
                index: address.ability,
                body: Arc::clone(body),
                r111_current: false,
            })
            .collect();
        let text = crate::effects::R612TextBox {
            donor: donor.id,
            given,
            mana: base(object).abilities,
        };
        boxes.push((taker.id, text));
    }
    state.cls3_text_boxes.insert(effect.id, boxes);
}

/// The characteristics of an object that is not on the battlefield: the ones its card prints, changed by the
/// characteristic-defining abilities of the card, which work in every zone (CR 604.3).
///
/// `view` says how the permanents they count are read: the pass in progress, or none when the finished layers of the
/// state are asked for. An object whose abilities are under way is read as printed, so abilities that count each
/// other's objects end.
pub(crate) fn outside(
    state: &GameState,
    object: &GameObject,
    view: Option<View<'_>>,
) -> Characteristics {
    let mut chars = base(object);
    if !crate::card_facts::may_define(object) {
        return chars;
    }
    let abilities = printed_and_provided(object);
    let mut changes: Vec<(Layer, usize, usize, &Wanted)> = Vec::new();
    // Seen from inside the count of another ability, an object is worked out only as far as that count reads it: the
    // number of creature cards in graveyards reads their types, not the power another such card defines for itself,
    // and working that out for every order the cards can be counted in takes the work beyond reach.
    let needed = NEEDED.with(|open| open.borrow().last().copied());
    for (address, rules) in &abilities {
        let rule = address.ability;
        if let Ability::Static {
            mods,
            defining: true,
            ..
        } = &**rules
        {
            for (index, wanted) in mods.iter().enumerate() {
                if let Some(layer) = layer_of(wanted, true)
                    && needed.is_none_or(|needed| writes_of_wanted(wanted).meets(needed))
                {
                    changes.push((layer, rule, index, wanted));
                }
            }
        }
    }
    if changes.is_empty() || DEFINING.with(|open| open.borrow().contains(&object.id())) {
        return chars;
    }
    // The pass comes first: one begun while the abilities of this card are under way would hold it as printed.
    let view = view.unwrap_or_else(|| View::of(state.layers()));
    DEFINING.with(|open| open.borrow_mut().push(object.id()));
    let _defined = Defined;
    changes.sort_by_key(|(layer, rule, index, _)| (*layer, *rule, *index));
    let scope =
        Scope::announcing(state, object.controller(), object.reference()).with_layered(view);
    for (_, _, _, wanted) in changes {
        let lowered = {
            let _reading = Needing::enter(reads_of_modification(wanted));
            lower(&scope, wanted)
        };
        if let Ok(modification) = lowered {
            modification.apply(&mut chars);
        }
    }
    chars
}

#[cfg(test)]
mod base_pt;
#[cfg(test)]
mod c4_control;
#[cfg(test)]
mod changed;
#[cfg(test)]
mod characteristic_keywords;
#[cfg(test)]
mod chosen;
#[cfg(test)]
mod counters;
#[cfg(test)]
mod crowd;
#[cfg(test)]
mod deck_auras;
#[cfg(test)]
mod defining;
#[cfg(test)]
mod dependencies;
#[cfg(test)]
mod g9b_chosen;
#[cfg(test)]
mod keyword_counters;
#[cfg(test)]
mod lands;
#[cfg(test)]
mod outside;
#[cfg(test)]
mod r5504_everywhere;
#[cfg(test)]
mod tests;
#[cfg(test)]
mod w8a_goaded;
