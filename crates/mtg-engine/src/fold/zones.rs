//! Folding events that move objects between zones.

use mtg_cards::definition::Layout;
use mtg_cards::value::{CastWay, TallyEvent};
use mtg_core::card::{CardType, Subtype};
use mtg_core::ids::{ObjectId, PlayerId};

use super::opening::same_cards;
use super::{invalid, player_mut, priority_to_active, reset_passes};
use crate::announce::payments;
use crate::choose::Choices;
use crate::error::EngineError;
use crate::events::{Event, ZoneCause};
use crate::keywords::OptionalKind;
use crate::library::{Scried, Surveilled};
use crate::object::{FaceDown, GameObject, ObjectKind, ObjectRef, PermanentState};
use crate::rules::PlayedAs;
use crate::state::{GameState, Tally};
use crate::zones::{Placement, Zone};

/// The cards exiled to pay the craft cost of the resolving ability when that ability returns its own exiled source to
/// the battlefield (CR 702.167c), as they are in exile; nothing for any other move.
pub(crate) fn r6702_craft_materials(state: &GameState, id: ObjectId) -> Vec<ObjectRef> {
    let Some(resolving) = state.resolving.as_ref() else {
        return Vec::new();
    };
    let Some(ability) = state.object(resolving.object) else {
        return Vec::new();
    };
    let crafts = ability
        .ability
        .as_ref()
        .is_some_and(|held| crate::ability_reader::r6702_crafts(held, id));
    if !crafts || state.object(id).map(GameObject::zone) != Some(Zone::Exile) {
        return Vec::new();
    }
    ability
        .choices
        .cost_picks()
        .iter()
        .flatten()
        .filter_map(|picked| state.object(*picked))
        .filter(|card| card.zone() == Zone::Exile)
        .map(GameObject::reference)
        .collect()
}

/// Moves `id` to `to`, creating or dropping permanent state and leaving combat as needed.
#[allow(clippy::too_many_lines)]
pub(super) fn move_object(
    state: &mut GameState,
    id: ObjectId,
    to: Zone,
    placement: Placement,
) -> Result<(), EngineError> {
    if !state.zones.exists(to) {
        return Err(invalid(format!("zone {to:?} does not exist")));
    }
    let (was_creature, w14b_phyrexian) = w14b_dying_kind(state, id, to);
    if to != Zone::Battlefield {
        crate::rules::r109_keep_copiable(state, id);
    }
    keep_left_spell(state, id);
    tally_nonland_leaving(state, id, to);
    log_death(state, id, to);
    keep_convoker(state, id);
    crate::r6100_history::r6100_before_move(state, id, to);
    if let Some(from) = state.object(id).map(GameObject::zone) {
        crate::un33_attractions::fold_left(state, id, from);
        crate::p170b_contraptions::fold_left(state, id, from);
        if from == Zone::Battlefield {
            crate::un34_stickers::fold_left(state, id);
        }
    }
    let r6702_crafted = if to == Zone::Battlefield {
        r6702_craft_materials(state, id)
    } else {
        Vec::new()
    };
    // A permanent that enters takes the next timestamp, which its static abilities carry (CR 613.7).
    let timestamp = state.next_timestamp;
    if to == Zone::Battlefield {
        state.next_timestamp += 1;
    }
    // Who controlled it as it left, before a move out of play gives it back to its owner.
    let controlled_by = crate::characteristics::controller_of(state, id);
    let object = state
        .objects
        .get_mut(&id)
        .ok_or_else(|| invalid(format!("unknown object {id:?}")))?;
    let controlled_by = controlled_by.unwrap_or(object.controller);
    let was_token = object.is_token();
    let from = object.zone;
    if !state.zones.remove(from, id) {
        return Err(invalid(format!("{id:?} is not in {from:?}")));
    }
    state.zones.insert(to, id, placement);
    object.zone = to;
    state.commanders.moved(id);
    // A new zone makes it a new object (CR 400.7); what was announced for it on the stack goes with the stack.
    object.counter += 1;
    let w17b_kept = crate::w17b_statics::w17b_kept_counters(object, to);
    object.card_counters.clear();
    // A spell cast face down becomes a permanent that lies face down (CR 708.4); any other move shows the card (CR 708.9).
    if !(from == Zone::Stack
        && to == Zone::Battlefield
        && object
            .face_down
            .is_some_and(FaceDown::shows_characteristics))
    {
        object.face_down = None;
    }
    object.r6008_listed = None;
    (object.adventure, object.plotted) = (None, None);
    object.r110_foretell_cost.clear();
    object.exiled_until = None;
    object.exiled_from_hand = None;
    object.exiled_by = None;
    object.encoded_on = None;
    object.haunting = None;
    object.r707_kept = None;
    object.aimed_for.clear();
    object.monarch_wait = None;
    object.forget_cast(from, to);
    // What the spell paid for stays with the permanent it becomes, for its abilities to read; a sticker kicker is no cost
    // of its own (the Wicker Picker rulings).
    let paid = if from == Zone::Stack && to == Zone::Battlefield {
        let mut stickers = object.choices.r114_sticker_kicks();
        // Nor is mana paid for counters a static ability allows (`Rule::R6012fPayAnyAmount`).
        stickers.extend_from_slice(object.choices.r6012f_paid());
        let mut paid = std::mem::take(&mut object.choices.optional_costs);
        paid.retain(|index| !stickers.contains(index));
        paid
    } else {
        Vec::new()
    };
    let way = if from == Zone::Stack && to == Zone::Battlefield {
        object.choices.way
    } else {
        None
    };
    let x = if from == Zone::Stack && to == Zone::Battlefield {
        object.choices.x
    } else {
        None
    };
    // "As an additional cost to cast this spell, choose a creature type": the permanent remembers the value.
    let r110_chosen = if from == Zone::Stack && to == Zone::Battlefield {
        object.choices.r110_chosen().cloned()
    } else {
        None
    };
    // A modal double-faced card that resolves from the stack is the face it was cast as.
    let face = if from == Zone::Stack && to == Zone::Battlefield {
        object.choices.face
    } else {
        None
    };
    let spent = if from == Zone::Stack && to == Zone::Battlefield {
        object.choices.spent().to_vec()
    } else {
        Vec::new()
    };
    let spent_from = if from == Zone::Stack && to == Zone::Battlefield {
        object.choices.spent_from().to_vec()
    } else {
        Vec::new()
    };
    let convoked = if from == Zone::Stack && to == Zone::Battlefield {
        object.choices.convoked().to_vec()
    } else {
        Vec::new()
    };
    let delved = if from == Zone::Stack && to == Zone::Battlefield {
        object.choices.delved().to_vec()
    } else {
        Vec::new()
    };
    // A spell that puts itself elsewhere as it resolves keeps its choices for the effects that follow ("Exile ~. If it was
    // kicked ..."): `resolution::end` forgets them.
    let resolving_on =
        to != Zone::Battlefield && state.resolving.as_ref().is_some_and(|r| r.object == id);
    if from == Zone::Stack && !resolving_on {
        object.choices = Choices::default();
    }
    let mut merged = Vec::new();
    // A permanent leaves from the phased-out zone only when the player who controls it leaves the game.
    if from.is_permanent_zone() {
        merged = crate::merged::taken(&mut object.permanent);
        object.permanent = None;
        state.combat.clread24_part(id);
        state.combat.remove_object(id);
        // Creatures attacking a planeswalker that leaves go on attacking nothing (CR 506.4c).
        state.combat.permanent_left(id);
    }
    if to == Zone::Battlefield {
        let mut permanent =
            PermanentState::entering(timestamp, paid, way, x, face, spent, spent_from);
        permanent.convoked = convoked;
        permanent.delved = delved;
        permanent.chosen = r110_chosen;
        permanent.r6702_crafted = r6702_crafted;
        permanent.doors = crate::dk1c5_rooms::Doors::entering(&object.def, face);
        object.permanent = Some(permanent);
    } else if to != Zone::Stack {
        object.controller = object.owner;
    }
    crate::w17b_statics::w17b_restore_counters(object, w17b_kept);
    let (owner, token) = (object.owner, object.kind == ObjectKind::Token);
    let entered = object.reference();
    let resolved = from == Zone::Stack && to == Zone::Battlefield;
    crate::effects::follow_spell(&mut state.effects, entered, resolved);
    if to == Zone::Battlefield {
        state.tally_object(entered, None, Tally::Entered);
        state.r379_entered(entered);
    }
    w21a_tally_graveyards(state, (from, to), (owner, controlled_by), entered);
    if from == Zone::Battlefield && matches!(to, Zone::Graveyard(_)) {
        state.tally(owner, Tally::Graved);
        if was_creature {
            tally_death(state, (owner, controlled_by), was_token);
        }
        if w14b_phyrexian {
            state.tally(controlled_by, Tally::W14bPhyrexianDiedUnder);
        }
    }
    // A token is a token only on the battlefield (CR 111.7): anywhere else it ceases to exist.
    if token && !matches!(to, Zone::Battlefield | Zone::Stack) {
        crate::tokens::cease(state, id);
    }
    // Each card of a merged permanent that left is an object of its own in the new zone (CR 729.3).
    for (card, zone) in crate::merged::scatter(state, merged, owner, to, placement) {
        if zone != Zone::Battlefield {
            tally_card(state, (from, zone), owner, card);
        }
    }
    Ok(())
}

/// Counts a card that left a graveyard for its owner, and a card put into a graveyard from the battlefield for the card as
/// it lies there (`Pred::GravedThisTurn`), and logs a permanent that entered the battlefield (`TallyEvent::Entered`).
fn w21a_tally_graveyards(
    state: &mut GameState,
    (from, to): (Zone, Zone),
    (owner, controller_before): (PlayerId, PlayerId),
    card: ObjectRef,
) {
    if from == Zone::Battlefield && to != Zone::Battlefield {
        state.tally(controller_before, Tally::PermanentsLeftUnder);
    }
    if matches!(from, Zone::Graveyard(_)) && !matches!(to, Zone::Graveyard(_)) {
        state.tally(owner, Tally::W21aLeftGraveyard);
    }
    if from == Zone::Battlefield && matches!(to, Zone::Hand(_)) {
        state.tally(owner, Tally::R287ToHand);
    }
    if to == Zone::Battlefield {
        let is_card = state
            .object(card.id)
            .is_some_and(|object| object.kind() != ObjectKind::Token);
        let controller = state.object(card.id).map(GameObject::controller);
        if let Some(controller) = controller {
            state.log_event(TallyEvent::Entered, controller, card.id);
            if is_card {
                crate::r111_history::r111_note_put(state, controller);
            }
            if state
                .object(card.id)
                .is_some_and(|object| object.face_down().is_some())
            {
                state.tally(controller, Tally::R5522EnteredFaceDown);
            }
        }
    }
    tally_card(state, (from, to), owner, card);
}

/// Counts a card put into a zone, each card of a merged or melded permanent apart (CR 713.8e).
fn tally_card(state: &mut GameState, (from, to): (Zone, Zone), owner: PlayerId, card: ObjectRef) {
    if to == Zone::Exile
        && from != Zone::Exile
        && state
            .object(card.id)
            .is_some_and(|object| object.kind() != ObjectKind::Token)
    {
        state.tally(owner, Tally::R287Exiled);
    }
    if from == Zone::Battlefield && matches!(to, Zone::Graveyard(_)) {
        state.tally_object(card, None, Tally::W21aGraved);
    }
    if matches!(to, Zone::Graveyard(_)) && state.turn().step().phase() == crate::turn::Phase::Combat
    {
        state.tallies.r5522.combat_graved.push(card);
    }
    let permanent_card = state.object(card.id).is_some_and(|object| {
        object.kind() != ObjectKind::Token
            && [
                CardType::Artifact,
                CardType::Battle,
                CardType::Creature,
                CardType::Enchantment,
                CardType::Land,
                CardType::Planeswalker,
            ]
            .iter()
            .any(|kind| object.base_types().contains(*kind))
    });
    if permanent_card && matches!(to, Zone::Graveyard(_)) {
        state.tally(owner, Tally::Descended);
    }
    if matches!(to, Zone::Graveyard(_)) {
        let card = state
            .object(card.id)
            .filter(|object| object.kind() != ObjectKind::Token);
        if let Some(creature) = card.map(|object| object.base_types().contains(CardType::Creature))
        {
            state.tally(owner, Tally::G10cCardsGraved);
            state.tally(
                owner,
                Tally::Cle3GravedFrom(crate::resolve::zone_kind(from)),
            );
            if from != Zone::Battlefield {
                state.tally(owner, Tally::R287GravedElsewhere);
            }
            if creature {
                state.tally(owner, Tally::G10cCreatureCardsGraved);
            }
        }
    }
    state.tally_object(
        card,
        None,
        Tally::ArrivedFrom(crate::resolve::zone_kind(from)),
    );
}

/// Logs a permanent put into a graveyard from the battlefield as it last existed there (`TallyEvent::Died`).
fn log_death(state: &mut GameState, id: ObjectId, to: Zone) {
    let on_battlefield = state
        .object(id)
        .filter(|object| object.zone() == Zone::Battlefield);
    if let Some(controller) =
        on_battlefield.map(|object| crate::characteristics::controller_of_object(state, object))
        && matches!(to, Zone::Graveyard(_))
    {
        state.log_event(TallyEvent::Died, controller, id);
    }
}

/// Keeps a creature that leaves the battlefield as it last was there with the spells on the stack it convoked ("a creature
/// that convoked this spell", CR 608.2h, 702.51).
fn keep_convoker(state: &mut GameState, id: ObjectId) {
    let Some(leaving) = state
        .object(id)
        .filter(|object| object.zone() == Zone::Battlefield)
        .map(GameObject::reference)
    else {
        return;
    };
    let spells: Vec<ObjectId> = state
        .stack()
        .iter()
        .copied()
        .filter(|spell| {
            state
                .object(*spell)
                .is_some_and(|spell| spell.choices().convoked().contains(&leaving))
        })
        .collect();
    if spells.is_empty() {
        return;
    }
    let Some(shot) = crate::snapshot::snapshot(state, id) else {
        return;
    };
    for spell in spells {
        if let Some(object) = state.objects.get_mut(&spell) {
            let taken = object.choices.cost_taken.get_or_insert_with(Box::default);
            taken.rf1a_convokers_left.push(shot.clone());
        }
    }
}

/// Whether the object is a creature and whether it is a Phyrexian as it leaves the battlefield for a graveyard, before the
/// move changes what it is; no other move asks, so no other move works the layers out.
fn w14b_dying_kind(state: &GameState, id: ObjectId, to: Zone) -> (bool, bool) {
    let dies = matches!(to, Zone::Graveyard(_))
        && state
            .object(id)
            .is_some_and(|object| object.zone() == Zone::Battlefield);
    let Some(chars) = dies
        .then(|| crate::characteristics::characteristics(state, id))
        .flatten()
    else {
        return (false, false);
    };
    let phyrexian = Subtype("Phyrexian".to_owned());
    let printed = state
        .object(id)
        .map_or_default(|object| object.card().subtypes.clone());
    (
        chars.types.contains(CardType::Creature),
        chars.has_subtype(&printed, &phyrexian),
    )
}

/// Counts a nonland permanent (void) and a creature about to leave the battlefield for `to` for the player who controls it.
/// Keeps a spell that leaves the stack as it last was there, for "copy that spell" to copy by last known information
/// (CR 608.2h, 707.10).
fn keep_left_spell(state: &mut GameState, id: ObjectId) {
    let Some(spell) = state
        .object(id)
        .filter(|object| object.zone() == Zone::Stack && object.kind() != ObjectKind::Ability)
    else {
        return;
    };
    let mut choices = spell.choices().clone();
    choices.forget_cost_picks();
    let (definition, parts) = crate::copies::spell_values(spell);
    if !parts {
        choices.face = None;
    }
    let kept = crate::copies::KeptSpell {
        of: spell.reference(),
        definition: std::sync::Arc::new(definition),
        choices,
    };
    state.tallies.left_spells.push(kept);
}

fn tally_nonland_leaving(state: &mut GameState, id: ObjectId, to: Zone) {
    let Some(controller) = state
        .object(id)
        .filter(|object| object.zone() == Zone::Battlefield)
        .map(|object| crate::characteristics::controller_of_object(state, object))
    else {
        return;
    };
    let chars = crate::characteristics::characteristics(state, id);
    let nonland = chars
        .as_ref()
        .is_some_and(|chars| !chars.types.contains(CardType::Land));
    let creature = chars.is_some_and(|chars| chars.types.contains(CardType::Creature));
    if nonland && to != Zone::Battlefield {
        state.tally(controller, Tally::NonlandLeft);
    }
    if creature && to != Zone::Battlefield {
        state.tally(controller, Tally::CreaturesLeftUnder);
    }
}

/// Counts a creature put into a graveyard from the battlefield for its owner, and for the player who controlled it.
fn tally_death(state: &mut GameState, (owner, controller): (PlayerId, PlayerId), token: bool) {
    state.tally(owner, Tally::Died);
    state.tally(controller, Tally::DiedUnder);
    if !token {
        state.tally(owner, Tally::DiedNontoken);
        state.tally(controller, Tally::DiedNontokenUnder);
    }
}

fn expect_in(state: &GameState, id: ObjectId, zone: Zone) -> Result<(), EngineError> {
    if state.zones.get(zone).contains(&id) {
        Ok(())
    } else {
        Err(invalid(format!("{id:?} is not in {zone:?}")))
    }
}

fn set_controller(state: &mut GameState, id: ObjectId, player: PlayerId) {
    if let Some(object) = state.objects.get_mut(&id) {
        object.controller = player;
    }
}

/// A land played from a hand, or from exile, a graveyard or a library when a permission lets its player (CR 305.1), as
/// the face given.
fn land_played(
    state: &mut GameState,
    player: PlayerId,
    object: ObjectId,
    (face, through): (Option<u8>, Option<u8>),
) -> Result<(), EngineError> {
    // A permission opens the hands, graveyards and libraries of other players too.
    let from = state
        .object(object)
        .map(GameObject::zone)
        .filter(|zone| {
            matches!(
                zone,
                Zone::Exile | Zone::Graveyard(_) | Zone::Library(_) | Zone::Hand(_)
            )
        })
        .unwrap_or(Zone::Hand(player));
    expect_in(state, object, from)?;
    if from == Zone::Exile {
        state.tally(player, Tally::R287PlayedFromExile);
    }
    if from != Zone::Hand(player) {
        state.tally(player, Tally::R5522PlayedNotFromHand);
    }
    note_permission_used(state, player, object, from, (PlayedAs::Land(face), through));
    move_object(state, object, Zone::Battlefield, Placement::Top)?;
    set_controller(state, object, player);
    if let Some(permanent) = state
        .objects
        .get_mut(&object)
        .and_then(|land| land.permanent.as_mut())
    {
        permanent.face = face;
    }
    state.turn.lands_played += 1;
    state.tally(player, Tally::LandsPlayed);
    reset_passes(state);
    Ok(())
}

/// A spell with rebound that is cast from a hand, or one with paradigm, is exiled by a replacement effect as it resolves
/// (CR 702.88a), so the game has replacement effects to look for.
fn note_rebound(state: &mut GameState, spell: ObjectId, from: Zone) {
    let keywords = crate::keywords::keywords_of(state, spell);
    let has = |wanted: &mtg_cards::keyword::Keyword| keywords.contains(&wanted);
    if (matches!(from, Zone::Hand(_)) && has(&mtg_cards::keyword::Keyword::Rebound))
        || has(&mtg_cards::keyword::Keyword::Paradigm)
    {
        state.possible.replacements = true;
    }
}

/// A spell with aftermath that is cast from a graveyard is exiled by a replacement effect when it leaves the stack
/// (CR 702.127a), so the game has replacement effects to look for.
/// What held and what was counted as a spell was cast.
type AsCast = (
    Vec<mtg_cards::value::Condition>,
    Vec<(mtg_cards::value::Amount, i64)>,
);

/// The conditions the card of `spell` asks "as you cast this spell" that hold for `player` as it is cast, and the amounts
/// it counts then with what each counts; an amount that cannot be worked out counts none.
fn held_as_cast(state: &GameState, player: PlayerId, spell: ObjectId) -> AsCast {
    let Some(object) = state.objects.get(&spell) else {
        return (Vec::new(), Vec::new());
    };
    let (asked, counted) = object.card().as_cast_asks();
    if asked.is_empty() && counted.is_empty() {
        return (asked, Vec::new());
    }
    // The objects the cost took are the spell's own ("the mana value of the returned creature"), read as they last
    // existed ("the sacrificed creature's toughness").
    let scope = crate::resolve::Scope {
        choices: &object.choices,
        snapshots: object.choices.cost_shots().iter().collect(),
        ..crate::resolve::Scope::announcing(state, player, object.reference())
    };
    let held = asked
        .into_iter()
        .filter(|condition| scope.holds(condition).unwrap_or(false))
        .collect();
    let counted = counted
        .into_iter()
        .map(|amount| {
            let number = scope.amount(&amount).unwrap_or(0);
            (amount, number)
        })
        .collect();
    (held, counted)
}

fn note_aftermath(state: &mut GameState, spell: ObjectId, from: Zone) {
    if matches!(from, Zone::Graveyard(_)) && crate::keywords::aftermath::has(state, spell) {
        state.possible.replacements = true;
    }
}

/// Tallies the use of a permission that works once each turn, or a limited number of times, that the cast or land play
/// relies on.
fn note_permission_used(
    state: &mut GameState,
    player: PlayerId,
    object: ObjectId,
    from: Zone,
    kind: (PlayedAs, Option<u8>),
) {
    if let Some((source, covered)) =
        crate::rules::c11b_once_source(state, player, object, from, kind)
    {
        state.tally_object(source, None, Tally::C11bOnceUsed(covered));
    }
    if let Some(key) = crate::rules::r5503_limit_use(state, player, object, from, kind) {
        *state.p158_limit_uses.entry(key).or_default() += 1;
    }
}

/// Tallies the kinds of the spell just cast: an instant or sorcery, a noncreature spell, and the kinds a cost counts.
fn tally_kinds_cast(state: &mut GameState, player: PlayerId, object: ObjectId) {
    let instant_or_sorcery = state.objects.get(&object).is_some_and(|spell| {
        spell.card().is_type(CardType::Instant) || spell.card().is_type(CardType::Sorcery)
    });
    if instant_or_sorcery {
        state.tally(player, Tally::CastInstantOrSorcery);
    }
    if state
        .objects
        .get(&object)
        .is_some_and(|spell| !spell.card().is_type(CardType::Creature))
    {
        state.tally(player, Tally::C10AnyNoncreatureCast);
    }
    crate::c11a_less::c11a_tally_kinds(state, player, object);
}

/// A card is cast: it moves to the stack as the spell, with what was announced for it, and lies face down when it is cast that way.
fn spell_cast(
    state: &mut GameState,
    player: PlayerId,
    object: ObjectId,
    choices: &Choices,
) -> Result<(), EngineError> {
    state.tally(player, Tally::Cast);
    let first_of_game = !state.r379_cast_game.contains_key(&player);
    *state.r379_cast_game.entry(player).or_insert(0) += 1;
    if state
        .objects
        .get(&object)
        .is_some_and(|card| card.zone() == Zone::Exile)
    {
        state.tally(player, Tally::R287PlayedFromExile);
    }
    crate::r5522_history::r5522_note_played(state, player, object);
    if choices.way == Some(CastWay::Warp) {
        state.tally(player, Tally::Warped);
    }
    let mana = u32::try_from(choices.spent().len()).unwrap_or(u32::MAX);
    state.tally_by(player, Tally::W9aSpellMana, mana);
    for target in choices.targeted_objects() {
        state.tally_object(target, Some(player), Tally::Targeted);
    }
    state.rng_index += u64::from(choices.random_modes) + u64::from(choices.random_targets);
    // A card is cast from its hand, or from the zone a permission names (CR 601.3): never from play.
    let from = state
        .objects
        .get(&object)
        .map(|spell| spell.zone)
        .ok_or_else(|| invalid(format!("unknown object {object:?}")))?;
    if matches!(from, Zone::Stack | Zone::Battlefield) {
        return Err(invalid(format!(
            "{object:?} is in {from:?}, not a card to cast"
        )));
    }
    expect_in(state, object, from)?;
    // Read before the cast spends the rule about the next spell.
    let r112_gained = crate::r112_spells_gain::r112_gained_as_cast(state, player, object);
    let (uncounterable, resolves) = crate::rules::spend_next_spells(state, player, object);
    // Read before the tally below closes a permission that works once each turn.
    let kind = (PlayedAs::cast(choices), choices.through());
    let riders = crate::rules::r401_cast_riders(state, player, object, from, kind);
    note_permission_used(state, player, object, from, kind);
    // The tax counts casts from the command zone (CR 903.8).
    state.commanders.cast(object, from);
    state.satchels.cast(object, from);
    // Read before the spell joins the stack; a spell cast while another resolves is cast off sorcery timing.
    let off_sorcery_timing = (!crate::priority::sorcery_timing(state, player)
        || state.resolving().is_some())
        && !crate::keywords::r6f_cast_by_another_leave(state, player, object, choices.way);
    r112_to_stack(state, player, object, r112_gained)?;
    if first_of_game && let Some(spell) = state.objects.get(&object).map(GameObject::reference) {
        state.tally_object(spell, Some(player), Tally::R117FirstOfGame);
    }
    if uncounterable {
        crate::rules::uncounterable_from_now(state, player, object);
    }
    for by in resolves {
        crate::rules::r6503_resolves_from_now(state, player, object, by);
    }
    tally_kinds_cast(state, player, object);
    // The face cast is the card a spell is from now on: its buyback and flashback below are those of the face.
    if let Some(spell) = state.objects.get_mut(&object) {
        spell.choices.clone_from(choices);
        // "Your hand" is the caster's own: a spell cast from another player's hand was cast from elsewhere.
        spell.cast_from_hand = from == Zone::Hand(player);
        spell.cast_from_graveyard = matches!(from, Zone::Graveyard(_));
        spell.cast = Some((crate::resolve::zone_kind(from), player));
        spell.off_sorcery_timing = off_sorcery_timing;
        spell.cast_riders = riders;
        // Entering tapped or with a counter and "exile it instead" are replacement effects of the spell.
        if !spell.cast_riders.is_empty() {
            state.possible.replacements = true;
        }
        if choices.way == Some(CastWay::FaceDown) {
            spell.face_down = Some(FaceDown::cast_as(&spell.def));
        }
        if choices.way == Some(CastWay::R6008FaceDown) {
            spell.face_down = Some(FaceDown::R6008Masked);
        }
    }
    crate::r401_riders::rf1a_on_the_spell(state, player, object)?;
    let (held_as_cast, counted_as_cast) = held_as_cast(state, player, object);
    if let Some(spell) = state.objects.get_mut(&object) {
        spell.held_as_cast = held_as_cast;
        spell.counted_as_cast = counted_as_cast;
    }
    note_rebound(state, object, from);
    note_aftermath(state, object, from);
    state.log_event(TallyEvent::SpellCast, player, object);
    crate::r5512_until_cast::r5512_note_cast(state, object);
    crate::rf1a_aimed::note(state, object);
    if let Some(name) = state
        .objects
        .get(&object)
        .map(|spell| spell.card().name.clone())
    {
        *state.cast_names.entry((player, name)).or_default() += 1;
    }
    // A spell cast for its flashback cost, or with its buyback cost paid, is moved by a replacement effect.
    let bought_back = state.objects.get(&object).is_some_and(|spell| {
        payments(spell.card(), &choices.optional_costs, OptionalKind::Buyback) > 0
    });
    // An Adventure that resolves is exiled by a replacement as well (CR 715.4).
    let adventure = state.objects.get(&object).is_some_and(|spell| {
        spell.whole_card().layout == Layout::Adventure && spell.face() == Some(1)
    });
    if choices.way.is_some_and(CastWay::exiles_the_spell) || bought_back || adventure {
        state.possible.replacements = true;
    }
    reset_passes(state);
    Ok(())
}

/// A card in exile goes onto the stack as a copy of the spell it kept (CR 707.10): its choices come back, the player
/// controls it, and nothing counts it as cast. A way that exiles the spell as it leaves the stack (flashback) still does.
pub(super) fn r707_put_back(
    state: &mut GameState,
    object: ObjectId,
    player: PlayerId,
) -> Result<(), EngineError> {
    expect_in(state, object, Zone::Exile)?;
    let kept = state
        .objects
        .get_mut(&object)
        .and_then(|card| card.r707_kept.take())
        .ok_or_else(|| invalid(format!("{object:?} keeps no spell")))?;
    move_object(state, object, Zone::Stack, Placement::Top)?;
    set_controller(state, object, player);
    let (choices, _) = *kept;
    let exiles = choices.way.is_some_and(CastWay::exiles_the_spell);
    if let Some(spell) = state.objects.get_mut(&object) {
        spell.choices = choices;
    }
    if exiles {
        state.possible.replacements = true;
    }
    reset_passes(state);
    Ok(())
}

/// What a move for `cause` counts: a card milled, and a land played that a replacement put elsewhere than the
/// battlefield, which still uses its owner's land play (CR 305.2).
fn tally_moved(state: &mut GameState, cause: ZoneCause, object: ObjectId) {
    if cause == ZoneCause::Milled {
        w13b_tally_milled(state, object);
    }
    r117_tally_surveilled(state, object);
    if cause == ZoneCause::LandPlayed
        && let Some(owner) = state.objects.get(&object).map(GameObject::owner)
    {
        state.turn.lands_played += 1;
        state.tally(owner, Tally::LandsPlayed);
    }
}

/// A card exiled haunting a creature keeps the creature it haunts (CR 702.55a).
fn link_haunting(state: &mut GameState, card: ObjectId, cause: &ZoneCause) {
    if let ZoneCause::Haunting { of } = cause
        && let Some(object) = state.objects.get_mut(&card)
    {
        object.haunting = Some(*of);
    }
}

/// The card that moved and those of a merged permanent (`apart`) that went to exile with it (CR 729.3) keep who exiled them
/// and wait for what brings them back: a permanent that leaves, or a new monarch.
fn wait_in_exile(
    state: &mut GameState,
    (moved, apart): (ObjectId, &[ObjectId]),
    cause: ZoneCause,
    from: Zone,
) {
    let with_it = apart.iter().copied().filter(|id| {
        state
            .objects
            .get(id)
            .is_some_and(|card| card.zone == Zone::Exile)
    });
    let cards: Vec<ObjectId> = std::iter::once(moved).chain(with_it).collect();
    // The spell or ability that resolves exiles them for its controller.
    let by = (state.resolving.as_ref())
        .and_then(|resolving| state.object(resolving.object))
        .map(GameObject::controller);
    for card in cards {
        if let Some(card) = state.objects.get_mut(&card)
            && card.zone == Zone::Exile
        {
            card.exiled_by = by;
        }
        match cause {
            ZoneCause::ExiledUntil { by } => exiled_until(state, card, by, from),
            ZoneCause::ExiledUntilMonarch { by } => {
                state.possible.linked_exile = true;
                if let Some(card) = state.objects.get_mut(&card) {
                    card.monarch_wait = Some((by, false));
                }
            }
            _ => {}
        }
    }
}

/// A card exiled until `by` leaves waits for it, and remembers a hand it came from to go back there (CR 610.3c).
fn exiled_until(state: &mut GameState, card: ObjectId, by: ObjectRef, from: Zone) {
    state.possible.linked_exile = true;
    if let Some(object) = state.objects.get_mut(&card) {
        object.exiled_until = Some(by);
        object.exiled_from_hand = Some(from).filter(|from| matches!(from, Zone::Hand(_)));
    }
}

pub(super) fn apply(state: &mut GameState, event: &Event) -> Result<(), EngineError> {
    match event {
        Event::LandPlayed {
            player,
            object,
            face,
            through,
        } => land_played(state, *player, *object, (*face, *through))?,
        Event::SpellCast {
            player,
            object,
            choices,
        } => spell_cast(state, *player, *object, choices)?,
        Event::SpellResolved { object } => resolve_spell(state, *object)?,
        Event::CommanderStayed { object } => state.commanders.stay(*object),
        Event::CardParted {
            permanent,
            card,
            to,
        } => crate::merged::part(state, *permanent, *card, *to)?,
        Event::Mutated {
            object,
            spell,
            over,
            ..
        } => crate::merged::fold(state, *object, *spell, *over)?,
        Event::Melded(melded) => crate::merged::meld(state, melded)?,
        Event::ZoneChanged {
            object,
            from,
            to,
            cause,
        } => {
            expect_in(state, *object, *from)?;
            if state.object(*object).map(GameObject::kind) == Some(ObjectKind::Ability) {
                return Err(invalid(format!(
                    "{object:?} is an ability, which does not change zones"
                )));
            }
            let before = crate::characteristics::controller_of(state, *object);
            log_sacrifice(state, (*cause, *from), before, *object);
            super::r285_ruin::log_ruin(state, *cause, *from, *object);
            let apart = state
                .objects
                .get(object)
                .map_or_else(Vec::new, crate::merged::cards_apart);
            let r110_kept = crate::r110_foretell::r110_kept_cost(state, *cause, *object);
            let discarder = put_after_discard(state, *object, (*from, *to));
            move_object(state, *object, *to, Placement::Top)?;
            crate::r110_foretell::r110_keep(state, *object, r110_kept);
            if let Some(player) = discarder {
                tally_discarded_card(state, player, *object);
            }
            if *cause == ZoneCause::Discarded
                && let Zone::Hand(player) = *from
            {
                tally_discard(state, player, *object);
            }
            tally_sacrifice(state, (*cause, *from), before);
            tally_moved(state, *cause, *object);
            if *cause == ZoneCause::Plotted {
                mark_plotted(state, *object);
            }
            if *cause == ZoneCause::Adventure
                && let Some(card) = state.objects.get_mut(object)
            {
                card.adventure = before;
            }
            if let Some(how) = cause.face_down(state.turn.number()) {
                crate::r5522_history::r5522_put_face_down(state, *object, how, *to);
            }
            wait_in_exile(state, (*object, &apart), *cause, *from);
            if let ZoneCause::Encoded { by } = cause
                && let Some(object) = state.objects.get_mut(object)
            {
                object.encoded_on = Some(*by);
            }
            link_haunting(state, *object, cause);
        }
        Event::Entered {
            object,
            tapped,
            controller,
            chosen,
        } => enter(state, *object, *tapped, *controller, chosen.as_ref())?,
        Event::CardDrawn { player, object } => card_drawn(state, *player, *object)?,
        Event::CardDiscarded { player, object } => {
            expect_in(state, *object, Zone::Hand(*player))?;
            let owner = owner_of(state, *object)?;
            move_object(state, *object, Zone::Graveyard(owner), Placement::Top)?;
            tally_discard(state, *player, *object);
        }
        Event::CreatureDied { object, .. } => {
            expect_in(state, *object, Zone::Battlefield)?;
            let owner = owner_of(state, *object)?;
            move_object(state, *object, Zone::Graveyard(owner), Placement::Top)?;
        }
        Event::ObjectLeftGame { object } => leave_game(state, *object)?,
        other => return Err(invalid(format!("not a zone event: {other:?}"))),
    }
    Ok(())
}

/// Moves the top card of the library (the bottom one for a player who draws from the bottom) to the hand and counts
/// the draw, also the draw of the draw step.
fn card_drawn(
    state: &mut GameState,
    player: PlayerId,
    object: ObjectId,
) -> Result<(), EngineError> {
    let library = state.zones.get(Zone::Library(player));
    let drawn = if crate::rules::draws_from_bottom(state, player) {
        library.first()
    } else {
        library.last()
    };
    if drawn != Some(&object) {
        return Err(invalid("drawn card is not on top of the library"));
    }
    move_object(state, object, Zone::Hand(player), Placement::Top)?;
    state.tally(player, Tally::Drawn);
    state.tally(player, Tally::R109WouldDraw);
    if let Some(reference) = state.object(object).map(GameObject::reference) {
        state.tally_object(reference, None, Tally::Dk26Drawn);
        let nth = state.tallied(player, Tally::Drawn);
        state
            .tallies
            .objects
            .insert((reference, None, Tally::R5500DrawnNth), nth);
    }
    if state.turn.step == crate::turn::Step::Draw
        && state.is_alive(player)
        && state.is_active(player)
    {
        state.tally(player, Tally::C6BlkDrawStepDrawn);
    }
    Ok(())
}

/// Marks the card as plotted in the current turn (CR 702.170a).
fn mark_plotted(state: &mut GameState, object: ObjectId) {
    if let Some(card) = state.objects.get_mut(&object) {
        card.plotted = Some(state.turn.number());
    }
}

/// Counts a sacrificed permanent for the player who controlled it as it left.
fn tally_sacrifice(
    state: &mut GameState,
    (cause, from): (ZoneCause, Zone),
    controller: Option<PlayerId>,
) {
    if cause == ZoneCause::Sacrificed
        && from == Zone::Battlefield
        && let Some(controller) = controller
    {
        state.tally(controller, Tally::Sacrificed);
    }
}

/// Logs a permanent about to be sacrificed as it last existed on the battlefield (`TallyEvent::Sacrificed`), so "an
/// artifact you've sacrificed this turn" judges what it was, not the card in the graveyard.
fn log_sacrifice(
    state: &mut GameState,
    (cause, from): (ZoneCause, Zone),
    controller: Option<PlayerId>,
    id: ObjectId,
) {
    if cause == ZoneCause::Sacrificed
        && from == Zone::Battlefield
        && let Some(controller) = controller
    {
        state.log_event(TallyEvent::Sacrificed, controller, id);
    }
}

/// Counts the card `id` that a surveil chose for the graveyard among the cards that player surveilled this turn, when the
/// move put it into a graveyard (a replacement may have sent it elsewhere).
fn r117_tally_surveilled(state: &mut GameState, id: ObjectId) {
    let Some(player) = state.tallies.r117_surveilling.remove(&id) else {
        return;
    };
    let landed = state
        .object(id)
        .filter(|card| matches!(card.zone(), Zone::Graveyard(_)))
        .map(GameObject::reference);
    if let Some(reference) = landed {
        state.tally_object(reference, Some(player), Tally::Surveilled);
    }
}

/// Counts the card `id` milled this turn while it lies in the graveyard it was milled into.
fn w13b_tally_milled(state: &mut GameState, id: ObjectId) {
    if let Some(reference) = state.object(id).map(GameObject::reference) {
        state.tally_object(reference, None, Tally::W13bMilled);
    }
}

/// Counts the player's discards this turn, wherever the card is later, and the card `id` as one of them (mayhem, CR
/// 702.190a).
fn tally_discard(state: &mut GameState, player: PlayerId, id: ObjectId) {
    state.tally(player, Tally::Discarded);
    state.log_event(mtg_cards::value::TallyEvent::Discarded, player, id);
    tally_discarded_card(state, player, id);
}

/// Counts the card itself as discarded by `player` this turn, in a graveyard or in the exile its madness sent it to.
fn tally_discarded_card(state: &mut GameState, player: PlayerId, id: ObjectId) {
    let lies_there = state
        .object(id)
        .filter(|card| matches!(card.zone(), Zone::Graveyard(_) | Zone::Exile))
        .map(GameObject::reference);
    if let Some(reference) = lies_there {
        state.tally_object(reference, Some(player), Tally::Discarded);
    }
}

/// The player who discarded the card this turn when its own ability now puts it from exile into a graveyard: a card
/// whose madness was not used is still a card discarded this turn (CR 702.35b).
fn put_after_discard(state: &GameState, id: ObjectId, way: (Zone, Zone)) -> Option<PlayerId> {
    let (Zone::Exile, Zone::Graveyard(_)) = way else {
        return None;
    };
    let resolving = state.object(state.resolving()?.object)?;
    if resolving.ability()?.source().id != id {
        return None;
    }
    let card = state.object(id)?.reference();
    state
        .players()
        .iter()
        .map(crate::player::Player::id)
        .find(|player| state.object_tallied(card, Some(*player), Tally::Discarded) > 0)
}

/// Sets how a permanent that an effect put onto the battlefield entered: tapped or not, under whose control.
fn enter(
    state: &mut GameState,
    id: ObjectId,
    tapped: bool,
    controller: PlayerId,
    chosen: Option<&crate::object::Chosen>,
) -> Result<(), EngineError> {
    player_mut(state, controller)?;
    let object = state
        .objects
        .get_mut(&id)
        .ok_or_else(|| invalid(format!("unknown object {id:?}")))?;
    let Some(permanent) = object.permanent.as_mut() else {
        return Err(invalid(format!(
            "{id:?} entered but is not on the battlefield"
        )));
    };
    permanent.tapped = tapped;
    // A value chosen as the spell was cast stays unless a choice made as it enters replaces it.
    if chosen.is_some() || permanent.chosen.is_none() {
        permanent.chosen = chosen.cloned();
    }
    object.controller = controller;
    Ok(())
}

/// Puts the cards a scry looked at back: they are the top cards of the library, `top` goes on top and `bottom`
/// under everything else, each list as it lies from the top down.
pub(super) fn scry(state: &mut GameState, scried: &Scried) -> Result<(), EngineError> {
    let zone = Zone::Library(scried.player);
    let library = state.zones.get(zone);
    let looked: Vec<ObjectId> = scried.top.iter().chain(&scried.bottom).copied().collect();
    let Some(split) = library.len().checked_sub(looked.len()) else {
        return Err(invalid(
            "a scry looked at more cards than the library holds",
        ));
    };
    let (rest, on_top) = library.split_at(split);
    if !same_cards(on_top, &looked) {
        return Err(invalid(
            "a scry did not put back the top cards of the library",
        ));
    }
    let arranged = scried
        .bottom
        .iter()
        .rev()
        .chain(rest)
        .chain(scried.top.iter().rev())
        .copied()
        .collect();
    state.zones.set(zone, arranged);
    Ok(())
}

/// Arranges the cards a surveil looked at: they are the top cards of the library, `top` goes on top as it lies from
/// the top down and `graveyard` just beneath it, where the moves that follow take it from.
pub(super) fn surveil(state: &mut GameState, surveilled: &Surveilled) -> Result<(), EngineError> {
    let zone = Zone::Library(surveilled.player);
    let library = state.zones.get(zone);
    let looked: Vec<ObjectId> = surveilled
        .top
        .iter()
        .chain(&surveilled.graveyard)
        .copied()
        .collect();
    let Some(split) = library.len().checked_sub(looked.len()) else {
        return Err(invalid(
            "a surveil looked at more cards than the library holds",
        ));
    };
    let (rest, on_top) = library.split_at(split);
    if !same_cards(on_top, &looked) {
        return Err(invalid(
            "a surveil did not look at the top cards of the library",
        ));
    }
    let arranged = rest
        .iter()
        .chain(surveilled.graveyard.iter().rev())
        .chain(surveilled.top.iter().rev())
        .copied()
        .collect();
    state.zones.set(zone, arranged);
    crate::sight::show(state, Some(surveilled.player), &looked);
    state.tally(surveilled.player, Tally::Surveilled);
    for card in &surveilled.graveyard {
        state
            .tallies
            .r117_surveilling
            .insert(*card, surveilled.player);
    }
    Ok(())
}

/// Moves cards that are in a library to its bottom, in the order given from the top down.
pub(super) fn bottom(
    state: &mut GameState,
    player: PlayerId,
    cards: &[ObjectId],
) -> Result<(), EngineError> {
    let zone = Zone::Library(player);
    let library = state.zones.get(zone);
    let distinct = cards
        .iter()
        .enumerate()
        .all(|(at, card)| !cards[..at].contains(card));
    if !distinct || !cards.iter().all(|card| library.contains(card)) {
        return Err(invalid(
            "bottomed cards are not all in the library, once each",
        ));
    }
    let arranged = cards
        .iter()
        .rev()
        .chain(library.iter().filter(|card| !cards.contains(card)))
        .copied()
        .collect();
    state.zones.set(zone, arranged);
    Ok(())
}

/// Moves cards that are in a library to just beneath its top `below` cards, in the order given from the top down; a library
/// of fewer other cards takes them on its bottom (CR 401.7).
pub(super) fn insert(
    state: &mut GameState,
    player: PlayerId,
    cards: &[ObjectId],
    below: u32,
) -> Result<(), EngineError> {
    let zone = Zone::Library(player);
    let library = state.zones.get(zone);
    let distinct = cards
        .iter()
        .enumerate()
        .all(|(at, card)| !cards[..at].contains(card));
    if !distinct || !cards.iter().all(|card| library.contains(card)) {
        return Err(invalid(
            "inserted cards are not all in the library, once each",
        ));
    }
    let rest: Vec<ObjectId> = library
        .iter()
        .filter(|card| !cards.contains(card))
        .copied()
        .collect();
    let above = usize::try_from(below).unwrap_or(usize::MAX).min(rest.len());
    let (deep, top) = rest.split_at(rest.len() - above);
    let arranged = deep
        .iter()
        .chain(cards.iter().rev())
        .chain(top)
        .copied()
        .collect();
    state.zones.set(zone, arranged);
    Ok(())
}

fn owner_of(state: &GameState, id: ObjectId) -> Result<PlayerId, EngineError> {
    state
        .object(id)
        .map(GameObject::owner)
        .ok_or_else(|| invalid(format!("unknown object {id:?}")))
}

fn resolve_spell(state: &mut GameState, id: ObjectId) -> Result<(), EngineError> {
    // What a resolution put on the stack (a copy, a spell cast during it) is above the spell, which leaves from beneath it.
    if !state.zones.get(Zone::Stack).contains(&id) {
        return Err(invalid(format!("{id:?} is not on the stack")));
    }
    let types = state
        .object(id)
        .map(GameObject::base_types)
        .ok_or_else(|| invalid(format!("unknown object {id:?}")))?;
    if types.contains(CardType::Instant) || types.contains(CardType::Sorcery) {
        let owner = owner_of(state, id)?;
        move_object(state, id, Zone::Graveyard(owner), Placement::Top)?;
    } else {
        let sneaking = crate::sneak::target_of(state, id);
        move_object(state, id, Zone::Battlefield, Placement::Top)?;
        // The creature enters attacking, never declared as an attacker (CR 508.4).
        if let Some(target) = sneaking
            && state
                .object(id)
                .is_some_and(|o| o.zone() == Zone::Battlefield)
        {
            super::combat::join_attack(state, id, target)?;
        }
    }
    priority_to_active(state);
    Ok(())
}

fn leave_game(state: &mut GameState, id: ObjectId) -> Result<(), EngineError> {
    let object = state
        .objects
        .remove(&id)
        .ok_or_else(|| invalid(format!("unknown object {id:?}")))?;
    if !state.zones.remove(object.zone, id) {
        return Err(invalid(format!("{id:?} is not in {:?}", object.zone)));
    }
    if state.resolving.as_ref().is_some_and(|r| r.object == id) {
        state.resolving = None;
    }
    state.combat.remove_object(id);
    state.combat.permanent_left(id);
    // An emblem that would end with the turn is gone already and ends no second time.
    state.r6051_emblems.retain(|other| *other != id);
    // Its stickers go with it, and a card face down in an Attraction or Contraption deck leaves the deck.
    if state.un34.on.contains_key(&id) {
        state.un34.on.remove(&id);
    }
    crate::un33_attractions::fold_left(state, id, object.zone);
    crate::p170b_contraptions::fold_left(state, id, object.zone);
    let owner = object.owner;
    // A scheme that leaves is no longer in motion.
    if let Ok(player) = player_mut(state, owner)
        && player.scheme == Some(id)
    {
        player.scheme = None;
    }
    // An ability of it that another player controls stays on the stack and resolves with its last known information
    // (CR 800.4a, 113.7a), so the object is kept apart from the game like a token that ceased to exist.
    if object.kind != crate::object::ObjectKind::Ability {
        state.ceased.insert(id, object);
    }
    player_mut(state, owner).map(|_| ())
}

/// Puts the spell cast on the stack under its caster, with the keywords it gains as it is cast (`r112_spells_gain`).
fn r112_to_stack(
    state: &mut GameState,
    player: PlayerId,
    object: ObjectId,
    gained: Vec<(
        mtg_cards::keyword::Keyword,
        Option<crate::object::ObjectRef>,
    )>,
) -> Result<(), EngineError> {
    move_object(state, object, Zone::Stack, Placement::Top)?;
    set_controller(state, object, player);
    crate::r112_spells_gain::r112_give(state, player, object, gained)
}
