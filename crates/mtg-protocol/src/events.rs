//! Projecting the engine's event log for one viewer without leaking hidden cards.

use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;

use mtg_core::ids::{ObjectId, PlayerId};
use mtg_engine::abilities::{Cause, PutOnStack};
use mtg_engine::apply_event;
use mtg_engine::choose::Choice;
use mtg_engine::events::{Counted, Event, ZoneCause};
use mtg_engine::manual::{ManualAction, ManualZone};
use mtg_engine::object::{GameObject, ObjectRef};
use mtg_engine::resolve::Shown;
use mtg_engine::setup::GameSetup;
use mtg_engine::snapshot::Snapshot;
use mtg_engine::state::GameState;
use mtg_engine::tokens::{TokenCreated, nothing};
use mtg_engine::triggers::{Triggered, unrevealed_miracle};
use mtg_engine::zones::Zone;
use serde::{Deserialize, Serialize};
use ts_rs::TS;

use crate::diff::{ObjectDiff, diff};
use crate::error::ProtocolError;
use crate::project::{OpenViews, zone_is_visible_in};
use crate::seen::CardsSeen;
use crate::view::{ObjectView, TableView};
use crate::viewer::Viewer;

/// What a viewer learns about an event that moved or revealed hidden cards: who and how many, never which.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
pub enum HiddenEvent {
    /// A player took back a cast or activation they began; which one is theirs to know.
    AnnouncementRewound {
        /// Who took it back.
        player: PlayerId,
    },
    /// A player is asked how often to repeat a loop; the cycle it repeats is the engine's.
    LoopOffered {
        /// Who is asked.
        player: PlayerId,
    },
    /// A player drew a card.
    CardDrawn {
        /// Who drew.
        player: PlayerId,
    },
    /// A card was conjured for a player into a hand or a library.
    CardConjured {
        /// Whose card.
        player: PlayerId,
    },
    /// A player was dealt an opening hand.
    HandDealt {
        /// Who received it.
        player: PlayerId,
        /// Cards dealt.
        count: u32,
    },
    /// An Attraction deck was shuffled; the new order is known to nobody.
    AttractionDeckShuffled {
        /// Owner of the deck.
        player: PlayerId,
    },
    /// A Contraption deck was shuffled; the new order is known to nobody.
    P170bContraptionDeckShuffled {
        /// Owner of the deck.
        player: PlayerId,
    },
    /// A library was shuffled; the new order is known to nobody.
    LibraryShuffled {
        /// Owner of the library.
        player: PlayerId,
    },
    /// A player's graveyard was shuffled into their library in place of losing to an empty library; the new order
    /// is known to nobody.
    LibraryRefilled {
        /// Owner of the library.
        player: PlayerId,
        /// Cards the library holds now.
        count: u32,
    },
    /// A player exiled their hand at a mulligan and drew as many cards (Serum Powder): the exiled cards are public, the
    /// drawn ones are not.
    R115HandExiled {
        /// Who exiled.
        player: PlayerId,
        /// The cards exiled, face up.
        exiled: Vec<ObjectId>,
        /// Cards drawn.
        count: u32,
    },
    /// A player shuffled their hand into their library to mulligan.
    MulliganTaken {
        /// Who mulliganed.
        player: PlayerId,
    },
    /// A player put cards on the bottom of their library.
    CardsBottomed {
        /// Whose cards.
        player: PlayerId,
        /// Cards placed.
        count: u32,
    },
    /// A player put cards beneath the top cards of their library.
    CardsInserted {
        /// Whose cards.
        player: PlayerId,
        /// Cards placed.
        count: u32,
        /// How many cards stay above them.
        below: u32,
    },
    /// A card the viewer could not see left the game with its owner.
    ObjectLeftGame,
    /// A source remembered objects the viewer cannot identify; how many is all that shows.
    Remembered {
        /// Objects added to the slot.
        count: u32,
    },
    /// A player looked at cards in a library; which, only they know.
    LibraryLooked {
        /// Who looked.
        player: PlayerId,
        /// Cards looked at.
        count: u32,
    },
    /// A player looked at the hand of a player; which cards, only those two know.
    HandLooked {
        /// Who looked.
        player: PlayerId,
        /// Whose hand.
        of: PlayerId,
        /// Cards looked at.
        count: u32,
    },
    /// Cards the viewer cannot see (of a hand or a library) were picked at random; how many is all that shows.
    PickedAtRandom {
        /// Cards picked.
        count: u32,
    },
    /// A player found cards by searching; which, only they know until they are revealed.
    CardsFound {
        /// Who searched.
        player: PlayerId,
        /// Cards found.
        count: u32,
    },
    /// A player scried and chose which cards stay on top, which only they know.
    Scried {
        /// Who scried.
        player: PlayerId,
        /// Cards that stay on top.
        top: u32,
        /// Cards put on the bottom.
        bottom: u32,
    },
    /// A player surveilled and chose which cards stay on top, which only they know; the cards put into the graveyard
    /// follow as moves everyone sees.
    Surveilled {
        /// Who surveilled.
        player: PlayerId,
        /// Cards that stay on top.
        top: u32,
        /// Cards put into the graveyard.
        graveyard: u32,
    },
    /// A card moved between zones the viewer cannot see into, so which card is withheld.
    ZoneChanged {
        /// Where it was.
        from: Zone,
        /// Where it went.
        to: Zone,
        /// Why.
        cause: ZoneCause,
    },
    /// A player answered a question about cards the viewer cannot see; the answer is withheld.
    ChoiceMade {
        /// Who answered.
        player: PlayerId,
    },
    /// A step of a resolution that bound or moved cards the viewer cannot see; only where it went on is shown.
    StepDone {
        /// Where the next step runs.
        position: Vec<usize>,
        /// The variable amounts the step worked out, which are public; left out when it counted none.
        #[serde(default, skip_serializing_if = "Vec::is_empty")]
        #[ts(as = "Option<Vec<Counted>>", optional)]
        amounts: Vec<Counted>,
        /// How the step judged a condition on the way the spell was cast, which is public; left out for any other step.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        #[ts(optional)]
        branch: Option<String>,
    },
    /// A triggered ability triggered on a card the viewer cannot see (a card drawn, say): which ability, never the card.
    AbilityTriggered {
        /// The object with the ability, as it was; none while the viewer cannot identify it (a card in a hand).
        #[serde(default, skip_serializing_if = "Option::is_none")]
        #[ts(optional)]
        source: Option<ObjectRef>,
        /// Its index among the rules of the source's card.
        ability: usize,
        /// Who controls it.
        controller: PlayerId,
    },
    /// A triggered ability went on the stack for a card the viewer cannot see.
    AbilityPutOnStack {
        /// The ability's new object.
        object: ObjectId,
        /// The object with the ability, as it was; none while the viewer cannot identify it (a card in a hand).
        #[serde(default, skip_serializing_if = "Option::is_none")]
        #[ts(optional)]
        source: Option<ObjectRef>,
        /// Who controls it.
        controller: PlayerId,
    },
    /// An ability that triggered on a card the viewer cannot see could not be run by the game: which ability, never the card or
    /// its words.
    AbilityLeftToTable {
        /// The object with the ability, as it was; none while the viewer cannot identify it (a card in a hand).
        #[serde(default, skip_serializing_if = "Option::is_none")]
        #[ts(optional)]
        source: Option<ObjectRef>,
        /// Who controls it.
        controller: PlayerId,
    },
    /// A waiting triggered ability was removed; what it triggered on is a card the viewer cannot see.
    TriggerRemoved {
        /// The object with the ability, as it was.
        source: ObjectRef,
        /// Its index among the rules of the source's card.
        ability: usize,
    },
    /// A delayed triggered ability was set up with a card the viewer cannot see among the names it took.
    DelayedTriggerCreated {
        /// The object whose spell or ability set it up.
        source: ObjectRef,
        /// Who controls it.
        controller: PlayerId,
    },
    /// A player moved a card by hand between places the viewer cannot see into, so which card is withheld.
    ManualMove {
        /// Who moved it.
        player: PlayerId,
        /// Where they put it.
        to: ManualZone,
    },
    /// A player put back by hand the top cards of their library they looked at, which only they know.
    ManualArrange {
        /// Who put them back.
        player: PlayerId,
        /// Cards that stay on top.
        top: u32,
        /// Cards put on the bottom.
        bottom: u32,
        /// Cards put into the graveyard.
        graveyard: u32,
    },
    /// A player put by hand a card of their library into their hand, which card withheld.
    ManualTutor {
        /// Who took it.
        player: PlayerId,
    },
}

/// One log event as a viewer sees it; the list stays aligned one-to-one with the log.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
pub enum EventView {
    /// The event exactly as logged.
    Public(Event),
    /// The event with its hidden details removed.
    Hidden(HiddenEvent),
}

/// A run of consecutive events for one viewer and the state they leave behind.
///
/// The batch is self-sufficient: replacing the table, upserting `objects` and dropping `gone` turns
/// the viewer's view before it into their view after it, with no need to interpret `events`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct EventBatch {
    /// Log position of the first event.
    pub from_seq: u64,
    /// The events in log order.
    pub events: Vec<EventView>,
    /// The whole table after the last event; replaces the client's copy.
    // Boxed so that `ServerMessage::Events` does not make every message that large.
    pub table: Box<TableView>,
    /// Visible objects after the batch that are new to the viewer or differ from how they saw them before.
    ///
    /// The batch at `from_seq` 0 lists every visible object, because no view precedes it.
    // An object that equals an earlier one in all but its id crosses the wire as `{id, like}`; the web writes it out as it
    // reads the frame, so its type here is the whole list.
    #[serde(with = "crate::alike")]
    #[ts(as = "Vec<ObjectView>")]
    pub objects: Vec<ObjectView>,
    /// Objects the viewer could see before the batch and cannot see now.
    pub gone: Vec<ObjectId>,
    /// The cards the batch showed the viewer (a reveal, a look) that are hidden from them after it, as they saw them
    /// when shown, and the permanents that came and left within the batch, so the log can name them; left out while there
    /// are none. The client keeps them out of its view.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    #[ts(as = "Option<Vec<ObjectView>>", optional)]
    pub shown: Vec<ObjectView>,
    /// Log events the batch covers without listing them: the iterations of a loop shortcut, which its `LoopRepeated`
    /// event sums up, and what the viewer is not to learn of (a miracle its owner has not revealed). The next batch starts at `from_seq` plus `events` plus this. Left out while zero.
    #[serde(default, skip_serializing_if = "is_zero")]
    #[ts(as = "Option<u64>", optional)]
    pub folded: u64,
}

#[allow(
    clippy::trivially_copy_pass_by_ref,
    reason = "serde passes the field by reference"
)]
const fn is_zero(value: &u64) -> bool {
    *value == 0
}

/// Which of `events` a loop shortcut's summary later in the slice covers: the `events` events right before each
/// `LoopRepeated`.
fn folded_by_loops(events: &[Event]) -> Vec<bool> {
    let mut folded = vec![false; events.len()];
    for (at, event) in events.iter().enumerate() {
        if let Event::LoopRepeated(summary) = event {
            let span = usize::try_from(summary.events).unwrap_or(usize::MAX);
            folded[at.saturating_sub(span)..at].fill(true);
        }
    }
    folded
}

fn count(len: usize) -> u32 {
    u32::try_from(len).unwrap_or(u32::MAX)
}

/// The hidden form of `event` for `viewer`, or `None` when they may see it as logged.
///
/// Every variant is listed so a new event forces a decision about what it reveals.
#[allow(clippy::too_many_lines)]
fn redact(before: &GameState, event: &Event, viewer: Viewer) -> Option<HiddenEvent> {
    // A seat that sees the hand (its own, open hands, a teammate's) is told what is dealt, bottomed or drawn whole.
    let own = |player: &PlayerId| viewer.shares_hand(before, *player);
    match event {
        // A secret choice a permanent keeps is told to its controller alone until a cost reveals it (CR 706).
        Event::R110ChoseSecretly { object, .. } => {
            let chooser = before.object(*object).map(GameObject::controller)?;
            (!viewer.is(chooser)).then_some(HiddenEvent::ChoiceMade { player: chooser })
        }
        // A pick among cards of a hand or a library names them only to a seat that sees them.
        Event::ChosenAtRandom { cards } if cards.iter().any(|card| !knows(before, *card, viewer)) => {
            Some(HiddenEvent::PickedAtRandom {
                count: count(cards.len()),
            })
        }
        Event::LibraryShuffled { player, .. } => {
            Some(HiddenEvent::LibraryShuffled { player: *player })
        }
        Event::AttractionDeckShuffled { player, .. } => {
            Some(HiddenEvent::AttractionDeckShuffled { player: *player })
        }
        Event::P170bContraptionDeckShuffled { player, .. } => {
            Some(HiddenEvent::P170bContraptionDeckShuffled { player: *player })
        }
        Event::LibraryRefilled { player, order } => Some(HiddenEvent::LibraryRefilled {
            player: *player,
            count: count(order.len()),
        }),
        Event::MulliganTaken { player, .. } => Some(HiddenEvent::MulliganTaken { player: *player }),
        Event::R115HandExiled {
            player,
            exiled,
            drawn,
        } if !own(player) => Some(HiddenEvent::R115HandExiled {
            player: *player,
            exiled: exiled.clone(),
            count: count(drawn.len()),
        }),
        Event::HandDealt { player, cards } if !own(player) => Some(HiddenEvent::HandDealt {
            player: *player,
            count: count(cards.len()),
        }),
        Event::CardsBottomed { player, cards } if !own(player) => {
            Some(HiddenEvent::CardsBottomed {
                player: *player,
                count: count(cards.len()),
            })
        }
        Event::CardDrawn { player, .. } if !own(player) => {
            Some(HiddenEvent::CardDrawn { player: *player })
        }
        Event::CardConjured(card) if matches!(card.zone, Zone::Hand(_) | Zone::Library(_)) && !own(&card.owner) => {
            Some(HiddenEvent::CardConjured { player: card.owner })
        }
        // What a player tried and took back is theirs; whoever watches from their side sees no unfinished move either.
        Event::AnnouncementRewound { player, .. } if viewer.watches() || !viewer.is(*player) => {
            Some(HiddenEvent::AnnouncementRewound { player: *player })
        }
        // The cycle it carries can hold a choice among hidden cards; the question itself is the decision.
        Event::LoopOffered(offer) => Some(HiddenEvent::LoopOffered {
            player: offer.player,
        }),
        Event::ObjectLeftGame { object } => {
            (!knows(before, *object, viewer)).then_some(HiddenEvent::ObjectLeftGame)
        }
        // The cards are in a library by now, which nobody sees into: the seat that put them there learned which
        // from the events that moved or showed them, the others learn how many.
        Event::LibraryBottomed { player, cards, .. } => Some(HiddenEvent::CardsBottomed {
            player: *player,
            count: count(cards.len()),
        }),
        Event::LibraryInserted {
            player,
            cards,
            below,
        } => Some(HiddenEvent::CardsInserted {
            player: *player,
            count: count(cards.len()),
            below: *below,
        }),
        // What the effects of spells and abilities make known: some of it is private to a player or to cards.
        Event::LibraryLooked(_)
        | Event::HandLooked(_)
        | Event::CardsFound(_)
        | Event::Scried(_)
        | Event::Surveilled(_)
        | Event::ZoneChanged { .. }
        | Event::Remembered(_)
        | Event::ChoiceMade { .. }
        | Event::StepDone { .. } => redact_effects(before, event, viewer),
        Event::R115Continued { .. } => r115_redact_continued(before, event, viewer),
        // A card moved by hand is named unless it goes between places the viewer cannot see into, as `ZoneChanged` does.
        Event::ManualAction { player, action } => redact_manual(before, *player, action, viewer),
        // A triggered ability can be about a card that only some seats can see.
        Event::AbilityTriggered(_)
        | Event::AbilityPutOnStack(_)
        | Event::AbilityLeftToTable(_)
        | Event::TriggerRemoved { .. }
        | Event::DelayedTriggerCreated(_) => redact_triggers(before, event, viewer),
        // A graveyard is a public zone (CR 404.2): its new order is told to every seat.
        Event::R111GraveyardOrdered { .. }
        | Event::R115HandExiled { .. }
        | Event::HandDealt { .. }
        | Event::CardsBottomed { .. }
        | Event::CardDrawn { .. }
        | Event::FirstPlayerChosen { .. }
        | Event::MulliganPhaseBegan
        | Event::MulliganDeclared { .. }
        | Event::OpeningCardsPlayed { .. }
        | Event::MulliganKept { .. }
        | Event::MulliganPhaseEnded
        | Event::TurnBegan { .. }
        | Event::ExtraTurnAdded { .. }
        | Event::ExtraTurnSkipped { .. }
        | Event::PlayerControlGained { .. }
        | Event::GameRestarted { .. }
        | Event::SpellControlGained { .. }
        | Event::PhasesAdded { .. }
        | Event::StepAdded { .. }
        | Event::StepBegan { .. }
        | Event::NothingToDo { .. }
        | Event::AnnouncementRewound { .. }
        | Event::TookBack { .. }
        | Event::WentBack { .. }
        | Event::ManaUndone { .. }
        | Event::LoopDrawn { .. }
        | Event::LoopRepeated(_)
        | Event::LoopStopped { .. }
        | Event::PriorityGranted { .. }
        | Event::PriorityPassed { .. }
        | Event::LandPlayed { .. }
        | Event::SpellCast { .. }
        | Event::SpellPaid { .. }
        | Event::OptionTaken { .. }
        | Event::SpellResolved { .. }
        | Event::PermanentTapped { .. }
        | Event::PermanentUntapped { .. }
        | Event::PermanentPhasedOut { .. }
        | Event::PermanentPhasedIn { .. }
        | Event::ManaAdded { .. }
        | Event::ManaSpent { .. }
        | Event::ManaPoolEmptied { .. }
        | Event::ManaBurned { .. }
        | Event::LifePaid { .. }
        | Event::CardConjured(_)
        | Event::Sought { .. }
        | Event::DrewFromEmptyLibrary { .. }
        | Event::R109DrawReplaced { .. }
        | Event::CardDiscarded { .. }
        | Event::Cycled { .. }
        | Event::AttackersDeclared { .. }
        | Event::AttackersChosen { .. }
        | Event::AttackChoicesRefused { .. }
        | Event::R5081AttackersChosen { .. }
        | Event::FocusShifted { .. }
        | Event::BandFormed { .. }
        | Event::BlockersDeclared { .. }
        | Event::DamageAssigned { .. }
        | Event::DamageDealt { .. }
        | Event::CombatEnded
        | Event::DamageCleared
        | Event::RemovedFromCombat { .. }
        | Event::R6400Unblocked { .. }
        | Event::R6400Blocks { .. }
        | Event::R115BlockMoved { .. }
        | Event::AttackersBlocked { .. }
        | Event::Regenerated { .. }
        | Event::DamageRemoved { .. }
        | Event::ShieldUsed { .. }
        | Event::DamagePrevented { .. }
        | Event::EffectCreated { .. }
        | Event::EffectExpired { .. }
        | Event::RuleCreated { .. }
        | Event::RuleExpired { .. }
        | Event::CreatureDied { .. }
        | Event::PlayerLost { .. }
        | Event::BecameSpirit { .. }
        | Event::SpiritRevived { .. }
        | Event::PhaseBegan { .. }
        | Event::SchemeSetInMotion { .. }
        | Event::GameEnded { .. }
        // The ability on the stack is public, and so is what was announced for it.
        | Event::AbilityActivated { .. }
        | Event::ManaAbilityActivated { .. }
        | Event::Enlisted { .. }
        | Event::TriggersOrdered { .. }
        | Event::DelayedTriggerExpired { .. }
        | Event::ResolutionBegan { .. }
        | Event::ResolutionEnded { .. }
        | Event::ConditionsFailed { .. }
        | Event::LifeGained { .. }
        | Event::LifeLost { .. }
        | Event::CountersChanged(_)
        | Event::TokenCreated(_)
        | Event::EmblemCreated(_)
        | Event::R6051EmblemEnded { .. }
        | Event::Ventured(_)
        | Event::DungeonCompleted { .. }
        | Event::InitiativeTaken { .. }
        | Event::BecameCopy(_)
        // A copy of a spell or ability on the stack shows what the stack shows of the original, and no more.
        | Event::SpellCopied(_)
        // The copy of a card in exile (an encoded card, face up) and its end show what the exile zone shows.
        | Event::CardCopied(_)
        | Event::CopyCeased { .. }
        | Event::AbilityCopied(_)
        | Event::TargetsChanged(_)
        | Event::R112XChanged { .. }
        | Event::CopyEnded { .. }
        | Event::Entered { .. }
        | Event::Attached { .. }
        | Event::ChosenAsAttached { .. }
        | Event::R110ChoiceRevealed { .. }
        | Event::R111ChoiceKept { .. }
        | Event::R112Grouped { .. }
        | Event::PilesReopened { .. }
        | Event::AttachedToPlayer { .. }
        | Event::Unattached { .. }
        | Event::Paired { .. }
        | Event::Unpaired { .. }
        | Event::JoinedAttack { .. }
        | Event::AttackRedirected { .. }
        | Event::Transformed { .. }
        | Event::Flipped { .. }
        | Event::Prepared { .. }
        | Event::Unprepared { .. }
        | Event::Suspected { .. }
        | Event::Unsuspected { .. }
        | Event::P170aSectorsAssigned { .. }
        | Event::P170bAssembled { .. }
        | Event::P170bSprocketMoved { .. }
        | Event::P170bCranked { .. }
        | Event::P170bReassembled { .. }
        | Event::P170aSectorsLost
        | Event::Solved { .. }
        | Event::Harnessed { .. }
        | Event::DayNightChanged { .. }
        | Event::MonarchChanged { .. }
        | Event::CitysBlessingGained { .. }
        | Event::EnduringStoryGained { .. }
        | Event::SpeedChanged { .. }
        | Event::RadiationBegan { .. }
        | Event::Ce8WorldsTogether { .. }
        | Event::Ce8GraveTogether { .. }
        | Event::RingTempted { .. }
        | Event::RingBearerLost { .. }
        | Event::Learned { .. }
        | Event::EvidenceCollected { .. }
        | Event::Investigated { .. }
        | Event::Bent { .. }
        | Event::IgnoredEffect { .. }
        | Event::R112UntapTypeChosen { .. }
        | Event::Discovered { .. }
        | Event::DreadManifested { .. }
        | Event::GiftGiven { .. }
        | Event::R6401Mentored { .. }
        | Event::UpkeepSettled { .. }
        | Event::Foraged { .. }
        | Event::R115CountersPutBy { .. }
        | Event::DieRolled { .. }
        | Event::R6402DieChanged { .. }
        | Event::R706DiceRerolled { .. }
        | Event::R706DieIgnored { .. }
        | Event::R706VisitAsks { .. }
        | Event::R509PilesAssigned { .. }
        | Event::RolledToVisit { .. }
        | Event::PrizeClaimed { .. }
        | Event::StickerSheetsChosen { .. }
        | Event::StickerPut { .. }
        | Event::CoinFlipped { .. }
        // A roll by hand is told to every seat, as a spell's roll is.
        | Event::ManualRolled { .. }
        // A by-hand line comes due only on a permanent, which every seat sees.
        | Event::ByHandDue(_)
        | Event::Clashed { .. }
        | Event::VotesFinished { .. }
        | Event::Proliferated { .. }
        | Event::Explored { .. }
        | Event::Connived { .. }
        | Event::Exerted { .. }
        | Event::ExertEnded { .. }
        | Event::Amassed { .. }
        | Event::Monstrous { .. }
        | Event::Devoured { .. }
        | Event::Renowned { .. }
        | Event::Exploited { .. }
        | Event::Fought { .. }
        | Event::Crewed { .. }
        | Event::ClassLevelGained { .. }
        | Event::TurnedFaceUp { .. }
        | Event::TurnedFaceDown { .. }
        // The listed characteristics are public, and the noted name was a card every seat saw in a graveyard.
        | Event::R6008Listed(_)
        // A card turned face up in exile is public from then on; a kept spell is the spell every seat saw on the stack.
        | Event::R406TurnedUp { .. }
        | Event::R707Kept(_)
        | Event::R707PutBack { .. }
        // Which permanent is public; what it is, the view tells the looker alone (`may_look_at`).
        | Event::FaceDownLooked { .. }
        // The color of a commander is public, as the card is.
        | Event::CommanderColorChosen { .. }
        | Event::ColorsCircled { .. }
        | Event::DoorUnlocked { .. }
        | Event::DoorLocked { .. }
        | Event::Mutated { .. }
        // The melded card and both of its cards are public on the battlefield.
        | Event::Melded(_)
        // The cards of a merged permanent are public on the battlefield, and so is where one goes.
        | Event::CardParted { .. }
        | Event::Adapted { .. }
        | Event::Bolstered { .. }
        | Event::CommanderStayed { .. }
        | Event::CompanionRevealed { .. }
        | Event::CompanionBrought { .. }
        // A pick at random among cards the viewer sees.
        | Event::ChosenAtRandom { .. }
        // Players are public.
        | Event::PlayersChosenAtRandom { .. }
        | Event::KindChosenAtRandom { .. }
        // The card is revealed to every seat as it is drawn.
        | Event::FirstDrawRevealed { .. }
        // That a player failed to draw is public.
        | Event::FailedDrawsChecked { .. }
        | Event::Revealed(_) => None,
    }
}

/// The hidden form of a manual action: a card moved between places the viewer cannot see into is not named, as the
/// `ZoneChanged` that follows is not, and the cards a seat puts back on its library or takes from it into its hand are
/// its own to know; no other action names a card the viewer cannot see.
fn redact_manual(
    before: &GameState,
    player: PlayerId,
    action: &ManualAction,
    viewer: Viewer,
) -> Option<HiddenEvent> {
    if let ManualAction::ArrangeTop {
        top,
        bottom,
        graveyard,
    } = action
    {
        return (!viewer.is(player)).then(|| HiddenEvent::ManualArrange {
            player,
            top: count(top.len()),
            bottom: count(bottom.len()),
            graveyard: count(graveyard.len()),
        });
    }
    if let ManualAction::Tutor { .. } = action {
        return (!viewer.is(player)).then_some(HiddenEvent::ManualTutor { player });
    }
    let ManualAction::Move { object, to } = action else {
        return None;
    };
    let moved = before.object(*object)?;
    let from_known = identified_in(before, *object, moved.zone(), viewer);
    let goes_unseen = !zone_is_visible_in(before, to.zone(moved.owner()), viewer);
    (!from_known && goes_unseen).then_some(HiddenEvent::ManualMove { player, to: *to })
}

/// The hidden form of the steps of a replacement that go on as part of the resolution: a step, when a card they bound or
/// an object they moved away is not open to the viewer.
fn r115_redact_continued(before: &GameState, event: &Event, viewer: Viewer) -> Option<HiddenEvent> {
    let Event::R115Continued {
        position,
        bound,
        snapshots,
        ..
    } = event
    else {
        return None;
    };
    let unseen = !bound
        .iter()
        .flat_map(|(_, targets)| targets)
        .filter_map(|target| target.object())
        .all(|object| knows(before, object.id, viewer))
        || !snapshots
            .iter()
            .all(|shot| snapshot_known(before, shot, viewer));
    unseen.then(|| HiddenEvent::StepDone {
        position: position.clone(),
        amounts: Vec::new(),
        branch: None,
    })
}

/// Whether the viewer is not told an answer. Whoever answers knows it; the others know it when everything it names is
/// open to them, and never for a vote cast face down: the vote that is done shows the tally.
fn answer_hidden(before: &GameState, player: PlayerId, choice: &Choice, viewer: Viewer) -> bool {
    if viewer.is(player) {
        return choice
            .objects()
            .iter()
            .any(|card| viewer.kept_secret(before, *card));
    }
    matches!(choice, Choice::Vote(_) | Choice::SecretNumber(_))
        || !choice.objects().iter().all(|id| knows(before, *id, viewer))
}

/// The hidden form of an event of the effect pipeline that may name cards or learn a player something private.
fn redact_effects(before: &GameState, event: &Event, viewer: Viewer) -> Option<HiddenEvent> {
    // A player who hides keeps their cards from a spectator beside whoever looked at them, too.
    let kept = |cards: &[ObjectId]| cards.iter().any(|card| viewer.kept_secret(before, *card));
    match event {
        // What a player learned by looking is theirs alone.
        Event::LibraryLooked(looked) if !viewer.is(looked.player) || kept(&looked.cards) => {
            Some(HiddenEvent::LibraryLooked {
                player: looked.player,
                count: count(looked.cards.len()),
            })
        }
        // The owner of a hand knows what is in it; nobody else learns it but the looker.
        Event::HandLooked(looked)
            if (!viewer.is(looked.player) && !viewer.is(looked.of)) || kept(&looked.cards) =>
        {
            Some(HiddenEvent::HandLooked {
                player: looked.player,
                of: looked.of,
                count: count(looked.cards.len()),
            })
        }
        // A search of a zone the viewer sees into (a graveyard, a hand with open hands) tells the viewer which cards.
        Event::CardsFound(found)
            if (!viewer.is(found.player) || kept(&found.cards))
                && !zone_is_visible_in(before, found.zone, viewer) =>
        {
            Some(HiddenEvent::CardsFound {
                player: found.player,
                count: count(found.cards.len()),
            })
        }
        // A memory of cards the viewer cannot see names no id, as `ZoneChanged` names none.
        Event::Remembered(change)
            if !change
                .objects
                .iter()
                .all(|object| knows(before, object.id, viewer)) =>
        {
            Some(HiddenEvent::Remembered {
                count: count(change.objects.len()),
            })
        }
        Event::Scried(scried)
            if !viewer.is(scried.player) || kept(&scried.top) || kept(&scried.bottom) =>
        {
            Some(HiddenEvent::Scried {
                player: scried.player,
                top: count(scried.top.len()),
                bottom: count(scried.bottom.len()),
            })
        }
        Event::Surveilled(surveilled)
            if !viewer.is(surveilled.player)
                || kept(&surveilled.top)
                || kept(&surveilled.graveyard) =>
        {
            Some(HiddenEvent::Surveilled {
                player: surveilled.player,
                top: count(surveilled.top.len()),
                graveyard: count(surveilled.graveyard.len()),
            })
        }
        // A card that moves between places the viewer cannot see into is not told apart, and neither is one that
        // lies face down at either end and that the viewer may not look at.
        Event::ZoneChanged {
            object,
            from,
            to,
            cause,
        } if !identified_in(before, *object, *from, viewer)
            && (!zone_is_visible_in(before, *to, viewer)
                || !arrives_known(before, *object, *cause, viewer)) =>
        {
            Some(HiddenEvent::ZoneChanged {
                from: *from,
                to: *to,
                cause: *cause,
            })
        }
        Event::ChoiceMade { player, choice } if answer_hidden(before, *player, choice, viewer) => {
            Some(HiddenEvent::ChoiceMade { player: *player })
        }
        // A step is shown whole when every card it bound and every object it moved away is open to the viewer.
        Event::StepDone {
            position,
            bound,
            snapshots,
            amounts,
            branch,
        } if !bound
            .iter()
            .flat_map(|(_, targets)| targets)
            .filter_map(|target| target.object())
            .all(|object| knows(before, object.id, viewer))
            || !snapshots
                .iter()
                .all(|shot| snapshot_known(before, shot, viewer)) =>
        {
            Some(HiddenEvent::StepDone {
                position: position.clone(),
                amounts: amounts.clone(),
                branch: branch.clone(),
            })
        }
        _ => None,
    }
}

/// The hidden form of an event about a triggered ability, when what it triggered on is a card the viewer cannot see.
///
/// A card is judged by the zone it is in as the event happens and by the zone it was in when it was photographed for
/// the ability, so a card drawn is hidden from the other seats whether or not it has been played since.
fn redact_triggers(before: &GameState, event: &Event, viewer: Viewer) -> Option<HiddenEvent> {
    let unseen_cause = |cause: &Cause| {
        cause
            .snapshots
            .iter()
            .any(|shot| !snapshot_known(before, shot, viewer))
            || cause
                .subjects
                .iter()
                .chain(cause.bound.iter().flat_map(|(_, named)| named))
                .filter_map(|subject| subject.object())
                .any(|object| !knows(before, object.id, viewer))
            || cause
                .source
                .is_some_and(|object| !knows(before, object.id, viewer))
    };
    // The source is named only to a viewer who can identify it: a card in a hand stays unnamed.
    let seen = |source: ObjectRef| knows(before, source.id, viewer).then_some(source);
    match event {
        Event::AbilityTriggered(t)
            if !snapshot_known(before, &t.snapshot, viewer) || unseen_cause(&t.cause) =>
        {
            Some(HiddenEvent::AbilityTriggered {
                source: seen(t.source),
                ability: t.ability,
                controller: t.controller,
            })
        }
        Event::AbilityPutOnStack(put)
            if put.cause.as_ref().is_some_and(|cause| {
                !snapshot_known(before, &put.snapshot, viewer) || unseen_cause(cause)
            }) =>
        {
            Some(HiddenEvent::AbilityPutOnStack {
                object: put.object,
                source: seen(put.source),
                controller: put.controller,
            })
        }
        Event::TriggerRemoved {
            source,
            ability,
            cause,
            ..
        } if unseen_cause(cause) => Some(HiddenEvent::TriggerRemoved {
            source: *source,
            ability: *ability,
        }),
        // The ability that fails is the one resolving; it is hidden as it was when it went on the stack.
        Event::AbilityLeftToTable(left)
            if before
                .resolving()
                .and_then(|resolving| before.object(resolving.object()))
                .and_then(GameObject::ability)
                .is_some_and(|ability| {
                    ability.cause().is_some_and(|cause| {
                        !snapshot_known(before, ability.snapshot(), viewer) || unseen_cause(cause)
                    })
                }) =>
        {
            Some(HiddenEvent::AbilityLeftToTable {
                source: seen(left.source),
                controller: left.controller,
            })
        }
        Event::DelayedTriggerCreated(created)
            if !snapshot_known(before, &created.snapshot, viewer)
                || created
                    .bindings
                    .iter()
                    .flat_map(|(_, targets)| targets)
                    .filter_map(|target| target.object())
                    .any(|object| !knows(before, object.id, viewer)) =>
        {
            Some(HiddenEvent::DelayedTriggerCreated {
                source: created.source,
                controller: created.controller,
            })
        }
        _ => None,
    }
}

/// Whether `viewer` may identify the object in the state it is in before the event; an object that is not
/// there is not known.
pub(crate) fn knows(before: &GameState, object: ObjectId, viewer: Viewer) -> bool {
    before
        .object(object)
        .is_some_and(|o| identified_in(before, object, o.zone(), viewer))
        || viewer.is_shown(before, object)
}

/// Whether the zone `zone` is open to `viewer` and no face-down rule hides the object `object` there from them.
fn identified_in(before: &GameState, object: ObjectId, zone: Zone, viewer: Viewer) -> bool {
    zone_is_visible_in(before, zone, viewer) && viewer.may_look_at(before, object)
}

/// Whether `viewer` can tell which card arrives from a move for `cause`: not when it lies face down after the move and
/// they may not look at it.
fn arrives_known(before: &GameState, object: ObjectId, cause: ZoneCause, viewer: Viewer) -> bool {
    cause.face_down(before.turn().number()).is_none_or(|how| {
        before.object(object).is_some_and(|o| {
            // A manifested card is controlled by the player who manifested it, whose library it may not be.
            let controller = cause.enters_under().unwrap_or(o.controller());
            viewer.may_look_as(before, how, o.owner(), controller)
        })
    })
}

/// Whether `viewer` could identify the object a snapshot describes where it was photographed.
fn snapshot_known(before: &GameState, shot: &Snapshot, viewer: Viewer) -> bool {
    zone_is_visible_in(before, shot.zone, viewer)
        && shot.face_down.is_none_or(|how| {
            how.shows_characteristics()
                || viewer.may_look_as(before, how, shot.owner, shot.controller)
        })
}

/// Projects `events` (which `before` has not yet seen) for each of `viewers`, one batch per viewer.
///
/// `from_seq` is the log position of the first event. The events are folded over a copy of
/// `before` once, so hidden-ness is judged against the zone each object was in at that moment.
/// What changed is read off each viewer's view of `before` and of the folded state, never guessed
/// from the events: a continuous effect can change an object that no event names.
pub fn project_events(
    before: &GameState,
    events: &[Event],
    viewers: &[impl Into<Viewer> + Copy],
    from_seq: u64,
) -> Result<Vec<EventBatch>, ProtocolError> {
    let viewers: Vec<Viewer> = viewers.iter().map(|viewer| (*viewer).into()).collect();
    project_after(
        before,
        None,
        events,
        &viewers,
        from_seq,
        &mut KeptViews::default(),
    )
}

/// What each viewer saw of a game where the last batches ended, kept for the next ones, whose state before is that state.
/// It holds one view for each viewer of those batches and depends on the log up to there alone: whoever cuts the log
/// forgets it ([`KeptViews::forget`]).
#[derive(Debug, Clone, Default)]
pub struct KeptViews {
    /// The log position the views are of.
    at: u64,
    seen: BTreeMap<Viewer, Arc<Vec<Arc<ObjectView>>>>,
    /// The cards of the decks everybody has seen, which moves on with every move it is of.
    cards: Option<Arc<CardsSeen>>,
}

impl KeptViews {
    /// Forgets every view: the log was cut or another one took its place.
    pub fn forget(&mut self) {
        self.seen.clear();
        self.cards = None;
    }

    /// The cards of the decks everybody has seen in the game `setup` once its `events` happened: those kept if they are
    /// of that place in the log, else read from the log.
    pub fn cards_seen(
        &mut self,
        setup: &GameSetup,
        events: &[Event],
    ) -> Result<Arc<CardsSeen>, ProtocolError> {
        let at = events.len() as u64;
        if let Some(kept) = self.cards.as_ref().filter(|kept| kept.at() == at) {
            return Ok(Arc::clone(kept));
        }
        let read = Arc::new(CardsSeen::of_log(setup, events)?);
        self.cards = Some(Arc::clone(&read));
        Ok(read)
    }

    /// The view `viewer` had at `from_seq`, if it was kept.
    fn of(&self, viewer: Viewer, from_seq: u64) -> Option<Arc<Vec<Arc<ObjectView>>>> {
        (self.at == from_seq)
            .then(|| self.seen.get(&viewer).map(Arc::clone))
            .flatten()
    }
}

/// [`project_events`] for a move of a running game: `after` is the engine's state once `events` happened, if there is one,
/// whose layers it may hold already, and `kept` what the viewers saw at the end of the move before, which this move's end replaces.
pub fn project_move(
    before: &GameState,
    after: Option<&GameState>,
    events: &[Event],
    viewers: &[impl Into<Viewer> + Copy],
    from_seq: u64,
    kept: &mut KeptViews,
) -> Result<Vec<EventBatch>, ProtocolError> {
    let viewers: Vec<Viewer> = viewers.iter().map(|viewer| (*viewer).into()).collect();
    project_after(before, after, events, &viewers, from_seq, kept)
}

/// [`project_events`], the views of the state after read off `after` when it is given, else off the folded copy.
fn project_after(
    before: &GameState,
    after: Option<&GameState>,
    events: &[Event],
    viewers: &[Viewer],
    from_seq: u64,
    kept: &mut KeptViews,
) -> Result<Vec<EventBatch>, ProtocolError> {
    let seen: Vec<Arc<Vec<Arc<ObjectView>>>> = {
        let _kept = before.keep_readings();
        let views = OpenViews::of(before);
        viewers
            .iter()
            .map(|viewer| {
                kept.of(*viewer, from_seq)
                    .unwrap_or_else(|| Arc::new(views.seen_by(*viewer)))
            })
            .collect()
    };
    let mut state = before.clone();
    let mut cards = kept.cards.take().filter(|cards| cards.at() == from_seq);
    let folded = fold_for(
        &mut state,
        events,
        viewers,
        cards.as_mut().map(Arc::make_mut),
    )?;
    let state = after.unwrap_or(&state);
    let _readings = state.keep_readings();
    let views = OpenViews::of(state);
    kept.at = from_seq + events.len() as u64;
    if let Some(cards) = &mut cards {
        Arc::make_mut(cards).reach(kept.at);
    }
    kept.cards = cards;
    kept.seen.clear();
    Ok(viewers
        .iter()
        .zip(folded.views)
        .zip(folded.sightings)
        .zip(folded.skipped)
        .zip(seen)
        .map(|((((viewer, events), sighted), skipped), seen)| {
            let (batch, now) =
                finish_batch(&views, *viewer, from_seq, skipped, events, sighted, &seen);
            kept.seen.insert(*viewer, Arc::new(now));
            batch
        })
        .collect())
}

/// Projects consecutive steps of a log for one or more viewers, folding one state through them once: each step gets the
/// batches [`project_events`] gives for it from the state before it, and each viewer's view of the state after a step is
/// kept as the next one's view before, so it is worked out once.
pub struct StepProjector {
    state: GameState,
    viewers: Vec<Viewer>,
    /// What each of `viewers` sees of `state`.
    seen: Vec<Vec<Arc<ObjectView>>>,
    from_seq: u64,
}

impl StepProjector {
    /// A projector for `viewers` from `state`, the state before the event at log position `from_seq`.
    pub fn new(state: GameState, viewers: Vec<impl Into<Viewer>>, from_seq: u64) -> StepProjector {
        let viewers: Vec<Viewer> = viewers.into_iter().map(Into::into).collect();
        let seen = {
            let _readings = state.keep_readings();
            let views = OpenViews::of(&state);
            viewers
                .iter()
                .map(|viewer| views.seen_by(*viewer))
                .collect()
        };
        StepProjector {
            state,
            viewers,
            seen,
            from_seq,
        }
    }

    /// The state after the steps folded in so far.
    pub fn state(&self) -> &GameState {
        &self.state
    }

    /// The batches of the next step, `events`, folded in: one for each viewer, in their order.
    pub fn step(&mut self, events: &[Event]) -> Result<Vec<EventBatch>, ProtocolError> {
        let folded = fold_for(&mut self.state, events, &self.viewers, None)?;
        let _readings = self.state.keep_readings();
        let views = OpenViews::of(&self.state);
        let batches = self
            .viewers
            .iter()
            .zip(&mut self.seen)
            .zip(folded.views)
            .zip(folded.sightings)
            .zip(folded.skipped)
            .map(|((((viewer, seen), events), sighted), skipped)| {
                let (batch, now) = finish_batch(
                    &views,
                    *viewer,
                    self.from_seq,
                    skipped,
                    events,
                    sighted,
                    seen,
                );
                *seen = now;
                batch
            })
            .collect();
        self.from_seq += events.len() as u64;
        Ok(batches)
    }
}

/// A public event as the clients read it, without what each of hundreds of tokens would send again: what a token is stands
/// in its object's view, and what a trigger saw of the objects of its event is the engine's to read.
fn told(event: &Event) -> Event {
    match event {
        Event::TokenCreated(token) => Event::TokenCreated(TokenCreated {
            definition: nothing(),
            name: token.name.clone(),
            ..*token
        }),
        Event::AbilityTriggered(trigger) => Event::AbilityTriggered(Box::new(Triggered {
            cause: untold(&trigger.cause),
            ..(**trigger).clone()
        })),
        Event::AbilityPutOnStack(put) => Event::AbilityPutOnStack(Box::new(PutOnStack {
            cause: put.cause.as_ref().map(untold),
            ..(**put).clone()
        })),
        _ => event.clone(),
    }
}

/// The cause of a trigger without the snapshots of its objects.
fn untold(cause: &Cause) -> Cause {
    Cause {
        snapshots: Vec::new(),
        ..cause.clone()
    }
}

/// What folding a batch's events tells each viewer: the events as each sees them and the cards shown to each.
struct Folded {
    views: Vec<Vec<EventView>>,
    sightings: Vec<Vec<ObjectView>>,
    /// How many events each viewer's list leaves out: those a loop's summary stands for and those the viewer is not to
    /// learn of.
    skipped: Vec<u64>,
}

/// Folds `events` into `state`, judging each against the state just before it for each of `viewers`, and notes in `cards`
/// what each showed everybody.
fn fold_for(
    state: &mut GameState,
    events: &[Event],
    viewers: &[Viewer],
    mut cards: Option<&mut CardsSeen>,
) -> Result<Folded, ProtocolError> {
    let mut views: Vec<Vec<EventView>> = viewers.iter().map(|_| Vec::new()).collect();
    let mut sightings: Vec<Vec<ObjectView>> = viewers.iter().map(|_| Vec::new()).collect();
    let mut known = shown_now(state);
    let folded = folded_by_loops(events);
    let looped = u64::try_from(folded.iter().filter(|folded| **folded).count()).unwrap_or(u64::MAX);
    let mut skipped = vec![looped; viewers.len()];
    let mut entered: BTreeSet<ObjectId> = BTreeSet::new();
    for (event, folded) in events.iter().zip(&folded) {
        // A permanent that comes and goes within the batch is in the view neither before it nor after it, and the
        // log still names it: it is sighted as it leaves.
        match event {
            Event::Entered { object, .. } => {
                entered.insert(*object);
            }
            Event::TokenCreated(token) => {
                entered.insert(token.object);
            }
            Event::ZoneChanged {
                object,
                from: Zone::Battlefield,
                ..
            } if !*folded && entered.remove(object) => {
                for (list, viewer) in sightings.iter_mut().zip(viewers) {
                    if !list.iter().any(|seen| seen.id == *object) {
                        list.extend(ObjectView::of(state, *viewer, *object));
                    }
                }
            }
            _ => {}
        }
        // A loop's iterations reach the client as its summary alone: the table and object diff carry their result.
        if *folded {
            apply_event(state, event)?;
            if let Some(cards) = cards.as_deref_mut() {
                cards.note(state, event);
            }
            continue;
        }
        for (list, viewer) in views.iter_mut().zip(viewers) {
            list.push(match redact(state, event, *viewer) {
                Some(hidden) => EventView::Hidden(hidden),
                None => EventView::Public(told(event)),
            });
        }
        let leaving = unrevealed_miracle(state, event);
        apply_event(state, event)?;
        if let Some(cards) = cards.as_deref_mut() {
            cards.note(state, event);
        }
        // Whether to reveal a miracle is its owner's to decide, so the others are not told that one triggered.
        if let Some(card) = leaving.or_else(|| unrevealed_miracle(state, event)) {
            for ((list, viewer), skipped) in views.iter_mut().zip(viewers).zip(&mut skipped) {
                if !knows(state, card, *viewer) {
                    list.pop();
                    *skipped += 1;
                }
            }
        }
        record_sightings(state, &mut known, viewers, &mut sightings);
    }
    Ok(Folded {
        views,
        sightings,
        skipped,
    })
}

/// The batch of `viewer` for a batch folded into `state`, whose view before it was `seen`, with its view of `state`.
fn finish_batch(
    views: &OpenViews<'_>,
    viewer: Viewer,
    from_seq: u64,
    skipped: u64,
    events: Vec<EventView>,
    sighted: Vec<ObjectView>,
    seen: &[Arc<ObjectView>],
) -> (EventBatch, Vec<Arc<ObjectView>>) {
    let now = views.seen_by(viewer);
    // Nothing precedes the first batch, so a client that joined before the game starts needs every object.
    let ObjectDiff { objects, gone } = diff(seen, &now, from_seq == 0);
    let shown = sighted
        .into_iter()
        .filter(|card| !now.iter().any(|object| object.id == card.id))
        .collect();
    let batch = EventBatch {
        from_seq,
        events,
        table: Box::new(TableView::of(views.state(), viewer)),
        objects,
        gone,
        shown,
        folded: skipped,
    };
    (batch, now)
}

/// How many of the latest events a [`ServerMessage::Snapshot`](crate::ServerMessage::Snapshot) carries as `log`.
pub const SNAPSHOT_LOG: usize = 500;

/// `events` as `viewer` sees them, judged against `before` (the state ahead of the first one) and folded forward, so
/// each event is as hidden as it was when it happened; the same views `project_events` gives for that viewer.
///
/// A client that joins late reads the log of the game so far from this, since the batches it missed are not resent.
pub fn project_log(
    before: &GameState,
    events: &[Event],
    viewer: impl Into<Viewer>,
) -> Result<Vec<EventView>, ProtocolError> {
    fold_views(before, events, viewer.into(), |_| {}).map(|(views, _, _)| views)
}

/// How many names a snapshot's log window carries at most; the oldest objects go first.
pub const SNAPSHOT_NAMES: usize = 600;

/// The name of an object that the log window of a snapshot may mention and the snapshot's state no longer shows.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct LogName {
    /// The object.
    pub object: ObjectId,
    /// The name the viewer read on it while it was in sight.
    pub name: String,
}

/// Where the attachment of one attach event of a snapshot's log window hung just before it: a permanent, a player, or
/// neither (it hung on nothing).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct LogHost {
    /// Index in the window's `log` of the attach event.
    pub at: u32,
    /// The permanent it hung on, when the seat knew it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub card: Option<ObjectId>,
    /// The player it hung on.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub player: Option<PlayerId>,
}

/// The log window of a snapshot with the names it needs.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LogWindow {
    /// The old host of each attach event of `log` the seat can read it for, by index into `log`.
    pub hosts: Vec<LogHost>,
    /// The events as [`project_log`] gives them.
    pub log: Vec<EventView>,
    /// Objects the viewer had in sight at some point of the window that the state after it shows by no name (a token
    /// that died, a card put away), by object id, at most [`SNAPSHOT_NAMES`]; nothing the viewer never saw.
    pub names: Vec<LogName>,
}

/// [`project_log`] with the names of the objects the viewer saw during the window and cannot read in the state after it,
/// so that a client that rebuilds its log from a snapshot can still say which card a line is about.
///
/// A name is the one [`ObjectView::of`] gives while the viewer may identify the object, so a card that stays hidden
/// from them is never named.
pub fn project_window(
    before: &GameState,
    events: &[Event],
    viewer: impl Into<Viewer>,
) -> Result<LogWindow, ProtocolError> {
    let viewer = viewer.into();
    let mut names = BTreeMap::new();
    note_names(before, viewer, &mut names);
    let (log, state, hosts) = fold_views(before, events, viewer, |state| {
        note_names(state, viewer, &mut names);
    })?;
    for shown in OpenViews::of(&state).seen_by(viewer) {
        if !shown.name.is_empty() {
            names.remove(&shown.id);
        }
    }
    while names.len() > SNAPSHOT_NAMES {
        names.pop_first();
    }
    let names = names
        .into_iter()
        .map(|(object, name)| LogName { object, name })
        .collect();
    Ok(LogWindow { hosts, log, names })
}

/// The views of `events` for `viewer`, each judged against the state ahead of it, and the state after the last one;
/// `after_each` sees the state after every event. The third part is the old host of each public attach event, judged
/// against what `viewer` may identify.
fn fold_views(
    before: &GameState,
    events: &[Event],
    viewer: Viewer,
    mut after_each: impl FnMut(&GameState),
) -> Result<(Vec<EventView>, GameState, Vec<LogHost>), ProtocolError> {
    let mut state = before.clone();
    let mut views = Vec::with_capacity(events.len());
    let mut hosts = Vec::new();
    for event in events {
        let hidden = redact(&state, event, viewer);
        if hidden.is_none() {
            hosts.extend(old_host(&state, event, viewer, views.len()));
        }
        views.push(match hidden {
            Some(hidden) => EventView::Hidden(hidden),
            None => EventView::Public(told(event)),
        });
        apply_event(&mut state, event)?;
        after_each(&state);
    }
    Ok((views, state, hosts))
}

/// Where the attachment of `event` (at `at` in the log) hangs in `state`, ahead of it; none for another event or for a
/// permanent `viewer` may not identify.
fn old_host(state: &GameState, event: &Event, viewer: Viewer, at: usize) -> Option<LogHost> {
    let (Event::Attached { object, .. } | Event::AttachedToPlayer { object, .. }) = event else {
        return None;
    };
    let card = state.host_of(*object);
    if card.is_some_and(|host| !knows(state, host, viewer)) {
        return None;
    }
    Some(LogHost {
        at: u32::try_from(at).ok()?,
        card,
        player: state.player_host_of(*object),
    })
}

/// Adds the name of every object `viewer` may identify in `state` that is not named yet.
fn note_names(state: &GameState, viewer: Viewer, names: &mut BTreeMap<ObjectId, String>) {
    for object in state.objects() {
        let id = object.id();
        if names.contains_key(&id) || !knows(state, id, viewer) {
            continue;
        }
        if let Some(name) = ObjectView::name_of(state, viewer, id).filter(|name| !name.is_empty()) {
            names.insert(id, name);
        }
    }
}

/// The cards the resolution in progress has shown so far, and to whom.
fn shown_now(state: &GameState) -> Vec<Shown> {
    state
        .resolving()
        .map_or_default(|resolving| resolving.shown().to_vec())
}

/// Adds to each viewer's sightings the cards shown to them since `known`, as they see them now (the first sighting of
/// a card is kept), and moves `known` on.
fn record_sightings(
    state: &GameState,
    known: &mut Vec<Shown>,
    viewers: &[Viewer],
    sightings: &mut [Vec<ObjectView>],
) {
    let now = shown_now(state);
    for shown in now.iter().filter(|shown| !known.contains(shown)) {
        for (list, viewer) in sightings.iter_mut().zip(viewers) {
            let id = shown.card.id;
            if shown.to.is_some_and(|seat| !viewer.is(seat))
                || list.iter().any(|seen| seen.id == id)
            {
                continue;
            }
            list.extend(ObjectView::of(state, *viewer, id));
        }
    }
    *known = now;
}

#[cfg(test)]
mod tests {
    //! Goal: every event of the effect pipeline has its visibility decided: what a player learns by looking or by choosing among cards the others cannot see is shown to that player only (the others get counts or the position), a card moving between places nobody can see into is not named, and everything else is public.
    #![allow(clippy::unwrap_used, clippy::expect_used)]

    use mtg_cards::trigger::TriggerPattern;
    use mtg_cards::value::CounterKind;
    use mtg_core::ids::ObjectId;
    use mtg_engine::abilities::{Cause, PutOnStack};
    use mtg_engine::choose::{Choice, Choices, CoinSide, Target};
    use mtg_engine::counters::CountersChanged;
    use mtg_engine::events::{ResolutionOutcome, ZoneCause};
    use mtg_engine::library::{
        CardsFound, HandLooked, LibraryLooked, Revealed, Scried, Surveilled,
    };
    use mtg_engine::object::GameObject;
    use mtg_engine::snapshot::snapshot;
    use mtg_engine::tokens::TokenCreated;
    use mtg_engine::triggers::{DelayedCreated, DelayedId, Triggered};
    use mtg_testkit::cards::{bear, forest, free_creature, giant};
    use mtg_testkit::{Scenario, ready};

    use super::*;

    const OWNER: PlayerId = PlayerId(0);
    const OTHER: PlayerId = PlayerId(1);

    /// Seat 0 has a card in hand and one in the library, and a creature on the battlefield; seat 1 has a creature too.
    struct Table {
        state: GameState,
        hand: ObjectId,
        library: ObjectId,
        creature: ObjectId,
    }

    fn table() -> Table {
        let state = Scenario::new(2)
            .hand(0, [bear()])
            .library(0, [giant(), forest()])
            .battlefield(0, [ready(free_creature("Mine", 1, 1))])
            .battlefield(1, [ready(free_creature("Theirs", 2, 2))])
            .build()
            .unwrap()
            .state()
            .clone();
        let hand = state.zone(Zone::Hand(OWNER))[0];
        let library = *state.zone(Zone::Library(OWNER)).last().unwrap();
        let creature = state.zone(Zone::Battlefield)[0];
        Table {
            state,
            hand,
            library,
            creature,
        }
    }

    /// What `viewer` is told of `event`: `Err` with the hidden form, `Ok` when it is the event as logged.
    fn told(
        state: &GameState,
        event: &Event,
        viewer: impl Into<Viewer>,
    ) -> Result<(), HiddenEvent> {
        redact(state, event, viewer.into()).map_or(Ok(()), Err)
    }

    /// A secret choice a permanent keeps is told to its controller only, others learn that a choice was made; its
    /// reveal is told to everyone.
    #[test]
    fn r110_a_secret_choice_is_told_to_its_controller_only() {
        let t = table();
        let chosen = mtg_engine::object::Chosen::Player(OTHER);
        let secret = Event::R110ChoseSecretly {
            object: t.creature,
            chosen: chosen.clone(),
        };
        assert_eq!(told(&t.state, &secret, OWNER), Ok(()));
        assert_eq!(
            told(&t.state, &secret, OTHER),
            Err(HiddenEvent::ChoiceMade { player: OWNER })
        );
        let revealed = Event::R110ChoiceRevealed {
            object: t.creature,
            chosen,
        };
        assert_eq!(told(&t.state, &revealed, OTHER), Ok(()));
        assert_eq!(told(&t.state, &revealed, OWNER), Ok(()));
    }

    /// A look at a hand is told in full to the one who looked and to the owner of the hand; a bystander learns how many.
    #[test]
    fn a_look_at_a_hand_is_told_to_the_looker_and_the_owner_only() {
        let t = table();
        let looked = Event::HandLooked(HandLooked {
            player: OTHER,
            of: OWNER,
            cards: vec![t.hand],
        });
        assert_eq!(told(&t.state, &looked, OTHER), Ok(()));
        assert_eq!(told(&t.state, &looked, OWNER), Ok(()));
        assert_eq!(
            told(&t.state, &looked, PlayerId(2)),
            Err(HiddenEvent::HandLooked {
                player: OTHER,
                of: OWNER,
                count: 1
            })
        );
    }

    /// A memory names the cards it holds only to a viewer who can identify them all; others learn how many.
    #[test]
    fn a_memory_of_cards_the_viewer_cannot_see_names_no_id() {
        let t = table();
        let remember = |object: ObjectId| {
            let source = t.state.object(t.creature).unwrap().reference();
            let held = t.state.object(object).unwrap().reference();
            Event::Remembered(Box::new(mtg_engine::memory::Remembered {
                source,
                slot: "s".to_owned(),
                objects: vec![held],
                values: Vec::new(),
                replace: false,
            }))
        };
        let hidden = Err(HiddenEvent::Remembered { count: 1 });
        for (object, owner, other) in [
            (t.hand, Ok(()), hidden.clone()),
            (t.library, hidden.clone(), hidden),
            (t.creature, Ok(()), Ok(())),
        ] {
            assert_eq!(told(&t.state, &remember(object), OWNER), owner);
            assert_eq!(told(&t.state, &remember(object), OTHER), other);
        }
    }

    /// A conjured card is told whole when it lands in a zone every seat sees and to its owner alone in a hand or a library.
    #[test]
    fn a_conjured_card_is_named_only_where_the_viewer_sees_it() {
        let t = table();
        let hidden = Err(HiddenEvent::CardConjured { player: OWNER });
        let cases = [
            (Zone::Library(OWNER), hidden.clone()),
            (Zone::Hand(OWNER), hidden),
            (Zone::Graveyard(OWNER), Ok(())),
            (Zone::Exile, Ok(())),
        ];
        for (zone, other) in cases {
            let conjured = Event::CardConjured(mtg_engine::conjure::CardConjured {
                object: ObjectId(900),
                owner: OWNER,
                zone,
                name: "Bear".to_owned(),
                definition: std::sync::Arc::new(mtg_cards::CardDefinition::new("Bear")),
            });
            assert_eq!(
                told(&t.state, &conjured, OWNER),
                Ok(()),
                "{zone:?} to the owner"
            );
            assert_eq!(
                told(&t.state, &conjured, OTHER),
                other,
                "{zone:?} to another seat"
            );
        }
        let sought = Event::Sought {
            player: OWNER,
            count: 2,
        };
        assert_eq!(
            told(&t.state, &sought, OTHER),
            Ok(()),
            "a seek tells only how many"
        );
    }

    /// A search tells the viewer which cards it found in a zone the viewer sees into and only how many in any other.
    #[test]
    fn a_search_tells_the_cards_found_in_the_zones_a_viewer_sees_into() {
        let t = table();
        let hidden = Err(HiddenEvent::CardsFound {
            player: OWNER,
            count: 1,
        });
        let cases = [
            (Zone::Library(OWNER), hidden.clone()),
            (Zone::Hand(OWNER), hidden),
            (Zone::Graveyard(OWNER), Ok(())),
            (Zone::Exile, Ok(())),
        ];
        for (zone, other) in cases {
            let found = Event::CardsFound(CardsFound {
                player: OWNER,
                zone,
                cards: vec![t.creature],
                goes_on: false,
            });
            assert_eq!(
                told(&t.state, &found, OWNER),
                Ok(()),
                "{zone:?} to the searcher"
            );
            assert_eq!(
                told(&t.state, &found, OTHER),
                other,
                "{zone:?} to another seat"
            );
        }
    }

    #[test]
    fn what_a_player_learned_by_looking_is_theirs_and_the_others_get_counts() {
        let t = table();
        let looked = Event::LibraryLooked(LibraryLooked {
            player: OWNER,
            cards: vec![t.library, t.hand],
        });
        let found = Event::CardsFound(CardsFound {
            player: OWNER,
            zone: Zone::Library(OWNER),
            cards: vec![t.library],
            goes_on: false,
        });
        let scried = Event::Scried(Scried {
            player: OWNER,
            top: vec![t.library],
            bottom: vec![t.hand],
        });
        let surveilled = Event::Surveilled(Surveilled {
            player: OWNER,
            top: vec![t.library],
            graveyard: vec![t.hand],
        });
        for event in [&looked, &found, &scried, &surveilled] {
            assert_eq!(told(&t.state, event, OWNER), Ok(()), "{event:?}");
        }
        assert_eq!(
            told(&t.state, &surveilled, OTHER),
            Err(HiddenEvent::Surveilled {
                player: OWNER,
                top: 1,
                graveyard: 1
            })
        );
        assert_eq!(
            told(&t.state, &looked, OTHER),
            Err(HiddenEvent::LibraryLooked {
                player: OWNER,
                count: 2
            })
        );
        assert_eq!(
            told(&t.state, &found, OTHER),
            Err(HiddenEvent::CardsFound {
                player: OWNER,
                count: 1
            })
        );
        assert_eq!(
            told(&t.state, &scried, OTHER),
            Err(HiddenEvent::Scried {
                player: OWNER,
                top: 1,
                bottom: 1
            })
        );
    }

    #[test]
    fn a_card_that_moves_is_named_to_those_who_can_see_either_end_of_the_move() {
        let t = table();
        let moved = |object, from, to| Event::ZoneChanged {
            object,
            from,
            to,
            cause: ZoneCause::Moved,
        };
        // Library to hand (a search): only the owner sees where it goes.
        let found = moved(t.library, Zone::Library(OWNER), Zone::Hand(OWNER));
        assert_eq!(told(&t.state, &found, OWNER), Ok(()));
        assert_eq!(
            told(&t.state, &found, OTHER),
            Err(HiddenEvent::ZoneChanged {
                from: Zone::Library(OWNER),
                to: Zone::Hand(OWNER),
                cause: ZoneCause::Moved
            })
        );
        // Hand to library (put back): the owner knows which card; the other seat sees neither zone.
        let back = moved(t.hand, Zone::Hand(OWNER), Zone::Library(OWNER));
        assert_eq!(told(&t.state, &back, OWNER), Ok(()));
        assert!(told(&t.state, &back, OTHER).is_err());
        // The battlefield and graveyards are open to both.
        let dies = moved(t.creature, Zone::Battlefield, Zone::Graveyard(OWNER));
        assert_eq!(told(&t.state, &dies, OWNER), Ok(()));
        assert_eq!(told(&t.state, &dies, OTHER), Ok(()));
        // Hand to graveyard (a discard): everyone sees it arrive.
        let discard = moved(t.hand, Zone::Hand(OWNER), Zone::Graveyard(OWNER));
        assert_eq!(told(&t.state, &discard, OTHER), Ok(()));
        // Library to graveyard (a mill): the graveyard is open, so every seat sees which card was milled.
        let milled = Event::ZoneChanged {
            object: t.library,
            from: Zone::Library(OWNER),
            to: Zone::Graveyard(OWNER),
            cause: ZoneCause::Milled,
        };
        assert_eq!(told(&t.state, &milled, OWNER), Ok(()));
        assert_eq!(told(&t.state, &milled, OTHER), Ok(()));
    }

    #[test]
    fn an_answer_about_cards_is_shown_to_those_who_can_see_the_cards_and_to_whoever_gave_it() {
        let t = table();
        let choose = |player, cards: Vec<ObjectId>| Event::ChoiceMade {
            player,
            choice: Choice::Cards(cards),
        };
        // Choosing among your own hand: you know, the other seat does not.
        let hand = choose(OWNER, vec![t.hand]);
        assert_eq!(told(&t.state, &hand, OWNER), Ok(()));
        assert_eq!(
            told(&t.state, &hand, OTHER),
            Err(HiddenEvent::ChoiceMade { player: OWNER })
        );
        // The other seat choosing among your hand is not told to you either, but the chooser knows what they chose.
        let order = Event::ChoiceMade {
            player: OTHER,
            choice: Choice::Order(vec![t.library]),
        };
        assert_eq!(told(&t.state, &order, OTHER), Ok(()));
        assert!(told(&t.state, &order, OWNER).is_err());
        // Cards everyone can see, and answers that name no card, are public.
        assert_eq!(
            told(&t.state, &choose(OWNER, vec![t.creature]), OTHER),
            Ok(())
        );
        for choice in [
            Choice::YesNo(true),
            Choice::Number(3),
            Choice::Option(1),
            Choice::Replacement(0),
        ] {
            let event = Event::ChoiceMade {
                player: OWNER,
                choice,
            };
            assert_eq!(told(&t.state, &event, OTHER), Ok(()), "{event:?}");
        }
    }

    #[test]
    fn a_step_is_shown_whole_unless_it_bound_or_moved_cards_the_viewer_cannot_see() {
        let t = table();
        let step = |bound: Vec<(String, Vec<Target>)>, snapshots| Event::StepDone {
            branch: None,
            position: vec![2],
            bound,
            snapshots,
            amounts: Vec::new(),
        };
        let named = |object: ObjectId| {
            vec![(
                "x".to_owned(),
                vec![Target::Object(t.state.object(object).unwrap().reference())],
            )]
        };
        assert_eq!(told(&t.state, &step(Vec::new(), Vec::new()), OTHER), Ok(()));
        assert_eq!(
            told(&t.state, &step(named(t.creature), Vec::new()), OTHER),
            Ok(())
        );
        let hidden = step(named(t.hand), Vec::new());
        assert_eq!(told(&t.state, &hidden, OWNER), Ok(()));
        assert_eq!(
            told(&t.state, &hidden, OTHER),
            Err(HiddenEvent::StepDone {
                position: vec![2],
                amounts: Vec::new(),
                branch: None,
            })
        );
        // A player named in a binding is always known.
        let player = vec![("p".to_owned(), vec![Target::Player(OWNER)])];
        assert_eq!(told(&t.state, &step(player, Vec::new()), OTHER), Ok(()));
        // An object moved away from a place the viewer cannot see into is not shown either.
        let shot = snapshot(&t.state, t.hand).unwrap();
        assert!(told(&t.state, &step(Vec::new(), vec![shot]), OTHER).is_err());
        let shot = snapshot(&t.state, t.creature).unwrap();
        assert_eq!(told(&t.state, &step(Vec::new(), vec![shot]), OTHER), Ok(()));
    }

    #[test]
    fn the_rest_of_the_pipeline_is_public() {
        let t = table();
        let object = ObjectId(900);
        let source = t.state.object(t.creature).unwrap().reference();
        let events = [
            Event::AbilityPutOnStack(Box::new(PutOnStack {
                origin: mtg_engine::abilities::AbilitySource::default(),
                object: ObjectId(900),
                source,
                snapshot: snapshot(&t.state, t.creature).unwrap(),
                ability: 0,
                controller: OWNER,
                choices: Choices::default(),
                cause: None,
                delayed: None,
            })),
            Event::AbilityActivated {
                player: OWNER,
                source,
                ability: 0,
                origin: mtg_engine::abilities::AbilitySource::default(),
            },
            Event::AbilityTriggered(Box::new(Triggered {
                origin: mtg_engine::abilities::AbilitySource::default(),
                source,
                ability: 0,
                controller: OWNER,
                cause: Cause::default(),
                snapshot: snapshot(&t.state, t.creature).unwrap(),
                delayed: None,
            })),
            Event::TriggersOrdered {
                player: OWNER,
                order: vec![1, 0],
            },
            Event::DelayedTriggerExpired { id: DelayedId(0) },
            Event::ResolutionBegan { object },
            Event::ResolutionEnded {
                object,
                outcome: ResolutionOutcome::Fizzled,
            },
            Event::LifeGained {
                player: OWNER,
                amount: 2,
            },
            Event::LifeLost {
                player: OTHER,
                amount: 2,
            },
            Event::CountersChanged(CountersChanged {
                on: Target::Player(OTHER),
                counter: CounterKind::Poison,
                delta: 1,
            }),
            Event::TokenCreated(TokenCreated {
                object: ObjectId(901),
                copy_of: None,
                back_up: false,
                controller: OWNER,
                name: "Treasure".into(),
                tapped: false,
                attacking: None,
                blocking: None,
                definition: std::sync::Arc::new(mtg_cards::CardDefinition::new("Treasure")),
            }),
            Event::Revealed(Revealed {
                player: OWNER,
                cards: vec![t.hand],
            }),
            serde_json::from_value(
                serde_json::json!({"SpellCast": {"player": OWNER, "object": t.hand}}),
            )
            .unwrap(),
            Event::DieRolled {
                player: OWNER,
                sides: 20,
                result: 7,
                natural: Some(6),
            },
            Event::Clashed {
                player: OWNER,
                opponent: OTHER,
                won: false,
            },
            Event::VotesFinished {
                ballots: vec![(OWNER, 0), (OTHER, 1)],
            },
            Event::CoinFlipped {
                player: OTHER,
                won: true,
                call: CoinSide::Tails,
                side: CoinSide::Tails,
                coins: Vec::new(),
                uncalled: false,
            },
        ];
        for event in &events {
            for viewer in [OWNER, OTHER] {
                assert_eq!(told(&t.state, event, viewer), Ok(()), "{event:?}");
            }
        }
    }

    #[test]
    fn a_cycled_card_is_public_like_the_discard_it_accompanies() {
        let t = table();
        for event in [
            Event::CardDiscarded {
                player: OWNER,
                object: t.hand,
            },
            Event::Cycled {
                player: OWNER,
                object: t.hand,
                x: 0,
            },
        ] {
            for viewer in [OWNER, OTHER] {
                assert_eq!(told(&t.state, &event, viewer), Ok(()), "{event:?}");
            }
        }
    }

    /// A trigger of the creature in play, about `subject`.
    fn triggered_on(t: &Table, subject: ObjectId) -> Triggered {
        let source = t.state.object(t.creature).unwrap().reference();
        let reference = t.state.object(subject).unwrap().reference();
        Triggered {
            origin: mtg_engine::abilities::AbilitySource::default(),
            source,
            ability: 1,
            controller: OWNER,
            cause: Cause {
                dealers: Vec::new(),
                counters: Vec::new(),
                r111_paid: Vec::new(),
                bound: Vec::new(),
                r113_spent_from: Vec::new(),
                subjects: vec![Target::Object(reference)],
                snapshots: vec![snapshot(&t.state, subject).unwrap()],
                amount: 0,
                source: None,
                against: None,
                event: None,
                ability: None,
                r115_causer: None,
                r121_made: Vec::new(),
            },
            snapshot: snapshot(&t.state, t.creature).unwrap(),
            delayed: None,
        }
    }

    #[test]
    fn a_trigger_about_a_card_only_its_owner_can_see_is_shown_to_the_others_without_the_card() {
        let t = table();
        let source = t.state.object(t.creature).unwrap().reference();
        let in_hand = triggered_on(&t, t.hand);
        let on_the_table = triggered_on(&t, t.creature);

        let event = Event::AbilityTriggered(Box::new(in_hand.clone()));
        assert_eq!(told(&t.state, &event, OWNER), Ok(()));
        assert_eq!(
            told(&t.state, &event, OTHER),
            Err(HiddenEvent::AbilityTriggered {
                source: Some(source),
                ability: 1,
                controller: OWNER
            })
        );
        let event = Event::AbilityTriggered(Box::new(on_the_table.clone()));
        for viewer in [OWNER, OTHER] {
            assert_eq!(told(&t.state, &event, viewer), Ok(()));
        }

        let put = |trigger: &Triggered| {
            Event::AbilityPutOnStack(Box::new(PutOnStack {
                origin: mtg_engine::abilities::AbilitySource::default(),
                object: ObjectId(900),
                source,
                snapshot: trigger.snapshot.clone(),
                ability: 1,
                controller: OWNER,
                choices: Choices::default(),
                cause: Some(trigger.cause.clone()),
                delayed: None,
            }))
        };
        assert_eq!(told(&t.state, &put(&in_hand), OWNER), Ok(()));
        assert_eq!(
            told(&t.state, &put(&in_hand), OTHER),
            Err(HiddenEvent::AbilityPutOnStack {
                object: ObjectId(900),
                source: Some(source),
                controller: OWNER
            })
        );
        assert_eq!(told(&t.state, &put(&on_the_table), OTHER), Ok(()));

        let removed = |trigger: &Triggered| Event::TriggerRemoved {
            source,
            ability: 1,
            origin: mtg_engine::abilities::AbilitySource::default(),
            delayed: None,
            cause: Box::new(trigger.cause.clone()),
        };
        assert_eq!(told(&t.state, &removed(&in_hand), OWNER), Ok(()));
        assert_eq!(
            told(&t.state, &removed(&in_hand), OTHER),
            Err(HiddenEvent::TriggerRemoved { source, ability: 1 })
        );
        assert_eq!(told(&t.state, &removed(&on_the_table), OTHER), Ok(()));
    }

    #[test]
    fn a_reflexive_trigger_whose_targets_name_a_card_only_its_owner_can_see_is_shown_without_it() {
        let t = table();
        for (card, told_to_all) in [(t.hand, false), (t.creature, true)] {
            let named = t.state.object(card).unwrap().reference();
            let mut trigger = triggered_on(&t, t.creature);
            trigger.cause.bound = vec![("found".to_owned(), vec![Target::Object(named)])];
            let event = Event::AbilityTriggered(Box::new(trigger));
            assert_eq!(told(&t.state, &event, OWNER), Ok(()));
            assert_eq!(told(&t.state, &event, OTHER).is_ok(), told_to_all);
        }
    }

    #[test]
    fn a_trigger_whose_dealer_is_a_card_only_its_owner_can_see_is_shown_to_the_others_without_it() {
        let t = table();
        let source = t.state.object(t.creature).unwrap().reference();
        let dealer = |dealt_by: ObjectId| {
            let mut trigger = triggered_on(&t, t.creature);
            trigger.cause = Cause {
                source: t.state.object(dealt_by).map(GameObject::reference),
                ..Cause::default()
            };
            Event::AbilityTriggered(Box::new(trigger))
        };
        // The dealer of the damage is named by the cause, so it is judged like any other thing the cause names.
        assert_eq!(told(&t.state, &dealer(t.hand), OWNER), Ok(()));
        assert_eq!(
            told(&t.state, &dealer(t.hand), OTHER),
            Err(HiddenEvent::AbilityTriggered {
                source: Some(source),
                ability: 1,
                controller: OWNER
            })
        );
        for viewer in [OWNER, OTHER] {
            assert_eq!(told(&t.state, &dealer(t.creature), viewer), Ok(()));
        }
    }

    #[test]
    fn a_trigger_keeps_hiding_the_card_it_photographed_in_a_hand_once_it_is_on_the_table() {
        let mut t = table();
        let in_hand = triggered_on(&t, t.hand);
        let played = Event::LandPlayed {
            player: OWNER,
            object: t.hand,
            face: None,
            through: None,
        };
        apply_event(&mut t.state, &played).unwrap();
        let event = Event::AbilityTriggered(Box::new(in_hand));
        assert!(told(&t.state, &event, OTHER).is_err());
        assert_eq!(told(&t.state, &event, OWNER), Ok(()));
    }

    #[test]
    fn a_delayed_trigger_that_took_a_hidden_card_is_shown_without_it() {
        let t = table();
        let source = t.state.object(t.creature).unwrap().reference();
        let created = |bound: ObjectId| {
            let reference = t.state.object(bound).unwrap().reference();
            Event::DelayedTriggerCreated(Box::new(DelayedCreated {
                id: DelayedId(0),
                source,
                snapshot: snapshot(&t.state, t.creature).unwrap(),
                controller: OWNER,
                ability: 0,
                when: TriggerPattern::AnyOf(Vec::new()),
                once: true,
                this_turn: false,
                later_turn: false,
                until: None,
                targets: Vec::new(),
                effects: Vec::new(),
                bindings: vec![("card".to_owned(), vec![Target::Object(reference)])],
                intervening_if: None,
                kept: None,
                origin: mtg_engine::abilities::AbilitySource::default(),
                shield: None,
            }))
        };
        assert_eq!(told(&t.state, &created(t.hand), OWNER), Ok(()));
        assert_eq!(
            told(&t.state, &created(t.hand), OTHER),
            Err(HiddenEvent::DelayedTriggerCreated {
                source,
                controller: OWNER
            })
        );
        assert_eq!(told(&t.state, &created(t.creature), OTHER), Ok(()));
    }
}
