//! A cost paid instead of the mana cost that the card asks about: "You may pay {1}{B} rather than pay this spell's mana
//! cost." with "If the {1}{B} cost was paid, …" is a way of its own to cast the card (CR 118.9), which the spell
//! remembers; without the question it is a `FreeCast`.

use crate::ability::Ability;
use crate::refs::ZoneKind;
use crate::value::CastWay;

use super::Pending;

/// The mana cost a line offers in place of the card's own.
fn offered(text: &str) -> Option<&str> {
    let (cost, _) = text
        .strip_prefix("You may pay ")?
        .split_once(" rather than pay ")?;
    (cost.starts_with('{') && cost.ends_with('}')).then_some(cost)
}

/// Makes the offered cost a way to cast the card when another line of the face asks whether that very cost was paid.
pub(super) fn named_way(pending: &mut [Pending]) {
    let asked = |cost: &str, pending: &[Pending]| {
        let question = format!("the {cost} cost was paid");
        pending.iter().any(|clause| clause.text.contains(&question))
    };
    let Some(at) = pending
        .iter()
        .position(|clause| offered(&clause.text).is_some_and(|cost| asked(cost, pending)))
    else {
        return;
    };
    let Some(ability) = pending
        .get_mut(at)
        .and_then(|clause| clause.ability.as_mut())
    else {
        return;
    };
    if let Ability::FreeCast {
        condition,
        cost: Some(cost),
    } = ability
    {
        *ability = Ability::AltCast {
            way: CastWay::Alternative,
            cost: Some(cost.clone()),
            from: ZoneKind::hand(),
            condition: condition.clone(),
            flash: false,
        };
    }
}
