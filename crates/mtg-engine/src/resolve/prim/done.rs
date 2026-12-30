//! "If you do" after an effect that is not a "may": whether the effect took something away (or discarded a whole hand).

use mtg_cards::effect::Effect;
use mtg_cards::refs::{Pred, Selector, ZoneKind};
use mtg_cards::value::Amount;

use super::may::performed_name;
use crate::Event;
use crate::choose::Target;
use crate::resolve::{Cx, Next, Run};
use crate::state::GameState;

/// How an effect tells a following "if you do" (`Reflexive`, `If` of `Performed`) whether it happened.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Reports {
    /// It did something when it proposed an event and nothing when it did not.
    Events,
    /// It did something when its cost was paid.
    Paid,
    /// It binds the answer itself (`may`, `cast_from_zone`).
    Itself,
    /// It is structure or bookkeeping with no action of its own to carry out; what follows reads the steps inside it.
    Nothing,
}

/// The way each effect reports. The match names every variant, so a new effect does not build until it is placed
/// here: an effect counts as done without acting only by being listed under `Nothing` on purpose.
#[allow(clippy::too_many_lines)] // one arm for every effect
fn reports(effect: &Effect) -> Reports {
    match effect {
        Effect::Draw { .. }
        | Effect::Discard { .. }
        | Effect::Mill { .. }
        | Effect::Scry { .. }
        | Effect::Reveal { .. }
        | Effect::LookAtHand { .. }
        | Effect::LookAtFaceDown { .. }
        | Effect::Search { .. }
        | Effect::Shuffle { .. }
        | Effect::Move { .. }
        | Effect::Destroy { .. }
        | Effect::Exile { .. }
        | Effect::ExileHidden { .. }
        | Effect::Manifest { .. }
        | Effect::Cloak { .. }
        | Effect::FaceDownPile { .. }
        | Effect::BecomeForetold { .. }
        | Effect::Sacrifice { .. }
        | Effect::SacrificeUpTo { .. }
        | Effect::Counter { .. }
        | Effect::DealDamage { .. }
        | Effect::GainLife { .. }
        | Effect::LoseLife { .. }
        | Effect::AddMana { .. }
        | Effect::PutCounters { .. }
        | Effect::RemoveCounters { .. }
        | Effect::RemoveAllCounters { .. }
        | Effect::R6701RemoveAmong { .. }
        | Effect::MoveCounters { .. }
        | Effect::SpellEntersWith { .. }
        | Effect::MultiplyCounters { .. }
        | Effect::PutCountersOf { .. }
        | Effect::PutRandomCounter { .. }
        | Effect::R117AnotherOfKind { .. }
        | Effect::Tap { .. }
        | Effect::Untap { .. }
        | Effect::TapOrUntap { .. }
        | Effect::PhaseOut { .. }
        | Effect::R113PhaseIn { .. }
        | Effect::Rephase
        | Effect::Attach { .. }
        | Effect::Unattach { .. }
        | Effect::JoinAttack { .. }
        | Effect::R5084JoinTheirAttack { .. }
        | Effect::MyriadCopies { .. }
        | Effect::Transform { .. }
        | Effect::Flip { .. }
        | Effect::TurnFaceUp { .. }
        | Effect::R406TurnUpExiled { .. }
        | Effect::R707ExileSpell { .. }
        | Effect::R707PutBack { .. }
        | Effect::TurnFaceDown { .. }
        | Effect::R6701TurnFaceDownHorror { .. }
        | Effect::Harness { .. }
        | Effect::Plot { .. }
        | Effect::Prepare { .. }
        | Effect::Unprepare { .. }
        | Effect::Suspect { .. }
        | Effect::Unsuspect { .. }
        | Effect::Solve { .. }
        | Effect::Surveil { .. }
        | Effect::Proliferate { .. }
        | Effect::Goad { .. }
        | Effect::EndGoad { .. }
        | Effect::Fight { .. }
        | Effect::BecomeMonarch { .. }
        | Effect::ReduceSpeed { .. }
        | Effect::IncreaseSpeed { .. }
        | Effect::ControlPlayer { .. }
        | Effect::R6701ControlCombat { .. }
        | Effect::RestartGame { .. }
        | Effect::RingTempts { .. }
        | Effect::CreateEmblem { .. }
        | Effect::R6051PlayerGains { .. }
        | Effect::Revive { .. }
        | Effect::BecomeDayNight { .. }
        | Effect::Amass { .. }
        | Effect::Empower { .. }
        | Effect::Incubate { .. }
        | Effect::Conjure { .. }
        | Effect::Meld { .. }
        | Effect::AuraSwap
        | Effect::Seek { .. }
        | Effect::Venture { .. }
        | Effect::OpenAttraction { .. }
        | Effect::P170bAssemble { .. }
        | Effect::RollToVisit { .. }
        | Effect::PutSticker { .. }
        | Effect::Parade { .. }
        | Effect::ClaimPrize { .. }
        | Effect::CleRoomHalf { .. }
        | Effect::CleUnlockDoorOf { .. }
        | Effect::UnlockDoor { .. }
        | Effect::LockOrUnlockDoor { .. }
        | Effect::TakeInitiative { .. }
        | Effect::Monstrosity { .. }
        | Effect::Renown { .. }
        | Effect::Exploit { .. }
        | Effect::Enlist { .. }
        | Effect::Pair { .. }
        | Effect::BecomeLevel { .. }
        | Effect::Adapt { .. }
        | Effect::Bolster { .. }
        | Effect::Fabricate { .. }
        | Effect::Learn { .. }
        | Effect::R111OrderGraveyard { .. }
        | Effect::R112DoubleX { .. }
        | Effect::R123XBecomes { .. }
        | Effect::R123ExileContest { .. }
        | Effect::R115RevealContest { .. }
        | Effect::R122NoteCounters { .. }
        | Effect::Crewed { .. }
        | Effect::Explore { .. }
        | Effect::Connive { .. }
        | Effect::ExileUntil { .. }
        | Effect::RevealUntil { .. }
        | Effect::ExileTop { .. }
        | Effect::TimeTravel { .. }
        | Effect::GainSuspend { .. }
        | Effect::ExtraTurn { .. }
        | Effect::AddPhase { .. }
        | Effect::AddStep { .. }
        | Effect::WinGame { .. }
        | Effect::ChangeTargets { .. }
        | Effect::CopySpell { .. }
        | Effect::R114CopySpellOnto { .. }
        | Effect::CopyAbility { .. }
        | Effect::CopyCard { .. }
        | Effect::CopyNamedCard { .. }
        | Effect::R6008CopyNoted { .. }
        | Effect::BecomeCopy { .. }
        | Effect::CreateToken { .. }
        | Effect::R6602CreateAttached { .. }
        | Effect::Continuous { .. }
        | Effect::ExchangeControl { .. }
        | Effect::R6401PassControl { .. }
        | Effect::R1084ToDifferentOpponents { .. }
        | Effect::DivideDamage { .. }
        | Effect::R6702Distribute { .. }
        | Effect::R6702CountersPerVote { .. }
        | Effect::R110RemovePutThisWay { .. }
        | Effect::R110AddCombatAfterFirst
        | Effect::R110MoveEachKindMissing { .. }
        | Effect::R110MoveOneOrMore { .. }
        | Effect::Rule { .. }
        | Effect::Regenerate { .. }
        | Effect::RemoveFromCombat { .. }
        | Effect::R6400Block { .. }
        | Effect::R115ExchangeBlocks { .. }
        | Effect::R115ExchangeBlockers { .. }
        | Effect::R115JoinBlock { .. }
        | Effect::R115SkipStep { .. }
        | Effect::BecomeBlocked { .. }
        | Effect::PutBeneathTop { .. }
        | Effect::LoseUnspentMana { .. }
        | Effect::R119ActivateLandMana { .. }
        | Effect::R119DrainMana { .. }
        | Effect::Shield { .. }
        | Effect::EndTurn
        | Effect::R117EndCombat
        | Effect::LoseGame { .. }
        | Effect::DrawGame {}
        | Effect::SetLife { .. }
        | Effect::ExchangeLife { .. }
        | Effect::R6501RedistributeLife
        | Effect::ExchangeLifeWithToughness { .. }
        | Effect::RemoveDamage { .. }
        | Effect::Balance { .. }
        | Effect::Planechase { .. }
        | Effect::Reattack { .. }
        | Effect::R112RollStore { .. }
        | Effect::ClePutBack { .. }
        | Effect::R114StoreValue { .. } => Reports::Events,
        Effect::Pay { .. } => Reports::Paid,
        Effect::May { .. }
        | Effect::CastFromZone { .. }
        | Effect::PayAnyTimes { .. }
        | Effect::R112GuessNumber { .. }
        | Effect::R116Assimilate { .. } => Reports::Itself,
        #[rustfmt::skip]
        Effect::LookAtTop { .. } | Effect::PlayerLooksAtTop { .. } | Effect::Choose { .. } | Effect::ChooseWithin { .. } | Effect::ChooseAtRandom { .. } | Effect::Encode { .. } | Effect::Haunt { .. }
        | Effect::R110ChooseSecretly(_) | Effect::R111KeepChosen(_) | Effect::R112NoteManaSpent | Effect::R112NoteChosen(_) | Effect::Remember { .. } | Effect::Forget { .. } | Effect::RememberValue { .. } | Effect::DelayedTrigger { .. } | Effect::Reflexive { .. }
        | Effect::If { .. } | Effect::Modal { .. } | Effect::RepeatEach { .. } | Effect::Together { .. } | Effect::RollDice { .. }
        | Effect::FlipCoin { .. } | Effect::Clash { .. } | Effect::Vote { .. } | Effect::ChooseNumbers { .. } | Effect::ChooseObjectsSecretly { .. } | Effect::ChooseWords { .. } | Effect::BidLife { .. } | Effect::VillainousChoice { .. }
        | Effect::R119BindSpliced { .. }
        | Effect::P160CastWithin { .. }
        | Effect::R120ChooseEachColor { .. }
        | Effect::ChooseValue { .. } | Effect::Let { .. } | Effect::Bind { .. } | Effect::RepeatWhile { .. } | Effect::SeparatePiles { .. }
        | Effect::R112Piles { .. } | Effect::R112RerollStored { .. }
        | Effect::Either { .. }
        | Effect::OneOf { .. }
        | Effect::Performed { .. }
        | Effect::StillResolves => Reports::Nothing,
    }
}

/// An effect that takes an action binds its controller for a following "if you do" when it did something and nothing
/// when it did not (`reports`); the effects that bind themselves, the structural ones, an effect that asks first and a
/// step that runs again pass through unchanged.
pub(super) fn report(cx: &Cx<'_>, effect: &Effect, mut run: Run) -> Run {
    let kind = reports(effect);
    if matches!(kind, Reports::Itself | Reports::Nothing) {
        return run;
    }
    if let Run::Done {
        events,
        bound,
        next,
        ..
    } = &mut run
    {
        if matches!(next, Next::Again) {
            return run;
        }
        let did = match kind {
            Reports::Paid => matches!(next, Next::Enter(0)),
            _ => happens(cx.scope.state, events) || discards_whole_hands(effect),
        };
        let who = if did {
            vec![Target::Player(cx.scope.controller)]
        } else {
            Vec::new()
        };
        bound.push((performed_name(cx.resolving.position()), who));
    }
    run
}

/// Whether any of the proposed `events` is left once the rules that forbid an action are read ("counters can't be put on
/// creatures"): what can't happen was not done.
fn happens(state: &GameState, events: &[Event]) -> bool {
    !events.is_empty()
        && (state.rules().cants.is_empty()
            || !crate::prohibit::filter(state, events.to_vec()).is_empty())
}

/// Whether the effect discards whole hands ("discard your hand", "each player discards their hand"): it counts as done
/// even when the hands are empty, since a player may discard a hand of zero cards (Snort, Jackdaw rulings).
fn discards_whole_hands(effect: &Effect) -> bool {
    let Effect::Discard {
        count: Amount::Count(Selector(preds)),
        filter: None,
        optional: false,
        ..
    } = effect
    else {
        return false;
    };
    preds.len() == 2
        && preds.contains(&Pred::In(ZoneKind::Hand))
        && preds.iter().any(|pred| matches!(pred, Pred::OwnedBy(_)))
}

#[cfg(test)]
mod tests {
    //! Goal: a sacrifice, a move or a removal of counters binds its controller under the name an "if you do" reads when it took something and nothing when it did not, and a structural effect binds no such name.
    use mtg_cards::value::CounterKind;
    use mtg_core::ids::PlayerId;
    use rstest::rstest;

    use super::*;
    use crate::fixtures::{creature, setup};
    use crate::resolve::{Resolving, Scope, prim};
    use crate::zones::Zone;

    const ME: PlayerId = PlayerId(0);

    /// Seat 0 controls the Source with two charge counters; the table has `seats` seats.
    fn game(seats: usize) -> GameState {
        let mut battlefield = vec![vec![creature("Source", 1, 1)]];
        battlefield.extend((1..seats).map(|_| Vec::new()));
        let mut game = setup(vec![Vec::new(); seats], battlefield);
        game.players[0].battlefield[0].counters = vec![(CounterKind::Charge, 2)];
        GameState::from_setup(&game).unwrap()
    }

    /// What the effect bound under the name of position 0, or `None` when it bound nothing of the kind or asked.
    fn performed(game: &GameState, json: &str) -> Option<bool> {
        let effect: Effect = serde_json::from_str(json).unwrap();
        let source = game.object(game.zone(Zone::Battlefield)[0]).unwrap();
        let resolving = Resolving::begin(source.id());
        let cx = Cx {
            scope: Scope::announcing(game, ME, source.reference()),
            resolving: &resolving,
        };
        let Run::Done { bound, .. } = prim::run(&cx, &effect).unwrap() else {
            return None;
        };
        bound
            .iter()
            .find(|(name, _)| *name == performed_name(&[0]))
            .map(|(_, who)| !who.is_empty())
    }

    #[rstest]
    #[case::counters_taken(r#"{"RemoveCounters":{"from":"This","counter":"charge"}}"#, Some(true))]
    #[case::all_counters_taken(
        r#"{"RemoveCounters":{"from":"This","counter":"charge","count":5}}"#,
        Some(true)
    )]
    #[case::no_counter_of_the_kind(
        r#"{"RemoveCounters":{"from":"This","counter":"+1/+1"}}"#,
        Some(false)
    )]
    #[case::a_count_of_nothing(
        r#"{"RemoveCounters":{"from":"This","counter":"charge","count":0}}"#,
        Some(false)
    )]
    #[case::nothing_to_sacrifice(r#"{"Sacrifice":{"filter":[{"Type":"Land"}]}}"#, Some(false))]
    #[case::the_card_sacrificed_itself(r#"{"Sacrifice":{"filter":["This"]}}"#, Some(true))]
    #[case::a_card_moved(r#"{"Move":{"what":"This","to":"Hand"}}"#, Some(true))]
    #[case::no_card_to_move(
        r#"{"Move":{"what":{"Each":[{"Type":"Land"},{"In":"Graveyard"}]},"to":"Hand"}}"#,
        Some(false)
    )]
    #[case::counters_put(r#"{"PutCounters":{"on":"This","counter":"+1/+1"}}"#, Some(true))]
    #[case::no_counters_to_put(
        r#"{"PutCounters":{"on":"This","counter":"+1/+1","count":0}}"#,
        Some(false)
    )]
    #[case::life_gained(r#"{"GainLife":{"amount":1}}"#, Some(true))]
    #[case::nothing_to_discard(r#"{"Discard":{}}"#, Some(false))]
    #[case::an_empty_hand_discarded_whole(
        r#"{"Discard":{"count":{"Count":[{"In":"Hand"},{"OwnedBy":"You"}]}}}"#,
        Some(true)
    )]
    #[case::each_empty_hand_discarded_whole(
        r#"{"Discard":{"who":"EachPlayer","count":{"Count":[{"In":"Hand"},{"OwnedBy":"EachPlayer"}]}}}"#,
        Some(true)
    )]
    #[case::no_card_of_the_kind_in_the_hand(
        r#"{"Discard":{"count":{"Count":[{"In":"Hand"},{"OwnedBy":"You"}]},"filter":[{"Type":"Creature"}]}}"#,
        Some(false)
    )]
    #[case::a_count_of_other_cards(
        r#"{"Discard":{"count":{"Count":[{"In":"Battlefield"},{"OwnedBy":"You"}]}}}"#,
        Some(false)
    )]
    #[case::a_structural_effect_binds_nothing(r#"{"If":{"condition":"YourTurn","then":[]}}"#, None)]
    fn an_effect_that_takes_something_reports_whether_it_did(
        #[case] json: &str,
        #[case] expected: Option<bool>,
        #[values(2, 3, 4)] seats: usize,
    ) {
        assert_eq!(performed(&game(seats), json), expected);
    }
}
