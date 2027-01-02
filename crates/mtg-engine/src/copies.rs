//! Copies (CR 707): the copiable values of an object, the copy effect that gives them to a permanent, and the event
//! that begins it.
//!
//! A copy effect is the first layer (CR 613.1a): the permanent's card is replaced by the copiable values the effect
//! names, and every other effect (counters, auras, `becomes` effects, type changes) applies on top through the layers
//! as usual. Later copy effects replace earlier ones (CR 613.7). The values are a [`CardDefinition`], so the name,
//! mana cost, types, abilities, power, toughness and loyalty of the copy are read from it wherever the card is.

use std::hash::{Hash, Hasher};
use std::sync::Arc;

use mtg_cards::CardDefinition;
use mtg_core::ids::{ObjectId, PlayerId};
use serde::{Deserialize, Serialize};

use crate::abilities::AbilityObject;
use crate::choose::{Choices, Target};
use crate::error::EngineError;
use crate::events::Event;
use crate::fold::{invalid, reset_passes};
use crate::hash::stable_hash;
use crate::merged::Merged;
use crate::object::{GameObject, ObjectKind, ObjectRef, PermanentState};
use crate::snapshot::Snapshot;
use crate::state::{GameState, Tally};
use crate::zones::{Placement, Zone};

/// A copy effect on a permanent: the object it copies and the copiable values it gives (CR 707.2).
#[derive(Debug, Clone)]
pub struct CopyEffect {
    of: ObjectRef,
    definition: Arc<CardDefinition>,
    fingerprint: u64,
    timestamp: u64,
    /// When the effect ends: in the cleanup step ("until end of turn") or as a player's next turn begins; never for a
    /// lasting copy.
    ends: Option<C10XpCopyEnds>,
    /// The copy effect this temporary one is over, which applies again when it ends (CR 613.7).
    under: Option<Box<CopyEffect>>,
    /// What the permanent shows once a card merged with it after the effect began, and the card of it the values are of.
    merged: Option<(ObjectId, Arc<CardDefinition>)>,
}

impl CopyEffect {
    /// A copy of `of` with these copiable values, made at `timestamp`.
    pub(crate) fn new(of: ObjectRef, definition: Arc<CardDefinition>, timestamp: u64) -> Self {
        CopyEffect {
            of,
            fingerprint: stable_hash(&*definition),
            definition,
            timestamp,
            ends: None,
            under: None,
            merged: None,
        }
    }

    /// What the permanent shows: the copiable values, or what a card that merged with it later made of them
    /// (CR 613.7, 729.2a).
    pub fn shown(&self) -> &CardDefinition {
        self.shared()
    }

    /// [`CopyEffect::shown`], to keep.
    pub(crate) fn shared(&self) -> &Arc<CardDefinition> {
        match &self.merged {
            Some((_, merged)) => merged,
            None => &self.definition,
        }
    }

    /// Works out what the permanent shows under this effect and the ones it is over once it is made of `merged`: the
    /// values stay with the card that was on top as the first card merged after the effect began, `on_top` now.
    pub(crate) fn over(&mut self, merged: &Merged, on_top: ObjectId) {
        let card = self.merged.as_ref().map_or(on_top, |(card, _)| *card);
        self.merged = Some((card, Arc::new(merged.with_copied(card, &self.definition))));
        if let Some(under) = self.under.as_mut() {
            under.over(merged, on_top);
        }
    }

    /// The same effect ending as `ends` says, over the copy effect `under` it (if any).
    fn temporary(mut self, ends: C10XpCopyEnds, under: Option<CopyEffect>) -> Self {
        self.ends = Some(ends);
        self.under = under.map(Box::new);
        self
    }

    /// Whether the effect ends at some point (with the turn, or as a player's next turn begins).
    pub const fn is_temporary(&self) -> bool {
        self.ends.is_some()
    }

    /// Whether this effect or a temporary one it is over ends at `ends`.
    pub fn c10_xp_ends_at(&self, ends: C10XpCopyEnds) -> bool {
        self.ends.is_some_and(|own| {
            own == ends
                || self
                    .under
                    .as_ref()
                    .is_some_and(|under| under.c10_xp_ends_at(ends))
        })
    }

    /// The objects whose staying attached keeps this effect or one it is over going.
    pub(crate) fn r370_attached_ends(&self) -> Vec<ObjectRef> {
        let mut found: Vec<ObjectRef> = self
            .under
            .as_ref()
            .map_or_default(|under| under.r370_attached_ends());
        if let Some(C10XpCopyEnds::Unattached(by)) = self.ends {
            found.push(by);
        }
        found
    }

    /// The objects whose staying tapped keeps this effect or one it is over going.
    pub(crate) fn r6104_tapped_ends(&self) -> Vec<ObjectRef> {
        let mut found: Vec<ObjectRef> = self
            .under
            .as_ref()
            .map_or_default(|under| under.r6104_tapped_ends());
        if let Some(C10XpCopyEnds::R6104Untapped(by)) = self.ends {
            found.push(by);
        }
        found
    }

    /// The objects whose leaving the battlefield ends one of the copy effects.
    pub(crate) fn ce8_left_ends(&self) -> Vec<ObjectRef> {
        let mut found: Vec<ObjectRef> = self
            .under
            .as_ref()
            .map_or_default(|under| under.ce8_left_ends());
        if let Some(C10XpCopyEnds::Ce8Left(by)) = self.ends {
            found.push(by);
        }
        found
    }

    /// What the permanent is a copy of once the temporary effects that end at `ends` are gone; the others stay in their
    /// order (CR 613.7).
    fn without(mut self, ends: C10XpCopyEnds) -> Option<CopyEffect> {
        let rest = self.under.take().and_then(|under| under.without(ends));
        match self.ends {
            None => Some(self),
            Some(own) if own == ends => rest,
            Some(_) => {
                self.under = rest.map(Box::new);
                Some(self)
            }
        }
    }

    /// The object copied, as it was when the copy effect began.
    pub const fn of(&self) -> ObjectRef {
        self.of
    }

    /// The copiable values the effect gives, exceptions included (CR 707.9b).
    pub fn definition(&self) -> &CardDefinition {
        &self.definition
    }

    /// The timestamp of the copy effect: a later one replaces an earlier one (CR 613.7).
    pub const fn timestamp(&self) -> u64 {
        self.timestamp
    }
}

impl PartialEq for CopyEffect {
    fn eq(&self, other: &Self) -> bool {
        self.of == other.of
            && self.fingerprint == other.fingerprint
            && self.timestamp == other.timestamp
            && self.ends == other.ends
            && self.under == other.under
    }
}

impl Eq for CopyEffect {}

// The values hash once, when the effect is made.
impl Hash for CopyEffect {
    fn hash<H: Hasher>(&self, state: &mut H) {
        self.of.hash(state);
        self.fingerprint.hash(state);
        self.timestamp.hash(state);
        // Left out for a lasting effect, which hashes as it did before copies could end.
        if let Some(ends) = self.ends {
            true.hash(state);
            self.under.hash(state);
            match ends {
                C10XpCopyEnds::NextTurnOf(player) => player.hash(state),
                C10XpCopyEnds::Unattached(by) => by.hash(state),
                C10XpCopyEnds::R6104Untapped(by) => {
                    2u8.hash(state);
                    by.hash(state);
                }
                C10XpCopyEnds::Ce8Left(by) => {
                    8u8.hash(state);
                    by.hash(state);
                }
                C10XpCopyEnds::R707Static(by) => {
                    3u8.hash(state);
                    by.hash(state);
                }
                C10XpCopyEnds::R115FaceDown => 4u8.hash(state),
                C10XpCopyEnds::R513EndStep => 5u8.hash(state),
                C10XpCopyEnds::Cleanup => {}
            }
        }
    }
}

/// When a temporary copy effect ends.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum C10XpCopyEnds {
    /// In the cleanup step of the turn ("until end of turn", CR 514.2).
    Cleanup,
    /// As this player's next turn begins ("until your next turn", CR 611.2b), or the next turn after the player left.
    NextTurnOf(PlayerId),
    /// Once this object is no longer attached to the copy ("for as long as this Equipment remains attached to it").
    Unattached(ObjectRef),
    /// Once this object is no longer tapped on the battlefield ("for as long as that creature remains tapped").
    R6104Untapped(ObjectRef),
    /// Once this object has left the battlefield ("until this Aura leaves the battlefield").
    Ce8Left(ObjectRef),
    /// Once the static ability of this permanent no longer makes it (`R707CopyOf`, CR 707.2, 613.2a).
    R707Static(ObjectRef),
    /// As the permanent is turned face down ("until this creature is turned face down").
    R115FaceDown,
    /// As the next end step begins ("until the next end step", CR 513).
    R513EndStep,
}

/// A permanent became a copy of another object (CR 707.2): its copiable values are now those of the copy effect, with a
/// timestamp of its own. It follows the move to the battlefield in the batch of a permanent that enters as a copy
/// (CR 614.1c), so the copy is what enters and what triggers.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
pub struct BecameCopy {
    /// The permanent that is the copy.
    pub object: ObjectId,
    /// The object it copies, as it was.
    pub of: ObjectRef,
    /// The copiable values, so a log folds to the same game with no card data at hand.
    #[cfg_attr(feature = "ts", ts(skip))]
    pub definition: Arc<CardDefinition>,
    /// The copy ends in the cleanup step of the turn, and the permanent is what it was before ("until end of turn").
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    #[cfg_attr(feature = "ts", ts(as = "Option<bool>", optional))]
    pub until_end_of_turn: bool,
    /// The copy ends as this player's next turn begins, and the permanent is what it was before ("until your next turn").
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub until_next_turn_of: Option<PlayerId>,
    /// The copy ends once this object is no longer attached to the permanent ("for as long as this Equipment remains
    /// attached to it").
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub attached_by: Option<ObjectRef>,
    /// The copy ends once this object is no longer tapped on the battlefield ("for as long as that creature remains
    /// tapped").
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub r6104_while_tapped: Option<ObjectRef>,
    /// The copy ends once this object has left the battlefield ("until this Aura leaves the battlefield"), attached or not.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub ce8_until_left: Option<Box<ObjectRef>>,
    /// The copy is the one the static ability of this permanent makes (`R707CopyOf`), begun and ended in housekeeping.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub r707_static: Option<ObjectRef>,
    /// The copy ends once the permanent is turned face down ("until this creature is turned face down").
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    #[cfg_attr(feature = "ts", ts(as = "Option<bool>", optional))]
    pub r115_until_face_down: bool,
    /// The copy ends as the next end step begins ("until the next end step", CR 513).
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    #[cfg_attr(feature = "ts", ts(as = "Option<bool>", optional))]
    pub r513_until_end_step: bool,
}

/// A spell was copied (CR 707.10): the copy is a spell on the stack above the original, controlled by the player who
/// copied it. It is not cast, and it ceases to exist when it leaves the stack, except onto the battlefield as a token.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
pub struct SpellCopy {
    /// The copy's object.
    pub object: ObjectId,
    /// The spell it copies, as it was.
    pub of: ObjectRef,
    /// Who controls the copy.
    pub controller: PlayerId,
    /// The copiable values of the spell, the face it is in use as and the exceptions applied.
    #[cfg_attr(feature = "ts", ts(skip))]
    pub definition: Arc<CardDefinition>,
    /// What the original announced (the modes, X, optional costs and targets), with the new targets the copy chose.
    #[serde(default, skip_serializing_if = "Choices::is_empty")]
    #[cfg_attr(feature = "ts", ts(as = "Option<Choices>", optional))]
    pub choices: Choices,
    /// The controller chose new targets for the copy (CR 707.10c), which is choosing targets (CR 115.1).
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    #[cfg_attr(feature = "ts", ts(skip))]
    pub chose_targets: bool,
    /// The spell had left the stack: the copy is made from what a delayed trigger kept of it (epic, CR 702.50a).
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    #[cfg_attr(feature = "ts", ts(skip))]
    pub left: bool,
}

/// A spell as it resolved, which the delayed trigger it set up keeps so that the trigger can copy it after it has left
/// the stack (epic, CR 702.50a).
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct KeptSpell {
    /// The spell, as it was.
    pub of: ObjectRef,
    /// Its copiable values: the face it was in use as.
    pub definition: Arc<CardDefinition>,
    /// What it announced: the modes, X, optional costs and targets.
    #[serde(default, skip_serializing_if = "Choices::is_empty")]
    pub choices: Choices,
}

/// A card in exile was copied (CR 707.12): the copy is a token card in exile, owned by the player who made it, who may
/// cast it. It ceases to exist as soon as it is in any zone but the stack (CR 704.5e).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
pub struct CardCopy {
    /// The copy's object.
    pub object: ObjectId,
    /// The card it copies, as it was.
    pub of: ObjectRef,
    /// Who owns the copy.
    pub owner: PlayerId,
    /// The copiable values of the card.
    #[cfg_attr(feature = "ts", ts(skip))]
    pub definition: Arc<CardDefinition>,
    /// The card is named from outside the game (`Effect::CopyNamedCard`) or was a spell that left nothing (a copied spell with
    /// paradigm): `of` is the source that made the copy.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    #[cfg_attr(feature = "ts", ts(as = "Option<bool>", optional))]
    pub outside: bool,
}

/// An activated or triggered ability was copied (CR 707.10): the copy is an ability on the stack above the original,
/// controlled by the player who copied it. It is neither activated nor triggered.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
pub struct AbilityCopy {
    /// The copy's object.
    pub object: ObjectId,
    /// The ability it copies, as it was.
    pub of: ObjectRef,
    /// Who controls the copy.
    pub controller: PlayerId,
    /// What the original announced, with the new targets the copy chose.
    #[serde(default, skip_serializing_if = "Choices::is_empty")]
    #[cfg_attr(feature = "ts", ts(as = "Option<Choices>", optional))]
    pub choices: Choices,
    /// The controller chose new targets for the copy (CR 707.10c), which is choosing targets (CR 115.1).
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    #[cfg_attr(feature = "ts", ts(skip))]
    pub chose_targets: bool,
}

/// Folds the event: the permanent takes the copy effect, which replaces any earlier one.
pub(crate) fn fold(state: &mut GameState, event: &BecameCopy) -> Result<(), EngineError> {
    let timestamp = state.next_timestamp;
    let object = state
        .objects
        .get_mut(&event.object)
        .ok_or_else(|| invalid(format!("{:?} does not exist", event.object)))?;
    if object.kind() == ObjectKind::Ability {
        return Err(invalid("an ability on the stack is not copied into"));
    }
    let permanent = object
        .permanent
        .as_mut()
        .ok_or_else(|| invalid(format!("{:?} is not a permanent", event.object)))?;
    let began = CopyEffect::new(event.of, Arc::clone(&event.definition), timestamp);
    // A lasting copy replaces the temporary ones under it too; a temporary one keeps what it is over (CR 613.7).
    let ends = match (
        event.until_end_of_turn,
        event.until_next_turn_of,
        event.attached_by.or(event.r6104_while_tapped),
    ) {
        _ if event.r707_static.is_some() => event.r707_static.map(C10XpCopyEnds::R707Static),
        _ if let Some(by) = &event.ce8_until_left => Some(C10XpCopyEnds::Ce8Left(**by)),
        _ if event.r115_until_face_down => Some(C10XpCopyEnds::R115FaceDown),
        _ if event.r513_until_end_step => Some(C10XpCopyEnds::R513EndStep),
        (_, _, Some(by)) if event.attached_by.is_none() => Some(C10XpCopyEnds::R6104Untapped(by)),
        (_, _, Some(by)) => Some(C10XpCopyEnds::Unattached(by)),
        (_, Some(player), None) => Some(C10XpCopyEnds::NextTurnOf(player)),
        (true, None, None) => Some(C10XpCopyEnds::Cleanup),
        (false, None, None) => None,
    };
    state.possible.ends_copies |= matches!(
        ends,
        Some(
            C10XpCopyEnds::Unattached(_)
                | C10XpCopyEnds::R6104Untapped(_)
                | C10XpCopyEnds::Ce8Left(_)
        )
    );
    permanent.copy = Some(match ends {
        Some(ends) => began.temporary(ends, permanent.copy.take()),
        None => began,
    });
    state.next_timestamp += 1;
    note_definition(state, &event.definition);
    Ok(())
}

/// Folds the event: the copy is a new spell on top of the stack, above the one it copies (CR 707.10).
pub(crate) fn fold_spell(state: &mut GameState, copy: &SpellCopy) -> Result<(), EngineError> {
    let id = copy.object;
    if state.objects.contains_key(&id) || state.ceased.contains_key(&id) {
        return Err(invalid(format!("{id:?} already exists")));
    }
    if !state.is_alive(copy.controller) {
        return Err(invalid(format!(
            "{:?} is out of the game and cannot control a spell",
            copy.controller
        )));
    }
    if !copy.left && !on_the_stack(state, copy.of, false) {
        return Err(invalid(format!(
            "{:?} is not a spell on the stack",
            copy.of
        )));
    }
    for target in copy.choices.targeted_objects() {
        state.tally_object(target, Some(copy.controller), Tally::Targeted);
    }
    let mut spell = GameObject::new(
        id,
        copy.controller,
        Arc::clone(&copy.definition),
        Zone::Stack,
    );
    spell.kind = ObjectKind::Token;
    spell.choices.clone_from(&copy.choices);
    // No mana was spent to cast a copy: sunburst, converge and adamant count none (CR 707.10, 601.2h).
    spell.choices.mp5_forget_mana();
    spell.stack_copy = Some(copy.of);
    note_definition(state, &copy.definition);
    state.objects.insert(id, spell);
    state.zones.insert(Zone::Stack, id, Placement::Top);
    state.next_object = state.next_object.max(id.get() + 1);
    crate::rf1a_aimed::note(state, id);
    reset_passes(state);
    Ok(())
}

/// Folds the event: the copy is a new token card on top of the exile zone, a copy of a card that lies there or in a hand
/// (CR 707.12).
pub(crate) fn fold_card(state: &mut GameState, copy: &CardCopy) -> Result<(), EngineError> {
    let id = copy.object;
    if state.objects.contains_key(&id) || state.ceased.contains_key(&id) {
        return Err(invalid(format!("{id:?} already exists")));
    }
    if !state.is_alive(copy.owner) {
        return Err(invalid(format!(
            "{:?} is out of the game and cannot own a copy",
            copy.owner
        )));
    }
    let copied = copy.outside
        || state.objects.get(&copy.of.id).is_some_and(|card| {
            card.counter() == copy.of.counter
                && ((matches!(
                    card.zone(),
                    Zone::Exile | Zone::Hand(_) | Zone::Graveyard(_)
                ) && card.kind() == ObjectKind::Card)
                    || card.permanent().is_some_and(PermanentState::prepared))
        });
    if !copied {
        return Err(invalid(format!(
            "{:?} is not a card in exile, a hand or a graveyard or a prepared permanent",
            copy.of
        )));
    }
    let mut card = GameObject::new(id, copy.owner, Arc::clone(&copy.definition), Zone::Exile);
    card.kind = ObjectKind::Token;
    card.stack_copy = Some(copy.of);
    note_definition(state, &copy.definition);
    state.objects.insert(id, card);
    state.zones.insert(Zone::Exile, id, Placement::Top);
    state.next_object = state.next_object.max(id.get() + 1);
    Ok(())
}

/// Folds the event: a copy of a card that is anywhere but on the stack ceases to exist (CR 704.5e).
pub(crate) fn fold_card_ceased(state: &mut GameState, object: ObjectId) -> Result<(), EngineError> {
    let copy = state
        .objects
        .get(&object)
        .filter(|copy| copy.kind() == ObjectKind::Token && copy.copied_from().is_some())
        .ok_or_else(|| invalid(format!("{object:?} is not a copy of a card")))?;
    if matches!(copy.zone(), Zone::Stack | Zone::Battlefield) {
        return Err(invalid(format!(
            "{object:?} is in {:?}, where a copy of a card stays",
            copy.zone()
        )));
    }
    crate::tokens::cease(state, object);
    Ok(())
}

/// Keeps the ability `id`, which leaves the stack, while another object on the stack is about it or targets it.
pub(crate) fn keep_left_ability(state: &mut GameState, id: ObjectId) {
    let Some(left) = state.object(id) else {
        return;
    };
    let named = Target::Object(left.reference());
    let about = |other: &GameObject| {
        other
            .ability()
            .and_then(AbilityObject::cause)
            .is_some_and(|cause| {
                cause.source.map(Target::Object) == Some(named) || cause.subjects.contains(&named)
            })
    };
    let read = state
        .stack()
        .iter()
        .filter(|other| **other != id)
        .filter_map(|other| state.object(*other))
        .any(about)
        || state
            .pending_triggers()
            .iter()
            .any(|pending| pending.trigger().cause.source.map(Target::Object) == Some(named));
    if read {
        let left = left.clone();
        state.tallies.left_abilities.push(left);
    }
}

/// The ability `reference` names on the stack, or as it was when it left the stack.
pub(crate) fn ability_named(state: &GameState, reference: ObjectRef) -> Option<&GameObject> {
    state
        .object(reference.id)
        .filter(|_| on_the_stack(state, reference, true))
        .or_else(|| {
            state
                .tallies
                .left_abilities
                .iter()
                .find(|left| left.reference() == reference)
        })
}

/// Folds the event: the copy is a new ability on top of the stack, above the one it copies (CR 707.10).
pub(crate) fn fold_ability(state: &mut GameState, copy: &AbilityCopy) -> Result<(), EngineError> {
    let id = copy.object;
    if state.objects.contains_key(&id) || state.ceased.contains_key(&id) {
        return Err(invalid(format!("{id:?} already exists")));
    }
    if !state.is_alive(copy.controller) {
        return Err(invalid(format!(
            "{:?} is out of the game and cannot control an ability",
            copy.controller
        )));
    }
    let original = ability_named(state, copy.of)
        .ok_or_else(|| invalid(format!("{:?} is not an ability on the stack", copy.of)))?;
    let ability = original
        .ability()
        .cloned()
        .ok_or_else(|| invalid(format!("{:?} is not an ability on the stack", copy.of)))?;
    let face = original.choices.face;
    let source = state.source_object(ability.source().id).ok_or_else(|| {
        invalid(format!(
            "the source {:?} of an ability is gone",
            ability.source()
        ))
    })?;
    let mut object =
        GameObject::on_stack(id, copy.controller, source, copy.choices.clone(), ability);
    object.choices.face = face;
    object.stack_copy = Some(copy.of);
    for target in copy.choices.targeted_objects() {
        state.tally_object(target, Some(copy.controller), Tally::Targeted);
    }
    state.objects.insert(id, object);
    state.zones.insert(Zone::Stack, id, Placement::Top);
    state.next_object = state.next_object.max(id.get() + 1);
    crate::rf1a_aimed::note(state, id);
    reset_passes(state);
    Ok(())
}

/// Whether `reference` names an ability (`ability`) or a spell on the stack, as it was named.
fn on_the_stack(state: &GameState, reference: ObjectRef, ability: bool) -> bool {
    state.object(reference.id).is_some_and(|object| {
        object.counter() == reference.counter
            && object.zone() == Zone::Stack
            && (object.kind() == ObjectKind::Ability) == ability
    })
}

/// Ends the copy effects of `permanent` that last until it is turned face down, as it is (CR 708.8); the others stay.
pub(crate) fn r115_end_face_down(permanent: &mut crate::object::PermanentState) {
    if let Some(copy) = permanent.copy.take() {
        permanent.copy = if copy.c10_xp_ends_at(C10XpCopyEnds::R115FaceDown) {
            copy.without(C10XpCopyEnds::R115FaceDown)
        } else {
            Some(copy)
        };
    }
}

/// Folds the event: a temporary copy effect ends, and the permanent is a copy of what it was a copy of before, if anything.
pub(crate) fn fold_ended(state: &mut GameState, ended: &Event) -> Result<(), EngineError> {
    let &Event::CopyEnded {
        object,
        next_turn_of,
        attached_by,
        r6104_tapped,
        ce8_left,
        r707_static,
        r513_end_step,
    } = ended
    else {
        return Err(invalid("not the end of a copy"));
    };
    let ends = match (attached_by, r6104_tapped, next_turn_of) {
        _ if let Some(by) = r707_static => C10XpCopyEnds::R707Static(by),
        _ if let Some(by) = ce8_left => C10XpCopyEnds::Ce8Left(by),
        _ if r513_end_step => C10XpCopyEnds::R513EndStep,
        (Some(by), _, _) => C10XpCopyEnds::Unattached(by),
        (None, Some(by), _) => C10XpCopyEnds::R6104Untapped(by),
        (None, None, Some(player)) => C10XpCopyEnds::NextTurnOf(player),
        (None, None, None) => C10XpCopyEnds::Cleanup,
    };
    let permanent = state
        .objects
        .get_mut(&object)
        .and_then(|o| o.permanent.as_mut())
        .ok_or_else(|| invalid(format!("{object:?} is not a permanent")))?;
    match permanent.copy.take() {
        Some(copy) if copy.c10_xp_ends_at(ends) => {
            permanent.copy = copy.without(ends);
            Ok(())
        }
        other => {
            permanent.copy = other;
            Err(invalid(format!(
                "{object:?} is not under a copy effect that ends now"
            )))
        }
    }
}

/// Whether a copy effect lasts only while another object stays attached, tapped or on the battlefield.
fn ends_with_another(state: &GameState) -> bool {
    state
        .objects()
        .filter_map(GameObject::copy_effect)
        .any(|copy| {
            !(copy.r370_attached_ends().is_empty()
                && copy.r6104_tapped_ends().is_empty()
                && copy.ce8_left_ends().is_empty())
        })
}

/// The `CopyEnded` events of the copy effects that lasted while an object stayed attached to the copy, once it no longer
/// is: it moved to another permanent, was unattached or left the battlefield (CR 611.2b).
pub(crate) fn r370_unattached_copies(state: &GameState) -> Vec<Event> {
    if !state.possible.ends_copies {
        debug_assert!(!ends_with_another(state), "a copy that ends was not noted");
        return Vec::new();
    }
    let mut events = Vec::new();
    for object in state.objects() {
        let Some(copy) = object.copy_effect() else {
            continue;
        };
        for by in copy.r370_attached_ends() {
            let held = state
                .object(by.id)
                .is_some_and(|source| source.counter() == by.counter)
                && state.host_of(by.id) == Some(object.id());
            if !held {
                events.push(Event::CopyEnded {
                    object: object.id(),
                    next_turn_of: None,
                    attached_by: Some(by),
                    r6104_tapped: None,
                    ce8_left: None,
                    r707_static: None,
                    r513_end_step: false,
                });
            }
        }
    }
    events
}

/// The `CopyEnded` events of the copy effects that lasted while an object stayed tapped, once it no longer is: it
/// untapped, left the battlefield or is another object (CR 611.2b); and of those that lasted until an object left the
/// battlefield, once it has (CR 610.3). One that phased out has not left (CR 702.26d).
pub(crate) fn r6104_untapped_copies(state: &GameState) -> Vec<Event> {
    if !state.possible.ends_copies {
        debug_assert!(!ends_with_another(state), "a copy that ends was not noted");
        return Vec::new();
    }
    let mut events = Vec::new();
    for object in state.objects() {
        let Some(copy) = object.copy_effect() else {
            continue;
        };
        for by in copy.r6104_tapped_ends() {
            let held = state.object(by.id).is_some_and(|source| {
                source.counter() == by.counter
                    && source.zone() == Zone::Battlefield
                    && source.permanent().is_some_and(PermanentState::tapped)
            });
            if !held {
                events.push(Event::CopyEnded {
                    object: object.id(),
                    next_turn_of: None,
                    attached_by: None,
                    r6104_tapped: Some(by),
                    ce8_left: None,
                    r707_static: None,
                    r513_end_step: false,
                });
            }
        }
        for by in copy.ce8_left_ends() {
            let there = state.object(by.id).is_some_and(|source| {
                source.counter() == by.counter
                    && matches!(source.zone(), Zone::Battlefield | Zone::PhasedOut)
            });
            if !there {
                events.push(Event::CopyEnded {
                    object: object.id(),
                    next_turn_of: None,
                    attached_by: None,
                    r6104_tapped: None,
                    ce8_left: Some(by),
                    r707_static: None,
                    r513_end_step: false,
                });
            }
        }
    }
    events
}

/// Notes what a definition that enters the game in play can bring that no card of the game had: a triggered, static or
/// replacement ability, a legend, an attachment (`GameState::possible`).
pub(crate) fn note_definition(state: &mut GameState, definition: &CardDefinition) {
    if definition
        .supertypes
        .contains(&mtg_core::card::Supertype::Legendary)
    {
        state.possible.legends = true;
    }
    if crate::attach::definition_attaches(definition) {
        state.possible.attachments = true;
    }
    if crate::ability_reader::definition_triggers(definition) {
        state.triggers_possible = true;
    }
    if crate::ability_reader::definition_has_static(definition) {
        state.statics_possible = true;
    }
    if crate::ability_reader::definition_has_rule(definition) {
        state.rules_possible = true;
    }
    if crate::ability_reader::definition_has_state_trigger(definition) {
        state.possible.states = true;
    }
    if crate::ability_reader::definition_has_replacement(definition) {
        state.possible.replacements = true;
    }
    if crate::ability_reader::definition_has_cost_modifier(definition) {
        state.possible.costs = true;
    }
    if crate::ability_reader::definition_has_protection(definition) {
        state.possible.protection = true;
    }
    if crate::ability_reader::definition_reads_counter_log(definition) {
        state.possible.counter_log = true;
    }
    if crate::ability_reader::ce8_reads_graveyard_order(definition) {
        state.possible.ce8_graves = true;
    }
    if crate::ability_reader::cls2_changes_spell_words(definition) {
        state.possible.cls2_spell_words = true;
    }
    if crate::triggers::waits_by_hand(definition) {
        state.possible.by_hand = true;
    }
    if r707_static::keeps_copies(definition) {
        state.possible.keeps_copies = true;
    }
    if crate::ability_reader::definition_works_elsewhere(definition) {
        state.possible.elsewhere = true;
    }
    if crate::ability_reader::definition_lets_others_activate(definition) {
        state.possible.others_activate = true;
    }
}

/// Whether the object may be copied: an object of the game that is not an ability. A double-faced permanent is copied
/// as the face it shows (CR 707.8), so a transformed one is no exception.
pub(crate) fn may_be_copied(object: &GameObject) -> bool {
    !matches!(
        object.kind(),
        ObjectKind::Ability | ObjectKind::Emblem | ObjectKind::Dungeon
    )
}

/// The copiable values of the object `reference` names (CR 707.2): what its card prints, or the values of the copy
/// effect it is under, as a card of one face. An object that has left since is read from `shot`, its last known
/// information (CR 707.2 and 608.2h); `None` when there is neither or when the object is an ability. The values of a
/// double-faced permanent are those of the face it shows, with no back face (CR 707.8, 712.8c).
pub(crate) fn copiable_values(
    state: &GameState,
    reference: ObjectRef,
    shot: Option<&Snapshot>,
) -> Option<CardDefinition> {
    if let Some(object) = state
        .object(reference.id)
        .filter(|object| object.counter() == reference.counter)
    {
        // A merged permanent has the values of its topmost card and the abilities of every card; one under a copy effect the
        // values of that; and any that is face down the 2/2 it is (CR 613.2a, 707.2, 729.2a).
        let printed = match object.merged() {
            Some(merged) if object.copy_effect().is_none() => merged.copiable_card(),
            _ => object.card(),
        };
        // A prototyped permanent or spell has its prototype values as copiable values (CR 718.3c).
        let prototyped = object.copy_effect().is_none()
            && object.merged().is_none()
            && object.prototype().is_some();
        let printed = cle_whole_room(object)
            .or_else(|| copied_whole(object))
            .unwrap_or(printed);
        return may_be_copied(object).then(|| {
            let values = printed.copiable();
            if prototyped {
                crate::object::with_prototype_values(values)
            } else {
                values
            }
        });
    }
    let shot = shot.filter(|shot| shot.reference() == reference)?;
    // A face-down permanent was the 2/2 of CR 708.2a, not its card and not what it copies.
    if let Some(shown) = shot
        .face_down
        .and_then(crate::object::FaceDown::characteristics)
    {
        return Some(shown.copiable());
    }
    if let Some(copy) = &shot.copy {
        let shown = if copy.turns_over() {
            copy.face(shot.face.unwrap_or(0))
        } else {
            &**copy
        };
        return Some(shown.copiable());
    }
    let card = state
        .source_object(reference.id)
        .filter(|card| card.kind() != ObjectKind::Ability)?;
    let whole = card.whole_card();
    let values = if whole.is_room() || whole.copies_whole() {
        whole.copiable()
    } else {
        whole.face(shot.face.unwrap_or(0)).copiable()
    };
    Some(if shot.way == Some(mtg_cards::value::CastWay::Prototype) {
        crate::object::with_prototype_values(values)
    } else {
        values
    })
}

/// What a token that is a copy of the object `reference` names is, and whether it enters with its back face up: a token
/// copy of a double-faced card or token has both its faces and the same one up (CR 707.8a), any other the values of
/// `copiable_values`.
pub(crate) fn token_values(
    state: &GameState,
    reference: ObjectRef,
    shot: Option<&Snapshot>,
) -> Option<(CardDefinition, bool)> {
    let live = state
        .object(reference.id)
        .filter(|object| object.counter() == reference.counter);
    let shot = shot.filter(|shot| shot.reference() == reference);
    let faced = match (live, shot) {
        (Some(object), _) => both_faces(object).map(|values| (values, object.face() == Some(1))),
        (None, Some(shot)) if shot.face_down.is_none() && shot.merged.is_none() => state
            .source_object(reference.id)
            .filter(|card| card.kind() != ObjectKind::Ability && card.def.turns_over())
            .map(|card| {
                (
                    faces_of(&card.def, shot.copy.as_deref()),
                    shot.face == Some(1),
                )
            }),
        _ => None,
    };
    faced.or_else(|| Some((copiable_values(state, reference, shot)?, false)))
}

/// The copiable values of both faces of a double-faced card or token, for a token or a spell that is a copy of it (CR
/// 707.8a, 707.10g); `None` for any other object and for one that is face down.
pub(crate) fn both_faces(object: &GameObject) -> Option<CardDefinition> {
    let faced = may_be_copied(object)
        && object.def.turns_over()
        && object.face_down().is_none()
        && object.merged().is_none();
    faced.then(|| faces_of(&object.def, object.copy_effect().map(CopyEffect::shown)))
}

/// The copiable values of the spell for a copy of it, and whether they hold more than the part it was cast as, so that the
/// copy is in use as the same part: both doors of a Room and both faces of a double-faced spell (CR 709.5, 707.10g).
pub(crate) fn spell_values(spell: &GameObject) -> (CardDefinition, bool) {
    cle_whole_room(spell)
        .map(CardDefinition::copiable)
        .or_else(|| both_faces(spell))
        .map_or_else(|| (spell.card().copiable(), false), |whole| (whole, true))
}

/// Both faces of the double-faced card `own`; a copy effect gives each the values of the same face of what it copies, or
/// those of the one face that has.
fn faces_of(own: &CardDefinition, copied: Option<&CardDefinition>) -> CardDefinition {
    let face = |index| {
        match copied {
            Some(shown) if !shown.turns_over() => shown,
            Some(shown) => shown.face(index),
            None => own.face(index),
        }
        .copiable()
    };
    let front = face(0);
    front.clone().with_faces(own.layout, vec![front, face(1)])
}

/// The whole Room the object is, in any zone and whichever doors are unlocked: both halves, and which half each
/// characteristic is in, are copiable values of a Room, and that a door is unlocked is not (CR 709.5a, 707.2).
pub(crate) fn cle_whole_room(object: &GameObject) -> Option<&CardDefinition> {
    whole_of(object).filter(|whole| whole.is_room())
}

/// The whole flip, preparation or Adventure card the object is or copies, with both its parts (CR 707.2, 710.1c, 715.2b,
/// 723.2b); a spell cast as an Adventure is copied as that alone.
fn copied_whole(object: &GameObject) -> Option<&CardDefinition> {
    whole_of(object).filter(|whole| {
        whole.copies_whole()
            && !(whole.layout == mtg_cards::definition::Layout::Adventure
                && object.zone() == Zone::Stack)
    })
}

/// The whole card the object shows a part of; `None` for one that is face down or merged and no copy.
fn whole_of(object: &GameObject) -> Option<&CardDefinition> {
    let hidden = object.face_down().is_some()
        || (object.copy_effect().is_none() && object.merged().is_some());
    (!hidden).then(|| object.whole_card())
}

mod r707_static;
pub(crate) use r707_static::{keeps, r707_static_copies};

#[cfg(test)]
mod prototype_tests;

#[cfg(test)]
mod tests {
    //! Goal: a copy effect is the first layer: the copiable values are what an object prints, or what the copy it is under gives, and never what other effects made of it; every other effect (a pump, a set of power and toughness, a type) applies on top whatever the order of the timestamps, a later copy effect replaces an earlier one, a copy never changes the original or any other object, a copy that has left is read by last known information, and only a permanent can become a copy.
    use mtg_core::card::CardType;
    use mtg_core::ids::{EffectId, PlayerId};
    use proptest::prelude::*;
    use rstest::rstest;

    use super::*;
    use crate::characteristics::characteristics;
    use crate::effects::{ContinuousEffect, Duration, Modification, Selector};
    use crate::events::ZoneCause;
    use crate::fixtures::{creature, state};
    use crate::fold::apply_event;
    use crate::snapshot::snapshot;
    use crate::zones::Zone;

    const NAMES: [&str; 6] = ["Bear", "Wolf", "Ogre", "Copy A", "Copy B", "Copy C"];

    fn game() -> GameState {
        state(
            vec![vec![], vec![]],
            vec![
                vec![
                    creature("Bear", 2, 2),
                    creature("Wolf", 4, 4),
                    creature("Ogre", 3, 5),
                    creature("Copy A", 1, 1),
                    creature("Copy B", 1, 1),
                    creature("Copy C", 1, 1),
                ],
                vec![],
            ],
        )
    }

    /// The object that starts the game as the card `name`, which may be a copy of something else later.
    fn start(name: &str) -> ObjectRef {
        let game = game();
        game.objects()
            .find(|object| object.card().name == name)
            .map(GameObject::reference)
            .unwrap()
    }

    fn become_copy(game: &mut GameState, object: &str, of: &str) {
        let of = start(of);
        let definition = copiable_values(game, of, None).unwrap();
        let event = Event::BecameCopy(BecameCopy {
            object: start(object).id,
            of,
            definition: Arc::new(definition),
            until_end_of_turn: false,
            until_next_turn_of: None,
            attached_by: None,
            r6104_while_tapped: None,
            ce8_until_left: None,
            r707_static: None,
            r115_until_face_down: false,
            r513_until_end_step: false,
        });
        apply_event(game, &event).unwrap();
    }

    fn effect(game: &mut GameState, object: &str, modification: Modification, timestamp: u64) {
        let id = EffectId(game.effects.len() as u64);
        game.effects.push(ContinuousEffect::new(
            id,
            Selector::Objects(vec![start(object)]),
            modification,
            Duration::UntilEndOfTurn,
            timestamp,
        ));
        game.layers.reset();
    }

    fn shown(game: &GameState, object: &str) -> (Option<i32>, Option<i32>, bool) {
        let chars = characteristics(game, start(object).id).unwrap();
        (
            chars.power,
            chars.toughness,
            chars.types.contains(CardType::Artifact),
        )
    }

    #[test]
    fn the_copiable_values_are_what_the_card_prints_and_not_what_effects_made_of_it() {
        let mut game = game();
        effect(
            &mut game,
            "Bear",
            Modification::ModifyPowerToughness {
                power: 3,
                toughness: 3,
            },
            5,
        );
        effect(
            &mut game,
            "Bear",
            Modification::AddType(CardType::Artifact),
            6,
        );
        assert_eq!(shown(&game, "Bear"), (Some(5), Some(5), true));
        let values = copiable_values(&game, start("Bear"), None).unwrap();
        assert_eq!((values.power, values.toughness), (Some(2), Some(2)));
        assert!(!values.types.contains(&CardType::Artifact));
        assert_eq!(values.faces, []);
    }

    /// What happens to Copy A, in order.
    #[derive(Clone, Copy)]
    enum Step {
        Become(&'static str),
        Pump(i32),
        Set(i32, i32),
        Artifact,
    }
    use Step::{Artifact, Become, Pump, Set};

    #[rstest]
    #[case::nothing(&[], (1, 1, false))]
    #[case::a_copy(&[Become("Wolf")], (4, 4, false))]
    #[case::the_later_copy_replaces_the_earlier(&[Become("Wolf"), Become("Ogre")], (3, 5, false))]
    #[case::a_pump_stays_on_top_of_a_later_copy(&[Pump(1), Become("Wolf")], (5, 5, false))]
    #[case::a_pump_stays_on_top_of_an_earlier_copy(&[Become("Wolf"), Pump(1)], (5, 5, false))]
    #[case::a_set_stays_on_top_of_a_later_copy(&[Set(2, 2), Become("Wolf")], (2, 2, false))]
    #[case::a_type_change_between_two_copies_stays(&[Become("Wolf"), Artifact, Become("Ogre")], (3, 5, true))]
    #[case::a_type_change_before_a_copy_stays(&[Artifact, Become("Bear")], (2, 2, true))]
    #[case::a_pump_and_a_set_after_two_copies(&[Become("Wolf"), Become("Bear"), Set(1, 1), Pump(2)], (3, 3, false))]
    fn a_copy_effect_comes_before_every_other_effect_whatever_the_timestamps(
        #[case] steps: &[Step],
        #[case] expected: (i32, i32, bool),
    ) {
        let mut game = game();
        for (at, step) in steps.iter().enumerate() {
            // The effects carry timestamps that run backwards, so a copy never wins by being later.
            let stamp = 100 - at as u64;
            match step {
                Become(of) => become_copy(&mut game, "Copy A", of),
                Pump(by) => effect(
                    &mut game,
                    "Copy A",
                    Modification::ModifyPowerToughness {
                        power: *by,
                        toughness: *by,
                    },
                    stamp,
                ),
                Set(power, toughness) => effect(
                    &mut game,
                    "Copy A",
                    Modification::SetPowerToughness {
                        power: *power,
                        toughness: *toughness,
                    },
                    stamp,
                ),
                Artifact => effect(
                    &mut game,
                    "Copy A",
                    Modification::AddType(CardType::Artifact),
                    stamp,
                ),
            }
        }
        assert_eq!(
            shown(&game, "Copy A"),
            (Some(expected.0), Some(expected.1), expected.2)
        );
    }

    #[test]
    fn a_later_copy_effect_has_a_later_timestamp_and_replaces_the_earlier() {
        let mut game = game();
        become_copy(&mut game, "Copy A", "Wolf");
        let a = start("Copy A").id;
        let stamp = |game: &GameState| game.object(a).unwrap().copy_effect().unwrap().timestamp();
        let before = stamp(&game);
        become_copy(&mut game, "Copy A", "Ogre");
        assert!(stamp(&game) > before);
        assert_eq!(game.object(a).unwrap().card().name, "Ogre");
    }

    #[test]
    fn a_copy_of_a_copy_has_the_values_the_first_copy_has() {
        let mut game = game();
        become_copy(&mut game, "Copy A", "Wolf");
        let values = copiable_values(&game, start("Copy A"), None).unwrap();
        assert_eq!((values.name.as_str(), values.power), ("Wolf", Some(4)));
        assert_eq!(values.faces, []);
    }

    #[test]
    fn only_a_permanent_becomes_a_copy_and_the_state_hash_sees_the_copy() {
        let mut game = game();
        let before = game.state_hash();
        become_copy(&mut game, "Copy A", "Wolf");
        assert_ne!(game.state_hash(), before);
        let a = start("Copy A").id;
        let left = Event::ZoneChanged {
            object: a,
            from: Zone::Battlefield,
            to: Zone::Graveyard(PlayerId(0)),
            cause: ZoneCause::Destroyed,
        };
        apply_event(&mut game, &left).unwrap();
        // The card leaves its copy effect behind (CR 400.7), and a card that is not on the battlefield becomes no copy.
        assert!(game.object(a).unwrap().copy_effect().is_none());
        assert_eq!(game.object(a).unwrap().card().name, "Copy A");
        let late = Event::BecameCopy(BecameCopy {
            object: a,
            of: start("Wolf"),
            definition: Arc::new(creature("Wolf", 4, 4).copiable()),
            until_end_of_turn: false,
            until_next_turn_of: None,
            attached_by: None,
            r6104_while_tapped: None,
            ce8_until_left: None,
            r707_static: None,
            r115_until_face_down: false,
            r513_until_end_step: false,
        });
        assert!(apply_event(&mut game, &late).is_err());
    }

    #[test]
    fn a_copy_that_has_left_is_read_by_last_known_information() {
        let mut game = game();
        become_copy(&mut game, "Copy A", "Wolf");
        let a = start("Copy A");
        let shot = snapshot(&game, a.id).unwrap();
        let left = Event::ZoneChanged {
            object: a.id,
            from: Zone::Battlefield,
            to: Zone::Graveyard(PlayerId(0)),
            cause: ZoneCause::Destroyed,
        };
        apply_event(&mut game, &left).unwrap();
        // The card Copy A is a new object now; the snapshot still says that what left was a Wolf.
        assert_ne!(game.object(a.id).unwrap().counter(), a.counter);
        let values = copiable_values(&game, a, Some(&shot)).unwrap();
        assert_eq!((values.name.as_str(), values.power), ("Wolf", Some(4)));
        assert!(copiable_values(&game, a, None).is_none());
    }

    fn become_copy_until_end_of_turn(game: &mut GameState, object: &str, of: &str) {
        let of = start(of);
        let definition = copiable_values(game, of, None).unwrap();
        let event = Event::BecameCopy(BecameCopy {
            object: start(object).id,
            of,
            definition: Arc::new(definition),
            until_end_of_turn: true,
            until_next_turn_of: None,
            attached_by: None,
            r6104_while_tapped: None,
            ce8_until_left: None,
            r707_static: None,
            r115_until_face_down: false,
            r513_until_end_step: false,
        });
        apply_event(game, &event).unwrap();
    }

    fn c10_xp_become_copy_until_next_turn(game: &mut GameState, object: &str, of: &str) {
        let of = start(of);
        let definition = copiable_values(game, of, None).unwrap();
        let event = Event::BecameCopy(BecameCopy {
            object: start(object).id,
            of,
            definition: Arc::new(definition),
            until_end_of_turn: false,
            until_next_turn_of: Some(PlayerId(0)),
            attached_by: None,
            r6104_while_tapped: None,
            ce8_until_left: None,
            r707_static: None,
            r115_until_face_down: false,
            r513_until_end_step: false,
        });
        apply_event(game, &event).unwrap();
    }

    #[rstest]
    #[case::the_cleanup_ends_the_copy_on_top(true, "Wolf")]
    #[case::the_next_turn_ends_the_copy_under(false, "Ogre")]
    fn c10_xp_each_end_takes_only_its_own_copies(
        #[case] cleanup_first: bool,
        #[case] after_first: &str,
    ) {
        let mut game = game();
        c10_xp_become_copy_until_next_turn(&mut game, "Copy A", "Wolf");
        become_copy_until_end_of_turn(&mut game, "Copy A", "Ogre");
        let end = |next_turn_of| Event::CopyEnded {
            object: start("Copy A").id,
            next_turn_of,
            attached_by: None,
            r6104_tapped: None,
            ce8_left: None,
            r707_static: None,
            r513_end_step: false,
        };
        let (first, second) = if cleanup_first {
            (None, Some(PlayerId(0)))
        } else {
            (Some(PlayerId(0)), None)
        };
        apply_event(&mut game, &end(first)).unwrap();
        assert_eq!(name_of(&game, "Copy A"), after_first);
        assert!(apply_event(&mut game, &end(first)).is_err(), "ended once");
        apply_event(&mut game, &end(second)).unwrap();
        assert_eq!(name_of(&game, "Copy A"), "Copy A");
    }

    fn name_of(game: &GameState, object: &str) -> String {
        game.object(start(object).id).unwrap().card().name.clone()
    }

    #[rstest]
    #[case::over_nothing(&[], &["Wolf"], "Copy A", true)]
    #[case::over_a_lasting_copy(&["Ogre"], &["Wolf"], "Ogre", true)]
    #[case::over_two_temporary_ones(&["Ogre"], &["Wolf", "Bear"], "Ogre", true)]
    #[case::a_lasting_copy_made_meanwhile_stays(&["Ogre"], &["Wolf", "!Bear"], "Bear", false)]
    fn a_copy_until_end_of_turn_gives_way_to_what_the_permanent_was_when_it_ends(
        #[case] lasting: &[&str],
        #[case] then: &[&str],
        #[case] after: &str,
        #[case] ends: bool,
    ) {
        let mut game = game();
        for of in lasting {
            become_copy(&mut game, "Copy A", of);
        }
        let mut shown_first = None;
        for of in then {
            match of.strip_prefix('!') {
                Some(of) => become_copy(&mut game, "Copy A", of),
                None => become_copy_until_end_of_turn(&mut game, "Copy A", of),
            }
            shown_first.get_or_insert_with(|| name_of(&game, "Copy A"));
        }
        let last = then.last().unwrap().trim_start_matches('!');
        assert_eq!(
            name_of(&game, "Copy A"),
            last,
            "the latest copy effect applies"
        );
        let ended = Event::CopyEnded {
            object: start("Copy A").id,
            next_turn_of: None,
            attached_by: None,
            r6104_tapped: None,
            ce8_left: None,
            r707_static: None,
            r513_end_step: false,
        };
        if !ends {
            // A lasting copy made over the temporary ones replaced them: there is nothing to end.
            assert!(apply_event(&mut game, &ended).is_err());
            assert_eq!(name_of(&game, "Copy A"), after);
            return;
        }
        apply_event(&mut game, &ended).unwrap();
        assert_eq!(name_of(&game, "Copy A"), after);
        assert_eq!(
            game.object(start("Copy A").id)
                .unwrap()
                .copy_effect()
                .is_some(),
            after != "Copy A"
        );
        assert!(
            apply_event(&mut game, &ended).is_err(),
            "nothing temporary is left to end"
        );
    }

    #[test]
    fn a_copy_of_a_transformed_permanent_has_the_values_of_the_face_that_is_up_and_no_back_face() {
        let front = mtg_cards::CardDefinition::new("Moth")
            .with_type(CardType::Creature)
            .with_power_toughness(1, 1);
        let back = mtg_cards::CardDefinition::new("Butterfly")
            .with_type(CardType::Creature)
            .with_power_toughness(4, 4);
        let dfc = Arc::new(
            front
                .clone()
                .with_faces(mtg_cards::definition::Layout::Transform, vec![front, back]),
        );
        let mut game = crate::fixtures::state(
            vec![vec![], vec![]],
            vec![vec![dfc, creature("Copy A", 1, 1)], vec![]],
        );
        let moth = game
            .objects()
            .find(|o| o.card().name == "Moth")
            .map(GameObject::reference)
            .unwrap();
        let front_values = copiable_values(&game, moth, None).unwrap();
        assert_eq!(front_values.name, "Moth");
        apply_event(
            &mut game,
            &Event::Transformed {
                object: moth.id,
                face: Some(1),
            },
        )
        .unwrap();
        let shot = snapshot(&game, moth.id).unwrap();
        for values in [
            copiable_values(&game, moth, None).unwrap(),
            copiable_values(&game, moth, Some(&shot)).unwrap(),
        ] {
            assert_eq!(
                (values.name.as_str(), values.power, values.faces.len()),
                ("Butterfly", Some(4), 0)
            );
        }
        // A copy of it keeps the back face's values and does not turn over with the original.
        let copy = game
            .objects()
            .find(|o| o.card().name == "Copy A")
            .map(GameObject::reference)
            .unwrap();
        let event = Event::BecameCopy(BecameCopy {
            object: copy.id,
            of: moth,
            definition: Arc::new(copiable_values(&game, moth, None).unwrap()),
            until_end_of_turn: false,
            until_next_turn_of: None,
            attached_by: None,
            r6104_while_tapped: None,
            ce8_until_left: None,
            r707_static: None,
            r115_until_face_down: false,
            r513_until_end_step: false,
        });
        apply_event(&mut game, &event).unwrap();
        assert_eq!(game.object(copy.id).unwrap().card().name, "Butterfly");
        assert!(!may_be_copied_wrongly(&game, copy));
    }

    #[test]
    fn a_copy_of_a_flipped_permanent_is_not_flipped_and_can_flip() {
        let cost = mtg_core::mana::ManaCost::from_symbols([mtg_core::mana::ManaSymbol::Generic(2)]);
        let top = mtg_cards::CardDefinition::new("Rat")
            .with_type(CardType::Creature)
            .with_mana_cost(cost.clone())
            .with_power_toughness(2, 1);
        let bottom = mtg_cards::CardDefinition::new("Nightrat")
            .with_type(CardType::Creature)
            .with_mana_cost(cost)
            .with_power_toughness(4, 2);
        let flip = Arc::new(
            top.clone()
                .with_faces(mtg_cards::definition::Layout::Flip, vec![top, bottom]),
        );
        let mut game = crate::fixtures::state(
            vec![vec![], vec![]],
            vec![vec![flip, creature("Copy A", 1, 1)], vec![]],
        );
        let rat = game
            .objects()
            .find(|o| o.card().name == "Rat")
            .map(GameObject::reference)
            .unwrap();
        apply_event(&mut game, &Event::Flipped { object: rat.id }).unwrap();
        let values = copiable_values(&game, rat, None).unwrap();
        assert_eq!(
            (values.name.as_str(), values.power, values.faces.len()),
            ("Rat", Some(2), 2)
        );
        let copy = game
            .objects()
            .find(|o| o.card().name == "Copy A")
            .map(GameObject::reference)
            .unwrap();
        let event = Event::BecameCopy(BecameCopy {
            object: copy.id,
            of: rat,
            definition: Arc::new(values),
            until_end_of_turn: false,
            until_next_turn_of: None,
            attached_by: None,
            r6104_while_tapped: None,
            ce8_until_left: None,
            r707_static: None,
            r115_until_face_down: false,
            r513_until_end_step: false,
        });
        apply_event(&mut game, &event).unwrap();
        assert_eq!(game.object(copy.id).unwrap().card().name, "Rat");
        apply_event(&mut game, &Event::Flipped { object: copy.id }).unwrap();
        let flipped = game.object(copy.id).unwrap();
        assert_eq!(flipped.card().name, "Nightrat");
        assert_eq!(flipped.mana_value(), 2, "the bottom half keeps the cost");
    }

    /// Whether the copy is a transforming permanent: it never is.
    fn may_be_copied_wrongly(game: &GameState, copy: ObjectRef) -> bool {
        game.object(copy.id).unwrap().whole_card().is_multi_face()
    }

    proptest! {
        #[test]
        fn a_copy_never_changes_the_original_or_an_object_that_is_not_copied(
            moves in proptest::collection::vec((3usize..6, 0usize..3), 0..12),
        ) {
            let mut game = game();
            let before: Vec<_> = NAMES.iter().map(|name| shown(&game, name)).collect();
            let mut last = [None; 3];
            for (target, source) in &moves {
                become_copy(&mut game, NAMES[*target], NAMES[*source]);
                last[*target - 3] = Some(*source);
            }
            for (at, name) in NAMES.iter().enumerate().take(3) {
                prop_assert_eq!(shown(&game, name), before[at], "the original {} is untouched", name);
            }
            for (at, copied) in last.iter().enumerate() {
                let (power, toughness, _) = shown(&game, NAMES[3 + at]);
                // A copy is what its last source is; one that was never made a copy is still what it prints.
                let want = copied.map_or((Some(1), Some(1)), |source| (before[source].0, before[source].1));
                prop_assert_eq!((power, toughness), want);
            }
        }
    }
}
