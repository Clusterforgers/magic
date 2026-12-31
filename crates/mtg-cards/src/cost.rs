//! Costs: what a player pays to activate an ability, cast a spell a certain way, or avoid an effect.

use std::fmt;
use std::str::FromStr;

use serde::de::{self, SeqAccess, Visitor};
use serde::{Deserialize, Deserializer, Serialize, Serializer};

use crate::ability::CostChange;
use crate::mana::ManaCostX;
use crate::refs::{Selector, ZoneKind};
use crate::value::{Amount, Condition, CounterKind};

/// One part of a cost.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub enum CostItem {
    /// Mana, written as printed (`"{1}{R}"`); X is chosen by the payer.
    Mana(ManaCostX),
    /// Tap the source (`{T}`).
    Tap,
    /// Untap the source (`{Q}`).
    Untap,
    /// Pay life.
    PayLife(Amount),
    /// Sacrifice the source.
    SacrificeSelf,
    /// Exile the source from the zone it is in ("Exile this card from your graveyard").
    ExileSelf,
    /// Discard the source from the hand ("Discard this card").
    DiscardSelf,
    /// Sacrifice permanents the payer controls that match.
    Sacrifice {
        /// Which permanents may be chosen.
        filter: Selector,
        /// How many.
        #[serde(default = "Amount::one", skip_serializing_if = "Amount::is_one")]
        count: Amount,
    },
    /// Discard cards from hand.
    Discard {
        /// How many.
        #[serde(default = "Amount::one", skip_serializing_if = "Amount::is_one")]
        count: Amount,
        /// Which cards may be chosen; any card when absent.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        filter: Option<Selector>,
    },
    /// Mill cards from the top of the payer's library ("Mill a card").
    Mill(Amount),
    /// Draw cards ("Draw a card"): paid only when the library holds that many.
    Draw(Amount),
    /// Discard cards from the hand at random ("Discard a card at random"): the payer picks nothing.
    DiscardRandom(Amount),
    /// Pay energy (`{E}`, CR 107.14): remove that many energy counters from the payer.
    PayEnergy(Amount),
    /// Spend counters of a kind the payer holds ("Spend 3 ectoplasm"): remove that many from the payer, who must hold them.
    SpendCounters {
        /// The kind of counter.
        counter: CounterKind,
        /// How many.
        #[serde(default = "Amount::one", skip_serializing_if = "Amount::is_one")]
        count: Amount,
    },
    /// Remove counters of a kind from the source ("Remove a charge counter from this land"), or one from each of `count`
    /// permanents the payer controls that match `from` ("Remove a +1/+1 counter from a creature you control").
    RemoveCounters {
        /// The kind of counter; a counter of any kind the payer picks when absent ("Remove a counter from a permanent you
        /// control").
        #[serde(default, skip_serializing_if = "Option::is_none")]
        counter: Option<CounterKind>,
        /// How many.
        #[serde(default = "Amount::one", skip_serializing_if = "Amount::is_one")]
        count: Amount,
        /// The permanents the payer picks from; the source when absent.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        from: Option<Selector>,
    },
    /// Put counters on the source ("Put a -1/-1 counter on this creature").
    PutCounters {
        /// The kind of counter.
        counter: CounterKind,
        /// How many.
        #[serde(default = "Amount::one", skip_serializing_if = "Amount::is_one")]
        count: Amount,
    },
    /// Tap untapped permanents the payer controls that match ("Tap an untapped creature you control").
    TapPermanents {
        /// Which permanents may be chosen.
        filter: Selector,
        /// How many.
        #[serde(default = "Amount::one", skip_serializing_if = "Amount::is_one")]
        count: Amount,
    },
    /// Untap tapped permanents the payer controls that match ("Untap two tapped creatures you control").
    UntapPermanents {
        /// Which permanents may be chosen.
        filter: Selector,
        /// How many.
        #[serde(default = "Amount::one", skip_serializing_if = "Amount::is_one")]
        count: Amount,
    },
    /// Exert the source (CR 701.43): it does not untap during its controller's next untap step.
    Exert,
    /// The mana cost of the object the reference names, as it is when the cost is paid ("pay that spell's mana cost",
    /// CR 202.1): unpayable for an object with no mana cost or none (CR 202.1b); `{X}` in it is 0 (CR 107.3).
    ManaCostOf(crate::refs::Ref),
    /// The mana cost printed on the card the keyword is on: a static ability that gives a keyword to cards of other zones
    /// ("its escape cost is equal to its mana cost") writes it, and the layers read it off each card it reaches.
    OwnManaCost,
    /// Generic mana equal to the mana value of the card the keyword is on: a static ability that gives a keyword to cards
    /// of other zones ("encore {X}, where X is its mana value") writes it, and the layers read it off each card it reaches.
    OwnManaValue,
    /// The mana cost printed on the card the keyword is on, reduced by this much generic mana (never below no generic
    /// mana; colored symbols stay): "Its foretell cost is equal to its mana cost reduced by {2}."
    OwnManaCostLess(u32),
    /// Remove that many counters in all from among the permanents the payer controls that match ("Remove three counters
    /// from among artifacts you control"), of the kind named or of any kind; the payer says which
    /// where more than one way pays.
    RemoveCountersAmong {
        /// The kind of counter; any kind when absent.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        counter: Option<CounterKind>,
        /// How many counters in all.
        #[serde(default = "Amount::one", skip_serializing_if = "Amount::is_one")]
        count: Amount,
        /// The permanents the counters come from.
        from: Selector,
    },
    /// Tap any number of untapped permanents the payer controls that match, with total power at least that much
    /// (crew, CR 702.122a: "Tap any number of untapped creatures you control with total power 3 or more").
    TapPower {
        /// Which permanents may be chosen.
        filter: Selector,
        /// The least total power of the permanents tapped.
        power: u32,
        /// The cost of a crew ability (CR 702.122a), not of saddle or another tapping for power.
        #[serde(default, skip_serializing_if = "std::ops::Not::not")]
        r122_crew: bool,
    },
    /// Exile cards from the payer's graveyard that match.
    ExileFromGraveyard {
        /// Which cards may be chosen.
        filter: Selector,
        /// The cards may come from any player's graveyard ("from a graveyard"), not only the payer's own.
        #[serde(default, skip_serializing_if = "std::ops::Not::not")]
        any_player: bool,
        /// How many.
        #[serde(default = "Amount::one", skip_serializing_if = "Amount::is_one")]
        count: Amount,
    },
    /// Return permanents the payer controls that match to their owner's hand.
    ReturnToHand {
        /// Which permanents may be chosen.
        filter: Selector,
        /// How many.
        #[serde(default = "Amount::one", skip_serializing_if = "Amount::is_one")]
        count: Amount,
    },
    /// Exile permanents the payer controls that match ("Exile a creature you control").
    ExilePermanents {
        /// Which permanents may be chosen.
        filter: Selector,
        /// How many.
        #[serde(default = "Amount::one", skip_serializing_if = "Amount::is_one")]
        count: Amount,
    },
    /// Exile a spell on the stack the payer controls that matches ("Exile an instant or sorcery spell you control"); the
    /// spell leaves the stack and does not resolve.
    ExileSpell {
        /// Which spells may be chosen; the stack is implied.
        filter: Selector,
    },
    /// Exile cards from the payer's hand that match ("Exile a red card from your hand").
    ExileFromHand {
        /// Which cards may be chosen.
        filter: Selector,
        /// How many.
        #[serde(default = "Amount::one", skip_serializing_if = "Amount::is_one")]
        count: Amount,
    },
    /// Reveal cards from the payer's hand that match ("Reveal a Giant card from your hand"): they stay in the hand, every
    /// player sees them, and "the revealed card" names them.
    RevealFromHand {
        /// Which cards may be chosen.
        filter: Selector,
        /// How many.
        #[serde(default = "Amount::one", skip_serializing_if = "Amount::is_one")]
        count: Amount,
    },
    /// Discard or reveal cards from the payer's hand that match and are alike as a set ("Discard two nonland cards with
    /// the same name", "Reveal two cards from your hand that share a color").
    AlikeFromHand {
        /// Discarded rather than revealed.
        #[serde(default, skip_serializing_if = "std::ops::Not::not")]
        discard: bool,
        /// Which cards may be chosen.
        #[serde(default, skip_serializing_if = "Selector::is_empty")]
        filter: Selector,
        /// How many.
        count: Amount,
        /// What the chosen cards have in common.
        alike: Alike,
    },
    /// Tap untapped permanents of the payer that match and are alike as a set ("Tap two untapped creatures you control that
    /// share a creature type").
    Clread23TapAlike {
        /// Which permanents may be chosen.
        filter: Selector,
        /// How many.
        count: Amount,
        /// What the chosen permanents have in common.
        alike: Alike,
    },
    /// The source deals damage to the payer ("{CARDNAME} deals 2 damage to you").
    DamageToYou(Amount),
    /// Each other player gains this much life ("you may have each other player gain 6 life").
    OthersGainLife(u32),
    /// An opponent of the payer's choice gains this much life, chosen as the cost is paid ("you may have an opponent gain 3
    /// life").
    OpponentGainsLife(u32),
    /// The payer gets this many poison counters ("Ward—Get five poison counters.").
    GetPoison(u32),
    /// Unattach the source, an Equipment or Aura attached to a permanent (CR 701.3d); in an ability an Equipment or Aura
    /// gives the permanent it is attached to, that Equipment or Aura ("{T}, Unattach Shuriken: ...").
    Unattach,
    /// Unattach a permanent the selector names from what it is attached to (CR 701.3d): "Unattach an Equipment from
    /// Captain America"; the payer picks one, and the ability reads it as `Ref::Paid`.
    Lc4UnattachFrom {
        /// Which attached permanents may be unattached.
        filter: Selector,
    },
    /// The payer has the source's controller draw this many cards ("unless any opponent has you draw a card"): always
    /// payable, the draws are the controller's.
    R110ControllerDraws(u32),
    /// Reveal the value the source chose secretly ("Reveal the player you chose", "Reveal the creature type you chose"):
    /// payable while the source holds a secret choice; the choice is public from then on.
    R110RevealChosen,
    /// Exile the top cards of the payer's library face up.
    ExileTop(Amount),
    /// Collect evidence (CR 701.59): exile cards from the payer's graveyard with total mana value at least that much.
    CollectEvidence(u32),
    /// Collect evidence X (CR 701.59a): the payer announces X as the cost is paid during a resolution, then exiles cards
    /// from their graveyard with total mana value X or greater; the steps after the payment read that X.
    R6702CollectEvidenceX,
    /// Exile one or more permanents the payer controls that the selector names, with total mana value exactly the X
    /// announced (CR 601.2b): "Exile one or more other artifacts you control with total mana value X".
    R6702ExileTotalX {
        /// Which permanents the payer controls may be exiled.
        filter: Selector,
    },
    /// Sacrifice up to this many permanents the selector names, none included ("Sacrifice up to three permanents");
    /// `Ref::Paid` names them.
    R6702SacrificeUpTo {
        /// Which permanents may be chosen.
        filter: Selector,
        /// The most.
        most: u32,
    },
    /// Generic mana equal to the amount, counted as the cost is paid during a resolution ("echo {X}, where X is your life
    /// total").
    GenericOf(Amount),
    /// Exile any number of other cards from the payer's graveyard with at least this many card types among them
    /// (Nethergoyf's escape cost).
    ExileCardTypes(u32),
    /// Exile any number of cards the filter selects from the payer's graveyard with total mana value at least `total`
    /// ("Exile any number of historic cards from your graveyard with total mana value 30 or greater").
    ExileTotalValue {
        /// The cards that may be exiled, judged in the graveyard.
        filter: Selector,
        /// The least total mana value.
        total: u32,
        /// The total counts the mana symbols of this color among their mana costs instead ("with fifteen or more black
        /// mana symbols among their mana costs"; a hybrid symbol counts once for each of its colors).
        #[serde(default, skip_serializing_if = "Option::is_none")]
        symbols: Option<mtg_core::color::Color>,
    },
    /// Blight (Lorwyn Eclipsed): put that many -1/-1 counters on a creature the payer controls and picks.
    Blight(Amount),
    /// Behold (Lorwyn Eclipsed): choose a permanent the payer controls or reveal a card from their hand that matches.
    Behold {
        /// Which permanents and cards may be chosen.
        filter: Selector,
        /// How many.
        #[serde(default = "Amount::one", skip_serializing_if = "Amount::is_one")]
        count: Amount,
        /// "Behold an Elemental and exile it": what is beheld is then exiled, and a permanent spell remembers it.
        #[serde(default, skip_serializing_if = "std::ops::Not::not")]
        exile: bool,
    },
    /// Put cards that match from exile into their owners' graveyards ("Put two cards your opponents own from exile into
    /// their owners' graveyards"): exiled cards of any owner.
    ExiledToGraveyard {
        /// Which exiled cards may be chosen.
        filter: Selector,
        /// How many.
        #[serde(default = "Amount::one", skip_serializing_if = "Amount::is_one")]
        count: Amount,
    },
    /// Put cards the payer picks from one of their zones (hand, graveyard or battlefield) into their library.
    ToLibrary {
        /// The zone the cards come from.
        from: ZoneKind,
        /// Which cards may be chosen.
        filter: Selector,
        /// How many.
        #[serde(default = "Amount::one", skip_serializing_if = "Amount::is_one")]
        count: Amount,
        /// They go to the bottom of the library; the top when false.
        #[serde(default, skip_serializing_if = "std::ops::Not::not")]
        bottom: bool,
    },
    /// Waterbend (Avatar): that much generic mana (`X` is the number announced for the cost), which the payer may pay in
    /// part by tapping untapped artifacts and creatures they control, each paying {1}.
    Waterbend(Amount),
    /// That much generic mana of an activated ability, which the payer may pay in part by tapping untapped creatures they
    /// control, each paying {1} (Heirloom Epic: "For each mana in this ability's activation cost, you may tap an untapped
    /// creature you control rather than pay that mana"); paying it is not waterbending.
    CreaturesHelpPay(Amount),
    /// The X announced for the cost is at least this much ("X can't be 0"); pays nothing itself.
    XAtLeast(u32),
    /// "Spend only black mana on X." (CR 107.3): the mana paid for the X announced for the cost is of this color; pays
    /// nothing itself.
    XColor(mtg_core::color::Color),
    /// "Spend only black and/or red mana on X." (CR 107.3): each mana paid for the X announced for the cost is of one of
    /// the two colors, as for a hybrid symbol; pays nothing itself.
    R113XHybrid(mtg_core::color::Color, mtg_core::color::Color),
    /// "Spend only colored mana on X. No more than one mana of each color may be spent this way." (CR 107.3): the X
    /// announced is paid one mana of each of X different colors; pays nothing itself.
    R112XOneEachColor,
    /// Exile cards that match from one graveyard, any player's ("Exile two creature cards from a single graveyard"): every
    /// card picked has the same owner.
    R112ExileFromOneGraveyard {
        /// Which cards may be chosen.
        filter: Selector,
        /// How many.
        #[serde(default = "Amount::one", skip_serializing_if = "Amount::is_one")]
        count: Amount,
    },
    /// Put cards that match from one graveyard, any player's, on the bottom of their owner's library ("Put two cards from a
    /// single graveyard on the bottom of their owner's library"): every card picked has the same owner.
    R113BottomFromOneGraveyard {
        /// Which cards may be chosen.
        filter: Selector,
        /// How many.
        #[serde(default = "Amount::one", skip_serializing_if = "Amount::is_one")]
        count: Amount,
    },
    /// "Spend only mana of the chosen color to activate this ability.": every mana of the cost is paid with mana of the
    /// color the source chose, after the cost modifiers apply; pays nothing itself.
    ChosenColorOnly,
    /// The X announced for the cost is at most this amount, read as the payment is asked ("X can't be greater than the
    /// amount of life you gained this turn"); pays nothing itself. A payment an effect asks for (`Effect::Pay`) reads it,
    /// and so does the announcement of a spell that holds it as a required `AdditionalCost` (Open the Way).
    XAtMost(crate::value::Amount),
    /// The X of the cost is this amount, defined by the text and counted as the spell is cast or the ability activated
    /// (CR 107.3c, 601.2b): no player chooses it ("X is the number of pin counters on this artifact"); pays nothing
    /// itself. A spell holds it as a required `AdditionalCost`.
    XIs(crate::value::Amount),
    /// "X is the number of artifact and/or creature cards in an opponent's graveyard as you cast this spell" (CR 107.3c,
    /// 601.2b): the player picks the opponent as X is fixed, so X is the number of cards the selector names in the
    /// graveyard of one opponent of their choice, or in the hand where the selector says `In(Hand)`; pays nothing itself. A
    /// spell holds it as a required `AdditionalCost`, an activated ability in its cost beside the `{X}`.
    R121XIsPerOpponent(crate::refs::Selector),
    /// "As an additional cost to cast this spell, choose a creature type." (CR 601.2b): the caster chooses the value as the
    /// spell is announced; it pays nothing itself. The spell and the permanent it becomes read it as the value the source
    /// chose (`Pred::ChosenSubtype`). Only a spell holds it, as a required `AdditionalCost`.
    R110Choose(crate::trigger::EntersChoice),
    /// "As an additional cost to cast this spell, choose a creature you control or a warped creature card you own in
    /// exile." (CR 601.2b): the caster chooses one permanent they control that `filter` selects or one card they own in
    /// exile that `exiled` selects; it pays nothing itself, and the spell reads the choice as `Ref::Paid`, the
    /// permanent as it is on resolution or as it last existed.
    R6012ChooseOrExiled {
        /// Which permanents the caster controls may be chosen.
        filter: Selector,
        /// Which cards the caster owns in exile may be chosen.
        exiled: Selector,
    },
    /// "As an additional cost to cast this spell, choose a number between 0 and 5." (CR 601.2b): the caster announces the
    /// number as the X of the spell, from `least` to `most`; it pays nothing itself. Only a spell with no `{X}` holds it, as a
    /// required `AdditionalCost`, and reads it as `Amount::X` ("where X is the chosen number").
    R110ChooseNumber {
        /// The least number.
        least: u32,
        /// The greatest number.
        most: u32,
    },
    /// "Roll a d8" as a cost (CR 706, 602.2h): the payer rolls one die of that many sides as the costs are paid, and the
    /// result is the X of the ability ("Monstrosity X, where X is the result"). Only an ability with no `{X}` holds it.
    R114RollDie(u32),
    /// Forage (Bloomburrow): exile three cards from the payer's graveyard or sacrifice a Food they control.
    Forage,
    /// Craft materials (CR 702.167): exile permanents the payer controls and/or cards in their graveyard that match, other than the source.
    Craft {
        /// Which permanents and cards may be chosen.
        filter: Selector,
        /// How many; X for "one or more".
        #[serde(default = "Amount::one", skip_serializing_if = "Amount::is_one")]
        count: Amount,
        /// The least X when the count is X (1 when absent).
        #[serde(default, skip_serializing_if = "Option::is_none")]
        least: Option<u32>,
        /// What the materials have in common as a set ("Craft with two that share a card type"); nothing when absent.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        alike: Option<Alike>,
    },
    /// One of these costs, chosen by the caster as the spell is announced ("discard a card or pay 3 life"): the only item of
    /// the required additional cost of a spell.
    OneOf(Vec<Cost>),
    /// Not paid: an activated ability costs `mana` more or less as many times as `per` counts, while `condition` holds
    /// ("This ability costs {1} less to activate for each artifact you control."); generic mana goes down to nothing. A
    /// count of its target ("for each color of the creature it targets") is read once the targets are announced.
    Changed {
        /// More or less.
        change: CostChange,
        /// The mana added or taken off each time.
        mana: ManaCostX,
        /// How many times.
        #[serde(default = "Amount::one", skip_serializing_if = "Amount::is_one")]
        per: Amount,
        /// The fact the change needs; always when absent.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        condition: Option<Condition>,
    },
}

/// What the cards of a set have in common (`CostItem::AlikeFromHand`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum Alike {
    /// They all have the same name.
    SameName,
    /// They all have one color in common.
    ShareColor,
    /// They all lie in one graveyard: they have the same owner.
    R112SameOwner,
    /// They all have one card type in common (CR 702.167a: "two that share a card type").
    R702ShareCardType,
    /// They all have one creature type in common: a pick of the creature type chosen with the same cost, before it is
    /// chosen (CR 601.2b).
    R6012ShareCreatureType,
}

/// The parts of a cost, paid together; a cost of one mana part is written as its mana text.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Default)]
pub struct Cost(pub Vec<CostItem>);

impl CostItem {
    /// The amount a part counts (its life, energy, cards, counters or objects), `None` for a part that counts nothing.
    pub fn amount_mut(&mut self) -> Option<&mut Amount> {
        match self {
            CostItem::PayLife(amount)
            | CostItem::PayEnergy(amount)
            | CostItem::Mill(amount)
            | CostItem::Draw(amount)
            | CostItem::DiscardRandom(amount)
            | CostItem::DamageToYou(amount)
            | CostItem::ExileTop(amount)
            | CostItem::Blight(amount)
            | CostItem::Waterbend(amount)
            | CostItem::CreaturesHelpPay(amount) => Some(amount),
            CostItem::RemoveCounters { count, .. }
            | CostItem::RemoveCountersAmong { count, .. }
            | CostItem::PutCounters { count, .. }
            | CostItem::SpendCounters { count, .. }
            | CostItem::UntapPermanents { count, .. }
            | CostItem::Sacrifice { count, .. }
            | CostItem::Discard { count, .. }
            | CostItem::TapPermanents { count, .. }
            | CostItem::Clread23TapAlike { count, .. }
            | CostItem::ExileFromGraveyard { count, .. }
            | CostItem::R112ExileFromOneGraveyard { count, .. }
            | CostItem::R113BottomFromOneGraveyard { count, .. }
            | CostItem::ExileFromHand { count, .. }
            | CostItem::RevealFromHand { count, .. }
            | CostItem::AlikeFromHand { count, .. }
            | CostItem::ReturnToHand { count, .. }
            | CostItem::ExilePermanents { count, .. }
            | CostItem::Behold { count, .. }
            | CostItem::ExiledToGraveyard { count, .. }
            | CostItem::ToLibrary { count, .. } => Some(count),
            _ => None,
        }
    }
}

impl Cost {
    /// A cost of mana only.
    pub fn mana(cost: ManaCostX) -> Cost {
        Cost(vec![CostItem::Mana(cost)])
    }

    /// Whether any mana part holds an `{X}`, or any part counts the X announced ("Pay X life", "Sacrifice X creatures").
    pub fn has_x(&self) -> bool {
        self.0.iter().any(|item| match item {
            CostItem::Mana(mana) => mana.has_x(),
            CostItem::PayLife(amount)
            | CostItem::PayEnergy(amount)
            | CostItem::Mill(amount)
            | CostItem::Draw(amount)
            | CostItem::DiscardRandom(amount)
            | CostItem::DamageToYou(amount)
            | CostItem::ExileTop(amount)
            | CostItem::Blight(amount)
            | CostItem::Waterbend(amount)
            | CostItem::CreaturesHelpPay(amount) => *amount == Amount::X,
            CostItem::RemoveCountersAmong { count, .. }
            | CostItem::PutCounters { count, .. }
            | CostItem::SpendCounters { count, .. }
            | CostItem::UntapPermanents { count, .. }
            | CostItem::RemoveCounters { count, .. }
            | CostItem::Sacrifice { count, .. }
            | CostItem::Discard { count, .. }
            | CostItem::TapPermanents { count, .. }
            | CostItem::Clread23TapAlike { count, .. }
            | CostItem::ExileFromGraveyard { count, .. }
            | CostItem::R112ExileFromOneGraveyard { count, .. }
            | CostItem::R113BottomFromOneGraveyard { count, .. }
            | CostItem::ExileFromHand { count, .. }
            | CostItem::RevealFromHand { count, .. }
            | CostItem::AlikeFromHand { count, .. }
            | CostItem::ReturnToHand { count, .. }
            | CostItem::ExilePermanents { count, .. }
            | CostItem::Behold { count, .. }
            | CostItem::ExiledToGraveyard { count, .. }
            | CostItem::ToLibrary { count, .. } => *count == Amount::X,
            CostItem::OneOf(costs) => costs.iter().any(Cost::has_x),
            CostItem::R6702CollectEvidenceX | CostItem::R6702ExileTotalX { .. } => true,
            _ => false,
        })
    }
}

impl Serialize for Cost {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        match self.0.as_slice() {
            [CostItem::Mana(mana)] => serializer.serialize_str(&mana.to_string()),
            items => items.serialize(serializer),
        }
    }
}

struct CostVisitor;

impl<'de> Visitor<'de> for CostVisitor {
    type Value = Cost;

    fn expecting(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("a mana cost such as \"{1}{R}\" or a list of cost parts")
    }

    fn visit_str<E: de::Error>(self, text: &str) -> Result<Cost, E> {
        ManaCostX::from_str(text)
            .map(Cost::mana)
            .map_err(|error| E::custom(error.to_string()))
    }

    fn visit_seq<A: SeqAccess<'de>>(self, seq: A) -> Result<Cost, A::Error> {
        Vec::<CostItem>::deserialize(de::value::SeqAccessDeserializer::new(seq)).map(Cost)
    }
}

impl<'de> Deserialize<'de> for Cost {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Cost, D::Error> {
        deserializer.deserialize_any(CostVisitor)
    }
}

#[cfg(test)]
mod tests {
    //! Goal: a cost of mana alone is its text, any other cost is a list of parts, and both read back identically.
    use super::*;
    use mtg_core::card::CardType;
    use rstest::rstest;

    use crate::refs::{Pred, Ref};

    fn mana(text: &str) -> CostItem {
        CostItem::Mana(text.parse().unwrap())
    }

    #[rstest]
    #[case::mana_only(Cost(vec![mana("{2}{R}")]), r#""{2}{R}""#)]
    #[case::with_x(Cost(vec![mana("{X}{G}")]), r#""{X}{G}""#)]
    #[case::empty(Cost(vec![]), "[]")]
    #[case::tap_only(Cost(vec![CostItem::Tap]), r#"["Tap"]"#)]
    #[case::fetchland(
        Cost(vec![CostItem::Tap, CostItem::PayLife(Amount::Fixed(1)), CostItem::SacrificeSelf]),
        r#"["Tap",{"PayLife":1},"SacrificeSelf"]"#
    )]
    #[case::mana_and_tap(Cost(vec![mana("{2}"), CostItem::Tap]), r#"[{"Mana":"{2}"},"Tap"]"#)]
    #[case::exiling_the_source(
        Cost(vec![mana("{3}{G}{G}"), CostItem::ExileSelf]),
        r#"[{"Mana":"{3}{G}{G}"},"ExileSelf"]"#
    )]
    #[case::discarding_the_source(
        Cost(vec![mana("{U/R}{U/R}"), CostItem::DiscardSelf]),
        r#"[{"Mana":"{U/R}{U/R}"},"DiscardSelf"]"#
    )]
    #[case::sacrifice(
        Cost(vec![CostItem::Sacrifice { filter: Selector(vec![Pred::Type(CardType::Creature)]), count: Amount::Fixed(2) }]),
        r#"[{"Sacrifice":{"filter":[{"Type":"Creature"}],"count":2}}]"#
    )]
    #[case::damage_to_you(Cost(vec![CostItem::DamageToYou(Amount::Fixed(2))]), r#"[{"DamageToYou":2}]"#)]
    #[case::unattach(Cost(vec![CostItem::Unattach]), r#"["Unattach"]"#)]
    #[case::exile_top(Cost(vec![CostItem::ExileTop(Amount::Fixed(3))]), r#"[{"ExileTop":3}]"#)]
    #[case::evidence(Cost(vec![CostItem::CollectEvidence(6)]), r#"[{"CollectEvidence":6}]"#)]
    #[case::blight(Cost(vec![CostItem::Blight(Amount::Fixed(1))]), r#"[{"Blight":1}]"#)]
    #[case::forage(Cost(vec![CostItem::Forage]), r#"["Forage"]"#)]
    #[case::waterbend(Cost(vec![CostItem::Waterbend(Amount::Fixed(3))]), r#"[{"Waterbend":3}]"#)]
    #[case::waterbend_x(Cost(vec![CostItem::Waterbend(Amount::X)]), r#"[{"Waterbend":"X"}]"#)]
    #[case::creatures_help_pay(Cost(vec![CostItem::CreaturesHelpPay(Amount::Fixed(4))]), r#"[{"CreaturesHelpPay":4}]"#)]
    #[case::evidence_x(Cost(vec![CostItem::R6702CollectEvidenceX]), r#"["R6702CollectEvidenceX"]"#)]
    #[case::sacrifice_up_to(
        Cost(vec![CostItem::R6702SacrificeUpTo { filter: Selector::default(), most: 3 }]),
        r#"[{"R6702SacrificeUpTo":{"filter":[],"most":3}}]"#
    )]
    #[case::exile_total_x(
        Cost(vec![CostItem::R6702ExileTotalX { filter: Selector(vec![Pred::Other]) }]),
        r#"[{"R6702ExileTotalX":{"filter":["Other"]}}]"#
    )]
    #[case::exiled_to_graveyard(
        Cost(vec![CostItem::ExiledToGraveyard { filter: Selector(vec![Pred::OwnedBy(Ref::Opponents)]), count: Amount::Fixed(2) }]),
        r#"[{"ExiledToGraveyard":{"filter":[{"OwnedBy":"Opponents"}],"count":2}}]"#
    )]
    #[case::behold(
        Cost(vec![CostItem::Behold { filter: Selector(vec![Pred::Type(CardType::Creature)]), count: Amount::one(), exile: false }]),
        r#"[{"Behold":{"filter":[{"Type":"Creature"}]}}]"#
    )]
    #[case::behold_exile(
        Cost(vec![CostItem::Behold { filter: Selector(vec![Pred::Type(CardType::Creature)]), count: Amount::one(), exile: true }]),
        r#"[{"Behold":{"filter":[{"Type":"Creature"}],"exile":true}}]"#
    )]
    #[case::to_library(
        Cost(vec![CostItem::ToLibrary { from: ZoneKind::Hand, filter: Selector(vec![]), count: Amount::one(), bottom: true }]),
        r#"[{"ToLibrary":{"from":"Hand","filter":[],"bottom":true}}]"#
    )]
    #[case::from_any_graveyard(
        Cost(vec![CostItem::ExileFromGraveyard { filter: Selector(vec![]), any_player: true, count: Amount::one() }]),
        r#"[{"ExileFromGraveyard":{"filter":[],"any_player":true}}]"#
    )]
    fn costs_have_stable_json(#[case] value: Cost, #[case] json: &str) {
        assert_eq!(serde_json::to_string(&value).unwrap(), json);
        assert_eq!(serde_json::from_str::<Cost>(json).unwrap(), value);
    }

    #[rstest]
    #[case::number("3", "invalid type")]
    #[case::bad_symbol(r#""{Y}""#, "unsupported mana symbol")]
    #[case::bad_part(r#"["Teleport"]"#, "unknown variant `Teleport`")]
    fn bad_costs_say_why(#[case] json: &str, #[case] expected: &str) {
        let error = serde_json::from_str::<Cost>(json).unwrap_err().to_string();
        assert!(error.contains(expected), "{error}");
    }

    #[test]
    fn x_is_found_in_mana_and_life_parts() {
        assert!(Cost(vec![mana("{X}{R}")]).has_x());
        assert!(Cost(vec![CostItem::PayLife(Amount::X)]).has_x());
        assert!(Cost(vec![CostItem::R6702CollectEvidenceX]).has_x());
        assert!(
            Cost(vec![CostItem::R6702ExileTotalX {
                filter: Selector::default()
            }])
            .has_x()
        );
        assert!(
            !Cost(vec![CostItem::R6702SacrificeUpTo {
                filter: Selector::default(),
                most: 3
            }])
            .has_x()
        );
        assert!(!Cost(vec![mana("{2}"), CostItem::Tap]).has_x());
    }
}
