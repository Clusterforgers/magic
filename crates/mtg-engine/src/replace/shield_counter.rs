//! A permanent with a shield counter that would be dealt damage or destroyed by an effect loses a shield counter instead
//! (CR 122.1c).

use mtg_cards::trigger::ReplaceBy;
use mtg_cards::value::CounterKind;

use super::{Action, Candidate, Item, Origin, Pass, Slot, Turn, Unit, moving};
use crate::combat::DamageTarget;
use crate::events::{Event, ZoneCause};
use crate::state::GameState;
use crate::zones::Zone;

/// The kind of counter a shield counter is.
fn kind() -> CounterKind {
    CounterKind::Other("shield".to_owned())
}

/// Whether the event is a destruction or damage that a shield counter of its permanent replaces: not the death of lethal
/// damage, which no effect destroys (CR 704.5g).
pub(super) fn saved_by_shield_counter(state: &GameState, event: &Event) -> bool {
    let object = match event {
        Event::DamageDealt {
            target: DamageTarget::Object(object),
            ..
        } => *object,
        Event::ZoneChanged {
            from: Zone::Battlefield,
            cause: ZoneCause::Destroyed | ZoneCause::Buried,
            ..
        } => match moving(state, event) {
            Some((object, _, _)) => object,
            None => return false,
        },
        _ => return false,
    };
    state
        .object(object)
        .and_then(|object| object.permanent.as_ref())
        .is_some_and(|held| held.counters_of(&kind()) > 0)
}

impl Pass<'_> {
    /// The loss of a shield counter in place of what the slot holds, when it has not been applied.
    pub(super) fn shield_counter_candidate(&self, slot: &Slot, unit: &Unit) -> Option<Candidate> {
        let object = match unit {
            Unit::Move { object, .. }
            | Unit::Damage {
                target: DamageTarget::Object(object),
                ..
            } => *object,
            _ => return None,
        };
        let Item::One(event) = &slot.item else {
            return None;
        };
        if slot.applied.contains(&Origin::ShieldCounter)
            || !saved_by_shield_counter(self.state, event)
        {
            return None;
        }
        let permanent = self.state.object(object)?;
        Some(Candidate {
            origin: Origin::ShieldCounter,
            object: permanent.reference(),
            controller: crate::characteristics::controller_of_object(self.state, permanent),
            action: Action::ShieldCounter,
            is_self: false,
            turn: Turn::Any,
        })
    }

    /// The permanent loses one shield counter and what the slot at `at` holds does not happen.
    pub(super) fn spend_shield_counter(
        &mut self,
        at: usize,
        candidate: &Candidate,
        unit: &Unit,
        applied: Vec<Origin>,
    ) {
        if matches!(unit, Unit::Damage { .. }) {
            self.prevent_losing_counter(at, candidate, &kind(), unit, applied);
        } else {
            self.slots.remove(at);
            self.lose_counter(at, candidate, &kind(), applied);
        }
    }

    /// The damage at `at` is prevented and a counter is removed; damage that can't be prevented is dealt, and the counter
    /// is removed all the same (CR 615.12).
    pub(super) fn prevent_losing_counter(
        &mut self,
        at: usize,
        candidate: &Candidate,
        counter: &CounterKind,
        unit: &Unit,
        applied: Vec<Origin>,
    ) {
        if self.unpreventable(&self.slots[at], unit) {
            self.slots[at].applied.clone_from(&applied);
        } else {
            self.prevent(at, candidate, &ReplaceBy::Prevent, applied.clone());
        }
        self.lose_counter(at, candidate, counter, applied);
    }
}

#[cfg(test)]
mod tests {
    //! Goal: a permanent with shield counters loses one in place of each destruction by an effect (one that can't be regenerated too) and of the damage dealt at one time however many sources deal it, damage that can't be prevented is dealt and takes a counter all the same, and the deaths no effect causes (lethal damage, zero toughness, a sacrifice) and every move of a permanent with no counter or another counter stay as they are.
    use mtg_cards::value::CounterKind;
    use mtg_core::ids::{ObjectId, PlayerId};
    use rstest::rstest;

    use super::super::{Processed, process};
    use super::kind;
    use crate::choose::Target;
    use crate::combat::DamageTarget;
    use crate::counters::CountersChanged;
    use crate::events::{DeathCause, Event, ZoneCause};
    use crate::fixtures::{creature, state};
    use crate::fold::apply_event;
    use crate::state::GameState;
    use crate::zones::Zone;

    const ME: PlayerId = PlayerId(0);

    fn id(game: &GameState, name: &str) -> ObjectId {
        game.objects()
            .find(|o| o.card().name == name)
            .map(crate::object::GameObject::id)
            .unwrap()
    }

    /// A Bear of seat 0 with two counters of the kind, and two creatures of seat 1.
    fn game(counter: &CounterKind) -> GameState {
        let mut table = state(
            vec![Vec::new(), Vec::new()],
            vec![
                vec![creature("Bear", 2, 2)],
                vec![creature("Imp", 2, 2), creature("Elf", 2, 2)],
            ],
        );
        let on = Target::Object(table.object(id(&table, "Bear")).unwrap().reference());
        let put = Event::CountersChanged(CountersChanged {
            on,
            counter: counter.clone(),
            delta: 2,
        });
        apply_event(&mut table, &put).unwrap();
        table
    }

    fn events(game: &GameState, proposed: Vec<Event>) -> Vec<Event> {
        match process(game, proposed, &[]).unwrap() {
            Processed::Events(events) => events,
            Processed::Ask { decision, .. } => panic!("asked {decision:?}"),
        }
    }

    fn lost(game: &GameState) -> Event {
        Event::CountersChanged(CountersChanged {
            on: Target::Object(game.object(id(game, "Bear")).unwrap().reference()),
            counter: kind(),
            delta: -1,
        })
    }

    fn leaves(game: &GameState, cause: ZoneCause) -> Event {
        Event::ZoneChanged {
            object: id(game, "Bear"),
            from: Zone::Battlefield,
            to: Zone::Graveyard(ME),
            cause,
        }
    }

    fn damage(game: &GameState, from: &str, unpreventable: bool) -> Event {
        Event::DamageDealt {
            source: id(game, from),
            target: DamageTarget::Object(id(game, "Bear")),
            amount: 3,
            deathtouch: false,
            form: crate::combat::DamageForm::default(),
            toxic: 0,
            unpreventable,
        }
    }

    #[rstest]
    #[case::a_destroy_effect(ZoneCause::Destroyed)]
    #[case::one_that_cannot_be_regenerated(ZoneCause::Buried)]
    fn a_destruction_takes_a_counter_instead(#[case] cause: ZoneCause) {
        let table = game(&kind());
        let done = events(&table, vec![leaves(&table, cause)]);
        assert_eq!(done, [lost(&table)]);
    }

    #[rstest]
    #[case::a_sacrifice(kind(), ZoneCause::Sacrificed)]
    #[case::a_stun_counter(CounterKind::Other("stun".to_owned()), ZoneCause::Destroyed)]
    fn another_move_or_counter_changes_nothing(
        #[case] counter: CounterKind,
        #[case] cause: ZoneCause,
    ) {
        let table = game(&counter);
        let proposed = vec![leaves(&table, cause)];
        assert_eq!(events(&table, proposed.clone()), proposed);
    }

    #[rstest]
    #[case::lethal_damage(DeathCause::LethalDamage)]
    #[case::deathtouch(DeathCause::Deathtouch)]
    #[case::zero_toughness(DeathCause::ZeroToughness)]
    fn a_death_no_effect_causes_is_not_replaced(#[case] cause: DeathCause) {
        let table = game(&kind());
        let proposed = vec![Event::CreatureDied {
            object: id(&table, "Bear"),
            cause,
        }];
        assert_eq!(events(&table, proposed.clone()), proposed);
    }

    #[rstest]
    #[case::one_source(&["Imp"])]
    #[case::two_sources_at_once(&["Imp", "Elf"])]
    fn damage_dealt_at_one_time_is_prevented_for_one_counter(#[case] from: &[&str]) {
        let table = game(&kind());
        let done = events(
            &table,
            from.iter()
                .map(|name| damage(&table, name, false))
                .collect(),
        );
        assert_eq!(done.iter().filter(|e| **e == lost(&table)).count(), 1);
        assert!(!done.iter().any(|e| matches!(e, Event::DamageDealt { .. })));
    }

    #[test]
    fn damage_that_cannot_be_prevented_is_dealt_and_takes_a_counter() {
        let table = game(&kind());
        let hit = damage(&table, "Imp", true);
        assert_eq!(events(&table, vec![hit.clone()]), [lost(&table), hit]);
    }
}
