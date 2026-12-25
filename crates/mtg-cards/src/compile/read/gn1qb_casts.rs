//! gn1qb: limits on the controller's own casts written back: "You can cast spells only during your turn", "You can cast
//! no more than two spells each turn", and the two as one sentence joined by "and" (Fires of Invention).

use super::amounts::count_word;
use crate::ability::Ability;
use crate::modify::{GameRule, Prohibited};
use crate::refs::{Ref, ZoneKind};
use crate::seek::Seek as _;
use crate::value::Condition;

/// The wordings of a limit on the controller's casts of every spell, each without its period.
pub(super) fn gn1qb_cant_cast_texts(who: &Ref, action: &Prohibited) -> Vec<String> {
    let Prohibited::Cast {
        filter,
        more_than,
        unless,
    } = action
    else {
        return Vec::new();
    };
    if *who != Ref::You || !filter.0.is_empty() {
        return Vec::new();
    }
    match (more_than, unless) {
        (None, Some(Condition::YourTurn)) => {
            vec!["You can cast spells only during your turn".to_owned()]
        }
        (Some(count), None) => {
            let Some(many) = count_word(*count) else {
                return Vec::new();
            };
            let spells = if *count == 1 { "spell" } else { "spells" };
            vec![format!(
                "You can cast no more than {many} {spells} each turn"
            )]
        }
        _ => Vec::new(),
    }
}

/// The limit of a rule on the battlefield, as the cast it forbids and its wording.
fn limit(ability: &Ability) -> Option<(&Prohibited, String)> {
    let Ability::Rule {
        rule: GameRule::Cant { who, action },
        condition: None,
        from: ZoneKind::Battlefield,
    } = ability
    else {
        return None;
    };
    let text = gn1qb_cant_cast_texts(who, action).into_iter().next()?;
    Some((action, text))
}

/// "You can cast spells only during your turn and you can cast no more than two spells each turn.": the turn limit and
/// the count limit, in that order, as one sentence.
pub(super) fn gn1qb_pair_texts(first: &Ability, second: &Ability) -> Vec<String> {
    let (Some((turn, head)), Some((count, tail))) = (limit(first), limit(second)) else {
        return Vec::new();
    };
    let only_turn = matches!(
        turn,
        Prohibited::Cast {
            more_than: None,
            ..
        }
    );
    let counted = matches!(
        count,
        Prohibited::Cast {
            more_than: Some(_),
            ..
        }
    );
    if !only_turn || !counted {
        return Vec::new();
    }
    let tail = tail.swap_once("You ", "you ");
    vec![format!("{head} and {tail}.")]
}
