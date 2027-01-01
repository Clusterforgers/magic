//! What a resolution says it did is what the log shows happened, whatever replaced, prevented or stopped an event in
//! between (CR 614.6, 608.2h).
//!
//! The rules read stand-ins easily: what a step meant to move, who controls a permanent now. These checks ask the log
//! itself, after every event and for every card, so a new card is held to them without a play of its own:
//!
//! - a name a step gives stands for an object that exists or existed: one that stayed where it was has no later self;
//! - a step says it moved no more objects than the resolution has moved so far;
//! - what the turn remembers of a permanent is credited to who controlled it as it happened;
//! - what a rule in force forbids does not happen: no counter, sacrifice, exile or life that can't be (CR 101.2).

use std::collections::BTreeSet;

use mtg_cards::value::TallyEvent;
use mtg_core::ids::{ObjectId, PlayerId};
use mtg_engine::characteristics::controller_of;
use mtg_engine::choose::Target;
use mtg_engine::merged::Merged;
use mtg_engine::zones::Zone;
use mtg_engine::{Event, GameState};

/// The start of the name that keeps how many objects a step moved, and its end.
const KEPT: (&str, &str) = ("~let:", "~moved");

/// What happened since the resolution began, and who controlled what the next event touches.
#[derive(Debug, Default)]
pub(crate) struct Happened {
    moved: BTreeSet<(ObjectId, u32)>,
    /// Who controlled the object the event under way takes off the battlefield, and how much the turn had logged.
    before: Option<(ObjectId, PlayerId, usize)>,
}

impl Happened {
    /// Reads `state` as it is before `event`.
    pub(crate) fn before(&mut self, state: &GameState, event: &Event) -> Result<(), String> {
        self.before = None;
        if let Event::LifeGained { player, .. } = event
            && mtg_engine::rules::cant_gain_life(state, *player)
        {
            return Err(format!(
                "{player:?} can't gain life and gains some: {event:?}"
            ));
        }
        if mtg_engine::prohibit::clw_impossible(state, event) {
            return Err(format!("a rule in force forbids what happens: {event:?}"));
        }
        if let Event::StepDone { bound, .. } = event {
            let told = self.step(state, bound);
            return told.map_err(|what| format!("{what} in {event:?}"));
        }
        if let Event::LibraryShuffled { player, order } | Event::LibraryRefilled { player, order } =
            event
        {
            let library = state.zone(Zone::Library(*player));
            let arrived = order.iter().filter(|card| !library.contains(card));
            self.moved.extend(arrived.map(|card| (*card, 0)));
        }
        let (Event::ZoneChanged { object, .. } | Event::CreatureDied { object, .. }) = event else {
            return Ok(());
        };
        if let Some(live) = state.object(*object) {
            self.moved.insert((*object, live.counter()));
            // The cards of a merged permanent leave with it.
            let cards = live.merged().into_iter().flat_map(Merged::from_the_top);
            let apart = cards.map(|card| (card.id(), 0));
            self.moved.extend(apart.filter(|(card, _)| card != object));
            if live.permanent().is_some()
                && let Some(controller) = controller_of(state, *object)
            {
                self.before = Some((*object, controller, state.clw_turn_log().len()));
            }
        }
        Ok(())
    }

    /// Compares `state`, as it is after `event`, with what `event` says.
    pub(crate) fn after(&mut self, state: &GameState, event: &Event) -> Result<(), String> {
        if let Some((object, controller, logged)) = self.before.take() {
            let wrong = (state.clw_turn_log().skip(logged)).find(|(kind, by, shot)| {
                matches!(kind, TallyEvent::Died | TallyEvent::Sacrificed)
                    && shot.id == object
                    && (*by != controller || shot.controller != controller)
            });
            if let Some((kind, by, shot)) = wrong {
                return Err(format!(
                    "{kind:?} of {object:?} counts for {by:?} (snapshot {:?}), not for {controller:?} who controlled it",
                    shot.controller
                ));
            }
        }
        match event {
            Event::LibraryBottomed { cards, .. } | Event::LibraryInserted { cards, .. } => {
                self.moved.extend(cards.iter().map(|card| (*card, 0)));
            }
            Event::CardDrawn { object, .. } | Event::CardDiscarded { object, .. } => {
                if let Some(live) = state.object(*object) {
                    self.moved
                        .insert((*object, live.counter().saturating_sub(1)));
                }
            }
            Event::CardParted { card, .. } => {
                self.moved.insert((*card, 0));
            }
            Event::ResolutionBegan { .. } | Event::ResolutionEnded { .. } => {
                self.moved.clear();
            }
            _ => {}
        }
        Ok(())
    }

    /// Checks the names and numbers one step leaves behind.
    fn step(&self, state: &GameState, bound: &[(String, Vec<Target>)]) -> Result<(), String> {
        for (name, named) in bound {
            for object in named.iter().filter_map(|one| one.object()) {
                let Some(live) = state.object(object.id) else {
                    continue;
                };
                if object.counter > live.counter() {
                    return Err(format!(
                        "{name:?} names {object:?}, which never came to be: it is still {:?}",
                        live.reference()
                    ));
                }
            }
            let kept = name
                .strip_prefix(KEPT.0)
                .and_then(|rest| rest.strip_suffix(KEPT.1))
                .and_then(|rest| rest.split_once(':'));
            let Some((Ok(many), of)) = kept.map(|(many, of)| (many.parse::<usize>(), of)) else {
                continue;
            };
            let before = state
                .resolving()
                .and_then(|now| now.bindings().get(of))
                .map_or(0, Vec::len);
            if many > self.moved.len() + before {
                return Err(format!(
                    "{of:?} counts {many} objects moved, and {} moved",
                    self.moved.len()
                ));
            }
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    //! Goal: a step that names what never came to be, counts more than moved or credits a death to another than its
    //! controller is caught, and one that tells what happened is not.

    use super::*;
    use crate::cards::{forest, hybrid_bear};
    use crate::{Scenario, ready};
    use mtg_core::ids::PlayerId;
    use mtg_engine::apply_event;
    use mtg_engine::events::ZoneCause;
    use mtg_engine::object::ObjectRef;
    use rstest::rstest;

    /// A game with two creatures in play, and the creatures.
    fn game() -> (GameState, Vec<ObjectRef>) {
        let scenario =
            Scenario::new(2).battlefield(0, [ready(hybrid_bear()), ready(hybrid_bear())]);
        let engine = scenario
            .library(0, [forest()])
            .library(1, [forest()])
            .build()
            .unwrap();
        let state = engine.state().clone();
        let field = state.zone(Zone::Battlefield).iter();
        let bears = field
            .map(|id| state.object(*id).unwrap().reference())
            .collect();
        (state, bears)
    }

    /// What is found wrong with a step that says it moved `said` after the first `moved` creatures died.
    fn told(moved: usize, named: &[usize], many: usize) -> Result<(), String> {
        let (mut state, bears) = game();
        let mut happened = Happened::default();
        for bear in &bears[..moved] {
            let dies = Event::ZoneChanged {
                object: bear.id,
                from: Zone::Battlefield,
                to: Zone::Graveyard(PlayerId(0)),
                cause: ZoneCause::Destroyed,
            };
            happened.before(&state, &dies)?;
            apply_event(&mut state, &dies).unwrap();
            happened.after(&state, &dies)?;
        }
        let gone = named.iter().map(|at| {
            Target::Object(ObjectRef {
                id: bears[*at].id,
                counter: bears[*at].counter + 1,
            })
        });
        let step = Event::StepDone {
            position: Vec::new(),
            bound: vec![
                ("destroyed".to_owned(), gone.collect()),
                (format!("{}{many}:destroyed{}", KEPT.0, KEPT.1), Vec::new()),
            ],
            snapshots: Vec::new(),
            amounts: Vec::new(),
            branch: None,
        };
        happened.before(&state, &step)
    }

    #[rstest]
    #[case::both_died(2, &[0, 1], 2, true)]
    #[case::one_regenerated_and_is_named(1, &[0, 1], 1, false)]
    #[case::one_regenerated_and_is_counted(1, &[0], 2, false)]
    #[case::one_regenerated(1, &[0], 1, true)]
    #[case::none_died(0, &[], 0, true)]
    fn a_step_says_what_happened(
        #[case] moved: usize,
        #[case] named: &[usize],
        #[case] many: usize,
        #[case] right: bool,
    ) {
        assert_eq!(told(moved, named, many).is_ok(), right);
    }
}
