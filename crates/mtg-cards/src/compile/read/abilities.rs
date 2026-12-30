//! Abilities: a clause's sentences become a spell ability, an event, a comma and sentences a
//! triggered ability, and a cost, a colon, sentences and the restrictions on when it may be
//! activated an activated ability, and a loyalty cost, a colon and sentences a loyalty ability.

use super::tokens::Reader;
use super::{
    costs, effects, exiled_kind, instead_pairs, mana_trigger, modal, render, restrictions, triggers,
};
use crate::ability::{Ability, Limit, LoyaltyCost};
use crate::effect::Effect;
use crate::refs::{Pred, Ref, Selector, ZoneKind};
use crate::trigger::TriggerPattern;
use crate::value::Condition;

/// Whether the next sentence is a restriction that ends the effects: "Activate only ..." or "This ability triggers only
/// once each turn."
pub(super) fn at_restriction(r: &mut Reader<'_>) -> bool {
    r.peek_word() == Some("activate")
        || r.lookahead(|r| {
            r.words(super::restrictions::W6E_NOT_IN_COMBAT)
                .then_some(())
        })
        .is_some()
        || super::c11a_ability_less::c11a_at_less(r)
        || r.lookahead(|r| r.words(ONCE_EVER).then_some(())).is_some()
        || r.lookahead(|r| {
            r.words(super::w13b_mill_rad::W13B_DO_THIS_ONCE)
                .then_some(())
        })
        .is_some()
}

/// "This ability triggers only once each turn." after the effects of a triggered ability, or "Do this only once each
/// turn.", which after a choice counts the times it is done (`Limit::done_once`).
fn once_each_turn(r: &mut Reader<'_>, effects: &[Effect]) -> Option<Limit> {
    r.attempt(|r| {
        let limit = if r.words(ONCE_EACH_TURN) {
            Limit::OncePerTurn
        } else if r.words(ONCE_EVER) {
            Limit::OncePerGame
        } else if r.words(super::w13b_mill_rad::W13B_DO_THIS_ONCE) {
            Limit::done_once(effects)
        } else {
            return None;
        };
        r.sentence_end().then_some(limit)
    })
}

const ONCE_EACH_TURN: &str = "this ability triggers only once each turn";

/// "This ability triggers only once.": once for as long as the object exists (`Limit::OncePerGame`).
const ONCE_EVER: &str = "this ability triggers only once";

/// The sentences of an ability, in order, every one read; `None` when one is not, or when a `Modal`
/// is not the only effect (the modes keep their own targets, so the ability has none). With
/// `restricted` the sentences end where an "Activate only ..." or a "This ability triggers only once each turn."
/// sentence begins.
fn sentences(r: &mut Reader<'_>, restricted: bool) -> Option<Vec<Effect>> {
    let mut effects = Vec::new();
    while !(r.end() || restricted && at_restriction(r)) {
        let before = effects.len();
        if !effects::sentence(r, &mut effects) {
            return None;
        }
        // ". If C, instead S2." replaces the sentence just read.
        if let Some(replaced) = instead_pairs::tail(r, &effects[before..]) {
            effects.truncate(before);
            effects.push(replaced);
        } else if effects.len() > before {
            // ". If it was a creature card, S." after the exile of a target.
            exiled_kind::tail(r, &mut effects);
            // ". Only creatures can be enchanted this way." after a move onto the battlefield.
            super::r5515_enchanting::r5515_tail(r, &mut effects);
        }
    }
    let alone = effects.len() == 1 || !effects.iter().any(|e| matches!(e, Effect::Modal { .. }));
    // A name an effect binds is bound once in an ability.
    let binds: Vec<&str> = effects
        .iter()
        .filter_map(|effect| match effect {
            Effect::Choose { bind, .. } | Effect::ChooseAtRandom { bind, .. } => {
                Some(bind.as_str())
            }
            _ => None,
        })
        .collect();
    let unique = binds
        .iter()
        .enumerate()
        .all(|(at, name)| !binds[..at].contains(name));
    (!effects.is_empty() && alone && unique).then_some(effects)
}

/// The sentences of an instant or sorcery, in order; every one must be read.
pub fn spell(r: &mut Reader<'_>) -> Option<Ability> {
    let mut effects = sentences(r, false)?;
    super::created_other::created_other(&mut effects);
    Some(Ability::Spell {
        targets: std::mem::take(&mut r.targets),
        effects,
    })
}

/// The modes of an instant or sorcery: "Choose one —" and its bullets, as the only effect.
pub fn modal_spell(r: &mut Reader<'_>) -> Option<Ability> {
    let effects = r
        .attempt(super::mo1_modes::mo1_read_costs)
        .or_else(|| modal::modal(r))?;
    r.end().then_some(Ability::Spell {
        targets: Vec::new(),
        effects,
    })
}

/// A triggered ability: an event with an optional "while" condition checked as it triggers, a comma, an optional
/// intervening "if" and then sentences, every one of which must be read.
pub fn triggered(r: &mut Reader<'_>) -> Option<Ability> {
    let when = triggers::pattern(r)?;
    r.triggered = true;
    // "When you cycle this card": X is the X of the cycling cost (a monstrosity X is read by `c10_pa_monstrous`).
    r.x_free |= r.w6c_cost_x
        && matches!(&when, TriggerPattern::Cycled { what, .. } if what.0.contains(&Pred::This));
    let saddled = r.words("while saddled");
    if saddled && !matches!(when, TriggerPattern::Attacks { .. }) {
        return None;
    }
    r.that_player = about_a_player(&when);
    r.acts_itself = triggers::itself_acts(&when);
    r.that_permanent = matches!(
        when,
        TriggerPattern::Tapped { .. }
            | TriggerPattern::TappedNotAttacking { .. }
            | TriggerPattern::Untapped { .. }
            | TriggerPattern::Unattached { .. }
    );
    // "When the fourth plan counter is put on this enchantment, sacrifice it": the card the counters are on.
    if triggers::targeted_itself(&when) || matches!(when, TriggerPattern::NthCounterPut { .. }) {
        r.it = Some(Ref::This);
    }
    note_attacks_and_casts(r, &when);
    // The creature that attacks is "it" and "its controller" is the player attacking.
    if matches!(
        when,
        TriggerPattern::AttacksPlayer { .. } | TriggerPattern::AttacksPlayerOrPlaneswalker { .. }
    ) {
        r.it = Some(Ref::Triggering);
    }
    // The creature of the event is "it" in the effects.
    if r.it.is_none() {
        r.it = triggers::event_creature(&when);
    }
    // The card that dies, or is put into a graveyard, is a new object there, which "it" names in what the card does.
    r.died = triggers::event_creature(&when) == Some(Ref::This)
        && matches!(
            &when,
            TriggerPattern::ZoneChange {
                to: Some(ZoneKind::Graveyard),
                ..
            }
        );
    // A permanent entering is not the card itself, which may wait in the graveyard for it.
    r.from_graveyard = matches!(
        &when,
        TriggerPattern::ZoneChange { what, to: Some(ZoneKind::Battlefield), .. } if what.0 != [Pred::This]
    );
    note_other_creatures(r, &when);
    let held = held_as_it_triggers(r, &when);
    r.punct(',').then_some(())?;
    // "if this creature is in your graveyard": the ability works from the graveyard, where the card returns itself from.
    let in_graveyard = r.attempt(super::w8b_milled::w8b_in_graveyard).is_some();
    if in_graveyard {
        r.it = Some(Ref::This);
        r.from_graveyard = true;
    }
    // "return this card from your graveyard" ahead: the card waits there for its own trigger, unless the event is the
    // card's own (it dies, enters or attacks), which happens to it elsewhere.
    if triggers::event_creature(&when) != Some(Ref::This) {
        r.from_graveyard |= super::t20e_payments::t20e_names_itself_in_graveyard(r);
    }
    let intervening_if = r.attempt(|r| {
        r.word("if").then_some(())?;
        // "When Jace enters, if Jace was kicked, ...": the card named again where others print "it".
        let condition = r
            .attempt(|r| triggers::cost_paid(r, true).filter(|_| r.at_punct(',')))
            .or_else(|| triggers::both_conditions(r))?;
        r.punct(',').then(|| r117_it_after_if(r, condition))
    });
    // The card has to be there as the ability resolves too (CR 603.4).
    let intervening_if =
        intervening_if.or_else(|| in_graveyard.then(super::render::from_graveyard::is_there));
    let intervening_if = match (saddled, intervening_if) {
        (false, None) => held,
        (false, Some(_)) if held.is_some() => return None,
        (false, other) => other,
        (true, None) => Some(Condition::AtTrigger(Box::new(triggers::saddled()))),
        (true, Some(_)) => return None,
    };
    let monstrous = super::c10_pa_monstrous::c10_pa_x_of(r, &when);
    let begins_with_if = r.lookahead(|r| r.word("if").then_some(())).is_some();
    let effects = match r.attempt(|r| mana_trigger::effects(r, &when)) {
        Some(mana) => mana,
        None if in_graveyard => r
            .attempt(super::w8b_milled::w8b_return_it)
            .map_or_else(|| sentences(r, true), Some)?,
        None => sentences(r, true)?,
    };
    let (intervening_if, effects) = if begins_with_if {
        lifted_if(intervening_if, effects)
    } else {
        (intervening_if, effects)
    };
    let mut effects = super::c10_pa_monstrous::c10_pa_put_in(r, effects, monstrous);
    damage_to_the_player_alone(&when, &mut effects);
    let limit = once_each_turn(r, &effects);
    let from = triggers_from(r, &when, &effects, in_graveyard);
    Some(Ability::Triggered {
        when,
        intervening_if,
        limit,
        from,
        targets: std::mem::take(&mut r.targets),
        effects,
    })
}

/// The zone the ability triggers from. An event of the card itself off the battlefield triggers where the card goes
/// (CR 113.6j), and a card that returns itself from the graveyard has its ability there.
fn triggers_from(
    r: &Reader<'_>,
    when: &TriggerPattern,
    effects: &[Effect],
    in_graveyard: bool,
) -> ZoneKind {
    if let Some(zone) = crate::r1136j_own_zone::r1136j_own_zone(when) {
        zone
    } else if in_graveyard
        || (effects::returns_itself(effects) && !r.others_died)
        || super::t20e_payments::t20e_from_graveyard(effects)
    {
        ZoneKind::Graveyard
    } else {
        ZoneKind::Battlefield
    }
}

/// The "if" right after the event is the condition of the trigger, over all of its effects (CR 603.4), also where the shape
/// of a sentence read it: "At the beginning of each end step, if there are three or more quest counters on ~, ...".
fn lifted_if(
    intervening_if: Option<Condition>,
    mut effects: Vec<Effect>,
) -> (Option<Condition>, Vec<Effect>) {
    let begins =
        matches!(effects.first(), Some(Effect::If { otherwise, .. }) if otherwise.is_empty());
    if intervening_if.is_some() || !begins {
        return (intervening_if, effects);
    }
    let Effect::If {
        condition,
        mut then,
        ..
    } = effects.remove(0)
    else {
        return (intervening_if, effects);
    };
    then.append(&mut effects);
    (Some(condition), then)
}

/// "Whenever a creature dies, if ~ isn't a creature, put a charge counter on it.": the condition named the card last, so
/// "it" is the card, not the object of the event.
fn r117_it_after_if(r: &mut Reader<'_>, intervening_if: Condition) -> Condition {
    if super::as_long_as::subject_of(&intervening_if) == Some(Ref::This) {
        r.it = Some(Ref::This);
    }
    intervening_if
}

/// The condition after the event checked only as the event happens, never again on resolution: "while <condition>"
/// and "during your turn" (CR 603.2); only an "if" clause is an intervening "if".
fn held_as_it_triggers(r: &mut Reader<'_>, when: &TriggerPattern) -> Option<Condition> {
    if let Some(turn) = r.attempt(super::r117_04_during::r117_04_during) {
        return Some(Condition::AtTrigger(Box::new(turn)));
    }
    if !render::while_held(when) {
        return None;
    }
    r.attempt(|r| {
        r.need("while")?;
        triggers::condition(r)
    })
    .map(|held| Condition::AtTrigger(Box::new(held)))
}

/// A tap for mana holds the permanent too, so the damage to "that player" is to the player alone.
fn damage_to_the_player_alone(when: &TriggerPattern, effects: &mut [Effect]) {
    if !matches!(when, TriggerPattern::TappedForMana { .. }) {
        return;
    }
    for effect in effects {
        if let Effect::DealDamage { to, .. } = effect
            && *to == Ref::Triggering
        {
            *to = Ref::TriggeringPlayer;
        }
    }
}

/// What the event says about who attacks whom and which spell is cast, which the pronouns of the effects name.
fn note_attacks_and_casts(r: &mut Reader<'_>, when: &TriggerPattern) {
    r.at_monarch = matches!(
        when,
        TriggerPattern::AttacksPlayer {
            at: Ref::Monarch,
            ..
        }
    );
    r.attacked_player = matches!(
        when,
        TriggerPattern::AttacksPlayer {
            at: Ref::Opponents,
            ..
        }
    );
    r.cast_spell = casts_a_spell(when);
    r.cast_itself = triggers::cast_itself(when);
    r.subject = triggers::event_subject(when);
    r.attacker = matches!(when, TriggerPattern::Attacks { what } if *what == Selector::this());
    r.attacked = matches!(
        when,
        TriggerPattern::PlayerAttacked {
            who: Ref::AttachedPlayer
        }
    );
}

/// What the event says about the other creatures it is about: whose permanent entered, which card went to a graveyard,
/// and where a card that returns itself waits.
fn note_other_creatures(r: &mut Reader<'_>, when: &TriggerPattern) {
    r.that_controller = matches!(
        when,
        TriggerPattern::ZoneChange { what, to: Some(ZoneKind::Battlefield), .. } if !what.0.contains(&Pred::This)
    );
    r.others_died = matches!(
        when,
        TriggerPattern::ZoneChange { what, from: Some(ZoneKind::Battlefield), to: Some(ZoneKind::Graveyard) } if !what.0.contains(&Pred::This)
    );
    // An ability that triggers at a step works from the graveyard when its card returns itself.
    r.from_graveyard |= matches!(when, TriggerPattern::StepBegins { .. });
}

/// Whether the event is a spell being cast, in every one of the events joined by "or", also the nth in a turn.
fn casts_a_spell(when: &TriggerPattern) -> bool {
    match when {
        TriggerPattern::AnyOf(events) => events.iter().all(casts_a_spell),
        TriggerPattern::Nth { event, .. } => casts_a_spell(event),
        _ => matches!(
            when,
            TriggerPattern::SpellCast { .. } | TriggerPattern::SpellCopied { .. }
        ),
    }
}

/// Whether the event is about a player ("that player" in the effects is who cast the spell, drew the card, lost the
/// life or was dealt the damage), in every one of the events joined by "or".
fn about_a_player(when: &TriggerPattern) -> bool {
    if let TriggerPattern::AnyOf(events) = when {
        return events.iter().all(about_a_player);
    }
    matches!(
        when,
        TriggerPattern::SpellCast { .. }
            | TriggerPattern::SpellCopied { .. }
            | TriggerPattern::Drew { .. }
            | TriggerPattern::Discarded { .. }
            | TriggerPattern::LifeGained { .. }
            | TriggerPattern::LifeLost { .. }
            | TriggerPattern::BecomesMonarch { .. }
            | TriggerPattern::Ventured { .. }
            | TriggerPattern::RolledToVisit { .. }
            | TriggerPattern::OpenedAttraction { .. }
            | TriggerPattern::CompletedDungeon { .. }
            | TriggerPattern::Proliferated { .. }
            | TriggerPattern::CoinFlipWon { .. }
            | TriggerPattern::W15cClashWon { .. }
            | TriggerPattern::DiceRolled { .. }
            | TriggerPattern::Amassed { .. }
            | TriggerPattern::Bolstered { .. }
            | TriggerPattern::Expend { .. }
            | TriggerPattern::W11cCrime { .. }
            | TriggerPattern::R116Dilemma { .. }
            | TriggerPattern::R120RandomAction { .. }
            | TriggerPattern::R120AssistedCast { .. }
            | TriggerPattern::Surveilled { .. }
            | TriggerPattern::Cycled { .. }
            | TriggerPattern::TappedForMana { .. }
            | TriggerPattern::StepBegins {
                whose: Ref::EachPlayer | Ref::Opponents | Ref::Monarch,
                ..
            }
            | TriggerPattern::PlayerAttacks { .. }
            | TriggerPattern::DealsDamage {
                to: Some(Ref::EachPlayer | Ref::Opponents),
                ..
            }
    )
}

/// An activated ability: a cost, a colon, sentences and the restrictions on when it may be
/// activated: `{T}: Add {G}.`, `{2}, {T}, Sacrifice ~: Draw a card.`
pub fn activated(r: &mut Reader<'_>) -> Option<Ability> {
    let mut cost = costs::cost(r)?;
    r.punct(':').then_some(())?;
    // An X in the cost is the payer's to choose, so the effects may use it.
    r.x_free |= cost.has_x();
    r.paid |= costs::takes_objects(&cost);
    r.subject = Some(Ref::This);
    // A card that exiles itself from the graveyard or returns itself from there has its ability in the graveyard.
    let in_graveyard = r.from_graveyard || effects::returns_from_graveyard(r);
    r.from_graveyard = in_graveyard;
    let effects = sentences(r, true)?;
    if let Some(less) = r.attempt(super::c11a_ability_less::c11a_less) {
        cost.0.push(less);
    }
    let (timing, limit, condition) = restrictions::read(r)?;
    let from = match super::r2e_costs::r2e_from(&cost, condition.as_ref()) {
        Some(zone) => zone,
        None if in_graveyard => ZoneKind::Graveyard,
        None => ZoneKind::Battlefield,
    };
    let targets = std::mem::take(&mut r.targets);
    // An ability without targets that adds mana is a mana ability (CR 605.1a) whatever else it does and plays
    // without the stack; the data holds it whole, and the engine plays the shapes it reads (`mana_shape`).
    Some(Ability::Activated {
        cost,
        timing,
        condition,
        limit,
        by: crate::ability::Activators::Controller,
        from,
        uncopiable: false,
        targets,
        effects,
    })
}

/// A loyalty cost: `+N`, `−N`, `0` or `−X`.
fn loyalty_cost(r: &mut Reader<'_>) -> Option<LoyaltyCost> {
    if r.punct('+') {
        return r.number().map(LoyaltyCost::Plus);
    }
    if r.punct('\u{2212}') {
        if r.word("x") {
            return Some(LoyaltyCost::MinusX);
        }
        return r.number().map(LoyaltyCost::Minus);
    }
    (r.number()? == 0).then_some(LoyaltyCost::Zero)
}

/// A planeswalker's loyalty ability: its loyalty cost, a colon and sentences, every one read. The X of a `−X` is the
/// number of counters the player removes, which the effects may use.
pub fn loyalty(r: &mut Reader<'_>) -> Option<Ability> {
    let cost = loyalty_cost(r)?;
    r.punct(':').then_some(())?;
    r.x_free |= cost == LoyaltyCost::MinusX;
    r.subject = Some(Ref::This);
    let effects = sentences(r, false)?;
    let targets = std::mem::take(&mut r.targets);
    Some(Ability::Loyalty {
        cost,
        condition: None,
        targets,
        effects,
    })
}
