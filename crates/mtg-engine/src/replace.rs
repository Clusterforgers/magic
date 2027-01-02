//! The replacement step: a stop in front of the fold for the events that "would" happen (CR 614 to 616).
//!
//! Every batch of events the engine is about to apply goes through [`process`]. The replacement effects (the
//! `Ability::Replacement` abilities that `ability_reader` lists for the permanents in play, and the ones an entering
//! object prints) are tried against each event in turn:
//!
//! - an effect applies to an event at most once, to the events that replace it included (CR 614.5);
//! - a self-replacement effect (one about its own object) applies before the others (CR 614.15, 616.1a);
//! - when two or more effects apply, the affected player, or the controller of the affected object, picks the one
//!   that applies first with a `ChooseReplacement` decision (CR 616.1); the rest still apply, one after another, to
//!   what the first one left (CR 616.2);
//! - an event that is replaced entirely does not happen, so it is not in the result;
//! - a shield (CR 615) is a replacement effect an effect made for a while: a prevention shield takes up to a given
//!   amount of the damage of the events it covers, and when the events of one affected player share what it has left
//!   that player picks the one it takes next (`ChooseOption`); a regeneration shield replaces the next destruction of its
//!   permanent before anything else applies to it. Damage that can't be prevented (`GameRule::DamageCantBePrevented`) is
//!   passed by every prevention effect and shield.
//!
//! The step is a pure function of the state, the proposed events and the answers given so far. A question the step
//! needs answered (the order, a choice made as a permanent enters) comes back as a decision; the caller keeps the
//! proposed events, adds the answer to the journal and runs the step again, which asks the same questions in the same
//! order. A game with no replacement effect pays one flag.

use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;

use mtg_cards::ability::Ability;
use mtg_cards::compile::rules_words;
use mtg_cards::definition::Layout;
use mtg_cards::modify::Modification;
use mtg_cards::refs::{Pred, Ref, Selector, ZoneKind};
use mtg_cards::trigger::{EntersChoice, ReplaceBy, ReplaceWhen};
use mtg_cards::value::{Amount, CastWay, CounterKind};
use mtg_core::card::{CardType, Subtype};
use mtg_core::color::Color;
use mtg_core::ids::{EffectId, ObjectId, PlayerId};

use crate::abilities::{AbilityRef, AbilitySource};
use crate::ability_reader::{each_ability_of, provided_here};
use crate::announce::payments;
use crate::characteristics::controller_of_object;
use crate::choose::values;
use crate::choose::{
    CardsOptions, Choice, ChoiceOption, NumberOptions, OptionOptions, ReplacementCandidate,
    ReplacementOptions, Target, YesNoOptions,
};
use crate::combat::DamageTarget;
use crate::copies::{BecameCopy, copiable_values, may_be_copied};
use crate::counters::CountersChanged;
use crate::decision::{Decision, DecisionKind};
use crate::error::EngineError;
use crate::events::{DeathCause, Event, ResolutionOutcome, StateRule, ZoneCause};
use crate::keywords::{self, Holder, OptionalKind};
use crate::object::{Chosen, GameObject, ObjectKind, ObjectRef};
use crate::replace_results::Subject;
use crate::resolve::{Scope, zone_kind};
use crate::rules::{DamageShield, Rule, RuleEffect, damage_cant_be_prevented, damage_stays_on};
use crate::state::GameState;
use crate::tokens::TokenCreated;
use crate::turn::Step;
use crate::zones::Zone;

/// What the replacement step made of the proposed events.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Processed {
    /// The events that happen.
    Events(Vec<Event>),
    /// A player has to answer first; the proposed events come back so that the caller can keep them for the rerun.
    Ask {
        /// The question.
        decision: Box<Decision>,
        /// What the players see before it is asked ("look at an opponent's hand, then choose any card name"): logged now,
        /// and left out of the batch once it has been (`GameState::r5504_seen`).
        first: Vec<Event>,
        /// The events the step was given.
        proposed: Vec<Event>,
        /// What a question of the order of effects is about, among the events of the batch; empty for another question.
        about: Vec<Subject>,
    },
}

/// The events of a batch without what goes past a cap, the counters its arriving permanents can't have and the draws
/// past a limit.
fn mp3_within_limits(state: &GameState, events: Vec<Event>) -> Vec<Event> {
    let events = cr1_damage_as_one::gains_first(state, events);
    let events = crate::r6500_caps::r6500_capped(state, events);
    let events = crate::mp3_entering_counters::kept(state, events);
    mp3_draw_limit::capped(state, events)
}

/// Passes the proposed events through the replacement effects that apply to them in `state`. `journal` holds the answers
/// given so far to the questions of this very batch, in the order they were asked.
pub fn process(
    state: &GameState,
    proposed: Vec<Event>,
    journal: &[(PlayerId, Choice)],
) -> Result<Processed, EngineError> {
    let (proposed, turned) = night::turned(state, proposed);
    let proposed = clteam_losses::together(state, proposed);
    let several_draw = rul5_first_win::several_draw(&proposed);
    Ok(match replaced(state, proposed, journal)? {
        Processed::Events(mut events) => {
            if several_draw {
                events = rul5_first_win::only(state, events);
            }
            Processed::Events(night::copies_turned(state, events, &turned))
        }
        asked @ Processed::Ask { .. } => asked,
    })
}

/// Whether the ability is an effect about the entering of the permanent that has it.
pub(crate) fn clread27_own_entering(rules: &Ability) -> bool {
    matches!(rules, Ability::Replacement { when, .. }
        if matches!(when, ReplaceWhen::Enters { .. }) && is_self(when))
}

/// `process` of a batch no replacement effect applies to.
fn unreplaced(
    state: &GameState,
    proposed: Vec<Event>,
    journal: &[(PlayerId, Choice)],
) -> Result<Processed, EngineError> {
    let events = damage_counters::apart(state, proposed.clone());
    let events = mp3_within_limits(state, events);
    r4708_reveal::r4708_reveals(state, proposed, events, journal)
}

/// The batch without what a rule in force forbids: what stays where it was for it is off the names of what moved.
fn clw_allowed(state: &GameState, proposed: Vec<Event>) -> Vec<Event> {
    if state.rules().cants.is_empty() {
        return proposed;
    }
    let meant = proposed.clone();
    let mut allowed = crate::prohibit::filter(state, proposed);
    if allowed.len() < meant.len() {
        really_done::corrected(state, &meant, &mut allowed);
    }
    allowed
}

/// Whether a rule puts something in the place of `event` although no card does.
fn changed_by_a_rule(state: &GameState, event: &Event) -> bool {
    let item = Item::One(event.clone());
    leaves_stack_exiled(state, &item)
        || returns_by_buyback(state, &item)
        || exiles_by_adventure(state, &item)
        || exiles_by_rebound(state, &item)
        || exiles_by_paradigm(state, &item)
        || moves_by_a_rule(state, event)
        || shield_counter::saved_by_shield_counter(state, event)
        || r401_riders::r401_exiled_instead(state, event)
        || r6603_transforms::r6603_turns_up_replacement(state, event)
}

/// `process` once the faces the entering permanents have up are known.
fn replaced(
    state: &GameState,
    proposed: Vec<Event>,
    journal: &[(PlayerId, Choice)],
) -> Result<Processed, EngineError> {
    let proposed = clw_allowed(state, proposed);
    let proposed = crate::r6008_face_down::r6008_turned_up_first(state, proposed);
    let rul6_asks = crate::exile_return::rul6_asks_host(state, &proposed);
    if !(state.possible.replacements
        || rul6_asks
        || state.possible.protection
        || crate::rule_flips::r_moves_possible(state))
        || proposed.is_empty()
    {
        return unreplaced(state, proposed, journal);
    }
    // A card that enters as one of its faces (a land played as one, a card put onto the battlefield transformed)
    // enters as that face, so the effects that apply to its entering are the face's (CR 614.12, 712.14a): the
    // replacement step reads the card as it will be, not as it lies in the hand.
    let faces = crate::faces::entering_as(state, &proposed);
    // A card put onto the battlefield as something else ("It's an Aura enchantment ...") is read as it will be too.
    let view = crate::resolve::prim::r6502_enters_as::entering_view(&faces, &proposed);
    let state = &*view;
    let sources = gather(state);
    let shields = shields_of(state);
    if sources.is_empty()
        && shields.is_empty()
        && !rul6_asks
        && !state.possible.protection
        && !proposed
            .iter()
            .any(|event| entering(state, event).is_some())
        && !proposed.iter().any(|event| changed_by_a_rule(state, event))
    {
        return unreplaced(state, proposed, journal);
    }
    let original = proposed.clone();
    let left = amounts_left(&shields);
    // A token the batch creates is read as it would exist on the battlefield (CR 614.12, `r109_tokens_enter`); the
    // step runs again with the view holding the tokens a replacement adds to the batch.
    let mut more_tokens: Vec<Event> = Vec::new();
    for _ in 0..r109_tokens_enter::R109_RERUNS {
        let token_view =
            r109_tokens_enter::r109_token_view(state, &proposed, &more_tokens, (sources, &shields));
        let (read, r109_tokens) = match &token_view {
            Some((view, made)) => (view, made.clone()),
            None => (state, Vec::new()),
        };
        let mut step = Pass {
            state: read,
            sources: sources.into(),
            shields: shields.clone(),
            left: left.clone(),
            r615_prevented: BTreeMap::new(),
            touched: Vec::new(),
            spent: BTreeSet::new(),
            next_source: BTreeMap::new(),
            answers: journal.iter(),
            next_id: state.next_object().get(),
            slots: slots_of(proposed.clone()),
            draws_changed: false,
            pulled: Vec::new(),
            r109_replaced: Vec::new(),
            clread27_exiled: Vec::new(),
            activated: Vec::new(),
            putter: crate::triggers::cause_of(state, &original, state)
                .map(|cause| (cause.player, state.resolving().is_some())),
            r109_tokens,
            r114_settled: Vec::new(),
            prevented: Vec::new(),
            ce7_added: Vec::new(),
            r5504_first: Vec::new(),
            clw_at: 0,
            twins: Vec::new(),
            about: Vec::new(),
            judged: std::cell::RefCell::default(),
        };
        step.departures_in_turn_order();
        step.prime();
        match step.run()? {
            Run::Ask(decision) => return Ok(step.r5504_asks(decision, original)),
            Run::R109Restart(more) => more_tokens.extend(more),
            Run::Done => {
                let left: Vec<(PlayerId, Choice)> = step.answers.clone().cloned().collect();
                let twins = std::mem::take(&mut step.twins);
                let mut events = step.finish();
                clw_without_seen(state, journal, &original, &mut events);
                cost_counters::resettle(&original, &mut events);
                // What is put in place of an event can be forbidden as the event itself ("counters can't be put on creatures").
                let events = crate::prohibit::filter(state, events);
                let mut events = mp3_within_limits(state, events);
                mp1_named_tokens::renamed(&original, &mut events, &twins);
                drawn_names::renamed(state, &original, &mut events);
                clj3e_commanders::recounted(&original, &mut events);
                really_done::corrected(state, &original, &mut events);
                return r4708_reveal::r4708_reveals(state, original, events, &left);
            }
        }
    }
    Err(EngineError::Resolution(
        "the tokens replacement effects add went on without end".into(),
    ))
}

/// Draws that were asked about take no card its player has seen meanwhile (`clw_seen_draws`).
fn clw_without_seen(
    state: &GameState,
    journal: &[(PlayerId, Choice)],
    original: &[Event],
    events: &mut Vec<Event>,
) {
    if !journal.is_empty() && original.iter().any(is_draw_event) {
        clw_seen_draws::without_seen(state, events);
    }
}

/// Whether the event draws a card, or would from an empty library.
const fn is_draw_event(event: &Event) -> bool {
    matches!(
        event,
        Event::CardDrawn { .. } | Event::DrewFromEmptyLibrary { .. }
    )
}

/// The source `dealer` and the player who controls what `target` is, when protection of the target from the dealer
/// prevents the damage (CR 702.16e).
pub(crate) fn protection_of(
    state: &GameState,
    dealer: ObjectId,
    target: DamageTarget,
) -> Option<(ObjectRef, PlayerId)> {
    if !state.possible.protection {
        return None;
    }
    let mut source = keywords::Source::live(state, dealer)?;
    source.r6097_colorless = crate::rules::r6097_colorless_damage(state, source);
    let (holder, controller) = match target {
        DamageTarget::Player(player) => (Holder::Player(player), player),
        DamageTarget::Object(object) => (
            Holder::Object(object),
            controller_of_object(state, state.object(object)?),
        ),
    };
    keywords::protected_from(state, holder, source).then_some((source.object, controller))
}

/// Makes `scope` judge the damage source `dealer` without colors when a rule makes it a colorless source of damage
/// (CR 609.7): what prevents or replaces damage by the color of its source reads the damage so.
fn r6097_judged(state: &GameState, scope: &mut Scope<'_>, dealer: ObjectRef) {
    if crate::rules::r6097_colorless_damage(
        state,
        keywords::Source {
            object: dealer,
            snapshots: &[],
            r6097_colorless: false,
            cast_by: None,
            cast_x: None,
        },
    ) {
        scope.r6097_colorless = Some(dealer);
    }
}

/// Whether combat damage is being dealt: the damage steps with nothing resolving.
pub(crate) fn in_combat_damage(state: &GameState) -> bool {
    state.resolving().is_none()
        && matches!(
            state.turn().step(),
            Step::FirstStrikeDamage | Step::CombatDamage
        )
}

/// One replaceable thing in a batch: an event, or all the tokens one effect makes for a player (they are one event).
#[derive(Debug, Clone)]
enum Item {
    One(Event),
    Tokens(Vec<TokenCreated>),
}

/// An item with the effects already applied to it and to the events it came from (CR 614.5).
#[derive(Debug, Clone)]
struct Slot {
    item: Item,
    applied: Vec<Origin>,
    /// Nothing applies to it any more: it carries out an event that an earlier effect already redirected.
    frozen: bool,
}

impl Slot {
    fn new(item: Item) -> Slot {
        Slot {
            item,
            applied: Vec::new(),
            frozen: false,
        }
    }
}

/// The batch as slots: a run of `TokenCreated` for one controller is a single slot.
fn slots_of(events: Vec<Event>) -> Vec<Slot> {
    let mut slots: Vec<Slot> = Vec::with_capacity(events.len());
    for event in events {
        match event {
            Event::TokenCreated(token) => match slots.last_mut() {
                Some(Slot {
                    item: Item::Tokens(run),
                    ..
                }) if run[0].controller == token.controller => run.push(token),
                _ => slots.push(Slot::new(Item::Tokens(vec![token]))),
            },
            other => slots.push(Slot::new(Item::One(other))),
        }
    }
    slots
}

/// Where a replacement effect comes from: an ability of an object, or a shield that an effect made.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
enum Origin {
    Ability(AbilityRef),
    /// The dredge of a card in a graveyard, which its owner may decline for one draw and be asked about again for another.
    Dredge(AbilityRef),
    /// The ability this names among the copiable values of a card that enters as a copy.
    Copied(AbilityRef),
    Shield(EffectId),
    /// The protection of the permanent or player the damage is dealt to (CR 702.16e).
    Protection,
    /// The spell cast for its flashback cost, or the half with aftermath cast from a graveyard, which is exiled instead of
    /// going anywhere else from the stack (CR 702.34a, 702.127a).
    Flashback,
    /// The spell that resolved with its buyback cost paid, which returns to its owner's hand instead of going to the
    /// graveyard (CR 702.27a).
    Buyback,
    /// The spell with rebound that resolved after it was cast from a hand, which is exiled instead of going to its
    /// owner's graveyard and cast from exile at the next upkeep (CR 702.88a).
    Rebound,
    /// The spell with paradigm that resolved, which is exiled instead of going to its owner's graveyard; the first spell of its
    /// name its controller resolves sets up the casts of copies of the card (`keywords/paradigm.rs`).
    Paradigm,
    /// The spell that resolved as an Adventure, which is exiled instead of going to its owner's graveyard (CR 715.4).
    Adventure,
    /// The spell that resolved as an Omen, which its controller shuffles into its owner's library instead of putting it
    /// into the graveyard (CR 720.3d).
    Omen,
    /// A commander that would be put into a hand or a library, which its owner may put into the command zone instead
    /// (CR 903.9b): the card, which is one card of a merged permanent that moves.
    Commander(ObjectId),
    /// An Attraction card that would be put into a hand, a library or a graveyard, which its owner puts into the command
    /// zone instead (CR 717.6): the junkyard.
    Junkyard(ObjectId),
    /// A reusable Satchel card that would leave the stack or the battlefield, which returns to its owner's Satchel instead
    /// (`satchel.rs`).
    Satchel(ObjectId),
    /// A card or token that would be put into a graveyard while its owner flips for it (No Rest, `rule_flips.rs`).
    FlipExiled(ObjectId),
    /// Life a player would gain while they flip for it (No Mercy, `rule_flips.rs`).
    FlipNoGain(PlayerId),
    /// A permanent with a finality counter that would be put into a graveyard from the battlefield, which is exiled instead
    /// (CR 122.1g).
    Finality,
    /// A permanent with a shield counter that an effect would destroy or that would be dealt damage, which loses a shield
    /// counter instead (CR 122.1c).
    ShieldCounter,
    /// The rider at this index of the permission a spell was cast through ("If you cast a spell this way, that artifact
    /// enters tapped").
    R401Rider(usize),
}

impl Origin {
    /// The index of the ability among its object's rules that the question of the order shows; 0 for what is no ability.
    const fn ability_index(self) -> usize {
        match self {
            Origin::Ability(address) | Origin::Dredge(address) | Origin::Copied(address) => {
                address.ability
            }
            _ => 0,
        }
    }

    /// The shield this is, if it is one.
    const fn shield(self) -> Option<EffectId> {
        match self {
            Origin::Shield(id) => Some(id),
            _ => None,
        }
    }
}

/// Whether the event puts a commander into a hand or a library (a draw included), where its owner may send it to the
/// command zone; a commander card of a merged permanent counts (CR 729.3).
fn commander_leaves(state: &GameState, event: &Event) -> bool {
    state.commanders.any()
        && match event {
            Event::CardDrawn { object, .. } => state.is_commander(*object),
            _ => moving(state, event).is_some_and(|(object, _, to)| {
                matches!(to, Zone::Hand(_) | Zone::Library(_))
                    && (state.is_commander(object)
                        || state.object(object).is_some_and(|moving| {
                            !crate::merged::commander_cards(state, moving).is_empty()
                        }))
            }),
        }
}

/// Whether the item is the resolution of an instant or sorcery whose buyback cost was paid: a spell that was countered
/// or did not resolve goes to the graveyard.
fn returns_by_buyback(state: &GameState, item: &Item) -> bool {
    let Item::One(event @ Event::SpellResolved { object }) = item else {
        return false;
    };
    entering(state, event).is_none()
        && state.object(*object).is_some_and(|spell| {
            // A copy of a spell is no card to return, and ceases to exist as it resolves.
            spell.kind() == ObjectKind::Card
                && payments(spell.card(), spell.paid_costs(), OptionalKind::Buyback) > 0
        })
}

/// Whether a rule that is no ability sends the object of the event elsewhere: a commander to its command zone, a permanent
/// with a finality counter to exile, a reusable Satchel card back, or a flip of No Rest or No Mercy.
fn moves_by_a_rule(state: &GameState, event: &Event) -> bool {
    commander_leaves(state, event)
        || exiles_by_finality(state, event)
        || matches!(event, Event::LifeGained { player, .. } if crate::rules::flips_or_no_life_gain(state, *player).is_some())
        || moving(state, event).is_some_and(|(object, from, to)| {
            crate::un33_attractions::junkyard(state, object, to).is_some()
                || crate::satchel::returns_to(state, object, from, to).is_some()
                || (matches!(to, Zone::Graveyard(_))
                    && state.object(object).is_some_and(|card| {
                        crate::rules::flips_or_exiled(state, card.owner()).is_some()
                    }))
        })
}

/// Whether the event puts a permanent with a finality counter into a graveyard from the battlefield (CR 122.1g).
fn exiles_by_finality(state: &GameState, event: &Event) -> bool {
    moving(state, event).is_some_and(|(object, from, to)| {
        from == Zone::Battlefield
            && matches!(to, Zone::Graveyard(_))
            && state.object(object).is_some_and(|moved| {
                moved.permanent.as_ref().is_some_and(|held| {
                    held.counters_of(&CounterKind::Other("finality".to_owned())) > 0
                })
            })
    })
}

/// Whether the item is the resolution of an Adventure or an Omen, which is exiled or shuffled into the library instead of
/// going to the graveyard (CR 715.4, 720.3d).
fn exiles_by_adventure(state: &GameState, item: &Item) -> bool {
    let Item::One(event @ Event::SpellResolved { object }) = item else {
        return false;
    };
    entering(state, event).is_none()
        && state.object(*object).is_some_and(|spell| {
            spell.kind() == ObjectKind::Card
                && spell.whole_card().layout == Layout::Adventure
                && spell.face() == Some(1)
        })
}

/// Whether the item is the resolution of a spell with rebound that was cast from its owner's hand, which is exiled in
/// place of going to the graveyard (CR 702.88a).
fn exiles_by_rebound(state: &GameState, item: &Item) -> bool {
    let Item::One(event @ Event::SpellResolved { object }) = item else {
        return false;
    };
    entering(state, event).is_none()
        && state.object(*object).is_some_and(|spell| {
            // A copy of a spell is no card, and was not cast from a hand.
            spell.kind() == ObjectKind::Card
                && spell.cast_from_hand()
                && keywords::keywords_of(state, spell.id())
                    .iter()
                    .any(|keyword| matches!(keyword, mtg_cards::keyword::Keyword::Rebound))
        })
}

/// Whether the item is the resolution of a spell with paradigm, which is exiled in place of going to the graveyard; a copy of
/// one ceases to exist there, and still is the first spell of its name its controller resolves.
fn exiles_by_paradigm(state: &GameState, item: &Item) -> bool {
    let Item::One(event @ Event::SpellResolved { object }) = item else {
        return false;
    };
    entering(state, event).is_none()
        && state.object(*object).is_some_and(|spell| {
            (spell.kind() == ObjectKind::Card || spell.is_spell_copy())
                && keywords::keywords_of(state, spell.id())
                    .iter()
                    .any(|keyword| matches!(keyword, mtg_cards::keyword::Keyword::Paradigm))
        })
}

/// What the delayed trigger of paradigm does: copy the exiled card and cast the copy without paying its mana cost.
fn paradigm_effects() -> Vec<mtg_cards::effect::Effect> {
    use mtg_cards::effect::Effect;
    vec![
        Effect::CopyCard {
            who: Ref::You,
            what: Ref::This,
            bind: "paradigm".to_owned(),
        },
        Effect::CastFromZone {
            at_most: None,
            spell: None,
            rather: None,
            additional: None,
            spend_as: mtg_cards::modify::SpendAs::default(),
            who: Ref::You,
            what: Ref::Bound("paradigm".to_owned()),
            free: true,
            play: false,
            way: None,
            transformed: false,
            bind: None,
            otherwise: Vec::new(),
            must: false,
        },
    ]
}

/// Whether a delayed trigger is the one paradigm sets up.
pub(crate) fn is_paradigm_cast(rules: &Ability) -> bool {
    matches!(rules, Ability::Triggered { effects, .. } if *effects == paradigm_effects())
}

/// Whether the item moves a spell cast for its flashback cost or with jump-start, or the half of a split card with
/// aftermath that was cast from a graveyard, from the stack to any zone but exile.
fn leaves_stack_exiled(state: &GameState, item: &Item) -> bool {
    let Item::One(event) = item else {
        return false;
    };
    moving(state, event).is_some_and(|(object, from, to)| {
        from == Zone::Stack
            && to != Zone::Exile
            && state.object(object).is_some_and(|spell| {
                spell.kind() == ObjectKind::Card
                    && (spell.choices().way.is_some_and(CastWay::exiles_the_spell)
                        || (spell.cast_from_graveyard() && keywords::aftermath::has(state, object)))
            })
    })
}

/// How much each prevention shield with an amount still prevents.
fn amounts_left(shields: &[RuleEffect]) -> BTreeMap<EffectId, u32> {
    shields
        .iter()
        .filter_map(|effect| match &effect.rule {
            Rule::PreventDamage(shield) => shield.left.map(|left| (effect.id, left)),
            _ => None,
        })
        .collect()
}

/// The shields in play: prevention and regeneration shields that still last, in the order they began.
fn shields_of(state: &GameState) -> Vec<RuleEffect> {
    state
        .rule_effects()
        .iter()
        .filter(|effect| {
            matches!(
                effect.rule,
                Rule::PreventDamage(_)
                    | Rule::Regenerate(_)
                    | Rule::DiesInstead { .. }
                    | Rule::R6503ResolvesInstead { .. }
                    | Rule::Replaces { .. }
            ) && effect.source.is_some()
                && effect.is_active(state)
        })
        .cloned()
        .collect()
}

/// The permanent a destruction destroys whatever may be done about it: also one that can't be regenerated, which umbra
/// armor replaces (CR 702.89a).
fn destruction(item: &Item) -> Option<ObjectId> {
    match item {
        Item::One(Event::ZoneChanged {
            object,
            from: Zone::Battlefield,
            cause: ZoneCause::Buried,
            ..
        }) => Some(*object),
        _ => destroyed(item),
    }
}

/// The permanent a destruction destroys: a destroy effect (not one that can't be regenerated) or lethal damage and
/// deathtouch, but not zero toughness (CR 704.5f) or a sacrifice.
fn destroyed(item: &Item) -> Option<ObjectId> {
    match item {
        Item::One(
            Event::ZoneChanged {
                object,
                from: Zone::Battlefield,
                cause: ZoneCause::Destroyed,
                ..
            }
            | Event::CreatureDied {
                object,
                cause: DeathCause::LethalDamage | DeathCause::Deathtouch,
            },
        ) => Some(*object),
        _ => None,
    }
}

/// A replacement effect of an object in play, with whose it is.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct Source {
    address: AbilityRef,
    ability: Arc<Ability>,
    controller: PlayerId,
    object: ObjectRef,
    /// Read from the copiable values of a card that enters as a copy, whose address is an index into those values.
    copied: bool,
}

/// The replacement effects that work now: those of the permanents (printed, granted, added by a keyword) and of
/// objects in the zone an ability says it works from, listed once for as long as the layers are kept.
fn gather(state: &GameState) -> &[Source] {
    let kept = state.replacing(
        || gathered(state),
        |kept, changed| mended(state, kept, changed),
    );
    debug_assert!(*kept == *gathered(state), "a replacement effect changed");
    kept
}

/// [`gather`], listed afresh.
fn gathered(state: &GameState) -> Vec<Source> {
    let mut found = Vec::new();
    for id in state.working_objects().iter() {
        found.extend(
            state
                .object(*id)
                .map_or_default(|object| sources_of(state, object)),
        );
    }
    found
}

/// The replacement effects that work now, from those `kept` from before some events that changed the objects `changed`
/// alone (in id order).
fn mended(state: &GameState, kept: &[Source], changed: &[ObjectId]) -> Vec<Source> {
    let working = state.working_objects();
    let mut found: Vec<Source> = kept
        .iter()
        .filter(|source| changed.binary_search(&source.object.id).is_err())
        .cloned()
        .collect();
    for id in changed {
        if let Some(object) = state
            .object(*id)
            .filter(|_| working.binary_search(id).is_ok())
        {
            let at = found.partition_point(|source| source.object.id < *id);
            found.splice(at..at, sources_of(state, object));
        }
    }
    found
}

/// The replacement effects of `object` that work now.
fn sources_of(state: &GameState, object: &GameObject) -> Vec<Source> {
    let mut found = Vec::new();
    let zone = object.zone();
    let mut note = |address: AbilityRef, rules: &Arc<Ability>| {
        let applies = match &**rules {
            Ability::Replacement { from, .. } => {
                *from == zone_kind(zone) || crate::ability_reader::works_anywhere(rules)
            }
            _ => false,
        };
        if applies {
            found.push(Source {
                address,
                ability: Arc::clone(rules),
                controller: controller_of_object(state, object),
                object: object.reference(),
                copied: false,
            });
        }
        if zone == Zone::Battlefield {
            found.extend(riot::given_to_entering(
                address,
                rules,
                controller_of_object(state, object),
                object.reference(),
            ));
        }
    };
    if zone == Zone::Battlefield {
        each_ability_of(state, object, note);
    } else if state.possible.elsewhere {
        let anywhere = crate::ability_reader::printed(object)
            .filter(|(_, rules)| {
                crate::ability_reader::works_anywhere(rules) && zone != Zone::PhasedOut
            })
            .filter(|(_, rules)| crate::ability_reader::works_from(rules) != Some(zone_kind(zone)));
        crate::ability_reader::rul5_kept_here(state, object)
            .chain(anywhere)
            .for_each(|(address, rules)| note(address, rules));
        for (address, rules) in provided_here(state, object) {
            note(address, &rules);
        }
    }
    found
}

/// What an event is, as the replacement effects see it.
#[derive(Debug, Clone, PartialEq, Eq)]
enum Unit {
    /// An effect would create tokens under a player's control.
    Tokens { controller: PlayerId },
    /// A source would deal damage.
    Damage {
        source: ObjectId,
        target: DamageTarget,
        /// The damage would make a player lose life.
        loses_life: bool,
    },
    /// A player would lose life by an effect (not by damage, which is `Damage`).
    LifeLoss { player: PlayerId },
    /// Counters would be put on a permanent or a player: by `by` when they are the result of damage
    /// (`damage_counters`), else by the cause of the batch.
    Counters {
        on: Target,
        counter: CounterKind,
        by: Option<PlayerId>,
    },
    /// A player would gain life.
    Life { player: PlayerId },
    /// A player would draw a card.
    Draw { player: PlayerId },
    /// A player would lose the game.
    Loss { player: PlayerId },
    /// A step would begin.
    R115StepBegins { step: crate::turn::Step },
    /// A permanent would untap during its controller's untap step.
    R115Untap { object: ObjectId },
    /// A player would pay this much life.
    R115LifePay { player: PlayerId, amount: u32 },
    /// An object would move to another zone than the battlefield.
    Move {
        object: ObjectId,
        from: Zone,
        to: Zone,
        /// The move is a discard.
        discard: bool,
        /// The move is a destruction (CR 701.8): lethal damage or deathtouch, or an effect that destroys.
        destroyed: bool,
        /// The move is the end of a countered spell (CR 701.6).
        countered: bool,
        /// The move puts a resolved spell into a graveyard as it resolves (CR 608.2n).
        resolved: bool,
    },
    /// An attachment would become attached to a permanent.
    Attach { object: ObjectId },
    /// A permanent would transform, turning `face` up (`r6603_transforms`).
    Transform { object: ObjectId, face: Option<u8> },
    /// A card would enter the battlefield.
    Enter {
        object: ObjectId,
        controller: PlayerId,
    },
    /// Nothing that is replaced.
    Other,
}

/// Whether `source` is a permanent whose own card enters the battlefield again in the same batch (exiled and cloaked
/// in one pile): the card that enters is a new object (CR 400.7), which the permanent's abilities do not modify.
fn r5515_returns_as_new(state: &GameState, source: &Source, unit: &Unit) -> bool {
    matches!(unit, Unit::Enter { object, .. } if *object == source.object.id)
        && state
            .object(source.object.id)
            .is_some_and(|object| object.zone() == Zone::Battlefield)
}

/// Whether the item puts a card onto the battlefield face down, manifested, cloaked or turned face down (CR 708.2).
fn enters_face_down(item: &Item) -> bool {
    matches!(
        item,
        Item::One(Event::ZoneChanged {
            to: Zone::Battlefield,
            cause,
            ..
        }) if cause.face_down(0).is_some()
    )
}

/// The card that enters the battlefield with this event, and under whose control.
fn entering(state: &GameState, event: &Event) -> Option<(ObjectId, PlayerId)> {
    match event {
        Event::LandPlayed { player, object, .. } => Some((*object, *player)),
        Event::TokenCreated(token) => Some((token.object, token.controller)),
        Event::SpellResolved { object } => {
            let spell = state.object(*object)?;
            let types = spell.base_types();
            (!types.contains(CardType::Instant) && !types.contains(CardType::Sorcery))
                .then(|| (*object, spell.controller()))
        }
        Event::ZoneChanged {
            object,
            to: Zone::Battlefield,
            ..
        } => Some((*object, state.object(*object)?.owner())),
        _ => None,
    }
}

/// Whether the event is a discard: a card put into a graveyard from a hand, or one a replacement effect sent elsewhere.
fn discards(event: &Event) -> bool {
    matches!(
        event,
        Event::CardDiscarded { .. }
            | Event::ZoneChanged {
                cause: ZoneCause::Discarded,
                ..
            }
    )
}

/// The move to a zone other than the battlefield that this event is, with where the object is and where it goes.
fn moving(state: &GameState, event: &Event) -> Option<(ObjectId, Zone, Zone)> {
    let owner = |object: &ObjectId| state.object(*object).map(GameObject::owner);
    match event {
        Event::ZoneChanged {
            object, from, to, ..
        } if *to != Zone::Battlefield => Some((*object, *from, *to)),
        Event::CreatureDied { object, .. } => {
            Some((*object, Zone::Battlefield, Zone::Graveyard(owner(object)?)))
        }
        Event::CardDiscarded { player, object } => Some((
            *object,
            Zone::Hand(*player),
            Zone::Graveyard(owner(object)?),
        )),
        Event::SpellResolved { object } if entering(state, event).is_none() => {
            Some((*object, Zone::Stack, Zone::Graveyard(owner(object)?)))
        }
        Event::ResolutionEnded { object, outcome } if *outcome != ResolutionOutcome::Resolved => {
            let spell = state
                .object(*object)
                .filter(|o| o.kind() != ObjectKind::Ability)?;
            Some((*object, Zone::Stack, Zone::Graveyard(spell.owner())))
        }
        _ => None,
    }
}

/// Whether the effect applies before the others: how its own object enters, turns face up, transforms or untaps, and what a resolving spell does with itself
/// (CR 614.15). Damage, counters, a destruction or a move of its own object is an event like any other, and the affected
/// player orders the effects on it (CR 616.1).
fn is_self(when: &ReplaceWhen) -> bool {
    use mtg_cards::refs::Pred;
    let only_this = |selector: &mtg_cards::refs::Selector| selector.0.contains(&Pred::This);
    match when {
        ReplaceWhen::Enters { what }
        | ReplaceWhen::R6503Resolves { what }
        | ReplaceWhen::TurnedFaceUp { what }
        | ReplaceWhen::R6105Uncycled { what }
        | ReplaceWhen::R115UntapStep { what }
        | ReplaceWhen::R6603Transforms { what }
        | ReplaceWhen::R614PutOnto { what, .. }
        | ReplaceWhen::BecomesAttached { what } => only_this(what),
        ReplaceWhen::ZoneChange { .. }
        | ReplaceWhen::Destroyed { .. }
        | ReplaceWhen::Countered { .. }
        | ReplaceWhen::R115CounteredBy { .. }
        | ReplaceWhen::Discarded { .. }
        | ReplaceWhen::Damage { .. }
        | ReplaceWhen::CountersPut { .. }
        | ReplaceWhen::TokenCreation { .. }
        | ReplaceWhen::R6001DamageBetweenChosen
        | ReplaceWhen::R117CreaturesSharingColor
        | ReplaceWhen::Mill { .. }
        | ReplaceWhen::LifeGain { .. }
        | ReplaceWhen::LifeLoss { .. }
        | ReplaceWhen::R1193LifeReducedTo { .. }
        | ReplaceWhen::R115BeginStep { .. }
        | ReplaceWhen::R115LifePay { .. }
        | ReplaceWhen::LoseGame { .. }
        | ReplaceWhen::Explores { .. }
        | ReplaceWhen::Connives { .. }
        | ReplaceWhen::P170bAssembles { .. }
        | ReplaceWhen::Proliferates { .. }
        | ReplaceWhen::Scries { .. }
        | ReplaceWhen::Surveils { .. }
        | ReplaceWhen::CopiesSpell { .. }
        | ReplaceWhen::Learns { .. }
        | ReplaceWhen::R123DamageByTargeting { .. }
        | ReplaceWhen::R6603DrawsSeveral { .. }
        | ReplaceWhen::R111DrawBy { .. }
        | ReplaceWhen::R6700Draws { .. }
        | ReplaceWhen::Draw { .. } => false,
    }
}

/// The counters of `changed` put `now` times instead; half of one counter is none, so nothing is put.
fn counters_scaled(changed: CountersChanged, now: u32) -> Vec<Item> {
    if now == 0 {
        return Vec::new();
    }
    vec![Item::One(Event::CountersChanged(CountersChanged {
        delta: i32::try_from(now).unwrap_or(i32::MAX),
        ..changed
    }))]
}

/// Whether `by` changes the number in the event (`Pass::scale`).
const fn scales(by: &ReplaceBy) -> bool {
    matches!(
        by,
        ReplaceBy::Multiply(_)
            | ReplaceBy::Add(_)
            | ReplaceBy::Half
            | ReplaceBy::Subtract(_)
            | ReplaceBy::Cap(_)
    )
}

/// Whether the engine can apply `by` to this kind of event.
#[allow(clippy::too_many_lines)] // one arm for every replacement
fn applies_to(by: &ReplaceBy, unit: &Unit) -> bool {
    match by {
        ReplaceBy::PreventUpTo(_)
        | ReplaceBy::PreventHalf
        | ReplaceBy::PreventRemovingCounter(_)
        | ReplaceBy::PreventAnd(_)
        | ReplaceBy::PreventedAnd(_)
        | ReplaceBy::PreventAllBut(_)
        | ReplaceBy::PreventByCounters(_)
        | ReplaceBy::PreventHalfNext
        | ReplaceBy::PreventAllButNext(_)
        | ReplaceBy::Cap(_)
        | ReplaceBy::PreventAmount(_)
        | ReplaceBy::R615PreventOfEachSource(_)
        | ReplaceBy::R110MayPreventAmount(_)
        | ReplaceBy::PreventAtMost(_)
        | ReplaceBy::RedirectUpTo { .. }
        | ReplaceBy::RedirectCounted { .. }
        | ReplaceBy::Redirect { .. } => matches!(unit, Unit::Damage { .. }),
        ReplaceBy::HealFirst => matches!(
            unit,
            Unit::Damage {
                target: DamageTarget::Object(_),
                ..
            }
        ),
        ReplaceBy::Dredge(_) => matches!(unit, Unit::Draw { .. }),
        ReplaceBy::LossTimes(_) => matches!(
            unit,
            Unit::LifeLoss { .. }
                | Unit::R115LifePay { .. }
                | Unit::Damage {
                    loses_life: true,
                    ..
                }
        ),
        // Only a shield counts its amount, and it begins as `PreventUpTo`; one with effects names the damage left to it.
        // More cards to surveil are offered by the surveil itself (`r4708_actions`).
        // An Aura attached as it turns face up is asked by the turn-up itself (`announce::turn_up`).
        ReplaceBy::PreventCounted(_)
        | ReplaceBy::R121PreventCountedNext(_)
        | ReplaceBy::PreventNextAnd(_)
        | ReplaceBy::MayAddAmount(_)
        | ReplaceBy::MayInstead(_)
        | ReplaceBy::R6702MayAttach(_) => false,
        ReplaceBy::PreventCountedAnd { most, .. } => {
            matches!(most, Amount::Fixed(_)) && matches!(unit, Unit::Damage { .. })
        }
        ReplaceBy::UmbraArmor | ReplaceBy::Regenerate => matches!(
            unit,
            Unit::Move {
                destroyed: true,
                ..
            }
        ),
        ReplaceBy::Half | ReplaceBy::Subtract(_) => {
            matches!(unit, Unit::Counters { .. } | Unit::Damage { .. })
        }
        ReplaceBy::R6100AtLeast(_) => matches!(unit, Unit::Damage { .. }),
        ReplaceBy::Multiply(_)
        | ReplaceBy::Add(_)
        | ReplaceBy::AddAmount(_)
        | ReplaceBy::Prevent
        | ReplaceBy::PreventNext
        | ReplaceBy::MultiplyNext(_) => matches!(
            unit,
            Unit::Tokens { .. }
                | Unit::Damage { .. }
                | Unit::Counters { .. }
                | Unit::Life { .. }
                | Unit::Draw { .. }
        ),
        ReplaceBy::MoveTo(kind) => {
            matches!(unit, Unit::Move { .. } | Unit::Enter { .. })
                && matches!(kind, ZoneKind::Exile | ZoneKind::Graveyard | ZoneKind::Hand)
        }
        ReplaceBy::IntoLibrary { place, .. } => {
            matches!(unit, Unit::Move { .. })
                && !matches!(place, mtg_cards::effect::Place::Below(_))
        }
        ReplaceBy::BattlefieldUnderYours => matches!(
            unit,
            Unit::Move {
                countered: true,
                ..
            }
        ),
        ReplaceBy::Tapped
        | ReplaceBy::Untapped
        | ReplaceBy::WithCounters { .. }
        | ReplaceBy::WithCountersAnd { .. }
        | ReplaceBy::Tribute(_)
        | ReplaceBy::Amplify(_)
        | ReplaceBy::MayWithCounters { .. }
        | ReplaceBy::PayLifeOrTapped(_)
        | ReplaceBy::TappedForCounters { .. }
        | ReplaceBy::RevealOrTapped(_)
        | ReplaceBy::R6007RevealOrControl { .. }
        | ReplaceBy::R109EntersAttached(_)
        | ReplaceBy::R612MayExchangeTextBoxes(_)
        | ReplaceBy::BeholdOrTapped(_)
        | ReplaceBy::R7071ExileTwoAsCopy { .. }
        | ReplaceBy::PayOrGraveyard { .. }
        | ReplaceBy::Devour { .. }
        | ReplaceBy::DayIfNeither
        | ReplaceBy::EntersPrepared
        | ReplaceBy::R122TappedAndAttacking
        | ReplaceBy::ChooseWord(_)
        | ReplaceBy::OpponentChooses(_)
        | ReplaceBy::UnderChosenOpponent
        | ReplaceBy::Riot
        | ReplaceBy::WithCounterOf(_)
        | ReplaceBy::WithCountersOf { .. }
        | ReplaceBy::WithKindsOn(_)
        | ReplaceBy::BecomesChoice(_)
        | ReplaceBy::Mill(_)
        | ReplaceBy::AsEntersWith { .. }
        | ReplaceBy::ChooseAfter { .. }
        | ReplaceBy::AsCopy { .. } => matches!(unit, Unit::Enter { .. }),
        ReplaceBy::AsEnters(_) => matches!(unit, Unit::Enter { .. } | Unit::Transform { .. }),
        ReplaceBy::R614EntersThen(_) => matches!(unit, Unit::Enter { .. }),
        ReplaceBy::R6603AttachToPlayer => matches!(unit, Unit::Transform { .. }),
        ReplaceBy::R114ChooseObject(_) => matches!(unit, Unit::Enter { .. } | Unit::Attach { .. }),
        ReplaceBy::Choose(_) => matches!(
            unit,
            Unit::Enter { .. } | Unit::Attach { .. } | Unit::Transform { .. }
        ),
        ReplaceBy::Instead(_) => !matches!(
            unit,
            Unit::Other | Unit::Attach { .. } | Unit::Transform { .. }
        ),
        ReplaceBy::Plus(_) => matches!(unit, Unit::Tokens { .. } | Unit::Move { .. }),
        ReplaceBy::UnderYourControl => matches!(unit, Unit::Tokens { .. } | Unit::Enter { .. }),
        ReplaceBy::InsteadNext(_) => {
            matches!(
                unit,
                Unit::Damage { .. }
                    | Unit::Draw { .. }
                    | Unit::Loss { .. }
                    | Unit::Move {
                        destroyed: true,
                        ..
                    }
            )
        }
        ReplaceBy::NextBatch(inner) => {
            matches!(unit, Unit::Enter { .. }) && applies_to(inner, unit)
        }
    }
}

/// The effects one of which applies next: one whose turn is first, and none whose turn is last while another waits, then
/// those that change who controls what enters, then those that make it a copy, then those of its own
/// object (`is_self`), then all (CR 616.1b, 616.1c, 614.15).
fn foremost(candidates: &[Candidate]) -> Vec<&Candidate> {
    let ranks: [fn(&Candidate) -> bool; 6] = [
        |c| c.turn == Turn::First,
        |c| matches!(c.action, Action::Replace(ReplaceBy::UnderChosenOpponent)),
        |c| matches!(c.action, Action::Replace(ReplaceBy::UnderYourControl)),
        |c| matches!(c.action, Action::Replace(ReplaceBy::AsCopy { .. })),
        |c| c.is_self,
        |c| c.turn != Turn::Last,
    ];
    ranks
        .iter()
        .map(|rank| candidates.iter().filter(|c| rank(c)).collect::<Vec<_>>())
        .find(|pool| !pool.is_empty())
        .unwrap_or_else(|| candidates.iter().collect())
}

/// The effects one of which applies next, and whether the affected player is asked which (CR 616.1).
fn order_of<'a>(state: &GameState, candidates: &'a [Candidate]) -> (Vec<&'a Candidate>, bool) {
    let pool = foremost(candidates);
    // Preventing all of it twice is the same whichever comes first.
    let alike = pool
        .iter()
        .all(|c| matches!(c.action, Action::Replace(ReplaceBy::Prevent)));
    let apart = pool.iter().all(|c| enters_apart(&c.action));
    // What taps the permanent and what has it enter untapped undo each other: whatever is applied last holds, in the order
    // its controller chooses (CR 616.1, the Spelunking ruling).
    let pool = ce7_tap_order::contested(pool, candidates);
    let contested = ce7_tap_order::is_contested(&pool);
    let asked =
        pool.len() > 1 && !alike && (!apart || contested) && !bc1a_alike::same_copies(state, &pool);
    (pool, asked)
}

/// Whether a player may decline the effect when it is its turn to apply.
const fn is_optional(action: &Action) -> bool {
    matches!(
        action,
        Action::Replace(
            ReplaceBy::Redirect { optional: true, .. }
                | ReplaceBy::IntoLibrary { optional: true, .. }
        )
    )
}

/// Whether the effect changes a part of the entering of its own: entering tapped or untapped, a choice made as it
/// enters and the counters it enters with, so the order is not a choice (a Thriving land is tapped and asks for a color).
const fn enters_apart(action: &Action) -> bool {
    matches!(
        action,
        Action::Replace(
            ReplaceBy::Tapped
                | ReplaceBy::Untapped
                | ReplaceBy::Choose(_)
                | ReplaceBy::WithCounters { .. }
                | ReplaceBy::WithCountersAnd { .. }
                | ReplaceBy::Tribute(_)
                | ReplaceBy::Amplify(_)
                | ReplaceBy::MayWithCounters { .. }
                | ReplaceBy::Devour { .. }
                | ReplaceBy::Riot
                | ReplaceBy::DayIfNeither
                | ReplaceBy::WithCounterOf(_)
                | ReplaceBy::WithCountersOf { .. }
                | ReplaceBy::WithKindsOn(_)
                | ReplaceBy::EntersPrepared
                | ReplaceBy::R122TappedAndAttacking
                | ReplaceBy::ChooseWord(_)
                | ReplaceBy::OpponentChooses(_)
                | ReplaceBy::UnderChosenOpponent
                | ReplaceBy::BecomesChoice(_)
                | ReplaceBy::Mill(_)
                | ReplaceBy::AsEnters(_)
                | ReplaceBy::AsEntersWith { .. }
                | ReplaceBy::ChooseAfter { .. }
                | ReplaceBy::R109EntersAttached(_)
                | ReplaceBy::R612MayExchangeTextBoxes(_)
                | ReplaceBy::R114ChooseObject(_)
        )
    )
}

/// What an effect does to the event.
#[derive(Debug, Clone)]
enum Action {
    Replace(ReplaceBy),
    /// The permanent is tapped, loses its damage and leaves combat instead of being destroyed (CR 701.19).
    Regenerate,
    /// The permanent loses a shield counter in place of the destruction or the damage (`shield_counter`).
    ShieldCounter,
    /// The cards of a merged token go to the zone, and not the token (`ce6_token_piles`).
    Ce6CardsTo(ZoneKind),
    /// The effects happen for the cards of a merged token, and the token goes where it was going (`ce6_token_piles`).
    Ce7CardsInstead(Vec<mtg_cards::effect::Effect>),
    /// The cards of a merged token go into their owner's library, and not the token (`ce6_token_piles`).
    Ce8CardsIntoLibrary(mtg_cards::effect::Place),
}

impl Action {
    /// Whether it deals damage to another recipient (CR 614.9).
    fn moves_damage(&self) -> bool {
        matches!(
            self,
            Action::Replace(
                ReplaceBy::Redirect { .. }
                    | ReplaceBy::RedirectUpTo { .. }
                    | ReplaceBy::RedirectCounted { .. }
            )
        )
    }

    /// Whether this prevents damage, which a rule can forbid.
    fn prevents(&self) -> bool {
        matches!(
            self,
            Action::Replace(
                ReplaceBy::Prevent
                    | ReplaceBy::PreventUpTo(_)
                    | ReplaceBy::PreventAmount(_)
                    | ReplaceBy::R615PreventOfEachSource(_)
                    | ReplaceBy::R110MayPreventAmount(_)
                    | ReplaceBy::PreventAtMost(_)
                    | ReplaceBy::PreventHalf
                    | ReplaceBy::PreventAnd(_)
                    | ReplaceBy::PreventedAnd(_)
                    | ReplaceBy::PreventCountedAnd { .. }
                    | ReplaceBy::PreventAllBut(_)
                    | ReplaceBy::PreventHalfNext
                    | ReplaceBy::PreventAllButNext(_)
            )
        )
    }

    /// Whether this does nothing to damage that can't be prevented: a prevention, but for one that also removes a counter
    /// or does something else besides, which still happens (CR 615.12).
    fn idle_on_unpreventable(&self) -> bool {
        self.prevents()
            && !matches!(
                self,
                Action::Replace(ReplaceBy::PreventRemovingCounter(_) | ReplaceBy::PreventAnd(_))
            )
    }
}

/// An effect that applies to an event, with who owns it.
#[derive(Debug, Clone)]
struct Candidate {
    origin: Origin,
    /// The object with the ability, or that made the shield.
    object: ObjectRef,
    controller: PlayerId,
    action: Action,
    is_self: bool,
    turn: Turn,
}

/// When an effect applies beside others to the same event, where the rules say so before a player chooses.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Turn {
    /// It replaces the drawing of several cards, which comes before each of the draws (CR 121.2, 121.6).
    First,
    Any,
    /// It changes the life lost to damage, which is known once the damage is (CR 120.4b, 120.4c).
    Last,
}

impl Turn {
    const fn of(when: &ReplaceWhen, unit: &Unit) -> Turn {
        match (when, unit) {
            (ReplaceWhen::R6603DrawsSeveral { .. }, _) => Turn::First,
            (
                ReplaceWhen::LifeLoss { .. } | ReplaceWhen::R1193LifeReducedTo { .. },
                Unit::Damage { .. },
            ) => Turn::Last,
            _ => Turn::Any,
        }
    }
}

/// How far the step has come.
enum Run {
    Ask(Decision),
    Done,
    /// Tokens a replacement added to the batch are entering, and the view the step reads lacks them
    /// (`r109_tokens_enter`): the step runs again with them in it.
    R109Restart(Vec<Event>),
}

/// A question that is asked, or the answer to it.
enum Asked<T> {
    Ask(Decision),
    Got(T),
}

/// What applying one effect needs: a question first, or it is applied.
enum Applied {
    Ask(Decision),
    Done,
}

/// Who puts some counters and whether an effect does (`Pass::putting`).
/// Whether the resolving object is a triggered ability that a keyword printed on its source's card adds, the keyword
/// named by its table name ("a modular triggered ability").
fn r113_resolving_keyword_trigger(state: &GameState, name: &str) -> bool {
    let Some(ability) = state
        .resolving()
        .and_then(|resolving| state.object(resolving.object))
        .and_then(GameObject::ability)
    else {
        return false;
    };
    let crate::abilities::AbilitySource::PrintedKeyword(at) = ability.origin() else {
        return false;
    };
    matches!(
        ability.rules(),
        mtg_cards::ability::Ability::Triggered { .. }
    ) && state
        .object(ability.source().id)
        .and_then(|source| crate::ability_reader::printed_rules(source.card()).nth(at))
        .is_some_and(|rule| {
            matches!(&**rule, mtg_cards::ability::Ability::Keyword(keyword)
                    if keyword.name() == name
                        || (matches!(keyword, mtg_cards::keyword::Keyword::Macro { .. })
                            && keyword.shown_name() == name))
        })
}

struct Putting {
    /// The player who puts them; none when no spell or ability, and no entering permanent, is behind them.
    player: Option<PlayerId>,
    /// A spell or ability (or the permanent that enters with them, or a move by hand) puts them, not a cost or a turn action.
    effect: bool,
}

/// The step's working state.
struct Pass<'a> {
    state: &'a GameState,
    sources: std::borrow::Cow<'a, [Source]>,
    shields: Vec<RuleEffect>,
    /// What the prevention shields that prevent a given amount still prevent, as the batch has used them so far.
    left: BTreeMap<EffectId, u32>,
    /// What a `ReplaceBy::R615PreventOfEachSource` has prevented of the damage each source deals in the batch, by the object
    /// that has the ability and the source of the damage.
    r615_prevented: BTreeMap<(ObjectId, ObjectId), u32>,
    /// The shields the batch used, in the order it used them.
    touched: Vec<EffectId>,
    /// The regeneration shields the batch used.
    spent: BTreeSet<EffectId>,
    /// The source whose damage each "next time" shield changed: all the damage it deals at once is that one time.
    next_source: BTreeMap<EffectId, ObjectId>,
    answers: std::slice::Iter<'a, (PlayerId, Choice)>,
    next_id: u64,
    slots: Vec<Slot>,
    draws_changed: bool,
    /// The players whose draws a replacement took the place of in this batch, once for each draw.
    r109_replaced: Vec<PlayerId>,
    /// What the replacement of a permanent sent into exile, each with that permanent.
    clread27_exiled: Vec<(ObjectRef, ObjectId, Option<crate::ce6_linked::Origin>)>,
    /// The commanders put into the command zone in place of being drawn: the draws after them take the cards below.
    pulled: Vec<ObjectId>,
    /// The objects that activated an ability in this batch: what they pay is a cost, not an effect.
    activated: Vec<ObjectId>,
    /// Who puts the counters of the batch, and whether a resolving spell or ability (an effect) does.
    putter: Option<(PlayerId, bool)>,
    /// The tokens the batch creates, which exist in the view the step reads (`r109_tokens_enter`).
    r109_tokens: Vec<ObjectId>,
    /// The events the passes over the draws inside a replacement's steps made, which this pass leaves as they are
    /// (`r114_inner_draws`).
    r114_settled: Vec<Event>,
    /// The damage prevented so far whose steps are still to come (`follow_prevention`).
    prevented: Vec<after_prevention::Prevented>,
    /// The attacking tokens an effect added to the batch (`ce7_added_attackers`).
    ce7_added: Vec<ObjectId>,
    /// What the players see before the question the step stops at (`r5504_look`).
    r5504_first: Vec<Event>,
    /// The place of the slot the step is at, which a question is about.
    clw_at: usize,
    /// Each token an effect made once more, before the one made beside it (`mp1_named_tokens`).
    twins: Vec<(ObjectId, ObjectId)>,
    /// What the question of the order of effects the step stops at is about (`replace_results`).
    about: Vec<Subject>,
    /// The last permanent judged as it will be on the battlefield (`mp6_as_entered`): each effect asks it again.
    judged: std::cell::RefCell<Option<mp6_entering::Judged>>,
}

impl Pass<'_> {
    /// Notes that the question about to be asked is about the slots in `asked`.
    fn ask_about(&mut self, asked: std::ops::Range<usize>) {
        let slots = self.slots.get(asked).unwrap_or_default();
        self.about = slots
            .iter()
            .filter_map(|slot| match &slot.item {
                Item::One(event) => Subject::of(event),
                Item::Tokens(run) => run.first().map(|token| Subject::Tokens(token.controller)),
            })
            .collect();
    }

    /// Notes the objects that activated an ability in the batch and the next id the batch has not given.
    fn prime(&mut self) {
        self.activated = self
            .slots
            .iter()
            .filter_map(|slot| match &slot.item {
                Item::One(Event::AbilityActivated { source, .. }) => Some(source.id),
                _ => None,
            })
            .collect();
        self.next_id = self
            .slots
            .iter()
            .filter_map(|slot| match &slot.item {
                Item::Tokens(run) => run.iter().map(|token| token.object.get()).max(),
                // An ability the batch puts on the stack or another object it makes already holds its id (an activation
                // whose sacrifice a replacement turns into a token); the ids an event names below the next are old ones.
                Item::One(event) => event.touched_objects().iter().map(|id| id.get()).max(),
            })
            .fold(self.next_id, |all, id| all.max(id + 1));
    }

    fn unit(&self, item: &Item) -> Unit {
        let state = self.state;
        let event = match item {
            Item::Tokens(run) => {
                return Unit::Tokens {
                    controller: run[0].controller,
                };
            }
            Item::One(event) => event,
        };
        if let Some((object, controller)) = entering(state, event) {
            return Unit::Enter {
                object,
                controller: self.entering_under(object, controller),
            };
        }
        if let Some((object, from, to)) = moving(state, event) {
            return Unit::Move {
                object,
                from,
                to,
                discard: discards(event),
                destroyed: destruction(item).is_some(),
                countered: matches!(
                    event,
                    Event::ResolutionEnded {
                        outcome: ResolutionOutcome::Countered,
                        ..
                    } | Event::ZoneChanged {
                        cause: ZoneCause::Countered,
                        ..
                    }
                ),
                resolved: matches!(event, Event::SpellResolved { .. }),
            };
        }
        match event {
            Event::DamageDealt {
                source,
                target,
                amount,
                form,
                ..
            } => Unit::Damage {
                source: *source,
                target: *target,
                loses_life: matches!(target, DamageTarget::Player(_))
                    && form.life_lost(*amount) > 0,
            },
            Event::LifeLost { player, .. } => Unit::LifeLoss { player: *player },
            Event::CountersChanged(CountersChanged { on, counter, delta }) if *delta > 0 => {
                Unit::Counters {
                    on: *on,
                    counter: counter.clone(),
                    by: None,
                }
            }
            Event::LifeGained { player, .. } => Unit::Life { player: *player },
            Event::Attached { object, .. } => Unit::Attach { object: *object },
            Event::Transformed { object, face } => Unit::Transform {
                object: *object,
                face: *face,
            },
            // Nothing replaces a concession (CR 104.3a), and a game somebody wins ends at once (CR 104.2b).
            Event::PlayerLost { player, reason } if !rul5_first_win::ends_at_once(reason) => {
                Unit::Loss { player: *player }
            }
            Event::PermanentUntapped { object }
                if self.state.turn().step() == crate::turn::Step::Untap
                    && self.state.object(*object).is_some_and(|untapping| {
                        self.state
                            .is_active(controller_of_object(self.state, untapping))
                    }) =>
            {
                Unit::R115Untap { object: *object }
            }
            Event::StepBegan { step } => Unit::R115StepBegins { step: *step },
            Event::LifePaid { player, amount, .. } => Unit::R115LifePay {
                player: *player,
                amount: *amount,
            },
            Event::CardDrawn { player, .. } | Event::DrewFromEmptyLibrary { player } => {
                Unit::Draw { player: *player }
            }
            _ => Unit::Other,
        }
    }

    /// Who an object that enters comes in under: the player an `Entered` event of this batch names, else `default`.
    fn entering_under(&self, object: ObjectId, default: PlayerId) -> PlayerId {
        self.slots
            .iter()
            .find_map(|slot| match &slot.item {
                Item::One(Event::Entered {
                    object: entered,
                    controller,
                    ..
                }) if *entered == object => Some(*controller),
                _ => None,
            })
            .unwrap_or(default)
    }

    /// Who puts the counters the batch gives `on`, and whether an effect does: a permanent that enters with them is
    /// given them by its own controller (CR 614.1c, and the loyalty of CR 306.5b), an effect as far as the replacements
    /// go; the loyalty a planeswalker pays to activate an ability is the activator's cost, which is no effect (CR 606.4);
    /// the rest is put by the cause of the batch. A batch no spell or ability caused (a move by hand) counts as an effect.
    fn putting(&self, on: Target) -> Putting {
        let Target::Object(named) = on else {
            return self.caused_putting();
        };
        if let Some(controller) = self.entering_controller(named.id) {
            return Putting {
                player: Some(controller),
                effect: true,
            };
        }
        if self.activated.contains(&named.id) {
            return Putting {
                effect: false,
                ..self.caused_putting()
            };
        }
        self.caused_putting()
    }

    /// The putting of what the cause of the batch does to its targets.
    fn caused_putting(&self) -> Putting {
        Putting {
            player: self.putter.map(|(player, _)| player),
            effect: self.putter.is_none_or(|(_, resolving)| resolving),
        }
    }

    /// The player an object that enters in this batch comes in under.
    fn entering_controller(&self, object: ObjectId) -> Option<PlayerId> {
        self.slots.iter().find_map(|slot| {
            let Item::One(event) = &slot.item else {
                return None;
            };
            let (entered, controller) = entering(self.state, event)?;
            (entered == object).then(|| self.entering_under(entered, controller))
        })
    }

    /// Whether counters put on `target` are put on a player or on a permanent, as it is once the batch has moved it: a card
    /// put into exile with a counter is no permanent, and no effect that changes counters speaks of one (CR 110.1, 122.1).
    fn on_permanent(&self, target: Target) -> bool {
        let Target::Object(named) = target else {
            return true;
        };
        if self.entering_controller(named.id).is_some() {
            return true;
        }
        let leaves = self.slots.iter().any(|slot| {
            matches!(&slot.item, Item::One(Event::ZoneChanged { object, .. }) if *object == named.id)
        });
        let in_play = |object: &GameObject| object.zone() == Zone::Battlefield;
        !leaves && self.state.object(named.id).is_none_or(in_play)
    }

    fn reference(&self, id: ObjectId) -> Option<ObjectRef> {
        self.state.object(id).map(GameObject::reference)
    }

    /// Whether combat damage is being dealt: the damage steps with nothing resolving.
    fn combat_damage(&self) -> bool {
        in_combat_damage(self.state)
    }

    /// Whether the effect names the target `target`.
    fn includes(
        &self,
        scope: &Scope<'_>,
        named: &Ref,
        target: Target,
    ) -> Result<bool, EngineError> {
        Ok(match (named, target) {
            (Ref::Union(parts), _) => {
                for part in parts {
                    if self.includes(scope, part, target)? {
                        return Ok(true);
                    }
                }
                false
            }
            (Ref::Each(selector), Target::Object(object)) => match self.reference(object.id) {
                // A permanent that enters is judged as the permanent it becomes (CR 614.12): it is still in the zone it
                // comes from, which "a permanent you control" does not name.
                Some(reference) if self.entering_controller(object.id).is_some() => {
                    let judged = self.mp6_as_entered(object.id);
                    let scope = &Scope {
                        state: judged.as_ref().unwrap_or(self.state),
                        ..scope.clone()
                    };
                    let reference = scope
                        .state
                        .object(object.id)
                        .map_or(reference, GameObject::reference);
                    let on_battlefield = Pred::In(ZoneKind::Battlefield);
                    let entered = Selector(
                        selector
                            .0
                            .iter()
                            .filter(|pred| **pred != on_battlefield)
                            .cloned()
                            .collect(),
                    );
                    scope.selects(&entered, reference)?
                }
                Some(reference) => scope.selects(selector, reference)?,
                None => false,
            },
            (Ref::Each(_), Target::Player(_)) => false,
            (named, Target::Player(player)) => scope.refs(named)?.contains(&Target::Player(player)),
            (named, Target::Object(object)) => scope
                .refs(named)?
                .iter()
                .any(|found| matches!(found, Target::Object(other) if other.id == object.id)),
        })
    }

    /// Whether the effect replaces this event.
    fn matches(
        &self,
        source: &Source,
        when: &ReplaceWhen,
        unit: &Unit,
    ) -> Result<bool, EngineError> {
        self.matches_for((source.controller, source.object), when, unit)
    }

    /// Whether the effect of this controller and source object replaces this event.
    #[allow(clippy::too_many_lines)]
    fn matches_for(
        &self,
        (controller, object): (PlayerId, ObjectRef),
        when: &ReplaceWhen,
        unit: &Unit,
    ) -> Result<bool, EngineError> {
        self.r109_matches_bound((controller, object), &BTreeMap::new(), when, unit)
    }

    /// Whether the effect replaces this event, its `Ref::Target`s read from the names `bound` holds (a shield that fixed
    /// the targets of the ability that made it).
    #[allow(clippy::too_many_lines)]
    fn r109_matches_bound(
        &self,
        (controller, object): (PlayerId, ObjectRef),
        bound: &crate::resolve::Bindings,
        when: &ReplaceWhen,
        unit: &Unit,
    ) -> Result<bool, EngineError> {
        let scope = Scope {
            bindings: bound,
            ..Scope::announcing(self.state, controller, object)
        };
        Ok(match (when, unit) {
            (ReplaceWhen::TokenCreation { controller, .. }, Unit::Tokens { controller: made }) => {
                scope.players(controller)?.contains(made)
            }
            (
                ReplaceWhen::Damage {
                    to,
                    source: from,
                    combat,
                },
                Unit::Damage {
                    source: dealer,
                    target,
                    ..
                },
            ) => {
                if combat.is_some_and(|wanted| wanted != self.combat_damage()) {
                    return Ok(false);
                }
                if !from.is_empty() {
                    let mut scope = scope.clone();
                    let Some(reference) = self.dealer(&mut scope, *dealer) else {
                        return Ok(false);
                    };
                    r6097_judged(self.state, &mut scope, reference);
                    if !scope.selects(from, reference)? {
                        return Ok(false);
                    }
                }
                match to {
                    None => true,
                    Some(to) => {
                        let hit = match target {
                            DamageTarget::Player(player) => Target::Player(*player),
                            DamageTarget::Object(object) => match self.reference(*object) {
                                Some(reference) => Target::Object(reference),
                                None => return Ok(false),
                            },
                        };
                        self.includes(&scope, to, hit)?
                    }
                }
            }
            (
                ReplaceWhen::R6001DamageBetweenChosen,
                Unit::Damage {
                    source: dealer,
                    target,
                    ..
                },
            ) => {
                let chosen = scope.players(&Ref::Chosen)?;
                let Some(dealer) = self.state.object(*dealer) else {
                    return Ok(false);
                };
                let by = controller_of_object(self.state, dealer);
                let hit = match target {
                    DamageTarget::Player(player) => *player,
                    DamageTarget::Object(object) => match self.state.object(*object) {
                        Some(object) => controller_of_object(self.state, object),
                        None => return Ok(false),
                    },
                };
                by != hit && chosen.contains(&by) && chosen.contains(&hit)
            }
            (
                ReplaceWhen::R117CreaturesSharingColor,
                Unit::Damage {
                    source: dealer,
                    target: DamageTarget::Object(hit),
                    ..
                },
            ) => {
                // Both are judged with their characteristics as the damage would be dealt (CR 613).
                let colors = |id: ObjectId| {
                    crate::characteristics::characteristics(self.state, id)
                        .filter(crate::characteristics::Characteristics::is_creature)
                        .map(|chars| chars.colors)
                };
                dealer != hit
                    && matches!((colors(*dealer), colors(*hit)), (Some(mine), Some(theirs))
                        if mine.iter().any(|color| theirs.contains(color)))
            }
            (
                ReplaceWhen::R6105Uncycled { what },
                Unit::Move {
                    object,
                    to: Zone::Graveyard(_),
                    discard,
                    ..
                },
            ) => {
                let Some(reference) = self.reference(*object) else {
                    return Ok(false);
                };
                // A cycled card's discard is logged with its `Cycled` in the same batch (`cast`).
                let cycled = *discard
                    && self.slots.iter().any(|slot| {
                        matches!(&slot.item, Item::One(Event::Cycled { object: card, .. }) if card == object)
                    });
                !cycled && scope.selects(what, reference)?
            }
            (
                ReplaceWhen::ZoneChange { what, from, to },
                Unit::Move {
                    object,
                    from: left,
                    to: entered,
                    ..
                },
            ) => {
                let Some(reference) = self.reference(*object) else {
                    return Ok(false);
                };
                from.is_none_or(|kind| zone_kind(*left) == kind)
                    && to.is_none_or(|kind| zone_kind(*entered) == kind)
                    && scope.selects(what, reference)?
            }
            (
                ReplaceWhen::CountersPut {
                    on,
                    counter,
                    by,
                    effect,
                    r113_keyword,
                },
                Unit::Counters {
                    on: put,
                    counter: kind,
                    by: put_by,
                },
            ) => {
                if let Some(keyword) = r113_keyword
                    && !r113_resolving_keyword_trigger(self.state, keyword)
                {
                    return Ok(false);
                }
                if !self.on_permanent(*put) {
                    return Ok(false);
                }
                let putting = self.putting(*put);
                let putting = Putting {
                    player: put_by.or(putting.player),
                    ..putting
                };
                let putter_fits = match (by, putting.player) {
                    (None, _) => true,
                    (Some(by), Some(player)) => scope.players(by)?.contains(&player),
                    (Some(_), None) => false,
                };
                let effect_fits = !*effect || putting.effect;
                putter_fits
                    && effect_fits
                    && counter.as_ref().is_none_or(|wanted| wanted == kind)
                    && match on {
                        None => true,
                        Some(on) => self.includes(&scope, on, *put)?,
                    }
            }
            (
                ReplaceWhen::LifeLoss { who } | ReplaceWhen::R1193LifeReducedTo { who, .. },
                Unit::LifeLoss { player }
                | Unit::Damage {
                    target: DamageTarget::Player(player),
                    loses_life: true,
                    ..
                },
            ) => scope.players(who)?.contains(player),
            (ReplaceWhen::R115BeginStep { step, whose }, Unit::R115StepBegins { step: began }) => {
                crate::resolve::prim::r115_engine_step(*step) == *began
                    && self.state.active_player().is_some_and(|active| {
                        scope
                            .players(whose)
                            .is_ok_and(|named| named.contains(&active))
                    })
            }
            (ReplaceWhen::R115LifePay { who }, Unit::R115LifePay { player, amount }) => {
                scope.players(who)?.contains(player)
                    && self.state.zone(Zone::Library(*player)).len() >= *amount as usize
            }
            // Life paid is life lost (CR 119.4).
            (ReplaceWhen::LifeLoss { who }, Unit::R115LifePay { player, .. })
            | (ReplaceWhen::LifeGain { who, .. }, Unit::Life { player })
            | (ReplaceWhen::LoseGame { who }, Unit::Loss { player })
            | (ReplaceWhen::Draw { who, .. }, Unit::Draw { player }) => {
                scope.players(who)?.contains(player)
            }
            (ReplaceWhen::R111DrawBy { who, kind, what }, Unit::Draw { player }) => {
                scope.players(who)?.contains(player)
                    && r111_draw_cause::r111_drawn_by(self.state, &scope, *kind, what)?
            }
            (ReplaceWhen::R6603DrawsSeveral { who, at_least }, Unit::Draw { player }) => {
                self.r6603_draws_of(*player).len() >= *at_least as usize
                    && scope.players(who)?.contains(player)
            }
            (
                ReplaceWhen::Discarded { what, by, effect },
                Unit::Move {
                    object,
                    to: Zone::Graveyard(_),
                    discard: true,
                    ..
                },
            ) => {
                let Some(reference) = self.reference(*object) else {
                    return Ok(false);
                };
                let cause_fits = match (by, self.putter) {
                    (None, _) => true,
                    (Some(by), Some((player, _))) => scope.players(by)?.contains(&player),
                    (Some(_), None) => false,
                };
                // A discard to pay a cost or for the hand size is no effect's (Library of Leng ruling).
                let effect_fits = !*effect || self.putter.is_some_and(|(_, resolving)| resolving);
                cause_fits && effect_fits && scope.selects(what, reference)?
            }
            (
                ReplaceWhen::R115CounteredBy { what, by },
                Unit::Move {
                    object,
                    countered: true,
                    ..
                },
            ) => {
                let Some(reference) = self.reference(*object) else {
                    return Ok(false);
                };
                let countering = match self.putter {
                    Some((player, true)) => scope.players(by)?.contains(&player),
                    _ => false,
                };
                countering && scope.selects(what, reference)?
            }
            (
                ReplaceWhen::Destroyed { what },
                Unit::Move {
                    object,
                    destroyed: true,
                    ..
                },
            )
            | (
                ReplaceWhen::Countered { what },
                Unit::Move {
                    object,
                    countered: true,
                    ..
                },
            )
            | (
                ReplaceWhen::R6503Resolves { what },
                Unit::Move {
                    object,
                    from: Zone::Stack,
                    to: Zone::Graveyard(_),
                    resolved: true,
                    ..
                },
            )
            | (ReplaceWhen::BecomesAttached { what }, Unit::Attach { object })
            | (ReplaceWhen::R6603Transforms { what }, Unit::Transform { object, .. })
            | (ReplaceWhen::R115UntapStep { what }, Unit::R115Untap { object }) => {
                let Some(reference) = self.reference(*object) else {
                    return Ok(false);
                };
                scope.selects(what, reference)?
            }
            (
                ReplaceWhen::Enters { what },
                Unit::Enter {
                    object: entered, ..
                },
            ) => {
                let Some(reference) = self.reference(*entered) else {
                    return Ok(false);
                };
                if let Some(selected) =
                    self.mp6_selects_entered((controller, object), bound, what, *entered)?
                {
                    selected
                } else {
                    let mut scope = scope.clone();
                    scope.ce6_land_played = self.ce6_land_played(*entered);
                    scope.selects(what, reference)?
                }
            }
            (ReplaceWhen::ZoneChange { .. }, Unit::Enter { object, .. }) => {
                self.bars_entering(&scope, when, *object)?
            }
            (ReplaceWhen::R614PutOnto { what, by }, Unit::Enter { object, controller }) => {
                let Some(reference) = self.reference(*object) else {
                    return Ok(false);
                };
                let putter = r614_enters_then::r614_putter(self.state, *object, *controller);
                scope.selects(what, reference)? && scope.players(by)?.contains(&putter)
            }
            _ => false,
        })
    }

    /// Whether the damage the slot holds can't be prevented: the damage itself says so, or a rule about its source does.
    fn unpreventable(&self, slot: &Slot, unit: &Unit) -> bool {
        matches!(
            slot.item,
            Item::One(Event::DamageDealt {
                unpreventable: true,
                ..
            })
        ) || matches!(
            unit,
            Unit::Damage { source, .. } if damage_cant_be_prevented(self.state, *source, self.combat_damage())
        ) || self.stays(unit)
    }

    /// Whether the damage can't be prevented or dealt instead to another recipient.
    fn stays(&self, unit: &Unit) -> bool {
        matches!(
            unit,
            Unit::Damage { source, target: DamageTarget::Object(to), .. }
                if damage_stays_on(self.state, *source, *to)
        )
    }

    /// The effects that apply to the item and have not been applied to it, in the order of their addresses.
    #[allow(clippy::too_many_lines)]
    fn candidates(&self, at: usize) -> Result<Vec<Candidate>, EngineError> {
        let slot = &self.slots[at];
        let mut unit = self.unit(&slot.item);
        if let Unit::Counters { by, .. } = &mut unit {
            *by = self.damage_putter(at);
        }
        if unit == Unit::Other || slot.frozen {
            return Ok(Vec::new());
        }
        // A destruction is replaced by a regeneration shield or a shield counter before anything else applies to the permanent's move, but
        // for umbra armor, which is the other way to save it (CR 616.1).
        let regeneration = self.regeneration_candidate(&slot.item);
        let shield_counter = self.shield_counter_candidate(slot, &unit);
        let saved = regeneration.is_some()
            || (shield_counter.is_some() && !matches!(unit, Unit::Damage { .. }));
        let unpreventable = self.unpreventable(slot, &unit);
        if !unpreventable
            && let Unit::Damage { source, target, .. } = &unit
            && let Some(protection) = self.protection_candidate(*source, *target)
        {
            return Ok(vec![protection]);
        }
        let mut found: Vec<Candidate> = Vec::new();
        let mut consider = |step: &Pass<'_>,
                            source: &Source,
                            into: bool|
         -> Result<(), EngineError> {
            let Ability::Replacement {
                when,
                by,
                condition,
                ..
            } = &*source.ability
            else {
                return Ok(());
            };
            let origin = if source.copied {
                Origin::Copied(source.address)
            } else if matches!(by, ReplaceBy::Dredge(_)) {
                Origin::Dredge(source.address)
            } else {
                Origin::Ability(source.address)
            };
            if matches!(when, ReplaceWhen::R6603Transforms { .. }) != into
                || mp6_entering::mp6_own_group(source.object.id, when, &unit)
                || slot.applied.contains(&origin)
                || found.iter().any(|c| c.origin == origin)
                || !applies_to(by, &unit)
                || (saved && !matches!(by, ReplaceBy::UmbraArmor | ReplaceBy::Regenerate))
                || (matches!(by, ReplaceBy::Regenerate)
                    // A permanent that is buried can't be regenerated (CR 701.19c).
                    && destroyed(&slot.item).is_none_or(|object| {
                        crate::rules::cant_be_regenerated(step.state, object)
                    }))
                || (unpreventable && Action::Replace(by.clone()).idle_on_unpreventable())
                || matches!(by, ReplaceBy::Dredge(cards) if !step.can_dredge(at, source.object.id, *cards))
                || !(step.c6_blk_matches(at, source, when, &unit)?
                    || step.ce6_takes_the_cards(at, source, &unit)?)
                || !step.r1193_reaches(at, when, &unit)
                || !step.r5517_caused_own(at, when, &unit)
                || (r5515_returns_as_new(step.state, source, &unit)
                    && !step.r109_is_entering_token(source.object.id))
                || (matches!(by, ReplaceBy::UnderYourControl)
                    && !step.r5517_from_opponent(source.controller, &unit))
            {
                return Ok(());
            }
            if let Some(condition) = condition {
                // A player draws one card at a time (CR 121.2): "while you have no cards in hand" is judged after the
                // draws of the batch before this one.
                let drawn = matches!(unit, Unit::Draw { .. })
                    .then(|| step.lg1_before_draw(at))
                    .flatten();
                let scope = Scope::announcing(
                    drawn.as_ref().unwrap_or(step.state),
                    source.controller,
                    source.object,
                );
                if !scope.holds(condition)? {
                    return Ok(());
                }
            }
            let Some(by) = step.r304c_fixed(at, by, source)? else {
                return Ok(());
            };
            let action = match by {
                ReplaceBy::MoveTo(kind) if step.ce6_takes_the_cards(at, source, &unit)? => {
                    Action::Ce6CardsTo(kind)
                }
                ReplaceBy::Instead(effects) if step.ce6_takes_the_cards(at, source, &unit)? => {
                    Action::Ce7CardsInstead(effects)
                }
                ReplaceBy::IntoLibrary {
                    place,
                    optional: false,
                    ..
                } if step.ce6_takes_the_cards(at, source, &unit)? => {
                    Action::Ce8CardsIntoLibrary(place)
                }
                by => Action::Replace(by),
            };
            found.push(Candidate {
                origin,
                object: source.object,
                controller: source.controller,
                action,
                is_self: is_self(when),
                turn: Turn::of(when, &unit),
            });
            Ok(())
        };
        for source in self.sources.iter() {
            consider(self, source, false)?;
        }
        for own in self.r6603_turned_up(&unit) {
            consider(self, &own, true)?;
        }
        // The card that enters is not in play yet: the effects it prints about its own entering work from wherever it is.
        // A card put onto the battlefield face down has no abilities as it enters (CR 708.2), so what it prints about its
        // own entering does not apply.
        if let Unit::Enter { object, controller } = &unit
            && let Some(card) = self.state.object(*object)
            && (card.zone() != Zone::Battlefield || self.r109_is_entering_token(*object))
            && !enters_face_down(&slot.item)
        {
            for (address, rules, copied) in self.own_abilities(*object) {
                let own = Source {
                    address,
                    ability: rules,
                    controller: *controller,
                    object: card.reference(),
                    copied,
                };
                if matches!(
                    &*own.ability,
                    Ability::Replacement {
                        when: ReplaceWhen::Enters { .. },
                        ..
                    }
                ) {
                    consider(self, &own, false)?;
                }
            }
        }
        found.extend(shield_counter);
        if saved {
            found.extend(regeneration);
            found.sort_by_key(|candidate| candidate.origin);
            return Ok(found);
        }
        // A shield that deals the damage elsewhere prevents nothing, so it works on damage that can't be prevented.
        let mut shields = self.shield_candidates(slot, &unit)?;
        shields.retain(|shield| !unpreventable || !shield.action.idle_on_unpreventable());
        found.extend(shields);
        if self.stays(&unit) {
            found.retain(|candidate| !candidate.action.moves_damage());
        }
        if matches!(&unit, Unit::Move { .. }) {
            found.extend(self.move_rule_candidates(slot));
        }
        found.extend(self.commander_candidates(at, &unit));
        found.extend(self.junkyard_candidate(&unit));
        found.extend(self.satchel_candidate(&unit));
        found.extend(self.rule_flip_candidate(at, &unit));
        found.extend(self.r401_rider_candidates(slot, &unit));
        found.sort_by_key(|candidate| candidate.origin);
        Ok(found)
    }

    /// The rules about a move that are no abilities: the exile of a spell that leaves the stack, buyback, an
    /// Adventure, rebound and the death shields.
    fn move_rule_candidates(&self, slot: &Slot) -> Vec<Candidate> {
        // "Then exile this spell" of paradigm is the last instruction of the spell and no replacement: no move is left for
        // flashback or a permission to exile it from.
        if let Some(paradigm) = self.paradigm_candidate(slot) {
            return vec![paradigm];
        }
        // "Exile that card instead of putting it into your graveyard as it resolves" may be applied before the exile of
        // flashback: the player orders them (CR 616.1). Beside any other effect the exile of flashback goes first, the
        // result being the same.
        let instead = self.r6503_resolves_instead(slot);
        let from_stack = self
            .exile_from_stack_candidate(slot)
            .map(|exile| Candidate {
                is_self: instead.is_empty(),
                ..exile
            });
        [
            from_stack,
            self.buyback_candidate(slot),
            self.adventure_candidate(slot),
            self.rebound_candidate(slot),
            self.finality_candidate(slot),
        ]
        .into_iter()
        .flatten()
        .chain(self.c7_untap_dies(slot))
        .chain(instead)
        .collect()
    }

    /// The card the draw at `at` takes: the one the event names, or once a draw of the batch was changed, the top card
    /// that the draws before it and the commanders pulled into the command zone leave.
    fn drawn_at(&self, at: usize) -> Option<ObjectId> {
        let Item::One(Event::CardDrawn { player, object }) = &self.slots[at].item else {
            return None;
        };
        if !self.draws_changed {
            return Some(*object);
        }
        self.library_at(at, *player).first().copied()
    }

    /// The exile of a spell cast for its flashback cost or by aftermath that leaves the stack, when it has not been applied.
    fn exile_from_stack_candidate(&self, slot: &Slot) -> Option<Candidate> {
        if slot.applied.contains(&Origin::Flashback) || !leaves_stack_exiled(self.state, &slot.item)
        {
            return None;
        }
        let Unit::Move { object, .. } = self.unit(&slot.item) else {
            return None;
        };
        let spell = self.state.object(object)?;
        Some(Candidate {
            origin: Origin::Flashback,
            object: spell.reference(),
            controller: spell.controller(),
            action: Action::Replace(ReplaceBy::MoveTo(ZoneKind::Exile)),
            is_self: true,
            turn: Turn::Any,
        })
    }

    /// The exile of a spell with rebound that resolved after it was cast from a hand, when it has not been applied.
    fn rebound_candidate(&self, slot: &Slot) -> Option<Candidate> {
        if slot.applied.contains(&Origin::Rebound) || !exiles_by_rebound(self.state, &slot.item) {
            return None;
        }
        let Item::One(Event::SpellResolved { object }) = &slot.item else {
            return None;
        };
        let spell = self.state.object(*object)?;
        Some(Candidate {
            origin: Origin::Rebound,
            object: spell.reference(),
            controller: spell.controller(),
            action: Action::Replace(ReplaceBy::MoveTo(ZoneKind::Exile)),
            // The rule is no effect of the spell, so a replacement of the graveyard move (Rest in Peace) is ordered with it (CR 616.1).
            is_self: false,
            turn: Turn::Any,
        })
    }

    /// The exile of a card spell with paradigm that resolved, when it has not been applied.
    fn paradigm_candidate(&self, slot: &Slot) -> Option<Candidate> {
        if slot.applied.contains(&Origin::Paradigm) || !exiles_by_paradigm(self.state, &slot.item) {
            return None;
        }
        let Item::One(Event::SpellResolved { object }) = &slot.item else {
            return None;
        };
        let spell = self.state.object(*object)?;
        Some(Candidate {
            origin: Origin::Paradigm,
            object: spell.reference(),
            controller: spell.controller(),
            action: Action::Replace(ReplaceBy::MoveTo(ZoneKind::Exile)),
            // "Then exile this spell" is an effect of the spell itself, so it applies before other replacements.
            is_self: true,
            turn: Turn::Any,
        })
    }

    /// The exile of a spell that resolved as an Adventure, or the shuffle of one that resolved as an Omen, when it has not been applied.
    fn adventure_candidate(&self, slot: &Slot) -> Option<Candidate> {
        let Item::One(event @ Event::SpellResolved { object }) = &slot.item else {
            return None;
        };
        let spell = self.state.object(*object)?;
        let adventure = spell.kind() == ObjectKind::Card
            && spell.whole_card().layout == Layout::Adventure
            && spell.face() == Some(1);
        // An Omen has the layout of an Adventure and is shuffled away instead (CR 720.3d).
        let omen = spell.card().subtypes.iter().any(|kind| kind.0 == "Omen");
        let origin = if omen {
            Origin::Omen
        } else {
            Origin::Adventure
        };
        if slot.applied.contains(&origin) || !adventure || entering(self.state, event).is_some() {
            return None;
        }
        Some(Candidate {
            origin,
            object: spell.reference(),
            controller: spell.controller(),
            action: Action::Replace(if omen {
                ReplaceBy::IntoLibrary {
                    place: mtg_cards::effect::Place::Shuffled,
                    reveal: false,
                    optional: false,
                }
            } else {
                ReplaceBy::MoveTo(ZoneKind::Exile)
            }),
            // The rule is no effect of the spell, so a replacement of the graveyard move (Rest in Peace) is ordered with it (CR 616.1).
            is_self: false,
            turn: Turn::Any,
        })
    }

    /// The command zone in place of a hand or a library for a commander, when its owner has not been asked yet
    /// (CR 903.9b). A draw puts the card into a hand, so a commander that would be drawn is offered it too. Each
    /// commander card of a merged permanent that moves is offered it alone, for the zone that card goes to (CR 729.3).
    fn commander_candidates(&self, at: usize, unit: &Unit) -> Vec<Candidate> {
        let (object, to) = match unit {
            Unit::Move { object, to, .. } => (*object, *to),
            Unit::Draw { player } => match self.drawn_at(at) {
                Some(drawn) => (drawn, Zone::Hand(*player)),
                None => return Vec::new(),
            },
            _ => return Vec::new(),
        };
        let Some(moving) = self.state.object(object) else {
            return Vec::new();
        };
        let cards = if moving.merged().is_some() {
            crate::merged::commander_cards(self.state, moving)
                .into_iter()
                .map(|(id, counter)| {
                    let goes = self.parted_in_batch(object, id).unwrap_or(to);
                    (ObjectRef { id, counter }, goes)
                })
                .collect()
        } else if self.state.is_commander(object) {
            vec![(moving.reference(), to)]
        } else {
            Vec::new()
        };
        if !self.state.is_alive(moving.owner()) {
            return Vec::new();
        }
        cards
            .into_iter()
            .filter(|(card, goes)| {
                matches!(goes, Zone::Hand(_) | Zone::Library(_))
                    && !self.slots[at].applied.contains(&Origin::Commander(card.id))
            })
            .map(|(card, _)| Candidate {
                origin: Origin::Commander(card.id),
                object: card,
                controller: moving.owner(),
                action: Action::Replace(ReplaceBy::MoveTo(ZoneKind::Command)),
                // The rule is no effect of the commander, so it is ordered with the others (CR 616.1).
                is_self: false,
                turn: Turn::Any,
            })
            .collect()
    }

    /// The command zone in place of a hand, a library or a graveyard for an Attraction card (CR 717.6). It may apply again
    /// to the same event (an exception to CR 614.5), so it is never marked as applied.
    fn junkyard_candidate(&self, unit: &Unit) -> Option<Candidate> {
        let Unit::Move { object, to, .. } = unit else {
            return None;
        };
        crate::un33_attractions::junkyard(self.state, *object, *to)?;
        let moving = self.state.object(*object)?;
        Some(Candidate {
            origin: Origin::Junkyard(*object),
            object: moving.reference(),
            controller: moving.owner(),
            action: Action::Replace(ReplaceBy::MoveTo(ZoneKind::Command)),
            // The rule is no effect of the card, so it is ordered with the others (CR 616.1).
            is_self: false,
            turn: Turn::Any,
        })
    }

    /// The Satchel in place of any zone but the battlefield for a reusable Satchel card that leaves the stack or the
    /// battlefield (`satchel.rs`).
    fn satchel_candidate(&self, unit: &Unit) -> Option<Candidate> {
        let Unit::Move {
            object, from, to, ..
        } = unit
        else {
            return None;
        };
        crate::satchel::returns_to(self.state, *object, *from, *to)?;
        let moving = self.state.object(*object)?;
        Some(Candidate {
            origin: Origin::Satchel(*object),
            object: moving.reference(),
            controller: moving.owner(),
            action: Action::Replace(ReplaceBy::MoveTo(ZoneKind::Command)),
            // The rule is no effect of the card, so it is ordered with the others (CR 616.1).
            is_self: false,
            turn: Turn::Any,
        })
    }

    /// The flip of No Rest for a card or token on its way to a graveyard, or of No Mercy for life a player would gain
    /// (`rule_flips.rs`): exiled, or no life gained, when the flip is lost.
    fn rule_flip_candidate(&self, at: usize, unit: &Unit) -> Option<Candidate> {
        let (origin, controller, source, action) = match unit {
            Unit::Move {
                object,
                to: Zone::Graveyard(_),
                ..
            } => {
                let owner = self.state.object(*object)?.owner();
                let source = crate::rules::flips_or_exiled(self.state, owner)?;
                let exile = ReplaceBy::MoveTo(ZoneKind::Exile);
                (Origin::FlipExiled(*object), owner, source, exile)
            }
            Unit::Life { player } => {
                let source = crate::rules::flips_or_no_life_gain(self.state, *player)?;
                (
                    Origin::FlipNoGain(*player),
                    *player,
                    source,
                    ReplaceBy::Prevent,
                )
            }
            _ => return None,
        };
        // One flip for each event: a won flip leaves it as it is.
        if self.slots[at].applied.contains(&origin) {
            return None;
        }
        Some(Candidate {
            origin,
            object: source,
            controller,
            action: Action::Replace(action),
            // The rule is no effect of the card, so it is ordered with the others (CR 616.1).
            is_self: false,
            turn: Turn::Any,
        })
    }

    /// For the flip of a rule (`rule_flip_candidate`): logs the flip before the slot at `at` and gives the slot the
    /// replacement goes on with, or `None` after a won flip, which leaves the event as it is. Any other replacement
    /// goes on with `at`.
    fn rule_flip(&mut self, at: usize, candidate: &Candidate) -> Option<usize> {
        if !matches!(
            candidate.origin,
            Origin::FlipExiled(_) | Origin::FlipNoGain(_)
        ) {
            return Some(at);
        }
        let earlier = self.slots[..at]
            .iter()
            .filter(|slot| matches!(slot.item, Item::One(Event::CoinFlipped { .. })))
            .count();
        let flip = crate::rule_flips::flip(
            self.state,
            candidate.controller,
            u64::try_from(earlier).unwrap_or(u64::MAX),
        );
        let lost = crate::rule_flips::lost(&flip);
        self.slots.insert(
            at,
            Slot {
                item: Item::One(flip),
                applied: Vec::new(),
                frozen: true,
            },
        );
        let at = at + 1;
        if lost {
            return Some(at);
        }
        self.slots[at].applied.push(candidate.origin);
        None
    }

    /// The zone a card of the merged permanent `permanent` was set to go to in this batch, in place of the permanent's.
    fn parted_in_batch(&self, permanent: ObjectId, card: ObjectId) -> Option<Zone> {
        self.slots.iter().find_map(|slot| match &slot.item {
            Item::One(Event::CardParted {
                permanent: p,
                card: c,
                to,
            }) if *p == permanent && *c == card => Some(*to),
            _ => None,
        })
    }

    /// The owner of the commander card `card` of the merged permanent `permanent` puts it into the command zone, and the
    /// other cards go where the permanent goes (CR 729.3, 903.9b): a card under the others is set apart, and for the
    /// card the permanent was the permanent goes to the command zone with the others set apart to its old destination.
    fn part_commander(
        &mut self,
        at: usize,
        card: ObjectId,
        (permanent, from, to): (ObjectId, Zone, Zone),
        applied: &[Origin],
    ) {
        self.slots[at].applied = applied.to_vec();
        let Some(object) = self.state.object(permanent) else {
            return;
        };
        let command = Zone::Command(object.owner());
        if card != permanent {
            self.part(at, (permanent, card, command), applied);
            return;
        }
        let others: Vec<ObjectId> = crate::merged::cards_apart(object)
            .into_iter()
            .filter(|other| self.parted_in_batch(permanent, *other).is_none())
            .collect();
        let mut at = at;
        for other in others {
            if self.part(at, (permanent, other, to), applied) {
                at += 1;
            }
        }
        self.redirect(at, permanent, from, command, applied);
    }

    /// Sets the zone a card of a merged permanent goes to in this batch: in the slot that set it before, else in a new one
    /// before `at` (true then). A card that goes elsewhere than a library is taken out of the cards an effect bottoms or
    /// shuffles into one.
    fn part(
        &mut self,
        at: usize,
        (permanent, card, to): (ObjectId, ObjectId, Zone),
        applied: &[Origin],
    ) -> bool {
        let event = Event::CardParted {
            permanent,
            card,
            to,
        };
        if !matches!(to, Zone::Library(_)) {
            self.out_of_library_batches(&[card]);
        }
        let earlier = self.slots.iter_mut().find(|slot| {
            matches!(&slot.item, Item::One(Event::CardParted { permanent: p, card: c, .. })
                if *p == permanent && *c == card)
        });
        if let Some(slot) = earlier {
            slot.item = Item::One(event);
            return false;
        }
        self.slots.insert(
            at,
            Slot {
                item: Item::One(event),
                applied: applied.to_vec(),
                frozen: true,
            },
        );
        true
    }

    /// Takes `gone` out of the cards the `LibraryBottomed` and `LibraryShuffled` events of the batch put into a library.
    fn out_of_library_batches(&mut self, gone: &[ObjectId]) {
        for slot in &mut self.slots {
            match &mut slot.item {
                Item::One(
                    Event::LibraryBottomed { cards, .. } | Event::LibraryInserted { cards, .. },
                ) => {
                    cards.retain(|id| !gone.contains(id));
                }
                Item::One(Event::LibraryShuffled { order, .. }) => {
                    order.retain(|id| !gone.contains(id));
                }
                _ => {}
            }
        }
    }

    /// The return of a spell that resolved with its buyback cost paid to its owner's hand, when it has not been applied.
    fn buyback_candidate(&self, slot: &Slot) -> Option<Candidate> {
        if slot.applied.contains(&Origin::Buyback) || !returns_by_buyback(self.state, &slot.item) {
            return None;
        }
        let Item::One(Event::SpellResolved { object }) = &slot.item else {
            return None;
        };
        let spell = self.state.object(*object)?;
        Some(Candidate {
            origin: Origin::Buyback,
            object: spell.reference(),
            controller: spell.controller(),
            action: Action::Replace(ReplaceBy::MoveTo(ZoneKind::Hand)),
            // Buyback is a static ability, no part of what the spell does (CR 614.15, 702.27a).
            is_self: false,
            turn: Turn::Any,
        })
    }

    /// The protection that prevents all the damage `dealer` would deal to `target`, as the only effect that applies to it:
    /// preventing all of it first leaves every shield whole, which is never worse for the player (CR 616.1).
    fn protection_candidate(&self, dealer: ObjectId, target: DamageTarget) -> Option<Candidate> {
        let (object, controller) = protection_of(self.state, dealer, target)?;
        Some(Candidate {
            origin: Origin::Protection,
            object,
            controller,
            action: Action::Replace(ReplaceBy::Prevent),
            is_self: false,
            turn: Turn::Any,
        })
    }

    /// The regeneration shield that replaces the destruction the item is, as the only effect that applies to it.
    fn regeneration_candidate(&self, item: &Item) -> Option<Candidate> {
        let object = destroyed(item)?;
        if crate::rules::cant_be_regenerated(self.state, object) {
            return None;
        }
        let shield = self.regeneration_of(object)?;
        Some(Candidate {
            origin: Origin::Shield(shield.id),
            object: shield.source?,
            controller: shield.controller,
            action: Action::Regenerate,
            is_self: false,
            turn: Turn::Any,
        })
    }

    /// The prevention shields that cover the damage the slot holds and have not been applied to it.
    fn shield_candidates(&self, slot: &Slot, unit: &Unit) -> Result<Vec<Candidate>, EngineError> {
        let mut found = self.replaces_candidates(slot, unit)?;
        let Unit::Damage { source, target, .. } = unit else {
            return Ok(found);
        };
        for effect in &self.shields {
            let origin = Origin::Shield(effect.id);
            let (Rule::PreventDamage(shield), Some(maker)) = (&effect.rule, effect.source) else {
                continue;
            };
            if slot.applied.contains(&origin)
                || self.clread21_time_over(effect.id, shield, *source)
                || !self.shield_covers(effect, shield, *source, *target)?
            {
                continue;
            }
            let by = if let Some(ReplaceBy::RedirectUpTo { most, to }) = &shield.instead {
                match self.left.get(&effect.id) {
                    Some(0) => continue,
                    left => ReplaceBy::RedirectUpTo {
                        most: left.copied().unwrap_or(*most),
                        to: to.clone(),
                    },
                }
            } else if let Some(instead) = &shield.instead {
                instead.clone()
            } else {
                match self.left.get(&effect.id) {
                    Some(0) => continue,
                    Some(left) if !shield.then.is_empty() => ReplaceBy::PreventCountedAnd {
                        most: Amount::Fixed(i32::try_from(*left).unwrap_or(i32::MAX)),
                        effects: shield.then.clone(),
                    },
                    Some(left) => ReplaceBy::PreventUpTo(*left),
                    None if shield.then.is_empty() => ReplaceBy::Prevent,
                    None if shield.rf1a_anyway => ReplaceBy::PreventAnd(shield.then.clone()),
                    None => ReplaceBy::PreventedAnd(shield.then.clone()),
                }
            };
            found.push(Candidate {
                origin,
                object: maker,
                controller: effect.controller,
                action: Action::Replace(by),
                is_self: false,
                turn: Turn::Any,
            });
        }
        Ok(found)
    }

    /// The shields over any event of a kind (`Rule::Replaces`) that cover this event, each once.
    fn replaces_candidates(&self, slot: &Slot, unit: &Unit) -> Result<Vec<Candidate>, EngineError> {
        let mut found = Vec::new();
        for effect in &self.shields {
            let (
                Rule::Replaces {
                    when,
                    by,
                    players,
                    bound,
                    ..
                },
                Some(maker),
            ) = (&effect.rule, effect.source)
            else {
                continue;
            };
            let bound: crate::resolve::Bindings = bound.iter().cloned().collect();
            let by = r109_next_batch::r109_inner(by);
            let fixed_out = match unit {
                Unit::Draw { player } => !players.is_empty() && !players.contains(player),
                _ => false,
            };
            let origin = Origin::Shield(effect.id);
            if slot.applied.contains(&origin)
                || self.rmt5_next_spent(effect)
                || fixed_out
                || !applies_to(by, unit)
                || (players.is_empty() || !matches!(unit, Unit::Draw { .. }))
                    && !self.r109_matches_bound((effect.controller, maker), &bound, when, unit)?
            {
                continue;
            }
            found.push(Candidate {
                origin,
                object: maker,
                controller: effect.controller,
                action: Action::Replace(rmt5_next_as_instead(by)),
                is_self: false,
                turn: Turn::Any,
            });
        }
        Ok(found)
    }

    /// The regeneration shield that replaces the destruction of `object`, if one is still unused.
    fn regeneration_of(&self, object: ObjectId) -> Option<&RuleEffect> {
        let current = self.state.object(object)?.counter();
        self.shields.iter().find(|effect| {
            matches!(&effect.rule, Rule::Regenerate(named) if named.id == object && named.counter == current)
                && !self.spent.contains(&effect.id)
        })
    }

    /// Whether `dealer` is one of the fixed sources of a shield, as the same object it was then.
    fn c9_fight_from(&self, from: &[Target], dealer: ObjectId) -> bool {
        from.iter().any(|named| match named {
            Target::Object(named) => {
                named.id == dealer
                    && self
                        .state
                        .object(dealer)
                        .is_some_and(|o| o.counter() == named.counter)
            }
            Target::Player(_) => false,
        })
    }

    /// Whether the shield covers the damage `dealer` would deal to `target`.
    fn shield_covers(
        &self,
        effect: &RuleEffect,
        shield: &DamageShield,
        dealer: ObjectId,
        target: DamageTarget,
    ) -> Result<bool, EngineError> {
        if shield
            .combat
            .is_some_and(|wanted| wanted != self.combat_damage())
        {
            return Ok(false);
        }
        if shield.r123_by_targeting && !self.r123_caused_by_targeting(target) {
            return Ok(false);
        }
        // Both a fixed list and a kind of object: the shield covers either (`Ref::Union`).
        if let (Some(_), Some(each)) = (&shield.to, &shield.each) {
            let fixed = DamageShield {
                each: None,
                ..shield.clone()
            };
            let kind = DamageShield {
                to: None,
                each: Some(each.clone()),
                ..shield.clone()
            };
            return Ok(self.shield_covers(effect, &fixed, dealer, target)?
                || self.shield_covers(effect, &kind, dealer, target)?);
        }
        if let Some(protected) = &shield.to {
            let hit = protected.iter().any(|named| match (named, target) {
                (Target::Player(player), DamageTarget::Player(hit)) => *player == hit,
                (Target::Object(named), DamageTarget::Object(hit)) => {
                    named.id == hit
                        && self
                            .state
                            .object(hit)
                            .is_some_and(|o| o.counter() == named.counter)
                }
                _ => false,
            });
            if !hit {
                return Ok(false);
            }
        }
        if let Some(each) = &shield.each {
            let DamageTarget::Object(hit) = target else {
                return Ok(false);
            };
            let (Some(maker), Some(reference)) = (effect.source, self.reference(hit)) else {
                return Ok(false);
            };
            let scope = Scope::announcing(self.state, effect.controller, maker);
            if !scope.selects(each, reference)? {
                return Ok(false);
            }
        }
        if shield
            .from
            .as_ref()
            .is_some_and(|from| !self.c9_fight_from(from, dealer))
        {
            return Ok(false);
        }
        if shield.source.is_empty() {
            return Ok(true);
        }
        let Some(maker) = effect.source else {
            return Ok(false);
        };
        let mut scope = Scope::announcing(self.state, effect.controller, maker);
        let Some(reference) = self.dealer(&mut scope, dealer) else {
            return Ok(false);
        };
        r6097_judged(self.state, &mut scope, reference);
        Ok(scope.selects(&shield.source, reference)?)
    }

    /// The source `id` of damage as `scope` judges it: the object as it is or, when it is the source of the ability
    /// resolving and has left since, as it last was (CR 113.7a, 608.2h), which the scope then knows.
    fn dealer<'s>(&'s self, scope: &mut Scope<'s>, id: ObjectId) -> Option<ObjectRef> {
        let here = self.reference(id);
        let ability = self
            .state
            .resolving()
            .and_then(|resolving| self.state.object(resolving.object))
            .and_then(GameObject::ability)
            .filter(|ability| ability.source().id == id && Some(ability.source()) != here);
        let Some(ability) = ability else {
            return here;
        };
        scope.snapshots.push(ability.snapshot());
        Some(ability.snapshot().reference())
    }

    /// Whether the spell or ability resolving now, which causes the damage, has the recipient among its targets.
    fn r123_caused_by_targeting(&self, target: DamageTarget) -> bool {
        let Some(cause) = self
            .state
            .resolving()
            .and_then(|resolving| self.state.object(resolving.object))
        else {
            return false;
        };
        cause
            .choices()
            .targets
            .iter()
            .flatten()
            .any(|named| match (named, target) {
                (Target::Player(player), DamageTarget::Player(hit)) => *player == hit,
                (Target::Object(named), DamageTarget::Object(hit)) => {
                    named.id == hit
                        && self
                            .state
                            .object(hit)
                            .is_some_and(|o| o.counter() == named.counter)
                }
                _ => false,
            })
    }

    /// The player who orders the effects that apply to the item (CR 616.1): the one it happens to, or the controller of
    /// the object it happens to.
    fn affected(&self, unit: &Unit) -> PlayerId {
        let controller_of = |object: ObjectId| {
            self.state
                .object(object)
                .map_or(self.state.active_or_next(), |o| {
                    controller_of_object(self.state, o)
                })
        };
        match unit {
            Unit::Tokens { controller } | Unit::Enter { controller, .. } => *controller,
            Unit::Life { player }
            | Unit::Draw { player }
            | Unit::Loss { player }
            | Unit::LifeLoss { player }
            | Unit::R115LifePay { player, .. } => *player,
            Unit::Damage { target, .. } => match target {
                DamageTarget::Player(player) => *player,
                DamageTarget::Object(object) => controller_of(*object),
            },
            Unit::Counters { on, .. } => match on {
                Target::Player(player) => *player,
                Target::Object(object) => controller_of(object.id),
            },
            Unit::Move { object, .. }
            | Unit::Attach { object }
            | Unit::R115Untap { object }
            | Unit::Transform { object, .. } => controller_of(*object),
            Unit::Other | Unit::R115StepBegins { .. } => self.state.active_or_next(),
        }
    }

    /// The question for the item in words.
    fn describe(&self, item: &Item) -> String {
        let name = |object: ObjectId| {
            self.state
                .object(object)
                .map_or_else(|| "A card".to_owned(), |o| o.card().name.clone())
        };
        match (item, self.unit(item)) {
            (Item::Tokens(run), _) => {
                format!("Create {}.", crate::wording::number_of(run.len(), "token"))
            }
            (Item::One(Event::DamageDealt { amount, .. }), _) => format!("Deal {amount} damage."),
            (Item::One(Event::CountersChanged(changed)), _) => {
                crate::replace_results::counters_said(changed)
            }
            (Item::One(Event::LifeGained { amount, .. }), _) => format!("Gain {amount} life."),
            (Item::One(Event::LifeLost { amount, .. }), _) => format!("Lose {amount} life."),
            (_, Unit::Draw { .. }) => "Draw a card.".to_owned(),
            (_, Unit::Move { object, to, .. }) => {
                format!("{} would be put into {}.", name(object), zone_word(to))
            }
            (_, Unit::Enter { object, .. }) => {
                format!("{} would enter the battlefield.", name(object))
            }
            _ => String::new(),
        }
    }

    /// The words of one candidate's own effect, `~` read as its source's name: the writer's, else the printed line, else
    /// that it is an effect of that source.
    fn words(&self, candidate: &Candidate) -> String {
        let written = |found: Option<&Source>| {
            let printed = |s: &Source| {
                let card = self.state.object(candidate.object.id)?.card();
                Some(card.printed_line(&s.ability)?.text.clone())
            };
            let text = found
                .and_then(|s| rules_words(&s.ability).or_else(|| printed(s)))
                .unwrap_or_else(|| "The replacement effect of ~.".to_owned());
            self.named(&text, candidate.object.id)
        };
        let fixed = match candidate.origin {
            Origin::Ability(address) | Origin::Dredge(address) => {
                return written(
                    self.sources
                        .iter()
                        .find(|s| s.address == address && !s.copied),
                );
            }
            Origin::Copied(address) => {
                return written(
                    self.sources
                        .iter()
                        .find(|s| s.copied && s.address == address),
                );
            }
            Origin::Shield(id) => return self.cle2_shield_words(id, candidate),
            Origin::Protection => "Protection prevents the damage.",
            Origin::Flashback => "If cast for its flashback cost, exile ~ instead.",
            Origin::Buyback => "If its buyback cost was paid, put ~ into its owner's hand instead.",
            Origin::Rebound => "If cast from your hand, exile ~ with rebound instead.",
            Origin::Paradigm => "Exile ~ with paradigm instead.",
            Origin::Adventure => "Exile ~ instead of putting it into the graveyard.",
            Origin::Omen => {
                "Shuffle ~ into its owner's library instead of putting it into the graveyard."
            }
            Origin::Finality => {
                "If ~ has a finality counter and would be put into a graveyard from the battlefield, exile it instead."
            }
            Origin::ShieldCounter => {
                "If ~ would be dealt damage or destroyed by an effect, remove a shield counter from it instead."
            }
            Origin::Commander(_) => {
                "If ~ would be put into a hand or library, its owner may put it into the command zone instead."
            }
            Origin::R401Rider(index) => {
                r401_riders::r401_rider_words(self.state, candidate.object.id, index)
            }
            Origin::Junkyard(_) => {
                "If ~ would be put into a hand, library or graveyard, its owner puts it into their junkyard instead."
            }
            Origin::FlipExiled(_) => {
                "If ~ would be put into a graveyard, its owner flips a coin. If they lose the flip, exile it instead."
            }
            Origin::FlipNoGain(_) => {
                "If a player would gain life, they flip a coin. If they lose the flip, they gain no life."
            }
            Origin::Satchel(_) => {
                "If ~ would leave the stack or the battlefield, it returns to its owner's Satchel instead."
            }
        };
        self.named(fixed, candidate.object.id)
    }

    /// The words of the shield `id` a spell or ability made: the event it replaces and what happens instead, or how much
    /// of the damage it still prevents.
    fn cle2_shield_words(&self, id: EffectId, candidate: &Candidate) -> String {
        let made = self.shields.iter().find(|effect| effect.id == id);
        if let Some(Rule::Replaces { when, by, .. }) = made.map(|effect| &effect.rule)
            && let Some(text) = rules_words(&Ability::Replacement {
                when: when.clone(),
                by: by.clone(),
                condition: None,
                from: ZoneKind::Battlefield,
            })
        {
            return self.named(&text, candidate.object.id);
        }
        let text = match &candidate.action {
            Action::Regenerate => "Regenerate the permanent instead (~).".to_owned(),
            Action::Ce6CardsTo(_) | Action::Ce7CardsInstead(_) | Action::Ce8CardsIntoLibrary(_) => {
                "The cards of the token go elsewhere instead (~).".to_owned()
            }
            Action::Replace(ReplaceBy::Prevent) => "Prevent that damage (~).".to_owned(),
            Action::Replace(ReplaceBy::PreventUpTo(left)) => {
                format!("Prevent the next {left} of that damage (~).")
            }
            Action::Replace(
                ReplaceBy::PreventAnd(_)
                | ReplaceBy::PreventedAnd(_)
                | ReplaceBy::PreventCountedAnd { .. },
            ) => "Prevent that damage, then do what ~ says.".to_owned(),
            Action::Replace(ReplaceBy::RedirectUpTo { most, .. }) => {
                format!("The next {most} of that damage is dealt elsewhere instead (~).")
            }
            Action::Replace(ReplaceBy::Multiply(times)) => {
                format!("{times} times that much damage instead (~).")
            }
            Action::ShieldCounter => "Remove a shield counter instead (~).".to_owned(),
            Action::Replace(_) => "The replacement effect of ~.".to_owned(),
        };
        self.named(&text, candidate.object.id)
    }

    /// `text` with `~` read as the name of `object`.
    fn named(&self, text: &str, object: ObjectId) -> String {
        match self.state.object(object) {
            Some(o) => text.replace('~', &o.card().name),
            None => text.to_owned(),
        }
    }

    /// The next answer of the journal, if there is one.
    fn answer(&mut self) -> Option<&(PlayerId, Choice)> {
        self.answers.next()
    }

    fn invalid(what: String) -> EngineError {
        EngineError::Resolution(what)
    }

    /// Puts permanents that leave the battlefield one after another in the batch in the turn order of their controllers, who
    /// are asked in that order which effect applies first (CR 101.4, 616.1).
    fn departures_in_turn_order(&mut self) {
        let turns = crate::stack::apnap_order(self.state);
        let ranks: Vec<Option<usize>> = (self.slots.iter())
            .map(|slot| match self.unit(&slot.item) {
                unit @ Unit::Move {
                    from: Zone::Battlefield,
                    ..
                } => {
                    let player = self.affected(&unit);
                    turns.iter().position(|seat| *seat == player)
                }
                _ => None,
            })
            .collect();
        if ranks.is_sorted() {
            return;
        }
        let mut slots = Vec::with_capacity(self.slots.len());
        let mut run: Vec<(usize, Slot)> = Vec::new();
        for (rank, slot) in ranks.into_iter().zip(std::mem::take(&mut self.slots)) {
            if let Some(rank) = rank {
                run.push((rank, slot));
                continue;
            }
            run.sort_by_key(|(rank, _)| *rank);
            slots.extend(run.drain(..).map(|(_, slot)| slot));
            slots.push(slot);
        }
        run.sort_by_key(|(rank, _)| *rank);
        slots.extend(run.into_iter().map(|(_, slot)| slot));
        self.slots = slots;
    }

    /// The place of the first item after the one at `at` that happens with it and whose affected player comes before its own
    /// in turn order and is asked about it: players who choose at the same time do so in that order (CR 101.4, 616.1).
    fn sooner_in_turn_order(&self, at: usize) -> Result<Option<usize>, EngineError> {
        let unit = self.unit(&self.slots[at].item);
        if !matches!(
            unit,
            Unit::Damage { .. }
                | Unit::LifeLoss { .. }
                | Unit::Life { .. }
                | Unit::Counters { .. }
                | Unit::Tokens { .. }
        ) {
            return Ok(None);
        }
        let turns = crate::stack::apnap_order(self.state);
        let rank = |unit: &Unit| {
            let player = self.affected(unit);
            turns.iter().position(|seat| *seat == player)
        };
        let mut first = rank(&unit);
        let mut found = None;
        for next in at + 1..self.slots.len() {
            let other = self.unit(&self.slots[next].item);
            if std::mem::discriminant(&other) != std::mem::discriminant(&unit) {
                break;
            }
            let place = rank(&other);
            if place >= first {
                continue;
            }
            let candidates = self.candidates(next)?;
            let (pool, asked) = order_of(self.state, &candidates);
            if asked || pool.first().is_some_and(|c| is_optional(&c.action)) {
                first = place;
                found = Some(next);
            }
        }
        Ok(found)
    }

    /// Asks `player` which effect of `pool` applies first to the slot `at`.
    fn which_first(&mut self, at: usize, player: PlayerId, pool: &[&Candidate]) -> Decision {
        self.ask_about(at..at + 1);
        let read = crate::priority::is_read();
        let written = |words: &dyn Fn() -> String| if read { words() } else { String::new() };
        Decision {
            player,
            kind: DecisionKind::ChooseReplacement(ReplacementOptions {
                candidates: pool
                    .iter()
                    .map(|c| ReplacementCandidate {
                        source: c.object.id,
                        ability: c.origin.ability_index(),
                        shield: c.origin.shield(),
                        text: written(&|| self.words(c)),
                        result: String::new(),
                    })
                    .collect(),
                text: written(&|| self.describe(&self.slots[at].item)),
            }),
        }
    }

    /// Applies the effects to the items in order until none applies.
    fn run(&mut self) -> Result<Run, EngineError> {
        let mut at = 0;
        // Each effect applies to an event once, so the work is bounded by the effects times the events (a token for each
        // of thousands of tokens is thousands of events).
        let mut steps = 0_usize;
        loop {
            self.clw_at = at;
            if at >= self.slots.len() {
                if self.prevented.is_empty() {
                    break;
                }
                if let Some(decision) = self.follow_prevention() {
                    return Ok(Run::Ask(decision));
                }
                continue;
            }
            steps += 1;
            if steps > 10_000 + 64 * self.slots.len() {
                return Err(Self::invalid(
                    "replacement effects went on without end".into(),
                ));
            }
            if self.mp3_past_draw_limit(at) {
                self.slots.remove(at);
                self.draws_changed = true;
                continue;
            }
            if let Some(decision) = self.e19_mill(at)? {
                return Ok(Run::Ask(decision));
            }
            self.w9c_split_tokens(at);
            self.clp_entering_together(at);
            let candidates = self.candidates(at)?;
            let chosen = if candidates.is_empty() {
                match self.r109_enter_tokens(at) {
                    r109_tokens_enter::Split::No => {}
                    r109_tokens_enter::Split::Done => continue,
                    r109_tokens_enter::Split::Unseen(more) => return Ok(Run::R109Restart(more)),
                }
                self.split_damage(at);
                at += 1;
                continue;
            } else {
                let (pool, asked) = order_of(self.state, &candidates);
                if (asked || pool.first().is_some_and(|c| is_optional(&c.action)))
                    && let Some(sooner) = self.sooner_in_turn_order(at)?
                {
                    let slot = self.slots.remove(sooner);
                    self.slots.insert(at, slot);
                    continue;
                }
                if let [only, ..] = pool.as_slice()
                    && !asked
                {
                    (*only).clone()
                } else {
                    let unit = self.unit(&self.slots[at].item);
                    let player = self.affected(&unit);
                    match self.answer() {
                        None => {
                            return Ok(Run::Ask(self.which_first(at, player, &pool)));
                        }
                        Some((who, Choice::Replacement(index)))
                            if *who == player && *index < pool.len() =>
                        {
                            pool[*index].clone()
                        }
                        Some(other) => {
                            return Err(Self::invalid(format!(
                                "{other:?} is no answer to the order of replacement effects of {player:?}"
                            )));
                        }
                    }
                }
            };
            let (slot, chosen) = match self.shield_takes(at, chosen)? {
                Asked::Ask(decision) => return Ok(Run::Ask(decision)),
                Asked::Got(pick) => pick,
            };
            match self.confirmed(slot, &chosen)? {
                Asked::Ask(decision) => return Ok(Run::Ask(decision)),
                Asked::Got(false) => continue,
                Asked::Got(true) => {}
            }
            match self.apply(slot, &chosen)? {
                Applied::Ask(decision) => return Ok(Run::Ask(decision)),
                Applied::Done => {}
            }
        }
        // Answers left over belong to the reveals of first draws after the replacements (`r4708_reveal`), which refuse
        // any they do not ask for.
        self.cr1_after_all()
    }

    /// The slot a prevention shield that stops a given amount is applied to when it is chosen for the slot at `at`: the
    /// damage events of one affected player that it covers share what it has left, so that player picks which event it
    /// takes next. Nothing is asked when it has enough for all of them or the events are the same event.
    fn shield_takes(
        &mut self,
        at: usize,
        chosen: Candidate,
    ) -> Result<Asked<(usize, Candidate)>, EngineError> {
        let (left, each_source) = match (chosen.origin, &chosen.action) {
            (Origin::Shield(_), Action::Replace(ReplaceBy::PreventUpTo(left))) => {
                (u64::from(*left), false)
            }
            (_, Action::Replace(ReplaceBy::R615PreventOfEachSource(Amount::Fixed(left)))) => {
                (u64::try_from(*left).unwrap_or(0), true)
            }
            _ => return Ok(Asked::Got((at, chosen))),
        };
        let unit = self.unit(&self.slots[at].item);
        let Unit::Damage { source: dealer, .. } = unit else {
            return Ok(Asked::Got((at, chosen)));
        };
        let player = self.affected(&unit);
        let mut group: Vec<(usize, Event, Candidate)> = Vec::new();
        for slot in at..self.slots.len() {
            let Item::One(event @ Event::DamageDealt { .. }) = &self.slots[slot].item else {
                continue;
            };
            let other = self.unit(&self.slots[slot].item);
            let apart =
                each_source && !matches!(other, Unit::Damage { source, .. } if source == dealer);
            if apart || self.affected(&other) != player {
                continue;
            }
            let found = self.candidates(slot)?;
            if found.iter().any(|candidate| candidate.is_self) {
                continue;
            }
            if let Some(same) = found
                .into_iter()
                .find(|candidate| candidate.origin == chosen.origin)
            {
                group.push((slot, event.clone(), same));
            }
        }
        let total: u64 = group
            .iter()
            .map(|(_, event, _)| match event {
                Event::DamageDealt { amount, .. } => u64::from(*amount),
                _ => 0,
            })
            .sum();
        let mut distinct: Vec<(usize, Event, Candidate)> = Vec::new();
        for entry in group {
            if !distinct.iter().any(|(_, seen, _)| *seen == entry.1) {
                distinct.push(entry);
            }
        }
        if total <= left || distinct.len() < 2 {
            return Ok(Asked::Got((at, chosen)));
        }
        let options: Vec<ChoiceOption> = distinct
            .iter()
            .map(|(_, event, _)| ChoiceOption::Label(self.describe_damage(event)))
            .collect();
        let maker = self.state.object(chosen.object.id).map_or_else(
            || "The shield".to_owned(),
            |object| object.card().name.clone(),
        );
        match self.answer() {
            None => Ok(Asked::Ask(Decision {
                player,
                kind: DecisionKind::ChooseOption(OptionOptions {
                    can_cancel: false,
                    barred: Vec::new(),
                    source: chosen.object.id,
                    options,
                    text: format!("Choose the damage {maker} prevents first."),
                }),
            })),
            Some((who, Choice::Option(index))) if *who == player && *index < distinct.len() => {
                let (slot, _, candidate) = distinct.swap_remove(*index);
                Ok(Asked::Got((slot, candidate)))
            }
            Some(other) => Err(Self::invalid(format!(
                "{other:?} is no answer to the order of the damage a shield prevents of {player:?}"
            ))),
        }
    }

    /// A damage event in words ("2 damage from Imp to Bear0").
    fn describe_damage(&self, event: &Event) -> String {
        let name = |object: ObjectId| {
            self.state
                .object(object)
                .map_or_else(|| "a card".to_owned(), |o| o.card().name.clone())
        };
        let Event::DamageDealt {
            source,
            target,
            amount,
            ..
        } = event
        else {
            return String::new();
        };
        let to = match target {
            DamageTarget::Player(player) => format!("player {}", player.get()),
            DamageTarget::Object(object) => name(*object),
        };
        format!("{amount} damage from {} to {to}", name(*source))
    }

    /// Puts the items back as events; cards drawn by an event that was changed are the top cards in order.
    fn finish(self) -> Vec<Event> {
        let used = self.shield_events();
        // A card a replacement put into a library is what a draw after it takes (Learn under Library of Leng).
        let library_changed = self.slots.iter().any(|slot| {
            !slot.applied.is_empty()
                && matches!(
                    slot.item,
                    Item::One(Event::ZoneChanged {
                        to: Zone::Library(_),
                        ..
                    })
                )
        });
        let draws_changed = self.draws_changed || library_changed;
        let mut events: Vec<Event> = self
            .slots
            .into_iter()
            .flat_map(|slot| match slot.item {
                Item::One(event) => vec![event],
                Item::Tokens(run) => run.into_iter().map(Event::TokenCreated).collect(),
            })
            .collect();
        if draws_changed {
            lg1_draws::lg1_sequential_draws(self.state, &mut events);
        }
        w13a_moved::w13a_without_counters_on_moved(self.state, &mut events);
        r35_mills::r35_fresh_mills(self.state, &mut events);
        en1_damage::en1_damage_before_leaving(&mut events);
        g12a_library::g12a_order_shuffles(self.state, &mut events);
        events.extend(clread27_exiled_with::remembered(
            self.state,
            &self.clread27_exiled,
            &events,
        ));
        events.extend(
            self.r109_replaced
                .iter()
                .map(|player| Event::R109DrawReplaced { player: *player }),
        );
        events.extend(used);
        events
    }

    /// Applies one effect to the item at `at`.
    #[allow(clippy::too_many_lines)]
    fn apply(&mut self, at: usize, candidate: &Candidate) -> Result<Applied, EngineError> {
        let Some(at) = self.rule_flip(at, candidate) else {
            return Ok(Applied::Done);
        };
        let mut applied = self.slots[at].applied.clone();
        applied.push(candidate.origin);
        self.r109_end_with_batch(candidate);
        let unit = self.unit(&self.slots[at].item);
        if let Unit::Draw { player } = unit {
            self.r109_replaced.push(player);
        }
        let by = match &candidate.action {
            Action::Regenerate => {
                self.regenerate(at, candidate);
                return Ok(Applied::Done);
            }
            Action::ShieldCounter => {
                self.spend_shield_counter(at, candidate, &unit, applied);
                return Ok(Applied::Done);
            }
            Action::Ce6CardsTo(kind) => {
                if let Unit::Move {
                    object, from, to, ..
                } = unit
                    && let Some(moving) = self.state.object(object)
                {
                    let instead = Self::ce6_zone_for(moving, *kind);
                    self.ce6_part_cards(at, (object, from, to), instead, &applied);
                }
                return Ok(Applied::Done);
            }
            Action::Ce8CardsIntoLibrary(place) => {
                if let Unit::Move {
                    object, from, to, ..
                } = unit
                {
                    self.ce8_cards_into_library(at, (object, from, to), *place, &applied);
                }
                return Ok(Applied::Done);
            }
            Action::Ce7CardsInstead(effects) => {
                let asked = self.ce7_cards_instead(at, candidate, effects, &unit, &applied);
                return Ok(asked.map_or(Applied::Done, Applied::Ask));
            }
            // A printed regeneration is not used up as a shield is.
            Action::Replace(ReplaceBy::Regenerate) => {
                if let Some(object) = destroyed(&self.slots[at].item) {
                    self.slots[at] = Slot {
                        item: Item::One(Event::Regenerated {
                            object,
                            shield: None,
                        }),
                        applied: vec![candidate.origin],
                        frozen: true,
                    };
                }
                return Ok(Applied::Done);
            }
            Action::Replace(by) => by,
        };
        let at = self.clteam_whole_team_stays(at, &unit);
        match (by, &unit) {
            (
                ReplaceBy::Prevent
                | ReplaceBy::PreventUpTo(_)
                | ReplaceBy::R615PreventOfEachSource(_)
                | ReplaceBy::PreventHalf
                | ReplaceBy::PreventHalfNext,
                Unit::Damage { .. },
            ) => {
                self.prevent(at, candidate, by, applied);
            }
            (ReplaceBy::PreventByCounters(kind), Unit::Damage { .. }) => {
                self.r5507_prevent_by_counters(at, candidate, kind, applied);
            }
            (ReplaceBy::R110MayPreventAmount(most), Unit::Damage { .. }) => {
                if let Some(decision) = self.r110_may_prevent(at, candidate, most, applied)? {
                    return Ok(Applied::Ask(decision));
                }
            }
            (ReplaceBy::PreventRemovingCounter(kind), Unit::Damage { .. }) => {
                self.prevent_losing_counter(at, candidate, kind, &unit, applied);
            }
            (ReplaceBy::Prevent | ReplaceBy::PreventUpTo(_), _) => {
                if matches!(
                    &self.slots[at].item,
                    Item::One(Event::CardDrawn { .. } | Event::DrewFromEmptyLibrary { .. })
                ) {
                    self.draws_changed = true;
                }
                self.slots.remove(at);
            }
            (
                ReplaceBy::PreventAllBut(kept) | ReplaceBy::PreventAllButNext(kept),
                Unit::Damage { .. },
            ) => {
                self.w9c_prevent_all_but(at, candidate, *kept, applied);
            }
            (ReplaceBy::Instead(effects), Unit::Draw { player })
                if self.r6603_several(candidate) =>
            {
                let at = self.r6603_one_draw(at, *player);
                let asked = self.w5d_instead(at, candidate, by, effects, &unit, applied);
                return Ok(asked.map_or(Applied::Done, Applied::Ask));
            }
            (
                ReplaceBy::Instead(effects),
                Unit::LifeLoss { player }
                | Unit::Damage {
                    target: DamageTarget::Player(player),
                    ..
                },
            ) if self.r1193_is_life_reduction(candidate) => {
                let at = self.r1193_absorb(at, *player, &applied);
                let asked = self.w5d_instead(at, candidate, by, effects, &unit, applied);
                if asked.is_none() {
                    self.r1193_kept(at);
                }
                return Ok(asked.map_or(Applied::Done, Applied::Ask));
            }
            (ReplaceBy::Instead(effects) | ReplaceBy::Plus(effects), _)
            | (
                ReplaceBy::PreventAnd(effects) | ReplaceBy::PreventedAnd(effects),
                Unit::Damage { .. },
            )
            | (ReplaceBy::PreventCountedAnd { effects, .. }, Unit::Damage { .. }) => {
                let asked = self.w5d_instead(at, candidate, by, effects, &unit, applied);
                return Ok(asked.map_or(Applied::Done, Applied::Ask));
            }
            (ReplaceBy::RedirectUpTo { most, .. }, Unit::Damage { .. }) => {
                self.r6f_redirect_up_to(at, candidate, *most, applied);
            }
            (ReplaceBy::Redirect { .. }, Unit::Damage { source, .. }) => {
                if let Origin::Shield(id) = candidate.origin {
                    self.next_source.entry(id).or_insert(*source);
                }
                self.end_once_shield(candidate);
                self.r6f_redirect_up_to(at, candidate, u32::MAX, applied);
            }
            (ReplaceBy::LossTimes(times), _) => {
                self.r4703_loss_times(at, *times, &applied);
            }
            (by, _) if scales(by) => {
                if let (Origin::Shield(id), Item::One(Event::DamageDealt { source, .. })) =
                    (candidate.origin, &self.slots[at].item)
                {
                    self.next_source.entry(id).or_insert(*source);
                }
                self.end_once_shield(candidate);
                self.scale(at, by, &applied)?;
            }
            (
                ReplaceBy::MoveTo(ZoneKind::Command),
                Unit::Move {
                    object, from, to, ..
                },
            ) if self
                .state
                .object(*object)
                .is_some_and(|moving| moving.merged().is_some()) =>
            {
                self.part_commander(at, candidate.object.id, (*object, *from, *to), &applied);
            }
            (
                ReplaceBy::MoveTo(kind),
                Unit::Move {
                    object, from, to, ..
                },
            ) => {
                let Some(owner) = self.state.object(*object).map(GameObject::owner) else {
                    self.slots[at].applied = applied;
                    return Ok(Applied::Done);
                };
                let destination = match kind {
                    ZoneKind::Exile => Zone::Exile,
                    ZoneKind::Hand => Zone::Hand(owner),
                    ZoneKind::Command => Zone::Command(owner),
                    _ => Zone::Graveyard(owner),
                };
                self.slots[at].applied.clone_from(&applied);
                if destination != *to {
                    if *kind == ZoneKind::Exile {
                        let origin = ce7_linked::origin(self.state, candidate);
                        self.clread27_exiled
                            .push((candidate.object, *object, origin));
                    }
                    self.redirect(at, *object, *from, destination, &applied);
                }
            }
            (ReplaceBy::MoveTo(kind), Unit::Enter { object, .. }) => {
                self.slots[at].applied.clone_from(&applied);
                if let Some(owner) = self.state.object(*object).map(GameObject::owner) {
                    let destination = match kind {
                        ZoneKind::Exile => Zone::Exile,
                        ZoneKind::Hand => Zone::Hand(owner),
                        _ => Zone::Graveyard(owner),
                    };
                    self.bar_entering(at, *object, destination, &applied);
                    self.mp3_without_arrival(*object);
                }
            }
            (
                ReplaceBy::BattlefieldUnderYours,
                Unit::Move {
                    object, from, to, ..
                },
            ) => {
                self.slots[at].applied.clone_from(&applied);
                if *to != Zone::Battlefield {
                    self.r6703_onto_battlefield(
                        at,
                        (*object, *from),
                        candidate.controller,
                        &applied,
                    );
                }
            }
            (ReplaceBy::IntoLibrary { place, reveal, .. }, Unit::Move { object, from, .. }) => {
                self.g12a_into_library(at, (*object, *from), (*place, *reveal), &applied);
            }
            (ReplaceBy::Dredge(cards), Unit::Draw { .. }) => self.dredge(at, candidate, *cards),
            (
                ReplaceBy::HealFirst,
                Unit::Damage {
                    target: DamageTarget::Object(object),
                    ..
                },
            ) => {
                self.r6013_heal_first(at, *object, applied);
            }
            (ReplaceBy::UmbraArmor, Unit::Move { object, .. }) => {
                self.umbra(at, candidate, *object);
            }
            (ReplaceBy::MoveTo(ZoneKind::Command), Unit::Draw { player }) => {
                self.slots[at].applied.clone_from(&applied);
                self.pull_drawn_commander(at, *player, &applied);
            }
            (ReplaceBy::UnderYourControl, _) => {
                self.r5517_under_you(at, candidate.controller, &unit);
                self.slots[at].applied = applied;
            }
            // "As this creature transforms into ~, choose an opponent" is kept as a choice made as it is attached is.
            (ReplaceBy::Choose(kind), Unit::Attach { object } | Unit::Transform { object, .. }) => {
                return self.r5501_choose_as_attached(at, candidate, *kind, *object, applied);
            }
            (ReplaceBy::R114ChooseObject(what), Unit::Attach { object }) => {
                return self.r121_choose_object_as_attached(at, candidate, what, *object, applied);
            }
            (ReplaceBy::R6603AttachToPlayer, Unit::Transform { object, .. }) => {
                return self.r6603_attach_to_player(at, candidate, *object, applied);
            }
            (ReplaceBy::AsEnters(effects), Unit::Transform { .. }) => {
                return Ok(self.r304_as_enters(at, candidate, effects, &unit, applied));
            }
            (_, Unit::Enter { object, controller }) => {
                let entering = (*object, *controller);
                return self.w13b_apply_enter(at, candidate, by, entering, applied);
            }
            _ => self.slots[at].applied = applied,
        }
        Ok(Applied::Done)
    }

    /// Applies the replacement `by` of `candidate` to the permanent `object` entering under `controller`.
    fn w13b_apply_enter(
        &mut self,
        at: usize,
        candidate: &Candidate,
        by: &ReplaceBy,
        (object, controller): (ObjectId, PlayerId),
        applied: Vec<Origin>,
    ) -> Result<Applied, EngineError> {
        match by {
            ReplaceBy::Devour { .. } => self.devour(at, candidate, by, object, controller, applied),
            ReplaceBy::Riot => self.riot(at, object, controller, applied),
            ReplaceBy::WithCounterOf(kinds) => {
                self.e15b_counter_of(at, (object, controller), kinds, applied)
            }
            ReplaceBy::WithCountersOf { kinds, count } => {
                self.r403_counters_of(at, (object, controller), (kinds, *count), applied)
            }
            ReplaceBy::Amplify(per) => {
                self.amplify(at, candidate, (object, controller), *per, applied)
            }
            ReplaceBy::RevealOrTapped(of) => {
                self.reveal_or_tapped(at, candidate, (of, false), (object, controller), applied)
            }
            ReplaceBy::R6007RevealOrControl { of, counter, count } => self.r6007_reveal_or_control(
                at,
                candidate,
                (of, counter, *count),
                (object, controller),
                applied,
            ),
            ReplaceBy::BeholdOrTapped(of) => {
                self.reveal_or_tapped(at, candidate, (of, true), (object, controller), applied)
            }
            ReplaceBy::R7071ExileTwoAsCopy { of } => {
                self.r7071_exile_two(at, candidate, of, (object, controller), applied)
            }
            ReplaceBy::R109EntersAttached(to) => {
                self.r109_enters_attached(at, candidate, to, (object, controller), applied)
            }
            ReplaceBy::R612MayExchangeTextBoxes(with) => {
                self.r612_may_exchange(at, candidate, with, (object, controller), applied)
            }
            ReplaceBy::R114ChooseObject(what) => {
                self.r114_choose_object(at, candidate, what, (object, controller), applied)
            }
            ReplaceBy::PayOrGraveyard {
                cost,
                optional,
                r118_counter_each,
            } => {
                let paid = (cost, *optional, r118_counter_each.as_slice());
                self.e14b_pay_or_graveyard(at, candidate, paid, (object, controller), applied)
            }
            ReplaceBy::TappedForCounters { counter, count } => {
                let got = (counter, *count);
                self.w13b_tapped_for_counters(at, candidate, got, (object, controller), applied)
            }
            ReplaceBy::DayIfNeither => {
                self.day_if_neither(at, applied);
                Ok(Applied::Done)
            }
            ReplaceBy::AsEnters(effects) => {
                let unit = Unit::Enter { object, controller };
                Ok(self.r304_as_enters(at, candidate, effects, &unit, applied))
            }
            ReplaceBy::R614EntersThen(effects) => {
                let unit = Unit::Enter { object, controller };
                Ok(self.r614_enters_then(at, candidate, effects, &unit, applied))
            }
            ReplaceBy::AsEntersWith {
                effects,
                counter,
                count,
            } => {
                let unit = Unit::Enter { object, controller };
                let with = (effects.as_slice(), counter, count);
                Ok(self.r304_as_enters_with(at, candidate, with, &unit, applied))
            }
            ReplaceBy::ChooseAfter { first, choice } => {
                let unit = Unit::Enter { object, controller };
                self.r5504_choose_after(at, candidate, (first, *choice), &unit, applied)
            }
            _ => self.enter(at, candidate, by, object, controller, applied),
        }
    }

    /// The Aura's umbra armor saves the creature: its damage is removed in place of its destruction, and the Aura is
    /// destroyed (CR 702.89a). That destruction is an event of its own that other effects replace, unless the batch
    /// already moves the Aura or it is indestructible.
    /// The damage at `at` is dealt as it was, and the damage already marked on `object` is removed just before it
    /// (Wolverine, Fierce Fighter); a permanent with none marked loses nothing.
    fn r6013_heal_first(&mut self, at: usize, object: ObjectId, applied: Vec<Origin>) {
        self.slots[at].applied = applied;
        let marked = self
            .state
            .object(object)
            .and_then(|object| object.permanent.as_ref())
            .is_some_and(|permanent| permanent.damage() > 0 || permanent.deathtouched());
        if marked {
            self.slots.insert(
                at,
                Slot {
                    item: Item::One(Event::DamageRemoved { object }),
                    applied: Vec::new(),
                    frozen: true,
                },
            );
        }
    }

    fn umbra(&mut self, at: usize, candidate: &Candidate, creature: ObjectId) {
        let aura = candidate.object;
        let mut slots = vec![Slot {
            item: Item::One(Event::DamageRemoved { object: creature }),
            applied: Vec::new(),
            frozen: true,
        }];
        let state = self.state;
        let destroyable = state.object(aura.id).filter(|object| {
            object.zone() == Zone::Battlefield
                && object.counter() == aura.counter
                && !keywords::is_indestructible(state, aura.id)
        });
        let leaving = self.slots.iter().any(|slot| {
            matches!(&slot.item, Item::One(event)
                if moving(state, event).is_some_and(|(object, _, _)| object == aura.id))
        });
        if let (Some(object), false) = (destroyable, leaving) {
            slots.push(Slot::new(Item::One(Event::ZoneChanged {
                object: aura.id,
                from: Zone::Battlefield,
                to: Zone::Graveyard(object.owner()),
                cause: ZoneCause::Destroyed,
            })));
        }
        self.slots.splice(at..=at, slots);
    }

    /// Puts the commander the draw at `at` would take into its owner's command zone instead: no card is drawn.
    fn pull_drawn_commander(&mut self, at: usize, player: PlayerId, applied: &[Origin]) {
        let Some(object) = self.drawn_at(at) else {
            return;
        };
        let Some(owner) = self.state.object(object).map(GameObject::owner) else {
            return;
        };
        self.pulled.push(object);
        self.redirect(
            at,
            object,
            Zone::Library(player),
            Zone::Command(owner),
            applied,
        );
    }

    /// Takes from the damage of the event what the effect prevents: all of it, or as much as the effect has left (the
    /// shield remembers what it used). Lifelink gains what the damage that is left is.
    /// The permanent with the replacement loses one counter of the kind, if it holds one: the removal takes the place of
    /// the damage event the prevention took out at `at`.
    fn lose_counter(
        &mut self,
        at: usize,
        candidate: &Candidate,
        kind: &CounterKind,
        applied: Vec<Origin>,
    ) {
        // Damage dealt at once applies the effect once and removes one counter however many sources deal it (the
        // Oathsworn Knight ruling), so a removal this effect already queued in the batch is the one.
        let once = self.slots.iter().any(|slot| {
            slot.applied.contains(&candidate.origin)
                && matches!(
                    &slot.item,
                    Item::One(Event::CountersChanged(CountersChanged { on, counter, delta }))
                        if *on == Target::Object(candidate.object) && counter == kind && *delta < 0
                )
        });
        let holds = !once
            && self.state.object(candidate.object.id).is_some_and(|card| {
                card.counter() == candidate.object.counter
                    && card
                        .permanent()
                        .is_some_and(|held| held.counters_of(kind) > 0)
            });
        if !holds {
            return;
        }
        self.slots.insert(
            at.min(self.slots.len()),
            Slot {
                item: Item::One(Event::CountersChanged(CountersChanged {
                    on: Target::Object(candidate.object),
                    counter: kind.clone(),
                    delta: -1,
                })),
                applied,
                frozen: false,
            },
        );
    }

    fn prevent(&mut self, at: usize, candidate: &Candidate, by: &ReplaceBy, applied: Vec<Origin>) {
        let Item::One(Event::DamageDealt {
            source,
            target,
            amount,
            deathtouch,
            form,
            toxic,
            unpreventable,
        }) = self.slots[at].item.clone()
        else {
            self.slots[at].applied = applied;
            return;
        };
        let most = match by {
            ReplaceBy::PreventUpTo(most) => *most,
            ReplaceBy::R615PreventOfEachSource(Amount::Fixed(most)) => {
                u32::try_from(*most).unwrap_or(0)
            }
            ReplaceBy::PreventHalf => amount.div_ceil(2),
            ReplaceBy::PreventHalfNext => amount / 2,
            _ => u32::MAX,
        };
        let taken = most.min(amount);
        if matches!(by, ReplaceBy::R615PreventOfEachSource(_)) {
            *(self.r615_prevented)
                .entry((candidate.object.id, source))
                .or_default() += taken;
        }
        if let Origin::Shield(id) = candidate.origin
            && let Some(left) = self.left.get_mut(&id)
        {
            *left = left.saturating_sub(taken);
            if !self.touched.contains(&id) {
                self.touched.push(id);
            }
        }
        // A shield for the next damage ends with the first event it prevents.
        if let Origin::Shield(id) = candidate.origin
            && self.shields.iter().any(|effect| {
                effect.id == id
                    && matches!(&effect.rule, Rule::PreventDamage(shield) if shield.once)
            })
        {
            self.spent.insert(id);
            self.next_source.entry(id).or_insert(source);
            if !self.touched.contains(&id) {
                self.touched.push(id);
            }
        }
        let now = amount - taken;
        self.follow_lifelink(at, source, amount, now);
        // The prevention is an event of its own after the damage, which nothing replaces (CR 615).
        if taken > 0 {
            self.slots.insert(
                at + 1,
                Slot {
                    item: Item::One(Event::DamagePrevented {
                        source,
                        target,
                        amount: taken,
                    }),
                    applied: Vec::new(),
                    frozen: true,
                },
            );
        }
        if now == 0 {
            self.slots.remove(at);
        } else {
            self.slots[at] = Slot {
                item: Item::One(Event::DamageDealt {
                    source,
                    target,
                    amount: now,
                    deathtouch,
                    form,
                    toxic,
                    unpreventable,
                }),
                applied,
                frozen: false,
            };
        }
    }

    /// A shield for the next damage ends with the first event it changes.
    fn end_once_shield(&mut self, candidate: &Candidate) {
        let Origin::Shield(id) = candidate.origin else {
            return;
        };
        let once = self.shields.iter().any(|effect| {
            effect.id == id
                && (matches!(&effect.rule, Rule::PreventDamage(shield) if shield.once)
                    || rmt5_next::is_next(&effect.rule))
        });
        if once {
            self.spent.insert(id);
            if !self.touched.contains(&id) {
                self.touched.push(id);
            }
        }
    }

    /// The permanent regenerates instead of being destroyed; the shield is used up.
    fn regenerate(&mut self, at: usize, candidate: &Candidate) {
        let (Origin::Shield(id), Some(object)) =
            (candidate.origin, destroyed(&self.slots[at].item))
        else {
            return;
        };
        self.spent.insert(id);
        self.touched.push(id);
        self.slots[at] = Slot {
            item: Item::One(Event::Regenerated {
                object,
                shield: Some(id),
            }),
            applied: vec![candidate.origin],
            frozen: true,
        };
    }

    /// What the shields the batch used did to them: a shield with nothing left ends, another remembers what is left.
    fn shield_events(&self) -> Vec<Event> {
        self.touched
            .iter()
            .map(|id| match self.left.get(id) {
                Some(left) if *left > 0 && !self.spent.contains(id) => Event::ShieldUsed {
                    id: *id,
                    left: *left,
                },
                _ => Event::RuleExpired { id: *id },
            })
            .collect()
    }

    /// Multiplies or increases the number in the event: the tokens, the damage, the counters, the life, the cards drawn.
    #[allow(clippy::too_many_lines)] // one arm for each kind of number
    fn scale(
        &mut self,
        at: usize,
        by: &ReplaceBy,
        applied: &[Origin],
    ) -> Result<(), crate::bound::TooMany> {
        let more = |amount: u32| match by {
            ReplaceBy::Multiply(times) => amount.saturating_mul(*times),
            ReplaceBy::Add(extra) => amount.saturating_add(*extra),
            ReplaceBy::Half => amount / 2,
            ReplaceBy::Subtract(less) => amount.saturating_sub(*less),
            ReplaceBy::Cap(most) => amount.min(*most),
            _ => amount,
        };
        let size = |count: u32| usize::try_from(count).unwrap_or(usize::MAX);
        match &self.slots[at].item {
            Item::Tokens(run) => {
                let made = match by {
                    ReplaceBy::Multiply(times) => run.len().saturating_mul(size(*times)),
                    ReplaceBy::Add(extra) => run.len().saturating_add(size(*extra)),
                    _ => run.len(),
                };
                crate::bound::tokens(self.state, made)?;
            }
            Item::One(Event::CardDrawn { .. } | Event::DrewFromEmptyLibrary { .. }) => {
                crate::bound::at_once(self.slots.len().saturating_add(size(more(1))))?;
            }
            Item::One(_) => {}
        }
        if let Item::Tokens(run) = &self.slots[at].item {
            mtg_core::halt::spend_on(run.len());
        }
        let item = self.slots[at].item.clone();
        let mut twins: Vec<(ObjectId, ObjectId)> = Vec::new();
        let rebuilt: Vec<Item> = match item {
            Item::Tokens(run) => {
                let mut made: Vec<TokenCreated> = Vec::new();
                let mut copy = |step: &mut Pass<'_>, token: &TokenCreated| {
                    let fresh = TokenCreated {
                        object: ObjectId(step.next_id),
                        ..token.clone()
                    };
                    step.next_id += 1;
                    if token.attacking.is_some() {
                        step.ce7_added.push(fresh.object);
                    }
                    twins.push((token.object, fresh.object));
                    fresh
                };
                match by {
                    ReplaceBy::Multiply(times) => {
                        for token in &run {
                            made.push(token.clone());
                            for _ in 1..*times {
                                made.push(copy(self, token));
                            }
                        }
                    }
                    ReplaceBy::Add(extra) => {
                        made.extend(run.iter().cloned());
                        if let Some(last) = run.last() {
                            for _ in 0..*extra {
                                made.push(copy(self, last));
                            }
                        }
                    }
                    _ => made = run,
                }
                let counters = self.cle3_twin_counters(&twins);
                self.twins.extend(twins);
                std::iter::once(Item::Tokens(made))
                    .chain(counters)
                    .collect()
            }
            Item::One(Event::DamageDealt {
                source,
                target,
                amount,
                deathtouch,
                form,
                toxic,
                unpreventable,
            }) => {
                let now = more(amount);
                self.follow_lifelink(at, source, amount, now);
                // Damage brought to 0 by a replacement is not dealt (CR 120.8).
                if now == 0 {
                    Vec::new()
                } else {
                    vec![Item::One(Event::DamageDealt {
                        source,
                        target,
                        amount: now,
                        deathtouch,
                        form,
                        toxic,
                        unpreventable,
                    })]
                }
            }
            Item::One(Event::CountersChanged(changed)) => {
                let now = more(changed.delta.unsigned_abs());
                counters_scaled(changed, now)
            }
            Item::One(Event::LifeGained { player, amount }) => vec![Item::One(Event::LifeGained {
                player,
                amount: more(amount),
            })],
            Item::One(event @ (Event::CardDrawn { .. } | Event::DrewFromEmptyLibrary { .. })) => {
                self.draws_changed = true;
                let count = more(1);
                (0..count).map(|_| Item::One(event.clone())).collect()
            }
            other @ Item::One(_) => vec![other],
        };
        let slots: Vec<Slot> = rebuilt
            .into_iter()
            .enumerate()
            .map(|(index, item)| {
                let mut applied = applied.to_vec();
                // The questions of the commander and of a dredge were about the first card drawn: another draw is
                // another event.
                if index > 0 && matches!(item, Item::One(Event::CardDrawn { .. })) {
                    applied.retain(|origin| {
                        !matches!(origin, Origin::Commander(_) | Origin::Dredge(_))
                    });
                }
                Slot {
                    item,
                    applied,
                    frozen: false,
                }
            })
            .collect();
        self.slots.splice(at..=at, slots);
        Ok(())
    }

    /// The counters the tokens of the batch enter with and what they enter attached to, once more for each token made beside
    /// them.
    fn cle3_twin_counters(&self, twins: &[(ObjectId, ObjectId)]) -> Vec<Item> {
        twins
            .iter()
            .flat_map(|(first, twin)| {
                self.slots.iter().filter_map(move |slot| match &slot.item {
                    Item::One(Event::Attached { object, to }) if object == first => {
                        Some(Item::One(Event::Attached {
                            object: *twin,
                            to: *to,
                        }))
                    }
                    Item::One(Event::AttachedToPlayer { object, player }) if object == first => {
                        Some(Item::One(Event::AttachedToPlayer {
                            object: *twin,
                            player: *player,
                        }))
                    }
                    Item::One(Event::CountersChanged(changed)) => {
                        let on = changed.on.object().filter(|on| on.id == *first)?;
                        let mut changed = changed.clone();
                        changed.on = Target::Object(ObjectRef { id: *twin, ..on });
                        Some(Item::One(Event::CountersChanged(changed)))
                    }
                    _ => None,
                })
            })
            .collect()
    }

    /// The life a source with lifelink gains with the damage it deals is gained with the damage it deals now: the one gain
    /// for all it deals in the batch comes after the last of that damage (`damage::one_gain_a_source`).
    fn follow_lifelink(&mut self, at: usize, source: ObjectId, before: u32, now: u32) {
        let dealer = crate::damage::Dealer::live(self.state, source);
        let mut dealt = Some(source);
        let mut gain = None;
        for (place, slot) in self.slots.iter().enumerate().skip(at + 1) {
            match &slot.item {
                Item::One(Event::DamageDealt { source: next, .. }) => dealt = Some(*next),
                Item::One(Event::LifeGained { player, amount })
                    if dealt == Some(source)
                        && *amount >= before
                        && dealer.lifelink_for(*player) =>
                {
                    gain = Some(place);
                    break;
                }
                Item::One(Event::DamagePrevented { .. }) => {}
                // Only the gain that follows the damage of the source at once is its own.
                _ => dealt = None,
            }
        }
        let Some(place) = gain else { return };
        if let Item::One(Event::LifeGained { amount, .. }) = &mut self.slots[place].item {
            *amount = *amount - before + now;
            if *amount == 0 {
                self.slots.remove(place);
            }
        }
    }

    /// The delayed trigger that lets the controller of a rebound spell cast the card from exile at the beginning of their
    /// next upkeep, without paying its mana cost (CR 702.88a). It names the card as the object it becomes in exile.
    fn rebound_cast(&self, spell: ObjectId) -> Option<Event> {
        let object = self.state.object(spell)?;
        let mut snapshot = crate::snapshot::snapshot(self.state, spell)?;
        snapshot.counter += 1;
        snapshot.zone = Zone::Exile;
        Some(Event::DelayedTriggerCreated(Box::new(
            crate::triggers::DelayedCreated {
                id: crate::triggers::DelayedId(self.state.next_delayed),
                source: ObjectRef {
                    id: spell,
                    counter: object.counter() + 1,
                },
                snapshot,
                controller: object.controller(),
                ability: 0,
                when: mtg_cards::trigger::TriggerPattern::StepBegins {
                    step: mtg_cards::trigger::Step::Upkeep,
                    whose: Ref::You,
                },
                once: true,
                this_turn: false,
                later_turn: false,
                until: None,
                effects: vec![mtg_cards::effect::Effect::CastFromZone {
                    at_most: None,
                    spell: None,
                    rather: None,
                    additional: None,
                    spend_as: mtg_cards::modify::SpendAs::default(),
                    who: Ref::You,
                    what: Ref::This,
                    free: true,
                    play: false,
                    way: None,
                    transformed: false,
                    bind: None,
                    otherwise: Vec::new(),
                    must: false,
                }],
                targets: Vec::new(),
                bindings: Vec::new(),
                intervening_if: None,
                kept: None,
                origin: crate::abilities::AbilitySource::default(),
                shield: None,
            },
        )))
    }

    /// The delayed trigger of paradigm: at the beginning of each of its controller's precombat main phases for the rest of
    /// the game, they may copy the card exiled with paradigm and cast the copy without paying its mana cost. Only the
    /// first spell of a name its controller resolves sets it up: none when one of theirs already waits with that name.
    fn paradigm_cast(&self, spell: ObjectId) -> Option<Event> {
        let object = self.state.object(spell)?;
        let name = &object.card().name;
        let waiting = self.state.delayed.iter().any(|delayed| {
            delayed.controller == object.controller()
                && is_paradigm_cast(&delayed.rules)
                && match &delayed.kept {
                    Some(kept) => kept.definition.name == *name,
                    None => (self.state.object(delayed.source.id))
                        .is_some_and(|source| source.card().name == *name),
                }
        });
        if waiting {
            return None;
        }
        let mut snapshot = crate::snapshot::snapshot(self.state, spell)?;
        snapshot.counter += 1;
        snapshot.zone = Zone::Exile;
        // The copy of a spell leaves no card: the trigger keeps what it was.
        let kept = object.is_spell_copy().then(|| {
            Box::new(crate::copies::KeptSpell {
                of: object.reference(),
                definition: Arc::new(crate::copies::spell_values(object).0),
                choices: crate::choose::Choices::default(),
            })
        });
        Some(Event::DelayedTriggerCreated(Box::new(
            crate::triggers::DelayedCreated {
                id: crate::triggers::DelayedId(self.state.next_delayed),
                source: ObjectRef {
                    id: spell,
                    counter: object.counter() + 1,
                },
                snapshot,
                controller: object.controller(),
                ability: 0,
                when: mtg_cards::trigger::TriggerPattern::StepBegins {
                    step: mtg_cards::trigger::Step::Main1,
                    whose: Ref::You,
                },
                once: false,
                this_turn: false,
                later_turn: false,
                until: Some(mtg_cards::modify::Duration::Forever),
                effects: paradigm_effects(),
                targets: Vec::new(),
                bindings: Vec::new(),
                intervening_if: None,
                kept,
                origin: crate::abilities::AbilitySource::default(),
                shield: None,
            },
        )))
    }

    /// Sends the object that would move to `destination` instead.
    fn redirect(
        &mut self,
        at: usize,
        object: ObjectId,
        from: Zone,
        destination: Zone,
        applied: &[Origin],
    ) {
        let item = self.slots[at].item.clone();
        let Item::One(event) = item else {
            return;
        };
        let moved = |cause: ZoneCause| Event::ZoneChanged {
            object,
            from,
            to: destination,
            cause,
        };
        let events: Vec<Event> = match event {
            Event::ZoneChanged { cause, .. } => vec![moved(cause)],
            Event::CreatureDied { cause, .. } => {
                vec![moved(ZoneCause::StateBased(StateRule::Died(cause)))]
            }
            Event::CardDiscarded { .. } => vec![moved(ZoneCause::Discarded)],
            Event::CardDrawn { .. } => vec![moved(ZoneCause::Moved)],
            // A copy of a spell with paradigm ceases to exist as it resolves, in exile as anywhere (CR 704.5e).
            resolved @ Event::SpellResolved { .. }
                if applied.contains(&Origin::Paradigm)
                    && (self.state.object(object)).is_some_and(GameObject::is_spell_copy) =>
            {
                std::iter::once(resolved)
                    .chain(self.paradigm_cast(object))
                    .collect()
            }
            Event::SpellResolved { .. } => {
                // An Adventure that the Adventure rule exiles is on an adventure; one that another effect exiled is
                // not (CR 715.4).
                let cause = if applied.contains(&Origin::Adventure) {
                    ZoneCause::Adventure
                } else {
                    ZoneCause::Moved
                };
                // The spell would have gone to its owner's graveyard and then given priority to the active player.
                let holder = self
                    .state
                    .turn_order_from(self.state.turn().active())
                    .first()
                    .copied();
                std::iter::once(moved(cause))
                    .chain(
                        applied
                            .contains(&Origin::Rebound)
                            .then(|| self.rebound_cast(object))
                            .flatten(),
                    )
                    .chain(
                        applied
                            .contains(&Origin::Paradigm)
                            .then(|| self.paradigm_cast(object))
                            .flatten(),
                    )
                    .chain(holder.map(|player| Event::PriorityGranted { player }))
                    .collect()
            }
            ended @ Event::ResolutionEnded { outcome, .. } => {
                vec![moved(outcome.move_cause()), ended]
            }
            other => vec![other],
        };
        // What carries the move out (the end of the resolution, the priority after it) is not replaced a second time.
        let slots: Vec<Slot> = events
            .into_iter()
            .map(|event| Slot {
                frozen: matches!(
                    event,
                    Event::ResolutionEnded { .. } | Event::PriorityGranted { .. }
                ),
                item: Item::One(event),
                applied: applied.to_vec(),
            })
            .collect();
        self.slots.splice(at..=at, slots);
        // An object sent elsewhere, with the other cards of a merged permanent that go with it, is not among the cards
        // an effect then bottoms or shuffles into the library; a card set apart goes where it was set to.
        let mut gone: Vec<ObjectId> = self
            .state
            .object(object)
            .map_or_default(crate::merged::cards_apart)
            .into_iter()
            .filter(|card| self.parted_in_batch(object, *card).is_none())
            .collect();
        gone.push(object);
        self.out_of_library_batches(&gone);
    }

    /// Drops the `Entered` event of `object`, the copy it would enter as and the counters it would enter with when nothing in the batch still puts it onto the battlefield (a replacement
    /// sent it elsewhere).
    pub(super) fn drop_stray_entered(&mut self, object: ObjectId) {
        let arrives = self.slots.iter().any(|slot| {
            matches!(
                &slot.item,
                Item::One(Event::ZoneChanged { object: o, to: Zone::Battlefield, .. }) if *o == object
            )
        });
        if !arrives {
            self.slots.retain(|slot| match &slot.item {
                Item::One(Event::Entered { object: o, .. }) => *o != object,
                Item::One(Event::BecameCopy(copy)) => copy.object != object,
                Item::One(Event::CountersChanged(counters)) => {
                    !matches!(counters.on, Target::Object(on) if on.id == object)
                }
                _ => true,
            });
        }
    }

    /// The `Entered` event that follows the enter event of `object`, made when the batch has none yet.
    fn entered_at(&mut self, at: usize, object: ObjectId, controller: PlayerId) -> usize {
        let existing = self.slots.iter().position(|slot| {
            matches!(&slot.item, Item::One(Event::Entered { object: o, .. }) if *o == object)
        });
        existing.unwrap_or_else(|| {
            let applied = self.slots[at].applied.clone();
            self.slots.insert(
                at + 1,
                Slot {
                    item: Item::One(Event::Entered {
                        object,
                        tapped: false,
                        controller,
                        chosen: None,
                    }),
                    applied,
                    frozen: false,
                },
            );
            at + 1
        })
    }

    /// The choice made as the card enters, kept with its enter event. A Saga with read ahead enters with as many lore
    /// counters as the chapter chosen (CR 702.155b): the lore counter it enters with (`saga::entering`) becomes that many.
    fn w2b_remember(
        &mut self,
        at: usize,
        object: ObjectId,
        controller: PlayerId,
        chosen: Option<Chosen>,
    ) {
        if let Some(Chosen::Chapter(chapter)) = chosen
            && let Ok(count) = i32::try_from(chapter)
        {
            self.w2b_lore_to(object, count);
        }
        let entered = self.entered_at(at, object, controller);
        if let Item::One(Event::Entered { chosen: slot, .. }) = &mut self.slots[entered].item {
            *slot = chosen;
        }
    }

    /// Keeps a secret choice off the public `Entered` event: the permanent enters with no choice and a
    /// `R110ChoseSecretly` right after it, which only its controller sees, gives it the value (CR 706).
    fn r110_remember_secretly(
        &mut self,
        at: usize,
        object: ObjectId,
        controller: PlayerId,
        chosen: Option<Chosen>,
    ) {
        let Some(chosen) = chosen else {
            return;
        };
        let entered = self.entered_at(at, object, controller);
        self.slots.insert(
            entered + 1,
            Slot {
                item: Item::One(Event::R110ChoseSecretly { object, chosen }),
                applied: Vec::new(),
                frozen: true,
            },
        );
    }

    /// Sets the lore counters the Saga `object` enters with to `count`.
    fn w2b_lore_to(&mut self, object: ObjectId, count: i32) {
        for slot in &mut self.slots {
            if let Item::One(Event::CountersChanged(change)) = &mut slot.item
                && change.counter == CounterKind::lore()
                && matches!(change.on, Target::Object(on) if on.id == object)
            {
                change.delta = count;
            }
        }
    }

    /// Changes how the card enters: tapped, with counters, with a choice made, or with life paid.
    #[allow(clippy::too_many_lines)]
    fn enter(
        &mut self,
        at: usize,
        candidate: &Candidate,
        by: &ReplaceBy,
        object: ObjectId,
        controller: PlayerId,
        mut applied: Vec<Origin>,
    ) -> Result<Applied, EngineError> {
        let source = candidate.object.id;
        let set_tapped = |step: &mut Pass<'_>, at: usize, to: bool| {
            let entered = step.entered_at(at, object, controller);
            if let Item::One(Event::Entered { tapped, .. }) = &mut step.slots[entered].item {
                *tapped = to;
            }
        };
        let tapped = |step: &mut Pass<'_>, at: usize| set_tapped(step, at, true);
        match by {
            ReplaceBy::Tapped => tapped(self, at),
            ReplaceBy::Untapped => set_tapped(self, at, false),
            ReplaceBy::WithCounters {
                counter,
                count,
                tapped: and_tapped,
            } => {
                self.enter_with_counters(at, candidate, object, counter, count, &applied)?;
                if *and_tapped {
                    tapped(self, at);
                }
            }
            ReplaceBy::WithCountersAnd {
                counter,
                count,
                mods,
                also,
            } => {
                self.enter_with_counters(at, candidate, object, counter, count, &applied)?;
                for more in also {
                    self.enter_with_counters(
                        at,
                        candidate,
                        object,
                        &more.counter,
                        &more.count,
                        &applied,
                    )?;
                }
                self.enter_with_changes(at, object, controller, mods, &applied)?;
            }
            ReplaceBy::WithKindsOn(of) => {
                for kind in self.r6102_kinds_on(candidate, of)? {
                    let one = mtg_cards::value::Amount::Fixed(1);
                    self.enter_with_counters(at, candidate, object, &kind, &one, &applied)?;
                }
            }
            ReplaceBy::Tribute(count) => {
                if let Asked::Ask(decision) =
                    self.tribute(at, candidate, object, controller, *count, &applied)?
                {
                    return Ok(Applied::Ask(decision));
                }
            }
            ReplaceBy::MayWithCounters { counter, count } => {
                match self.takes_counters(source, controller)? {
                    Asked::Ask(decision) => return Ok(Applied::Ask(decision)),
                    Asked::Got(true) => {
                        self.enter_with_counters(at, candidate, object, counter, count, &applied)?;
                    }
                    Asked::Got(false) => {}
                }
            }
            ReplaceBy::PayLifeOrTapped(life) => {
                match self.pays_life((source, object), controller, *life)? {
                    Asked::Ask(decision) => return Ok(Applied::Ask(decision)),
                    Asked::Got(true) => {
                        self.slots.insert(
                            at,
                            Slot {
                                item: Item::One(Event::LifePaid {
                                    player: controller,
                                    amount: *life,
                                    beyond: 0,
                                }),
                                applied: Vec::new(),
                                frozen: false,
                            },
                        );
                        // The enter event moved one place on.
                        self.slots[at + 1].applied = applied;
                        return Ok(Applied::Done);
                    }
                    Asked::Got(false) => tapped(self, at),
                }
            }
            ReplaceBy::EntersPrepared => self.enters_prepared(at, object, controller),
            ReplaceBy::R122TappedAndAttacking => {
                return self.r122_tapped_and_attacking(at, (object, controller), applied);
            }
            ReplaceBy::Choose(EntersChoice::RevealedNonlandName) => {
                return self.r4702_revealed_name(at, source, object, controller, applied);
            }
            ReplaceBy::Choose(_) | ReplaceBy::ChooseWord(_) | ReplaceBy::OpponentChooses(_) => {
                let chosen = match self.e15f_chosen(source, controller, by)? {
                    Asked::Ask(decision) => return Ok(Applied::Ask(decision)),
                    Asked::Got(chosen) => chosen,
                };
                if matches!(by, ReplaceBy::Choose(EntersChoice::R110SecretOpponent)) {
                    self.r110_remember_secretly(at, object, controller, chosen);
                } else {
                    self.w2b_remember(at, object, controller, chosen);
                }
            }
            ReplaceBy::UnderChosenOpponent => {
                if let Asked::Ask(decision) = self.ep28_under(at, source, object, controller)? {
                    return Ok(Applied::Ask(decision));
                }
            }
            ReplaceBy::Mill(count) => self.r303_mills(at, candidate, controller, count)?,
            ReplaceBy::BecomesChoice(forms) => {
                match self.r303_becomes_form(at, source, object, controller, forms, &applied)? {
                    Asked::Ask(decision) => return Ok(Applied::Ask(decision)),
                    // The choice among the copied rules is this one, already made.
                    Asked::Got(rule) => applied
                        .extend(rule.map(|rule| Origin::Copied(AbilityRef::printed(object, rule)))),
                }
            }
            ReplaceBy::AsCopy {
                of,
                except,
                tapped: enters_tapped,
                until_end_of_turn,
                must,
                counters,
                except_if,
                r109_embalmed,
                r707_when_you_do,
                r115_turned_up,
                r121_copied_counters,
            } => {
                let embalmed = (!r109_embalmed.is_empty() && self.r109_embalmed(object))
                    .then_some(r109_embalmed.as_slice());
                let bound = self.r109_bound(candidate);
                let lki = self.r109_lki(candidate);
                let copy = match self.copies(
                    (candidate.object, &bound, &lki),
                    controller,
                    object,
                    (of, *must),
                    except,
                    embalmed,
                )? {
                    Asked::Ask(decision) => return Ok(Applied::Ask(decision)),
                    Asked::Got(copy) => copy,
                };
                if let Some(mut copy) = copy {
                    copy.until_end_of_turn = *until_end_of_turn;
                    copy.r115_until_face_down = *r115_turned_up;
                    // "Enter tapped as a copy": only the copy is tapped.
                    if *enters_tapped {
                        tapped(self, at);
                    }
                    let copied = copy.of;
                    self.begin_copy(at, copy, &applied);
                    self.conditional_exceptions(candidate, object, copied, except_if)?;
                    self.r707_when_you_do(
                        at + 1,
                        candidate,
                        (object, controller),
                        copied,
                        r707_when_you_do,
                    );
                    self.r305c_copy_counters(at, candidate, object, copied, counters, &applied)?;
                    if *r121_copied_counters {
                        self.r121_copied_counters(at, candidate, object, copied, &applied)?;
                    }
                }
            }
            _ => {}
        }
        // The enter event itself stays, with the effect marked as applied to it.
        if let Some(slot) = self.slots.get_mut(at)
            && matches!(&slot.item, Item::One(event) if entering(self.state, event).is_some())
        {
            slot.applied = applied;
        }
        Ok(Applied::Done)
    }

    /// Whether the batch takes the permanent `id` off the battlefield already: what one card sacrifices as it enters,
    /// another that enters with it cannot sacrifice too (CR 702.82a).
    fn leaves_already(&self, id: ObjectId) -> bool {
        self.slots.iter().any(|slot| {
            matches!(
                &slot.item,
                Item::One(Event::ZoneChanged { object, from: Zone::Battlefield, .. }) if *object == id
            )
        })
    }

    /// Devours as the card enters (CR 702.82): `controller` picks any number of the permanents they control that the
    /// keyword names, each is sacrificed before the card enters, and it enters with the counters for each. Nobody is
    /// asked when there is nothing to sacrifice.
    fn devour(
        &mut self,
        at: usize,
        candidate: &Candidate,
        by: &ReplaceBy,
        object: ObjectId,
        controller: PlayerId,
        applied: Vec<Origin>,
    ) -> Result<Applied, EngineError> {
        let ReplaceBy::Devour { counters, of } = by else {
            return Ok(Applied::Done);
        };
        let scope = Scope::announcing(self.state, candidate.controller, candidate.object);
        let options: Vec<ObjectId> = scope
            .matching(of)?
            .into_iter()
            .map(|named| named.id)
            .filter(|id| {
                *id != object
                    && self
                        .state
                        .object(*id)
                        .is_some_and(|permanent| permanent.zone() == Zone::Battlefield)
                    && crate::characteristics::controller_of(self.state, *id) == Some(controller)
                    && !self.leaves_already(*id)
            })
            .collect();
        let chosen: Vec<ObjectId> = if options.is_empty() {
            Vec::new()
        } else {
            match self.answer() {
                None => {
                    return Ok(Applied::Ask(Decision {
                        player: controller,
                        kind: DecisionKind::ChooseCards(CardsOptions {
                            one_per_name: false,
                            source: candidate.object.id,
                            max: u32::try_from(options.len()).unwrap_or(u32::MAX),
                            from: options,
                            min: 0,
                            text: crate::wording::sacrifice_as_enters(of),
                            can_cancel: false,
                            total: None,
                            groups: Vec::new(),
                            kinds: Vec::new(),
                            targeted: Box::default(),
                        }),
                    }));
                }
                Some((who, Choice::Cards(cards)))
                    if *who == controller
                        && cards.iter().all(|card| options.contains(card))
                        && cards.iter().collect::<BTreeSet<_>>().len() == cards.len() =>
                {
                    cards.clone()
                }
                Some(other) => {
                    return Err(Self::invalid(format!(
                        "{other:?} is no answer to the choice of what {controller:?} devours"
                    )));
                }
            }
        };
        let sacrifices: Vec<Slot> = chosen
            .iter()
            .filter_map(|id| {
                let owner = self.state.object(*id)?.owner();
                Some(Slot::new(Item::One(Event::ZoneChanged {
                    object: *id,
                    from: Zone::Battlefield,
                    to: Zone::Graveyard(owner),
                    cause: ZoneCause::Sacrificed,
                })))
            })
            .collect();
        let made = sacrifices.len();
        self.slots.splice(at..at, sacrifices);
        // The enter event moved to make room for the sacrifices.
        let entering = at + made;
        if let Some(slot) = self.slots.get_mut(entering) {
            slot.applied.clone_from(&applied);
        }
        let each = devoured_each(*counters, made);
        let gained = u32::try_from(made)
            .ok()
            .and_then(|made| made.checked_mul(each))
            .and_then(|total| i32::try_from(total).ok())
            .filter(|total| *total > 0);
        if let Some(slot) = w7e_devoured_slot(object, &chosen) {
            self.slots.insert(entering + 1, slot);
        }
        if let (Some(permanent), Some(delta)) = (self.r614_becomes(entering, object), gained) {
            let mut inherited = applied;
            inherited.dedup();
            // The counters go on the permanent the card becomes (CR 400.7), a token being that permanent already.
            let on = Target::Object(permanent);
            self.slots.insert(
                entering + 1,
                Slot {
                    item: Item::One(Event::CountersChanged(CountersChanged {
                        on,
                        counter: CounterKind::PlusOnePlusOne,
                        delta,
                    })),
                    applied: inherited,
                    frozen: false,
                },
            );
        }
        Ok(Applied::Done)
    }

    /// The abilities of a card that enters, each with whether it is read from copied values. A card that enters as a copy
    /// has the copied values from the start (CR 614.12a), so the effects they print about entering, and those their
    /// keywords add (vanishing, devour), apply in place of its own.
    fn own_abilities(&self, object: ObjectId) -> Vec<(AbilityRef, Arc<Ability>, bool)> {
        let own: Vec<(AbilityRef, Arc<Ability>, bool)> = match self.entering_copy(object) {
            Some(copy) => crate::ability_reader::printed_rules(&copy.definition)
                .enumerate()
                .flat_map(|(index, rules)| {
                    let added = match &**rules {
                        Ability::Keyword(keyword) => crate::ability_reader::provided(
                            object,
                            keyword,
                            AbilitySource::PrintedKeyword(index),
                        ),
                        _ => Vec::new(),
                    };
                    std::iter::once((AbilityRef::printed(object, index), Arc::clone(rules)))
                        .chain(added)
                        .map(|(address, rules)| (address, rules, true))
                })
                .collect(),
            None => crate::ability_reader::arriving(self.state, object)
                .into_iter()
                .map(|(address, rules)| (address, rules, false))
                .collect(),
        };
        // Blood Moon and Humility take the abilities of what enters away before they apply (CR 614.12).
        let mut kept = self.mp6_kept(object, own);
        let given = crate::spend_rider::entering_abilities(self.state, object);
        kept.extend(
            given
                .into_iter()
                .map(|(address, rules)| (address, rules, false)),
        );
        kept
    }

    /// The copy the batch makes `object` as it enters, once the replacement that chose it has applied.
    fn entering_copy(&self, object: ObjectId) -> Option<&BecameCopy> {
        self.slots.iter().find_map(|slot| match &slot.item {
            Item::One(Event::BecameCopy(copy)) if copy.object == object => Some(copy),
            _ => None,
        })
    }

    /// Puts the copy right after the entering at `at`, so the effects of the copied values apply to its entering.
    fn begin_copy(&mut self, at: usize, copy: BecameCopy, applied: &[Origin]) {
        // Of two copy effects on one entering the one applied last says what it is, and the counters of the earlier one's
        // exception are not put (CR 707.9e).
        let earlier = self.slots.iter().position(|slot| {
            matches!(&slot.item, Item::One(Event::BecameCopy(earlier)) if earlier.object == copy.object)
        });
        if let Some(earlier) = earlier {
            let through = self.slots.remove(earlier).applied;
            self.slots.retain(|slot| {
                !matches!(&slot.item, Item::One(Event::CountersChanged(change))
                    if change.on.object().is_some_and(|on| on.id == copy.object)
                        && through.iter().all(|origin| slot.applied.contains(origin)))
            });
        }
        let mut inherited = applied.to_vec();
        inherited.dedup();
        let (object, definition) = (copy.object, copy.definition.clone());
        self.slots.insert(
            at + 1,
            Slot {
                item: Item::One(Event::BecameCopy(copy)),
                applied: inherited.clone(),
                frozen: false,
            },
        );
        self.clp_typed_by_copy(at, object, &inherited);
        self.begin_copied_counters(at, object, &definition, &inherited);
    }

    /// What `controller` has the card `entering` copy as it enters (CR 614.1c, 707.9): any permanent `of` selects, none
    /// or one by their choice, with the exceptions in the copiable values. Nobody is asked when nothing can be copied,
    /// since the battlefield is public.
    fn copies(
        &mut self,
        (source, bound, lki): (
            ObjectRef,
            &crate::resolve::Bindings,
            &[(ObjectRef, Arc<mtg_cards::CardDefinition>)],
        ),
        controller: PlayerId,
        entering: ObjectId,
        (of, must): (&Selector, bool),
        except: &[Modification],
        embalmed: Option<&[Modification]>,
    ) -> Result<Asked<Option<BecameCopy>>, EngineError> {
        let scope = Scope {
            bindings: bound,
            ..Scope::announcing(self.state, controller, source)
        };
        let options: Vec<ObjectId> = scope
            .matching(of)?
            .into_iter()
            .filter(|named| {
                named.id != entering
                    // A token entering with it is not on the battlefield yet.
                    && !self.r109_is_entering_token(named.id)
                    && self.state.object(named.id).is_some_and(may_be_copied)
            })
            .map(|named| named.id)
            .collect();
        if options.is_empty() {
            // A named object that has left is copied as it last existed on the battlefield.
            return match lki.first() {
                Some((of, values)) if must => {
                    let copy = (*of, (**values).clone());
                    Ok(Asked::Got(Some(Self::r109_copy_of(
                        &scope, entering, copy, except, embalmed,
                    )?)))
                }
                _ => Ok(Asked::Got(None)),
            };
        }
        // A copy that must be made of the one object there is asks nothing.
        let only = match options.as_slice() {
            [one] if must => Some(*one),
            _ => None,
        };
        let chosen = match only.map_or_else(|| self.answer(), |_| None) {
            None if only.is_some() => only,
            None => {
                return Ok(Asked::Ask(Decision {
                    player: controller,
                    kind: DecisionKind::ChooseCards(CardsOptions {
                        one_per_name: false,
                        source: source.id,
                        from: options,
                        min: u32::from(must),
                        max: 1,
                        text: crate::wording::enters_as_copy(of),
                        can_cancel: false,
                        total: None,
                        groups: Vec::new(),
                        kinds: Vec::new(),
                        targeted: Box::default(),
                    }),
                }));
            }
            Some((who, Choice::Cards(cards)))
                if *who == controller
                    && cards.len() <= 1
                    && (!must || cards.len() == 1)
                    && cards.iter().all(|card| options.contains(card)) =>
            {
                cards.first().copied()
            }
            Some(other) => {
                return Err(Self::invalid(format!(
                    "{other:?} is no answer to the choice of what {controller:?} copies"
                )));
            }
        };
        let Some(original) = chosen.and_then(|id| self.state.object(id)) else {
            return Ok(Asked::Got(None));
        };
        let of = original.reference();
        let values = copiable_values(self.state, of, None)
            .ok_or_else(|| Self::invalid(format!("{of:?} cannot be copied")))?;
        Ok(Asked::Got(Some(Self::r109_copy_of(
            &scope,
            entering,
            (of, values),
            except,
            embalmed,
        )?)))
    }

    /// The copy effect that makes `entering` a copy of `of` with these copiable values and the exceptions that always
    /// apply.
    fn r109_copy_of(
        scope: &Scope<'_>,
        entering: ObjectId,
        (of, mut values): (ObjectRef, mtg_cards::CardDefinition),
        except: &[Modification],
        embalmed: Option<&[Modification]>,
    ) -> Result<BecameCopy, EngineError> {
        let mut applying: Vec<&Modification> = except.iter().collect();
        applying.extend(embalmed.into_iter().flatten());
        for modification in applying {
            let modification = r6104_worked_out(scope, modification)?;
            if !values.except(&modification) {
                return Err(Self::invalid(format!(
                    "{modification:?} is no exception of a copy effect"
                )));
            }
        }
        // The token its own embalm made has no mana cost (CR 702.128a).
        if embalmed.is_some() {
            values.mana_cost = None;
        }
        Ok(BecameCopy {
            object: entering,
            of,
            definition: Arc::new(values),
            until_end_of_turn: false,
            until_next_turn_of: None,
            attached_by: None,
            r6104_while_tapped: None,
            ce8_until_left: None,
            r707_static: None,
            r115_until_face_down: false,
            r513_until_end_step: false,
        })
    }

    /// Gives the copy `object` enters as the exceptions of `except_if` whose condition the copy meets.
    fn conditional_exceptions(
        &mut self,
        candidate: &Candidate,
        object: ObjectId,
        copied: ObjectRef,
        except_if: &[mtg_cards::trigger::CopyExceptIf],
    ) -> Result<(), EngineError> {
        let mut applying: Vec<&Modification> = Vec::new();
        for entry in except_if {
            if self.copy_is(candidate, object, copied, &entry.of)? {
                applying.extend(&entry.except);
            }
        }
        if applying.is_empty() {
            return Ok(());
        }
        let Some(mut values) = self
            .entering_copy(object)
            .map(|copy| (*copy.definition).clone())
        else {
            return Ok(());
        };
        let scope = Scope::announcing(self.state, candidate.controller, candidate.object);
        for modification in applying {
            let modification = r6104_worked_out(&scope, modification)?;
            if !values.except(&modification) {
                return Err(Self::invalid(format!(
                    "{modification:?} is no exception of a copy effect"
                )));
            }
        }
        self.mp6_change_copy(object, values);
        Ok(())
    }

    /// Whether `what` selects the copy `object` enters as, judged as the permanent it will be before the exceptions and
    /// counters that hang on the answer (CR 707.9f): a land that is a creature for a turn is copied as a land. Who controls
    /// it is no characteristic (CR 109.3) and is asked of the permanent copied: "if you control that creature".
    fn copy_is(
        &self,
        candidate: &Candidate,
        object: ObjectId,
        copied: ObjectRef,
        what: &Selector,
    ) -> Result<bool, EngineError> {
        let judge = |state: &GameState, what: &Selector, named: ObjectRef| {
            Scope::announcing(state, candidate.controller, candidate.object).selects(what, named)
        };
        let (control, copy): (Vec<Pred>, Vec<Pred>) = what
            .0
            .iter()
            .cloned()
            .partition(|pred| matches!(pred, Pred::ControlledBy(_)));
        if !control.is_empty() && !judge(self.state, &Selector(control), copied)? {
            return Ok(false);
        }
        let copy = Selector(copy);
        let entered = self.mp6_as_entered(object);
        let holds = match entered
            .as_ref()
            .and_then(|after| Some((after, after.object(object)?.reference())))
        {
            Some((after, named)) => judge(after, &copy, named)?,
            None => judge(self.state, &copy, copied)?,
        };
        Ok(holds)
    }

    /// Whether the effect that was picked applies: the optional ones ask their player first (the commander rule, dredge).
    fn confirmed(&mut self, at: usize, candidate: &Candidate) -> Result<Asked<bool>, EngineError> {
        match &candidate.action {
            Action::Replace(ReplaceBy::Dredge(cards)) => self.dredge_wanted(at, candidate, *cards),
            Action::Replace(ReplaceBy::IntoLibrary { optional: true, .. }) => {
                self.r6008_library_wanted(at, candidate)
            }
            Action::Replace(ReplaceBy::Redirect { optional: true, .. }) => {
                self.clread19_redirect_wanted(at, candidate)
            }
            _ if matches!(candidate.origin, Origin::Commander(_)) => {
                self.may_go_to_command_zone(at, candidate)
            }
            _ => Ok(Asked::Got(true)),
        }
    }

    /// Whether the owner of a commander puts it into the command zone in place of the hand or library it would go to
    /// (CR 903.9b): asked yes or no. A no is remembered for the item, which then goes where it was going.
    fn may_go_to_command_zone(
        &mut self,
        at: usize,
        candidate: &Candidate,
    ) -> Result<Asked<bool>, EngineError> {
        let owner = candidate.controller;
        match self.answer() {
            None => {
                let card = candidate.object.id;
                let (to, name) = match self.unit(&self.slots[at].item) {
                    // A card of a merged permanent goes where it was set to, and is named by its own card.
                    Unit::Move { object, to, .. } => (
                        zone_word(self.parted_in_batch(object, card).unwrap_or(to)),
                        self.state
                            .object(object)
                            .and_then(|moving| crate::merged::card_name(moving, card)),
                    ),
                    Unit::Draw { .. } => ("drawing it", None),
                    _ => ("another zone", None),
                };
                let name = name
                    .or_else(|| {
                        self.state
                            .object(card)
                            .map(|card| card.card().name.as_str())
                    })
                    .unwrap_or("the commander");
                Ok(Asked::Ask(Decision {
                    player: owner,
                    kind: DecisionKind::YesNo(YesNoOptions::commander_return(
                        candidate.object.id,
                        format!("Put {name} into the command zone instead of {to}?"),
                    )),
                }))
            }
            Some((who, Choice::YesNo(yes))) if *who == owner => {
                let yes = *yes;
                if !yes {
                    self.slots[at].applied.push(candidate.origin);
                }
                Ok(Asked::Got(yes))
            }
            Some(other) => Err(Self::invalid(format!(
                "{other:?} is no answer to the commander question of {owner:?}"
            ))),
        }
    }

    /// Adds the event that puts `count` counters of the kind on the permanent `object` becomes, after its enter event at `at`.
    /// The kinds of counter the objects `of` names hold now, read from the source of the replacement, each once.
    fn r6102_kinds_on(
        &self,
        candidate: &Candidate,
        of: &mtg_cards::refs::Ref,
    ) -> Result<Vec<CounterKind>, EngineError> {
        let scope = Scope::announcing(self.state, candidate.controller, candidate.object);
        let mut kinds: Vec<CounterKind> = Vec::new();
        for named in scope.refs(of)? {
            let Some(holder) = named
                .object()
                .and_then(|o| self.state.object(o.id))
                .and_then(|o| o.permanent())
            else {
                continue;
            };
            for (kind, n) in holder.counters() {
                if n > 0 && !kinds.contains(kind) {
                    kinds.push(kind.clone());
                }
            }
        }
        Ok(kinds)
    }

    /// Joins the counters of one kind a permanent enters with, its own and those something else gives it, to one event:
    /// what replaces counters being put applies to all of them together and once (CR 614.5, 122.6a).
    fn clp_entering_together(&mut self, at: usize) {
        let entering = |slot: &Slot| match &slot.item {
            Item::One(Event::CountersChanged(changed)) if changed.delta > 0 && !slot.frozen => {
                match changed.on {
                    Target::Object(on) => Some((on, changed.counter.clone(), changed.delta)),
                    Target::Player(_) => None,
                }
            }
            _ => None,
        };
        let Some((on, kind, _)) = entering(&self.slots[at]) else {
            return;
        };
        if self.entering_controller(on.id).is_none() {
            return;
        }
        let mut more = 0_i32;
        let mut applied = Vec::new();
        let mut later = at + 1;
        while later < self.slots.len() {
            match entering(&self.slots[later]) {
                Some((other, counter, delta)) if other == on && counter == kind => {
                    more = more.saturating_add(delta);
                    applied.extend(self.slots.remove(later).applied);
                }
                _ => later += 1,
            }
        }
        if let Item::One(Event::CountersChanged(changed)) = &mut self.slots[at].item {
            changed.delta = changed.delta.saturating_add(more);
        }
        for origin in applied {
            if !self.slots[at].applied.contains(&origin) {
                self.slots[at].applied.push(origin);
            }
        }
    }

    fn enter_with_counters(
        &mut self,
        at: usize,
        candidate: &Candidate,
        object: ObjectId,
        counter: &CounterKind,
        count: &mtg_cards::value::Amount,
        applied: &[Origin],
    ) -> Result<(), EngineError> {
        // The card's own choice as it enters, made by a replacement applied before this one, counts already.
        let chosen = (candidate.object.id == object)
            .then(|| {
                self.slots.iter().find_map(|slot| match &slot.item {
                    Item::One(Event::Entered {
                        object: entering,
                        chosen: Some(chosen),
                        ..
                    }) if *entering == object => Some(chosen.clone()),
                    _ => None,
                })
            })
            .flatten();
        // "For each mana from a Treasure spent to cast them" reads the entering card as the affected object.
        let read = std::cell::Cell::new(false);
        let entering = self.state.object(object).map(|card| ObjectRef {
            id: object,
            counter: card.counter(),
        });
        let mut scope = Scope::announcing(self.state, candidate.controller, candidate.object)
            .with_entering(chosen.as_ref());
        if let Some(entering) = entering {
            scope = scope.with_affected(entering, &read);
        }
        let number = scope.amount(count)?.max(0);
        if let (Some(permanent), Ok(delta)) = (self.r614_becomes(at, object), i32::try_from(number))
            && delta > 0
        {
            let on = Target::Object(permanent);
            let mut inherited = applied.to_vec();
            inherited.dedup();
            let follow = Slot {
                item: Item::One(Event::CountersChanged(CountersChanged {
                    on,
                    counter: counter.clone(),
                    delta,
                })),
                applied: inherited,
                frozen: false,
            };
            self.slots.insert(at + 1, follow);
        }
        Ok(())
    }

    /// The permanent the card `object` entering at `at` becomes, which the counters it enters with go on (CR 400.7): one
    /// incarnation on for each move of the card the batch makes up to this entering; a token the batch creates already
    /// is that permanent in the view the step reads.
    fn r614_becomes(&self, at: usize, object: ObjectId) -> Option<ObjectRef> {
        let card = self.state.object(object)?;
        let moves = self.slots[..=at]
            .iter()
            .filter(|slot| {
                matches!(&slot.item, Item::One(Event::ZoneChanged { object: moved, .. }) if *moved == object)
            })
            .count();
        let on_from = if self.r109_is_entering_token(object) {
            0
        } else {
            u32::try_from(moves).unwrap_or(1).max(1)
        };
        Some(ObjectRef {
            id: object,
            counter: card.counter() + on_from,
        })
    }

    /// The counters a permanent entering as a copy of `copied` enters with: each entry whose selector the copy
    /// matches (CR 707.9f).
    fn r305c_copy_counters(
        &mut self,
        at: usize,
        candidate: &Candidate,
        object: ObjectId,
        copied: ObjectRef,
        counters: &[mtg_cards::trigger::CopyCounters],
        applied: &[Origin],
    ) -> Result<(), EngineError> {
        for entry in counters {
            if !entry.of.is_empty() && !self.copy_is(candidate, object, copied, &entry.of)? {
                continue;
            }
            self.enter_with_counters(at, candidate, object, &entry.counter, &entry.count, applied)?;
        }
        Ok(())
    }

    /// The permanent entering as a copy enters with as many more counters of each kind as the copied permanent has as
    /// it is copied; a copied object that has left the battlefield gives none.
    fn r121_copied_counters(
        &mut self,
        at: usize,
        candidate: &Candidate,
        object: ObjectId,
        copied: ObjectRef,
        applied: &[Origin],
    ) -> Result<(), EngineError> {
        let held: Vec<(CounterKind, u32)> = self
            .state
            .object(copied.id)
            .filter(|found| found.counter() == copied.counter)
            .and_then(|found| found.permanent())
            .map_or_default(|permanent| {
                permanent
                    .counters()
                    .map(|(kind, count)| (kind.clone(), count))
                    .collect()
            });
        for (kind, count) in held {
            let count = mtg_cards::value::Amount::Fixed(i32::try_from(count).unwrap_or(i32::MAX));
            self.enter_with_counters(at, candidate, object, &kind, &count, applied)?;
        }
        Ok(())
    }

    /// Whether `controller` has the permanent enter with counters: asked yes or no.
    fn takes_counters(
        &mut self,
        source: ObjectId,
        controller: PlayerId,
    ) -> Result<Asked<bool>, EngineError> {
        match self.answer() {
            None => Ok(Asked::Ask(Decision {
                player: controller,
                kind: DecisionKind::YesNo(YesNoOptions::new(
                    source,
                    "Have it enter with the counters?".to_owned(),
                )),
            })),
            Some((who, Choice::YesNo(yes))) if *who == controller => Ok(Asked::Got(*yes)),
            Some(other) => Err(Self::invalid(format!(
                "{other:?} is no answer to the counters of {controller:?}"
            ))),
        }
    }

    /// The name of `object`, which enters: that of the face a land is played as, "it" while nobody may know the name.
    fn entering_name(&self, object: ObjectId) -> String {
        let played = self.slots.iter().find_map(|slot| match &slot.item {
            Item::One(Event::LandPlayed {
                object: land, face, ..
            }) if *land == object => *face,
            _ => None,
        });
        self.state
            .object(object)
            .map(|card| {
                let card = card.card();
                played
                    .and_then(|face| card.faces.get(usize::from(face)))
                    .map_or(&card.name, |face| &face.name)
            })
            .filter(|name| !name.is_empty())
            .map_or_else(|| "it".to_owned(), ToOwned::to_owned)
    }

    /// Whether `controller` pays `life` as the card enters: asked yes or no, with No the only answer when they cannot
    /// pay, so the pace does not show whether they could.
    fn pays_life(
        &mut self,
        (source, object): (ObjectId, ObjectId),
        controller: PlayerId,
        life: u32,
    ) -> Result<Asked<bool>, EngineError> {
        let name = self.entering_name(object);
        let can_pay = life == 0
            || (!crate::rules::cant_lose_life(self.state, controller)
                && self
                    .state
                    .player(controller)
                    .is_some_and(|p| u32::try_from(p.life()).is_ok_and(|have| have >= life)));
        match self.answer() {
            None => Ok(Asked::Ask(Decision {
                player: controller,
                kind: DecisionKind::YesNo(YesNoOptions {
                    only_no: !can_pay,
                    ..YesNoOptions::new(
                        source,
                        format!("Pay {life} life so that {name} enters untapped?"),
                    )
                }),
            })),
            Some((who, Choice::YesNo(yes))) if *who == controller => Ok(Asked::Got(*yes)),
            Some(other) => Err(Self::invalid(format!(
                "{other:?} is no answer to the payment of life of {controller:?}"
            ))),
        }
    }

    /// A number from `min` to `max` that `controller` chooses as the card enters; the smallest when only one is allowed.
    fn chooses_number(
        &mut self,
        source: ObjectId,
        controller: PlayerId,
        min: u32,
        max: u32,
    ) -> Result<Asked<Option<Chosen>>, EngineError> {
        let max = max.max(min);
        if min == max {
            return Ok(Asked::Got(Some(Chosen::Number(min))));
        }
        match self.answer() {
            None => Ok(Asked::Ask(Decision {
                player: controller,
                kind: DecisionKind::ChooseNumber(NumberOptions {
                    source,
                    min,
                    max: Some(max),
                    except: Vec::new(),
                    text: "Choose a number.".to_owned(),
                    can_cancel: false,
                    cost: None,
                    per_x: 0,
                    x_left: Box::default(),
                    secret: false,
                }),
            })),
            Some((who, Choice::Number(number)))
                if *who == controller && (min..=max).contains(number) =>
            {
                Ok(Asked::Got(Some(Chosen::Number(*number))))
            }
            Some(other) => Err(Self::invalid(format!(
                "{other:?} is no answer to the choice of a number of {controller:?}"
            ))),
        }
    }

    /// What `controller` chooses as the card enters: asked unless there is one thing to choose or none.
    pub(super) fn chooses(
        &mut self,
        source: ObjectId,
        controller: PlayerId,
        kind: EntersChoice,
    ) -> Result<Asked<Option<Chosen>>, EngineError> {
        if let EntersChoice::Number { min, max } = kind {
            return self.chooses_number(source, controller, min, max);
        }
        if matches!(
            kind,
            EntersChoice::CardName
                | EntersChoice::NonlandCardName
                | EntersChoice::NoncreatureNonlandCardName
                | EntersChoice::NonbasicLandCardName
        ) {
            return self.r4702_chooses_name(source, controller, kind, Vec::new());
        }
        if r4700_choices::r4700_several(kind) {
            return self.r4700_chooses(source, controller, kind);
        }
        let options = self.options_of(kind, controller, source);
        let picked = match options.as_slice() {
            [] => None,
            [_] => Some(0),
            _ => match self.answer() {
                None => {
                    let text = entering_question(kind);
                    return Ok(Asked::Ask(Decision {
                        player: controller,
                        kind: DecisionKind::ChooseOption(OptionOptions {
                            can_cancel: false,
                            barred: Vec::new(),
                            source,
                            options,
                            text,
                        }),
                    }));
                }
                Some((who, Choice::Option(index) | Choice::Vote(index)))
                    if *who == controller && *index < options.len() =>
                {
                    Some(*index)
                }
                Some(other) => {
                    return Err(Self::invalid(format!(
                        "{other:?} is no answer to the choice of {controller:?}"
                    )));
                }
            },
        };
        if kind == EntersChoice::Chapter {
            let chapter = picked.and_then(|index| u32::try_from(index + 1).ok());
            return Ok(Asked::Got(chapter.map(Chosen::Chapter)));
        }
        Ok(Asked::Got(picked.and_then(|index| {
            match options[index].clone() {
                ChoiceOption::Color(color) => Some(Chosen::Color(color)),
                ChoiceOption::Label(name) if kind == EntersChoice::TwoBasicLandTypes => {
                    two_land_types(&name)
                }
                ChoiceOption::Label(name)
                    if matches!(kind, EntersChoice::LandType | EntersChoice::BasicLandType) =>
                {
                    Some(Chosen::LandType(Subtype(name)))
                }
                ChoiceOption::Label(name) if kind == EntersChoice::R6700PlaneswalkerType => {
                    Some(Chosen::R6700PlaneswalkerType(Subtype(name)))
                }
                ChoiceOption::Label(name)
                    if matches!(
                        kind,
                        EntersChoice::CardType
                            | EntersChoice::CardTypeOf(_)
                            | EntersChoice::R702CraftedSharedType
                    ) =>
                {
                    values::CARD_TYPES
                        .into_iter()
                        .find(|card_type| format!("{card_type:?}") == name)
                        .map(Chosen::CardType)
                }
                ChoiceOption::Label(name)
                    if matches!(
                        kind,
                        EntersChoice::CardName
                            | EntersChoice::NonlandCardName
                            | EntersChoice::NoncreatureNonlandCardName
                            | EntersChoice::NonbasicLandCardName
                            | EntersChoice::RevealedNonlandName
                    ) =>
                {
                    Some(Chosen::Name(name))
                }
                ChoiceOption::Label(name) => Some(Chosen::CreatureType(Subtype(name))),
                ChoiceOption::Player(player) | ChoiceOption::SecretPlayer(player) => {
                    Some(Chosen::Player(player))
                }
                ChoiceOption::Secret(_)
                | ChoiceOption::Object(_)
                | ChoiceOption::SecretObject(_)
                | ChoiceOption::Side(_) => None,
            }
        })))
    }

    /// What a player may choose as a permanent enters: the five colours (less the one a choice excludes), the creature types of the cards in the game, the land types or the players.
    fn options_of(
        &self,
        kind: EntersChoice,
        controller: PlayerId,
        source: ObjectId,
    ) -> Vec<ChoiceOption> {
        match kind {
            EntersChoice::Chapter => (1..=crate::saga::final_chapter(self.state, source)
                .unwrap_or(1))
                .map(|number| ChoiceOption::Label(format!("Chapter {number}")))
                .collect(),
            EntersChoice::Color => Color::ALL
                .iter()
                .copied()
                .map(ChoiceOption::Color)
                .collect(),
            EntersChoice::ColorOtherThan(other) => Color::ALL
                .iter()
                .copied()
                .filter(|color| *color != other)
                .map(ChoiceOption::Color)
                .collect(),
            EntersChoice::CreatureType => values::creature_types(),
            EntersChoice::LandType => values::land_types(),
            EntersChoice::R6700PlaneswalkerType => values::r6700_planeswalker_types(),
            EntersChoice::CardType => values::card_types(),
            EntersChoice::CardTypeOf(set) => values::card_types_of(set),
            EntersChoice::R702CraftedSharedType => {
                values::card_types_of(self.r702_crafted_shared_types(source))
            }
            EntersChoice::BasicLandType => values::basic_land_types(),
            // Two different types in order: "Plains, then Island" is Plains first.
            EntersChoice::TwoBasicLandTypes => {
                let names: Vec<String> = values::basic_land_types()
                    .into_iter()
                    .filter_map(|option| match option {
                        ChoiceOption::Label(name) => Some(name),
                        _ => None,
                    })
                    .collect();
                let mut pairs = Vec::new();
                for first in &names {
                    for second in names.iter().filter(|second| *second != first) {
                        pairs.push(ChoiceOption::Label(format!("{first}{R5511_THEN}{second}")));
                    }
                }
                pairs
            }
            EntersChoice::CardName
            | EntersChoice::NonlandCardName
            | EntersChoice::NoncreatureNonlandCardName
            | EntersChoice::NonbasicLandCardName
            | EntersChoice::RevealedNonlandName
            | EntersChoice::Number { .. }
            | EntersChoice::Colors(_)
            | EntersChoice::Players(_)
            | EntersChoice::R111OpponentAndName
            | EntersChoice::R111NamesWithOpponent
            | EntersChoice::R6001Abilities(_)
            | EntersChoice::R115ColorAndOpponent
            | EntersChoice::R121CreatureNameAndType
            | EntersChoice::ColorAndCreatureType => Vec::new(),
            EntersChoice::Player => self
                .state
                .turn_order_from(controller)
                .into_iter()
                .map(ChoiceOption::Player)
                .collect(),
            EntersChoice::Opponent => self
                .state
                .turn_order_from(controller)
                .into_iter()
                .filter(|player| self.state.is_opponent(controller, *player))
                .map(ChoiceOption::Player)
                .collect(),
            EntersChoice::R110SecretOpponent => self
                .state
                .turn_order_from(controller)
                .into_iter()
                .filter(|player| self.state.is_opponent(controller, *player))
                .map(ChoiceOption::SecretPlayer)
                .collect(),
        }
    }
}

/// The words between the first and the second of two land types chosen in order.
const R5511_THEN: &str = ", then ";

/// The two land types of a "first, then second" label.
fn two_land_types(label: &str) -> Option<Chosen> {
    label.split_once(R5511_THEN).map(|(first, second)| {
        Chosen::LandTypes(vec![Subtype(first.to_owned()), Subtype(second.to_owned())])
    })
}

/// The question of a choice made as a permanent enters, in words.
fn entering_question(kind: EntersChoice) -> String {
    match kind {
        EntersChoice::R111OpponentAndName | EntersChoice::R111NamesWithOpponent => {
            "Choose a card name other than a basic land card name.".to_owned()
        }
        EntersChoice::Color => "Choose a color.".to_owned(),
        EntersChoice::ColorOtherThan(other) => {
            format!(
                "Choose a color other than {}.",
                format!("{other:?}").to_lowercase()
            )
        }
        EntersChoice::CreatureType => "Choose a creature type.".to_owned(),
        EntersChoice::LandType => "Choose a land type.".to_owned(),
        EntersChoice::R6700PlaneswalkerType => "Choose a planeswalker type.".to_owned(),
        EntersChoice::BasicLandType => "Choose a basic land type.".to_owned(),
        EntersChoice::TwoBasicLandTypes => {
            "Choose two basic land types: the first, then the second.".to_owned()
        }
        EntersChoice::Player => "Choose a player.".to_owned(),
        EntersChoice::Opponent => "Choose an opponent.".to_owned(),
        EntersChoice::R110SecretOpponent => "Secretly choose an opponent.".to_owned(),
        EntersChoice::Chapter => "Choose a chapter to start with.".to_owned(),
        EntersChoice::CardName
        | EntersChoice::NonlandCardName
        | EntersChoice::NoncreatureNonlandCardName
        | EntersChoice::NonbasicLandCardName
        | EntersChoice::RevealedNonlandName
        | EntersChoice::CardType
        | EntersChoice::R702CraftedSharedType
        | EntersChoice::CardTypeOf(_) => "Choose a card type.".to_owned(),
        EntersChoice::Number { .. }
        | EntersChoice::Colors(_)
        | EntersChoice::Players(_)
        | EntersChoice::R6001Abilities(_)
        | EntersChoice::R115ColorAndOpponent
        | EntersChoice::R121CreatureNameAndType
        | EntersChoice::ColorAndCreatureType => String::new(),
    }
}

/// A zone as a phrase.
fn zone_word(zone: Zone) -> &'static str {
    match zone {
        Zone::Library(_) => "a library",
        Zone::Hand(_) => "a hand",
        Zone::Battlefield | Zone::PhasedOut => "the battlefield",
        Zone::Graveyard(_) => "a graveyard",
        Zone::Stack => "the stack",
        Zone::Exile => "exile",
        Zone::Command(_) => "the command zone",
    }
}

mod bc1a_alike;
mod ce6_stays_out;
mod ce6_token_piles;
mod ce7_added_attackers;
mod ce7_linked;
mod ce7_tap_order;
mod clread19_redirect;
mod clread21_next_time;
mod clread27_exiled_with;
mod clread7_barred;
mod clteam_losses;
mod copied_counters;
mod cost_counters;
mod cr1_after_all;
mod cr1_damage_as_one;
mod damage_counters;
mod day;
mod r304_as_enters;
mod r614_enters_then;
mod typed_counters;
pub(crate) use r614_enters_then::putter;

/// An exception of a copy as it enters with its base power and toughness worked out now ("its power and toughness are
/// equal to this creature's power and toughness", CR 707.9b): the amounts are read before the copy begins.
fn r6104_worked_out(
    scope: &Scope<'_>,
    modification: &Modification,
) -> Result<Modification, EngineError> {
    let Modification::SetPT { power, toughness } = modification else {
        return Ok(modification.clone());
    };
    let worked = |amount: &Amount| -> Result<Amount, EngineError> {
        let value = scope
            .amount(amount)
            .map_err(|error| Pass::invalid(format!("{amount:?} of a copy: {error:?}")))?;
        Ok(Amount::Fixed(i32::try_from(value).unwrap_or(i32::MAX)))
    };
    Ok(Modification::SetPT {
        power: worked(power)?,
        toughness: worked(toughness)?,
    })
}

pub(crate) mod p170b_assemble;
mod r109_next_batch;
mod r1193_life;
#[cfg(test)]
mod r304_skip;
pub(crate) mod r406_actions;
mod r4700_choices;
pub(crate) mod r4708_actions;
mod r4708_reveal;
mod r5504_look;
mod r5507_counters;
pub(crate) mod r5516_copies;
pub(crate) mod r5516_learns;
mod r5517_life;
mod r5517_under;
pub(crate) mod r6700_draws;
mod r702_crafted_types;
mod r7071_exile_two;
mod rmt5_next;
use rmt5_next::rmt5_next_as_instead;
mod e19_mill;
mod en1_damage;
mod g12a_library;
mod r35_mills;

mod e14b_pay_or_graveyard;

mod prepared;

mod dredge;
mod lg1_draws;
mod r114_inner_draws;

mod r109_enters_attached;
mod r113_copy_reflexive;
mod r113_text_boxes;
pub(crate) mod r114_choose_object;
mod r121_02_attach_object;
mod r122_02_attacking;
mod reveal;

mod amplify;
mod changes;
mod e15b_counter_of;
mod e15f_word;
mod r303_forms;
pub(crate) use r303_forms::form_question;
mod r303_mills;
mod r403_counters_of;
mod riot;
mod tribute;

mod w13b_tapped_for_counters;

mod c6_blk_draw_step;

mod c7_untap_dies;
#[cfg(test)]
mod r109_next_batch_tests;
#[cfg(test)]
mod r3d_replaces;
mod r6503_resolves;

mod finality;
mod r401_riders;
mod shield_counter;

/// The event that keeps how many permanents `object` devoured as it entered, which its abilities read once it is on
/// the battlefield; none when it devoured nothing.
fn w7e_devoured_slot(object: ObjectId, chosen: &[ObjectId]) -> Option<Slot> {
    let count = u32::try_from(chosen.len())
        .ok()
        .filter(|count| *count > 0)?;
    Some(Slot {
        item: Item::One(Event::Devoured {
            object,
            count,
            devoured: chosen.to_vec(),
        }),
        applied: Vec::new(),
        frozen: true,
    })
}

#[cfg(test)]
mod shields;

#[cfg(test)]
mod umbra;

#[cfg(test)]
mod face_down_enters;

#[cfg(test)]
mod ep21_plus;
mod ep28_under;
mod mp3_draw_limit;
mod mp3_kept_out;
mod mp6_entering;
mod night;
mod r111_names;
mod r4702_names;
mod r6f_redirect;
mod w13a_moved;
mod w5d_instead;

mod after_prevention;
mod clj3e_commanders;
mod clw_seen_draws;
mod drawn_names;
mod mp1_named_tokens;
mod r109_tokens_enter;
mod r110_may_prevent;
mod r111_draw_cause;
mod r283_prevent;
mod r304c_amounts;
mod r4703_loss;
mod r5501_attached;
mod r6008_library;
mod r6603_draws;
mod r6603_transforms;
mod r6703_onto_battlefield;
mod really_done;
mod rul5_first_win;
mod w9c_prevent;

/// The counters for each permanent devoured: "Devour X, where X is the number of creatures devoured this way" is
/// `counters` 0, the number devoured.
fn devoured_each(counters: u32, made: usize) -> u32 {
    if counters == 0 {
        u32::try_from(made).unwrap_or(u32::MAX)
    } else {
        counters
    }
}

#[cfg(test)]
mod tests {
    //! Goal: the replacement step hands a batch back unchanged when no replacement effect is in the game, applies each effect once to each event in the order the answers give, applies an effect about its own object before the others, removes an event that is replaced entirely, asks only when two or more effects apply and hands the batch back with the question, and refuses an answer that does not fit the question that was asked.
    use mtg_cards::CardDefinition;
    use mtg_cards::ability::Ability;
    use rstest::rstest;

    use super::*;
    use crate::fixtures::{creature, state};

    const ME: PlayerId = PlayerId(0);

    fn replacement(json: &str) -> Ability {
        serde_json::from_str(json).unwrap()
    }

    /// A permanent with these replacement effects.
    fn with(name: &str, effects: &[&str]) -> std::sync::Arc<CardDefinition> {
        let mut card = CardDefinition::new(name).with_type(CardType::Enchantment);
        for effect in effects {
            card = card.with_rules(replacement(effect));
        }
        std::sync::Arc::new(card)
    }

    const DOUBLE_LIFE: &str = r#"{"Replacement":{"when":{"LifeGain":{}},"by":{"Multiply":2}}}"#;
    const PLUS_ONE_LIFE: &str = r#"{"Replacement":{"when":{"LifeGain":{}},"by":{"Add":1}}}"#;
    const NO_LIFE: &str = r#"{"Replacement":{"when":{"LifeGain":{}},"by":"Prevent"}}"#;

    fn gain(amount: u32) -> Event {
        Event::LifeGained { player: ME, amount }
    }

    fn events(result: Result<Processed, EngineError>) -> Vec<Event> {
        match result.unwrap() {
            Processed::Events(events) => events,
            other @ Processed::Ask { .. } => panic!("events were expected, got {other:?}"),
        }
    }

    /// Life is paid as a land enters only by a player who has it and can lose it (CR 119.4, 119.8).
    #[rstest]
    #[case::enough(2, None, false)]
    #[case::more_than_there_is(21, None, true)]
    #[case::life_that_cant_be_lost(2, Some("CantLoseLife"), true)]
    #[case::life_that_cant_change(2, Some("LifeTotalCantChange"), true)]
    #[case::nothing_of_life_that_cant_change(0, Some("LifeTotalCantChange"), false)]
    fn rul6_life_for_an_untapped_land(
        #[case] life: u32,
        #[case] rule: Option<&str>,
        #[case] only_no: bool,
    ) {
        let shock = format!(
            r#"{{"Replacement":{{"when":{{"Enters":{{"what":["This"]}}}},"by":{{"PayLifeOrTapped":{life}}}}}}}"#
        );
        let land = CardDefinition::new("Shock land")
            .with_type(CardType::Land)
            .with_rules(replacement(&shock));
        let rule = rule.map(|rule| format!(r#"{{"Rule":{{"rule":{{"{rule}":"You"}}}}}}"#));
        let game = state(
            vec![vec![std::sync::Arc::new(land)], vec![]],
            vec![
                rule.iter()
                    .map(|rule| with("Rule", &[rule.as_str()]))
                    .collect(),
                vec![],
            ],
        );
        let object = game.zone(Zone::Hand(ME))[0];
        let played = Event::LandPlayed {
            player: ME,
            object,
            face: None,
            through: None,
        };
        let Processed::Ask { decision, .. } = process(&game, vec![played], &[]).unwrap() else {
            panic!("the player is asked");
        };
        let DecisionKind::YesNo(options) = decision.kind else {
            panic!("a yes or no was expected");
        };
        assert_eq!(options.only_no, only_no);
    }

    fn table_of_two_effects() -> GameState {
        state(
            vec![vec![], vec![]],
            vec![
                vec![
                    with("Doubler", &[DOUBLE_LIFE]),
                    with("Plus", &[PLUS_ONE_LIFE]),
                ],
                vec![],
            ],
        )
    }

    #[test]
    fn a_game_without_replacement_effects_pays_for_nothing_and_changes_nothing() {
        let game = state(
            vec![vec![], vec![]],
            vec![vec![creature("Bear", 2, 2)], vec![]],
        );
        assert!(!game.possible.replacements);
        let batch = vec![gain(2), Event::PriorityPassed { player: ME }];
        assert_eq!(events(process(&game, batch.clone(), &[])), batch);
        assert_eq!(events(process(&game, Vec::new(), &[])), Vec::new());
    }

    #[test]
    fn the_flag_follows_a_replacement_effect_of_any_card_in_the_game() {
        let game = state(
            vec![vec![with("Hand", &[DOUBLE_LIFE])], vec![]],
            vec![vec![], vec![]],
        );
        assert!(game.possible.replacements);
    }

    #[rstest]
    #[case::double(&[DOUBLE_LIFE], 3, vec![6])]
    #[case::plus_one(&[PLUS_ONE_LIFE], 3, vec![4])]
    #[case::prevented(&[NO_LIFE], 3, vec![])]
    fn an_effect_changes_the_event_it_replaces_once(
        #[case] effects: &[&str],
        #[case] amount: u32,
        #[case] gained: Vec<u32>,
    ) {
        let game = state(
            vec![vec![], vec![]],
            vec![vec![with("Doubler", effects)], vec![]],
        );
        let result = events(process(&game, vec![gain(amount)], &[]));
        assert_eq!(result, gained.into_iter().map(gain).collect::<Vec<_>>());
    }

    /// The event asked about and every effect are named, each by what it does.
    #[rstest]
    #[case::life(DOUBLE_LIFE, PLUS_ONE_LIFE, gain(3))]
    #[case::lost_life(
        r#"{"Replacement":{"when":{"LifeLoss":{}},"by":{"LossTimes":2}}}"#,
        r#"{"Replacement":{"when":{"LifeLoss":{}},"by":{"LossTimes":3}}}"#,
        Event::LifeLost { player: ME, amount: 3 }
    )]
    #[case::life_doubled_and_tripled(
        DOUBLE_LIFE,
        r#"{"Replacement":{"when":{"LifeGain":{}},"by":{"Multiply":3}}}"#,
        gain(3)
    )]
    fn cle2_every_effect_and_the_event_are_named(
        #[case] first: &str,
        #[case] second: &str,
        #[case] event: Event,
    ) {
        let field = vec![with("One", &[first]), with("Other", &[second])];
        for seats in 2..=4 {
            let mut fields = vec![Vec::new(); seats];
            fields[0].clone_from(&field);
            let game = state(vec![Vec::new(); seats], fields);
            let Processed::Ask { decision, .. } = process(&game, vec![event.clone()], &[]).unwrap()
            else {
                panic!("two effects apply, so the player is asked");
            };
            let DecisionKind::ChooseReplacement(options) = decision.kind else {
                panic!("a replacement order was expected");
            };
            assert!(options.text.contains('3'), "{}", options.text);
            let [one, other] = &options.candidates[..] else {
                panic!("two candidates were expected");
            };
            for candidate in [one, other] {
                assert!(!candidate.text.is_empty() && !candidate.text.contains('~'));
                assert!(
                    !candidate.text.starts_with("The replacement effect"),
                    "{}",
                    candidate.text
                );
            }
            assert_ne!(one.text, other.text);
        }
    }

    #[test]
    fn two_effects_ask_and_the_answer_decides_what_the_second_one_sees() {
        let game = table_of_two_effects();
        let batch = vec![gain(3)];
        let Processed::Ask {
            decision, proposed, ..
        } = process(&game, batch.clone(), &[]).unwrap()
        else {
            panic!("two effects apply, so the player is asked");
        };
        assert_eq!(proposed, batch);
        assert_eq!(decision.player, ME);
        let DecisionKind::ChooseReplacement(options) = decision.kind else {
            panic!("a replacement order was expected");
        };
        assert_eq!(options.candidates.len(), 2);
        // The candidates are in the order of their addresses: the doubler first.
        for (choice, total) in [(0, 7), (1, 8)] {
            let answers = [(ME, Choice::Replacement(choice))];
            assert_eq!(
                events(process(&game, batch.clone(), &answers)),
                vec![gain(total)]
            );
        }
    }

    #[rstest]
    #[case::wrong_player(vec![(PlayerId(1), Choice::Replacement(0))])]
    #[case::wrong_kind(vec![(ME, Choice::YesNo(true))])]
    #[case::out_of_range(vec![(ME, Choice::Replacement(2))])]
    #[case::one_too_many(vec![(ME, Choice::Replacement(0)), (ME, Choice::Replacement(0))])]
    fn an_answer_that_does_not_fit_the_question_is_refused(
        #[case] answers: Vec<(PlayerId, Choice)>,
    ) {
        let game = table_of_two_effects();
        assert!(process(&game, vec![gain(3)], &answers).is_err());
    }

    #[test]
    fn an_effect_applies_to_each_event_of_a_batch_and_to_none_of_another_players_life() {
        let game = state(
            vec![vec![], vec![]],
            vec![vec![with("Doubler", &[DOUBLE_LIFE])], vec![]],
        );
        let foe = Event::LifeGained {
            player: PlayerId(1),
            amount: 5,
        };
        let batch = vec![gain(1), foe.clone(), gain(2)];
        assert_eq!(
            events(process(&game, batch, &[])),
            vec![gain(2), foe, gain(4)]
        );
    }

    #[test]
    fn a_self_replacement_effect_applies_before_the_others_and_is_not_asked() {
        // The permanent enters with two counters (its own effect) and another doubles counters put on permanents.
        let enters = r#"{"Replacement":{"when":{"Enters":{"what":["This"]}},"by":{"WithCounters":{"counter":"+1/+1","count":2}}}}"#;
        let doubles = r#"{"Replacement":{"when":{"CountersPut":{}},"by":{"Multiply":2}}}"#;
        let hydra = std::sync::Arc::new(
            CardDefinition::new("Hydra")
                .with_type(CardType::Land)
                .with_rules(replacement(enters)),
        );
        let game = state(
            vec![vec![hydra], vec![]],
            vec![vec![with("Doubler", &[doubles])], vec![]],
        );
        let card = game.zone(Zone::Hand(ME))[0];
        let batch = vec![Event::LandPlayed {
            player: ME,
            object: card,
            face: None,
            through: None,
        }];
        let result = events(process(&game, batch, &[]));
        // The move, then the counters the effect added and the doubler doubled: four, with nobody asked.
        let counters: Vec<i32> = result
            .iter()
            .filter_map(|event| match event {
                Event::CountersChanged(changed) => Some(changed.delta),
                _ => None,
            })
            .collect();
        assert_eq!(counters, vec![4]);
        assert!(matches!(result[0], Event::LandPlayed { .. }));
    }
}
