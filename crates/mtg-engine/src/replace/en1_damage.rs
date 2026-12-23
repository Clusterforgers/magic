//! The damage of one batch is dealt together (CR 120.3, 510.2): a permanent that a replacement of some of that damage takes
//! off the battlefield ("If damage would be dealt to ~, sacrifice that many permanents instead") is dealt its own first.

use crate::combat::DamageTarget;
use crate::events::Event;
use crate::zones::Zone;

/// Puts each damage event to a permanent before the event of the batch that takes the permanent off the battlefield.
pub(super) fn en1_damage_before_leaving(events: &mut Vec<Event>) {
    let mut at = 0;
    while at < events.len() {
        if let Event::ZoneChanged {
            object,
            from: Zone::Battlefield,
            ..
        } = events[at]
        {
            let later = (at + 1..events.len()).find(|next| {
                matches!(
                    &events[*next],
                    Event::DamageDealt { target: DamageTarget::Object(hit), .. } if *hit == object
                )
            });
            if let Some(later) = later {
                let damage = events.remove(later);
                events.insert(at, damage);
            }
        }
        at += 1;
    }
}
