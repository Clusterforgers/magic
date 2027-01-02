//! A cost change for the spells that target something: "Spells your opponents cast that target this creature cost {2}
//! more to cast." The renderers have no wording for the target of a spell in a cost modifier.

use super::super::article;
use crate::ability::{Ability, CostChange};
use crate::refs::{Pred, Ref};

/// Adds the wording of a cost change for the equip abilities the controller activates that target the source: "Equip
/// abilities you activate that target ~ cost {2} less to activate."
fn add_equip(ability: &Ability, texts: &mut Vec<String>) {
    let Ability::CostModifier {
        targeting: Some(target),
        applies_to,
        change,
        mana,
        per,
        condition: None,
        activating: Some(crate::ability::ActivationKind::Equip),
        by: None,
        least: 0,
        life: 0,
    } = ability
    else {
        return;
    };
    if applies_to.0.as_slice() != [Pred::ControlledBy(Ref::You)]
        || target.0.as_slice() != [Pred::This]
        || !per.is_one()
    {
        return;
    }
    let more = match change {
        CostChange::Increase => "more",
        CostChange::Reduce => "less",
        CostChange::ReduceColored | CostChange::R122ReduceOrGeneric => return,
    };
    texts.push(format!(
        "Equip abilities you activate that target ~ cost {mana} {more} to activate."
    ));
}

/// Adds the wordings of a cost change for the spells of the controller or the opponents that target the source or a
/// permanent of a type.
pub(super) fn add(ability: &Ability, texts: &mut Vec<String>) {
    add_equip(ability, texts);
    let Ability::CostModifier {
        targeting: None,
        applies_to,
        change,
        mana,
        per,
        condition: None,
        activating: None,
        by: None,
        least: 0,
        life,
    } = ability
    else {
        return;
    };
    let [
        Pred::Spell,
        Pred::ControlledBy(who),
        Pred::Targeting(target),
    ] = applies_to.0.as_slice()
    else {
        return;
    };
    let caster = match who {
        Ref::You => "you cast",
        Ref::Opponents => "your opponents cast",
        _ => return,
    };
    let aim = match target.0.as_slice() {
        [Pred::This] => "~".to_owned(),
        [Pred::Type(kind)] => {
            let name = format!("{kind:?}").to_lowercase();
            format!("{} {name}", article(&name))
        }
        _ => return,
    };
    if !per.is_one() {
        return;
    }
    // "cost an additional 3 life to cast": life and no mana, of an increase.
    if *life > 0 {
        if *change == CostChange::Increase && mana.x() == 0 && mana.rest().symbols().is_empty() {
            texts.push(format!(
                "Spells {caster} that target {aim} cost an additional {life} life to cast."
            ));
        }
        return;
    }
    let more = match change {
        CostChange::Increase => "more",
        CostChange::Reduce => "less",
        CostChange::ReduceColored | CostChange::R122ReduceOrGeneric => return,
    };
    texts.push(format!(
        "Spells {caster} that target {aim} cost {mana} {more} to cast."
    ));
}
