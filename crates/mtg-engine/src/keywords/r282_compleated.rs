//! Compleated (CR 702.150): "If life was paid for this permanent's Phyrexian mana symbols as it was cast, it enters with
//! two fewer loyalty counters for each symbol paid that way." The spell keeps the life its cast paid for Phyrexian symbols
//! (`CostTaken::phyrexian_life`, 2 for each), and the loyalty the card enters with is reduced by that much
//! (`loyalty::entering`).

use mtg_cards::ability::Ability;
use mtg_cards::keyword::Keyword;
use mtg_core::mana::{ManaCost, PHYREXIAN_LIFE};

use super::KeywordRules;
use crate::ability_reader;
use crate::events::Event;
use crate::object::GameObject;
use crate::state::GameState;

/// The rules of compleated: a hook of the loyalty a planeswalker enters with.
#[derive(Debug)]
pub(super) struct Compleated;

impl KeywordRules for Compleated {}

/// The life the cast of `events` paid for the Phyrexian symbols its card prints: a symbol of `cost` that a rule lets life
/// pay (K'rrik, the Defilers) takes its share of the life first and counts for no compleated (CR 702.150a).
pub(crate) fn own_symbols(state: &GameState, cost: &ManaCost, events: &mut [Event]) {
    let by_life = |cost: &ManaCost| {
        let symbols = cost.symbols().iter().filter(|symbol| symbol.can_pay_life());
        u32::try_from(symbols.count()).unwrap_or(u32::MAX)
    };
    for event in events {
        let Event::SpellCast {
            object, choices, ..
        } = event
        else {
            continue;
        };
        let printed = state
            .object(*object)
            .and_then(|spell| spell.card().mana_cost.as_ref())
            .map_or(0, by_life);
        let given = by_life(cost).saturating_sub(printed);
        if let Some(taken) = choices.cost_taken.as_mut() {
            taken.phyrexian_life = taken
                .phyrexian_life
                .saturating_sub(given.saturating_mul(PHYREXIAN_LIFE));
        }
    }
}

/// How many fewer loyalty counters the card `object` enters with: the life paid for its Phyrexian symbols when it has
/// compleated, 0 otherwise (a card that was not cast paid none).
pub(crate) fn fewer(object: &GameObject) -> u32 {
    let compleated = ability_reader::printed_rules(object.card())
        .any(|rule| matches!(&**rule, Ability::Keyword(Keyword::Compleated)));
    if !compleated {
        return 0;
    }
    object
        .choices
        .cost_taken
        .as_ref()
        .map_or(0, |taken| taken.phyrexian_life)
}
