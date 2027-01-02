//! What players choose while a spell or ability is announced and resolved.
//!
//! Each decision the effects need has its own file with its options, its answer and the check that turns
//! the answer into what the engine does with it (`docs/cards-dsl.md`, "Decisions the effects need"). The questions of
//! the announcement (modes, X, optional costs, targets, division) are asked by `announce`.

mod ask;
mod auto;
mod cards;
mod costs;
mod divide;
pub(crate) mod held;
pub(crate) mod in_turn;
pub(crate) mod kinds;
mod mode;
mod name;
mod number;
mod option;
mod order;
mod replacement;
mod scry;
mod sole;
mod targets;
pub(crate) use targets::{ce6_kept_total, object_key, set_rules, together_key, unmet_in_turn};
mod triggers;
pub(crate) mod values;
mod yes_no;

use mtg_cards::value::{CastWay, CounterKind};
use mtg_core::ids::{ObjectId, PlayerId};
use serde::{Deserialize, Serialize};

use crate::object::ObjectRef;
use crate::snapshot::Snapshot;

/// Whether a boxed list is empty, so serialization can leave it out.
#[allow(clippy::borrowed_box)]
pub(crate) fn none_listed<T>(list: &Box<Vec<T>>) -> bool {
    list.is_empty()
}

pub use auto::{damage_in_order, triggers_in_order};
pub use cards::{CardsChoice, CardsOptions, CardsTotal};
pub use costs::{BarredCost, CostsChoice, CostsOptions, CostsTotal, CostsX, OptionalCost};
pub use divide::{AimedTokens, DivideChoice, DivideOptions};
pub use held::{CountersChoice, CountersOn, CountersOptions};
pub use mode::{BarredMode, ModeBar, ModeChoice, ModeOption, ModeOptions, ModesTotal};
pub use name::{MAX_NAME_LEN, NameChoice, NameKinds, NameOptions, is_name};
pub use number::{NumberChoice, NumberOptions};
pub use option::{BarredOption, ChoiceOption, CoinSide, OptionChoice, OptionOptions};
pub use order::{OrderChoice, OrderOptions};
pub use replacement::{ReplacementCandidate, ReplacementChoice, ReplacementOptions};
pub use scry::{ScryChoice, ScryOptions};
pub use sole::sole_answer;
pub use targets::{
    BarredTarget, Ce7Fewer, Ce8Tax, ChoiceTargets, LaterTargets, SharedAmount, TargetChoice,
    TargetOptions, is_legal, legal_targets, spec_words,
};
pub use triggers::{TriggerEntry, TriggersChoice, TriggersOptions};
pub use yes_no::{YesNoChoice, YesNoOptions};

pub(crate) use ask::{Questions, Stop};
pub(crate) use cards::check as check_cards;
pub(crate) use cards::check_names as check_card_names;
pub(crate) use cards::names_among;
pub(crate) use cards::{
    Chooser, Picked, Selection, bounds_together, pick_cards, pick_selections,
    pick_selections_within,
};
pub(crate) use mode::{
    C11dOnce, Modal, announceable, announced_mode_options, announced_specs, asks_too_many_modes,
    enough_modes, every_mode_is_legal, label_of, modal_of, mode_options, spec_bases,
    targets_before, unmet_target,
};
pub(crate) use option::{OptionChooser, Optioned, mp5_pick_options_after, pick_options};
pub(crate) use targets::{
    any_reads_x, asks, clj3_without_departed, clread23_rechecked, controls, earlier_read, is_apart,
    legal_for, legal_from, of_the_chooser, one_more_words, options_for, r118_kind_of, reads_x,
    targets_met, wanted_words, without_apart, without_earlier,
};
pub(crate) use yes_no::{Said, pick_yes_no};

pub(crate) use cards::answer as cards_answer;
pub(crate) use costs::answer as costs_answer;
pub(crate) use divide::{answer as divide_answer, check as divide_check};
pub(crate) use held::answer as counters_answer;
pub(crate) use mode::answer as mode_answer;
pub(crate) use name::answer as name_answer;
pub(crate) use number::answer as number_answer;
pub(crate) use option::answer as option_answer;
pub(crate) use order::answer as order_answer;
pub(crate) use order::check as check_order;
pub(crate) use replacement::answer as replacement_answer;
pub(crate) use scry::answer as scry_answer;
pub(crate) use targets::answer as targets_answer;
pub(crate) use triggers::answer as triggers_answer;
pub(crate) use yes_no::answer as yes_no_answer;

/// A player or an object, as a spell or ability names it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
pub enum Target {
    /// A player.
    Player(PlayerId),
    /// An object, as it was when named: if it has changed zones since, it is a new object (CR 400.7).
    Object(ObjectRef),
}

impl Target {
    /// The player, if this is one.
    pub const fn player(self) -> Option<PlayerId> {
        match self {
            Target::Player(player) => Some(player),
            Target::Object(_) => None,
        }
    }

    /// The object, if this is one.
    pub const fn object(self) -> Option<ObjectRef> {
        match self {
            Target::Object(object) => Some(object),
            Target::Player(_) => None,
        }
    }
}

/// What a player announced for a spell or ability as it went on the stack, in the order it was asked
/// (CR 601.2b to 601.2f).
#[derive(Debug, Clone, PartialEq, Eq, Hash, Default, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
pub struct Choices {
    /// The modes chosen, as indices into the ability's modes.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    #[cfg_attr(feature = "ts", ts(as = "Option<Vec<usize>>", optional))]
    pub modes: Vec<usize>,
    /// The game picked the modes with the next substream of its random source ("choose one at random"): the event
    /// that carries these choices spends the substream.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    #[cfg_attr(feature = "ts", ts(as = "Option<bool>", optional))]
    pub random_modes: bool,
    /// The seat of the player who chose the modes when it is not the controller ("an opponent chooses one"), for
    /// `Ref::ModesChooser`; a seat index keeps the choices, which events carry, small.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub modes_by: Option<u8>,
    /// How many target specifications the game filled with its random source ("any target chosen at random"), each with
    /// the next substream after the modes: the event that carries these choices spends them.
    #[serde(default, skip_serializing_if = "is_zero")]
    #[cfg_attr(feature = "ts", ts(as = "Option<u8>", optional))]
    pub random_targets: u8,
    /// The value of X, which outlives the spell (CR 107.3).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub x: Option<u32>,
    /// The targets chosen for each target specification, in the order of the specifications.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    #[cfg_attr(feature = "ts", ts(as = "Option<Vec<Vec<Target>>>", optional))]
    pub targets: Vec<Vec<Target>>,
    /// How damage or counters are divided among the targets.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    #[cfg_attr(feature = "ts", ts(as = "Option<Vec<(Target, u32)>>", optional))]
    pub division: Vec<(Target, u32)>,
    /// The optional costs paid, as indices into the ability's optional costs.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    #[cfg_attr(feature = "ts", ts(as = "Option<Vec<usize>>", optional))]
    pub optional_costs: Vec<usize>,
    /// The alternative cost the spell is cast for; none for its mana cost.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub way: Option<CastWay>,
    /// The face of a card with several faces the spell is cast as (CR 601.2a): the half of a split card, the Adventure or the
    /// back face of a modal double-faced card; none for a card with one face, the front face of an adventure card or a
    /// modal double-faced card. An ability on the stack keeps the face of its source here.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub face: Option<u8>,
    /// The mana spent to cast the spell, as it was paid (CR 601.2h): "if {R} was spent to cast it" reads it, from the
    /// spell and from the permanent it becomes; empty for a spell cast without paying mana and for an ability.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(
        feature = "ts",
        ts(as = "Option<Vec<mtg_core::mana::ManaType>>", optional)
    )]
    pub spent: Option<Box<Vec<mtg_core::mana::ManaType>>>,
    /// What the cost of an ability or a spell took: the objects picked and how the ones that left were.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub cost_taken: Option<Box<CostTaken>>,
}

/// What the cost of an ability or a spell took (CR 601.2h, 608.2h).
#[derive(Debug, Clone, PartialEq, Eq, Hash, Default, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
pub struct CostTaken {
    /// The permanents and cards picked for the parts of an ability's cost that take them (a sacrifice, a discard, an
    /// exile from a graveyard, a tap, a return to hand), one list for each such part in the order the cost prints them.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    #[cfg_attr(feature = "ts", ts(as = "Option<Vec<Vec<ObjectId>>>", optional))]
    pub picks: Vec<Vec<ObjectId>>,
    /// The permanents and cards the cost took out of their zones (a sacrifice, a discard, an exile) or tapped face up, as
    /// they were just before: "the sacrificed creature's power" reads them (CR 608.2h). Public, as every such object is
    /// shown.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    #[cfg_attr(feature = "ts", ts(as = "Option<Vec<Snapshot>>", optional))]
    pub shots: Vec<Snapshot>,
    /// Which of the costs a card lets its caster choose between ("discard a card or pay 3 life") was chosen, by position
    /// among the combinations of the choices the card prints; 0 for a card with no such choice.
    #[serde(default, skip_serializing_if = "is_zero")]
    #[cfg_attr(feature = "ts", ts(as = "Option<u8>", optional))]
    pub variant: u8,
    /// The colors of the monocolored hybrid symbols a cost reduction comes off, in the order the caster chose.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    #[cfg_attr(
        feature = "ts",
        ts(as = "Option<Vec<mtg_core::color::Color>>", optional)
    )]
    pub halves: Vec<mtg_core::color::Color>,
    /// The kind of counter removed from each permanent picked for a part that removes a counter of any kind ("Remove a
    /// counter from a permanent you control"), in the order of the picks.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    #[cfg_attr(feature = "ts", ts(as = "Option<Vec<CounterKind>>", optional))]
    pub kinds: Vec<CounterKind>,
    /// The counters taken for each part that removes some from among several permanents ("Remove three counters from among
    /// creatures you control"), one list for each such part in the order the cost prints them.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    #[cfg_attr(feature = "ts", ts(as = "Option<Vec<Vec<CountersOn>>>", optional))]
    pub counters: Vec<Vec<CountersOn>>,
    /// The sources of the mana spent to cast the spell and how much of it each supplied, for "mana from a Treasure was
    /// spent"; the mana already in the pool when the spell was cast has no source and is not listed.
    #[serde(default, skip_serializing_if = "<[_]>::is_empty")]
    #[cfg_attr(
        feature = "ts",
        ts(as = "Option<Vec<mtg_cards::spend::SpentFrom>>", optional)
    )]
    pub sources: std::sync::Arc<[mtg_cards::spend::SpentFrom]>,
    /// The creatures tapped to help cast the spell with convoke, as they were then (CR 702.51): "each creature that
    /// convoked it" reads them.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    #[cfg_attr(feature = "ts", ts(as = "Option<Vec<ObjectRef>>", optional))]
    pub convoked: Vec<ObjectRef>,
    /// Those of them that left the battlefield while the spell was on the stack, as they last were there (CR 608.2h).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    #[cfg_attr(feature = "ts", ts(skip))]
    pub rf1a_convokers_left: Vec<Snapshot>,
    /// The cards exiled to pay for the spell with delve, as the objects they became in exile (CR 702.66): "exiled with
    /// this creature's delve ability" reads them.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    #[cfg_attr(feature = "ts", ts(as = "Option<Vec<ObjectRef>>", optional))]
    pub delved: Vec<ObjectRef>,
    /// How many counters the cost removed from the source of the ability: "for each counter removed this way" reads it.
    #[serde(default, skip_serializing_if = "is_zero_u32")]
    #[cfg_attr(feature = "ts", ts(as = "Option<u32>", optional))]
    pub removed: u32,
    /// The cards of the caster's hand revealed and spliced onto the spell (CR 702.47), in the order chosen: the spell has
    /// their effects after its own.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    #[cfg_attr(feature = "ts", ts(as = "Option<Vec<ObjectId>>", optional))]
    pub spliced: Vec<ObjectId>,
    /// The life paid in place of Phyrexian symbols to cast the spell (CR 107.4f), 2 for each: a planeswalker with
    /// compleated enters with that many fewer loyalty counters (CR 702.150a).
    #[serde(default, skip_serializing_if = "is_zero_u32")]
    #[cfg_attr(feature = "ts", ts(as = "Option<u32>", optional))]
    pub phyrexian_life: u32,
    /// The players chosen for the parts of the cost that have a player of the payer's choice do something ("have an
    /// opponent gain 3 life"), in the order the cost prints them.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    #[cfg_attr(feature = "ts", ts(as = "Option<Vec<PlayerId>>", optional))]
    pub players: Vec<PlayerId>,
    /// The value the caster chose as an additional cost while casting the spell ("choose a creature type", CR 601.2b):
    /// the spell, its copies and the permanent it becomes read it as the value their source chose.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub r110_chosen: Option<crate::object::Chosen>,
    /// The sticker kickers paid (`Rule::R114StickerKicker`): each with its index among the optional costs and the
    /// sticker its caster chose to put on the spell, none when they put none.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    #[cfg_attr(feature = "ts", ts(as = "Option<Vec<R114StickerKick>>", optional))]
    pub r114_stickers: Vec<R114StickerKick>,
    /// The optional costs paid for any amount of mana a static ability allows (`Rule::R6012fPayAnyAmount`), by index,
    /// once for each {1} paid: the permanent the spell becomes enters with as many +1/+1 counters.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    #[cfg_attr(feature = "ts", ts(as = "Option<Vec<usize>>", optional))]
    pub r6012f_paid: Vec<usize>,
    /// Which of the permissions that are used up and cover the card the spell was cast through, by position among them;
    /// none where its caster had no choice (`announce::clw_through`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(skip))]
    pub through: Option<u8>,
}

/// A sticker kicker paid as a spell was cast: the optional cost and the sticker chosen for the spell.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
pub struct R114StickerKick {
    /// The index among the optional costs.
    pub cost: usize,
    /// The sticker put on the spell, if any.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub sticker: Option<crate::un34_stickers::StickerAt>,
    /// After how many words of the name a name sticker goes (CR 123.6b), before them all when absent.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub ce7_after: Option<u32>,
}

/// Whether a number of counters is 0, so serialization can leave it out.
#[allow(clippy::trivially_copy_pass_by_ref)]
const fn is_zero_u32(count: &u32) -> bool {
    *count == 0
}

/// Whether a count is 0, so serialization can leave it out.
#[allow(clippy::trivially_copy_pass_by_ref)]
const fn is_zero(count: &u8) -> bool {
    *count == 0
}

impl Choices {
    /// The player who chose the modes when it is not the controller.
    pub fn modes_chooser(&self) -> Option<PlayerId> {
        self.modes_by
            .map(|seat| PlayerId::from_index(usize::from(seat)))
    }

    /// The mana spent to cast the spell, as it was paid (CR 601.2h).
    pub fn spent(&self) -> &[mtg_core::mana::ManaType] {
        self.spent.as_deref().map_or(&[], Vec::as_slice)
    }

    /// Forgets the mana that was spent and its sources: a copy of a spell has what the spell announced, not its payment.
    pub(crate) fn mp5_forget_mana(&mut self) {
        self.spent = None;
        if let Some(taken) = self.cost_taken.as_deref_mut() {
            taken.sources = std::sync::Arc::default();
        }
    }

    /// [`Choices::spent_from`], shared.
    pub(crate) fn shared_spent_from(&self) -> std::sync::Arc<[mtg_cards::spend::SpentFrom]> {
        (self.cost_taken.as_deref()).map_or_default(|taken| std::sync::Arc::clone(&taken.sources))
    }

    /// The sources of the mana spent to cast the spell.
    pub fn spent_from(&self) -> &[mtg_cards::spend::SpentFrom] {
        self.cost_taken
            .as_deref()
            .map_or(&[], |taken| &taken.sources)
    }

    /// The creatures that convoked the spell (CR 702.51).
    pub fn convoked(&self) -> &[ObjectRef] {
        self.cost_taken
            .as_deref()
            .map_or(&[], |taken| &taken.convoked)
    }

    /// The cards exiled with the spell's delve (`CostTaken::delved`).
    pub fn delved(&self) -> &[ObjectRef] {
        self.cost_taken
            .as_deref()
            .map_or(&[], |taken| &taken.delved)
    }

    /// The cards spliced onto the spell (`CostTaken::spliced`).
    pub fn spliced(&self) -> &[ObjectId] {
        self.cost_taken
            .as_deref()
            .map_or(&[], |taken| &taken.spliced)
    }

    /// Records the cards spliced onto the spell; none leaves the choices as they are.
    pub(crate) fn set_spliced(&mut self, cards: Vec<ObjectId>) {
        if !cards.is_empty() {
            self.cost_taken.get_or_insert_with(Box::default).spliced = cards;
        }
    }

    /// The permanents and cards picked for the parts of the cost that take them, one list for each such part.
    pub fn cost_picks(&self) -> &[Vec<ObjectId>] {
        self.cost_taken.as_deref().map_or(&[], |taken| &taken.picks)
    }

    /// Which of the costs the card lets its caster choose between was chosen (`CostTaken::variant`).
    pub fn cost_variant(&self) -> u8 {
        self.cost_taken.as_deref().map_or(0, |taken| taken.variant)
    }

    /// Records the cost chosen between the costs of the card; nothing for 0 on choices that took nothing.
    pub(crate) fn choose_cost(&mut self, variant: u8) {
        if variant != 0 || self.cost_taken.is_some() {
            self.cost_taken.get_or_insert_with(Box::default).variant = variant;
        }
    }

    /// The colors of the hybrid symbols a cost reduction comes off, in the order chosen (`CostTaken::halves`).
    pub(crate) fn halves(&self) -> &[mtg_core::color::Color] {
        self.cost_taken
            .as_deref()
            .map_or(&[], |taken| &taken.halves)
    }

    /// Records the order in which a cost reduction comes off the hybrid symbols.
    pub(crate) fn halve(&mut self, order: Vec<mtg_core::color::Color>) {
        self.cost_taken.get_or_insert_with(Box::default).halves = order;
    }

    /// What the cost took out of its zones, as it was just before (`parts::photographed`).
    pub fn cost_shots(&self) -> &[Snapshot] {
        self.cost_taken.as_deref().map_or(&[], |taken| &taken.shots)
    }

    /// The creatures that convoked the spell and left the battlefield since, as they last were there.
    pub fn convokers_left(&self) -> &[Snapshot] {
        self.cost_taken
            .as_deref()
            .map_or(&[], |taken| &taken.rf1a_convokers_left)
    }

    /// These choices with `shots` as the objects the cost took.
    pub(crate) fn with_cost_shots(mut self, shots: Vec<Snapshot>) -> Choices {
        if !shots.is_empty() || self.cost_taken.is_some() {
            self.cost_taken.get_or_insert_with(Box::default).shots = shots;
        }
        self
    }

    /// These choices with `removed` as the counters the cost removed from the source.
    pub(crate) fn with_counters_removed(mut self, removed: u32) -> Choices {
        if removed > 0 {
            self.cost_taken.get_or_insert_with(Box::default).removed = removed;
        }
        self
    }

    /// How many counters the cost removed from the source of the ability (`CostTaken::removed`).
    pub fn cost_counters_removed(&self) -> u32 {
        self.cost_taken.as_deref().map_or(0, |taken| taken.removed)
    }

    /// Forgets the objects picked that the cost took out of their zones, as a copy of a spell or ability pays nothing;
    /// `shots` still names them, and the picks those that stayed where they are unseen, such as a face-down creature
    /// tapped (CR 707.10).
    pub(crate) fn forget_cost_picks(&mut self) {
        if let Some(taken) = self.cost_taken.as_deref_mut() {
            let shots = &taken.shots;
            taken
                .picks
                .iter_mut()
                .for_each(|picked| picked.retain(|id| !shots.iter().any(|shot| shot.id == *id)));
            taken.picks.retain(|picked| !picked.is_empty());
            taken.kinds.clear();
            taken.counters.clear();
            taken.players.clear();
        }
    }

    /// The kinds of counter chosen for the picks that remove a counter of any kind (`CostTaken::kinds`).
    pub fn cost_kinds(&self) -> &[CounterKind] {
        self.cost_taken.as_deref().map_or(&[], |taken| &taken.kinds)
    }

    /// Adds the kind of counter removed from the next permanent picked for a part that removes one of any kind.
    pub(crate) fn w2f_kind_for_cost(&mut self, kind: CounterKind) {
        self.cost_taken
            .get_or_insert_with(Box::default)
            .kinds
            .push(kind);
    }

    /// The counters taken for the parts that remove some from among several permanents (`CostTaken::counters`).
    pub fn cost_counters(&self) -> &[Vec<CountersOn>] {
        self.cost_taken
            .as_deref()
            .map_or(&[], |taken| &taken.counters)
    }

    /// Adds the counters taken for the next part that removes some from among several permanents.
    pub(crate) fn counters_for_cost(&mut self, counters: Vec<CountersOn>) {
        self.cost_taken
            .get_or_insert_with(Box::default)
            .counters
            .push(counters);
    }

    /// The players chosen for the parts of the cost that name one (`CostTaken::players`).
    pub fn cost_players(&self) -> &[PlayerId] {
        self.cost_taken
            .as_deref()
            .map_or(&[], |taken| &taken.players)
    }

    /// The permission its caster chose to cast the spell through (`CostTaken::through`).
    pub(crate) fn through(&self) -> Option<u8> {
        self.cost_taken.as_deref()?.through
    }

    /// Keeps the permission its caster chose to cast the spell through.
    pub(crate) fn go_through(&mut self, permission: u8) {
        self.cost_taken.get_or_insert_with(Box::default).through = Some(permission);
    }

    /// The value the caster chose as an additional cost while casting the spell (`CostTaken::r110_chosen`).
    pub fn r110_chosen(&self) -> Option<&crate::object::Chosen> {
        self.cost_taken.as_deref()?.r110_chosen.as_ref()
    }

    /// Keeps the value the caster chose as an additional cost.
    pub(crate) fn r110_set_chosen(&mut self, chosen: Option<crate::object::Chosen>) {
        if chosen.is_some() || self.cost_taken.is_some() {
            self.cost_taken.get_or_insert_with(Box::default).r110_chosen = chosen;
        }
    }

    /// The indices among the optional costs of the sticker kickers paid.
    pub fn r114_sticker_kicks(&self) -> Vec<usize> {
        self.cost_taken.as_deref().map_or_else(Vec::new, |taken| {
            taken.r114_stickers.iter().map(|kick| kick.cost).collect()
        })
    }

    /// The sticker kickers paid, with the stickers chosen.
    pub fn r114_stickers(&self) -> &[R114StickerKick] {
        self.cost_taken
            .as_deref()
            .map_or(&[], |taken| &taken.r114_stickers)
    }

    /// The optional costs paid for any amount of mana a static ability allows, by index, once for each {1}.
    pub fn r6012f_paid(&self) -> &[usize] {
        self.cost_taken
            .as_deref()
            .map_or(&[], |taken| &taken.r6012f_paid)
    }

    /// Keeps the optional costs paid for any amount of mana a static ability allows.
    pub(crate) fn r6012f_set_paid(&mut self, paid: Vec<usize>) {
        if !paid.is_empty() || self.cost_taken.is_some() {
            self.cost_taken.get_or_insert_with(Box::default).r6012f_paid = paid;
        }
    }

    /// Keeps a sticker kicker paid and the sticker chosen for it.
    pub(crate) fn r114_add_kick(&mut self, kick: R114StickerKick) {
        self.cost_taken
            .get_or_insert_with(Box::default)
            .r114_stickers
            .push(kick);
    }

    /// Keeps where in the name the name sticker of the last sticker kicker goes.
    pub(crate) fn ce7_place_kick(&mut self, after: u32) {
        if let Some(kick) = self
            .cost_taken
            .as_mut()
            .and_then(|taken| taken.r114_stickers.last_mut())
        {
            kick.ce7_after = Some(after);
        }
    }

    /// Adds the player chosen for the next part of the cost that names one.
    pub(crate) fn r109_player_for_cost(&mut self, player: PlayerId) {
        self.cost_taken
            .get_or_insert_with(Box::default)
            .players
            .push(player);
    }

    /// Adds the objects picked for the next part of the cost that takes some.
    pub(crate) fn pick_for_cost(&mut self, objects: Vec<ObjectId>) {
        self.cost_taken
            .get_or_insert_with(Box::default)
            .picks
            .push(objects);
    }

    /// Whether nothing was announced, so serialization can leave it out.
    pub fn is_empty(&self) -> bool {
        *self == Choices::default()
    }

    /// The objects chosen as targets, each once however many specifications name it: it becomes a target once.
    pub(crate) fn targeted_objects(&self) -> Vec<ObjectRef> {
        let mut found = Vec::new();
        for object in self.targets.iter().flatten().filter_map(|t| t.object()) {
            if !found.contains(&object) {
                found.push(object);
            }
        }
        found
    }
}

/// One answer a player gave during a resolution, kept in the journal until the step that asked consumes it.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
pub enum Choice {
    /// A number (`ChooseNumber`).
    Number(u32),
    /// A card name (`ChooseName`).
    Name(String),
    /// Cards chosen (`ChooseCards`).
    Cards(Vec<ObjectId>),
    /// Cards put in an order, first to last (`OrderCards`).
    Order(Vec<ObjectId>),
    /// Cards split into a top pile and a bottom pile, each in order (`Scry`).
    Scry(ScryChoice),
    /// Yes or no (`YesNo`).
    YesNo(bool),
    /// One of the offered options, by index (`ChooseOption`).
    Option(usize),
    /// One of the options of a secret vote, by index (`ChoiceOption::Secret`); the other seats do not see which.
    Vote(usize),
    /// A number chosen face down (`NumberOptions::secret`); the other seats do not see it until the step reveals all.
    SecretNumber(u32),
    /// One of the applicable replacement effects, by index (`ChooseReplacement`).
    Replacement(usize),
    /// The targets chosen for a copy of a spell or ability (`ChooseTargets`); targets are public.
    Targets(Vec<Target>),
    /// How many of the tokens that enter attacking attack each player or planeswalker (`DivideAmount`).
    Division(Vec<(Target, u32)>),
    /// The counters a cost removes from among several permanents (`RemoveCounters`); counters are public.
    Counters(Vec<CountersOn>),
}

impl Choice {
    /// The objects the choice names, for deciding who may see it.
    pub fn objects(&self) -> Vec<ObjectId> {
        match self {
            Choice::Cards(cards) | Choice::Order(cards) => cards.clone(),
            Choice::Scry(piles) => piles.top.iter().chain(&piles.bottom).copied().collect(),
            Choice::Number(_)
            | Choice::Name(_)
            | Choice::YesNo(_)
            | Choice::Option(_)
            | Choice::Vote(_)
            | Choice::SecretNumber(_)
            | Choice::Replacement(_)
            | Choice::Targets(_)
            | Choice::Division(_)
            | Choice::Counters(_) => Vec::new(),
        }
    }
}
