//! gn1ct: a target creature changed for the turn that then deals damage equal to its power to another target: "Target
//! creature you control gets +1/+0 until end of turn. It deals damage equal to its power to target creature an
//! opponent controls." The change is written as a twin with the first target alone, and the damage after it.

use super::selectors::spec_text;
use crate::ability::Ability;
use crate::effect::Effect;
use crate::modify::Duration;
use crate::refs::Ref;
use crate::value::{Amount, StatKind};

/// Whether the effect is the first target dealing damage equal to its power to the second.
fn bites(effect: &Effect) -> bool {
    matches!(
        effect,
        Effect::DealDamage {
            source: Some(Ref::Target(0)),
            to: Ref::Target(1),
            amount: Amount::Stat {
                of: Ref::Target(0),
                stat: StatKind::Power,
            },
            unpreventable: false,
            ..
        }
    )
}

/// Adds the wordings of a spell that changes its first target until end of turn, then has it deal damage equal to its
/// power to its second target.
pub(super) fn gn1ct_bite_wordings(
    ability: &Ability,
    written: impl Fn(&Ability) -> Vec<String>,
    texts: &mut Vec<String>,
) {
    let Ability::Spell { targets, effects } = ability else {
        return;
    };
    let ([first, second], [change, damage]) = (targets.as_slice(), effects.as_slice()) else {
        return;
    };
    let Effect::Continuous {
        affected: Ref::Target(0),
        duration: Duration::UntilEndOfTurn,
        ..
    } = change
    else {
        return;
    };
    if !bites(damage) {
        return;
    }
    let Some(victim) = spec_text(second) else {
        return;
    };
    let twin = Ability::Spell {
        targets: vec![first.clone()],
        effects: vec![change.clone()],
    };
    let mut more = Vec::new();
    for text in written(&twin) {
        let head = text.trim_end_matches('.');
        for source in ["It", "Then it", "That creature"] {
            more.push(format!(
                "{head}. {source} deals damage equal to its power to {victim}."
            ));
        }
    }
    for text in more {
        if !texts.contains(&text) {
            texts.push(text);
        }
    }
}
