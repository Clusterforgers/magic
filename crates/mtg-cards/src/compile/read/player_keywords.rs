//! Keywords a player has: "You have hexproof." and "You have shroud." are static abilities that give the keyword to their
//! controller in layer 6, under the condition when one leads ("As long as you control your commander, you have hexproof.").
//! "You and creatures you control have hexproof." and "You, planeswalkers you control, and other creatures you control
//! have hexproof." give it to the controller and to groups of permanents together (`Ref::Union`).

use super::effects::granted;
use super::statics::{leading_condition, plural, statics, subjects};
use super::tokens::Reader;
use crate::ability::Ability;
use crate::refs::Ref;

/// "You have hexproof.", "You have hexproof and shroud.": the keywords a player can have (hexproof, shroud, protection),
/// given to the controller alone or with the groups of permanents listed after "you".
pub(super) fn ability(r: &mut Reader<'_>) -> Option<Ability> {
    let condition = leading_condition(r);
    r.word("you").then_some(())?;
    let groups = if r.word("have") {
        Vec::new()
    } else {
        let groups = r.attempt(groups)?;
        r.word("have").then_some(())?;
        groups
    };
    let mods = granted(r)?;
    if !mods
        .iter()
        .all(crate::modify::Modification::is_player_keyword)
    {
        return None;
    }
    let affected = if groups.is_empty() {
        Ref::You
    } else {
        Ref::Union(std::iter::once(Ref::You).chain(groups).collect())
    };
    Some(statics(affected, mods, condition))
}

/// The groups after "you": "and creatures you control", ", planeswalkers you control, and other creatures you control".
fn groups(r: &mut Reader<'_>) -> Option<Vec<Ref>> {
    if r.word("and") {
        return Some(vec![group(r)?]);
    }
    let mut groups = Vec::new();
    while r.punct(',') {
        if r.word("and") {
            groups.push(group(r)?);
            return (groups.len() > 1).then_some(groups);
        }
        groups.push(group(r)?);
    }
    None
}

/// One group of permanents: "planeswalkers you control".
fn group(r: &mut Reader<'_>) -> Option<Ref> {
    match plural(r)? {
        group @ Ref::Each(_) => Some(group),
        _ => None,
    }
}

/// The subject of a union of you and groups of permanents: "You and creatures you control", "You, planeswalkers you
/// control, and other creatures you control"; `None` for a union that does not open with you or names anything else.
pub(super) fn union_subject(parts: &[Ref]) -> Option<String> {
    let (Ref::You, groups) = parts.split_first()? else {
        return None;
    };
    let named = groups
        .iter()
        .map(|part| match part {
            Ref::Each(_) => subjects(part, false)
                .into_iter()
                .find(|(text, plural)| *plural && !text.starts_with("all "))
                .map(|(text, _)| text),
            _ => None,
        })
        .collect::<Option<Vec<String>>>()?;
    match named.as_slice() {
        [] => None,
        [one] => Some(format!("You and {one}")),
        [rest @ .., last] => Some(format!("You, {}, and {last}", rest.join(", "))),
    }
}
