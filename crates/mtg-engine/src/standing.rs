//! What a resolved ability leaves standing, read for the views: the cards in exile linked to an object, who may play a
//! card in exile and until when, the delayed triggered abilities that wait and the rules that last for a while. Read
//! only: nothing here is worked out for the game itself.

use std::collections::BTreeMap;

use mtg_cards::ability::Ability;
use mtg_cards::modify::Duration;
use mtg_cards::refs::{EXILED_SLOT, ZoneKind};
use mtg_core::ids::{ObjectId, PlayerId};

use crate::ability_reader::abilities_of;
use crate::choose::Target;
use crate::exile_return::holds;
use crate::memory::recall;
use crate::object::{Chosen, FaceDown, GameObject, ObjectRef};
use crate::resolve::{Bindings, Scope};
use crate::rules::{Cast, Rule, cast_permissions};
use crate::state::GameState;
use crate::zones::Zone;

/// What lets a player play a card from exile.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PlaySource {
    /// An object: the permanent with the ability, or the spell or ability that gave the permission.
    Object(ObjectId),
    /// The card was foretold (CR 702.143).
    Foretold,
    /// The card is plotted (CR 702.170).
    Plotted,
    /// The card went on an adventure (CR 715.3d).
    Adventure,
}

/// One permission to play a card from exile.
#[derive(Debug, Clone, PartialEq)]
pub struct ExilePlay {
    /// Who may play it.
    pub player: PlayerId,
    /// What lets them.
    pub source: PlaySource,
    /// How long the permission of a resolved spell or ability lasts; none for any other.
    pub duration: Option<Duration>,
    /// Who controls that spell or ability, whose turns the duration counts; none for any other.
    pub controller: Option<PlayerId>,
    /// Whether they cast it without paying its mana cost.
    pub free: bool,
    /// Whether the permission judges the card itself ("creature cards"), so it tells something of a face-down one.
    pub judged: bool,
}

/// One thing that waits or lasts without a permanent that shows it.
#[derive(Debug, Clone, PartialEq)]
pub struct Lasting<'a> {
    /// The object whose spell or ability set it up.
    pub source: ObjectId,
    /// Who controls it.
    pub controller: PlayerId,
    /// How long it lasts; none for a delayed trigger that waits until its event comes.
    pub duration: Option<Duration>,
    /// The delayed triggered ability; none for a rule that lasts.
    pub ability: Option<&'a Ability>,
    /// The objects the delayed trigger names, still the objects it named.
    pub about: Vec<ObjectId>,
    /// The players the delayed trigger keeps ([`players_kept`]).
    pub players: Vec<PlayerId>,
    /// Whether the delayed trigger triggers once and is gone.
    pub once: bool,
}

/// Whether an ability of `id` reads the cards exiled with it, so the link means something to a player.
fn reads_exiled(state: &GameState, id: ObjectId) -> bool {
    abilities_of(state, id).iter().any(|(_, rules)| {
        serde_json::to_string(&**rules).is_ok_and(|written| {
            written.contains("ExiledWith")
                || written.contains(&format!("\"slot\":\"{EXILED_SLOT}\""))
        })
    })
}

/// The cards in exile linked to each permanent, by permanent: those it exiled that return when it leaves or that its
/// abilities read, those encoded on it and those haunting it. A link that no longer holds lists nothing.
pub fn linked_exile(state: &GameState) -> BTreeMap<ObjectId, Vec<ObjectId>> {
    let mut linked: BTreeMap<ObjectId, Vec<ObjectId>> = BTreeMap::new();
    let mut add = |holder: ObjectId, card: ObjectId| {
        let cards = linked.entry(holder).or_default();
        if !cards.contains(&card) {
            cards.push(card);
        }
    };
    for card in state
        .zone(Zone::Exile)
        .iter()
        .filter_map(|id| state.object(*id))
    {
        for holder in [card.exiled_until(), card.encoded_on(), card.haunting()]
            .into_iter()
            .flatten()
            .filter(|holder| holds(state, *holder))
        {
            add(holder.id, card.id());
        }
    }
    for (source, slot) in state.memory.keys() {
        if slot != EXILED_SLOT || !holds(state, *source) || !reads_exiled(state, source.id) {
            continue;
        }
        for card in recall(state, *source, EXILED_SLOT) {
            if state
                .object(card.id)
                .is_some_and(|object| object.zone() == Zone::Exile)
            {
                add(source.id, card.id);
            }
        }
    }
    linked
}

/// The permanent whose leaving brings the card `id` back from exile, while it is still on the battlefield.
pub fn exiled_until(state: &GameState, id: ObjectId) -> Option<ObjectId> {
    let card = state.object(id).filter(|card| card.zone() == Zone::Exile)?;
    card.exiled_until()
        .filter(|holder| holds(state, *holder))
        .map(|holder| holder.id)
}

/// Whether the permission is about this card in exile for `player`, whether or not it is open at this moment.
fn names(state: &GameState, cast: &Cast, player: PlayerId, card: &GameObject) -> bool {
    let from_exile = match cast.from {
        Some(zone) => zone == ZoneKind::Exile,
        None => cast.only.is_some(),
    };
    from_exile
        && !cast.opens_no_zone
        && cast.r5503_open(state)
        && cast.who.contains(&player)
        && cast
            .only
            .as_ref()
            .is_none_or(|only| only.contains(&card.reference()))
        && (cast.what.is_empty()
            || Scope::r114_permitted(state, (cast.controller, cast.source), player)
                .selects(&cast.what, card.reference())
                .unwrap_or(false))
}

/// How long the resolved permission `cast` lasts; none for one a static ability gives.
fn permission_lasts(state: &GameState, cast: &Cast) -> Option<Duration> {
    state
        .rule_effects()
        .iter()
        .filter(|effect| effect.source == Some(cast.source))
        .find(|effect| match &effect.rule {
            Rule::MayCast { only, .. } => *only == cast.only,
            Rule::MayCastRather { casts, .. } => cast
                .only
                .as_ref()
                .is_some_and(|only| casts.iter().any(|(_, card)| only.contains(card))),
            _ => false,
        })
        .map(|effect| effect.duration.clone())
}

/// Who may play the card `id` from exile, each player once for each source: empty for a card nobody may play and for one
/// that is not in exile.
pub fn plays_from_exile(state: &GameState, id: ObjectId) -> Vec<ExilePlay> {
    let Some(card) = state.object(id).filter(|card| card.zone() == Zone::Exile) else {
        return Vec::new();
    };
    let mut out: Vec<ExilePlay> = Vec::new();
    let kept = |player, source| ExilePlay {
        player,
        source,
        duration: None,
        controller: None,
        free: false,
        judged: false,
    };
    if matches!(card.face_down(), Some(FaceDown::Foretold { .. })) {
        out.push(kept(card.owner(), PlaySource::Foretold));
    }
    if card.plotted().is_some() {
        out.push(ExilePlay {
            free: true,
            ..kept(card.owner(), PlaySource::Plotted)
        });
    }
    if let Some(player) = card.on_adventure() {
        out.push(kept(player, PlaySource::Adventure));
    }
    for cast in cast_permissions(state) {
        let source = PlaySource::Object(cast.source.id);
        for player in cast.who.iter().copied().filter(|who| state.is_alive(*who)) {
            let known = out
                .iter()
                .any(|play| play.player == player && play.source == source);
            if !known && names(state, cast, player, card) {
                out.push(ExilePlay {
                    player,
                    source,
                    duration: permission_lasts(state, cast),
                    controller: Some(cast.controller),
                    free: cast.free,
                    judged: !cast.what.is_empty(),
                });
            }
        }
    }
    out
}

/// The objects a delayed trigger names: those bound to a name its rules read, and its source when they read that.
fn named_by(state: &GameState, delayed: &crate::triggers::Delayed) -> Vec<ObjectId> {
    let Ok(written) = serde_json::to_string(delayed.rules()) else {
        return Vec::new();
    };
    let live = |named: ObjectRef| {
        state
            .object(named.id)
            .is_some_and(|object| object.counter() == named.counter)
    };
    let mut about: Vec<ObjectId> = delayed
        .bindings()
        .iter()
        .filter(|(name, _)| {
            serde_json::to_string(name)
                .is_ok_and(|name| written.contains(&format!("{{\"Bound\":{name}}}")))
        })
        .flat_map(|(_, bound)| bound)
        .filter_map(|target| match target {
            Target::Object(named) if live(*named) => Some(named.id),
            _ => None,
        })
        .collect();
    if written.contains("\"This\"") && live(delayed.source()) {
        about.push(delayed.source().id);
    }
    about.sort_unstable();
    about.dedup();
    about
}

/// The players a delayed trigger keeps by a name its rules read ("its controller draws a card at the beginning of the next
/// upkeep"): its words name them only as "that player".
pub fn players_kept(rules: &Ability, bindings: &Bindings) -> Vec<PlayerId> {
    let Ok(written) = serde_json::to_string(rules) else {
        return Vec::new();
    };
    let read = |name: &str| {
        let reference = match name.strip_prefix(crate::resolve::W7D_LEGAL) {
            Some(index) => format!("{{\"Target\":{index}}}"),
            None => format!("{{\"Bound\":{}}}", serde_json::Value::from(name)),
        };
        written.contains(&reference)
    };
    let mut kept: Vec<PlayerId> = Vec::new();
    for (_, bound) in bindings.iter().filter(|(name, _)| read(name)) {
        for target in bound {
            if let Target::Player(player) = target
                && !kept.contains(player)
            {
                kept.push(*player);
            }
        }
    }
    kept
}

/// Whether a rule that lasts is told somewhere else: a permission or a look about cards in exile stands on those cards.
fn shown_on_cards(rule: &Rule) -> bool {
    match rule {
        Rule::MayCast { from, .. } => from.is_none_or(|zone| zone == ZoneKind::Exile),
        Rule::MayCastRather { .. } | Rule::LookAtExiled { .. } | Rule::LookAtFaceDown { .. } => {
            true
        }
        _ => false,
    }
}

/// Everything that waits or lasts with no permanent to show it: the delayed triggered abilities, oldest first, then the
/// rules resolved spells and abilities set for a while, those of one resolution once.
pub fn lasting(state: &GameState) -> Vec<Lasting<'_>> {
    let mut out: Vec<Lasting<'_>> = state
        .delayed()
        .iter()
        .filter(|delayed| !delayed.lapsed(state))
        .map(|delayed| Lasting {
            source: delayed.source().id,
            controller: delayed.controller(),
            duration: Some(delayed.duration().clone()).filter(|d| *d != Duration::Forever),
            ability: Some(delayed.rules()),
            about: named_by(state, delayed),
            players: players_kept(delayed.rules(), delayed.bindings()),
            once: delayed.triggers_once(),
        })
        .collect();
    for effect in state.rule_effects() {
        let Some(source) = effect.source else {
            continue;
        };
        if !effect.is_active(state)
            || effect.duration == Duration::WhileSourceOnBattlefield
            || shown_on_cards(&effect.rule)
        {
            continue;
        }
        let entry = Lasting {
            source: source.id,
            controller: effect.controller,
            duration: Some(effect.duration.clone()),
            ability: None,
            about: Vec::new(),
            players: Vec::new(),
            once: false,
        };
        if !out.contains(&entry) {
            out.push(entry);
        }
    }
    out
}

/// What the controller of a permanent chose for it; `None` while it chose nothing.
pub fn chosen_for(state: &GameState, id: ObjectId) -> Option<&Chosen> {
    state.object(id)?.permanent()?.chosen()
}

/// Whether that choice is secret and not yet revealed, so only the controller knows it.
pub fn chosen_secretly(state: &GameState, id: ObjectId) -> bool {
    state
        .object(id)
        .and_then(GameObject::permanent)
        .is_some_and(crate::object::PermanentState::r110_secret)
}

/// The object a permanent's controller chose as it entered ("As this Aura enters, choose a creature"), while it is still
/// that object.
pub fn chosen_object(state: &GameState, id: ObjectId) -> Option<ObjectId> {
    let source = state.object(id)?.reference();
    recall(
        state,
        source,
        &crate::replace::r114_choose_object::r114_chosen_slot(),
    )
    .first()
    .map(|named| named.id)
}
