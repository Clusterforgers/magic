//! Combat answers: whether an ability of a player's permanent matters in combat alone, so that nothing is lost by not
//! using it at another player's spell or ability outside combat.
//!
//! More power, first strike, trample or "can't be blocked" until end of turn do nothing before attackers are declared. The
//! player is asked again in time: on their own turn in the main phase, once the stack is empty, and on another
//! player's turn in its combat, whose blocks and damage come after the question. After combat such an ability does nothing
//! at all, and in an end step it is gone before the next one.
//!
//! What the moment can still make of it keeps the question: an object on top of the stack that does something else to a
//! creature with more power or with the keyword (it is played out both ways and the events compared), a trigger that
//! hears the activation, a cost beyond mana and tapping, and haste for a creature that taps for an ability.

use mtg_cards::ability::{Ability, Activators, Timing};
use mtg_cards::cost::CostItem;
use mtg_cards::effect::Effect;
use mtg_cards::keyword::Keyword;
use mtg_cards::modify::{Duration, Modification as Change};
use mtg_cards::value::Amount;
use mtg_core::ids::{EffectId, PlayerId};

use crate::Event;
use crate::abilities::AbilityRef;
use crate::ability_reader;
use crate::characteristics::{characteristics, controller_of_object};
use crate::effects::{ContinuousEffect, Modification, Selector};

use crate::object::PermanentState;
use crate::own_affairs;
use crate::stack_forecast;
use crate::state::GameState;
use crate::turn::Step;
use crate::zones::Zone;

/// How much power the top object is played out with beside none: enough to pass "power 4 or greater" by a little and by far.
const MORE_POWER: [i32; 2] = [1, 100];

/// The abilities of `offered` that matter in combat alone, for `player` at the object on top of the stack; none in the
/// steps of a combat.
pub(crate) fn only_for_combat(
    state: &GameState,
    player: PlayerId,
    offered: &[AbilityRef],
) -> Vec<AbilityRef> {
    if in_combat(state.turn().step()) || state.stack().is_empty() {
        return Vec::new();
    }
    let mut keywords: Vec<Keyword> = Vec::new();
    let mut found = Vec::new();
    for ability in offered {
        if let Some(gives) = combat_change(state, player, *ability) {
            keywords.extend(gives);
            found.push(*ability);
        }
    }
    keywords.dedup();
    let kept = found.is_empty()
        || heard(state)
        || (keywords.contains(&Keyword::Haste) && taps_when_hasty(state, player))
        || !tops_alike(state, player, keywords);
    if kept { Vec::new() } else { found }
}

/// Whether `step` is one of the combat phase, its beginning included.
fn in_combat(step: Step) -> bool {
    !matches!(
        step,
        Step::Upkeep | Step::Draw | Step::Main1 | Step::Main2 | Step::End
    )
}

/// The keywords `ability` gives, when all it does is to change until end of turn how creatures fight: for mana, `{T}` or
/// tapping others, on a permanent of `player`.
fn combat_change(state: &GameState, player: PlayerId, ability: AbilityRef) -> Option<Vec<Keyword>> {
    let source = state.object(ability.object)?;
    if source.zone() != Zone::Battlefield || controller_of_object(state, source) != player {
        return None;
    }
    let rules = ability_reader::ability(state, ability)?;
    let Ability::Activated {
        cost,
        timing: Timing::Instant,
        by: Activators::Controller,
        effects,
        ..
    } = &*rules
    else {
        return None;
    };
    let plain = cost.0.iter().all(|item| {
        matches!(
            item,
            CostItem::Mana(_) | CostItem::Tap | CostItem::TapPermanents { .. }
        )
    });
    if !plain || effects.is_empty() {
        return None;
    }
    let mut gives = Vec::new();
    for effect in effects {
        let Effect::Continuous {
            mods,
            duration: Duration::UntilEndOfTurn | Duration::UntilEndOfCombat,
            ..
        } = effect
        else {
            return None;
        };
        for change in mods {
            match change {
                Change::CantBeBlocked => {}
                Change::ModifyPT { power, toughness }
                    if *toughness == Amount::Fixed(0) && adds(power) => {}
                Change::AddKeyword(
                    keyword @ (Keyword::FirstStrike
                    | Keyword::DoubleStrike
                    | Keyword::Trample
                    | Keyword::Menace
                    | Keyword::Haste),
                ) => gives.push(keyword.clone()),
                _ => return None,
            }
        }
    }
    Some(gives)
}

/// Whether a bonus of `power` is never less than nothing.
fn adds(power: &Amount) -> bool {
    matches!(power, Amount::Fixed(0..) | Amount::X)
}

/// Whether a permanent's trigger may hear an activation, its targets or what its cost taps.
fn heard(state: &GameState) -> bool {
    const HEARING: [&str; 5] = [
        "PutOnStack",
        "ChoosesTargets",
        "BecomesTarget",
        "Crime",
        "Tapped",
    ];
    state.zone(Zone::Battlefield).iter().any(|id| {
        ability_reader::abilities_of(state, *id)
            .iter()
            .any(|(_, rules)| {
                let Ability::Triggered { when, .. } = &**rules else {
                    return false;
                };
                // In doubt it hears.
                serde_json::to_string(when)
                    .map_or(true, |text| HEARING.iter().any(|name| text.contains(name)))
            })
    })
}

/// Whether haste would let a creature of `player` that came this turn use an ability with `{T}` in its cost.
fn taps_when_hasty(state: &GameState, player: PlayerId) -> bool {
    state.zone(Zone::Battlefield).iter().any(|id| {
        state.object(*id).is_some_and(|object| {
            controller_of_object(state, object) == player
                && object
                    .permanent()
                    .is_some_and(PermanentState::summoning_sick)
                && characteristics(state, *id).is_some_and(|looks| looks.is_creature())
                && ability_reader::abilities_of(state, *id)
                    .iter()
                    .any(|(_, rules)| {
                        matches!(&**rules, Ability::Activated { cost, .. }
                            if cost.0.iter().any(|item| matches!(item, CostItem::Tap | CostItem::Untap)))
                    })
        })
    })
}

/// Whether the object on top of the stack does the same whatever power the creatures have and with each of `keywords`
/// given to all of them: event for event, or by its rules, which handle its controller's own cards.
fn tops_alike(state: &GameState, seat: PlayerId, keywords: Vec<Keyword>) -> bool {
    if own_affairs::top_reads_no_fighter(state, seat) {
        return true;
    }
    let power = |power| Modification::ModifyPowerToughness {
        power,
        toughness: 0,
    };
    let played = |change| stack_forecast::events_of_top(&changed(state, change)?);
    let Some(plain) = played(power(0)) else {
        return false;
    };
    MORE_POWER
        .into_iter()
        .map(power)
        .chain(keywords.into_iter().map(Modification::AddKeyword))
        .all(|change| played(change).is_some_and(|events| events == plain))
}

/// The game with `change` given to every creature until end of turn.
fn changed(state: &GameState, change: Modification) -> Option<GameState> {
    let mut copy = state.clone();
    let effect = ContinuousEffect::new(
        EffectId(state.next_effect),
        Selector::AllCreatures,
        change,
        Duration::UntilEndOfTurn,
        state.next_timestamp,
    );
    let created = Event::EffectCreated {
        effect: Box::new(effect),
    };
    crate::fold::apply_event(&mut copy, &created).ok()?;
    Some(copy)
}
