//! Invariant checkers: run after every event (cheap, incremental) and after every answer (full).

use std::collections::{BTreeMap, BTreeSet};

use crate::clw_happened::Happened;
use crate::shown_by_hand::ShownByHand;
use mtg_cards::ability::{Ability, Timing};
use mtg_cards::keyword::Keyword;
use mtg_cards::spend::ManaLasts;
use mtg_cards::value::CounterKind;
use mtg_core::card::{CardType, Subtype, Supertype};
use mtg_core::ids::{ObjectId, PlayerId};
use mtg_core::mana::ManaType;
use mtg_engine::abilities::AbilityRef;
use mtg_engine::ability_reader;
use mtg_engine::characteristics::controller_of;
use mtg_engine::choose::Target;
use mtg_engine::combat::{AttackTarget, DamageForm, DamageTarget};
use mtg_engine::companions::CompanionStage;
use mtg_engine::counters::CountersChanged;
use mtg_engine::effects::Duration;
use mtg_engine::keywords::{is_indestructible, keywords_of};
use mtg_engine::mana::Kept;
use mtg_engine::object::{GameObject, ObjectKind, ObjectRef, PermanentState};
use mtg_engine::player::Player;
use mtg_engine::resolve::Scope;
use mtg_engine::spend::{Restricted, Spend};
use mtg_engine::state::Stage;
use mtg_engine::w17b_statics::{w17b_cant_lose, w17b_keeps_counters};
use mtg_engine::zones::{Zone, Zones};
use mtg_engine::{Characteristics, characteristics};
use mtg_engine::{
    Decision, DecisionKind, Engine, Event, GameSetup, GameState, apply_event, replay,
};
use thiserror::Error;

/// A broken engine invariant.
#[derive(Debug, Clone, PartialEq, Eq, Error)]
pub enum Violation {
    /// Zone lists and object records disagree, or an object is in zero or several zones.
    #[error("zone index inconsistency: {0}")]
    Zones(String),
    /// Objects appeared or vanished without an explicit event.
    #[error("object count is {actual} but events account for {expected}")]
    Conservation {
        /// Count implied by setup plus creation and removal events.
        expected: usize,
        /// Objects actually in the state.
        actual: usize,
    },
    /// A mana pool disagrees with the mana added and spent.
    #[error("mana pool mismatch: {0}")]
    Mana(String),
    /// A life total or damage counter disagrees with the damage dealt and the life paid.
    #[error("life/damage mismatch: {0}")]
    Damage(String),
    /// An event could not be folded onto the shadow state.
    #[error("event does not fold: {0}")]
    Fold(String),
    /// Live state and the replayed state differ.
    #[error("replay hash {replayed:#x} differs from live hash {live:#x}")]
    Replay {
        /// Hash of the live state.
        live: u64,
        /// Hash of the state rebuilt from events.
        replayed: u64,
    },
    /// Turn, priority or combat bookkeeping is inconsistent.
    #[error("bookkeeping inconsistency: {0}")]
    Bookkeeping(String),
    /// The counters on a permanent or a player disagree with the counters put on and removed.
    #[error("counter mismatch: {0}")]
    Counters(String),
    /// A resolution or the turn's history says something happened that did not happen so.
    #[error("not what happened: {0}")]
    Happened(String),
}

/// The restriction an enchant keyword sets for a host, without "in a graveyard" for a host on the battlefield; `None`
/// for another keyword.
fn keyword_selector_here(
    keyword: &Keyword,
    on_battlefield: bool,
) -> Option<mtg_cards::refs::Selector> {
    let Keyword::Enchant(selector) = keyword else {
        return None;
    };
    let mut selector = selector.clone();
    if on_battlefield {
        selector.0.retain(|pred| {
            *pred != mtg_cards::refs::Pred::In(mtg_cards::refs::ZoneKind::Graveyard)
        });
    }
    Some(selector)
}

fn zone_error(message: impl Into<String>) -> Violation {
    Violation::Zones(message.into())
}

/// Right after a turn begins no permanent of a player whose turn it is is held back by summoning sickness: each has been
/// under its controller's control since a turn of theirs began (CR 302.6), a teammate's turn apart.
fn check_turn_settled(state: &GameState) -> Result<(), Violation> {
    for &id in state.zone(Zone::Battlefield) {
        let held = controller_of(state, id).filter(|controller| {
            state.is_active(*controller)
                && state
                    .object(id)
                    .and_then(GameObject::permanent)
                    .is_some_and(|permanent| permanent.sick_for(*controller))
        });
        if let Some(controller) = held {
            return Err(Violation::Bookkeeping(format!(
                "{id:?} is still summoning sick as the turn of {controller:?} begins"
            )));
        }
    }
    Ok(())
}

/// Stateless checks on a single state; callable at any decision point.
pub fn check_state(state: &GameState) -> Result<(), Violation> {
    check_zone_index(state)?;
    check_merged(state)?;
    check_companions(state)?;
    check_aura_spells(state)?;
    check_bookkeeping(state)
}

/// An Aura spell on the stack announced what it will enchant as it was cast (CR 303.4a, 601.2c): a face-up spell with an
/// enchant ability, or a bestowed one, carries a target.
fn check_aura_spells(state: &GameState) -> Result<(), Violation> {
    for &id in state.zone(Zone::Stack) {
        let Some(spell) = state.object(id) else {
            continue;
        };
        if spell.kind() == ObjectKind::Ability
            || spell.face_down().is_some()
            || spell.card().is_type(CardType::Instant)
            || spell.card().is_type(CardType::Sorcery)
        {
            continue;
        }
        let enchants = spell.bestowed()
            || keywords_of(state, id)
                .iter()
                .any(|k| matches!(k, Keyword::Enchant(_) | Keyword::EnchantPlayer { .. }));
        if enchants && spell.choices().targets.first().is_none_or(Vec::is_empty) {
            return Err(Violation::Bookkeeping(format!(
                "the Aura spell {id:?} ({}) is on the stack without the target it enchants",
                spell.card().name
            )));
        }
    }
    Ok(())
}

/// A companion (CR 702.139) is no object while it lies outside the game and is revealed once the opening is over; once
/// brought it is an object of its owner's, unless the owner has left the game.
fn check_companions(state: &GameState) -> Result<(), Violation> {
    for player in state.players() {
        let Some(info) = state.companion(player.id()) else {
            continue;
        };
        let object = state.object(info.card);
        let broken = match info.stage {
            CompanionStage::Hidden => {
                state.stage() != Stage::PreGame || object.is_some() || state.has_ceased(info.card)
            }
            CompanionStage::Revealed => object.is_some() || state.has_ceased(info.card),
            CompanionStage::Brought => match object {
                Some(card) => card.owner() != player.id() || card.whole_card().name != info.name,
                None => state.is_alive(player.id()),
            },
        };
        if broken {
            return Err(Violation::Bookkeeping(format!(
                "the companion {} of {:?} is {:?} but {:?} says otherwise",
                info.name,
                player.id(),
                info.stage,
                object.map(GameObject::zone)
            )));
        }
    }
    Ok(())
}

/// A merged permanent (CR 729) is on the battlefield (or phased out, CR 702.26) and made of at least two cards, one of them its own; the other
/// cards are no object of the game while they are part of it, and no card is part of two permanents.
fn check_merged(state: &GameState) -> Result<(), Violation> {
    let mut claimed: BTreeSet<ObjectId> = BTreeSet::new();
    for object in state.objects() {
        let Some(merged) = object.merged() else {
            continue;
        };
        let cards = merged.from_the_top();
        if !object.zone().is_permanent_zone() || cards.len() < 2 {
            return Err(zone_error(format!(
                "{:?} is merged but is {:?} with {} cards",
                object.id(),
                object.zone(),
                cards.len()
            )));
        }
        if !cards.iter().any(|card| card.id() == object.id()) {
            return Err(zone_error(format!(
                "{:?} is merged without its own card",
                object.id()
            )));
        }
        for card in cards.iter().filter(|card| card.id() != object.id()) {
            if state.object(card.id()).is_some() || !claimed.insert(card.id()) {
                return Err(zone_error(format!(
                    "{:?} is part of {:?} and also an object or part of another permanent",
                    card.id(),
                    object.id()
                )));
            }
        }
    }
    Ok(())
}

/// Checks what must hold where the engine has stopped to ask: the player asked is still in the game and only an
/// active player declares attackers (CR 800.4), and a player asked for priority has no triggered ability waiting for
/// the stack, since they go on it before a player would receive priority (CR 117.5, 603.3).
pub fn check_decision(engine: &Engine) -> Result<(), Violation> {
    if let Some(decision) = engine.decision_owned() {
        let state = engine.state();
        if !state.is_alive(decision.player) {
            return Err(Violation::Bookkeeping(format!(
                "{:?} is asked but has left the game",
                decision.player
            )));
        }
        // Under shared team turns each player of the active team chooses their own attacks (CR 805); a rule may give
        // the choice of attackers to another player (CR 508.1a).
        if matches!(decision.kind, DecisionKind::DeclareAttackers(_))
            && (state.active_player().is_none() || !state.is_active(decision.player))
            && mtg_engine::rules::r5081_attack_chooser(state) != Some(decision.player)
        {
            return Err(Violation::Bookkeeping(format!(
                "{:?} is asked for attackers but it is not their turn",
                decision.player
            )));
        }
    }
    let asked_for_priority = engine
        .decision()
        .is_some_and(|d| matches!(d.kind, DecisionKind::Priority(_)));
    if asked_for_priority && !engine.state().pending_triggers().is_empty() {
        return Err(Violation::Bookkeeping(
            "a player has priority while triggered abilities wait for the stack".into(),
        ));
    }
    check_legends(engine)
}

/// At a decision point no creature that state-based actions would destroy is still on the battlefield:
/// zero toughness, lethal damage or a mark from deathtouch, the last two unless it is indestructible; and no
/// continuous effect is listed whose duration has ended, one that lasts until the end of the turn included (CR 514.2).
///
/// A resolution in progress defers state-based actions (CR 704.3) and a finished game stops them, so neither is judged.
pub fn check_settled(state: &GameState) -> Result<(), Violation> {
    if state.stage() != Stage::Turns || state.resolving().is_some() {
        return Ok(());
    }
    for effect in state.effects() {
        let from_an_earlier_turn =
            effect.duration == Duration::UntilEndOfTurn && effect.turn != state.turn().number();
        if from_an_earlier_turn || effect.ended(state) {
            return Err(Violation::Bookkeeping(format!(
                "{:?} is over but still listed",
                effect.id
            )));
        }
    }
    check_counters_settled(state)?;
    check_attachments_settled(state)?;
    check_pairs_settled(state)?;
    for &id in state.zone(Zone::Battlefield) {
        let Some(object) = state.object(id).filter(|o| state.is_alive(o.controller())) else {
            continue;
        };
        let Some(chars) = characteristics(state, id).filter(Characteristics::is_creature) else {
            continue;
        };
        let toughness = i64::from(chars.toughness.unwrap_or(0));
        let (damage, marked) = object
            .permanent()
            .map_or((0, false), |p| (p.damage(), p.deathtouched()));
        // Lethal damage from one source only, where a rule says so (Ogre Enforcer).
        let damage = mtg_engine::r109_combat_damage::r109_lethal_marked(state, id, damage);
        // Lethal damage is measured against power where a rule says so (Zilortha, CR 704.5g); some must be marked.
        let (measure, lethal_at) = if mtg_engine::w17b_statics::r377_lethal_by_power(state, id) {
            ("power", i64::from(chars.power.unwrap_or(0)))
        } else {
            ("toughness", toughness)
        };
        let destroyed = (damage > 0 && i64::from(damage) >= lethal_at) || marked;
        if toughness <= 0 || (destroyed && !is_indestructible(state, id)) {
            return Err(Violation::Bookkeeping(format!(
                "{id:?} should have died: toughness {toughness}, damage {damage} against {measure} {lethal_at}, deathtouch mark {marked}"
            )));
        }
    }
    Ok(())
}

/// At a decision point every pair holds: a permanent that remembers a partner is paired with it (the partner remembers it
/// too), both are creatures on the battlefield under one controller, and nothing is paired with two creatures (CR 702.95e).
fn check_pairs_settled(state: &GameState) -> Result<(), Violation> {
    for &id in state.zone(Zone::Battlefield) {
        let Some(held) = state
            .object(id)
            .and_then(GameObject::permanent)
            .and_then(PermanentState::paired_with)
        else {
            continue;
        };
        let bad = |why: &str| {
            Violation::Bookkeeping(format!("{id:?} is paired with {:?} but {why}", held.id))
        };
        if state.partner_of(id) != Some(held.id) {
            return Err(bad("the partner is no longer paired with it"));
        }
        let creature = |id| characteristics(state, id).is_some_and(|chars| chars.is_creature());
        if !creature(id) || !creature(held.id) {
            return Err(bad("one of them is no creature"));
        }
        if controller_of(state, id) != controller_of(state, held.id) {
            return Err(bad("they have different controllers"));
        }
    }
    Ok(())
}

/// At a decision point every Aura on the battlefield is attached to a permanent it may enchant, an Equipment or Fortification
/// that is attached is attached to a creature or a land, and nothing else is attached (CR 704.5m to 704.5p).
fn check_attachments_settled(state: &GameState) -> Result<(), Violation> {
    for &id in state.zone(Zone::Battlefield) {
        let Some(object) = state.object(id).filter(|o| state.is_alive(o.controller())) else {
            continue;
        };
        // An effect may give the subtype (an enchantment that becomes an Aura, CR 205.1b) or take it away.
        let chars = characteristics(state, id);
        let printed = |name: &str| {
            chars.as_ref().map_or_else(
                || object.card().subtypes.iter().any(|s| s.0 == name),
                |chars| chars.has_subtype(&object.card().subtypes, &Subtype(name.to_owned())),
            )
        };
        let attached = object.permanent().and_then(PermanentState::attached_to);
        let enchanted = state.player_host_of(id);
        let host = state.host_of(id).and_then(|host| state.object(host));
        let bad = |why: &str| Violation::Bookkeeping(format!("{id:?} {why} at a decision point"));
        if object.bestowed() {
            // A bestowed Aura is no creature and is attached to one (CR 702.103b).
            let creature = |id| characteristics(state, id).is_some_and(|chars| chars.is_creature());
            if creature(id) {
                return Err(bad("is a bestowed Aura though it is a creature"));
            }
            if !host.is_some_and(|host| creature(host.id())) {
                return Err(bad("is a bestowed Aura on what is no creature"));
            }
        } else if printed("Aura") {
            if let Some(player) = enchanted {
                let controller = controller_of(state, id).unwrap_or(object.controller());
                for keyword in keywords_of(state, id) {
                    if matches!(keyword, Keyword::EnchantPlayer { opponent: true })
                        && player == controller
                    {
                        return Err(bad(
                            "enchants its own controller though it enchants opponents",
                        ));
                    }
                }
                if !keywords_of(state, id)
                    .iter()
                    .any(|keyword| matches!(keyword, Keyword::EnchantPlayer { .. }))
                {
                    return Err(bad("enchants a player though it may not"));
                }
                continue;
            }
            let Some(host) = host else {
                // An Aura with a clause left to the table has its enchant ability in it and waits for its controller to
                // attach it by hand (`manual.rs`), so it stays unattached.
                if object.card().manual.is_empty() {
                    return Err(bad("is an Aura attached to nothing"));
                }
                continue;
            };
            let controller = controller_of(state, id).unwrap_or(object.controller());
            let scope = Scope::announcing(state, controller, object.reference());
            for keyword in keywords_of(state, id) {
                // An Aura that enchants a card in a graveyard and returned it is judged on the battlefield by the rest of
                // its restriction (`docs/engine.md`, Spells and abilities).
                let judged = keyword_selector_here(keyword, host.zone() == Zone::Battlefield);
                if let Some(selector) = judged
                    && !scope.selects(&selector, host.reference()).unwrap_or(false)
                {
                    return Err(bad("is attached to what it may not enchant"));
                }
            }
        } else if printed("Equipment") || printed("Fortification") {
            if attached.is_none() {
                continue;
            }
            let Some(host) = host else {
                return Err(bad("is attached to a host that left"));
            };
            let is_creature =
                characteristics(state, host.id()).is_some_and(|chars| chars.is_creature());
            let is_land = host.base_types().contains(CardType::Land);
            let fits = if printed("Equipment") {
                is_creature
            } else {
                is_land
            };
            if !fits || host.id() == id {
                return Err(bad("is attached to what it may not be"));
            }
            // An Equipment that is a creature equips nothing unless it has reconfigure (CR 301.5c, 702.151).
            if printed("Equipment")
                && characteristics(state, id).is_some_and(|chars| chars.is_creature())
                && !keywords_of(state, id)
                    .iter()
                    .any(|keyword| matches!(keyword, Keyword::Reconfigure(_)))
            {
                return Err(bad(
                    "is an Equipment attached to a creature though it is one",
                ));
            }
        } else if attached.is_some() || enchanted.is_some() {
            return Err(bad(
                "is attached though it is no Aura, Equipment or Fortification",
            ));
        }
    }
    Ok(())
}

/// Whether the decision is the choice of the legend rule, which comes before the pass of state-based actions it is part of
/// (CR 704.3); `check_legends` judges its cards.
fn asks_for_a_legend(engine: &Engine) -> bool {
    let rule =
        |options: &mtg_engine::choose::CardsOptions| options.text.starts_with("Legend rule:");
    engine.decision().is_some_and(
        |asked| matches!(&asked.kind, DecisionKind::ChooseCards(options) if rule(options)),
    )
}

/// Whether the decision is an owner's order for cards that went to a graveyard together, which comes before the next pass
/// of state-based actions looks at the board (CR 404.3, 704.3).
fn asks_for_a_graveyard_order(engine: &Engine) -> bool {
    engine.decision().is_some_and(|asked| {
        matches!(&asked.kind, DecisionKind::OrderCards(options)
            if options.text.starts_with("Put these cards into your graveyard in any order"))
    })
}

/// At a decision point no player controls two legendary permanents with one name (CR 704.5j), unless the engine is asking that
/// player which to keep: then the question names exactly those permanents and asks for one. State-based actions wait while an announcement is under way.
fn check_legends(engine: &Engine) -> Result<(), Violation> {
    let state = engine.state();
    if state.stage() != Stage::Turns || state.resolving().is_some() || engine.announcing() {
        return Ok(());
    }
    let mut groups: BTreeMap<(PlayerId, String), Vec<ObjectId>> = BTreeMap::new();
    for &id in state.zone(Zone::Battlefield) {
        let Some(object) = state.object(id) else {
            continue;
        };
        let controller = controller_of(state, id).unwrap_or(object.controller());
        // Legendary as the layers leave it: an effect can take the supertype away (CR 613.1d).
        if mtg_engine::characteristics::has_supertype(state, id, Supertype::Legendary)
            && state.is_alive(controller)
            && !mtg_engine::rules::no_legend_rule(state, controller)
            && !mtg_engine::rules::no_legend_rule_for(state, id)
        {
            groups
                .entry((
                    controller,
                    state
                        .name_of(id)
                        .unwrap_or_else(|| object.card().name.clone()),
                ))
                .or_default()
                .push(id);
        }
    }
    groups.retain(|_, ids| ids.len() > 1);
    for ids in groups.values_mut() {
        ids.sort_unstable();
    }
    if groups.is_empty() {
        return Ok(());
    }
    let asked = match engine.decision_owned() {
        Some(Decision {
            player,
            kind: DecisionKind::ChooseCards(options),
        }) if options.min == 1 && options.max == 1 => {
            let mut from = options.from.clone();
            from.sort_unstable();
            groups
                .iter()
                .any(|((owner, _), ids)| owner == player && *ids == from)
        }
        _ => false,
    };
    if asked {
        Ok(())
    } else {
        Err(Violation::Bookkeeping(format!(
            "a player controls two legendary permanents of one name at a decision that is not the legend rule: {groups:?}"
        )))
    }
}

/// At a decision point no permanent holds both a +1/+1 and a -1/-1 counter (CR 704.5q) and no player in the game holds ten
/// poison counters (CR 704.5c) or lethal commander damage (CR 704.6c): state-based actions took them off, or the player
/// out, unless the player can't lose the game (CR 104.3).
fn check_counters_settled(state: &GameState) -> Result<(), Violation> {
    for &id in state.zone(Zone::Battlefield) {
        let held = |kind: &CounterKind| {
            state
                .object(id)
                .and_then(|o| o.permanent())
                .map_or(0, |p| p.counters_of(kind))
        };
        if held(&CounterKind::PlusOnePlusOne) > 0 && held(&CounterKind::MinusOneMinusOne) > 0 {
            return Err(Violation::Counters(format!(
                "{id:?} holds +1/+1 and -1/-1 counters at a decision point"
            )));
        }
        // A planeswalker with no loyalty went to its owner's graveyard (CR 704.5i), unless a rule keeps its controller's.
        let walker = state.object(id).filter(|object| {
            // Printed as one but turned into a land, it is no planeswalker while that lasts.
            mtg_engine::characteristics(state, id)
                .is_some_and(|chars| chars.types.contains(CardType::Planeswalker))
                && state.is_alive(object.controller())
                && !mtg_engine::characteristics::controller_of(state, id)
                    .is_some_and(|c| mtg_engine::rules::r6500_zero_loyalty_stays(state, c))
        });
        if walker.is_some() && held(&CounterKind::Loyalty) == 0 {
            return Err(Violation::Counters(format!(
                "{id:?} is a planeswalker with no loyalty at a decision point"
            )));
        }
    }
    // A Spirit loses no more on its own (`mtg_engine::spirits`).
    let can_lose = |p: &&Player| p.is_in_game() && !p.is_spirit() && !w17b_cant_lose(state, p.id());
    for player in state.players().iter().filter(can_lose) {
        if player.counters_of(&CounterKind::Poison) >= state.ruleset().poison_threshold() {
            return Err(Violation::Counters(format!(
                "{:?} holds {} poison counters and is still in the game",
                player.id(),
                player.counters_of(&CounterKind::Poison)
            )));
        }
        // A boss's side never loses to commander damage (`mtg_engine::spotlight`).
        if let Some(lethal) = state.ruleset().commander_damage()
            && !mtg_engine::spotlight::is_boss_side(state, player.id())
            && let Some(commander) = state
                .commanders()
                .find(|id| state.commander_damage(*id, player.id()) >= lethal)
        {
            return Err(Violation::Damage(format!(
                "{:?} has taken {lethal} or more from {commander:?} and is still in the game",
                player.id()
            )));
        }
    }
    Ok(())
}

fn check_zone_index(state: &GameState) -> Result<(), Violation> {
    let mut seen: BTreeSet<ObjectId> = BTreeSet::new();
    for zone in Zones::all_zones(state.players().len()) {
        for &id in state.zone(zone) {
            let object = state
                .object(id)
                .ok_or_else(|| zone_error(format!("{zone:?} lists unknown {id:?}")))?;
            if object.zone() != zone {
                return Err(zone_error(format!(
                    "{id:?} is listed in {zone:?} but records {:?}",
                    object.zone()
                )));
            }
            if !seen.insert(id) {
                return Err(zone_error(format!("{id:?} is in more than one zone")));
            }
            let owned_zone = match zone {
                Zone::Library(p) | Zone::Hand(p) | Zone::Graveyard(p) | Zone::Command(p) => Some(p),
                _ => None,
            };
            if owned_zone.is_some_and(|p| p != object.owner()) {
                return Err(zone_error(format!(
                    "{id:?} is in {zone:?} but owned by {:?}",
                    object.owner()
                )));
            }
            if object.permanent().is_some() != zone.is_permanent_zone() {
                return Err(zone_error(format!(
                    "{id:?} permanent state does not match {zone:?}"
                )));
            }
            let phasing = object.permanent().and_then(PermanentState::phasing);
            if phasing.is_some() != (zone == Zone::PhasedOut) {
                return Err(zone_error(format!(
                    "{id:?} phasing does not match {zone:?}"
                )));
            }
            // What phased out with its host phases in with it, so the host is still phased out (CR 702.26g).
            if let (Some(phasing), Some(host)) = (
                phasing,
                object.permanent().and_then(PermanentState::attached_to),
            ) && phasing.indirect
                && state
                    .object(host.id)
                    .is_some_and(|h| h.counter() == host.counter && h.zone() != Zone::PhasedOut)
            {
                return Err(zone_error(format!(
                    "{id:?} phased out with a host that is phased in"
                )));
            }
        }
    }
    if seen.len() != state.object_count() {
        return Err(zone_error(format!(
            "{} objects exist but {} are in a zone",
            state.object_count(),
            seen.len()
        )));
    }
    Ok(())
}

/// Every attacker and blocker is on the battlefield, no one attacks a player who is out, and what an attacker attacks is a
/// planeswalker in play, or nothing once the planeswalker has left (CR 506.4c), when no one may block it.
fn check_attackers(state: &GameState) -> Result<(), Violation> {
    let book = |message: String| Violation::Bookkeeping(message);
    let on_battlefield = |id: ObjectId| {
        state
            .object(id)
            .is_some_and(|o| o.zone() == Zone::Battlefield)
    };
    for attacker in state.combat().attackers() {
        if !on_battlefield(attacker.object()) {
            return Err(book(format!(
                "attacker {:?} left the battlefield",
                attacker.object()
            )));
        }
        if let Some(missing) = attacker.blockers().iter().find(|b| !on_battlefield(**b)) {
            return Err(book(format!("blocker {missing:?} left the battlefield")));
        }
        match attacker.target() {
            AttackTarget::Player(p) if !state.is_alive(p) && !attacker.attacks_nothing() => {
                return Err(book(format!("attacking eliminated {p:?}")));
            }
            AttackTarget::Planeswalker(o) if !on_battlefield(o) && !attacker.attacks_nothing() => {
                return Err(book(format!("attacking missing planeswalker {o:?}")));
            }
            AttackTarget::Planeswalker(_)
                if attacker.attacks_nothing()
                    && state.players().len() > 2
                    && attacker.defender(state).is_some() =>
            {
                return Err(book(format!(
                    "{:?} attacks nothing but has a defending player",
                    attacker.object()
                )));
            }
            _ => {}
        }
    }
    Ok(())
}

fn check_bookkeeping(state: &GameState) -> Result<(), Violation> {
    let book = |message: String| Violation::Bookkeeping(message);
    if let Some(pair) = state
        .effects()
        .windows(2)
        .find(|pair| pair[0].id >= pair[1].id || pair[0].timestamp >= pair[1].timestamp)
    {
        return Err(book(format!(
            "effects {:?} and {:?} are not in the order of their ids and timestamps",
            pair[0].id, pair[1].id
        )));
    }
    let seats = state.players().len();
    if state.turn().active().index() >= seats {
        return Err(book("active player does not exist".into()));
    }
    if let Some(priority) = state.priority()
        && !state.is_alive(priority.holder())
        && state.stage() != Stage::Finished
    {
        return Err(book(format!(
            "{:?} holds priority but is out",
            priority.holder()
        )));
    }
    check_attackers(state)?;
    if let Some(stale) = state.stale_ids().into_iter().next() {
        return Err(book(stale));
    }
    if state.stage() != Stage::Finished
        && let Some(out) = state.objects().find(|o| !state.is_alive(o.owner()))
    {
        return Err(book(format!(
            "{:?} still exists after its owner left",
            out.id()
        )));
    }
    if state.stage() != Stage::Finished {
        for waiting in state.pending_triggers() {
            let t = waiting.trigger();
            // A token that ceased to exist as a state-based action (a copy of a legendary permanent spell) leaves the
            // triggers it caused waiting, and they read its last known information (CR 603.10a).
            let gone = state.object(t.source.id).is_none()
                && !matches!(t.snapshot.zone, Zone::Battlefield | Zone::Stack);
            if !state.is_alive(t.controller) || gone {
                return Err(book(format!(
                    "a triggered ability of {:?} waits for the stack but its controller or source has left the game",
                    t.source
                )));
            }
        }
    }
    if let Some(resolving) = state.resolving() {
        let id = resolving.object();
        // A spell may move itself off the stack as it resolves ("Exile Ill-Gotten Gains") and resolve on from there.
        let moved_itself = state.object(id).is_some_and(|o| {
            o.kind() != ObjectKind::Ability && !matches!(o.zone(), Zone::Stack | Zone::Battlefield)
        });
        let at = state.stack().iter().position(|object| *object == id);
        if at.is_none() && !moved_itself {
            return Err(book(format!("{id:?} is resolving but is not on the stack")));
        }
        // What its resolution put on the stack (a copy, a spell cast during it) lies above it until it ends.
        let above_it = at.map_or(&[][..], |at| &state.stack()[at + 1..]);
        for above in above_it {
            let put_by_it = state
                .object(*above)
                .is_some_and(|o| o.kind() == ObjectKind::Card || o.copied_from().is_some());
            if !put_by_it {
                return Err(book(format!(
                    "{id:?} is resolving but {above:?} above it was not put there by it"
                )));
            }
        }
    }
    for object in state.objects() {
        if object.kind() == ObjectKind::Ability && object.zone() != Zone::Stack {
            return Err(book(format!(
                "ability {:?} is outside the stack",
                object.id()
            )));
        }
        // A spell that moved itself off the stack reads its choices until its resolution ends.
        let resolving_on = object.zone() != Zone::Battlefield
            && state.resolving().is_some_and(|r| r.object() == object.id());
        if object.zone() != Zone::Stack && !resolving_on && !object.choices().is_empty() {
            return Err(book(format!(
                "{:?} keeps what was announced for it after leaving the stack",
                object.id()
            )));
        }
    }
    Ok(())
}

/// Restricted mana spent whose purpose the next events tell: a mana ability activated right after, or the spell under it.
#[derive(Debug, Clone)]
struct UnsettledSpend {
    player: PlayerId,
    units: Vec<Restricted>,
    /// The spell on top of the stack as the mana was spent, and what paying for it is.
    spell: Option<(Spend, String)>,
}

/// Follows a game event by event on a shadow copy and cross-checks it against the live engine.
#[derive(Debug)]
pub struct InvariantChecker {
    setup: GameSetup,
    shadow: GameState,
    expected_objects: usize,
    /// The initiative's object, while it is in the game.
    w15a_initiative: Option<mtg_core::ids::ObjectId>,
    /// The object that stands for the monarch's title.
    ce7_monarch: Option<mtg_core::ids::ObjectId>,
    expected_life: Vec<i32>,
    expected_pool: Vec<[i64; 6]>,
    /// The restricted mana each pool holds, by the history of what was added and spent.
    expected_restricted: Vec<Vec<Restricted>>,
    /// The mana without a restriction that outlasts the step, by the history of what was added and spent.
    expected_kept: Vec<Vec<(ManaType, ManaLasts)>>,
    /// Restricted mana just spent, checked once the log shows what it paid for.
    unsettled_spend: Option<UnsettledSpend>,
    expected_damage: BTreeMap<ObjectId, u32>,
    /// Whether the object the current damage event hits was a creature as the damage was dealt (CR 120.3e).
    damaged_creature: bool,
    expected_object_counters: BTreeMap<ObjectId, BTreeMap<CounterKind, i64>>,
    expected_player_counters: BTreeMap<PlayerId, BTreeMap<CounterKind, i64>>,
    expected_attached: BTreeMap<ObjectId, ObjectRef>,
    /// The player each Aura that enchants one is attached to, as the events say.
    expected_enchanted: BTreeMap<ObjectId, PlayerId>,
    /// What the table was shown or told by hand, checked against the state.
    shown: ShownByHand,
    /// What happened since the last step of a resolution, checked against what the step says.
    happened: Happened,
    loyalty_turns: BTreeMap<ObjectRef, (u32, u32)>,
    zones_seen: BTreeMap<ObjectId, (Zone, u32)>,
    events_seen: usize,
    full_every: usize,
    since_full: usize,
    /// The engine is asking about events it has not applied: what state-based actions would do is still to come.
    replacing: bool,
    /// A cast, activation or attack is being announced, or the legend rule or the order of a graveyard is asked: the state-based actions are still to come.
    announcing: bool,
}

impl InvariantChecker {
    /// Starts from the initial state of `setup`.
    pub fn new(setup: &GameSetup) -> Result<Self, Violation> {
        let shadow = GameState::from_setup(setup).map_err(|e| Violation::Fold(e.to_string()))?;
        Ok(Self::from_shadow(setup, shadow))
    }

    /// Starts from `shadow`, a state of the game `setup` began, with every expectation read from it.
    fn from_shadow(setup: &GameSetup, shadow: GameState) -> Self {
        let expected_damage = shadow
            .objects()
            .filter_map(|o| Some((o.id(), o.permanent()?.damage())))
            .filter(|(_, damage)| *damage > 0)
            .collect();
        let expected_object_counters = shadow
            .objects()
            .filter_map(|o| {
                let held: BTreeMap<CounterKind, i64> = o
                    .permanent()?
                    .counters()
                    .map(|(kind, count)| (kind.clone(), i64::from(count)))
                    .collect();
                (!held.is_empty()).then_some((o.id(), held))
            })
            .collect();
        let expected_player_counters = shadow
            .players()
            .iter()
            .map(|p| {
                let held: BTreeMap<CounterKind, i64> = p
                    .counters()
                    .map(|(kind, count)| (kind.clone(), i64::from(count)))
                    .collect();
                (p.id(), held)
            })
            .filter(|(_, held)| !held.is_empty())
            .collect();
        let expected_attached = shadow
            .objects()
            .filter_map(|o| Some((o.id(), o.permanent()?.attached_to()?)))
            .collect();
        let expected_enchanted = shadow
            .objects()
            .filter_map(|o| Some((o.id(), o.permanent()?.attached_player()?)))
            .collect();
        InvariantChecker {
            setup: setup.clone(),
            expected_attached,
            expected_enchanted,
            expected_objects: shadow.object_count(),
            w15a_initiative: None,
            ce7_monarch: None,
            expected_life: shadow.players().iter().map(Player::life).collect(),
            expected_pool: vec![[0; 6]; shadow.players().len()],
            expected_restricted: vec![Vec::new(); shadow.players().len()],
            expected_kept: vec![Vec::new(); shadow.players().len()],
            unsettled_spend: None,
            expected_damage,
            damaged_creature: false,
            expected_object_counters,
            expected_player_counters,
            loyalty_turns: BTreeMap::new(),
            zones_seen: BTreeMap::new(),
            happened: Happened::default(),
            shown: ShownByHand::default(),
            shadow,
            events_seen: 0,
            full_every: 1,
            replacing: false,
            announcing: false,
            since_full: 0,
        }
    }

    /// [`observe`](Self::observe) for a live engine, with the checks that depend on the decision it stands at.
    pub fn observe_engine(&mut self, engine: &Engine) -> Result<(), Violation> {
        self.replacing = engine.replacing();
        self.announcing =
            engine.announcing() || asks_for_a_legend(engine) || asks_for_a_graveyard_order(engine);
        self.observe(engine.state(), engine.events())?;
        if self.replacing {
            return Ok(());
        }
        check_decision(engine)
    }

    /// Runs the whole-state checks only every `n` calls to [`observe`](Self::observe); per-event checks always run.
    #[must_use]
    pub fn with_full_check_every(mut self, n: usize) -> Self {
        self.full_every = n.max(1);
        self
    }

    /// Consumes every event of `log` not yet seen, then (on schedule) runs the whole-state checks against `live`.
    pub fn observe(&mut self, live: &GameState, log: &[Event]) -> Result<(), Violation> {
        for event in log.get(self.events_seen..).unwrap_or_default() {
            self.shown.before(&self.shadow, event);
            self.observe_event(event)?;
            self.events_seen += 1;
        }
        self.settle_spend(None)?;
        self.since_full += 1;
        if self.since_full < self.full_every {
            return Ok(());
        }
        self.full_check(live)
    }

    /// Runs the whole-state checks now: zone index, bookkeeping, damage totals and live-vs-shadow hash.
    pub fn full_check(&mut self, live: &GameState) -> Result<(), Violation> {
        self.since_full = 0;
        check_state(live)?;
        self.shown.check(live)?;
        if !self.replacing && !self.announcing {
            check_settled(live)?;
        }
        let (live_hash, shadow_hash) = (live.state_hash(), self.shadow.state_hash());
        if live_hash != shadow_hash {
            return Err(Violation::Replay {
                live: live_hash,
                replayed: shadow_hash,
            });
        }
        self.check_zone_changes()?;
        self.check_damage_totals()?;
        self.check_counter_totals()?;
        self.check_attached_totals()
    }

    /// What every permanent is attached to must equal what the attach and unattach events say, and an object that left the
    /// battlefield keeps nothing (CR 400.7).
    fn check_attached_totals(&self) -> Result<(), Violation> {
        for object in self.shadow.objects() {
            let held = object.permanent().and_then(PermanentState::attached_to);
            if held != self.expected_attached.get(&object.id()).copied() {
                return Err(Violation::Bookkeeping(format!(
                    "{:?} is attached to {held:?} but the events say {:?}",
                    object.id(),
                    self.expected_attached.get(&object.id())
                )));
            }
            let enchanting = object.permanent().and_then(PermanentState::attached_player);
            if enchanting != self.expected_enchanted.get(&object.id()).copied() {
                return Err(Violation::Bookkeeping(format!(
                    "{:?} enchants {enchanting:?} but the events say {:?}",
                    object.id(),
                    self.expected_enchanted.get(&object.id())
                )));
            }
        }
        Ok(())
    }

    /// An object that is in another zone than when last seen has a higher zone-change counter, and no counter ever falls (CR 400.7).
    fn check_zone_changes(&mut self) -> Result<(), Violation> {
        for object in self.shadow.objects() {
            let now = (object.zone(), object.counter());
            if let Some(&(zone, counter)) = self.zones_seen.get(&object.id()) {
                // Phasing in or out is no change of zone (CR 702.26): the permanent stays the same object.
                let same_place =
                    now.0 == zone || (now.0.is_permanent_zone() && zone.is_permanent_zone());
                let moved_without_counting = now.1 == counter && !same_place;
                if now.1 < counter || moved_without_counting {
                    return Err(zone_error(format!(
                        "{:?} was in {zone:?} at counter {counter} and is in {:?} at counter {}",
                        object.id(),
                        now.0,
                        now.1
                    )));
                }
            }
            self.zones_seen.insert(object.id(), now);
        }
        Ok(())
    }

    /// Replays the whole log from the setup and compares it with `live`.
    pub fn check_full_replay(&self, live: &GameState, log: &[Event]) -> Result<(), Violation> {
        let replayed = replay(&self.setup, log).map_err(|e| Violation::Fold(e.to_string()))?;
        if replayed.state_hash() == live.state_hash() {
            Ok(())
        } else {
            Err(Violation::Replay {
                live: live.state_hash(),
                replayed: replayed.state_hash(),
            })
        }
    }

    /// The objects of the command zone: a dungeon entered or completed, and a new holder of the initiative, who gets a
    /// new object while the old one, if still in the game, leaves it.
    fn w15a_initiative_count(&mut self, event: &Event) {
        self.expected_objects = w11d_dungeon_count(self.expected_objects, event);
        match event {
            Event::ObjectLeftGame { object } if self.ce7_monarch == Some(*object) => {
                self.ce7_monarch = None;
            }
            Event::MonarchChanged { object, .. } => {
                self.expected_objects -= usize::from(self.ce7_monarch.is_some());
                self.expected_objects += usize::from(object.is_some());
                self.ce7_monarch = *object;
            }
            Event::SpeedChanged {
                object: Some(_), ..
            }
            | Event::RadiationBegan { .. } => self.expected_objects += 1,
            Event::ObjectLeftGame { object } if self.w15a_initiative == Some(*object) => {
                self.w15a_initiative = None;
            }
            Event::InitiativeTaken { object, .. } if self.w15a_initiative != Some(*object) => {
                if self.w15a_initiative.replace(*object).is_some() {
                    self.expected_objects -= 1;
                }
                self.expected_objects += 1;
            }
            _ => {}
        }
    }

    #[allow(clippy::too_many_lines)]
    fn observe_event(&mut self, event: &Event) -> Result<(), Violation> {
        // A restart starts the game over (CR 727): every expectation is read from the new game again.
        if matches!(event, Event::GameRestarted { .. }) {
            apply_event(&mut self.shadow, event)
                .map_err(|e| Violation::Fold(format!("{event:?}: {e}")))?;
            let fresh = Self::from_shadow(&self.setup, self.shadow.clone());
            *self = InvariantChecker {
                events_seen: self.events_seen,
                full_every: self.full_every,
                replacing: self.replacing,
                announcing: self.announcing,
                ..fresh
            };
            return Ok(());
        }
        // An ability ceases to exist when its resolution ends, and the fold removes it, so look first.
        let ability_ends = matches!(event, Event::ResolutionEnded { object, .. }
            if self.shadow.object(*object).is_some_and(|o| o.kind() == ObjectKind::Ability));
        // A token ceases to exist the moment it is anywhere but the battlefield (CR 111.7), and the fold removes it.
        let is_token = |id: &ObjectId| {
            self.shadow
                .object(*id)
                .is_some_and(|o| o.kind() == ObjectKind::Token)
        };
        let token_ends = match event {
            Event::ZoneChanged { object, to, .. } => *to != Zone::Battlefield && is_token(object),
            Event::CreatureDied { object, .. } => is_token(object),
            _ => false,
        };
        // A copy of a spell ceases to exist as it resolves or ends, unless it becomes a permanent (CR 707.10).
        let copy_on_its_way = match event {
            Event::SpellResolved { object } | Event::ResolutionEnded { object, .. } => self
                .shadow
                .object(*object)
                .filter(|o| o.is_spell_copy())
                .map(mtg_engine::object::GameObject::id),
            _ => None,
        };
        // The cards of a merged permanent become objects of their own as it leaves the battlefield (CR 729.3).
        let restored = match event {
            Event::ZoneChanged {
                object,
                from: Zone::Battlefield | Zone::PhasedOut,
                ..
            }
            | Event::CreatureDied { object, .. } => self
                .shadow
                .object(*object)
                .and_then(GameObject::merged)
                .map_or(0, |merged| {
                    merged
                        .from_the_top()
                        .iter()
                        .filter(|card| card.id() != *object && !card.is_token())
                        .count()
                }),
            _ => 0,
        };
        // The next turn goes to the latest extra turn added, else to the next player in turn order after the seat of the
        // regular turn, who may have left (CR 500.7, 800.4).
        if let Event::TurnBegan {
            number,
            active,
            extra,
        } = event
            && self.shadow.turn().number() > 0
        {
            let regular = self.shadow.turn().regular();
            let expected = if *extra {
                self.shadow.extra_turns().last().map(|turn| turn.player)
            } else {
                self.next_turn_taker(regular)
            };
            if expected != Some(*active) || *number != self.shadow.turn().number() + 1 {
                return Err(Violation::Bookkeeping(format!(
                    "turn {number} goes to {active:?}, not to {expected:?} (extra turn: {extra}) after {regular:?}"
                )));
            }
        }
        // The results of damage follow what the permanent was as it was dealt, before the fold takes loyalty away (CR 120.3).
        self.damaged_creature = match event {
            Event::DamageDealt {
                target: DamageTarget::Object(o),
                ..
            } => characteristics(&self.shadow, *o).is_some_and(|chars| chars.is_creature()),
            _ => false,
        };
        self.happened
            .before(&self.shadow, event)
            .map_err(Violation::Happened)?;
        apply_event(&mut self.shadow, event)
            .map_err(|e| Violation::Fold(format!("{event:?}: {e}")))?;
        self.happened
            .after(&self.shadow, event)
            .map_err(Violation::Happened)?;
        if matches!(event, Event::TurnBegan { .. }) {
            check_turn_settled(&self.shadow)?;
        }
        self.account(event)?;
        let touched = event.touched_objects();
        if matches!(
            event,
            Event::ObjectLeftGame { .. }
                | Event::CopyCeased { .. }
                | Event::R6051EmblemEnded { .. }
        ) || ability_ends
            || token_ends
        {
            self.expected_objects -= 1;
        }
        if matches!(
            event,
            Event::TokenCreated(_)
                | Event::CardConjured(_)
                | Event::EmblemCreated(_)
                | Event::BecameSpirit { .. }
                | Event::PhaseBegan { .. }
                | Event::SchemeSetInMotion { .. }
                | Event::CompanionBrought { .. }
        ) {
            self.expected_objects += 1;
        }
        self.w15a_initiative_count(event);
        // The spell's card is part of the permanent, no object of its own.
        if matches!(event, Event::Mutated { .. } | Event::Melded(_)) {
            self.expected_objects -= 1;
        }
        self.expected_objects += restored;
        if matches!(
            event,
            Event::AbilityPutOnStack(_)
                | Event::SpellCopied(_)
                | Event::CardCopied(_)
                | Event::AbilityCopied(_)
        ) {
            self.expected_objects += 1;
        }
        if copy_on_its_way.is_some_and(|id| self.shadow.has_ceased(id)) {
            self.expected_objects -= 1;
        }
        if !touched.is_empty() {
            self.check_conservation()?;
            for id in touched {
                self.check_touched(id, event)?;
            }
        }
        Ok(())
    }

    fn check_conservation(&self) -> Result<(), Violation> {
        let actual = self.shadow.object_count();
        let in_zones: usize = Zones::all_zones(self.shadow.players().len())
            .map(|z| self.shadow.zone(z).len())
            .sum();
        if actual != self.expected_objects || in_zones != actual {
            return Err(Violation::Conservation {
                expected: self.expected_objects,
                actual: actual.min(in_zones),
            });
        }
        Ok(())
    }

    fn check_touched(&self, id: ObjectId, event: &Event) -> Result<(), Violation> {
        match self.shadow.object(id) {
            None if matches!(event, Event::ObjectLeftGame { .. }) || self.shadow.has_ceased(id) => {
                Ok(())
            }
            None => Err(zone_error(format!("{id:?} vanished after {event:?}"))),
            Some(object) => {
                let listed = self
                    .shadow
                    .zone(object.zone())
                    .iter()
                    .filter(|o| **o == id)
                    .count();
                if listed == 1 {
                    Ok(())
                } else {
                    Err(zone_error(format!(
                        "{id:?} is listed {listed} times in {:?} after {event:?}",
                        object.zone()
                    )))
                }
            }
        }
    }

    /// Updates the independent accumulators from the event and compares them to the shadow state.
    // One arm for each kind of event the histories follow.
    #[allow(clippy::too_many_lines)]
    fn account(&mut self, event: &Event) -> Result<(), Violation> {
        self.settle_spend(Some(event))?;
        match event {
            Event::ManaAdded {
                player,
                mana,
                only,
                lasts,
                ..
            } => {
                self.adjust_pool(*player, *mana, 1)?;
                if !only.is_empty() {
                    self.held_restricted(*player)?.push(Restricted {
                        mana: *mana,
                        only: only.clone(),
                        lasts: *lasts,
                    });
                } else if *lasts != ManaLasts::Step {
                    self.held_kept(*player)?.push((*mana, *lasts));
                }
                self.check_pool(*player)
            }
            Event::ManaSpent {
                player,
                mana,
                restricted,
            } => {
                for m in mana {
                    self.adjust_pool(*player, *m, -1)?;
                }
                if !restricted.is_empty() {
                    self.unsettled_spend = Some(UnsettledSpend {
                        player: *player,
                        units: restricted.clone(),
                        spell: self.spell_paid_for(),
                    });
                }
                for unit in restricted {
                    let held = self.held_restricted(*player)?;
                    let Some(at) = held.iter().position(|h| h == unit) else {
                        return Err(Violation::Mana(format!(
                            "{player:?} spent {:?} mana restricted to something they did not hold",
                            unit.mana
                        )));
                    };
                    held.remove(at);
                }
                self.spend_kept(*player)?;
                self.check_pool(*player)
            }
            Event::ManaPoolEmptied { player, .. } => {
                self.empty_pool(event)?;
                self.check_pool(*player)
            }
            Event::DamageDealt {
                source,
                target,
                amount,
                form,
                toxic,
                ..
            } => match target {
                DamageTarget::Player(p) => self.damage_player(*source, *p, *amount, *form, *toxic),
                DamageTarget::Object(o) => self.damage_object(*o, *amount, *form),
            },
            Event::AbilityActivated {
                player,
                source,
                ability,
                origin,
            } => self.check_loyalty_activation(*player, *source, *ability, *origin),
            Event::LifePaid {
                player,
                amount,
                beyond,
            } => self.lose_life(*player, amount.saturating_add(*beyond), "life paid"),
            Event::LifeLost { player, amount } => self.life_lost(*player, *amount),
            Event::LifeGained { player, amount } => {
                self.change_life(*player, i64::from(*amount), "life gained")
            }
            Event::SpiritRevived { player, life } => self.revived(*player, *life),
            Event::DamageCleared => {
                self.expected_damage.clear();
                Ok(())
            }
            // A permanent that regenerates loses its damage.
            Event::Regenerated { object, .. } | Event::DamageRemoved { object } => {
                self.expected_damage.remove(object);
                Ok(())
            }
            // An object that leaves the battlefield is another object when it comes back (CR 400.7), with no damage.
            // A phased-out permanent is on the battlefield too, so one moved by hand loses everything the same way.
            Event::ZoneChanged {
                object,
                from: Zone::Battlefield | Zone::PhasedOut,
                ..
            }
            | Event::CreatureDied { object, .. } => {
                self.expected_damage.remove(object);
                // Nor does it come back attached to anything.
                self.expected_attached.remove(object);
                self.expected_enchanted.remove(object);
                self.move_counters_along(*object);
                Ok(())
            }
            Event::ZoneChanged { object, .. }
            | Event::LandPlayed { object, .. }
            | Event::SpellCast { object, .. } => {
                self.move_counters_along(*object);
                Ok(())
            }
            Event::CountersChanged(changed) => self.adjust_counters(changed),
            Event::Attached { .. } | Event::AttachedToPlayer { .. } | Event::Unattached { .. } => {
                self.account_attachment(event)
            }
            _ => Ok(()),
        }
    }

    /// What an attach, an attach to a player and an unattach leave every attachment attached to.
    /// The player who takes the regular turn after the one of `regular`: the next player in turn order whose turns are
    /// not skipped (CR 614.10), or the next player when every turn is skipped.
    fn next_turn_taker(&self, regular: PlayerId) -> Option<PlayerId> {
        let first = self.shadow.next_turn_seat(regular)?;
        let mut next = first;
        for _ in 0..self.shadow.players().len() {
            if !mtg_engine::prohibit::skips_turn(&self.shadow, next) {
                return Some(next);
            }
            next = self.shadow.next_turn_seat(next)?;
        }
        Some(first)
    }

    fn account_attachment(&mut self, event: &Event) -> Result<(), Violation> {
        match event {
            Event::Attached { object, to } => {
                let host = self
                    .shadow
                    .object(*to)
                    .map(mtg_engine::object::GameObject::reference)
                    .ok_or_else(|| zone_error(format!("{object:?} attached to missing {to:?}")))?;
                self.expected_attached.insert(*object, host);
                self.expected_enchanted.remove(object);
            }
            Event::AttachedToPlayer { object, player } => {
                self.expected_attached.remove(object);
                self.expected_enchanted.insert(*object, *player);
            }
            Event::Unattached { object } => {
                self.expected_attached.remove(object);
                self.expected_enchanted.remove(object);
            }
            _ => {}
        }
        Ok(())
    }

    /// Counters stay with the object that held them, so one that changed zones holds none (CR 400.7), unless its card
    /// prints that they remain as it moves to the zone it is now in (CR 122.2, the engine's own predicate).
    fn move_counters_along(&mut self, object: ObjectId) {
        let kept = self
            .shadow
            .object(object)
            .is_some_and(|moved| w17b_keeps_counters(moved, moved.zone()));
        if !kept {
            self.expected_object_counters.remove(&object);
        }
    }

    /// Damage to a player is life lost, or with infect poison counters instead; toxic gives poison counters on top.
    fn damage_player(
        &mut self,
        source: ObjectId,
        player: PlayerId,
        amount: u32,
        form: DamageForm,
        toxic: u32,
    ) -> Result<(), Violation> {
        let poison = match form {
            DamageForm::Infect => amount.saturating_add(toxic),
            DamageForm::NoLifeLoss | DamageForm::CountersApart => toxic,
            _ => {
                // A life floor cuts the life lost, not the damage (CR 614.1).
                let before = self.expected_life.get(player.index()).copied().unwrap_or(0);
                let wanted = i32::try_from(form.life_lost(amount)).unwrap_or(i32::MAX);
                let lost = match mtg_engine::rules::damage_life_floor(&self.shadow, player, before)
                {
                    Some(floor) => wanted.min(before.saturating_sub(floor)),
                    _ => wanted,
                };
                let lost = mtg_engine::spotlight::graced_damage(
                    &self.shadow,
                    source,
                    player,
                    lost,
                    before,
                );
                self.lose_life(player, u32::try_from(lost).unwrap_or(0), "damage")?;
                toxic
            }
        };
        if poison == 0 {
            return Ok(());
        }
        self.adjust_counters(&CountersChanged {
            on: Target::Player(player),
            counter: CounterKind::Poison,
            delta: i32::try_from(poison).unwrap_or(i32::MAX),
        })
    }

    /// Damage to a permanent is marked on a creature (CR 120.3e) and removes that many loyalty counters from a
    /// planeswalker, no more than it holds (CR 120.3c); one that is both takes both.
    fn damage_object(
        &mut self,
        object: ObjectId,
        amount: u32,
        form: DamageForm,
    ) -> Result<(), Violation> {
        // An effect may have made it something else (Sarkhan, the Dragonspeaker as a Dragon).
        let now = mtg_engine::characteristics::characteristics(&self.shadow, object);
        let printed = self.shadow.object(object).map(|held| {
            [CardType::Creature, CardType::Planeswalker, CardType::Battle]
                .into_iter()
                .filter(|ty| held.base_types().contains(*ty))
                .filter(|ty| now.as_ref().is_none_or(|now| now.types.contains(*ty)))
                .collect::<mtg_core::card::CardTypes>()
        });
        // Damage to a planeswalker or a battle takes loyalty or defense counters, not marked damage (CR 120.3c, 120.3h).
        let battle = printed.is_some_and(|types| types.contains(CardType::Battle));
        let walker = battle || printed.is_some_and(|types| types.contains(CardType::Planeswalker));
        // A planeswalker that an effect made a creature ("becomes a 5/5 creature") has damage marked too (CR 120.3e).
        let creature = printed.is_some_and(|types| types.contains(CardType::Creature))
            || self.damaged_creature;
        let counter = if battle {
            CounterKind::defense()
        } else {
            CounterKind::Loyalty
        };
        if (!walker || creature) && form.makes_counters() {
            // Wither and infect: -1/-1 counters instead of damage marked (CR 120.3d).
            if let Some(on) = self.shadow.object(object).map(GameObject::reference) {
                self.adjust_counters(&CountersChanged {
                    on: Target::Object(on),
                    counter: CounterKind::MinusOneMinusOne,
                    delta: i32::try_from(amount).unwrap_or(i32::MAX),
                })?;
            }
        } else if (!walker || creature) && form != DamageForm::CountersApart {
            *self.expected_damage.entry(object).or_default() += amount;
        }
        // "Instead all but one of those counters are removed" (Deification).
        let least = i64::from(
            walker
                && !battle
                && mtg_engine::r6700_flips::r6700_keeps_last_loyalty(&self.shadow, object),
        );
        if walker && let Some(held) = self.expected_object_counters.get_mut(&object) {
            if let Some(loyalty) = held.get_mut(&counter) {
                *loyalty = (*loyalty - i64::from(amount)).max(least.min(*loyalty));
                if *loyalty == 0 {
                    held.remove(&counter);
                }
            }
            if held.is_empty() {
                self.expected_object_counters.remove(&object);
            }
        }
        Ok(())
    }

    /// A loyalty ability and an ability that may be activated only as a sorcery (Equip, Reconfigure) are activated by the
    /// active player in a main step with an empty stack (CR 606.3, 307.1), unless a permanent lets its controller activate
    /// that kind at instant speed, and a loyalty ability once for each planeswalker each turn.
    fn check_loyalty_activation(
        &mut self,
        player: PlayerId,
        source: ObjectRef,
        ability: usize,
        origin: mtg_engine::abilities::AbilitySource,
    ) -> Result<(), Violation> {
        let address = AbilityRef {
            object: source.id,
            ability,
            source: origin,
        };
        let rules = ability_reader::ability(&self.shadow, address);
        let loyalty = rules
            .as_ref()
            .is_some_and(|rules| matches!(**rules, Ability::Loyalty { .. }));
        let sorcery = rules.as_ref().is_some_and(|rules| {
            matches!(
                **rules,
                Ability::Activated {
                    timing: Timing::Sorcery,
                    ..
                }
            )
        });
        if !loyalty && !sorcery {
            return Ok(());
        }
        // A permanent its controller controls may let them activate the ability any time they could cast an instant.
        let instant_too = sorcery
            && self.shadow.zone(Zone::Battlefield).iter().any(|id| {
                controller_of(&self.shadow, *id) == Some(player)
                    && ability_reader::abilities_of(&self.shadow, *id)
                        .iter()
                        .any(|(_, rules)| matches!(**rules, Ability::InstantActivation { .. }))
            });
        // An emblem may let its owner activate loyalty abilities any time they could cast an instant (Teferi's Talent).
        // A planeswalker may let its own be activated so (The Wandering Emperor).
        let loyalty_open = loyalty
            && (mtg_engine::rules::loyalty_any_time(&self.shadow, player)
                || self.shadow.object(source.id).is_some_and(|walker| {
                    mtg_engine::loyalty::mp4_own_any_time(&self.shadow, player, walker)
                        || mtg_engine::rules::clread13_loyalty_any_time_of(
                            &self.shadow,
                            player,
                            walker,
                        )
                }));
        if instant_too || loyalty_open {
            return Ok(());
        }
        let turn = self.shadow.turn();
        // A permanent may let its controller activate a kind of sorcery-speed ability at instant speed (Forge Anew).
        let open = sorcery
            && rules.as_ref().is_some_and(|rules| {
                mtg_engine::priority::sorcery_activation_open(&self.shadow, player, address, rules)
            });
        if !open
            && (!self.shadow.is_active(player)
                || !turn.step().is_main()
                || !self.shadow.stack().is_empty())
        {
            return Err(Violation::Bookkeeping(format!(
                "{player:?} activated a sorcery-speed ability of {source:?} in {:?} of {:?}'s turn with {} on the stack",
                turn.step(),
                turn.active(),
                self.shadow.stack().len()
            )));
        }
        if !loyalty {
            return Ok(());
        }
        let number = turn.number();
        // Once a turn, or twice under a rule that allows it (Oath of Teferi, CR 606.3).
        // A printed loyalty ability may go more times under a rule it made (Comet, Stellar Pup).
        let more = if address.source.is_printed() {
            mtg_engine::rules::r6603_loyalty_again(&self.shadow, source, address.ability)
        } else {
            0
        };
        let limit = mtg_engine::rules::loyalty_activations(&self.shadow, player, source) + more;
        let entry = self.loyalty_turns.entry(source).or_insert((number, 0));
        if entry.0 != number {
            *entry = (number, 0);
        }
        entry.1 += 1;
        if entry.1 > limit {
            return Err(Violation::Bookkeeping(format!(
                "{source:?} had loyalty abilities activated {} times in turn {number}",
                entry.1
            )));
        }
        Ok(())
    }

    /// Moves the independent history of the counters on `changed.on` by the change and fails when it would hold fewer
    /// than none.
    fn adjust_counters(&mut self, changed: &CountersChanged) -> Result<(), Violation> {
        let held = match changed.on {
            Target::Object(named) => self.expected_object_counters.entry(named.id).or_default(),
            Target::Player(player) => self.expected_player_counters.entry(player).or_default(),
        };
        let slot = held.entry(changed.counter.clone()).or_default();
        // The engine holds at most `u32::MAX` of a kind: counters put past it stop there (`counters::change`).
        *slot = (*slot + i64::from(changed.delta)).min(i64::from(u32::MAX));
        if *slot < 0 {
            return Err(Violation::Counters(format!(
                "{:?} would hold {slot} {:?} counters",
                changed.on, changed.counter
            )));
        }
        if *slot == 0 {
            held.remove(&changed.counter);
        }
        self.expected_object_counters
            .retain(|_, held| !held.is_empty());
        self.expected_player_counters
            .retain(|_, held| !held.is_empty());
        Ok(())
    }

    /// The counters on every permanent and player must equal those put on less those taken off, and no kind is held in a
    /// quantity of none.
    fn check_counter_totals(&self) -> Result<(), Violation> {
        // Nothing was put on anything: nothing may hold any, which a game without counters sees without allocating.
        if self.expected_object_counters.is_empty() && self.expected_player_counters.is_empty() {
            let held = self
                .shadow
                .zone(Zone::Battlefield)
                .iter()
                .filter_map(|id| self.shadow.object(*id)?.permanent())
                .any(|permanent| permanent.counters().next().is_some())
                || self
                    .shadow
                    .players()
                    .iter()
                    .any(|player| player.counters().next().is_some());
            return if held {
                Err(Violation::Counters(
                    "counters are held that nothing put on".into(),
                ))
            } else {
                Ok(())
            };
        }
        let listed = |held: &BTreeMap<CounterKind, i64>| -> Vec<(CounterKind, i64)> {
            held.iter().map(|(kind, n)| (kind.clone(), *n)).collect()
        };
        let none = BTreeMap::new();
        for &id in self.shadow.zone(Zone::Battlefield) {
            let Some(permanent) = self.shadow.object(id).and_then(|o| o.permanent()) else {
                continue;
            };
            let state: Vec<(CounterKind, i64)> = permanent
                .counters()
                .map(|(kind, count)| (kind.clone(), i64::from(count)))
                .collect();
            let expected = listed(self.expected_object_counters.get(&id).unwrap_or(&none));
            if state.iter().any(|(_, count)| *count == 0) || state != expected {
                return Err(Violation::Counters(format!(
                    "{id:?} holds {state:?} but {expected:?} were put on"
                )));
            }
        }
        for player in self.shadow.players() {
            let state: Vec<(CounterKind, i64)> = player
                .counters()
                .map(|(kind, count)| (kind.clone(), i64::from(count)))
                .collect();
            let expected = listed(
                self.expected_player_counters
                    .get(&player.id())
                    .unwrap_or(&none),
            );
            if state.iter().any(|(_, count)| *count == 0) || state != expected {
                return Err(Violation::Counters(format!(
                    "{:?} holds {state:?} but {expected:?} were put on",
                    player.id()
                )));
            }
        }
        Ok(())
    }

    /// A `LifeLost`, less what the spotlight's grace holds back from a hero.
    fn life_lost(&mut self, player: PlayerId, amount: u32) -> Result<(), Violation> {
        let before = self.expected_life.get(player.index()).copied().unwrap_or(0);
        let wanted = i32::try_from(amount).unwrap_or(i32::MAX);
        let lost = mtg_engine::spotlight::graced_life_loss(&self.shadow, player, wanted, before);
        self.lose_life(player, u32::try_from(lost).unwrap_or(0), "life lost")
    }

    /// A Spirit returns with a life total of its own, set rather than gained (`mtg_engine::spirits`): the history of
    /// `player` counts on from `life`.
    fn revived(&mut self, player: PlayerId, life: i32) -> Result<(), Violation> {
        let before = self.expected_life.get(player.index()).copied().unwrap_or(0);
        self.change_life(player, i64::from(life) - i64::from(before), "revival")
    }

    /// Takes `amount` off the independent life history of `player` and compares it with the shadow state.
    fn lose_life(&mut self, player: PlayerId, amount: u32, cause: &str) -> Result<(), Violation> {
        self.change_life(player, -i64::from(amount), cause)
    }

    /// Moves the independent life history of `player` by `delta` and compares it with the shadow state; a Two-Headed
    /// Giant teammate's history moves with it (CR 810.9).
    fn change_life(&mut self, player: PlayerId, delta: i64, cause: &str) -> Result<(), Violation> {
        for mate in self.shadow.life_sharers(player) {
            if let Some(life) = self.expected_life.get_mut(mate.index()) {
                *life = i32::try_from(i64::from(*life) + delta).unwrap_or(i32::MAX);
            }
        }
        let life = self
            .expected_life
            .get_mut(player.index())
            .ok_or_else(|| Violation::Damage(format!("unknown {player:?}")))?;
        *life = i32::try_from(i64::from(*life) + delta).unwrap_or(i32::MAX);
        let actual = self.shadow.player(player).map(Player::life);
        if actual == Some(*life) {
            Ok(())
        } else {
            Err(Violation::Damage(format!(
                "{player:?} life is {actual:?}, the {cause} history says {life}"
            )))
        }
    }

    fn adjust_pool(
        &mut self,
        player: PlayerId,
        mana: ManaType,
        delta: i64,
    ) -> Result<(), Violation> {
        let cells = self
            .expected_pool
            .get_mut(player.index())
            .ok_or_else(|| Violation::Mana(format!("unknown {player:?}")))?;
        cells[mana.index()] += delta;
        Ok(())
    }

    /// The kept mana the history says `player` holds.
    fn held_kept(
        &mut self,
        player: PlayerId,
    ) -> Result<&mut Vec<(ManaType, ManaLasts)>, Violation> {
        self.expected_kept
            .get_mut(player.index())
            .ok_or_else(|| Violation::Mana(format!("unknown {player:?}")))
    }

    /// After mana is spent, the kept mana the pool can no longer hold is the mana that goes soonest.
    fn spend_kept(&mut self, player: PlayerId) -> Result<(), Violation> {
        for mana in ManaType::ALL {
            let held = self.expected_pool[player.index()][mana.index()];
            let restricted = self
                .held_restricted(player)?
                .iter()
                .filter(|u| u.mana == mana)
                .count();
            let plain = usize::try_from(held)
                .unwrap_or(0)
                .saturating_sub(restricted);
            let kept = self.held_kept(player)?;
            while kept.iter().filter(|(m, _)| *m == mana).count() > plain {
                let Some(at) = kept
                    .iter()
                    .enumerate()
                    .filter(|(_, (m, _))| *m == mana)
                    .min_by_key(|(_, (_, lasts))| *lasts)
                    .map(|(at, _)| at)
                else {
                    break;
                };
                kept.remove(at);
            }
        }
        Ok(())
    }

    /// The pool of `player` after the mana that lasts no longer than `through` is gone, as the history says: the mana of
    /// the `kept` types stays, and what goes becomes `becomes` when a rule says so.
    fn empty_pool(&mut self, emptied: &Event) -> Result<(), Violation> {
        let Event::ManaPoolEmptied {
            player,
            through,
            kept,
            becomes,
        } = emptied
        else {
            return Ok(());
        };
        let (player, through, becomes) = (*player, *through, *becomes);
        let before = self
            .expected_pool
            .get(player.index())
            .copied()
            .unwrap_or_default();
        let mut converted = Vec::new();
        self.held_restricted(player)?.retain(|unit| {
            let stays = unit.lasts > through || kept.contains(&unit.mana);
            if !stays && let Some(into) = becomes {
                converted.push(Restricted {
                    mana: into,
                    only: unit.only.clone(),
                    lasts: ManaLasts::Step,
                });
            }
            stays
        });
        self.held_kept(player)?
            .retain(|(mana, lasts)| *lasts > through || kept.contains(mana));
        let mut cells = [0i64; 6];
        for unit in self.held_restricted(player)?.iter() {
            cells[unit.mana.index()] += 1;
        }
        for (mana, _) in self.held_kept(player)?.iter() {
            cells[mana.index()] += 1;
        }
        for mana in kept {
            cells[mana.index()] = before[mana.index()];
        }
        if let Some(into) = becomes {
            let lost = before.iter().sum::<i64>() - cells.iter().sum::<i64>();
            cells[into.index()] += lost;
        }
        self.held_restricted(player)?.extend(converted);
        if let Some(held) = self.expected_pool.get_mut(player.index()) {
            *held = cells;
        }
        Ok(())
    }

    /// The restricted mana the history says `player` holds.
    fn held_restricted(&mut self, player: PlayerId) -> Result<&mut Vec<Restricted>, Violation> {
        self.expected_restricted
            .get_mut(player.index())
            .ok_or_else(|| Violation::Mana(format!("unknown {player:?}")))
    }

    /// The spell on top of the stack and what paying for it is: its cast events fold before the mana it is paid with is
    /// spent.
    fn spell_paid_for(&self) -> Option<(Spend, String)> {
        let spell = self
            .shadow
            .zone(Zone::Stack)
            .last()
            .and_then(|id| self.shadow.object(*id))
            .filter(|o| o.kind() == ObjectKind::Card)?;
        // A payment while the spell itself resolves ("unless its controller pays {2}") is a cost of neither a spell nor an
        // ability.
        let resolves = self
            .shadow
            .resolving()
            .map(mtg_engine::resolve::Resolving::object);
        if resolves == Some(spell.id()) {
            return Some((
                Spend::other(),
                format!("an effect of {}", spell.card().name),
            ));
        }
        let spend = Spend::for_spell(
            &self.shadow,
            spell.id(),
            spell.controller(),
            spell.card().x_in_cost > 0,
        );
        Some((spend, spell.card().name.clone()))
    }

    /// Restricted mana is spent only on what its restriction allows (CR 106.6). What the last spending paid for shows
    /// once `next` (or the end of the batch, `None`) is seen: a mana ability its player activates right after (its cost
    /// is paid before it adds mana, and it uses no stack, CR 605.3b), or else the spell on the stack as it was spent.
    fn settle_spend(&mut self, next: Option<&Event>) -> Result<(), Violation> {
        let Some(pending) = self.unsettled_spend.as_ref() else {
            return Ok(());
        };
        let (spend, on) = match next {
            Some(Event::ManaAbilityActivated { player, source, .. })
                if *player == pending.player =>
            {
                let name = self
                    .shadow
                    .object(source.id)
                    .map_or_else(String::new, |o| o.card().name.clone());
                (
                    Spend::for_ability(&self.shadow, source.id, false),
                    format!("a mana ability of {name}"),
                )
            }
            None
            | Some(
                Event::ManaSpent { .. }
                | Event::SpellCast { .. }
                | Event::AbilityPutOnStack(_)
                | Event::PriorityPassed { .. },
            ) => {
                let Some(spell) = pending.spell.clone() else {
                    self.unsettled_spend = None;
                    return Ok(());
                };
                spell
            }
            Some(_) => return Ok(()),
        };
        let units = self.unsettled_spend.take().map_or_default(|p| p.units);
        match units.iter().find(|unit| !spend.allows(&unit.only)) {
            Some(unit) => Err(Violation::Mana(format!(
                "{:?} mana restricted to {:?} was spent on {on}",
                unit.mana, unit.only
            ))),
            None => Ok(()),
        }
    }

    fn check_pool(&self, player: PlayerId) -> Result<(), Violation> {
        let expected = self.expected_pool.get(player.index());
        let actual = self.shadow.player(player).map(Player::mana);
        match (expected, actual) {
            (Some(expected), Some(pool)) => {
                for mana in ManaType::ALL {
                    let held = pool.get(mana)
                        + u32::try_from(
                            pool.restricted().iter().filter(|u| u.mana == mana).count(),
                        )
                        .unwrap_or(u32::MAX);
                    let want = expected[mana.index()];
                    if want < 0 || i64::from(held) != want {
                        return Err(Violation::Mana(format!(
                            "{player:?} {mana:?}: pool has {held}, history says {want}"
                        )));
                    }
                }
                let history = self.expected_restricted.get(player.index());
                if history.is_none_or(|h| h.as_slice() != pool.restricted()) {
                    return Err(Violation::Mana(format!(
                        "{player:?}: the pool holds {:?} restricted, history says {history:?}",
                        pool.restricted()
                    )));
                }
                let mut kept = Kept::default();
                for (mana, lasts) in self.expected_kept.get(player.index()).into_iter().flatten() {
                    match lasts {
                        ManaLasts::Combat => kept.combat_end[mana.index()] += 1,
                        ManaLasts::Turn => kept.turn_end[mana.index()] += 1,
                        ManaLasts::Step => {}
                    }
                }
                if pool.kept().cloned().unwrap_or_default() != kept {
                    return Err(Violation::Mana(format!(
                        "{player:?}: the pool keeps {:?}, history says {kept:?}",
                        pool.kept()
                    )));
                }
                Ok(())
            }
            _ => Err(Violation::Mana(format!("unknown {player:?}"))),
        }
    }

    /// Damage marked on every battlefield object must equal the damage events since it entered or was cleared.
    fn check_damage_totals(&mut self) -> Result<(), Violation> {
        self.expected_damage.retain(|id, _| {
            self.shadow
                .object(*id)
                .is_some_and(|o| o.zone() == Zone::Battlefield)
        });
        for &id in self.shadow.zone(Zone::Battlefield) {
            let marked = self
                .shadow
                .object(id)
                .and_then(|o| o.permanent())
                .map_or(0, PermanentState::damage);
            let expected = self.expected_damage.get(&id).copied().unwrap_or(0);
            if marked != expected {
                return Err(Violation::Damage(format!(
                    "{id:?} has {marked} damage marked but {expected} was dealt"
                )));
            }
        }
        Ok(())
    }
}

/// The objects expected after the event: a new dungeon is made in the command zone, a completed one leaves the game.
fn w11d_dungeon_count(expected: usize, event: &Event) -> usize {
    match event {
        Event::Ventured(ventured) if ventured.definition.is_some() => expected + 1,
        Event::DungeonCompleted { .. } => expected.saturating_sub(1),
        _ => expected,
    }
}
