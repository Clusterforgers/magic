//! df1: the general rules the print follows for drafts whose rules were right but read back as other text, each in its
//! own module: a quality of a group said in a clause after it (`df1_relative`), phrases of a written text said as the
//! print says them (`df1_texts`), a mode in the wordings it has alone (`df1_modes`) and two rules allowing actions at one
//! time joined (`df1_pairs`) and a die's result compared with a number (`df1_dice`).

use crate::ability::Ability;
use crate::trigger::TriggerPattern;

/// The wordings of the ability under df1's rules.
pub(super) fn df1_wordings(
    ability: &Ability,
    written: fn(&Ability) -> Vec<String>,
    texts: &mut Vec<String>,
) {
    super::df1_relative::df1_relative_wordings(ability, written, texts);
    super::df1_texts::df1_text_wordings(texts);
    super::df1_modes::df1_mode_wordings(ability, written, texts);
    super::df1_dice::df1_dice_wordings(ability, written, texts);
    attacker(ability, texts);
}

/// The creature whose attack on you or a planeswalker of yours triggered the ability, dealt damage as "that creature"
/// where the writers say "it" ("~ deals 1 damage to that creature").
fn attacker(ability: &Ability, texts: &mut Vec<String>) {
    if !matches!(
        ability,
        Ability::Triggered {
            when: TriggerPattern::AttacksPlayer { .. }
                | TriggerPattern::AttacksPlayerOrPlaneswalker { .. },
            ..
        }
    ) {
        return;
    }
    let named: Vec<String> = texts
        .iter()
        .filter_map(|text| text.strip_suffix(" damage to it."))
        .map(|head| format!("{head} damage to that creature."))
        .collect();
    for text in named {
        if !texts.contains(&text) {
            texts.push(text);
        }
    }
}
