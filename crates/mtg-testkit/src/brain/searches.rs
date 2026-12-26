//! Permanents given up to find a land (a fetch land, a bauble): used in the seat's own turn as soon as nothing is lost,
//! since a live table asks no seat at the end steps of the others.

use mtg_cards::ability::Ability;
use mtg_cards::refs::ZoneKind;
use mtg_engine::abilities::{AbilityRef, AbilitySource};
use mtg_engine::decision::PriorityAction;
use mtg_engine::turn::Step;
use mtg_engine::zones::Zone;

use super::knobs::{Rule, follows};
use super::needs::Needs;
use super::priority::Window;
use super::rules;
use super::seen::Seen;

/// Whether `play` searches for a land with nothing the turn still needs: the seat gives up a permanent of its own that
/// makes no mana, or its mana source and the mana of its cost once the combat is over.
pub(super) fn now(seen: &Seen<'_>, window: Window, play: &PriorityAction) -> bool {
    let PriorityAction::Activate(ability) = play else {
        return false;
    };
    if window != Window::Main || !follows(Rule::Searches) {
        return false;
    }
    let (Some(rule), Some(body)) = (finds_land(seen, *ability), seen.body(ability.object)) else {
        return false;
    };
    let free = !body.makes_mana && !rules::costs_mana(rule);
    !body.is_creature() && (free || seen.turn().step() == Step::Main2)
}

/// The rule behind `ability` when it gives up its own permanent to find the seat a land.
fn finds_land<'s>(seen: &Seen<'s>, ability: AbilityRef) -> Option<&'s Ability> {
    if ability.source != AbilitySource::Printed
        || seen.zone(ability.object) != Some(Zone::Battlefield)
    {
        return None;
    }
    let rule = seen
        .card(ability.object)?
        .rules
        .get(ability.ability)?
        .as_ref();
    (rule.targets().is_empty()
        && rules::gives_itself_up(rule)
        && rules::any(rule.effects(), &rules::finds_land))
    .then_some(rule)
}

/// What a colour the seat lacks is worth beside the land a search finds.
const COLOR: f64 = 1.0;

/// What `play` is worth for the colours it can find: the evaluation counts lands and not what they make.
pub(super) fn colors(seen: &Seen<'_>, window: Window, play: &PriorityAction) -> f64 {
    if now(seen, window, play) && !Needs::of(seen).lacking.is_empty() {
        COLOR
    } else {
        0.0
    }
}

/// The spells of `plays` that leave a permanent which does something as a land of the seat's enters.
pub(super) fn growing(seen: &Seen<'_>, plays: &[PriorityAction]) -> Vec<PriorityAction> {
    let grows = |play: &&PriorityAction| {
        let PriorityAction::CastSpell(id) = play else {
            return false;
        };
        // One land more is one more in its X.
        seen.card(*id).is_some_and(|card| {
            card.x_in_cost == 0
                && card.rules.iter().any(|rule| {
                    let Ability::Triggered {
                        when,
                        from: ZoneKind::Battlefield,
                        ..
                    } = rule.as_ref()
                    else {
                        return false;
                    };
                    rules::waits_for_entry(when, &rules::lands)
                })
        })
    };
    plays.iter().filter(grows).cloned().collect()
}
