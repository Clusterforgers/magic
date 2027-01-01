//! Validating an answer against the decision it responds to, without touching state.

use mtg_core::ids::ObjectId;

use crate::abilities::AbilityRef;
use crate::announce::Pending;
use crate::attack_tax;
use crate::choose::{self, Target};
use crate::combat::{AttackTarget, check_attackers, check_blockers};
use crate::damage::assignment_answer;
use crate::decision::{Answer, Decision, DecisionKind};
use crate::error::{EngineError, IllegalAnswer};
use crate::events::Event;
use crate::mulligan::{bottom_answer, check_card_choice, mulligan_answer};
use crate::state::{GameState, Stage};
use crate::{cast, priority};

/// What a validated answer asks the engine to do.
#[derive(Debug)]
pub(crate) enum Outcome {
    /// Fold these events.
    Events(Vec<Event>),
    /// Start casting this spell; its announcement and payment are decided next.
    BeginCast(ObjectId),
    /// This attack is declared once its cost is paid (CR 508.1h): the payment is decided next, led by the attacking
    /// player (the active player of a team that attacks together).
    BeginAttack(
        mtg_core::ids::PlayerId,
        Vec<(ObjectId, AttackTarget)>,
        crate::combat::AttackExtras,
    ),
    /// This block is declared once its cost is paid (CR 509.1d): the payment is decided next, by the player whose
    /// creatures block.
    BeginBlock(Vec<(ObjectId, ObjectId)>, mtg_core::ids::PlayerId),
    /// Start activating this ability; its announcement is decided next.
    BeginActivation(AbilityRef),
    /// Start suspending this card from the hand: the payment of its suspend cost is decided next.
    BeginSuspend(ObjectId),
    /// Start foretelling this card from the hand: the payment of {2} is decided next.
    BeginForetell(ObjectId),
    /// Start plotting this card from the hand: the payment of its plot cost is decided next.
    BeginPlot(ObjectId),
    /// Start playing this land as this face: which of several permissions it uses up is decided next.
    BeginLand(ObjectId, Option<u8>),
    /// Start bringing the companion, which will be this object, into the hand: the payment of {3} is decided next.
    BeginCompanion(ObjectId),
    /// Start turning this face-down permanent face up: the payment of its cost is decided next.
    BeginTurnUp(ObjectId),
    /// Start unlocking this door of this Room: the payment of its mana cost is decided next.
    BeginUnlock(ObjectId, u8),
    /// Start ending this effect by paying for it: the payment of its price is decided next; the object is the one it changes.
    BeginEndEffect(ObjectId, mtg_core::ids::EffectId),
    /// Start paying to ignore the effects of this source until end of turn: the payment is decided next.
    BeginIgnore(ObjectId),
    /// Start paying to do what this rule effect says: the payment is decided next; the object is the card that began it.
    R114BeginPayToDo(ObjectId, mtg_core::ids::EffectId),
    /// Start casting a copy of the spell face of this prepared permanent: the copy is made and its announcement and payment are decided next.
    BeginPrepared(ObjectId),
    /// These are the modes, in the order they are printed, of the cast or activation in progress.
    Modes(Vec<usize>),
    /// This is the way, by position among those offered, the spell in progress is cast.
    Way(usize),
    /// These are the targets of the next specification of the cast or activation in progress.
    Targets(Vec<Target>),
    /// These are the targets of the next specification with the share of each of the amount they divide.
    Shares(Vec<(Target, u32)>),
    /// This is the value of X of the cast or activation in progress.
    Number(u32),
    /// These are the optional costs, by index, of the cast or activation in progress.
    Costs(Vec<usize>),
    /// These are the permanents and cards picked for the next part of the cost of the activation in progress.
    Cards(Vec<ObjectId>),
    /// This is how the next amount to divide of the cast or activation in progress is shared among its targets.
    Division(Vec<(Target, u32)>),
    /// These are the counters the next part of the cost removes from among several permanents.
    Counters(Vec<choose::CountersOn>),
    /// These are the events of the helper's payment for the assist of the spell in progress.
    Assisted(Vec<Event>),
    /// Set the payment in progress aside and activate this mana ability; the payment is asked again once it resolved
    /// (CR 601.2g, 605.3a).
    PauseFor(AbilityRef),
    /// Go back in the cast or activation in progress to its question after this many answers.
    StepBack(u32),
    /// Abandon the cast or activation in progress.
    CancelCast,
    /// Remove the triggered ability being put on the stack, whose controller chose no target (CR 603.3d).
    DropTrigger,
}

/// A declaration of attackers checked against its options, with the creatures it exerts and the bands it forms (CR 508.1,
/// 701.43, 702.22c).
fn w11a_declare(
    state: &GameState,
    player: mtg_core::ids::PlayerId,
    options: &crate::decision::AttackOptions,
    answer: Answer,
) -> Result<Outcome, EngineError> {
    let (attackers, extras): (Vec<(ObjectId, AttackTarget)>, _) = match answer {
        Answer::DeclareExerting {
            attackers,
            exert,
            bands,
            r114_enlist,
        } => (
            attackers,
            crate::combat::AttackExtras {
                exert,
                bands,
                r114_enlist,
            },
        ),
        Answer::DeclareAttackers(attackers) => (attackers, crate::combat::AttackExtras::default()),
        _ => return Err(IllegalAnswer::NotOffered("attack").into()),
    };
    if options.party.is_some() {
        return crate::party_attacks::answer(state, player, options, attackers, extras);
    }
    check_attackers(options, &attackers)?;
    // The player a rule lets choose the attackers names them; the active player declares them after (CR 508.1a).
    if state.active_player() != Some(player)
        && crate::rules::r5081_attack_chooser(state) == Some(player)
        && state.combat().r5081_chosen.is_none()
    {
        return Ok(Outcome::Events(vec![Event::R5081AttackersChosen {
            chooser: player,
            attackers: attackers.iter().map(|(object, _)| *object).collect(),
        }]));
    }
    crate::w11a_exert::w11a_check_exert(options, &attackers, &extras.exert)?;
    crate::r114_enlist::r114_check_enlist(options, &attackers, &extras.r114_enlist)?;
    crate::keywords::banding::check_bands(state, &attackers, &extras.bands)?;
    let note = crate::spotlight_aim::shifted(state, player, options, &attackers);
    let outcome = attack_tax::declare(state, player, attackers, extras)?;
    Ok(crate::spotlight_aim::noted(outcome, note))
}

/// Whether a yes-or-no question outside any resolution is one the game itself asks: about a commander, a mutating
/// spell or a card with miracle.
fn table_asks(state: &GameState, options: &choose::YesNoOptions) -> bool {
    crate::commanders::asks(state, options)
        || crate::merged::asks(state, options)
        || crate::triggers::mp5_miracle_reveal::asks(state, options)
}

/// The answer to a question of [`table_asks`].
fn table_answer(
    state: &GameState,
    options: &choose::YesNoOptions,
    choice: choose::YesNoChoice,
) -> Outcome {
    if crate::commanders::asks(state, options) {
        crate::commanders::answer(state, options, choice)
    } else if crate::triggers::mp5_miracle_reveal::asks(state, options) {
        crate::triggers::mp5_miracle_reveal::answer(state, options, choice)
    } else {
        crate::merged::answer(state, options, choice)
    }
}

/// The answer to a choice among options: another protector of a battle (`battle`), the untap step's choice of a card type (`r112_untap_type`), the end step's
/// reassembly of a Contraption, else a question of the announcement or the resolution.
fn option_or_untap(
    state: &GameState,
    player: mtg_core::ids::PlayerId,
    options: &choose::OptionOptions,
    choice: choose::OptionChoice,
    announcing: bool,
) -> Result<Outcome, EngineError> {
    if !announcing && crate::battle::asks(state, options) {
        crate::battle::answer(state, choice).map(Outcome::Events)
    } else if !announcing && crate::r112_untap_type::r112_asks(state) {
        crate::r112_untap_type::r112_answer(state, player, choice).map(Outcome::Events)
    } else if !announcing && crate::p170b_contraptions::asks_reassembly(state) {
        crate::p170b_contraptions::reassembly_answer(state, player, choice).map(Outcome::Events)
    } else {
        choose::option_answer(player, options, choice, announcing)
    }
}

/// Backs out of the announcement under way when the question asked of it allows it (`DecisionKind::can_undo`).
fn undo(announcing: bool, kind: &DecisionKind) -> Result<Outcome, EngineError> {
    if announcing && kind.can_undo() {
        Ok(Outcome::CancelCast)
    } else {
        Err(IllegalAnswer::NotOffered("undo").into())
    }
}

/// The answer to a choice of cards the game itself asks outside any resolution: which permanents stay tapped in the untap
/// step, which Contraptions to crank, and else the legend rule.
fn table_cards(
    state: &GameState,
    options: &choose::CardsOptions,
    choice: &choose::CardsChoice,
) -> Result<Outcome, EngineError> {
    if crate::steps::asks_untap(state) {
        crate::steps::untap_answer(state, options, choice)
    } else if crate::p170b_contraptions::asks_crank(state, options) {
        crate::p170b_contraptions::crank_answer(state, options, choice)
    } else {
        crate::legend::answer(state, options, choice)
    }
}

/// The answer to a mode decision, refused when the cost of the modes it names cannot be paid.
fn mode_checked(
    state: &GameState,
    player: mtg_core::ids::PlayerId,
    options: &choose::ModeOptions,
    choice: choose::ModeChoice,
    pending: Option<&Pending>,
) -> Result<Outcome, EngineError> {
    let outcome = choose::mode_answer(player, options, choice)?;
    if let (Outcome::Modes(modes), Some(pending)) = (&outcome, pending) {
        pending.check_modes(state, modes)?;
    }
    Ok(outcome)
}

/// The answer to a target decision, refused when it leaves a later target of the same announcement without a choice.
fn targets_checked(
    state: &GameState,
    player: mtg_core::ids::PlayerId,
    options: &choose::TargetOptions,
    choice: choose::TargetChoice,
    pending: Option<&Pending>,
) -> Result<Outcome, EngineError> {
    let outcome = choose::targets_answer(player, options, choice, pending.is_some())?;
    if let Some(pending) = pending {
        match &outcome {
            Outcome::Targets(targets) => pending.check_targets(state, targets)?,
            Outcome::Shares(shares) => {
                let targets: Vec<_> = shares.iter().map(|(target, _)| *target).collect();
                pending.check_targets(state, &targets)?;
            }
            _ => {}
        }
    }
    Ok(outcome)
}

/// The answer to a choice of cards: among the cards offered, in the bounds, and with no two of a name when the options say so.
fn cards_checked(
    state: &GameState,
    pending: Option<&Pending>,
    player: mtg_core::ids::PlayerId,
    options: &choose::CardsOptions,
    choice: choose::CardsChoice,
) -> Result<Outcome, EngineError> {
    if options.one_per_name {
        choose::check_card_names(state, &choice.0)?;
    }
    let outcome = choose::cards_answer(player, options, choice, pending.is_some())?;
    if let (Outcome::Cards(cards), Some(pending)) = (&outcome, pending) {
        pending.check_picked(state, cards)?;
    }
    Ok(outcome)
}

/// Checks `answer` against `decision`; the result is only built from legal options.
///
/// `pending` is the cast or activation in progress, whose announcements its payment puts on the spell or ability;
/// `replacing` says the decision is a question of the replacement step.
#[allow(clippy::too_many_lines)]
pub(crate) fn handle(
    state: &GameState,
    pending: Option<&Pending>,
    replacing: bool,
    decision: &Decision,
    answer: Answer,
) -> Result<Outcome, EngineError> {
    let player = decision.player;
    match (&decision.kind, answer) {
        (DecisionKind::Mulligan(options), Answer::Mulligan(choice)) => {
            mulligan_answer(state, player, options, choice)
        }
        (DecisionKind::BottomCards(options), Answer::BottomCards(cards)) => {
            bottom_answer(player, options, cards)
        }
        (DecisionKind::Priority(options), Answer::Priority(action)) => {
            priority::answer(state, player, options, action)
        }
        (DecisionKind::PayMana(options), Answer::PayMana(choice)) => {
            cast::pay_answer(state, player, options, choice, pending)
        }
        (
            DecisionKind::DeclareAttackers(options),
            answer @ (Answer::DeclareAttackers(_) | Answer::DeclareExerting { .. }),
        ) => w11a_declare(state, player, options, answer),
        (DecisionKind::DeclareBlockers(options), Answer::DeclareBlockers(blocks)) => {
            check_blockers(options, &blocks)?;
            crate::block_tax::declare(state, crate::steps::r6400_declaring(state, player), blocks)
        }
        (DecisionKind::AssignDamage(options), Answer::AssignDamage(assignment)) => {
            Ok(assignment_answer(options, assignment)?)
        }
        (DecisionKind::Discard(options), Answer::Discard(cards)) => {
            check_card_choice(&options.hand, options.count, &cards)?;
            Ok(Outcome::Events(
                cards
                    .into_iter()
                    .map(|object| Event::CardDiscarded { player, object })
                    .collect(),
            ))
        }
        (DecisionKind::ChooseTargets(options), Answer::ChooseTargets(choice)) => {
            targets_checked(state, player, options, choice, pending)
        }
        (DecisionKind::ChooseMode(options), Answer::ChooseMode(choice)) => {
            mode_checked(state, player, options, choice, pending)
        }
        (DecisionKind::ChooseNumber(options), Answer::ChooseNumber(choice)) => {
            choose::number_answer(player, options, choice, pending.is_some())
        }
        (DecisionKind::ChooseName(_), Answer::ChooseName(it)) => choose::name_answer(player, &it),
        (DecisionKind::DivideAmount(options), Answer::DivideAmount(choice)) => {
            choose::divide_answer(player, options, choice, pending.is_some())
        }
        (DecisionKind::RemoveCounters(options), Answer::RemoveCounters(choice)) => {
            choose::counters_answer(player, options, choice, pending.is_some())
        }
        // In the opening the question is the scry of a seat that kept a hand after a mulligan.
        (DecisionKind::ChooseCards(options), Answer::ChooseCards(choice))
            if state.stage() == Stage::Mulligan =>
        {
            crate::mulligan::opening_choice(state, player, options, &choice)
        }
        // Nothing resolving and nothing announced: the question is which permanents stay tapped in the untap step, and else
        // the legend rule of the state-based actions.
        (DecisionKind::ChooseCards(options), Answer::ChooseCards(choice))
            if state.resolving().is_none() && pending.is_none() && !replacing =>
        {
            table_cards(state, options, &choice)
        }
        (DecisionKind::ChooseCards(options), Answer::ChooseCards(choice)) => {
            cards_checked(state, pending, player, options, choice)
        }
        (DecisionKind::OrderCards(o), Answer::OrderCards(c)) => {
            let grave = (pending.is_none() && !replacing)
                .then(|| crate::ce8_graves::answer(state, player, o, &c));
            (grave.flatten()).unwrap_or_else(|| choose::order_answer(player, o, c))
        }
        (DecisionKind::Scry(o), Answer::Scry(c)) => choose::scry_answer(player, o, c),
        // Nothing resolving and nothing announced: the question is the owner's choice for a commander in a graveyard or
        // exile (CR 903.9a), or whether a mutating creature spell goes over the creature it merges with or under it
        // (CR 702.140b).
        (DecisionKind::YesNo(options), Answer::YesNo(choice))
            if state.resolving().is_none()
                && pending.is_none()
                && !replacing
                && table_asks(state, options) =>
        {
            Ok(table_answer(state, options, choice))
        }
        (DecisionKind::YesNo(options), Answer::YesNo(choice)) => {
            choose::yes_no_answer(player, options, choice)
        }
        // In the opening the questions of options are a commander's color and the colors circled for a card.
        (DecisionKind::ChooseOption(options), Answer::ChooseOption(choice))
            if state.stage() == Stage::Mulligan =>
        {
            crate::circled::opening_answer(state, player, options, choice)
        }
        (DecisionKind::ChooseOption(options), Answer::ChooseOption(choice)) => {
            option_or_untap(state, player, options, choice, pending.is_some())
        }
        (DecisionKind::ChooseCosts(options), Answer::ChooseCosts(choice)) => {
            choose::costs_answer(player, options, choice)
        }
        (DecisionKind::OrderTriggers(options), Answer::OrderTriggers(choice)) => {
            choose::triggers_answer(player, options, choice)
        }
        (DecisionKind::ChooseReplacement(options), Answer::ChooseReplacement(choice)) => {
            choose::replacement_answer(player, options, choice)
        }
        (DecisionKind::R706ChooseDice(options), Answer::R706ChooseDice(dice)) => {
            crate::r706_dice::r706_answer(player, options, &dice, pending.is_some())
        }
        (DecisionKind::R509BlockPiles(options), Answer::R509BlockPiles(piles)) => {
            crate::r509_piles::r509_answer(state, player, options, &piles)
        }
        (DecisionKind::P170aAssignSectors(options), Answer::P170aAssignSectors(sectors)) => {
            crate::p170a_sectors::p170a_answer(player, options, &sectors)
        }
        (kind, Answer::Undo) => undo(pending.is_some(), kind),
        (kind, Answer::Back(n)) => {
            let announces = pending.is_some_and(|pending| pending.player == player);
            let made = || crate::resolve::piles_made(state, decision).unwrap_or_default();
            if announces && kind.can_undo() {
                Ok(Outcome::StepBack(n))
            } else if pending.is_none() && made().iter().any(|step| step.back == Some(n)) {
                Ok(Outcome::Events(vec![Event::PilesReopened {
                    player,
                    stand: n,
                }]))
            } else {
                Err(IllegalAnswer::NotOffered("a step back").into())
            }
        }
        (kind, answer) => Err(IllegalAnswer::WrongKind {
            expected: kind.name(),
            got: answer.name(),
        }
        .into()),
    }
}
