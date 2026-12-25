//! clw: the general rules the print follows for right drafts no other writer words, each in its own module: groups made
//! of groups in events, steps, entering replacements and cost changes (`clw_union`), cards put onto the battlefield
//! (`clw_onto`), qualities only some writers word (`clw_quality`), runs of steps that have nothing to do with each other (`clw_compose`), a target chosen before the steps
//! a quality of it picks (`clw_choose`), a translator's data in the writers' shapes (`clw_normal`) and phrases of one
//! meaning (`clw_phrases`).

use crate::ability::Ability;
use crate::seek::Seek as _;

/// The wordings of the ability under clw's rules.
pub(super) fn clw_wordings(
    ability: &Ability,
    written: fn(&Ability) -> Vec<String>,
    texts: &mut Vec<String>,
) {
    let own = texts.len();
    clw_step_wordings(ability, written, texts);
    super::clw_choose::clw_choose_wordings(ability, written, texts);
    super::clw_compose::clw_compose_wordings(ability, written, texts);
    super::clw_normal::clw_normal_wordings(ability, written, texts);
    let made = texts.split_off(own);
    texts.extend(made.into_iter().filter(|text| is_sentence(text)));
    super::clw_phrases::clw_phrase_wordings(ability, texts);
}

/// The wordings of the rules for one run of steps, which `clw_compose` puts beside others.
pub(super) fn clw_step_wordings(
    ability: &Ability,
    written: fn(&Ability) -> Vec<String>,
    texts: &mut Vec<String>,
) {
    super::clw_union::clw_union_wordings(ability, written, texts);
    super::clw_onto::clw_onto_wordings(ability, written, texts);
    super::clw_quality::clw_quality_wordings(ability, written, texts);
}

/// The wordings of an ability one of the rules makes of another: the writers', those of the writers that word only what
/// is asked from outside them, and those of the rules for one run of steps.
pub(super) fn clw_written(ability: &Ability, written: fn(&Ability) -> Vec<String>) -> Vec<String> {
    let mut texts = written(ability);
    super::cp10_wordings::cp10_wordings(ability, written, &mut texts);
    let unwritten = texts.is_empty();
    super::cp7_placements::cp7_placement_wordings(ability, written, unwritten, &mut texts);
    clw_step_wordings(ability, written, &mut texts);
    super::clw_choose::clw_choose_wordings(ability, written, &mut texts);
    texts
}

/// Whether a wording is one sentence after another: a clause that starts with its capital in the middle of another
/// ("Draw a card and/or Discard a card"), a cost with two colons or an event with two casters was joined where its words
/// do not belong.
fn is_sentence(text: &str) -> bool {
    const JOINTS: [&str; 7] = [
        ", ", " and/or ", " or ", " and ", " then ", "Then ", " you ",
    ];
    const STARTS: [&str; 9] = [
        "At the beginning ",
        "Up to ",
        "You may ",
        "Whenever ",
        "When ",
        "Discard ",
        "Draw ",
        "Choose ",
        "Until ",
    ];
    let steps = text.cut_once(": ").map_or(text, |(_, steps)| steps);
    // A cost has one colon, and an event names its player once.
    let joined_costs = text
        .split(['"', '\n'])
        .any(|part| part.contains("or a") && part.matches(": ").count() > 1);
    let joined_events = [", opponent casts ", " and/or controller ", "s's "];
    if joined_costs || joined_events.iter().any(|joint| text.contains(joint)) {
        return false;
    }
    !JOINTS.iter().any(|joint| {
        steps.match_indices(joint).any(|(at, _)| {
            STARTS
                .iter()
                .any(|start| steps[at + joint.len()..].starts_with(start))
        })
    })
}
