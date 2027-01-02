//! Abilities as the engine names and stores them: a reference to one, and what one becomes on the stack.

use std::hash::{Hash, Hasher};
use std::sync::Arc;

use mtg_cards::ability::Ability;
use mtg_cards::value::CounterKind;
use mtg_core::ids::{EffectId, ObjectId, PlayerId};
use serde::{Deserialize, Serialize};

use crate::choose::{Choices, Target};
use crate::object::ObjectRef;
use crate::resolve::Bindings;
use crate::snapshot::Snapshot;
use crate::triggers::DelayedId;

/// What gives an object an ability it does not print: a continuous effect, or one modification of a static ability.
///
/// The name holds as long as the grant does, and it resolves to the very ability the effect grants whether or not the
/// object that has it is still there: a registered effect by its id, a static by the card it is printed on.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
pub enum Grant {
    /// A continuous effect that a resolved spell or ability began (`Effect::Continuous`), named by its id.
    Effect(EffectId),
    /// The ability `ability` among the rules printed on the card of `donor`, which an object has because a static ability
    /// says it has the abilities of that card (`Modification::GainAbilitiesOf`).
    Borrowed {
        /// The card the ability is printed on.
        donor: ObjectId,
        /// The ability's index among the rules of that card.
        ability: usize,
    },
    /// The ability at place `nth` among the activated abilities the permanent `donor` has now (granted ones and the mana
    /// abilities of its land types included, `r111_lent`), which an object has because an effect says it has the
    /// abilities of that permanent and the ability is not printed on its card (CR 613.1f).
    R111Lent {
        /// The permanent that has the ability.
        donor: ObjectId,
        /// The ability's place among the activated abilities the donor has.
        nth: usize,
    },
    /// The modification `index` of the static ability `rule` printed on the card of `source`, where `rule` is the
    /// static's index among the rules of that card.
    Static {
        /// The object with the static ability.
        source: ObjectId,
        /// The static's index among the rules of its card.
        rule: usize,
        /// The modification's index among the static's modifications.
        index: usize,
    },
    /// The modification `index` of the static ability that the continuous effect `effect` gave an object ("This Saga gains
    /// 'Creatures you control have \"{T}: Add {R}, {G}, or {W}.\"'"): an ability a granted static ability grants in turn.
    R6701Nested {
        /// The effect that gave the static ability.
        effect: EffectId,
        /// The modification's index among the static's modifications.
        index: usize,
    },
    /// The Ring of `player` (CR 701.54), which is no object: its level `level` (1 gives evasion, 2 to 4 each a triggered
    /// ability) gives the Ring-bearer what the level says, whatever the Ring-bearer is called.
    Ring {
        /// Whose Ring it is.
        player: PlayerId,
        /// The Ring level that gives it.
        level: u8,
    },
    /// A keyword counter on the object that holds the ability, of a keyword that adds one (CR 122.1b): the `nth` exalted
    /// counter on it, or its decayed counters.
    Mp6Counter {
        /// Whether the counters are decayed counters, and not exalted ones.
        decayed: bool,
        /// The place of the counter among those of its kind.
        nth: u32,
    },
    /// An ability sticker (CR 123) on another object, whose ability an object has because a static ability says it
    /// has the abilities of the ability stickers on that object (`Modification::R114StickerAbilitiesOf`).
    R114Sticker(crate::un34_stickers::StickerAt),
}

/// Where an ability of an object comes from, which with the object and an index names it (`ability_reader`).
#[derive(
    Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Default, Serialize, Deserialize,
)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
pub enum AbilitySource {
    /// Printed on the object's card: the index is the ability's index among the card's rules.
    #[default]
    Printed,
    /// Given to the object by an effect: the index is 0, since a modification grants one ability.
    Granted(Grant),
    /// Added by a keyword ability printed on the object's card (`KeywordRules::adds_abilities`): the keyword is the
    /// card's rule with this index, and the address's index is the ability's place among those the keyword adds.
    PrintedKeyword(usize),
    /// Added by a keyword an effect gave the object: the grant names the effect or the static ability that gave
    /// the keyword, and the address's index is the ability's place among those the keyword adds.
    GrantedKeyword(Grant),
    /// Given by the way the object's spell was cast to a permanent whose card does not print that way (warp, sneak;
    /// `r111_way_riders`): the address's index is the ability's place among the riders of the way.
    R111WayRider,
}

impl AbilitySource {
    /// Whether this is the printed source, which a serialized [`AbilityRef`] leaves out.
    pub const fn is_printed(&self) -> bool {
        matches!(self, AbilitySource::Printed)
    }

    /// The permanent whose static ability gave the ability (`Ref::Granter`), when a static did.
    pub const fn granter(&self) -> Option<ObjectId> {
        match self {
            AbilitySource::Granted(Grant::Static { source, .. }) => Some(*source),
            _ => None,
        }
    }

    /// The permanent the ability, or the keyword that adds it, hangs on when another object gives it: the one with the
    /// static ability that gives it, or the one whose ability it is.
    pub(crate) const fn cls3_given_by(&self) -> Option<ObjectId> {
        match self {
            AbilitySource::Granted(grant) | AbilitySource::GrantedKeyword(grant) => match grant {
                Grant::Static { source, .. } => Some(*source),
                Grant::Borrowed { donor, .. } | Grant::R111Lent { donor, .. } => Some(*donor),
                _ => None,
            },
            _ => None,
        }
    }

    /// Whether the object has the ability, or the keyword that adds it, because an effect says it has the abilities of
    /// another object ("~ has all activated abilities of all creatures your opponents control").
    pub const fn is_lent(&self) -> bool {
        matches!(
            self,
            AbilitySource::Granted(Grant::Borrowed { .. } | Grant::R111Lent { .. })
                | AbilitySource::GrantedKeyword(Grant::Borrowed { .. } | Grant::R111Lent { .. })
        )
    }

    /// The player whose Ring gave the ability and the level that did, when the Ring did: the ability is the Ring's, and
    /// the Ring-bearer only has it.
    pub const fn ring(&self) -> Option<(PlayerId, u8)> {
        match self {
            AbilitySource::Granted(Grant::Ring { player, level }) => Some((*player, *level)),
            _ => None,
        }
    }
}

/// The player who controlled the spell or ability whose resolved effect gave an ability for a time (`Ref::Granter`:
/// "the player who cast ~"); none for any other origin.
pub(crate) fn effect_controller(
    state: &crate::state::GameState,
    origin: AbilitySource,
) -> Option<mtg_core::ids::PlayerId> {
    let AbilitySource::Granted(Grant::Effect(id)) = origin else {
        return None;
    };
    state
        .effects()
        .iter()
        .find(|effect| effect.id == id)
        .map(|effect| effect.controller)
}

/// An ability of an object, named by the object, where the ability comes from and an index.
///
/// A printed ability is serialized as `{"object", "ability"}`; the source is left out while it is `Printed`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
pub struct AbilityRef {
    /// The object with the ability.
    pub object: ObjectId,
    /// For a printed ability the index into the rules of its card (`CardDefinition::rules`); for one a keyword adds,
    /// its place among those the keyword adds.
    pub ability: usize,
    /// Where the ability comes from.
    #[serde(default, skip_serializing_if = "AbilitySource::is_printed")]
    #[cfg_attr(feature = "ts", ts(as = "Option<AbilitySource>", optional))]
    pub source: AbilitySource,
}

impl AbilityRef {
    /// The address of the ability at `ability` among the rules printed on the card of `object`.
    pub const fn printed(object: ObjectId, ability: usize) -> Self {
        AbilityRef {
            object,
            ability,
            source: AbilitySource::Printed,
        }
    }

    /// The address of the ability `object` has because of `grant`.
    pub const fn granted(object: ObjectId, grant: Grant) -> Self {
        AbilityRef {
            object,
            ability: 0,
            source: AbilitySource::Granted(grant),
        }
    }

    /// The address of the rider at `index` that the way `object` was cast gives it (`r111_way_riders`).
    pub const fn r111_rider(object: ObjectId, index: usize) -> Self {
        AbilityRef {
            object,
            ability: index,
            source: AbilitySource::R111WayRider,
        }
    }

    /// The address of the ability at `index` among those the keyword `source` names adds to `object`.
    pub const fn keyword(object: ObjectId, source: AbilitySource, index: usize) -> Self {
        AbilityRef {
            object,
            ability: index,
            source,
        }
    }
}

/// What made a triggered ability trigger: the objects and players the event was about.
///
/// Objects are kept as they were when the event happened (CR 603.10a), so the ability can still read them.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Default, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
pub struct Cause {
    /// The things the event was about (`Ref::Triggering`).
    pub subjects: Vec<Target>,
    /// The objects among them, as they were.
    pub snapshots: Vec<Snapshot>,
    /// How much the event was (`Amount::Triggering`): the damage dealt, the life gained or lost, the counters put or
    /// removed, how many events a batch held and the damage a batch of damage dealt in all; zero for an event with no
    /// amount.
    #[serde(default, skip_serializing_if = "is_zero")]
    #[cfg_attr(feature = "ts", ts(as = "Option<u32>", optional))]
    pub amount: u32,
    /// The object that did it (`Ref::Dealer`): the source of the damage; none for any other event.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub source: Option<ObjectRef>,
    /// What the subject went against (`Ref::Against`): the player, planeswalker or battle an attacker attacks, the attacker a
    /// creature blocks; none for any other event.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub against: Option<Target>,
    /// Every object that dealt the damage of a batch ("those creatures", `Ref::Dealer`), in the order dealt; empty for a
    /// single event, whose dealer is `source`.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    #[cfg_attr(feature = "ts", ts(as = "Option<Vec<ObjectRef>>", optional))]
    pub dealers: Vec<ObjectRef>,
    /// The counters a putting of counters put, by kind and number, in the order put ("the same number and kind of
    /// counters"); empty for any other event.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    #[cfg_attr(feature = "ts", ts(as = "Option<Vec<(CounterKind, u32)>>", optional))]
    pub counters: Vec<(CounterKind, u32)>,
    /// What the payment a reflexive trigger follows took ("When you discard a card this way, ... the mana value of the
    /// discarded card"), which `Ref::Paid` reads as its targets are chosen; empty for any other trigger.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    #[cfg_attr(feature = "ts", ts(as = "Option<Vec<Target>>", optional))]
    pub r111_paid: Vec<Target>,
    /// The names of the resolution before a reflexive trigger that its targets name ("target creature card exiled this
    /// way"), which `Ref::Bound` reads as they are chosen; empty for any other trigger.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    #[cfg_attr(
        feature = "ts",
        ts(as = "Option<Vec<(String, Vec<Target>)>>", optional)
    )]
    pub bound: Vec<(String, Vec<Target>)>,
    /// The sources of the mana spent to cast the spell or activate the ability the event is about ("if mana from a
    /// Treasure was spent to cast it or activate it"), kept from the event as a mana ability leaves nothing on the stack;
    /// empty for any other trigger.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    #[cfg_attr(
        feature = "ts",
        ts(as = "Option<Vec<mtg_cards::spend::SpentFrom>>", optional)
    )]
    pub r113_spent_from: Vec<mtg_cards::spend::SpentFrom>,
    /// The event that made the ability trigger, kept so "whenever ... causes a triggered ability to trigger" can read it
    /// (CR 603.2); for an ability that triggered on another one triggering, the event that made that one trigger.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub event: Option<R111CauseEvent>,
    /// The triggered ability whose triggering made this one trigger (`Ref::Triggering` names it on the stack); none for
    /// any other event.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub ability: Option<AbilityRef>,
    /// The player whose spell or ability caused the event (`TriggerPattern::Caused`, `Ref::R115Causer`: "whenever an opponent
    /// puts ..., they put ..."); none for a trigger whose pattern names no cause.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub r115_causer: Option<PlayerId>,
    /// The mana a permanent tapped for mana made (`TriggerPattern::TappedForMana`, `Pred::R121SharesColorWithMade`: "the
    /// mana that land produced"); empty for any other event.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    #[cfg_attr(
        feature = "ts",
        ts(as = "Option<Vec<mtg_core::mana::ManaType>>", optional)
    )]
    pub r121_made: Vec<mtg_core::mana::ManaType>,
}

/// The event a triggered ability triggered on, as `Cause::event` keeps it: an object entering or moving between zones, a
/// token created, a creature declared as an attacker (CR 603.2).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
pub enum R111CauseEvent {
    /// An object moved to a zone; `object` is its new object. The zone it left is not kept (it is read before the move
    /// for some events), so a pattern that names it does not match a kept move.
    Moved {
        /// The object as it is in the zone it went to.
        object: ObjectId,
        /// The zone it went to.
        to: crate::zones::Zone,
    },
    /// A token was created: it entered the battlefield from no zone.
    Created {
        /// The token.
        object: ObjectId,
    },
    /// A creature was declared as an attacker.
    Attacked {
        /// The attacking creature.
        attacker: ObjectId,
        /// What it attacks.
        at: crate::combat::AttackTarget,
    },
    /// An event that moved nothing (damage, a block, a tapping, a targeting): what has changed zones since is a new
    /// object, which the ability does not find (CR 400.7).
    ClpStayed,
}

impl R111CauseEvent {
    /// Whether the event took its object off the battlefield, or may have: one that entered, attacked or only had
    /// something happen to it stayed.
    pub(crate) fn clp_may_have_left(self) -> bool {
        matches!(self, Self::Moved { to, .. } if to != crate::zones::Zone::Battlefield)
    }
}

#[allow(clippy::trivially_copy_pass_by_ref)]
const fn is_zero(amount: &u32) -> bool {
    *amount == 0
}

/// An ability put on the stack, activated by its controller or triggered: what the `AbilityPutOnStack` event says.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
pub struct PutOnStack {
    /// The ability's new object.
    pub object: ObjectId,
    /// The object it comes from, as it was.
    pub source: ObjectRef,
    /// The source as it was when the ability was put on the stack (a cost may have moved it since).
    pub snapshot: Snapshot,
    /// Its index among the rules of the source's card; 0 for a granted ability; its place among those its keyword
    /// adds for one a keyword added.
    pub ability: usize,
    /// Where the ability comes from: the card, an effect that granted it, or a keyword.
    #[serde(default, skip_serializing_if = "AbilitySource::is_printed")]
    #[cfg_attr(feature = "ts", ts(as = "Option<AbilitySource>", optional))]
    pub origin: AbilitySource,
    /// Who controls it.
    pub controller: PlayerId,
    /// What the controller announced: targets, modes and the like.
    #[serde(default, skip_serializing_if = "Choices::is_empty")]
    #[cfg_attr(feature = "ts", ts(as = "Option<Choices>", optional))]
    pub choices: Choices,
    /// What triggered it, for a triggered ability.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub cause: Option<Cause>,
    /// The delayed trigger it is one of, for a delayed triggered ability.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub delayed: Option<DelayedId>,
}

impl PutOnStack {
    /// The source as it was, with the objects its trigger kept or its cost took as they were, for the reads that look
    /// back.
    pub(crate) fn as_it_was(&self) -> crate::ability_reader::AsItWas<'_> {
        let kept = match &self.cause {
            Some(cause) => &cause.snapshots[..],
            None => self.choices.cost_shots(),
        };
        crate::ability_reader::AsItWas::with(&self.snapshot, kept)
    }
}

/// An activated or triggered ability on the stack: it exists on its own once put there (CR 113.7a).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AbilityObject {
    pub(crate) source: ObjectRef,
    pub(crate) snapshot: Snapshot,
    /// The face its source showed as it went on the stack, or as its delayed trigger was set up (CR 701.27f): the snapshot
    /// follows the source while the ability waits (`last_seen`).
    pub(crate) clj3_face: Option<u8>,
    /// What was attached to the permanents it reads as those left the battlefield (`last_seen`).
    pub(crate) attached: Vec<Snapshot>,
    /// What the source was attached to as its trigger named the step of that permanent's controller, as it last existed:
    /// "that creature" is this one, wherever the Aura is by then (`last_seen::host_named`).
    pub(crate) host_then: Option<Box<Snapshot>>,
    pub(crate) index: usize,
    pub(crate) origin: AbilitySource,
    pub(crate) rules: Arc<Ability>,
    pub(crate) cause: Option<Cause>,
    pub(crate) delayed: Option<DelayedId>,
    pub(crate) bindings: Bindings,
}

impl AbilityObject {
    /// The object the ability came from, as it was when the ability was put on the stack.
    pub const fn source(&self) -> ObjectRef {
        self.source
    }

    /// The source as it was then (last known information).
    pub const fn snapshot(&self) -> &Snapshot {
        &self.snapshot
    }

    /// The source as it was, with the objects its trigger kept as they were, for the reads that look back.
    pub(crate) fn as_it_was(&self) -> crate::ability_reader::AsItWas<'_> {
        let kept = self
            .cause
            .as_ref()
            .map_or(&[][..], |cause| &cause.snapshots);
        crate::ability_reader::AsItWas::with(&self.snapshot, kept)
    }

    /// Its index among the rules of the source's card.
    pub const fn index(&self) -> usize {
        self.index
    }

    /// Where the ability comes from: the card, an effect that granted it, or a keyword.
    pub const fn origin(&self) -> AbilitySource {
        self.origin
    }

    /// The rules it runs; the ability needs no source to resolve.
    pub fn rules(&self) -> &Ability {
        &self.rules
    }

    /// The rules it runs, shared with the ability object.
    pub(crate) fn shared_rules(&self) -> Arc<Ability> {
        Arc::clone(&self.rules)
    }

    /// What triggered it, for a triggered ability.
    pub const fn cause(&self) -> Option<&Cause> {
        self.cause.as_ref()
    }

    /// The delayed trigger it is one of, for a delayed triggered ability.
    pub const fn delayed(&self) -> Option<DelayedId> {
        self.delayed
    }

    /// The names a delayed trigger took from the resolution that set it up, which its own resolution starts with.
    pub const fn bindings(&self) -> &Bindings {
        &self.bindings
    }
}

// The rules follow from the source's card and the index (or from the delayed trigger, which the log names), so
// hashing them would only cost time.
impl Hash for AbilityObject {
    fn hash<H: Hasher>(&self, state: &mut H) {
        self.source.hash(state);
        self.snapshot.hash(state);
        self.index.hash(state);
        // A printed ability hashes as it did before the origin was kept.
        if !self.origin.is_printed() {
            self.origin.hash(state);
        }
        self.cause.hash(state);
        self.delayed.hash(state);
        self.bindings.hash(state);
    }
}

#[cfg(test)]
mod tests {
    //! Goal: the address of a printed ability is written as `{"object", "ability"}` and read from it, whatever the object and the index, exactly as before it had a source; a source spelled out as `Printed` reads the same and is left out when written.
    use rstest::rstest;

    use super::*;

    #[rstest]
    #[case::the_first_ability(r#"{"object":3,"ability":0}"#, 3, 0)]
    #[case::a_later_ability(r#"{"object":3,"ability":4}"#, 3, 4)]
    #[case::the_first_object(r#"{"object":0,"ability":1}"#, 0, 1)]
    #[case::the_largest_ids(
        r#"{"object":18446744073709551615,"ability":9007199254740991}"#,
        u64::MAX,
        9_007_199_254_740_991
    )]
    fn an_address_of_a_printed_ability_reads_and_writes_as_it_always_did(
        #[case] old: &str,
        #[case] object: u64,
        #[case] ability: usize,
    ) {
        let read: AbilityRef = serde_json::from_str(old).unwrap();
        assert_eq!(read, AbilityRef::printed(ObjectId(object), ability));
        assert_eq!(serde_json::to_string(&read).unwrap(), old);
    }

    #[test]
    fn a_source_spelled_out_as_printed_reads_the_same_and_is_not_written() {
        let spelled = r#"{"object":7,"ability":2,"source":"Printed"}"#;
        let read: AbilityRef = serde_json::from_str(spelled).unwrap();
        assert_eq!(read, AbilityRef::printed(ObjectId(7), 2));
        assert_eq!(
            serde_json::to_string(&read).unwrap(),
            r#"{"object":7,"ability":2}"#
        );
    }

    #[test]
    fn a_source_that_is_not_known_is_refused() {
        let read =
            serde_json::from_str::<AbilityRef>(r#"{"object":7,"ability":2,"source":"Gone"}"#);
        assert!(read.is_err());
    }

    #[test]
    fn the_default_source_is_the_printed_one() {
        assert_eq!(AbilitySource::default(), AbilitySource::Printed);
        assert!(AbilitySource::default().is_printed());
    }
}
