//! Turn-based actions and step transitions (CR 500-514).

use mtg_cards::spend::ManaLasts;

use mtg_core::ids::{ObjectId, PlayerId};
use mtg_core::mana::ManaType;

use crate::answers::Outcome;
use crate::characteristics::controller_of;
use crate::choose::{CardsChoice, CardsOptions, check_cards};
use crate::combat::{attack_options, block_options, defending_players};
use crate::damage::{DamagePass, damage_events, first_strike_step_needed, pending_assignment};
use crate::decision::{Decision, DecisionKind, DiscardOptions};
use crate::effects::ends_with_turn;
use crate::error::EngineError;
use crate::events::{Event, NothingToDo};
use crate::flow::Progress;
use crate::object::{GameObject, PermanentState};
use crate::player::Player;
use crate::priority::all_passed;
use crate::rules::{cant_draw, ce7_draws_during, max_hand_size, skips_draw_step, untap_during};
use crate::stack::resolve_top;
use crate::state::{GameResult, GameState};
use crate::turn::{ExtraTurn, Step};
use crate::zones::Zone;

/// The next batch of events or decision for the current step.
///
/// A turn whose active player has left the game goes on without one (CR 800.4): the turn-based actions that
/// belong to the active player (untap, draw, attack, discard down) are skipped and every step that grants
/// priority starts with the next player in turn order.
pub(crate) fn next(state: &GameState) -> Progress {
    if state.priority().is_some() {
        priority_round(state)
    } else {
        begin_step(state, state.turn().step())
    }
}

/// Whether abilities wait for the stack in a step whose turn-based actions are not all taken: the draw, the lore counters
/// of a precombat main phase, the blocks of every defending player (CR 509.1, 509.2) and those of the cleanup step.
/// Nobody has had priority in it yet.
pub(crate) fn acts_before_triggers(state: &GameState) -> bool {
    state.priority().is_none()
        && !state.pending_triggers().is_empty()
        && match state.turn().step() {
            Step::Draw | Step::Main1 => true,
            Step::DeclareBlockers => {
                let declared = state.combat().blockers_declared();
                (defending_players(state).iter()).any(|player| !declared.contains(player))
            }
            Step::Cleanup => cleanup_actions(state).is_some(),
            _ => false,
        }
}

fn grant(state: &GameState) -> Event {
    Event::PriorityGranted {
        player: state.active_or_next(),
    }
}

fn begin_step(state: &GameState, step: Step) -> Progress {
    let active = state.active_player();
    match step {
        Step::Untap => untap_step(state),
        Step::Draw => {
            // A Two-Headed Giant team counts as one player for the first draw (CR 103.8b); a game of more than two players
            // under shared team turns skips no draw (CR 103.8c).
            let sides = state
                .teams()
                .filter(|_| state.shares_life())
                .map_or(state.players().len(), |teams| {
                    usize::try_from(teams.count()).unwrap_or(usize::MAX)
                });
            let skipped = state.turn().number() == 1 && state.ruleset().skips_first_draw(sides);
            let mut events = Vec::new();
            if active.is_some() && !skipped {
                // Each player whose turn it is draws (CR 805.3).
                for player in state.active_players() {
                    events.extend(draw(state, player, state.ruleset().draw_step_cards()));
                }
                // "You draw a card during each opponent's draw step" comes after that player's own draw.
                if let Some(active) = active {
                    events.extend(ce7_more_draws(state, active, &events));
                }
            }
            events.push(grant(state));
            Progress::Events(events)
        }
        Step::DeclareAttackers => declare_attackers(state),
        Step::DeclareBlockers => declare_blockers(state),
        Step::FirstStrikeDamage => combat_damage(state, DamagePass::FirstStrike),
        Step::CombatDamage => combat_damage(state, DamagePass::Regular),
        Step::Cleanup => cleanup(state),
        Step::End => {
            // The active player may reassemble a Contraption first; its answer begins the step again.
            if let Some(decision) = crate::p170b_contraptions::reassembly_question(state) {
                return Progress::Decide(decision);
            }
            Progress::Events(vec![grant(state)])
        }
        // The Sagas of each active player get a lore counter as the precombat main phase begins (CR 714.3b), then
        // each rolls to visit their Attractions (CR 505.5); rad counters mill through the stack (`w7b_rad`).
        // A roll to visit that asks pauses the step after the counters and asks its questions one by one.
        Step::Main1 => {
            use crate::un33_attractions::Visit;
            // The crank asks once the marker moved; its answer grants priority, and so does a crank left with nothing
            // to choose.
            if let Some(player) = state.p170b.cranking {
                if let Some(decision) = crate::p170b_contraptions::crank_question(state) {
                    return Progress::Decide(decision);
                }
                let mut events = vec![Event::P170bCranked {
                    player,
                    sprocket: state.sprocket_marker(player).unwrap_or(1),
                    contraptions: Vec::new(),
                }];
                events.extend(crate::p170b_contraptions::grant_after(state));
                return Progress::Events(events);
            }
            let mut events = Vec::new();
            // Each player of a team that shares its turn rolls and cranks in turn, so the step comes back here.
            if !crate::un33_attractions::under_way(state)
                && !crate::p170b_contraptions::under_way(state)
            {
                events.extend(crate::saga::precombat_counters(state));
            }
            match crate::un33_attractions::precombat(state) {
                Visit::Rolled(rolled) => events.extend(rolled),
                Visit::Next(rolled) => {
                    events.extend(rolled);
                    return Progress::Events(events);
                }
                Visit::Asks(player, asked) => {
                    if let Some(decision) = *asked {
                        return Progress::Decide(decision);
                    }
                    events.push(Event::R706VisitAsks { player });
                    return Progress::Events(events);
                }
            }
            // Then the sprocket marker moves while the player controls a Contraption, and a crank asks after it.
            if let Some(moved) = crate::p170b_contraptions::precombat(state) {
                let goes_on = crate::p170b_contraptions::goes_on(state, &moved);
                events.push(moved);
                if goes_on {
                    return Progress::Events(events);
                }
            }
            events.push(grant(state));
            Progress::Events(events)
        }
        Step::Upkeep | Step::BeginCombat | Step::EndCombat | Step::Main2 => {
            Progress::Events(vec![grant(state)])
        }
    }
}

/// The untap step: phasing, then the active player determines which permanents untap and they untap together (CR 502).
/// A permanent that may stay tapped is asked about whatever the hand: one question lists every such tapped permanent that
/// would untap, and the answer is the ones that stay tapped (CR 502.3); no such permanent, no question. While an untap
/// limit would hold back a permanent, the question lists those permanents too and the answer is the ones that untap
/// (`rmt4_untap_limit`).
fn untap_step(state: &GameState) -> Progress {
    if let Some(question) = crate::r112_untap_type::r112_question(state, &state.active_players()) {
        return Progress::Decide(question);
    }
    let (events, asked) = untap_events(state, &[]);
    match (state.active_player(), asked.from.first()) {
        (Some(player), Some(&source)) => Progress::Decide(Decision {
            player,
            kind: DecisionKind::ChooseCards(CardsOptions {
                one_per_name: false,
                source,
                max: u32::try_from(asked.from.len()).unwrap_or(u32::MAX),
                from: asked.from,
                min: 0,
                text: if asked.untap {
                    "Choose the permanents to untap; the untap limits keep the first ones they allow.".to_owned()
                } else {
                    "Choose the permanents to keep tapped.".to_owned()
                },
                can_cancel: false,
                total: None,
                groups: Vec::new(),
                kinds: Vec::new(),
                targeted: Box::default(),
            }),
        }),
        _ => Progress::Events(events),
    }
}

/// The question of the untap step: the permanents it lists, and whether the answer names those that untap (an untap
/// limit holds some back) rather than those kept tapped.
pub(crate) struct UntapQuestion {
    /// The permanents listed.
    pub(crate) from: Vec<ObjectId>,
    /// Whether the answer is the permanents that untap.
    pub(crate) untap: bool,
    /// The game once the phasing of the step is done, when anything phases.
    phased: Option<Box<GameState>>,
}

/// The events of the untap step with the permanents `kept` staying tapped, and the question the step asks.
pub(crate) fn untap_events(state: &GameState, kept: &[ObjectId]) -> (Vec<Event>, UntapQuestion) {
    let active = state.active_player();
    // Every player whose turn it is untaps (CR 805.3); the question of the step is the active player's.
    let actives = if active.is_some() {
        state.active_players()
    } else {
        Vec::new()
    };
    // Phasing comes first (CR 502.1): what phases in untaps with the rest, unless what came in with it holds it down.
    let leaving: Vec<Event> = actives
        .iter()
        .flat_map(|player| crate::phasing::w7e_keyword_out_events(state, *player))
        .collect();
    // What phased out under a player who left phases in where that player's next turn would have begun (CR 702.26n).
    let mut events: Vec<Event> = actives
        .iter()
        .chain(&state.turn.departed_now())
        .flat_map(|player| crate::phasing::in_events(state, *player))
        .collect();
    events.splice(0..0, leaving);
    // Which permanents untap is determined once that is done (CR 502.3); most turns nothing phases.
    let phased = (!events.is_empty())
        .then(|| phasing_done(state, &events))
        .flatten();
    let then = phased.as_ref().unwrap_or(state);
    // Stone Sleep flips first; a lost flip holds the player's big creatures down.
    let (flips, asleep) = crate::rule_flips::stone_sleep(state, &actives);
    events.splice(0..0, flips);
    let during: Vec<ObjectId> = actives
        .iter()
        .flat_map(|player| untap_during(then, *player))
        .collect();
    let untapping: Vec<ObjectId> = then
        .zone(Zone::Battlefield)
        .iter()
        .filter(|id| {
            active.is_some()
                && !asleep.contains(*id)
                && (controller_of(then, **id).is_some_and(|c| actives.contains(&c))
                    || during.contains(*id))
                // It is held during its controller's untap step and not during another player's (the Seedborn Muse and
                // Prophet of Kruphix rulings).
                && !(controller_of(then, **id).is_some_and(|c| actives.contains(&c))
                    && crate::characteristics::doesnt_untap(then, **id))
                && crate::r112_untap_type::r112_allows(then, **id, &actives)
                && then
                    .object(**id)
                    .and_then(GameObject::permanent)
                    .is_some_and(PermanentState::tapped)
        })
        .copied()
        .collect();
    let optional: Vec<ObjectId> = untapping
        .iter()
        .copied()
        .filter(|id| {
            controller_of(then, *id) == active && crate::combat_quirks::may_stay_tapped(then, *id)
        })
        .collect();
    events.extend(
        untapping
            .iter()
            .filter(|id| !kept.contains(id))
            .filter_map(|id| then.object(*id))
            .flat_map(|object| crate::r6013_winds::r6013_untap_events(then, object, active)),
    );
    // What a permanent waits out ends with this step, whether it phases out in it or in (CR 611.2b, 702.26f).
    let mut spent = crate::c7_untap::c7_untap_spent(state, &actives);
    for event in phased
        .iter()
        .flat_map(|then| crate::c7_untap::c7_untap_spent(then, &actives))
    {
        if !spent.contains(&event) {
            spent.push(event);
        }
    }
    events.extend(spent);
    events.extend(leave_step(state));
    let held = active.map_or_else(Vec::new, |active| {
        crate::rmt4_untap_limit::held_back(then, active, &untapping)
    });
    let question = if held.is_empty() {
        UntapQuestion {
            from: optional,
            untap: false,
            phased: phased.map(Box::new),
        }
    } else {
        let mut from = optional;
        for id in held {
            if !from.contains(&id) {
                from.push(id);
            }
        }
        UntapQuestion {
            from,
            untap: true,
            phased: phased.map(Box::new),
        }
    };
    (events, question)
}

/// How many of the `events` of an untap step come up to the end of its phasing, which is done before what untaps untaps, so
/// that what phased in replaces an untapping (CR 502.1, 502.3); 0 when nothing phases.
pub(crate) fn until_phased(state: &GameState, events: &[Event]) -> usize {
    if state.turn().step() != Step::Untap {
        return 0;
    }
    let phases = |event: &Event| {
        matches!(
            event,
            Event::PermanentPhasedIn { .. } | Event::PermanentPhasedOut { .. }
        )
    };
    events.iter().rposition(phases).map_or(0, |at| at + 1)
}

/// `state` once the phasing `events` of the untap step are done, or `None` when one of them does not apply.
fn phasing_done(state: &GameState, events: &[Event]) -> Option<GameState> {
    let mut then = state.clone();
    events
        .iter()
        .all(|event| crate::fold::apply_event(&mut then, event).is_ok())
        .then_some(then)
}

/// The answer to the question of the untap step: the permanents chosen stay tapped and the others untap.
pub(crate) fn untap_answer(
    state: &GameState,
    options: &CardsOptions,
    choice: &CardsChoice,
) -> Result<Outcome, EngineError> {
    check_cards(options, &choice.0)?;
    let asked = untap_events(state, &[]).1;
    // What may untap is determined with what phased in (CR 502.1, 502.3).
    let then = asked.phased.as_deref().unwrap_or(state);
    let kept = match state.active_player() {
        Some(active) if asked.untap => {
            // A limit keeps permanents tapped past its number alone: those listed after the ones chosen untap while there
            // is room, but for one that may stay tapped by itself (CR 502.3).
            let must = asked.from.iter().filter(|id| {
                !crate::combat_quirks::may_stay_tapped(then, **id)
                    || controller_of(then, **id) != Some(active)
            });
            let wanted: Vec<ObjectId> = choice.0.iter().chain(must).copied().collect();
            let untapping = crate::rmt4_untap_limit::allowed(then, active, &wanted);
            asked
                .from
                .into_iter()
                .filter(|id| !untapping.contains(id))
                .collect()
        }
        _ => choice.0.clone(),
    };
    Ok(Outcome::Events(untap_events(state, &kept).0))
}

/// Whether a choice of cards outside any resolution is the question of the untap step.
pub(crate) fn asks_untap(state: &GameState) -> bool {
    state.turn().step() == Step::Untap
}

/// Events for `player` drawing `count` cards, or failing to on an empty library. A player who can't draw cards neither
/// draws nor fails to.
pub(crate) fn draw(state: &GameState, player: PlayerId, count: usize) -> Vec<Event> {
    if cant_draw(state, player) {
        return Vec::new();
    }
    // "Draw that many plus one instead" replaces the instruction before the draws (Quantum Riddler).
    let count = crate::replace::r6700_draws::r6700_draw_count(state, player, count);
    draw_exact(state, player, count)
}

/// The draws of exactly `count` cards by `player`, after any replacement of the whole instruction: the cards from the
/// top (or the bottom, by a rule) of the library, a draw from an empty library logged as such.
pub(crate) fn draw_exact(state: &GameState, player: PlayerId, count: usize) -> Vec<Event> {
    if cant_draw(state, player) {
        return Vec::new();
    }
    // "Can't draw more than one card each turn": the draws past the limit don't happen. Where a replacement may take
    // the place of a draw, the replacement step counts them.
    let count = match crate::rules::ep24_draws_left(state, player) {
        Some(left) if left == 0 || !state.possible.replacements => count.min(left),
        _ => count,
    };
    let library = state.zone(Zone::Library(player));
    let bottom = crate::rules::draws_from_bottom(state, player);
    (0..count)
        .map(|i| {
            match if bottom {
                library.get(i)
            } else {
                library.iter().rev().nth(i)
            } {
                Some(object) => Event::CardDrawn {
                    player,
                    object: *object,
                },
                None => Event::DrewFromEmptyLibrary { player },
            }
        })
        .collect()
}

/// The draws other players make during the draw step of `active`, after those already `drawn`.
fn ce7_more_draws(state: &GameState, active: PlayerId, drawn: &[Event]) -> Vec<Event> {
    let mut more: Vec<Event> = Vec::new();
    let mut before: Vec<PlayerId> = Vec::new();
    for player in ce7_draws_during(state, active) {
        // The cards below those this player draws in the same step.
        let nth = before.iter().filter(|earlier| **earlier == player).count()
            + drawn
                .iter()
                .filter(
                    |event| matches!(event, Event::CardDrawn { player: who, .. } if *who == player),
                )
                .count();
        more.extend(draw(state, player, nth + 1).into_iter().skip(nth));
        before.push(player);
    }
    more
}

fn declare_attackers(state: &GameState) -> Progress {
    let seat = state.turn().active();
    if !state.combat().attackers_declared() {
        // Nobody declares attackers in a turn without an active player.
        let Some(active) = state.active_player() else {
            return Progress::Events(vec![Event::AttackersDeclared {
                player: seat,
                attackers: Vec::new(),
            }]);
        };
        if crate::party_attacks::splits(state)
            && let Some(question) = crate::party_attacks::next_question(state)
        {
            // A player with no creature to attack with chooses nothing without being asked.
            if let DecisionKind::DeclareAttackers(options) = &question.kind
                && options.attackers.is_empty()
                && let Ok(crate::answers::Outcome::Events(events)) = crate::party_attacks::answer(
                    state,
                    question.player,
                    options,
                    Vec::new(),
                    crate::combat::AttackExtras::default(),
                )
            {
                return Progress::Events(events);
            }
            return Progress::Decide(question);
        }
        let mut options = attack_options(state, active);
        // Another player chooses the attackers first (CR 508.1a); the active player then declares them.
        let mut decider = active;
        if let Some(chooser) = crate::rules::r5081_attack_chooser(state) {
            match &state.combat().r5081_chosen {
                None if !options.attackers.is_empty() => decider = chooser,
                None => {}
                Some(chosen) => {
                    options
                        .attackers
                        .retain(|option| chosen.contains(&option.object));
                    options.required = options
                        .attackers
                        .iter()
                        .map(|option| option.object)
                        .collect();
                }
            }
        }
        if options.attackers.is_empty() {
            return Progress::Events(vec![
                Event::NothingToDo {
                    player: active,
                    kind: NothingToDo::Attack,
                },
                Event::AttackersDeclared {
                    player: active,
                    attackers: Vec::new(),
                },
            ]);
        }
        return Progress::Decide(Decision {
            player: decider,
            kind: DecisionKind::DeclareAttackers(options),
        });
    }
    // With nobody attacking the step ends at once, unless an ability triggered as it began: that one resolves in this step
    // and may still bring an attacker ("at the beginning of the declare attackers step on your next turn", CR 508.8).
    if state.combat().attackers().is_empty()
        && state.pending_triggers().is_empty()
        && state.stack().is_empty()
    {
        return Progress::Events(leave_step(state));
    }
    Progress::Events(vec![grant(state)])
}

fn declare_blockers(state: &GameState) -> Progress {
    for player in defending_players(state) {
        if state.combat().blockers_declared().contains(&player) {
            continue;
        }
        let options = block_options(state, player);
        if options.blockers.is_empty() {
            return Progress::Events(vec![
                Event::NothingToDo {
                    player,
                    kind: NothingToDo::Block,
                },
                Event::BlockersDeclared {
                    player,
                    blocks: Vec::new(),
                },
            ]);
        }
        // A rule may give the declaration to another player (CR 509.1a), who sees the same options.
        let decider = crate::rules::r6400_block_chooser(state, player).unwrap_or(player);
        // Instead of declaring blockers, the player divides creatures into piles (Camouflage).
        if crate::rules::r509_block_piles(state) {
            return Progress::Decide(crate::r509_piles::r509_question(
                state, player, decider, &options,
            ));
        }
        return Progress::Decide(Decision {
            player: decider,
            kind: DecisionKind::DeclareBlockers(options),
        });
    }
    Progress::Events(vec![grant(state)])
}

/// The defending player whose blocks `decider` declares: the first who has not declared, as blockers are asked
/// (`declare_blockers`), when a rule gives that player's declaration to `decider`; else `decider`.
pub(crate) fn r6400_declaring(state: &GameState, decider: PlayerId) -> PlayerId {
    defending_players(state)
        .into_iter()
        .find(|player| !state.combat().blockers_declared().contains(player))
        .filter(|player| crate::rules::r6400_block_chooser(state, *player) == Some(decider))
        .unwrap_or(decider)
}

fn combat_damage(state: &GameState, pass: DamagePass) -> Progress {
    let turned = crate::r6008_face_down::r6008_assigning(state, pass);
    if !turned.is_empty() {
        return Progress::Events(turned);
    }
    if let Some((player, options)) = pending_assignment(state, pass) {
        return Progress::Decide(Decision {
            player,
            kind: DecisionKind::AssignDamage(options),
        });
    }
    let mut events = damage_events(state, pass);
    events.push(grant(state));
    Progress::Events(events)
}

fn priority_round(state: &GameState) -> Progress {
    if all_passed(state) {
        // A mutating creature spell asks its controller whether it goes over or under the creature (CR 702.140b).
        if let Some(decision) = crate::merged::question(state) {
            return Progress::Decide(decision);
        }
        return Progress::Events(resolve_top(state).unwrap_or_else(|| leave_step(state)));
    }
    match state.priority() {
        Some(priority) => Progress::Decide(Decision {
            player: priority.holder(),
            kind: DecisionKind::Priority(Box::new(crate::priority::priority_decision_options(
                state,
                priority.holder(),
            ))),
        }),
        None => Progress::Events(vec![grant(state)]),
    }
}

/// The step that begins after `step` when `step` itself is skipped (CR 614.10b).
pub(crate) fn r115_step_after(state: &GameState, step: Step) -> Step {
    next_step(state, step)
}

/// The step after `step`: a skipped step does not begin at all (CR 614.10), so nothing triggers at its start.
fn next_step(state: &GameState, step: Step) -> Step {
    let mut next = following_step(state, step);
    while state
        .active_player()
        .is_some_and(|p| skipped_by(state, p, next))
    {
        next = following_step(state, next);
    }
    next
}

/// Whether the turn of `player` skips `step` (CR 614.10): the draw step by `SkipDrawStep`, any step by a prohibition.
fn skipped_by(state: &GameState, player: PlayerId, step: Step) -> bool {
    (step == Step::Draw && skips_draw_step(state, player))
        || crate::prohibit::skips_step(state, player, step)
}

/// The steps the active player's turn skips right after `step`, in order.
fn skipped_after(state: &GameState, step: Step) -> Vec<Step> {
    let mut skipped = Vec::new();
    let Some(player) = state.active_player() else {
        return skipped;
    };
    let mut next = following_step(state, step);
    while next != Step::Cleanup && skipped_by(state, player, next) {
        skipped.push(next);
        next = following_step(state, next);
    }
    skipped
}

/// The step after `step` before any step is skipped.
fn following_step(state: &GameState, step: Step) -> Step {
    match step {
        // Only a combat nothing ever attacked in has no more steps: with every attacker gone they still come (CR 508.8).
        Step::DeclareAttackers
            if state.combat().attackers().is_empty() && state.combat().left.is_empty() =>
        {
            Step::EndCombat
        }
        Step::DeclareBlockers if !first_strike_step_needed(state) => Step::CombatDamage,
        other => other.next().unwrap_or(Step::Cleanup),
    }
}

/// Empties mana pools (CR 500.4), closes combat if leaving it, and starts the next step.
pub(crate) fn leave_step(state: &GameState) -> Vec<Event> {
    leave_step_from(state, state.turn().step())
}

/// The combat phase ends at once ("end the combat phase"): the game leaves it as it leaves its end of combat step,
/// so the steps of combat left are not begun.
pub(crate) fn r117_leave_combat(state: &GameState) -> Vec<Event> {
    leave_step_from(state, Step::EndCombat)
}

/// Leaves the turn's current step as if it were `step`.
fn leave_step_from(state: &GameState, step: Step) -> Vec<Event> {
    let natural = next_step(state, step);
    // Mana kept through the steps of a phase goes as the phase ends; a phase added after it (CR 500.8) comes next.
    let ends_phase = natural.phase() != step.phase() || state.turn().step_is_lone();
    let (next, through) = match (
        state.turn().steps_ahead().first(),
        state.turn().phases_ahead().first(),
    ) {
        // A step added after this one comes first; its phase goes on (an additional upkeep step).
        (Some(step_added), _) => (*step_added, ManaLasts::Step),
        (None, Some(added)) if ends_phase => (*added, ManaLasts::Combat),
        _ if ends_phase => (natural, ManaLasts::Combat),
        _ => (natural, ManaLasts::Step),
    };
    let mut events = pool_emptying(state, through);
    if step == Step::EndCombat {
        events.push(Event::CombatEnded);
    }
    if next == natural
        && let Some(player) = state.active_player()
    {
        events.extend(crate::rmt3_skips::rmt3_used(
            state,
            player,
            &skipped_after(state, step),
            true,
        ));
    }
    events.push(Event::StepBegan { step: next });
    if next == Step::End {
        events.extend(crate::r513_copy_ends::r513_copies_ending(state));
    }
    events
}

/// Empties every mana pool of the mana that lasts no longer than `through`; under the house rule or a rule of mana
/// burn, a player in the game loses 1 life for each mana that was left, restricted mana included.
fn pool_emptying(state: &GameState, through: ManaLasts) -> Vec<Event> {
    let burn = state.ruleset().mana_burn() || state.rules().mana_burn;
    state
        .players()
        .iter()
        .filter(|p| p.mana().emptying(through) > 0)
        .flat_map(|p| {
            let player = p.id();
            let (keeps, becomes) = crate::rules::ep24_unspent_mana(state, player);
            if keeps.contains(&None) {
                return Vec::new();
            }
            let kept: Vec<_> = ManaType::ALL
                .into_iter()
                .filter(|mana| keeps.contains(&Some(*mana)))
                .collect();
            let through = p.mana().least_through(through);
            let mut after = p.mana().clone();
            after.empty_keeping(through, &kept, becomes);
            if after == *p.mana() {
                return Vec::new();
            }
            let amount = p.mana().total().saturating_sub(after.total());
            let mut events = vec![Event::ManaPoolEmptied {
                player,
                through,
                kept,
                becomes,
            }];
            if amount == 0 {
                return events;
            }
            if burn && p.is_in_game() && !crate::rules::cant_lose_life(state, player) {
                events.push(Event::ManaBurned { player, amount });
                events.push(Event::LifeLost { player, amount });
            }
            events
        })
        .collect()
}

fn cleanup(state: &GameState) -> Progress {
    if let Some(action) = cleanup_actions(state) {
        return action;
    }
    // CR 514.3a: an ability that triggered during cleanup gets a round of priority, then cleanup begins again.
    if !state.stack().is_empty() {
        return Progress::Events(vec![grant(state)]);
    }
    Progress::Events(end_turn(state))
}

/// The next turn-based action of the cleanup step, if one is left: the discard, then what wears off (CR 514.1, 514.2).
fn cleanup_actions(state: &GameState) -> Option<Progress> {
    // Each player whose turn it is discards to their maximum hand size (CR 514.1, CR 805.3).
    let actives = if state.active_player().is_some() {
        state.active_players()
    } else {
        Vec::new()
    };
    for active in actives {
        let hand = state.zone(Zone::Hand(active));
        let most = max_hand_size(state, active, state.ruleset().max_hand_size());
        if let Some(most) = most.filter(|most| hand.len() > *most) {
            return Some(Progress::Decide(Decision {
                player: active,
                kind: DecisionKind::Discard(DiscardOptions {
                    hand: hand.to_vec(),
                    count: hand.len() - most,
                }),
            }));
        }
    }
    // CR 514.2: damage wears off and "until end of turn" effects end in a batch of their own, so what triggers on their
    // ending (a lost control) triggers while the turn and its "this turn" delayed triggers last (CR 514.3a).
    // Those triggers end right after it, before anything that triggered resolves.
    let worn = wear_off(state);
    let ended = if worn.is_empty() {
        delayed_ended(state)
    } else {
        worn
    };
    (!ended.is_empty()).then_some(Progress::Events(ended))
}

/// The delayed triggers that last "this turn" and end in the cleanup step (CR 514.2).
fn delayed_ended(state: &GameState) -> Vec<Event> {
    state
        .delayed()
        .iter()
        .filter(|d| ends_with_turn(state, d.duration(), d.turn, d.controller()))
        .map(|d| Event::DelayedTriggerExpired { id: d.id() })
        .collect()
}

/// Ends the turn: what is left to wear off ends (`wear_off`), and the next player's turn begins.
///
/// The next turn goes to the next player in turn order after the active player, who may have left the game.
pub(crate) fn end_turn(state: &GameState) -> Vec<Event> {
    let mut events = wear_off(state);
    events.extend(crate::r377_skips::r377_their_turn_over(state));
    events.extend(pool_emptying(state, ManaLasts::Turn));
    if turn_limit_reached(state) {
        // The turn is wound down first, so the result reads the life totals after the mana burn.
        return if events.is_empty() {
            vec![Event::GameEnded {
                result: highest_life(state),
            }]
        } else {
            events
        };
    }
    next_turn_events(state, events)
}

/// What wears off in the cleanup step (CR 514.2): marked damage (but on a permanent that keeps it, `r5516_damage`),
/// "until end of turn" effects and rules, and "until end of turn" copy effects.
fn wear_off(state: &GameState) -> Vec<Event> {
    let mut events = crate::r5516_damage::r5516_cleared(state);
    events.extend(
        state
            .effects()
            .iter()
            .filter(|e| ends_with_turn(state, &e.duration, e.turn, e.controller))
            .map(|e| Event::EffectExpired { id: e.id }),
    );
    events.extend(
        state
            .rule_effects()
            .iter()
            .filter(|e| ends_with_turn(state, &e.duration, e.turn, e.controller))
            .map(|e| Event::RuleExpired { id: e.id }),
    );
    events.extend(crate::w6b_emblems::r6051_ended(state));
    // "Until end of turn" copy effects end with the other effects of the turn (CR 514.2).
    events.extend(
        state
            .objects()
            .filter(|o| {
                o.copy_effect()
                    .is_some_and(|copy| copy.c10_xp_ends_at(crate::copies::C10XpCopyEnds::Cleanup))
            })
            .map(|o| Event::CopyEnded {
                object: o.id(),
                next_turn_of: None,
                attached_by: None,
                r6104_tapped: None,
                ce8_left: None,
                r707_static: None,
                r513_end_step: false,
            }),
    );
    events
}

/// The events that begin the next turn after `events`.
fn next_turn_events(state: &GameState, mut events: Vec<Event>) -> Vec<Event> {
    let (passed, spent, active, extra) = next_turn(state);
    events.extend(passed);
    events.push(Event::TurnBegan {
        number: state.turn().number() + 1,
        active,
        extra: extra.is_some(),
    });
    events.extend(crate::schemes::at_turn_start(state, active));
    events.extend(spent);
    events.extend(crate::c10_xp_copy_ends::c10_xp_copies_ending(state, active));
    // The spells the ending turn's active player cast are counted before the new turn clears the count (CR 726.3a).
    if let Some(to) = crate::day_night::at_turn_start(state) {
        events.push(Event::DayNightChanged { to });
    }
    // A skipped untap step does not begin at all (CR 614.10).
    let mut first = if extra.is_some_and(|turn| turn.skip_untap) {
        Step::Upkeep
    } else {
        Step::Untap
    };
    let mut skipped = Vec::new();
    while skipped_by(state, active, first) {
        skipped.push(first);
        first = first.next().unwrap_or(Step::Cleanup);
    }
    events.extend(crate::rmt3_skips::rmt3_used(state, active, &skipped, false));
    events.push(Event::StepBegan { step: first });
    events
}

/// The turn that follows: the events that pass over extra turns, the events that end the rules used up by skipped turns, the
/// player and the extra turn taken.
type NextTurn = (Vec<Event>, Vec<Event>, PlayerId, Option<ExtraTurn>);

/// Who takes the next turn: the latest extra turn added whose player is still in the game and does not skip it (an
/// earlier one waits), else the next player in turn order after the seat of the regular turn (CR 500.7). The events
/// pass over the extra turns of players who have left or skip them.
fn next_turn(state: &GameState) -> NextTurn {
    let mut passed = Vec::new();
    let mut spent = Vec::new();
    for turn in state.extra_turns().iter().rev() {
        if state.is_alive(turn.player)
            && !crate::rules::skips_extra_turns(state, turn.player)
            && !crate::prohibit::skips_turn(state, turn.player)
        {
            return (passed, spent, turn.player, Some(turn.clone()));
        }
        passed.push(Event::ExtraTurnSkipped {
            player: turn.player,
        });
        if crate::prohibit::skips_turn(state, turn.player) {
            use_skips(&mut spent, state, turn.player);
        }
    }
    let regular = state.turn().regular();
    let first = state.next_turn_seat(regular).unwrap_or(regular);
    // A skipped turn is not taken; when every player skips, the first takes theirs.
    let mut next = first;
    for _ in 0..state.players().len() {
        if !crate::prohibit::skips_turn(state, next) {
            return (passed, spent, next, None);
        }
        use_skips(&mut spent, state, next);
        next = state.next_turn_seat(next).unwrap_or(next);
    }
    (passed, spent, first, None)
}

/// Adds the events that end the rule a skipped turn of `player` uses up ("skip your next turn"), after the turn that follows
/// has begun. A player passed over twice in one search (the seats of players who left are counted) ends it once.
fn use_skips(spent: &mut Vec<Event>, state: &GameState, player: PlayerId) {
    for id in crate::prohibit::skipped_turn_rules(state, player) {
        let event = Event::RuleExpired { id };
        if !spent.contains(&event) {
            spent.push(event);
        }
    }
}

/// Whether the turn that is ending is the last of the last round the house rule allows.
fn turn_limit_reached(state: &GameState) -> bool {
    state
        .ruleset()
        .turn_limit()
        .is_some_and(|limit| state.turn().round() >= limit && state.ends_round())
}

/// The result of a game stopped by the turn limit: the player with the highest life total wins, a tie for the
/// highest is a draw, and a player who has lost does not count.
fn highest_life(state: &GameState) -> GameResult {
    let alive = || state.players().iter().filter(|p| p.is_in_game());
    let highest = alive().map(Player::life).max();
    let mut leaders = alive().filter(|p| Some(p.life()) == highest);
    match (leaders.next(), leaders.next()) {
        (Some(only), None) if state.teams().is_some() => GameResult::Team(state.team_of(only.id())),
        (Some(only), None) => GameResult::Winner(only.id()),
        _ => GameResult::Draw,
    }
}
