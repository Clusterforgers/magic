//! Idle stops: what "Skip stops with nothing new to do" ([`AutoChoices::skip_idle`](mtg_protocol::AutoChoices::skip_idle))
//! passes for.
//!
//! A lasting stop asks whether the seat can act or not, so most of the stops at which a player can only go on come from one:
//! a new account has one at its own second main phase. With the choice on,
//! - the seat's own second main phase with an empty stack is passed for at once while nothing has happened since its first
//!   ([`Quiet`]) and nobody had an attack to choose: every play there was there before the seat passed, and whoever could
//!   attack may have kept a play for after the attack, so they are asked;
//! - a lasting stop, and that second main phase otherwise, asks a seat that can act, and one that cannot waits out the
//!   dwell ([`crate::dwell`]) that hides an empty hand everywhere else;
//! - "End turn" passes the seat's second main phase, which a lasting stop there would interrupt.
//!
//! The pass at once follows from what every player sees: the events since the first main phase. So the pace tells nobody
//! whether the seat could have acted. A stop for one turn, Full Control and clauses to carry out by hand ask as ever.

use mtg_core::ids::PlayerId;
use mtg_engine::events::NothingToDo;
use mtg_engine::turn::Step;
use mtg_engine::{Decision, DecisionKind, Event};

use crate::windows::{Verdict, Window};

/// Whether anything has happened since the first main phase of the turn ended.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub(crate) struct Quiet(bool);

/// Who is asked by `decision` how to attack.
pub(crate) fn asked_to_attack(decision: Option<&Decision>) -> Option<PlayerId> {
    decision
        .filter(|one| matches!(one.kind, DecisionKind::DeclareAttackers(_)))
        .map(|one| one.player)
}

impl Quiet {
    /// Whether nothing has happened since the first main phase ended; false before it has.
    pub(crate) fn holds(self) -> bool {
        self.0
    }

    /// Follows `events`, which began in `step`; `chosen` says they answer a player who was asked how to attack.
    ///
    /// Only what moves the turn along and changes nothing keeps it quiet; any other event, and one this list does not
    /// know, ends it.
    pub(crate) fn follow(&mut self, mut step: Step, chosen: bool, events: &[Event]) {
        for event in events {
            self.0 = match event {
                Event::StepBegan { step: next } => {
                    let left = std::mem::replace(&mut step, *next);
                    self.0 || (left == Step::Main1 && *next != Step::Main1)
                }
                Event::AttackersDeclared { attackers, .. }
                | Event::AttackersChosen { attackers, .. } => {
                    self.0 && !chosen && attackers.is_empty()
                }
                Event::NothingToDo {
                    kind: NothingToDo::Attack,
                    ..
                }
                | Event::PriorityGranted { .. }
                | Event::PriorityPassed { .. }
                | Event::ManaPoolEmptied { .. }
                | Event::CombatEnded => self.0,
                _ => false,
            };
        }
    }
}

/// What the table does at a window of a seat with the choice on, out of Full Control and with no stop that asks as ever,
/// where the usual rules say `judged`.
///
/// `quiet` is [`Quiet::holds`], `idle` that the seat holds a lasting stop here and cannot act, and `yielding` that its
/// yield passes here.
pub(crate) fn judge(
    judged: Verdict,
    window: Window,
    quiet: bool,
    idle: bool,
    yielding: bool,
) -> Verdict {
    if is_second_main(window) {
        return match judged {
            _ if quiet => Verdict::Pass,
            Verdict::Pass if !yielding => Verdict::Dwell,
            other => other,
        };
    }
    if idle {
        return Verdict::Dwell;
    }
    judged
}

/// Whether `window` is the second main phase of the seat's own turn with an empty stack; a Spirit's is as it was.
pub(crate) fn is_second_main(window: Window) -> bool {
    window.is_open_main() && window.step == Step::Main2 && window.haunt.is_none()
}

#[cfg(test)]
mod tests {
    //! Goal: after the first main phase a turn stays quiet through every event that only moves it along and through a combat in which nobody had an attack to choose, and any other event ends that; a quiet second main phase is passed for whatever the seat could do; a lasting stop elsewhere asks a seat that can act and hides one that cannot; and a yield, a stack or another seat's turn is judged as it was.
    use super::*;
    use mtg_core::ids::ObjectId;
    use mtg_engine::combat::AttackTarget;
    use rstest::rstest;

    const ME: PlayerId = PlayerId(0);
    const FOE: PlayerId = PlayerId(1);

    fn began(step: Step) -> Event {
        Event::StepBegan { step }
    }

    fn attack(creatures: &[u64]) -> Event {
        Event::AttackersDeclared {
            player: ME,
            attackers: creatures
                .iter()
                .map(|n| (ObjectId(*n), AttackTarget::Player(FOE)))
                .collect(),
        }
    }

    fn no_attacker() -> Event {
        Event::NothingToDo {
            player: ME,
            kind: NothingToDo::Attack,
        }
    }

    fn no_blocker() -> Event {
        Event::NothingToDo {
            player: FOE,
            kind: NothingToDo::Block,
        }
    }

    fn drew_nothing() -> Event {
        Event::DrewFromEmptyLibrary { player: ME }
    }

    /// The way from the first main phase to the second in one batch, with `between` in the combat.
    #[rstest]
    #[case::nobody_can_attack(vec![no_attacker(), attack(&[])], false, true)]
    #[case::passes_alone(vec![Event::PriorityGranted { player: FOE }, Event::PriorityPassed { player: FOE }], false, true)]
    #[case::an_attack(vec![attack(&[7])], true, false)]
    #[case::an_attack_held_back(vec![attack(&[])], true, false)]
    #[case::a_block_to_think_of(vec![no_attacker(), no_blocker()], false, false)]
    #[case::any_other_event(vec![drew_nothing()], false, false)]
    fn a_turn_is_quiet_while_events_only_move_it_along(
        #[case] between: Vec<Event>,
        #[case] chosen: bool,
        #[case] quiet: bool,
    ) {
        let mut all = vec![
            Event::PriorityPassed { player: ME },
            began(Step::BeginCombat),
        ];
        all.extend(between);
        all.extend([Event::CombatEnded, began(Step::Main2)]);
        let mut whole = Quiet::default();
        whole.follow(Step::Main1, chosen, &all);
        assert_eq!(whole.holds(), quiet);
        // The same in batches of one event, each of which answers the question or none.
        let mut parts = Quiet::default();
        let mut step = Step::Main1;
        for event in &all {
            let declares = matches!(event, Event::AttackersDeclared { .. });
            parts.follow(step, chosen && declares, std::slice::from_ref(event));
            if let Event::StepBegan { step: next } = event {
                step = *next;
            }
        }
        assert_eq!(parts, whole);
    }

    #[test]
    fn what_happened_in_the_first_main_phase_does_not_count_and_only_leaving_it_starts_the_count() {
        for (from, to, quiet) in [
            (Step::Main1, Step::BeginCombat, true),
            (Step::Main1, Step::End, true),
            (Step::Main1, Step::Main1, false),
            (Step::BeginCombat, Step::DeclareAttackers, false),
            (Step::Upkeep, Step::Draw, false),
        ] {
            let mut follows = Quiet::default();
            follows.follow(from, false, &[drew_nothing(), began(to)]);
            assert_eq!(follows.holds(), quiet, "{from:?} to {to:?}");
        }
    }

    fn window(step: Step, own_turn: bool, stack: bool) -> Window {
        Window {
            step,
            own_turn,
            stack,
            others_object: false,
            haunt: None,
        }
    }

    const VERDICTS: [Verdict; 3] = [Verdict::Ask, Verdict::Pass, Verdict::Dwell];

    #[rstest]
    fn a_quiet_second_main_phase_is_passed_for_whatever_the_seat_could_do(
        #[values(false, true)] lasting: bool,
        #[values(false, true)] yielding: bool,
        #[values(false, true)] can_act: bool,
    ) {
        for judged in VERDICTS {
            let here = window(Step::Main2, true, false);
            let said = judge(judged, here, true, lasting && !can_act, yielding);
            assert_eq!(said, Verdict::Pass);
        }
    }

    /// Where something happened, a seat that is not asked waits out the dwell, but for one that asked to be passed for.
    #[rstest]
    #[case(Verdict::Ask, false, Verdict::Ask)]
    #[case(Verdict::Pass, false, Verdict::Dwell)]
    #[case(Verdict::Pass, true, Verdict::Pass)]
    #[case(Verdict::Dwell, false, Verdict::Dwell)]
    fn a_second_main_phase_after_something_happened_hides_who_cannot_act(
        #[case] judged: Verdict,
        #[case] yielding: bool,
        #[case] expected: Verdict,
    ) {
        for (lasting, can_act) in [(false, false), (false, true), (true, false), (true, true)] {
            let here = window(Step::Main2, true, false);
            assert_eq!(
                judge(judged, here, false, lasting && !can_act, yielding),
                expected
            );
        }
    }

    #[rstest]
    fn elsewhere_only_a_lasting_stop_of_a_seat_that_cannot_act_changes(
        #[values(
            Step::Upkeep,
            Step::Main1,
            Step::DeclareAttackers,
            Step::Main2,
            Step::End
        )]
        step: Step,
        #[values(false, true)] own_turn: bool,
        #[values(false, true)] stack: bool,
        #[values(false, true)] quiet: bool,
        #[values(false, true)] yielding: bool,
    ) {
        let here = window(step, own_turn, stack);
        if is_second_main(here) {
            return;
        }
        for judged in VERDICTS {
            for (lasting, can_act) in [(false, false), (false, true), (true, true)] {
                assert_eq!(
                    judge(judged, here, quiet, lasting && !can_act, yielding),
                    judged
                );
            }
            assert_eq!(judge(judged, here, quiet, true, yielding), Verdict::Dwell);
        }
    }
}
