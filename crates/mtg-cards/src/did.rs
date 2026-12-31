//! The actions a player or object takes that `TriggerPattern::Did` waits for: one entry here and one event mapping in the
//! engine add an action to every card.

use serde::{Deserialize, Serialize};

/// What happened, for `TriggerPattern::Did { action, who, what }`. `who` is the player who did it (the controller of the
/// object for an action of a permanent) and `what` the object it was done to or by, when the action has one.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum Action {
    /// An ability that isn't a mana ability was activated; `what` is its source.
    Activated,
    /// A loyalty ability was activated (CR 606.4); `what` is its source.
    ActivatedLoyalty,
    /// Any ability was activated, a mana ability (CR 605.3b) included; `what` is its source.
    ActivatedAny,
    /// A mana ability was activated and resolved (CR 605.3a, 605.3b); `what` is its source, and `Amount::Triggering` is
    /// how many mana its source produced with it ("whenever a mana ability of this creature resolves").
    R114ManaAbilityResolved,
    /// A triggered ability triggered; `what` is its source.
    AbilityTriggered,
    /// A land was played (CR 305.1), never one put onto the battlefield by an effect; `what` is the land.
    PlayedLand,
    /// A double-faced permanent transformed (CR 701.28).
    Transformed,
    /// A flip card was flipped (CR 710).
    Flipped,
    /// A permanent was turned face up.
    TurnedFaceUp,
    /// A player scried (CR 701.22).
    Scried,
    /// A player chose to put one or more cards on the bottom of their library while scrying (CR 701.22); the amount is
    /// how many.
    R6103ScriedToBottom,
    /// A player surveilled (CR 701.25).
    Surveilled,
    /// A player searched their library and found cards (CR 701.23).
    SearchedLibrary,
    /// A player searched their own library ("whenever an opponent searches their library"); the search is also a
    /// `SearchedLibrary`.
    SearchedOwnLibrary,
    /// A library was shuffled; `who` is its owner.
    Shuffled,
    /// A door of a Room was unlocked (CR 709.5).
    Unlocked,
    /// The last locked door of a Room was unlocked.
    FullyUnlocked,
    /// A player lost the game.
    LostGame,
    /// A spell was countered; `what` is the spell.
    Countered,
    /// A permanent was destroyed.
    Destroyed,
    /// An object was exiled.
    Exiled,
    /// A permanent was sacrificed.
    Sacrificed,
    /// A card was milled.
    Milled,
    /// A card was foretold.
    Foretold,
    /// A token was created; `who` controls it.
    TokenCreated,
    /// An Aura, Equipment or Fortification stopped being attached.
    Unattached,
    /// Two creatures became paired (CR 702.95).
    Paired,
    /// A permanent regenerated.
    Regenerated,
    /// A permanent changed controller.
    ChangedController,
    /// A spell was copied.
    CopiedSpell,
    /// A player proliferated.
    Proliferated,
    /// A creature explored.
    Explored,
    /// A creature connived.
    Connived,
    /// A player amassed.
    Amassed,
    /// A player bolstered.
    Bolstered,
    /// A creature adapted.
    Adapted,
    /// A creature evolved (CR 702.100d).
    Evolved,
    /// A creature became monstrous.
    BecameMonstrous,
    /// A creature became renowned.
    BecameRenowned,
    /// A creature exploited a creature.
    Exploited,
    /// A creature enlisted a creature (CR 702.154a); `what` is the creature that enlisted.
    Enlisted,
    /// A permanent was exerted.
    Exerted,
    /// A creature mutated.
    Mutated,
    /// A player learned.
    Learned,
    /// A player rolled a die.
    Rolled,
    /// A player collected evidence (CR 701.59).
    CollectedEvidence,
    /// A player foraged (CR 701.61): exiled three cards from their graveyard or sacrificed a Food.
    Foraged,
    /// A card became plotted (CR 702.170a): its owner exiled it face up with plot.
    Plotted,
    /// An exhaust ability was activated (CR 702.177), a mana ability included; `what` is its source.
    ActivatedExhaust,
    /// An exhaust ability that isn't a mana ability was activated; `what` is its source.
    ActivatedExhaustNotMana,
    /// An outlast ability was activated (CR 702.107); `what` is its source.
    ActivatedOutlast,
    /// A ninjutsu or commander ninjutsu ability was activated (CR 702.49); `what` is the card with it.
    ActivatedNinjutsu,
    /// A boast ability was activated (CR 702.142); `what` is its source.
    ActivatedBoast,
    /// A power-up ability was activated (`Limit::PowerUp`); `what` is its source.
    ActivatedPowerUp,
    /// A player clashed (CR 701.23), won or lost; `Amount::Triggering` is 1 when they won and 0 when they lost.
    Clashed,
    /// A player investigated (CR 701.16a), once for each Clue token the investigation made.
    Investigated,
    /// A player discovered (CR 701.57); `what` is the card discovered and the amount the discover value.
    Discovered,
    /// A player manifested dread (CR 701.62); `what` is the card they put into their graveyard this way.
    ManifestedDread,
    /// A player gave a gift (CR 702.174); `what` is nothing, the player given it is the second subject.
    GaveGift,
    /// A creature mentored a creature (CR 702.134a): its mentor ability resolved and put a +1/+1 counter on its target;
    /// logged by the mentor ability itself, read by `TriggerPattern::R6401Mentors`.
    R6401Mentored,
    /// A player paid life (CR 119.4), as a cost or for an effect; the amount is the life paid.
    PaidLife,
    /// A creature exploited a creature that was not a token (CR 702.110b), judged as the battlefield was before the
    /// sacrifice; `what` is the creature that exploited.
    ExploitedNontoken,
    /// A creature exploited a creature that was not a Human (CR 702.110b), judged as the battlefield was before the
    /// sacrifice; `what` is the creature that exploited and the amount the exploited creature's power then (none below 0).
    ExploitedNonHuman,
    /// An opponent of a player gained control of a permanent that player controlled (CR 613.1b); the player is the one
    /// who lost control, `what` the permanent.
    ControlTakenByOpponent,
    /// A creature explored and revealed a land card (CR 701.44); `what` is the creature.
    ExploredLand,
    /// A creature explored and revealed a card that is not a land card (CR 701.44); `what` is the creature.
    ExploredNonland,
    /// An eternalize or embalm ability was activated (CR 702.129, 702.128); `what` is its source.
    ActivatedEternalizeOrEmbalm,
    /// An ability that isn't a mana ability was activated with a cost that sacrificed one or more permanents (the
    /// source or others; a mana ability activated to pay it does not count); `what` is its source.
    R6104ActivatedSacrificing,
    /// A player solved a Case (CR 719.3); the player is its controller, `what` the Case.
    SolvedCase,
    /// A player put a sticker on an object (CR 123); `what` is the object.
    PutSticker,
    /// A player put a name sticker on an object; `what` is the object.
    PutNameSticker,
    /// A player put an ability sticker on an object; `what` is the object.
    PutAbilitySticker,
    /// A player put an art sticker on an object; `what` is the object.
    PutArtSticker,
    /// An ability without {T} in its activation cost was activated, a mana ability included; `what` is its source.
    ActivatedWithoutTap,
    /// The players finished a vote (CR 701.38); the amount is the number of the vote in the game, which
    /// `Condition::VotedAs` reads.
    FinishedVoting,
    /// A player paid the cumulative upkeep of a permanent (CR 702.24a); `what` is the permanent.
    PaidCumulativeUpkeep,
    /// A player didn't pay the cumulative upkeep of a permanent (CR 702.24a); `what` is the permanent.
    DeclinedCumulativeUpkeep,
    /// A player paid the echo cost of a permanent (CR 702.30a); `what` is the permanent.
    PaidEcho,
    /// A player lost a coin flip they flipped (CR 705.2): the flip of a card that says "win" or "lose".
    LostCoinFlip,
    /// A creature fought another (CR 701.14); `what` is the creature, judged as it is after the fight.
    Fought,
    /// A player waterbent: they paid a waterbend cost, however they paid it (Avatar Aang ruling).
    Waterbent,
    /// A player earthbent: the steps of an earthbend were done, even those that were impossible (Avatar Aang ruling).
    Earthbent,
    /// A player firebent: a firebending ability they controlled resolved (Avatar Aang ruling).
    Firebent,
    /// A player airbent: the steps of an airbend were done, even those that were impossible (Avatar Aang ruling).
    Airbent,
    /// A player lost control of a permanent (CR 613.1b): another player gained control of it, or it left the battlefield (the
    /// Khârn the Betrayer ruling); the player is the one who controlled it, `what` the permanent, judged as it was before.
    R112LostControl,
    /// A player played a land or cast a spell through a permission that works once each turn ("once each turn, you may play
    /// a card exiled with this. When you do, ..."); `what` is the permission's source, never the card.
    R8002UsedPermission,
}

impl Action {
    /// The action of putting a sticker of the kind on an object; the power/toughness sticker has none of its own.
    #[must_use]
    pub const fn sticker_put(kind: crate::ability::StickerKind) -> Option<Action> {
        match kind {
            crate::ability::StickerKind::Name => Some(Action::PutNameSticker),
            crate::ability::StickerKind::Ability => Some(Action::PutAbilitySticker),
            crate::ability::StickerKind::Art => Some(Action::PutArtSticker),
            crate::ability::StickerKind::PowerToughness => None,
        }
    }

    /// The keyword kinds an activation of the ability also is: exhaust, once each game (CR 702.177), and boast, only
    /// if the source attacked this turn and only once each turn (CR 702.142).
    #[must_use]
    pub fn activation_kinds(ability: &crate::ability::Ability) -> Vec<Action> {
        use crate::ability::{Ability, Limit};
        use crate::refs::{Pred, Ref, Selector};
        use crate::value::Condition;
        let Ability::Activated {
            limit, condition, ..
        } = ability
        else {
            return Vec::new();
        };
        let attacked = Condition::Matches {
            subject: Ref::This,
            selector: Selector(vec![Pred::AttackedThisTurn]),
        };
        match (limit, condition) {
            (Some(Limit::OncePerGame), _) => vec![Action::ActivatedExhaust],
            (Some(Limit::PowerUp), _) => vec![Action::ActivatedPowerUp],
            (Some(Limit::OncePerTurn), Some(held)) if *held == attacked => {
                vec![Action::ActivatedBoast]
            }
            _ => Vec::new(),
        }
    }

    /// The verb phrase of the action for the subject "you" (first) and for a third person (second).
    #[must_use]
    #[allow(clippy::too_many_lines)] // one arm for each action
    pub const fn verbs(self) -> (&'static str, &'static str) {
        match self {
            // `Activated` leaves out the mana abilities (CR 605.3b), so the words say so; `ActivatedAny` counts them.
            Action::Activated => (
                "activate an ability that isn't a mana ability",
                "activates an ability that isn't a mana ability",
            ),
            Action::ActivatedLoyalty => {
                ("activate a loyalty ability", "activates a loyalty ability")
            }
            Action::ActivatedAny => ("activate an ability", "activates an ability"),
            Action::R114ManaAbilityResolved => {
                ("resolve a mana ability", "resolves a mana ability")
            }
            Action::AbilityTriggered => ("trigger an ability", "triggers an ability"),
            Action::PlayedLand => ("play a land", "plays a land"),
            Action::Transformed => ("transform a permanent", "transforms a permanent"),
            Action::Flipped => ("flip a permanent", "flips a permanent"),
            Action::TurnedFaceUp => ("turn a permanent face up", "turns a permanent face up"),
            Action::Scried => ("scry", "scries"),
            Action::R6103ScriedToBottom => (
                "choose to put one or more cards on the bottom of your library while scrying",
                "chooses to put one or more cards on the bottom of their library while scrying",
            ),
            Action::Surveilled => ("surveil", "surveils"),
            Action::SearchedLibrary => ("search a library", "searches a library"),
            Action::SearchedOwnLibrary => ("search your library", "searches their library"),
            Action::Shuffled => ("shuffle a library", "shuffles a library"),
            Action::Unlocked => ("unlock a door", "unlocks a door"),
            Action::FullyUnlocked => ("fully unlock a Room", "fully unlocks a Room"),
            Action::LostGame => ("lose the game", "loses the game"),
            Action::Countered => ("counter a spell", "counters a spell"),
            Action::Destroyed => ("destroy a permanent", "destroys a permanent"),
            Action::Exiled => ("exile an object", "exiles an object"),
            Action::Sacrificed => ("sacrifice a permanent", "sacrifices a permanent"),
            Action::Milled => ("mill a card", "mills a card"),
            Action::Foretold => ("foretell a card", "foretells a card"),
            Action::TokenCreated => ("create a token", "creates a token"),
            Action::Unattached => ("unattach an attachment", "unattaches an attachment"),
            Action::Paired => ("pair creatures", "pairs creatures"),
            Action::Regenerated => ("regenerate a permanent", "regenerates a permanent"),
            Action::ChangedController => (
                "gain control of a permanent",
                "gains control of a permanent",
            ),
            Action::CopiedSpell => ("copy a spell", "copies a spell"),
            Action::Proliferated => ("proliferate", "proliferates"),
            Action::Explored => ("explore", "explores"),
            Action::Connived => ("connive", "connives"),
            Action::Amassed => ("amass", "amasses"),
            Action::Bolstered => ("bolster", "bolsters"),
            Action::Adapted => ("adapt", "adapts"),
            Action::Evolved => ("evolve", "evolves"),
            Action::BecameMonstrous => ("become monstrous", "becomes monstrous"),
            Action::BecameRenowned => ("become renowned", "becomes renowned"),
            Action::Exploited => ("exploit a creature", "exploits a creature"),
            Action::Enlisted => ("enlist a creature", "enlists a creature"),
            Action::Exerted => ("exert a creature", "exerts a creature"),
            Action::Mutated => ("mutate", "mutates"),
            Action::Learned => ("learn", "learns"),
            Action::Rolled => ("roll a die", "rolls a die"),
            Action::CollectedEvidence => ("collect evidence", "collects evidence"),
            Action::Foraged => ("forage", "forages"),
            Action::Plotted => ("plot a card", "plots a card"),
            Action::ActivatedExhaust => (
                "activate an exhaust ability",
                "activates an exhaust ability",
            ),
            Action::ActivatedExhaustNotMana => (
                "activate an exhaust ability that isn't a mana ability",
                "activates an exhaust ability that isn't a mana ability",
            ),
            Action::ActivatedOutlast => (
                "activate an outlast ability",
                "activates an outlast ability",
            ),
            Action::ActivatedNinjutsu => (
                "activate a ninjutsu ability",
                "activates a ninjutsu ability",
            ),
            Action::ActivatedBoast => ("activate a boast ability", "activates a boast ability"),
            Action::ActivatedPowerUp => (
                "activate a power-up ability",
                "activates a power-up ability",
            ),
            Action::Clashed => ("clash", "clashes"),
            Action::Investigated => ("investigate", "investigates"),
            Action::Discovered => ("discover", "discovers"),
            Action::ManifestedDread => ("manifest dread", "manifests dread"),
            Action::GaveGift => ("give a gift", "gives a gift"),
            Action::R6401Mentored => ("mentor a creature", "mentors a creature"),
            Action::PaidLife => ("pay life", "pays life"),
            Action::ExploitedNontoken => (
                "exploit a nontoken creature",
                "exploits a nontoken creature",
            ),
            Action::ExploitedNonHuman => (
                "exploit a non-Human creature",
                "exploits a non-Human creature",
            ),
            Action::ExploredLand => ("explore a land card", "explores a land card"),
            Action::ExploredNonland => ("explore a nonland card", "explores a nonland card"),
            Action::SolvedCase => ("solve a Case", "solves a Case"),
            Action::ActivatedEternalizeOrEmbalm => (
                "activate an eternalize or embalm ability",
                "activates an eternalize or embalm ability",
            ),
            Action::R6104ActivatedSacrificing => (
                "activate an ability by sacrificing a permanent",
                "activates an ability by sacrificing a permanent",
            ),
            Action::PaidCumulativeUpkeep => ("pay a cumulative upkeep", "pays a cumulative upkeep"),
            Action::DeclinedCumulativeUpkeep => (
                "don't pay a cumulative upkeep",
                "doesn't pay a cumulative upkeep",
            ),
            Action::PaidEcho => ("pay an echo cost", "pays an echo cost"),
            Action::R112LostControl => (
                "lose control of a permanent",
                "loses control of a permanent",
            ),
            Action::R8002UsedPermission => (
                "play a card with a permission that works once each turn",
                "plays a card with a permission that works once each turn",
            ),
            Action::ControlTakenByOpponent => (
                "have an opponent gain control of a permanent from you",
                "has an opponent gain control of a permanent from them",
            ),
            Action::PutSticker => ("place a sticker", "places a sticker"),
            Action::PutNameSticker => (
                "put a name sticker on a permanent",
                "puts a name sticker on a permanent",
            ),
            Action::PutAbilitySticker => (
                "put an ability sticker on a permanent",
                "puts an ability sticker on a permanent",
            ),
            Action::PutArtSticker => (
                "put an art sticker on a permanent",
                "puts an art sticker on a permanent",
            ),
            Action::ActivatedWithoutTap => (
                "activate an ability without {T} in its activation cost",
                "activates an ability without {T} in its activation cost",
            ),
            Action::FinishedVoting => ("finish voting", "finish voting"),
            Action::LostCoinFlip => ("lose a coin flip", "loses a coin flip"),
            Action::Fought => ("fight", "fights"),
            Action::Waterbent => ("waterbend", "waterbends"),
            Action::Earthbent => ("earthbend", "earthbends"),
            Action::Firebent => ("firebend", "firebends"),
            Action::Airbent => ("airbend", "airbends"),
        }
    }

    /// Whether the action is the activation of an ability.
    pub const fn is_activation(self) -> bool {
        matches!(
            self,
            Action::Activated
                | Action::ActivatedWithoutTap
                | Action::ActivatedLoyalty
                | Action::ActivatedExhaust
                | Action::ActivatedExhaustNotMana
                | Action::ActivatedOutlast
                | Action::ActivatedNinjutsu
                | Action::ActivatedBoast
                | Action::ActivatedPowerUp
                | Action::ActivatedEternalizeOrEmbalm
                | Action::R6104ActivatedSacrificing
                | Action::ActivatedAny
        )
    }

    /// Whether the abilities and objects it concerns are those of the state before it (CR 603.10a): what left the
    /// battlefield, or the player who lost the game, is judged as it was before.
    #[must_use]
    pub const fn looks_back(self) -> bool {
        self.is_activation()
            || matches!(
                self,
                Action::Destroyed
                    | Action::Countered
                    | Action::Exiled
                    | Action::Sacrificed
                    | Action::Exploited
                    | Action::ExploitedNontoken
                    | Action::ExploitedNonHuman
                    | Action::LostGame
                    | Action::R112LostControl
            )
    }
}

#[cfg(test)]
mod tests {
    //! Goal: the words of an action say what the engine counts: an activation is never of a mana ability (CR 605.3b).
    use super::Action;
    use rstest::rstest;

    #[rstest]
    #[case::activated(Action::Activated, true)]
    #[case::loyalty(Action::ActivatedLoyalty, false)]
    #[case::any(Action::ActivatedAny, false)]
    fn an_activation_says_it_is_no_mana_ability(#[case] action: Action, #[case] says: bool) {
        let (you, they) = action.verbs();
        for words in [you, they] {
            assert_eq!(
                words.ends_with("that isn't a mana ability"),
                says,
                "{words}"
            );
        }
    }
}
