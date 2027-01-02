//! What an event binds: the players and objects `Ref::Triggering`, `Dealer` and `Against` name in an ability that waits for
//! it. One table for every trigger event, which the checker holds each reference to (`misbound`) and the engine's
//! detection is held to in debug builds.

use crate::did::Action;
use crate::refs::{Pred, Ref, Selector, ZoneKind};
use crate::trigger::TriggerPattern;

/// The objects an event is about.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Objects {
    /// None: "that creature" names nothing.
    Nothing,
    /// One, or several that take the same part in it ("those creatures").
    Alike,
}

/// What one event binds for the ability that triggers on it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
// Each flag is a separate name.
#[allow(clippy::struct_excessive_bools)]
pub struct Binds {
    /// It may be about a player (`Triggering` as a player); `TriggeringPlayer` is also who controlled an object as it happened.
    pub player: bool,
    /// The objects it may be about (`Triggering` as an object).
    pub objects: Objects,
    /// The player is the first of its subjects (`TriggeringFirst`).
    pub player_first: bool,
    /// It has a doer (`Dealer`).
    pub dealer: bool,
    /// The doer is the ability activated ("that spell or ability" of "cast a spell or activate an ability").
    pub ability: bool,
    /// It has something it goes against (`Against`).
    pub against: bool,
}

impl Binds {
    const NOTHING: Binds = Binds {
        player: false,
        objects: Objects::Nothing,
        player_first: false,
        dealer: false,
        ability: false,
        against: false,
    };
    const PLAYER: Binds = Binds {
        player: true,
        player_first: true,
        ..Binds::NOTHING
    };
    const OBJECT: Binds = Binds {
        objects: Objects::Alike,
        ..Binds::NOTHING
    };
    /// The player and the object, in that order.
    const BOTH: Binds = Binds {
        objects: Objects::Alike,
        ..Binds::PLAYER
    };
    /// The object and the player, in that order.
    const OBJECT_THEN_PLAYER: Binds = Binds {
        player: true,
        ..Binds::OBJECT
    };

    const fn by_a_dealer(self) -> Binds {
        Binds {
            dealer: true,
            ..self
        }
    }

    const fn against_one(self) -> Binds {
        Binds {
            against: true,
            ..self
        }
    }
}

/// What the recipient of damage binds: a player, an object or, when the pattern names neither alone, whichever it is.
fn recipient(to: Option<&Ref>) -> Binds {
    let either = Binds {
        player: true,
        ..Binds::OBJECT
    };
    match to {
        Some(Ref::Each(_) | Ref::This | Ref::Attached | Ref::Granter) => Binds::OBJECT,
        // A name an earlier step bound is a player's as well as an object's ("deals combat damage to that player").
        None
        | Some(
            Ref::Union(_)
            | Ref::Bound(_)
            | Ref::Target(_)
            | Ref::Triggering
            | Ref::TriggeringFirst
            | Ref::Against
            | Ref::Remembered { .. },
        ) => either,
        Some(_) => Binds::PLAYER,
    }
}

/// What an action binds: the player who did it and, for an action done to or by an object, that object.
const fn action(done: Action) -> Binds {
    match done {
        Action::FinishedVoting => Binds::NOTHING,
        Action::Scried
        | Action::R6103ScriedToBottom
        | Action::Surveilled
        | Action::SearchedLibrary
        | Action::SearchedOwnLibrary
        | Action::Shuffled
        | Action::LostGame
        | Action::Learned
        | Action::CollectedEvidence
        | Action::Foraged
        | Action::Proliferated
        | Action::Amassed
        | Action::Bolstered
        | Action::Rolled
        | Action::Clashed
        | Action::Investigated
        | Action::GaveGift
        | Action::PaidLife
        | Action::LostCoinFlip
        | Action::Waterbent
        | Action::Earthbent
        | Action::Firebent
        | Action::Airbent => Binds::PLAYER,
        Action::Activated
        | Action::ActivatedLoyalty
        | Action::ActivatedAny
        | Action::ActivatedExhaust
        | Action::ActivatedExhaustNotMana
        | Action::ActivatedOutlast
        | Action::ActivatedNinjutsu
        | Action::ActivatedBoast
        | Action::ActivatedPowerUp
        | Action::ActivatedEternalizeOrEmbalm
        | Action::R6104ActivatedSacrificing
        | Action::ActivatedWithoutTap => Binds {
            ability: true,
            ..Binds::BOTH.by_a_dealer()
        },
        _ => Binds::BOTH,
    }
}

/// Whether a trigger on what enters is about what it entered attached to: the source itself, or an Aura or Equipment.
/// "Whenever a creature enters" names nothing it could be attached to.
pub fn enters_attached(what: &Selector) -> bool {
    what.0.iter().any(|pred| match pred {
        Pred::This => true,
        Pred::Subtype(subtype) => matches!(subtype.0.as_str(), "Aura" | "Equipment"),
        _ => false,
    })
}

/// What each event `pattern` waits for binds; more than one for a pattern of several events ("enters or attacks"), whose
/// ability must find what it names in whichever of them happened.
#[must_use]
// One table with a line for each kind of event.
#[allow(clippy::too_many_lines)]
pub fn binds(pattern: &TriggerPattern) -> Vec<Binds> {
    use TriggerPattern as T;
    let one = match pattern {
        T::AnyOf(patterns) => return patterns.iter().flat_map(binds).collect(),
        T::Batch(inner)
        | T::AllPlayers(inner)
        | T::Nth { event: inner, .. }
        | T::Caused { inner, .. }
        | T::R603Exactly { event: inner, .. }
        | T::R6701WhileActivating { inner, .. }
        | T::R109WhileCasting { inner, .. } => return binds(inner),
        T::State { .. } | T::DayNightChanges { .. } => Binds::NOTHING,
        T::R120DealsExactly { .. } => Binds::NOTHING.by_a_dealer(),
        T::PlayerAttacks { .. } => Binds::PLAYER.against_one(),
        T::ZoneChange { what, to, .. }
            if *to == Some(ZoneKind::Battlefield) && enters_attached(what) =>
        {
            Binds::OBJECT.against_one()
        }
        T::ZoneChange { .. }
        | T::ZoneChangeExcept { .. }
        | T::ResolvedToGraveyard { .. }
        | T::AttacksAlone { .. }
        | T::GroupAttacks { .. }
        | T::Unblocked { .. }
        | T::DealtExcess { .. }
        | T::FirstDrawRevealed { .. }
        | T::Tapped { .. }
        | T::TappedNotAttacking { .. }
        | T::Untapped { .. }
        | T::PhasedOut { .. }
        | T::PhasedIn { .. }
        | T::CountersPut { .. }
        | T::CountersRemoved { .. }
        | T::Chapter { .. }
        | T::FinalChapter { .. }
        | T::NthCounterPut { .. }
        | T::Unattached { .. }
        | T::R6401Mentors { .. }
        | T::Ce6Crews { .. }
        | T::R111AbilityTriggered { .. } => Binds::OBJECT,
        T::Milled { per_player, .. } if !per_player => Binds::OBJECT,
        T::Milled { .. }
        | T::PutOnStack { .. }
        | T::R115ChoosesTargets { .. }
        | T::Sacrificed { .. }
        | T::TappedForMana { .. } => Binds::OBJECT_THEN_PLAYER,
        T::BecomesTarget { .. } | T::PlayerBecomesTarget { .. } => {
            Binds::OBJECT_THEN_PLAYER.by_a_dealer()
        }
        T::DealsToughnessDamage { .. } | T::Attached { .. } => Binds::OBJECT.by_a_dealer(),
        T::DealsDamage { to, .. } => recipient(to.as_ref()).by_a_dealer(),
        T::Blocks { .. } => Binds::OBJECT.by_a_dealer().against_one(),
        T::BecomesBlocked { by, once, .. } if !by.is_empty() && !once => {
            Binds::OBJECT.by_a_dealer().against_one()
        }
        T::BecomesBlocked { .. }
        | T::Attacks { .. }
        | T::AttacksPlayer { .. }
        | T::AttacksPlayerOrPlaneswalker { .. }
        | T::GroupAttacksAt { .. }
        | T::Clread17GroupAttacksWalker { .. } => Binds::OBJECT.against_one(),
        // A spell with a single target goes against that target ("targets only a single creature").
        T::SpellCast { what, .. }
            if what.0.iter().any(|pred| {
                matches!(
                    pred,
                    crate::refs::Pred::SingleTarget | crate::refs::Pred::R114TargetsOnlyOne(_)
                )
            }) =>
        {
            Binds::BOTH.against_one()
        }
        T::R1043Loses { .. }
        | T::SpellCast { .. }
        | T::SpellCopied { .. }
        | T::Discarded { .. }
        | T::Cycled { .. }
        | T::Explored { .. }
        | T::Connived { .. }
        | T::BecomesMonstrous { .. }
        | T::BecomesRenowned { .. }
        | T::BecomesCrewed { .. }
        | T::BecomesSaddled { .. }
        | T::Exerted { .. }
        | T::TurnedFaceUp { .. }
        | T::Mutates { .. }
        | T::BecomesLevel { .. }
        | T::Adapted { .. } => Binds::BOTH,
        T::Exploits { .. } => Binds::BOTH.against_one(),
        T::RingTempts { bearer, .. } if !bearer.is_empty() => Binds::BOTH,
        T::Did { action: done, .. } => action(*done),
        T::PlayerAttacked { .. }
        | T::DamagePrevented { .. }
        | T::LifeGained { .. }
        | T::LifeLost { .. }
        | T::Drew { .. }
        | T::PlayerCountersPut { .. }
        | T::Ventured { .. }
        | T::CompletedDungeon { .. }
        | T::Visit {}
        | T::RolledToVisit { .. }
        | T::VisitedAttraction { .. }
        | T::P170bCranked {}
        | T::Prize {}
        | T::PhaseBegins {}
        | T::ClaimedPrize { .. }
        | T::OpenedAttraction { .. }
        | T::DoorUnlocked { .. }
        | T::TakesInitiative { .. }
        | T::BecomesMonarch { .. }
        | T::RingTempts { .. }
        | T::Proliferated { .. }
        | T::DiceRolled { .. }
        | T::CoinFlipWon { .. }
        | T::W15cClashWon { .. }
        | T::Amassed { .. }
        | T::Bolstered { .. }
        | T::Expend { .. }
        | T::W11cCrime { .. }
        | T::R116Dilemma { .. }
        | T::R120RandomAction { .. }
        | T::R120AssistedCast { .. }
        | T::Surveilled { .. }
        | T::R110ThatCombatBegins(_)
        | T::StepBegins { .. } => Binds::PLAYER,
    };
    vec![one]
}

impl Binds {
    /// What is wrong with reading `r` as a player (`Some(true)`), an object (`Some(false)`) or whichever it is (`None`) in
    /// an ability that triggers on this event.
    pub(crate) fn fault(self, r: &Ref, player: Option<bool>) -> Option<&'static str> {
        let nothing = self.objects == Objects::Nothing;
        match (r, player) {
            (Ref::Dealer | Ref::DealerPlayer, _) => {
                (!self.dealer).then_some("the event has no doer")
            }
            (Ref::Against, _) => (!self.against).then_some("the event goes against nothing"),
            // The player it is about, else who controlled the object as it happened ("that player").
            (Ref::TriggeringPlayer, _) => {
                (nothing && !self.player).then_some("the event is about no player")
            }
            (Ref::Triggering, Some(true)) => {
                (!self.player).then_some("the event is about no player")
            }
            (Ref::TriggeringFirst, Some(true)) => {
                (!self.player_first).then_some("the event is about an object first")
            }
            (Ref::TriggeringFirst, Some(false)) => {
                (nothing || self.player_first).then_some("the event is about no object first")
            }
            (Ref::Triggering, Some(false)) => nothing.then_some("the event is about no object"),
            _ => (nothing && !self.player).then_some("the event is about nothing"),
        }
    }
}

/// What the events of a delayed trigger bind inside an ability that waits for `around`: an event about no object leaves
/// the names of that ability's objects standing.
pub(crate) fn carried(own: &[Binds], around: &[Binds]) -> Vec<Binds> {
    own.iter()
        .flat_map(|event| {
            let outer = if event.objects == Objects::Nothing {
                around
            } else {
                &[]
            };
            let kept = outer.iter().map(|outer| Binds {
                player: event.player || outer.player,
                player_first: event.player_first,
                objects: outer.objects,
                ..*event
            });
            let own = outer.is_empty().then_some(*event);
            kept.chain(own)
        })
        .collect()
}
