//! A target for each opponent: the ability is written with the target of one opponent ("up to one target artifact an
//! opponent controls"), then that player is named in the phrase and "for each opponent," opens the clause: "For each
//! opponent, destroy up to one target artifact or enchantment that player controls." "You may" there is a choice for each
//! opponent, so the steps choose any number of the targets and never ask once for all (CR 608.2d).

use super::variants;
use crate::ability::Ability;
use crate::effect::Effect;
use crate::refs::{Ref, Targetable};
use crate::seek::Seek as _;

/// The phrases that name the opponent of the stand-in's target, and how the card names the player of the pass.
const C10_DICE_PLAYER: [(&str, &str); 2] = [
    ("an opponent controls", "that player controls"),
    ("an opponent's", "that player's"),
];

/// The wordings of an ability with one target specification for each opponent; `None` for any other ability.
pub(super) fn c10_dice_variants(ability: &Ability) -> Option<Vec<String>> {
    let mut stand = ability.clone();
    let (Ability::Spell { targets, .. }
    | Ability::Activated { targets, .. }
    | Ability::Triggered { targets, .. }
    | Ability::Loyalty { targets, .. }) = &mut stand
    else {
        return None;
    };
    let mut found = 0;
    for spec in targets.iter_mut() {
        if let Targetable::PerPlayer {
            players: players @ Ref::Opponents,
            what,
        } = &spec.what
        {
            spec.what = Targetable::Object(Targetable::c10_dice_per_player_objects(players, what));
            found += 1;
        }
    }
    if found == 1 && !may_each(&mut stand) {
        return Some(Vec::new());
    }
    (found == 1).then(|| {
        variants(&stand)
            .iter()
            .filter_map(|text| c10_dice_for_each(text))
            .map(|text| super::w6e_control::w6e_plural(&text))
            .collect()
    })
}

/// Turns a choice of any number of the targets that the next steps act on into the "you may" it stands for; `false` for
/// steps that ask once for all of them, which no card says so.
fn may_each(ability: &mut Ability) -> bool {
    let (Ability::Spell { effects, .. }
    | Ability::Activated { effects, .. }
    | Ability::Triggered { effects, .. }
    | Ability::Loyalty { effects, .. }) = ability
    else {
        return true;
    };
    let (name, rest) = match effects.as_slice() {
        [Effect::May { .. }, ..] => return false,
        [
            Effect::Choose {
                who: Ref::You,
                from: Ref::Target(0),
                count,
                bind,
                rest_as: None,
                differ: None,
            },
            rest @ ..,
        ] if count.fixed_min() == Some(0) && count.max.is_none() && !rest.is_empty() => {
            (bind, rest)
        }
        _ => return true,
    };
    let taken = serde_json::to_string(&Ref::Bound(name.clone()));
    let (Ok(steps), Ok(taken)) = (serde_json::to_string(rest), taken) else {
        return true;
    };
    let steps = steps.replace(&taken, r#"{"Target":0}"#);
    if let Ok(may) = serde_json::from_str(&format!(r#"{{"May":{{"effects":{steps}}}}}"#)) {
        *effects = vec![may];
    }
    true
}

/// The wording with the opponent of the target named as the player of the pass and "for each opponent," before the
/// clause that asks for it.
fn c10_dice_for_each(text: &str) -> Option<String> {
    // A target of each opponent that must be chosen is "target permanent that player controls".
    let target = text.place_of("up to one target ").or_else(|| {
        text.place_of("control of target ")
            .map(|at| at + "control of ".len())
    })?;
    let (head, tail) = text.split_at(target);
    let (from, to) = C10_DICE_PLAYER
        .iter()
        .find(|(from, _)| tail.contains(from))?;
    let tail = tail.replacen(from, to, 1);
    let start = [". ", ": ", ", ", "\u{2014} "]
        .iter()
        .filter_map(|mark| head.rfind(mark).map(|at| at + mark.len()))
        .max()
        .unwrap_or(0);
    let (before, clause) = head.split_at(start);
    let opens = start == 0
        || before.ends_with(". ")
        || before.ends_with(": ")
        || before.ends_with("\u{2014} ");
    let mut chars = clause.chars();
    let clause = match chars.next() {
        Some(first) if opens => format!("{}{}", first.to_lowercase(), chars.as_str()),
        _ => clause.to_owned(),
    };
    let lead = if opens {
        "For each opponent, "
    } else {
        "for each opponent, "
    };
    Some(format!("{before}{lead}{clause}{tail}"))
}

#[cfg(test)]
mod tests {
    //! Goal: the opponent of the stand-in's target becomes the player of the pass and the clause opens with "for each
    //! opponent", in a spell, after a trigger's comma and after an activation's colon.
    use rstest::rstest;

    use super::c10_dice_for_each;

    #[rstest]
    #[case::a_spell(
        "Destroy up to one target artifact or enchantment an opponent controls.",
        "For each opponent, destroy up to one target artifact or enchantment that player controls."
    )]
    #[case::a_trigger(
        "When ~ enters, return up to one target nonland permanent an opponent controls to its owner's hand.",
        "When ~ enters, for each opponent, return up to one target nonland permanent that player controls to its owner's hand."
    )]
    #[case::a_graveyard(
        "{T}: Exile up to one target card from an opponent's graveyard.",
        "{T}: For each opponent, exile up to one target card from that player's graveyard."
    )]
    fn c10_dice_the_pass_is_written(#[case] stand: &str, #[case] card: &str) {
        assert_eq!(c10_dice_for_each(stand).as_deref(), Some(card));
    }

    #[test]
    fn c10_dice_a_text_without_one_opponent_target_is_left_alone() {
        assert_eq!(
            c10_dice_for_each("Destroy target artifact an opponent controls."),
            None
        );
    }
}
