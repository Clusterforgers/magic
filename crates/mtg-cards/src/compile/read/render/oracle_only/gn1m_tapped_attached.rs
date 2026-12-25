//! "Tap enchanted creature: ... Activate only if enchanted creature is white and untapped." (Nature's Chosen, gn1m): a
//! cost that taps the enchanted creature of a color says the color, and the untapped state tapping needs, in the
//! restriction sentence.

use super::super::super::selectors::color_name;
use super::super::super::written_variants;
use crate::ability::Ability;
use crate::cost::{Cost, CostItem};
use crate::refs::{Pred, Ref, Selector};
use crate::seek::Seek as _;
use mtg_core::card::CardType;

/// Adds the wordings of such an ability.
pub(super) fn add(ability: &Ability, texts: &mut Vec<String>) {
    let Ability::Activated {
        cost,
        condition: None,
        ..
    } = ability
    else {
        return;
    };
    let [CostItem::TapPermanents { filter, count }] = cost.0.as_slice() else {
        return;
    };
    let creature = Pred::Type(CardType::Creature);
    let attached = Pred::Is(Ref::Attached);
    let [first, second, Pred::Color(color)] = filter.0.as_slice() else {
        return;
    };
    let plain =
        (*first == creature && *second == attached) || (*first == attached && *second == creature);
    if !plain || !count.is_one() {
        return;
    }
    let mut bare = ability.clone();
    if let Ability::Activated { cost, .. } = &mut bare {
        *cost = Cost(vec![CostItem::TapPermanents {
            filter: Selector(vec![attached, creature]),
            count: count.clone(),
        }]);
    }
    let held = format!(
        "if enchanted creature is {} and untapped",
        color_name(*color)
    );
    for text in written_variants(&bare) {
        if !text.starts_with("Tap enchanted creature:") {
            continue;
        }
        texts.push(match text.cut_once(" Activate only ") {
            Some((body, only)) => format!("{body} Activate only {held} and only {only}"),
            None => format!("{text} Activate only {held}."),
        });
    }
}
