//! What creatures that join an attack without being declared attack (CR 508.4): their controller chooses for each of them.
//! One question covers the usual case, all of them at one player or planeswalker; its last option asks for each in turn.

use mtg_core::ids::PlayerId;

use crate::choose::{ChoiceOption, Questions, Stop};
use crate::combat::AttackTarget;

/// The option that has every creature asked for on its own.
const EACH: &str = "Choose for each of them";

/// What each of the creatures `named` attacks, chosen by `player` among `targets`; nothing for any of them while there is
/// nothing to attack. `all` names them together ("the tokens").
pub(super) fn chosen(
    questions: &mut Questions<'_>,
    player: PlayerId,
    targets: &[(AttackTarget, ChoiceOption)],
    all: &str,
    named: &[String],
) -> Result<Vec<Option<AttackTarget>>, Stop> {
    let options: Vec<ChoiceOption> = targets.iter().map(|(_, option)| option.clone()).collect();
    let target = |index: usize| targets.get(index).map(|(target, _)| *target);
    let ask = |who: &str| format!("Choose a player or planeswalker for {who} to attack.");
    if targets.len() < 2 || named.is_empty() {
        return Ok(vec![target(0); named.len()]);
    }
    if let [one] = named {
        let index = questions.w9b_option(player, options, ask(one))?;
        return Ok(vec![target(index)]);
    }
    let together = options
        .iter()
        .cloned()
        .chain([ChoiceOption::Label(EACH.to_owned())])
        .collect();
    if let Some(same) = target(questions.w9b_option(player, together, ask(all))?) {
        return Ok(vec![Some(same); named.len()]);
    }
    named
        .iter()
        .map(|who| {
            questions
                .w9b_option(player, options.clone(), ask(who))
                .map(target)
        })
        .collect()
}
