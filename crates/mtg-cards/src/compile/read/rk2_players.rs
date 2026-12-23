//! Events of which a batch is one event for all the players it is about (`TriggerPattern::AllPlayers`): "Whenever one or
//! more creatures you control deal combat damage to one or more players", "Whenever one or more Devils you control attack
//! one or more players".

use super::selectors::{Form, phrase_text};
use super::tokens::Reader;
use crate::refs::{Ref, Selector};
use crate::trigger::TriggerPattern;

/// The words for the players of a batch taken together.
const PLAYERS: [(&str, Ref); 2] = [
    ("to one or more players", Ref::EachPlayer),
    ("to one or more of your opponents", Ref::Opponents),
];

/// "combat damage to one or more players", after "one or more <sources> deal".
pub(super) fn damage(r: &mut Reader<'_>, source: &Selector) -> Option<TriggerPattern> {
    let combat = if r.words("combat damage") {
        Some(true)
    } else if r.words("noncombat damage") {
        Some(false)
    } else {
        r.need("damage")?;
        None
    };
    let to = PLAYERS
        .into_iter()
        .find_map(|(words, to)| r.words(words).then_some(to))?;
    Some(batch(TriggerPattern::DealsDamage {
        source: source.clone(),
        to: Some(to),
        combat,
    }))
}

/// The batch of `event` for all its players.
fn batch(event: TriggerPattern) -> TriggerPattern {
    TriggerPattern::Batch(Box::new(TriggerPattern::AllPlayers(Box::new(event))))
}

/// The words of a batch for all its players, from "Whenever" to the end of the event.
pub(super) fn text(event: &TriggerPattern) -> Option<String> {
    let TriggerPattern::AllPlayers(event) = event else {
        return None;
    };
    match &**event {
        TriggerPattern::DealsDamage {
            source,
            to: Some(to),
            combat,
        } => {
            let (at, _) = PLAYERS.iter().find(|(_, named)| named == to)?;
            let kind = match combat {
                Some(true) => "combat ",
                Some(false) => "noncombat ",
                None => "",
            };
            // Damage of any source is damage the players are dealt.
            if source.is_empty() {
                let who = at.strip_prefix("to ")?;
                return Some(format!("Whenever {who} are dealt {kind}damage"));
            }
            Some(format!(
                "Whenever one or more {} deal {kind}damage {at}",
                phrase_text(source, Form::All)?
            ))
        }
        // A creature its controller attacks with is at an opponent.
        TriggerPattern::AttacksPlayer {
            what,
            at: Ref::Opponents,
        } => Some(format!(
            "Whenever one or more {} attack one or more players",
            phrase_text(what, Form::All)?
        )),
        _ => None,
    }
}
