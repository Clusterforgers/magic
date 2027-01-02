//! Mutate and merged permanents (CR 702.140, 729): a creature spell cast for its mutate cost targets a non-Human creature with
//! the same owner and merges with it as it resolves, and the result is one object made of several cards.
//!
//! The merged permanent is the object it was before: it keeps its id, counters, attachments and status. The spell's card
//! leaves the game's objects and lives in `PermanentState::merged` until the permanent leaves the battlefield, where each
//! card becomes an object of its own again in the new zone (CR 729.3, 400.7). The permanent has the characteristics of the
//! topmost card and the abilities of every card, in the order they merged, so an ability keeps its place when another
//! card merges.
//!
//! A melded permanent (CR 701.42, 712.4) is the same kind of object: the two cards of a meld pair, the card the permanent
//! was first and its partner, with the characteristics of the melded card alone (its combined back face) and the mana
//! value of both front faces together. It leaves the battlefield as two cards, as a merged permanent does.

use std::hash::{Hash, Hasher};
use std::sync::Arc;

use mtg_cards::CardDefinition;
use mtg_cards::refs::{Bounds, Pred, Ref, Selector, TargetSpec, Targetable};
use mtg_cards::value::CastWay;
use mtg_core::card::{CardType, Subtype};
use mtg_core::ids::{ObjectId, PlayerId};

use crate::answers::Outcome;
use crate::choose::{Target, YesNoChoice, YesNoOptions, legal_targets};
use crate::decision::{Decision, DecisionKind};
use crate::error::EngineError;
use crate::events::Event;
use crate::fold::invalid;
use crate::hash::stable_hash;
use crate::object::{GameObject, ObjectKind, ObjectRef, PermanentState};
use crate::state::GameState;
use crate::zones::{Placement, Zone};

/// One card (or token) of a merged permanent.
#[derive(Debug, Clone)]
pub struct Component {
    id: ObjectId,
    definition: Arc<CardDefinition>,
    face: Option<u8>,
    kind: ObjectKind,
    counter: u32,
    over: bool,
    /// The values the card has in place of its own: those of the melded card once another card merged with it.
    shown: Option<Arc<CardDefinition>>,
    /// Whether it is the partner of a melded card, which adds nothing of its own to the permanent (CR 712.4).
    partner: bool,
}

impl Component {
    /// The card as the object it was before it merged: its id, and the card with the face it was in use as.
    fn of(object: &GameObject, over: bool) -> Self {
        Component {
            id: object.id,
            definition: Arc::clone(&object.def),
            face: object.face(),
            kind: object.kind,
            counter: object.counter,
            over,
            shown: None,
            partner: false,
        }
    }

    /// The object id the card has, and gets again when it is an object of its own.
    pub const fn id(&self) -> ObjectId {
        self.id
    }

    /// What the card is in the permanent: the melded card's values once it melded, else its own.
    pub fn card(&self) -> &CardDefinition {
        self.shown.as_deref().unwrap_or_else(|| self.printed())
    }

    /// The card with the face it is in use as.
    pub(crate) fn printed(&self) -> &CardDefinition {
        match self.face {
            Some(face) => self.definition.face(face),
            None => &self.definition,
        }
    }

    /// Whether the card can be turned over in the permanent: no meld card can (CR 713.1c).
    fn turns_over(&self) -> bool {
        crate::day_night::has_other_face(&self.definition, self.face)
    }

    /// Whether the merged permanent is a token of this card (a token component ceases to exist when it leaves).
    pub fn is_token(&self) -> bool {
        self.kind == ObjectKind::Token
    }
}

/// The cards a merged permanent is made of, in the order they merged: the card the permanent was first.
#[derive(Debug, Clone)]
pub struct Merged {
    components: Vec<Component>,
    definition: Arc<CardDefinition>,
    fingerprint: u64,
    /// The cards that go to another zone than the permanent when it leaves, with that zone (`Event::CardParted`).
    parted: Vec<(ObjectId, Zone)>,
    /// The melded card the cards became, for a melded permanent (CR 712.4).
    melded: Option<Arc<CardDefinition>>,
}

/// Two cards of a meld pair in exile became one melded permanent (CR 701.42a): `object` entered the battlefield in the
/// same batch, and its partner `with` joins it.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
pub struct Melded {
    /// The permanent: the card whose ability melded them.
    pub object: ObjectId,
    /// The other card of the pair, part of the permanent from now on.
    pub with: ObjectId,
    /// The name of the melded card, for the log.
    pub name: String,
    /// The melded card's characteristics and abilities, so a log folds with no card data at hand.
    #[cfg_attr(feature = "ts", ts(skip))]
    pub definition: Arc<CardDefinition>,
}

impl Merged {
    /// A permanent of one card, which another is about to merge with.
    fn start(object: &GameObject) -> Self {
        Merged::of(vec![Component::of(object, false)])
    }

    fn of(components: Vec<Component>) -> Self {
        let definition = Arc::new(derive(&components));
        Merged {
            fingerprint: stable_hash(&*definition),
            components,
            definition,
            parted: Vec::new(),
            melded: None,
        }
    }

    /// The melded permanent of the card `first` and its partner `with`, with the characteristics of `melded`.
    fn melded(first: Component, with: Component, melded: Arc<CardDefinition>) -> Self {
        let definition = Arc::new(melded.copiable());
        let with = Component {
            partner: true,
            ..with
        };
        Merged {
            fingerprint: stable_hash(&*definition),
            components: vec![first, with],
            definition,
            parted: Vec::new(),
            melded: Some(melded),
        }
    }

    /// The cards the permanent is made of, as printed.
    pub(crate) fn cards(&self) -> impl Iterator<Item = &CardDefinition> {
        self.components.iter().map(|card| &*card.definition)
    }

    /// Whether a card of the permanent can be turned over.
    pub(crate) fn turns_over(&self) -> bool {
        self.components.iter().any(Component::turns_over)
    }

    /// The permanent with each of its double-faced cards turned to its other face (CR 731.2i).
    pub(crate) fn turned_over(&self) -> Self {
        let mut components = self.components.clone();
        for card in components.iter_mut().filter(|card| card.turns_over()) {
            card.face = crate::day_night::turned_over(card.face);
        }
        Merged {
            parted: self.parted.clone(),
            ..Merged::of(components)
        }
    }

    /// Whether this is a melded permanent (CR 712.4) rather than a mutated one.
    pub fn is_melded(&self) -> bool {
        self.melded.is_some()
    }

    /// The card whose values are the permanent's copiable values: the melded card, else the topmost card with the abilities
    /// of every card, since the merge is a copiable effect (CR 613.2a, 702.140d, 729.2a).
    pub fn copiable_card(&self) -> &CardDefinition {
        match &self.melded {
            Some(melded) => melded,
            None => &self.definition,
        }
    }

    /// The mana value of a melded permanent: the total of its front faces' (CR 712.8); none for a mutated one.
    pub fn melded_mana_value(&self) -> Option<u32> {
        let first = self.components.first()?;
        let partner = self.components.iter().find(|card| card.partner)?;
        (self.top().id == first.id)
            .then(|| first.printed().mana_value() + partner.printed().mana_value())
    }

    /// The permanent with `card` merged in, on top of the others or under them.
    fn with(&self, card: Component) -> Self {
        let mut components = self.components.clone();
        if let (Some(melded), Some(first)) = (&self.melded, components.first_mut()) {
            first.shown = Some(Arc::clone(melded));
        }
        components.push(card);
        Merged::of(components)
    }

    /// The characteristics of the topmost card with the abilities of every card.
    pub fn definition(&self) -> &CardDefinition {
        &self.definition
    }

    /// The same, shared.
    pub(crate) fn shared(&self) -> Arc<CardDefinition> {
        Arc::clone(&self.definition)
    }

    /// The topmost card: the last that went over the others, else the card the permanent was.
    pub fn top(&self) -> &Component {
        top_of(&self.components)
    }

    /// The cards from the top down: those put over the others, the latest first, then the card the permanent was and
    /// those put under it.
    pub fn from_the_top(&self) -> Vec<&Component> {
        let over = self.components.iter().rev().filter(|c| c.over);
        let under = self.components.iter().filter(|c| !c.over);
        over.chain(under).collect()
    }

    /// How many times the permanent has mutated: the cards merged into it, less the one it was (CR 702.140).
    pub fn mutations(&self) -> u32 {
        if self.is_melded() {
            return 0;
        }
        let mutated = self.others().iter().filter(|card| !card.partner);
        u32::try_from(mutated.count()).unwrap_or(u32::MAX)
    }

    /// What the permanent is while its card `card` has the copiable values `copy`: a copy effect that began before another
    /// card merged with the permanent gives them to the card that was on top then (CR 613.7, 729.2a).
    pub(crate) fn with_copied(&self, card: ObjectId, copy: &Arc<CardDefinition>) -> CardDefinition {
        let mut components = self.components.clone();
        if let Some(card) = components.iter_mut().find(|part| part.id == card) {
            card.shown = Some(Arc::clone(copy));
        }
        derive(&components)
    }

    /// The ids of the cards other than the one the permanent was that become objects of their own when it leaves the
    /// battlefield; a token among them ceases to exist (CR 111.7, 729.3).
    fn apart(&self) -> impl Iterator<Item = ObjectId> + '_ {
        self.others()
            .iter()
            .filter(|card| !card.is_token())
            .map(Component::id)
    }

    /// The cards other than the one the permanent was, in the order they merged.
    fn others(&self) -> &[Component] {
        self.components.get(1..).unwrap_or_default()
    }

    /// The zone `card` goes to in place of the permanent's when the permanent leaves, if one was set.
    fn parted(&self, card: ObjectId) -> Option<Zone> {
        self.parted
            .iter()
            .find(|(id, _)| *id == card)
            .map(|(_, zone)| *zone)
    }
}

impl PartialEq for Merged {
    fn eq(&self, other: &Self) -> bool {
        self.fingerprint == other.fingerprint
            && self.components.len() == other.components.len()
            && self.components.iter().zip(&other.components).all(|(a, b)| {
                (a.id, a.counter, a.over, a.kind) == (b.id, b.counter, b.over, b.kind)
            })
            && self.parted == other.parted
    }
}

impl Eq for Merged {}

impl Hash for Merged {
    fn hash<H: Hasher>(&self, state: &mut H) {
        self.fingerprint.hash(state);
        for card in &self.components {
            (card.id, card.counter, card.over).hash(state);
        }
        // Hashed only when set, so a game without it hashes as before.
        if !self.parted.is_empty() {
            self.parted.hash(state);
        }
    }
}

fn top_of(components: &[Component]) -> &Component {
    components
        .iter()
        .rev()
        .find(|card| card.over)
        .unwrap_or(&components[0])
}

/// What the permanent is: the topmost card's characteristics and every card's abilities (CR 729.2a, 702.140d).
fn derive(components: &[Component]) -> CardDefinition {
    top_of(components).card().copiable().with_abilities_of(
        components
            .iter()
            .filter(|card| !card.partner)
            .map(Component::card),
    )
}

/// The target of a creature spell cast for its mutate cost: a non-Human creature with the same owner (CR 702.140a).
pub(crate) fn target_spec() -> TargetSpec {
    TargetSpec {
        what: Targetable::Object(Selector(vec![
            Pred::Type(CardType::Creature),
            Pred::Not(Box::new(Pred::Subtype(Subtype("Human".to_owned())))),
            Pred::OwnedBy(Ref::OwnerOf(Box::new(Ref::This))),
        ])),
        bounds: Bounds::default(),
        divide: None,
    }
}

/// Whether `player` can announce a creature for the card `id` cast for its mutate cost.
pub(crate) fn announceable(state: &GameState, player: PlayerId, id: ObjectId) -> bool {
    !legal_targets(state, &target_spec(), id, player).is_empty()
}

/// The creature the mutating creature spell on the stack merges with, when it is still a legal target as the spell
/// resolves; otherwise the spell resolves as a creature spell (CR 702.140b).
pub(crate) fn merge_target(state: &GameState, spell: ObjectId) -> Option<ObjectId> {
    let spell = state.object(spell)?;
    if spell.zone() != Zone::Stack
        || spell.kind() == ObjectKind::Ability
        || spell.choices().way != Some(CastWay::Mutate)
    {
        return None;
    }
    let Target::Object(target) = *spell.choices().targets.first()?.first()? else {
        return None;
    };
    legal_targets(state, &target_spec(), spell.id(), spell.controller())
        .contains(&Target::Object(target))
        .then_some(target.id)
}

/// The question of the player whose mutating creature spell is about to resolve: on top of the creature or under it
/// (CR 702.140b); asked when every player has passed in turn and the target is still legal.
pub(crate) fn question(state: &GameState) -> Option<Decision> {
    let spell = state.object(*state.stack().last()?)?;
    let onto = state.object(merge_target(state, spell.id())?)?;
    Some(Decision {
        player: spell.controller(),
        kind: DecisionKind::YesNo(YesNoOptions {
            either: Some(("On top", "Under")),
            ..YesNoOptions::foreign(
                spell.id(),
                format!(
                    "Put {} on top of {} or under it?",
                    spell.card().name,
                    onto.card().name
                ),
            )
        }),
    })
}

/// Whether a yes-or-no question outside any resolution is the one about a mutating creature spell.
pub(crate) fn asks(state: &GameState, options: &YesNoOptions) -> bool {
    question(state).is_some_and(|decision| {
        matches!(&decision.kind, DecisionKind::YesNo(asked) if asked.source == options.source)
    })
}

/// The answer: yes merges the spell over the creature, no under it.
pub(crate) fn answer(state: &GameState, options: &YesNoOptions, choice: YesNoChoice) -> Outcome {
    let (Some(spell), Some(onto)) = (
        state.object(options.source),
        merge_target(state, options.source),
    ) else {
        return Outcome::Events(Vec::new());
    };
    Outcome::Events(vec![Event::Mutated {
        object: onto,
        spell: spell.id(),
        over: choice.0,
        player: spell.controller(),
    }])
}

/// Folds `Mutated`: the spell leaves the stack and its card joins the permanent, which lies face up from now on when the
/// card is on top of it (CR 729.2). The merge comes after a copy effect the permanent is under, which gives its values
/// to the card that was on top and no longer to the permanent (CR 613.7, 729.2a).
pub(crate) fn fold(
    state: &mut GameState,
    permanent: ObjectId,
    spell: ObjectId,
    over: bool,
) -> Result<(), EngineError> {
    if !state.zones.get(Zone::Stack).contains(&spell) {
        return Err(invalid(format!("{spell:?} is not on the stack")));
    }
    if !state.zones.get(Zone::Battlefield).contains(&permanent) {
        return Err(invalid(format!("{permanent:?} is not on the battlefield")));
    }
    let card = state
        .objects
        .remove(&spell)
        .ok_or_else(|| invalid(format!("unknown object {spell:?}")))?;
    state.zones.remove(Zone::Stack, spell);
    let host = state
        .objects
        .get_mut(&permanent)
        .ok_or_else(|| invalid(format!("unknown object {permanent:?}")))?;
    let added = Component::of(&card, over);
    let before = host.permanent.as_ref().and_then(|p| p.merged.clone());
    let start = before.unwrap_or_else(|| Merged::start(host));
    let Some(held) = host.permanent.as_mut() else {
        return Err(invalid(format!("{permanent:?} is no permanent")));
    };
    let on_top = start.top().id;
    let merged = start.with(added);
    if let Some(copy) = held.copy.as_mut() {
        copy.over(&merged, on_top);
    }
    held.merged = Some(merged);
    if over {
        host.face_down = None;
    }
    crate::fold::priority_to_active(state);
    Ok(())
}

/// Folds `Event::Melded`: the partner leaves exile and becomes part of the permanent that entered (CR 701.42a).
pub(crate) fn meld(state: &mut GameState, melded: &Melded) -> Result<(), EngineError> {
    if !state.zones.get(Zone::Exile).contains(&melded.with) {
        return Err(invalid(format!("{:?} is not in exile", melded.with)));
    }
    // An effect that replaced the card's entering leaves both cards where they are (CR 701.42c).
    if !state.zones.get(Zone::Battlefield).contains(&melded.object) {
        return Ok(());
    }
    if melded.name != melded.definition.name {
        return Err(invalid(
            "a melded card is called what its definition is called",
        ));
    }
    // The melded card brings its abilities into the game: the state watches for what they need.
    crate::copies::note_definition(state, &melded.definition);
    let partner = state
        .objects
        .remove(&melded.with)
        .ok_or_else(|| invalid(format!("unknown object {:?}", melded.with)))?;
    state.zones.remove(Zone::Exile, melded.with);
    let host = state
        .objects
        .get_mut(&melded.object)
        .ok_or_else(|| invalid(format!("unknown object {:?}", melded.object)))?;
    let first = Component::of(host, false);
    let Some(held) = host.permanent.as_mut() else {
        return Err(invalid(format!("{:?} is no permanent", melded.object)));
    };
    held.merged = Some(Merged::melded(
        first,
        Component::of(&partner, false),
        Arc::clone(&melded.definition),
    ));
    Ok(())
}

/// The ids of the cards that leave with `object` as objects of their own when it is a merged permanent, else none.
pub(crate) fn cards_apart(object: &GameObject) -> Vec<ObjectId> {
    object
        .permanent()
        .and_then(PermanentState::merged)
        .map_or_else(Vec::new, |merged| merged.apart().collect())
}

/// The ids of the cards, no tokens, a merged permanent is made of, the one the permanent was among them; else none.
pub(crate) fn ce6_cards_in(object: &GameObject) -> Vec<ObjectId> {
    object.merged().map_or_else(Vec::new, |merged| {
        merged
            .components
            .iter()
            .filter(|part| !part.is_token())
            .map(Component::id)
            .collect()
    })
}

/// The ids of the tokens a merged permanent is made of besides its first part.
pub(crate) fn ce7_tokens_under(object: &GameObject) -> Vec<ObjectId> {
    object.merged().map_or_else(Vec::new, |merged| {
        (merged.others().iter())
            .filter(|part| part.is_token())
            .map(Component::id)
            .collect()
    })
}

/// The cards that leave with `object` as the objects they become in the next zone (CR 400.7, 729.3).
pub(crate) fn become_apart(object: &GameObject) -> Vec<ObjectRef> {
    object
        .permanent()
        .and_then(PermanentState::merged)
        .map_or_else(Vec::new, |merged| {
            merged
                .others()
                .iter()
                .filter(|card| !card.is_token())
                .map(|card| ObjectRef {
                    id: card.id,
                    counter: card.counter + 1,
                })
                .collect()
        })
}

/// The commander cards of `object` with their zone-change counters when it is a merged permanent (the card it was among
/// them), else none.
pub(crate) fn commander_cards(state: &GameState, object: &GameObject) -> Vec<(ObjectId, u32)> {
    let Some(merged) = object.permanent().and_then(PermanentState::merged) else {
        return Vec::new();
    };
    let others = merged
        .others()
        .iter()
        .filter(|card| !card.is_token())
        .map(|card| (card.id, card.counter));
    std::iter::once((object.id(), object.counter()))
        .chain(others)
        .filter(|(id, _)| state.is_commander(*id))
        .collect()
}

/// The name of the card `card` of the merged permanent `object`.
pub(crate) fn card_name(object: &GameObject, card: ObjectId) -> Option<&str> {
    object
        .permanent()
        .and_then(PermanentState::merged)?
        .components
        .iter()
        .find(|part| part.id == card)
        .map(|part| part.printed().name.as_str())
}

/// Folds `Event::CardParted`: the card `card` of the merged permanent `permanent` goes to `to` when the permanent leaves.
pub(crate) fn part(
    state: &mut GameState,
    permanent: ObjectId,
    card: ObjectId,
    to: Zone,
) -> Result<(), EngineError> {
    if !state.zones.exists(to) || matches!(to, Zone::Battlefield | Zone::Stack) {
        return Err(invalid(format!("{card:?} cannot part to {to:?}")));
    }
    let merged = state
        .objects
        .get_mut(&permanent)
        .and_then(|object| object.permanent.as_mut())
        .and_then(|held| held.merged.as_mut())
        .ok_or_else(|| invalid(format!("{permanent:?} is no merged permanent")))?;
    if !merged.others().iter().any(|part| part.id == card) {
        return Err(invalid(format!("{card:?} is no card of {permanent:?}")));
    }
    merged.parted.retain(|(id, _)| *id != card);
    merged.parted.push((card, to));
    Ok(())
}

/// What the permanent that left the battlefield was made of, besides its own card: the cards that become objects of their
/// own, each with the zone set for it in place of the permanent's, if any.
pub(crate) fn taken(permanent: &mut Option<PermanentState>) -> Vec<(Component, Option<Zone>)> {
    permanent
        .as_mut()
        .and_then(|p| p.merged.take())
        .map_or_else(Vec::new, |merged| {
            merged
                .others()
                .iter()
                .map(|card| (card.clone(), merged.parted(card.id)))
                .collect()
        })
}

/// Puts the cards of a merged permanent that left into `to`, or into the zone set for a card, as objects of their own
/// owned by `owner` (CR 729.3): the objects they are there.
pub(crate) fn scatter(
    state: &mut GameState,
    cards: Vec<(Component, Option<Zone>)>,
    owner: PlayerId,
    to: Zone,
    placement: Placement,
) -> Vec<(ObjectRef, Zone)> {
    let mut arrived = Vec::new();
    for (card, parted) in cards {
        // A token of the merged permanent ceases to exist (CR 111.7).
        if card.is_token() {
            continue;
        }
        let to = parted.unwrap_or(to);
        let mut object = GameObject::new(card.id, owner, Arc::clone(&card.definition), to);
        object.counter = card.counter + 1;
        state.zones.insert(to, card.id, placement);
        state.commanders.moved(card.id);
        if to == Zone::Battlefield {
            object.permanent = Some(PermanentState::entering(
                state.next_timestamp,
                Vec::new(),
                None,
                None,
                None,
                Vec::new(),
                std::sync::Arc::default(),
            ));
            state.next_timestamp += 1;
        }
        arrived.push((object.reference(), to));
        state.objects.insert(card.id, object);
    }
    arrived
}
