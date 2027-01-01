//! The permission a card is cast through when several that are used up cover it: its caster announces which one they use
//! (ruling of Muldrotha, the Gravetide: an artifact creature is cast as the artifact spell or as the creature spell). One
//! whose uses are not counted is taken unasked, as is the only one. The choice is kept in `CostTaken::through`.

use super::{Ctx, Next, What, Work};
use crate::choose::{ChoiceOption, OptionOptions};
use crate::decision::DecisionKind;
use crate::rules::PlayedAs;

/// Settles the permission the spell goes through, or asks for it with `ChooseOption`.
pub(super) fn run(ctx: &Ctx<'_>, work: &mut Work<'_>) -> Option<Next> {
    let What::Spell(spell) = ctx.what else {
        return None;
    };
    if ctx.granted.is_some() || work.choices.through().is_some() {
        return None;
    }
    let from = ctx.state.object(*spell)?.zone();
    let kind = PlayedAs::cast(work.choices);
    // Permissions called the same (a second Muldrotha's) are used up one after the other, unasked.
    let mut names: Vec<(usize, String)> = Vec::new();
    for (at, name) in crate::rules::clw_permissions(ctx.state, ctx.player, *spell, from, kind)
        .into_iter()
        .enumerate()
    {
        if names.iter().all(|(_, other)| *other != name) {
            names.push((at, name));
        }
    }
    if names.len() < 2 {
        return None;
    }
    // The answer is the one to this question: the picks of later questions of the parts start unset.
    work.done.w2f_kind_picked = None;
    work.done.r114_picked = None;
    if let Some(index) = work.done.r110_picked.take() {
        let (at, _) = names.get(index)?;
        work.choices.go_through(u8::try_from(*at).unwrap_or(0));
        return None;
    }
    Some(
        ctx.ask(DecisionKind::ChooseOption(OptionOptions {
            barred: Vec::new(),
            source: ctx.source,
            options: (names.into_iter())
                .map(|(_, name)| ChoiceOption::Label(name))
                .collect(),
            text: "Choose which permission to cast it with.".to_owned(),
            can_cancel: ctx.can_cancel(),
        })),
    )
}
