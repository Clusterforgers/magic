//! Permanents given up to find a land (a fetch land, a bauble): used in the seat's own turn as soon as nothing is lost,
//! since a live table asks no seat at the end steps of the others.

use mtg_cards::ability::Ability;
use mtg_engine::abilities::{AbilityRef, AbilitySource};
use mtg_engine::decision::PriorityAction;
use mtg_engine::turn::Step;
use mtg_engine::zones::Zone;

use super::knobs::{Rule, follows};
use super::needs::Needs;
use super::priority::Window;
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
    let free = !body.makes_mana && !cost_of(rule).contains("Mana(");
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
    let effects = format!("{:?}", rule.effects());
    let land = LAND_WORDS.iter().any(|word| effects.contains(word));
    (rule.targets().is_empty()
        && cost_of(rule).contains("SacrificeSelf")
        && effects.contains("Search {")
        && land)
        .then_some(rule)
}

/// What a search for a land names.
const LAND_WORDS: [&str; 6] = [
    "Type(Land)",
    "\"Plains\"",
    "\"Island\"",
    "\"Swamp\"",
    "\"Mountain\"",
    "\"Forest\"",
];

/// The cost of an activated ability as its rules write it.
fn cost_of(rule: &Ability) -> String {
    match rule {
        Ability::Activated { cost, .. } => format!("{cost:?}"),
        _ => String::new(),
    }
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
        seen.card(*id).is_some_and(|card| {
            card.rules.iter().any(|rule| {
                let Ability::Triggered { when, .. } = rule.as_ref() else {
                    return false;
                };
                let when = format!("{when:?}");
                when.contains("Type(Land)") && when.contains("to: Some(Battlefield)")
            })
        })
    };
    plays.iter().filter(grows).cloned().collect()
}
