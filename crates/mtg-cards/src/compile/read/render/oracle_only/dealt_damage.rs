//! A player dealt damage: "Whenever you're dealt damage, you may create that many 1/1 white Soldier creature tokens.",
//! "Whenever an opponent is dealt noncombat damage, ~ gets +3/+0 until end of turn." The damage of one event triggers
//! once whatever the number of its sources, so only a batch reads so; a trigger for each source is "Whenever a source
//! deals damage to you". The renderers word the source as "one or more permanents".

use crate::ability::Ability;
use crate::refs::Ref;
use crate::trigger::TriggerPattern;

/// The player as the renderers name them after "to" and as the subject of "is dealt".
fn player(to: &Ref) -> Option<(&'static str, &'static str)> {
    Some(match to {
        Ref::You => ("you", "you're"),
        Ref::Opponents => ("an opponent", "an opponent is"),
        Ref::EachPlayer => ("a player", "a player is"),
        _ => return None,
    })
}

/// Adds the wordings of a trigger on the damage of one event to a player from any source.
pub(super) fn add(ability: &Ability, texts: &mut Vec<String>) {
    let Ability::Triggered {
        when: TriggerPattern::Batch(inner),
        ..
    } = ability
    else {
        return;
    };
    let TriggerPattern::DealsDamage {
        source,
        to: Some(to),
        combat,
    } = &**inner
    else {
        return;
    };
    let Some((to, dealt)) = player(to).filter(|_| source.is_empty()) else {
        return;
    };
    let kind = match combat {
        Some(true) => "combat damage",
        Some(false) => "noncombat damage",
        None => "damage",
    };
    let said =
        ["permanents", "sources"].map(|one| format!("one or more {one} deal {kind} to {to},"));
    let found: Vec<String> = texts
        .iter()
        .flat_map(|text| {
            said.iter()
                .filter(|said| text.contains(*said))
                .map(|said| text.replacen(said, &format!("{dealt} dealt {kind},"), 1))
        })
        .collect();
    texts.extend(found);
}
