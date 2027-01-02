//! The values of the DSL read from the game: references, selectors, amounts and conditions.
//!
//! Nothing here changes state. What the engine cannot evaluate (a divided amount outside the damage or counters it divides) is a
//! `ResolveError::Unsupported` with the name of what is missing; `Caps` keeps the cards that need
//! them from being offered, so the error is not met in a game.

use std::borrow::Cow;
use std::collections::{BTreeMap, BTreeSet};

use mtg_cards::CardDefinition;
use mtg_cards::ability::Ability;
use mtg_cards::definition::Layout;
use mtg_cards::keyword::Keyword;
use mtg_cards::modify::GameRule;
use mtg_cards::refs::{
    AbilityKind, HeldAbility, Pred, Ref, Selector, TargetSpec, Targetable, ZoneKind,
};
use mtg_cards::trigger::TriggerPattern;
use mtg_cards::value::{
    Amount, CastWay, Condition, CounterKind, DayNight, DieResult, StatKind, TallyEvent, TurnTally,
};
use mtg_core::card::{CardType, Subtype};
use mtg_core::color::Color;
use mtg_core::ids::{ObjectId, PlayerId};
use mtg_core::mana::{ManaCost, ManaType};
use thiserror::Error;

use super::W7D_LEGAL;
use super::share::{OUTSIDE_A_DIVISION, Share};

mod ce6_face_down_exile;
mod ce6_sets;
mod clread7_shares;
mod fe1a_atoms;
mod r287_above;
mod r302_sources;
mod r302b_sources;
mod r305b_amounts;
mod r374_counts;
mod r402_cast;
pub(crate) mod r5520_atoms;
mod r5523_attacked;
pub(crate) use r402_cast::Judging;
pub(crate) use r5520_atoms::{R5520_PAID, r5520_took};
mod r114_targets;
mod r115_colors;
mod r116_counts;
mod r6003_total;
mod soulbond;
mod w21a_atoms;
mod w6d_shares;

// deck-auras

#[cfg(test)]
mod cls3_left;
#[cfg(test)]
mod da_attached_auras;
use super::still_there;
use crate::abilities::Cause;
use crate::announce::{kicked_with, payments, r117_paid_with};
use crate::characteristics::{Characteristics, controller_of, seen_as};
use crate::choose::{Choices, Target};
use crate::choose::{clj3_without_departed, clread23_rechecked, legal_from};
use crate::keywords::{self, OptionalKind, gift};
use crate::layers::counts::Kinds;
use crate::layers::{Held, View, outside};
use crate::object::{Chosen, FaceDown, GameObject, ObjectKind, ObjectRef, PermanentState};
use crate::party;
use crate::snapshot::Snapshot;
use crate::state::{GameState, Tally};
use crate::zones::Zone;

/// The basic land types (CR 205.3i), which domain counts.
const W7A_BASIC_LAND_TYPES: [&str; 5] = ["Plains", "Island", "Swamp", "Mountain", "Forest"];

/// What earlier steps of a resolution bound to a name.
pub type Bindings = BTreeMap<String, Vec<Target>>;

/// Why a value could not be read.
#[derive(Debug, Clone, PartialEq, Eq, Error)]
pub enum ResolveError {
    /// The engine does not play what the card asks for yet.
    #[error("{0} is not in the engine yet")]
    Unsupported(&'static str),
    /// The data does not make sense in the game as it is.
    #[error("{0}")]
    Invalid(String),
    /// A player's answer to a question of the resolution does not do what it must; the answer is refused.
    #[error("{0}")]
    Illegal(crate::error::IllegalAnswer),
    /// The effect would make or do more than a game holds; it is left to the table.
    #[error("{0}")]
    TooMany(#[from] crate::bound::TooMany),
}

impl From<ResolveError> for crate::error::EngineError {
    fn from(error: ResolveError) -> Self {
        match error {
            ResolveError::Illegal(illegal) => crate::error::EngineError::Illegal(illegal),
            ResolveError::TooMany(many) => many.into(),
            other => crate::error::EngineError::Resolution(other.to_string()),
        }
    }
}

static NO_CHOICES: Choices = Choices {
    modes: Vec::new(),
    random_modes: false,
    modes_by: None,
    random_targets: 0,
    x: None,
    targets: Vec::new(),
    division: Vec::new(),
    optional_costs: Vec::new(),

    way: None,
    face: None,
    spent: None,
    cost_taken: None,
};
static NO_BINDINGS: Bindings = BTreeMap::new();

/// Everything a value may depend on: the game, who is acting for which object, and what the object announced and bound.
#[derive(Debug, Clone)]
pub struct Scope<'a> {
    pub(crate) state: &'a GameState,
    pub(crate) controller: PlayerId,
    pub(crate) source: ObjectRef,
    pub(crate) choices: &'a Choices,
    /// The target specifications that were announced, in the order they were asked.
    pub(crate) specs: Vec<&'a TargetSpec>,
    /// How many of them come before the ones the running effect refers to: `Target(0)` is `specs[target_base]`.
    pub(crate) target_base: usize,
    /// For each announced specification, how many come before the first of its mode (0 outside modal abilities).
    pub(crate) spec_bases: Vec<usize>,
    pub(crate) bindings: &'a Bindings,
    pub(crate) snapshots: Vec<&'a Snapshot>,
    /// What earlier steps of this resolution moved away, as it was: a target among them stays named.
    pub(crate) departed: &'a [Snapshot],
    /// What the source was attached to as its trigger named it (`last_seen::host_named`): "that creature".
    pub(crate) host_then: Option<ObjectRef>,
    pub(crate) cause: Option<&'a Cause>,
    /// The permanents as the layers have left them so far, for a value that a pass over the layers works out: the
    /// effects that apply before it are in what it reads (`layers.rs`). None reads the game as it is now.
    pub(crate) layered: Option<View<'a>>,
    /// The spell being cast and the player who casts it: the announcement reads it as a spell on the stack that this
    /// player controls, though it is still in a hand (CR 601.2a), when a cost modifier asks what it affects.
    pub(crate) casting: Option<(ObjectId, PlayerId)>,
    /// The X a card is judged with as the spell it would be, before it is on the stack (CR 202.3e, 601.3a).
    pub(crate) cast_x: Option<(ObjectId, u32)>,
    /// What the spell being cast has announced, which `Pred::Targeting` reads whoever's ability asks.
    pub(crate) cast_targets: Option<CastTargets<'a>>,
    /// What the spell being cast is on the stack, when that is not what its card is where it is (`rf1a_on_stack`).
    pub(crate) as_spell: Option<&'a crate::characteristics::Characteristics>,
    /// The object a static ability's change is being worked out for (`Ref::Affected`), and where a read of it is noted.
    pub(crate) affected: Option<(ObjectRef, &'a std::cell::Cell<bool>)>,
    /// The object a `Pred::Test` is judging (`Ref::Candidate`).
    pub(crate) candidate: std::cell::Cell<Option<ObjectRef>>,
    /// The player whose candidates an `Effect::Choose` is working out (`Ref::Chooser`).
    pub(crate) chooser: std::cell::Cell<Option<PlayerId>>,
    /// The player whose ability asks the `PlayersWhere` test being worked out (`Ref::Asker`).
    pub(crate) asker: Option<PlayerId>,
    /// The player a cast permission or a look is worked out for (`Pred::R114ExiledByThem`); the controller when absent.
    pub(crate) r114_permitted: Option<PlayerId>,
    /// The spell or ability that caused the events a trigger is being matched against (`TriggerPattern::Caused`).
    pub(crate) caused: Option<crate::triggers::CausedBy>,
    /// The land being played as it enters, with the player who plays it (`Pred::Ce6PlayedBy`).
    pub(crate) ce6_land_played: Option<(ObjectId, PlayerId)>,
    /// The permanent whose static ability gave the running ability to its source (`Ref::Granter`).
    pub(crate) granter: Option<ObjectId>,
    /// The player whose spell or ability gave the running ability to its source for a time (`Ref::Granter` when a resolved
    /// effect gave it: "the player who cast ~").
    pub(crate) granter_player: Option<PlayerId>,
    /// The source of damage that a rule makes colorless (CR 609.7): its colors read as none while this scope judges it.
    pub(crate) r6097_colorless: Option<ObjectRef>,
    /// Objects are judged as their snapshot in scope shows them, before the live object: a turn record's subject as it
    /// was when the record was made (CR 608.2h).
    pub(crate) as_was: bool,
    /// The run of effects in the middle of an event (a replacement's steps), whose names, numbers and values the scope reads
    /// in place of the state's resolution.
    pub(crate) inline: Option<&'a super::Resolving>,
    /// The choice the source made as it enters, kept with its enter event until the event folds: what the replacements
    /// of the same entering read as the source's choice ("enters with a counter for each creature that player controls").
    pub(crate) entering: Option<&'a Chosen>,
    /// The card an "as enters" replacement's effects run for, as it is and as the permanent it becomes: counters they
    /// put on it are the counters that permanent enters with (CR 614.1c, 122.6); none outside such a run.
    pub(crate) r614_enters: Option<(ObjectRef, ObjectRef)>,
    /// The kind of the resolving ability, which hexproof from a kind of ability reads in the recheck of its targets;
    /// `None` for a spell.
    pub(crate) r118_by: Option<mtg_cards::refs::AbilityKind>,
    /// Where the variable amounts a running step works out are noted for the log (`counted.rs`); none elsewhere.
    pub(crate) noted: Option<&'a std::cell::RefCell<Vec<crate::events::Counted>>>,
    /// The mana ability whose effects run, which is never on the stack; `None` elsewhere.
    pub(crate) cle3_mana: Option<Cle3Ability>,
}

/// An ability as the tallies of the turn know it: its source, where it comes from and its index there.
pub(crate) type Cle3Ability = (ObjectRef, crate::abilities::AbilitySource, usize);

/// The targets a spell being cast has chosen so far (CR 601.2c).
#[derive(Debug, Clone, Copy)]
pub(crate) struct CastTargets<'a> {
    /// The choices announced.
    pub(crate) choices: &'a Choices,
    /// The targets are not announced yet: the cost is judged by those the spell may take (the priority decision, the steps
    /// before the targets).
    pub(crate) judging: Option<Judging<'a>>,
}

/// What is known of an object: the object itself if it is still the one that was named, else how it was.
pub(super) struct Seen<'a> {
    owner: PlayerId,
    pub(super) controller: PlayerId,
    zone: Zone,
    kind: ObjectKind,
    pub(super) chars: Cow<'a, Characteristics>,
    tapped: Option<bool>,
    /// The same card, whichever zone it has moved to since: its printed side does not change.
    card: Option<&'a GameObject>,
    /// The keywords it has: where the layers have worked them out, or as its snapshot holds them.
    keywords: Option<&'a [Keyword]>,
    /// The counters on it: its own while it is the object that was named, else those its snapshot holds.
    pub(super) counters: Counted<'a>,
    /// The X it was cast with while it is a spell on the stack, else 0 (CR 202.3e).
    x: u32,
    /// Whether it is suspected, or was as its snapshot holds it (CR 608.2h).
    suspected: bool,
    /// Its power and toughness after the layers that set them, where the layers have worked them out: else it is the
    /// printed ones.
    base_pt: Option<(Option<i32>, Option<i32>)>,
    /// The snapshot it is read from once it is another object: what was spent to cast it is only held there.
    shot: Option<&'a crate::snapshot::Snapshot>,
}

/// Whether a selector asks what its source is like ("if ~ is a Phyrexian") and not whether it is still there ("if ~ is on
/// the battlefield") or whose it is: a source that left is judged as it last was (CR 608.2h).
fn cls3_reads_the_source(of: &Selector) -> bool {
    fn quality(pred: &Pred) -> bool {
        match pred {
            Pred::In(_) | Pred::OwnedBy(_) | Pred::ControlledBy(_) | Pred::This => false,
            Pred::Not(inner) => quality(inner),
            Pred::AnyOf(any) => any.iter().all(quality),
            _ => true,
        }
    }
    of.0.len() > 1 && of.0.iter().all(|pred| *pred == Pred::This || quality(pred))
}

impl<'a> Seen<'a> {
    /// The printed side the object shows, or showed when it is read as it was: not the one its card has shown since.
    pub(super) fn printed(&self) -> Option<&'a CardDefinition> {
        let Some(shot) = self.shot else {
            return self.card.map(GameObject::card);
        };
        shot.shown
            .as_deref()
            .or_else(|| self.card.map(|card| &*card.def))
    }

    /// [`Self::printed`] of an object that is, or was, face up: a face-down one has no name and no mana cost (CR 708.2a).
    pub(super) fn face_up(&self) -> Option<&'a CardDefinition> {
        let face_down = match self.shot {
            // A card exiled face down that left exile is known by where it went (CR 406.3, 400.7j).
            Some(shot) if shot.zone == Zone::Exile => shot
                .face_down
                .and(self.card.and_then(GameObject::face_down)),
            Some(shot) => shot.face_down,
            None => self.card.and_then(GameObject::face_down),
        };
        self.printed().filter(|_| face_down.is_none())
    }

    /// Whether it is or was a token: a merged permanent by its topmost card or token (CR 731.2d).
    fn is_token(&self) -> bool {
        match self.shot {
            Some(shot) => shot.merged_token.unwrap_or(self.kind == ObjectKind::Token),
            None => self
                .card
                .map_or(self.kind == ObjectKind::Token, GameObject::is_token),
        }
    }

    /// Whether `name` is a name the object has or had: either half's of a split card (CR 709.4a), and none of a face-down
    /// one (CR 708.2a) but one an effect set.
    fn bears(&self, name: &str) -> bool {
        let named = |printed: &str| self.chars.name_for(printed) == name;
        match self.face_up() {
            Some(card) => {
                named(&card.rules_name()) || (!card.faces.is_empty() && card.names().any(named))
            }
            None => self.chars.name_set.is_some() && named(""),
        }
    }

    /// The mana cost it has or had, the prototype's for a prototyped one.
    pub(super) fn mana_cost(&self) -> Option<&'a ManaCost> {
        let Some(shot) = self.shot else {
            return self.card.and_then(GameObject::mana_cost);
        };
        let printed = self.printed()?;
        (shot.way == Some(CastWay::Prototype))
            .then(|| crate::object::prototype_form(printed))
            .flatten()
            .map_or(printed.mana_cost.as_ref(), |(cost, _, _)| Some(cost))
    }

    /// The mana value it has or had, without the X of a spell on the stack.
    pub(super) fn mana_value(&self) -> Option<u32> {
        self.shot
            .and_then(|shot| shot.mana_value)
            .or_else(|| self.card.map(GameObject::mana_value))
    }

    /// The subtypes its printed side has or had.
    pub(super) fn printed_subtypes(&self) -> &'a [mtg_core::card::Subtype] {
        self.printed().map_or(&[], |card| &card.subtypes)
    }
}

/// The counters of an object that was seen.
#[derive(Clone, Copy)]
pub(super) enum Counted<'a> {
    /// The permanent still is the object that was named.
    Live(&'a PermanentState),
    /// How a snapshot recorded them.
    Shot(&'a [(CounterKind, u32)]),
    /// A card in exile holds the counters of its own.
    Card(&'a std::collections::BTreeMap<CounterKind, u32>),
}

impl Counted<'_> {
    /// How many counters of `kind` there are.
    pub(super) fn of(self, kind: &CounterKind) -> u32 {
        match self {
            Counted::Live(permanent) => permanent.counters_of(kind),
            Counted::Shot(held) => held
                .iter()
                .find(|(found, _)| found == kind)
                .map_or(0, |(_, count)| *count),
            Counted::Card(held) => held.get(kind).copied().unwrap_or(0),
        }
    }

    /// Each kind there is with its number, in the order of the kinds.
    pub(super) fn g12b_kinds(self) -> Vec<(CounterKind, u32)> {
        let mut kinds: Vec<(CounterKind, u32)> = match self {
            Counted::Live(permanent) => permanent
                .counters()
                .map(|(kind, n)| (kind.clone(), n))
                .collect(),
            Counted::Shot(held) => held.to_vec(),
            Counted::Card(held) => held.iter().map(|(kind, n)| (kind.clone(), *n)).collect(),
        };
        kinds.retain(|(_, n)| *n > 0);
        kinds.sort();
        kinds
    }

    /// How many counters there are of every kind together (CR 122.1).
    fn c10_any_total(self) -> u32 {
        match self {
            Counted::Live(permanent) => permanent.counters().map(|(_, count)| count).sum(),
            Counted::Shot(held) => held.iter().map(|(_, count)| *count).sum(),
            Counted::Card(held) => held.values().sum(),
        }
    }
}

/// The X a spell on the stack was cast with; 0 for anything else (CR 202.3e).
fn stacked_x(object: &GameObject) -> u32 {
    if object.zone() == Zone::Stack && object.kind() != ObjectKind::Ability {
        object.choices().x.unwrap_or(0)
    } else {
        0
    }
}

/// How many different colors there are among the mana (colorless is none).
fn colors_among(mana: &[ManaType]) -> usize {
    ManaType::ALL
        .iter()
        .filter(|kind| **kind != ManaType::Colorless && mana.contains(kind))
        .count()
}

/// Whether the alternatives name every zone a card of the game can lie in: "wherever it is", which asks for no zone.
fn anywhere(alternatives: &[Pred]) -> bool {
    [
        ZoneKind::Battlefield,
        ZoneKind::Hand,
        ZoneKind::Library,
        ZoneKind::Graveyard,
        ZoneKind::Exile,
        ZoneKind::Stack,
    ]
    .iter()
    .all(|kind| alternatives.contains(&Pred::In(*kind)))
}

/// The zone one alternative of "in this zone or that" names: `In`, a spell or an ability (the stack), or a conjunction
/// written as not any of its negations that holds one of them (the cards of each zone under their own control or
/// ownership rule, "a colorless spell").
fn alternative_zone(pred: &Pred) -> Option<ZoneKind> {
    match pred {
        Pred::In(kind) => Some(*kind),
        // "target spell or permanent": the spell alternative is looked for on the stack.
        Pred::Spell | Pred::Ability(_) => Some(ZoneKind::Stack),
        Pred::Not(inner) => match &**inner {
            Pred::AnyOf(negated) => negated.iter().find_map(|each| match each {
                Pred::Not(zone) => match &**zone {
                    Pred::In(kind) => Some(*kind),
                    Pred::Spell | Pred::Ability(_) => Some(ZoneKind::Stack),
                    _ => None,
                },
                _ => None,
            }),
            _ => None,
        },
        _ => None,
    }
}

/// Whether the predicate holds only for objects on the stack (a spell, an ability, one of several that are, or all of
/// several of which one is).
fn on_the_stack(pred: &Pred) -> bool {
    match pred {
        Pred::Spell | Pred::Ability(_) => true,
        Pred::AnyOf(any) => !any.is_empty() && any.iter().all(on_the_stack),
        Pred::Not(inner) => matches!(&**inner, Pred::AnyOf(negated) if negated.iter().any(|each| {
            matches!(each, Pred::Not(kept) if on_the_stack(kept))
        })),
        _ => false,
    }
}

/// Whether `seen` is a double-faced card or token, a meld card included, whatever it copies (CR 712.1, 707.8a), and with `back` one on the
/// battlefield with its back face up (CR 701.27h): a merged permanent is neither (CR 731.2i), and a face-down object shows
/// no faces.
fn double_faced(seen: &Seen<'_>, back: bool) -> bool {
    seen.card.is_some_and(|card| {
        card.kind != ObjectKind::Ability
            && card.face_down.is_none()
            && (card.def.turns_over() || !back && card.def.meld.card)
            && card.merged().is_none()
            && (!back || matches!(seen.counters, Counted::Live(held) if held.face.is_some()))
    })
}

/// The abilities the object `id` has now; while the layers are worked out (`layered`), those it has so far.
fn abilities_so_far(
    state: &GameState,
    layered: Option<View<'_>>,
    id: ObjectId,
) -> Vec<(crate::abilities::AbilityRef, std::sync::Arc<Ability>)> {
    match layered.and_then(|view| view.get(id)) {
        Some(held) => held
            .abilities
            .iter()
            .map(|held| (held.address, std::sync::Arc::clone(&held.body)))
            .collect(),
        None => crate::ability_reader::abilities_of(state, id),
    }
}

/// Whether one of the abilities `seen` has now is `ability`.
fn en1_has_this(
    (state, layered): (&GameState, Option<View<'_>>),
    seen: &Seen<'_>,
    ability: &Ability,
) -> bool {
    seen.card
        .filter(|card| card.kind() != ObjectKind::Ability)
        .is_some_and(|card| {
            abilities_so_far(state, layered, card.id())
                .iter()
                .any(|(_, held)| **held == *ability)
        })
}

/// Whether `seen` has an ability of the kind: the abilities the card has now (printed, or as the layers leave them on the
/// battlefield), its plain mana abilities, its keywords and, for any ability, a clause the table plays by hand. An
/// ability on the stack has none.
fn ep31_has_ability(
    (state, layered): (&GameState, Option<View<'_>>),
    seen: &Seen<'_>,
    held: HeldAbility,
) -> bool {
    let Some(card) = seen.card.filter(|card| card.kind() != ObjectKind::Ability) else {
        return false;
    };
    let rules = abilities_so_far(state, layered, card.id());
    let plain_mana = !seen.chars.abilities.is_empty();
    match held {
        HeldAbility::Any => {
            plain_mana
                || !rules.is_empty()
                || seen.keywords.is_some_and(|held| !held.is_empty())
                || !card.card().manual.is_empty()
        }
        HeldAbility::Mana => {
            plain_mana
                || rules
                    .iter()
                    .any(|(_, rule)| rule.is_mana_ability() || rule.is_triggered_mana_ability())
        }
        HeldAbility::NonManaActivated => rules.iter().any(|(_, rule)| {
            matches!(**rule, Ability::Loyalty { .. })
                || (matches!(**rule, Ability::Activated { .. }) && !rule.is_mana_ability())
        }),
        HeldAbility::R123TwoActivated => {
            let written = rules
                .iter()
                .filter(|(_, rule)| {
                    matches!(**rule, Ability::Activated { .. } | Ability::Loyalty { .. })
                })
                .count();
            let keyworded = seen.keywords.map_or(0, |held| {
                held.iter()
                    .filter(|keyword| r123_activated_keyword(keyword))
                    .count()
            });
            seen.chars.abilities.len() + written + keyworded >= 2
        }
        // A plain mana ability is "{T}: Add ...".
        HeldAbility::TapCost => {
            plain_mana
                || rules.iter().any(|(_, rule)| {
                    matches!(&**rule, Ability::Activated { cost, .. }
                        if cost.0.contains(&mtg_cards::cost::CostItem::Tap))
                })
        }
    }
}

/// Whether the keyword is an activated ability (CR 702: equip, cycling, ninjutsu, ...), not a static or triggered one
/// or a special action.
fn r123_activated_keyword(keyword: &mtg_cards::keyword::Keyword) -> bool {
    use mtg_cards::keyword::Keyword as K;
    matches!(
        keyword,
        K::Equip(..)
            | K::EquipTo { .. }
            | K::Fortify(..)
            | K::Reconfigure(..)
            | K::Cycling(..)
            | K::Typecycling { .. }
            | K::Crew(..)
            | K::CrewOnce(..)
            | K::Unearth(..)
            | K::Ninjutsu(..)
            | K::CommanderNinjutsu(..)
            | K::LevelUp(..)
            | K::Outlast(..)
            | K::AuraSwap(..)
            | K::Saddle(..)
            | K::Station
            | K::Embalm(..)
            | K::Eternalize(..)
            | K::Scavenge(..)
            | K::Transmute(..)
            | K::R110Transfigure(..)
            | K::Craft(..)
            | K::Encore(..)
    )
}

#[cfg(test)]
mod ep31_held_tests;
#[cfg(test)]
mod r305b_tallies;

/// The objects counted for one player of several, taken as "you": a selector that says nothing of whose they are counts
/// those the player controls, or owns in a zone other than the battlefield ("an opponent controls more lands than you").
fn of_one_player(of: &Selector) -> Selector {
    fn says_whose(pred: &Pred) -> bool {
        match pred {
            Pred::ControlledBy(_) | Pred::OwnedBy(_) => true,
            Pred::Not(inner) => says_whose(inner),
            Pred::AnyOf(list) => list.iter().any(says_whose),
            _ => false,
        }
    }
    let mut one = of.clone();
    if !of.0.iter().any(says_whose) {
        let elsewhere =
            of.0.iter()
                .any(|pred| matches!(pred, Pred::In(zone) if *zone != ZoneKind::Battlefield));
        one.0.push(if elsewhere {
            Pred::OwnedBy(Ref::You)
        } else {
            Pred::ControlledBy(Ref::You)
        });
    }
    one
}

/// Whether `seen` is an ability on the stack of this kind.
fn is_ability(seen: &Seen<'_>, kind: AbilityKind) -> bool {
    seen.zone == Zone::Stack
        && seen
            .card
            .and_then(GameObject::ability)
            .is_some_and(|ability| {
                matches!(
                    (kind, ability.rules()),
                    (AbilityKind::Triggered, Ability::Triggered { .. })
                        | (
                            AbilityKind::Activated,
                            Ability::Activated { .. } | Ability::Loyalty { .. }
                        )
                        | (AbilityKind::Cle2Loyalty, Ability::Loyalty { .. })
                )
            })
}

/// The kind of zone a zone is.
pub(crate) const fn zone_kind(zone: Zone) -> ZoneKind {
    match zone {
        Zone::Library(_) => ZoneKind::Library,
        Zone::Hand(_) => ZoneKind::Hand,
        Zone::Battlefield | Zone::PhasedOut => ZoneKind::Battlefield,
        Zone::Graveyard(_) => ZoneKind::Graveyard,
        Zone::Stack => ZoneKind::Stack,
        Zone::Exile => ZoneKind::Exile,
        Zone::Command(_) => ZoneKind::Command,
    }
}

impl<'a> Scope<'a> {
    /// The scope a rule of `controller` and `source` judges a card in for `player`, who would cast it or look at it.
    pub(crate) fn r114_permitted(
        state: &'a GameState,
        (controller, source): (PlayerId, ObjectRef),
        player: PlayerId,
    ) -> Self {
        Scope {
            r114_permitted: Some(player),
            ..Scope::announcing(state, controller, source)
        }
    }

    /// A scope for choosing targets: nothing is announced or bound yet.
    pub fn announcing(state: &'a GameState, controller: PlayerId, source: ObjectRef) -> Self {
        Scope {
            state,
            controller,
            source,
            choices: &NO_CHOICES,
            specs: Vec::new(),
            spec_bases: Vec::new(),
            target_base: 0,
            bindings: &NO_BINDINGS,
            snapshots: Vec::new(),
            departed: &[],
            host_then: None,
            cause: None,
            layered: None,
            casting: None,
            cast_x: None,
            cast_targets: None,
            as_spell: None,
            affected: None,
            candidate: std::cell::Cell::new(None),
            chooser: std::cell::Cell::new(None),
            asker: None,
            r114_permitted: None,
            caused: None,
            ce6_land_played: None,
            granter: None,
            granter_player: None,
            r6097_colorless: None,
            as_was: false,
            inline: None,
            entering: None,
            r614_enters: None,
            r118_by: None,
            noted: None,
            cle3_mana: None,
        }
    }

    /// The same scope matching events a spell or ability caused (`TriggerPattern::Caused`).
    pub(crate) fn with_caused(self, caused: Option<crate::triggers::CausedBy>) -> Self {
        Scope { caused, ..self }
    }

    /// The same scope working a static ability's change out for `object`; a read of `Ref::Affected` sets `read`.
    pub(crate) fn with_affected(self, object: ObjectRef, read: &'a std::cell::Cell<bool>) -> Self {
        Scope {
            affected: Some((object, read)),
            ..self
        }
    }

    /// The same scope reading `chosen` as the choice its source made as it enters, before the enter event folds.
    pub(crate) fn with_entering(self, chosen: Option<&'a Chosen>) -> Self {
        Scope {
            entering: chosen,
            ..self
        }
    }

    /// The same scope reading the permanents as the layers have left them so far.
    pub(crate) fn with_layered(self, view: View<'a>) -> Self {
        Scope {
            layered: Some(view),
            ..self
        }
    }

    /// A scope for judging what a trigger found: the event it is about is `cause`, and nothing is announced or bound.
    pub(crate) fn triggered(
        state: &'a GameState,
        controller: PlayerId,
        source: ObjectRef,
        cause: &'a Cause,
    ) -> Self {
        Scope {
            cause: Some(cause),
            snapshots: cause.snapshots.iter().collect(),
            ..Scope::announcing(state, controller, source)
        }
    }

    /// The scope the choices of an ability of the object `source` are worked out in as it is announced or put on the stack,
    /// with the event of a trigger: a permanent whose trigger tells of it leaving is read as it last was (CR 603.10a, 608.2h).
    pub(crate) fn of_source(
        state: &'a GameState,
        controller: PlayerId,
        source: ObjectId,
        cause: Option<&'a Cause>,
    ) -> Self {
        let live = state.object(source);
        let gone = live.is_none_or(|object| object.zone() != Zone::Battlefield);
        let left = cause
            .into_iter()
            .flat_map(|cause| &cause.snapshots)
            .find(|shot| gone && shot.id == source && shot.zone == Zone::Battlefield);
        let origin = match (left, live) {
            (Some(shot), _) => ObjectRef {
                id: source,
                counter: shot.counter,
            },
            (None, Some(object)) => object.reference(),
            (None, None) => ObjectRef {
                id: source,
                counter: 0,
            },
        };
        match cause {
            Some(cause) => Scope::triggered(state, controller, origin, cause),
            None => Scope::announcing(state, controller, origin),
        }
    }

    /// How `reference` was, when it is no longer the object that was named (it has changed zones since) and this
    /// scope holds a snapshot of it: last known information (CR 608.2h).
    pub(crate) fn snapshot_of(&self, reference: ObjectRef) -> Option<&'a Snapshot> {
        let live = self
            .state
            .object(reference.id)
            .is_some_and(|object| object.counter() == reference.counter);
        if live {
            return None;
        }
        self.snapshots
            .iter()
            .copied()
            .find(|shot| shot.id == reference.id && shot.counter == reference.counter)
    }

    /// The counters of every kind on what `on` names, all added up (CR 122.1).
    fn c10_any_counters(&self, on: &Ref) -> Result<i64, ResolveError> {
        let mut total = 0i64;
        for named in self.refs(on)? {
            total += match named {
                Target::Player(player) => self.state.player(player).map_or(0, |held| {
                    i64::from(held.counters().map(|(_, count)| count).sum::<u32>())
                }),
                Target::Object(object) => self
                    .seen(object)
                    .map_or(0, |seen| i64::from(seen.counters.c10_any_total())),
            };
        }
        Ok(total)
    }

    /// What `to` names for a count of the damage dealt to it this turn; of players also those the damage took out of the
    /// game ([`Scope::ce6_counted`]).
    fn clp_dealt_to(&self, to: &Ref) -> Result<Vec<Target>, ResolveError> {
        match to {
            Ref::Opponents | Ref::EachPlayer => {
                let players = self.ce6_counted(to)?;
                Ok(players.into_iter().map(Target::Player).collect())
            }
            _ => self.refs(to),
        }
    }

    /// The players a count of what happened this turn is over: those `who` names, and with "opponents" or "each
    /// player" the ones who left the game since, whose losses happened all the same (the Theater of Horrors ruling).
    fn ce6_counted(&self, who: &Ref) -> Result<Vec<PlayerId>, ResolveError> {
        let mut players = self.players(who)?;
        let gone = |player: &PlayerId| match who {
            Ref::Opponents => self.state.is_opponent(self.controller, *player),
            Ref::EachPlayer => true,
            _ => false,
        };
        players.extend(
            self.state
                .players()
                .iter()
                .filter(|player| !player.is_in_game())
                .map(crate::player::Player::id)
                .filter(gone),
        );
        Ok(players)
    }

    /// The largest count of the turn among the players `who` names, or among the objects it names for the times counters
    /// were put on them; with `last`, of the turn that ended last.
    #[allow(clippy::too_many_lines)]
    fn tallied(&self, who: &Ref, what: TurnTally, last: bool) -> Result<i64, ResolveError> {
        // "Last turn" reads the counts kept as the turn before this one ended.
        let tally_of = |player, kind| {
            if last {
                self.state.tallied_last_turn(player, kind)
            } else {
                self.state.tallied(player, kind)
            }
        };
        if last
            && matches!(
                what,
                TurnTally::DungeonsCompleted
                    | TurnTally::Clread17DungeonsNamed
                    | TurnTally::SpellsCastThisGame
                    | TurnTally::DamageDealtTo
                    | TurnTally::CountersPut
                    | TurnTally::UntappedLandsAsTurnBegan
                    | TurnTally::R115AttackPower
                    | TurnTally::ClfrstAttacksOfPower(_)
            )
        {
            return Err(ResolveError::Unsupported("Amount.TalliedLastTurn.Kind"));
        }
        let kind = match what {
            TurnTally::Attackers => Tally::Attackers,
            TurnTally::DamageTaken => Tally::Hurt,
            TurnTally::CombatDamageTaken => Tally::E16aCombatHurt,
            TurnTally::NoncombatDamageTaken => Tally::E16aNoncombatHurt,
            TurnTally::LifeGained => Tally::Gained,
            TurnTally::SpellsCast => Tally::Cast,
            TurnTally::InstantsAndSorceriesCast => Tally::CastInstantOrSorcery,
            TurnTally::NoncreatureSpellsCast => Tally::C10AnyNoncreatureCast,
            TurnTally::CreatureSpellsCast => Tally::C11aCreatureCast,
            TurnTally::ArtifactSpellsCast => Tally::C11aArtifactCast,
            TurnTally::Discarded => Tally::Discarded,
            TurnTally::Drawn => Tally::Drawn,
            TurnTally::LifeLostMost => Tally::Lost,
            TurnTally::LandsPlayed => Tally::LandsPlayed,
            TurnTally::Scried => Tally::Scried,
            TurnTally::OwnLibrarySearched => Tally::OwnLibrarySearched,
            TurnTally::AttractionsVisited => Tally::AttractionsVisited,
            TurnTally::Surveilled => Tally::Surveilled,
            TurnTally::Sacrificed => Tally::Sacrificed,
            TurnTally::Descended => Tally::Descended,
            TurnTally::Crimes => Tally::G10cCrimes,
            TurnTally::R116Dilemmas => Tally::R116Dilemmas,
            TurnTally::CardsGraved => Tally::G10cCardsGraved,
            TurnTally::CreatureCardsGraved => Tally::G10cCreatureCardsGraved,
            TurnTally::Clread17DungeonsNamed => {
                let total: usize = (self.ce6_counted(who)?.into_iter())
                    .map(|player| self.state.clread17_dungeons_named(player))
                    .sum();
                return Ok(i64::try_from(total).unwrap_or(i64::MAX));
            }
            TurnTally::DungeonsCompleted => {
                let total: u32 = (self.ce6_counted(who)?.into_iter())
                    .map(|player| self.state.w11d_completed(player))
                    .sum();
                return Ok(i64::from(total));
            }
            TurnTally::UntappedLandsAsTurnBegan => {
                let total: u32 = (self.ce6_counted(who)?.into_iter())
                    .map(|player| {
                        self.state
                            .r5522
                            .untapped_lands
                            .get(&player)
                            .copied()
                            .unwrap_or(0)
                    })
                    .sum();
                return Ok(i64::from(total));
            }
            TurnTally::ClfrstAttacksOfPower(power) => {
                let players = self.ce6_counted(who)?;
                let attacks = &self.state.tallies.r5522.clfrst_attacks;
                let many = attacks
                    .iter()
                    .filter(|(who, total)| players.contains(who) && *total >= power)
                    .count();
                return Ok(i64::try_from(many).unwrap_or(i64::MAX));
            }
            TurnTally::R115AttackPower => {
                let total: u32 = (self.ce6_counted(who)?.into_iter())
                    .map(|player| self.state.combat.r115_attack_power(player))
                    .sum();
                return Ok(i64::from(total));
            }
            TurnTally::SpellsCastThisGame => {
                let total: u32 = (self.ce6_counted(who)?.into_iter())
                    .map(|player| self.state.r379_cast_game.get(&player).copied().unwrap_or(0))
                    .sum();
                return Ok(i64::from(total));
            }
            TurnTally::LifeGainedTotal
            | TurnTally::CreaturesAttacked
            | TurnTally::CreaturesDied
            | TurnTally::NontokenCreaturesDied
            | TurnTally::CreaturesDiedUnder
            | TurnTally::NontokenCreaturesDiedUnder
            | TurnTally::PhyrexiansDiedUnder
            | TurnTally::PermanentsLeftUnder
            | TurnTally::NonlandPermanentsLeft
            | TurnTally::CreaturesLeftUnder
            | TurnTally::SpellsWarped
            | TurnTally::DiceRolled
            | TurnTally::R6402Rolled(_)
            | TurnTally::Waterbent
            | TurnTally::Earthbent
            | TurnTally::Firebent
            | TurnTally::Airbent
            | TurnTally::CardsExiled
            | TurnTally::PermanentsToHand
            | TurnTally::CardsGravedNotFromBattlefield
            | TurnTally::CardsGravedFrom(_)
            | TurnTally::PlayedFromExile
            | TurnTally::PlayedNotFromHand
            | TurnTally::EnergyPaidOrLost
            | TurnTally::OilCountersRemovedUnder
            | TurnTally::EnteredFaceDownUnder
            | TurnTally::TurnedFaceUp
            | TurnTally::CardsLeftGraveyard
            | TurnTally::R6100CreatureCardsLeftGraveyard
            | TurnTally::R6100CreaturesExiledUnder
            | TurnTally::R6401LandsTappedForMana
            | TurnTally::CardsDrawnTotal
            | TurnTally::NoncombatDamageTakenTotal
            | TurnTally::DamageTakenTotal => {
                let kind = match what {
                    TurnTally::CardsDrawnTotal => Tally::Drawn,
                    TurnTally::NoncombatDamageTakenTotal => Tally::E16aNoncombatHurt,
                    TurnTally::DamageTakenTotal => Tally::Hurt,
                    TurnTally::CardsExiled => Tally::R287Exiled,
                    TurnTally::PermanentsToHand => Tally::R287ToHand,
                    TurnTally::CardsGravedNotFromBattlefield => Tally::R287GravedElsewhere,
                    TurnTally::CardsGravedFrom(zone) => Tally::Cle3GravedFrom(zone),
                    TurnTally::PlayedFromExile => Tally::R287PlayedFromExile,
                    TurnTally::PlayedNotFromHand => Tally::R5522PlayedNotFromHand,
                    TurnTally::EnergyPaidOrLost => Tally::R5522EnergyLost,
                    TurnTally::OilCountersRemovedUnder => Tally::R5522OilRemoved,
                    TurnTally::EnteredFaceDownUnder => Tally::R5522EnteredFaceDown,
                    TurnTally::TurnedFaceUp => Tally::R5522TurnedFaceUp,
                    TurnTally::NonlandPermanentsLeft => Tally::NonlandLeft,
                    TurnTally::CreaturesLeftUnder => Tally::CreaturesLeftUnder,
                    TurnTally::SpellsWarped => Tally::Warped,
                    TurnTally::DiceRolled => Tally::R5508DiceRolled,
                    TurnTally::R6402Rolled(result) => Tally::R6402Rolled(result),
                    TurnTally::Waterbent => Tally::Waterbent,
                    TurnTally::Earthbent => Tally::Earthbent,
                    TurnTally::Firebent => Tally::Firebent,
                    TurnTally::Airbent => Tally::Airbent,
                    TurnTally::PermanentsLeftUnder => Tally::PermanentsLeftUnder,
                    TurnTally::CardsLeftGraveyard => Tally::W21aLeftGraveyard,
                    TurnTally::R6100CreatureCardsLeftGraveyard => {
                        Tally::R6100CreatureCardLeftGraveyard
                    }
                    TurnTally::R6100CreaturesExiledUnder => Tally::R6100CreatureExiledUnder,
                    TurnTally::R6401LandsTappedForMana => Tally::R6401LandTappedForMana,
                    TurnTally::LifeGainedTotal => Tally::GainedTotal,
                    TurnTally::CreaturesAttacked => Tally::Attackers,
                    TurnTally::CreaturesDied => Tally::Died,
                    TurnTally::CreaturesDiedUnder => Tally::DiedUnder,
                    TurnTally::NontokenCreaturesDiedUnder => Tally::DiedNontokenUnder,
                    TurnTally::PhyrexiansDiedUnder => Tally::W14bPhyrexianDiedUnder,
                    _ => Tally::DiedNontoken,
                };
                let total: u32 = self
                    .ce6_counted(who)?
                    .into_iter()
                    .map(|player| tally_of(player, kind))
                    .sum();
                return Ok(i64::from(total));
            }
            TurnTally::LifeLost => {
                let life_lost: u32 = self
                    .ce6_counted(who)?
                    .into_iter()
                    .map(|player| tally_of(player, Tally::Lost))
                    .sum();
                return Ok(i64::from(life_lost));
            }
            TurnTally::DamageDealtTo => {
                let named = self.refs(who)?;
                return Ok(self.g10c_damage_to(&named));
            }
            TurnTally::CountersPut => {
                let counts = self.refs(who)?.into_iter().filter_map(|named| match named {
                    Target::Object(object) => {
                        Some(self.state.object_tallied(object, None, Tally::Countered))
                    }
                    Target::Player(_) => None,
                });
                return Ok(counts.map(i64::from).max().unwrap_or(0));
            }
        };
        Ok(self
            .ce6_counted(who)?
            .into_iter()
            .map(|player| i64::from(tally_of(player, kind)))
            .max()
            .unwrap_or(0))
    }

    /// The most counters of the kind any one of the players `who` names holds.
    fn highest_counters(&self, who: &Ref, counter: &CounterKind) -> Result<i64, ResolveError> {
        let mut most = 0;
        for player in self.players(who)? {
            let held = self
                .state
                .player(player)
                .map_or(0, |held| held.counters_of(counter));
            most = most.max(i64::from(held));
        }
        Ok(most)
    }

    /// The most objects `of` names for any one of the players `who` names, each taken as the controller of the scope.
    /// The players `who` names for whom `test` holds, each taken as the controller (`Ref::PlayersWhere`).
    fn players_where(&self, who: &Ref, test: &Condition) -> Result<Vec<Target>, ResolveError> {
        let mut found = Vec::new();
        for player in self.players(who)? {
            let each = Scope {
                controller: player,
                asker: Some(self.controller),
                ..self.clone()
            };
            if each.holds(test)? {
                found.push(Target::Player(player));
            }
        }
        Ok(found)
    }

    /// The fewest objects `of` counts for any one of the players `who` names, each taken as "you"; zero for nobody.
    fn smallest(&self, who: &Ref, of: &Selector) -> Result<i64, ResolveError> {
        let counted = Amount::Count(of_one_player(of));
        let mut least: Option<i64> = None;
        for player in self.players(who)? {
            let each = Scope {
                controller: player,
                ..self.clone()
            };
            let count = each.amount_of(&counted, None)?;
            least = Some(least.map_or(count, |least| least.min(count)));
        }
        Ok(least.unwrap_or(0))
    }

    /// The next player still in the game on `side` of each player `of` names, the nearest opponent of theirs with
    /// `opponent` (`Ref::Seated`); each once, in the order of the players named.
    fn r376_seated(
        &self,
        of: &Ref,
        side: mtg_cards::refs::Side,
        opponent: bool,
    ) -> Result<Vec<Target>, ResolveError> {
        let mut found: Vec<Target> = Vec::new();
        for player in self.players(of)? {
            let next = self
                .state
                .r376_seats_from(player, side)
                .into_iter()
                .find(|seat| !opponent || self.state.is_opponent(player, *seat));
            if let Some(next) = next.map(Target::Player)
                && !found.contains(&next)
            {
                found.push(next);
            }
        }
        Ok(found)
    }

    fn largest(&self, who: &Ref, of: &Selector) -> Result<i64, ResolveError> {
        let counted = Amount::Count(of_one_player(of));
        let mut most = 0;
        for player in self.players(who)? {
            let each = Scope {
                controller: player,
                ..self.clone()
            };
            most = most.max(each.amount_of(&counted, None)?);
        }
        Ok(most)
    }

    /// Whether the spell `spell` being cast, its targets not announced yet, could target an object `inner` selects: one
    /// of the legal targets of `judging` other than the spell itself, or must where the least is asked. A spell with no
    /// target specification finds none.
    fn judged_target(
        &self,
        inner: &Selector,
        spell: ObjectRef,
        judging: Judging<'_>,
    ) -> Result<bool, ResolveError> {
        let Some((_, caster)) = self.casting else {
            return Ok(false);
        };
        if judging.least {
            let named = |target: &Target| match target {
                Target::Object(object) if object.id != spell.id => self.targeted_as(inner, *object),
                _ => Ok(false),
            };
            return Ok(self.least_targets(judging.specs, named)? > 0);
        }
        for spec in judging.specs {
            for target in crate::choose::legal_targets(self.state, spec, spell.id, caster) {
                if let Target::Object(object) = target
                    && object.id != spell.id
                    && self.targeted_as(inner, object)?
                {
                    return Ok(true);
                }
            }
        }
        Ok(false)
    }

    /// Whether the spell or ability on the stack has a target and every one of its targets is an object `inner` names.
    fn r6104_targets_only(
        &self,
        inner: &Selector,
        reference: ObjectRef,
        seen: &Seen<'a>,
    ) -> Result<bool, ResolveError> {
        let Some(choices) = self.r114_stack_choices(reference, seen) else {
            return Ok(false);
        };
        let targets: Vec<Target> = choices.targets.iter().flatten().copied().collect();
        if targets.is_empty() {
            return Ok(false);
        }
        for target in targets {
            let Target::Object(object) = target else {
                return Ok(false);
            };
            if !self.targeted_as(inner, object)? {
                return Ok(false);
            }
        }
        Ok(true)
    }

    /// Whether the spell `seen` being cast, or on the stack, has a target an object `inner` selects: a spell being
    /// cast reads what it announced, and before anything is announced a target is found where some object in play
    /// matches; a spell or ability on the stack reads its own targets.
    fn targets_match(
        &self,
        inner: &Selector,
        reference: ObjectRef,
        seen: &Seen<'a>,
    ) -> Result<bool, ResolveError> {
        let casting = self.casting.is_some_and(|(cast, _)| cast == reference.id);
        if seen.zone != Zone::Stack && self.r114_stack_choices(reference, seen).is_none() {
            return Ok(false);
        }
        let chosen: Vec<ObjectRef> = match self.cast_targets {
            Some(CastTargets {
                judging: Some(judging),
                ..
            }) if casting => return self.judged_target(inner, reference, judging),
            Some(CastTargets { choices, .. }) if casting => choices.targeted_objects(),
            _ => self
                .r114_stack_choices(reference, seen)
                .map_or_else(Vec::new, Choices::targeted_objects),
        };
        for target in chosen {
            if self.targeted_as(inner, target)? {
                return Ok(true);
            }
        }
        Ok(false)
    }

    /// The colors in the identity of the commanders the players `who` names have, each counted once.
    fn commander_colors(&self, who: &Ref) -> Result<i64, ResolveError> {
        let mut colors = BTreeSet::new();
        for player in self.players(who)? {
            colors.extend(
                crate::mana_kinds::identity_types(self.state, player)
                    .into_iter()
                    .map(|mana| format!("{mana:?}")),
            );
        }
        Ok(i64::try_from(colors.len()).unwrap_or(i64::MAX))
    }

    /// How many targets the spell that triggered the ability has, each specification's targets counted; of one that has
    /// left the stack, how many it had (CR 608.2h).
    fn triggering_targets(&self) -> Result<i64, ResolveError> {
        let cause = self
            .cause
            .ok_or_else(|| ResolveError::Invalid("there is no triggering event".into()))?;
        let count = cause
            .subjects
            .iter()
            .filter_map(|subject| match subject {
                Target::Object(object) => self.clread26_announced(*object),
                Target::Player(_) => None,
            })
            .map(|choices| choices.targets.iter().flatten().count())
            .next()
            .unwrap_or(0);
        Ok(i64::try_from(count).unwrap_or(i64::MAX))
    }

    /// The events of the kind this turn that count for the players `who` names, those who left the game since with them
    /// ([`Scope::ce6_counted`]), and whose object the filter selects.
    fn logged(&self, event: TallyEvent, who: &Ref, filter: &Selector) -> Result<i64, ResolveError> {
        self.logged_for(event, &self.ce6_counted(who)?, filter)
    }

    /// Whether a card in a graveyard counts as a card named `name` for the resolving spell: it says so for effects of
    /// spells of that name, and the source is such a spell ("effects from spells named Muscle Burst count it as a card
    /// named Muscle Burst").
    fn r4703_counts_as_named(&self, name: &str, seen: &Seen<'_>) -> bool {
        if !matches!(seen.zone, Zone::Graveyard(_)) {
            return false;
        }
        let Some(card) = seen.card else {
            return false;
        };
        let says = crate::ability_reader::r4703_counts_as_named(card.card(), name);
        says && self.state.object(self.source.id).is_some_and(|source| {
            source.reference() == self.source
                && source.zone == Zone::Stack
                && source.kind != ObjectKind::Ability
                && source.card().name == name
        })
    }

    /// [`Self::logged`] for the players themselves.
    pub(crate) fn logged_for(
        &self,
        event: TallyEvent,
        players: &[PlayerId],
        filter: &Selector,
    ) -> Result<i64, ResolveError> {
        if crate::turn_log::is_record(event) {
            return Ok(self.recorded(event, players, filter));
        }
        let mut scope = self.clone();
        // What happened this turn is read as it was then: a permanent that changed hands since "entered under your control".
        scope.as_was = true;
        scope
            .snapshots
            .extend(self.state.tallies.logged.iter().map(|(_, _, shot)| &**shot));
        let mut count = 0i64;
        for (kind, player, shot) in &self.state.tallies.logged {
            if *kind != event || !players.contains(player) {
                continue;
            }
            scope.cls3_judge_by(shot);
            count += i64::from(scope.selects(filter, shot.reference())?);
        }
        Ok(count)
    }

    /// Reads the object of `shot` as it was at that event: the log also holds it as it was at its other events, such as
    /// a creature that entered, got a counter and died in one turn.
    pub(crate) fn cls3_judge_by(&mut self, shot: &'a crate::snapshot::Snapshot) {
        self.snapshots.insert(0, shot);
    }

    /// Whether the sticker whose putting on triggered the ability is of the kind.
    fn r378_triggering_sticker(&self, kind: mtg_cards::ability::StickerKind) -> bool {
        self.cause
            .is_some_and(|cause| cause.amount == crate::un34_stickers::kind_code(kind))
    }

    /// How many events of the kind the players had in the snapshot log given, among the objects the filter selects, or
    /// the stat of those objects added up.
    fn r378_logged_in(
        &self,
        log: &[(
            TallyEvent,
            PlayerId,
            std::sync::Arc<crate::snapshot::Snapshot>,
        )],
        event: TallyEvent,
        players: &[PlayerId],
        filter: &Selector,
        stat: Option<StatKind>,
    ) -> Result<i64, ResolveError> {
        let mut scope = self.clone();
        scope
            .snapshots
            .extend(log.iter().map(|(_, _, shot)| &**shot));
        scope.as_was = true;
        let mut total = 0i64;
        for (kind, player, shot) in log {
            let reference = ObjectRef {
                id: shot.id,
                counter: shot.counter,
            };
            if *kind != event || !players.contains(player) {
                continue;
            }
            scope.cls3_judge_by(shot);
            if !scope.selects(filter, reference)? {
                continue;
            }
            total += match stat {
                None => 1,
                Some(stat) => scope
                    .seen(reference)
                    .and_then(|seen| Self::stat(&seen, stat))
                    .unwrap_or(0),
            };
        }
        Ok(total)
    }

    /// How many permanents the source devoured as it entered (CR 702.82), also once it has left (CR 608.2h).
    fn w7e_devoured(&self) -> i64 {
        let live = self
            .state
            .object(self.source.id)
            .filter(|held| held.counter() == self.source.counter)
            .and_then(GameObject::permanent);
        if let Some(permanent) = live {
            return i64::from(permanent.devoured());
        }
        let kept = self.state.r5522.r6500_devoured.iter();
        kept.filter(|(held, _)| *held == self.source)
            .map(|(_, shots)| i64::try_from(shots.len()).unwrap_or(i64::MAX))
            .sum()
    }

    /// The number the objects `of` names station with (CR 702.184a): each one's power, or its toughness while a rule says
    /// it stations using its toughness, as it is or as it last was.
    fn r6500_station_value(&self, of: &Ref) -> Result<i64, ResolveError> {
        Ok(self
            .objects(of)?
            .iter()
            .filter_map(|object| {
                let seen = self.seen(self.as_it_left(*object))?;
                let by_toughness =
                    crate::combat_quirks::r6500_stations_by_toughness(self.state, object.id);
                if by_toughness {
                    return Self::stat(&seen, StatKind::Toughness);
                }
                // "Stations Spacecraft as though his power were tripled."
                let times = crate::combat_quirks::r122_power_times(self.state, object.id);
                Self::stat(&seen, StatKind::Power).map(|power| power.saturating_mul(times))
            })
            .sum())
    }

    /// How many of the permanents the source devoured as it entered the filter matches, each as it last existed on the
    /// battlefield; zero once the source has left the battlefield.
    fn r6500_devoured_matching(&self, filter: &Selector) -> Result<i64, ResolveError> {
        let Some((_, shots)) = self
            .state
            .r5522
            .r6500_devoured
            .iter()
            .find(|(held, _)| *held == self.source)
        else {
            return Ok(0);
        };
        let mut scope = self.clone();
        scope.snapshots.extend(shots.iter());
        let mut count = 0i64;
        for shot in shots {
            let reference = ObjectRef {
                id: shot.id,
                counter: shot.counter,
            };
            if scope.selects(filter, reference)? {
                count += 1;
            }
        }
        Ok(count)
    }

    /// How many times the permanents `of` names have mutated (CR 702.140): as they are, or as they were when they left.
    fn mutations(&self, of: &Ref) -> Result<i64, ResolveError> {
        let mut total = 0i64;
        for named in self.refs(of)? {
            let Target::Object(object) = named else {
                continue;
            };
            let live = self
                .state
                .object(object.id)
                .filter(|held| held.counter() == object.counter);
            let count: u32 = match live {
                Some(held) => held.merged().map_or(0, crate::merged::Merged::mutations),
                None => self
                    .snapshot_of(object)
                    .and_then(|shot| shot.mutations)
                    .unwrap_or(0),
            };
            total += i64::from(count);
        }
        Ok(total)
    }

    #[allow(clippy::too_many_lines)]
    pub(super) fn seen(&self, reference: ObjectRef) -> Option<Seen<'a>> {
        let live = self.state.object(reference.id);
        let shot_first = self.as_was
            && self
                .snapshots
                .iter()
                .any(|s| s.id == reference.id && s.counter == reference.counter);
        if let Some(object) = live.filter(|o| o.counter() == reference.counter && !shot_first) {
            let tapped = object
                .permanent()
                .map(crate::object::PermanentState::tapped);
            let counters = object
                .permanent()
                .map_or(Counted::Card(&object.card_counters), Counted::Live);
            let suspected = object
                .permanent()
                .is_some_and(crate::object::PermanentState::suspected);
            if let Some(view) = self.layered {
                return Some(match view.get(object.id()) {
                    Some(held) => Seen {
                        owner: object.owner(),
                        controller: held.controller,
                        zone: object.zone(),
                        kind: object.kind(),
                        chars: Cow::Borrowed(&held.chars),
                        tapped,
                        card: Some(object),
                        keywords: Some(&held.keywords),
                        counters,
                        x: self.x_of(object),
                        suspected,
                        base_pt: Some(held.base_pt),
                        shot: None,
                    },
                    None => Seen {
                        owner: object.owner(),
                        controller: object.controller(),
                        zone: object.zone(),
                        kind: object.kind(),
                        chars: Cow::Owned(outside(self.state, object, Some(view))),
                        tapped,
                        card: Some(object),
                        keywords: None,
                        counters,
                        x: self.x_of(object),
                        suspected,
                        base_pt: None,
                        shot: None,
                    },
                });
            }
            let (mut chars, controller) = seen_as(self.state, reference.id)?;
            if let (Some((spell, _)), Some(as_spell)) = (self.casting, self.as_spell)
                && spell == object.id()
            {
                chars = Cow::Borrowed(as_spell);
            }
            // The spell being cast is on the stack with the X announced for it (CR 202.3e, 601.2f).
            let (zone, controller, x) = match self.casting {
                Some((spell, caster)) if spell == object.id() => {
                    let announced = self.cast_targets.as_ref().and_then(|cast| cast.choices.x);
                    let x = announced.unwrap_or_else(|| self.x_of(object));
                    (Zone::Stack, caster, x)
                }
                _ => (object.zone(), controller, self.x_of(object)),
            };
            return Some(Seen {
                owner: object.owner(),
                controller,
                zone,
                kind: object.kind(),
                chars,
                tapped,
                card: Some(object),
                keywords: None,
                counters,
                x,
                suspected,
                base_pt: self
                    .state
                    .layers()
                    .get(object.id())
                    .map(|held| held.base_pt),
                shot: None,
            });
        }
        let shot = self
            .snapshots
            .iter()
            .copied()
            .find(|s| s.id == reference.id && s.counter == reference.counter)?;
        // A token that ceased to exist is still read as the token it was, printed subtypes included (CR 608.2h).
        let live = self.state.source_object(reference.id);
        Some(Seen {
            owner: shot.owner,
            controller: shot.controller,
            zone: shot.zone,
            kind: live.map_or(ObjectKind::Card, GameObject::kind),
            chars: Cow::Borrowed(&shot.characteristics),
            tapped: (shot.zone == Zone::Battlefield).then_some(shot.tapped),
            card: live,
            keywords: Some(shot.keywords.as_slice()),
            counters: Counted::Shot(&shot.counters),
            x: if shot.zone == Zone::Stack {
                shot.x.unwrap_or(0)
            } else {
                0
            },
            suspected: shot.suspected,
            base_pt: None,
            shot: Some(shot),
        })
    }

    /// The X of `object` as this scope judges it: that of a spell on the stack, or the one a card is tried with.
    fn x_of(&self, object: &GameObject) -> u32 {
        match self.cast_x {
            Some((card, x)) if card == object.id() => x,
            _ => stacked_x(object),
        }
    }

    /// Whether the permanent `object`, which the layers have made `held` so far, satisfies every predicate of the
    /// selector: the way a static ability tests what it affects.
    pub(crate) fn selects_with(
        &self,
        selector: &Selector,
        object: &GameObject,
        held: &Held,
    ) -> Result<bool, ResolveError> {
        let seen = Seen {
            owner: object.owner(),
            controller: held.controller,
            zone: object.zone(),
            kind: object.kind(),
            chars: Cow::Borrowed(&held.chars),
            tapped: object
                .permanent()
                .map(crate::object::PermanentState::tapped),
            card: Some(object),
            keywords: Some(&held.keywords),
            counters: object
                .permanent()
                .map_or(Counted::Card(&object.card_counters), Counted::Live),
            x: self.x_of(object),
            suspected: object
                .permanent()
                .is_some_and(crate::object::PermanentState::suspected),
            base_pt: Some(held.base_pt),
            shot: None,
        };
        for pred in &selector.0 {
            if !self.pred(pred, object.reference(), &seen)? {
                return Ok(false);
            }
        }
        Ok(true)
    }

    /// The name under which the targets of the specification `index` of the running effect that were legal as the
    /// resolution began are kept, which a step that puts them onto the battlefield binds again to the permanents.
    pub(crate) fn legal_name(&self, index: usize) -> String {
        format!("{W7D_LEGAL}{}", self.target_base + index)
    }

    /// The targets chosen for the specification `index` of the running effect that still count: a legal one, or one an earlier step of this
    /// resolution moved away, whose last known information the later steps read (CR 608.2h). Any other illegal one is
    /// ignored (CR 608.2b).
    fn chosen(&self, index: usize) -> Vec<Target> {
        let index = self.target_base + index;
        let Some(at_start) = self.bindings.get(&format!("{W7D_LEGAL}{index}")) else {
            return self.w7d_legal_now(index);
        };
        self.mp5_still_named(at_start)
    }

    /// `targets` with several players among them in turn order from the active player, whatever order they were chosen in:
    /// so they act, draw and discard (CR 101.4, 121.2c).
    fn players_in_turn(&self, mut targets: Vec<Target>) -> Vec<Target> {
        let player = |target: &Target| target.player();
        if targets.len() > 1 && targets.iter().all(|target| player(target).is_some()) {
            let order = crate::stack::apnap_order(self.state);
            targets.sort_by_key(|target| {
                player(target).and_then(|player| order.iter().position(|seat| *seat == player))
            });
        }
        targets
    }

    /// Those of the targets recorded as the resolution began that still count: one that did not move, or that an earlier
    /// step moved away.
    fn mp5_still_named(&self, at_start: &[Target]) -> Vec<Target> {
        at_start
            .iter()
            .copied()
            .filter(|target| self.departed(*target) || self.w7d_unmoved(*target))
            .collect()
    }

    /// Whether the target is still the object it was (it has not changed zones), or is a player.
    fn w7d_unmoved(&self, target: Target) -> bool {
        target.object().is_none_or(|object| {
            self.state
                .object(object.id)
                .is_some_and(|now| now.reference() == object)
        })
    }

    /// The target of the spell or ability that set up this delayed trigger which `named` stands for, when it has left since
    /// and is known as it was: it is no target of the trigger, so it still does what the trigger says (CR 603.7c, 608.2h).
    pub(crate) fn clp_carried_target(&self, named: &Ref) -> Option<ObjectRef> {
        let Ref::Target(index) = named else {
            return None;
        };
        let index = self.target_base + usize::from(*index);
        if self.specs.get(index).is_some() {
            return None;
        }
        let kept = self.bindings.get(&format!("{W7D_LEGAL}{index}"));
        let chosen = kept.or_else(|| self.choices.targets.get(index));
        let chosen = chosen?.first()?.object()?;
        self.snapshot_of(chosen).map(|_| chosen)
    }

    /// The bound names that record, for each specification, its targets that are legal now; none unless `starting`,
    /// and none already recorded: a first step that runs again (an amass that made its Army) keeps the first record.
    pub(crate) fn w7d_legal_at_start(&self, starting: bool) -> Vec<(String, Vec<Target>)> {
        if !starting {
            return Vec::new();
        }
        // An overloaded spell affects one group all the way through ("each artifact that became a creature this way").
        if self.choices.way == Some(CastWay::Overload) {
            return (0..self.specs.len())
                .map(|index| (index, format!("{W7D_LEGAL}{index}")))
                .filter(|(_, name)| !self.bindings.contains_key(name))
                .filter_map(|(index, name)| Some((name, self.mp5_each_now(index).ok()?)))
                .collect();
        }
        (0..self.choices.targets.len())
            .map(|index| (index, format!("{W7D_LEGAL}{index}")))
            .filter(|(_, name)| !self.bindings.contains_key(name))
            .map(|(index, name)| (name, self.w7d_legal_now(index)))
            .collect()
    }

    /// The targets chosen for the specification `index` (counted from the first) that are legal now, or that an earlier
    /// step of this resolution moved away.
    fn w7d_legal_now(&self, index: usize) -> Vec<Target> {
        // While targets are announced there are no specifications to recheck: a filter that reads an earlier target
        // reads it as chosen (CR 601.2c).
        if self.specs.is_empty() {
            return self.choices.targets.get(index).cloned().unwrap_or_default();
        }
        let (Some(set), Some(legal)) = (self.choices.targets.get(index), self.legal_for(index))
        else {
            return Vec::new();
        };
        set.iter()
            .copied()
            .filter(|target| legal.contains(target) || self.departed(*target))
            .collect()
    }

    /// What the objects the target `index` of the running effect may be match; `None` for a target that is no object.
    pub(crate) fn target_selector(&self, index: usize) -> Option<&Selector> {
        let mut what = &self.specs.get(self.target_base + index)?.what;
        while let Targetable::Together { what: inner, .. }
        | Targetable::Another { what: inner, .. }
        | Targetable::ChosenBy { what: inner, .. }
        | Targetable::R112OpponentChooses(inner)
        | Targetable::AtRandom(inner) = what
        {
            what = inner;
        }
        match what {
            Targetable::Object(selector) => Some(selector),
            _ => None,
        }
    }

    /// What an overloaded spell reads instead of the target `index`: each object or player that specification could
    /// target ("each" for "target", CR 702.96a), whatever protects it. The first step fixes them for the later ones.
    fn each_target(&self, index: usize) -> Result<Vec<Target>, ResolveError> {
        let index = self.target_base + index;
        self.bindings
            .get(&format!("{W7D_LEGAL}{index}"))
            .map_or_else(
                || self.mp5_each_now(index),
                |at_start| Ok(self.mp5_still_named(at_start)),
            )
    }

    /// Each object or player the target specification `index` (counted from the first) could target now.
    fn mp5_each_now(&self, index: usize) -> Result<Vec<Target>, ResolveError> {
        let Some(spec) = self.specs.get(index) else {
            return Ok(Vec::new());
        };
        let mut what = &spec.what;
        while let Targetable::Together { what: inner, .. }
        | Targetable::Another { what: inner, .. }
        | Targetable::ChosenBy { what: inner, .. }
        | Targetable::R112OpponentChooses(inner)
        | Targetable::AtRandom(inner) = what
        {
            what = inner;
        }
        match what {
            Targetable::Object(selector) => self.refs(&Ref::Each(selector.clone())),
            Targetable::PerPlayer { players, what } => self.refs(&Ref::Each(
                Targetable::c10_dice_per_player_objects(players, what),
            )),
            Targetable::Player => self.refs(&Ref::EachPlayer),
            Targetable::Opponent => self.refs(&Ref::Opponents),
            Targetable::PlayerAmong(among) | Targetable::Clread23AsChosen(among) => {
                self.refs(among)
            }
            Targetable::Together { .. }
            | Targetable::Another { .. }
            | Targetable::ChosenBy { .. }
            | Targetable::R112OpponentChooses(_)
            | Targetable::AtRandom(_) => {
                Err(ResolveError::Unsupported("overload of a nested target"))
            }
            Targetable::AnyTarget | Targetable::Either(_) => Err(ResolveError::Unsupported(
                "overload of a target that is not an object or a player",
            )),
        }
    }

    /// Whether an earlier step of this resolution moved the target away.
    fn departed(&self, target: Target) -> bool {
        target
            .object()
            .is_some_and(|object| self.departed.iter().any(|shot| shot.reference() == object))
    }

    /// The legal choices now for the target specification at `index` of the announced ones, or none without one.
    fn legal_for(&self, index: usize) -> Option<Vec<Target>> {
        let spec = self.specs.get(index)?;
        let mut legal = legal_from(
            self.state,
            &clj3_without_departed(self.state, &clread23_rechecked(spec), self.earlier(index)),
            self.source,
            &self.snapshots,
            self.controller,
            self.cause,
            Some(self.x_value()),
            self.choices.modes_chooser(),
            self.earlier(index),
            self.r118_by,
        );
        let broken = self.ce6_set_broken(index);
        if !broken.is_empty() {
            legal.retain(|target| !broken.contains(target));
        }
        if let Targetable::PerPlayer { .. } = spec.what
            && let Some(on_stack) = self.own_run().and_then(|run| self.state.object(run.object))
        {
            legal.retain(|target| !crate::rf1a_aimed::passed_on(self.state, on_stack, *target));
        }
        Some(legal)
    }

    /// The targets chosen before the specification `index` within its mode, which a filter of it reads as
    /// `Target(0)` onwards.
    fn earlier(&self, index: usize) -> &[Vec<Target>] {
        let targets = &self.choices.targets;
        let end = index.min(targets.len());
        let base = self.spec_bases.get(index).copied().unwrap_or(0).min(end);
        &targets[base..end]
    }

    /// Whether each chosen target is legal now, in the shape of `Choices::targets`; a target of no announced
    /// specification is legal while it is the object it was (CR 400.7) or a player still in the game.
    pub(crate) fn targets_legal(&self) -> Vec<Vec<bool>> {
        let state = self.state;
        let mut out = Vec::with_capacity(self.choices.targets.len());
        for (index, set) in self.choices.targets.iter().enumerate() {
            let legal = self.legal_for(index);
            out.push(
                set.iter()
                    .map(|target| match &legal {
                        Some(legal) => legal.contains(target),
                        None => still_there(state, *target),
                    })
                    .collect(),
            );
        }
        out
    }

    /// CR 608.2b: whether targets were chosen and every one of them is illegal now, so the spell or ability does nothing.
    pub(crate) fn all_targets_illegal(&self) -> bool {
        let mut any = false;
        for (index, set) in self.choices.targets.iter().enumerate() {
            let Some(legal) = self.legal_for(index) else {
                continue;
            };
            for target in set {
                any = true;
                if legal.contains(target) {
                    return false;
                }
            }
        }
        any
    }

    /// The objects and players the sources named by `on` remember in `slot`.
    fn remembered(&self, on: &Ref, slot: &str) -> Result<Vec<Target>, ResolveError> {
        let mut held = Vec::new();
        for source in self.objects(on)? {
            let objects = if slot == mtg_cards::refs::EXILED_SLOT {
                crate::ce6_linked::exiled(self.state, source, self.ce6_origin(source).as_ref())
            } else {
                crate::memory::recall(self.state, source, slot)
            };
            let objects_none = objects.is_empty();
            held.extend(objects.into_iter().map(Target::Object));
            let players = crate::memory::recall_players(self.state, source, slot);
            if objects_none && players.is_empty() {
                held.extend(self.cle6_to_remember(source, slot));
            }
            held.extend(players.into_iter().map(Target::Player));
        }
        Ok(held)
    }

    /// The player an ability of `source` still on the stack will have it remember in `slot`, the target chosen for it:
    /// "that player" of a leaves trigger names them already (CR 607.2, rulings of Laquatus's Champion).
    fn cle6_to_remember(&self, source: ObjectRef, slot: &str) -> Vec<Target> {
        let waits = |id: &ObjectId| {
            let object = self.state.object(*id)?;
            let sheet = object.ability()?;
            // The ability that is resolving has yet to say what it remembers.
            if sheet.source() != source
                || self.state.resolving().is_some_and(|now| now.object == *id)
            {
                return None;
            }
            let index = sheet
                .rules
                .effects()
                .iter()
                .find_map(|effect| match effect {
                    mtg_cards::effect::Effect::Remember {
                        what: Ref::Target(index),
                        slot: kept,
                        per: None,
                        ce7_on: None,
                    } if kept == slot => Some(usize::from(*index)),
                    _ => None,
                })?;
            object.choices().targets.get(index)?.first().copied()
        };
        let mut waiting = self.state.stack().iter().rev().filter_map(waits);
        waiting
            .find(|target| matches!(target, Target::Player(player) if self.state.is_alive(*player)))
            .into_iter()
            .collect()
    }

    /// The cards the delve of the source's spell exiled that are still those objects in exile (CR 702.66, 607.2a).
    fn r5511_delved(&self) -> Vec<Target> {
        let delved = self
            .state
            .object(self.source.id)
            .filter(|object| object.counter() == self.source.counter)
            .map_or_else(
                || crate::memory::rul4_delved(self.state, self.source),
                |object| object.delved().to_vec(),
            );
        delved
            .into_iter()
            .filter(|card| {
                self.state.object(card.id).is_some_and(|object| {
                    object.counter() == card.counter && object.zone() == crate::zones::Zone::Exile
                })
            })
            .map(Target::Object)
            .collect()
    }

    /// The cards exiled to pay the craft cost that put the source onto the battlefield, while they are still in exile
    /// (CR 702.167c).
    fn r6702_crafted_with(&self) -> Vec<Target> {
        self.state
            .object(self.source.id)
            .filter(|object| object.counter() == self.source.counter)
            .and_then(|object| object.permanent.as_ref())
            .map(|permanent| permanent.r6702_crafted.clone())
            .or_else(|| self.came_by().map(|kept| kept.crafted.clone()))
            .unwrap_or_default()
            .into_iter()
            .filter(|card| {
                self.state.object(card.id).is_some_and(|object| {
                    object.counter() == card.counter && object.zone() == crate::zones::Zone::Exile
                })
            })
            .map(Target::Object)
            .collect()
    }

    /// The card each object `on` names exiled last among those `filter` selects, while it is still in exile.
    fn r5511_last_exiled(&self, on: &Ref, filter: &Selector) -> Result<Vec<Target>, ResolveError> {
        let mut found = Vec::new();
        for source in self.objects(on)? {
            let exiled =
                crate::ce6_linked::exiled(self.state, source, self.ce6_origin(source).as_ref());
            for object in exiled.into_iter().rev() {
                let in_exile = self
                    .state
                    .object(object.id)
                    .is_some_and(|card| card.zone() == crate::zones::Zone::Exile);
                if in_exile && self.selects(filter, object)? {
                    found.push(Target::Object(object));
                    break;
                }
            }
        }
        Ok(found)
    }

    /// The cards a source keeps of those it exiled: the last of a kind, or the top of its face-down pile.
    fn r406_kept(&self, reference: &Ref) -> Result<Vec<Target>, ResolveError> {
        match reference {
            Ref::LastExiledWith { on, filter } => self.r5511_last_exiled(on, filter),
            Ref::R406PileTop { on } => self.r406_pile_top(on),
            _ => Ok(Vec::new()),
        }
    }

    /// The top card of the face-down pile each source keeps (`PileFate::R406Kept`): the first card of it, in its
    /// shuffled order, that is still the card in exile it became.
    fn r406_pile_top(&self, on: &Ref) -> Result<Vec<Target>, ResolveError> {
        let mut found = Vec::new();
        for source in self.objects(on)? {
            let top = crate::memory::recall(self.state, source, crate::memory::R406_PILE_SLOT)
                .into_iter()
                .find(|card| {
                    self.state
                        .object(card.id)
                        .is_some_and(|object| object.zone() == crate::zones::Zone::Exile)
                });
            found.extend(top.map(Target::Object));
        }
        Ok(found)
    }

    /// The player of a seat fixed by an effect, while still in the game.
    /// The one player the inner reference names now (the reference not fixed yet); nobody for none or several.
    fn r6112_fixed_player(&self, inner: &Ref) -> Result<Vec<Target>, ResolveError> {
        Ok(match self.refs(inner)?.as_slice() {
            [player @ Target::Player(_)] => vec![*player],
            _ => Vec::new(),
        })
    }

    fn r110_seat(&self, seat: u8) -> Vec<Target> {
        let player = PlayerId::from_index(usize::from(seat));
        if self.state.is_alive(player) {
            vec![Target::Player(player)]
        } else {
            Vec::new()
        }
    }

    /// The object an effect applies to, marking that it was read; an error where there is none.
    fn affected_ref(&self) -> Result<Vec<Target>, ResolveError> {
        let (object, read) = self
            .affected
            .ok_or_else(|| ResolveError::Invalid("there is no affected object here".into()))?;
        read.set(true);
        Ok(vec![Target::Object(object)])
    }

    /// The players and objects a reference names, in the order the rules process them.
    #[allow(clippy::too_many_lines)] // one arm for every reference
    pub fn refs(&self, reference: &Ref) -> Result<Vec<Target>, ResolveError> {
        let state = self.state;
        Ok(match reference {
            Ref::You => vec![Target::Player(self.controller)],
            Ref::R110Seat(seat) => self.r110_seat(*seat),
            Ref::R6112FixedPlayer(inner) => self.r6112_fixed_player(inner)?,
            Ref::R111LastDamagedYou(by) => self.r111_last_damaged_you(by)?,
            Ref::R111BlockedController { of, by } => self.r111_blocked_controller(of, by)?,
            Ref::R111Object(id) => crate::r111_triggering::r111_object(state, *id),
            Ref::R6072Source { id, counter } => vec![Target::Object(ObjectRef {
                id: *id,
                counter: *counter,
            })],
            // Written in as the token was made (`cle_maker`); no object made what is read anywhere else.
            Ref::CleMaker => Vec::new(),
            Ref::Opponents | Ref::Teammates | Ref::YourTeam | Ref::OtherPlayers => {
                self.r4710_side(reference)
            }
            Ref::EachPlayer | Ref::R6501PlayersFromYou => self.r6501_turn_order(reference),
            Ref::This => vec![self.rk2_itself()],
            Ref::Affected => self.affected_ref()?,
            // Nobody outside the candidates of a choice made by each player.
            Ref::Chooser => self.chooser.get().map(Target::Player).into_iter().collect(),
            Ref::Asker => vec![Target::Player(self.asker.unwrap_or(self.controller))],
            Ref::ModesChooser => self.modes_chooser_ref(),
            Ref::Candidate => {
                let object = self.candidate.get().ok_or_else(|| {
                    ResolveError::Invalid("there is no candidate object here".into())
                })?;
                vec![Target::Object(object)]
            }
            Ref::Target(index) if self.choices.way == Some(CastWay::Overload) => {
                self.each_target(usize::from(*index))?
            }
            Ref::Target(index) => self.players_in_turn(self.chosen(usize::from(*index))),
            Ref::Triggering => match (self.r603_parties(), self.carried_triggering()) {
                // "That creature" of a becomes-the-target event is the object that became the target alone.
                (Some(parties), _) => parties[..1].to_vec(),
                (None, Some(carried)) => carried.clone(),
                (None, None) => self
                    .cause
                    .map(|cause| crate::r111_triggering::r111_subjects(state, cause))
                    .ok_or_else(|| ResolveError::Invalid("there is no triggering event".into()))?,
            },
            Ref::TriggeringFirst => self
                .cause
                .map(|cause| cause.subjects.first().copied().into_iter().collect())
                .ok_or_else(|| ResolveError::Invalid("there is no triggering event".into()))?,
            Ref::TriggeringPlayer => self.triggering_players()?,
            Ref::Dealer => self.dealer(),
            Ref::DealerPlayer => self.rf1a_dealer_players(),
            Ref::Against => self.against(),
            Ref::Attached => self.host().map(Target::Object).into_iter().collect(),
            Ref::AttachedPlayer => self.host_player().map(Target::Player).into_iter().collect(),
            Ref::Granter => self
                .granter_player
                .map(Target::Player)
                .map_or_else(|| self.granter_on_battlefield(), |player| vec![player]),
            Ref::Monarch => state.monarch().map(Target::Player).into_iter().collect(),
            Ref::Spotlit => crate::spotlight::focus(state, self.controller)
                .map(Target::Player)
                .into_iter()
                .collect(),
            Ref::Promised => self.promised().map(Target::Player).into_iter().collect(),
            Ref::Chosen => self.r4700_chosen_targets(false)?,
            Ref::R4700OtherChosen => self.r4700_chosen_targets(true)?,
            Ref::R115Causer => self.r115_causer(),
            Ref::Defending => self.defending().into_iter().map(Target::Player).collect(),
            Ref::Attacked => self
                .attacked_opponents(false)
                .into_iter()
                .map(Target::Player)
                .collect(),
            Ref::Ce6Attacking => self.ce6_attacking().map(Target::Player).collect(),
            Ref::R6601HighestRollers => self.r6601_highest_rollers(),
            Ref::AttackedThisTurn => self
                .r5523_attacked_this_turn(false)
                .into_iter()
                .map(Target::Player)
                .collect(),
            Ref::MostLife => self.most_life().into_iter().map(Target::Player).collect(),
            Ref::ActivePlayer => self
                .whose_step()
                .or_else(|| state.active_player())
                .map(Target::Player)
                .into_iter()
                .collect(),
            // Validation proves a name is bound by an earlier step; only a declined or skipped branch leaves it unset.
            Ref::Bound(name) => self.bindings.get(name).cloned().unwrap_or_default(),
            Ref::Paid => self.paid(),
            Ref::Convoked => self.convoked(),
            Ref::Ce6GotCounters { counter } => self.ce6_got_counters(counter.as_ref())?,
            Ref::Delved => self.r5511_delved(),
            Ref::R114ChosenObject => self.r114_chosen_object(),
            Ref::R6702CraftedWith => self.r6702_crafted_with(),
            Ref::Remembered { on, slot } => self.remembered(on, slot)?,
            Ref::LastExiledWith { .. } | Ref::R406PileTop { .. } => self.r406_kept(reference)?,
            Ref::Arrived { of, zone } => self.arrived(of, *zone)?,
            Ref::Departed(of) => self.departed_of(of)?,
            Ref::SourceOf(of) => self.r302b_sources(of)?,
            Ref::PlayersWhere { who, test } => self.players_where(who, test)?,
            Ref::Seated { of, side, opponent } => self.r376_seated(of, *side, *opponent)?,
            Ref::R6602FromYou => self.r6602_from_you(),
            Ref::ControllerOf(inner) => match self.attacking_player(inner) {
                Some(player) => vec![Target::Player(player)],
                None => self.seats_of(inner, |seen| seen.controller)?,
            },
            Ref::OpponentsOf(inner) => self.r5523_opponents_of(inner)?,
            Ref::OwnerOf(inner) => self.seats_of(inner, |seen| seen.owner)?,
            Ref::OrController(inner) => self.players_or_controllers(inner)?,
            Ref::Each(selector) => {
                let mut found = self.matching(selector)?;
                if ce6_face_down_exile::rul6_by_characteristics(selector) {
                    self.ce6_keep_hidden_apart(selector, &mut found)?;
                }
                found.into_iter().map(Target::Object).collect()
            }
            Ref::Union(parts) => self.union_refs(parts)?,
        })
    }

    /// The source of the ability: the permanent it became when an earlier step put it onto the battlefield.
    pub(super) fn rk2_itself(&self) -> Target {
        self.bindings
            .get(crate::resolve::RK2_ITSELF)
            .and_then(|kept| kept.first().copied())
            .unwrap_or(Target::Object(self.source))
    }

    /// The player who chose the modes (`Ref::ModesChooser`), the controller when nobody else did; nobody once out of the game.
    fn modes_chooser_ref(&self) -> Vec<Target> {
        let chooser = self.choices.modes_chooser().unwrap_or(self.controller);
        self.state
            .player(chooser)
            .filter(|player| player.is_in_game())
            .map(|_| Target::Player(chooser))
            .into_iter()
            .collect()
    }

    /// The players among the subjects of the triggering event, else who controlled its objects as it happened
    /// (`Ref::TriggeringPlayer`).
    fn triggering_players(&self) -> Result<Vec<Target>, ResolveError> {
        let own: Vec<Target> = self
            .cause
            .map(|cause| {
                (cause.subjects.iter())
                    .filter(|subject| matches!(subject, Target::Player(_)))
                    .copied()
                    .collect()
            })
            .ok_or_else(|| ResolveError::Invalid("there is no triggering event".into()))?;
        if !own.is_empty() {
            return Ok(own);
        }
        if let Some(carried) = self.bindings.get(crate::resolve::CARRIED_PLAYER) {
            return Ok(carried.clone());
        }
        // "Whenever a creature an opponent controls enters, that player ...": who controlled it then, whoever does now.
        let mut then: Vec<Target> = Vec::new();
        if let Some(cause) = self.cause {
            for shot in &cause.snapshots {
                let about = Target::Object(ObjectRef {
                    id: shot.id,
                    counter: shot.counter,
                });
                let player = Target::Player(shot.controller);
                if cause.subjects.contains(&about) && !then.contains(&player) {
                    then.push(player);
                }
            }
        }
        Ok(then)
    }

    /// Every player and object any of the references names, each once, in the order the references give them.
    fn union_refs(&self, parts: &[Ref]) -> Result<Vec<Target>, ResolveError> {
        let mut named = Vec::new();
        for part in parts {
            for found in self.refs(part)? {
                if !named.contains(&found) {
                    named.push(found);
                }
            }
        }
        Ok(named)
    }

    /// The object that dealt the damage or blocked, when the cause names one.
    fn dealer(&self) -> Vec<Target> {
        let Some(cause) = self.cause else {
            return Vec::new();
        };
        match cause.source {
            Some(source) => vec![Target::Object(source)],
            None => cause.dealers.iter().copied().map(Target::Object).collect(),
        }
    }

    /// Who controlled the objects the cause names as its doers when the event happened, each player once.
    fn rf1a_dealer_players(&self) -> Vec<Target> {
        let mut found = Vec::new();
        for dealer in self.dealer().into_iter().filter_map(Target::object) {
            let then = self
                .cause
                .iter()
                .flat_map(|cause| &cause.snapshots)
                .find(|shot| shot.id == dealer.id && shot.counter == dealer.counter)
                .map(|shot| shot.controller)
                .or_else(|| controller_of(self.state, dealer.id));
            let player = then.map(Target::Player);
            found.extend(player.filter(|player| !found.contains(player)));
        }
        found
    }

    /// What the attacker attacks or the blocker blocks, when the cause names it.
    fn against(&self) -> Vec<Target> {
        self.cause
            .and_then(|cause| cause.against)
            .into_iter()
            .collect()
    }

    /// Every player still in the game in turn order starting with the controller (`Ref::R6602FromYou`).
    fn r6602_from_you(&self) -> Vec<Target> {
        self.state
            .turn_order_from(self.controller)
            .into_iter()
            .map(Target::Player)
            .collect()
    }

    /// Every player in turn order: from the active player, or from the controller for "starting with you".
    fn r6501_turn_order(&self, reference: &Ref) -> Vec<Target> {
        let start = if *reference == Ref::R6501PlayersFromYou {
            self.controller
        } else {
            self.state.turn().active()
        };
        self.state
            .turn_order_from(start)
            .into_iter()
            .map(Target::Player)
            .collect()
    }

    /// The controller's opponents, their teammates, their team, or everybody else, still in the game in turn order.
    fn r4710_side(&self, reference: &Ref) -> Vec<Target> {
        let players = match reference {
            Ref::Teammates => self.state.r4710_teammates_of(self.controller),
            Ref::YourTeam => self.state.mp4_team_of(self.controller),
            Ref::OtherPlayers => self.state.others_than(self.controller),
            _ => self.state.opponents_of(self.controller),
        };
        players.into_iter().map(Target::Player).collect()
    }

    /// The objects the cost picked, in the order of its parts: one the cost took out of its zone is theobject it was
    /// (`Choices.cost_shots` holds how it was), any other the object it is now. A copy of a spell paid nothing and names
    /// what the original's cost took.
    pub(crate) fn paid(&self) -> Vec<Target> {
        let shots = self.choices.cost_shots();
        let named = |id: ObjectId| {
            shots
                .iter()
                .find(|shot| shot.id == id)
                .map(|shot| ObjectRef {
                    id,
                    counter: shot.counter,
                })
                .or_else(|| self.state.object(id).map(GameObject::reference))
        };
        let picked: Vec<ObjectId> = self
            .choices
            .cost_picks()
            .iter()
            .flatten()
            .copied()
            .collect();
        // The ability's own cost took nothing: what a payment among its steps took ("If you do").
        if picked.is_empty()
            && shots.is_empty()
            && let Some(took) = self.bindings.get(r5520_atoms::R5520_PAID)
        {
            return took.clone();
        }
        // A copy names what left its zone by the shots alone (`Choices::forget_cost_picks`).
        let left: Vec<ObjectRef> = shots
            .iter()
            .filter(|shot| !picked.contains(&shot.id))
            .map(|shot| ObjectRef {
                id: shot.id,
                counter: shot.counter,
            })
            .collect();
        let mut refs: Vec<ObjectRef> = picked.into_iter().filter_map(named).collect();
        refs.extend(left);
        refs.into_iter().map(Target::Object).collect()
    }

    /// The creatures that convoked the spell: what the spell recorded, else what the permanent its source is remembers while
    /// it is still the object named, else its last-known information (CR 702.51). A creature that has changed zones since
    /// is another object, which an effect on it finds gone.
    fn convoked(&self) -> Vec<Target> {
        let convoked = if self.choices.convoked().is_empty() {
            self.state
                .object(self.source.id)
                .filter(|object| object.counter() == self.source.counter)
                .map(|object| object.convoked().to_vec())
                .filter(|convoked| !convoked.is_empty())
                .or_else(|| {
                    self.snapshot_of(self.source)
                        .map(|shot| shot.convoked.clone())
                })
                .unwrap_or_default()
        } else {
            self.choices.convoked().to_vec()
        };
        convoked.into_iter().map(Target::Object).collect()
    }

    /// The player the attacking creature of the event, else the source, attacks or attacked when it left combat;
    /// for a source that is not attacking, the defending players of the combat (CR 506.2). A static ability that changes
    /// attacking creatures reads the player each of them attacks (CR 508.5a).
    fn defending(&self) -> Vec<PlayerId> {
        if let Some((object, read)) = self.affected {
            read.set(true);
            if let Some(player) = self.defending_of(object.id) {
                return vec![player];
            }
        }
        let attacker = self
            .cause
            .and_then(|cause| cause.subjects.iter().find_map(|subject| subject.object()))
            .map_or(self.source.id, |object| object.id);
        match self.defending_of(attacker) {
            Some(player) => vec![player],
            None => self.combat_defending(),
        }
    }

    /// The defending players of the combat phase in progress: every player but the active one (CR 506.2, 802.2);
    /// nobody outside a combat phase.
    fn combat_defending(&self) -> Vec<PlayerId> {
        if !self.in_combat() {
            return Vec::new();
        }
        let active = self.state.turn().active();
        self.state
            .turn_order_from(active)
            .into_iter()
            .filter(|player| self.state.is_opponent(active, *player))
            .collect()
    }

    /// The player the creature attacks, or planeswalker's controller, as the attacker (or one that has left combat) is.
    pub(crate) fn defending_of(&self, attacker: ObjectId) -> Option<PlayerId> {
        let combat = self.state.combat();
        let target = combat
            .attackers()
            .iter()
            .find(|attacking| attacking.object() == attacker)
            .map(crate::combat::Attacker::target)
            .or_else(|| combat.left_attacking(attacker))?;
        crate::combat::defending_player(self.state, target)
    }

    /// The players the controller's creatures are attacking now, in turn order (`Ref::Ce6Attacking`).
    fn ce6_attacking(&self) -> impl Iterator<Item = PlayerId> {
        let state = self.state;
        let mine = self.controller;
        state
            .turn_order_from(state.turn().active())
            .into_iter()
            .filter(move |player| {
                state.combat().attackers().iter().any(|attacker| {
                    attacker.target().player() == Some(*player)
                        && controller_of(state, attacker.object()) == Some(mine)
                })
            })
    }

    /// The players with the most life among those still in the game.
    fn most_life(&self) -> Vec<PlayerId> {
        let life = |player: PlayerId| self.state.player(player).map(crate::player::Player::life);
        let alive: Vec<PlayerId> = self.state.alive_players().collect();
        let most = alive.iter().filter_map(|player| life(*player)).max();
        alive
            .into_iter()
            .filter(|player| life(*player) == most)
            .collect()
    }

    fn seats_of(
        &self,
        inner: &Ref,
        seat: impl Fn(&Seen<'_>) -> PlayerId,
    ) -> Result<Vec<Target>, ResolveError> {
        let mut seats = Vec::new();
        for object in self.objects(inner)? {
            if let Some(seen) = self.seen(object) {
                let player = Target::Player(seat(&seen));
                if !seats.contains(&player) {
                    seats.push(player);
                }
            }
        }
        Ok(seats)
    }

    /// The player who attacked, when `inner` is what a player attacked with together ("whenever a player attacks, the
    /// attacking player draws a card"): whoever controlled those creatures as they were declared, also once one of them
    /// has changed sides (CR 506.2). The controller of a creature that attacks is read as it is.
    fn attacking_player(&self, inner: &Ref) -> Option<PlayerId> {
        if *inner != Ref::Triggering {
            return None;
        }
        let run = self.own_run()?;
        let rules = self.state.object(run.object)?.ability()?.rules();
        let Ability::Triggered { when, .. } = rules else {
            return None;
        };
        matches!(
            when,
            TriggerPattern::GroupAttacks { .. }
                | TriggerPattern::GroupAttacksAt { .. }
                | TriggerPattern::Clread17GroupAttacksWalker { .. }
        )
        .then(|| self.cause?.snapshots.first().map(|shot| shot.controller))
        .flatten()
    }

    /// What the source is attached to: its host now, or, once the source has left (an Aura sacrificed to pay for its
    /// ability), the host its last known information names while that is still the same permanent (CR 112.7a, 400.7).
    pub(crate) fn host(&self) -> Option<ObjectRef> {
        if self.host_then.is_some() {
            return self.host_then;
        }
        let state = self.state;
        if let Some(host) = state.host_of(self.source.id) {
            return state.object(host).map(GameObject::reference);
        }
        let gone = state
            .object(self.source.id)
            .is_none_or(|object| object.counter() != self.source.counter);
        // An earlier step moved the host away: "exile enchanted creature and all Auras attached to it" (CR 608.2h).
        if !gone
            && let Some(left) =
                (self.departed.iter().rev()).find(|shot| shot.attachments.contains(&self.source.id))
        {
            return Some(left.reference());
        }
        let host = (self.snapshots.iter())
            .filter(|shot| gone && shot.reference() == self.source)
            .find_map(|shot| shot.host)?;
        let there = state.object(host.id).is_some_and(|object| {
            object.counter() == host.counter && object.zone() == Zone::Battlefield
        });
        // A host that left with it is read as it last existed.
        (there || self.snapshot_of(host).is_some()).then_some(host)
    }

    /// The player the source is attached to: now, or, once the source has left, as its last known information names them
    /// while they are in the game (CR 113.7a, 608.2h).
    pub(crate) fn host_player(&self) -> Option<PlayerId> {
        let state = self.state;
        if let Some(player) = state.player_host_of(self.source.id) {
            return Some(player);
        }
        let gone = state
            .object(self.source.id)
            .is_none_or(|object| object.counter() != self.source.counter);
        (self.snapshots.iter())
            .filter(|shot| gone && shot.reference() == self.source)
            .find_map(|shot| shot.host_player)
            .filter(|player| state.is_alive(*player))
    }

    /// The permanent whose static ability gave the running ability, while it is on the battlefield, or the spell that gave
    /// it while it is on the stack ("As long as Torrent of Lava is on the stack, each creature has ...").
    fn granter_on_battlefield(&self) -> Vec<Target> {
        self.granter
            .and_then(|id| self.state.object(id))
            .filter(|object| matches!(object.zone(), Zone::Battlefield | Zone::Stack))
            .map(|object| Target::Object(object.reference()))
            .into_iter()
            .collect()
    }

    /// Whether `reference` is the permanent that gave the running ability, as it was before it left the battlefield:
    /// "each other Aura attached to it" leaves it out of what was attached to a creature that died.
    fn was_the_granter(&self, reference: ObjectRef) -> bool {
        self.granter == Some(reference.id)
            && self.granter_player.is_none()
            && (self.state.object(reference.id))
                .is_none_or(|now| now.counter() != reference.counter)
    }

    /// The players `inner` names, and the controllers of the objects it names.
    fn players_or_controllers(&self, inner: &Ref) -> Result<Vec<Target>, ResolveError> {
        let mut seats = Vec::new();
        for named in self.refs(inner)? {
            let player = match named {
                Target::Player(player) => Some(player),
                Target::Object(object) => self.seen(object).map(|seen| seen.controller),
            };
            if let Some(player) = player.map(Target::Player)
                && !seats.contains(&player)
            {
                seats.push(player);
            }
        }
        Ok(seats)
    }

    /// The players a reference names (objects among them are ignored).
    pub fn players(&self, reference: &Ref) -> Result<Vec<PlayerId>, ResolveError> {
        if let (Ref::Triggering, Some(parties)) = (reference, self.r603_parties()) {
            return Ok(parties.iter().copied().filter_map(Target::player).collect());
        }
        Ok(self
            .refs(reference)?
            .into_iter()
            .filter_map(Target::player)
            .collect())
    }

    /// The things a becomes-the-target event is about, when the cause is one (`triggers::r603_targeting`): the object that
    /// became the target, the spell or ability that targets it and that one's controller (CR 115.1, 603.2). `Triggering`
    /// names the first ("put a counter on that creature"); a player it names is the last ("unless that player pays") and
    /// the spells and abilities an effect that acts only on the stack finds are the second ("counter that spell or
    /// ability", [`Scope::r603_stack_objects`]), as ward reads them (CR 702.21a).
    fn r603_parties(&self) -> Option<&'a [Target]> {
        self.cause
            .filter(|cause| crate::triggers::r603_targeting(cause))
            .map(|cause| cause.subjects.as_slice())
    }

    /// The objects an effect that acts only on spells and abilities on the stack names (`objects`): for `Triggering` of a
    /// becomes-the-target event, the spell or ability that targets, not the object it targets.
    pub(crate) fn r603_stack_refs(&self, reference: &Ref) -> Result<Vec<ObjectRef>, ResolveError> {
        match (reference, self.r603_parties()) {
            (Ref::Triggering, Some(parties)) => Ok(parties
                .get(1)
                .and_then(|party| party.object())
                .into_iter()
                .collect()),
            _ => self.objects(reference),
        }
    }

    /// [`Scope::r603_stack_refs`] that are still the objects they were (`live_objects`).
    pub(crate) fn r603_stack_objects(
        &self,
        reference: &Ref,
    ) -> Result<Vec<&'a GameObject>, ResolveError> {
        if !matches!((reference, self.r603_parties()), (Ref::Triggering, Some(_))) {
            return self.live_objects(reference);
        }
        Ok(self
            .r603_stack_refs(reference)?
            .into_iter()
            .filter_map(|named| {
                self.state
                    .object(named.id)
                    .filter(|object| object.counter() == named.counter)
            })
            .collect())
    }

    /// The objects the reference named that have moved once since and are now in `zone`: the card they became (CR 400.7).
    /// A permanent a move of this resolution put there under a name that follows it counts as it is, and a merged permanent
    /// became each of its cards (CR 729.3). What a step of this resolution discarded, sacrificed, milled or moved under a
    /// name is named as the card it became, so it has arrived where that step put it. An object that moved twice, moved to
    /// another zone or is gone is nobody.
    fn arrived(&self, of: &Ref, zone: ZoneKind) -> Result<Vec<Target>, ResolveError> {
        let mut found: Vec<Target> = Vec::new();
        // A name a move of this resolution renewed already names the permanent that arrived.
        let moved_on = self.bindings.get(crate::resolve::R4007_ARRIVED);
        // The event of a discard names the card as it lies in the zone it was put into: it has arrived (Tergrid).
        let seen_there = |named: ObjectRef| {
            self.cause.is_some_and(|cause| {
                cause.snapshots.iter().any(|shot| {
                    shot.id == named.id
                        && shot.counter == named.counter
                        && zone_kind(shot.zone) == zone
                })
            })
        };
        let named_as_moved = matches!(of, Ref::Bound(name) if self.named_by_its_move(name));
        for named in self.objects(of)? {
            if let Some(now) = self.state.object(named.id).filter(|now| {
                (now.counter() == named.counter + 1
                    || (now.counter() == named.counter
                        && (named_as_moved
                            || moved_on.is_some_and(|kept| kept.contains(&Target::Object(named)))
                            || seen_there(named))))
                    && now.kind() != ObjectKind::Ability
                    && zone_kind(now.zone()) == zone
            }) && !found.contains(&Target::Object(now.reference()))
            {
                found.push(Target::Object(now.reference()));
            }
            for card in self.apart_of(named) {
                let now = Target::Object(card.reference());
                if zone_kind(card.zone()) == zone && !found.contains(&now) {
                    found.push(now);
                }
            }
        }
        Ok(found)
    }

    /// Who last controlled the card `named` where a step of this resolution moved it from the battlefield or the stack: a
    /// card elsewhere has no controller (CR 109.4), and "if you sacrificed a creature this way" asks who did (CR 608.2h).
    fn clw_controlled_it(&self, named: ObjectRef) -> Option<PlayerId> {
        let now = self.state.object(named.id)?;
        if matches!(
            now.zone(),
            Zone::Battlefield | Zone::Stack | Zone::PhasedOut
        ) {
            return None;
        }
        let left = self.departed.iter().rev().find(|shot| {
            shot.id == named.id
                && shot.counter + 1 == named.counter
                && matches!(shot.zone, Zone::Battlefield | Zone::Stack)
        });
        left.map(|shot| shot.controller)
    }

    /// The other cards of the merged permanent `named`, which left it when it left the battlefield and have stayed where
    /// that put them (CR 729.3); none for any other object.
    pub(crate) fn apart_of(&self, named: ObjectRef) -> Vec<&'a GameObject> {
        let held = self.cause.into_iter().flat_map(|cause| &cause.snapshots);
        self.departed
            .iter()
            .chain(held)
            .find(|shot| shot.id == named.id && shot.counter == named.counter)
            .into_iter()
            .flat_map(|shot| &shot.apart)
            .filter_map(|card| {
                self.state
                    .object(card.id)
                    .filter(|now| now.counter() == card.counter)
            })
            .collect()
    }

    /// The objects the reference named that moved once since, each as the object it was before the move, when the
    /// resolution or the event that triggered kept a record of it (CR 400.7, 603.10a, 608.2h). An object with no record
    /// is nobody.
    fn departed_of(&self, of: &Ref) -> Result<Vec<Target>, ResolveError> {
        let mut found: Vec<Target> = Vec::new();
        let left = |id, counter| {
            let gone = |id| {
                self.state
                    .object(id)
                    .is_none_or(|now| now.counter() != counter)
            };
            let held = self.cause.into_iter().flat_map(|cause| &cause.snapshots);
            (self
                .departed
                .iter()
                .chain(held.filter(|shot| gone(shot.id))))
            .any(|shot| shot.id == id && shot.counter == counter)
        };
        for named in self.objects(of)? {
            // A target that was destroyed is still named as what it was, so it is the object itself.
            let before = if left(named.id, named.counter) {
                named.counter
            } else if let Some(before) = named.counter.checked_sub(1) {
                before
            } else {
                continue;
            };
            let recorded = left(named.id, before);
            let old = Target::Object(ObjectRef {
                id: named.id,
                counter: before,
            });
            if recorded && !found.contains(&old) {
                found.push(old);
            }
        }
        Ok(found)
    }

    /// The objects a reference names (players among them are ignored).
    pub fn objects(&self, reference: &Ref) -> Result<Vec<ObjectRef>, ResolveError> {
        Ok(self
            .refs(reference)?
            .into_iter()
            .filter_map(Target::object)
            .collect())
    }

    /// What `Triggering` names in a delayed ability whose own event is about no object ("at the beginning of the next end
    /// step, return that card"): the objects its creating ability called so, as that ability set it up (CR 603.7c).
    fn carried_triggering(&self) -> Option<&'a Vec<Target>> {
        let own_object = self.cause.is_some_and(|cause| {
            cause
                .subjects
                .iter()
                .any(|subject| matches!(subject, Target::Object(_)))
        });
        if own_object {
            return None;
        }
        self.bindings.get(crate::resolve::CARRIED_TRIGGERING)
    }

    /// The objects `Triggering` names that left the battlefield by the triggering event and are still where that put
    /// them ("put that card onto the battlefield" after a sacrifice): the card that object became (CR 400.7), found by
    /// the one zone change since the reference was taken, or each card of a merged permanent (CR 713.8c). Empty for any
    /// other reference.
    pub(crate) fn followed_cards(&self, reference: &Ref) -> Vec<&'a GameObject> {
        let Some(cause) = self.cause else {
            return Vec::new();
        };
        let source = match reference {
            Ref::Triggering => None,
            // "Return it to the battlefield" of a melded or merged permanent that died finds every card it was (CR 729.3).
            Ref::This if self.cls2_found_again(self.source).is_some() => Some(self.source),
            _ => return Vec::new(),
        };
        // Only the event that took an object away is followed: a creature that was dealt damage or became blocked and then
        // died is a new object.
        if source.is_none() && cause.event.is_some_and(|event| !event.clp_may_have_left()) {
            return Vec::new();
        }
        cause
            .snapshots
            .iter()
            .filter(|shot| shot.zone == Zone::Battlefield)
            .filter(|shot| source.is_none_or(|source| shot.reference() == source))
            .flat_map(|shot| {
                std::iter::once((shot.id, shot.counter + 1))
                    .chain(shot.apart.iter().map(|card| (card.id, card.counter)))
            })
            .filter_map(|(id, counter)| {
                self.state.object(id).filter(|now| now.counter() == counter)
            })
            .filter(|now| now.kind() != ObjectKind::Ability && now.zone() != Zone::Battlefield)
            .collect()
    }

    /// The one of the teammates taking their turn together whom the triggering event was about: "each player's end step"
    /// comes for each of them, and what it says of that player is theirs (CR 805.4).
    fn whose_step(&self) -> Option<PlayerId> {
        if !self.state.shares_turns() {
            return None;
        }
        let [Target::Player(player)] = self.cause?.subjects[..] else {
            return None;
        };
        self.state.is_active(player).then_some(player)
    }

    /// The objects a reference names that are still the objects it named, each once: one that has changed zones since
    /// is a new object (CR 400.7) and is passed over, so is a name that repeats.
    pub(crate) fn live_objects(
        &self,
        reference: &Ref,
    ) -> Result<Vec<&'a GameObject>, ResolveError> {
        let state = self.state;
        let mut found: Vec<&'a GameObject> = Vec::new();
        for named in self.objects(reference)? {
            if let Some(object) = state
                .object(named.id)
                .filter(|object| object.counter() == named.counter)
                && !found.iter().any(|seen| seen.id() == object.id())
            {
                found.push(object);
            }
        }
        Ok(found)
    }

    /// The zones a selector looks in: the one it names, the stack for spells, exile for cards exiled with something, else the
    /// battlefield.
    fn zones_of(&self, selector: &Selector) -> Vec<Zone> {
        let seats = || (0..self.state.players().len()).map(PlayerId::from_index);
        // "from your hand and/or graveyard" is an `AnyOf` of zones: the objects of each of them are looked at.
        let named: Vec<ZoneKind> = selector
            .0
            .iter()
            .find_map(|pred| match pred {
                Pred::In(kind) => Some(vec![*kind]),
                Pred::AnyOf(list) => list
                    .iter()
                    .map(alternative_zone)
                    .collect::<Option<Vec<_>>>(),
                _ => None,
            })
            .unwrap_or_default();
        if named.is_empty() {
            return if selector.0.iter().any(on_the_stack) {
                vec![Zone::Stack]
            } else if (selector.0.iter()).any(|pred| matches!(pred, Pred::ExiledWith(_))) {
                // "A creature card exiled with ~" names its zone by itself.
                vec![Zone::Exile]
            } else {
                vec![Zone::Battlefield]
            };
        }
        let mut zones = Vec::new();
        for kind in named {
            match kind {
                ZoneKind::Hand => zones.extend(seats().map(Zone::Hand)),
                ZoneKind::Library => zones.extend(seats().map(Zone::Library)),
                ZoneKind::Graveyard => zones.extend(seats().map(Zone::Graveyard)),
                ZoneKind::Stack => zones.push(Zone::Stack),
                ZoneKind::Exile => zones.push(Zone::Exile),
                ZoneKind::Command => zones.extend(seats().map(Zone::Command)),
                ZoneKind::Battlefield => zones.push(Zone::Battlefield),
                // No object is ever outside the game (a Commander game has no sideboard).
                ZoneKind::Outside => {}
            }
        }
        // Two alternatives on the stack ("a spell or an ability") look there once.
        zones.dedup();
        zones
    }

    /// The zones of the objects a selector names by what a step before called them ("a creature card from among them"),
    /// which are looked in beside those of [`Self::zones_of`]: the cards a player looks at are where they are.
    fn clread16_zones_of_named(&self, selector: &Selector) -> Result<Vec<Zone>, ResolveError> {
        let mut zones = Vec::new();
        // "One of those cards" of two steps is an `AnyOf` of the two names.
        let named = selector.0.iter().flat_map(|pred| match pred {
            Pred::AnyOf(parts) if parts.iter().all(|part| matches!(part, Pred::Is(_))) => {
                parts.as_slice()
            }
            one => std::slice::from_ref(one),
        });
        for pred in named {
            let Pred::Is(named @ Ref::Bound(name)) = pred else {
                continue;
            };
            if !self.bindings.contains_key(name) {
                continue;
            }
            for object in self.live_objects(named)? {
                if !zones.contains(&object.zone()) {
                    zones.push(object.zone());
                }
            }
        }
        Ok(zones)
    }

    /// Every object the selector matches, in id order.
    pub fn matching(&self, selector: &Selector) -> Result<Vec<ObjectRef>, ResolveError> {
        let mut zones = self.zones_of(selector);
        for zone in self.clread16_zones_of_named(selector)? {
            if !zones.contains(&zone) {
                zones.push(zone);
            }
        }
        self.matching_in(selector, &zones)
    }

    /// The objects of [`Scope::matching`] one by one, by zone, for a selector that can always be judged; an object it
    /// cannot be judged of is left out.
    pub(crate) fn each_matching<'s>(
        &'s self,
        selector: &'s Selector,
    ) -> impl Iterator<Item = ObjectRef> + 's {
        self.zones_of(selector)
            .into_iter()
            .flat_map(|zone| self.state.zone(zone))
            .filter_map(|id| self.state.object(*id))
            .map(GameObject::reference)
            .filter(|object| self.selects(selector, *object).unwrap_or(false))
    }

    /// Every object in these zones the selector matches, in id order.
    fn matching_in(
        &self,
        selector: &Selector,
        zones: &[Zone],
    ) -> Result<Vec<ObjectRef>, ResolveError> {
        let mut found = Vec::new();
        for &zone in zones {
            for id in self.state.zone(zone) {
                let Some(object) = self.state.object(*id) else {
                    continue;
                };
                let reference = object.reference();
                if zone == Zone::Battlefield
                    && selector.0.contains(&Pred::This)
                    && !self.mp5_same_object(reference)
                {
                    continue;
                }
                if self.selects(selector, reference)? {
                    found.push(reference);
                }
            }
        }
        found.sort_unstable();
        Ok(found)
    }

    /// How many of the objects the reference names satisfy the selector.
    pub(super) fn count_of(&self, subject: &Ref, selector: &Selector) -> Result<i64, ResolveError> {
        // A name no step bound (a declined "you may") stands for no objects.
        if let Ref::Bound(name) = subject
            && !self.bindings.contains_key(name)
        {
            return Ok(0);
        }
        let mut count = 0;
        for object in self.objects(subject)? {
            // An object that is gone (a token that left) is judged as it was; one that is there, as it is.
            let judged = match subject {
                Ref::Bound(_) => self.cl19_sacrificed(object, selector),
                _ => None,
            }
            .unwrap_or_else(|| self.r117_judged(object));
            if self.selects(selector, judged)? {
                count += 1;
            }
        }
        Ok(count)
    }

    /// A permanent a step of this resolution took off the battlefield, as it was there: "if you sacrificed a Zombie this
    /// way" asks what it was, not what the card in the graveyard is (CR 608.2h). None for anything else, and for a selector
    /// that asks where the card is now or which one it is.
    fn cl19_sacrificed(&self, object: ObjectRef, selector: &Selector) -> Option<ObjectRef> {
        fn asks_where(pred: &Pred) -> bool {
            match pred {
                Pred::In(_) | Pred::Is(_) | Pred::SameCard(_) => true,
                Pred::Not(inner) => asks_where(inner),
                _ => false,
            }
        }
        if selector.0.iter().any(asks_where) {
            return None;
        }
        let before = object.counter.checked_sub(1)?;
        self.departed
            .iter()
            .find(|shot| {
                shot.id == object.id && shot.counter == before && shot.zone == Zone::Battlefield
            })
            .map(Snapshot::reference)
    }

    /// The reference an object a step named is judged by: itself while it is there, else as it was when it left, else
    /// the card it became by one move between zones off the battlefield and the stack (a card revealed from a library and
    /// then drawn: CR 400.7), whose characteristics are the card's own there.
    pub(super) fn r117_judged(&self, object: ObjectRef) -> ObjectRef {
        if self.seen(object).is_some() {
            return object;
        }
        let left = self.as_it_left(object);
        if left != object || self.seen(left).is_some() {
            return left;
        }
        self.state
            .object(object.id)
            .filter(|now| {
                now.counter() == object.counter + 1
                    && now.kind() != ObjectKind::Ability
                    && !matches!(now.zone(), Zone::Battlefield | Zone::Stack)
            })
            .map_or(object, GameObject::reference)
    }

    /// The mana value of the card a step of this resolution put onto the battlefield, as it was where it came from: "that
    /// card's mana value" of a card that entered as a copy is its own (the Reanimate ruling). A name the move itself gave is
    /// the permanent's, whose value is that of the copy.
    fn value_of_the_card(&self, of: &Ref, object: ObjectRef) -> Option<u32> {
        if let Ref::Bound(name) = of
            && !self
                .bindings
                .contains_key(&crate::resolve::named_card(name))
        {
            return None;
        }
        let arrived = self.bindings.get(crate::resolve::R4007_ARRIVED)?;
        let card = self
            .state
            .object(object.id)
            .filter(|now| now.reference() == object && now.kind() == ObjectKind::Card)?;
        arrived
            .contains(&Target::Object(object))
            .then(|| card.def.mana_value())
    }

    /// The objects a stat is read of: also the target of the ability that set up this delayed trigger once it has left,
    /// as it last was (CR 608.2h).
    fn stat_of(&self, of: &Ref) -> Result<Vec<ObjectRef>, ResolveError> {
        let mut found = self.objects(of)?;
        if found.is_empty() {
            found.extend(self.clp_carried_target(of));
        }
        Ok(found)
    }

    /// The reference to read an object a step moved (an `as` name binds it as the object it became) by: the object as it
    /// was when it left, when that is known (CR 608.2h), so a sacrificed creature keeps its counters and a token that
    /// ceased to exist is still seen. Any other reference stays as it is.
    fn as_it_left(&self, reference: ObjectRef) -> ObjectRef {
        self.snapshots
            .iter()
            .find(|s| s.id == reference.id && s.counter + 1 == reference.counter)
            .map_or(reference, |s| s.reference())
    }

    /// Whether the selector names the object as a target: a selector without a zone names a permanent (CR 109.2), so "a
    /// creature you control" is no creature spell and no creature card in a graveyard. An empty selector names any
    /// object, and the source or an object known by name is itself wherever it is.
    pub(crate) fn targeted_as(
        &self,
        selector: &Selector,
        target: ObjectRef,
    ) -> Result<bool, ResolveError> {
        if !self.selects(selector, target)? {
            return Ok(false);
        }
        let itself = |pred: &Pred| matches!(pred, Pred::This | Pred::Is(_));
        if selector.0.is_empty() || selector.0.iter().any(itself) {
            return Ok(true);
        }
        let zone = self.seen(target).map(|seen| seen.zone);
        Ok(zone.is_some_and(|zone| self.zones_of(selector).contains(&zone)))
    }

    /// Whether the object satisfies every predicate of the selector.
    pub fn selects(&self, selector: &Selector, reference: ObjectRef) -> Result<bool, ResolveError> {
        let Some(mut seen) = self.seen(reference) else {
            return Ok(false);
        };
        if self.r6097_colorless == Some(reference) {
            seen.chars.to_mut().colors = mtg_core::color::ColorSet::default();
        }
        for pred in &selector.0 {
            if !self.pred(pred, reference, &seen)? {
                return Ok(false);
            }
        }
        Ok(true)
    }

    /// Whether the object left exile with its latest zone change while one of the permanents the reference names held
    /// it as a card it exiled.
    fn p170_left_exile_with(
        &self,
        named: &Ref,
        reference: ObjectRef,
    ) -> Result<bool, ResolveError> {
        let now = self
            .state
            .object(reference.id)
            .is_some_and(|object| object.counter() == reference.counter);
        if !now {
            return Ok(false);
        }
        // The cost of a cast is worked out while the card may still be in exile: it leaves with the cast.
        if self.casting.is_some_and(|(spell, _)| spell == reference.id)
            && self.exiled_with(named, reference)?
        {
            return Ok(true);
        }
        Ok(self.objects(named)?.into_iter().any(|source| {
            crate::memory::p170_held_before(
                self.state,
                source,
                mtg_cards::refs::EXILED_SLOT,
                reference,
            )
        }))
    }

    /// Where the ability that reads what `source` exiled comes from, when it is known which one reads: the ability of
    /// `source` that is resolving, and a static ability of a permanent that is no copy.
    fn ce6_origin(&self, source: ObjectRef) -> Option<crate::ce6_linked::Origin> {
        if source != self.source {
            return None;
        }
        if let Some(run) = self.own_run() {
            return crate::ce6_linked::of_stack(self.state, run.object);
        }
        let own = self.layered.is_some()
            && self
                .state
                .object(source.id)
                .is_some_and(|object| object.copy_effect().is_none());
        own.then_some(crate::ce6_linked::Origin::Own)
    }

    /// Whether the object is a card in exile that one of the permanents the reference names hid face down (hideaway) or exiled.
    fn exiled_with(&self, named: &Ref, reference: ObjectRef) -> Result<bool, ResolveError> {
        let card = self
            .state
            .object(reference.id)
            .filter(|card| card.counter() == reference.counter && card.zone() == Zone::Exile);
        let Some(card) = card else {
            return Ok(false);
        };
        let sources = self.objects(named)?;
        if let Some(
            FaceDown::Hideaway { by } | FaceDown::Held { by, .. } | FaceDown::Sealed { by },
        ) = card.face_down()
        {
            return Ok(sources.contains(&by));
        }
        // What delve exiled for a spell was exiled with it (the Murktide Regent ruling, CR 702.66a).
        let delved = |source: ObjectRef| {
            self.state.object(source.id).is_some_and(|object| {
                object.counter() == source.counter && object.delved().contains(&reference)
            }) || crate::memory::rul4_delved(self.state, source).contains(&reference)
        };
        Ok(sources.into_iter().any(|source| {
            delved(source)
                || crate::ce6_linked::exiled(self.state, source, self.ce6_origin(source).as_ref())
                    .contains(&reference)
        }))
    }

    /// Whether the object is a card in exile that the player the scope works a permission or a look out for exiled with one
    /// of the permanents the reference names: their `exiled` memory kept for that player holds it (CR 607.2a).
    fn r114_exiled_by_them(&self, named: &Ref, reference: ObjectRef) -> Result<bool, ResolveError> {
        let in_exile = self
            .state
            .object(reference.id)
            .is_some_and(|card| card.counter() == reference.counter && card.zone() == Zone::Exile);
        if !in_exile {
            return Ok(false);
        }
        let player = self.r114_permitted.unwrap_or(self.controller);
        let slot = crate::memory::player_slot(mtg_cards::refs::EXILED_SLOT, player);
        Ok(self
            .objects(named)?
            .into_iter()
            .any(|source| crate::memory::recall(self.state, source, &slot).contains(&reference)))
    }

    /// Whether the object is a creature that one of the cards the reference names is encoded on (cipher).
    fn encoded_with(&self, named: &Ref, reference: ObjectRef) -> Result<bool, ResolveError> {
        let current = self
            .state
            .object(reference.id)
            .is_some_and(|creature| creature.counter() == reference.counter);
        Ok(current
            && self
                .objects(named)?
                .into_iter()
                .any(|card| self.state.encoded_creature(card.id) == Some(reference.id)))
    }

    /// Whether the object was tapped this turn to crew (saddle) one of the permanents the reference names.
    fn crewed_by(
        &self,
        named: &Ref,
        saddle: bool,
        reference: ObjectRef,
    ) -> Result<bool, ResolveError> {
        Ok(self
            .objects(named)?
            .into_iter()
            .any(|permanent| self.state.crewed_by(permanent, saddle, reference)))
    }

    #[allow(clippy::too_many_lines)]
    fn pred(
        &self,
        pred: &Pred,
        reference: ObjectRef,
        seen: &Seen<'_>,
    ) -> Result<bool, ResolveError> {
        let state = self.state;
        Ok(match pred {
            // A game without a draft noted nothing (the rulings of the Conspiracy cards).
            Pred::Drafted(_) => false,
            Pred::This => reference.id == self.source.id,
            // What left the battlefield and came back is a new object, other than the one that left (CR 400.7).
            Pred::Other => {
                reference.id != self.source.id
                    || (seen.zone == Zone::Battlefield
                        && reference.counter > self.source.counter + 1)
            }
            // True of each alone: the cost that takes several keeps them apart (`parts::Pick`).
            Pred::Apart(_) => true,
            // An object asked about as it last existed is the one named although that has left since (CR 608.2h).
            Pred::Is(named) => {
                (matches!(named, Ref::Granter) && self.was_the_granter(reference))
                    || (self.objects(named)?.into_iter())
                        .any(|object| object == reference || self.as_it_left(object) == reference)
            }
            Pred::CanEnchant(hosts) => self.objects(hosts)?.iter().any(|host| {
                let here = (state.object(host.id)).is_some_and(|now| now.counter() == host.counter);
                here && crate::attach::legal_host_entering(state, reference.id, host.id)
            }),
            Pred::ManaFrom(makers) => {
                let makers = self.objects(makers)?;
                seen.zone == Zone::Stack
                    && seen.card.is_some_and(|card| {
                        card.mana_spent_from().iter().any(|source| {
                            source.traits.made_by.is_some_and(|(id, counter)| {
                                makers
                                    .iter()
                                    .any(|maker| maker.id == id && maker.counter == counter)
                            })
                        })
                    })
            }
            Pred::EnchantableBy(auras) => {
                seen.zone == Zone::Battlefield
                    && self.objects(auras)?.iter().any(|aura| {
                        // A card that is not on the battlefield is judged as it would enter ("a creature that this card
                        // could enchant", Takklemaggot in its graveyard).
                        let entering = state
                            .object(aura.id)
                            .is_some_and(|card| card.zone() != Zone::Battlefield);
                        if entering {
                            crate::attach::legal_host_entering(state, aura.id, reference.id)
                        } else {
                            crate::attach::legal_host(state, aura.id, reference.id)
                        }
                    })
            }
            Pred::SharesSubtype(named) => self.shares_subtype(named, seen)?,
            Pred::CanBeSacrificed => {
                seen.zone == Zone::Battlefield
                    && crate::prohibit::may_sacrifice(state, seen.controller, reference.id)
                    && !crate::rules::ep24_spared_sacrifice(state, seen.controller, self.controller)
            }
            Pred::CanGetCounter(kind) => crate::counters::can_get(state, reference, kind),
            Pred::SharesLandType(named) => self.rf1a_shares_land_type(named, seen)?,
            Pred::SharesCreatureTypeWithEach(named) => {
                self.r376_shares_creature_type(named, seen)?
            }
            Pred::SharesName(_)
            | Pred::SharesType(_)
            | Pred::SharesTypeOf { .. }
            | Pred::SharesColor(_)
            | Pred::R117SharesBasicLandType(_)
            | Pred::SharesManaValue(_)
            | Pred::XInCost
            | Pred::PhyrexianInCost
            | Pred::R6008PaidBySpent
            | Pred::GenericCost(_)
            | Pred::Goaded
            | Pred::HasAttached(_)
            | Pred::AttachedTo(_) => self.w6d_pred(pred, reference, seen)?,
            Pred::Paired | Pred::PairedWith(_) => self.soulbond_pred(pred, reference)?,
            Pred::ExiledWith(named) => self.exiled_with(named, reference)?,
            Pred::P170LeftExileWith(named) => self.p170_left_exile_with(named, reference)?,
            Pred::R114ExiledByThem(named) => self.r114_exiled_by_them(named, reference)?,
            Pred::EncodedWith(named) => self.encoded_with(named, reference)?,
            Pred::HauntedBy(named) => self
                .objects(named)?
                .into_iter()
                .filter_map(|card| self.state.object(card.id))
                .any(|card| card.zone() == Zone::Exile && card.haunting() == Some(reference)),
            Pred::FromSource(source) => self.r302b_from_source(source, reference)?,
            Pred::Crewed(named) => self.crewed_by(named, false, reference)?,
            Pred::Saddled(named) => self.crewed_by(named, true, reference)?,
            Pred::Type(card_type) => seen.chars.types.contains(*card_type),
            Pred::Supertype(supertype) => {
                (seen.chars.supertypes.contains(supertype)
                    || seen
                        .printed()
                        .is_some_and(|c| c.supertypes.contains(supertype)))
                    && !seen.chars.supertypes_removed.contains(supertype)
                    || (*supertype == mtg_core::card::Supertype::Legendary
                        && seen.zone == Zone::Battlefield
                        && crate::ring::is_legendary_bearer(self.state, reference.id))
            }
            Pred::Subtype(subtype) => {
                seen.chars.has_subtype(&[], subtype)
                    || seen
                        .printed()
                        .is_some_and(|c| seen.chars.has_subtype(&c.subtypes, subtype))
            }
            Pred::Color(color) => seen.chars.colors.contains(*color),
            Pred::Colorless => seen.chars.colors.is_empty(),
            // Without a commander no color is outside the undefined identity (CR 903.4f).
            Pred::OutsideCommanderIdentity => {
                crate::commanders::r9034f_has_commander(state, self.controller)
                    && !seen
                        .chars
                        .colors
                        .is_subset_of(crate::commanders::dk25_identity(state, self.controller))
            }
            Pred::Token => seen.is_token(),
            Pred::Commander => state.is_commander(reference.id),
            Pred::Spell => seen.zone == Zone::Stack && seen.kind != ObjectKind::Ability,
            Pred::R702185Warped => crate::r702185_warped::r702185_warped(state, reference),
            Pred::Dungeon => state.r376_is_dungeon(reference.id),
            Pred::R119CanBeBeamedUp => {
                !crate::characteristics::r119_cant_be_beamed_up(state, reference.id)
            }
            Pred::R112Modal => {
                seen.zone == Zone::Stack
                    && seen.kind != ObjectKind::Ability
                    && crate::resolve::spell_ability(state, reference.id)
                        .is_some_and(|(_, rules)| crate::choose::modal_of(&rules).is_some())
            }
            Pred::Emblem => state
                .object(reference.id)
                .is_some_and(|object| object.kind() == crate::object::ObjectKind::Emblem),
            Pred::Ability(kind) => is_ability(seen, *kind),
            Pred::AbilityFrom(sources) => self.r302_ability_from(sources, seen)?,
            Pred::SourceOf(named) => self.r302_source_of(named, reference)?,
            Pred::HasAbility(held) => ep31_has_ability((state, self.layered), seen, *held),
            Pred::HasThisAbility(ability) => en1_has_this((state, self.layered), seen, ability),
            Pred::Tapped => seen.tapped == Some(true),
            Pred::Untapped => seen.tapped == Some(false),
            Pred::Monstrous => matches!(seen.counters, Counted::Live(held) if held.monstrous()),
            Pred::Renowned => matches!(seen.counters, Counted::Live(held) if held.renowned()),
            Pred::Prepared => matches!(seen.counters, Counted::Live(held) if held.prepared()),
            Pred::Suspected => seen.suspected,
            Pred::Solved => matches!(seen.counters, Counted::Live(held) if held.solved()),
            Pred::CouldProduce(mana) => {
                seen.zone == Zone::Battlefield
                    && crate::mana_kinds::could_produce(state, reference.id).contains(mana)
            }
            Pred::Stickered => crate::un34_stickers::has_sticker(state, reference, None),
            Pred::WithSticker(kind) => {
                crate::un34_stickers::has_sticker(state, reference, Some(*kind))
            }
            Pred::Harnessed => matches!(seen.counters, Counted::Live(held) if held.harnessed()),
            Pred::FoughtSinceYourLastUpkeep {
                attacked,
                blocked,
                was_blocked,
            } => match seen.counters {
                Counted::Live(held) => self.state.rmt8_fought_since(
                    self.controller,
                    held.fought(),
                    [*attacked, *blocked, *was_blocked],
                ),
                _ => false,
            },
            Pred::DoubleFaced => double_faced(seen, false),
            Pred::Transformed => double_faced(seen, true),
            Pred::EnteredThisTurn => state.object_tallied(reference, None, Tally::Entered) > 0,
            Pred::SummoningSick => crate::keywords::summoning_sick(state, reference.id),
            Pred::Clread21NewToController => state
                .object(reference.id)
                .and_then(GameObject::permanent)
                .is_some_and(|permanent| {
                    controller_of(state, reference.id)
                        .is_some_and(|controller| permanent.sick_for(controller))
                }),
            Pred::R114Enlisted => state
                .combat
                .r114_enlisted
                .iter()
                .any(|(enlisting, _)| *enlisting == reference.id),
            Pred::R114EnlistedBy(named) => {
                let by: Vec<_> = self
                    .objects(named)?
                    .into_iter()
                    .map(|object| object.id)
                    .collect();
                state
                    .combat
                    .r114_enlisted
                    .iter()
                    .any(|(enlisting, enlisted)| {
                        *enlisted == reference.id && by.contains(enlisting)
                    })
            }
            Pred::DiscardedThisTurn => state
                .object(reference.id)
                .is_some_and(|card| state.discarded_this_turn(card.owner(), reference.id)),
            Pred::MilledThisTurn => state.object_tallied(reference, None, Tally::W13bMilled) > 0,
            Pred::R117SurveilledBy(who) => self
                .players(who)?
                .into_iter()
                .any(|player| state.object_tallied(reference, Some(player), Tally::Surveilled) > 0),
            Pred::DrawnThisTurn => state.object_tallied(reference, None, Tally::Dk26Drawn) > 0,
            Pred::LastDrawnThisTurn => {
                let nth = state.object_tallied(reference, None, Tally::R5500DrawnNth);
                nth > 0 && state.tallied(seen.owner, Tally::Drawn) == nth
            }
            Pred::Clread17NotedName => crate::memory::r112_noted_words(state, self.source)
                .into_iter()
                .any(|name| Self::is_chosen(seen, &Chosen::Name(name))),
            // A spell cast as an Adventure has no Adventure itself (CR 715.3b).
            Pred::HasAdventure => seen.card.is_some_and(|c| {
                !ce6_face_down_exile::hidden(c)
                    && c.whole_card().layout == Layout::Adventure
                    && !(seen.zone == Zone::Stack && c.face() == Some(1))
            }),
            Pred::DamagedThisTurn => state.object_tallied(reference, None, Tally::Damaged) > 0,
            Pred::DamagedThisTurnBy(who) => self
                .players(who)?
                .iter()
                .any(|player| state.object_tallied(reference, Some(*player), Tally::Damaged) > 0),
            Pred::AttackedThisTurn => state.object_tallied(reference, None, Tally::Attacked) > 0,
            Pred::AttackedLastTurn => state.attacked_last_turn(reference, seen.controller),
            Pred::DealtDamageYet | Pred::DealtCombatDamageYet => state
                .object(reference.id)
                .filter(|object| object.reference() == reference)
                .and_then(GameObject::permanent)
                .is_some_and(|permanent| {
                    permanent.designations.dealt[usize::from(*pred == Pred::DealtCombatDamageYet)]
                }),
            Pred::NthCastThisTurn(nth) => state.r283_nth_cast_is(*nth, reference),
            Pred::DidThisTurn {
                event,
                by,
                to,
                combat,
            } => self.did_this_turn(*event, (by.as_ref(), to.as_ref()), *combat, reference),
            Pred::BlockedThisTurn(with) => self.r379_blocked_this_turn(with, reference),
            Pred::DealtDamageThisTurn(to) => self.r5523_dealt_damage_this_turn(to, reference),
            Pred::R6100DamagedThisGameBy(by) => self.r6100_damaged_this_game(by, reference)?,
            Pred::EnteredSinceLastTurn(who) => self
                .players(who)?
                .iter()
                .any(|player| state.r379_since.entered_since(reference, *player)),
            Pred::DamagedBy(named) => self.objects(named)?.iter().any(|source| {
                state.damaged_by(reference, *source)
                    || state.damaged_by_departed(reference, *source)
                    || state.clread24_damaged_before_it_died(reference, *source)
            }),
            Pred::DamagedThisWay => self
                .damaged_this_way()
                .iter()
                .any(|hit| *hit == Target::Object(reference)),
            Pred::SameCard(named) => self.objects(named)?.into_iter().any(|card| {
                // It is where it was named, or one move on from there (it died, it was cast): one that moved elsewhere first
                // is another (CR 400.7).
                let from_there = reference.counter <= card.counter.saturating_add(1);
                (card.id == reference.id && from_there)
                    || self
                        .apart_of(card)
                        .iter()
                        .any(|part| part.id() == reference.id)
            }),
            Pred::Targeting(inner) => self.targets_match(inner, reference, seen)?,
            Pred::R6104TargetsOnly(inner) => self.r6104_targets_only(inner, reference, seen)?,
            Pred::CardIs(inner) => self.cle3_card_is(inner, reference)?,
            Pred::R114TargetsOnlyOne(inner) => {
                self.r114_targets_only_one(inner, reference, seen)?
            }
            Pred::R114CouldTarget(spell) => self.r114_could_target(spell, reference)?,
            Pred::ControlledBy(who) => {
                let controller = self.clw_controlled_it(reference).unwrap_or(seen.controller);
                self.players(who)?.contains(&controller)
            }
            Pred::OwnedBy(who) => self.players(who)?.contains(&seen.owner),
            Pred::ExiledBy(who) => {
                let by = (state.object(reference.id))
                    .filter(|card| card.counter() == reference.counter)
                    .and_then(crate::object::GameObject::exiled_by);
                by.is_some_and(|by| self.players(who).is_ok_and(|players| players.contains(&by)))
            }
            Pred::ProtectedBy(who) => {
                let players = self.players(who)?;
                crate::battle::protector(state, reference.id)
                    .is_some_and(|protector| players.contains(&protector))
            }
            Pred::In(kind) => zone_kind(seen.zone) == *kind,
            Pred::CastFrom(kind) => self.cast_from(seen, *kind),
            // An object that has changed zones since it was named has the keywords its snapshot holds (CR 608.2h).
            Pred::HasKeyword(keyword) => {
                let held = match seen.keywords {
                    Some(held) => held.contains(keyword),
                    None => seen
                        .card
                        .is_some_and(|card| keywords::has_keyword(state, card.id(), keyword)),
                };
                held || seen
                    .card
                    .is_some_and(|card| crate::attach::bestow_gives(card, keyword))
            }
            Pred::HasCounter(kind) => seen.counters.of(kind) > 0,
            Pred::HasAnyCounter => seen.counters.c10_any_total() > 0,
            Pred::CounterCount { kind, op, to } => {
                op.holds(i64::from(seen.counters.of(kind)), i64::from(*to))
            }
            Pred::Named(name) => {
                seen.bears(name)
                    || self.r4703_counts_as_named(name, seen)
                    || (seen.chars.r2013_names.all()
                        && crate::r2013_names::r2013_creature_name(self.state, name))
            }
            Pred::OriginallyPrintedIn(set) => seen
                .printed()
                .is_some_and(|c| set.has(&seen.chars.name_for(&c.rules_name()))),
            Pred::ChosenColor
            | Pred::ChosenSubtype
            | Pred::NthChosenLandType(_)
            | Pred::ChosenName
            | Pred::ChosenAs(_) => self.chosen_pred(pred, seen),
            Pred::R112SharesColorWithSpent => self
                .mana_spent()
                .iter()
                .filter_map(|mana| mana.color())
                .any(|color| seen.chars.colors.contains(color)),
            Pred::R121SharesColorWithMade => self.cause.is_some_and(|cause| {
                cause
                    .r121_made
                    .iter()
                    .filter_map(|mana| mana.color())
                    .any(|color| seen.chars.colors.contains(color))
            }),
            Pred::R6600OnlyControllersColor(name) => {
                matches!(self.chosen_value(&crate::resolve::r6600_player_value(name, seen.controller)), Some(Chosen::Color(color))
                    if seen.chars.colors == mtg_core::color::ColorSet::default().with(*color))
            }
            // Alone it holds when the object fits in the total; the choice keeps the sum (`r6003_total`).
            Pred::TotalAtMost { stat, most } => {
                Self::stat(seen, *stat).unwrap_or(0) <= self.amount_of(most, None)?
            }
            Pred::Compare { stat, op, to } => match Self::stat(seen, *stat) {
                Some(value) => op.holds(value, self.amount_of(to, None)?),
                None => false,
            },
            Pred::R113Parity { stat, odd } => {
                Self::stat(seen, *stat).is_some_and(|value| (value % 2 != 0) == *odd)
            }
            Pred::Test { left, op, right } => {
                // The amounts read the object judged as `Ref::Candidate`.
                let before = self.candidate.replace(Some(reference));
                let amounts = self
                    .amount_of(left, None)
                    .and_then(|l| Ok((l, self.amount_of(right, None)?)));
                self.candidate.set(before);
                let (left, right) = amounts?;
                op.holds(left, right)
            }
            Pred::R6500StartedTurnUntapped => {
                seen.zone == Zone::Battlefield
                    && self.state.r5522.r6500_untapped.contains(&reference)
            }
            Pred::P170aInSector(name) => {
                seen.zone == Zone::Battlefield
                    && matches!(self.chosen_value(name), Some(Chosen::Word(word))
                        if crate::p170a_sectors::p170a_sector_of(state, reference.id)
                            .is_some_and(|sector| sector.word() == word))
            }
            Pred::Modified
            | Pred::RingBearer
            | Pred::FaceDown
            | Pred::SpentFrom { .. }
            | Pred::R113SnowOfOwnColor
            | Pred::TargetsPlayer(_)
            | Pred::GravedThisTurn
            | Pred::GravedThisCombat
            | Pred::SharesColorWithLastCast
            | Pred::CouldAttackThisTurn
            | Pred::ArrivedThisTurn
            | Pred::ArrivedFrom(_) => self.w21a_pred(pred, reference, seen)?,
            Pred::Attacking
            | Pred::AttackingPlayer(_)
            | Pred::AttackingPlaneswalkerOf(_)
            | Pred::AttackingAlone
            | Pred::Clread22BlockingAlone
            | Pred::AttackingBattle
            | Pred::AttackingPlayerOrPlaneswalker(_)
            | Pred::Blocking
            | Pred::Unblocked
            | Pred::Blocked
            | Pred::WasCast { .. }
            | Pred::CastWith(_)
            | Pred::TopOfLibrary
            | Pred::BottomOfLibrary
            | Pred::TopOfGraveyard
            | Pred::Clread19BottomOfGraveyard
            | Pred::TopCreatureOfGraveyard
            | Pred::R4700TopOfGraveyard { .. }
            | Pred::BlockedBy(_)
            | Pred::BlockedThisTurnBy(_)
            | Pred::Ce6BlockedThisCombatBy(_)
            | Pred::Ce6PlayedBy(_)
            | Pred::CastBefore(_)
            | Pred::BandedWith(_)
            | Pred::Blocks(_)
            | Pred::TargetedBy(_)
            | Pred::Lc4PaidWith(_)
            | Pred::SingleTarget
            | Pred::TargetsOnlyOnePermanentOrPlayer
            | Pred::R113CopyOf(_)
            | Pred::GreatestAmong { .. }
            | Pred::LeastAmong { .. }
            | Pred::HasKeywordNamed(_)
            | Pred::R113HasWay(_)
            | Pred::Kicked
            | Pred::AdditionalCostPaid
            | Pred::Suspended => self.fe1a_pred(pred, reference, seen)?,
            Pred::Foretold | Pred::HasName => self.r5520_pred(pred, reference, seen),
            Pred::Not(inner) => !self.pred(inner, reference, seen)?,
            Pred::AnyOf(any) => self.w6d_any_of(any, reference, seen)?,
            Pred::R117AllOf(all) => self.r117_all_of(all, reference, seen)?,
        })
    }

    /// Whether every one of the predicates holds for the object.
    fn r117_all_of(
        &self,
        all: &[Pred],
        reference: ObjectRef,
        seen: &Seen<'_>,
    ) -> Result<bool, ResolveError> {
        for inner in all {
            if !self.pred(inner, reference, seen)? {
                return Ok(false);
            }
        }
        Ok(true)
    }

    /// Whether at least one of the predicates holds for the object.
    fn w6d_any_of(
        &self,
        any: &[Pred],
        reference: ObjectRef,
        seen: &Seen<'_>,
    ) -> Result<bool, ResolveError> {
        for inner in any {
            if self.pred(inner, reference, seen)? {
                return Ok(true);
            }
        }
        Ok(false)
    }

    /// What the source of the scope chose: as it entered, as a cost while a spell, or in its last known information.
    pub(crate) fn entered_choice(&self) -> Option<&'a Chosen> {
        if let Some(chosen) = self.entering {
            return Some(chosen);
        }
        let object = self.state.object(self.source.id);
        let held = match object {
            Some(object) => match object.permanent() {
                // One that left and came back is another object, with a choice of its own (CR 400.7).
                Some(_) if object.counter() != self.source.counter => None,
                Some(permanent) => permanent.chosen(),
                // A spell reads what its caster chose as an additional cost (`CostItem::R110Choose`).
                None => object.choices().r110_chosen(),
            },
            None => None,
        };
        held.or_else(|| {
            self.snapshot_of(self.source)
                .and_then(|shot| shot.chosen.as_ref())
        })
    }

    /// The printed name of the card, none for a face-down card (it has no name).
    pub(super) fn card_name(seen: &Seen<'_>) -> Option<String> {
        seen.face_up()
            .map(|card| seen.chars.name_for(&card.rules_name()))
    }

    /// The mana spent to cast the object: as it was once it is another object, else as it remembers it.
    fn spent_on<'s>(seen: &'s Seen<'_>) -> Option<&'s [ManaType]> {
        seen.shot
            .map(|shot| shot.spent.as_slice())
            .or_else(|| seen.card.map(GameObject::mana_spent))
    }

    pub(super) fn stat(seen: &Seen<'_>, stat: StatKind) -> Option<i64> {
        match stat {
            // Without the state, the number it stations with is its power; `r6500_station_value` reads the rule.
            StatKind::Power | StatKind::R6500StationValue => seen.chars.power.map(i64::from),
            StatKind::Toughness => seen.chars.toughness.map(i64::from),
            StatKind::Colors => i64::try_from(seen.chars.colors.iter().count()).ok(),
            // The base after the effects that set it (CR 613.4b): a printed 1/1 that an effect made 3/3 reads 3.
            StatKind::BasePower => seen
                .base_pt
                .map_or_else(|| seen.printed().and_then(|c| c.power), |base| base.0)
                .map(i64::from),
            StatKind::BaseToughness => seen
                .base_pt
                .map_or_else(|| seen.printed().and_then(|c| c.toughness), |base| base.1)
                .map(i64::from),
            StatKind::ManaSpent => {
                Self::spent_on(seen).and_then(|spent| i64::try_from(spent.len()).ok())
            }
            StatKind::Kicks => Self::fe1a_cast_object(seen).and_then(|card| {
                i64::try_from(payments(
                    card.card(),
                    card.paid_costs(),
                    OptionalKind::Kicker,
                ))
                .ok()
            }),
            StatKind::ColorsSpent => {
                Self::spent_on(seen).and_then(|spent| i64::try_from(colors_among(spent)).ok())
            }
            StatKind::ColoredManaSymbols => seen
                .card
                .filter(|card| card.face_down().is_none())
                .map(|card| {
                    card.mana_cost().map_or(0, |cost| {
                        let colored = cost
                            .symbols()
                            .iter()
                            .filter(|symbol| r5511_is_colored(**symbol))
                            .count();
                        i64::try_from(colored).unwrap_or(i64::MAX)
                    })
                }),
            StatKind::R107GenericMana => r107_generic_mana(seen),
            StatKind::TreasureManaSpent | StatKind::ArtifactManaSpent => seen
                .shot
                .map(|shot| &*shot.spent_from)
                .or_else(|| seen.card.map(GameObject::mana_spent_from))
                .map(|from| r5511_spent_from(from, stat)),
            // A spell on the stack counts the X it was cast with for each {X} of its cost (CR 202.3e).
            StatKind::ManaValue => seen.mana_value().map(|value| {
                let symbols = seen.printed().map_or(0, |card| u32::from(card.x_in_cost));
                i64::from(value + symbols * seen.x)
            }),
            // The loyalty of a planeswalker on the battlefield is its loyalty counters, as they were if it has left;
            // in any other zone it is the number printed on the card (CR 306.5a, 306.5c). Nothing else has loyalty.
            StatKind::Loyalty => seen.chars.types.contains(CardType::Planeswalker).then(|| {
                if seen.zone == Zone::Battlefield {
                    i64::from(seen.counters.of(&CounterKind::Loyalty))
                } else {
                    seen.printed()
                        .and_then(|card| card.loyalty)
                        .map_or(0, i64::from)
                }
            }),
            StatKind::BasicLandTypes => {
                i64::try_from(Self::w7a_basic_land_types(seen).count()).ok()
            }
            // A name and creature types are no numbers; `Amount::Distinct` and `Amount::MostCommon` read them.
            StatKind::Name
            | StatKind::CreatureType
            | StatKind::CounterKinds
            | StatKind::R374Types
            | StatKind::R374CreatureTypes
            | StatKind::R374Bushido
            | StatKind::R374Toxic
            | StatKind::R4700ChosenColors
            | StatKind::R374ManaCost
            | StatKind::R374ColorSet
            | StatKind::R6018PermanentTypes
            | StatKind::Subtypes => None,
            StatKind::R112ModesChosen => seen
                .card
                .filter(|card| seen.zone == Zone::Stack && card.kind() != ObjectKind::Ability)
                .map(|card| i64::try_from(card.choices().modes.len()).unwrap_or(i64::MAX)),
            StatKind::R6104LifePaid => seen
                .card
                .filter(|_| seen.zone == Zone::Stack)
                .and_then(crate::r6104_activation_facts::r6104_life_paid),
        }
    }

    /// The basic land types the object has (CR 305.6), as the layers give and take them, by their index in
    /// `W7A_BASIC_LAND_TYPES`.
    fn w7a_basic_land_types<'s>(seen: &'s Seen<'_>) -> impl Iterator<Item = usize> + 's {
        W7A_BASIC_LAND_TYPES
            .iter()
            .enumerate()
            .filter(move |(_, name)| {
                let subtype = Subtype((**name).to_owned());
                seen.chars.has_subtype(&[], &subtype)
                    || seen
                        .printed()
                        .is_some_and(|c| seen.chars.has_subtype(&c.subtypes, &subtype))
            })
            .map(|(index, _)| index)
    }

    /// The number an amount stands for.
    pub fn amount(&self, amount: &Amount) -> Result<i64, ResolveError> {
        let value = self.amount_of(amount, None)?;
        if let Some(noted) = self.noted {
            super::counted::note(self, noted, amount, value);
        }
        Ok(value)
    }

    /// The number an amount stands for as one recipient of the running effect reads it (`share`, see `share.rs`).
    #[allow(clippy::too_many_lines)]
    pub(super) fn amount_of(
        &self,
        amount: &Amount,
        share: Option<Share>,
    ) -> Result<i64, ResolveError> {
        Ok(match amount {
            Amount::Fixed(n) => i64::from(*n),
            // A noted number is 0 without a draft (Lurking Automaton, Garbage Fire rulings).
            Amount::Drafted(_) => 0,
            Amount::R112GroupedThisTurn => {
                i64::try_from(self.state.r112_grouped()).unwrap_or(i64::MAX)
            }
            Amount::R112NumberChosen { name, by } => match self.players(by)?.first() {
                Some(player) => match self.chosen_value(&format!("{name}.{}", player.index())) {
                    Some(Chosen::Number(number)) => i64::from(*number),
                    _ => 0,
                },
                None => 0,
            },
            Amount::R113Stored { on, slot, index } => match self.objects(on)?.first() {
                Some(source) => crate::memory::recall_numbers(
                    self.state,
                    *source,
                    &crate::memory::r112_lasting(slot),
                )
                .get(usize::try_from(*index).unwrap_or(usize::MAX))
                .copied()
                .unwrap_or(0),
                None => 0,
            },
            Amount::R112MostAlike { on, slot } => match self.objects(on)?.first() {
                Some(source) => {
                    let numbers = crate::memory::recall_numbers(
                        self.state,
                        *source,
                        &crate::memory::r112_lasting(slot),
                    );
                    let alike = |number: &i64| numbers.iter().filter(|n| *n == number).count();
                    i64::try_from(numbers.iter().map(alike).max().unwrap_or(0)).unwrap_or(i64::MAX)
                }
                None => 0,
            },
            Amount::X => i64::from(self.x_value()),
            Amount::Count(selector) => self.counted(selector)?,
            Amount::Stat { of, stat } if r374_counts::is_r374(*stat) => {
                let mut total = 0i64;
                for object in self.objects(of)? {
                    if let Some(seen) = self.seen(self.as_it_left(object)) {
                        total = total.saturating_add(self.r374_stat(&seen, *stat)?);
                    }
                }
                total
            }
            Amount::Stat {
                of,
                stat: StatKind::R6500StationValue,
            } => self.r6500_station_value(of)?,
            Amount::DividedUpTo(inner) => self.amount(inner)?,
            Amount::R374AtMost(inner, most) => self.r374_at_most(inner, *most)?,
            Amount::R113NotedWords { on } => match self.objects(on)?.first() {
                Some(source) => {
                    i64::try_from(crate::memory::r112_noted_words(self.state, *source).len())
                        .unwrap_or(i64::MAX)
                }
                None => 0,
            },
            Amount::R113GreatestNoted { on } => match self.objects(on)?.first() {
                Some(source) => crate::memory::recall_numbers(
                    self.state,
                    *source,
                    &crate::memory::r113_noted_slot(self.state.turn().number()),
                )
                .into_iter()
                .max()
                .unwrap_or(0),
                None => 0,
            },
            Amount::R113SharesWithAnother { of, stat } => {
                let values: Vec<Option<i64>> = self
                    .objects(of)?
                    .iter()
                    .map(|object| {
                        self.seen(self.as_it_left(*object))
                            .and_then(|seen| Self::stat(&seen, *stat))
                    })
                    .collect();
                let shared = values.iter().enumerate().filter(|(at, value)| {
                    value.is_some()
                        && values
                            .iter()
                            .enumerate()
                            .any(|(other, seen)| other != *at && seen == *value)
                });
                i64::try_from(shared.count()).unwrap_or(i64::MAX)
            }
            Amount::R117GreatestOf { of, stat } => self
                .objects(of)?
                .iter()
                .filter_map(|object| {
                    self.seen(self.r117_judged(*object))
                        .and_then(|seen| Self::stat(&seen, *stat))
                })
                .max()
                .unwrap_or(0),
            Amount::Stat { of, stat } => self
                .stat_of(of)?
                .iter()
                .filter_map(|object| {
                    if *stat == StatKind::ManaValue
                        && let Some(value) = self.value_of_the_card(of, *object)
                    {
                        return Some(i64::from(value));
                    }
                    self.seen(self.as_it_left(*object))
                        .and_then(|seen| Self::stat(&seen, *stat))
                })
                .sum(),
            Amount::Life(who) => self
                .players(who)?
                .first()
                .and_then(|p| self.state.player(*p))
                .map_or(0, |p| i64::from(p.life())),
            Amount::CommanderCasts(who) => self
                .players(who)?
                .into_iter()
                .map(|player| i64::from(self.state.commander_casts_by(player)))
                .sum(),
            Amount::CastsFromCommand(what) => self.r300b_casts_from_command(what)?,
            Amount::Speed(who) => self
                .players(who)?
                .into_iter()
                .map(|player| i64::from(self.state.speed(player)))
                .sum(),
            Amount::Counters { on, counter } => self.counters_on(on, counter)?,
            Amount::AnyCounters(on) => self.c10_any_counters(on)?,
            Amount::Sum(parts) => {
                let mut sum = 0i64;
                for part in parts {
                    sum += self.amount_of(part, share)?;
                }
                sum
            }
            Amount::Times { by, of } => i64::from(*by) * self.amount_of(of, share)?,
            // Past 2^62 the number is past any count a game can use.
            Amount::TwoToThe(of) => match self.amount_of(of, share)? {
                power if power < 0 => 0,
                power => 1i64 << power.min(62),
            },
            Amount::AtMost { of, most } => self.amount_of(of, share)?.min(i64::from(*most)),
            Amount::Half { of, up } => {
                let whole = self.amount_of(of, share)?.max(0);
                if *up { (whole + 1) / 2 } else { whole / 2 }
            }
            Amount::Quotient { of, by, up } => {
                let whole = self.amount_of(of, share)?.max(0);
                match self.amount_of(by, share)? {
                    by if by <= 0 => 0,
                    by if *up => (whole + by - 1) / by,
                    by => whole / by,
                }
            }
            Amount::Difference(left, right) => {
                (self.amount_of(left, share)? - self.amount_of(right, share)?).abs()
            }
            Amount::Ce6Doubling(inner) => self.amount_of(inner, share)?,
            Amount::CountedAsCast(inner) => match self.counted_as_cast(inner) {
                Some(counted) => counted,
                None => self.amount_of(inner, share)?,
            },
            Amount::Divided => {
                let share = share.ok_or(ResolveError::Unsupported(OUTSIDE_A_DIVISION))?;
                self.divided_share(share.recipient)
            }
            // "Divided evenly, rounded down": the whole is split among the recipients still there, whatever
            // was announced.
            Amount::EvenShare(whole) => {
                let share = share.ok_or(ResolveError::Unsupported(OUTSIDE_A_DIVISION))?;
                let whole = self.amount_of(whole, Some(share))?.max(0);
                match i64::try_from(share.among) {
                    Ok(among) if among > 0 => whole / among,
                    _ => 0,
                }
            }
            Amount::TargetCount(index) => i64::try_from(self.chosen(usize::from(*index)).len())
                .map_err(|_| ResolveError::Invalid("too many targets".into()))?,
            Amount::Devotion(colors) => self.devotion(colors)?,
            Amount::CardsAbove { filter, directly } => self.r287_cards_above(filter, *directly)?,
            Amount::ManaSymbols { color, of } => self.mana_symbols(*color, of)?,
            Amount::Greatest { of, stat } => self.stats(of, *stat)?.into_iter().max().unwrap_or(0),
            Amount::GreatestCast { who, of, stat } => self.r379_greatest_cast(who, of, *stat)?,
            Amount::Total { of, stat } => self.stats(of, *stat)?.into_iter().sum(),
            Amount::Distinct { of, stat } => match self.r374_distinct(of, *stat)? {
                Some(found) => found,
                None => self.w2c_distinct(of, *stat)?,
            },
            Amount::CardTypes(of) => self.card_types_among(of)?,
            Amount::R6702CardTypesOf(of) => self.r6702_card_types_of(of)?,
            Amount::TallyTypes { event, who, filter } => {
                self.r4703_logged_types(*event, &self.players(who)?, filter)?
            }
            Amount::Players(who) => i64::try_from(self.players_counted(who)?)
                .map_err(|_| ResolveError::Invalid("too many players".into()))?,
            Amount::LowestLife(who) => self.lives(who)?.min().unwrap_or(i64::from(i32::MAX)),
            Amount::HighestLife(who) => self.lives(who)?.max().unwrap_or(i64::from(i32::MIN)),
            Amount::LowestHand(who) => self.lowest_hand(who)?,
            Amount::LifeLostThisWay => self.life_lost_this_way(),
            Amount::R6702FlipStakes => self.r6702_flip_stakes(),
            Amount::DamageDealtThisWay => self.g10c_dealt_this_way(),
            Amount::Ce6DealtThisWayTo(to) => self.ce6_dealt_this_way_to(to)?,
            Amount::Destroyed(of) => self.w2c_destroyed(of)?,
            Amount::CleDied(of) => self.cle_died(of)?,
            Amount::Exiled(of) => self.w14b_exiled(of)?,
            Amount::PhasedOut(of) => self.w11b_phased(of)?,
            Amount::DieResult(which) => self.c11e_die_result(*which),
            Amount::Chosen | Amount::ChosenAs(_) => self.chosen_number(amount),
            Amount::Promised => i64::from(self.payments(OptionalKind::Gift) > 0),
            Amount::ResolvedThisTurn => self.resolved_this_turn(),
            Amount::ActivatedThisTurn => self.cle3_activated_this_turn(),
            Amount::Devoured => self.w7e_devoured(),
            Amount::R6500DevouredMatching(filter) => self.r6500_devoured_matching(filter)?,
            Amount::RemovedThisWay(_) => i64::from(self.choices.cost_counters_removed()),
            Amount::Bound(name) => self.kept_number(name),
            Amount::CastWith(way) => i64::from(self.cast_way() == Some(*way)),
            Amount::ColorsSpent => i64::try_from(colors_among(&self.mana_spent())).unwrap_or(0),
            Amount::PermanentsGraved => i64::from(self.state.graved_this_turn()),
            Amount::Tallied { who, what } => self.tallied(who, *what, false)?,
            Amount::TalliedLastTurn { who, what } => self.tallied(who, *what, true)?,
            Amount::Largest { who, of } => self.largest(who, of)?,
            Amount::Smallest { who, of } => self.smallest(who, of)?,
            Amount::HighestCounters { who, counter } => self.highest_counters(who, counter)?,
            Amount::Party(who) => self.party(who)?,
            Amount::StartingLife(who) => self.w14b_starting_life(who)?,
            Amount::TurnsTaken(who) => self
                .players(who)?
                .into_iter()
                .map(|player| i64::from(self.state.rmt8_turns_taken(player)))
                .max()
                .unwrap_or(0),
            Amount::LifeAsTurnBegan(who) => self
                .players(who)?
                .into_iter()
                .filter_map(|player| self.state.rmt8_life_as_turn_began(player))
                .map(i64::from)
                .max()
                .unwrap_or(0),
            Amount::CastLastTurn(who) => self.cast_last_turn(who)?,
            Amount::Mutations(of) => self.mutations(of)?,
            Amount::AdditionalPaid => i64::try_from(self.payments(OptionalKind::Additional))
                .map_err(|_| ResolveError::Invalid("too many payments".into()))?,
            Amount::R117AdditionalPaidWith(cost) => i64::try_from(self.r117_paid_with(cost))
                .map_err(|_| ResolveError::Invalid("too many payments".into()))?,
            Amount::KeywordPaid(keyword) => i64::try_from(self.keyword_paid(*keyword))
                .map_err(|_| ResolveError::Invalid("too many payments".into()))?,
            Amount::Kicks => i64::try_from(self.payments(OptionalKind::Kicker))
                .map_err(|_| ResolveError::Invalid("too many kicks".into()))?,
            Amount::CommanderColors(who) => self.commander_colors(who)?,
            Amount::TurnNumber => i64::from(self.state.turn().number()),
            Amount::Stickers { on, kind } => {
                let mut total = 0i64;
                for named in self.refs(on)? {
                    if let Target::Object(object) = named {
                        total += i64::from(crate::un34_stickers::stickers_of_kind(
                            self.state, object, *kind,
                        ));
                    }
                }
                total
            }
            Amount::NameStickers { on, words } => {
                let chosen = match words {
                    mtg_cards::ability::NameWords::BeginsWithChosen(name) => {
                        match self.chosen_value(name) {
                            Some(Chosen::Word(word)) => word.chars().next(),
                            _ => None,
                        }
                    }
                    _ => None,
                };
                let mut total = 0i64;
                for named in self.refs(on)? {
                    if let Target::Object(object) = named {
                        let held = crate::un34_stickers::name_words(self.state, object);
                        let passing = held.iter().filter(|held| words.holds(held, chosen)).count();
                        total += i64::try_from(passing).unwrap_or(i64::MAX);
                    }
                }
                total
            }
            Amount::StickerStats { on, stat } => {
                let mut total = 0i64;
                for named in self.refs(on)? {
                    if let Target::Object(object) = named {
                        total += crate::un34_stickers::sticker_stats(self.state, object, *stat);
                    }
                }
                total
            }
            Amount::StickerLetters { on, letter } => {
                let mut total = 0i64;
                for named in self.refs(on)? {
                    if let Target::Object(object) = named {
                        for held in crate::un34_stickers::name_words(self.state, object) {
                            for letter in letter.chars() {
                                total += i64::from(mtg_cards::ability::NameWords::letter_count(
                                    held, letter,
                                ));
                            }
                        }
                    }
                }
                total
            }
            // Kept by the resolution that put the sticker on, else carried by the reflexive trigger it set off.
            Amount::StickerVowels => self
                .own_run()
                .and_then(|resolving| {
                    resolving
                        .lets
                        .iter()
                        .find(|(kept, _)| kept == crate::un34_stickers::VOWELS)
                        .map(|(_, value)| *value)
                })
                .or_else(|| self.cause.map(|cause| i64::from(cause.amount)))
                .unwrap_or(0),
            Amount::TriggeringTargets => self.triggering_targets()?,
            Amount::PlayersLost => self.r305b_players_lost(),
            Amount::CastTargets => self.r305b_cast_targets()?,
            Amount::CastTargetsOf(selector) => self.r402_cast_targets_of(selector)?,
            Amount::When { .. }
            | Amount::ManaSpent { .. }
            | Amount::ManaColors(_)
            | Amount::MostCommon { .. }
            | Amount::Product(_)
            | Amount::CountOf { .. }
            | Amount::Random { .. }
            | Amount::ManaInPool(_)
            | Amount::ManaInPoolOf { .. }
            | Amount::Doors(_) => self.fill_amount(amount, share)?,
            Amount::Tally { event, who, filter } => self.logged(*event, who, filter)?,
            Amount::TallyTo { event, to, filter } => {
                self.cle3_done_to(*event, &self.refs(to)?, filter)
            }
            Amount::CountersPutOn { on, counter, by } => {
                self.cle3_counters_put(on, counter, by.as_ref())?
            }
            Amount::CardsEverExiledWith(on) => self
                .objects(on)?
                .into_iter()
                .map(|holder| {
                    let slot = crate::memory::r112_lasting(crate::memory::CLE3_EVER_EXILED);
                    crate::memory::recall_numbers(self.state, holder, &slot)
                        .iter()
                        .sum::<i64>()
                })
                .sum(),
            Amount::SourcesDealtDamage(who) => self.r5502_sources_dealt_damage(&self.players(who)?),
            Amount::MostDamageBySource(who) => {
                self.r6008_most_damage_by_source(&self.players(who)?)
            }
            Amount::R110MostDamageToOne => self.r110_most_damage_to_one(),
            Amount::R110RemovedThisWay(counter) => self.r110_removed_this_way(counter)?,
            Amount::R119PutThisWay(counter) => self.r119_put_this_way(counter)?,
            Amount::CycledSameNameThisGame(who) => self.r5522_cycled_same_name(who)?,
            Amount::R122CascadeLands => i64::from(crate::rules::r122_cascade_lands(
                self.state,
                self.controller,
            )),
            Amount::CastSameNameThisGame(who) => {
                let name = self
                    .state
                    .source_object(self.source.id)
                    .map_or_default(|source| source.card().name.clone());
                self.players(who)?
                    .into_iter()
                    .map(|player| {
                        i64::from(
                            self.state
                                .cast_names
                                .get(&(player, name.clone()))
                                .copied()
                                .unwrap_or(0),
                        )
                    })
                    .sum()
            }
            Amount::TallyLastTurn { event, who, filter } => {
                let players = self.players(who)?;
                let log = self.state.logged_last_turn();
                self.r378_logged_in(log, *event, &players, filter, None)?
            }
            Amount::TallyTotal {
                event,
                who,
                filter,
                stat,
            } => {
                let players = self.players(who)?;
                let log = self.state.tallies.logged.as_slice();
                self.r378_logged_in(log, *event, &players, filter, Some(*stat))?
            }
            Amount::Remembered { on, slot, per } => {
                let slots = match per {
                    Some(per) => self
                        .players(per)?
                        .into_iter()
                        .map(|player| crate::memory::player_slot(slot, player))
                        .collect(),
                    None => vec![slot.clone()],
                };
                let mut total = 0_i64;
                for source in self.objects(on)? {
                    for slot in &slots {
                        total += crate::memory::recall_numbers(self.state, source, slot)
                            .iter()
                            .sum::<i64>();
                    }
                }
                total
            }
            Amount::DamageToFromPlayers { to, players } => {
                let named = self.clp_dealt_to(to)?;
                self.r6008_damage_to_from(&named, &self.players(players)?)
            }
            Amount::DamageToFromSources { to, by } => {
                let named = self.clp_dealt_to(to)?;
                self.r378d_damage_to_from_sources(&named, by)
            }
            Amount::DamageDealers { to, by, combat } => {
                let named = self.clp_dealt_to(to)?;
                self.damage_dealers(&named, by, *combat)
            }
            Amount::DamageDealtByTo { by, to } => {
                let dealers = self.objects(by)?;
                let named = self.clp_dealt_to(to)?;
                self.l294_damage_by_to(&dealers, &named)
            }
            Amount::Triggering => self
                .cause
                .map(|cause| i64::from(cause.amount))
                .ok_or_else(|| ResolveError::Invalid("there is no triggering event".into()))?,
            Amount::R119SpentOnTriggering(of) => self.cause.map_or(0, |cause| {
                let spent = cause
                    .r113_spent_from
                    .iter()
                    .flat_map(|source| &source.r113_mana)
                    .filter(|mana| of.contains(mana))
                    .count();
                i64::try_from(spent).unwrap_or(i64::MAX)
            }),
        })
    }

    /// The value of X this scope reads (CR 107.3): what the spell or ability announced or, for a spell that is
    /// entering the battlefield, the X it was cast with (CR 107.3m); 0 when no X was chosen.
    pub(crate) fn x_value(&self) -> u32 {
        self.announced_x().unwrap_or(0)
    }

    /// [`Scope::x_value`] when an X was chosen, else nothing.
    pub(crate) fn announced_x(&self) -> Option<u32> {
        let spell = || {
            self.state
                .object(self.source.id)
                .filter(|object| {
                    object.counter() == self.source.counter && object.zone() == Zone::Stack
                })
                .and_then(GameObject::announced_x)
        };
        // The spell first: a trigger of its cast reads the X an effect has given it since.
        self.w6c_paid_x().or_else(spell).or(self.choices.x)
    }

    /// How many times the resolving ability has resolved this turn, this resolution included; zero for a scope that is not
    /// the resolving ability's own.
    fn resolved_this_turn(&self) -> i64 {
        self.cle3_own_ability()
            .map_or(0, |(source, origin, index)| {
                i64::from(self.state.ability_resolutions(source, origin, index))
            })
    }

    /// How many times counters of the kind were put this turn on what `on` names, by the players `by` names or anyone.
    fn cle3_counters_put(
        &self,
        on: &Ref,
        counter: &CounterKind,
        by: Option<&Ref>,
    ) -> Result<i64, ResolveError> {
        let on = self.objects(on)?;
        let by = by.map(|who| self.players(who)).transpose()?;
        let times: u32 = self
            .state
            .tallies
            .cle3_counters_by
            .iter()
            .filter(|((object, kind, player), _)| {
                on.contains(object)
                    && kind == counter
                    && by.as_ref().is_none_or(|by| by.contains(player))
            })
            .map(|(_, times)| *times)
            .sum();
        Ok(i64::from(times))
    }

    /// Whether the card that represents the object is one the selector names, by what the card prints: a face-down
    /// permanent is judged as if it were face up, with no effect on it. A token is no card.
    fn cle3_card_is(&self, wanted: &Selector, reference: ObjectRef) -> Result<bool, ResolveError> {
        let Some(object) = self
            .state
            .object(reference.id)
            .filter(|object| object.kind() == ObjectKind::Card)
        else {
            return Ok(false);
        };
        let mut card = object.clone();
        card.face_down = None;
        let seen = Seen {
            owner: card.owner(),
            controller: crate::characteristics::controller_of_object(self.state, object),
            zone: card.zone(),
            kind: card.kind(),
            chars: Cow::Owned(crate::characteristics::base(&card)),
            tapped: None,
            card: Some(&card),
            keywords: None,
            counters: Counted::Card(&card.card_counters),
            x: 0,
            suspected: false,
            base_pt: None,
            shot: None,
        };
        for pred in &wanted.0 {
            if !self.pred(pred, reference, &seen)? {
                return Ok(false);
            }
        }
        Ok(true)
    }

    /// How many times the ability this scope runs, on the stack or as a mana ability, was activated this turn.
    fn cle3_activated_this_turn(&self) -> i64 {
        self.cle3_mana
            .or_else(|| self.cle3_own_ability())
            .map_or(0, |ability| {
                i64::from(self.state.cle3_activations(&ability))
            })
    }

    /// The resolving ability as (source, where it comes from, its index), when this scope is its own.
    fn cle3_own_ability(&self) -> Option<Cle3Ability> {
        let resolving = self.state.resolving.as_ref()?;
        let object = self.state.object(resolving.object)?;
        if !std::ptr::eq(self.choices, object.choices()) {
            return None;
        }
        let ability = object.ability()?;
        Some((ability.source(), ability.origin(), ability.index()))
    }

    /// Whether a step of the resolution moved the objects of the name: it names them as the cards they became, and keeps how
    /// many it moved beside it.
    fn named_by_its_move(&self, name: &str) -> bool {
        self.own_run().is_some_and(|resolving| {
            resolving
                .lets
                .iter()
                .any(|(kept, _)| kept.strip_suffix(crate::resolve::MOVED) == Some(name))
        })
    }

    /// Whether the spell or ability of this scope is the one that resolves now, so that its targets are settled.
    pub(crate) fn runs(&self) -> bool {
        self.own_run().is_some()
    }

    /// Whether a step of the resolution has fixed a number under the name.
    pub(crate) fn keeps_number(&self, name: &str) -> bool {
        self.own_run()
            .is_some_and(|resolving| resolving.lets.iter().any(|(kept, _)| kept == name))
    }

    /// The number a `Let` of the resolving spell or ability fixed under the name, read only by the scope of that spell or
    /// ability, or a delayed trigger took along from the one that set it up; zero before it ran.
    fn kept_number(&self, name: &str) -> i64 {
        if let Some(moved) = name.strip_suffix("~died") {
            return self.died_among(moved);
        }
        self.own_run()
            .and_then(|resolving| {
                resolving
                    .lets
                    .iter()
                    .find(|(kept, _)| kept == name)
                    .map(|(_, value)| *value)
            })
            .or_else(|| self.carried_number(name))
            .unwrap_or(0)
    }

    /// The number a delayed trigger carries under the name (`~let:<number>:<name>`), read while it waits: no run has taken
    /// it up yet as its "if" is judged (CR 603.4).
    fn carried_number(&self, name: &str) -> Option<i64> {
        self.bindings.keys().find_map(|bound| {
            let (value, kept) = bound.strip_prefix(super::LET)?.split_once(':')?;
            (kept == name).then(|| value.parse().ok())?
        })
    }

    /// How many of the objects bound to the name were put into a graveyard from the battlefield this turn ("dies this way"),
    /// tokens included: one that a replacement sent elsewhere was moved and did not die (CR 700.4).
    fn died_among(&self, name: &str) -> i64 {
        let moved = self.refs(&Ref::Bound(name.to_owned())).unwrap_or_default();
        let died = |target: &Target| {
            let Target::Object(object) = target else {
                return false;
            };
            self.cle_has_died(*object)
        };
        i64::try_from(moved.iter().filter(|target| died(target)).count()).unwrap_or(i64::MAX)
    }

    /// Whether the permanent `object` names, as it was or as the card it became, was put into a graveyard from the
    /// battlefield this turn (CR 700.4).
    fn cle_has_died(&self, object: ObjectRef) -> bool {
        self.state.tallies.logged.iter().any(|(event, _, was)| {
            *event == TallyEvent::Died
                && was.id == object.id
                && (was.counter == object.counter || was.counter + 1 == object.counter)
        })
    }

    /// How many of the permanents the resolution destroyed so far died and match the selector as they last existed.
    fn cle_died(&self, of: &Selector) -> Result<i64, ResolveError> {
        let Some(resolving) = self.state.resolving.as_ref() else {
            return Ok(0);
        };
        let mut found = 0i64;
        for destroyed in &resolving.destroyed {
            if self.cle_has_died(*destroyed) && self.selects(of, *destroyed)? {
                found += 1;
            }
        }
        Ok(found)
    }

    /// The counters of the kind removed this way: by the scope's own run, and by the run that set up its trigger.
    fn r110_removed_this_way(&self, counter: &CounterKind) -> Result<i64, ResolveError> {
        let none = Vec::new();
        let own = self.own_run().map_or(&none, |run| &run.r110_removed);
        let found = super::prim::r110_remove_put::r110_this_way(
            own,
            self.bindings,
            super::prim::r110_remove_put::R110_REMOVED,
            counter,
        )?;
        Ok(found.iter().map(|(_, count)| i64::from(*count)).sum())
    }

    /// How many counters of the kind the steps before put on objects this way (`Amount::R119PutThisWay`).
    fn r119_put_this_way(&self, counter: &CounterKind) -> Result<i64, ResolveError> {
        let none = Vec::new();
        let own = self.own_run().map_or(&none, |run| &run.r110_put);
        let found = super::prim::r110_remove_put::r110_this_way(
            own,
            self.bindings,
            super::prim::r110_remove_put::R110_PUT,
            counter,
        )?;
        Ok(found.iter().map(|(_, count)| i64::from(*count)).sum())
    }

    /// The objects the steps before really put counters of the kind on, of any kind for none (`Ref::Ce6GotCounters`).
    fn ce6_got_counters(&self, counter: Option<&CounterKind>) -> Result<Vec<Target>, ResolveError> {
        use super::prim::r110_remove_put::{R110_PUT, r110_kinds, r110_this_way};
        let none = Vec::new();
        let own = self.own_run().map_or(&none, |run| &run.r110_put);
        let kinds = match counter {
            Some(counter) => vec![counter.clone()],
            None => r110_kinds(own, self.bindings, R110_PUT),
        };
        let mut found = Vec::new();
        for kind in kinds {
            for (object, _) in r110_this_way(own, self.bindings, R110_PUT, &kind)? {
                if !found.contains(&Target::Object(object)) {
                    found.push(Target::Object(object));
                }
            }
        }
        Ok(found)
    }

    /// The run of the scope's own effects: the steps run inline, else the state's resolution when it is the resolution
    /// of this scope's spell or ability.
    fn own_run(&self) -> Option<&super::Resolving> {
        if let Some(run) = self.inline {
            return Some(run);
        }
        let resolving = self.state.resolving.as_ref()?;
        let object = self.state.object(resolving.object)?;
        std::ptr::eq(self.choices, object.choices()).then_some(resolving)
    }

    /// The X a payment of the resolving spell or ability announced ("you may pay {X}{R}. If you do"), read only by the
    /// scope of that spell or ability.
    fn w6c_paid_x(&self) -> Option<u32> {
        self.own_run()?.w6c_paid_x
    }

    /// The value the resolving spell or ability chose under the name (`Effect::ChooseValue`), read only by the scope of
    /// that spell or ability.
    pub(crate) fn chosen_value(&self, name: &str) -> Option<&Chosen> {
        self.own_run()?.chosen.get(name)
    }

    /// Whether the object has what the source chose as it entered (a colour, a creature type, a card name) or what the
    /// resolution chose under a name (any value that is a characteristic).
    fn chosen_pred(&self, pred: &Pred, seen: &Seen<'_>) -> bool {
        match pred {
            Pred::ChosenColor => {
                matches!(self.entered_choice(), Some(Chosen::Color(color) | Chosen::R115ColorAndPlayer(color, _)) if seen.chars.colors.contains(*color))
            }
            Pred::ChosenSubtype => {
                matches!(
                    self.entered_choice(),
                    Some(
                        Chosen::CreatureType(_)
                            | Chosen::LandType(_)
                            | Chosen::CardType(_)
                            | Chosen::R6700PlaneswalkerType(_)
                    )
                ) && self
                    .entered_choice()
                    .is_some_and(|chosen| Self::is_chosen(seen, chosen))
            }
            Pred::NthChosenLandType(at) => match self.entered_choice() {
                Some(Chosen::LandTypes(types)) => types
                    .get(usize::from(*at))
                    .is_some_and(|land| Self::is_chosen(seen, &Chosen::LandType(land.clone()))),
                _ => false,
            },
            Pred::ChosenName => {
                matches!(
                    self.entered_choice(),
                    Some(Chosen::Name(_) | Chosen::R111PlayerAndName(..) | Chosen::R111Names(_))
                ) && self
                    .entered_choice()
                    .is_some_and(|chosen| Self::is_chosen(seen, chosen))
            }
            Pred::ChosenAs(name) => self
                .chosen_value(name)
                .is_some_and(|chosen| Self::is_chosen(seen, chosen)),
            _ => false,
        }
    }

    /// The number the source chose as it entered or the resolution chose under a name; 0 for any other value.
    fn chosen_number(&self, amount: &Amount) -> i64 {
        let chosen = match amount {
            Amount::ChosenAs(name) => self.chosen_value(name),
            _ => self.entered_choice(),
        };
        match chosen {
            Some(Chosen::Number(number)) => i64::from(*number),
            _ => 0,
        }
    }

    /// Whether the object has the colour, type or name that was chosen; a number or a word is no characteristic.
    fn is_chosen(seen: &Seen<'_>, chosen: &Chosen) -> bool {
        let has_subtype = |subtype: &Subtype| {
            seen.chars.has_subtype(&[], subtype)
                || seen
                    .printed()
                    .is_some_and(|c| seen.chars.has_subtype(&c.subtypes, subtype))
        };
        match chosen {
            Chosen::Color(color) | Chosen::R115ColorAndPlayer(color, _) => {
                seen.chars.colors.contains(*color)
            }
            // A colour and a type chosen together: an object of either has what was chosen.
            Chosen::ColorAndType(color, subtype) => {
                seen.chars.colors.contains(*color) || has_subtype(subtype)
            }
            Chosen::Colors(colors) => colors
                .iter()
                .any(|color| seen.chars.colors.contains(*color)),
            Chosen::CreatureType(subtype)
            | Chosen::LandType(subtype)
            | Chosen::R6700PlaneswalkerType(subtype) => has_subtype(subtype),
            Chosen::LandTypes(types) => types.iter().any(has_subtype),
            Chosen::CardType(kind) => seen.chars.types.contains(*kind),
            Chosen::Name(name) | Chosen::R111PlayerAndName(_, name) => seen.bears(name),
            Chosen::R111Names(names) => names.iter().any(|name| seen.bears(name)),
            // A name and a type chosen together: an object of either has what was chosen.
            Chosen::R121NameAndType(name, subtype) => has_subtype(subtype) || seen.bears(name),
            Chosen::Player(_)
            | Chosen::Players(_)
            | Chosen::Chapter(_)
            | Chosen::Number(_)
            | Chosen::Word(_)
            | Chosen::Words(_) => false,
        }
    }

    /// A characteristic of each object the selector matches that has one.
    fn r379_greatest_cast(
        &self,
        who: &Ref,
        of: &Selector,
        stat: StatKind,
    ) -> Result<i64, ResolveError> {
        let players = self.players(who)?;
        let mut greatest = 0;
        for (_, _, shot) in self
            .state
            .tallies
            .logged
            .iter()
            .filter(|(event, player, _)| {
                *event == TallyEvent::SpellCast && players.contains(player)
            })
        {
            // Each spell is judged as it was cast, by its own snapshot put first.
            let mut one = self.clone();
            one.as_was = true;
            one.snapshots.insert(0, shot);
            let reference = shot.reference();
            if !of.is_empty() && !one.selects(of, reference)? {
                continue;
            }
            if let Some(value) = one.seen(reference).and_then(|seen| Self::stat(&seen, stat)) {
                greatest = greatest.max(value);
            }
        }
        Ok(greatest)
    }

    /// How many objects match, kept over a pass of the layers for a count many effects of it make (`layers/counts.rs`).
    fn counted(&self, of: &Selector) -> Result<i64, ResolveError> {
        let made = |found: Vec<ObjectRef>| {
            i64::try_from(found.len()).map_err(|_| ResolveError::Invalid("too many objects".into()))
        };
        let Some(counts) = self.layered.and_then(|view| view.counts) else {
            return made(self.measured(of)?);
        };
        let Some(how) = counts.how(of) else {
            return made(self.measured(of)?);
        };
        let mut about = None;
        if how.compares || how.spares {
            // Reading it notes that the count hangs on the object.
            let Ok(&[Target::Object(object)]) = self.affected_ref().as_deref() else {
                return made(self.measured(of)?);
            };
            about = Some(object);
        }
        let asked = about.map(|object| object.id);
        if let Some(value) = counts.read(of, self.controller, asked) {
            return Ok(value);
        }
        let mut kinds = None;
        let mut itself = 0;
        if let Some(object) = about {
            let held = self.layered.and_then(|view| view.get(object.id));
            let live = self.state.object(object.id);
            let Some((live, held)) = live.filter(|live| live.reference() == object).zip(held)
            else {
                return made(self.measured(of)?);
            };
            kinds = how.compares.then(|| Kinds::of(live, held));
            itself = i64::from(
                how.spares
                    && live.zone() == Zone::Battlefield
                    && self.selects(&how.counted, object)?,
            );
        }
        let count = if let Some(count) = counts.kept(of, self.controller, kinds.as_ref()) {
            count
        } else {
            let count = made(self.measured(&how.counted)?)?;
            counts.keep(of, self.controller, kinds, count);
            count
        };
        counts.note(of, self.controller, asked, count - itself);
        Ok(count - itself)
    }

    /// The objects an amount over a selector measures: those it matches in its zones, and when it names objects (`Is`),
    /// also those of them that are elsewhere or gone. One that left the battlefield is read as it last existed there (a
    /// sacrificed commander now in the command zone, a token that ceased to exist: CR 608.2h), any other as it is now
    /// (a discarded or exiled card).
    pub(super) fn measured(&self, of: &Selector) -> Result<Vec<ObjectRef>, ResolveError> {
        let scanned = self.zones_of(of);
        // What the selector names is read below, each once: a sacrificed creature as it was, not as the card it became.
        let mut found = self.matching_in(of, &scanned)?;
        self.ce6_keep_hidden_apart(of, &mut found)?;
        // A selector that names its zones ("if it's still on the battlefield") measures only what is there now.
        let zoned = of.0.iter().any(|pred| match pred {
            Pred::In(_) => true,
            Pred::AnyOf(list) => {
                list.iter().all(|one| alternative_zone(one).is_some()) && !anywhere(list)
            }
            _ => false,
        });
        if zoned {
            return Ok(found);
        }
        for (at, pred) in of.0.iter().enumerate() {
            if let Pred::AttachedTo(host) = pred {
                let mut rest = of.clone();
                rest.0.remove(at);
                for read in self.cle2_attached_as_it_left(host)? {
                    if !found.iter().any(|one| one.id == read.id) && self.selects(&rest, read)? {
                        found.push(read);
                    }
                }
                continue;
            }
            if matches!(pred, Pred::This) && cls3_reads_the_source(of) {
                let source = self.source;
                let was = self.snapshot_of(source).map(|shot| shot.zone);
                if was == Some(Zone::Battlefield)
                    && !found.iter().any(|one| one.id == source.id)
                    && self.selects(of, source)?
                {
                    found.push(source);
                }
                continue;
            }
            let Pred::Is(named) = pred else {
                continue;
            };
            let mut rest = of.clone();
            rest.0.remove(at);
            for object in self.objects(named)? {
                let now = self
                    .state
                    .object(object.id)
                    .filter(|now| now.counter() == object.counter);
                if now.is_some_and(|now| scanned.contains(&now.zone())) {
                    continue;
                }
                let left = self.as_it_left(object);
                let read = if left != object
                    && self
                        .seen(left)
                        .is_some_and(|seen| seen.zone == Zone::Battlefield)
                {
                    left
                } else {
                    object
                };
                if !found.contains(&read) && self.selects(&rest, read)? {
                    found.push(read);
                }
            }
        }
        Ok(found)
    }

    /// What was attached to the hosts named that have left the battlefield, each as it was with that host, as far as
    /// the snapshots hold it (CR 608.2h).
    fn cle2_attached_as_it_left(&self, host: &Ref) -> Result<Vec<ObjectRef>, ResolveError> {
        let mut held = Vec::new();
        for named in self.objects(host)? {
            let left = self.as_it_left(named);
            let gone = self.state.object(left.id).is_none_or(|live| {
                live.counter() != left.counter || live.zone() != Zone::Battlefield
            });
            let host = self
                .snapshots
                .iter()
                .find(|shot| gone && shot.reference() == left && shot.zone == Zone::Battlefield);
            for id in host.into_iter().flat_map(|shot| &shot.attachments) {
                let was = self
                    .snapshots
                    .iter()
                    .find(|shot| shot.id == *id && shot.zone == Zone::Battlefield);
                held.extend(was.map(|shot| shot.reference()));
            }
        }
        Ok(held)
    }

    fn stats(&self, of: &Selector, stat: StatKind) -> Result<Vec<i64>, ResolveError> {
        Ok(self
            .ce6_measured_openly(of)?
            .into_iter()
            .filter_map(|object| self.seen(object).and_then(|seen| Self::stat(&seen, stat)))
            .collect())
    }

    /// The controller's devotion to the colors (CR 700.5): the mana symbols of at least one of them among the mana costs of
    /// the permanents they control, a symbol of two of the colors counted once, and what those permanents add to it. A
    /// permanent has the copiable mana cost of its card, a copy's that of what it copies, and a face-down one has none (CR
    /// 707.2, 708.2). It is counted before abilities are lost (CR 700.5a), so the layers read it and no rule in force.
    fn devotion(&self, colors: &[Color]) -> Result<i64, ResolveError> {
        let mine = Selector(vec![
            Pred::In(ZoneKind::Battlefield),
            Pred::ControlledBy(Ref::You),
        ]);
        let mut total = 0i64;
        for object in self.matching(&mine)? {
            // A God is judged before it is on the battlefield: its own mana cost does not count (Thassa rulings).
            if self.state.mp6_judged == Some(object.id) {
                continue;
            }
            let Some(seen) = self.seen(object) else {
                continue;
            };
            let symbols = seen.mana_cost().map_or(&[][..], ManaCost::symbols);
            let counted = symbols
                .iter()
                .filter(|symbol| colors.iter().any(|color| symbol.colors().contains(*color)))
                .count();
            let added: u32 = seen
                .card
                .iter()
                .filter(|object| object.face_down().is_none())
                .flat_map(|object| crate::ability_reader::printed(object))
                .filter_map(|(_, rules)| match &**rules {
                    Ability::Rule {
                        rule: GameRule::DevotionIncreased { who: Ref::You, by },
                        ..
                    } => Some(*by),
                    _ => None,
                })
                .sum();
            total += i64::try_from(counted).unwrap_or(i64::MAX) + i64::from(added);
        }
        Ok(total)
    }

    /// The mana symbols of `color` in the mana costs of the objects `of` names (chroma): a hybrid symbol counts once.
    fn mana_symbols(&self, color: Color, of: &Ref) -> Result<i64, ResolveError> {
        let mut total = 0i64;
        for object in self.objects(of)? {
            let cost = self.seen(object).and_then(|seen| seen.mana_cost());
            let symbols = cost.map_or(&[][..], ManaCost::symbols);
            let counted = symbols
                .iter()
                .filter(|symbol| symbol.colors().contains(color))
                .count();
            total += i64::try_from(counted).unwrap_or(i64::MAX);
        }
        Ok(total)
    }

    /// How many of the card types there are among the objects the selector matches, each counted once.
    /// How many card types the objects the reference names have, each that is gone judged as it left (`count_of`).
    fn r6702_card_types_of(&self, of: &Ref) -> Result<i64, ResolveError> {
        if let Ref::Bound(name) = of
            && !self.bindings.contains_key(name)
        {
            return Ok(0);
        }
        let mut seen = Vec::new();
        for object in self.objects(of)? {
            let judged = if self.seen(object).is_some() {
                object
            } else {
                self.as_it_left(object)
            };
            if let Some(found) = self.seen(judged) {
                seen.push(found);
            }
        }
        Self::types_among(&seen)
    }

    fn card_types_among(&self, of: &Selector) -> Result<i64, ResolveError> {
        let seen: Vec<Seen<'a>> = self
            .ce6_measured_openly(of)?
            .into_iter()
            .filter_map(|object| self.seen(object))
            .collect();
        Self::types_among(&seen)
    }

    /// How many card types the objects of the turn's log of `event` for `players` that `filter` selects had, as they
    /// were then (`Amount::TallyTypes`).
    fn r4703_logged_types(
        &self,
        event: TallyEvent,
        players: &[PlayerId],
        filter: &Selector,
    ) -> Result<i64, ResolveError> {
        let log = self.state.tallies.logged.as_slice();
        let mut scope = self.clone();
        scope
            .snapshots
            .extend(log.iter().map(|(_, _, shot)| &**shot));
        scope.as_was = true;
        let mut seen = Vec::new();
        for (kind, player, shot) in log {
            let reference = ObjectRef {
                id: shot.id,
                counter: shot.counter,
            };
            if *kind != event || !players.contains(player) {
                continue;
            }
            scope.cls3_judge_by(shot);
            if scope.selects(filter, reference)? {
                seen.extend(scope.seen(reference).map(|one| one.chars.types));
            }
        }
        Ok(i64::try_from(
            Self::TYPES
                .iter()
                .filter(|card_type| seen.iter().any(|types| types.contains(**card_type)))
                .count(),
        )
        .unwrap_or(0))
    }

    /// Every card type.
    const TYPES: [CardType; 9] = [
        CardType::Artifact,
        CardType::Battle,
        CardType::Creature,
        CardType::Enchantment,
        CardType::Instant,
        CardType::Kindred,
        CardType::Land,
        CardType::Planeswalker,
        CardType::Sorcery,
    ];

    /// How many card types there are among the objects seen.
    fn types_among(seen: &[Seen<'_>]) -> Result<i64, ResolveError> {
        let among = Self::TYPES
            .iter()
            .filter(|card_type| seen.iter().any(|one| one.chars.types.contains(**card_type)))
            .count();
        i64::try_from(among).map_err(|_| ResolveError::Invalid("too many card types".into()))
    }

    /// The size of the party of the player the reference names, the largest when it names several (CR 700.8).
    fn party(&self, who: &Ref) -> Result<i64, ResolveError> {
        let creatures: Vec<Seen<'a>> = self
            .matching(&Selector(vec![Pred::Type(CardType::Creature)]))?
            .into_iter()
            .filter_map(|object| self.seen(object))
            .collect();
        let mut largest = 0;
        for player in self.players(who)? {
            let masks: Vec<u8> = creatures
                .iter()
                .filter(|one| one.controller == player)
                .map(|one| {
                    let printed = one.printed_subtypes();
                    party::roles(&one.chars, printed)
                })
                .collect();
            largest = largest.max(party::size(&masks));
        }
        Ok(i64::from(largest))
    }

    /// The fewest cards in a hand among the players a reference names; larger than any hand when it names none.
    fn lowest_hand(&self, who: &Ref) -> Result<i64, ResolveError> {
        Ok(self
            .players(who)?
            .into_iter()
            .map(|player| i64::try_from(self.state.zone(Zone::Hand(player)).len()).unwrap_or(0))
            .min()
            .unwrap_or(i64::from(i32::MAX)))
    }

    /// The players whose latest die of the resolution is the highest die any player rolled in it.
    fn r6601_highest_rollers(&self) -> Vec<Target> {
        let rollers = self
            .state
            .resolving
            .as_ref()
            .map_or(&[][..], |resolving| &resolving.r6601_rollers[..]);
        let mut latest: Vec<(PlayerId, u32)> = Vec::new();
        for (player, result) in rollers {
            latest.retain(|(held, _)| held != player);
            latest.push((*player, *result));
        }
        let highest = latest.iter().map(|(_, result)| *result).max();
        latest
            .into_iter()
            .filter(|(_, result)| Some(*result) == highest)
            .map(|(player, _)| Target::Player(player))
            .collect()
    }

    /// A result of the latest roll of the resolution: the last die logged (a single die, or the one chosen, which a choice
    /// logs last) or the one before it (the other result), or the total (that of a roll of several dice, else every die of the resolution added up); zero
    /// outside a resolution or before a roll.
    fn c11e_die_result(&self, which: DieResult) -> i64 {
        if matches!(
            which,
            DieResult::Odd | DieResult::Even | DieResult::Times(_)
        ) {
            return self.kept_number(&super::prim::roll_dice::r5507_kept(which));
        }
        let rolled = self
            .state
            .resolving
            .as_ref()
            .map_or(&[][..], |resolving| &resolving.rolled[..]);
        if which == DieResult::Total {
            let kept = super::prim::roll_dice::r5507_kept(which);
            if let Some(total) = self.own_run().and_then(|resolving| {
                resolving
                    .lets
                    .iter()
                    .find(|(name, _)| *name == kept)
                    .map(|(_, value)| *value)
            }) {
                return total;
            }
            return rolled.iter().map(|result| i64::from(*result)).sum();
        }
        if which == DieResult::Distinct {
            let mut distinct: Vec<u32> = rolled.to_vec();
            distinct.sort_unstable();
            distinct.dedup();
            return i64::try_from(distinct.len()).unwrap_or(0);
        }
        // "Whenever you roll a die, ... equal to the result": the trigger rolls nothing itself, so the result is the amount
        // of the roll that triggered it.
        if which == DieResult::Only && rolled.is_empty() {
            return self.cause.map_or(0, |cause| i64::from(cause.amount));
        }
        let back = usize::from(which == DieResult::Other);
        rolled
            .len()
            .checked_sub(1 + back)
            .and_then(|at| rolled.get(at))
            .map_or(0, |result| i64::from(*result))
    }

    /// The life the resolving spell or ability has made players lose so far; 0 outside a resolution.
    /// How many different values of the characteristic there are among the objects the selector matches.
    fn w2c_distinct(&self, of: &Selector, stat: StatKind) -> Result<i64, ResolveError> {
        if stat == StatKind::Colors {
            // Each color once among the objects, a multicolored object adding every one of its colors.
            let mut colors = BTreeSet::new();
            for object in self.ce6_measured_openly(of)? {
                if let Some(seen) = self.seen(object) {
                    colors.extend(seen.chars.colors.iter().map(|color| format!("{color:?}")));
                }
            }
            return Ok(i64::try_from(colors.len()).unwrap_or(i64::MAX));
        }
        if stat == StatKind::CounterKinds {
            // Each kind of counter once among the objects ("for each kind of counter among permanents you control").
            let mut kinds = BTreeSet::new();
            for object in self.measured(of)? {
                if let Some(seen) = self.seen(object) {
                    kinds.extend(
                        seen.counters
                            .g12b_kinds()
                            .into_iter()
                            .filter(|(_, n)| *n > 0)
                            .map(|(kind, _)| kind.name().to_owned()),
                    );
                }
            }
            return Ok(i64::try_from(kinds.len()).unwrap_or(i64::MAX));
        }
        if stat == StatKind::R6018PermanentTypes {
            // Each permanent type once among the objects, a card of several adding each of them.
            let seen: Vec<Seen<'a>> = self
                .ce6_measured_openly(of)?
                .into_iter()
                .filter_map(|object| self.seen(object))
                .collect();
            let among = [
                CardType::Artifact,
                CardType::Battle,
                CardType::Creature,
                CardType::Enchantment,
                CardType::Land,
                CardType::Planeswalker,
            ]
            .into_iter()
            .filter(|card_type| seen.iter().any(|one| one.chars.types.contains(*card_type)))
            .count();
            return Ok(i64::try_from(among).unwrap_or(i64::MAX));
        }
        if stat == StatKind::Subtypes {
            // Each subtype once among the objects, an object of several subtypes adding each of them.
            let mut subtypes = BTreeSet::new();
            for object in self.ce6_measured_openly(of)? {
                if let Some(seen) = self.seen(object) {
                    let printed: &[mtg_core::card::Subtype] = seen.printed_subtypes();
                    subtypes.extend(
                        seen.chars
                            .subtypes
                            .iter()
                            .chain(printed)
                            .filter(|subtype| seen.chars.has_subtype(printed, subtype))
                            .map(|subtype| subtype.0.clone()),
                    );
                }
            }
            return Ok(i64::try_from(subtypes.len()).unwrap_or(i64::MAX));
        }
        if stat == StatKind::CreatureType {
            return self.r116_creature_types_among(of);
        }
        if stat == StatKind::Name {
            let mut names = BTreeSet::new();
            for object in self.ce6_measured_openly(of)? {
                // A face-down card has no name, and a Room with both doors unlocked has two (CR 709.4a).
                if let Some(seen) = self.seen(object) {
                    names.extend(w6d_shares::rul6_names(&seen));
                }
            }
            names.remove("");
            return Ok(i64::try_from(names.len()).unwrap_or(i64::MAX));
        }
        let values: BTreeSet<i64> = if stat == StatKind::BasicLandTypes {
            // Domain counts each basic land type once, a land of several types adding each of them.
            let mut types = BTreeSet::new();
            for object in self.ce6_measured_openly(of)? {
                if let Some(seen) = self.seen(object) {
                    types.extend(
                        Self::w7a_basic_land_types(&seen).filter_map(|i| i64::try_from(i).ok()),
                    );
                }
            }
            types
        } else {
            self.stats(of, stat)?.into_iter().collect()
        };
        Ok(i64::try_from(values.len()).unwrap_or(i64::MAX))
    }

    /// How many of the permanents the resolution destroyed so far match the selector as they last existed.
    fn w2c_destroyed(&self, of: &Selector) -> Result<i64, ResolveError> {
        let Some(resolving) = self.state.resolving.as_ref() else {
            return Ok(0);
        };
        let mut found = 0i64;
        for destroyed in &resolving.destroyed {
            if self.selects(of, *destroyed)? {
                found += 1;
            }
        }
        Ok(found)
    }

    /// How many of the permanents the resolution exiled match the selector as they last existed.
    fn w14b_exiled(&self, of: &Selector) -> Result<i64, ResolveError> {
        let Some(resolving) = self.state.resolving.as_ref() else {
            return Ok(0);
        };
        let mut found = 0i64;
        for exiled in &resolving.w14b_exiled {
            if self.selects(of, *exiled)? {
                found += 1;
            }
        }
        Ok(found)
    }

    /// "for each creature that phased out this way": the permanents the resolution phased out that match the selector.
    fn w11b_phased(&self, of: &Selector) -> Result<i64, ResolveError> {
        let Some(resolving) = self.state.resolving.as_ref() else {
            return Ok(0);
        };
        let mut found = 0i64;
        for phased in &resolving.w11b_phased {
            if self.selects(of, *phased)? {
                found += 1;
            }
        }
        Ok(found)
    }

    /// The lowest starting life total among the players a reference names; 0 for none.
    fn cast_last_turn(&self, who: &Ref) -> Result<i64, ResolveError> {
        Ok(i64::from(self.state.cast_last_turn(&self.players(who)?)))
    }

    fn w14b_starting_life(&self, who: &Ref) -> Result<i64, ResolveError> {
        Ok(self
            .players(who)?
            .into_iter()
            .map(|player| i64::from(self.state.ruleset().starting_life(player)))
            .min()
            .unwrap_or(0))
    }

    /// The damage the resolving spell or ability has dealt so far; zero outside a resolution.
    fn g10c_dealt_this_way(&self) -> i64 {
        i64::from(
            self.state
                .resolving
                .as_ref()
                .map_or(0, |resolving| resolving.g10c_dealt),
        )
    }

    /// The damage the resolving spell or ability has dealt to what `to` names so far; zero outside a resolution.
    fn ce6_dealt_this_way_to(&self, to: &Ref) -> Result<i64, ResolveError> {
        let named = self.refs(to)?;
        Ok(self.state.resolving.as_ref().map_or(0, |resolving| {
            resolving
                .ce6_dealt
                .iter()
                .filter(|(hit, _)| named.contains(hit))
                .map(|(_, amount)| i64::from(*amount))
                .sum()
        }))
    }

    /// What the resolving spell or ability has dealt damage to so far; for what it set up, what it had dealt damage to then.
    pub(crate) fn damaged_this_way(&self) -> Vec<Target> {
        match self.own_run() {
            Some(resolving) => (resolving.ce6_dealt.iter())
                .filter(|(_, amount)| *amount > 0)
                .map(|(hit, _)| *hit)
                .collect(),
            None => self
                .bindings
                .get(super::DAMAGED_THIS_WAY)
                .cloned()
                .unwrap_or_default(),
        }
    }

    /// The stakes of the latest flip of the resolution: 1, doubled for each flip before it.
    fn r6702_flip_stakes(&self) -> i64 {
        let flips = self
            .state
            .resolving
            .as_ref()
            .map_or(0, |resolving| resolving.r6702_flips);
        1_i64 << flips.saturating_sub(1).min(62)
    }

    fn life_lost_this_way(&self) -> i64 {
        i64::from(
            self.state
                .resolving
                .as_ref()
                .map_or(0, |resolving| resolving.lost),
        )
    }

    /// The life totals of the players a reference names.
    fn lives(&self, who: &Ref) -> Result<impl Iterator<Item = i64>, ResolveError> {
        let players = self.players(who)?;
        Ok(players
            .into_iter()
            .filter_map(|player| self.state.player(player))
            .map(|player| i64::from(player.life())))
    }

    /// The optional costs paid as the spell was cast, by index, a repeatable cost once for each payment: those the
    /// spell or ability announced, else those of the spell its source is or came from while that is still the object
    /// named (the spell on the stack, the permanent it became).
    fn paid_costs(&self) -> &[usize] {
        if !self.choices.optional_costs.is_empty() {
            return &self.choices.optional_costs;
        }
        self.state
            .object(self.source.id)
            .filter(|object| object.counter() == self.source.counter)
            .map(GameObject::paid_costs)
            .or_else(|| self.snapshot_of(self.source).map(|shot| &shot.paid[..]))
            .unwrap_or_default()
    }

    /// What the source kept of its cast or its craft as it left (CR 608.2h).
    fn came_by(&self) -> Option<&'a crate::snapshot::CameBy> {
        self.snapshot_of(self.source)?.came_by.as_deref()
    }

    /// The player the source chose as it entered, while they are still in the game.
    /// The players the source chose as it entered who are still in the game, without those the trigger event is
    /// about when `other` is set ("the other chosen player").
    fn r4700_chosen_targets(&self, other: bool) -> Result<Vec<Target>, ResolveError> {
        let about = if other {
            self.refs(&Ref::Triggering)?
        } else {
            Vec::new()
        };
        Ok(self
            .chosen_players()
            .into_iter()
            .map(Target::Player)
            .filter(|player| !about.contains(player))
            .collect())
    }

    /// The players the source chose as it entered who are still in the game.
    fn chosen_players(&self) -> Vec<PlayerId> {
        let chosen: &[PlayerId] = match self.entered_choice() {
            Some(
                Chosen::Player(player)
                | Chosen::R111PlayerAndName(player, _)
                | Chosen::R115ColorAndPlayer(_, player),
            ) => std::slice::from_ref(player),
            Some(Chosen::Players(players)) => players,
            _ => &[],
        };
        chosen
            .iter()
            .copied()
            .filter(|player| self.state.is_alive(*player))
            .collect()
    }

    /// The opponent a gift was promised to as the spell was cast, while they are still in the game (CR 702.174).
    fn promised(&self) -> Option<PlayerId> {
        gift::promised(self.paid_costs()).filter(|player| self.state.is_alive(*player))
    }

    /// How many times the cost of `keyword` was paid for the spell the source is, or the permanent it became.
    fn keyword_paid(&self, keyword: mtg_cards::value::PaidKeyword) -> usize {
        self.state.object(self.source.id).map_or(0, |source| {
            crate::mp1_given_costs::paid_for(source.cast_card(), self.paid_costs(), keyword)
        })
    }

    /// How many times the spell the source is, or the permanent it became, paid its "you may" additional cost `cost`.
    fn r117_paid_with(&self, cost: &mtg_cards::cost::Cost) -> usize {
        self.state.object(self.source.id).map_or(0, |source| {
            r117_paid_with(source.cast_card(), self.paid_costs(), cost)
        })
    }

    /// How many times the optional costs of `kind` were paid (`paid_costs`), read against the costs the card prints.
    fn payments(&self, kind: OptionalKind) -> usize {
        let Some(source) = self.state.object(self.source.id) else {
            return 0;
        };
        // A sticker kicker is no cost of the spell's own: its "if this spell was kicked" does not read it.
        let mut stickers = self.choices.r114_sticker_kicks();
        stickers.extend(source.choices().r114_sticker_kicks());
        let own: Vec<usize> = self
            .paid_costs()
            .iter()
            .copied()
            .filter(|index| !stickers.contains(index))
            .collect();
        payments(source.cast_card(), &own, kind)
    }

    /// Whether the spell the source is, or the permanent it became, was cast off sorcery timing, while it is still the
    /// object named.
    fn off_sorcery_timing(&self) -> bool {
        self.state
            .object(self.source.id)
            .filter(|source| source.counter() == self.source.counter)
            .map_or_else(
                || self.came_by().is_some_and(|kept| kept.off_sorcery_timing),
                GameObject::cast_off_sorcery_timing,
            )
    }

    /// Whether `inner` held as the spell the source is, or the permanent it became, was cast, while it is still the object
    /// named.
    fn held_as_cast(&self, inner: &Condition) -> bool {
        match self.clp_as_cast() {
            Ok(source) => source.held_as_cast(inner),
            Err(kept) => kept.is_some_and(|kept| kept.held.contains(inner)),
        }
    }

    /// What `inner` counted as the spell the source is, or the permanent it became, was cast; `None` for a copy that was
    /// not cast or a source that moved on.
    fn counted_as_cast(&self, inner: &Amount) -> Option<i64> {
        match self.clp_as_cast() {
            Ok(source) => source.counted_as_cast(inner),
            Err(kept) => {
                let mut counted = kept?.counted.iter();
                counted
                    .find(|(amount, _)| amount == inner)
                    .map(|(_, number)| *number)
            }
        }
    }

    /// Whether the object is the spell that is resolving and has moved itself off the stack.
    fn moved_itself(&self, source: &GameObject) -> bool {
        !matches!(source.zone(), Zone::Stack | Zone::Battlefield)
            && self
                .state
                .resolving()
                .is_some_and(|resolving| resolving.object == source.id())
    }

    /// The source while it still tells how it was cast, else what was kept of that as it left: a spell that moved itself
    /// ("Exile ~. Addendum — If you cast this spell during your main phase") is a card that was never cast (CR 400.7,
    /// 608.2h).
    fn clp_as_cast(&self) -> Result<&'a GameObject, Option<&'a crate::snapshot::CameBy>> {
        let here = self
            .state
            .object(self.source.id)
            .filter(|source| source.counter() == self.source.counter);
        match here {
            Some(source) if self.moved_itself(source) => Err(self
                .snapshots
                .iter()
                .rev()
                .filter(|left| left.id == self.source.id)
                .find_map(|left| left.came_by.as_deref())),
            Some(source) => Ok(source),
            None => Err(self.came_by()),
        }
    }

    /// Whether an ability of the source's own card is resolving: the source is cast by it ("you may cast it. It costs {4}
    /// less to cast this way.").
    fn r112_cast_by_own_ability(&self) -> bool {
        self.state
            .resolving()
            .and_then(|resolving| self.state.object(resolving.object))
            .and_then(GameObject::ability)
            .is_some_and(|ability| ability.source().id == self.source.id)
    }

    /// The alternative cost the spell was cast for: what the spell or ability announced, else what the spell its source is
    /// or came from was cast for while that is still the object named.
    fn cast_way(&self) -> Option<CastWay> {
        self.choices.way.or_else(|| {
            self.state
                .object(self.source.id)
                .filter(|object| object.counter() == self.source.counter)
                .and_then(GameObject::cast_way)
                .or_else(|| {
                    self.snapshot_of(self.source)
                        .and_then(|snapshot| snapshot.way)
                })
        })
    }

    /// The mana spent to cast the spell: what the spell announced, else what the spell its source is or came from paid
    /// while that is still the object named, else what its last-known information holds.
    pub(super) fn mana_spent(&self) -> Vec<ManaType> {
        if !self.choices.spent().is_empty() {
            return self.choices.spent().to_vec();
        }
        self.state
            .object(self.source.id)
            .filter(|object| object.counter() == self.source.counter)
            .map(|object| object.mana_spent().to_vec())
            .filter(|spent| !spent.is_empty())
            .or_else(|| {
                self.snapshot_of(self.source)
                    .map(|snapshot| snapshot.spent.clone())
            })
            .unwrap_or_default()
    }

    /// The sources of the mana spent to cast the spell, found as [`Self::mana_spent`] finds the mana.
    pub(super) fn mana_spent_from(&self) -> Vec<mtg_cards::spend::SpentFrom> {
        if !self.choices.spent_from().is_empty() {
            return self.choices.spent_from().to_vec();
        }
        self.state
            .object(self.source.id)
            .filter(|object| object.counter() == self.source.counter)
            .map(|object| object.mana_spent_from().to_vec())
            .filter(|spent| !spent.is_empty())
            .or_else(|| {
                self.snapshot_of(self.source)
                    .map(|snapshot| snapshot.spent_from.to_vec())
            })
            .unwrap_or_default()
    }

    /// Whether `seen` is a spell cast from a zone of this kind: a spell being announced still lies there, one on the
    /// stack remembers a hand, a graveyard or exile. A hand is the caster's own ("a spell from anywhere other than your
    /// hand"); `Pred::WasCast` without a caster takes any.
    fn cast_from(&self, seen: &Seen<'_>, kind: ZoneKind) -> bool {
        let Some(spell) = seen
            .card
            .filter(|_| seen.zone == Zone::Stack && seen.kind != ObjectKind::Ability)
        else {
            return false;
        };
        if let Some((_, caster)) = self.casting.filter(|(cast, _)| *cast == spell.id()) {
            return zone_kind(spell.zone()) == kind
                && (kind != ZoneKind::Hand || spell.zone() == Zone::Hand(caster));
        }
        match kind {
            ZoneKind::Hand => spell.cast_from_hand(),
            ZoneKind::Graveyard => spell.cast_from_graveyard(),
            // Exile, a library and the command zone: the zone kind the spell's cast recorded.
            _ => spell.cast.is_some_and(|(zone, _)| zone == kind),
        }
    }

    /// Whether "you" are one of the players `who` names (`Condition::Among`). The reference is the asking ability's: a
    /// target is judged for the asker, not for the player a `PlayersWhere` tests.
    fn among(&self, who: &Ref) -> Result<bool, ResolveError> {
        let asking = Scope {
            controller: self.asker.unwrap_or(self.controller),
            asker: None,
            ..self.clone()
        };
        Ok(asking.players(who)?.contains(&self.controller))
    }

    /// Whether the players `who` names (all of them, at least one) took the first turn (`Condition::StartingPlayer`).
    fn started(&self, who: &Ref) -> Result<bool, ResolveError> {
        let first = self.state.first_player();
        let named = self.players(who)?;
        Ok(!named.is_empty() && named.iter().all(|player| *player == first))
    }

    /// Whether the turn is in a combat phase.
    fn in_combat(&self) -> bool {
        self.state.turn().step().phase() == crate::turn::Phase::Combat
    }

    /// Whether a player `who` names holds the designation of the condition: has completed a dungeon, is the monarch,
    /// was it as the turn began, has the initiative, has the city's blessing, or has max speed.
    fn w11d_designation(&self, condition: &Condition, who: &Ref) -> Result<bool, ResolveError> {
        let began = self.state.monarch_at_turn_start();
        Ok(self.players(who)?.iter().any(|player| match condition {
            Condition::CompletedDungeon(_) => self.state.w11d_completed(*player) > 0,
            Condition::Initiative(_) => self.state.w15a_initiative() == Some(*player),
            // One player at most is the monarch, so "an opponent is the monarch" holds when any of them is.
            Condition::Monarch(_) => self.state.monarch() == Some(*player),
            Condition::MonarchAtTurnStart(_) => began == Some(*player),
            Condition::MaxSpeed(_) => self.state.has_max_speed(*player),
            Condition::EnduringStory(_) => self.state.has_enduring_story(*player),
            _ => self.state.has_citys_blessing(*player),
        }))
    }

    /// Whether "you" voted, in the vote that triggered the ability, for a choice a player `with` names voted for (`same`),
    /// or for a choice none of them voted for; false outside such a trigger.
    fn r379_voted_as(&self, with: &Ref, same: bool) -> Result<bool, ResolveError> {
        let others = self.players(with)?;
        let Some(ballots) = self
            .cause
            .and_then(|cause| usize::try_from(cause.amount).ok()?.checked_sub(1))
            .and_then(|at| self.state.r379_votes.get(at))
        else {
            return Ok(false);
        };
        let theirs: Vec<u32> = ballots
            .iter()
            .filter(|(voter, _)| others.contains(voter))
            .map(|(_, choice)| *choice)
            .collect();
        Ok(ballots
            .iter()
            .filter(|(voter, _)| *voter == self.controller)
            .any(|(_, choice)| theirs.contains(choice) == same))
    }

    /// Whether a player `who` names searched their own zone of the kind earlier in the resolution (also for no card found).
    fn searched(&self, who: &Ref, zone: ZoneKind) -> Result<bool, ResolveError> {
        let Some(resolving) = self.state.resolving.as_ref() else {
            return Ok(false);
        };
        let players = self.players(who)?;
        Ok(resolving
            .searched
            .iter()
            .any(|(player, place)| players.contains(player) && zone_kind(*place) == zone))
    }

    /// Whether the permanent entered as the given word (a Siege's "Khans" or "Dragons").
    fn e15f_entered_as(&self, word: &str) -> bool {
        matches!(self.entered_choice(), Some(Chosen::Word(chosen)) if chosen == word)
    }

    /// Whether the turn is before its attackers are declared or before its combat damage, in the first of its combat
    /// phases, or in combat after its blockers are declared.
    fn rmt1_moment(&self, condition: &Condition) -> bool {
        use crate::turn::Step;
        let turn = self.state.turn();
        let before = |first: Step, last: Step| {
            turn.step() < first && !turn.cle2_has_begun(first) && !turn.cle2_has_begun(last)
        };
        match condition {
            Condition::BeforeAttackers => before(Step::DeclareAttackers, Step::DeclareAttackers),
            Condition::Cle2BeforeCombatDamage => {
                before(Step::FirstStrikeDamage, Step::CombatDamage)
            }
            _ => self.in_combat() && turn.step() >= Step::DeclareBlockers,
        }
    }

    /// Whether a fact of the turn holds: it is the controller's turn, or an extra turn.
    fn turn_fact(&self, condition: &Condition) -> bool {
        match condition {
            Condition::ExtraTurn => self.state.turn().is_extra(),
            _ => self.state.is_active(self.controller),
        }
    }

    /// A condition on the spell as it is announced: one judged as the announcement ends (`announce/r401_flash.rs`) holds
    /// before then, so the cast may begin, unless the spell can target nothing of what it must or none of its additional
    /// costs can be paid; "it targets" reads the targets announced.
    fn r401_on_cast(&self, condition: &Condition) -> Result<bool, ResolveError> {
        if let Condition::R401OnCast(inner) = condition {
            match &**inner {
                Condition::R401Targets(what) => return self.may_target(what),
                Condition::AdditionalCostPaid => {
                    return Ok(crate::ways::may_pay_more(
                        self.state,
                        self.controller,
                        self.source.id,
                    ));
                }
                _ => {}
            }
        }
        let Condition::R401Targets(what) = condition else {
            return Ok(true);
        };
        for target in self.choices.targeted_objects() {
            if self.selects(what, target)? {
                return Ok(true);
            }
        }
        Ok(false)
    }

    /// Whether the card this is about, not yet cast, may target something `what` selects; so may a spell the rule of a
    /// permanent is about, which is not known here.
    fn may_target(&self, what: &Selector) -> Result<bool, ResolveError> {
        let card = self.source.id;
        let object = self.state.object(card);
        if object.is_none_or(|object| object.zone() == Zone::Battlefield) {
            return Ok(true);
        }
        for spec in crate::announce::possible_specs(self.state, card) {
            for target in crate::choose::legal_targets(self.state, &spec, card, self.controller) {
                if let Some(object) = target.object()
                    && self.selects(what, object)?
                {
                    return Ok(true);
                }
            }
        }
        Ok(false)
    }

    /// Whether every named permanent, still the one named, has a level that compares with `level` by `op`.
    fn level_holds(
        &self,
        of: &Ref,
        op: mtg_cards::value::Cmp,
        level: u32,
    ) -> Result<bool, ResolveError> {
        let named = self.objects(of)?;
        Ok(!named.is_empty()
            && named.iter().all(|named| {
                self.state
                    .object(named.id)
                    .filter(|object| object.counter() == named.counter)
                    .and_then(GameObject::permanent)
                    .is_some_and(|permanent| {
                        op.holds(i64::from(permanent.level()), i64::from(level))
                    })
            }))
    }

    /// Whether a condition is true now.
    #[allow(clippy::too_many_lines)]
    pub fn holds(&self, condition: &Condition) -> Result<bool, ResolveError> {
        Ok(match condition {
            Condition::Not(inner) => !self.holds(inner)?,
            Condition::R7018WouldDestroy { spell, what } => self
                .objects(spell)?
                .iter()
                .any(|spell| super::r7018_would_destroy::r7018_would_destroy(self, spell.id, what)),
            Condition::Drafted(_) => false,
            Condition::Exploited { by, what } => {
                let sacrificed = self.objects(what)?;
                self.objects(by)?.iter().any(|exploiter| {
                    sacrificed.iter().any(|creature| {
                        self.state
                            .tallies
                            .exploits
                            .contains(&(*exploiter, creature.id))
                    })
                })
            }
            Condition::AttackedThisTurnBy { player, by } => {
                let players = self.players(player)?;
                self.r5513_attacked_by(&players, by)
            }
            Condition::All(all) => all.iter().try_fold(true, |held, inner| {
                Ok::<_, ResolveError>(held && self.holds(inner)?)
            })?,
            Condition::Any(any) => {
                let mut holds = false;
                for inner in any {
                    if self.holds(inner)? {
                        holds = true;
                        break;
                    }
                }
                holds
            }
            Condition::Compare { left, op, right } => {
                op.holds(self.amount_of(left, None)?, self.amount_of(right, None)?)
            }
            // No object has the characteristics: "if it's a creature card" of a card never drawn is false (CR 614.6).
            Condition::Matches { subject, selector } => {
                let named = self.objects(subject)?.len();
                named > 0
                    && self.count_of(subject, selector)? == i64::try_from(named).unwrap_or(i64::MAX)
            }
            Condition::R119ShareCardType(what) => self.r119_share_card_type(what)?,
            Condition::AtTrigger(inner) => self.holds(inner)?,
            Condition::DamagedThisGameBy { by, combat } => {
                self.r5522_damaged_this_game(by, *combat)?
            }
            Condition::CountOf {
                subject,
                selector,
                op,
                right,
            } => op.holds(
                self.count_of(subject, selector)?,
                self.amount_of(right, None)?,
            ),
            Condition::Kicked => self.payments(OptionalKind::Kicker) > 0,
            Condition::KickedWith(cost) => self
                .state
                .object(self.source.id)
                .is_some_and(|source| kicked_with(source.cast_card(), self.paid_costs(), cost)),
            Condition::AdditionalCostPaid => {
                self.payments(OptionalKind::Additional) + self.payments(OptionalKind::Gift) > 0
            }
            Condition::CastWith(way) => self.cast_way() == Some(*way),
            Condition::R112CastByOwnAbility => self.r112_cast_by_own_ability(),
            Condition::R113SpentFromTriggering { from, least } => self.cause.is_some_and(|cause| {
                let spent: u32 = cause
                    .r113_spent_from
                    .iter()
                    .filter(|source| from.holds(&source.traits))
                    .map(|source| source.count)
                    .sum();
                spent >= *least
            }),
            Condition::CastOffSorceryTiming => self.off_sorcery_timing(),
            Condition::ManaSpent(mana) => self.mana_spent().contains(mana),
            Condition::AsCast(inner) => self.held_as_cast(inner),
            Condition::R401OnCast(_) | Condition::R401Targets(_) => self.r401_on_cast(condition)?,
            Condition::ChosenWord { name, word } => {
                matches!(self.chosen_value(name), Some(Chosen::Word(chosen)) if chosen == word)
            }
            Condition::EnteredAs(word) => self.e15f_entered_as(word),
            Condition::Performed => return Err(ResolveError::Unsupported("\"if you do\"")),
            Condition::Searched { who, zone } => self.searched(who, *zone)?,
            Condition::VotedAs { with, same } => self.r379_voted_as(with, *same)?,
            Condition::CombatDamagedSinceLastTurn(who) => self
                .players(who)?
                .iter()
                .any(|player| self.state.r379_since.hurt_since(*player)),
            Condition::AttackedYouLastTurn(who) => self.r305b_attacked_you(who)?,
            Condition::R123AttackedThisTurn(who) => self.r123_attacked_this_turn(who)?,
            Condition::R111CastOrPutLastTurn => self.r111_cast_or_put_last_turn(),
            Condition::R117FirstSpellThisGame => {
                self.state.object_tallied(
                    self.source,
                    Some(self.controller),
                    Tally::R117FirstOfGame,
                ) > 0
            }
            Condition::R111AttackedLastCombat(by) => self.r111_attacked_last_combat(by)?,
            Condition::R111DamagedThisTurnBy(by) => self.r111_damaged_this_turn_by(by)?,
            Condition::R115MostCommonColor(among) => self.r115_most_common_color(among)?,
            Condition::CompletedDungeon(who)
            | Condition::Initiative(who)
            | Condition::Monarch(who)
            | Condition::MonarchAtTurnStart(who)
            | Condition::CitysBlessing(who)
            | Condition::EnduringStory(who)
            | Condition::MaxSpeed(who) => self.w11d_designation(condition, who)?,
            Condition::R118BegunExtraTurn(who) => self
                .players(who)?
                .iter()
                .any(|player| self.state.r5522.r118_extra_turns.contains(player)),
            Condition::R119StartingDeck { who, at_least } => {
                self.players(who)?.iter().any(|player| {
                    self.state
                        .r5522
                        .r119_deck_sizes
                        .get(player)
                        .copied()
                        .unwrap_or(0)
                        >= *at_least
                })
            }
            Condition::RingTempted { who, times } => self
                .players(who)?
                .iter()
                .any(|player| u32::from(self.state.ring_level(*player)) >= *times),
            Condition::FastestPlayer(who) => {
                let named = self.players(who)?;
                let alive = self.state.turn_order_from(self.controller);
                !named.is_empty()
                    && named.iter().all(|player| {
                        let speed = self.state.speed(*player);
                        alive
                            .iter()
                            .filter(|other| *other != player)
                            .all(|other| self.state.speed(*other) < speed)
                    })
            }
            Condition::CompletedNamedDungeon { who, dungeon } => self
                .players(who)?
                .iter()
                .any(|player| self.state.r5521_completed_named(*player, dungeon)),
            Condition::IsDay => self.state.day_night() == Some(DayNight::Day),
            Condition::IsNight => self.state.day_night() == Some(DayNight::Night),
            Condition::NeitherDayNorNight => self.state.day_night().is_none(),
            Condition::YourTurn | Condition::ExtraTurn => self.turn_fact(condition),
            Condition::PaidToIgnore => self
                .state
                .r6703_ignored
                .iter()
                .any(|(player, source)| *player == self.controller && *source == self.source),
            Condition::PaidToIgnoreBy(who) => {
                let payers = self.players(who)?;
                self.state
                    .r6703_ignored
                    .iter()
                    .any(|(player, source)| payers.contains(player) && *source == self.source)
            }
            Condition::Among(who) => self.among(who)?,
            Condition::StartingPlayer(who) => self.started(who)?,
            Condition::Step(named) => {
                crate::triggers::step_matches(*named, self.state.turn().step())
            }
            Condition::BeforeAttackers
            | Condition::Cle2BeforeCombatDamage
            | Condition::AfterBlockers => self.rmt1_moment(condition),
            Condition::InCombat => self.in_combat(),
            Condition::FirstCombat => self.in_combat() && self.state.turn().combats() == 1,
            Condition::FirstStep => !self.state.turn().step_began_again(),
            Condition::AttackedThisCombat(who) => self.r285_attacked_this_combat(who)?,
            Condition::SorceryTiming => {
                crate::priority::sorcery_timing(self.state, self.controller)
            }
            Condition::AfterCombat => self.state.turn().step() >= crate::turn::Step::Main2,
            Condition::TriggeringSticker(kind) => self.r378_triggering_sticker(*kind),
            Condition::Level { of, op, level } => self.level_holds(of, *op, *level)?,
            Condition::P158HadToAttack(what) => {
                let named = self.objects(what)?;
                !named.is_empty()
                    && named
                        .iter()
                        .all(|named| self.state.combat().p158_had_to_attack(named.id))
            }
            Condition::NewlyControlled(what) => {
                let named = self.objects(what)?;
                !named.is_empty()
                    && named.iter().all(|named| {
                        self.state
                            .object(named.id)
                            .filter(|object| object.counter() == named.counter)
                            .and_then(GameObject::permanent)
                            .is_some_and(|permanent| permanent.is_new_to(self.controller))
                            && controller_of(self.state, named.id) == Some(self.controller)
                    })
            }
        })
    }

    /// Whether the object is currently a creature, planeswalker or battle: what damage can be dealt to (CR 120.1).
    pub(crate) fn can_be_dealt_damage(&self, object: ObjectRef) -> bool {
        self.state
            .object(object.id)
            .filter(|o| o.counter() == object.counter && o.zone() == Zone::Battlefield)
            .and_then(|o| crate::characteristics::borrowed(self.state, o.id()))
            .is_some_and(|chars| {
                [CardType::Creature, CardType::Planeswalker, CardType::Battle]
                    .into_iter()
                    .any(|ty| chars.types.contains(ty))
            })
    }
}

/// How much of `spent` came from Treasures or from artifact sources, as `stat` names (CR 106.4a: mana knows its source).
fn r5511_spent_from(spent: &[mtg_cards::spend::SpentFrom], stat: StatKind) -> i64 {
    let wanted = |traits: &mtg_cards::spend::SpendTraits| match stat {
        StatKind::TreasureManaSpent => traits
            .subtypes
            .iter()
            .any(|subtype| subtype.0 == "Treasure"),
        _ => traits.types.contains(mtg_core::card::CardType::Artifact),
    };
    spent
        .iter()
        .filter(|from| wanted(&from.traits))
        .map(|from| i64::from(from.count))
        .sum()
}

/// Whether a mana symbol is a colored mana symbol (CR 107.4: it has a color; a hybrid symbol of two colors is one symbol).
/// The generic mana in the mana cost of what `seen` shows (CR 107.4b): its generic symbols and, on the stack, the value
/// of each {X}; none for a face-down object.
fn r107_generic_mana(seen: &Seen<'_>) -> Option<i64> {
    let card = seen.face_up()?;
    let printed = seen.mana_cost().map_or(0, |cost| {
        cost.symbols()
            .iter()
            .map(|symbol| match symbol {
                mtg_core::mana::ManaSymbol::Generic(amount) => i64::from(*amount),
                _ => 0,
            })
            .sum::<i64>()
    });
    let x = if seen.zone == Zone::Stack {
        i64::from(card.x_in_cost) * i64::from(seen.x)
    } else {
        0
    };
    Some(printed + x)
}

const fn r5511_is_colored(symbol: mtg_core::mana::ManaSymbol) -> bool {
    use mtg_core::mana::ManaSymbol;
    matches!(
        symbol,
        ManaSymbol::Colored(_)
            | ManaSymbol::Hybrid(..)
            | ManaSymbol::MonoHybrid(_)
            | ManaSymbol::Phyrexian(_)
            | ManaSymbol::HybridPhyrexian(..)
            | ManaSymbol::ColorlessHybrid(_)
            | ManaSymbol::MonoHybridPhyrexian(_)
            | ManaSymbol::ColorlessHybridPhyrexian(_)
    )
}

#[cfg(test)]
mod tests {
    //! Goal: references, selectors, amounts and conditions read the game as the rules say, an object that changed zones is read as it was when a snapshot of it exists, a target that an earlier step of the resolution moved away stays named while any other illegal target is ignored, and what the engine cannot evaluate yet refuses by name.
    use std::sync::Arc;

    use mtg_cards::CardDefinition;
    use mtg_cards::refs::{Bounds, Targetable};
    use mtg_core::card::{CardType, Supertype};
    use mtg_core::ids::ObjectId;
    use mtg_core::mana::ManaCost;
    use rstest::rstest;

    use super::*;
    use crate::counters::CountersChanged;
    use crate::events::{Event, StateRule, ZoneCause};
    use crate::fixtures::state;
    use crate::fold::apply_event;
    use crate::snapshot::snapshot;

    fn bear() -> Arc<CardDefinition> {
        Arc::new(
            CardDefinition::new("Bear")
                .with_type(CardType::Creature)
                .with_subtype("Bear")
                .with_mana_cost(ManaCost::parse("{1}{G}").unwrap())
                .with_power_toughness(2, 2),
        )
    }

    fn ogre() -> Arc<CardDefinition> {
        Arc::new(
            CardDefinition::new("Ogre")
                .with_type(CardType::Creature)
                .with_subtype("Ogre")
                .with_mana_cost(ManaCost::parse("{3}{R}").unwrap())
                .with_power_toughness(3, 4),
        )
    }

    fn relic() -> Arc<CardDefinition> {
        Arc::new(
            CardDefinition::new("Relic")
                .with_type(CardType::Artifact)
                .with_supertype(Supertype::Legendary)
                .with_mana_cost(ManaCost::parse("{2}").unwrap()),
        )
    }

    /// Seat 0 controls a Bear and a Relic, seat 1 an Ogre and a Bear; seat 0 has a Bear in hand.
    fn game() -> GameState {
        state(
            vec![vec![bear()], vec![]],
            vec![vec![bear(), relic()], vec![ogre(), bear()]],
        )
    }

    fn named(game: &GameState, name: &str, controller: usize) -> ObjectRef {
        game.zone(Zone::Battlefield)
            .iter()
            .filter_map(|id| game.object(*id))
            .find(|o| o.card().name == name && o.controller() == PlayerId::from_index(controller))
            .map(GameObject::reference)
            .unwrap()
    }

    fn scope(game: &GameState) -> Scope<'_> {
        Scope::announcing(game, PlayerId(0), named(game, "Relic", 0))
    }

    fn selector(json: &str) -> Selector {
        serde_json::from_str(json).unwrap()
    }

    /// What a selector matches on the battlefield, as names with the seat that controls each.
    fn matched(game: &GameState, json: &str) -> Vec<String> {
        scope(game)
            .matching(&selector(json))
            .unwrap()
            .into_iter()
            .map(|r| {
                let object = game.object(r.id).unwrap();
                format!("{} {}", object.card().name, object.controller().get())
            })
            .collect()
    }

    #[rstest]
    #[case::everything("[]", &["Bear 0", "Relic 0", "Ogre 1", "Bear 1"])]
    #[case::creatures(r#"[{"Type":"Creature"}]"#, &["Bear 0", "Ogre 1", "Bear 1"])]
    #[case::artifacts(r#"[{"Type":"Artifact"}]"#, &["Relic 0"])]
    #[case::controlled_by_you(r#"[{"ControlledBy":"You"}]"#, &["Bear 0", "Relic 0"])]
    #[case::controlled_by_opponents(r#"[{"ControlledBy":"Opponents"}]"#, &["Ogre 1", "Bear 1"])]
    #[case::owned_by_you_and_a_creature(r#"[{"OwnedBy":"You"},{"Type":"Creature"}]"#, &["Bear 0"])]
    #[case::other_than_the_source(r#"["Other"]"#, &["Bear 0", "Ogre 1", "Bear 1"])]
    #[case::only_the_source(r#"["This"]"#, &["Relic 0"])]
    #[case::a_subtype(r#"[{"Subtype":"Ogre"}]"#, &["Ogre 1"])]
    #[case::a_supertype(r#"[{"Supertype":"Legendary"}]"#, &["Relic 0"])]
    #[case::a_color(r#"[{"Color":"Green"}]"#, &["Bear 0", "Bear 1"])]
    #[case::colorless(r#"["Colorless"]"#, &["Relic 0"])]
    #[case::a_name(r#"[{"Named":"Ogre"}]"#, &["Ogre 1"])]
    #[case::power(r#"[{"Compare":{"stat":"Power","op":"Ge","to":3}}]"#, &["Ogre 1"])]
    #[case::mana_value(r#"[{"Compare":{"stat":"ManaValue","op":"Eq","to":2}}]"#, &["Bear 0", "Relic 0", "Bear 1"])]
    #[case::not(r#"[{"Not":{"Type":"Creature"}}]"#, &["Relic 0"])]
    #[case::any_of(r#"[{"AnyOf":[{"Subtype":"Ogre"},{"Type":"Artifact"}]}]"#, &["Relic 0", "Ogre 1"])]
    #[case::untapped(r#"["Untapped"]"#, &["Bear 0", "Relic 0", "Ogre 1", "Bear 1"])]
    #[case::tapped_is_none_here(r#"["Tapped"]"#, &[])]
    #[case::tokens_do_not_exist_yet(r#"["Token"]"#, &[])]
    #[case::attacking_is_none_out_of_combat(r#"["Attacking"]"#, &[])]
    #[case::blocking_is_none_out_of_combat(r#"["Blocking"]"#, &[])]
    #[case::a_keyword_nothing_has(r#"[{"HasKeyword":"Flying"}]"#, &[])]
    #[case::the_hand_instead(r#"[{"In":"Hand"}]"#, &["Bear 0"])]
    #[case::the_graveyard_is_empty(r#"[{"In":"Graveyard"}]"#, &[])]
    #[case::spells_are_on_the_stack(r#"["Spell"]"#, &[])]
    fn a_selector_matches_the_objects_that_satisfy_every_predicate(
        #[case] json: &str,
        #[case] expected: &[&str],
    ) {
        assert_eq!(matched(&game(), json), expected);
    }

    fn names(game: &GameState, targets: &[Target]) -> Vec<String> {
        targets
            .iter()
            .map(|t| match t {
                Target::Player(p) => format!("player {}", p.get()),
                Target::Object(o) => {
                    let object = game.object(o.id).unwrap();
                    format!("{} {}", object.card().name, object.controller().get())
                }
            })
            .collect()
    }

    #[rstest]
    #[case::you(r#""You""#, &["player 0"])]
    #[case::opponents(r#""Opponents""#, &["player 1"])]
    #[case::each_player(r#""EachPlayer""#, &["player 0", "player 1"])]
    #[case::this(r#""This""#, &["Relic 0"])]
    #[case::each(r#"{"Each":[{"Type":"Creature"},{"ControlledBy":"Opponents"}]}"#, &["Ogre 1", "Bear 1"])]
    #[case::controller_of(r#"{"ControllerOf":{"Each":[{"Named":"Ogre"}]}}"#, &["player 1"])]
    #[case::owner_of_several_once(r#"{"OwnerOf":{"Each":[{"Type":"Creature"}]}}"#, &["player 0", "player 1"])]
    #[case::a_source_with_no_host_names_nothing(r#""Attached""#, &[])]
    fn a_reference_names_its_players_and_objects(#[case] json: &str, #[case] expected: &[&str]) {
        let game = game();
        let reference: Ref = serde_json::from_str(json).unwrap();
        let found = scope(&game).refs(&reference).unwrap();
        assert_eq!(names(&game, &found), expected);
    }

    #[test]
    fn attached_names_the_host_of_the_source_while_it_is_the_object_it_was_attached_to() {
        let mut setup = crate::fixtures::setup(
            vec![vec![], vec![]],
            vec![vec![bear(), relic()], vec![ogre()]],
        );
        setup.players[0].battlefield[1].attached_to = Some((1, 0));
        let mut game = GameState::from_setup(&setup).unwrap();
        let relic = named(&game, "Relic", 0);
        let host = |game: &GameState| {
            let found = Scope::announcing(game, PlayerId(0), relic)
                .refs(&Ref::Attached)
                .unwrap();
            names(game, &found)
        };
        assert_eq!(host(&game), ["Ogre 1"]);
        // A host that leaves is a new object when it comes back, and the Relic is not attached to it.
        let ogre = named(&game, "Ogre", 1).id;
        for to in [Zone::Graveyard(PlayerId(1)), Zone::Battlefield] {
            let from = game.object(ogre).unwrap().zone();
            apply_event(
                &mut game,
                &Event::ZoneChanged {
                    object: ogre,
                    from,
                    to,
                    cause: crate::events::ZoneCause::Moved,
                },
            )
            .unwrap();
        }
        assert_eq!(host(&game), Vec::<String>::new());
    }

    #[rstest]
    #[case::both_left_together(true, true)]
    #[case::the_host_is_not_held(false, false)]
    fn a_host_that_left_with_the_source_is_read_as_it_was(#[case] held: bool, #[case] found: bool) {
        let mut setup = crate::fixtures::setup(
            vec![vec![], vec![]],
            vec![vec![bear(), relic()], vec![ogre()]],
        );
        setup.players[0].battlefield[1].attached_to = Some((1, 0));
        let mut game = GameState::from_setup(&setup).unwrap();
        let (relic, ogre) = (named(&game, "Relic", 0), named(&game, "Ogre", 1));
        let shots = [relic, ogre].map(|named| crate::snapshot::snapshot(&game, named.id).unwrap());
        for (gone, seat) in [(relic, 0), (ogre, 1)] {
            let left = Event::ZoneChanged {
                object: gone.id,
                from: Zone::Battlefield,
                to: Zone::Graveyard(PlayerId(seat)),
                cause: crate::events::ZoneCause::Destroyed,
            };
            apply_event(&mut game, &left).unwrap();
        }
        let mut scope = Scope::announcing(&game, PlayerId(0), relic);
        scope.snapshots = shots.iter().take(1 + usize::from(held)).collect();
        assert_eq!(scope.host(), found.then_some(ogre));
    }

    #[test]
    fn opponents_and_each_player_follow_turn_order_from_the_active_player() {
        let game = state(vec![vec![], vec![], vec![]], vec![vec![], vec![], vec![]]);
        let scope = Scope::announcing(
            &game,
            PlayerId(1),
            ObjectRef {
                id: ObjectId(0),
                counter: 0,
            },
        );
        let seats = |reference: &str| -> Vec<u64> {
            scope
                .players(&serde_json::from_str(reference).unwrap())
                .unwrap()
                .iter()
                .map(|p| p.get())
                .collect()
        };
        // Seat 0 is the active player, so it comes first even for a spell of seat 1's.
        assert_eq!(seats(r#""EachPlayer""#), [0, 1, 2]);
        assert_eq!(seats(r#""Opponents""#), [0, 2]);
        assert_eq!(seats(r#""You""#), [1]);
    }

    #[rstest]
    #[case::fixed("3", 3)]
    #[case::negative("-2", -2)]
    #[case::count(r#"{"Count":[{"Type":"Creature"}]}"#, 3)]
    #[case::count_yours(r#"{"Count":[{"Type":"Creature"},{"ControlledBy":"You"}]}"#, 1)]
    #[case::power_of_an_object(r#"{"Stat":{"of":{"Each":[{"Named":"Ogre"}]},"stat":"Power"}}"#, 3)]
    #[case::toughness_of_the_source_which_has_none(
        r#"{"Stat":{"of":"This","stat":"Toughness"}}"#,
        0
    )]
    #[case::mana_value(r#"{"Stat":{"of":{"Each":[{"Named":"Ogre"}]},"stat":"ManaValue"}}"#, 4)]
    #[case::life(r#"{"Life":"You"}"#, 20)]
    #[case::players_other_than_you(r#"{"Players":"Opponents"}"#, 1)]
    #[case::lowest_life_of_everyone(r#"{"LowestLife":"EachPlayer"}"#, 20)]
    #[case::highest_life_of_the_opponents(r#"{"HighestLife":"Opponents"}"#, 20)]
    #[case::lowest_life_of_no_one(r#"{"LowestLife":{"Each":[{"Named":"Nobody"}]}}"#, 2_147_483_647)]
    #[case::highest_life_of_no_one(r#"{"HighestLife":{"Each":[{"Named":"Nobody"}]}}"#, -2_147_483_648)]
    #[case::lowest_hand_of_no_one(r#"{"LowestHand":{"Each":[{"Named":"Nobody"}]}}"#, 2_147_483_647)]
    #[case::lowest_hand_of_everyone(r#"{"LowestHand":"EachPlayer"}"#, 0)]
    #[case::no_life_lost_outside_a_resolution(r#""LifeLostThisWay""#, 0)]
    #[case::sum(r#"{"Sum":[2,{"Count":[{"Type":"Artifact"}]},-1]}"#, 2)]
    #[case::greatest_power(r#"{"Greatest":{"of":[{"Type":"Creature"}],"stat":"Power"}}"#, 3)]
    #[case::greatest_of_yours(
        r#"{"Greatest":{"of":[{"Type":"Creature"},{"ControlledBy":"You"}],"stat":"ManaValue"}}"#,
        2
    )]
    #[case::greatest_toughness_of_everything(r#"{"Greatest":{"of":[],"stat":"Toughness"}}"#, 4)]
    #[case::greatest_of_the_hand(r#"{"Greatest":{"of":[{"In":"Hand"}],"stat":"ManaValue"}}"#, 2)]
    #[case::greatest_of_nothing(r#"{"Greatest":{"of":[{"Named":"Nobody"}],"stat":"Power"}}"#, 0)]
    #[case::greatest_of_what_has_no_power(
        r#"{"Greatest":{"of":[{"Type":"Artifact"}],"stat":"Power"}}"#,
        0
    )]
    #[case::total_power(r#"{"Total":{"of":[{"Type":"Creature"}],"stat":"Power"}}"#, 7)]
    #[case::total_toughness_of_yours(
        r#"{"Total":{"of":[{"Type":"Creature"},{"ControlledBy":"You"}],"stat":"Toughness"}}"#,
        2
    )]
    #[case::total_mana_value_of_everything(r#"{"Total":{"of":[],"stat":"ManaValue"}}"#, 10)]
    #[case::total_of_nothing(r#"{"Total":{"of":[{"Named":"Nobody"}],"stat":"Power"}}"#, 0)]
    #[case::card_types_of_everything(r#"{"CardTypes":[]}"#, 2)]
    #[case::card_types_of_creatures(r#"{"CardTypes":[{"Type":"Creature"}]}"#, 1)]
    #[case::card_types_of_yours(r#"{"CardTypes":[{"ControlledBy":"You"}]}"#, 2)]
    #[case::card_types_of_theirs(r#"{"CardTypes":[{"ControlledBy":"Opponents"}]}"#, 1)]
    #[case::card_types_of_the_hand(r#"{"CardTypes":[{"In":"Hand"}]}"#, 1)]
    #[case::card_types_of_nothing(r#"{"CardTypes":[{"Named":"Nobody"}]}"#, 0)]
    #[case::no_targets_chosen(r#"{"TargetCount":0}"#, 0)]
    #[case::twice_the_creatures(r#"{"Times":{"by":2,"of":{"Count":[{"Type":"Creature"}]}}}"#, 6)]
    #[case::minus_the_creatures_you_control(
        r#"{"Times":{"by":-1,"of":{"Count":[{"Type":"Creature"},{"ControlledBy":"You"}]}}}"#,
        -1
    )]
    #[case::times_zero_things(r#"{"Times":{"by":3,"of":{"Count":[{"Type":"Land"}]}}}"#, 0)]
    #[case::times_the_opponents(r#"{"Times":{"by":2,"of":{"Players":"Opponents"}}}"#, 2)]
    #[case::half_of_your_life(r#"{"Half":{"of":{"Life":"You"},"up":true}}"#, 10)]
    #[case::half_an_odd_count_rounded_up(
        r#"{"Half":{"of":{"Count":[{"Type":"Creature"}]},"up":true}}"#,
        2
    )]
    #[case::half_an_odd_count_rounded_down(
        r#"{"Half":{"of":{"Count":[{"Type":"Creature"}]},"up":false}}"#,
        1
    )]
    #[case::half_of_less_than_nothing(r#"{"Half":{"of":-5,"up":true}}"#, 0)]
    #[case::half_of_one(r#"{"Half":{"of":1,"up":true}}"#, 1)]
    #[case::cards_in_your_hand(r#"{"Count":[{"In":"Hand"},{"OwnedBy":"You"}]}"#, 1)]
    #[case::cards_in_your_graveyard(r#"{"Count":[{"In":"Graveyard"},{"OwnedBy":"You"}]}"#, 0)]
    #[case::each_opponents_creatures(
        r#"{"Count":[{"Type":"Creature"},{"ControlledBy":"Opponents"}]}"#,
        2
    )]
    #[case::the_most_one_player_controls(
        r#"{"Largest":{"who":"EachPlayer","of":[{"Type":"Creature"}]}}"#,
        2
    )]
    #[case::the_most_an_opponent_controls_of_anything(
        r#"{"Largest":{"who":"Opponents","of":[]}}"#,
        2
    )]
    #[case::the_most_said_for_you(
        r#"{"Largest":{"who":"EachPlayer","of":[{"Type":"Creature"},{"ControlledBy":"You"}]}}"#,
        2
    )]
    #[case::the_most_an_opponent_holds(
        r#"{"Largest":{"who":"Opponents","of":[{"In":"Hand"}]}}"#,
        0
    )]
    #[case::the_most_a_player_holds(r#"{"Largest":{"who":"EachPlayer","of":[{"In":"Hand"}]}}"#, 1)]
    #[case::the_fewest_one_player_controls(
        r#"{"Smallest":{"who":"EachPlayer","of":[{"Type":"Creature"}]}}"#,
        1
    )]
    fn an_amount_is_the_number_it_stands_for(#[case] json: &str, #[case] expected: i64) {
        let game = game();
        let amount: Amount = serde_json::from_str(json).unwrap();
        assert_eq!(scope(&game).amount(&amount), Ok(expected));
    }

    #[rstest]
    #[case::no_roll_yet(&[], [0, 0, 0])]
    #[case::one_die(&[4], [4, 4, 0])]
    #[case::the_chosen_die_last(&[2, 5], [5, 5, 2])]
    #[case::a_later_roll(&[2, 5, 6], [6, 6, 5])]
    fn c11e_a_die_result_reads_the_dice_the_resolution_logged(
        #[case] rolls: &[u32],
        #[case] expected: [i64; 3],
    ) {
        let mut game = game();
        let source = game.zone(Zone::Battlefield)[0];
        game.resolving = Some(crate::resolve::Resolving::begin(source));
        for result in rolls {
            let rolled = Event::DieRolled {
                player: PlayerId(0),
                sides: 6,
                result: *result,
                natural: None,
            };
            apply_event(&mut game, &rolled).unwrap();
        }
        let read = |which: &str| {
            scope(&game)
                .amount(&serde_json::from_str(&format!(r#"{{"DieResult":"{which}"}}"#)).unwrap())
        };
        assert_eq!(
            [read("Only"), read("Chosen"), read("Other")],
            expected.map(Ok)
        );
    }

    #[rstest]
    #[case::nothing_rolled(&[], &[(6, 0), (1, 0)])]
    #[case::one_six(&[(0, 6)], &[(6, 1), (5, 0)])]
    #[case::a_six_by_another_player(&[(1, 6)], &[(6, 0)])]
    #[case::two_sixes_and_a_twenty(&[(0, 6), (0, 20), (0, 6)], &[(6, 2), (20, 1), (2, 0)])]
    fn r6402_the_dice_a_player_rolled_this_turn_are_kept_by_result(
        #[case] rolls: &[(u64, u32)],
        #[case] expected: &[(u32, i64)],
    ) {
        let mut game = game();
        for (seat, result) in rolls {
            apply_event(
                &mut game,
                &Event::DieRolled {
                    player: PlayerId(*seat),
                    sides: 20,
                    result: *result,
                    natural: None,
                },
            )
            .unwrap();
        }
        for (result, count) in expected {
            let amount: Amount = serde_json::from_str(&format!(
                r#"{{"Tallied":{{"who":"You","what":{{"R6402Rolled":{result}}}}}}}"#
            ))
            .unwrap();
            assert_eq!(scope(&game).amount(&amount), Ok(*count), "a {result}");
        }
    }

    #[test]
    fn a_count_is_read_from_the_state_the_earlier_steps_left() {
        let mut game = game();
        let creatures: Amount = serde_json::from_str(r#"{"Count":[{"Type":"Creature"}]}"#).unwrap();
        let twice: Amount =
            serde_json::from_str(r#"{"Times":{"by":2,"of":{"Count":[{"Type":"Creature"}]}}}"#)
                .unwrap();
        assert_eq!(scope(&game).amount(&creatures), Ok(3));
        let ogre = named(&game, "Ogre", 1);
        apply_event(
            &mut game,
            &Event::ZoneChanged {
                object: ogre.id,
                from: Zone::Battlefield,
                to: Zone::Graveyard(PlayerId(1)),
                cause: ZoneCause::Destroyed,
            },
        )
        .unwrap();
        assert_eq!(scope(&game).amount(&creatures), Ok(2), "the Ogre died");
        assert_eq!(scope(&game).amount(&twice), Ok(4));
        let yours = |json: &str| scope(&game).amount(&serde_json::from_str(json).unwrap());
        assert_eq!(
            yours(r#"{"Count":[{"In":"Graveyard"},{"OwnedBy":"Opponents"}]}"#),
            Ok(1),
            "the Ogre is in its owner's graveyard"
        );
    }

    #[rstest]
    #[case::two_seats(2, 1)]
    #[case::three_seats(3, 2)]
    #[case::four_seats(4, 3)]
    fn for_each_opponent_counts_the_seats_other_than_the_controller(
        #[case] seats: usize,
        #[case] opponents: i64,
    ) {
        let game = state(
            vec![vec![]; seats],
            (0..seats).map(|_| vec![bear()]).collect(),
        );
        let scope = Scope::announcing(&game, PlayerId(0), named(&game, "Bear", 0));
        let count = |json: &str| scope.amount(&serde_json::from_str(json).unwrap());
        assert_eq!(count(r#"{"Players":"Opponents"}"#), Ok(opponents));
        assert_eq!(
            count(r#"{"Times":{"by":-3,"of":{"Players":"Opponents"}}}"#),
            Ok(-3 * opponents)
        );
        let seats = i64::try_from(seats).unwrap();
        assert_eq!(count(r#"{"Count":[{"Type":"Creature"}]}"#), Ok(seats));
        assert_eq!(
            count(r#"{"Count":[{"Type":"Creature"},{"ControlledBy":"You"}]}"#),
            Ok(1)
        );
        assert_eq!(
            count(r#"{"Count":[{"Type":"Creature"},{"ControlledBy":"Opponents"}]}"#),
            Ok(opponents)
        );
    }

    #[rstest]
    #[case::divided(
        r#""Divided""#,
        "a divided amount outside the damage or counters it divides"
    )]
    #[case::even_share(
        r#"{"EvenShare":4}"#,
        "a divided amount outside the damage or counters it divides"
    )]
    fn what_the_engine_cannot_evaluate_yet_says_what_it_lacks(
        #[case] json: &str,
        #[case] lacks: &'static str,
    ) {
        let game = game();
        let amount: Amount = serde_json::from_str(json).unwrap();
        assert_eq!(
            scope(&game).amount(&amount),
            Err(ResolveError::Unsupported(lacks))
        );
    }

    #[rstest]
    #[case::not_kicked(r#""Kicked""#, Ok(false))]
    #[case::your_turn(r#""YourTurn""#, Ok(true))]
    #[case::not(r#"{"Not":"YourTurn"}"#, Ok(false))]
    #[case::all(
        r#"{"All":["YourTurn",{"Compare":{"left":{"Life":"You"},"op":"Ge","right":20}}]}"#,
        Ok(true)
    )]
    #[case::all_with_one_false(
        r#"{"All":["YourTurn",{"Compare":{"left":{"Life":"You"},"op":"Gt","right":20}}]}"#,
        Ok(false)
    )]
    #[case::any(
        r#"{"Any":[{"Not":"YourTurn"},{"Compare":{"left":1,"op":"Lt","right":2}}]}"#,
        Ok(true)
    )]
    #[case::matches(
        r#"{"Matches":{"subject":{"Each":[{"Named":"Ogre"}]},"selector":[{"Type":"Creature"}]}}"#,
        Ok(true)
    )]
    #[case::does_not_match(
        r#"{"Matches":{"subject":{"Each":[{"Named":"Ogre"}]},"selector":[{"Color":"Green"}]}}"#,
        Ok(false)
    )]
    fn a_condition_is_true_or_false_or_unsupported(
        #[case] json: &str,
        #[case] expected: Result<bool, &'static str>,
    ) {
        let game = game();
        let condition: Condition = serde_json::from_str(json).unwrap();
        assert_eq!(
            scope(&game).holds(&condition),
            expected.map_err(ResolveError::Unsupported)
        );
    }

    #[test]
    fn departed_names_a_moved_object_as_it_was_and_its_controller_is_the_last_known_one() {
        // CR 400.7, 608.2h: "its controller" of a permanent that was destroyed is the one who controlled it, not its owner.
        let mut game = game();
        let old = named(&game, "Ogre", 1);
        let mut shot = snapshot(&game, old.id).unwrap();
        shot.controller = PlayerId(0);
        apply_event(
            &mut game,
            &Event::ZoneChanged {
                object: old.id,
                from: Zone::Battlefield,
                to: Zone::Graveyard(PlayerId(1)),
                cause: ZoneCause::Destroyed,
            },
        )
        .unwrap();
        let new = ObjectRef {
            id: old.id,
            counter: old.counter + 1,
        };
        let bindings: Bindings = [("it".to_owned(), vec![Target::Object(new)])].into();
        let seats = |scope: &Scope<'_>, json: &str| -> Vec<PlayerId> {
            scope
                .players(&serde_json::from_str::<Ref>(json).unwrap())
                .unwrap()
        };
        let before = r#"{"ControllerOf":{"Departed":{"Bound":"it"}}}"#;
        let mut scope = scope(&game);
        scope.bindings = &bindings;
        assert_eq!(
            seats(&scope, before),
            [],
            "without a record of the move there is nobody"
        );
        let departed = [shot];
        scope.departed = &departed;
        scope.snapshots = vec![&departed[0]];
        assert_eq!(seats(&scope, before), [PlayerId(0)]);
        assert_eq!(
            seats(&scope, r#"{"ControllerOf":{"Bound":"it"}}"#),
            [PlayerId(1)],
            "the card now in the graveyard answers to its owner"
        );
        // CR 603.10a: a "dies" trigger reads the creature its event saw leave.
        let mut cause = crate::abilities::Cause {
            subjects: vec![Target::Object(new)],
            snapshots: departed.to_vec(),
            ..crate::abilities::Cause::default()
        };
        scope.departed = &[];
        let seen = cause.clone();
        scope.cause = Some(&seen);
        let died = r#"{"ControllerOf":{"Departed":"Triggering"}}"#;
        assert_eq!(seats(&scope, died), [PlayerId(0)]);
        cause.snapshots.clear();
        scope.cause = Some(&cause);
        assert_eq!(seats(&scope, died), []);
    }

    #[test]
    fn an_object_that_changed_zones_is_a_new_object_and_the_old_one_is_read_from_its_snapshot() {
        let mut game = game();
        let old = named(&game, "Ogre", 1);
        let mut shot = snapshot(&game, old.id).unwrap();
        // The ogre was bigger when it died than its card says.
        shot.characteristics.power = Some(7);
        apply_event(
            &mut game,
            &Event::ZoneChanged {
                object: old.id,
                from: Zone::Battlefield,
                to: Zone::Graveyard(PlayerId(1)),
                cause: ZoneCause::Destroyed,
            },
        )
        .unwrap();
        assert_eq!(game.object(old.id).unwrap().counter(), 1);
        let bindings: Bindings = [("ogre".to_owned(), vec![Target::Object(old)])].into();
        let power = |scope: &Scope<'_>| -> i64 {
            let amount: Amount =
                serde_json::from_str(r#"{"Stat":{"of":{"Bound":"ogre"},"stat":"Power"}}"#).unwrap();
            scope.amount(&amount).unwrap()
        };
        let creatures = selector(r#"[{"Type":"Creature"}]"#);
        let mut scope = scope(&game);
        scope.bindings = &bindings;
        assert_eq!(
            power(&scope),
            0,
            "without a snapshot there is nothing to read"
        );
        assert!(!scope.selects(&creatures, old).unwrap());
        scope.snapshots = vec![&shot];
        assert_eq!(power(&scope), 7, "the snapshot says what it was");
        assert!(
            scope.selects(&creatures, old).unwrap(),
            "it was a creature when it left"
        );
        // Its controller as it was, too.
        let seats: Ref = serde_json::from_str(r#"{"ControllerOf":{"Bound":"ogre"}}"#).unwrap();
        assert_eq!(scope.players(&seats).unwrap(), [PlayerId(1)]);
    }

    #[test]
    fn a_target_an_earlier_step_moved_stays_named_and_is_read_as_it_was() {
        let mut game = game();
        let (ogre, bear) = (named(&game, "Ogre", 1), named(&game, "Bear", 1));
        let mut shot = snapshot(&game, ogre.id).unwrap();
        shot.characteristics.power = Some(7);
        let choices = Choices {
            targets: vec![vec![Target::Object(ogre), Target::Object(bear)]],
            ..Choices::default()
        };
        let specs = [TargetSpec {
            what: Targetable::Object(selector(r#"[{"Type":"Creature"}]"#)),
            bounds: Bounds::default(),
            divide: None,
        }];
        for object in [ogre, bear] {
            apply_event(
                &mut game,
                &Event::ZoneChanged {
                    object: object.id,
                    from: Zone::Battlefield,
                    to: Zone::Exile,
                    cause: ZoneCause::Exiled,
                },
            )
            .unwrap();
        }
        let mut scope = scope(&game);
        scope.choices = &choices;
        scope.specs = specs.iter().collect();
        let first = Ref::Target(0);
        assert_eq!(
            scope.refs(&first).unwrap(),
            [],
            "both left the battlefield, so neither is a legal target now"
        );
        let departed = [shot];
        scope.departed = &departed;
        scope.snapshots = vec![&departed[0]];
        assert_eq!(
            scope.refs(&first).unwrap(),
            [Target::Object(ogre)],
            "the step that moved the Ogre keeps it named; the Bear is only illegal"
        );
        let power: Amount =
            serde_json::from_str(r#"{"Stat":{"of":{"Target":0},"stat":"Power"}}"#).unwrap();
        assert_eq!(scope.amount(&power), Ok(7), "its power as it was");
        let seats: Ref = serde_json::from_str(r#"{"ControllerOf":{"Target":0}}"#).unwrap();
        assert_eq!(scope.players(&seats).unwrap(), [PlayerId(1)]);
        assert_eq!(scope.amount(&Amount::TargetCount(0)), Ok(1));
    }

    #[test]
    fn live_objects_are_the_named_objects_still_there_each_once() {
        let mut game = game();
        let (ogre, bear) = (named(&game, "Ogre", 1), named(&game, "Bear", 1));
        let bindings: Bindings = [(
            "them".to_owned(),
            vec![
                Target::Object(ogre),
                Target::Object(bear),
                Target::Object(ogre),
                Target::Player(PlayerId(1)),
            ],
        )]
        .into();
        apply_event(
            &mut game,
            &Event::ZoneChanged {
                object: bear.id,
                from: Zone::Battlefield,
                to: Zone::Exile,
                cause: ZoneCause::Exiled,
            },
        )
        .unwrap();
        let mut scope = scope(&game);
        scope.bindings = &bindings;
        let them: Ref = serde_json::from_str(r#"{"Bound":"them"}"#).unwrap();
        let live: Vec<ObjectId> = scope
            .live_objects(&them)
            .unwrap()
            .iter()
            .map(|object| object.id())
            .collect();
        assert_eq!(live, [ogre.id]);
    }

    #[test]
    fn the_cause_of_a_trigger_is_what_triggering_names() {
        let game = game();
        let cause = crate::abilities::Cause {
            r115_causer: None,
            r121_made: Vec::new(),
            dealers: Vec::new(),
            subjects: vec![Target::Player(PlayerId(1))],
            snapshots: Vec::new(),
            amount: 0,
            source: None,
            against: None,
            counters: Vec::new(),
            r111_paid: Vec::new(),
            bound: Vec::new(),
            r113_spent_from: Vec::new(),
            event: None,
            ability: None,
        };
        let mut scope = scope(&game);
        let triggering: Ref = serde_json::from_str(r#""Triggering""#).unwrap();
        assert!(matches!(
            scope.refs(&triggering),
            Err(ResolveError::Invalid(_))
        ));
        scope.cause = Some(&cause);
        assert_eq!(scope.players(&triggering).unwrap(), [PlayerId(1)]);
    }

    #[rstest]
    #[case::not_moved(&[], ZoneKind::Graveyard, true)]
    #[case::moved_once_to_the_zone(&[Zone::Graveyard(PlayerId(1))], ZoneKind::Graveyard, false)]
    #[case::moved_once_elsewhere(&[Zone::Exile], ZoneKind::Graveyard, true)]
    #[case::moved_twice(&[Zone::Graveyard(PlayerId(1)), Zone::Exile], ZoneKind::Exile, true)]
    #[case::returned_to_the_battlefield(&[Zone::Graveyard(PlayerId(1)), Zone::Battlefield], ZoneKind::Battlefield, true)]
    fn the_object_one_move_on_is_nobody_unless_it_moved_once_into_the_zone(
        #[case] moves: &[Zone],
        #[case] zone: ZoneKind,
        #[case] nobody: bool,
    ) {
        let mut game = game();
        let ogre = named(&game, "Ogre", 1);
        let mut from = Zone::Battlefield;
        for to in moves {
            apply_event(
                &mut game,
                &Event::ZoneChanged {
                    object: ogre.id,
                    from,
                    to: *to,
                    cause: ZoneCause::Moved,
                },
            )
            .unwrap();
            from = *to;
        }
        let bound: Bindings = [("it".to_owned(), vec![Target::Object(ogre)])].into();
        let mut scope = scope(&game);
        scope.bindings = &bound;
        let arrived = Ref::Arrived {
            of: Box::new(Ref::Bound("it".to_owned())),
            zone,
        };
        let found = scope.objects(&arrived).unwrap();
        assert_eq!(found.is_empty(), nobody);
        if let [now] = found.as_slice() {
            assert_eq!(now.counter, ogre.counter + 1);
        }
    }

    #[rstest]
    #[case::kept_as_arrived(true, ZoneKind::Battlefield, false)]
    #[case::never_moved(false, ZoneKind::Battlefield, true)]
    #[case::kept_but_another_zone(true, ZoneKind::Graveyard, true)]
    fn a_name_a_move_renewed_still_finds_the_permanent_that_arrived(
        #[case] kept: bool,
        #[case] zone: ZoneKind,
        #[case] nobody: bool,
    ) {
        let game = game();
        let ogre = named(&game, "Ogre", 1);
        let mut bound: Bindings = [("it".to_owned(), vec![Target::Object(ogre)])].into();
        if kept {
            bound.insert(
                crate::resolve::R4007_ARRIVED.to_owned(),
                vec![Target::Object(ogre)],
            );
        }
        let mut scope = scope(&game);
        scope.bindings = &bound;
        let arrived = Ref::Arrived {
            of: Box::new(Ref::Bound("it".to_owned())),
            zone,
        };
        let found = scope.objects(&arrived).unwrap();
        assert_eq!(found.is_empty(), nobody);
        if let [now] = found.as_slice() {
            assert_eq!(*now, ogre);
        }
    }

    #[test]
    fn what_the_event_went_against_reads_empty_without_a_cause_or_a_target() {
        let game = game();
        let against: Ref = serde_json::from_str(r#""Against""#).unwrap();
        let mut scope = scope(&game);
        assert_eq!(scope.refs(&against), Ok(Vec::new()));
        let none = crate::abilities::Cause::default();
        scope.cause = Some(&none);
        assert_eq!(scope.refs(&against), Ok(Vec::new()));
        let some = crate::abilities::Cause {
            against: Some(Target::Player(PlayerId(1))),
            ..none.clone()
        };
        scope.cause = Some(&some);
        assert_eq!(scope.players(&against).unwrap(), [PlayerId(1)]);
    }

    #[test]
    fn a_name_nothing_bound_is_an_empty_set() {
        let game = game();
        let ghost: Ref = serde_json::from_str(r#"{"Bound":"ghost"}"#).unwrap();
        assert_eq!(scope(&game).refs(&ghost).unwrap().len(), 0);
    }

    #[test]
    fn only_creatures_planeswalkers_and_battles_can_be_dealt_damage() {
        let game = game();
        let scope = scope(&game);
        assert!(scope.can_be_dealt_damage(named(&game, "Bear", 0)));
        assert!(!scope.can_be_dealt_damage(named(&game, "Relic", 0)));
        let in_hand = game
            .object(game.zone(Zone::Hand(PlayerId(0)))[0])
            .unwrap()
            .reference();
        assert!(!scope.can_be_dealt_damage(in_hand));
        let stale = ObjectRef {
            counter: 9,
            ..named(&game, "Bear", 0)
        };
        assert!(!scope.can_be_dealt_damage(stale));
    }

    /// Seat 0's Bear has two +1/+1 counters and a charge counter, seat 1's Ogre a -1/-1 counter; seat 0 has three poison
    /// counters and seat 1 four energy counters.
    fn counted() -> GameState {
        let mut game = game();
        let (bear, ogre) = (named(&game, "Bear", 0), named(&game, "Ogre", 1));
        for (on, counter, delta) in [
            (Target::Object(bear), CounterKind::PlusOnePlusOne, 2),
            (Target::Object(bear), CounterKind::Charge, 1),
            (Target::Object(ogre), CounterKind::MinusOneMinusOne, 1),
            (Target::Player(PlayerId(0)), CounterKind::Poison, 3),
            (
                Target::Player(PlayerId(1)),
                CounterKind::Other("energy".into()),
                4,
            ),
        ] {
            let event = Event::CountersChanged(CountersChanged { on, counter, delta });
            apply_event(&mut game, &event).unwrap();
        }
        game
    }

    const MY_BEAR: &str = r#"{"Each":[{"Named":"Bear"},{"ControlledBy":"You"}]}"#;

    #[rstest]
    #[case::the_object_has_two(MY_BEAR, r#""+1/+1""#, 2)]
    #[case::of_another_kind(MY_BEAR, r#""charge""#, 1)]
    #[case::of_a_kind_it_lacks(MY_BEAR, r#""-1/-1""#, 0)]
    #[case::another_object(r#"{"Each":[{"Named":"Ogre"}]}"#, r#""-1/-1""#, 1)]
    #[case::the_source_holds_none("\"This\"", r#""+1/+1""#, 0)]
    #[case::all_the_objects_named_add_up(r#"{"Each":[{"Type":"Creature"}]}"#, r#""+1/+1""#, 2)]
    #[case::a_player_you(r#""You""#, r#""poison""#, 3)]
    #[case::a_named_kind(r#""Opponents""#, r#"{"Other":"energy"}"#, 4)]
    #[case::each_player_adds_up(r#""EachPlayer""#, r#""poison""#, 3)]
    #[case::a_player_without_any(r#""Opponents""#, r#""poison""#, 0)]
    #[case::nothing_named(r#"{"Each":[{"Named":"Nobody"}]}"#, r#""poison""#, 0)]
    fn counters_are_the_number_the_object_or_player_holds(
        #[case] on: &str,
        #[case] counter: &str,
        #[case] expected: i64,
    ) {
        let game = counted();
        let json = format!(r#"{{"Counters":{{"on":{on},"counter":{counter}}}}}"#);
        let amount: Amount = serde_json::from_str(&json).unwrap();
        assert_eq!(scope(&game).amount(&amount), Ok(expected));
        let condition = format!(r#"{{"Compare":{{"left":{json},"op":"Ge","right":1}}}}"#);
        let condition: Condition = serde_json::from_str(&condition).unwrap();
        assert_eq!(scope(&game).holds(&condition), Ok(expected >= 1));
    }

    #[rstest]
    #[case::c10_any_two_kinds(MY_BEAR, 3)]
    #[case::c10_any_one_kind(r#"{"Each":[{"Named":"Ogre"}]}"#, 1)]
    #[case::c10_any_none_on_the_source("\"This\"", 0)]
    #[case::c10_any_all_objects(r#"{"Each":[{"Type":"Creature"}]}"#, 4)]
    #[case::c10_any_a_player(r#""You""#, 3)]
    #[case::c10_any_each_player(r#""EachPlayer""#, 7)]
    fn c10_any_counters_add_up_every_kind(#[case] on: &str, #[case] expected: i64) {
        let amount: Amount = serde_json::from_str(&format!(r#"{{"AnyCounters":{on}}}"#)).unwrap();
        assert_eq!(scope(&counted()).amount(&amount), Ok(expected));
    }

    #[rstest]
    #[case::a_plus_counter(r#"[{"HasCounter":"+1/+1"}]"#, &["Bear 0"])]
    #[case::a_charge_counter(r#"[{"HasCounter":"charge"}]"#, &["Bear 0"])]
    #[case::a_minus_counter(r#"[{"HasCounter":"-1/-1"}]"#, &["Ogre 1"])]
    #[case::a_kind_nothing_has(r#"[{"HasCounter":"loyalty"}]"#, &[])]
    #[case::no_plus_counter(r#"[{"Type":"Creature"},{"Not":{"HasCounter":"+1/+1"}}]"#, &["Ogre 1", "Bear 1"])]
    #[case::either_kind(r#"[{"AnyOf":[{"HasCounter":"+1/+1"},{"HasCounter":"-1/-1"}]}]"#, &["Bear 0", "Ogre 1"])]
    #[case::with_the_rest_of_the_selector(r#"[{"ControlledBy":"Opponents"},{"HasCounter":"+1/+1"}]"#, &[])]
    #[case::count_at_least_two(r#"[{"CounterCount":{"kind":"+1/+1","op":"Ge","to":2}}]"#, &["Bear 0"])]
    #[case::count_at_least_three(r#"[{"CounterCount":{"kind":"+1/+1","op":"Ge","to":3}}]"#, &[])]
    #[case::count_fewer_than_two_includes_none(
        r#"[{"Type":"Creature"},{"CounterCount":{"kind":"+1/+1","op":"Lt","to":2}}]"#,
        &["Ogre 1", "Bear 1"]
    )]
    #[case::count_exactly_zero(
        r#"[{"Type":"Creature"},{"CounterCount":{"kind":"+1/+1","op":"Eq","to":0}}]"#,
        &["Ogre 1", "Bear 1"]
    )]
    #[case::count_of_another_kind(r#"[{"CounterCount":{"kind":"-1/-1","op":"Eq","to":1}}]"#, &["Ogre 1"])]
    #[case::c10_any_kind(r#"["HasAnyCounter"]"#, &["Bear 0", "Ogre 1"])]
    #[case::c10_any_none(r#"[{"Type":"Creature"},{"Not":"HasAnyCounter"}]"#, &["Bear 1"])]
    #[case::c10_any_of_yours(r#"[{"ControlledBy":"You"},"HasAnyCounter"]"#, &["Bear 0"])]
    fn a_selector_over_counters_matches_the_permanents_that_hold_some(
        #[case] json: &str,
        #[case] expected: &[&str],
    ) {
        assert_eq!(matched(&counted(), json), expected);
    }

    #[test]
    fn the_counters_of_an_object_that_left_are_read_from_its_snapshot() {
        let mut game = counted();
        let old = named(&game, "Bear", 0);
        let shot = snapshot(&game, old.id).unwrap();
        assert_eq!(
            shot.counters,
            [(CounterKind::PlusOnePlusOne, 2), (CounterKind::Charge, 1)]
        );
        apply_event(
            &mut game,
            &Event::ZoneChanged {
                object: old.id,
                from: Zone::Battlefield,
                to: Zone::Graveyard(PlayerId(0)),
                cause: ZoneCause::Destroyed,
            },
        )
        .unwrap();
        let bindings: Bindings = [("bear".to_owned(), vec![Target::Object(old)])].into();
        let plus: Amount =
            serde_json::from_str(r#"{"Counters":{"on":{"Bound":"bear"},"counter":"+1/+1"}}"#)
                .unwrap();
        let selector = selector(r#"[{"HasCounter":"charge"}]"#);
        let mut scope = scope(&game);
        scope.bindings = &bindings;
        assert_eq!(
            scope.amount(&plus),
            Ok(0),
            "the new object holds none and nothing says otherwise"
        );
        assert!(!scope.selects(&selector, old).unwrap());
        scope.snapshots = vec![&shot];
        assert_eq!(scope.amount(&plus), Ok(2), "the snapshot says what it held");
        assert!(scope.selects(&selector, old).unwrap());
    }

    fn walker() -> Arc<CardDefinition> {
        Arc::new(
            CardDefinition::new("Walker")
                .with_type(CardType::Planeswalker)
                .with_loyalty(4),
        )
    }

    /// Seat 0 controls a Walker with 3 loyalty counters (printed 4), a Bear and a Relic; a second Walker waits in its hand.
    fn walkers() -> GameState {
        let mut game = state(
            vec![vec![walker()], vec![]],
            vec![vec![walker(), bear(), relic()], vec![ogre()]],
        );
        let on = Target::Object(named(&game, "Walker", 0));
        let event = Event::CountersChanged(CountersChanged {
            on,
            counter: CounterKind::Loyalty,
            delta: -1,
        });
        apply_event(&mut game, &event).unwrap();
        game
    }

    #[rstest]
    #[case::the_counters_on_the_battlefield(r#"{"Each":[{"Named":"Walker"}]}"#, 3)]
    #[case::the_printed_number_in_a_hand(r#"{"Each":[{"Named":"Walker"},{"In":"Hand"}]}"#, 4)]
    #[case::a_creature_has_none(r#"{"Each":[{"Named":"Bear"}]}"#, 0)]
    #[case::nothing_named(r#"{"Each":[{"Named":"Nobody"}]}"#, 0)]
    fn the_loyalty_of_a_planeswalker_is_its_counters_in_play_and_its_printed_number_elsewhere(
        #[case] of: &str,
        #[case] expected: i64,
    ) {
        let game = walkers();
        let json = format!(r#"{{"Stat":{{"of":{of},"stat":"Loyalty"}}}}"#);
        let amount: Amount = serde_json::from_str(&json).unwrap();
        assert_eq!(scope(&game).amount(&amount), Ok(expected));
    }

    #[rstest]
    #[case::at_least_three(r#"[{"Compare":{"stat":"Loyalty","op":"Ge","to":3}}]"#, &["Walker 0"])]
    #[case::at_least_four(r#"[{"Compare":{"stat":"Loyalty","op":"Ge","to":4}}]"#, &[])]
    #[case::at_most_zero(r#"[{"Compare":{"stat":"Loyalty","op":"Le","to":0}}]"#, &[])]
    #[case::only_walkers_have_loyalty(r#"[{"Compare":{"stat":"Loyalty","op":"Ge","to":0}}]"#, &["Walker 0"])]
    fn a_selector_compares_loyalty_and_only_a_planeswalker_has_it(
        #[case] json: &str,
        #[case] expected: &[&str],
    ) {
        assert_eq!(matched(&walkers(), json), expected);
    }

    #[test]
    fn the_loyalty_of_a_planeswalker_that_left_is_read_from_its_snapshot() {
        let mut game = walkers();
        let old = named(&game, "Walker", 0);
        let shot = snapshot(&game, old.id).unwrap();
        apply_event(
            &mut game,
            &Event::ZoneChanged {
                object: old.id,
                from: Zone::Battlefield,
                to: Zone::Graveyard(PlayerId(0)),
                cause: ZoneCause::StateBased(StateRule::ZeroLoyalty),
            },
        )
        .unwrap();
        let bindings: Bindings = [("walker".to_owned(), vec![Target::Object(old)])].into();
        let loyalty: Amount =
            serde_json::from_str(r#"{"Stat":{"of":{"Bound":"walker"},"stat":"Loyalty"}}"#).unwrap();
        let mut scope = scope(&game);
        scope.bindings = &bindings;
        assert_eq!(
            scope.amount(&loyalty),
            Ok(0),
            "the card in the graveyard is another object and nothing says otherwise"
        );
        scope.snapshots = vec![&shot];
        assert_eq!(
            scope.amount(&loyalty),
            Ok(3),
            "the snapshot says what it held"
        );
    }

    #[rstest]
    #[case::divided(
        r#""Divided""#,
        "a divided amount outside the damage or counters it divides"
    )]
    fn an_amount_the_evaluator_cannot_read_yet_says_what_it_lacks(
        #[case] json: &str,
        #[case] lacks: &'static str,
    ) {
        let game = game();
        let amount: Amount = serde_json::from_str(json).unwrap();
        assert_eq!(
            scope(&game).amount(&amount),
            Err(ResolveError::Unsupported(lacks))
        );
    }

    #[rstest]
    #[case::you_when_nobody_is(r#"{"Monarch":"You"}"#, None, false)]
    #[case::you_when_you_are(r#"{"Monarch":"You"}"#, Some(0), true)]
    #[case::you_when_an_opponent_is(r#"{"Monarch":"You"}"#, Some(1), false)]
    #[case::an_opponent_when_they_are(r#"{"Monarch":"Opponents"}"#, Some(1), true)]
    #[case::an_opponent_when_you_are(r#"{"Monarch":"Opponents"}"#, Some(0), false)]
    #[case::not_the_monarch(r#"{"Not":{"Monarch":"You"}}"#, Some(1), true)]
    fn the_monarch_condition_reads_the_designation(
        #[case] json: &str,
        #[case] monarch: Option<usize>,
        #[case] holds: bool,
    ) {
        let mut game = game();
        if let Some(seat) = monarch {
            let player = PlayerId::from_index(seat);
            crate::fold::apply_event(
                &mut game,
                &Event::MonarchChanged {
                    player,
                    object: None,
                },
            )
            .unwrap();
        }
        let condition: Condition = serde_json::from_str(json).unwrap();
        assert_eq!(scope(&game).holds(&condition), Ok(holds));
    }

    #[rstest]
    #[case::day_when_neither(r#""IsDay""#, None, false)]
    #[case::day_when_day(r#""IsDay""#, Some(DayNight::Day), true)]
    #[case::day_when_night(r#""IsDay""#, Some(DayNight::Night), false)]
    #[case::night_when_neither(r#""IsNight""#, None, false)]
    #[case::night_when_day(r#""IsNight""#, Some(DayNight::Day), false)]
    #[case::night_when_night(r#""IsNight""#, Some(DayNight::Night), true)]
    #[case::neither_when_neither(r#""NeitherDayNorNight""#, None, true)]
    #[case::neither_when_day(r#""NeitherDayNorNight""#, Some(DayNight::Day), false)]
    #[case::neither_when_night(r#""NeitherDayNorNight""#, Some(DayNight::Night), false)]
    #[case::not_day_is_night_or_neither(r#"{"Not":"IsDay"}"#, Some(DayNight::Night), true)]
    #[case::not_night_when_neither(r#"{"Not":"IsNight"}"#, None, true)]
    fn the_day_and_night_conditions_read_the_designation(
        #[case] json: &str,
        #[case] now: Option<DayNight>,
        #[case] holds: bool,
    ) {
        let mut game = game();
        if let Some(to) = now {
            crate::fold::apply_event(&mut game, &Event::DayNightChanged { to }).unwrap();
        }
        let condition: Condition = serde_json::from_str(json).unwrap();
        assert_eq!(scope(&game).holds(&condition), Ok(holds));
    }

    #[rstest]
    #[case::new_to_its_controller(r#"{"NewlyControlled":"This"}"#, true, 0, true)]
    #[case::held_since_the_turn_began(r#"{"NewlyControlled":"This"}"#, false, 0, false)]
    #[case::the_object_is_not_the_controllers(r#"{"NewlyControlled":"This"}"#, true, 1, false)]
    #[case::not(r#"{"Not":{"NewlyControlled":"This"}}"#, true, 0, false)]
    #[case::nothing_named(
        r#"{"NewlyControlled":{"Each":[{"Named":"Nothing"}]}}"#,
        true,
        0,
        false
    )]
    fn a_permanent_new_to_its_controller_is_read_from_what_the_turn_recorded(
        #[case] json: &str,
        #[case] fresh: bool,
        #[case] controller: usize,
        #[case] holds: bool,
    ) {
        let mut game = game();
        let relic = named(&game, "Relic", 0);
        let permanent = game
            .objects
            .get_mut(&relic.id)
            .and_then(|object| object.permanent.as_mut())
            .unwrap();
        permanent.new_to = fresh.then_some(PlayerId(0));
        let condition: Condition = serde_json::from_str(json).unwrap();
        let scope = Scope::announcing(&game, PlayerId::from_index(controller), relic);
        assert_eq!(scope.holds(&condition), Ok(holds));
    }

    #[test]
    fn a_permanent_that_changed_zones_is_not_the_one_a_condition_named() {
        let mut game = game();
        let relic = named(&game, "Relic", 0);
        let permanent = game
            .objects
            .get_mut(&relic.id)
            .and_then(|object| object.permanent.as_mut())
            .unwrap();
        permanent.new_to = Some(PlayerId(0));
        let condition: Condition = serde_json::from_str(r#"{"NewlyControlled":"This"}"#).unwrap();
        crate::fold::apply_event(
            &mut game,
            &Event::ZoneChanged {
                object: relic.id,
                from: Zone::Battlefield,
                to: Zone::Hand(PlayerId(0)),
                cause: crate::events::ZoneCause::Moved,
            },
        )
        .unwrap();
        let scope = Scope::announcing(&game, PlayerId(0), relic);
        assert_eq!(scope.holds(&condition), Ok(false));
    }

    #[rstest]
    #[case::if_you_do(r#""Performed""#, "\"if you do\"")]
    fn a_condition_the_evaluator_cannot_read_yet_says_what_it_lacks(
        #[case] json: &str,
        #[case] lacks: &'static str,
    ) {
        let game = game();
        let condition: Condition = serde_json::from_str(json).unwrap();
        assert_eq!(
            scope(&game).holds(&condition),
            Err(ResolveError::Unsupported(lacks))
        );
    }
}
