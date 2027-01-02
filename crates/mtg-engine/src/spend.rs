//! What a payment is for, and mana that may be spent only on some things ("Spend this mana only to cast creature spells").
//!
//! A restricted mana stays in the pool with what it allows until the pool empties. A payment may use it only for a
//! spell or an ability its restriction allows, and a source whose mana is restricted is a source of such a payment only.

use std::borrow::Cow;

use mtg_cards::modify::SpendAs;
use mtg_cards::spend::{ManaLasts, SpecialAction, SpendOn, SpendTraits};
use mtg_core::card::Subtype;
use mtg_core::ids::{ObjectId, PlayerId};
use mtg_core::mana::{ManaCost, ManaSymbol, ManaType};
use serde::{Deserialize, Serialize};

use crate::announce::What;
use crate::mana::ManaSource;
use crate::object::GameObject;
use crate::state::GameState;
use crate::zones::Zone;

/// One mana that may be spent only on what `only` lists.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
pub struct Restricted {
    /// The mana.
    pub mana: ManaType,
    /// What it may be spent on: any one of these.
    pub only: Vec<SpendOn>,
    /// How long it stays in the pool; left out means until the step ends.
    #[serde(default, skip_serializing_if = "ManaLasts::is_step")]
    #[cfg_attr(feature = "ts", ts(as = "Option<ManaLasts>", optional))]
    pub lasts: ManaLasts,
}

/// What is paid for.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
pub enum SpendKind {
    /// Neither a spell nor an ability: a cost an effect asks for ("unless its controller pays {2}").
    #[default]
    Other,
    /// Casting a spell.
    Spell,
    /// Activating an ability.
    Ability,
    /// Taking a special action of the kind (CR 116.2).
    Special(SpecialAction),
    /// Paying a cumulative upkeep cost (CR 702.24a), a cost that is neither a spell's nor an ability's.
    CumulativeUpkeep,
}

/// What a payment is for: the thing restricted mana is checked against.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Default, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
pub struct Spend {
    /// A spell, an ability or neither.
    pub kind: SpendKind,
    /// The spell, or the source of the ability.
    pub traits: SpendTraits,
    /// The cost paid has {X} in it.
    #[serde(default, skip_serializing_if = "is_false")]
    #[cfg_attr(feature = "ts", ts(as = "Option<bool>", optional))]
    pub has_x: bool,
    /// The cost paid has {C} in it; read off the cost as it is paid ([`Spend::paying`]).
    #[serde(default, skip_serializing_if = "is_false")]
    #[cfg_attr(feature = "ts", ts(as = "Option<bool>", optional))]
    pub has_colorless: bool,
    /// Which mana pays each colored symbol and `{C}` when a rule lets mana be spent as though it were another type
    /// (`r111_spend_as`); each pays its own type when absent.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(type = "Array<number>", optional))]
    pub r111_pays: Option<crate::r111_spend_as::R111Pays>,
    /// The way the spell is cast, which a rule of the card may limit the mana of ("to cast it this way").
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub r112_way: Option<mtg_cards::value::CastWay>,
    /// How much of the generic mana is an X paid one mana of each of that many colors (`r112_x_colors`).
    #[serde(default, skip_serializing_if = "is_zero")]
    #[cfg_attr(feature = "ts", ts(as = "Option<u32>", optional))]
    pub r112_x_one_each: u32,
    /// The generic mana the cost takes more for each number of its symbols paid with life, where a limit on the total counts
    /// only the mana left (`clphyr_life`); empty when it takes no more.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    #[cfg_attr(feature = "ts", ts(as = "Option<Vec<u32>>", optional))]
    pub clphyr_more: Vec<u32>,
    /// Whether mana from a snow source pays each colored symbol (`SpendAs::SnowAsAnyColor`, CR 609.4b).
    #[serde(default, skip_serializing_if = "is_false")]
    #[cfg_attr(feature = "ts", ts(as = "Option<bool>", optional))]
    pub snow_any_color: bool,
    /// The mana the rules of what is paid for count, which the automatic payment spends where it can (`ce7_spend_wishes`).
    #[serde(skip)]
    #[cfg_attr(feature = "ts", ts(skip))]
    pub ce7_wishes: Vec<crate::ce7_spend_wishes::SpendWish>,
    /// The life the other parts of the cost pay, which has to be there after the damage the sources deal (`ce8_dealt`).
    #[serde(skip)]
    #[cfg_attr(feature = "ts", ts(skip))]
    pub ce8_reserved: u32,
}

#[allow(clippy::trivially_copy_pass_by_ref)]
const fn is_zero(value: &u32) -> bool {
    *value == 0
}

#[allow(clippy::trivially_copy_pass_by_ref)]
const fn is_false(flag: &bool) -> bool {
    !*flag
}

/// The mana values from which on some of the mana of `pool` and `sources` pays for a spell ("only to cast a spell with mana
/// value 4 or greater"), the least first: a larger X may be paid for where a smaller one is not (CR 202.3e).
pub(crate) fn value_thresholds(
    pool: &crate::mana::ManaPool,
    sources: &[crate::mana::ManaOption],
) -> Vec<u32> {
    let floating = pool.restricted().iter().map(|mana| &mana.only);
    let tapped = sources.iter().flat_map(|source| {
        std::iter::once(&source.only).chain(source.r120_restricted.iter().map(|mana| &mana.only))
    });
    let mut values: Vec<u32> = floating
        .chain(tapped)
        .flatten()
        .filter_map(|on| match on {
            SpendOn::Spell(filter) if filter.min_value > 0 => Some(filter.min_value),
            _ => None,
        })
        .collect();
    values.sort_unstable();
    values.dedup();
    values
}

impl Spend {
    /// A payment for neither a spell nor an ability: only mana without a restriction pays it.
    pub fn other() -> Self {
        Spend::default()
    }

    /// The payment of the cost `asked`, which takes `more` mana for its symbols paid with life (`clphyr_life`).
    pub(crate) fn taking_more(&self, more: &[u32], asked: &ManaCost) -> Cow<'_, Spend> {
        if more.is_empty() {
            return Cow::Borrowed(self);
        }
        Cow::Owned(Spend {
            clphyr_more: crate::clphyr_life::asked_as(more.to_vec(), asked),
            ..self.clone()
        })
    }

    /// A payment of a cumulative upkeep cost: mana restricted to it or to other costs pays it.
    pub fn cumulative_upkeep() -> Self {
        Spend {
            kind: SpendKind::CumulativeUpkeep,
            ..Spend::default()
        }
    }

    /// A payment for the special action `action`: mana restricted to it or to other costs pays it.
    pub fn special(action: SpecialAction) -> Self {
        Spend {
            kind: SpendKind::Special(action),
            ..Spend::default()
        }
    }

    /// `caster` casting `spell`; `has_x` when its cost has {X}.
    pub fn for_spell(state: &GameState, spell: ObjectId, caster: PlayerId, has_x: bool) -> Self {
        crate::faces::remembered(
            state,
            crate::faces::spend_table,
            (spell, caster, has_x),
            || Spend::for_spell_now(state, spell, caster, has_x),
        )
    }

    /// [`Spend::for_spell`], worked out afresh.
    fn for_spell_now(state: &GameState, spell: ObjectId, caster: PlayerId, has_x: bool) -> Self {
        let mut traits = traits_of(state, spell);
        if let Some(object) = state.object(spell) {
            traits.not_owned = object.owner() != caster;
            traits.shares_commander_type = shares_commander_type(state, spell, caster);
            traits.your_commander = state.is_commander(spell) && object.owner() == caster;
            // A card on its way to the stack is still in its zone; one on the stack remembers where it came from.
            traits.from_graveyard = match object.zone() {
                Zone::Graveyard(_) => true,
                Zone::Stack => object.cast_from_graveyard(),
                _ => false,
            };
            traits.from_exile = match object.zone() {
                Zone::Exile => true,
                Zone::Stack => object
                    .cast_record()
                    .is_some_and(|(zone, _)| zone == mtg_cards::refs::ZoneKind::Exile),
                _ => false,
            };
            traits.r114_card = r114_cast_card(object);
            traits.not_from_hand = match object.zone() {
                Zone::Hand(_) => false,
                Zone::Stack => !object.cast_from_hand(),
                _ => true,
            };
            // A spell on the stack remembers its kicker; one being announced learns it from its choices.
            traits.kicked = object.zone() == Zone::Stack
                && crate::announce::kicked(object.card(), object.paid_costs(), object.choices());
        }
        Spend {
            kind: SpendKind::Spell,
            traits,
            has_x,
            has_colorless: false,
            r111_pays: en1_spell_pays(state, spell, caster),
            r112_way: None,
            r112_x_one_each: 0,
            clphyr_more: Vec::new(),
            snow_any_color: state.object(spell).is_some_and(|object| {
                crate::rules::permission_spends_as(state, caster, object, SpendAs::SnowAsAnyColor)
            }),
            ce7_wishes: Vec::new(),
            ce8_reserved: 0,
        }
    }

    /// The payment once X is chosen: it counts in the mana value of the spell ("a spell with mana value 6 or greater", CR
    /// 202.3e), of which the card that is not on the stack yet tells nothing.
    #[must_use]
    pub(crate) fn clp_at_x(mut self, state: &GameState, what: &What, x: Option<u32>) -> Self {
        if let (What::Spell(spell), Some(x)) = (what, x)
            && !self.traits.face_down
            && let Some(object) = state
                .object(*spell)
                .filter(|object| object.zone() != Zone::Stack)
        {
            let symbols = u32::from(object.card().x_in_cost);
            self.traits.value = self.traits.value.saturating_add(symbols.saturating_mul(x));
        }
        self
    }

    /// The payment for a creature card cast for its bestow cost: an Aura spell, no creature spell (CR 702.103b).
    #[must_use]
    pub fn bestowed(mut self) -> Self {
        let aura = mtg_core::card::Subtype("Aura".to_owned());
        self.traits.types =
            crate::effects::without(self.traits.types, mtg_core::card::CardType::Creature);
        if !self.traits.subtypes.contains(&aura) {
            self.traits.subtypes.push(aura);
        }
        self
    }

    /// The payment for a card cast face down: a creature spell with no supertype, subtype or colour (CR 708.4).
    #[must_use]
    pub fn face_down(mut self) -> Self {
        self.traits = SpendTraits::default();
        self.traits.types = self.traits.types.with(mtg_core::card::CardType::Creature);
        self.traits.face_down = true;
        self
    }

    /// The payment for the spell as cast the way `way` says: a bestowed card is an Aura spell, a card cast face down a
    /// creature spell that is nothing else.
    #[must_use]
    pub fn cast_as(mut self, way: Option<mtg_cards::value::CastWay>) -> Self {
        self.r112_way = way;
        match way {
            Some(mtg_cards::value::CastWay::Bestow) => self.bestowed(),
            Some(way) if way.casts_face_down() => self.face_down(),
            Some(mtg_cards::value::CastWay::Disturb) => {
                let mut spend = self;
                spend.traits.disturb = true;
                spend
            }
            _ => self,
        }
    }

    /// Activating an ability of `source`; `has_x` when its cost has {X}.
    pub fn for_ability(state: &GameState, source: ObjectId, has_x: bool) -> Self {
        let mut traits = traits_of(state, source);
        traits.on_battlefield = state
            .object(source)
            .is_some_and(|object| matches!(object.zone(), Zone::Battlefield));
        Spend {
            kind: SpendKind::Ability,
            traits,
            has_x,
            has_colorless: false,
            r111_pays: state.object(source).and_then(|object| {
                crate::r111_spend_as::r112_pays_for(
                    state,
                    crate::characteristics::controller_of_object(state, object),
                    Some(source),
                )
            }),
            r112_way: None,
            r112_x_one_each: 0,
            clphyr_more: Vec::new(),
            snow_any_color: false,
            ce7_wishes: Vec::new(),
            ce8_reserved: 0,
        }
    }

    /// The payment for the ability `rules` at `address`, which is an equip ability when equip adds it (CR 702.6).
    #[must_use]
    pub fn of_ability(
        mut self,
        state: &GameState,
        address: crate::abilities::AbilityRef,
        rules: &mtg_cards::ability::Ability,
    ) -> Self {
        let kind = crate::activation_kind::specific(state, address, rules);
        self.traits.equip = kind == Some(mtg_cards::ability::ActivationKind::Equip);
        self.traits.power_up = kind == Some(mtg_cards::ability::ActivationKind::PowerUp);
        self
    }

    /// The payment as one of `cost`: it says whether the cost contains {C}.
    pub fn paying(&self, cost: &ManaCost) -> Cow<'_, Spend> {
        if self.has_colorless || !cost.symbols().contains(&ManaSymbol::Colorless) {
            return Cow::Borrowed(self);
        }
        Cow::Owned(Spend {
            has_colorless: true,
            ..self.clone()
        })
    }

    /// Whether mana restricted to `only` may be spent on this; mana with no restriction, or with a rider alone, may be
    /// spent on anything.
    pub fn allows(&self, only: &[SpendOn]) -> bool {
        !only.iter().any(SpendOn::restricts)
            || only.iter().any(|on| match on {
                SpendOn::Spell(filter) => {
                    self.kind == SpendKind::Spell && filter.holds(&self.traits)
                }
                SpendOn::Ability(filter) => {
                    self.kind == SpendKind::Ability && filter.holds(&self.traits)
                }
                SpendOn::CostWithX => self.kind != SpendKind::Other && self.has_x,
                SpendOn::CostWithColorless => self.has_colorless,
                // A special action is paid as a cost that is neither a spell's nor an ability's.
                SpendOn::OtherCosts => matches!(
                    self.kind,
                    SpendKind::Other | SpendKind::Special(_) | SpendKind::CumulativeUpkeep
                ),
                SpendOn::CumulativeUpkeep => self.kind == SpendKind::CumulativeUpkeep,
                SpendOn::Special(action) => {
                    self.kind == SpendKind::Special(*action)
                        // A morph cost or a manifested creature's mana cost turns a permanent face up as well.
                        || *action == SpecialAction::TurnFaceUp
                            && self.kind == SpendKind::Special(SpecialAction::TurnUpMorphOrManifest)
                }
                SpendOn::R114LastExiled { card } => {
                    self.kind == SpendKind::Spell
                        && card.is_some()
                        && self.traits.r114_card == *card
                }
                // A rider limits nothing, so it neither allows nor refuses a payment.
                SpendOn::When(_)
                | SpendOn::Uncounterable(_)
                | SpendOn::Snow
                | SpendOn::R112NotGeneric
                | SpendOn::Enters(_) => false,
            })
    }

    /// The payment made by `player`, with the mana the rules let them spend as though it were another type.
    #[must_use]
    pub fn r111_by(mut self, state: &GameState, player: PlayerId) -> Self {
        self.r111_pays = crate::r111_spend_as::r111_pays(state, player);
        self
    }

    /// Whether the payment is for neither a spell nor an ability, so serializing can leave it out.
    pub const fn is_other(&self) -> bool {
        matches!(self.kind, SpendKind::Other)
    }
}

/// The kind of a mana source that a filter of sources reads: its types, supertypes and subtypes as the game sees it now.
pub(crate) fn source_kind(state: &GameState, id: ObjectId) -> SpendTraits {
    let full = traits_of(state, id);
    SpendTraits {
        types: full.types,
        supertypes: full.supertypes,
        subtypes: full.subtypes,
        all_creature_types: full.all_creature_types,
        // Only a permanent is remembered ("mana produced by ~"); a card making mana from a hand stays hidden.
        made_by: state
            .object(id)
            .filter(|object| object.zone() == Zone::Battlefield)
            .map(|object| (id, object.reference().counter)),
        ..SpendTraits::default()
    }
}

/// What a restriction reads of the object: its types, supertypes, subtypes and number of colors as the game sees it now.
pub(crate) fn traits_of(state: &GameState, id: ObjectId) -> SpendTraits {
    crate::faces::remembered(state, crate::faces::traits_table, id, || {
        traits_now(state, id)
    })
}

/// What a token that has ceased to exist was printed as: a Treasure sacrificed for its mana is still the Treasure the
/// mana came from (CR 608.2h).
fn clp_ceased_traits(state: &GameState, id: ObjectId) -> SpendTraits {
    let Some(card) = state.source_object(id).map(GameObject::card) else {
        return SpendTraits::default();
    };
    SpendTraits {
        types: card.types.iter().copied().collect(),
        supertypes: card.supertypes.iter().copied().collect(),
        subtypes: card.subtypes.clone(),
        ..SpendTraits::default()
    }
}

/// [`traits_of`], worked out afresh.
fn traits_now(state: &GameState, id: ObjectId) -> SpendTraits {
    let (Some(object), Some(chars)) = (
        state.object(id),
        crate::characteristics::borrowed(state, id),
    ) else {
        return clp_ceased_traits(state, id);
    };
    let card = object.card();
    let mut subtypes: Vec<_> = card
        .subtypes
        .iter()
        .filter(|subtype| chars.has_subtype(&card.subtypes, subtype))
        .cloned()
        .collect();
    for subtype in &chars.subtypes {
        if !subtypes.contains(subtype) {
            subtypes.push(subtype.clone());
        }
    }
    // The X a spell on the stack was cast for counts in its mana value (CR 202.3e).
    let announced_x = match object.choices().x {
        Some(x) if object.zone() == Zone::Stack && object.face_down().is_none() => {
            u32::from(card.x_in_cost).saturating_mul(x)
        }
        _ => 0,
    };
    let keywords = crate::keywords::keywords_of(state, id);
    SpendTraits {
        types: chars.types,
        supertypes: card.supertypes.iter().copied().collect(),
        subtypes,
        all_creature_types: chars.all_creature_types,
        colors: u8::try_from(chars.colors.iter().count()).unwrap_or(u8::MAX),
        color_set: chars.colors,
        value: object.mana_value().saturating_add(announced_x),
        x_in_cost: card.x_in_cost > 0,
        devoid: keywords.contains(&&mtg_cards::keyword::Keyword::Devoid),
        flashback: keywords
            .iter()
            .any(|keyword| matches!(keyword, mtg_cards::keyword::Keyword::Flashback(_))),
        foretell: keywords
            .iter()
            .any(|keyword| matches!(keyword, mtg_cards::keyword::Keyword::Foretell(_))),
        freerunning: keywords
            .iter()
            .any(|keyword| matches!(keyword, mtg_cards::keyword::Keyword::Freerunning(_))),
        no_abilities: keywords.is_empty()
            && chars.abilities.is_empty()
            && crate::ability_reader::abilities_of(state, id).is_empty()
            && card.manual.is_empty(),
        ..SpendTraits::default()
    }
}

/// The creature types `id` has now, and whether it has every one (a changeling).
fn creature_types(state: &GameState, id: ObjectId) -> Option<(Vec<Subtype>, bool)> {
    let (object, chars) = (
        state.object(id)?,
        crate::characteristics::borrowed(state, id)?,
    );
    let card = object.card();
    let mut types: Vec<Subtype> = Vec::new();
    let printed = card
        .subtypes
        .iter()
        .filter(|subtype| chars.has_subtype(&card.subtypes, subtype));
    for subtype in chars.subtypes.iter().chain(printed) {
        if subtype.is_creature_type() && !types.contains(subtype) {
            types.push(subtype.clone());
        }
    }
    Some((types, chars.all_creature_types))
}

/// Whether `spell` shares a creature type with a commander `caster` owns: a changeling shares one with anything that has
/// a creature type, and a commander with none (or none at all) shares nothing.
fn shares_commander_type(state: &GameState, spell: ObjectId, caster: PlayerId) -> bool {
    // Every spell asks, so the work waits for a commander and for a spell with a creature type.
    let mut commanders = state
        .commanders()
        .filter(|id| state.object(*id).is_some_and(|o| o.owner() == caster))
        .peekable();
    if commanders.peek().is_none() {
        return false;
    }
    let Some((own, own_all)) =
        creature_types(state, spell).filter(|(own, all)| *all || !own.is_empty())
    else {
        return false;
    };
    commanders
        .filter_map(|id| creature_types(state, id))
        .any(|(theirs, their_all)| {
            theirs.iter().any(|subtype| own.contains(subtype))
                || their_all
                || (own_all && !theirs.is_empty())
        })
}

/// One mana source of a payment as it is activated: the mana its own cost takes from the pool just before.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Step {
    /// The ability.
    pub source: ManaSource,
    /// The mana its cost takes from the pool; empty for a source that costs no mana.
    pub paid: Vec<ManaType>,
    /// The part of it that carries a rider, such as snow mana (each is also in `paid`).
    pub restricted: Vec<Restricted>,
}

/// The mana a payment spent, as the events name it.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Spent {
    /// All of it, by type.
    pub mana: Vec<ManaType>,
    /// The part of it that was restricted (each is also in `mana`).
    pub restricted: Vec<Restricted>,
    /// The sources the payment taps, in the order they are activated.
    pub steps: Vec<Step>,
}

/// Whether the mana may be spent only on some things: a rider alone (snow, "when you spend this mana") keeps it from
/// nothing (CR 106.6).
pub(crate) fn clj3_locked(only: &[SpendOn]) -> bool {
    only.iter().any(SpendOn::restricts)
}

/// The rider a snow source's mana carries (CR 107.4h): it pays for `{S}` and counts as snow mana spent.
pub(crate) fn snow_rider(state: &GameState, source: ObjectId) -> Option<SpendOn> {
    crate::characteristics::has_supertype(state, source, mtg_core::card::Supertype::Snow)
        .then_some(SpendOn::Snow)
}

/// The card a spell is cast as, as it was in exile (`SpendOn::R114LastExiled`): the card itself while it is announced
/// from exile, and the incarnation before the stack once it is there; none for a spell cast from anywhere else.
fn r114_cast_card(object: &crate::object::GameObject) -> Option<(ObjectId, u32)> {
    match object.zone() {
        Zone::Exile => Some((object.id, object.counter())),
        Zone::Stack
            if object
                .cast_record()
                .is_some_and(|(zone, _)| zone == mtg_cards::refs::ZoneKind::Exile) =>
        {
            Some((object.id, object.counter().saturating_sub(1)))
        }
        _ => None,
    }
}

/// The uses with the card the mana's source exiled last fixed in them (`SpendOn::R114LastExiled`); `None` when the
/// source holds no card still in exile, so the mana could pay for nothing.
pub(crate) fn r114_fix_exiled(
    state: &GameState,
    source: Option<ObjectId>,
    only: Vec<SpendOn>,
) -> Option<Vec<SpendOn>> {
    if !only
        .iter()
        .any(|on| matches!(on, SpendOn::R114LastExiled { card: None }))
    {
        return Some(only);
    }
    let source = state.object(source?)?.reference();
    let card = crate::memory::recall(state, source, mtg_cards::refs::EXILED_SLOT)
        .into_iter()
        .rev()
        .find(|card| {
            state.object(card.id).is_some_and(|object| {
                object.zone() == Zone::Exile && object.counter() == card.counter
            })
        })?;
    Some(
        only.into_iter()
            .map(|on| match on {
                SpendOn::R114LastExiled { card: None } => SpendOn::R114LastExiled {
                    card: Some((card.id, card.counter)),
                },
                other => other,
            })
            .collect(),
    )
}

/// Which mana pays each symbol for `caster` casting `spell`: what the rules in play say, and what the permission it is cast
/// through adds (`SpendAs::ColorlessAsAnyColor`).
fn en1_spell_pays(
    state: &GameState,
    spell: ObjectId,
    caster: PlayerId,
) -> Option<crate::r111_spend_as::R111Pays> {
    let pays = crate::r111_spend_as::r111_pays(state, caster);
    let colorless = state.object(spell).is_some_and(|object| {
        crate::rules::permission_spends_as(state, caster, object, SpendAs::ColorlessAsAnyColor)
    });
    if colorless {
        Some(crate::r111_spend_as::en1_colorless_any_color(pays))
    } else {
        pays
    }
}
