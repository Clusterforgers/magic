//! Derived characteristics: base values from the card plus continuous effects, layer by layer.

use std::borrow::Cow;

use mtg_cards::AbilityDef;
use mtg_cards::modify::Attacked;
use mtg_core::card::{CardType, CardTypes, Subtype, Supertype};
use mtg_core::color::ColorSet;
use mtg_core::ids::{ObjectId, PlayerId};
use serde::{Deserialize, Serialize};

use crate::effects::Modification;
use crate::land_types::is_land_type;
use crate::layers::{Held, outside};
use crate::object::{GameObject, ObjectKind, ObjectRef};
use crate::resolve::Scope;
use crate::state::GameState;
use crate::zones::Zone;

/// The characteristics of an object right now; never stored, always recomputed.
// Each flag is a separate fact.
#[allow(clippy::struct_excessive_bools)]
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
pub struct Characteristics {
    /// Card types.
    pub types: CardTypes,
    /// The subtypes effects gave it; the ones printed on the card are the card's.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    #[cfg_attr(feature = "ts", ts(as = "Option<Vec<Subtype>>", optional))]
    pub subtypes: Vec<Subtype>,
    /// The supertypes effects gave it; the ones printed on the card are the card's.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    #[cfg_attr(feature = "ts", ts(as = "Option<Vec<Supertype>>", optional))]
    pub supertypes: Vec<Supertype>,
    /// The supertypes effects took away, printed ones included ("~ isn't legendary if it's a token").
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    #[cfg_attr(feature = "ts", ts(as = "Option<Vec<Supertype>>", optional))]
    pub supertypes_removed: Vec<Supertype>,
    /// The subtypes effects took away, printed ones included ("as a non-Aura enchantment", CR 205.1b).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    #[cfg_attr(feature = "ts", ts(as = "Option<Vec<Subtype>>", optional))]
    pub subtypes_removed: Vec<Subtype>,
    /// An effect replaced the creature types: the printed ones no longer count, only those in `subtypes` do.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    #[cfg_attr(feature = "ts", ts(as = "Option<bool>", optional))]
    pub creature_types_set: bool,
    /// An effect set the land types: the printed ones no longer count, only those in `subtypes` do (CR 305.7).
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    #[cfg_attr(feature = "ts", ts(as = "Option<bool>", optional))]
    pub land_types_set: bool,
    /// An effect set the artifact types: the printed ones no longer count, only those in `subtypes` do (CR 205.1a).
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    #[cfg_attr(feature = "ts", ts(as = "Option<bool>", optional))]
    pub artifact_types_set: bool,
    /// An effect made it every creature type (changeling, CR 702.73): it has each of them, unless another effect sets the types.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    #[cfg_attr(feature = "ts", ts(as = "Option<bool>", optional))]
    pub all_creature_types: bool,
    /// Colors.
    pub colors: ColorSet,
    /// Power, if the object has one.
    pub power: Option<i32>,
    /// Toughness, if the object has one.
    pub toughness: Option<i32>,
    /// Abilities.
    pub abilities: Vec<AbilityDef>,
    /// The words name stickers added to its name, in the order they were put on (layer 3), each before the
    /// name or where `ce6_name_after` says.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    #[cfg_attr(feature = "ts", ts(as = "Option<Vec<String>>", optional))]
    pub name_words: Vec<String>,
    /// After how many words of the name it found each of `name_words` goes (CR 123.6b).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    #[cfg_attr(feature = "ts", ts(as = "Option<Vec<u32>>", optional))]
    pub ce6_name_after: Vec<u32>,
    /// The name an effect gave it in place of its printed one ("named Legitimate Businessperson", layer 3).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub name_set: Option<String>,
    /// The names it has beyond the one it reads: every nonlegendary creature card's when an effect gave them (layer 3,
    /// Spy Kit).
    #[serde(default, skip_serializing_if = "R2013Names::is_own")]
    #[cfg_attr(feature = "ts", ts(as = "Option<R2013Names>", optional))]
    pub r2013_names: R2013Names,
}

/// The names an object has beyond the one it reads (CR 201.2, the Spy Kit rulings).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
pub enum R2013Names {
    /// Only its own name.
    #[default]
    Own,
    /// Every name of a nonlegendary creature card in addition to its own.
    AllCreatureNames,
}

impl R2013Names {
    /// Whether it has only its own name.
    pub const fn is_own(&self) -> bool {
        matches!(self, R2013Names::Own)
    }

    /// Whether it has every nonlegendary creature card's name.
    pub const fn all(self) -> bool {
        matches!(self, R2013Names::AllCreatureNames)
    }
}

impl Characteristics {
    /// Gives it this name in place of every other (layer 3): the words of earlier name stickers go with the old name.
    pub(crate) fn set_name(&mut self, name: &str) {
        self.name_words.clear();
        self.ce6_name_after.clear();
        self.name_set = Some(name.to_owned());
    }

    /// The name the game reads, given the printed one: the name an effect set or the printed one, after the words of
    /// its name stickers.
    pub fn name_for(&self, printed: &str) -> String {
        crate::un34_stickers::name_with(
            &self.name_words,
            &self.ce6_name_after,
            self.name_set.as_deref().unwrap_or(printed),
        )
    }

    /// Whether the object is currently a creature.
    pub fn is_creature(&self) -> bool {
        self.types.contains(CardType::Creature)
    }

    /// Whether the object is `subtype`, given the subtypes its card prints: one an effect gave, or a printed one that
    /// no effect replaced (CR 205.1b).
    pub fn has_subtype(&self, printed: &[Subtype], subtype: &Subtype) -> bool {
        if let Some((first, second)) = subtype.two_word_land() {
            return self.has_subtype(printed, &first) && self.has_subtype(printed, &second);
        }
        // Asked of every permanent for every static ability that names a type, mostly of one that has nothing of it: the
        // kind of a subtype is a walk over every type there is, so it is asked last.
        let may =
            self.subtypes.contains(subtype) || self.all_creature_types || printed.contains(subtype);
        if !may || self.subtypes_removed.contains(subtype) || !self.clread26_holds(subtype) {
            return false;
        }
        self.subtypes.contains(subtype)
            || (self.all_creature_types && subtype.is_creature_type())
            || (printed.contains(subtype)
                && !(self.creature_types_set && subtype.is_creature_type())
                && !(self.land_types_set && is_land_type(subtype))
                && !(self.artifact_types_set && subtype.is_artifact_type()))
    }

    /// Whether the object has a card type the subtype is a type of: a creature type goes with the last of creature and
    /// kindred, an artifact, enchantment, planeswalker or land type with its card type, and comes back with it (CR
    /// 205.1a, 205.3d).
    pub fn clread26_holds(&self, subtype: &Subtype) -> bool {
        if subtype.is_creature_type() {
            self.types.contains(CardType::Creature) || self.types.contains(CardType::Kindred)
        } else if subtype.is_artifact_type() {
            self.types.contains(CardType::Artifact)
        } else if subtype.is_enchantment_type() {
            self.types.contains(CardType::Enchantment)
        } else if subtype.is_planeswalker_type() {
            self.types.contains(CardType::Planeswalker)
        } else {
            !is_land_type(subtype) || self.types.contains(CardType::Land)
        }
    }

    /// What nothing has: no types, colors, power, toughness or abilities.
    pub(crate) fn empty() -> Characteristics {
        Characteristics {
            types: CardTypes::default(),
            subtypes: Vec::new(),
            supertypes: Vec::new(),
            supertypes_removed: Vec::new(),
            subtypes_removed: Vec::new(),
            creature_types_set: false,
            land_types_set: false,
            artifact_types_set: false,
            all_creature_types: false,
            colors: ColorSet::default(),
            power: None,
            toughness: None,
            abilities: Vec::new(),
            name_words: Vec::new(),
            ce6_name_after: Vec::new(),
            name_set: None,
            r2013_names: R2013Names::Own,
        }
    }
}

/// The characteristics of `id` from its card and the effects that apply to it, the static abilities of the permanents
/// among them (CR 613).
///
/// The layers are worked through once for the whole state (`layers.rs`): effects apply layer by layer, the
/// characteristic-defining abilities first and then by timestamp, an effect that depends on others after them (CR
/// 613.8). Only a permanent is affected by effects; an object elsewhere has the characteristics its card prints, with
/// those its characteristic-defining abilities define (CR 604.3). An ability on the stack has none.
pub fn characteristics(state: &GameState, id: ObjectId) -> Option<Characteristics> {
    borrowed(state, id).map(Cow::into_owned)
}

/// [`characteristics`] for a reader that keeps none of them.
pub(crate) fn borrowed(state: &GameState, id: ObjectId) -> Option<Cow<'_, Characteristics>> {
    seen_as(state, id).map(|(chars, _)| chars)
}

/// Whether the object `id` has `supertype`: printed on its card or given by an effect (CR 205.4), the Ring among them
/// (CR 701.54c).
pub fn has_supertype(state: &GameState, id: ObjectId, supertype: Supertype) -> bool {
    // The Ring makes its bearer legendary (CR 701.54c).
    if supertype == Supertype::Legendary && crate::ring::is_legendary_bearer(state, id) {
        return true;
    }
    let printed = state
        .object(id)
        .is_some_and(|object| object.card().supertypes.contains(&supertype));
    if !state.possible.supertypes {
        return printed;
    }
    characteristics(state, id).is_some_and(|chars| {
        (printed || chars.supertypes.contains(&supertype))
            && !chars.supertypes_removed.contains(&supertype)
    })
}

/// The characteristics and the controller of `id` from one reading of the layers: what the value evaluator and the
/// snapshots read an object as.
pub(crate) fn seen_as(
    state: &GameState,
    id: ObjectId,
) -> Option<(Cow<'_, Characteristics>, PlayerId)> {
    let object = state.object(id)?;
    if object.kind() == ObjectKind::Ability {
        return Some((Cow::Owned(Characteristics::empty()), object.controller()));
    }
    if object.zone() == Zone::Battlefield {
        return Some(match state.layers().get(id) {
            Some(held) => (Cow::Borrowed(&held.chars), held.controller),
            None => (Cow::Owned(base(object)), object.controller()),
        });
    }
    let mut chars = outside(state, object, None);
    // What static abilities give to a card outside the battlefield (`layers::outside_zones`).
    if let Some(held) = state.layers().get(id) {
        held.replay(&mut chars);
    }
    Some((Cow::Owned(chars), object.controller()))
}

/// The creature types of `id` as the game sees it now (printed ones no effect replaced and those effects gave), and whether it
/// has every one (changeling, CR 702.73).
pub(crate) fn creature_types(state: &GameState, id: ObjectId) -> (Vec<Subtype>, bool) {
    let (Some(object), Some(chars)) = (state.object(id), characteristics(state, id)) else {
        return (Vec::new(), false);
    };
    let printed = &object.card().subtypes;
    let mut types: Vec<Subtype> = printed
        .iter()
        .filter(|subtype| subtype.is_creature_type() && chars.has_subtype(printed, subtype))
        .cloned()
        .collect();
    for subtype in &chars.subtypes {
        if subtype.is_creature_type() && !types.contains(subtype) {
            types.push(subtype.clone());
        }
    }
    (types, chars.all_creature_types)
}

/// Who controls `id` now: for a permanent the controller after the control-changing effects of layer 2 (CR 613.1b), for
/// anything else the one the object has. `None` for an object that is not in the game.
pub fn controller_of(state: &GameState, id: ObjectId) -> Option<PlayerId> {
    state
        .object(id)
        .map(|object| controller_of_object(state, object))
}

/// Who controls `object`, as [`controller_of`] says, for a caller that has the object at hand.
pub(crate) fn controller_of_object(state: &GameState, object: &GameObject) -> PlayerId {
    if object.zone() == Zone::PhasedOut {
        // The layers leave it out; it is the controller it had when it phased out who it phases in for.
        return object
            .permanent()
            .and_then(crate::object::PermanentState::phasing)
            .map_or_else(|| object.controller(), |phasing| phasing.controller);
    }
    if object.zone() != Zone::Battlefield {
        return object.controller();
    }
    state
        .layers()
        .get(object.id())
        .map_or_else(|| object.controller(), |held| held.controller)
}

/// Whether the player who controls the permanent now is still in the game: the one it entered under may have left after
/// another player took it (CR 800.4a).
pub(crate) fn held_by_the_living(state: &GameState, object: &GameObject) -> bool {
    state.is_alive(object.controller()) || state.is_alive(controller_of_object(state, object))
}

/// Whether an effect that applies to `id` says it can't attack: the one place the attack rules read this restriction.
pub(crate) fn cant_attack(state: &GameState, id: ObjectId) -> bool {
    restricted(state, id, |modification| {
        matches!(modification, Modification::CantAttack)
    })
}

/// Whether an effect that applies to `id` says it can't attack `defender` or, with `walker`, a planeswalker they control.
pub fn cant_attack_defender(
    state: &GameState,
    id: ObjectId,
    defender: PlayerId,
    walker: bool,
) -> bool {
    kept_from(state, id, |player, attacked| {
        player == defender && protects(attacked, walker)
    })
}

/// Whether an effect that applies to `id` says it can't attack `defender`, the player attacked, or `permanent`, the
/// planeswalker they control or the battle they protect: the one place the attack rules read "can't attack you or
/// planeswalkers you control".
pub(crate) fn cant_attack_at(
    state: &GameState,
    id: ObjectId,
    defender: PlayerId,
    permanent: Option<ObjectId>,
) -> bool {
    let battle = permanent.filter(|permanent| crate::battle::is_battle(state, *permanent));
    // A battle is no planeswalker, and a permanent of its controller, whoever protects it (CR 310.8b).
    battle.map_or_else(
        || cant_attack_defender(state, id, defender, permanent.is_some()),
        |battle| {
            kept_from(state, id, |player, attacked| {
                attacked == Attacked::Permanents && controller_of(state, battle) == Some(player)
            })
        },
    )
}

/// Whether an effect that applies to `id` keeps it from attacking what `covers` says of the player the effect protects.
fn kept_from(state: &GameState, id: ObjectId, covers: impl Fn(PlayerId, Attacked) -> bool) -> bool {
    let owner = state.object(id).map(GameObject::owner);
    restricted(state, id, |modification| match modification {
        Modification::CantAttackYou { you, attacked } => covers(*you, *attacked),
        Modification::CantAttackOwner { attacked } => {
            owner.is_some_and(|owner| covers(owner, *attacked))
        }
        Modification::R6601CantAttackPlayers { players } => {
            players.iter().any(|player| covers(*player, Attacked::Both))
        }
        _ => false,
    })
}

/// Whether a restriction or a tax on `attacked` covers the attack: at a planeswalker (`walker`) or at the player.
pub(crate) const fn protects(attacked: Attacked, walker: bool) -> bool {
    match attacked {
        Attacked::Both | Attacked::Permanents => true,
        Attacked::Player => !walker,
        Attacked::Planeswalkers => walker,
    }
}

/// The players that goad the creature `id` (CR 701.15), by an effect that applies to it or by a static ability, in the
/// order the effects applied: the one place the attack declaration reads this requirement.
pub fn goaded_by(state: &GameState, id: ObjectId) -> Vec<PlayerId> {
    state
        .object(id)
        .filter(|object| object.zone() == Zone::Battlefield)
        .and_then(|object| state.layers().get(object.id()))
        .map_or_default(|held| goaders(held).collect())
}

/// The players whose goad effects have applied to what is held of a permanent, in the order they applied: what a
/// selector of goaded creatures reads while the layers are worked out.
pub(crate) fn goaders(held: &Held) -> impl Iterator<Item = PlayerId> + '_ {
    held.applied
        .iter()
        .filter_map(|applied| match applied.modification {
            Modification::Goaded { by } => Some(by),
            _ => None,
        })
}

/// Whether an effect that applies to `id` says it does not untap during its controller's untap step: the one place the
/// untap step reads this restriction. An exert of the controller holds it too (CR 701.43c).
pub(crate) fn doesnt_untap(state: &GameState, id: ObjectId) -> bool {
    restricted(state, id, |modification| {
        matches!(modification, Modification::DoesntUntap)
    }) || crate::w11a_exert::w11a_held(state, id)
}

/// Whether an effect that applies to `id` says it can't be turned face up: the one place the special action of turning a
/// permanent up reads this restriction.
pub(crate) fn cant_be_turned_face_up(state: &GameState, id: ObjectId) -> bool {
    restricted(state, id, |modification| {
        matches!(modification, Modification::CantBeTurnedFaceUp)
    })
}

/// Whether an effect that applies to `id` says it can't be enchanted (CR 303.4): no Aura becomes attached to it or
/// targets it as an Aura spell, while one already attached stays.
pub(crate) fn r3034_cant_be_enchanted(state: &GameState, id: ObjectId) -> bool {
    restricted(state, id, |modification| {
        matches!(modification, Modification::R3034CantBeEnchanted)
    })
}

/// Whether an effect that applies to `id` says it can't be beamed up: the one place the beam me up cost reads it.
pub(crate) fn r119_cant_be_beamed_up(state: &GameState, id: ObjectId) -> bool {
    restricted(state, id, |modification| {
        matches!(modification, Modification::R119CantBeBeamedUp)
    })
}

/// Whether an effect that applies to `id` says it can't block, or it has the ability "This creature can't block" its
/// suspected designation gives (CR 701.60c), which losing all abilities takes away: the one place the block rules read
/// this restriction.
pub(crate) fn cant_block(state: &GameState, id: ObjectId) -> bool {
    state
        .layers()
        .get(id)
        .is_some_and(|held| held.suspect_cant_block)
        || restricted(state, id, |modification| {
            matches!(modification, Modification::CantBlock)
        })
}

/// Whether effects keep `id` from attacking at all and from blocking at all (Pacifism): what a bot reads to value a
/// creature that only stands on the battlefield.
pub fn sidelined(state: &GameState, id: ObjectId) -> (bool, bool) {
    (cant_attack(state, id), cant_block(state, id))
}

/// [`cant_be_blocked_between`] for two creatures by id.
#[cfg(test)]
pub(crate) fn cant_be_blocked_by(state: &GameState, attacker: ObjectId, blocker: ObjectId) -> bool {
    cant_be_blocked_between(
        state,
        &BlockSide::of(state, attacker),
        &BlockSide::of(state, blocker),
    )
}

/// A creature of a block declaration read once: the reference a selector judges it by and the effects on it that limit
/// blocks ("can't be blocked by", "can block only"), so each pair of an attacker and a blocker reads neither again.
pub(crate) struct BlockSide<'a> {
    reference: Option<ObjectRef>,
    /// Whether it attacks its owner or a permanent its owner controls.
    at_owner: bool,
    limits: Vec<&'a Modification>,
}

/// Whether the creature attacks its owner or a permanent its owner controls (a planeswalker or a battle they protect).
fn attacks_owner(state: &GameState, object: &GameObject) -> bool {
    let owner = object.owner();
    state
        .combat()
        .attackers()
        .iter()
        .find(|attacker| attacker.object == object.id())
        .is_some_and(|attacker| match attacker.target {
            crate::combat::AttackTarget::Player(player) => player == owner,
            crate::combat::AttackTarget::Planeswalker(permanent) => {
                controller_of(state, permanent) == Some(owner)
            }
        })
}

impl<'a> BlockSide<'a> {
    /// The creature `id` as the layers leave it now.
    pub(crate) fn of(state: &'a GameState, id: ObjectId) -> BlockSide<'a> {
        let object = state.object(id);
        let limits = object
            .filter(|object| object.zone() == Zone::Battlefield)
            .and_then(|object| state.layers().get(object.id()))
            .map_or_default(|held| {
                held.applied
                    .iter()
                    .map(|applied| &applied.modification)
                    .filter(|modification| {
                        matches!(
                            modification,
                            Modification::CantBeBlocked
                                | Modification::CantBeBlockedUnlessAttackingOwner
                                | Modification::CantBeBlockedBy { .. }
                                | Modification::CanBlockOnly { .. }
                        )
                    })
                    .collect()
            });
        BlockSide {
            reference: object.map(GameObject::reference),
            at_owner: object.is_some_and(|object| attacks_owner(state, object)),
            limits,
        }
    }
}

/// Whether an effect that applies to the attacker says the blocker can't block it ("can't be blocked", "can't be
/// blocked by creatures with power 2 or less"): the one place the block rules read these restrictions. The selector
/// judges the blocker as the layers leave it now, when blockers are declared.
pub(crate) fn cant_be_blocked_between(
    state: &GameState,
    attacker: &BlockSide<'_>,
    blocker: &BlockSide<'_>,
) -> bool {
    let Some(blocker) = blocker.reference else {
        return false;
    };
    attacker
        .limits
        .iter()
        .any(|modification| match modification {
            Modification::CantBeBlocked => true,
            Modification::CantBeBlockedUnlessAttackingOwner => !attacker.at_owner,
            Modification::CantBeBlockedBy {
                by,
                controller,
                source,
            } => Scope::announcing(state, *controller, *source)
                .selects(by, blocker)
                .unwrap_or(false),
            _ => false,
        })
}

/// Whether an effect that applies to the creature `blocker` says it can block only attackers `attacker` is not one of
/// ("can block only creatures with flying"): the one place the block rules read this restriction. The selector judges
/// `attacker` as the layers leave it now.
pub(crate) fn cant_block_between(
    state: &GameState,
    blocker: &BlockSide<'_>,
    attacker: &BlockSide<'_>,
) -> bool {
    let Some(attacker) = attacker.reference else {
        return false;
    };
    blocker
        .limits
        .iter()
        .any(|modification| match modification {
            Modification::CanBlockOnly {
                only,
                controller,
                source,
            } => !Scope::announcing(state, *controller, *source)
                .selects(only, attacker)
                .unwrap_or(true),
            _ => false,
        })
}

/// How many creatures may block the attacker `id` together, as the effects that apply to it say: at least the most any
/// `MinBlockers` asks (1 when none does) and at most the fewest any `MaxBlockers` allows (`None` when none does). The
/// keyword menace is read beside this by `keywords::min_blockers`.
pub(crate) fn blocker_limits(state: &GameState, id: ObjectId) -> (usize, Option<usize>) {
    let mut least = 1;
    let mut most: Option<usize> = None;
    let applied = state
        .object(id)
        .filter(|object| object.zone() == Zone::Battlefield)
        .and_then(|object| state.layers().get(object.id()))
        .map_or_default(|held| held.applied.as_slice());
    for applied in applied {
        match applied.modification {
            Modification::MinBlockers(count) => least = least.max(count as usize),
            Modification::MaxBlockers(count) => {
                most = Some(most.map_or(count as usize, |held| held.min(count as usize)));
            }
            _ => {}
        }
    }
    (least, most)
}

/// The fewest creatures that may block the attacker `id` when it can't be blocked unless all creatures the defending
/// player controls block it: every creature that player controls, tapped or not; 1 otherwise.
pub(crate) fn r377_blocked_by_all(state: &GameState, id: ObjectId) -> usize {
    if !restricted(state, id, |m| matches!(m, Modification::BlockedByAll)) {
        return 1;
    }
    let Some(defender) = state
        .combat()
        .attacker(id)
        .and_then(|attacker| attacker.defender(state))
    else {
        return 1;
    };
    state
        .objects()
        .filter(|o| o.zone() == Zone::Battlefield)
        .filter(|o| controller_of(state, o.id()) == Some(defender))
        .filter(|o| characteristics(state, o.id()).is_some_and(|c| c.is_creature()))
        .count()
        .max(1)
}

/// Whether a modification that `is` applies to the permanent `id` once the layers are through with it.
fn restricted(state: &GameState, id: ObjectId, is: impl Fn(&Modification) -> bool) -> bool {
    state
        .object(id)
        .filter(|object| object.zone() == Zone::Battlefield)
        .and_then(|object| state.layers().get(object.id()))
        .is_some_and(|held| held.applied.iter().any(|applied| is(&applied.modification)))
}

/// The characteristics of a card or token on its own, before any effect.
pub(crate) fn base(object: &GameObject) -> Characteristics {
    let card = object.card();
    let prototype = object.prototype();
    Characteristics {
        types: object.base_types(),
        // A bestowed creature card is an Aura while it is bestowed (CR 702.103b).
        subtypes: if object.bestowed() {
            vec![Subtype("Aura".to_owned())]
        } else {
            Vec::new()
        },
        supertypes: Vec::new(),
        supertypes_removed: Vec::new(),
        subtypes_removed: Vec::new(),
        creature_types_set: false,
        land_types_set: false,
        artifact_types_set: false,
        all_creature_types: false,
        colors: prototype.map_or_else(|| card.colors(), |(cost, _, _)| cost.colors()),
        power: prototype.map_or(card.power, |(_, power, _)| Some(power)),
        toughness: prototype.map_or(card.toughness, |(_, _, toughness)| Some(toughness)),
        abilities: card.abilities.clone(),
        name_words: Vec::new(),
        ce6_name_after: Vec::new(),
        name_set: None,
        r2013_names: R2013Names::Own,
    }
}

#[cfg(test)]
mod tests {
    //! Goal: characteristics are the printed values with the active effects applied layer by layer and by timestamp within a layer, whatever order the effects are stored in; only permanents change, only the objects an effect names, and an effect that is over changes nothing; every modification changes what its layer says, in the order of the layers (a type before a colour, a set before a pump before a switch), and a restriction changes no characteristic.
    use mtg_core::ids::{EffectId, PlayerId};
    use rstest::rstest;

    use super::*;
    use crate::effects::{ContinuousEffect, Duration, Layer, Modification, Selector};
    use crate::fixtures::{creature, state};
    use crate::object::ObjectRef;

    /// A subtype or two of each kind.
    const KINDS: [&str; 8] = [
        "Elf",
        "God",
        "Aura",
        "Saga",
        "Equipment",
        "Forest",
        "Gate",
        "Jace",
    ];
    /// The card types they go with, and one without any.
    const TYPES: [CardType; 7] = [
        CardType::Creature,
        CardType::Kindred,
        CardType::Enchantment,
        CardType::Artifact,
        CardType::Land,
        CardType::Planeswalker,
        CardType::Instant,
    ];

    fn game() -> GameState {
        state(
            vec![vec![creature("Idle", 3, 3)], vec![]],
            vec![
                vec![creature("Bear", 2, 2), creature("Wolf", 4, 4)],
                vec![creature("Ogre", 3, 4)],
            ],
        )
    }

    proptest::proptest! {
        /// A subtype an object neither has nor prints is refused before its kind is looked up; the answer is that of the
        /// rule read in full.
        #[test]
        fn a_subtype_is_held_as_the_whole_rule_says(
            held in proptest::sample::subsequence(KINDS.to_vec(), 0..4),
            printed in proptest::sample::subsequence(KINDS.to_vec(), 0..4),
            removed in proptest::sample::subsequence(KINDS.to_vec(), 0..2),
            types in proptest::sample::subsequence(TYPES.to_vec(), 0..4),
            every: bool, creature_set: bool, land_set: bool, artifact_set: bool,
        ) {
            let subtypes = |names: &[&str]| -> Vec<Subtype> {
                names.iter().map(|name| Subtype((*name).to_owned())).collect()
            };
            let chars = Characteristics {
                types: types.into_iter().collect(),
                subtypes: subtypes(&held),
                subtypes_removed: subtypes(&removed),
                all_creature_types: every,
                creature_types_set: creature_set,
                land_types_set: land_set,
                artifact_types_set: artifact_set,
                ..Characteristics::empty()
            };
            let printed = subtypes(&printed);
            for kind in subtypes(&KINDS) {
                let creature = kind.is_creature_type();
                let prints = printed.contains(&kind)
                    && !(creature_set && creature)
                    && !(land_set && is_land_type(&kind))
                    && !(artifact_set && kind.is_artifact_type());
                let whole = !chars.subtypes_removed.contains(&kind)
                    && chars.clread26_holds(&kind)
                    && (chars.subtypes.contains(&kind) || every && creature || prints);
                proptest::prop_assert_eq!(chars.has_subtype(&printed, &kind), whole, "{:?}", kind);
            }
        }
    }

    #[rstest]
    #[case::a_creature("God", &[CardType::Enchantment, CardType::Creature], true)]
    #[case::no_creature_now("God", &[CardType::Enchantment], false)]
    #[case::kindred_alone("Elf", &[CardType::Kindred, CardType::Instant], true)]
    #[case::an_artifact("Equipment", &[CardType::Artifact], true)]
    #[case::no_artifact_now("Equipment", &[CardType::Creature], false)]
    #[case::a_book("Book", &[CardType::Artifact], true)]
    #[case::no_book_now("Book", &[CardType::Creature], false)]
    #[case::a_plan("Plan", &[CardType::Enchantment], true)]
    #[case::a_land("Forest", &[CardType::Land, CardType::Creature], true)]
    #[case::no_land_now("Forest", &[CardType::Creature], false)]
    #[case::of_an_enchantment("Aura", &[CardType::Enchantment], true)]
    #[case::no_enchantment_now("Shrine", &[CardType::Artifact], false)]
    #[case::of_a_planeswalker("Jace", &[CardType::Planeswalker], true)]
    #[case::no_planeswalker_now("Jace", &[CardType::Creature], false)]
    #[case::of_a_spell("Arcane", &[CardType::Instant], true)]
    fn clread26_a_subtype_goes_with_its_card_type(
        #[case] subtype: &str,
        #[case] types: &[CardType],
        #[case] holds: bool,
    ) {
        let subtype = Subtype(subtype.into());
        let chars = Characteristics {
            types: types.iter().copied().collect(),
            ..Characteristics::empty()
        };
        assert_eq!(
            chars.has_subtype(std::slice::from_ref(&subtype), &subtype),
            holds
        );
    }

    fn named(game: &GameState, name: &str) -> ObjectRef {
        game.objects()
            .find(|o| o.card().name == name)
            .map(GameObject::reference)
            .unwrap()
    }

    fn stats(game: &GameState, name: &str) -> (Option<i32>, Option<i32>) {
        let chars = characteristics(game, named(game, name).id).unwrap();
        (chars.power, chars.toughness)
    }

    #[derive(Clone, Copy)]
    enum Change {
        Pump(i32, i32),
        Set(i32, i32),
        Switch,
    }
    use Change::{Pump, Set, Switch};

    fn modification(change: Change) -> Modification {
        match change {
            Pump(power, toughness) => Modification::ModifyPowerToughness { power, toughness },
            Set(power, toughness) => Modification::SetPowerToughness { power, toughness },
            Switch => Modification::SwitchPowerToughness,
        }
    }

    /// The effects on the Bear, as (change, timestamp), stored in this order.
    fn on_the_bear(changes: &[(Change, u64)]) -> GameState {
        let mut game = game();
        let bear = named(&game, "Bear");
        for (n, (change, timestamp)) in (0..).zip(changes) {
            game.effects.push(ContinuousEffect::new(
                EffectId(n),
                Selector::Objects(vec![bear]),
                modification(*change),
                Duration::UntilEndOfTurn,
                *timestamp,
            ));
        }
        game
    }

    #[rstest]
    #[case::nothing(&[], (2, 2))]
    #[case::a_pump(&[(Pump(3, 3), 0)], (5, 5))]
    #[case::pumps_add_up(&[(Pump(1, 1), 0), (Pump(2, 0), 1), (Pump(0, 3), 2)], (5, 6))]
    #[case::a_pump_can_take_toughness_to_zero(&[(Pump(-1, -2), 0)], (1, 0))]
    #[case::a_pump_can_take_it_below_zero(&[(Pump(-5, -5), 0)], (-3, -3))]
    #[case::a_set_comes_before_a_pump_whatever_the_timestamps(&[(Pump(1, 1), 5), (Set(1, 1), 1)], (2, 2))]
    #[case::the_later_set_wins(&[(Set(4, 4), 9), (Set(1, 1), 2)], (4, 4))]
    #[case::stored_late_but_stamped_early(&[(Set(1, 1), 7), (Set(4, 4), 3)], (1, 1))]
    #[case::pump_set_pump(&[(Pump(1, 0), 1), (Set(0, 1), 2), (Pump(3, 0), 3)], (4, 1))]
    #[case::a_switch_swaps_what_is_there(&[(Switch, 0)], (2, 2))]
    #[case::a_switch_after_a_set_and_a_pump_whatever_the_timestamps(&[(Switch, 1), (Pump(1, 0), 2), (Set(1, 5), 3)], (5, 2))]
    #[case::two_switches_cancel(&[(Switch, 1), (Switch, 2), (Set(1, 5), 3)], (1, 5))]
    fn power_and_toughness_follow_layer_then_timestamp_not_storage_order(
        #[case] changes: &[(Change, u64)],
        #[case] expected: (i32, i32),
    ) {
        let game = on_the_bear(changes);
        assert_eq!(stats(&game, "Bear"), (Some(expected.0), Some(expected.1)));
        // A state with no effect works out no layers.
        let applied = game
            .layers()
            .get(named(&game, "Bear").id)
            .map_or_else(Vec::new, |held| held.applied.clone());
        let order: Vec<(Option<Layer>, u64)> =
            applied.iter().map(|e| (e.layer, e.timestamp)).collect();
        assert!(order.windows(2).all(|w| w[0].0 <= w[1].0), "{order:?}");
        assert_eq!(applied.len(), changes.len());
    }

    #[test]
    fn a_switch_changes_nothing_for_an_object_with_no_power_or_toughness() {
        let mut chars = Characteristics::empty();
        Modification::SwitchPowerToughness.apply(&mut chars);
        assert_eq!((chars.power, chars.toughness), (None, None));
        chars.power = Some(3);
        Modification::SwitchPowerToughness.apply(&mut chars);
        assert_eq!((chars.power, chars.toughness), (None, Some(3)));
    }

    #[test]
    fn an_effect_changes_the_objects_it_names_and_no_other() {
        let game = on_the_bear(&[(Pump(3, 3), 0)]);
        assert_eq!(stats(&game, "Bear"), (Some(5), Some(5)));
        assert_eq!(stats(&game, "Wolf"), (Some(4), Some(4)));
        assert_eq!(stats(&game, "Ogre"), (Some(3), Some(4)));
    }

    #[rstest]
    #[case::every_creature(Selector::AllCreatures, [(3, 3), (3, 3), (5, 5), (4, 5)])]
    #[case::one_seats_creatures(Selector::CreaturesControlledBy(PlayerId(0)), [(3, 3), (3, 3), (5, 5), (3, 4)])]
    #[case::the_other_seat(Selector::CreaturesControlledBy(PlayerId(1)), [(3, 3), (2, 2), (4, 4), (4, 5)])]
    fn a_selector_over_creatures_changes_permanents_and_not_cards_elsewhere(
        #[case] selector: Selector,
        #[case] expected: [(i32, i32); 4],
    ) {
        let mut game = game();
        game.effects.push(ContinuousEffect::new(
            EffectId(0),
            selector,
            Modification::ModifyPowerToughness {
                power: 1,
                toughness: 1,
            },
            Duration::UntilEndOfTurn,
            0,
        ));
        // The card in a hand keeps its printed values; the three permanents are changed if the selector reaches them.
        let shown = ["Idle", "Bear", "Wolf", "Ogre"].map(|name| {
            let (power, toughness) = stats(&game, name);
            (power.unwrap(), toughness.unwrap())
        });
        assert_eq!(shown, expected);
    }

    #[test]
    fn an_effect_that_is_over_changes_nothing() {
        let mut game = on_the_bear(&[(Pump(3, 3), 0)]);
        assert_eq!(stats(&game, "Bear"), (Some(5), Some(5)));
        // The Bear becomes a new object: the effect still names the old one.
        game.objects
            .get_mut(&named(&game, "Bear").id)
            .unwrap()
            .counter += 1;
        game.layers.reset();
        assert_eq!(stats(&game, "Bear"), (Some(2), Some(2)));
        assert_eq!(stats(&game, "Wolf"), (Some(4), Some(4)));
    }

    fn on_a_bear(modification: Modification) -> (Characteristics, PlayerId) {
        let mut game = game();
        let bear = named(&game, "Bear");
        game.effects.push(ContinuousEffect::new(
            EffectId(0),
            Selector::Objects(vec![bear]),
            modification,
            Duration::UntilEndOfTurn,
            0,
        ));
        let held = game.layers().get(bear.id).unwrap();
        (held.chars.clone(), held.controller)
    }

    #[rstest]
    #[case::a_type(Modification::AddType(CardType::Artifact), &[CardType::Artifact, CardType::Creature], &[], 0, 0)]
    #[case::a_type_again_changes_nothing(Modification::AddType(CardType::Creature), &[CardType::Creature], &[], 0, 0)]
    #[case::a_type_taken_away(Modification::RemoveType(CardType::Creature), &[], &[], 0, 0)]
    #[case::a_type_it_does_not_have(Modification::RemoveType(CardType::Land), &[CardType::Creature], &[], 0, 0)]
    #[case::a_subtype(Modification::AddSubtype(Subtype("Elf".into())), &[CardType::Creature], &["Elf"], 0, 0)]
    #[case::creature_types(Modification::SetCreatureTypes(vec![Subtype("Weird".into())]), &[CardType::Creature], &["Weird"], 0, 0)]
    #[case::colours(Modification::SetColors(ColorSet::EMPTY.with(mtg_core::color::Color::Blue)), &[CardType::Creature], &[], 1, 0)]
    #[case::control(Modification::SetController(PlayerId(1)), &[CardType::Creature], &[], 0, 1)]
    fn a_modification_changes_what_its_layer_says(
        #[case] modification: Modification,
        #[case] types: &[CardType],
        #[case] subtypes: &[&str],
        #[case] colors: usize,
        #[case] controller: u64,
    ) {
        let (chars, who) = on_a_bear(modification);
        let held: Vec<CardType> = [
            CardType::Artifact,
            CardType::Creature,
            CardType::Land,
            CardType::Enchantment,
        ]
        .into_iter()
        .filter(|ty| chars.types.contains(*ty))
        .collect();
        let mut want = types.to_vec();
        want.sort();
        assert_eq!(held, want);
        let added: Vec<&str> = chars.subtypes.iter().map(|s| s.0.as_str()).collect();
        assert_eq!(added, subtypes);
        assert_eq!(usize::from(chars.colors.iter().count() > 0), colors);
        assert_eq!(who, PlayerId(controller));
    }

    #[rstest]
    #[case::cant_attack(Modification::CantAttack)]
    #[case::cant_block(Modification::CantBlock)]
    #[case::a_keyword_granted(Modification::AddKeyword(mtg_cards::keyword::Keyword::Flying))]
    #[case::a_keyword_taken_away(Modification::RemoveKeyword(mtg_cards::keyword::Keyword::Flying))]
    fn a_restriction_and_the_keyword_modifications_change_no_characteristic(
        #[case] modification: Modification,
    ) {
        let (chars, who) = on_a_bear(modification);
        let base = characteristics(&game(), named(&game(), "Bear").id).unwrap();
        assert_eq!((chars, who), (base, PlayerId(0)));
    }

    #[rstest]
    #[case::cant_attack(Modification::CantAttack, (true, false))]
    #[case::cant_block(Modification::CantBlock, (false, true))]
    #[case::neither(Modification::AddKeyword(mtg_cards::keyword::Keyword::Flying), (false, false))]
    fn a_sidelined_creature_reads_as_its_restrictions(
        #[case] modification: Modification,
        #[case] expected: (bool, bool),
    ) {
        let mut game = game();
        let bear = named(&game, "Bear");
        game.effects.push(ContinuousEffect::new(
            EffectId(0),
            Selector::Objects(vec![bear]),
            modification,
            Duration::UntilEndOfTurn,
            0,
        ));
        assert_eq!(sidelined(&game, bear.id), expected);
    }

    #[test]
    fn a_restriction_comes_after_every_layer_in_the_walk() {
        let mut game = game();
        let bear = named(&game, "Bear");
        for (n, (modification, timestamp)) in [
            (Modification::CantAttack, 0),
            (Modification::SwitchPowerToughness, 1),
            (Modification::AddType(CardType::Artifact), 2),
        ]
        .into_iter()
        .enumerate()
        {
            game.effects.push(ContinuousEffect::new(
                EffectId(n as u64),
                Selector::Objects(vec![bear]),
                modification,
                Duration::UntilEndOfTurn,
                timestamp,
            ));
        }
        let derived = game.layers().get(bear.id).unwrap();
        let layers: Vec<Option<Layer>> = derived.applied.iter().map(|e| e.layer).collect();
        assert_eq!(
            layers,
            [Some(Layer::Type), Some(Layer::PtSwitch), None],
            "a restriction has no layer and applies last"
        );
    }
}
