//! Abilities: the rules kinds a card face is made of.

use serde::{Deserialize, Serialize};

use crate::card::Span;
use crate::cost::Cost;
use crate::effect::Effect;
use crate::keyword::Keyword;
use crate::mana::ManaCostX;
use crate::modify::{GameRule, Modification};
use crate::refs::{Ref, Selector, TargetSpec, ZoneKind};
use crate::trigger::{ReplaceBy, ReplaceWhen, TriggerPattern};
use crate::value::{Amount, CastWay, Condition, CounterKind};

/// When an activated ability may be activated.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default, Serialize, Deserialize)]
pub enum Timing {
    /// Whenever the player has priority.
    #[default]
    Instant,
    /// Only when the player could cast a sorcery.
    Sorcery,
    /// "Activate only as an instant" of a mana ability: whenever the player has priority, never while a spell or ability
    /// is being paid for, so the ability is no source of a payment.
    AsInstant,
}

impl Timing {
    /// Whether this is the default timing, so serialization can leave it out.
    pub const fn is_instant(&self) -> bool {
        matches!(self, Timing::Instant)
    }
}

/// Who may activate an ability.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default, Serialize, Deserialize)]
pub enum Activators {
    /// The controller of the permanent (the default).
    #[default]
    Controller,
    /// Any player (CR 602.2).
    Anyone,
    /// The opponents of its controller.
    Opponents,
    /// Its owner, whoever controls it ("Only this creature's owner may activate this ability").
    Owner,
    /// The controller of the permanent it is attached to ("Only the controller of the enchanted creature may activate
    /// this ability"); nobody while it is attached to nothing.
    R113AttachedController,
    /// The player whose resolved spell or ability gave the ability for a time (`Ref::Granter`): "Only you may activate this
    /// ability" in the words a spell grants (CR 602.2); nobody for an ability the object has of its own.
    R6022Granter,
}

impl Activators {
    /// Whether this is the default, so serialization can leave it out.
    pub const fn is_controller(&self) -> bool {
        matches!(self, Activators::Controller)
    }
}

/// A limit on how often an ability can be used.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum Limit {
    /// Once each turn.
    OncePerTurn,
    /// Once each game for the object that has it (an exhaust ability, CR 702.177).
    OncePerGame,
    /// This many times each turn (a limit of 2 or 3, CR 602.5b).
    TimesPerTurn(u32),
    /// "Do this only once each turn" on a trigger whose first step is optional: spent only when that step is done.
    OncePerTurnDone,
    /// A power-up ability ("Power-up — {cost}: effect"): activated only once for the object that has it, once more for
    /// each `GameRule::PowerUpAgain` that reaches it, and its cost is reduced by the object's mana cost while the object
    /// entered the battlefield this turn.
    PowerUp,
}

impl Limit {
    /// The limit of a triggered ability whose first step is a choice ("you may", "you may pay"): "do this only once
    /// each turn" counts the times it is done, whatever card it looks at before the choice; the same limit on a step that is always done is a plain once each turn.
    pub fn done_once(effects: &[crate::effect::Effect]) -> Self {
        use crate::effect::Effect;
        let first = effects
            .iter()
            .find(|effect| !matches!(effect, Effect::LookAtTop { .. }));
        match first {
            Some(Effect::May { .. } | Effect::Pay { .. }) => Limit::OncePerTurnDone,
            _ => Limit::OncePerTurn,
        }
    }
}

/// The loyalty cost of a planeswalker ability (CR 606.4).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
pub enum LoyaltyCost {
    /// Put this many loyalty counters on the planeswalker.
    Plus(u32),
    /// Remove this many.
    Minus(u32),
    /// Neither.
    Zero,
    /// Remove X loyalty counters.
    MinusX,
}

impl LoyaltyCost {
    /// The change the cost makes to the loyalty counters of its planeswalker: positive when it puts counters on, negative
    /// when it removes them. `None` for `-X`, whose X is chosen when the ability is announced.
    pub fn change(self) -> Option<i32> {
        match self {
            LoyaltyCost::Plus(n) => i32::try_from(n).ok(),
            LoyaltyCost::Minus(n) => i32::try_from(n).ok().map(i32::wrapping_neg),
            LoyaltyCost::Zero => Some(0),
            LoyaltyCost::MinusX => None,
        }
    }
}

/// Whether a cost modifier makes spells cost more or less.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum CostChange {
    /// Costs more.
    Increase,
    /// Costs less (CR 601.2f): generic mana takes generic mana, a colored symbol one symbol of its color and, once the
    /// cost has none left, one generic mana (CR 118.7c, 118.7d).
    Reduce,
    /// Costs less, each colored symbol of the mana taking one symbol of its color and nothing else: "This effect reduces
    /// only the amount of colored mana you pay." Spells only.
    ReduceColored,
    /// Costs less, each colored symbol of the mana taking one symbol of its color or else one generic mana (CR 601.2f):
    /// "costs {U} (or {1}) less to cast". Spells only.
    R122ReduceOrGeneric,
}

/// A kind of activated ability whose cost a modifier changes or whose activation a prohibition forbids.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum ActivationKind {
    /// Any activated ability that is not a mana ability.
    Any,
    /// Any activated ability that is neither a mana ability nor a loyalty ability.
    AnyButLoyalty,
    /// A loyalty ability of a planeswalker (CR 606).
    Loyalty,
    /// The equip ability (CR 702.6).
    Equip,
    /// The cycling ability (CR 702.29).
    Cycling,
    /// The unearth ability (CR 702.84).
    Unearth,
    /// Ninjutsu (CR 702.49).
    Ninjutsu,
    /// A mana ability (CR 605).
    Mana,
    /// Every activated ability, mana abilities included (CR 605.1a).
    Every,
    /// A power-up ability (`Limit::PowerUp`).
    PowerUp,
    /// An activated ability with {T} in its cost, a mana ability included ("activated abilities with {T} in their costs").
    TapCost,
    /// Unlocking a door of a Room (CR 709.5e): a special action, not an ability, whose cost only a modifier of this kind
    /// changes ("Unlock costs you pay cost {1} less").
    Unlock,
    /// Turning a face-down permanent face up for its morph or megamorph cost (CR 702.37e): a special action, not an
    /// ability, whose cost only a modifier of this kind changes ("All morph costs cost {2} more").
    Morph,
    /// An exhaust ability (CR 702.177): an activated ability activated only once ("Exhaust abilities ... cost {2} less").
    Exhaust,
    /// A boast ability (CR 702.142): activated only if its source attacked this turn and only once each turn.
    Boast,
    /// The buyback cost of a spell (CR 702.27): an additional cost, not an ability, whose mana only a modifier of this
    /// kind changes ("Buyback costs cost {2} less").
    Buyback,
    /// A craft ability (CR 702.167): "while you're activating a craft ability".
    R6701Craft,
    /// Foretelling a card (CR 702.143a): a special action, not an ability, whose cost only a modifier of this kind changes
    /// ("Foretelling cards from your hand costs {1} less") and whose timing only an `InstantActivation` of it opens.
    R110Foretell,
}

/// Whether a count is zero, so serialization can leave it out.
#[allow(clippy::trivially_copy_pass_by_ref)]
const fn is_zero(count: &u32) -> bool {
    *count == 0
}

/// Whether a flag is off, so serialization can leave it out (serde calls it with a reference).
#[allow(clippy::trivially_copy_pass_by_ref)]
const fn is_false(flag: &bool) -> bool {
    !*flag
}

/// A sticker of a sticker sheet (CR 123) and the tickets it costs to put on a permanent.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub enum Sticker {
    /// A name sticker: the permanent's name gains these words (a text change of its name, layer 3).
    Name {
        /// The words on the sticker.
        words: String,
        /// The ticket cost.
        #[serde(default, skip_serializing_if = "is_zero")]
        tickets: u32,
    },
    /// An ability sticker: the permanent has the ability (layer 6).
    Ability {
        /// The ability.
        ability: Box<Ability>,
        /// The ticket cost.
        #[serde(default, skip_serializing_if = "is_zero")]
        tickets: u32,
    },
    /// A power/toughness sticker: the permanent's power and toughness become these (layer 7b).
    PowerToughness {
        /// The power.
        power: i32,
        /// The toughness.
        toughness: i32,
        /// The ticket cost.
        #[serde(default, skip_serializing_if = "is_zero")]
        tickets: u32,
    },
    /// An art sticker: it changes no characteristic.
    Art {},
}

/// The kind of a sticker (CR 123): what "a name sticker", "an art sticker" and the like name.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub enum StickerKind {
    /// A name sticker.
    Name,
    /// An ability sticker.
    Ability,
    /// A power/toughness sticker.
    PowerToughness,
    /// An art sticker.
    Art,
}

/// A test of the words of a name sticker (CR 123): its letters, not its spaces or punctuation, are counted.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum NameWords {
    /// "with eight or more letters".
    LettersAtLeast(u32),
    /// "with seven or fewer letters".
    LettersAtMost(u32),
    /// "that begins with the chosen letter": the letter the resolution chose under this name (`ValueKind::Letter`).
    BeginsWithChosen(String),
}

impl NameWords {
    /// How many letters the words have.
    pub fn letters(words: &str) -> u32 {
        let count = words.chars().filter(|c| c.is_alphabetic()).count();
        u32::try_from(count).unwrap_or(u32::MAX)
    }

    /// Whether the words pass the test; `chosen` is the letter chosen under the name a `BeginsWithChosen` gives.
    pub fn holds(&self, words: &str, chosen: Option<char>) -> bool {
        match self {
            NameWords::LettersAtLeast(at_least) => NameWords::letters(words) >= *at_least,
            NameWords::LettersAtMost(at_most) => NameWords::letters(words) <= *at_most,
            NameWords::BeginsWithChosen(_) => {
                let first = words.chars().find(|c| c.is_alphabetic());
                matches!((first, chosen), (Some(first), Some(chosen)) if first.eq_ignore_ascii_case(&chosen))
            }
        }
    }

    /// How many times the letter stands in the words, in either case.
    pub fn letter_count(words: &str, letter: char) -> u32 {
        let count = words
            .chars()
            .filter(|c| c.eq_ignore_ascii_case(&letter))
            .count();
        u32::try_from(count).unwrap_or(u32::MAX)
    }
}

impl StickerKind {
    /// The words of the kind before "sticker": "name", "ability", "power and toughness", "art".
    pub const fn word(self) -> &'static str {
        match self {
            StickerKind::Name => "name",
            StickerKind::Ability => "ability",
            StickerKind::PowerToughness => "power and toughness",
            StickerKind::Art => "art",
        }
    }

    /// The article before the kind's word: "an" before a vowel sound.
    pub const fn article(self) -> &'static str {
        match self {
            StickerKind::Ability | StickerKind::Art => "an",
            StickerKind::Name | StickerKind::PowerToughness => "a",
        }
    }
}

impl Sticker {
    /// The tickets it costs to put on a permanent.
    pub const fn tickets(&self) -> u32 {
        match self {
            Sticker::Name { tickets, .. }
            | Sticker::Ability { tickets, .. }
            | Sticker::PowerToughness { tickets, .. } => *tickets,
            Sticker::Art {} => 0,
        }
    }

    /// The kind of the sticker.
    pub const fn kind(&self) -> StickerKind {
        match self {
            Sticker::Name { .. } => StickerKind::Name,
            Sticker::Ability { .. } => StickerKind::Ability,
            Sticker::PowerToughness { .. } => StickerKind::PowerToughness,
            Sticker::Art {} => StickerKind::Art,
        }
    }

    /// The number of unique vowels on the sticker (A, E, I, O, U and Y, either case); only a name sticker has words.
    pub fn unique_vowels(&self) -> u32 {
        let Sticker::Name { words, .. } = self else {
            return 0;
        };
        let found: std::collections::BTreeSet<char> = words
            .chars()
            .map(|c| c.to_ascii_lowercase())
            .filter(|c| matches!(c, 'a' | 'e' | 'i' | 'o' | 'u' | 'y'))
            .collect();
        u32::try_from(found.len()).unwrap_or(0)
    }
}

/// One ability of a card face.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub enum Ability {
    /// What an instant or sorcery does as it resolves.
    Spell {
        /// The targets, chosen as the spell is cast.
        #[serde(default, skip_serializing_if = "Vec::is_empty")]
        targets: Vec<TargetSpec>,
        /// What it does.
        effects: Vec<Effect>,
    },
    /// "Cost: effect" (CR 602). A mana ability is one with no targets that only adds mana.
    Activated {
        /// The cost.
        cost: Cost,
        /// When it may be activated.
        #[serde(default, skip_serializing_if = "Timing::is_instant")]
        timing: Timing,
        /// "Activate only if ..." (CR 602.5b): what must hold as it is activated.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        condition: Option<Condition>,
        /// How often.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        limit: Option<Limit>,
        /// Who may activate it.
        #[serde(default, skip_serializing_if = "Activators::is_controller")]
        by: Activators,
        /// The zone it can be activated from.
        #[serde(default, skip_serializing_if = "ZoneKind::is_battlefield")]
        from: ZoneKind,
        /// "This ability can't be copied" (CR 707.10): an effect that would copy it on the stack makes no copy.
        #[serde(default, skip_serializing_if = "is_false")]
        uncopiable: bool,
        /// The targets, chosen as it is activated.
        #[serde(default, skip_serializing_if = "Vec::is_empty")]
        targets: Vec<TargetSpec>,
        /// What it does.
        effects: Vec<Effect>,
    },
    /// A planeswalker's loyalty ability (CR 606).
    Loyalty {
        /// The change in loyalty.
        cost: LoyaltyCost,
        /// "Activate only if ..." (CR 602.5b): what must hold as it is activated.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        condition: Option<Condition>,
        /// The targets.
        #[serde(default, skip_serializing_if = "Vec::is_empty")]
        targets: Vec<TargetSpec>,
        /// What it does.
        effects: Vec<Effect>,
    },
    /// "When / whenever / at ..." (CR 603).
    Triggered {
        /// The event it waits for.
        when: TriggerPattern,
        /// The intervening "if" (CR 603.4), checked on trigger and on resolution.
        #[serde(rename = "if", default, skip_serializing_if = "Option::is_none")]
        intervening_if: Option<Condition>,
        /// How often it can trigger.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        limit: Option<Limit>,
        /// The zone the source must be in for it to trigger.
        #[serde(default, skip_serializing_if = "ZoneKind::is_battlefield")]
        from: ZoneKind,
        /// The targets, chosen as it is put on the stack.
        #[serde(default, skip_serializing_if = "Vec::is_empty")]
        targets: Vec<TargetSpec>,
        /// What it does.
        effects: Vec<Effect>,
    },
    /// A static ability that changes objects continuously (CR 604, 613).
    Static {
        /// The objects it affects.
        affected: Ref,
        /// The changes.
        mods: Vec<Modification>,
        /// It applies only while this holds.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        condition: Option<Condition>,
        /// Whether this is a characteristic-defining ability (CR 604.3): it defines the power and toughness, colours,
        /// types or subtypes of its own object, works in every zone and applies first in its layer.
        #[serde(default, skip_serializing_if = "is_false")]
        defining: bool,
        /// The zone the source must be in.
        #[serde(default, skip_serializing_if = "ZoneKind::is_battlefield")]
        from: ZoneKind,
    },
    /// A static ability that changes a rule of the game (CR 604): "players can't gain life", "this creature attacks
    /// each combat if able".
    Rule {
        /// The rule.
        rule: GameRule,
        /// It applies only while this holds.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        condition: Option<Condition>,
        /// The zone the source must be in: the battlefield, or the stack for a spell that can't be countered.
        #[serde(default, skip_serializing_if = "ZoneKind::is_battlefield")]
        from: ZoneKind,
    },
    /// A replacement or prevention effect (CR 614, 615).
    Replacement {
        /// The event replaced.
        when: ReplaceWhen,
        /// What happens instead.
        by: ReplaceBy,
        /// It applies only while this holds.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        condition: Option<Condition>,
        /// The zone the source must be in.
        #[serde(default, skip_serializing_if = "ZoneKind::is_battlefield")]
        from: ZoneKind,
    },
    /// Spells cost more or less to cast (CR 601.2f).
    CostModifier {
        /// The spells affected; `This` for the spell with this ability.
        applies_to: Selector,
        /// More or less.
        change: CostChange,
        /// The mana added or removed each time.
        mana: ManaCostX,
        /// How many times.
        #[serde(default = "Amount::one", skip_serializing_if = "Amount::is_one")]
        per: Amount,
        /// It applies only while this holds.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        condition: Option<Condition>,
        /// The change is to the cost of activating abilities of this kind (the objects `applies_to` selects have them), not
        /// to the cost of casting spells.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        activating: Option<ActivationKind>,
        /// Only what these players activate, whoever controls the object with the ability ("abilities you activate", CR
        /// 602.2a); anybody's activations when absent. Abilities only.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        by: Option<Ref>,
        /// Only an activation with a target this selects ("equip abilities that target this creature"), judged with the
        /// targets announced; before they are, while some object in play matches. Abilities only.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        targeting: Option<Selector>,
        /// A reduction never takes the cost below this much mana (the cost itself when it is already less); an increase
        /// raises the total to this much once every other change is made ("costs three mana to cast").
        #[serde(default, skip_serializing_if = "is_zero")]
        least: u32,
        /// Life the caster pays besides the mana, each time, with the other parts of the cost ("cost an additional 3 life
        /// to cast", CR 119.4): an increase of spells only.
        #[serde(default, skip_serializing_if = "is_zero")]
        life: u32,
    },
    /// "As an additional cost to cast this spell, you may ..." (CR 118.8): a cost the caster may pay as the spell is announced,
    /// read by `Condition::AdditionalCostPaid`; without "you may" (`required`) the spell is cast only by paying it (CR 601.2b).
    AdditionalCost {
        /// The cost, paid in addition to the others.
        cost: Cost,
        /// The caster must pay the cost: a spell whose caster cannot is not cast.
        #[serde(default, skip_serializing_if = "is_false")]
        required: bool,
        /// The caster may pay it any number of times, counted by `Amount::AdditionalPaid` ("you may exile any number of
        /// white cards from your hand": one card each time); only a cost that is not `required`.
        #[serde(default, skip_serializing_if = "is_false")]
        repeatable: bool,
    },
    /// "If [condition], you may cast this spell without paying its mana cost." (CR 118.9): an alternative cost of zero mana that
    /// is open while the condition holds; the additional costs, the commander tax and the cost modifiers still apply (CR 118.9d).
    FreeCast {
        /// The cast is open only while this holds for the caster; always when absent.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        condition: Option<Condition>,
        /// What is paid in place of the mana cost ("You may sacrifice a Mountain rather than pay this spell's mana cost.",
        /// CR 118.9); nothing when absent.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        cost: Option<Cost>,
    },
    /// "You may pay {0} rather than pay the equip cost of the first equip ability you activate each turn." (CR 118.9): the
    /// controller activates the abilities of the kind with the cost the keyword prints replaced by {0} while the condition
    /// holds for them; the rest of the cost (the discard of cycling) and the cost modifiers still apply.
    FreeActivation {
        /// The kind of ability: equip, cycling or unearth.
        kind: ActivationKind,
        /// The cost is replaced only while this holds for the controller; always when absent.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        condition: Option<Condition>,
    },
    /// "You may activate equip abilities any time you could cast an instant." (CR 602.5d): the controller activates the
    /// abilities of the kind that are activated only as a sorcery at instant speed while the condition holds for them. Of
    /// loyalty abilities it opens this permanent's own alone (The Wandering Emperor).
    InstantActivation {
        /// The kind of ability.
        kind: ActivationKind,
        /// The permission holds only while this holds for the controller; always when absent.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        condition: Option<Condition>,
    },
    /// An alternative cost to cast this card for (CR 118.9) with the zone it is cast from, the condition that opens it and
    /// the timing: one row of the table of alternative costs (warp, surge, web-slinging, impending). The spell remembers the
    /// way it was cast (`Condition::CastWith`), and what the permanent does because of it is written as abilities that read
    /// that condition.
    AltCast {
        /// The tag the spell and the permanent remember.
        way: CastWay,
        /// What is paid in place of the mana cost; nothing when absent (a free cast).
        #[serde(default, skip_serializing_if = "Option::is_none")]
        cost: Option<Cost>,
        /// The zone the card is cast from.
        #[serde(default = "ZoneKind::hand", skip_serializing_if = "ZoneKind::is_hand")]
        from: ZoneKind,
        /// The cast is open only while this holds for the caster; always when absent.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        condition: Option<Condition>,
        /// The card is cast as though it had flash.
        #[serde(default, skip_serializing_if = "is_false")]
        flash: bool,
    },
    /// "Cast this spell only during combat." (CR 601.3): the spell is cast only while the condition holds for the caster,
    /// in every way it can be cast.
    CastOnly {
        /// What must hold as the spell is cast.
        condition: Condition,
    },
    /// "You can't choose an untapped creature as this spell's target as you cast it." (CR 601.2c): an object `what`
    /// selects is not offered as a target of the spell as it is cast; the targets are not judged by it again as the
    /// spell resolves.
    CantTargetAsCast {
        /// The objects the caster can't choose.
        what: crate::refs::Selector,
    },
    /// "Any time you could mulligan and this card is in your hand, you may exile all the cards from your hand, then draw
    /// that many cards." (CR 103.5): offered with each keep-or-mulligan decision while the card is in its owner's hand;
    /// the decision is asked again of the new hand, and no mulligan is taken.
    R115MulliganExile,
    /// "You may discard this card any time you could cast an instant." (CR 116.2): a special action of the player whose
    /// hand holds the card, offered whenever they hold priority; the discard uses no stack.
    R120DiscardAnyTime,
    /// "As you create your deck, circle two of the colors below.": a choice made as the deck is built, asked of the owner
    /// for each copy before the game begins; the colors are public, part of the copiable values of the card and read by
    /// `Produce::Circled`. The number is how many colors are circled.
    CircleColors(u32),
    /// "If this card is in your opening hand, you may begin the game with it on the battlefield." (CR 103.6): the card
    /// is asked about once its owner has kept a hand.
    OpeningHand,
    /// "If this card is in your opening hand and you're not the starting player, you may begin the game with it on the
    /// battlefield with a luck counter on it. If you do, exile a card from your hand." (CR 103.6): `OpeningHand` with
    /// the conditions and riders of Gemstone Caverns.
    OpeningHandWith {
        /// Only a player who is not the starting player may.
        #[serde(default, skip_serializing_if = "is_false")]
        not_starting: bool,
        /// The counter it begins the game with, if any.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        counter: Option<CounterKind>,
        /// How many cards its owner then exiles from their hand.
        #[serde(default, skip_serializing_if = "is_zero")]
        exile_from_hand: u32,
    },
    /// "You may reveal this card from your opening hand. If you do, at the beginning of the first upkeep, ..." (CR
    /// 103.6): once its owner has kept a hand they may reveal it, which sets up a delayed triggered ability that waits
    /// for `when`, triggers once and does `effects`.
    OpeningReveal {
        /// The event the delayed trigger waits for.
        when: TriggerPattern,
        /// What it does.
        effects: Vec<Effect>,
        /// With a condition the trigger waits on after it triggered, and triggers at each event that finds the condition
        /// true: "when each opponent casts their first spell of the game".
        #[serde(default, skip_serializing_if = "Option::is_none")]
        only_if: Option<Condition>,
    },
    /// One sticker of a sticker sheet (CR 123): a sheet's rules list its stickers, which do nothing until a player puts
    /// one on a permanent (`Effect::PutSticker`).
    Sticker(Sticker),
    /// A keyword ability; the engine knows what it does.
    Keyword(Keyword),
    /// A clause of the oracle text the data does not model; the table resolves it by hand.
    Manual {
        /// Why, in plain words.
        reason: String,
        /// Where the clause is in the face's oracle text.
        span: Span,
    },
}

impl Ability {
    /// Whether this is a clause left to the table.
    pub const fn is_manual(&self) -> bool {
        matches!(self, Ability::Manual { .. })
    }

    /// The targets the ability asks for, if its kind has any.
    pub fn targets(&self) -> &[TargetSpec] {
        match self {
            Ability::Spell { targets, .. }
            | Ability::Activated { targets, .. }
            | Ability::Loyalty { targets, .. }
            | Ability::Triggered { targets, .. } => targets,
            _ => &[],
        }
    }

    /// The effects it runs, if its kind has any.
    pub fn effects(&self) -> &[Effect] {
        match self {
            Ability::Spell { effects, .. }
            | Ability::Activated { effects, .. }
            | Ability::Loyalty { effects, .. }
            | Ability::Triggered { effects, .. } => effects,
            _ => &[],
        }
    }

    /// The effects it runs to change, if its kind has any.
    pub fn effects_mut(&mut self) -> Option<&mut Vec<Effect>> {
        match self {
            Ability::Spell { effects, .. }
            | Ability::Activated { effects, .. }
            | Ability::Loyalty { effects, .. }
            | Ability::Triggered { effects, .. } => Some(effects),
            _ => None,
        }
    }

    /// Whether this is a triggered ability with no targets that triggers on a tap for mana and could add mana (CR 605.1b).
    pub fn is_triggered_mana_ability(&self) -> bool {
        let adds = |effect: &Effect| match effect {
            Effect::AddMana { .. } => true,
            Effect::May { effects, .. } => {
                effects.iter().any(|e| matches!(e, Effect::AddMana { .. }))
            }
            _ => false,
        };
        match self {
            Ability::Triggered {
                when: TriggerPattern::TappedForMana { .. },
                targets,
                effects,
                ..
            } => targets.is_empty() && effects.iter().any(adds),
            _ => false,
        }
    }

    /// Whether this is an activated ability with no targets that could add mana and moves no card to or from a library (CR
    /// 605.1a): other effects do not change it, so a painland's damage is part of a mana ability and an egg's draw makes it
    /// none.
    pub fn is_mana_ability(&self) -> bool {
        match self {
            Ability::Activated {
                cost,
                targets,
                effects,
                ..
            } => {
                targets.is_empty()
                    && effects.iter().any(|e| matches!(e, Effect::AddMana { .. }))
                    && !crate::library_moves::moves_library_cards(cost, effects)
            }
            _ => false,
        }
    }
}

#[cfg(test)]
mod tests {
    //! Goal: abilities keep the compact JSON forms of the card files, mana abilities are recognised from data, and unknown fields are refused.
    use super::*;
    use rstest::rstest;

    use crate::effect::Produce;
    use crate::spend::ManaLasts;
    use mtg_core::mana::ManaType;

    fn add(mana: &[ManaType]) -> Effect {
        Effect::AddMana {
            who: Ref::You,
            mana: Produce::Fixed(mana.to_vec()),
            times: Amount::one(),
            only: Vec::new(),
            lasts: ManaLasts::Step,
            when_spent: None,
        }
    }

    #[test]
    fn a_tap_for_mana_ability_is_a_mana_ability() {
        let sol_ring = Ability::Activated {
            cost: Cost(vec![crate::cost::CostItem::Tap]),
            timing: Timing::Instant,
            condition: None,
            limit: None,
            by: Activators::Controller,
            from: ZoneKind::Battlefield,
            uncopiable: false,
            targets: vec![],
            effects: vec![add(&[ManaType::Colorless, ManaType::Colorless])],
        };
        assert!(sol_ring.is_mana_ability());
        assert_eq!(
            serde_json::to_string(&sol_ring).unwrap(),
            r#"{"Activated":{"cost":["Tap"],"effects":[{"AddMana":{"mana":{"Fixed":["Colorless","Colorless"]}}}]}}"#
        );
    }

    #[rstest]
    #[case::with_a_target(r#"{"Activated":{"cost":["Tap"],"targets":[{"what":"Player"}],"effects":[{"AddMana":{"mana":{"AnyColor":1}}}]}}"#)]
    #[case::other_effect(r#"{"Activated":{"cost":["Tap"],"effects":[{"Draw":{}}]}}"#)]
    #[case::a_mill_in_the_cost(r#"{"Activated":{"cost":["Tap",{"Mill":1}],"effects":[{"AddMana":{"mana":{"AnyColor":1}}}]}}"#)]
    #[case::a_draw_after_the_mana(r#"{"Activated":{"cost":["Tap"],"effects":[{"AddMana":{"mana":{"AnyColor":1}}},{"Draw":{}}]}}"#)]
    #[case::a_mill_one_may_do(r#"{"Activated":{"cost":["Tap"],"effects":[{"AddMana":{"mana":{"AnyColor":1}}},{"May":{"effects":[{"Mill":{}}]}}]}}"#)]
    #[case::spell(r#"{"Spell":{"effects":[{"AddMana":{"mana":{"AnyColor":1}}}]}}"#)]
    fn other_abilities_are_not_mana_abilities(#[case] json: &str) {
        assert!(
            !serde_json::from_str::<Ability>(json)
                .unwrap()
                .is_mana_ability()
        );
    }

    #[rstest]
    #[case::a_later_draw(r#"{"Activated":{"cost":["Tap"],"effects":[{"AddMana":{"mana":{"AnyColor":1}}},{"DelayedTrigger":{"when":{"StepBegins":{"step":"Upkeep"}},"effects":[{"Draw":{}}]}}]}}"#)]
    #[case::damage(r#"{"Activated":{"cost":["Tap"],"effects":[{"AddMana":{"mana":{"AnyColor":1}}},{"DealDamage":{"amount":1,"to":"You"}}]}}"#)]
    fn what_moves_no_library_card_stays_a_mana_ability(#[case] json: &str) {
        assert!(
            serde_json::from_str::<Ability>(json)
                .unwrap()
                .is_mana_ability()
        );
    }

    #[test]
    fn the_intervening_if_is_called_if_in_json() {
        let json = r#"{"Triggered":{"when":{"StepBegins":{"step":"Upkeep","whose":"You"}},"if":{"Compare":{"left":{"Life":"You"},"op":"Ge","right":40}},"effects":[{"WinGame":{}}]}}"#;
        let ability: Ability = serde_json::from_str(json).unwrap();
        assert!(matches!(
            ability,
            Ability::Triggered {
                intervening_if: Some(_),
                ..
            }
        ));
        assert_eq!(serde_json::to_string(&ability).unwrap(), json);
    }

    #[test]
    fn loyalty_costs_read_as_plain_words() {
        let json = r#"{"Loyalty":{"cost":{"Plus":2},"effects":[{"Draw":{}}]}}"#;
        let ability: Ability = serde_json::from_str(json).unwrap();
        assert!(matches!(
            ability,
            Ability::Loyalty {
                cost: LoyaltyCost::Plus(2),
                ..
            }
        ));
        assert_eq!(
            serde_json::to_string(&LoyaltyCost::Zero).unwrap(),
            r#""Zero""#
        );
    }

    #[rstest]
    #[case::plus(LoyaltyCost::Plus(2), Some(2))]
    #[case::zero(LoyaltyCost::Zero, Some(0))]
    #[case::minus(LoyaltyCost::Minus(3), Some(-3))]
    #[case::minus_twelve(LoyaltyCost::Minus(12), Some(-12))]
    #[case::minus_x(LoyaltyCost::MinusX, None)]
    fn a_loyalty_cost_changes_the_counters_by_its_sign(
        #[case] cost: LoyaltyCost,
        #[case] change: Option<i32>,
    ) {
        assert_eq!(cost.change(), change);
    }

    #[test]
    fn unknown_fields_in_abilities_are_errors() {
        let error = serde_json::from_str::<Ability>(r#"{"Spell":{"effects":[],"cost":"{R}"}}"#)
            .unwrap_err()
            .to_string();
        assert!(error.contains("unknown field `cost`"), "{error}");
    }
}
