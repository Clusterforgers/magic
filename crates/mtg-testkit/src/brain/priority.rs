//! What the seat does with priority: the land that makes the most of its hand, then the play whose simulated outcome
//! beats passing, in the windows where acting pays.

use mtg_core::ids::ObjectId;
use mtg_engine::Engine;
use mtg_engine::decision::{Answer, DecisionKind, PriorityAction, PriorityOptions};
use mtg_engine::turn::Step;

use super::aim;
use super::knobs::{Rule, follows};
use super::seen::Seen;
use super::sim::{Horizon, Search};
use super::threat;
use crate::bot::apply_answer;

/// When the seat acts at priority, if at all.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Window {
    /// Its own main phase on an empty stack: lands, spells and abilities.
    Main,
    /// An opposing spell or ability is on top of the stack: responses.
    Response,
    /// Combat once creatures attack the seat's team or blockers are declared: tricks and removal, judged through the
    /// combat damage.
    Combat,
    /// An opponent's end step: what lasts beyond the turn.
    EndStep,
    /// Any other time: the seat passes.
    Idle,
}

/// The window the seat stands in when it has priority in `engine`.
pub fn window(seen: &Seen<'_>) -> Window {
    let turn = seen.turn();
    let ours = seen.is_active(seen.seat());
    let stack = seen.stack();
    if let Some(top) = stack.last() {
        return if seen.controller(*top).is_some_and(|p| !seen.is_teammate(p)) {
            Window::Response
        } else {
            Window::Idle
        };
    }
    match turn.step() {
        Step::Main1 | Step::Main2 if ours => Window::Main,
        Step::DeclareBlockers => Window::Combat,
        Step::DeclareAttackers if !ours => Window::Combat,
        Step::End if !ours => Window::EndStep,
        _ => Window::Idle,
    }
}

/// The plays the seat may make now, likeliest worth first (the costliest spells).
pub fn plays(seen: &Seen<'_>, options: &PriorityOptions) -> Vec<PriorityAction> {
    let mut casts: Vec<ObjectId> = options.castable.clone();
    casts.sort_by_key(|id| std::cmp::Reverse(seen.mana_value(*id)));
    let mut plays: Vec<PriorityAction> = casts.into_iter().map(PriorityAction::CastSpell).collect();
    plays.extend(
        options
            .abilities
            .iter()
            .copied()
            // A payment uses these when it needs their mana.
            .filter(|ability| !seen.payment_mana(*ability))
            .map(PriorityAction::Activate),
    );
    plays.extend(
        options
            .turnable
            .iter()
            .copied()
            .map(PriorityAction::TurnFaceUp),
    );
    plays.extend(
        options
            .unlockable
            .iter()
            .map(|door| PriorityAction::UnlockDoor(door.card, door.face)),
    );
    if options.companion {
        plays.push(PriorityAction::BringCompanion);
    }
    plays.retain(|play| {
        !super::spotlight::held_back(seen, play) && !super::satchel::holds(seen, options, play)
    });
    plays
}

/// The land to play: the one after which the seat can cast the most of its hand (by mana value), the first on a tie.
pub fn choose_land(engine: &Engine, lands: &[ObjectId]) -> Option<PriorityAction> {
    let decision = engine.decision()?;
    let seat = decision.player;
    let mut best: Option<(u32, PriorityAction)> = None;
    let mut names: Vec<String> = Vec::new();
    for land in lands {
        let name = engine
            .state()
            .object(*land)
            .map_or_default(|object| object.card().name.clone());
        if names.contains(&name) {
            continue;
        }
        names.push(name);
        let action = PriorityAction::PlayLand(*land);
        let mut sim = engine.clone();
        if apply_answer(&mut sim, decision, Answer::Priority(action.clone())).is_err() {
            continue;
        }
        let seen = Seen::new(sim.state(), seat);
        let reach = match sim.decision().map(|d| &d.kind) {
            Some(DecisionKind::Priority(after)) => after
                .castable
                .iter()
                .map(|id| 1 + 2 * seen.mana_value(*id))
                .sum(),
            _ => 0,
        };
        if best.as_ref().is_none_or(|(held, _)| reach > *held) {
            best = Some((reach, action));
        }
    }
    best.map(|(_, action)| action)
}

/// The seat's play at priority: a land in its main phase, else the play whose outcome beats passing by the knob `margin`
/// (and, outside combat, changes something that lasts beyond the turn), else a pass. `held` lists plays the seat will
/// not repeat this turn.
pub fn plan_priority(
    search: &mut Search,
    engine: &Engine,
    options: &PriorityOptions,
    held: &[PriorityAction],
) -> PriorityAction {
    let seen = Seen::new(engine.state(), search.seat());
    let window = window(&seen);
    if window == Window::Main
        && !options.playable_lands.is_empty()
        && let Some(land) = choose_land(engine, &options.playable_lands)
    {
        return land;
    }
    if window == Window::Idle {
        return PriorityAction::Pass;
    }
    let plays: Vec<PriorityAction> = plays(&seen, options)
        .into_iter()
        .filter(|play| !held.contains(play))
        .collect();
    if plays.is_empty() {
        return PriorityAction::Pass;
    }
    let combat = window == Window::Combat;
    let horizon = if combat {
        Horizon::EndOfTurn
    } else if window == Window::Main && search.settings().lookahead {
        Horizon::NextTurn
    } else {
        Horizon::Settle
    };
    let follow_ups = window == Window::Main && search.settings().sequences;
    let Judged { mut play, cut } =
        judge_plays(search, engine, &seen, window, &plays, horizon, follow_ups);
    // The clock or the count ran out before every play was judged: judge them again until the stack settles, on a short
    // clock of its own, rather than pass for want of time; a walker with nothing judged still uses its first ability.
    if cut && play == PriorityAction::Pass && window != Window::Combat {
        let mut quick = Search::new(search.seat(), search.settings().quick(), 0x51_E77E);
        let again = judge_plays(
            &mut quick,
            engine,
            &seen,
            window,
            &plays,
            Horizon::Settle,
            false,
        );
        play = again.play;
        if again.cut && play == PriorityAction::Pass && window == Window::Main {
            play = super::sim::walker_play(&seen, options);
        }
    }
    CUTS.with(|cell| {
        let (judged, cuts, rescued) = cell.get();
        cell.set((
            judged + 1,
            cuts + u64::from(cut),
            rescued + u64::from(cut && play != PriorityAction::Pass),
        ));
    });
    play
}

thread_local! {
    /// This thread's priority judgements, those the budget cut short and those of them that still found a play.
    static CUTS: std::cell::Cell<(u64, u64, u64)> = const { std::cell::Cell::new((0, 0, 0)) };
}

/// This thread's priority judgements since [`reset_cuts`]: (judged, cut short by the budget, cut but still played).
pub fn cuts() -> (u64, u64, u64) {
    CUTS.with(std::cell::Cell::get)
}

/// Clears this thread's [`cuts`].
pub fn reset_cuts() {
    CUTS.with(|cell| cell.set((0, 0, 0)));
}

/// Whether `seat` has a creature in `after` that could attack and could not in `before`: a crewed vehicle, an animated
/// land.
fn new_attacker(before: &Engine, after: &Engine, seat: mtg_core::ids::PlayerId) -> bool {
    let ready = |engine: &Engine| -> Vec<ObjectId> {
        let seen = Seen::new(engine.state(), seat);
        seen.bodies()
            .into_iter()
            .filter(|body| {
                body.controller == seat
                    && body.is_creature()
                    && !body.tapped
                    && !body.cant_attack
                    && !mtg_engine::keywords::summoning_sick(engine.state(), body.id)
            })
            .map(|body| body.id)
            .collect()
    };
    let had = ready(before);
    ready(after).iter().any(|id| !had.contains(id))
}

/// How often a play that won with luck involved is compared with the pass again.
const SECOND_ROLLS: u64 = 2;

/// The play [`judge_plays`] found, and whether it judged every play.
struct Judged {
    /// The play, a pass when none beats passing.
    play: PriorityAction,
    /// The budget ran out before every play (or the pass) was simulated.
    cut: bool,
}

/// The play among `plays` whose outcome at `horizon` beats passing by the knob `margin` (and, outside combat, changes
/// something that lasts beyond the turn), else a pass; `follow_ups` also weighs each of the best followed by a second
/// play ([`best_sequence`]).
fn judge_plays(
    search: &mut Search,
    engine: &Engine,
    seen: &Seen<'_>,
    window: Window,
    plays: &[PriorityAction],
    horizon: Horizon,
    follow_ups: bool,
) -> Judged {
    let combat = window == Window::Combat;
    let pass = Answer::Priority(PriorityAction::Pass);
    // A pass that would settle an empty stack leaves the table as it stands; played on, the last seat's would be scored
    // in the next step or turn, after other untaps and attacks than the plays beside it.
    let stands = horizon == Horizon::Settle
        && engine.state().stack().is_empty()
        && follows(Rule::PassStands);
    search.roll(0);
    let passed = if stands {
        Some(search.stands(engine))
    } else {
        search.outcome(engine, pass.clone(), horizon)
    };
    let Some(baseline) = passed else {
        return Judged {
            play: PriorityAction::Pass,
            cut: true,
        };
    };
    let mut best: Option<(f64, PriorityAction)> = None;
    // What the best play is worth beyond its outcome; none when it was judged by the end of the turn.
    let mut beyond: Option<f64> = None;
    let mut scored: Vec<(f64, PriorityAction, Engine)> = Vec::new();
    let mut complete = true;
    let before_combat = window == Window::Main && seen.turn().step() == Step::Main1;
    // The pass played through the combat, once a play needs it ([`new_attacker`]).
    let mut pass_through: Option<super::sim::Outcome> = None;
    for play in plays {
        if !search.can_simulate() {
            complete = false;
            break;
        }
        let Some((mut outcome, after)) =
            search.played(engine, Answer::Priority(play.clone()), horizon)
        else {
            continue;
        };
        let attacks_only = !combat && outcome.lasting == baseline.lasting;
        if attacks_only {
            // A crew or an animation lasts only the turn, but the attacker it makes can deal damage that lasts: such a
            // play before combat is judged by the end of the turn, against the pass played as far.
            if !(before_combat && new_attacker(engine, &after, search.seat())) {
                continue;
            }
            let Some(gain) = attacks_gain(search, engine, play, &mut pass_through, &mut complete)
            else {
                continue;
            };
            outcome.score = baseline.score + gain;
        }
        let knobs = super::knobs::knobs();
        let ramp = if window == Window::Main && count(baseline.sources) < knobs.ramp_until {
            knobs.ramp * count(outcome.sources.saturating_sub(baseline.sources))
        } else {
            0.0
        };
        let score = outcome.score + ramp
            - hold_cost(search.settings().careful, seen, window, play)
            - aim::misaim_cost(seen, play);
        if follow_ups {
            scored.push((score, play.clone(), after));
        }
        // At an opponent's end step an ability spends mana and untapped permanents that untap before they could be
        // used again, so one that loses nothing is worth its card selection.
        let free = window == Window::EndStep && matches!(play, PriorityAction::Activate(_));
        let wins = if free {
            score >= baseline.score
        } else {
            score > baseline.score + knobs.margin
        };
        if wins && best.as_ref().is_none_or(|(held, _)| score > *held) {
            best = Some((score, play.clone()));
            beyond = (!attacks_only).then_some(score - outcome.score);
        }
    }
    // A play that won with the dice in the game has to win over more rolls than one.
    if !follow_ups
        && follows(Rule::SameLuck)
        && search.roll(0)
        && let (Some((score, play)), Some(beyond)) = (&best, beyond)
    {
        let free = window == Window::EndStep && matches!(play, PriorityAction::Activate(_));
        let stood = stands.then_some(baseline);
        let first = score - baseline.score;
        let gain = first_and_more_rolls(search, engine, play, horizon, stood, (first, beyond));
        let margin = if free {
            0.0
        } else {
            super::knobs::knobs().margin
        };
        if gain < margin {
            best = None;
        }
    }
    if follow_ups {
        best = best_sequence(
            search,
            scored,
            baseline.score + super::knobs::knobs().margin,
        )
        .or(best);
    }
    Judged {
        play: best.map_or(PriorityAction::Pass, |(_, play)| play),
        cut: !complete,
    }
}

/// What `play` gains over the pass on average over its first roll of the dice and [`SECOND_ROLLS`] more: `first` is
/// that first gain with what the play is worth beyond its outcome, `stood` the pass when no simulation has to find it.
fn first_and_more_rolls(
    search: &mut Search,
    engine: &Engine,
    play: &PriorityAction,
    horizon: Horizon,
    stood: Option<super::sim::Outcome>,
    first: (f64, f64),
) -> f64 {
    let (mut gain, beyond) = first;
    let mut rolls = 1.0;
    for roll in 1..=SECOND_ROLLS {
        search.roll(roll);
        let passed = stood
            .or_else(|| search.outcome(engine, Answer::Priority(PriorityAction::Pass), horizon));
        let played = search.outcome(engine, Answer::Priority(play.clone()), horizon);
        if let (Some(passed), Some(played)) = (passed, played) {
            gain += played.score + beyond - passed.score;
            rolls += 1.0;
        }
    }
    search.roll(0);
    gain / rolls
}

/// What a play that lasts no longer than the turn is worth by the end of it, against `through`, the pass played as far
/// (found once, when first asked for): its gain, or `None` when it changes nothing by then either. `complete` turns
/// false when the budget ends first.
fn attacks_gain(
    search: &mut Search,
    engine: &Engine,
    play: &PriorityAction,
    through: &mut Option<super::sim::Outcome>,
    complete: &mut bool,
) -> Option<f64> {
    if through.is_none() {
        *through = search.outcome(
            engine,
            Answer::Priority(PriorityAction::Pass),
            Horizon::EndOfTurn,
        );
    }
    let passed = *through;
    let attacked = passed
        .and_then(|_| search.outcome(engine, Answer::Priority(play.clone()), Horizon::EndOfTurn));
    let (Some(passed), Some(attacked)) = (passed, attacked) else {
        *complete &= search.can_simulate();
        return None;
    };
    (attacked.lasting != passed.lasting).then_some(attacked.score - passed.score)
}

/// The knob `ramp` per mana source `play` adds in the main phase while the seat has fewer than the knob `ramp_until`
/// (simulated until the stack settles): what the policy knows about developing mana first, for the tree search's root
/// answers. 0 outside the main phase or when nothing can be simulated.
pub fn ramp_bonus(
    search: &mut Search,
    engine: &Engine,
    window: Window,
    play: &PriorityAction,
) -> f64 {
    let knobs = super::knobs::knobs();
    if window != Window::Main || !matches!(play, PriorityAction::CastSpell(_)) {
        return 0.0;
    }
    let pass = Answer::Priority(PriorityAction::Pass);
    let Some(before) = search.outcome(engine, pass, Horizon::Settle) else {
        return 0.0;
    };
    if count(before.sources) >= knobs.ramp_until {
        return 0.0;
    }
    search
        .outcome(engine, Answer::Priority(play.clone()), Horizon::Settle)
        .map_or(0.0, |after| {
            knobs.ramp * count(after.sources.saturating_sub(before.sources))
        })
}

/// The share of held interaction's worth that tapping below it loses: a counterspell only works in reply, so all of
/// it; removal and tricks can still be cast on the seat's own turn, so a quarter.
fn reactive(share: f64) -> f64 {
    let knobs = super::knobs::knobs();
    if (share - knobs.counter).abs() < f64::EPSILON {
        share
    } else {
        share * knobs.reactive
    }
}

/// The cards in hand from which the seat spends its mana rather than keep it up: past the maximum hand size it would
/// discard.
const CROWDED_HAND: usize = 8;

/// What `play` must gain beyond the margin in `window` when the seat plays carefully: a main-phase play that leaves
/// too little mana for the instant-speed interaction the seat holds pays for that interaction's worth
/// ([`threat::hold_value`]); a flash permanent or other instant in the main phase waits for the opponents' turn.
/// Interaction cast at any time already pays its worth in the evaluation ([`threat::held_interaction`]).
pub fn hold_cost(careful: bool, seen: &Seen<'_>, window: Window, play: &PriorityAction) -> f64 {
    if !careful || window != Window::Main {
        return 0.0;
    }
    let PriorityAction::CastSpell(id) = play else {
        return 0.0;
    };
    let Some(card) = seen.card(*id) else {
        return 0.0;
    };
    let traits = threat::traits(card);
    let opponents = !seen.opponents().is_empty();
    let mut cost = 0.0;
    if opponents && traits.fast {
        cost += if traits.permanent {
            super::knobs::knobs().flash_wait
        } else {
            super::knobs::knobs().instant_wait
        };
    }
    let bodies = seen.bodies();
    let open = threat::open_mana(seen, &bodies);
    let after = open.saturating_sub(seen.mana_value(*id));
    let held = threat::fast_interaction(seen, Some(*id));
    let lost: f64 = held
        .iter()
        .filter(|(cost, _)| *cost <= open && *cost > after)
        .map(|(_, share)| reactive(*share))
        .fold(0.0, f64::max);
    // A hand that would go past its maximum size at the end of the turn spends rather than discards.
    let crowded = seen.own_hand().len() >= CROWDED_HAND;
    if lost > 0.0 && opponents && !crowded {
        cost += super::knobs::knobs().tap_out * lost * threat::hold_value(seen);
    }
    cost
}

/// How many of the best plays a lookahead tries a second play after.
const SEQUENCES: usize = 3;

/// The first play of the best two-play sequence among the [`SEQUENCES`] best of `scored` (each with its score and the
/// game after it): each is worth the best of itself and itself followed by any play the seat can make next, so mana is
/// spent on the pair that uses it best. `None` when no sequence beats `bar`.
fn best_sequence(
    search: &mut Search,
    mut scored: Vec<(f64, PriorityAction, Engine)>,
    bar: f64,
) -> Option<(f64, PriorityAction)> {
    scored.sort_by(|a, b| b.0.total_cmp(&a.0));
    let mut best: Option<(f64, PriorityAction)> = None;
    for (score, play, after) in scored.into_iter().take(SEQUENCES) {
        let mut worth = score;
        if let Some(DecisionKind::Priority(next)) = after.decision().map(|d| &d.kind)
            && after.decision().is_some_and(|d| d.player == search.seat())
        {
            let seen = Seen::new(after.state(), search.seat());
            for second in plays(&seen, next) {
                if !search.can_simulate() {
                    break;
                }
                let cost = aim::misaim_cost(&seen, &second);
                if let Some(outcome) =
                    search.outcome(&after, Answer::Priority(second), Horizon::Settle)
                {
                    worth = worth.max(outcome.score - cost);
                }
            }
        }
        if worth > bar && best.as_ref().is_none_or(|(held, _)| worth > *held) {
            best = Some((worth, play));
        }
    }
    best
}

/// A small count as a float.
fn count(n: usize) -> f64 {
    f64::from(u32::try_from(n).unwrap_or(u32::MAX))
}
