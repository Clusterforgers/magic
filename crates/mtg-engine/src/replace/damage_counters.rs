//! The counters damage gives (CR 120.3b, 120.3d, 120.3g): once the damage stands as it will be dealt, the poison of infect
//! and toxic and the -1/-1 counters of wither and infect are put by the controller of the damage's source as events of
//! their own, so what replaces, forbids or watches counters being put sees them.

use mtg_cards::value::CounterKind;
use mtg_core::ids::{ObjectId, PlayerId};

use super::{Item, Pass, Slot};
use crate::characteristics::{characteristics, controller_of};
use crate::choose::Target;
use crate::combat::{DamageForm, DamageTarget};
use crate::counters::CountersChanged;
use crate::events::Event;
use crate::object::GameObject;
use crate::state::GameState;
use crate::zones::Zone;

/// Takes the counters out of a damage event and returns the events that put them, the player who puts them first; none
/// for damage that gives none.
fn split(state: &GameState, event: &mut Event) -> Vec<Event> {
    let Event::DamageDealt {
        source,
        target,
        amount,
        form,
        toxic,
        ..
    } = event
    else {
        return Vec::new();
    };
    let (on, counter, count) = match *target {
        DamageTarget::Player(player) => {
            let infected = if *form == DamageForm::Infect {
                *amount
            } else {
                0
            };
            (
                Target::Player(player),
                CounterKind::Poison,
                infected.saturating_add(*toxic),
            )
        }
        DamageTarget::Object(id) => {
            let creature = form.makes_counters()
                && characteristics(state, id).is_some_and(|found| found.is_creature());
            let Some(on) = state.object(id).filter(|_| creature) else {
                return Vec::new();
            };
            (
                Target::Object(on.reference()),
                CounterKind::MinusOneMinusOne,
                *amount,
            )
        }
    };
    let (Ok(delta), Some(player)) = (i32::try_from(count), putter(state, *source)) else {
        return Vec::new();
    };
    if delta == 0 {
        return Vec::new();
    }
    if form.makes_counters()
        && !matches!(
            (*form, *target),
            (DamageForm::Wither, DamageTarget::Player(_))
        )
    {
        *form = DamageForm::CountersApart;
    }
    *toxic = 0;
    let put = Event::CountersChanged(CountersChanged { on, counter, delta });
    let kept = crate::prohibit::filter(state, vec![put]);
    if kept.is_empty() {
        return kept;
    }
    std::iter::once(Event::R115CountersPutBy { player })
        .chain(kept)
        .collect()
}

/// The controller of the source of the damage: as it is, or of the spell or ability that resolves once it has left.
fn putter(state: &GameState, source: ObjectId) -> Option<PlayerId> {
    let there = state
        .object(source)
        .filter(|object| matches!(object.zone(), Zone::Battlefield | Zone::Stack));
    let resolving = || {
        let running = state.resolving()?;
        state.object(running.object).map(GameObject::controller)
    };
    there
        .and_then(|_| controller_of(state, source))
        .or_else(resolving)
        .or_else(|| state.object(source).map(GameObject::controller))
}

/// The events with the counters of each damage event apart, for a batch no replacement effect can touch.
pub(super) fn apart(state: &GameState, events: Vec<Event>) -> Vec<Event> {
    let mut out = Vec::with_capacity(events.len());
    for mut event in events {
        let counters = split(state, &mut event);
        out.push(event);
        out.extend(counters);
    }
    out
}

impl Pass<'_> {
    /// Splits the damage at `at`, which nothing changes any more, from its counters, which come next.
    pub(super) fn split_damage(&mut self, at: usize) {
        let Item::One(event) = &mut self.slots[at].item else {
            return;
        };
        let counters = split(self.state, event);
        for (place, event) in counters.into_iter().enumerate() {
            self.slots
                .insert(at + 1 + place, Slot::new(Item::One(event)));
        }
    }

    /// Who puts the counters at `at` when they are the result of damage: the player the event before them names.
    pub(super) fn damage_putter(&self, at: usize) -> Option<PlayerId> {
        match &self.slots.get(at.checked_sub(1)?)?.item {
            Item::One(Event::R115CountersPutBy { player }) => Some(*player),
            _ => None,
        }
    }
}
