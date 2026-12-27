//! What creatures that join an attack without being declared attack (CR 508.4): their controller chooses for each of them.
//! One question covers the usual case, all of them at one player or planeswalker; its last option asks for each in turn.
//! Tokens alike are asked about together, how many attack whom ([`shared`]).

use mtg_core::ids::PlayerId;

use crate::choose::{AimedTokens, ChoiceOption, Questions, Stop, Target};
use crate::combat::AttackTarget;
use crate::state::GameState;
use crate::tokens::AIM_EACH as EACH;

/// The option that has every kind of token asked for on its own.
const KINDS: &str = "Choose for each kind of token";

/// Tokens alike that enter attacking together.
pub(super) struct Alike {
    /// What they are.
    pub tokens: AimedTokens,
    /// The place of each among the tokens made.
    pub places: Vec<usize>,
}

/// What each of `count` tokens attacks, chosen by `player` among `targets`: tokens alike in one question, how many of them
/// attack whom, the first of them the first target and so on; a token without its like is asked for alone. Several kinds
/// are first offered one target together.
pub(super) fn shared(
    questions: &mut Questions<'_>,
    state: &GameState,
    player: PlayerId,
    targets: &[(AttackTarget, ChoiceOption)],
    kinds: &[Alike],
    count: usize,
) -> Result<Vec<Option<AttackTarget>>, Stop> {
    let options = || targets.iter().map(|(_, option)| option.clone());
    let target = |index: usize| targets.get(index).map(|(target, _)| *target);
    let ask = |who: &str| format!("Choose a player or planeswalker for {who} to attack.");
    if targets.len() < 2 || count == 0 {
        return Ok(vec![target(0); count]);
    }
    if kinds.len() > 1 {
        let together = options()
            .chain([ChoiceOption::Label(KINDS.to_owned())])
            .collect();
        if let Some(same) = target(questions.w9b_option(player, together, ask("the tokens"))?) {
            return Ok(vec![Some(same); count]);
        }
    }
    let mut aims = vec![None; count];
    for Alike { tokens, places } in kinds {
        let name = &tokens.name;
        if let [place] = places.as_slice() {
            let who = match kinds.len() {
                1 => "the token".to_owned(),
                _ => format!("the {name} token"),
            };
            let index = questions.w9b_option(player, options().collect(), ask(&who))?;
            aims[*place] = target(index);
            continue;
        }
        let total = u32::try_from(places.len()).unwrap_or(u32::MAX);
        let shares = questions.aimed(
            player,
            total,
            targets.iter().map(|(at, _)| named(state, *at)).collect(),
            format!("Choose how many of the {total} {name} tokens attack each."),
            tokens.clone(),
        )?;
        let each = shares
            .iter()
            .zip(targets)
            .flat_map(|(share, (at, _))| std::iter::repeat_n(*at, *share as usize));
        for (place, at) in places.iter().zip(each) {
            aims[*place] = Some(at);
        }
    }
    Ok(aims)
}

/// The player or planeswalker to attack as what an answer names.
fn named(state: &GameState, target: AttackTarget) -> Target {
    match target {
        AttackTarget::Player(seat) => Target::Player(seat),
        AttackTarget::Planeswalker(id) => Target::Object(state.object(id).map_or(
            crate::object::ObjectRef { id, counter: 0 },
            crate::object::GameObject::reference,
        )),
    }
}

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
