//! gn1ct: evasion an effect gives for a turn or a combat: "This creature can't be blocked by creatures with power 2 or
//! less this turn.", "Target creature can't be blocked this turn except by Walls.", "it can't be blocked this combat".
//! The effect is written as a twin that can't be blocked at all this turn, then with the blockers or the combat.

use super::evasion::allowed_texts;
use super::selectors::{Form, phrase_text};
use crate::ability::Ability;
use crate::effect::Effect;
use crate::modify::{Duration, Modification};

/// The words of the twin's change, which the effect's words replace.
const ANY: &str = "can't be blocked this turn";

/// The effects of an ability, to change one of them.
fn effects_of(ability: &mut Ability) -> Option<&mut Vec<Effect>> {
    match ability {
        Ability::Spell { effects, .. }
        | Ability::Triggered { effects, .. }
        | Ability::Activated { effects, .. }
        | Ability::Loyalty { effects, .. } => Some(effects),
        _ => None,
    }
}

/// Adds the wordings of an ability with an effect that makes something unblockable by some blockers this turn, or by
/// any this combat: the twin unblockable this turn, with the blockers or the combat in its words.
pub(super) fn gn1ct_evasion_wordings(
    ability: &Ability,
    written: impl Fn(&Ability) -> Vec<String>,
    texts: &mut Vec<String>,
) {
    let mut twin = ability.clone();
    let Some(effects) = effects_of(&mut twin) else {
        return;
    };
    let mut said = Vec::new();
    for effect in effects.iter_mut() {
        let Effect::Continuous { mods, duration, .. } = effect else {
            continue;
        };
        match (mods.as_slice(), &*duration) {
            ([Modification::CantBeBlockedBy(blockers)], Duration::UntilEndOfTurn) => {
                said.extend(
                    phrase_text(blockers, Form::All)
                        .map(|group| format!("can't be blocked by {group} this turn")),
                );
                said.extend(
                    allowed_texts(blockers)
                        .into_iter()
                        .map(|group| format!("{ANY} except by {group}")),
                );
            }
            ([Modification::CantBeBlocked], Duration::UntilEndOfCombat) => {
                said.push("can't be blocked this combat".to_owned());
                *duration = Duration::UntilEndOfTurn;
            }
            _ => continue,
        }
        *mods = vec![Modification::CantBeBlocked];
        break;
    }
    if said.is_empty() {
        return;
    }
    let mut more = Vec::new();
    for text in written(&twin) {
        if text.matches(ANY).count() != 1 {
            continue;
        }
        more.extend(said.iter().map(|words| text.replace(ANY, words)));
    }
    for text in more {
        if !texts.contains(&text) {
            texts.push(text);
        }
    }
}
